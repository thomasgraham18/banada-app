//! "People" on the Usage page: everyone who signed in with Discord
//! (`banada_admin::accounts`), and which approved PCs nobody signed in on yet.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::mpsc,
    time::Duration,
};

use banada_admin::{
    access::Access,
    accounts::{self, Account, Accounts, ApprovedBy},
    community::Member,
    mc_friends::{self, McSettings},
    mojang,
    usage::{self, Friend},
};
use banada_ui::{self as kit, neon, portrait::Portraits, Tone};
use eframe::egui::{self, vec2, Align, Layout, RichText};

use crate::{
    app::App,
    community_card::{self, CommunityUi, Filter, Standing},
    help, layout,
    theme::*,
};

#[derive(Default)]
pub struct AccountsUi {
    /// The person opened beside the list.
    selected: Option<String>,
    all: Accounts,
    /// The PCs' names.
    labels: BTreeMap<String, String>,
    /// Who goes by a name like someone else's (`accounts::same_names`).
    alike: BTreeSet<String>,
    /// Why the file can't be read.
    error: Option<String>,
    /// Whose "Block" was pressed and not yet confirmed.
    asking: Option<String>,
    /// Names being typed.
    names: BTreeMap<String, String>,
    portraits: Portraits,
    /// The switch for the Minecraft whitelist, and the server's folder.
    minecraft: McSettings,
    /// Why the list for the server couldn't be written.
    minecraft_problem: Option<String>,
    mc_names: McNames,
    /// Everyone in the Discord server.
    pub community: CommunityUi,
}

/// Setting someone's Minecraft name by hand.
#[derive(Default)]
struct McNames {
    /// Whose is being typed, and what so far.
    typing: Option<(String, String)>,
    /// Whose is being asked about, and Mojang's answer to come.
    asking: Option<(String, mpsc::Receiver<Result<String, String>>)>,
    /// Why the last one for them didn't work.
    failed: Option<(String, String)>,
}

/// What was pressed. The first is always whose (their Discord id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Approve(String),
    Unapprove(String),
    AskBlock(String),
    CancelBlock,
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
    /// Open the box for someone's Minecraft name, or close it.
    TypeName(String),
    CancelName,
    /// Link the Minecraft name typed for them.
    SetName(String, String),
    /// About someone in the Discord server.
    Community(community_card::Action),
}

impl AccountsUi {
    /// How many are listed: who signed in, and who else is in the server.
    pub fn people(&self) -> usize {
        self.all.accounts.len() + self.others().count()
    }

    /// In the server, never signed in, and not left out.
    fn others(&self) -> impl Iterator<Item = &Member> {
        let community = &self.community.data;
        community.members.iter().filter(|m| !self.all.accounts.contains_key(&m.id) && !community.left_out.contains(&m.id))
    }

    pub fn owner_of(&self, install_id: &str) -> Option<&str> {
        self.all.of_device(install_id).map(String::as_str)
    }

    /// The account that PC belongs to.
    pub fn account_of(&self, install_id: &str) -> Option<&Account> {
        self.all.accounts.get(self.owner_of(install_id)?)
    }

