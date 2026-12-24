//! Players: everyone known by name on the left, online first; the picked one
//! on the card, with what can be done for them under it.

use std::{
    collections::BTreeMap,
    path::Path,
    time::{Duration, Instant, SystemTime},
};

use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Page, Row, Size, Track::Fr, Tracks, K},
    sticker::Sticker,
};
use eframe::egui;
use mccp_core::{
    mcactions::{self, Do as Act},
    mcask::{self, Vital},
    mcplayers::{self, Action},
    mcprocess::State,
};

use super::{button, pops::Pop, words, Cx};
use crate::{
    players::{has, PlayerDo, View},
    Do,
};

#[derive(Default)]
pub(super) struct Look {
    vitals: Vitals,
    /// A player was just picked: bring their card into view.
    pub(super) jump: bool,
    /// When each known name was last on, and when that was read.
    last_on: Option<(Instant, BTreeMap<String, SystemTime>)>,
}

/// The picked player's health and level, from the server's own answers, and
/// their deaths, from the world's statistics.
#[derive(Default)]
struct Vitals {
    name: String,
    since: Option<SystemTime>,
    seen: u64,
    asked: Option<Instant>,
    health: Option<(f32, Instant)>,
    level: Option<(u32, Instant)>,
    deaths: Option<(Option<u32>, Instant)>,
}

/// Seconds between two questions, and how long an answer counts.
const ASK_EVERY: Duration = Duration::from_secs(10);
const FRESH: Duration = Duration::from_secs(30);

fn level_name(cx: &Cx) -> String {
    let level = cx.page.info().and_then(|i| i.properties.as_ref()).and_then(|p| p.get("level-name"));
    level.unwrap_or("world").to_owned()
}

/// Ask about `name` while they are on, and pick up the answers. Both stay out
/// of the console view.
fn ask(cx: &mut Cx, folder: &Path, name: &str, online: bool) {
    let level = level_name(cx);
    let since = cx.page.started_at;
    let v = &mut cx.page.page.players.vitals;
    if v.name != name || v.since != since {
        *v = Vitals { name: name.to_owned(), since, ..Vitals::default() };
    }
    if v.deaths.is_none_or(|d| d.1.elapsed() >= ASK_EVERY) {
        v.deaths = Some((mcask::deaths(folder, &level, name), Instant::now()));
    }
    let Some(p) = cx.page.process.as_ref().filter(|p| p.state() == State::Running) else { return };
    for line in p.with_console(|c| c.since(v.seen)) {
        v.seen = line.seq;
        match v.asked.and_then(|_| mcask::parse_vital(&line.text, name)) {
            Some(Vital::Health(h)) => v.health = Some((h, Instant::now())),
            Some(Vital::Level(l)) => v.level = Some((l, Instant::now())),
            None => {}
        }
    }
    if online && v.asked.is_none_or(|t| t.elapsed() >= ASK_EVERY) {
        v.asked = Some(Instant::now());
        for question in mcask::vital_questions(name).into_iter().flatten() {
            let name = name.to_owned();
            let _ = p.ask(&question, 1, move |line| mcask::is_vital_answer(line, &name));
        }
    }
    if online {
        cx.page.egui.request_repaint_after(ASK_EVERY);
    }
}

/// When each of `all` was last on, read at a gentle pace.
fn last_on(cx: &mut Cx, folder: &Path, all: &[String]) -> BTreeMap<String, SystemTime> {
    let level = level_name(cx);
    let seen = &mut cx.page.page.players.last_on;
    if seen.as_ref().is_none_or(|s| s.0.elapsed() >= ASK_EVERY) {
        let found = all.iter().filter_map(|n| Some((n.clone(), mcask::last_seen(folder, &level, n)?))).collect();
        *seen = Some((Instant::now(), found));
    }
    seen.as_ref().map(|s| s.1.clone()).unwrap_or_default()
}

