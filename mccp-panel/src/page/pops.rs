//! The Server page's pop-ups: one at a time, and each dangerous thing asks
//! first. What a button in them does is what Banada Panel's button does.

use banada_ui::{
    panes::{self, Btn, Cta, Row, Size, K},
    sticker::Sticker,
};
use eframe::egui;
use mccp_core::{
    mcbackup::BACKUPS_FOLDER,
    mcplayers::Action,
    mcprocess::{self, State},
    mcserver::{Eula, Launch, ServerInfo},
    mcupdate::{Fit, ModFit},
};

use super::{button, words, Cx};
use crate::{backups::BackupDo, ready::ReadyAsk, update::UpdateDo, Do};

/// How long players may be given before a restart, in minutes.
const DELAYS: [(&str, u64); 3] = [("Now", 0), ("1 minute", 1), ("5 minutes", 5)];

pub(crate) enum Pop {
    Servers,
    Restart { delay: usize, backup: bool },
    Stop,
    Kill,
    Java,
    McUpdate,
    Undo,
    Restore(String),
    Ban(String),
    Op(String),
    Commands,
    World,
    Port,
    MoreSettings,
    CrashReport,
    About,
}

impl Pop {
    pub(super) fn restart() -> Self {
        Pop::Restart { delay: 1, backup: true }
    }

    fn head(&self) -> (String, egui::Color32, bool) {
        let (words, color, wide) = match self {
            Pop::Servers => ("Your server", panes::CY, false),
            Pop::Restart { .. } => ("Restart Minecraft?", panes::CY, false),
            Pop::Stop => ("Stop the server?", panes::CY, false),
            Pop::Kill => ("End it at once?", panes::ER, false),
            Pop::Java => ("Which Java", panes::CY, false),
            Pop::McUpdate => ("Update Minecraft", panes::CY, false),
            Pop::Undo => ("Undo the update?", panes::AM, false),
            Pop::Restore(_) => ("Go back to this one?", panes::AM, false),
            Pop::Ban(n) => return (format!("Ban {n}?"), panes::ER, false),
            Pop::Op(n) => return (format!("Make {n} an operator?"), panes::AM, false),
            Pop::Commands => ("Everything it can do", panes::CY, true),
            Pop::World => ("Another world", panes::CY, false),
            Pop::Port => ("The port", panes::CY, false),
            Pop::MoreSettings => ("More settings", panes::CY, true),
            Pop::CrashReport => ("The crash report", panes::ER, true),
            Pop::About => ("This server", panes::CY, false),
        };
        (words.to_owned(), color, wide)
    }
}

/// What a pop-up's buttons said to do with it.
enum Then {
    Stay,
    Close,
    Show(Pop),
}

/// Draw the pop-up that is up, if any.
pub(super) fn draw(ctx: &egui::Context, k: K, cx: &mut Cx) {
    if cx.page.create.is_some() {
        create(ctx, k, cx);
        return;
    }
    if cx.page.asked_start.is_some() {
        start_question(ctx, k, cx);
        return;
    }
    let Some(mut pop) = cx.page.page.pop.take() else { return };
    let (title, color, wide) = pop.head();
    let mut then = Then::Stay;
    let closed = panes::ask(ctx, k, &title, color, wide, |ui| then = body(ui, k, cx, &mut pop));
    // Closing the update box cancels it, unless files are being changed.
    if matches!(pop, Pop::McUpdate) && (closed || matches!(then, Then::Close)) && cx.page.update.working.is_none() {
        cx.todo.get_or_insert(Do::Update(UpdateDo::Close));
    }
    match then {
        Then::Show(next) => cx.page.page.pop = Some(next),
        Then::Stay if !closed => cx.page.page.pop = Some(pop),
        _ => {}
    }
}

/// "Not now" or "Close", at the start of a pop-up's buttons.
fn no(ui: &mut egui::Ui, k: K, words: &str, then: &mut Then) {
    if panes::btn_big(ui, k, Btn::Quiet, words).clicked() {
        *then = Then::Close;
    }
}

fn yes(ui: &mut egui::Ui, k: K, words: &str, on: bool) -> bool {
    panes::cta(ui, k, Cta::Small, words, on).clicked()
}

