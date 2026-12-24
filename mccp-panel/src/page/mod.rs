//! Banada Admin's Server page, in the drawing's look. Banada Panel keeps the
//! page in `lib.rs`; what the two show and do is the same code. One file a
//! tab; `pops.rs` has the pop-ups (`create.rs` and `mcupdate.rs` the two long
//! ones) and `none.rs` what stands before there is a server.

mod backups;
mod console;
mod create;
mod mcupdate;
mod mods;
mod modsettings;
mod none;
mod overview;
mod players;
mod pops;
mod settings;
mod words;

use banada_ui::panes::{self, Btn, Page};
use eframe::egui;

use crate::{act, look_at, ConfigTarget, Do, McServerUi, Settings, Tab};
use mccp_core::mcprocess::State;

/// The tabs in the drawing's order.
const TABS: [(Tab, &str); 7] = [
    (Tab::Overview, "Overview"),
    (Tab::Console, "Console"),
    (Tab::Players, "Players"),
    (Tab::Mods, "Mods"),
    (Tab::ModSettings, "Mod settings"),
    (Tab::Settings, "Settings"),
    (Tab::Backups, "Backups"),
];

/// What only the new page remembers.
#[derive(Default)]
pub(crate) struct PageUi {
    pop: Option<pops::Pop>,
    console: console::Look,
    speed: overview::Speed,
    players: players::Look,
    mods_all: bool,
    settings: settings::Look,
    backups: backups::Look,
    /// Words to say in the game, on Overview.
    say: String,
    /// This PC's memory, asked once.
    memory: Option<Option<u64>>,
    /// A mod was just picked: bring its settings into view.
    mod_jump: bool,
}

/// In a small window the columns stand under each other and the page scrolls
/// as one, so what a click opened may be out of sight: bring it up, once.
fn jump_to(ui: &mut egui::Ui, p: Page, jump: &mut bool) {
    if !std::mem::take(jump) || !p.small {
        return;
    }
    let (top, seen) = (ui.cursor().min, ui.clip_rect());
    if top.y < seen.top() || top.y > seen.center().y {
        ui.scroll_to_rect(egui::Rect::from_min_size(top, egui::vec2(1.0, seen.height())), Some(egui::Align::Min));
    }
}

/// What every part of the page is drawn from, and what was pressed.
struct Cx<'a> {
    page: &'a mut McServerUi,
    s: &'a mut Settings,
    todo: Option<Do>,
    /// "Start anyway".
    anyway: Option<Do>,
}

/// A player's row, with their own face where the host knows it.
fn player_row<'a>(page: &McServerUi, name: &'a str, otherwise: banada_ui::sticker::Sticker) -> banada_ui::panes::Row<'a> {
    let row = banada_ui::panes::Row::new(name);
    match page.faces.get(&name.to_lowercase()) {
        Some(d) => row.buddy(*d),
        None => row.sticker(otherwise),
    }
}

impl McServerUi {
    /// Draw the page in the rest of the window.
    pub fn draw_page(&mut self, ui: &mut egui::Ui, s: &mut Settings, target: Option<&mut dyn ConfigTarget>) {
        self.egui = ui.ctx().clone();
        draw(self, ui, s, target);
    }
}

fn draw(page: &mut McServerUi, ui: &mut egui::Ui, s: &mut Settings, mut target: Option<&mut dyn ConfigTarget>) {
    let folder = look_at(page, s);
    let mut cx = Cx { page, s, todo: None, anyway: None };
    let k = panes::page(ui, "server", |ui, p| {
        let ready = folder.is_some() && cx.page.scan.as_ref().is_some_and(|scan| scan.info.is_ok());
        top(ui, p, &mut cx, ready);
        strips(ui, p, &mut cx);
        let Some(folder) = &folder else {
            none::draw(ui, p, &mut cx);
            return p.k;
        };
        if cx.page.scan.is_none() {
            panes::loading(ui, p.k, "Reading the server folder\u{2026}");
            return p.k;
        }
        if let Some(e) = cx.page.scan.as_ref().and_then(|scan| scan.info.as_ref().err()).cloned() {
            panes::say(ui, p.k, 15.0, panes::ER, &format!("Couldn't read this folder: {e}"));
            panes::fade(ui, p.k, &folder.display().to_string());
            panes::bt(ui, p.k, |ui| {
                if panes::btn(ui, p.k, Btn::Line(panes::CY), "Read it again").clicked() {
                    cx.todo = Some(Do::Refresh);
                }
                if panes::btn(ui, p.k, Btn::Quiet, "Choose another folder").clicked() {
                    cx.todo = Some(Do::Choose);
                }
            });
            return p.k;
        }
        match cx.page.tab {
            Tab::Overview => overview::draw(ui, p, &mut cx),
            Tab::Console => console::draw(ui, p, &mut cx),
            Tab::Players => players::draw(ui, p, &mut cx, folder),
            Tab::Mods => mods::draw(ui, p, &mut cx),
            Tab::ModSettings => modsettings::draw(ui, p, &mut cx, folder, &mut target),
            Tab::Settings => settings::draw(ui, p, &mut cx),
            Tab::Backups => backups::draw(ui, p, &mut cx, folder),
        }
        p.k
    });
    pops::draw(ui.ctx(), k, &mut cx);
    let Cx { page, s, todo, anyway } = cx;
    act(page, s, todo, anyway);
}

