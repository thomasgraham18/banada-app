//! The head of a page: tabs with a picture ("places"), a script title, and the
//! actions at the right.

use eframe::egui::{self, pos2, vec2, Align, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::{
    art,
    list::{at_right_in, focus_ring},
    style::{faint, K},
    Page, AM, CY, EDGE, MUT, TX,
};
use crate::{fit::soft, mono_bold, script, sticker::Sticker};

/// One of the tabs along the top.
pub struct Place<'a> {
    pub name: &'a str,
    pub picture: Sticker,
    /// Things waiting there, in an amber badge; 0 for none.
    pub count: usize,
}

impl<'a> Place<'a> {
    pub fn new(name: &'a str, picture: Sticker) -> Self {
        Place { name, picture, count: 0 }
    }

    pub fn count(mut self, n: usize) -> Self {
        self.count = n;
        self
    }
}

/// The strip of tabs. Returns the one clicked.
pub fn places(ui: &mut egui::Ui, p: Page, all: &[Place<'_>], chosen: usize) -> Option<usize> {
    let k = p.k;
    let room = ui.available_width();
    let (high, size, spacing) = if p.small { (50.0, 11.5, 0.04) } else { (56.0, 13.5, 0.12) };
    let measure = |ui: &egui::Ui, units: f32, spacing: f32, words: &str| {
        ui.painter().layout_job(crate::spaced_job(&words.to_uppercase(), k.font(mono_bold, units), MUT, spacing)).size().x
    };
    // (before the picture, the picture, between, after)
    let (left, pic, between, right) = if p.small { (8.0, 32.0, 7.0, 11.0) } else { (14.0, 46.0, 11.0, 20.0) };
    let wide_of = |i: usize, words: bool, ui: &egui::Ui| {
        let place = &all[i];
        let badge = if place.count > 0 { measure(ui, 11.5, 0.0, &place.count.to_string()).max(k.l(7.0)) + k.l(12.0 + between) } else { 0.0 };
        let words = if words { measure(ui, size, spacing, place.name) + k.l(between) } else { 0.0 };
        k.l(left + pic + right) + words + badge
    };
    let mut show_words: Vec<bool> = vec![true; all.len()];
    let mut widths: Vec<f32> = (0..all.len()).map(|i| wide_of(i, true, ui)).collect();
    // Too narrow for all the words: only the chosen one keeps its own.
    if widths.iter().sum::<f32>() > room {
        for i in (0..all.len()).filter(|&i| i != chosen) {
            show_words[i] = false;
            widths[i] = wide_of(i, false, ui);
        }
    }
    let total = widths.iter().sum::<f32>().min(room);
    let (strip, _) = ui.allocate_exact_size(vec2(total, k.l(high)), Sense::hover());
    ui.painter().rect_stroke(strip, k.l(16.0), Stroke::new(k.l(1.5).max(1.0), EDGE), StrokeKind::Inside);
    let mut x = strip.left();
    let mut picked = None;
    for (i, (place, wide)) in all.iter().zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(x, strip.top()), vec2(wide, strip.height()));
        x += wide;
        let response = ui.interact(rect, ui.scope_id().with(("place", place.name)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == chosen, place.name));
        let painter = ui.painter();
        let ink = if i == chosen { CY } else if response.hovered() || response.has_focus() { TX } else { MUT };
        if i == chosen {
            soft(painter, rect, k.l(15.0), faint(CY, 0.45), k.l(16.0), false);
            soft(painter, rect, k.l(15.0), faint(CY, 0.18), k.l(13.0), true);
            painter.rect_stroke(rect, k.l(15.0), Stroke::new(k.l(2.0).max(1.0), CY), StrokeKind::Inside);
        }
        focus_ring(ui, k, &response, rect, 15.0);
        let painter = ui.painter();
        let at = rect.left() + k.l(left);
        let art_high = if p.small { 30.0 } else { 40.0 };
        art::thing(painter, place.picture, Rect::from_min_size(pos2(at, rect.center().y - k.l(art_high / 2.0)), k.v(pic, art_high)), 1.0);
        let mut at = at + k.l(pic + between);
        if show_words[i] {
            let words = place.name.to_uppercase();
            at = k.line(painter, pos2(at, rect.center().y), Align::Min, mono_bold, size, spacing, ink, 0.0, &words).right() + k.l(between);
        }
        if place.count > 0 {
            let n = place.count.to_string();
            let wide = measure(ui, 11.5, 0.0, &n).max(k.l(7.0)) + k.l(12.0);
            let painter = ui.painter();
            let badge = Rect::from_min_size(pos2(at, rect.center().y - k.l(10.0)), vec2(wide, k.l(20.0)));
            painter.rect_stroke(badge, k.l(10.0), Stroke::new(1.0, AM), StrokeKind::Inside);
            k.line(painter, badge.center(), Align::Center, mono_bold, 11.5, 0.0, AM, 0.0, &n);
        }
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && i != chosen {
            picked = Some(i);
        }
    }
    picked
}