pub(super) fn draw(ui: &mut egui::Ui, p: Page, cx: &mut Cx, folder: &Path) {
    let k = p.k;
    let Some(view) = crate::players::view(cx.page, cx.s, folder) else { return };
    if !view.alive {
        panes::warn(ui, k, panes::AM, "The server isn\u{2019}t running, so only the lists can be read. Start it to use the buttons.", |_| ());
        panes::gap(ui, k, 14.0);
    }
    let seen = last_on(cx, folder, &view.all);
    let tracks = Tracks::new(&[Fr(1.0), Fr(1.5)]).wide(&[Fr(1.0), Fr(1.8)]).tight(&[Fr(1.0)]);
    let cells = [Cell::scroll(), Cell::scroll().glow()];
    panes::grid(ui, p, "players", &tracks, &cells, |ui, i| match i {
        0 => list(ui, p, cx, &view, &seen),
        _ => picked(ui, p, cx, &view, folder),
    });
}

fn list(ui: &mut egui::Ui, p: Page, cx: &mut Cx, view: &View, seen: &BTreeMap<String, SystemTime>) {
    let k = p.k;
    let head = format!("Players, {} on", if view.alive { view.online.len() } else { 0 });
    let mut ask = false;
    panes::sec_with(
        ui,
        k,
        &head,
        |ui| ask = view.alive && panes::lk(ui, k, "Ask the server").clicked(),
        |ui| {
            panes::srch(ui, k, &mut cx.page.players.name, "Find a player, or type a new name", |_| ());
            let typed = cx.page.players.name.trim().to_owned();
            if !typed.is_empty() && !has(&view.all, &typed) {
                new_name(ui, k, cx, view, &typed);
            }
            let needle = typed.to_lowercase();
            for name in view.all.iter().filter(|n| n.to_lowercase().contains(&needle)) {
                let online = view.is_online(name);
                let line = if online {
                    match cx.page.players.joined.get(name) {
                        Some(t) => format!("On now, {}", words::long(t.elapsed())),
                        None => "On now".to_owned(),
                    }
                } else {
                    match seen.get(name) {
                        Some(t) => format!("Last on {}", words::day(*t).replace("Today", "today").replace("Yesterday", "yesterday")),
                        None => "Offline".to_owned(),
                    }
                };
                let tags = view.tags(name);
                let extra: Vec<&str> = tags.split(" \u{b7} ").filter(|t| !matches!(*t, "online" | "offline" | "whitelisted")).collect();
                let line = if extra.is_empty() { line } else { format!("{line} \u{b7} {}", extra.join(" \u{b7} ")) };
                let on = cx.page.players.picked.as_deref() == Some(name.as_str());
                let sticker = if online { Sticker::IglooAwake } else { Sticker::IglooAsleep };
                let row = super::player_row(cx.page, name, sticker).sub(&line).clickable().on(on);
                let mut kicked = false;
                let pressed = row
                    .show_with(ui, k, |ui| {
                        if online && view.alive {
                            kicked = panes::button(ui, k, Btn::Line(panes::AM), Size::Usual, "Kick", &format!("Kick {name}")).clicked();
                        }
                    })
                    .clicked();
                if kicked {
                    cx.todo = Some(Do::Player(Action::Kick, name.to_owned()));
                } else if pressed {
                    cx.page.players.pick(name);
                    cx.page.players.said = None;
                    cx.page.page.players.jump = true;
                }
            }
            if view.all.is_empty() {
                panes::empty(ui, k, Sticker::Spyglass, "Nobody yet", "Type a name to add them.");
            }
        },
    );
    if ask {
        cx.todo = Some(Do::Send("list".into()));
    }
    under_list(ui, k, cx, view);
}

