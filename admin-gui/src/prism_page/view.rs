//! What the Minecraft page shows of a pack and its Prism link, in the Admin
//! style (`banada_ui::neon`): Prism, the server and friends as three panels
//! with arrows, then what changes, everything else, and this update.

use banada_admin::{
    mcserver::Loader,
    prism_sync::{Change, Dest, Look, ModChange},
};
use banada_ui::{
    self as kit,
    neon::{self, Col},
};
use eframe::egui::{self, pos2, vec2, Align, Color32, Layout, Rect, RichText, Sense, Stroke};

use super::{server_for, updating_words, PrismDo, PrismUi, Run, Seen, Step, Typed};
use crate::{app::App, theme::*};

/// From this width the three parts stand side by side.
const THREE_COLUMNS: f32 = 940.0;
/// From this width the changes and the rest stand side by side.
const TWO_COLUMNS: f32 = 640.0;
/// The narrowest one list of mods is.
const LIST_LEAST: f32 = 350.0;
/// Between two lists of mods.
const LIST_GAP: f32 = 24.0;
/// Inside one of the three panels.
const PANEL_PAD: egui::Vec2 = egui::Vec2::new(20.0, 15.0);
/// A mod's row, and one in the full list.
const ROW: f32 = 44.0;
const SHORT_ROW: f32 = 36.0;
/// The word after a mod ("UPDATE") and the dropdown after that.
const WORD: f32 = 46.0;
const DEST: f32 = 108.0;
/// The dropdown's arrow and the space before it.
const ARROW: f32 = 14.0;

// ------------------------------------------------------------------ Header ---

/// What the page's header needs to know about the shown pack.
pub struct Head {
    /// The coral button: its words, and whether it can be pressed.
    pub send: Option<(&'static str, bool)>,
    /// The pack is linked: "Check again", and whether it can be pressed.
    pub check: Option<bool>,
    /// Comparing with Prism right now.
    pub looking: bool,
    /// The pack is linked to Prism (or may be: not looked at yet).
    pub linked: bool,
    /// Prism's Minecraft version.
    pub minecraft: Option<String>,
}

fn is_looking(prism: &PrismUi, pack: &str) -> bool {
    prism.looking.as_ref().is_some_and(|l| l.pack == pack) || prism.waiting.iter().any(|(w, _)| w == pack)
}

fn running<'a>(prism: &'a PrismUi, pack: &str) -> Option<&'a Run> {
    prism.run.as_ref().filter(|r| r.pack == pack)
}

/// The button that sends the changes, by who gets them.
fn send_words(look: &Look) -> &'static str {
    match (look.for_friends(), look.for_server()) {
        (true, true) => "Update everyone",
        (false, true) => "Update the server",
        _ => "Update friends",
    }
}

pub fn head(app: &App, pack: &str, busy: bool) -> Head {
    let prism = &app.prism;
    let looking = is_looking(prism, pack);
    let run = running(prism, pack);
    let look = match (run, prism.seen.get(pack)) {
        (Some(r), _) => Some(&*r.look),
        (None, Some(Seen::Linked(l))) => Some(&**l),
        _ => None,
    };
    let ready = !busy && !looking;
    let send = match (run, look) {
        (Some(_), _) => Some(("Updating…", false)),
        (None, Some(l)) if !l.in_step() => Some((send_words(l), ready && (!l.for_friends() || prism.typed.chosen(l).is_ok()))),
        _ => None,
    };
    let linked = !matches!(prism.seen.get(pack), Some(Seen::NotLinked));
    Head {
        send,
        check: linked.then_some(ready && run.is_none()),
        looking: looking && look.is_some(),
        linked,
        minecraft: look.map(|l| l.info.minecraft_version.clone()),
    }
}

// ------------------------------------------------------------------ Picker ---

/// The panel for choosing an instance.
pub fn draw_picker(ui: &mut egui::Ui, app: &mut App, busy: bool) -> Option<PrismDo> {
    let mut todo = None;
    let picker = app.prism.picker.as_mut()?;
    neon::panel(ui, kit::accent(), |ui| {
        let title = match &picker.pack {
            Some(id) => format!("Link {id} to a Prism instance"),
            None => "New pack".to_owned(),
        };
        ui.label(RichText::new(title).font(bold(18.0)).color(kit::pal::text()));
        if picker.instances.is_empty() {
            ui.label(RichText::new("No Prism Launcher instances were found on this PC.").color(kit::pal::amber()));
        } else {
            ui.label(
                RichText::new("Prism stays the place where you change and test mods. Linking copies nothing yet: you see what would change first.")
                    .color(kit::pal::muted()),
            );
            ui.add_space(8.0);
            let width = ui.available_width().min(520.0);
            ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
                // Rounded like the fields, not filled.
                let widgets = &mut ui.visuals_mut().widgets;
                for look in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
                    look.corner_radius = neon::RADIUS.into();
                    look.weak_bg_fill = Color32::TRANSPARENT;
                }
                let choices: Vec<(String, String)> =
                    picker.instances.iter().enumerate().map(|(n, i)| (n.to_string(), format!("{} · {}", i.name, i.summary))).collect();
                let mut current = picker.chosen.to_string();
                if dropdown(ui, "prism-instance", &choices[picker.chosen].1, &choices, &mut current) {
                    picker.chosen = current.parse().unwrap_or(0);
                    picker.name = picker.instances[picker.chosen].name.clone();
                }
                if picker.pack.is_none() {
                    ui.add_space(8.0);
                    let label = field_label(ui, "Name friends see");
                    let width = ui.available_width();
                    neon::field(ui, "picker-name", &mut picker.name, width, !busy, "").labelled_by(label.id);
                }
            });
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            let ready = !busy && !picker.instances.is_empty() && !picker.name.trim().is_empty();
            if neon::call_to_action(ui, "Link", ready) {
                todo = Some(PrismDo::Link);
            }
            if picker.pack.is_none() && neon::text_action(ui, "Import a zip instead", !busy) {
                todo = Some(PrismDo::ImportZip);
            }
            if neon::text_action(ui, "Cancel", true) {
                todo = Some(PrismDo::CancelPick);
            }
        });
    });
    todo
}

