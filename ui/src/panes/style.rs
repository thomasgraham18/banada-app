//! The colours, the scale and the lowest painters everything in `panes` is
//! made of, first drawn for the Buddies page: neon outlines, never filled
//! boxes, and one coral button. Sizes are the drawing's own, in its units (CSS
//! px at a scale of 1); `k` turns them into points.

use std::sync::Arc;

use crate::{
    fit::{soft, Fit, LEAST_TEXT},
    mono_bold, smooth, text_medium, text_strong,
};
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, FontId, Galley, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind,
};

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub const BACK: Color32 = rgb(0x060a1d);
pub const EDGE: Color32 = rgb(0x3d4674);
pub const MUT: Color32 = rgb(0xa3acd6);
pub const TX: Color32 = rgb(0xf3f5ff);
pub const CY: Color32 = rgb(0x7ff0ff);
pub const MI: Color32 = rgb(0x5ef2b8);
pub const AM: Color32 = rgb(0xffb468);
pub const VI: Color32 = rgb(0xb9a0ff);
pub const CO: Color32 = rgb(0xff8a73);
pub const ER: Color32 = rgb(0xff7f8e);
/// The thin lines between rows.
pub const SEP: Color32 = rgb(0x262d52);
/// A pip or a bar not yet filled.
pub const EMPTY: Color32 = rgb(0x2a3158);
/// The words on a filled tab.
pub const ON_FILL: Color32 = rgb(0x041022);

/// `color` at `part` of its strength (CSS `color-mix` with transparent).
pub fn faint(color: Color32, part: f32) -> Color32 {
    color.gamma_multiply(part)
}

/// Units to points.
#[derive(Clone, Copy, Debug)]
pub struct K(pub f32);

impl K {
    pub fn l(self, units: f32) -> f32 {
        units * self.0
    }

    pub fn v(self, w: f32, h: f32) -> egui::Vec2 {
        vec2(w, h) * self.0
    }

    pub fn size(self, units: f32) -> f32 {
        Fit::new(Pos2::ZERO, self.0).size(units)
    }

    pub fn font(self, of: fn(f32) -> FontId, units: f32) -> FontId {
        of(self.size(units))
    }

    /// One line with its middle at `at`'s height, cut to `most` points.
    #[allow(clippy::too_many_arguments)]
    pub fn line(self, painter: &Painter, at: Pos2, align: Align, of: fn(f32) -> FontId, units: f32, spacing: f32, color: Color32, most: f32, words: &str) -> Rect {
        let room = if most > 0.0 { most / self.0 } else { 0.0 };
        Fit::new(at, self.0).words(painter, 0.0, 0.0, align, of, units, spacing, color, room, words)
    }

    /// Plain words, `DM Sans`.
    pub fn text(self, painter: &Painter, at: Pos2, align: Align, units: f32, color: Color32, words: &str) -> Rect {
        self.line(painter, at, align, text_medium, units, 0.0, color, 0.0, words)
    }

    /// A small spaced label in capitals.
    pub fn label(self, painter: &Painter, at: Pos2, align: Align, units: f32, color: Color32, words: &str) -> Rect {
        self.line(painter, at, align, mono_bold, units, 0.15, color, 0.0, &words.to_uppercase())
    }

    /// Words wrapped to `width` points, centred, to place by the middle of
    /// their top.
    pub fn centred(self, painter: &Painter, of: fn(f32) -> FontId, units: f32, color: Color32, width: f32, words: &str) -> Arc<Galley> {
        let font = self.font(of, units);
        let mut size = font.size;
        // A long word is written smaller before it is broken.
        let longest = words.split_whitespace().max_by_key(|w| w.len()).unwrap_or("");
        while size > LEAST_TEXT && painter.layout_no_wrap(longest.to_owned(), FontId::new(size, font.family.clone()), color).size().x > width {
            size -= 0.5;
        }
        let mut job = egui::text::LayoutJob::simple(words.to_owned(), FontId::new(size, font.family), color, width);
        job.halign = Align::Center;
        for section in &mut job.sections {
            section.format.line_height = Some(size * 1.18);
        }
        painter.layout_job(job)
    }

