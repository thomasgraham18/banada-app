//! The village on top of Today, and who has which Banada.

use banada_admin::usage;
use banada_ui::{
    buddy::Dressed,
    panes::{self, Figure, Page, Stand},
    sticker::Sticker,
};
use eframe::egui::{self, vec2, Color32, Rect, Sense};

use super::{friends, people::Person, release, server, Press, SITE};
use crate::{app::App, pages::friends::FriendsTab, release_run::State, usage_page, worker::Tunnel};

/// One thing to stand on the ground, and where it leads.
struct Spot {
    pic: Pic,
    name: String,
    line: String,
    color: Color32,
    high: f32,
    group: u8,
    press: Option<Press>,
}

enum Pic {
    Thing(Sticker),
    Buddy(Box<Dressed>),
}

impl Spot {
    fn thing(pic: Sticker, high: f32, group: u8, color: Color32, name: impl Into<String>, line: impl Into<String>, press: Press) -> Self {
        Spot { pic: Pic::Thing(pic), name: name.into(), line: line.into(), color, high, group, press: Some(press) }
    }

    fn friend(person: &Person, group: u8, line: String) -> Self {
        let pic = match &person.buddy {
            Some(d) => Pic::Buddy(Box::new(*d)),
            // Theirs isn't shared: a little lantern stands for them.
            None => Pic::Thing(Sticker::SnowLantern),
        };
        let press = person.pcs.first().cloned().map(Press::Friend).unwrap_or_else(|| friends(FriendsTab::Everyone));
        Spot { pic, name: person.name.clone(), line, color: panes::TX, high: 120.0, group, press: Some(press) }
    }
}

/// How many buddies stand beside one building before the rest become "+N".
fn most(p: Page) -> usize {
    match () {
        _ if p.tight => 1,
        _ if p.small => 2,
        _ if p.wide => 6,
        _ => 3,
    }
}

/// Add `all` to `spots`, the overflow as one more.
fn crowd(spots: &mut Vec<Spot>, mut all: Vec<Spot>, room: usize, group: u8, press: fn() -> Press) {
    if all.len() > room + 1 {
        let rest = all.split_off(room);
        spots.append(&mut all);
        spots.push(Spot::thing(Sticker::LongTable, 90.0, group, panes::CY, format!("+{}", rest.len()), "more here", press()));
    } else {
        spots.append(&mut all);
    }
}

fn ago(seen: u64, now: u64) -> String {
    match now.saturating_sub(seen) / 60 {
        0 => "now".to_owned(),
        m => format!("{m} min ago"),
    }
}

fn site(app: &App) -> Spot {
    let serving = app.server.is_some() || app.server_elsewhere;
    let (color, name, line) = match app.tunnel {
        _ if !serving => (panes::ER, "Your site is off", "Friends can\u{2019}t reach it"),
        Some(Tunnel::Up) => (panes::MI, "Your site is on", "Friends can reach it"),
        Some(Tunnel::Down) => (panes::ER, "Your site is off", "Friends can\u{2019}t reach it"),
        Some(Tunnel::NotPublished) => (panes::AM, "Nothing published", "No pack list yet"),
        None => (panes::CY, "Your site", "Checking\u{2026}"),
    };
    Spot::thing(Sticker::Lighthouse, 250.0, 0, color, name, line, SITE)
}

fn minecraft(app: &App, on: usize) -> Spot {
    use mccp_core::mcprocess::State as Mc;
    let (color, line) = match app.mcserver.panel.state() {
        _ if app.mcserver.crashed() => (panes::ER, "Crashed".to_owned()),
        Some(Mc::Starting) => (panes::AM, "Starting".to_owned()),
        Some(Mc::Stopping) => (panes::AM, "Stopping".to_owned()),
        Some(Mc::Running) if on == 0 => (panes::MI, "Running, nobody on".to_owned()),
        Some(Mc::Running) => (panes::MI, format!("Running, {on} on")),
        _ if app.today.facts.elsewhere => (panes::MI, "Running in another app".to_owned()),
        _ if app.config.mc.server.is_none() => (panes::CY, "Not set up".to_owned()),
        _ => (panes::AM, "Stopped".to_owned()),
    };
    Spot::thing(Sticker::SnowFort, 170.0, 1, color, "Minecraft", line, server())
}