// -------------------------------------------------------------------- Body ---

/// What the rows and lists need to know.
struct Page<'a> {
    id: &'a str,
    look: &'a Look,
    /// Choices can be changed.
    enabled: bool,
    /// The server is this pack's.
    has_server: bool,
    /// Why the server is left out, when this isn't its pack.
    friends_only: Option<String>,
    alive: bool,
    online: Vec<String>,
    run: Option<Running>,
}

/// Where an update has got to.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Stage {
    Copy,
    Stop,
    BackUp,
    Swap,
    Start,
    Send,
}

struct Running {
    stage: Stage,
    /// The server didn't start: its old mods are going back.
    undoing: bool,
    /// The server was on before.
    was_running: bool,
    seconds: u64,
    version: String,
    progress: String,
}

fn running_now(run: &Run, alive: bool, progress: String) -> Running {
    let (stage, undoing, seconds) = match &run.step {
        Step::Staging(_) => (Stage::Copy, false, 0),
        Step::Stopping(_) => (Stage::Stop, false, 0),
        Step::BackingUp(_) => (Stage::BackUp, false, 0),
        Step::Swapping(_) => (Stage::Swap, false, 0),
        Step::Starting { since, .. } => (Stage::Start, false, since.elapsed().as_secs()),
        Step::GivingUp { .. } | Step::Undoing { .. } => (Stage::Start, true, 0),
        Step::Publishing(_) => (Stage::Send, false, 0),
    };
    Running {
        stage,
        undoing,
        was_running: run.was_running || (matches!(run.step, Step::Staging(_)) && alive),
        seconds,
        version: run.chosen.as_ref().map(|c| c.version.clone()).unwrap_or_default(),
        progress,
    }
}

/// The shown pack's panels and columns.
pub fn draw(ui: &mut egui::Ui, app: &mut App, pack: &str, busy: bool) -> Option<PrismDo> {
    let mut todo = None;
    // What was typed for one pack's update is never sent with another's.
    if app.prism.typed_for.as_deref() != Some(pack) {
        app.prism.typed = Typed::default();
        app.prism.notes.clear();
        app.prism.filter.clear();
        app.prism.typed_for = Some(pack.to_owned());
    }
    let looking = is_looking(&app.prism, pack);
    let has_server = server_for(app, pack);
    // Why this pack's update leaves the server out, when it does.
    let friends_only = (!has_server).then(|| match app.prism.server_pack() {
        Some(other) => {
            let name = crate::minecraft_page::packs(app).into_iter().find(|p| p.id == other).and_then(|p| p.config.name);
            let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| other.to_owned());
            format!("Friends only. Your server goes with {name}. To move it here, unlink that pack, then press Link again.")
        }
        None => "Friends only. To include your server, press Link again.".to_owned(),
    });
    let alive = app.mcserver.panel.alive();
    let online = app.mcserver.panel.online();
    let progress = app.progress.clone().unwrap_or_default();
    let PrismUi { seen, run, filter, notes, typed, picker, .. } = &mut app.prism;
    let run = run.as_ref().filter(|r| r.pack == pack);
    let look = match (run, seen.get(pack)) {
        (Some(r), _) => &*r.look,
        (None, Some(Seen::Linked(look))) => &**look,
        (None, None) => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Comparing with Prism…").color(kit::pal::text_body()));
            });
            return None;
        }
        (None, Some(Seen::NotLinked)) => {
            neon::panel(ui, kit::accent(), |ui| {
                ui.label(RichText::new("Not linked to Prism").font(bold(22.0)).color(kit::pal::text()));
                ui.label(RichText::new("Link this pack to your Prism instance to update it from there, without exporting a zip.").color(kit::pal::muted()));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    if neon::text_action(ui, "Link to Prism…", !busy && !looking && picker.is_none()) {
                        todo = Some(PrismDo::Pick(Some(pack.to_owned())));
                    }
                    if neon::text_action(ui, "Delete pack", !busy) {
                        todo = Some(PrismDo::Delete(pack.to_owned()));
                    }
                });
            });
            return todo;
        }
        (None, Some(Seen::Failed(why))) => {
            neon::panel(ui, kit::pal::error(), |ui| {
                ui.label(RichText::new("Prism couldn't be read").font(bold(22.0)).color(kit::pal::error()));
                ui.add(egui::Label::new(RichText::new(why).color(kit::pal::text_body())).wrap());
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    let free = !busy && !looking;
                    if neon::text_action(ui, "Link again…", free && picker.is_none()) {
                        todo = Some(PrismDo::Pick(Some(pack.to_owned())));
                    }
                    if neon::text_action(ui, "Unlink", free) {
                        todo = Some(PrismDo::Unlink(pack.to_owned()));
                    }
                    if neon::text_action(ui, "Delete pack", !busy) {
                        todo = Some(PrismDo::Delete(pack.to_owned()));
                    }
                });
            });
            return todo;
        }
    };
    let enabled = !busy && !looking && run.is_none();
    let run = run.map(|r| running_now(r, alive, progress));
    let page = Page { id: pack, look, enabled, has_server, friends_only, alive, online, run };

    page.flow(ui);
    ui.add_space(14.0);

    let width = ui.available_width();
    let cols: &[Col] = if width >= THREE_COLUMNS {
        let (rest, update) = if width >= 1200.0 { (260.0, 310.0) } else { (260.0, 280.0) };
        &[Col::Share(1.0), Col::Fixed(rest), Col::Fixed(update)]
    } else if width >= TWO_COLUMNS {
        &[Col::Share(1.0), Col::Fixed(290.0)]
    } else {
        &[Col::Share(1.0)]
    };
    let three = cols.len() == 3;
    if cols.len() == 1 {
        // One column: what is about to happen comes first.
        page.this_update(ui, notes, typed);
        ui.add_space(24.0);
        page.changes(ui, filter, &mut todo);
        ui.add_space(24.0);
        page.rest(ui, filter, busy, &mut todo);
    } else {
        neon::sized_columns(ui, cols, 300.0, |ui, column| match column {
            0 => page.changes(ui, filter, &mut todo),
            1 if three => page.rest(ui, filter, busy, &mut todo),
            1 => {
                page.this_update(ui, notes, typed);
                ui.add_space(24.0);
                page.rest(ui, filter, busy, &mut todo);
            }
            _ => page.this_update(ui, notes, typed),
        });
    }
    todo
}