    /// Real text, which can be selected and copied, wrapped at `width`.
    /// Returns how high it came.
    pub fn say(self, ui: &mut egui::Ui, at: Pos2, width: f32, units: f32, color: Color32, words: &str) -> f32 {
        let text = egui::RichText::new(words).font(self.font(text_medium, units)).color(color);
        let galley = egui::WidgetText::from(text.clone()).into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::TextStyle::Body);
        let rect = Rect::from_min_size(at, vec2(width, galley.size().y));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(Align::Min)));
        child.add(egui::Label::new(text).wrap());
        rect.height()
    }
}

/// How a button looks.
#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    /// A quiet line, muted words.
    Quiet,
    /// Line and words in one colour.
    Line(Color32),
    /// The chosen one of a few: a white line and white words.
    On,
    /// The page's one call to action.
    Lit,
    /// The call to action with nothing to do yet.
    Off,
}

/// How a button is written: the size of its words in units, the room beside
/// them, their spacing and the corner.
#[derive(Clone, Copy)]
pub struct Written {
    pub size: f32,
    pub pad: f32,
    pub spacing: f32,
    pub radius: f32,
}

pub const SMALL_BUTTON: Written = Written { size: 12.5, pad: 13.0, spacing: 0.1, radius: 10.0 };

/// The width a button needs for `words`.
pub fn button_width(painter: &Painter, k: K, how: Written, words: &str) -> f32 {
    let job = crate::spaced_job(&words.to_uppercase(), k.font(mono_bold, how.size), MUT, how.spacing);
    painter.layout_job(job).size().x + 2.0 * k.l(how.pad)
}

/// An id by where the widget comes in its `Ui`, so that two of one name on a
/// page (a list's "Let in") don't answer for each other.
fn own_id(ui: &mut egui::Ui, what: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    let id = ui.next_auto_id().with(what);
    ui.skip_ahead_auto_ids(1);
    id
}

/// A button filling `rect`, named `name` for screen readers.
pub fn button(ui: &mut egui::Ui, k: K, rect: Rect, look: Btn, how: Written, words: &str, name: &str) -> Response {
    let id = own_id(ui, ("button", name));
    button_at(ui, id, k, rect, look, how, words, name)
}

