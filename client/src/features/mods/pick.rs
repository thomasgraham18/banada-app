//! The picked mod's column: the toolbox, what the mod is, and its buttons or
//! the install under way.

use banada_ui::{
    self as kit,
    crate_art::{self, Stand},
    fit::{self, parts, Button, Part, Under},
    mono, mono_bold, pal, text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, Rect, Sense, Stroke, StrokeKind, UiBuilder};

use super::{
    job::{Job, Outcome, STEPS},
    page::{link, para, words_wide, Canvas},
    view::*,
    Action, Mods, NoteKind, Row,
};

/// Draws the column at the top of `at` (px). `drop` gets the box a crate is
/// dropped in. Returns the column's foot.
pub(super) fn show(mods: &mut Mods, ui: &mut egui::Ui, c: Canvas, rows: &[Row], at: Rect, drop: &mut Rect, action: &mut Option<Action>) -> f32 {
    let visible = visible_packs(rows, &mods.selected_game, mods.tab, &mods.filter);
    let Some(row) = visible.into_iter().find(|r| r.view.entry.id == mods.selected_pack) else {
        return at.top();
    };
    let painter = ui.painter().clone();
    let (x, width) = (at.left(), at.width());
    let mut y = at.top();
    let view = &row.view;
    let id = &view.entry.id;
    let job = mods.job.as_ref().filter(|j| j.pack_id == *id);
    let running = job.filter(|j| j.running());
    let busy = mods.busy.as_ref().filter(|b| b.game_id == *id);
    let status = status_of(view);
    let main = primary_action(row);

    *drop = toolbox(mods, ui, c, row, running.is_some(), Rect::from_min_size(pos2(x, y), vec2(width, 0.0)));
    y += drop.height() / c.px.k + 14.0;

    let size = if c.small { 25.0 } else { 29.0 };
    y += para(&painter, c, x, y, width, text_strong, size, pal::text(), &view.entry.name) + 12.0;
    match &view.info {
        Some(info) if !info.description.is_empty() => y += para(&painter, c, x, y, width, text, 18.0, pal::text_body(), &info.description) + 12.0,
        None => y += para(&painter, c, x, y, width, text, 18.0, pal::amber(), "This pack isn\u{2019}t available right now.") + 12.0,
        _ => {}
    }

    let version = match (&status, &view.latest, &view.installed) {
        (Status::UpdateAvailable { installed, latest }, ..) => Some(format!("{installed} \u{2192} {latest}")),
        (Status::Installed(installed), ..) => Some(installed.clone()),
        (_, Some(latest), _) => Some(latest.clone()),
        (_, None, Some(i)) if !i.version.is_empty() => Some(i.version.clone()),
        _ => None,
    };
    let change = match (&status, &view.changes) {
        (Status::UpdateAvailable { .. }, Some(changes)) => Some(changes.summary()),
        _ => None,
    };
    let size_words = view.info.as_ref().map(|i| format!("{}, {}", human_size(i.size), plural(i.file_count, "file")));
    let also = view.info.as_ref().and_then(|i| i.installs_to.strip_prefix("game folder + "));
    let mut facts = Vec::new();
    if let Some(version) = &version {
        facts.push(parts::Fact::new("Version", version));
    }
    match (&change, &size_words) {
        (Some(change), _) => facts.push(parts::Fact::new("Update", change)),
        (None, Some(size)) => facts.push(parts::Fact::new("Size", size)),
        _ => {}
    }
    if let Some(also) = also {
        facts.push(parts::Fact::new("Also puts files in", also));
    }
    let u = c.unit;
    y += parts::facts(&painter, c.parts, x * u, y * u, width * u, 17.0 * u, &facts) / u + 16.0;

    if let Some(job) = running {
        y = progress(ui, c, job, mods.log_open, x, y, width, action);
    } else if let Some(busy) = busy {
        let spinner = Rect::from_min_size(c.px.pos(x, y), c.px.vec(24.0, 24.0));
        egui::Spinner::new().color(kit::accent()).paint_at(ui, spinner);
        let doing = if busy.cancelling { "Stopping" } else { busy.what };
        c.px.words(&painter, x + 36.0, y + 12.0, Align::Min, text, 18.0, 0.0, pal::text_body(), width - 36.0, &format!("{doing}\u{2026}"));
        y += 40.0;
    } else {
        y = buttons(mods, ui, c, row, main, x, y, width, action);
    }

    if let Some((message, kind)) = &row.note {
        let color = match kind {
            NoteKind::Success => pal::mint(),
            NoteKind::Error => pal::error(),
            NoteKind::Info => pal::muted(),
        };
        y += 4.0 + para(&painter, c, x, y + 4.0, width, text, 17.0, color, message) + 10.0;
    }
    // A failed or cancelled install keeps its log at hand.
    if let Some(job) = job.filter(|j| matches!(j.outcome, Some(Outcome::Failed | Outcome::Cancelled))) {
        y = log(ui, c, job, mods.log_open, x, y, width, action);
    }
    y
}