/// Who is on, in words for a warning.
fn who_is_on(cx: &Cx) -> String {
    let on = cx.page.online();
    match on.len() {
        0 => "Nobody is on.".to_owned(),
        1 => format!("{} is on.", on[0]),
        _ => format!("{} are on.", words::names(&on)),
    }
}

fn body(ui: &mut egui::Ui, k: K, cx: &mut Cx, pop: &mut Pop) -> Then {
    let mut then = Then::Stay;
    let alive = cx.page.alive();
    match pop {
        Pop::Servers => servers(ui, k, cx, &mut then),
        Pop::Restart { delay, backup } => restart(ui, k, cx, delay, backup, &mut then),
        Pop::Stop => {
            panes::says(ui, k, &who_is_on(cx), "The world is saved, then everyone is sent back to the menu.");
            panes::gap(ui, k, 16.0);
            panes::acts(ui, k, |ui| {
                if panes::btn_big(ui, k, Btn::Line(panes::ER), "It\u{2019}s stuck, end it now").clicked() {
                    then = Then::Show(Pop::Kill);
                }
                no(ui, k, "Not now", &mut then);
                if yes(ui, k, "Stop it", alive) {
                    cx.todo = Some(Do::Stop);
                    then = Then::Close;
                }
            });
        }
        Pop::Kill => {
            panes::says(ui, k, "Anything not yet saved in the world is lost.", "Use Stop if you can.");
            panes::gap(ui, k, 16.0);
            panes::acts(ui, k, |ui| {
                no(ui, k, "Keep it running", &mut then);
                if panes::btn_big(ui, k, Btn::Line(panes::ER), "End it now").clicked() {
                    // Asked and answered here.
                    cx.page.confirm_kill = true;
                    cx.todo = Some(Do::Kill);
                    then = Then::Close;
                }
            });
        }
        Pop::Java => java(ui, k, cx, &mut then),
        Pop::McUpdate => update(ui, k, cx, &mut then),
        Pop::Undo => {
            panes::says(
                ui,
                k,
                "This puts back the old version, mods, settings and the world as it was before the update.",
                "Anything built since then moves to banada-backups. Nothing is deleted.",
            );
            panes::gap(ui, k, 16.0);
            panes::acts(ui, k, |ui| {
                no(ui, k, "Cancel", &mut then);
                if yes(ui, k, "Yes, undo it", !alive && cx.page.hold.is_none()) {
                    cx.todo = Some(Do::Update(UpdateDo::Undo));
                    then = Then::Close;
                }
            });
            if alive {
                panes::note(ui, k, "Stop the server first.");
            }
        }
        Pop::Restore(name) => {
            panes::says(ui, k, &format!("{name} takes the world\u{2019}s place. It brings back the world, not the mods."), "");
            panes::fade(ui, k, &format!("The world as it is now moves to {BACKUPS_FOLDER}\\replaced-<time>. Nothing is deleted."));
            panes::gap(ui, k, 16.0);
            panes::acts(ui, k, |ui| {
                no(ui, k, "Not now", &mut then);
                if yes(ui, k, "Go back to it", !alive && !cx.page.backups.busy()) {
                    cx.todo = Some(Do::Backup(BackupDo::Restore(name.clone())));
                    then = Then::Close;
                }
            });
            if alive {
                panes::note(ui, k, "Stop the server first.");
            }
        }
        Pop::Ban(name) => {
            panes::says(ui, k, "They can\u{2019}t join your Minecraft server until you unban them.", "");
            panes::gap(ui, k, 16.0);
            panes::acts(ui, k, |ui| {
                no(ui, k, "Cancel", &mut then);
                if button(ui, k, alive, Btn::Line(panes::ER), "Ban them") {
                    cx.todo = Some(Do::Player(Action::Ban, name.clone()));
                    then = Then::Close;
                }
            });
        }
        Pop::Op(name) => {
            panes::says(ui, k, "They can use every command.", "");
            panes::gap(ui, k, 16.0);
            panes::acts(ui, k, |ui| {
                no(ui, k, "Cancel", &mut then);
                if yes(ui, k, "Make them one", alive) {
                    cx.todo = Some(Do::Player(Action::Op, name.clone()));
                    then = Then::Close;
                }
            });
        }
        Pop::Commands => commands(ui, k, cx, &mut then),
        Pop::World => {
            world_field(ui, k, cx, "level-name", "World folder", "world");
            panes::fade(ui, k, "Changing it starts, or loads, a different world. The one now stays in the folder.");
            world_field(ui, k, cx, "level-seed", "Seed for a new world", "Leave it empty for a surprise");
            done(ui, k, &mut then);
        }
        Pop::Port => {
            let mut port = cx.page.settings.values.get("server-port").cloned().unwrap_or_else(|| "25565".to_owned());
            if panes::field(ui, k, "Port", &mut port, "25565").changed() {
                port.retain(|c| c.is_ascii_digit());
                cx.page.settings.values.insert("server-port".to_owned(), port);
            }
            panes::fade(ui, k, "Friends connect to this port; the router or tunnel must forward it.");
            done(ui, k, &mut then);
        }
        Pop::MoreSettings => {
            let others: Vec<String> = cx.page.settings.order.iter().filter(|key| !crate::settings::known(key)).cloned().collect();
            for key in others {
                let mut value = cx.page.settings.values.get(&key).cloned().unwrap_or_default();
                if ui.push_id(&key, |ui| panes::field(ui, k, &key, &mut value, "")).inner.changed() {
                    cx.page.settings.values.insert(key, value);
                }
            }
            done(ui, k, &mut then);
        }
        Pop::CrashReport => {
            if let Some((path, lines)) = &cx.page.crash {
                for line in lines {
                    panes::log_line(ui, k, "", line, panes::LOG_TEXT);
                }
                panes::gap(ui, k, 16.0);
                panes::acts(ui, k, |ui| {
                    if panes::btn_big(ui, k, Btn::Line(panes::CY), "Open the whole file").clicked() {
                        cx.todo = Some(Do::OpenFile(path.clone()));
                    }
                    no(ui, k, "Close", &mut then);
                });
            } else {
                then = Then::Close;
            }
        }
        Pop::About => {
            if let Some(info) = cx.page.info() {
                about(ui, k, info);
            }
            panes::gap(ui, k, 16.0);
            panes::acts(ui, k, |ui| no(ui, k, "Close", &mut then));
        }
    }
    then
}