/// The neon script, as a page's title or a card's.
pub(super) fn script_words(ui: &mut egui::Ui, k: K, units: f32, most: f32, centred: bool, words: &str) -> Rect {
    let mut size = k.size(units);
    let lay = |ui: &egui::Ui, size: f32| ui.painter().layout_no_wrap(words.to_owned(), script(size), NAME_INK);
    let mut galley = lay(ui, size);
    let room = most - k.l(8.0);
    if galley.size().x > room && room > 0.0 {
        size = (size * room / galley.size().x).floor().max(crate::fit::LEAST_TEXT);
        galley = lay(ui, size);
    }
    let wide = if centred { most } else { galley.size().x.max(1.0) };
    let (rect, response) = ui.allocate_exact_size(vec2(wide, galley.size().y), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    let x = if centred { rect.center().x - galley.size().x / 2.0 } else { rect.left() };
    let at = pos2(x, rect.top());
    bloom(ui.painter(), at, &galley, k);
    crate::paint::glow_galley(ui.painter(), at, &galley, NAME_GLOW);
    ui.painter().galley(at, galley, NAME_INK);
    rect
}

/// The wide, faint light of the drawing's titles, round the tight halo every
/// glowing word has. Rings of faint copies, close enough to blend.
fn bloom(painter: &egui::Painter, at: egui::Pos2, galley: &std::sync::Arc<egui::Galley>, k: K) {
    let strength = crate::look().glow;
    let size = galley.size().y / k.l(1.0).max(0.1);
    // As wide as the drawing's for a page's title, less for small ones.
    let reach = k.l((size * 0.22).min(18.0));
    const RINGS: usize = 6;
    for ring in 1..=RINGS {
        let out = ring as f32 / RINGS as f32;
        let turns = 10 + 4 * ring;
        let color = NAME_FAR.gamma_multiply(0.55 * (1.0 - 0.8 * out) / turns as f32 * strength);
        for n in 0..turns {
            let a = std::f32::consts::TAU * (n as f32 + 0.5 * (ring % 2) as f32) / turns as f32;
            painter.galley_with_override_text_color(at + vec2(a.cos(), a.sin()) * reach * out, galley.clone(), color);
        }
    }
}

const NAME_FAR: egui::Color32 = egui::Color32::from_rgb(0xff, 0x4d, 0x36);
const NAME_INK: egui::Color32 = egui::Color32::from_rgb(0xff, 0xf3, 0xea);
const NAME_GLOW: egui::Color32 = egui::Color32::from_rgb(0xff, 0x6a, 0x50);

/// A page's script title ("Evening, Thomas").
pub fn title(ui: &mut egui::Ui, p: Page, words: &str) {
    let k = p.k;
    ui.add_space(k.l(2.0));
    script_words(ui, k, if p.small { 42.0 } else { 54.0 }, ui.available_width(), false, words);
}

/// The line at the top of a page: `left` (places, a title, `seg`) and `right`
/// (the actions, in the order given) at its two ends. Where they don't fit, the
/// actions go under.
pub fn bar(ui: &mut egui::Ui, p: Page, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    let k = p.k;
    let origin = ui.cursor().min;
    let room = ui.available_width();
    let high = k.l(if p.small { 50.0 } else { 56.0 });
    // Both sides are measured, and a frame where either came out different is
    // thrown away, so the line is right in the first frame that is shown.
    let id = ui.scope_id().with("bar");
    let right_id = id.with("acts");
    let left_was: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let right_was = ui.data(|d| d.get_temp::<egui::Vec2>(right_id)).map_or(0.0, |s| s.x);
    let gap = k.l(if p.small { 16.0 } else { 20.0 });
    let under = right_was > 0.0 && left_was + gap + right_was > room + 0.5;

    let rect = Rect::from_min_size(origin, vec2(room, high));
    let mut first = ui.new_child(egui::UiBuilder::new().id_salt("bar-left").max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    first.spacing_mut().item_spacing = vec2(k.l(12.0), 0.0);
    left(&mut first);
    let left_rect = first.min_rect();
    if (left_rect.width() - left_was).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, left_rect.width()));
        ui.ctx().request_discard("a bar's left side found its width");
    }

    let top = if under { left_rect.bottom().max(rect.bottom()) + k.l(10.0) } else { origin.y };
    // Under the other side it starts at the left, as a wrapped line does.
    let span = if under { right_was.min(room) } else { room };
    let line = Rect::from_min_size(pos2(origin.x, top), vec2(span, high));
    let (right_rect, ()) = at_right_in(ui, right_id, line, room, Align::Center, |ui| {
        ui.spacing_mut().item_spacing = vec2(k.l(12.0), 0.0);
        right(ui);
    });
    let right_low = if right_rect.width() > 0.5 { top + right_rect.height().max(high) } else { 0.0 };
    let low = left_rect.bottom().max(right_low).max(origin.y + high);
    ui.allocate_rect(Rect::from_min_max(origin, pos2(origin.x + room, low)), Sense::hover());
    ui.add_space(k.l(if p.small { 12.0 } else { 20.0 }));
}