/// `button` with its own id, for where two on a page share a name.
#[allow(clippy::too_many_arguments)]
pub fn button_at(ui: &mut egui::Ui, id: egui::Id, k: K, rect: Rect, look: Btn, how: Written, words: &str, name: &str) -> Response {
    let enabled = look != Btn::Off;
    let sense = if enabled { Sense::click_and_drag() } else { Sense::hover() };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    let hot = enabled && (response.hovered() || response.has_focus());
    let rect = if hot && look != Btn::Lit { rect.translate(vec2(0.0, -k.l(1.0))) } else { rect };
    let painter = ui.painter();
    let radius = k.l(how.radius);
    let (edge, ink) = match look {
        Btn::Quiet => (if hot { TX } else { EDGE }, if hot { TX } else { MUT }),
        Btn::Off => (EDGE, MUT),
        Btn::On => (TX, TX),
        Btn::Line(c) => (c, c),
        Btn::Lit => (CO, rgb(0x0a0d22)),
    };
    if look == Btn::Lit {
        soft(painter, rect, radius, faint(CO, 0.53), k.l(18.0), false);
        painter.rect_filled(rect, radius, if hot { rgb(0xff9880) } else { CO });
    } else {
        if hot {
            soft(painter, rect, radius, faint(edge, 0.45), k.l(13.0), false);
        }
        painter.rect_stroke(rect, radius, Stroke::new(k.l(1.5).max(1.0), edge), StrokeKind::Inside);
    }
    k.line(painter, rect.center(), Align::Center, mono_bold, how.size, how.spacing, ink, rect.width() - k.l(6.0), &words.to_uppercase());
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// One way of several, as the drawing's tabs: an outlined strip with the
/// chosen one filled. Each is (words, name, violet unless chosen). Returns
/// the strip's size and the one clicked. `room`: the widest it may be.
#[allow(clippy::too_many_arguments)]
pub fn segmented(ui: &mut egui::Ui, k: K, at: Pos2, room: f32, high: f32, size: f32, pad: f32, spacing: f32, items: &[(&str, String, bool)], chosen: usize) -> (egui::Vec2, Option<usize>) {
    let width_of = |painter: &Painter, spacing: f32, words: &str| {
        painter.layout_job(crate::spaced_job(&words.to_uppercase(), k.font(mono_bold, size), MUT, spacing)).size().x
    };
    let mut spacing = spacing;
    let words: f32 = items.iter().map(|i| width_of(ui.painter(), spacing, i.0)).sum();
    let mut pad = k.l(pad);
    // Too narrow: the room between the words closes up, then the letters.
    if words + 2.0 * pad * items.len() as f32 > room {
        pad = ((room - words) / (2.0 * items.len() as f32)).max(k.l(5.0));
        if words + 2.0 * pad * items.len() as f32 > room + 0.5 {
            spacing = 0.0;
            let words: f32 = items.iter().map(|i| width_of(ui.painter(), 0.0, i.0)).sum();
            pad = ((room - words) / (2.0 * items.len() as f32)).max(k.l(3.0));
        }
    }
    let widths: Vec<f32> = items.iter().map(|i| width_of(ui.painter(), spacing, i.0) + 2.0 * pad).collect();
    let all = vec2(widths.iter().sum(), k.l(high));
    let strip = Rect::from_min_size(at, all);
    ui.painter().rect_stroke(strip, k.l(12.0), Stroke::new(k.l(1.5).max(1.0), EDGE), StrokeKind::Inside);
    let mut clicked = None;
    let mut x = strip.left();
    for (i, ((words, name, violet), wide)) in items.iter().zip(widths).enumerate() {
        let side = Rect::from_min_size(pos2(x, strip.top()), vec2(wide, strip.height()));
        x += wide;
        let id = own_id(ui, ("seg", name.as_str()));
        let response = ui.interact(side, id, Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == chosen, name));
        let painter = ui.painter();
        let color = if i == chosen {
            soft(painter, side, k.l(10.5), faint(CY, 0.53), k.l(14.0), false);
            painter.rect_filled(side, k.l(10.5), CY);
            ON_FILL
        } else if response.hovered() {
            TX
        } else if *violet {
            VI
        } else {
            MUT
        };
        k.line(painter, side.center(), Align::Center, mono_bold, size, spacing, color, wide - k.l(4.0), &words.to_uppercase());
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && i != chosen {
            clicked = Some(i);
        }
    }
    (all, clicked)
}

/// A section's head at the cursor: its cyan name, and `side` at the right.
pub fn head(ui: &mut egui::Ui, k: K, title: &str, side: &str) -> Rect {
    head_high(ui, k, title, side, 18.0)
}

