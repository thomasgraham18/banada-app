//! Overview: who is on and how it runs, the one big card, and at the side the
//! latest lines, what it does by itself and what it runs on.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Cta, Page, Row, Track::*, Tracks},
    sticker::Sticker,
};
use eframe::egui;
use mccp_core::{
    mcask, mcplayers, mcprocess,
    mcprocess::State,
    mcserver::{Eula, Launch},
    mcstats,
};

use super::{console, pops::Pop, words, Cx};
use crate::{Do, Tab};

/// How fast the server ticks, asked while this tab is open.
#[derive(Default)]
pub(super) struct Speed {
    /// The process the answers are from.
    since: Option<std::time::SystemTime>,
    asked: Option<Instant>,
    seen: u64,
    values: VecDeque<f32>,
    last: Option<Instant>,
}

/// Seconds between two questions.
const SPEED_EVERY: Duration = Duration::from_secs(10);

impl Speed {
    /// The latest answer, while it is still fresh.
    fn now(&self) -> Option<f32> {
        self.last.filter(|t| t.elapsed() < SPEED_EVERY * 3).and_then(|_| self.values.back().copied())
    }
}

/// Ask at a gentle pace and pick up the answers. The question and its answer
/// stay out of the console view.
fn ask_speed(cx: &mut Cx) {
    let speed = &mut cx.page.page.speed;
    if speed.since != cx.page.started_at {
        *speed = Speed { since: cx.page.started_at, ..Speed::default() };
    }
    let loader = crate::loader_of(cx.page);
    let Some(p) = cx.page.process.as_ref().filter(|p| p.state() == State::Running) else { return };
    let speed = &mut cx.page.page.speed;
    for line in p.with_console(|c| c.since(speed.seen)) {
        speed.seen = line.seq;
        if let Some(v) = speed.asked.and_then(|_| mcask::parse_speed(&line.text)) {
            speed.values.push_back(v);
            speed.last = Some(Instant::now());
            while speed.values.len() > 30 {
                speed.values.pop_front();
            }
        }
    }
    if speed.asked.is_none_or(|t| t.elapsed() >= SPEED_EVERY) {
        speed.asked = Some(Instant::now());
        let _ = p.ask(mcask::speed_question(loader), 6, mcask::is_speed_answer);
    }
    cx.page.egui.request_repaint_after(SPEED_EVERY);
}

pub(super) fn draw(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    ask_speed(cx);
    let tracks = Tracks::new(&[Fr(0.8), Fix(580.0), Fr(1.0)]).wide(&[Fr(1.0), Fix(700.0), Fr(1.3)]).tight(&[Fr(1.0)]);
    // In a small window the card comes first.
    let order: [u8; 3] = if p.small { [1, 0, 2] } else { [0, 1, 2] };
    let cells = order.map(|c| match c {
        1 => Cell::full(),
        2 => Cell::span(),
        _ => Cell::scroll(),
    });
    panes::grid(ui, p, "overview", &tracks, &cells, |ui, i| match order[i] {
        0 => left(ui, p, cx),
        1 => card(ui, p, cx),
        _ => right(ui, p, cx),
    });
}

fn left(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let alive = cx.page.alive();
    let online: Vec<String> = if alive { cx.page.players.online.names.iter().cloned().collect() } else { Vec::new() };
    let head = if online.is_empty() { "On now".to_owned() } else { format!("On now, {}", online.len()) };
    let mut more = None;
    let mut kick = None;
    panes::sec(ui, k, &head, "", |ui| {
        for name in &online {
            let since = cx.page.players.joined.get(name).map_or_else(String::new, |t| words::long(t.elapsed()));
            super::player_row(cx.page, name, Sticker::IglooAwake).sub(&since).show_with(ui, k, |ui| {
                let label = format!("More about {name}");
                if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "More", &label).clicked() {
                    more = Some(name.clone());
                }
                if panes::button(ui, k, Btn::Line(panes::AM), panes::Size::Usual, "Kick", &format!("Kick {name}")).clicked() {
                    kick = Some(name.clone());
                }
            });
        }
        if online.is_empty() {
            panes::note(ui, k, if alive { "Nobody is on." } else { "The server isn't running." });
        }
    });
    if let Some(name) = kick {
        cx.todo = Some(Do::Player(mccp_core::mcplayers::Action::Kick, name));
    }
    if let Some(name) = more {
        cx.page.players.pick(&name);
        cx.page.page.players.jump = true;
        cx.page.tab = Tab::Players;
    }
    gauges(ui, p, cx, alive);
}

