//! What Friends knows about everyone in the owner's Discord server:
//! who is on Banada, how much, who isn't, and a message for him to send
//! himself. Banada Admin sends nothing: it copies the words and opens their
//! Discord profile.

use std::{
    collections::BTreeSet,
    sync::mpsc,
    time::Duration,
};

use banada_admin::{
    accounts::Accounts,
    community::{looks_like, Community, Member, QUIET_AFTER_SECS},
    discord,
    usage::{self, Friend},
};
use banada_ui as kit;
use eframe::egui;

use crate::{app::App, server_page::DOWNLOAD_PAGE};

/// The bot isn't asked again sooner than this.
const ASK_EVERY_SECS: u64 = 60;

#[derive(Default)]
pub struct CommunityUi {
    pub data: Community,
    /// Why the list couldn't be had.
    pub problem: Option<String>,
    /// The bot's answer to come.
    pub asking: Option<mpsc::Receiver<Result<Vec<Member>, String>>>,
    asked: u64,
}

/// What was pressed here. The first is always whose (their Discord id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// The words were copied for them.
    Messaged(String),
    LeaveOut(String, bool),
    /// That PC is theirs.
    Link(String, String),
    Unlink(String),
}

/// How someone stands with Banada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Active,
    Quiet,
    /// Signed in, but their app never wrote a line (or they asked it not to).
    Silent,
    NotOn,
}

/// What their PCs did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Seen {
    pub last: Option<u64>,
    pub visits: u64,
    pub days: usize,
}

pub fn seen<'a>(pcs: impl IntoIterator<Item = &'a String>, friends: &[Friend]) -> Seen {
    let (mut all, mut days) = (Seen::default(), BTreeSet::<u64>::new());
    for pc in pcs {
        let Some(f) = friends.iter().find(|f| f.id.as_ref() == Some(pc)) else { continue };
        all.last = all.last.max(Some(f.last_seen));
        all.visits += f.sittings;
        days.extend(&f.days);
    }
    all.days = days.len();
    all
}

/// The PCs that are theirs: signed in on, or linked by the owner.
pub fn pcs_of(id: &str, accounts: &Accounts, community: &Community) -> BTreeSet<String> {
    let signed = accounts.accounts.get(id).into_iter().flat_map(|a| a.devices.iter().cloned());
    let linked = community.pcs.get(id).into_iter().flatten().filter(|pc| accounts.of_device(pc).is_none()).cloned();
    signed.chain(linked).collect()
}

pub fn standing(id: &str, accounts: &Accounts, community: &Community, friends: &[Friend], now: u64) -> (Standing, Seen) {
    let pcs = pcs_of(id, accounts, community);
    let seen = seen(&pcs, friends);
    let standing = match seen.last {
        Some(t) if now.saturating_sub(t) >= QUIET_AFTER_SECS => Standing::Quiet,
        Some(_) => Standing::Active,
        None if pcs.is_empty() && !accounts.accounts.contains_key(id) => Standing::NotOn,
        None => Standing::Silent,
    };
    (standing, seen)
}

impl Seen {
    /// "seen 2 h ago · 12 visits on 8 days".
    pub fn words(&self, now: u64) -> String {
        match self.last {
            Some(t) => format!(
                "seen {} · {} on {}",
                usage::format_ago(t, now),
                kit::format::plural(self.visits as usize, "visit"),
                kit::format::plural(self.days, "day")
            ),
            None => "nothing logged yet".to_owned(),
        }
    }
}

/// Read what is kept, and ask the bot for the list again (not too often).
pub fn load(app: &mut App) {
    let Some(ws) = &app.ws else { return };
    let usage_dir = usage::dir_for_site(&ws.site());
    let ui = &mut app.accounts.community;
    ui.data = Community::load(&usage_dir);
    let link = discord::load(&ws.root);
    let now = usage::now_secs();
    if !link.is_set_up() {
        ui.problem = Some("Connect the Discord bot on the Bot page to see everyone in your server.".to_owned());
    } else if ui.asking.is_none() && now.saturating_sub(ui.asked) >= ASK_EVERY_SECS {
        let (tx, rx) = mpsc::channel();
        ui.asking = Some(rx);
        ui.asked = now;
        std::thread::spawn(move || {
            let _ = tx.send(link.members());
        });
    }
}

/// Runs every frame: take the bot's answer when it is there.
pub fn tick(app: &mut App, ctx: &egui::Context) {
    let Some(rx) = &app.accounts.community.asking else { return };
    let answer = match rx.try_recv() {
        Ok(answer) => answer,
        Err(mpsc::TryRecvError::Empty) => return ctx.request_repaint_after(Duration::from_millis(200)),
        Err(mpsc::TryRecvError::Disconnected) => Err("Couldn't ask the Discord bot.".to_owned()),
    };
    let dir = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site()));
    let ui = &mut app.accounts.community;
    ui.asking = None;
    match (answer, dir) {
        (Ok(members), Some(dir)) => {
            ui.data = Community::load(&dir);
            ui.data.heard(members, usage::now_secs());
            ui.problem = ui.data.save(&dir).err().map(|e| format!("Couldn't keep the member list: {e}"));
        }
        (Err(why), _) => ui.problem = Some(why),
        (Ok(_), None) => {}
    }
}

