//! The part of Friends > People about everyone in the owner's Discord server:
//! who is on Banada, how much, who isn't, and a message for him to send
//! himself. Banada Admin sends nothing: it copies the words and opens their
//! Discord profile.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::mpsc,
    time::Duration,
};

use banada_admin::{
    accounts::Accounts,
    community::{looks_like, Community, Member, QUIET_AFTER_SECS},
    discord,
    usage::{self, Friend},
};
use banada_ui::{self as kit, neon};
use eframe::egui::{self, RichText};

use crate::{app::App, server_page::DOWNLOAD_PAGE, theme::*};

/// The bot isn't asked again sooner than this.
const ASK_EVERY_SECS: u64 = 60;

#[derive(Default)]
pub struct CommunityUi {
    pub data: Community,
    /// Why the list couldn't be had.
    problem: Option<String>,
    /// The bot's answer to come.
    asking: Option<mpsc::Receiver<Result<Vec<Member>, String>>>,
    asked: u64,
    /// Which people the list shows.
    pub filter: Filter,
    /// Messages being written, by Discord id.
    drafts: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    Everyone,
    NotOn,
    Quiet,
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

/// How the list stands, and why it may be old.
pub fn heading(ui: &mut egui::Ui, state: &CommunityUi) {
    if let Some(why) = &state.problem {
        neon::note(ui, why);
        if state.data.fetched > 0 {
            neon::note(ui, &format!("Showing the member list from {}.", usage::format_ago(state.data.fetched, usage::now_secs())));
        }
    } else if state.asking.is_some() && state.data.members.is_empty() {
        neon::note(ui, "Asking the Discord bot who is in your server…");
    }
}

/// What can be written to them: (button, words).
fn starters(name: &str, standing: Standing) -> [(&'static str, String); 2] {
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
fn open_profile(ui: &egui::Ui, id: &str) {
    if !id.bytes().all(|b| b.is_ascii_digit()) {
        return;
    }
    if cfg!(windows) {
        let _ = std::process::Command::new("rundll32.exe").arg("url.dll,FileProtocolHandler").arg(format!("discord://-/users/{id}")).spawn();
    } else {
        ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://discord.com/users/{id}")));
    }
}

/// The words for this person, to change as he likes, and the button.
pub fn message(ui: &mut egui::Ui, state: &mut CommunityUi, id: &str, name: &str, standing: Standing, main: bool) -> Option<Action> {
    let mut action = None;
    let starters = starters(name, standing);
    let draft = state.drafts.entry(id.to_owned()).or_insert_with(|| starters[0].1.clone());
    ui.add_space(8.0);
    kit::mono_label(ui, "Write to them", 11.0, ACCENT, 0.2);
    ui.horizontal(|ui| {
        for (label, words) in &starters {
            if kit::small_button(ui, label, true) {
                *draft = words.clone();
            }
        }
    });
    ui.add(egui::TextEdit::multiline(draft).desired_rows(4).desired_width(f32::INFINITY));
    ui.horizontal_wrapped(|ui| {
        let ready = !draft.trim().is_empty();
        let label = "Copy and open Discord";
        let pressed = if main { primary_button(ui, label, ready) } else { outline_button(ui, label, ready) };
        if pressed {
            ui.ctx().copy_text(draft.trim().to_owned());
            open_profile(ui, id);
            action = Some(Action::Messaged(id.to_owned()));
        }
        if let Some(t) = state.data.messaged.get(id) {
            ui.label(RichText::new(format!("Last copied {}.", usage::format_ago(*t, usage::now_secs()))).color(kit::pal::muted()));
        }
    });
    action
}

/// PCs nobody signed in on and nobody was linked to, with the owner's names.
fn free_pcs<'a>(accounts: &Accounts, community: &Community, friends: &'a [Friend]) -> Vec<(&'a String, &'a str)> {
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

/// Somebody in the server who never signed in.
pub fn member_detail(ui: &mut egui::Ui, state: &mut CommunityUi, id: &str, accounts: &Accounts, friends: &[Friend]) -> Option<Action> {
    let m = state.data.member(id)?.clone();
    let now = usage::now_secs();
    let (standing, seen) = standing(id, accounts, &state.data, friends, now);
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&m.name).font(bold(17.0)).color(kit::pal::text()));
        match standing {
            Standing::NotOn => kit::badge(ui, "not on Banada", kit::Tone::Neutral),
            _ => kit::badge(ui, "not signed in", kit::Tone::Warn),
        };
    });
    let joined = if m.joined > 0 { format!(" · in your server since {}", joined_words(m.joined)) } else { String::new() };
    ui.label(RichText::new(format!("@{} on Discord{joined}", m.username)).color(kit::pal::muted()));
    let linked = state.data.pcs.get(id).is_some_and(|p| !p.is_empty());
    if linked {
        ui.label(RichText::new(seen.words(now)).color(kit::pal::text_body()));
        if kit::link(ui, "That isn't their PC", ACCENT, true) {
            action = Some(Action::Unlink(id.to_owned()));
        }
    } else {
        let free = free_pcs(accounts, &state.data, friends);
        for (pc, label) in maybe_theirs(&m, accounts, &state.data, friends) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("The PC you named \"{label}\" may be theirs.")).color(kit::pal::amber()));
                if kit::small_button(ui, "Yes, it's theirs", true) {
                    action = Some(Action::Link(id.to_owned(), pc.clone()));
                }
            });
        }
        if !free.is_empty() {
            egui::ComboBox::from_id_salt(("their-pc", id)).selected_text("Pick their PC…").width(200.0).show_ui(ui, |ui| {
                for (pc, label) in &free {
                    if ui.selectable_label(false, *label).clicked() {
                        action = Some(Action::Link(id.to_owned(), (*pc).clone()));
                    }
                }
            });
        }
    }
    let words = if standing == Standing::Active { None } else { message(ui, state, id, &m.name, standing, true) };
    ui.add_space(8.0);
    if kit::link(ui, "Leave them out of this list", ACCENT, true) {
        action = Some(Action::LeaveOut(id.to_owned(), true));
    }
    action.or(words)
}

fn joined_words(t: u64) -> String {
    let (y, m, _) = usage::civil_date(t);
    let month = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    format!("{} {y}", month[(m as usize).clamp(1, 12) - 1])
}

/// The people he left out, to bring back.
pub fn left_out(ui: &mut egui::Ui, state: &CommunityUi) -> Option<Action> {
    let mut action = None;
    let gone: Vec<&Member> = state.data.members.iter().filter(|m| state.data.left_out.contains(&m.id)).collect();
    if gone.is_empty() {
        return None;
    }
    neon::fold(ui, "left-out", "Left out", &gone.len().to_string(), false, |ui| {
        for m in gone {
            let ((), back) = kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new(&m.name).color(kit::pal::text_body()));
                },
                |ui| kit::small_button(ui, "Bring back", true),
            );
            if back {
                action = Some(Action::LeaveOut(m.id.clone(), false));
            }
        }
    });
    action
}

/// How much someone who signed in uses it.
pub fn usage_line(ui: &mut egui::Ui, standing: Standing, seen: &Seen) {
    let color = if standing == Standing::Quiet { kit::pal::amber() } else { kit::pal::text_body() };
    ui.label(RichText::new(seen.words(usage::now_secs())).color(color));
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