fn depot(app: &App) -> Spot {
    let facts = &app.today.facts;
    let (color, name, line) = match app.release.status().state {
        State::Running { version, .. } if !version.is_empty() => (panes::AM, format!("Building {version}"), "On its way".to_owned()),
        State::Running { .. } | State::Elsewhere => (panes::AM, "Building".to_owned(), "On its way".to_owned()),
        State::Stopped { .. } | State::Problems { .. } => (panes::ER, "A release stopped".to_owned(), "Have a look".to_owned()),
        _ => match (&facts.private, &facts.public) {
            (Some(v), _) => (panes::AM, format!("{v} is ready"), "On your PCs only".to_owned()),
            (None, Some(v)) => (panes::MI, format!("Everyone has {v}"), "Nothing to release".to_owned()),
            (None, None) => (panes::CY, "No release yet".to_owned(), "Build the first one".to_owned()),
        },
    };
    Spot::thing(Sticker::PlaceDepot, 130.0, 3, color, name, line, release())
}

fn mailbox(app: &App) -> Spot {
    let n = app.inbox.open_items() + app.help.len();
    let (color, name, line) = match n {
        0 if app.inbox.files.unseen() => (panes::AM, "New files".to_owned(), "From a friend"),
        0 => (panes::MI, "Inbox is empty".to_owned(), "All answered"),
        n => (panes::AM, format!("{n} in the inbox"), "Help, reports, files"),
    };
    Spot::thing(Sticker::Mailbox, 170.0, 4, color, name, line, friends(FriendsTab::Inbox))
}

pub(super) fn draw(app: &App, ui: &mut egui::Ui, p: Page, presses: &mut Vec<Press>) {
    let now = usage::now_secs();
    let online = app.mcserver.panel.online();
    let people = &app.today.people;
    let plays = |person: &Person| person.minecraft.as_ref().is_some_and(|m| online.iter().any(|n| n.eq_ignore_ascii_case(m)));
    let asking: Vec<String> = app.help.asking().into_iter().map(|a| a.pc).collect();

    let mut spots = vec![site(app), minecraft(app, online.len())];
    let players = online
        .iter()
        .map(|name| match people.iter().find(|x| x.minecraft.as_ref().is_some_and(|m| m.eq_ignore_ascii_case(name))) {
            Some(person) => Spot::friend(person, 1, "On now".to_owned()),
            None => Spot::thing(Sticker::SnowLantern, 110.0, 1, panes::TX, name.as_str(), "On now", server()),
        })
        .collect();
    crowd(&mut spots, players, most(p), 1, server);

    let here: Vec<&Person> = people.iter().filter(|x| x.here(now)).collect();
    let (igloo, line) = match here.len() {
        0 => (Sticker::IglooAsleep, "Nobody in the last 10 min".to_owned()),
        n => (Sticker::IglooAwake, format!("{n} in the last 10 min")),
    };
    spots.push(Spot::thing(igloo, 140.0, 2, panes::CY, "In Banada", line, friends(FriendsTab::Everyone)));
    let inside = here
        .iter()
        // Whoever plays stands by the fort already.
        .filter(|x| !plays(x))
        .map(|x| {
            let line = if x.pcs.iter().any(|pc| asking.contains(pc)) { "Wants help".to_owned() } else { ago(x.seen, now) };
            Spot::friend(x, 2, line)
        })
        .collect();
    crowd(&mut spots, inside, most(p), 2, || friends(FriendsTab::Everyone));
    spots.push(depot(app));
    spots.push(mailbox(app));

    let stands: Vec<Stand<'_>> = spots
        .iter()
        .map(|s| Stand {
            figure: match &s.pic {
                Pic::Thing(what) => Figure::Sticker(*what),
                Pic::Buddy(d) => Figure::Buddy(d),
            },
            name: &s.name,
            line: &s.line,
            color: s.color,
            high: s.high,
            group: s.group,
        })
        .collect();
    let clicked = panes::scene(ui, p, &stands);
    drop(stands);
    if let Some(i) = clicked {
        presses.extend(spots[i].press.take());
    }
    panes::gap(ui, p.k, 18.0);
}