pub fn head_high(ui: &mut egui::Ui, k: K, title: &str, side: &str, high: f32) -> Rect {
    let room = ui.available_width();
    // What stands at the right wraps there when it is too long for the line.
    let note = (!side.is_empty()).then(|| {
        let title = ui.painter().layout_job(crate::spaced_job(&title.to_uppercase(), k.font(mono_bold, 12.5), CY, 0.16)).size().x;
        let wide = (room - title - k.l(24.0)).max(room * 0.4);
        let mut job = egui::text::LayoutJob::simple(side.to_owned(), k.font(text_medium, 13.5), MUT, wide);
        job.halign = egui::Align::RIGHT;
        ui.painter().layout_job(job)
    });
    let tall = note.as_ref().map_or(0.0, |n| n.size().y).max(k.l(high));
    let (rect, _) = ui.allocate_exact_size(vec2(room, tall), Sense::hover());
    let painter = ui.painter();
    k.label(painter, pos2(rect.left(), rect.top() + k.l(high) / 2.0), Align::Min, 12.5, CY, title);
    if let Some(note) = note {
        let top = rect.top() + (k.l(high) - note.size().y).max(0.0) / 2.0;
        painter.galley(pos2(rect.right(), top), note, MUT);
    }
    ui.add_space(k.l(11.0));
    rect
}

/// Under a section.
pub fn after(ui: &mut egui::Ui, k: K) {
    ui.add_space(k.l(26.0));
}

/// The columns a grid gets: how many and how wide, in points. `few`: they
/// stretch to fill the row when there are fewer than would fit.
pub fn columns(room: f32, least: f32, gap: f32, items: usize, few: bool) -> (usize, f32) {
    let mut n = (((room + gap) / (least + gap)).floor() as usize).max(1);
    if few {
        n = n.min(items.max(1));
    }
    (n, (room - gap * (n - 1) as f32) / n as f32)
}

/// A grid of equal columns; each row is as high as its highest, `high` being
/// an item's own height at a width. `draw` is called for what is on screen.
#[allow(clippy::too_many_arguments)]
pub fn grid(ui: &mut egui::Ui, k: K, least: f32, few: bool, items: usize, high: impl Fn(&Painter, usize, f32) -> f32, mut draw: impl FnMut(&mut egui::Ui, usize, Rect)) {
    let gap = k.l(10.0);
    let (n, wide) = columns(ui.available_width(), k.l(least), gap, items, few);
    let heights: Vec<f32> = (0..items).map(|i| high(ui.painter(), i, wide)).collect();
    let rows: Vec<f32> = heights.chunks(n).map(|row| row.iter().copied().fold(0.0, f32::max)).collect();
    let all: f32 = rows.iter().sum::<f32>() + gap * rows.len().saturating_sub(1) as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), all), Sense::hover());
    let mut y = rect.top();
    for (r, row_high) in rows.into_iter().enumerate() {
        for c in 0..n {
            let i = r * n + c;
            if i < items {
                let cell = Rect::from_min_size(pos2(rect.left() + c as f32 * (wide + gap), y), vec2(wide, row_high));
                // Room for the glow and the lift.
                if ui.clip_rect().intersects(cell.expand(k.l(20.0))) {
                    draw(ui, i, cell);
                }
            }
        }
        y += row_high + gap;
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Tone {
    #[default]
    Plain,
    /// Only the owner's: a violet edge.
    Mine,
    /// Not had yet: its picture is dim.
    Dim,
    /// To be taken back.
    Take,
    /// Both of the last two.
    TakeDim,
}

/// A picture of a tile: where it goes, and how strong it is (1, or dimmed).
pub type Picture<'a> = Option<&'a dyn Fn(&Painter, Rect, f32)>;

/// A thing to pick: its picture, its name and a small line.
pub struct Tile<'a> {
    pub name: &'a str,
    pub under: &'a str,
    /// For screen readers and tests.
    pub label: String,
    pub on: bool,
    pub tone: Tone,
    /// The picture's height in units; 0 for none.
    pub picture: f32,
}