// ------------------------------------------------------------- Three places ---

struct Place {
    label: &'static str,
    big: String,
    tone: Color32,
    number: String,
    line: String,
}

fn who_is_online(alive: bool, online: &[String]) -> String {
    match (alive, online.len()) {
        (false, _) => "server is off".into(),
        (true, 0) => "nobody online".into(),
        (true, n) => format!("{n} online"),
    }
}

impl Page<'_> {
    fn places(&self) -> ([Place; 3], [bool; 2]) {
        let look = self.look;
        let changed = look.mods.len();
        let muted = kit::pal::muted();
        let (amber, mint, coral) = (kit::pal::amber(), kit::pal::mint(), kit::pal::coral());
        let prism = Place {
            label: "Prism",
            big: "Where you test".into(),
            tone: kit::accent(),
            number: plural(look.choices.len(), "mod"),
            line: match (changed, look.other_files()) {
                (0, 0) => "Nothing new".into(),
                (0, f) => format!("{} new or changed", plural(f, "file")),
                (1, _) => "1 mod is new or changed".into(),
                (n, _) => format!("{n} mods are new or changed"),
            },
        };

        let to_change = look.mods.iter().filter(|m| m.server).count();
        let count = if self.has_server { plural(look.server_mods, "mod") } else { String::new() };
        let place = |big: &str, tone, line: String| Place { label: "Server", big: big.into(), tone, number: count.clone(), line };
        let online = who_is_online(self.alive, &self.online);
        let mut server = if !self.has_server {
            place("Not in this pack", muted, "Updates here go to friends only".into())
        } else if look.server_blocked.is_some() {
            place("Can't be updated", amber, "Its version doesn't match".into())
        } else if look.for_server() {
            place("Behind", amber, format!("{} to change · {online}", plural(to_change, "mod")))
        } else if !look.drift.is_empty() {
            place("Changed there", amber, format!("{} changed on the server itself", plural(look.drift.len(), "mod")))
        } else {
            place("Up to date", mint, if self.alive { format!("Running · {online}") } else { "The server is off".into() })
        };

        let mut what = Vec::new();
        let mods = look.mods.iter().filter(|m| m.friends).count();
        if mods > 0 {
            what.push(plural(mods, "mod"));
        }
        if look.other_files() > 0 {
            what.push(plural(look.other_files(), "file"));
        }
        let version = look.details.published.clone();
        let place = |big: &str, tone, line: String| {
            Place { label: "Friends", big: big.into(), tone, number: version.clone().unwrap_or_default(), line }
        };
        let mut friends = if version.is_none() {
            place("Nothing yet", amber, "The pack was never published".into())
        } else if !what.is_empty() {
            place("Behind", amber, format!("{} to change", what.join(" and ")))
        } else if look.for_friends() {
            place("Behind", amber, "A new version or author to send".into())
        } else if !look.behind.is_empty() {
            place("Behind", amber, "They don't have what the server has".into())
        } else {
            place("Up to date", mint, "They have what's in Prism".into())
        };

        let mut lit = [false; 2];
        if let Some(run) = &self.run {
            let for_server = look.for_server();
            lit = [for_server && run.stage < Stage::Send, run.stage == Stage::Send || !for_server];
            if for_server {
                let (big, line) = match run.stage {
                    _ if run.undoing => ("Not starting", "Putting its old mods back".to_owned()),
                    Stage::Copy => ("Getting ready", "Copying from Prism".to_owned()),
                    Stage::Stop => ("Restarting now", "Stopping".to_owned()),
                    Stage::BackUp => ("Restarting now", "Backing up the world".to_owned()),
                    Stage::Swap => ("Restarting now", "Putting in its new mods".to_owned()),
                    Stage::Start => ("Restarting now", format!("Starting with its new mods, {} s", run.seconds)),
                    Stage::Send => ("Up to date", "It started with its new mods".to_owned()),
                };
                let big = if !run.was_running && big == "Restarting now" { "Starting now" } else { big };
                server.big = big.into();
                server.tone = if run.stage == Stage::Send { mint } else { coral };
                server.line = line;
            }
            if look.for_friends() {
                let sending = run.stage == Stage::Send;
                friends.big = if sending { "Updating now".into() } else if for_server { "Waiting for the server".into() } else { "Getting ready".into() };
                friends.tone = if sending { coral } else { muted };
                friends.line = if sending || !for_server {
                    format!("Sending {}", run.version)
                } else {
                    format!("Get {} once the server is up", run.version)
                };
            }
        }
        ([prism, server, friends], lit)
    }

    /// Prism → Server → Friends, side by side, all one height.
    fn flow(&self, ui: &mut egui::Ui) {
        let (places, lit) = self.places();
        let room = ui.available_width();
        // Room above for the glow.
        ui.add_space(8.0);
        let arrow = (room * 0.07).clamp(26.0, 120.0);
        let gap = if room >= 900.0 { 16.0 } else { 8.0 };
        let width = ((room - 2.0 * (arrow + 2.0 * gap)) / 3.0).floor();
        let pad = if width >= 240.0 { PANEL_PAD } else { vec2(12.0, PANEL_PAD.y) };
        let inside = width - 2.0 * pad.x;
        let big_size = if width >= 290.0 { 25.0 } else { 20.0 };
        let wrapped = |words: &str, font: egui::FontId, color: Color32| ui.painter().layout(words.to_owned(), font, color, inside);
        let laid: Vec<_> = places
            .iter()
            .map(|p| {
                let label = ui.painter().layout_job(kit::spaced_job(&p.label.to_uppercase(), mono(12.0), kit::accent(), 0.14));
                [
                    (label, 0.0),
                    (wrapped(&p.big, bold(big_size), p.tone), 7.0),
                    (wrapped(&p.number, mono(14.0), kit::pal::text()), 5.0),
                    (wrapped(&p.line, regular(14.0), kit::pal::muted()), 5.0),
                ]
            })
            .collect();
        let height = laid
            .iter()
            .map(|parts| parts.iter().filter(|(g, _)| !g.text().is_empty()).map(|(g, above)| g.size().y + above).sum::<f32>())
            .fold(0.0, f32::max)
            + 2.0 * pad.y;
        let (all, _) = ui.allocate_exact_size(vec2(room, height), Sense::hover());
        let mut x = all.left();
        for (i, (place, parts)) in places.iter().zip(laid).enumerate() {
            let rect = Rect::from_min_size(pos2(x, all.top()), vec2(width, height));
            neon::outline(ui.painter(), rect, neon::PANEL_RADIUS, place.tone);
            let mut y = rect.top() + pad.y;
            for (galley, above) in parts {
                if galley.text().is_empty() {
                    continue;
                }
                y += above;
                let size = galley.size().y;
                ui.painter().galley(pos2(rect.left() + pad.x, y), galley, kit::pal::text());
                y += size;
            }
            let said = format!("{}: {}. {}. {}", place.label, place.big, place.number, place.line);
            ui.interact(rect, ui.scope_id().with(("place", i)), Sense::hover())
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
            x += width;
            if i < 2 {
                neon::flow_arrow(ui, Rect::from_min_size(pos2(x + gap, all.top()), vec2(arrow, height)), lit[i]);
                x += arrow + 2.0 * gap;
            }
        }
        ui.add_space(8.0);
    }
}

