//! "Needs you": one row for each thing that waits for the owner.

use banada_admin::desk::{State as ItemState, What};
use banada_ui::{
    buddy::Dressed,
    panes::{self, Btn, Cta, Page, Size},
    sticker::Sticker,
};
use eframe::egui::{self, Color32};

use super::{friends, popups::Pop, release, server, Press, SITE};
use crate::{
    app::{App, Screen},
    health_page,
    pages::{friends::{FriendsTab, Key}, setup::SetupTab, Tab},
    release_run::State,
    server_page::Change,
    worker::Tunnel,
};

/// The newest of what waits in the Inbox that gets a row of its own.
const INBOX_ROWS: usize = 3;

enum Pic {
    Thing(Sticker),
    Buddy(Box<Dressed>),
}

struct Button {
    words: &'static str,
    /// What a screen reader calls it: unlike the words, only this one.
    name: String,
    /// `None`: the page's one coral button.
    look: Option<Color32>,
    on: bool,
    press: Press,
}

struct Need {
    pic: Pic,
    name: String,
    sub: String,
    buttons: Vec<Button>,
}

fn button(words: &'static str, about: &str, look: Color32, press: Press) -> Button {
    Button { words, name: format!("{words}: {about}"), look: Some(look), on: true, press }
}

/// A row that only leads somewhere.
fn look(pic: Sticker, name: impl Into<String>, sub: impl Into<String>, press: Press) -> Need {
    let name = name.into();
    let buttons = vec![button("Look", &name, panes::EDGE, press)];
    Need { pic: Pic::Thing(pic), name, sub: sub.into(), buttons }
}

fn picture(app: &App, pcs: &[String], or: Sticker) -> Pic {
    let person = app.today.people.iter().find(|p| p.pcs.iter().any(|pc| pcs.contains(pc)));
    person.and_then(|p| p.buddy).map_or(Pic::Thing(or), |d| Pic::Buddy(Box::new(d)))
}

fn plural(n: usize, what: &str) -> String {
    banada_ui::plural(n, what)
}

fn help(app: &App, needs: &mut Vec<Need>) {
    let mut first = true;
    for asking in app.help.asking() {
        let pic = picture(app, std::slice::from_ref(&asking.pc), Sticker::Mailbox);
        let mut buttons = Vec::new();
        match asking.connect {
            // A new request asks in a pop-up, which says what Connect does.
            Some(("Connect", _, on)) => {
                buttons.push(Button {
                    words: "Connect",
                    name: format!("Connect: {}", asking.name),
                    look: (!std::mem::take(&mut first)).then_some(panes::CO),
                    on,
                    press: Press::Pop(Pop::Help(asking.pc.clone())),
                });
            }
            connect => {
                if let Some((words, todo, on)) = connect {
                    buttons.push(Button { on, ..button(words, &asking.name, panes::CY, Press::Help(Box::new(todo))) });
                }
                let (words, todo, on) = asking.remove;
                buttons.push(Button { on, ..button(words, &asking.name, panes::EDGE, Press::Help(Box::new(todo))) });
            }
        }
        let sub = if asking.bad { "RustDesk didn\u{2019}t open. Try again." } else { "" };
        needs.push(Need { pic, name: asking.words, sub: sub.to_owned(), buttons });
    }
}

fn doors(app: &App, needs: &mut Vec<Need>) {
    // The same people the Friends tabs count and Who gets in lists.
    let mut pcs = 0;
    for person in crate::pages::friends::waiting(app) {
        let (line, press) = match &person.key {
            Key::Account(id) => (asked_as(app, id), Press::Approve(id.clone())),
            Key::Member(_) => ("In your Discord server, not signed in".to_owned(), Press::LetIn(person.asking.clone())),
            // PCs nobody signed in on are named and let in on Friends.
            Key::Pc(_) => {
                pcs += 1;
                continue;
            }
        };
        needs.push(Need {
            pic: picture(app, &person.pcs, Sticker::Gate),
            name: format!("{} wants to come in", person.name),
            sub: line,
            buttons: vec![button("Let in", &person.name, panes::MI, press)],
        });
    }
    if pcs > 0 {
        let name = format!("{} waiting to be approved", plural(pcs, "PC"));
        let sub = if pcs == 1 { "Nobody is signed in on it" } else { "Nobody is signed in on them" };
        needs.push(look(Sticker::Gate, name, sub, friends(FriendsTab::Door)));
    }
}

/// How an account that asks is known on Discord.
fn asked_as(app: &App, id: &str) -> String {
    let Some(a) = app.accounts.all.accounts.get(id) else { return String::new() };
    let handle = if a.username.is_empty() { String::new() } else { format!("@{}", a.username) };
    match a.member {
        Some(true) if !handle.is_empty() => format!("{handle}, in your Discord server"),
        Some(false) if !handle.is_empty() => format!("{handle}, not in your Discord server"),
        _ => handle,
    }
}

fn inbox(app: &App, needs: &mut Vec<Need>) {
    let open: Vec<_> = app.inbox.items.iter().filter(|i| i.state == ItemState::Open).collect();
    for item in open.iter().take(INBOX_ROWS) {
        let (name, sub) = match &item.what {
            What::Report { note, .. } => (format!("{} sent a report", item.who), note.clone().unwrap_or_default()),
            What::Failed { outcome, .. } => (format!("An install failed for {}", item.who), outcome.error.clone().unwrap_or_default()),
        };
        let pic = picture(app, item.id.as_slice(), Sticker::Mailbox);
        let buttons = vec![button("Look", &name, panes::EDGE, friends(FriendsTab::Inbox))];
        needs.push(Need { pic, name, sub: sub.lines().next().unwrap_or_default().to_owned(), buttons });
    }
    if open.len() > INBOX_ROWS {
        let name = format!("{} more in the inbox", open.len() - INBOX_ROWS);
        needs.push(look(Sticker::Mailbox, name, "", friends(FriendsTab::Inbox)));
    }
    if app.inbox.files.unseen() {
        needs.push(look(Sticker::Mailbox, "A friend sent you new files", "", friends(FriendsTab::Inbox)));
    }
}