impl Tile<'_> {
    fn words(&self, painter: &Painter, k: K, wide: f32) -> (Arc<Galley>, Option<Arc<Galley>>) {
        let room = wide - k.l(10.0);
        let small = if self.on {
            if self.tone == Tone::Mine { VI } else { MI }
        } else if matches!(self.tone, Tone::Take | Tone::TakeDim) {
            ER
        } else {
            MUT
        };
        let name = k.centred(painter, text_strong, 14.5, TX, room, self.name);
        let under = (!self.under.is_empty()).then(|| k.centred(painter, text_medium, 12.5, small, room, self.under));
        (name, under)
    }

    pub fn high(&self, painter: &Painter, k: K, wide: f32) -> f32 {
        let (name, under) = self.words(painter, k, wide);
        let mut high = name.size().y + under.map_or(0.0, |u| u.size().y + k.l(4.0)) + k.l(19.0);
        if self.picture > 0.0 {
            high += k.l(self.picture + 9.0);
        } else {
            high = high.max(k.l(58.0));
        }
        high
    }

    pub fn show(&self, ui: &mut egui::Ui, k: K, rect: Rect, picture: Picture<'_>) -> Response {
        let id = own_id(ui, ("tile", self.label.as_str()));
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.on, &self.label));
        let hot = response.hovered() || response.has_focus();
        let rect = if hot { rect.translate(vec2(0.0, -k.l(2.0))) } else { rect };
        let painter = ui.painter();
        let radius = k.l(15.0);
        let lit = match self.tone {
            Tone::Mine => VI,
            Tone::Take | Tone::TakeDim => ER,
            _ => MI,
        };
        if self.on {
            soft(painter, rect, radius, faint(lit, 0.45), k.l(16.0), false);
            soft(painter, rect, radius, faint(lit, 0.14), k.l(14.0), true);
            painter.rect_stroke(rect, radius, Stroke::new(k.l(2.0).max(1.0), lit), StrokeKind::Inside);
        } else {
            let edge = if hot {
                CY
            } else {
                match self.tone {
                    Tone::Mine => rgb(0x6a5ab0),
                    Tone::Take | Tone::TakeDim => ER,
                    _ => EDGE,
                }
            };
            painter.rect_stroke(rect, radius, Stroke::new(k.l(1.5).max(1.0), edge), StrokeKind::Inside);
        }
        let (name, under) = self.words(painter, k, rect.width());
        let all = name.size().y + under.as_ref().map_or(0.0, |u| u.size().y + k.l(4.0));
        // With a picture everything stands at the foot; without, in the middle.
        let mut y = if self.picture > 0.0 { rect.bottom() - k.l(10.0) - all } else { rect.center().y - all / 2.0 };
        if let Some(picture) = picture {
            let art = Rect::from_min_size(pos2(rect.left() + k.l(7.0), y - k.l(9.0 + self.picture)), vec2(rect.width() - k.l(14.0), k.l(self.picture)));
            let alpha = if matches!(self.tone, Tone::Dim | Tone::TakeDim) { 0.42 } else { 1.0 };
            picture(painter, art, alpha);
        }
        let high = name.size().y;
        painter.galley(pos2(rect.center().x, y), name, TX);
        y += high + k.l(4.0);
        if let Some(under) = under {
            painter.galley(pos2(rect.center().x, y), under, MUT);
        }
        response.on_hover_cursor(CursorIcon::PointingHand)
    }
}