// ----------------------------------------------------------------- Changes ---

/// "1.2.1 → 1.2.3", or what there is of it.
fn versions(m: &ModChange) -> (String, String) {
    match (&m.old, &m.new) {
        (Some(a), Some(b)) if a == b && m.change == Change::Updated => (format!("{a} (built again)"), format!("{a} (built again)")),
        // The short way leaves out what follows a "+" (which game, which build).
        (Some(a), Some(b)) if a != b => (format!("{a} → {b}"), format!("→ {}", b.split('+').next().unwrap_or(b))),
        (a, b) => {
            let one = b.as_ref().or(a.as_ref()).cloned().unwrap_or_default();
            (one.clone(), one)
        }
    }
}

fn word(change: Change) -> (&'static str, Color32) {
    match change {
        Change::Added => ("NEW", kit::pal::mint()),
        Change::Updated => ("UPDATE", kit::accent()),
        Change::Removed => ("REMOVED", kit::pal::amber()),
        Change::TurnedOn => ("ON", kit::pal::mint()),
        Change::TurnedOff => ("OFF", kit::pal::amber()),
    }
}

/// A row's name and version in `room` from `left`: neither is cut in the
/// middle, the shorter way of saying the version is tried first, and what
/// doesn't fit is said in full on hover.
fn name_and_version(ui: &mut egui::Ui, row: Rect, left: f32, room: f32, name: &str, full: &str, short: &str) {
    const GAP: f32 = 9.0;
    let measure = |words: &str, font: egui::FontId| ui.painter().layout_no_wrap(words.to_owned(), font, Color32::WHITE).size().x;
    let (name_wide, mut version) = (measure(name, bold(14.0)), full);
    if name_wide + GAP + measure(version, mono(11.0)) > room {
        version = short;
    }
    let version_wide = measure(version, mono(11.0));
    // The name comes first; the version gets what it leaves.
    let name_room = name_wide.min(room);
    let name_galley = neon::one_line(ui, name, bold(14.0), kit::pal::text(), name_room);
    let name_end = left + name_galley.size().x;
    let middle = row.center().y;
    ui.painter().galley(pos2(left, middle - name_galley.size().y / 2.0), name_galley, kit::pal::text());
    let version_room = left + room - name_end - GAP;
    let cut = version_wide > version_room + 0.5 || name_wide > name_room + 0.5 || version != full;
    if version_room >= 28.0 && !version.is_empty() {
        let galley = neon::one_line(ui, version, mono(11.0), kit::pal::muted(), version_room);
        ui.painter().galley(pos2(name_end + GAP, middle - galley.size().y / 2.0 + 1.0), galley, kit::pal::muted());
    }
    if cut {
        let over = Rect::from_min_max(pos2(left, row.top()), pos2(left + room, row.bottom()));
        ui.interact(over, ui.scope_id().with(("whole", name, full)), Sense::hover()).on_hover_text(format!("{name}\n{full}"));
    }
}