fn gauges(ui: &mut egui::Ui, p: Page, cx: &mut Cx, alive: bool) {
    let k = p.k;
    let side = if alive { "Last 5 minutes" } else { "Shown while it runs" };
    panes::sec(ui, k, "How it\u{2019}s running", side, |ui| {
        let live = &cx.page.live;
        let cpu: Vec<f32> = live.history().map(|h| h.0).collect();
        let memory: Vec<f32> = live.history().map(|h| h.1 as f32).collect();
        let now = live.history().last().filter(|_| alive);
        let most = cx.s.memory_max_mb as f32 * 1024.0 * 1024.0;
        let cpu_words = now.map_or_else(|| "\u{2013}".into(), |h| format!("{:.0}%", h.0));
        let used = now.map_or_else(|| "\u{2013}".into(), |h| banada_ui::human_size(h.1));
        let of = if cx.s.memory_max_mb > 0 { format!("of {}", gb(cx.s.memory_max_mb)) } else { String::new() };
        let most = if most > 0.0 { most } else { memory.iter().copied().fold(1.0, f32::max) };
        let speed = cx.page.page.speed.now().filter(|_| alive);
        let speed_words = speed.map_or_else(|| "\u{2013}".into(), |s| format!("{s:.1}"));
        let speeds: Vec<f32> = cx.page.page.speed.values.iter().copied().collect();
        let none: &[f32] = &[];
        panes::gauge(ui, k, "Processor", &cpu_words, "", if alive { &cpu } else { none }, 100.0, panes::CY);
        panes::gauge(ui, k, "Memory", &used, &of, if alive { &memory } else { none }, most, panes::VI);
        panes::gauge(ui, k, "Speed", &speed_words, "20 is full speed", if alive { &speeds } else { none }, 20.0, panes::MI);
    });
}

/// "6 GB", or "2.5 GB".
pub(super) fn gb(mb: u32) -> String {
    if mb.is_multiple_of(1024) {
        format!("{} GB", mb / 1024)
    } else {
        format!("{:.1} GB", mb as f32 / 1024.0)
    }
}

/// The server's name: the first line friends see in the list, else its folder.
pub(super) fn server_name(cx: &Cx) -> String {
    let info = cx.page.info();
    let motd = info.and_then(|i| i.properties.as_ref()).and_then(|p| p.get("motd")).map(mccp_core::motd::Motd::parse);
    let line: String = motd.iter().flat_map(|m| m.lines.first()).flatten().map(|p| p.text.as_str()).collect();
    let line = line.trim();
    if !line.is_empty() && line != "A Minecraft Server" {
        return line.to_owned();
    }
    let folder = info.and_then(|i| i.folder.file_name()).map(|n| n.to_string_lossy().into_owned());
    folder.unwrap_or_else(|| "Your server".into())
}

fn card(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let info = cx.page.info().cloned();
    let state = cx.page.state();
    let alive = cx.page.alive();
    let crashed = matches!(state, Some(State::Stopped { crashed: true, .. }));
    let looks = info.as_ref().is_some_and(|i| i.looks_like_server());
    let eula = info.as_ref().is_some_and(|i| i.eula == Eula::Accepted);

    let mut sub: Vec<String> = info.iter().filter(|i| i.looks_like_server()).map(|i| i.summary()).collect();
    if let Some(Ok(mods)) = cx.page.scan.as_ref().map(|s| &s.mods) {
        if !mods.is_empty() {
            sub.push(banada_ui::plural(mods.len(), "mod"));
        }
    }
    let sub = sub.join(" \u{b7} ");
    let name = server_name(cx);
    let (color, art) = match () {
        _ if crashed => (panes::ER, Sticker::IceBlock2),
        _ if alive => (panes::MI, Sticker::SnowFort),
        _ => (panes::CY, Sticker::IglooAsleep),
    };
    let mut switch = false;
    Card::new(&name, color).art(Art::Sticker(art)).sub(&sub).show_with(
        ui,
        p,
        |ui| switch = panes::btn(ui, k, Btn::Quiet, "Switch").clicked(),
        |ui| {
            if !looks {
                panes::says(ui, k, "This doesn\u{2019}t look like a Minecraft server folder.", "There\u{2019}s no server jar, start script, eula.txt or server.properties here.");
                panes::gap(ui, k, 12.0);
                if panes::cta(ui, k, Cta::Full, "Choose another folder", true).clicked() {
                    cx.todo = Some(Do::Choose);
                }
            } else if alive {
                running(ui, p, cx, state);
            } else if !eula {
                panes::says(ui, k, "Mojang asks every server owner to accept Minecraft\u{2019}s EULA.", "Accepting sets eula=true in this server\u{2019}s eula.txt.");
                panes::gap(ui, k, 12.0);
                if panes::cta(ui, k, Cta::Full, "I accept the EULA", true).clicked() {
                    cx.todo = Some(Do::AcceptEula);
                }
                panes::bt(ui, k, |ui| {
                    if panes::lk(ui, k, "Read the EULA").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(crate::EULA_URL));
                    }
                });
            } else if crashed {
                after_crash(ui, p, cx);
            } else {
                panes::says(ui, k, "Nobody can join while it\u{2019}s stopped.", "");
                panes::gap(ui, k, 12.0);
                if panes::cta(ui, k, Cta::Full, "Start the server", super::can_start(cx.page)).clicked() {
                    cx.todo = Some(Do::Start);
                }
            }
        },
    );
    if switch {
        cx.page.page.pop = Some(Pop::Servers);
    }
}