/// The fields write into the Settings tab's form, which saves them.
fn done(ui: &mut egui::Ui, k: K, then: &mut Then) {
    panes::note(ui, k, "Press Save settings to keep it.");
    panes::gap(ui, k, 16.0);
    panes::acts(ui, k, |ui| no(ui, k, "Done", then));
}

fn world_field(ui: &mut egui::Ui, k: K, cx: &mut Cx, key: &str, label: &str, hint: &str) {
    let mut value = cx.page.settings.values.get(key).cloned().unwrap_or_default();
    if panes::field(ui, k, label, &mut value, hint).changed() {
        cx.page.settings.values.insert(key.to_owned(), value);
    }
}

fn servers(ui: &mut egui::Ui, k: K, cx: &mut Cx, then: &mut Then) {
    let alive = cx.page.alive();
    if let Some(server) = &cx.s.server {
        let name = super::overview::server_name(cx);
        Row::new(&name).sub(&server.display().to_string()).dot(if alive { panes::MI } else { panes::CY }).show(ui, k);
    }
    let many = cx.page.many;
    panes::bt(ui, k, |ui| {
        if button(ui, k, !alive, Btn::Line(panes::CY), "Change folder\u{2026}") {
            cx.todo = Some(Do::Choose);
            *then = Then::Close;
        }
        if !many && button(ui, k, !alive, Btn::Line(panes::CY), "New server\u{2026}") {
            cx.todo = Some(Do::NewServer);
            *then = Then::Close;
        }
        if button(ui, k, cx.page.loading.is_none(), Btn::Quiet, "Read the folder again") {
            cx.todo = Some(Do::Refresh);
            *then = Then::Close;
        }
    });
    if alive {
        panes::note(ui, k, "Stop the server to change which one this is.");
    }
    panes::gap(ui, k, 16.0);
    panes::acts(ui, k, |ui| no(ui, k, "Close", then));
}