/// How many lists of at least `LIST_LEAST` go side by side, at most `most`.
fn lists(room: f32, most: usize) -> usize {
    (((room + LIST_GAP) / (LIST_LEAST + LIST_GAP)).floor() as usize).clamp(1, most)
}

impl Page<'_> {
    /// A dropdown of where a mod goes, or just the words.
    fn dest(&self, ui: &mut egui::Ui, name: &str, key: &str, dest: Dest, options: Option<&[Dest]>, todo: &mut Option<PrismDo>) {
        match options {
            Some(options) => {
                if let Some(picked) = neon::quiet_choice(ui, name, dest, options, Dest::label, DEST, self.enabled) {
                    *todo = Some(PrismDo::Dest(self.id.to_owned(), key.to_owned(), picked));
                }
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(vec2(DEST, 28.0), Sense::hover());
                let at = pos2(rect.right() - ARROW, rect.center().y);
                ui.painter().text(at, egui::Align2::RIGHT_CENTER, dest.label(), regular(12.0), kit::pal::muted());
            }
        }
    }

    /// One row of the lists: a dot, the name and version, a word, where it goes.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        ui: &mut egui::Ui,
        width: f32,
        height: f32,
        name: &str,
        version: (&str, &str),
        tag: Option<(&str, Color32)>,
        key: &str,
        dest: Dest,
        options: Option<&[Dest]>,
        todo: &mut Option<PrismDo>,
    ) {
        let (row, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let said = [name, tag.map_or("", |t| t.0), version.0].join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
        let color = tag.map_or(kit::pal::muted(), |t| t.1);
        ui.painter().circle_filled(pos2(row.left() + 3.0, row.center().y), 3.0, color);
        let mut right = row.right() - DEST;
        if let Some((word, color)) = tag {
            ui.painter().text(pos2(right - 6.0, row.center().y), egui::Align2::RIGHT_CENTER, word, mono(11.0), color);
            right -= WORD + 9.0;
        }
        let left = row.left() + 15.0;
        name_and_version(ui, row, left, (right - left - 6.0).max(40.0), name, version.0, version.1);
        let at = Rect::from_min_size(pos2(row.right() - DEST, row.center().y - 14.0), vec2(DEST, 28.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at).id_salt(("dest", key)));
        self.dest(&mut child, name, key, dest, options, todo);
        ui.painter().hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, kit::look().line_soft));
    }

    /// Rows in as many lists as fit, filled across.
    fn in_lists(ui: &mut egui::Ui, count: usize, most: usize, mut row: impl FnMut(&mut egui::Ui, usize, f32)) {
        let room = ui.available_width();
        let across = lists(room, most);
        let width = ((room - LIST_GAP * (across - 1) as f32) / across as f32).floor();
        ui.spacing_mut().item_spacing = vec2(LIST_GAP, 0.0);
        for line in 0..count.div_ceil(across) {
            ui.horizontal(|ui| {
                for i in line * across..((line + 1) * across).min(count) {
                    row(ui, i, width);
                }
            });
        }
    }

    /// The left column: the changed mods, or what there is instead.
    fn changes(&self, ui: &mut egui::Ui, filter: &mut String, todo: &mut Option<PrismDo>) {
        let look = self.look;
        if !look.mods.is_empty() {
            let n = look.mods.len();
            neon::heading(ui, &format!("{} to update", plural(n, "mod")), |_| ());
            ui.add_space(4.0);
            Self::in_lists(ui, n, 2, |ui, i, width| {
                let m = &look.mods[i];
                let (full, short) = versions(m);
                // One that is gone from Prism has nowhere left to go.
                let options = (m.new.is_some() || m.change != Change::Removed).then_some(m.options);
                self.row(ui, width, if neon::compact() { SHORT_ROW } else { ROW }, &m.name, (&full, &short), Some(word(m.change)), &m.key, m.dest, options, todo);
            });
            return;
        }
        if look.other_files() > 0 {
            neon::heading(ui, &format!("{} to update", plural(look.other_files(), "file")), |_| ());
            ui.add_space(8.0);
            self.files(ui);
            ui.add_space(24.0);
        } else {
            let (words, tone) = if look.in_step() {
                ("Everyone has what's in Prism.", kit::pal::mint())
            } else {
                ("Only the version or author changes.", kit::pal::text())
            };
            ui.add(egui::Label::new(RichText::new(words).font(bold(22.0)).color(tone)).wrap());
            if look.in_step() {
                let next = "Change and test mods in Prism. What's new shows up here.";
                ui.add(egui::Label::new(RichText::new(next).color(kit::pal::muted())).wrap());
            }
            ui.add_space(18.0);
        }
        neon::heading(ui, &format!("Where each mod goes · {}", plural(look.choices.len(), "mod")), |_| ());
        ui.add_space(8.0);
        self.all_mods(ui, filter, todo, 3);
    }

    /// Every mod in Prism, with a finder.
    fn all_mods(&self, ui: &mut egui::Ui, filter: &mut String, todo: &mut Option<PrismDo>, most: usize) {
        let width = ui.available_width().min(320.0);
        neon::field(ui, "find-mod", filter, width, true, "Find a mod");
        ui.add_space(4.0);
        let find = filter.trim().to_lowercase();
        let found: Vec<_> = self.look.choices.iter().filter(|m| m.name.to_lowercase().contains(&find)).collect();
        if found.is_empty() {
            ui.label(RichText::new("No mod is called that.").color(kit::pal::muted()));
        }
        Self::in_lists(ui, found.len(), most, |ui, i, width| {
            let m = found[i];
            let version = m.version.clone().unwrap_or_default();
            self.row(ui, width, SHORT_ROW, &m.name, (&version, &version), None, &m.key, m.dest, Some(m.options), todo);
        });
    }

    /// The settings and other files that change for friends.
    fn files(&self, ui: &mut egui::Ui) {
        let look = self.look;
        for (word, list) in [("New", &look.added), ("Changed", &look.changed), ("Removed", &look.removed)] {
            if list.is_empty() {
                continue;
            }
            ui.label(RichText::new(format!("{word} · {}", plural(list.len(), "file"))).font(bold(14.0)).color(kit::pal::text()));
            file_list(ui, list);
            ui.add_space(8.0);
        }
    }
}