fn running(ui: &mut egui::Ui, p: Page, cx: &mut Cx, state: Option<State>) {
    let k = p.k;
    let online: Vec<String> = cx.page.players.online.names.iter().cloned().collect();
    let says = match state {
        Some(State::Starting) => "It\u{2019}s starting.".to_owned(),
        Some(State::Stopping) => "It\u{2019}s stopping.".to_owned(),
        _ if online.is_empty() => "Nobody is playing.".to_owned(),
        _ if online.len() == 1 => format!("{} is playing.", online[0]),
        _ => format!("{} are playing.", words::names(&online)),
    };
    panes::says(ui, k, &says, "");
    let most = cx.page.info().and_then(|i| i.properties.as_ref()).and_then(|p| p.get("max-players")).unwrap_or("20").to_owned();
    let players = format!("{} of {most}", online.len());
    let speed = cx.page.page.speed.now().map_or_else(|| "\u{2013}".into(), |s| format!("{s:.1}"));
    let restart = match cx.page.live.asked_left() {
        Some(left) => words::left(left),
        None if mcstats::parse_clock(&cx.s.restart_at).is_some() => cx.s.restart_at.clone(),
        None => "Never".into(),
    };
    panes::stats(
        ui,
        k,
        &[(&players, "players", panes::TX), (&speed, "speed, 20 is full", panes::MI), (&restart, "next restart", panes::TX)],
    );
    let mut say = std::mem::take(&mut cx.page.page.say);
    let sent = panes::cmd(ui, k, &mut say, "Say something to everyone in the game", "Say");
    if sent && !say.trim().is_empty() {
        cx.todo = Some(Do::Send(mcplayers::say(&say)));
        say.clear();
    }
    cx.page.page.say = say;
}

/// Why it crashed, and the way back.
fn after_crash(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let out = out_of_memory(cx);
    let times = cx.page.crash_times.len();
    let why = if out { "It ran out of memory".to_owned() } else { cx.page.crash_words().unwrap_or_else(|| "The server stopped unexpectedly".into()) };
    let why = why.trim_end_matches('.');
    let says = if times > 1 { format!("{why}. {times} crashes in 10 minutes.") } else { format!("{why}.") };
    let report = cx.page.crash.as_ref().map(|c| c.0.clone());
    let under = if report.is_some() { "" } else { "It wrote no crash report: the Console tab shows its last lines." };
    panes::says(ui, k, &says, under);
    panes::gap(ui, k, 12.0);
    let more = if out { suggestion(cx) } else { None };
    let can = super::can_start(cx.page);
    match more {
        Some(mb) => {
            if panes::cta(ui, k, Cta::Full, &format!("Start it with {}", gb(mb)), can).clicked() {
                cx.s.memory_max_mb = mb;
                cx.page.settings_changed = true;
                cx.todo = Some(Do::Start);
            }
        }
        None => {
            if panes::cta(ui, k, Cta::Full, "Start it again", can).clicked() {
                cx.todo = Some(Do::Start);
            }
        }
    }
    panes::bt(ui, k, |ui| {
        if more.is_some() && panes::lk(ui, k, "Start as it was").clicked() {
            cx.todo = Some(Do::Start);
        }
        if report.is_some() && panes::lk_in(ui, k, panes::MUT, "Read the crash report").clicked() {
            cx.page.page.pop = Some(Pop::CrashReport);
        }
    });
}

