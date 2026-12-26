//! "Who's playing?" and "Closed for now": Mr. Walrus behind, a few words and
//! one thing to do in front.

use banada_core::playtest::{self as wire, Code};
use banada_ui::{
    self as kit,
    buddy::Dressed,
    fit::{Button, Fit, Part},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Stroke, UiBuilder};

use super::gate::Door;
use crate::{services::playtest::Kept, shell::games::room::backdrop};

pub(super) const WRONG_CODE: &str = "That code doesn't work.";
pub(super) const OFFLINE: &str = "Banada can't reach Thomas right now.";
pub(super) const CLOSED_NOW: &str = "The playtest is closed right now.";
pub(super) const TOO_MANY: &str = "Too many tries. Try again later.";
const SEES: &str = "Thomas sees your name, your notes and how you play.";

/// What is typed on the name screen.
#[derive(Default)]
pub struct Form {
    pub name: String,
    pub code: String,
    /// The site refused the code that came: another can be typed.
    pub refused: bool,
    /// The site is being asked.
    pub asking: bool,
    pub said: Option<String>,
}

/// What was typed or pasted as the code: a whole link counts by what follows
/// its `#`, and spaces and hyphens are nothing.
pub(super) fn typed_code(text: &str) -> Option<Code> {
    let text = text.rsplit('#').next().unwrap_or_default();
    Code::parse(&text.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>())
}

/// How large the screens' own things are drawn: 1 at 1600x900.
fn scale(area: Rect) -> f32 {
    (area.width() / 1600.0).min(area.height() / 850.0).clamp(0.7, 1.35)
}

/// The room as a picture, filling `area` down to about `bottom`.
fn behind(ui: &mut egui::Ui, area: Rect, bottom: f32, dressed: Dressed, moves: bool) {
    ui.painter().rect_filled(area, 0, kit::look().ground);
    let tall = (bottom - area.top()).max(200.0);
    let width = (tall / 940.0 * 1290.0).min(area.width() * 0.86);
    let top = pos2(area.center().x, bottom - width / 1290.0 * 940.0);
    let mut clipped = ui.new_child(UiBuilder::new().max_rect(area));
    clipped.set_clip_rect(area);
    backdrop(&clipped, top, width, dressed, moves);
}

/// The ground coming up over the foot of the picture, under the words.
fn shade(ui: &egui::Ui, area: Rect, from: f32, to: f32) {
    let ground = kit::look().ground;
    let mut mesh = egui::Mesh::default();
    for (y, color) in [(from, ground.gamma_multiply(0.0)), (to, ground), (area.bottom(), ground)] {
        mesh.colored_vertex(pos2(area.left(), y), color);
        mesh.colored_vertex(pos2(area.right(), y), color);
    }
    for row in [0, 2] {
        mesh.add_triangle(row, row + 1, row + 2);
        mesh.add_triangle(row + 1, row + 2, row + 3);
    }
    ui.painter().add(mesh);
}