fn file_list(ui: &mut egui::Ui, files: &[String]) {
    const MOST: usize = 60;
    for file in files.iter().take(MOST) {
        // Nearly all are in the game's folder, so its name says nothing. Cut
        // at the end, and whole on hover.
        let file = file.strip_prefix("minecraft/").or_else(|| file.strip_prefix(".minecraft/")).unwrap_or(file);
        ui.add(egui::Label::new(RichText::new(file).font(mono(11.0)).color(kit::pal::text_body())).truncate());
    }
    if files.len() > MOST {
        ui.label(RichText::new(format!("and {} more", files.len() - MOST)).color(kit::pal::muted()));
    }
}

fn quiet(ui: &mut egui::Ui, words: &str) {
    ui.add(egui::Label::new(RichText::new(words).size(13.0).color(kit::pal::muted())).wrap());
}

fn note(ui: &mut egui::Ui, words: &str, color: Color32) {
    ui.add(egui::Label::new(RichText::new(words).size(13.0).color(color)).wrap());
}

// --------------------------------------------------------- Everything else ---

impl Page<'_> {
    fn rest(&self, ui: &mut egui::Ui, filter: &mut String, busy: bool, todo: &mut Option<PrismDo>) {
        let look = self.look;
        let salt = |what: &str| format!("{what}-{}", self.id);
        neon::heading(ui, "Everything else", |_| ());
        ui.spacing_mut().item_spacing.y = 4.0;
        let files = look.added.len() + look.changed.len() + look.removed.len();
        // Without mods to show, the files are in the left column already.
        if files > 0 && !look.mods.is_empty() {
            neon::fold(ui, &salt("files"), "Quests, menus and settings", &plural(files, "file"), false, |ui| self.files(ui));
        }
        if !look.settings_differ.is_empty() {
            neon::fold(ui, &salt("differ"), "Different on the server", &plural(look.settings_differ.len(), "file"), false, |ui| {
                quiet(ui, "The server's settings count when you play there. Nothing is copied.");
                file_list(ui, &look.settings_differ);
            });
        }
        if !look.stops.is_empty() {
            neon::fold(ui, &salt("stops"), "Will stop shipping", &plural(look.stops.len(), "file"), false, |ui| {
                quiet(ui, "Friends have these now, but you unticked them in Prism's export list (.packignore).");
                for file in look.stops.iter().take(30) {
                    kit::split_row(
                        ui,
                        |ui| {
                            ui.add_space(6.0);
                            ui.add(egui::Label::new(RichText::new(file).font(mono(11.0)).color(kit::pal::text_body())).truncate());
                        },
                        |ui| {
                            if neon::text_action(ui, "Keep", self.enabled) {
                                *todo = Some(PrismDo::Keep(self.id.to_owned(), vec![file.clone()]));
                            }
                        },
                    );
                }
                if look.stops.len() > 30 {
                    quiet(ui, &format!("and {} more", look.stops.len() - 30));
                }
            });
        }
        if !look.drift.is_empty() {
            neon::fold(ui, &salt("drift"), "Changed on the server", &plural(look.drift.len(), "mod"), false, |ui| {
                quiet(ui, "These stay as they are unless you choose Prism's.");
                for d in &look.drift {
                    ui.label(RichText::new(&d.name).font(bold(14.0)).color(kit::pal::text()));
                    let server = d.server.as_deref().unwrap_or("not there");
                    ui.add(egui::Label::new(RichText::new(format!("Prism {} · server {server}", d.prism)).font(mono(11.0)).color(kit::pal::muted())).wrap());
                    if neon::text_action(ui, "Use Prism's", self.enabled) {
                        *todo = Some(PrismDo::UsePrisms(self.id.to_owned(), d.key.clone()));
                    }
                }
            });
        }
        // Without changed mods, the full list is in the left column already.
        if !look.mods.is_empty() {
            neon::fold(ui, &salt("all"), "Where each mod goes", &plural(look.choices.len(), "mod"), false, |ui| {
                quiet(ui, "Taking the server off a mod leaves the server's own copy where it is.");
                egui::ScrollArea::vertical().id_salt(("every-mod", self.id)).max_height(420.0).show(ui, |ui| {
                    self.all_mods(ui, filter, todo, 1);
                });
            });
        }
        let loader = look.info.loader.clone().unwrap_or_else(|| Loader::Vanilla.label().to_owned());
        neon::fold(ui, &salt("link"), "Prism link", &format!("{} {loader}", look.info.minecraft_version), false, |ui| {
            quiet(ui, &format!("Linked to {}.", look.instance_name));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                if neon::text_action(ui, "Link again…", self.enabled) {
                    *todo = Some(PrismDo::Pick(Some(self.id.to_owned())));
                }
                if neon::text_action(ui, "Unlink", self.enabled) {
                    *todo = Some(PrismDo::Unlink(self.id.to_owned()));
                }
                if neon::text_action(ui, "Delete pack", !busy) {
                    *todo = Some(PrismDo::Delete(self.id.to_owned()));
                }
            });
        });
    }
}