fn restart(ui: &mut egui::Ui, k: K, cx: &mut Cx, delay: &mut usize, backup: &mut bool, then: &mut Then) {
    panes::says(ui, k, &who_is_on(cx), "They get a warning in the game first.");
    panes::fade(ui, k, "How long do they get");
    if let Some(i) = panes::seg(ui, k, &DELAYS.map(|d| d.0), *delay) {
        *delay = i;
    }
    panes::sw(ui, k, backup, "Back up the world first", "");
    let warning = cx.page.start_warning.as_ref().map(|w| w.question.clone());
    if let Some(question) = &warning {
        panes::say(ui, k, 14.0, panes::AM, question);
    }
    panes::gap(ui, k, 16.0);
    let minutes = DELAYS[(*delay).min(DELAYS.len() - 1)].1;
    let running = cx.page.state() == Some(State::Running) && cx.page.hold.is_none();
    panes::acts(ui, k, |ui| {
        no(ui, k, "Not now", then);
        if yes(ui, k, if warning.is_some() { "Restart anyway" } else { "Restart" }, running) {
            if minutes > 0 {
                crate::live::ask_restart(cx.page, minutes, *backup);
            } else if *backup {
                crate::live::restart_now(cx.page, cx.s, true, "Restart, as asked.");
            } else {
                // The warning was read here: don't ask again.
                cx.anyway = Some(Do::Restart);
            }
            *then = Then::Close;
        }
    });
}

/// "Start anyway?", after Start or Restart while the app has a warning.
fn start_question(ctx: &egui::Context, k: K, cx: &mut Cx) {
    let (Some(restart), Some(warning)) = (cx.page.asked_start, cx.page.start_warning.clone()) else { return };
    let title = if restart { "Restart now?" } else { "Start now?" };
    let mut close = false;
    let closed = panes::ask(ctx, k, title, panes::AM, false, |ui| {
        panes::says(ui, k, &warning.question, "");
        panes::gap(ui, k, 16.0);
        panes::acts(ui, k, |ui| {
            if panes::btn_big(ui, k, Btn::Quiet, "Cancel").clicked() {
                close = true;
            }
            if panes::btn_big(ui, k, Btn::Line(panes::AM), "Start anyway").clicked() {
                cx.anyway = Some(if restart { Do::Restart } else { Do::Start });
                close = true;
            }
            if panes::cta(ui, k, Cta::Small, &warning.fix, true).clicked() {
                cx.page.fix_asked = true;
                close = true;
            }
        });
    });
    if close || closed {
        cx.page.asked_start = None;
    }
}

fn java(ui: &mut egui::Ui, k: K, cx: &mut Cx, then: &mut Then) {
    let alive = cx.page.alive();
    let minecraft = cx.page.info().and_then(|i| i.minecraft_version.clone());
    let need = minecraft.as_deref().map(mcprocess::required_java);
    if cx.page.java_loading.is_some() {
        panes::loading(ui, k, "Looking for Java\u{2026}");
    }
    let javas = cx.page.javas.clone().unwrap_or_default();
    let chosen = cx.s.java.clone().or_else(|| javas.first().map(|j| j.path.clone()));
    let mut all: Vec<(std::path::PathBuf, Option<u32>)> = javas.iter().map(|j| (j.path.clone(), j.major)).collect();
    if let Some(own) = cx.s.java.as_ref().filter(|own| !javas.iter().any(|j| &j.path == *own)) {
        all.push((own.clone(), None));
    }
    if all.is_empty() {
        panes::say(ui, k, 15.0, panes::AM, "No Java found on this PC. Install Java (for example Temurin), or find java.exe.");
    }
    for (path, major) in all {
        let name = major.map_or_else(|| "Java".to_owned(), |m| format!("Java {m}"));
        let old = major.zip(need).is_some_and(|(have, need)| have < need);
        let line = path.display().to_string();
        let row = Row::new(&name).sub(&line).dot(if old { panes::AM } else { panes::MI });
        let row = if old { row.tail("Too old for this one", panes::AM) } else { row };
        let in_use = chosen.as_ref() == Some(&path);
        let row = if in_use { row.value("In use", panes::MI) } else { row };
        ui.push_id(&path, |ui| {
            row.show_with(ui, k, |ui| {
                if !in_use {
                    let look = if alive { Btn::Off } else { Btn::Line(panes::CY) };
                    if panes::button(ui, k, look, Size::Usual, "Use", &format!("Use {line}")).clicked() {
                        cx.s.java = Some(path.clone());
                        cx.page.settings_changed = true;
                    }
                }
            });
        });
    }
    panes::gap(ui, k, 16.0);
    panes::acts(ui, k, |ui| {
        if button(ui, k, !alive, Btn::Line(panes::CY), "Find another\u{2026}") {
            cx.todo = Some(Do::BrowseJava);
        }
        if button(ui, k, true, Btn::Quiet, "Look again") {
            cx.todo = Some(Do::Refresh);
        }
        no(ui, k, "Close", then);
    });
}