/// A name nobody has yet: put it on a list.
fn new_name(ui: &mut egui::Ui, k: K, cx: &mut Cx, view: &View, typed: &str) {
    if !mcplayers::valid_name(typed) {
        panes::say(ui, k, 14.0, panes::AM, "A Minecraft name is 1 to 16 letters, digits or underscores.");
        return;
    }
    panes::fade(ui, k, &format!("Nobody here is called {typed} yet."));
    panes::bt(ui, k, |ui| {
        if button(ui, k, view.alive, Btn::Line(panes::CY), Action::WhitelistAdd.label()) {
            cx.todo = Some(Do::Player(Action::WhitelistAdd, typed.to_owned()));
        }
        if button(ui, k, view.alive, Btn::Quiet, Action::Op.label()) {
            cx.page.page.pop = Some(Pop::Op(typed.to_owned()));
        }
        if button(ui, k, view.alive, Btn::Quiet, Action::Ban.label()) {
            cx.page.page.pop = Some(Pop::Ban(typed.to_owned()));
        }
    });
}

/// The whitelist in words, and those kept off it.
fn under_list(ui: &mut egui::Ui, k: K, cx: &mut Cx, view: &View) {
    panes::gap(ui, k, 14.0);
    let note = if view.white_on { "Whitelist on: only those on it can join." } else { "Whitelist off (Settings tab): anyone can join." };
    panes::note(ui, k, note);
    if view.files.asked {
        panes::note(ui, k, "Friends you approve in Banada are added to it. Anyone you add yourself is never removed.");
        if !view.online_mode {
            panes::say(ui, k, 14.0, panes::AM, "Nobody is added while Online mode is off: anyone could use their name.");
        }
        if let Some(problem) = &view.problem {
            panes::say(ui, k, 14.0, panes::ER, problem);
        }
    }
    let kept = &view.files.friends.kept_out;
    let banned: Vec<&String> = view.files.banned.iter().collect();
    if kept.is_empty() && banned.is_empty() {
        return;
    }
    panes::sec(ui, k, "Kept off by you", "", |ui| {
        for f in kept {
            let sub = format!("Taken off the whitelist \u{b7} {}", f.who);
            Row::new(&f.name).sub(&sub).show_with(ui, k, |ui| {
                let label = format!("Let {} in again", f.name);
                if panes::button(ui, k, Btn::Line(panes::CY), Size::Usual, "Let in again", &label).clicked() {
                    cx.todo = Some(Do::LetIn(f.key.clone()));
                }
            });
        }
        for name in banned {
            Row::new(name).sub("Banned").show_with(ui, k, |ui| {
                let look = if view.alive { Btn::Line(panes::CY) } else { Btn::Off };
                let label = format!("Unban {name}");
                if panes::button(ui, k, look, Size::Usual, "Unban", &label).clicked() {
                    cx.todo = Some(Do::Player(Action::Pardon, name.clone()));
                }
            });
        }
    });
}

/// A button that does `what` to `name`, as the old tab's did.
fn act(ui: &mut egui::Ui, k: K, cx: &mut Cx, view: &View, name: &str, what: Act, label: &str) {
    let me_there = view.me.as_deref().is_some_and(|m| view.is_online(m) && !m.eq_ignore_ascii_case(name));
    let ready = view.is_online(name) && (!what.needs_me() || me_there);
    if button(ui, k, ready, Btn::Line(panes::CY), label) {
        let said = format!("{label}: {name}.");
        cx.todo = Some(Do::Players(PlayerDo::Button { act: what, name: name.to_owned(), me: view.me.clone(), said }));
    }
}