/// Do the crash report or the last console lines say memory ran out?
fn out_of_memory(cx: &Cx) -> bool {
    let report = cx.page.crash.as_ref().is_some_and(|(_, lines)| mcstats::out_of_memory(lines.iter().map(String::as_str)));
    report || mcstats::out_of_memory(cx.page.tail(200).iter().map(String::as_str))
}

/// More memory to start with, when the memory setting is used and this PC has it.
fn suggestion(cx: &mut Cx) -> Option<u32> {
    let info = cx.page.info()?;
    let plan = mcprocess::plan_launch(info, std::path::Path::new("java"), crate::memory(cx.s)).ok()?;
    let total = (*cx.page.page.memory.get_or_insert_with(mcstats::total_memory))?;
    plan.memory_applied.then(|| mcstats::more_memory(cx.s.memory_max_mb, total)).flatten()
}

fn right(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let mut open = false;
    panes::sec_with(ui, k, "Latest", |ui| open = panes::lk(ui, k, "Open the console").clicked(), |ui| {
        let lines = cx.page.tail(6);
        if lines.is_empty() {
            panes::note(ui, k, "Nothing yet. The server\u{2019}s output shows here once it starts.");
        }
        for line in &lines {
            let (time, words) = words::line(line);
            panes::log_line(ui, k, time, words, console::color_of(line));
        }
    });
    if open {
        cx.page.tab = Tab::Console;
    }
    looks_after(ui, p, cx);
    runs_on(ui, p, cx);
    if let Some(info) = cx.page.info() {
        for note in info.notes.clone() {
            panes::say(ui, k, 14.0, panes::AM, &note);
        }
    }
}

fn looks_after(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    panes::sec(ui, k, "Looks after itself", "", |ui| {
        let mut again = cx.s.auto_restart;
        if panes::sw(ui, k, &mut again, "Start again after a crash", "At most 3 times in 10 minutes").changed() {
            cx.todo = Some(Do::SetAutoRestart(again));
        }
        let at = mcstats::parse_clock(&cx.s.restart_at).is_some();
        let mut daily = at;
        let name = if at { format!("Restart every day at {}", cx.s.restart_at) } else { "Restart every day".to_owned() };
        if panes::sw(ui, k, &mut daily, &name, "Players are warned 5 and 1 minutes before").changed() {
            cx.page.live.set_restart_at(cx.s, if daily { "05:00" } else { "" });
            cx.page.settings_changed = true;
        }
        if at {
            let mut text = cx.page.live.schedule_text.clone().unwrap_or_else(|| cx.s.restart_at.clone());
            let r = panes::field(ui, k, "At what time, on this PC\u{2019}s clock", &mut text, "05:00");
            let good = mcstats::parse_clock(&text).is_some();
            if good && (r.lost_focus() || r.changed()) && text.trim() != cx.s.restart_at {
                cx.page.live.set_restart_at(cx.s, text.trim());
                cx.page.settings_changed = true;
            }
            if !good {
                panes::say(ui, k, 13.5, panes::AM, "Write the time as HH:MM, like 05:00.");
            }
            cx.page.live.schedule_text = Some(text).filter(|t| t != &cx.s.restart_at);
            if panes::sw(ui, k, &mut cx.s.restart_backup, "Back up the world first", "").changed() {
                cx.page.settings_changed = true;
            }
            if let Some(left) = cx.page.live.next_in().filter(|_| cx.page.alive()) {
                panes::fade(ui, k, &format!("The next one is in {}.", words::long(left)));
            }
        }
        if panes::sw(ui, k, &mut cx.s.helper_restart, "Restart from Discord", "Lets your helper do it. Players get a minute\u{2019}s warning").changed() {
            cx.page.settings_changed = true;
        }
    });
}