/// Do it. True when the page should be read again.
pub fn apply(app: &mut App, action: &Action) -> bool {
    let Some(dir) = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site())) else { return false };
    let mut data = Community::load(&dir);
    match action {
        Action::Messaged(id) => {
            data.messaged.insert(id.clone(), usage::now_secs());
        }
        Action::LeaveOut(id, true) => {
            data.left_out.insert(id.clone());
        }
        Action::LeaveOut(id, false) => {
            data.left_out.remove(id);
        }
        Action::Link(id, pc) => data.link(id, pc),
        Action::Unlink(id) => data.unlink(id),
    }
    let saved = data.save(&dir);
    app.accounts.community.data = data;
    app.status = Some(match (saved, action) {
        (Ok(()), Action::Messaged(_)) => ("Copied. Paste it to them in Discord and press Enter there.".to_owned(), false),
        (Ok(()), _) => ("Saved.".to_owned(), false),
        (Err(e), _) => (format!("That didn't work: {e}"), true),
    });
    true
}

/// What can be written to them: (button, words).
pub fn starters(name: &str, standing: Standing) -> [(&'static str, String); 2] {
    match standing {
        Standing::NotOn => [
            (
                "Invite",
                format!(
                    "Hey {name}, you sure you don't want to try Banada? It's the app I made for us. Download it here: {DOWNLOAD_PAGE}\n\
                     If Windows says it protected your PC, click More info, then Run anyway."
                ),
            ),
            ("Ask why", format!("Hey {name}, I noticed you haven't tried Banada yet. Anything putting you off?")),
        ],
        _ => [
            ("Ask why", format!("Hey {name}, I haven't seen you on Banada in a while. Anything bugging you about it?")),
            ("Nudge", format!("Hey {name}, there's new stuff on Banada if you want to have a look.")),
        ],
    }
}

/// Their profile in the Discord app (on Windows), else on the web.
pub fn open_profile(ctx: &egui::Context, id: &str) {
    if !id.bytes().all(|b| b.is_ascii_digit()) {
        return;
    }
    if cfg!(windows) {
        let _ = std::process::Command::new("rundll32.exe").arg("url.dll,FileProtocolHandler").arg(format!("discord://-/users/{id}")).spawn();
    } else {
        ctx.open_url(egui::OpenUrl::new_tab(format!("https://discord.com/users/{id}")));
    }
}

/// PCs nobody signed in on and nobody was linked to, with the owner's names.
pub fn free_pcs<'a>(accounts: &Accounts, community: &Community, friends: &'a [Friend]) -> Vec<(&'a String, &'a str)> {
    let taken: BTreeSet<&String> = community.pcs.values().flatten().collect();
    friends
        .iter()
        .filter_map(|f| Some((f.id.as_ref()?, f.name.as_deref()?)))
        .filter(|(id, _)| accounts.of_device(id).is_none() && !taken.contains(id))
        .collect()
}

/// The owner's names for PCs that may be theirs.
pub fn maybe_theirs<'a>(m: &Member, accounts: &Accounts, community: &Community, friends: &'a [Friend]) -> Vec<(&'a String, &'a str)> {
    free_pcs(accounts, community, friends).into_iter().filter(|(_, label)| looks_like(label, m)).collect()
}

pub fn joined_words(t: u64) -> String {
    let (y, m, _) = usage::civil_date(t);
    let month = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    format!("{} {y}", month[(m as usize).clamp(1, 12) - 1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_admin::accounts::{sign_in, Profile};

    #[test]
    fn people_stand_by_what_their_pcs_did() {
        let dir = std::env::temp_dir().join(format!("banada-community-card-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (desk, old, lap) = ("a".repeat(32), "b".repeat(32), "c".repeat(32));
        let profile = |id: &str| Profile { id: id.into(), username: format!("u{id}"), global_name: None, avatar: None };
        let now = usage::now_secs();
        sign_in(&dir, &desk, &profile("100001"), None, None, now).unwrap();
        sign_in(&dir, &old, &profile("100002"), None, None, now).unwrap();
        let accounts = Accounts::read(&dir).unwrap();
        let pc = |id: &String, ago: u64| Friend {
            id: Some(id.clone()),
            name: Some("Lee".into()),
            last_seen: now - ago,
            sittings: 3,
            days: [1, 2].into(),
            ..Friend::default()
        };
        let friends = [pc(&desk, 60), pc(&old, QUIET_AFTER_SECS + 60), pc(&lap, 60)];
        let mut community = Community::default();
        let of = |id: &str, c: &Community| standing(id, &accounts, c, &friends, now).0;
        assert_eq!(of("100001", &community), Standing::Active);
        assert_eq!(of("100002", &community), Standing::Quiet);
        assert_eq!(of("100003", &community), Standing::NotOn);
        assert_eq!(free_pcs(&accounts, &community, &friends), vec![(&lap, "Lee")]);
        community.link("100003", &lap);
        assert_eq!(of("100003", &community), Standing::Active);
        assert!(free_pcs(&accounts, &community, &friends).is_empty());
        assert_eq!(standing("100001", &accounts, &community, &[], now).0, Standing::Silent);
        let both = seen([&desk, &old], &friends);
        assert_eq!((both.visits, both.days, both.last), (6, 2, Some(now - 60)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