/// A grid of tiles; `picture` paints one's. Returns the one clicked.
pub fn tiles(ui: &mut egui::Ui, k: K, least: f32, few: bool, all: &[Tile<'_>], picture: impl Fn(usize, &Painter, Rect, f32)) -> Option<usize> {
    let mut clicked = None;
    grid(ui, k, least, few, all.len(), |painter, i, wide| all[i].high(painter, k, wide), |ui, i, rect| {
        let paint = |p: &Painter, r: Rect, a: f32| picture(i, p, r, a);
        let art: Picture<'_> = if all[i].picture > 0.0 { Some(&paint) } else { None };
        if all[i].show(ui, k, rect, art).clicked() {
            clicked = Some(i);
        }
    });
    clicked
}

/// A row that switches: the little switch and its words. Returns true when
/// clicked.
pub fn switch(ui: &mut egui::Ui, k: K, rect: Rect, on: bool, words: &str, name: &str) -> bool {
    let id = own_id(ui, ("switch", name));
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, name));
    let painter = ui.painter();
    let track = Rect::from_min_size(pos2(rect.left(), rect.center().y - k.l(12.0)), k.v(44.0, 24.0));
    let edge = if on { MI } else if response.hovered() || response.has_focus() { TX } else { EDGE };
    painter.rect_stroke(track, track.height() / 2.0, Stroke::new(k.l(1.5).max(1.0), edge), StrokeKind::Inside);
    let knob = pos2(track.left() + k.l(if on { 31.0 } else { 11.5 }), track.center().y);
    if on {
        soft(painter, Rect::from_center_size(knob, k.v(15.0, 15.0)), k.l(7.5), MI, k.l(10.0), false);
    }
    painter.circle_filled(knob, k.l(7.5), if on { MI } else { MUT });
    let x = track.right() + k.l(12.0);
    k.line(painter, pos2(x, rect.center().y), Align::Min, text_medium, 15.0, 0.0, TX, rect.right() - x, words);
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A thin line across at `y`.
pub fn rule(painter: &Painter, x: egui::Rangef, y: f32) {
    painter.hline(x, y, Stroke::new(1.0, SEP));
}

/// Say that a row scrolled sideways goes on: it fades out at the side where
/// there is more, with an arrow pointing that way.
pub fn goes_on(painter: &Painter, k: K, rect: Rect, left: bool, right: bool) {
    let wide = k.l(46.0);
    for (more, edge, inward, arrow) in [(left, rect.left(), 1.0, "\u{2039}"), (right, rect.right(), -1.0, "\u{203a}")] {
        if !more {
            continue;
        }
        let inner = edge + inward * wide;
        let mut mesh = egui::Mesh::default();
        for (x, color) in [(edge, BACK), (edge + inward * wide * 0.4, BACK), (inner, Color32::TRANSPARENT)] {
            mesh.colored_vertex(pos2(x, rect.top()), color);
            mesh.colored_vertex(pos2(x, rect.bottom()), color);
        }
        for first in [0, 2] {
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first + 1, first + 3, first + 2);
        }
        painter.add(mesh);
        k.label(painter, pos2(edge + inward * k.l(9.0), rect.center().y), Align::Center, 26.0, CY, arrow);
    }
}

/// Give a widget egui made (a field) its name.
pub fn name(ui: &egui::Ui, response: &Response, name: &str) {
    let name = name.to_owned();
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(name));
}

/// An outlined box to type in, filling `rect`; `centre`: the words in its
/// middle.
#[allow(clippy::too_many_arguments)]
pub fn field(ui: &mut egui::Ui, k: K, rect: Rect, id: egui::Id, text: &mut String, label: &str, hint: &str, centre: bool, limit: usize) -> Response {
    let focused = ui.memory(|m| m.has_focus(id));
    ui.painter().rect_stroke(rect, k.l(10.0), Stroke::new(k.l(1.5).max(1.0), if focused { CY } else { EDGE }), StrokeKind::Inside);
    let font = k.font(mono_bold, 16.0);
    let high = ui.painter().layout_no_wrap("0".to_owned(), font.clone(), TX).size().y;
    let inner = Rect::from_center_size(rect.center(), vec2(rect.width() - k.l(20.0), high));
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .font(font)
        .text_color(TX)
        .hint_text(egui::RichText::new(hint).color(EDGE))
        .align(if centre { egui::Align2::CENTER_CENTER } else { egui::Align2::LEFT_CENTER })
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .char_limit(limit)
        .desired_width(inner.width());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    child.spacing_mut().interact_size.y = 0.0;
    let response = child.add(edit);
    name(ui, &response, label);
    response
}

/// Moves only while the window is watched; asks for its next frame.
pub fn moving(ctx: &egui::Context) -> bool {
    let watched = smooth::watched(ctx);
    if watched {
        smooth::next(ctx);
    }
    watched
}