fn picked(ui: &mut egui::Ui, p: Page, cx: &mut Cx, view: &View, folder: &Path) {
    let k = p.k;
    let Some(name) = cx.page.players.picked.clone() else {
        panes::empty(ui, k, Sticker::IglooAsleep, "Nobody to show", "Everyone who has played or is on a list shows here.");
        which_is_you(ui, k, cx, view);
        return;
    };
    let online = view.is_online(&name);
    ask(cx, folder, &name, online);
    super::jump_to(ui, p, &mut cx.page.page.players.jump);
    card(ui, p, cx, view, &name, online);
    panes::gap(ui, k, 14.0);
    if let Some(said) = &cx.page.players.said {
        panes::say(ui, k, 15.0, panes::CY, said);
        panes::gap(ui, k, 16.0);
    }
    if !online {
        panes::fade(ui, k, "Not on the server, so only the list buttons work.");
        panes::gap(ui, k, 12.0);
    }
    help(ui, k, cx, view, &name, online);
    panes::sec(ui, k, "For fun", "", |ui| {
        panes::bt(ui, k, |ui| {
            for (what, label) in [
                (Act::Launch, "Launch"),
                (Act::Tiny, "Tiny"),
                (Act::Giant, "Giant"),
                (Act::MoonJump, "Moon jump"),
                (Act::CreeperHiss, "Creeper hiss"),
                (Act::Fireworks, "Fireworks"),
                (Act::Glow, "Glow"),
                (Act::Normal, "Back to normal"),
            ] {
                act(ui, k, cx, view, &name, what, label);
            }
        });
    });
    keep_order(ui, k, cx, view, &name, online);
    which_is_you(ui, k, cx, view);
}

fn card(ui: &mut egui::Ui, p: Page, cx: &mut Cx, view: &View, name: &str, online: bool) {
    let k = p.k;
    let tags = view.tags(name);
    let (color, art) = if online { (panes::MI, Sticker::IglooAwake) } else { (panes::CY, Sticker::IglooAsleep) };
    let face = cx.page.faces.get(&name.to_lowercase()).copied();
    let art = face.as_ref().map_or(Art::Sticker(art), Art::Buddy);
    let v = &cx.page.page.players.vitals;
    let fresh = |t: Instant| online && t.elapsed() < FRESH;
    let health = v.health.filter(|h| fresh(h.1)).map(|h| format!("{} of 20", h.0.ceil()));
    let level = v.level.filter(|l| fresh(l.1)).map(|l| l.0.to_string());
    let deaths = v.deaths.and_then(|d| d.0).map(|d| d.to_string());
    Card::new(name, color).art(art).art_high(150.0).sub(&tags).show(ui, p, |ui| {
        // Only what the server or the world really said.
        let mut stats: Vec<(&str, &str, egui::Color32)> = Vec::new();
        if let Some(h) = &health {
            stats.push((h, "health", panes::MI));
        }
        if let Some(l) = &level {
            stats.push((l, "level", panes::TX));
        }
        if let Some(d) = &deaths {
            stats.push((d, "deaths", panes::TX));
        }
        if !stats.is_empty() {
            panes::stats(ui, k, &stats);
        }
        panes::bt(ui, k, |ui| {
            act(ui, k, cx, view, name, Act::GoTo, "Take me to them");
            act(ui, k, cx, view, name, Act::ToMe, "Bring them to me");
        });
        panes::gap(ui, k, 8.0);
        let mut words = std::mem::take(&mut cx.page.players.words);
        let ready = online && !words.trim().is_empty();
        let typed = words.clone();
        panes::srch(ui, k, &mut words, "Words to send them", |ui| {
            let say = |label: &str, command: Option<String>, cx: &mut Cx| {
                if let Some(command) = command {
                    let said = format!("{label}: {name}.");
                    cx.todo = Some(Do::Players(PlayerDo::Say { command, said }));
                }
            };
            if button(ui, k, ready, Btn::Line(panes::CY), "Tell") {
                say("Message", mcactions::message(name, &typed), cx);
            }
            if button(ui, k, ready, Btn::Quiet, "Big words") {
                say("Big words on their screen", mcactions::title(name, &typed), cx);
            }
        });
        cx.page.players.words = words;
    });
}