/// The tabs, how the server stands, and what starts and stops it.
fn top(ui: &mut egui::Ui, p: Page, cx: &mut Cx, ready: bool) {
    let k = p.k;
    let chosen = TABS.iter().position(|t| t.0 == cx.page.tab).unwrap_or(0);
    let mut picked = None;
    panes::bar(
        ui,
        p,
        |ui| {
            if ready {
                picked = panes::seg_tabs(ui, k, &TABS.map(|t| t.1), chosen);
            } else {
                panes::title(ui, p, "Server");
            }
        },
        |ui| {
            if ready {
                state_and_buttons(ui, p, cx);
            }
        },
    );
    if let Some(i) = picked {
        cx.page.tab = TABS[i].0;
    }
}

fn state_and_buttons(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let state = cx.page.state();
    let uptime = cx.page.process.as_ref().map(|r| r.uptime());
    let (mut words, color) = match state {
        Some(State::Starting) => ("Starting".to_owned(), panes::AM),
        Some(State::Running) => (uptime.map_or_else(|| "Running".into(), |t| format!("Running, {}", words::long(t))), panes::MI),
        Some(State::Stopping) => ("Stopping".to_owned(), panes::AM),
        Some(State::Stopped { crashed: true, .. }) => ("Crashed".to_owned(), panes::ER),
        _ => ("Stopped".to_owned(), panes::MUT),
    };
    let alive = cx.page.alive();
    if alive && cx.page.mod_settings.restart_needed() {
        words.push_str(" \u{b7} restart needed");
    }
    panes::st(ui, k, color, &words);
    if alive {
        let restart = if state == Some(State::Running) { Btn::Line(panes::CY) } else { Btn::Off };
        if panes::btn_big(ui, k, restart, "Restart").clicked() {
            cx.page.page.pop = Some(pops::Pop::restart());
        }
        let stop = if state == Some(State::Stopping) { Btn::Line(panes::ER) } else { Btn::Quiet };
        // While it is stopping, only ending it is left.
        let label = if state == Some(State::Stopping) { "End it now" } else { "Stop" };
        if panes::btn_big(ui, k, stop, label).clicked() {
            cx.page.page.pop = Some(if state == Some(State::Stopping) { pops::Pop::Kill } else { pops::Pop::Stop });
        }
    } else if cx.page.tab != Tab::Overview {
        // Overview's card has its own, and these tabs have theirs in coral.
        let coral = !matches!(cx.page.tab, Tab::Settings | Tab::Backups | Tab::ModSettings | Tab::Mods);
        let can = can_start(cx.page);
        let pressed = if coral {
            panes::cta(ui, k, panes::Cta::Small, "Start", can).clicked()
        } else {
            panes::btn_big(ui, k, if can { Btn::Line(panes::CY) } else { Btn::Off }, "Start").clicked()
        };
        if pressed {
            cx.todo = Some(Do::Start);
        }
    }
}

/// Is there something to start, and may it be?
fn can_start(page: &McServerUi) -> bool {
    !page.alive() && page.info().is_some_and(|i| i.launch.is_some() && i.eula == mccp_core::mcserver::Eula::Accepted)
}

/// What just happened, and what the app is doing or asking.
fn strips(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    if let Some(hold) = cx.page.hold.clone() {
        panes::warn(ui, k, panes::AM, &format!("{hold} Wait until that's done."), |_| ());
        panes::gap(ui, k, 14.0);
    }
    if let Some(warning) = cx.page.start_warning.clone().filter(|_| cx.page.asked_start.is_none()) {
        let fix = panes::warn(ui, k, panes::AM, &warning.line, |ui| panes::btn(ui, k, Btn::Line(panes::AM), &warning.fix).clicked());
        if fix {
            cx.page.fix_asked = true;
        }
        panes::gap(ui, k, 14.0);
    }
    if let Some(left) = cx.page.live.asked_left() {
        let words = format!("The server restarts in {}. Players have been warned.", words::left(left));
        if panes::warn(ui, k, panes::CY, &words, |ui| panes::btn(ui, k, Btn::Line(panes::CY), "Call it off").clicked()) {
            cx.page.call_off_restart();
        }
        panes::gap(ui, k, 14.0);
    }
    if let Some(version) = crate::ready::update_ready(cx.s).map(str::to_owned).filter(|_| cx.page.tab != Tab::Overview) {
        let words = format!("Every mod is ready for Minecraft {version}.");
        if panes::warn(ui, k, panes::MI, &words, |ui| panes::btn(ui, k, Btn::Line(panes::MI), "See Overview").clicked()) {
            cx.page.tab = Tab::Overview;
        }
        panes::gap(ui, k, 14.0);
    }
    // Why Start is greyed. Overview's card asks for it itself.
    let unaccepted = cx.page.info().is_some_and(|i| i.looks_like_server() && i.eula != mccp_core::mcserver::Eula::Accepted);
    if unaccepted && !cx.page.alive() && cx.page.tab != Tab::Overview {
        let words = "The server can\u{2019}t start until Minecraft\u{2019}s EULA is accepted.";
        if panes::warn(ui, k, panes::AM, words, |ui| panes::btn(ui, k, Btn::Line(panes::AM), "See Overview").clicked()) {
            cx.page.tab = Tab::Overview;
        }
        panes::gap(ui, k, 14.0);
    }
    // Pressing anyway left the same words as a message: once is enough.
    if let Some((text, is_error)) = cx.page.message.as_ref().filter(|m| !(unaccepted && m.0.contains("EULA"))) {
        panes::say(ui, k, 15.0, if *is_error { panes::ER } else { panes::MI }, text);
        panes::gap(ui, k, 14.0);
    }
}

/// A button that can't be pressed now looks it.
fn button(ui: &mut egui::Ui, k: panes::K, on: bool, look: Btn, words: &str) -> bool {
    panes::btn(ui, k, if on { look } else { Btn::Off }, words).clicked()
}