fn releases(app: &App, needs: &mut Vec<Need>) {
    let status = app.release.status().state;
    match status {
        State::Running { .. } | State::Elsewhere => {
            needs.push(look(Sticker::Sled, "A release is on its way", "It carries on by itself", release()));
        }
        State::Stopped { text, .. } => needs.push(look(Sticker::Sled, "A release stopped", text, release())),
        State::Problems { text, .. } => needs.push(look(Sticker::Sled, "A release needs finishing", text, release())),
        _ => {
            if let Some(v) = &app.today.facts.private {
                needs.push(Need {
                    pic: Pic::Thing(Sticker::Sled),
                    name: format!("Give {v} to everyone?"),
                    sub: "Only your PCs have it".to_owned(),
                    buttons: vec![button("Give", v, panes::AM, release())],
                });
            }
        }
    }
}

fn packs(app: &App, changes: &[Change], needs: &mut Vec<Need>) {
    let unsent = app.site.as_ref().is_some_and(|s| s.unpublished());
    let (name, sub) = match () {
        _ if changes.len() == 1 => (format!("{} has changes only on your PC", changes[0].name), "Your friends don\u{2019}t have them yet"),
        _ if !changes.is_empty() => (format!("{} are only on your PC", plural(changes.len(), "changed pack")), "Your friends don\u{2019}t have them yet"),
        _ if unsent => ("Your message hasn\u{2019}t reached friends".to_owned(), "It is saved on this PC"),
        _ if app.tunnel == Some(Tunnel::NotPublished) => ("Your site has no pack list yet".to_owned(), "Publish it once"),
        _ => return,
    };
    let buttons = vec![button("Send", &name, panes::EDGE, Press::Pop(Pop::Send))];
    needs.push(Need { pic: Pic::Thing(Sticker::BrickStack), name, sub: sub.to_owned(), buttons });
}

/// The restart somebody asked for, here or on the Server page: the same one.
fn restart(app: &App, needs: &mut Vec<Need>) {
    let Some(left) = app.mcserver.panel.restart_due() else { return };
    let left = left.as_secs();
    let name = match left {
        0..=59 => format!("Minecraft restarts in {left} s"),
        _ => format!("Minecraft restarts in {}", plural(left.div_ceil(60) as usize, "minute")),
    };
    let buttons = vec![button("Cancel", "the restart", panes::AM, Press::CallOffRestart)];
    needs.push(Need { pic: Pic::Thing(Sticker::SnowFort), name, sub: "Players have been warned".to_owned(), buttons });
}

fn trouble(app: &mut App, needs: &mut Vec<Need>) {
    let serving = app.server.is_some() || app.server_elsewhere;
    if !serving || app.tunnel == Some(Tunnel::Down) {
        needs.push(look(Sticker::Lighthouse, "Friends can\u{2019}t reach your site", "", SITE));
    }
    if app.mcserver.crashed() {
        let why = app.mcserver.panel.crash_words().unwrap_or_default();
        needs.push(look(Sticker::SnowFort, "The Minecraft server crashed", why, server()));
    }
    if let Err(e) = &app.access {
        let sub = e.clone();
        needs.push(look(Sticker::Gate, "Can\u{2019}t tell who may get packs", sub, friends(FriendsTab::Everyone)));
    }
    for words in health_page::server_trouble(app) {
        needs.push(look(Sticker::Lighthouse, words, "", SITE));
    }
    if let Some(words) = health_page::key_trouble(app) {
        needs.push(look(Sticker::Lantern, words, "", Press::Go(Screen::Setup, Tab::Setup(SetupTab::Keys))));
    }
}

pub(super) fn draw(app: &mut App, ui: &mut egui::Ui, p: Page, changes: &[Change], presses: &mut Vec<Press>) {
    let k = p.k;
    let mut needs = Vec::new();
    help(app, &mut needs);
    restart(app, &mut needs);
    if app.mcserver.panel.restart_due().is_some() {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
    }
    trouble(app, &mut needs);
    doors(app, &mut needs);
    inbox(app, &mut needs);
    releases(app, &mut needs);
    packs(app, changes, &mut needs);
    let title = if needs.is_empty() { "Needs you".to_owned() } else { format!("Needs you, {}", needs.len()) };
    panes::sec(ui, k, &title, "", |ui| {
        if needs.is_empty() {
            panes::Row::new("Nothing needs you.")
                .sub("Everybody is let in, answered and up to date.")
                .sticker(Sticker::IglooAsleep)
                .show(ui, k);
        }
        for need in needs {
            let row = panes::Row::new(&need.name).sub(&need.sub);
            let row = match need.pic {
                Pic::Thing(what) => row.sticker(what),
                Pic::Buddy(d) => row.buddy(*d),
            };
            row.show_with(ui, k, |ui| {
                for b in need.buttons {
                    let pressed = match b.look {
                        None => panes::cta(ui, k, Cta::Small, b.words, b.on).clicked(),
                        Some(color) => {
                            let look = match () {
                                _ if !b.on => Btn::Off,
                                _ if color == panes::EDGE => Btn::Quiet,
                                _ => Btn::Line(color),
                            };
                            panes::button(ui, k, look, Size::Big, b.words, &b.name).clicked() && b.on
                        }
                    };
                    if pressed {
                        presses.push(b.press);
                    }
                }
            });
        }
    });
}