/// Everyone by the newest Banada on their PCs, newest first.
pub(super) fn versions(app: &mut App, ui: &mut egui::Ui, p: Page, presses: &mut Vec<Press>) {
    let k = p.k;
    let now = usage::now_secs();
    let mut groups: Vec<(&str, Vec<&Person>)> = Vec::new();
    for person in &app.today.people {
        let Some(version) = person.version.as_deref() else { continue };
        match groups.iter_mut().find(|(v, _)| *v == version) {
            Some((_, list)) => list.push(person),
            None => groups.push((version, vec![person])),
        }
    }
    groups.sort_by(|a, b| {
        let newer = |x: &str, y: &str| banada_admin::health::is_behind(y, x);
        match () {
            _ if newer(a.0, b.0) => std::cmp::Ordering::Less,
            _ if newer(b.0, a.0) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        }
    });
    let facts = &app.today.facts;
    let oldest = groups.len().saturating_sub(1);
    let others = app.usage.iter().flatten().filter(|f| f.id.as_ref().is_some_and(|id| !app.known_pcs.contains(id))).count();
    let mut see_others = false;
    panes::sec(ui, k, "Who has which Banada", "", |ui| {
        if groups.is_empty() {
            panes::fade(ui, k, "No friend has opened Banada yet.");
        }
        for (i, (version, list)) in groups.iter().enumerate() {
            let color = match () {
                _ if facts.private.as_deref() == Some(*version) => panes::MI,
                _ if facts.public.as_deref().is_none_or(|v| !banada_admin::health::is_behind(version, v)) => panes::CY,
                _ if i == oldest && groups.len() > 2 => panes::ER,
                _ => panes::AM,
            };
            heads(ui, p, version, color, list, now, presses);
        }
        if others > 0 {
            panes::gap(ui, k, 10.0);
            see_others = panes::lk(ui, k, &format!("{others} more you haven\u{2019}t named or let in")).clicked();
        }
    });
    if see_others {
        app.usage_tab = usage_page::Tab::Pcs;
        presses.push(friends(FriendsTab::Everyone));
    }
}

/// One version and its people's buddies, each a way to their card.
fn heads(ui: &mut egui::Ui, p: Page, version: &str, color: Color32, list: &[&Person], now: u64, presses: &mut Vec<Press>) {
    let k = p.k;
    ui.add_space(k.l(8.0));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = k.v(6.0, 6.0);
        ui.allocate_ui(vec2(k.l(70.0), k.l(38.0)), |ui| {
            ui.set_width(k.l(70.0));
            ui.add_space(k.l(9.0));
            panes::value(ui, k, version, color);
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = k.v(6.0, 6.0);
            // Two rows at most: the rest are counted, and found on Friends.
            let room = (((ui.available_width() + k.l(6.0)) / k.l(44.0)) as usize).max(3) * 2;
            let shown = if list.len() > room { room - 1 } else { list.len() };
            for person in &list[..shown] {
                let (rect, response) = ui.allocate_exact_size(vec2(k.l(38.0), k.l(38.0)), Sense::click());
                let words = format!("{}, on {version}, seen {}", person.name, usage::format_ago(person.seen, now));
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
                let lift = if response.hovered() || response.has_focus() { k.l(2.0) } else { 0.0 };
                let at = Rect::from_center_size(rect.center() - vec2(0.0, lift), rect.size());
                match &person.buddy {
                    Some(d) => panes::art::buddy(ui.painter(), d, at, 1.0, 1.0),
                    None => panes::art::thing(ui.painter(), Sticker::SnowLantern, at, 1.0),
                }
                if response.on_hover_text(words).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    presses.extend(person.pcs.first().cloned().map(Press::Friend));
                }
            }
            if shown < list.len() {
                ui.add_space(k.l(2.0));
                if panes::lk(ui, k, &format!("+{}", list.len() - shown)).on_hover_text(format!("{} more on {version}", list.len() - shown)).clicked() {
                    presses.push(friends(FriendsTab::Everyone));
                }
            }
        });
    });
    panes::gap(ui, k, 4.0);
    panes::hair(ui, k);
}