/// The toolbox and what it says; it lights up under a held crate.
fn toolbox(mods: &Mods, ui: &mut egui::Ui, c: Canvas, row: &Row, working: bool, at: Rect) -> Rect {
    let painter = ui.painter().clone();
    let words = match () {
        _ if working => "",
        _ if primary_action(row).is_some() => "Drop a crate in here, or press the button",
        _ if is_installed(row) => "It\u{2019}s in",
        _ => "",
    };
    let (x, y, width) = (at.left(), at.top(), at.width());
    let picture = if c.small { 80.0 } else { 170.0 };
    let room = if c.small { width - picture - 40.0 } else { width - 32.0 };
    let mut job = kit::spaced_job(words, c.px.font(text, 17.0), pal::muted(), 0.0);
    job.wrap.max_width = c.px.len(room);
    job.wrap.max_rows = 4;
    job.halign = if c.small { Align::Min } else { Align::Center };
    let galley = painter.layout_job(job);
    let tall = if words.is_empty() { 0.0 } else { galley.size().y / c.px.k };
    let height = if c.small { (picture + 16.0).max(tall + 16.0) } else { 18.0 + picture + 8.0 + tall + 14.0 };
    let place = c.px.rect(x, y, width, height);

    let held = mods.dragging.is_some() && ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| place.contains(p));
    let radius = c.px.len(22.0);
    let edge = c.px.len(2.0).max(1.0);
    if held {
        fit::soft(&painter, place, radius, pal::mint().gamma_multiply(0.45 * kit::look().glow), c.px.len(24.0), false);
        painter.rect_stroke(place, radius, Stroke::new(edge, pal::mint()), StrokeKind::Inside);
    } else {
        fit::dashed(&painter, place, radius, edge, if working { kit::accent() } else { kit::look().line });
    }

    let middle = if c.small { pos2(x + 14.0 + picture / 2.0, y + height / 2.0) } else { pos2(x + width / 2.0, y + 18.0 + picture / 2.0) };
    let mut stand = Stand::in_rect(Rect::from_center_size(c.px.pos(middle.x, middle.y), c.px.vec(picture, picture)));
    let moves = ui.style().animation_time > 0.0 && kit::smooth::watched(ui.ctx());
    let beat = (ui.input(|i| i.time) / 0.8).fract() as f32;
    if held {
        stand.width *= 1.1;
        stand.turn = -0.05;
    } else if working && moves && beat > 0.85 {
        let thud = 1.0 - ((beat - 0.925) / 0.075).abs();
        stand.squash = vec2(1.0 + 0.05 * thud, 1.0 - 0.05 * thud);
    }
    crate_art::paint_toolbox(&painter, stand);
    if working && moves {
        // Crates fall into it, one after the other.
        let t = beat * beat;
        let wide = picture * 0.45;
        let top = middle.y - picture * 0.5 - 30.0;
        let mut falling = Stand::in_rect(Rect::from_min_size(c.px.pos(middle.x - wide / 2.0, top + t * picture * 0.55), c.px.vec(wide, wide)));
        falling.width *= 1.0 - 0.5 * t;
        falling.turn = -0.24 * (1.0 - t);
        falling.alpha = (beat / 0.3).min(1.0) * (1.0 - t);
        crate_art::paint_crate(&painter, falling, &row.view.entry.id, crate_of(row));
        kit::smooth::next(ui.ctx());
    }
    if !words.is_empty() {
        let at = if c.small { pos2(x + picture + 28.0, y + (height - tall) / 2.0) } else { pos2(x + width / 2.0, y + 18.0 + picture + 8.0) };
        painter.galley(c.px.pos(at.x, at.y), galley, pal::muted());
    }
    place
}