/// The Minecraft version under "What it runs on", with updating and undoing.
pub(super) fn minecraft_row(ui: &mut egui::Ui, k: K, cx: &mut Cx, info: &ServerInfo) {
    let Some(last) = crate::update::state_for(cx.page, info) else { return };
    let alive = cx.page.alive() || cx.page.hold.is_some();
    let current = info.minecraft_version.clone().unwrap_or_default();
    let name = format!("Minecraft {current}");
    let whole = last.as_ref().is_none_or(|(_, finished)| *finished);
    let waiting = cx.s.ready.as_ref().filter(|r| Some(&r.server) == cx.s.server.as_ref());
    let (line, color) = if let Some(step) = &cx.page.update.working {
        (step.clone(), panes::CY)
    } else if !whole {
        ("The last update was cut off part way. Don't start the server: undo it first.".to_owned(), panes::AM)
    } else if let Some(version) = crate::ready::update_ready(cx.s) {
        (format!("Every mod is ready for {version}"), panes::MI)
    } else if let Some(ask) = waiting {
        (format!("Waiting for {} before {}", banada_ui::plural(ask.waiting.len(), "mod"), ask.minecraft), panes::MUT)
    } else {
        (info.loader.label().to_owned(), panes::MUT)
    };
    let row = Row::new(&name);
    let row = if color == panes::MUT { row.sub(&line) } else { row.tail(&line, color) };
    row.show_with(ui, k, |ui| {
        let busy = cx.page.update.working.is_some();
        if crate::update::supported(info) && whole && !busy {
            let look = if alive { Btn::Off } else { Btn::Quiet };
            if panes::button(ui, k, look, Size::Usual, "Update\u{2026}", "Update Minecraft").clicked() {
                cx.todo = Some(Do::Update(UpdateDo::Open));
                cx.page.page.pop = Some(Pop::McUpdate);
            }
        }
        if let Some((from, _)) = last.as_ref().filter(|_| !busy) {
            let look = if alive { Btn::Off } else { Btn::Quiet };
            if panes::button(ui, k, look, Size::Usual, "Undo\u{2026}", &format!("Undo the update, back to {from}")).clicked() {
                cx.page.page.pop = Some(Pop::Undo);
            }
        }
    });
    if alive && crate::update::supported(info) {
        panes::note(ui, k, "Stop the server to update.");
    }
}

fn update(ui: &mut egui::Ui, k: K, cx: &mut Cx, then: &mut Then) {
    let Some(info) = cx.page.info().cloned() else {
        *then = Then::Close;
        return;
    };
    if let Some(step) = cx.page.update.working.clone() {
        panes::loading(ui, k, &step);
        return;
    }
    let current = info.minecraft_version.clone().unwrap_or_default();
    let alive = cx.page.alive() || cx.page.hold.is_some();
    let Some(open) = &mut cx.page.update.open else {
        // It worked (or was cancelled), and the line on the page says so.
        if !matches!(cx.todo, Some(Do::Update(UpdateDo::Open))) {
            *then = Then::Close;
        }
        return;
    };
    let mut target = None;
    match &open.versions {
        None => panes::loading(ui, k, "Asking which versions there are\u{2026}"),
        Some(Err(e)) => {
            panes::say(ui, k, 15.0, panes::ER, e);
        }
        Some(Ok(all)) => {
            let list = crate::update::targets(all, &current);
            if list.is_empty() {
                panes::note(ui, k, "There's nothing to move to from this version.");
            } else {
                if open.target.is_empty() {
                    open.target = list[0].clone();
                }
                let at = list.iter().position(|v| *v == open.target).unwrap_or(0);
                if let Some(i) = panes::pick(ui, k, "Move to", &list, at) {
                    open.target = list[i].clone();
                }
                let checked = open.fits.as_ref().is_some_and(|(v, _)| *v == open.target);
                if !checked && open.checking.is_none() {
                    target = Some(open.target.clone());
                }
            }
        }
    }
    let version = open.target.clone();
    let checking = open.checking.is_some();
    let fits = open.fits.clone().filter(|(v, _)| *v == version).map(|(_, f)| f);
    if let Some(v) = target {
        crate::update::check_mods(cx.page, &info, v);
    }
    let mut ready = false;
    if checking {
        panes::loading(ui, k, "Checking your mods\u{2026}");
    } else {
        match &fits {
            Some(Err(e)) => {
                panes::say(ui, k, 15.0, panes::ER, &format!("Couldn't check the mods: {e}"));
            }
            Some(Ok(fits)) => {
                ready = true;
                mod_list(ui, k, cx, fits, &version);
            }
            None => {}
        }
    }
    if info.loader == mccp_core::mcserver::Loader::Paper {
        panes::say(ui, k, 14.0, panes::AM, "Plugins aren't checked: look at their pages first.");
    }
    if ready && crate::update::java_for(&version, cx.page.javas.as_deref()).is_none() {
        ready = false;
        let need = mcprocess::required_java(&version);
        panes::say(ui, k, 14.0, panes::AM, &format!("Minecraft {version} needs Java {need}, which isn't on this PC."));
    }
    panes::fade(ui, k, "The world, mods and settings are saved first, and Undo puts them back.");
    panes::gap(ui, k, 16.0);
    panes::acts(ui, k, |ui| {
        no(ui, k, "Cancel", then);
        if yes(ui, k, "Back up and update", ready && !alive) {
            cx.todo = Some(Do::Update(UpdateDo::Apply));
        }
    });
}