fn script(ui: &egui::Ui, middle: egui::Pos2, size: f32, words: &str) {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), kit::script(size), kit::pal::warm_white());
    let at = middle - galley.size() / 2.0;
    kit::paint::glow_galley(ui.painter(), at, &galley, kit::pal::coral_glow());
    ui.painter().galley(at, galley, kit::pal::warm_white());
    let rect = Rect::from_min_size(at, vec2(1.0, 1.0));
    ui.interact(rect, ui.scope_id().with(("playtest-title", words)), egui::Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

fn field(ui: &mut egui::Ui, rect: Rect, words: &mut String, hint: &str, size: f32, most: usize) -> egui::Response {
    let k = rect.height() / 62.0;
    ui.painter().rect(rect, 14.0 * k, kit::look().ground, Stroke::new(2.0, kit::pal::cyan()), egui::StrokeKind::Inside);
    let edit = egui::TextEdit::singleline(words)
        .font(text(size * k))
        .hint_text(egui::RichText::new(hint).font(text(size * k)).color(kit::pal::muted()))
        .align(egui::Align2::CENTER_CENTER)
        .char_limit(most)
        .frame(egui::Frame::NONE)
        .desired_width(rect.width() - 24.0 * k);
    let response = ui.put(rect.shrink2(vec2(12.0 * k, 4.0 * k)), edit);
    response.widget_info(|| egui::WidgetInfo::text_edit(true, words.as_str(), words.as_str(), hint));
    response
}

/// Who's playing? Returns the code to use (when one was typed) and the name,
/// when they sit down.
pub(super) fn name(ui: &mut egui::Ui, form: &mut Form, kept: &Kept, dressed: Dressed, moves: bool) -> Option<(Option<String>, String)> {
    let area = ui.available_rect_before_wrap();
    let k = scale(area);
    let ask_code = form.refused || kept.code().is_none();
    let extra = if ask_code { 76.0 * k } else { 0.0 };
    let title_y = area.bottom() - 210.0 * k - extra;
    behind(ui, area, title_y + 4.0 * k, dressed, moves);
    shade(ui, area, title_y - 190.0 * k, title_y - 10.0 * k);
    let middle = area.center().x;
    script(ui, pos2(middle, title_y), 66.0 * k, "Who\u{2019}s playing?");

    let top = title_y + 49.0 * k;
    let (wide, button, gap) = (430.0 * k, 188.0 * k, 22.0 * k);
    let left = middle - (wide + gap + button) / 2.0;
    let at = Rect::from_min_size(pos2(left, top), vec2(wide, 62.0 * k));
    let typed = field(ui, at, &mut form.name, "Your name", 24.0, 14);
    let mut entered = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if ui.memory(|m| m.focused().is_none()) && !ask_code {
        typed.request_focus();
    }
    if typed.changed() {
        form.said = None;
        form.asking = false;
    }
    let ready = form.name.trim().chars().count() >= 2 && !form.asking && (!ask_code || !form.code.trim().is_empty());
    let parts = [Part::Words("Sit down")];
    let key = Button { size: 22.0, enabled: ready, ..Button::lit("Sit down", &parts) };
    let pressed = Fit::new(at.min, k).button(ui, Rect::from_min_size(pos2(left + wide + gap, top - 2.0 * k), vec2(button, 64.0 * k)), &key).clicked();
    if ask_code {
        let at = Rect::from_min_size(pos2(middle - wide / 2.0, top + 76.0 * k), vec2(wide, 62.0 * k));
        let code = field(ui, at, &mut form.code, "Code from Thomas", 22.0, 100);
        entered |= code.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if code.changed() {
            form.said = None;
            form.asking = false;
        }
    }

    let (words, color) = match &form.said {
        Some(said) => (said.as_str(), kit::pal::amber()),
        None => (SEES, kit::pal::text()),
    };
    let line = pos2(middle, top + 96.0 * k + extra);
    let said = ui.painter().text(line, Align2::CENTER_CENTER, words, text((17.0 * k).max(14.0)), color);
    ui.interact(said, ui.scope_id().with("playtest-said"), egui::Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    if !(pressed || entered) || !ready {
        return None;
    }
    let code = if ask_code {
        let Some(code) = typed_code(&form.code) else {
            form.said = Some(WRONG_CODE.to_owned());
            return None;
        };
        form.refused = false;
        Some(code.as_str().to_owned())
    } else {
        None
    };
    match wire::name(&form.name) {
        Ok(name) => Some((code, name)),
        Err(why) => {
            form.said = Some(why.to_owned());
            None
        }
    }
}

/// The words of a screen that only waits, or has ended.
pub(super) fn words(door: Door, name: &str) -> (&'static str, String) {
    match door {
        Door::Closed => ("Closed for now", format!("Thanks for playing, {name}. Your buddy and your shells are kept for when it opens again.")),
        Door::Ended => ("That\u{2019}s the playtest", format!("Thanks for playing, {name}.")),
        _ => ("Can\u{2019}t reach Thomas", "Banada tries again by itself.".to_owned()),
    }
}

/// Closed, ended or out of reach. True when "Close" was pressed.
pub(super) fn closed(ui: &mut egui::Ui, door: Door, name: &str, dressed: Dressed, moves: bool) -> bool {
    let area = ui.available_rect_before_wrap();
    let k = scale(area);
    behind(ui, area, area.bottom() - 190.0 * k, dressed, moves);
    ui.painter().rect_filled(area, 0, kit::look().ground.gamma_multiply(0.84));
    let middle = area.center().x;
    let at = |share: f32| area.top() + area.height() * share;
    let (title, line) = words(door, name);
    script(ui, pos2(middle, at(0.36)), 82.0 * k, title);
    let size = (21.0 * k).max(16.0);
    let mut job = egui::text::LayoutJob::simple(line.clone(), text_strong(size), kit::pal::text(), 720.0 * k);
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let top = at(0.49);
    let rect = Rect::from_center_size(pos2(middle, top + galley.size().y / 2.0), galley.size());
    ui.painter().galley(pos2(middle, top), galley, kit::pal::text());
    ui.interact(rect, ui.scope_id().with("playtest-why"), egui::Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &line));
    let parts = [Part::Words("Close")];
    let key = Button { size: 16.0, ..Button::quiet("Close", &parts, kit::pal::text()) };
    let place = Rect::from_center_size(pos2(middle, rect.bottom() + 90.0 * k), vec2(96.0, 46.0) * k.max(0.85));
    Fit::new(place.min, k.max(0.85)).button(ui, place, &key).clicked()
}