// ------------------------------------------------------------- This update ---

impl Page<'_> {
    fn this_update(&self, ui: &mut egui::Ui, notes: &mut String, typed: &mut Typed) {
        let look = self.look;
        ui.spacing_mut().item_spacing.y = 4.0;
        if let Some(run) = &self.run {
            self.steps(ui, run);
            return;
        }
        if look.in_step() {
            neon::heading(ui, "Last update", |_| ());
            match &look.details.published {
                Some(version) => {
                    let by = if look.details.author.is_empty() { String::new() } else { format!(" by {}", look.details.author) };
                    ui.add(egui::Label::new(RichText::new(format!("Friends have {version}{by}.")).color(kit::pal::text())).wrap());
                }
                None => quiet(ui, "Nothing was published yet."),
            }
            quiet(ui, "Nothing to send.");
            self.notes(ui);
            return;
        }
        neon::heading(ui, "This update", |_| ());
        ui.add_space(4.0);
        if look.for_friends() {
            self.details(ui, typed);
            ui.add_space(6.0);
            let label = field_label(ui, "What's new, for friends");
            let width = ui.available_width();
            neon::field(ui, "whats-new", notes, width, self.enabled, "e.g. Added Create").labelled_by(label.id);
            ui.add_space(14.0);
        }
        neon::heading(ui, "What will happen", |_| ());
        ui.add_space(4.0);
        let mut lines = Vec::new();
        if look.for_server() {
            lines.push(match (self.alive, &self.online[..]) {
                (false, _) => "The server is off. It starts once to check the new mods, then stops again.".to_owned(),
                (true, []) => "The server restarts with its new mods. Nobody is online.".to_owned(),
                (true, names) => format!("The server restarts with its new mods. Online now: {}.", names.join(", ")),
            });
            let leaving: Vec<&str> = look.leaves_server().map(|m| m.name.as_str()).collect();
            if !leaving.is_empty() {
                lines.push(format!(
                    "The world is backed up first. Without {}, any of its blocks and items disappear from the world for good.",
                    leaving.join(", ")
                ));
            }
            if look.for_friends() {
                lines.push("Friends get the update once the server is up.".to_owned());
            }
        } else {
            lines.push("Friends get the update. The server isn't touched.".to_owned());
        }
        for (n, line) in lines.iter().enumerate() {
            ui.horizontal_top(|ui| {
                let (number, _) = ui.allocate_exact_size(vec2(16.0, 20.0), Sense::hover());
                ui.painter().text(number.left_center(), egui::Align2::LEFT_CENTER, n + 1, mono(13.0), kit::accent());
                ui.add(egui::Label::new(RichText::new(line).size(14.0).color(kit::pal::text())).wrap());
            });
        }
        if look.for_server() {
            ui.add_space(4.0);
            quiet(ui, if look.for_friends() {
                "If the server won't start, its old mods go back and friends get nothing."
            } else {
                "If it won't start, its old mods go back."
            });
        }
        self.notes(ui);
    }

    /// What else the owner should know before pressing the button.
    fn notes(&self, ui: &mut egui::Ui) {
        let look = self.look;
        ui.add_space(4.0);
        if let Some(why) = &look.server_blocked {
            note(ui, why, kit::pal::amber());
        } else if let Some(why) = &self.friends_only {
            quiet(ui, why);
        }
        if !look.behind.is_empty() {
            note(ui, &format!("Friends don't have what the server has: {}.", look.behind.join(", ")), kit::pal::amber());
        }
        if look.game_open {
            quiet(ui, "Minecraft is open. Settings it saves when it closes come along with the next update.");
        }
        if let Some(words) = &look.details.note {
            note(ui, words, kit::pal::amber());
        }
        if look.details.prism_behind() {
            let what = match (&look.details.tell_version, &look.details.tell_author) {
                (Some(v), None) => format!("version {v}"),
                (Some(v), Some(_)) => format!("version {v} and the author"),
                _ => "the author".to_owned(),
            };
            quiet(ui, &format!("Prism gets {what} once it's closed."));
        }
    }

    /// The next update's version and author. Prism gets them too.
    fn details(&self, ui: &mut egui::Ui, typed: &mut Typed) {
        let d = &self.look.details;
        let width = ui.available_width();
        const VERSION: f32 = 110.0;
        const GAP: f32 = 12.0;
        let one = |ui: &mut egui::Ui, label: &str, salt: &str, width: f32, typed: &mut Option<String>, offered: &str, clash: &Option<(String, String)>| {
            ui.vertical(|ui| {
                ui.set_width(width);
                let name = field_label(ui, label);
                let mut text = typed.clone().unwrap_or_else(|| offered.to_owned());
                if neon::field(ui, salt, &mut text, width, self.enabled, "").labelled_by(name.id).changed() {
                    *typed = Some(text);
                }
                let Some((prisms, ours)) = clash else { return };
                note(ui, "Changed in both places. Which one?", kit::pal::amber());
                for (whose, value) in [("Prism's", prisms), ("Banada's", ours)] {
                    let value_words = if value.is_empty() { "(empty)" } else { value };
                    if kit::link(ui, &format!("{whose}: {value_words}"), kit::accent(), self.enabled) {
                        *typed = Some(value.clone());
                    }
                }
            });
        };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            one(ui, "Version", "version", VERSION, &mut typed.version, &d.version, &d.version_clash);
            one(ui, "Author", "author", width - VERSION - GAP, &mut typed.author, &d.author, &d.author_clash);
        });
        if let Err(why) = typed.chosen(self.look) {
            note(ui, &why, kit::pal::error());
        }
    }

    /// The update as it goes: a tick for each step done.
    fn steps(&self, ui: &mut egui::Ui, run: &Running) {
        let look = self.look;
        neon::heading(ui, updating_words(look), |_| ());
        ui.add_space(6.0);
        let send = format!("Send {} to friends", run.version);
        let sending = format!("Sending {} to friends", run.version);
        let mut steps: Vec<(Stage, &str, &str, &str)> = vec![(Stage::Copy, "Copying from Prism", "Copied from Prism", "Copy from Prism")];
        if look.for_server() {
            steps.push(if run.was_running {
                (Stage::Stop, "Warning players, stopping the server", "Players warned, server stopped", "Warn players, stop the server")
            } else {
                (Stage::Stop, "Checking the server is off", "The server was off", "Check the server is off")
            });
            if look.leaves_server().next().is_some() {
                steps.push((Stage::BackUp, "Backing up the world", "World backed up", "Back up the world"));
            }
            steps.push((Stage::Swap, "Putting the new mods in", "New mods put in", "Put the new mods in"));
            steps.push((Stage::Start, "Starting the server", "Server started", "Start the server"));
        }
        if look.for_friends() {
            steps.push((Stage::Send, &sending, "Sent to friends", &send));
        }
        for (stage, doing, done, todo) in steps {
            let (words, state) = match stage.cmp(&run.stage) {
                std::cmp::Ordering::Less => (done, Mark::Done),
                std::cmp::Ordering::Equal if run.undoing => ("The server didn't start", Mark::Failed),
                std::cmp::Ordering::Equal => (doing, Mark::Now),
                std::cmp::Ordering::Greater => (todo, Mark::Later),
            };
            step(ui, words, state);
        }
        if run.undoing {
            step(ui, "Putting the old mods back", Mark::Now);
        }
        // A copy and a backup count as they go; the server panel times the start.
        if !run.progress.is_empty() && run.stage < Stage::Swap {
            ui.add_space(2.0);
            quiet(ui, &run.progress);
        }
        if look.for_server() {
            ui.add_space(6.0);
            quiet(ui, if look.for_friends() {
                "If the server won't start, its old mods go back and friends get nothing."
            } else {
                "If it won't start, its old mods go back."
            });
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Done,
    Now,
    Failed,
    Later,
}

/// One step: a tick, a coral dot, a cross or a ring, then what it is.
fn step(ui: &mut egui::Ui, words: &str, state: Mark) {
    ui.horizontal_top(|ui| {
        let (at, _) = ui.allocate_exact_size(vec2(18.0, 24.0), Sense::hover());
        let c = pos2(at.left() + 6.0, at.center().y);
        let painter = ui.painter();
        match state {
            Mark::Done => {
                let points = vec![c + vec2(-5.0, 0.0), c + vec2(-1.5, 3.5), c + vec2(5.0, -4.0)];
                painter.add(egui::Shape::line(points, Stroke::new(1.6, kit::pal::mint())));
            }
            Mark::Now => {
                painter.circle_filled(c, 3.5, kit::pal::coral());
            }
            Mark::Failed => {
                let stroke = Stroke::new(1.6, kit::pal::error());
                painter.line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], stroke);
                painter.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], stroke);
            }
            Mark::Later => {
                painter.circle_stroke(c, 3.5, Stroke::new(1.0, kit::pal::muted()));
            }
        }
        let (font, color) = match state {
            Mark::Now => (bold(15.0), kit::pal::text()),
            Mark::Later => (regular(15.0), kit::pal::muted()),
            _ => (regular(15.0), kit::pal::text()),
        };
        ui.add_space(0.0);
        ui.vertical(|ui| {
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(words).font(font).color(color)).wrap());
        });
    });
}