/// How the mods stand for the new version, and the wish to be told.
fn mod_list(ui: &mut egui::Ui, k: K, cx: &mut Cx, fits: &[ModFit], version: &str) {
    if fits.is_empty() {
        return;
    }
    let count = |f: fn(&Fit) -> bool| fits.iter().filter(|m| f(&m.fit)).count();
    let named = |fit: Fit| fits.iter().filter(move |m| m.fit == fit).map(|m| m.name.clone()).collect::<Vec<_>>();
    let fine = count(|f| *f == Fit::Fine);
    let updates = count(|f| matches!(f, Fit::Update(_)));
    Row::new(&format!("{fine} work as they are")).dot(panes::MI).thin().show(ui, k);
    Row::new(&format!("{updates} get an update")).dot(panes::CY).thin().show(ui, k);
    let waiting = named(Fit::NotReady);
    if !waiting.is_empty() {
        let sub = format!("{}. They'd be turned off, and their blocks would vanish from the world.", waiting.join(", "));
        Row::new(&format!("{} not ready for {version}", waiting.len())).sub(&sub).dot(panes::AM).thin().show(ui, k);
        let asked = cx.s.ready.as_ref().is_some_and(|r| r.minecraft == version && Some(&r.server) == cx.s.server.as_ref());
        panes::bt(ui, k, |ui| {
            if asked {
                panes::tag(ui, k, "You'll be told when they're ready", panes::MI);
            } else if panes::btn(ui, k, Btn::Line(panes::CY), "Tell me when they're ready").clicked() {
                if let Some(server) = cx.s.server.clone() {
                    cx.s.ready = Some(ReadyAsk::new(server, version.to_owned(), waiting.clone()));
                    cx.page.settings_changed = true;
                }
            }
        });
    }
    let unknown = named(Fit::Unknown);
    if !unknown.is_empty() {
        let sub = format!("{}. Left as they are.", unknown.join(", "));
        Row::new(&format!("{} not from Modrinth, not checked", unknown.len())).sub(&sub).dot(panes::MUT).thin().show(ui, k);
    }
}