/// The big button, Play beside it, and the quiet ones under them.
#[allow(clippy::too_many_arguments)]
fn buttons(mods: &Mods, ui: &mut egui::Ui, c: Canvas, row: &Row, main: Option<(&'static str, Action)>, x: f32, mut y: f32, width: f32, action: &mut Option<Action>) -> f32 {
    let view = &row.view;
    let id = &view.entry.id;
    let idle = mods.busy.is_none();
    let status = status_of(view);
    let playable = is_installed(row) && view.info.as_ref().is_some_and(|i| i.steam_app_id.is_some_and(|app| app > 0));
    let high = if c.small { 60.0 } else { 72.0 };
    let cta = |ui: &mut egui::Ui, words: &str, under: Option<String>, wide: f32| {
        let shown = [Part::Words(words)];
        let mut button = Button::lit(words, &shown);
        (button.size, button.under_size, button.spacing, button.radius, button.enabled) = (if c.small { 21.0 } else { 23.0 }, 15.5, 0.07, 14.0, idle);
        button.under = under.map(Under::Words);
        c.px.button(ui, c.px.rect(x, y, wide, high), &button).clicked()
    };
    let play = |ui: &mut egui::Ui, rect: Rect| {
        let shown = [Part::Words("Play")];
        let mut button = Button::outline("Play", &shown, kit::accent());
        (button.size, button.spacing, button.border, button.enabled) = (17.0, 0.06, 2.0, idle);
        c.px.button(ui, rect, &button).clicked()
    };
    if let Some((words, act)) = main {
        let under = match (&status, &view.changes, &view.info) {
            (Status::UpdateAvailable { .. }, Some(changes), _) => Some(format!("{} to download", human_size(changes.bytes))),
            (Status::NotInstalled, _, Some(info)) => Some(human_size(info.size)),
            _ => None,
        };
        let beside = playable && matches!(status, Status::UpdateAvailable { .. });
        let wide = if beside { width - 105.0 - 14.0 } else { width };
        if cta(ui, words, under, wide) {
            *action = Some(act);
        }
        if beside && play(ui, c.px.rect(x + wide + 14.0, y, 105.0, high)) {
            *action = Some(Action::Play(id.clone()));
        }
        y += high + 16.0;
    } else if playable {
        if cta(ui, &format!("Play {}", view.entry.game_name()), Some("starts through Steam".into()), width) {
            *action = Some(Action::Play(id.clone()));
        }
        y += high + 16.0;
    }

    // Repair puts back the installed version, so only while that is the one on offer.
    let whole = matches!(&status, Status::Installed(v) if view.latest.as_ref() == Some(v));
    let mut care = Vec::new();
    if whole {
        care.push((parts::Care { glyph: parts::Glyph::Repair, words: "Repair" }, Action::AskRepair(id.clone())));
    }
    if is_installed(row) && !matches!(status, Status::Damaged) {
        care.push((parts::Care { glyph: parts::Glyph::Bin, words: "Uninstall" }, Action::AskUninstall(id.clone())));
    }
    if !care.is_empty() {
        let tall = match () {
            _ if c.small => 58.0,
            _ if care.len() == 1 => 52.0,
            _ => 78.0,
        };
        let (shown, mut does): (Vec<_>, Vec<_>) = care.into_iter().unzip();
        if let Some(i) = parts::care(ui, c.parts, c.px.rect(x, y, width, tall), &shown, idle) {
            *action = Some(does.swap_remove(i));
        }
        y += tall + 12.0;
    }
    y
}

/// The step it is on, how far along, the five steps and the folded log.
#[allow(clippy::too_many_arguments)]
fn progress(ui: &mut egui::Ui, c: Canvas, job: &Job, open: bool, x: f32, mut y: f32, width: f32, action: &mut Option<Action>) -> f32 {
    let painter = ui.painter().clone();
    let percent = format!("{:.0}%", job.overall_fraction() * 100.0);
    let step = if job.cancelling { "Stopping\u{2026}" } else { job.step_label(job.phase, false) };
    let side = words_wide(&painter, c, text, 17.0, &percent);
    c.px.words(&painter, x, y + 11.0, Align::Min, mono_bold, 16.5, 0.1, kit::accent(), width - side - 12.0, &step.to_uppercase());
    c.px.words(&painter, x + width, y + 11.0, Align::Max, text, 17.0, 0.0, pal::muted(), 0.0, &percent);
    y += 34.0;
    let bar = c.px.rect(x, y, width, 14.0);
    painter.rect_stroke(bar, c.px.len(9.0), Stroke::new(c.px.len(1.5).max(1.0), kit::look().line), StrokeKind::Inside);
    let inside = bar.shrink(c.px.len(3.5));
    let done = Rect::from_min_size(inside.min, vec2(inside.width() * job.overall_fraction().max(0.02), inside.height()));
    fit::soft(&painter, done, c.px.len(6.0), kit::accent().gamma_multiply(0.8 * kit::look().glow), c.px.len(14.0), false);
    painter.rect_filled(done, c.px.len(6.0), kit::accent());
    y += 14.0 + 14.0;
    for i in 0..STEPS.len() {
        let (color, of, ring, filled): (Color32, fn(f32) -> egui::FontId, Color32, bool) = match () {
            _ if i < job.phase => (pal::text_body(), text, pal::mint(), true),
            _ if i == job.phase => (pal::text(), text_strong, kit::accent(), false),
            _ => (pal::muted(), text, kit::look().line, false),
        };
        let center = c.px.pos(x + 6.0, y + 12.0);
        if i == job.phase {
            fit::pool(&painter, center, c.px.vec(13.0, 13.0), ring.gamma_multiply(0.5 * kit::look().glow));
        }
        if filled {
            painter.circle_filled(center, c.px.len(6.0), ring);
        } else {
            painter.circle_stroke(center, c.px.len(5.0), Stroke::new(c.px.len(2.0).max(1.0), ring));
        }
        c.px.words(&painter, x + 24.0, y + 12.0, Align::Min, of, 17.0, 0.0, color, width - 24.0, job.step_label(i, false));
        y += 29.0;
    }
    y += 8.0;
    if job.can_cancel() && link(ui, c, x + width, y + 16.0, Align::Max, None, "Cancel", true).0 {
        *action = Some(Action::Cancel);
    }
    log(ui, c, job, open, x, y, width - 90.0, action).max(y + 32.0)
}

/// "What it's doing": the file in hand and the log, folded until asked for.
#[allow(clippy::too_many_arguments)]
fn log(ui: &mut egui::Ui, c: Canvas, job: &Job, open: bool, x: f32, mut y: f32, width: f32, action: &mut Option<Action>) -> f32 {
    const HIGH: f32 = 150.0;
    let mark = if open { parts::Glyph::Unfolded } else { parts::Glyph::Folded };
    if link(ui, c, x, y + 16.0, Align::Min, Some(mark), "What it\u{2019}s doing", true).0 {
        *action = Some(Action::ToggleLog);
    }
    y += 36.0;
    if !open {
        return y;
    }
    let rect = c.px.rect(x, y, width, HIGH);
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("mods-log"));
    egui::ScrollArea::vertical().max_height(rect.height()).auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
        let font = c.px.font(mono, 15.0);
        ui.spacing_mut().item_spacing.y = 3.0;
        let line = |ui: &mut egui::Ui, words: String| {
            ui.add(egui::Label::new(egui::RichText::new(words).font(font.clone()).color(pal::muted())).wrap());
        };
        for entry in &job.log {
            line(ui, format!("{}  {}", entry.time, entry.text));
        }
        if job.running() && !job.file.is_empty() {
            line(ui, job.file.clone());
        }
    });
    ui.allocate_rect(rect, Sense::hover());
    y + HIGH + 8.0
}