fn runs_on(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let info = cx.page.info().cloned();
    let alive = cx.page.alive();
    panes::sec(ui, k, "What it runs on", "", |ui| {
        memory(ui, p, cx, alive);
        java_row(ui, p, cx, info.as_ref().and_then(|i| i.minecraft_version.as_deref()), alive);
        if let Some(info) = &info {
            super::mcupdate::minecraft_row(ui, k, cx, info);
        }
        let folder = info.as_ref().map(|i| i.folder.display().to_string()).unwrap_or_default();
        Row::new(&folder).sub("The server\u{2019}s folder").show_with(ui, k, |ui| {
            if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "Open", "Open the server's folder").clicked() {
                if let Some(info) = &info {
                    cx.todo = Some(Do::OpenFile(info.folder.clone()));
                }
            }
        });
        panes::bt(ui, k, |ui| {
            if panes::lk_in(ui, k, panes::MUT, "About this server").clicked() {
                cx.page.page.pop = Some(Pop::About);
            }
        });
    });
}

fn memory(ui: &mut egui::Ui, p: Page, cx: &mut Cx, alive: bool) {
    let k = p.k;
    let total = *cx.page.page.memory.get_or_insert_with(mcstats::total_memory);
    let pc = total.map_or(16, |t| (t as f64 / (1u64 << 30) as f64).round() as u32);
    let most = f64::from(pc.max(cx.s.memory_max_mb.div_ceil(1024)).max(4));
    if alive {
        // The running server keeps what it started with.
        let words = format!("At least {}, at most {}", gb(cx.s.memory_min_mb), gb(cx.s.memory_max_mb));
        Row::new("Memory it may use").sub(&words).show(ui, k);
    } else {
        let mut max = f64::from(cx.s.memory_max_mb) / 1024.0;
        // In GB; typed, anything the old box took (262144 MB).
        let typed = 0.0..=256.0;
        if panes::slide_typed(ui, k, "Memory it may use", &mut max, 1.0..=most, typed.clone(), 0.25, " GB").changed() {
            cx.s.memory_max_mb = (max * 1024.0).round() as u32;
            cx.page.settings_changed = true;
        }
        let mut min = f64::from(cx.s.memory_min_mb) / 1024.0;
        if panes::slide_typed(ui, k, "Memory it takes right away", &mut min, 0.0..=most, typed, 0.25, " GB").changed() {
            cx.s.memory_min_mb = (min * 1024.0).round() as u32;
            cx.page.settings_changed = true;
        }
    }
    if let Some(info) = cx.page.info() {
        if let Some(Launch::Script(script)) = info.launch.as_ref() {
            let plan = mcprocess::plan_launch(info, std::path::Path::new("java"), crate::memory(cx.s));
            if plan.is_ok_and(|p| !p.memory_applied) {
                panes::fade(ui, k, &format!("{script} sets its own memory, so these numbers aren\u{2019}t used."));
            }
        }
    }
}

fn java_row(ui: &mut egui::Ui, p: Page, cx: &mut Cx, minecraft: Option<&str>, alive: bool) {
    let k = p.k;
    if cx.page.java_loading.is_some() {
        panes::loading(ui, k, "Looking for Java\u{2026}");
        return;
    }
    let Some(javas) = &cx.page.javas else { return };
    let chosen = cx.s.java.clone().or_else(|| javas.first().map(|j| j.path.clone()));
    let found = javas.iter().find(|j| Some(&j.path) == chosen.as_ref());
    let major = found.and_then(|j| j.major);
    let need = minecraft.map(mcprocess::required_java);
    let (name, line, color) = match (&chosen, major, need) {
        (None, ..) => ("No Java found".to_owned(), "Install Java (for example Temurin), or choose java.exe.".to_owned(), panes::AM),
        (Some(_), Some(have), Some(need)) if have < need => (format!("Java {have}"), format!("This Minecraft needs Java {need} or newer."), panes::AM),
        (Some(_), Some(have), Some(_)) => (format!("Java {have}"), "Right for this Minecraft".to_owned(), panes::MUT),
        (Some(path), Some(have), None) => (format!("Java {have}"), path.display().to_string(), panes::MUT),
        (Some(path), None, _) => ("Java".to_owned(), path.display().to_string(), panes::MUT),
    };
    let row = Row::new(&name);
    let row = if color == panes::AM { row.tail(&line, color) } else { row.sub(&line) };
    row.show_with(ui, k, |ui| {
        let label = "Change Java";
        let look = if alive { Btn::Off } else { Btn::Quiet };
        if panes::button(ui, k, look, panes::Size::Usual, "Change", label).clicked() {
            cx.page.page.pop = Some(Pop::Java);
        }
    });
}