fn help(ui: &mut egui::Ui, k: K, cx: &mut Cx, view: &View, name: &str, online: bool) {
    panes::sec(ui, k, "Help them", "", |ui| {
        panes::bt(ui, k, |ui| {
            act(ui, k, cx, view, name, Act::Food, "Give food");
            act(ui, k, cx, view, name, Act::Heal, "Heal");
            act(ui, k, cx, view, name, Act::Save, "Save them");
            act(ui, k, cx, view, name, Act::Unstick, "Get unstuck");
            match view.files.spawn {
                Some(at) => act(ui, k, cx, view, name, Act::ToSpawn(at), "Send to spawn"),
                None => {
                    button(ui, k, false, Btn::Quiet, "Send to spawn");
                }
            }
            let me = view.me.clone().filter(|m| view.is_online(m));
            if button(ui, k, online && me.is_some(), Btn::Line(panes::CY), "Take me to where they died") {
                if let Some(me) = me {
                    cx.todo = Some(Do::Players(PlayerDo::Death { name: name.to_owned(), me }));
                }
            }
        });
    });
}

fn keep_order(ui: &mut egui::Ui, k: K, cx: &mut Cx, view: &View, name: &str, online: bool) {
    panes::sec(ui, k, "Keep order", "", |ui| {
        panes::bt(ui, k, |ui| {
            if view.files.frozen.contains(name) {
                act(ui, k, cx, view, name, Act::Unfreeze, "Unfreeze");
            } else {
                act(ui, k, cx, view, name, Act::Freeze, "Freeze");
            }
            let frozen: Vec<String> = view.files.frozen.iter().filter(|n| view.is_online(n)).cloned().collect();
            if frozen.len() > 1 && panes::btn(ui, k, Btn::Line(panes::CY), "Unfreeze everyone").clicked() {
                cx.todo = Some(Do::Players(PlayerDo::UnfreezeAll(frozen)));
            }
            if button(ui, k, online, Btn::Line(panes::AM), "Kick") {
                cx.todo = Some(Do::Player(Action::Kick, name.to_owned()));
            }
            if has(&view.files.banned, name) {
                if button(ui, k, view.alive, Btn::Line(panes::CY), "Unban") {
                    cx.todo = Some(Do::Player(Action::Pardon, name.to_owned()));
                }
            } else if button(ui, k, view.alive, Btn::Line(panes::ER), "Ban\u{2026}") {
                cx.page.page.pop = Some(Pop::Ban(name.to_owned()));
            }
        });
        let mut op = has(&view.files.ops, name);
        if panes::sw(ui, k, &mut op, "Operator", "Can use every command").changed() && view.alive {
            if op {
                cx.page.page.pop = Some(Pop::Op(name.to_owned()));
            } else {
                cx.todo = Some(Do::Player(Action::Deop, name.to_owned()));
            }
        }
        let mut white = has(&view.files.whitelist, name);
        if panes::sw(ui, k, &mut white, "On the whitelist", "May join while the whitelist is on").changed() && view.alive {
            let action = if white { Action::WhitelistAdd } else { Action::WhitelistRemove };
            cx.todo = Some(Do::Player(action, name.to_owned()));
        }
        if !view.alive {
            panes::note(ui, k, "These change while the server runs.");
        }
    });
}

fn which_is_you(ui: &mut egui::Ui, k: K, cx: &mut Cx, view: &View) {
    panes::gap(ui, k, 14.0);
    let mut names = vec!["Pick your name".to_owned()];
    names.extend(view.all.iter().cloned());
    let chosen = view.me.as_ref().and_then(|me| names.iter().position(|n| n == me)).unwrap_or(0);
    if let Some(i) = panes::pick(ui, k, "Which one is you", &names, chosen) {
        if i > 0 {
            cx.todo = Some(Do::Players(PlayerDo::Me(names[i].clone())));
        }
    }
    let note = match &view.me {
        None => "Needed for teleporting.",
        Some(me) if !view.is_online(me) => "Join the server to teleport.",
        Some(_) => "",
    };
    if !note.is_empty() {
        panes::note(ui, k, note);
    }
}