    /// What the buddy on this PC is made from, if somebody signed in on it.
    pub fn seed_of(&self, install_id: &str) -> Option<&str> {
        self.all.accounts.get(self.owner_of(install_id)?).map(|a| a.buddy_seed.as_str())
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

/// A PC in words: its code, and when it was seen.
fn pc_words(id: &str, friends: &[Friend], now: u64) -> String {
    let seen = friends.iter().find(|f| f.id.as_deref() == Some(id));
    let short = banada_core::identity::public_code(id);
    match seen {
        Some(f) => {
            let version = f.version.as_ref().map(|v| format!(" · v{v}")).unwrap_or_default();
            format!("PC {short}{version} · last seen {}", usage::format_ago(f.last_seen, now))
        }
        None => format!("PC {short}"),
    }
}

/// Approved PCs without an account, by name.
fn not_signed_in(all: &Accounts, access: &Access, labels: &BTreeMap<String, String>) -> Vec<String> {
    let name = |id: &String| labels.get(id).cloned().unwrap_or_else(|| usage::unnamed(id));
    access.ids.iter().filter(|id| all.of_device(id).is_none()).map(name).collect()
}

impl AccountsUi {
    /// (key, name) of the friends who may be named as testers.
    pub fn friends(&self) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> =
            self.all.accounts.iter().filter(|(_, a)| a.approved && !a.blocked).map(|(id, a)| (id.clone(), a.name().to_owned())).collect();
        all.sort_by_key(|f| f.1.to_lowercase());
        all
    }
}

/// One line of the list.
struct Row {
    id: String,
    name: String,
    line: String,
    tag: Option<(&'static str, egui::Color32)>,
    dot: egui::Color32,
    standing: Standing,
    /// Smaller comes first.
    order: (u8, u64, String),
}

/// Everyone, those waiting first, then by when they were last seen, then who
/// isn't on Banada by name.
fn rows(state: &AccountsUi, friends: &[Friend], now: u64) -> Vec<Row> {
    let community = &state.community.data;
    let standing = |id: &str| community_card::standing(id, &state.all, community, friends, now);
    let mut rows: Vec<Row> = Vec::new();
    for (id, account) in &state.all.accounts {
        let (standing, seen) = standing(id);
        let waiting = !account.approved && !account.blocked && !account.denied;
        let (dot, tag) = if account.blocked {
            (kit::pal::error(), Some(("blocked", kit::pal::error())))
        } else if !account.approved {
            (kit::pal::amber(), Some(("waiting", kit::pal::amber())))
        } else if standing == Standing::Quiet {
            (kit::pal::amber(), Some(("quiet", kit::pal::amber())))
        } else {
            (kit::pal::mint(), Some(("let in", kit::pal::mint())))
        };
        let name = account.name().to_owned();
        let order = (if waiting { 0 } else { 1 }, u64::MAX - seen.last.unwrap_or(0), name.to_lowercase());
        rows.push(Row { id: id.clone(), line: seen.words(now), name, tag, dot, standing, order });
    }
    for m in state.others() {
        let (standing, seen) = standing(&m.id);
        let (dot, tag, rank) = match standing {
            Standing::NotOn => (kit::pal::muted(), Some(("not on Banada", kit::pal::muted())), 2),
            Standing::Quiet => (kit::pal::amber(), Some(("quiet", kit::pal::amber())), 1),
            _ => (kit::pal::mint(), Some(("not signed in", kit::pal::mint())), 1),
        };
        let maybe = community_card::maybe_theirs(m, &state.all, community, friends);
        let line = match (standing, community.messaged.get(&m.id)) {
            (Standing::NotOn, _) if !maybe.is_empty() => format!("is the PC \"{}\" theirs?", maybe[0].1),
            (Standing::NotOn, Some(t)) => format!("message copied {}", usage::format_ago(*t, now)),
            (Standing::NotOn, None) => format!("@{}", m.username),
            _ => seen.words(now),
        };
        let order = (rank, u64::MAX - seen.last.unwrap_or(0), m.name.to_lowercase());
        rows.push(Row { id: m.id.clone(), name: m.name.clone(), line, tag, dot, standing, order });
    }
    rows.sort_by(|a, b| a.order.cmp(&b.order));
    rows
}

/// Who is on Banada and who isn't, to pick from.
pub fn list(ui: &mut egui::Ui, state: &mut AccountsUi, access: &Access, friends: &[Friend]) -> Option<Action> {
    if let Some(why) = &state.error {
        ui.label(RichText::new(format!("Can't show who signed in: {why}. Until it is fixed, nobody can sign in.")).color(kit::pal::error()));
        return None;
    }
    community_card::heading(ui, &state.community);
    let mut rows = rows(state, friends, usage::now_secs());
    if !state.community.data.members.is_empty() {
        let count = |s: Standing| rows.iter().filter(|r| r.standing == s).count();
        let not_on = count(Standing::NotOn);
        ui.label(
            RichText::new(format!("{} on Banada ({} gone quiet) · {not_on} not on it", rows.len() - not_on, count(Standing::Quiet)))
                .color(kit::pal::text_body()),
        );
        let all = [Filter::Everyone, Filter::NotOn, Filter::Quiet];
        let chosen = all.iter().position(|f| *f == state.community.filter).unwrap_or(0);
        if let Some(i) = kit::segmented(ui, ["Everyone", "Not on it", "Gone quiet"], chosen, [ACCENT; 3], true) {
            state.community.filter = all[i];
        }
        ui.add_space(6.0);
        rows.retain(|r| match state.community.filter {
            Filter::Everyone => true,
            Filter::NotOn => r.standing == Standing::NotOn,
            Filter::Quiet => r.standing == Standing::Quiet,
        });
    }
    if !state.selected.as_ref().is_some_and(|id| rows.iter().any(|r| &r.id == id)) {
        state.selected = rows.first().map(|r| r.id.clone());
    }
    for row in &rows {
        let chosen = state.selected.as_ref() == Some(&row.id);
        if layout::rail_row(ui, row.dot, &row.name, &row.line, row.tag, chosen).clicked() {
            state.selected = Some(row.id.clone());
        }
        neon::rule(ui);
    }
    let waiting = not_signed_in(&state.all, access, &state.labels);
    if !waiting.is_empty() {
        neon::fold(ui, "not-signed-in", "Not signed in yet", &waiting.len().to_string(), false, |ui| {
            ui.label(RichText::new(waiting.join(", ")).color(kit::pal::text_body()));
            neon::note(ui, "Their Banada still works as before, until signing in is needed (Setup page).");
        });
    }
    community_card::left_out(ui, &state.community).map(Action::Community)
}

/// Everything about the person picked in the list.
pub fn detail(ui: &mut egui::Ui, state: &mut AccountsUi, friends: &[Friend]) -> Option<Action> {
    if state.error.is_some() {
        return None;
    }
    let mut action = None;
    let now = usage::now_secs();
    let id = state.selected.clone()?;
    ui.spacing_mut().item_spacing.y = 8.0;
    let Some(account) = state.all.accounts.get(&id) else {
        let community = &mut state.community;
        let all = &state.all;
        return ui.push_id(&id, |ui| community_card::member_detail(ui, community, &id, all, friends)).inner.map(Action::Community);
    };
    let (standing, seen) = community_card::standing(&id, &state.all, &state.community.data, friends, now);
    let all = &state.all;
    let (portraits, mc_names, names) = (&mut state.portraits, &mut state.mc_names, &mut state.names);
    let (asking_for, minecraft, alike) = (&state.asking, state.minecraft.on, &state.alike);
    let community = &mut state.community;
    let typed = names.entry(id.clone()).or_insert_with(|| account.label.clone().unwrap_or_default());
    let asking = asking_for.as_ref() == Some(&id);
    ui.push_id(&id, |ui| {
        community_card::usage_line(ui, standing, &seen);
        if let Some(a) = person(ui, &id, account, all, friends, now, asking, typed, portraits, minecraft, mc_names, alike.contains(&id)) {
            action = Some(a);
        }
        // Only someone who is in the server and has gone quiet (or silent).
        if !account.blocked && matches!(standing, Standing::Quiet | Standing::Silent) {
            if let Some(a) = community_card::message(ui, community, &id, account.name(), standing, false) {
                action = Some(Action::Community(a));
            }
        }
    });
    action
}

/// What signing in means, and the Minecraft whitelist.
pub fn signing_in(ui: &mut egui::Ui, state: &AccountsUi) -> Option<Action> {
    let mut action = None;
    layout::card(ui, "Signing in", |_| (), |ui| {
        ui.add(egui::Label::new(RichText::new("Approving or blocking someone counts for all their PCs.").color(kit::pal::muted())).wrap())
            .on_hover_text(
                "Everyone who signed in with Discord. Whoever has the role you picked (Setup page) is approved without \
                 asking, for as long as they have it; approve anyone else here. \"Keep approved\" makes an approval \
                 yours, whatever their roles. Approval you remove stays removed until you approve them again.",
            );
        if let Some(a) = minecraft_switch(ui, &state.minecraft, state.minecraft_problem.as_deref()) {
            action = Some(a);
        }
    });
    action
}

/// The switch, and which server it is about.
fn minecraft_switch(ui: &mut egui::Ui, settings: &McSettings, problem: Option<&str>) -> Option<Action> {
    let mut action = None;
    ui.add_space(10.0);
    let folder = settings.server.as_ref().map(|p| p.display().to_string());
    ui.horizontal_wrapped(|ui| {
        let mut on = settings.on;
        if ui.add_enabled(folder.is_some(), egui::Checkbox::new(&mut on, "Whitelist friends on my Minecraft server")).changed() {
            action = Some(Action::Minecraft(on));
        }
        if outline_button(ui, "Choose server folder…", true) {
            action = Some(Action::ChooseServer);
        }
    });
    let words = match &folder {
        Some(folder) => format!(
            "{folder}. Friends with your chosen role, or whom you approve, are added once they save their Minecraft \
             name. Names you added by hand are never removed. Nothing proves a saved name is \
             theirs, so clear a wrong one. Their buddies are listed there too, for a mod to show. Turning this off leaves everyone on the whitelist. Keep Whitelist on in the \
             server's settings, or anyone can join."
        ),
        None => "Choose the folder your Minecraft server runs from first.".to_owned(),
    };
    ui.label(RichText::new(words).color(kit::pal::muted()));
    if let Some(problem) = problem {
        ui.label(RichText::new(problem).color(kit::pal::error()));
    }
    action
}

/// Their Minecraft name, and the owner's way to set or clear it.
fn minecraft_name(ui: &mut egui::Ui, id: &str, account: &Account, linked: Option<&str>, names: &mut McNames) -> Option<Action> {
    let mut action = None;
    let looking = names.asking.as_ref().is_some_and(|(who, _)| who == id);
    let free = names.asking.is_none();
    let typing = names.typing.as_ref().is_some_and(|(who, _)| who == id);
    let ((), (change, clear)) = kit::split_row(
        ui,
        |ui| {
            let words = match linked {
                Some(name) if account.may_play() => format!("Minecraft: {name}"),
                Some(name) if account.approved => format!("Minecraft: {name} · not whitelisted until you press Keep approved"),
                Some(name) => format!("Minecraft: {name} · not whitelisted"),
                None => "No Minecraft name yet".to_owned(),
            };
            ui.label(RichText::new(words).color(kit::pal::text_body()));
        },
        |ui| {
            let clear = linked.is_some() && kit::small_button(ui, "Clear name", !looking);
            let label = if linked.is_some() { "Change name" } else { "Set name" };
            (!typing && kit::small_button(ui, label, free), clear)
        },
    );
    if change {
        action = Some(Action::TypeName(id.to_owned()));
    }
    if clear {
        action = Some(Action::ClearName(id.to_owned()));
    }
    if let Some((_, text)) = names.typing.as_mut().filter(|(who, _)| who == id) {
        // Right to left, so the box takes what the buttons leave.
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 40.0), Layout::right_to_left(Align::Center), |ui| {
            let ready = free && !text.trim().is_empty();
            if outline_button(ui, "Cancel", free) {
                action = Some(Action::CancelName);
            }
            let mut link = outline_button(ui, "Link name", ready);
            let field = text_field_hint(ui, text, free, "Their Minecraft name");
            link |= ready && field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if link {
                action = Some(Action::SetName(id.to_owned(), text.trim().to_owned()));
            }
        });
    }
    if looking {
        ui.label(RichText::new("Asking Mojang…").color(kit::pal::muted()));
    } else if let Some((_, why)) = names.failed.as_ref().filter(|(who, _)| who == id) {
        ui.label(RichText::new(why).color(kit::pal::error()));
    }
    action
}

