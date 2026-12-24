//! Everyone who signed in with Discord (`banada_admin::accounts`), what
//! Friends does about them, and the Minecraft whitelist. `pages::friends` draws
//! them.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::mpsc,
    time::Duration,
};

use banada_admin::{
    accounts::{self, Accounts, ApprovedBy},
    mc_friends::{self, McSettings},
    mojang,
    usage,
};
use eframe::egui;

use crate::{
    app::App,
    community_card::{self, CommunityUi},
};

#[derive(Default)]
pub struct AccountsUi {
    pub all: Accounts,
    /// The PCs' names.
    pub labels: BTreeMap<String, String>,
    /// Who goes by a name like someone else's (`accounts::same_names`).
    pub alike: BTreeSet<String>,
    /// Why the file can't be read.
    pub error: Option<String>,
    /// The switch for the Minecraft whitelist, and the server's folder.
    pub minecraft: McSettings,
    /// Why the list for the server couldn't be written.
    pub minecraft_problem: Option<String>,
    pub mc_names: McNames,
    /// Everyone in the Discord server.
    pub community: CommunityUi,
}

/// Setting someone's Minecraft name by hand.
#[derive(Default)]
pub struct McNames {
    /// Whose is being asked about, and Mojang's answer to come.
    pub asking: Option<(String, mpsc::Receiver<Result<String, String>>)>,
    /// Why the last one for them didn't work.
    pub failed: Option<(String, String)>,
}

/// What was pressed. The first is always whose (their Discord id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Approve(String),
    Unapprove(String),
    Block(String, bool),
    Rename(String, String),
    /// End the session on this PC.
    SignOut(String, String),
    /// Give them the buddy of this PC.
    BuddyOf(String, String),
    /// Whitelist friends on the Minecraft server, or stop.
    Minecraft(bool),
    ChooseServer,
    /// Unlink someone's Minecraft name.
    ClearName(String),
    /// Link the Minecraft name typed for them.
    SetName(String, String),
    /// About someone in the Discord server.
    Community(community_card::Action),
}

impl AccountsUi {
    pub fn owner_of(&self, install_id: &str) -> Option<&str> {
        self.all.of_device(install_id).map(String::as_str)
    }

    /// (key, name) of the friends who may be named as testers.
    pub fn friends(&self) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> =
            self.all.accounts.iter().filter(|(_, a)| a.approved && !a.blocked).map(|(id, a)| (id.clone(), a.name().to_owned())).collect();
        all.sort_by_key(|f| f.1.to_lowercase());
        all
    }
}

/// Read the accounts again (with the rest of the page).
pub fn load(app: &mut App) {
    let read = app.ws.as_ref().map_or(Ok(Accounts::default()), |ws| Accounts::read(&usage::dir_for_site(&ws.site())));
    let labels = app.ws.as_ref().map(|ws| usage::load_labels(&usage::dir_for_site(&ws.site()))).unwrap_or_default();
    let alike = match (&app.ws, &read) {
        (Some(ws), Ok(all)) => accounts::same_names(&usage::dir_for_site(&ws.site()), all, &labels),
        _ => BTreeSet::new(),
    };
    let (minecraft, problem) = match &app.ws {
        Some(ws) => {
            let mut minecraft = McSettings::load(&ws.root);
            // Offered, not saved: the folder the Server page runs.
            minecraft.server = minecraft.server.or_else(|| app.config.mc.server.clone());
            (minecraft, mc_friends::export(&ws.root).err())
        }
        None => Default::default(),
    };
    let ui = &mut app.accounts;
    ui.alike = alike;
    ui.labels = labels;
    (ui.minecraft, ui.minecraft_problem) = (minecraft, problem);
    (ui.all, ui.error) = match read {
        Ok(all) => (all, None),
        Err(e) => (Accounts::default(), Some(e)),
    };
    community_card::load(app);
}