fn commands(ui: &mut egui::Ui, k: K, cx: &mut Cx, then: &mut Then) {
    let alive = cx.page.alive();
    let online = cx.page.online();
    let players = &mut cx.page.players;
    panes::srch(ui, k, &mut players.search, "Like time, weather, give", |_| ());
    let needle = players.search.trim().to_lowercase();
    // Commands named like that first; then those that only mention it.
    let mut found: Vec<&String> = players.help.iter().filter(|u| u.to_lowercase().contains(&needle)).collect();
    found.sort_by_key(|u| !u.split(' ').next().unwrap_or_default().contains(needle.as_str()));
    let mut fill = None;
    let high = (ui.ctx().content_rect().height() * 0.4).max(k.l(160.0));
    panes::log(ui, k, "commands", high, true, |ui| {
        if found.is_empty() {
            panes::note(ui, k, "No command has that in it.");
        }
        for usage in found.iter().take(100) {
            // One line each: some (gamerule) list hundreds of choices.
            let short: String = usage.chars().take(90).collect();
            let short = if short.len() < usage.len() { format!("{short}\u{2026}") } else { short };
            if panes::lk(ui, k, &short).clicked() {
                fill = Some(format!("{} ", usage.split(' ').next().unwrap_or_default()));
            }
        }
        if found.len() > 100 {
            panes::note(ui, k, "Type more to see the rest.");
        }
    });
    if let Some(command) = fill {
        players.command = command;
    }
    panes::field(ui, k, "The command to send", &mut players.command, "Pick one above, or type it");
    panes::bt(ui, k, |ui| {
        for name in &online {
            if panes::btn(ui, k, Btn::Quiet, name).clicked() {
                if !players.command.is_empty() && !players.command.ends_with(' ') {
                    players.command.push(' ');
                }
                players.command.push_str(name);
                players.command.push(' ');
            }
        }
    });
    panes::gap(ui, k, 16.0);
    let ready = alive && !players.command.trim().is_empty();
    panes::acts(ui, k, |ui| {
        no(ui, k, "Close", then);
        if yes(ui, k, "Send command", ready) {
            let command = std::mem::take(&mut players.command).trim().to_owned();
            players.said = Some(format!("Sent: {command}"));
            cx.todo = Some(Do::Send(command));
            *then = Then::Close;
        }
    });
}

fn about(ui: &mut egui::Ui, k: K, info: &ServerInfo) {
    panes::fade(ui, k, &info.folder.display().to_string());
    if !info.looks_like_server() {
        panes::say(ui, k, 15.0, panes::AM, "This doesn't look like a Minecraft server folder.");
        return;
    }
    let starts = match &info.launch {
        Some(Launch::Jar(jar)) => format!("java -jar {jar}"),
        Some(Launch::Script(script)) => script.clone(),
        None => "Not found".to_owned(),
    };
    let eula = match info.eula {
        Eula::Accepted => "Accepted",
        Eula::NotAccepted => "Not accepted",
        Eula::Missing => "Not yet",
    };
    let mut facts = vec![("Version", info.summary()), ("Starts with", starts), ("EULA", eula.to_owned())];
    if let Some(p) = &info.properties {
        facts.push(("Port", p.port().to_string()));
        if let Some(motd) = p.get("motd").filter(|v| !v.is_empty()) {
            facts.push(("Message", mccp_core::motd::Motd::parse(motd).plain()));
        }
        for (key, label) in [("level-name", "World"), ("max-players", "Most players"), ("gamemode", "Game mode")] {
            if let Some(value) = p.get(key).filter(|v| !v.is_empty()) {
                facts.push((label, value.to_owned()));
            }
        }
    }
    for (label, value) in &facts {
        Row::new(label).sub(value).thin().show(ui, k);
    }
    for note in &info.notes {
        panes::say(ui, k, 14.0, panes::AM, note);
    }
}

/// "New server": the same steps as Banada Panel's form.
fn create(ctx: &egui::Context, k: K, cx: &mut Cx) {
    let egui = cx.page.egui.clone();
    let javas = cx.page.javas.clone();
    let taken = cx.page.others.ports.clone();
    let others = cx.page.others.folders.clone();
    let mut look_again = false;
    let mut cancel = false;
    let Some(c) = &mut cx.page.create else { return };
    let busy = c.busy();
    c.default_parent(cx.s.server.as_ref(), &others);
    let closed = panes::ask(ctx, k, "A new server", panes::CY, false, |ui| {
        new_server(ui, k, c, javas.as_deref(), &egui, &mut look_again);
        let minecraft = c.minecraft();
        let java = crate::create::java_for(&minecraft, javas.as_deref());
        if let Some(e) = &c.error {
            panes::say(ui, k, 15.0, panes::ER, e);
        }
        panes::gap(ui, k, 16.0);
        if busy {
            panes::loading(ui, k, &c.step);
            return;
        }
        panes::acts(ui, k, |ui| {
            if panes::btn_big(ui, k, Btn::Quiet, "Cancel").clicked() {
                cancel = true;
            }
            if panes::cta(ui, k, Cta::Small, "Create server", c.ready(java.as_ref())).clicked() {
                if let Some(java) = java.clone() {
                    c.begin(java, &taken, &egui);
                }
            }
        });
    });
    if look_again {
        cx.page.find_java(&egui);
    }
    // Closing never stops a server that is being made.
    if cancel || (closed && !busy) {
        cx.page.create = None;
    }
}