/// How an approved account got in.
fn approved_words(account: &Account) -> String {
    match account.approved_by {
        Some(ApprovedBy::Role) => format!("approved: {}", account.approved_role.as_deref().unwrap_or("their role")),
        Some(ApprovedBy::Membership) => "approved earlier, as a server member".to_owned(),
        _ => "approved by you".to_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
fn person(
    ui: &mut egui::Ui,
    id: &str,
    account: &Account,
    all: &Accounts,
    friends: &[Friend],
    now: u64,
    asking: bool,
    typed: &mut String,
    portraits: &mut Portraits,
    minecraft: bool,
    mc_names: &mut McNames,
    same_name: bool,
) -> Option<Action> {
    let mut action = None;
    let who = || id.to_owned();
    ui.horizontal(|ui| {
        let avatar = all.me(id, None).and_then(|me| me.avatar);
        portraits.show(ui, avatar.as_deref(), &account.discord_name, 40.0);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(account.name()).font(bold(17.0)).color(kit::pal::text()));
                if account.blocked {
                    kit::badge(ui, "blocked", Tone::Error);
                } else if account.approved {
                    kit::badge(ui, &approved_words(account), Tone::Ok);
                } else if account.denied {
                    kit::badge(ui, "approval removed", Tone::Warn);
                } else {
                    kit::badge(ui, "waiting", Tone::Warn);
                }
                match account.member {
                    Some(true) => kit::badge(ui, "in your server", Tone::Accent),
                    Some(false) => kit::badge(ui, "not in your server", Tone::Neutral),
                    None => kit::badge(ui, "server: can't tell", Tone::Neutral),
                };
                help::name_notes(ui, &help::SignedIn { unnamed: account.label.is_none(), same_name, ..Default::default() });
            });
            let known_as = if account.username.is_empty() || account.username == account.discord_name {
                account.discord_name.clone()
            } else {
                format!("{} (@{})", account.discord_name, account.username)
            };
            ui.label(RichText::new(format!("{known_as} on Discord")).color(kit::pal::muted()));
        });
    });
    let linked = account.minecraft.as_ref().and_then(|m| m.name.as_deref());
    if minecraft || linked.is_some() {
        if let Some(a) = minecraft_name(ui, id, account, linked, mc_names) {
            action = Some(a);
        }
    }
    for pc in &account.devices {
        let (signed_in, its_buddy) = (all.has_session(pc, now), account.buddy_seed == *pc);
        let ((), (out, buddy)) = kit::split_row(
            ui,
            |ui| {
                let mut words = pc_words(pc, friends, now);
                words.push_str(if signed_in { " · signed in" } else { " · signed out" });
                ui.label(RichText::new(words).color(kit::pal::text_body()));
            },
            |ui| {
                let out = signed_in && kit::small_button(ui, "Sign out", true);
                let more = account.devices.len() > 1;
                let buddy = more && !its_buddy && kit::small_button(ui, "Use this PC's buddy", true);
                if more && its_buddy {
                    ui.label(RichText::new("their buddy").color(kit::pal::muted()));
                }
                (out, buddy)
            },
        );
        if out {
            action = Some(Action::SignOut(who(), pc.clone()));
        }
        if buddy {
            action = Some(Action::BuddyOf(who(), pc.clone()));
        }
    }
    if asking {
        ui.label(RichText::new(format!("Block {}?", account.name())).font(bold(16.0)).color(kit::pal::error()));
        ui.label(
            RichText::new("The site refuses all their PCs everything, and they can't sign in on another one with this Discord account.").color(kit::pal::text_body()),
        );
        ui.horizontal(|ui| {
            if outline_button(ui, "Block them", true) {
                action = Some(Action::Block(who(), true));
            }
            if outline_button(ui, "Cancel", true) {
                action = Some(Action::CancelBlock);
            }
        });
    }
    ui.add_space(4.0);
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 40.0), Layout::right_to_left(Align::Center), |ui| {
        if outline_button(ui, "Save name", true) {
            action = Some(Action::Rename(who(), typed.clone()));
        }
        text_field_hint(ui, typed, true, "Your name for them (empty: their Discord name)");
    });
    ui.horizontal_wrapped(|ui| {
        if account.blocked {
            if outline_button(ui, "Unblock", true) {
                action = Some(Action::Block(who(), false));
            }
        } else {
            let theirs = account.approved && account.approved_by != Some(ApprovedBy::Owner);
            if (!account.approved && primary_button(ui, "Approve", true)) || (theirs && primary_button(ui, "Keep approved", true)) {
                action = Some(Action::Approve(who()));
            }
            if account.approved && outline_button(ui, "Remove approval", true) {
                action = Some(Action::Unapprove(who()));
            }
            if outline_button(ui, "Block", !asking) {
                action = Some(Action::AskBlock(who()));
            }
        }
    });
    action
}