/// How an approved account got in.
pub fn approved_words(account: &accounts::Account) -> String {
    match account.approved_by {
        Some(ApprovedBy::Role) => format!("approved: {}", account.approved_role.as_deref().unwrap_or("their role")),
        Some(ApprovedBy::Membership) => "approved earlier, as a server member".to_owned(),
        _ => "approved by you".to_owned(),
    }
}

/// Do it. True when the page should be read again.
pub fn apply(app: &mut App, action: Action) -> bool {
    if let Action::Community(a) = &action {
        return community_card::apply(app, a);
    }
    let Some(root) = app.ws.as_ref().map(|ws| ws.root.clone()) else { return false };
    let Some(dir) = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site())) else { return false };
    if let Action::SetName(id, name) = action {
        set_name(app, root, id, name);
        return false;
    }
    if matches!(action, Action::Minecraft(_) | Action::ChooseServer) {
        return change_minecraft(app, &root, &action);
    }
    let (result, done) = match &action {
        Action::Approve(id) => (accounts::approve(&dir, id), "Approved, with all their PCs."),
        Action::Unapprove(id) => (accounts::unapprove(&dir, id), "Removed their approval, on all their PCs."),
        Action::Block(id, yes) => {
            (accounts::set_blocked(&dir, id, *yes), if *yes { "Blocked, with all their PCs." } else { "Unblocked. They have to sign in again." })
        }
        Action::Rename(id, name) => (accounts::rename(&dir, id, name), "Saved the name."),
        Action::SignOut(_, pc) => (accounts::sign_out_device(&dir, pc), "Signed that PC out."),
        Action::BuddyOf(id, pc) => (accounts::use_buddy_of(&dir, id, pc), "They have that buddy now. Its name, days and hats stay."),
        Action::ClearName(id) => (accounts::clear_minecraft(&dir, id), "Unlinked their Minecraft name."),
        Action::Minecraft(_) | Action::ChooseServer | Action::SetName(..) | Action::Community(_) => return false,
    };
    let worked = result.is_ok();
    app.status = Some(match result {
        Ok(()) => (done.to_owned(), false),
        Err(e) => (format!("That didn't work: {e}"), true),
    });
    worked
}

/// Ask Mojang and link the name, on a thread of its own (`tick` hears back).
fn set_name(app: &mut App, root: std::path::PathBuf, id: String, name: String) {
    if app.accounts.mc_names.asking.is_some() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    app.accounts.mc_names.failed = None;
    app.accounts.mc_names.asking = Some((id.clone(), rx));
    std::thread::spawn(move || {
        let _ = tx.send(mc_friends::link_by_owner(&root, mojang::API, &id, &name));
    });
}

/// Runs every frame: take Mojang's answer when it is there.
pub fn tick(app: &mut App, ctx: &egui::Context) {
    community_card::tick(app, ctx);
    let Some((id, rx)) = &app.accounts.mc_names.asking else { return };
    let answer = match rx.try_recv() {
        Ok(answer) => answer,
        Err(mpsc::TryRecvError::Empty) => return ctx.request_repaint_after(Duration::from_millis(100)),
        Err(mpsc::TryRecvError::Disconnected) => Err("That didn't work. Try again.".to_owned()),
    };
    let id = id.clone();
    app.accounts.mc_names.asking = None;
    match answer {
        Ok(name) => {
            app.status = Some((format!("Linked the Minecraft name {name}."), false));
            load(app);
        }
        Err(why) => {
            app.status = Some((why.clone(), true));
            app.accounts.mc_names.failed = Some((id, why));
        }
    }
}

/// The switch or the folder.
fn change_minecraft(app: &mut App, root: &std::path::Path, action: &Action) -> bool {
    let mut settings = app.accounts.minecraft.clone();
    match action {
        Action::Minecraft(on) => settings.on = *on,
        Action::ChooseServer => {
            let Some(folder) = rfd::FileDialog::new().set_title("Choose your Minecraft server's folder").pick_folder() else { return false };
            settings.server = Some(folder);
        }
        _ => return false,
    }
    if let Err(e) = mc_friends::change_settings(root, &settings) {
        app.status = Some((format!("That didn't work: {e}"), true));
    }
    true
}