fn new_server(
    ui: &mut egui::Ui,
    k: K,
    c: &mut crate::create::CreateUi,
    javas: Option<&[mcprocess::JavaInstall]>,
    egui: &egui::Context,
    look_again: &mut bool,
) {
    use mccp_core::{mccreate, mcserver::Loader};
    let busy = c.busy();
    let kind = c.kind();
    if let Some((_, name, kind, minecraft)) = &c.pack {
        panes::says(ui, k, &format!("From the pack \"{name}\": {} for Minecraft {minecraft}.", kind.label()), "");
    } else {
        let names = mccreate::KINDS.map(Loader::label);
        let chosen = mccreate::KINDS.iter().position(|x| *x == kind).unwrap_or(0);
        if let Some(i) = panes::seg_fill(ui, k, &names, chosen) {
            if !busy {
                c.kind = Some(mccreate::KINDS[i]);
                c.version.clear();
            }
        }
        panes::fade(
            ui,
            k,
            match kind {
                Loader::Vanilla => "Plain Minecraft, from Mojang.",
                Loader::Fabric => "Light and quick to update, for mods.",
                Loader::NeoForge => "For big mod packs.",
                _ => "Runs plugins and is lighter on the PC.",
            },
        );
        let key = c.kind().label();
        c.ask_versions(egui);
        match c.versions.get(key) {
            None => panes::loading(ui, k, "Asking which versions there are\u{2026}"),
            Some(Err(e)) => {
                panes::say(ui, k, 15.0, panes::ER, e);
                if button(ui, k, !busy, Btn::Line(panes::CY), "Try again") {
                    c.versions.remove(key);
                }
            }
            Some(Ok(list)) => {
                if c.version.is_empty() {
                    c.version = list.first().cloned().unwrap_or_default();
                }
                let at = list.iter().position(|v| *v == c.version).unwrap_or(0);
                if let Some(i) = panes::pick(ui, k, "Minecraft", list, at) {
                    if !busy {
                        c.version = list[i].clone();
                    }
                }
            }
        }
    }
    panes::bt(ui, k, |ui| {
        if c.pack.is_some() {
            if button(ui, k, !busy, Btn::Quiet, "Don't use the pack") {
                c.pack = None;
            }
        } else if button(ui, k, !busy, Btn::Quiet, "Start from a Modrinth pack\u{2026}") {
            c.choose_pack();
        }
    });
    let how = panes::Field { label: "Name", hint: "Like The boys", disabled: busy, ..Default::default() };
    panes::input(ui, k, &mut c.name, how);
    let folder = c.folder().map_or_else(|| "Pick where its folder goes".to_owned(), |f| f.display().to_string());
    Row::new("Where").sub(&folder).sticker(Sticker::PlaceDepot).show_with(ui, k, |ui| {
        if panes::button(ui, k, Btn::Quiet, Size::Usual, "Change", "Change where the folder goes").clicked() && !busy {
            c.choose_parent();
        }
    });
    // Java: the newest found that is new enough.
    let minecraft = c.minecraft();
    if !minecraft.is_empty() && javas.is_some() {
        let need = mcprocess::required_java(&minecraft);
        if crate::create::java_for(&minecraft, javas).is_some() {
            panes::say(ui, k, 14.0, panes::MI, &format!("Java {need} or newer is needed, and it's on this PC."));
        } else {
            panes::say(ui, k, 14.0, panes::AM, &format!("This Minecraft needs Java {need}, which isn't on this PC yet."));
            panes::bt(ui, k, |ui| {
                if panes::lk(ui, k, "Get Java from Adoptium").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://adoptium.net/temurin/releases/?version={need}")));
                }
                *look_again = panes::btn(ui, k, Btn::Quiet, "Look again").clicked();
            });
        }
    }
    let mut eula = c.eula;
    if panes::sw(ui, k, &mut eula, "I accept Minecraft's EULA", "Mojang asks every server owner to").changed() && !busy {
        c.eula = eula;
    }
    panes::bt(ui, k, |ui| {
        if panes::lk(ui, k, "Read the EULA").clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(crate::EULA_URL));
        }
    });
}