/// Do it. True when the page should be read again.
pub fn apply(app: &mut App, action: Action) -> bool {
    match &action {
        Action::AskBlock(id) => {
            app.accounts.asking = Some(id.clone());
            return false;
        }
        Action::CancelBlock => {
            app.accounts.asking = None;
            return false;
        }
        Action::Community(a) => return community_card::apply(app, a),
        Action::TypeName(id) => {
            let linked = app.accounts.all.accounts.get(id).and_then(|a| a.minecraft.as_ref()).and_then(|m| m.name.clone());
            app.accounts.mc_names.typing = Some((id.clone(), linked.unwrap_or_default()));
            app.accounts.mc_names.failed = None;
            return false;
        }
        Action::CancelName => {
            app.accounts.mc_names.typing = None;
            app.accounts.mc_names.failed = None;
            return false;
        }
        _ => {}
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
        Action::AskBlock(_) | Action::CancelBlock | Action::Minecraft(_) | Action::ChooseServer => return false,
        Action::TypeName(_) | Action::CancelName | Action::SetName(..) | Action::Community(_) => return false,
    };
    app.accounts.asking = None;
    if let Action::Rename(id, _) = &action {
        app.accounts.names.remove(id);
        // The PCs' cards show it too.
        app.usage_names.clear();
    }
    app.status = Some(match result {
        Ok(()) => (done.to_owned(), false),
        Err(e) => (format!("That didn't work: {e}"), true),
    });
    true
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
            app.accounts.mc_names.typing = None;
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

#[cfg(test)]
mod tests {
    use super::*;
    use banada_admin::accounts::{heard, sign_in, ChosenRole, Heard, Profile};

    /// The page's three columns, one under the other.
    fn draw(ui: &mut egui::Ui, state: &mut AccountsUi, access: &Access, friends: &[Friend]) -> Option<Action> {
        let listed = list(ui, state, access, friends);
        let detail = detail(ui, state, friends);
        listed.or(detail).or(signing_in(ui, state))
    }

    /// Draw the card without a window; `press` clicks that button.
    fn show(state: &mut AccountsUi, access: &Access, press: Option<&str>) -> (Vec<String>, Option<Action>) {
        let ctx = egui::Context::default();
        crate::theme::setup(&ctx);
        let mut action = None;
        let mut texts = Vec::new();
        let mut frame = |events: Vec<egui::Event>, texts: &mut Vec<(String, egui::Rect)>| {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 1200.0));
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| action = draw(ui, state, access, &[]).or(action.take()));
            out.textures_delta.clear();
            texts.clear();
            for s in &out.shapes {
                collect(&s.shape, texts);
            }
        };
        for _ in 0..3 {
            frame(vec![], &mut texts);
        }
        if let Some(label) = press {
            let at = texts.iter().find(|(t, _)| t.eq_ignore_ascii_case(label)).unwrap_or_else(|| panic!("no {label:?} in {texts:?}")).1.center();
            frame(vec![egui::Event::PointerMoved(at)], &mut texts);
            for pressed in [true, false] {
                let event = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
                frame(vec![event], &mut texts);
            }
        }
        (texts.into_iter().map(|(t, _)| t.to_lowercase()).collect(), action)
    }

    fn collect(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.visual_bounding_rect())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
            _ => {}
        }
    }

    #[test]
    fn people_are_let_in_and_blocked_after_a_question() {
        let dir = std::env::temp_dir().join(format!("banada-accounts-card-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (desk, other) = ("a".repeat(32), "b".repeat(32));
        let sam = Profile { id: "1000001".into(), username: "sam".into(), global_name: Some("Sammy".into()), avatar: None };
        sign_in(&dir, &desk, &sam, Some(&Heard { member: false, role: None, has_role: None }), None, usage::now_secs()).unwrap();
        let mut access = Access::default();
        access.set_approved(&other, true).unwrap();
        let mut state = AccountsUi { all: Accounts::read(&dir).unwrap(), ..AccountsUi::default() };
        assert_eq!((state.owner_of(&desk), state.seed_of(&desk), state.owner_of(&other)), (Some("1000001"), Some(desk.as_str()), None));

        let (texts, _) = show(&mut state, &access, None);
        let has = |words: &str| texts.iter().any(|t| t.contains(words));
        assert!(has("sammy (@sam) on discord") && has("waiting") && has("not in your server"), "{texts:?}");
        assert!(has("not signed in yet") && has("signed in"));
        assert!(has("not named by you") && !has(help::SAME_NAME));
        state.alike.insert("1000001".to_owned());
        assert!(show(&mut state, &access, None).0.iter().any(|t| t.contains(help::SAME_NAME)));
        state.alike.clear();
        let sam = "1000001".to_owned();
        assert_eq!(show(&mut state, &access, Some("Approve")).1, Some(Action::Approve(sam.clone())));
        assert_eq!(show(&mut state, &access, Some("Sign out")).1, Some(Action::SignOut(sam.clone(), desk)));
        // Approved by the role: said so, and can be made the owner's own.
        let role = ChosenRole { id: "900".into(), name: "the boys".into() };
        heard(&dir, &sam, &Heard { member: true, role: Some(role), has_role: Some(true) }, usage::now_secs()).unwrap();
        state.all = Accounts::read(&dir).unwrap();
        assert!(show(&mut state, &access, None).0.iter().any(|t| t.contains("approved: the boys")));
        assert_eq!(show(&mut state, &access, Some("Keep approved")).1, Some(Action::Approve(sam.clone())));
        // As is one from the earlier rule.
        state.all.accounts.get_mut(&sam).unwrap().approved_by = Some(ApprovedBy::Membership);
        assert!(show(&mut state, &access, None).0.iter().any(|t| t.contains("approved earlier, as a server member")));
        assert_eq!(show(&mut state, &access, Some("Keep approved")).1, Some(Action::Approve(sam.clone())));
        // Once approved, the approval can be taken back.
        accounts::approve(&dir, &sam).unwrap();
        state.all = Accounts::read(&dir).unwrap();
        let texts = show(&mut state, &access, None).0;
        assert!(texts.iter().any(|t| t.contains("approved by you")) && !texts.iter().any(|t| t.contains("keep approved") && t.len() < 20));
        assert_eq!(show(&mut state, &access, Some("Remove approval")).1, Some(Action::Unapprove(sam.clone())));
        accounts::unapprove(&dir, &sam).unwrap();
        state.all = Accounts::read(&dir).unwrap();
        assert!(show(&mut state, &access, None).0.iter().any(|t| t.contains("approval removed")));
        assert_eq!(show(&mut state, &access, Some("Block")).1, Some(Action::AskBlock(sam.clone())));
        state.asking = Some(sam.clone());
        assert_eq!(show(&mut state, &access, Some("Block them")).1, Some(Action::Block(sam.clone(), true)));
        // The owner sets their Minecraft name, once the switch is on.
        state.asking = None;
        state.minecraft.on = true;
        assert_eq!(show(&mut state, &access, Some("Set name")).1, Some(Action::TypeName(sam.clone())));
        state.mc_names.typing = Some((sam.clone(), " Steve ".to_owned()));
        assert_eq!(show(&mut state, &access, Some("Link name")).1, Some(Action::SetName(sam.clone(), "Steve".to_owned())));
        assert_eq!(show(&mut state, &access, Some("Cancel")).1, Some(Action::CancelName));
        state.mc_names.failed = Some((sam, "No Minecraft account is called Steve.".to_owned()));
        assert!(show(&mut state, &access, None).0.iter().any(|t| t.contains("no minecraft account is called")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_server_is_listed_with_who_is_not_on_banada() {
        let mut state = AccountsUi::default();
        state.community.data.members = vec![Member { id: "100007".into(), username: "robin".into(), name: "Robin".into(), joined: 1_766_210_160 }];
        let access = Access::default();
        let (texts, _) = show(&mut state, &access, None);
        let has = |words: &str| texts.iter().any(|t| t.contains(words));
        assert!(has("0 on banada") && has("1 not on it") && has("robin") && has("@robin on discord"), "{texts:?}");
        assert!(has("in your server since december 2025"), "{texts:?}");
        let id = "100007".to_owned();
        assert_eq!(state.people(), 1);
        let sent = show(&mut state, &access, Some("Copy and open Discord")).1;
        assert_eq!(sent, Some(Action::Community(community_card::Action::Messaged(id.clone()))));
        assert_eq!(show(&mut state, &access, Some("Leave them out of this list")).1, Some(Action::Community(community_card::Action::LeaveOut(id.clone(), true))));
        state.community.data.left_out.insert(id);
        assert_eq!(state.people(), 0);
    }
}
