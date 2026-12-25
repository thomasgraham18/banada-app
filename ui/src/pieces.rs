//! The pieces the drawn pages share: laid out by egui's flow and sized by one
//! factor. The drawings are CSS; their px are "units" here, and a length of
//! `n` units is `size.px(n)` points. No filled boxes: outlines and glow, but for the one main button.
//!
//! A page is `page`, a header (`top`) and `columns` of sections (`head`, then
//! lines and cards). Everything that can be pressed has an accessible name,
//! works with the keyboard and shows its focus.

use crate::tip::Tip as _;
use std::sync::Arc;

use eframe::egui::{
    self, emath::GuiRounding as _, pos2, text::LayoutJob, vec2, Align, Align2, Color32, FontId, Galley, Id, Layout, Margin, Painter, Pos2, Rect, Response,
    Role, ScrollArea, Sense, Shape as Paint, Stroke, StrokeKind, TextWrapMode, Ui, UiBuilder, Vec2, WidgetInfo,
};

use crate::{
    accent,
    fit::{self, soft, Fit},
    fonts::{mono_bold, script, text, text_strong},
    look, paint, pal, spaced_job,
    sticker::{self, Sticker},
    feel::bounce,
    TITLE_BAR_HEIGHT,
};

/// The largest unit of a roomy page.
const ROOMY_MOST: f32 = 1.9;
/// Between the sections of a column, in units.
const SECTION: f32 = 30.0;
/// The room a column keeps at its sides for glows, and at its top and foot.
const COLUMN_PAD: Margin = Margin { left: 12, right: 12, top: 6, bottom: 34 };

/// Which arrangement a page's room asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// One column, no pictures in the bar of places.
    Tiny,
    /// Two columns at most; the whole page scrolls.
    Narrow,
    /// Columns that fill the window and scroll by themselves.
    Usual,
    /// As `Usual`, with more room between them.
    Vast,
}

/// How big a page's things are, and how much room there is for them.
#[derive(Clone, Copy, Debug)]
pub struct Size {
    /// Points to a unit.
    pub u: f32,
    pub shape: Shape,
}

impl Size {
    /// From the page's room without Banada's zoom (`usual`, which gives the
    /// size, so that zooming really enlarges) and the room there is (`room`,
    /// which gives the arrangement).
    pub fn of(usual: Vec2, room: Vec2) -> Size {
        let u = if usual.x < 1080.0 {
            (usual.x / 980.0).clamp(0.8, 1.0)
        } else {
            (usual.x / 1600.0).min(usual.y / 1000.0).clamp(0.78, 1.3)
        };
        let wide = room.x / u;
        let shape = match () {
            _ if wide > 2100.0 => Shape::Vast,
            _ if wide >= 1380.0 => Shape::Usual,
            _ if wide >= 700.0 => Shape::Narrow,
            _ => Shape::Tiny,
        };
        Size { u, shape }
    }

    /// `of` for a page with little on it (the PC tools, Activity): in a big or
    /// tall window all of it is larger, so long as its columns still stand
    /// side by side. The same for each of them, so their bar stays put.
    pub fn roomy(usual: Vec2, room: Vec2) -> Size {
        let size = Size::of(usual, room);
        let wide = match size.shape {
            Shape::Vast => 1800.0,
            Shape::Usual => 1380.0,
            Shape::Narrow => 800.0,
            Shape::Tiny => return size,
        };
        let grown = (usual.x / wide).min(usual.y / 950.0).min(ROOMY_MOST);
        Size { u: size.u.max(grown), ..size }
    }

    /// For the page that starts at `ui`'s cursor: right of the signpost and
    /// under the title bar.
    pub fn at(ui: &Ui) -> Size {
        Size::from(ui, Size::of)
    }

    fn from(ui: &Ui, of: fn(Vec2, Vec2) -> Size) -> Size {
        let ctx = ui.ctx();
        let window = ctx.content_rect();
        let foot = window.bottom().min(ui.clip_rect().bottom());
        let room = vec2(ui.available_width(), foot - window.top() - TITLE_BAR_HEIGHT);
        of(fit::unzoomed(ctx, room), room)
    }

    /// Units in points.
    pub fn px(self, units: f32) -> f32 {
        units * self.u
    }

    /// `of` (`text`, `mono_bold`...) at `units`, to the half point and never
    /// under `fit::LEAST_TEXT`.
    pub fn font(self, of: fn(f32) -> FontId, units: f32) -> FontId {
        of(((units * self.u * 2.0).round() / 2.0).max(fit::LEAST_TEXT))
    }

    /// Narrow or tiny: the whole page scrolls.
    pub fn narrow(self) -> bool {
        matches!(self.shape, Shape::Tiny | Shape::Narrow)
    }

    /// For the painters that work in the drawings' units (`fit`), from `at`.
    pub fn fit(self, at: Pos2) -> Fit {
        Fit::new(at, self.u)
    }

    /// The page's margins: sides, top, bottom (points).
    fn margins(self) -> (f32, f32, f32) {
        let (sides, top, bottom) = match self.shape {
            Shape::Vast => (70.0, 28.0, 0.0),
            Shape::Usual => (44.0, 22.0, 0.0),
            Shape::Narrow | Shape::Tiny => (26.0, 14.0, 26.0),
        };
        (self.px(sides), self.px(top), self.px(bottom))
    }

    /// `ui`'s text and gaps at this size.
    fn style(self, ui: &mut Ui) {
        fit::flow(ui, self.u);
        let style = ui.style_mut();
        use egui::TextStyle::*;
        style.text_styles.insert(Body, self.font(text, 17.0));
        style.text_styles.insert(Small, self.font(text, 15.5));
        style.text_styles.insert(Button, self.font(mono_bold, 15.0));
        style.text_styles.insert(Monospace, self.font(crate::fonts::mono, 15.5));
        style.spacing.item_spacing = vec2(self.px(14.0), self.px(6.0));
    }
}

/// A page: its margins and text sizes. In `Usual` and `Vast` it fills the
/// window and its `columns` scroll by themselves; narrower, all of it scrolls.
pub fn page<R>(ui: &mut Ui, salt: &str, body: impl FnOnce(&mut Ui, Size) -> R) -> R {
    sized(ui, salt, Size::at(ui), body)
}

/// `page` at `Size::roomy`.
pub fn page_roomy<R>(ui: &mut Ui, salt: &str, body: impl FnOnce(&mut Ui, Size) -> R) -> R {
    sized(ui, salt, Size::from(ui, Size::roomy), body)
}

fn sized<R>(ui: &mut Ui, salt: &str, size: Size, body: impl FnOnce(&mut Ui, Size) -> R) -> R {
    let (sides, top, bottom) = size.margins();
    if size.narrow() {
        fit::bar_in_margin(ui);
        let margin = Margin { left: sides.round() as i8, right: sides.round() as i8, top: top.round() as i8, bottom: bottom.round() as i8 };
        return ScrollArea::vertical()
            .id_salt(salt)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(margin)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        size.style(ui);
                        body(ui, size)
                    })
                    .inner
            })
            .inner;
    }
    let all = ui.available_rect_before_wrap();
    let inner = Rect::from_min_max(all.min + vec2(sides, top), all.max - vec2(sides, bottom));
    let mut child = ui.new_child(UiBuilder::new().id_salt(salt).max_rect(inner).layout(Layout::top_down(Align::Min)));
    size.style(&mut child);
    let out = body(&mut child, size);
    ui.allocate_rect(all, Sense::hover());
    out
}

/// A left and a right part on one line, at least `height` high; where the right
/// one doesn't fit beside the left, it goes under it.
fn split<R>(ui: &mut Ui, size: Size, salt: &str, height: f32, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui) -> R) -> R {
    // The right part's width is known once it is laid out.
    let id = ui.next_auto_id().with(("pieces-split", salt));
    let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let gap = size.px(24.0);
    let room = ui.available_width();
    let used = ui
        .horizontal_wrapped(|ui| {
            ui.set_row_height(height);
            ui.spacing_mut().item_spacing.y = size.px(12.0);
            left(ui);
            // Nothing on the left (a page without its bar): the line keeps its
            // height, so what follows doesn't run into the right side.
            if ui.min_rect().width() <= 0.0 {
                ui.allocate_exact_size(vec2(0.0, height), Sense::hover());
            }
        })
        .response
        .rect;
    let (out, width) = if used.width() + gap + last <= room + 0.5 {
        let at = Rect::from_min_size(pos2(used.left() + room - last, used.top()), vec2(room, used.height()));
        let mut child = ui.new_child(UiBuilder::new().id_salt(("pieces-right", id)).max_rect(at).layout(Layout::left_to_right(Align::Center)));
        child.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        let out = right(&mut child);
        (out, child.min_rect().width())
    } else {
        let row = ui.horizontal(|ui| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
            right(ui)
        });
        (row.inner, row.response.rect.width())
    };
    if (width - last).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, width));
        ui.ctx().request_discard("a row's right side changed width");
        ui.ctx().request_repaint();
    }
    out
}

/// A page's header row, 62 units high: `left` (a title or the bar of places)
/// and at the far right `right`, under it when short of room.
pub fn top<R>(ui: &mut Ui, size: Size, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui) -> R) -> R {
    let out = split(ui, size, "top", size.px(62.0), left, right);
    ui.add_space(size.px(if size.narrow() { 14.0 } else { 20.0 }) - ui.spacing().item_spacing.y);
    out
}

/// How a page's columns are shared out.
pub struct Plan<'a> {
    /// Each column's weight, side by side.
    pub usual: &'a [f32],
    pub vast: &'a [f32],
    /// Rows of (column, weight). `Tiny` takes the same order, one under the other.
    pub narrow: &'a [&'a [(usize, f32)]],
}

/// A page's columns; `add` draws the one it is given the number of. In `Usual`
/// and `Vast` each fills the height there is and scrolls by itself.
pub fn columns(ui: &mut Ui, size: Size, salt: &str, plan: &Plan, mut add: impl FnMut(&mut Ui, usize)) {
    if size.narrow() {
        let gap = size.px(32.0);
        for (r, row) in plan.narrow.iter().enumerate() {
            if r > 0 {
                ui.add_space((size.px(26.0) - ui.spacing().item_spacing.y).round());
            }
            if size.shape == Shape::Tiny {
                for (n, &(i, _)) in row.iter().enumerate() {
                    if n > 0 {
                        ui.add_space((size.px(26.0) - ui.spacing().item_spacing.y).round());
                    }
                    ui.push_id((salt, i), |ui| add(ui, i));
                }
                continue;
            }
            let room = ui.available_width();
            let free = room - gap * row.len().saturating_sub(1) as f32;
            let all: f32 = row.iter().map(|c| c.1).sum();
            let top = ui.cursor().min;
            let (mut x, mut bottom) = (top.x, top.y);
            for &(i, weight) in *row {
                let width = free * weight / all;
                let at = Rect::from_min_size(pos2(x, top.y), vec2(width, f32::INFINITY));
                let mut child = ui.new_child(UiBuilder::new().id_salt((salt, i)).max_rect(at).layout(Layout::top_down(Align::Min)));
                child.set_width(width);
                add(&mut child, i);
                bottom = bottom.max(child.min_rect().bottom());
                x += width + gap;
            }
            ui.allocate_rect(Rect::from_min_max(top, pos2(top.x + room, bottom)), Sense::hover());
        }
        return;
    }
    let weights = if size.shape == Shape::Vast { plan.vast } else { plan.usual };
    let gap = size.px(if size.shape == Shape::Vast { 72.0 } else { 48.0 });
    let mut room = ui.available_rect_before_wrap();
    // Just short of the window's foot: what is under it is the column's to scroll to.
    room.max.y -= 6.0;
    let free = room.width() - gap * weights.len().saturating_sub(1) as f32;
    let all: f32 = weights.iter().sum();
    let side = size.px(f32::from(COLUMN_PAD.left));
    let pad = Margin {
        left: side.round() as i8,
        right: side.round() as i8,
        top: size.px(f32::from(COLUMN_PAD.top)).round() as i8,
        bottom: size.px(f32::from(COLUMN_PAD.bottom)).round() as i8,
    };
    let mut x = room.left();
    for (i, weight) in weights.iter().enumerate() {
        let width = free * weight / all;
        let at = Rect::from_min_max(pos2(x - side, room.top()), pos2(x + width + side, room.bottom()));
        x += width + gap;
        let mut child = ui.new_child(UiBuilder::new().id_salt((salt, i)).max_rect(at).layout(Layout::top_down(Align::Min)));
        fit::bar_in_margin(&mut child);
        // Between two columns a bright bar reads as a dividing line.
        child.spacing_mut().scroll.dormant_handle_opacity = 0.2;
        ScrollArea::vertical().id_salt((salt, i)).auto_shrink([false, false]).show(&mut child, |ui| {
            egui::Frame::new().inner_margin(pad).show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui, i);
            });
        });
    }
    ui.allocate_rect(room, Sense::hover());
}

/// The space between a column's sections.
pub fn gap(ui: &mut Ui, size: Size) {
    ui.add_space(size.px(SECTION) - ui.spacing().item_spacing.y);
}

/// `body` in the middle of the height there is (of `most` units of it at most).
pub fn middle<R>(ui: &mut Ui, size: Size, salt: &str, most: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.next_auto_id().with(("pieces-middle", salt));
    let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let room = ui.available_height().min(size.px(most));
    if room.is_finite() {
        ui.add_space(((room - last) / 2.0).max(0.0));
    }
    let shown = ui.scope(body);
    let height = shown.response.rect.height();
    if (height - last).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, height));
        ui.ctx().request_discard("a centred part changed height");
        ui.ctx().request_repaint();
    }
    shown.inner
}

// ---------------------------------------------------------------- words ---

/// Words that wrap, `lines` times the font's size high each (0: as the font is).
fn job(words: &str, font: FontId, color: Color32, lines: f32, width: f32) -> LayoutJob {
    let height = (lines > 0.0).then_some(font.size * lines);
    let mut job = LayoutJob::simple(words.to_owned(), font, color, width.max(1.0));
    job.sections.iter_mut().for_each(|s| s.format.line_height = height);
    job
}

/// Words that wrap, as a label of their own.
fn say(ui: &mut Ui, size: Size, words: &str, of: fn(f32) -> FontId, units: f32, color: Color32) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(words).font(size.font(of, units)).color(color)).wrap().selectable(false))
}

/// A page's title in the neon script.
pub fn title(ui: &mut Ui, size: Size, words: &str) -> Response {
    let units = if size.narrow() { 46.0 } else { 58.0 };
    let room = (ui.max_rect().width() - size.px(16.0)).max(1.0);
    let galley = fit::line(ui.painter(), room, fit::LEAST_TEXT, size.font(script, units), 0.0, pal::warm_white(), words);
    let (rect, response) = ui.allocate_exact_size(galley.size() + size.fit(Pos2::ZERO).vec(16.0, 12.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    let at = rect.min + size.fit(Pos2::ZERO).vec(4.0, 4.0);
    paint::glow_galley(ui.painter(), at, &galley, pal::coral_glow());
    ui.painter().galley(at, galley, pal::warm_white());
    response
}

/// The small mono label over a section, in capitals.
pub fn label(ui: &mut Ui, size: Size, words: &str) -> Response {
    let job = spaced_job(&words.to_uppercase(), size.font(mono_bold, 15.0), accent(), 0.13);
    ui.add(egui::Label::new(job).wrap().selectable(false))
}

/// A section's label, with `right` (a count, a link) at the far end.
pub fn head<R>(ui: &mut Ui, size: Size, words: &str, right: impl FnOnce(&mut Ui) -> R) -> R {
    split(ui, size, words, size.px(26.0), |ui| drop(label(ui, size, words)), right)
}

// ------------------------------------------------------------- pressing ---

/// The little line pictures on things that are pressed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyph {
    Find,
    Folder,
    Again,
    Back,
    Down,
    Cross,
    Out,
    Copy,
}

/// Draw `glyph` in the square `rect` (the drawings' 24 unit grid).
pub fn glyph(painter: &Painter, rect: Rect, glyph: Glyph, color: Color32) {
    let k = rect.width().min(rect.height()) / 24.0;
    let origin = rect.center() - Vec2::splat(12.0 * k);
    let stroke = Stroke::new((1.7 * k).max(1.0), color);
    let line = |points: &[(f32, f32)]| {
        painter.add(Paint::line(points.iter().map(|&(x, y)| origin + vec2(x, y) * k).collect(), stroke));
    };
    // An arc about (x, y), in turns from the right, clockwise.
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| {
        let points = (0..=20).map(|i| {
            let a = (from + (to - from) * i as f32 / 20.0) * std::f32::consts::TAU;
            origin + (vec2(x, y) + vec2(a.cos(), a.sin()) * r) * k
        });
        painter.add(Paint::line(points.collect(), stroke));
    };
    match glyph {
        Glyph::Find => {
            arc(10.0, 10.0, 6.0, 0.0, 1.0);
            line(&[(15.0, 15.0), (20.0, 20.0)]);
        }
        Glyph::Folder => {
            line(&[(3.0, 7.0), (9.0, 7.0), (11.0, 9.0), (21.0, 9.0), (21.0, 19.0), (3.0, 19.0), (3.0, 5.0), (9.0, 5.0), (11.0, 7.0)]);
        }
        Glyph::Again => {
            arc(12.0, 12.0, 8.0, 0.6, 1.0);
            line(&[(4.0, 4.0), (4.0, 9.0), (9.0, 9.0)]);
            arc(12.0, 12.0, 8.0, 0.1, 0.5);
            line(&[(20.0, 20.0), (20.0, 15.0), (15.0, 15.0)]);
        }
        Glyph::Back => line(&[(15.0, 5.0), (8.0, 12.0), (15.0, 19.0)]),
        Glyph::Down => line(&[(5.0, 9.0), (12.0, 16.0), (19.0, 9.0)]),
        Glyph::Cross => {
            line(&[(6.0, 6.0), (18.0, 18.0)]);
            line(&[(18.0, 6.0), (6.0, 18.0)]);
        }
        Glyph::Out => {
            line(&[(9.0, 5.0), (5.0, 5.0), (5.0, 19.0), (19.0, 19.0), (19.0, 15.0)]);
            line(&[(13.0, 5.0), (19.0, 5.0), (19.0, 11.0)]);
            line(&[(19.0, 5.0), (10.0, 14.0)]);
        }
        Glyph::Copy => {
            line(&[(8.0, 8.0), (19.0, 8.0), (19.0, 20.0), (8.0, 20.0), (8.0, 8.0)]);
            line(&[(5.0, 16.0), (5.0, 4.0), (16.0, 4.0)]);
        }
    }
}

/// The ring round whatever the keyboard is on.
pub fn focus_ring(painter: &Painter, size: Size, rect: Rect, response: &Response) {
    if response.has_focus() {
        painter.rect_stroke(rect.expand(size.px(3.0)), size.px(14.0), Stroke::new(size.px(3.0).max(1.5), pal::text()), StrokeKind::Outside);
    }
}

/// A shine of `blur` units off a rounded outline, outwards and inwards, each
/// as strong as its share of `color`.
pub fn shine(painter: &Painter, size: Size, rect: Rect, radius: f32, color: Color32, (out, blur_out): (f32, f32), (within, blur_in): (f32, f32)) {
    let glow = look().glow;
    if glow > 0.0 {
        soft(painter, rect, size.px(radius), color.gamma_multiply(out * glow), size.px(blur_out), false);
        soft(painter, rect, size.px(radius), color.gamma_multiply(within * glow), size.px(blur_in), true);
    }
}

fn pointer(response: Response, enabled: bool) -> Response {
    crate::cursor::over_key(response, enabled)
}

/// An outline button.
pub struct Press<'a> {
    words: &'a str,
    quiet: bool,
    small: bool,
    icon: Option<Glyph>,
    enabled: bool,
    tint: Option<Color32>,
    tip: &'a str,
}

impl<'a> Press<'a> {
    /// `words` are written in capitals and are its accessible name.
    pub fn new(words: &'a str) -> Self {
        Press { words, quiet: false, small: false, icon: None, enabled: true, tint: None, tip: "" }
    }

    /// Grey, for what matters least.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Another colour than the accent.
    pub fn tint(mut self, color: Color32) -> Self {
        self.tint = Some(color);
        self
    }

    /// Shown on hover.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }

    /// Lower and tighter, for inside a line.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// A line picture before the words.
    pub fn icon(mut self, icon: Glyph) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draw it; true when pressed.
    pub fn show(self, ui: &mut Ui, size: Size) -> bool {
        let enabled = self.enabled && ui.is_enabled();
        let (height, pad, units) = if self.small { (38.0, 14.0, 14.5) } else { (44.0, 18.0, 15.0) };
        let pad = size.px(pad);
        let icon = if self.icon.is_some() { size.px(21.0 + 9.0) } else { 0.0 };
        let room = (ui.max_rect().width() - 2.0 * pad - icon).max(1.0);
        let galley = fit::line(ui.painter(), room, fit::LEAST_TEXT, size.font(mono_bold, units), 0.07, Color32::PLACEHOLDER, &self.words.to_uppercase());
        let wide = galley.size().x + icon + 2.0 * pad;
        let (rect, response) = ui.allocate_exact_size(vec2(wide, size.px(height)), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, self.words));
        let hot = enabled && response.hovered();
        let lift = if hot { -size.px(1.0) } else { 0.0 };
        let rect = rect.translate(vec2(0.0, if enabled { bounce(ui, &response) + lift } else { 0.0 }));
        let (mut color, mut line) = match self.quiet {
            false => {
                let color = self.tint.unwrap_or_else(accent);
                (color, color)
            }
            true if hot => (pal::text(), look().line),
            true => (pal::muted(), look().line),
        };
        if !enabled {
            (color, line) = (color.gamma_multiply(0.42), line.gamma_multiply(0.42));
        }
        let painter = ui.painter();
        if hot {
            let glow = if self.quiet { pal::muted() } else { color };
            shine(painter, size, rect, 12.0, glow, (0.5, 16.0), (0.0, 0.0));
        }
        painter.rect_stroke(rect, size.px(12.0), Stroke::new(size.px(1.5).max(1.0), line), StrokeKind::Inside);
        let mut x = rect.left() + pad;
        if let Some(icon_of) = self.icon {
            let square = Rect::from_min_size(pos2(x, rect.center().y - size.px(10.5)), Vec2::splat(size.px(21.0)));
            glyph(painter, square, icon_of, color);
            x += icon;
        }
        painter.galley_with_override_text_color(pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
        focus_ring(painter, size, rect, &response);
        let response = if self.tip.is_empty() { response } else { response.tip(self.tip) };
        pointer(response, enabled).clicked()
    }
}

/// The page's one main button: filled coral, glowing.
pub fn call(ui: &mut Ui, size: Size, words: &str, enabled: bool) -> bool {
    coral(ui, size, words, enabled, false)
}

/// `call` as wide as there is room, as at the foot of a card.
pub fn call_wide(ui: &mut Ui, size: Size, words: &str, enabled: bool) -> bool {
    coral(ui, size, words, enabled, true)
}

fn coral(ui: &mut Ui, size: Size, words: &str, enabled: bool, stretch: bool) -> bool {
    let enabled = enabled && ui.is_enabled();
    let pad = size.px(30.0);
    let room = (ui.max_rect().width() - 2.0 * pad).max(1.0);
    let color = if enabled { pal::coral() } else { pal::coral().gamma_multiply(0.42) };
    let ink = if enabled { pal::on_fill() } else { color };
    let galley = fit::line(ui.painter(), room, fit::LEAST_TEXT, size.font(mono_bold, 18.5), 0.08, ink, &words.to_uppercase());
    let wide = vec2(if stretch { ui.available_width() } else { galley.size().x + 2.0 * pad }, size.px(60.0));
    let (rect, response) = ui.allocate_exact_size(wide, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, words));
    let hot = enabled && response.hovered();
    let lift = if hot { -size.px(2.0) } else { 0.0 };
    let rect = rect.translate(vec2(0.0, if enabled { bounce(ui, &response) + lift } else { 0.0 }));
    let painter = ui.painter();
    if enabled {
        shine(painter, size, rect, 15.0, color, if hot { (0.8, 32.0) } else { (0.53, 18.0) }, (0.0, 0.0));
        painter.rect_filled(rect, size.px(15.0), color);
        if response.is_pointer_button_down_on() {
            painter.rect_filled(rect, size.px(15.0), look().ground.gamma_multiply(0.18));
        }
    } else {
        painter.rect_stroke(rect, size.px(15.0), Stroke::new(size.px(2.5).max(1.5), color), StrokeKind::Inside);
    }
    painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
    focus_ring(painter, size, rect, &response);
    pointer(response, enabled).clicked()
}

/// The page's one main button where its place is fixed: coral on a thick edge
/// it sinks onto, with an amount of shells if pressing it spends them.
pub struct Go<'a> {
    pub words: &'a str,
    pub shells: Option<&'a str>,
    /// Its name for screen readers.
    pub name: &'a str,
    pub enabled: bool,
}

impl Go<'_> {
    /// How high it is with its edge, in units.
    pub fn height(size: Size) -> f32 {
        if size.narrow() { 60.0 } else { 66.0 }
    }

    /// With its top middle at `at`, at least `least` units wide and at most
    /// `most`.
    pub fn show(self, ui: &mut Ui, size: Size, at: Pos2, least: f32, most: f32) -> bool {
        const EDGE: f32 = 6.0;
        let (pad, units, gap) = if size.narrow() { (26.0, 19.0, 10.0) } else { (34.0, 22.0, 14.0) };
        let enabled = self.enabled && ui.is_enabled();
        let ground = look().ground;
        let (cap_color, edge) = match enabled {
            true => (pal::coral(), pal::coral().lerp_to_gamma(ground, 0.36)),
            false => (pal::coral().lerp_to_gamma(ground, 0.38), pal::coral().lerp_to_gamma(ground, 0.6)),
        };
        let ink = pal::on_fill();
        let shell = if self.shells.is_some() { size.fit(Pos2::ZERO).vec(32.0, 24.0) } else { Vec2::ZERO };
        let between = if self.shells.is_some() { size.px(gap) * 2.0 } else { 0.0 };
        let room = size.px(most - 2.0 * pad) - shell.x - between;
        let lay = |units: f32| {
            let font = size.font(mono_bold, units);
            let words = ui.painter().layout_job(spaced_job(&self.words.to_uppercase(), font.clone(), ink, 0.08));
            let amount = self.shells.map(|a| ui.painter().layout_job(spaced_job(a, font, ink, 0.08)));
            let wide = words.size().x + amount.as_ref().map_or(0.0, |a| a.size().x);
            (words, amount, wide)
        };
        let mut laid = lay(units);
        if laid.2 > room {
            laid = lay(units * room.max(1.0) / laid.2 * 0.97);
        }
        let (words, amount, text_wide) = laid;
        let inside = text_wide + shell.x + between;
        let wide = (inside + 2.0 * size.px(pad)).clamp(size.px(least), size.px(most).max(size.px(least)));
        let cap = Rect::from_min_size(at - vec2(wide / 2.0, 0.0), vec2(wide, size.px(Go::height(size) - EDGE)));
        let whole = Rect::from_min_max(cap.min, cap.max + vec2(0.0, size.px(EDGE)));
        let response = ui.interact(whole, ui.scope_id().with(("go", self.words)), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, self.name));
        let sunk = if enabled { size.px(EDGE) * crate::feel::press(ui, &response).clamp(-0.2, 1.0) } else { 0.0 };
        let hot = enabled && response.hovered();
        let cap = cap.translate(vec2(0.0, sunk));
        let round = size.px(15.0);
        let painter = ui.painter();
        if enabled {
            shine(painter, size, whole, 15.0, pal::coral_glow(), if hot { (0.7, 32.0) } else { (0.5, 26.0) }, (0.0, 0.0));
        }
        painter.rect_filled(Rect::from_min_max(cap.min, whole.max), round, edge);
        painter.rect_filled(cap, round, if hot { cap_color.lerp_to_gamma(Color32::WHITE, 0.08) } else { cap_color });
        let mut x = cap.center().x - inside / 2.0;
        let middle = cap.center().y;
        painter.galley(pos2(x, middle - words.size().y / 2.0), words.clone(), ink);
        if let Some(amount) = amount {
            x += words.size().x + between / 2.0;
            let picture = Rect::from_min_size(pos2(x, middle - shell.y / 2.0), shell);
            sticker::on_coral(painter, sticker::fitted(picture, Sticker::Shell, 0.5), Sticker::Shell, 1.0);
            sticker::paint(painter, picture, Sticker::Shell);
            x += shell.x + between / 2.0;
            painter.galley(pos2(x, middle - amount.size().y / 2.0), amount, ink);
        }
        focus_ring(painter, size, whole, &response);
        pointer(response, enabled).clicked()
    }
}

/// Words that are pressed, with no outline (`link`).
pub struct Link<'a> {
    words: &'a str,
    tip: &'a str,
    icon: Option<Glyph>,
    quiet: bool,
    strong: bool,
}

/// A link: `.icon()`, `.quiet()`, `.strong()`, then `.show()`.
pub fn link(words: &str) -> Link<'_> {
    Link { words, tip: "", icon: None, quiet: false, strong: false }
}

impl<'a> Link<'a> {
    /// Shown on hover.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }

    /// A line picture before the words.
    pub fn icon(mut self, icon: Glyph) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Grey.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Bold.
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    /// The width it takes.
    pub fn width(&self, ui: &Ui, size: Size) -> f32 {
        let icon = if self.icon.is_some() { size.px(21.0 + 8.0) } else { 0.0 };
        icon + self.galley(ui, size, f32::INFINITY, Color32::PLACEHOLDER).size().x
    }

    fn galley(&self, ui: &Ui, size: Size, room: f32, color: Color32) -> Arc<Galley> {
        let of = if self.strong { text_strong } else { text };
        fit::line(ui.painter(), room, fit::LEAST_TEXT, size.font(of, 17.0), 0.0, color, self.words)
    }

    /// Draw it; true when pressed.
    pub fn show(self, ui: &mut Ui, size: Size) -> bool {
        let enabled = ui.is_enabled();
        let color = if self.quiet { pal::muted() } else { accent() };
        let icon = if self.icon.is_some() { size.px(21.0 + 8.0) } else { 0.0 };
        let galley = self.galley(ui, size, (ui.max_rect().width() - icon).max(1.0), color);
        let (rect, response) = ui.allocate_exact_size(vec2(icon + galley.size().x, size.px(34.0)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, self.words));
        let painter = ui.painter();
        if let Some(icon_of) = self.icon {
            glyph(painter, Rect::from_min_size(pos2(rect.left(), rect.center().y - size.px(10.5)), Vec2::splat(size.px(21.0))), icon_of, color);
        }
        let at = pos2(rect.left() + icon, rect.center().y - galley.size().y / 2.0);
        if response.hovered() {
            painter.hline(at.x..=rect.right(), at.y + galley.size().y + size.px(1.0), Stroke::new(1.0, color));
        }
        painter.galley(at, galley, color);
        focus_ring(painter, size, rect, &response);
        let response = if self.tip.is_empty() { response } else { response.tip(self.tip) };
        pointer(response, enabled).clicked()
    }
}

/// One choice in an outlined strip.
struct Item<'a> {
    name: &'a str,
    picture: Option<Sticker>,
}

/// An outlined strip of choices, the chosen one lit: it goes on to more rows
/// when short of room.
struct Strip {
    height: f32,
    radius: f32,
    /// Left and right of each, between picture and words, and the picture.
    pad: (f32, f32),
    gap: f32,
    picture: Vec2,
    units: f32,
    spacing: f32,
}

impl Strip {
    fn show(self, ui: &mut Ui, size: Size, items: &[Item], chosen: usize) -> Option<usize> {
        let font = size.font(mono_bold, self.units);
        let (left, right) = (size.px(self.pad.0), size.px(self.pad.1));
        let picture = size.fit(Pos2::ZERO).vec(self.picture.x, self.picture.y);
        let room = ui.max_rect().width();
        let parts: Vec<(Arc<Galley>, f32, f32)> = items
            .iter()
            .map(|item| {
                let before = if item.picture.is_some() { picture.x + size.px(self.gap) } else { 0.0 };
                let most = (room - left - right - before).max(1.0);
                let galley = fit::line(ui.painter(), most, fit::LEAST_TEXT, font.clone(), self.spacing, Color32::PLACEHOLDER, &item.name.to_uppercase());
                let wide = left + before + galley.size().x + right;
                (galley, before, wide)
            })
            .collect();
        // Where each goes, from the strip's top left.
        let height = size.px(self.height);
        let (mut x, mut y, mut widest) = (0.0_f32, 0.0_f32, 0.0_f32);
        let places: Vec<Rect> = parts
            .iter()
            .map(|(_, _, wide)| {
                if x > 0.0 && x + wide > room + 0.5 {
                    (x, y) = (0.0, y + height);
                }
                let at = Rect::from_min_size(pos2(x, y), vec2(*wide, height));
                x += wide;
                widest = widest.max(x);
                at
            })
            .collect();
        let (all, whole) = ui.allocate_exact_size(vec2(widest, y + height), Sense::hover());
        let radius = size.px(self.radius);
        ui.painter().rect_stroke(all, radius, Stroke::new(size.px(1.5).max(1.0), look().line), StrokeKind::Inside);
        let mut clicked = None;
        for (i, ((galley, before, _), at)) in parts.into_iter().zip(places).enumerate() {
            let rect = at.translate(all.min.to_vec2());
            let response = ui.interact(rect, whole.id.with(("choice", i)), Sense::click());
            let name = items[i].name;
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, i == chosen, name));
            let painter = ui.painter();
            let color = if i == chosen {
                shine(painter, size, rect, self.radius - 1.0, accent(), (0.45, 16.0), (0.16, 14.0));
                painter.rect_stroke(rect, size.px(self.radius - 1.0), Stroke::new(size.px(2.0).max(1.5), accent()), StrokeKind::Inside);
                accent()
            } else if response.hovered() {
                pal::text()
            } else {
                pal::muted()
            };
            if let Some(what) = items[i].picture {
                let square = Rect::from_min_size(pos2(rect.left() + left, rect.center().y - picture.y / 2.0), picture);
                sticker::paint_in(painter, sticker::fitted(square, what, 0.5), what, Default::default());
            }
            painter.galley_with_override_text_color(pos2(rect.left() + left + before, rect.center().y - galley.size().y / 2.0), galley, color);
            focus_ring(painter, size, rect, &response);
            if pointer(response, true).clicked() && i != chosen {
                clicked = Some(i);
            }
        }
        clicked
    }
}

fn places_strip(size: Size) -> Strip {
    let narrow = size.narrow();
    Strip {
        height: if narrow { 52.0 } else { 62.0 },
        radius: 17.0,
        pad: match size.shape {
            Shape::Tiny => (11.0, 11.0),
            Shape::Narrow => (8.0, 14.0),
            _ => (16.0, 24.0),
        },
        gap: if narrow { 7.0 } else { 12.0 },
        picture: if narrow { vec2(36.0, 34.0) } else { vec2(48.0, 44.0) },
        units: 15.5,
        spacing: if narrow { 0.03 } else { 0.1 },
    }
}

fn place_items<'a>(size: Size, names: &[(&'a str, Sticker)]) -> Vec<Item<'a>> {
    names.iter().map(|&(name, picture)| Item { name, picture: (size.shape != Shape::Tiny).then_some(picture) }).collect()
}

/// The bar of places: names with their pictures (none when tiny). The one
/// newly pressed.
pub fn places(ui: &mut Ui, size: Size, names: &[(&str, Sticker)], chosen: usize) -> Option<usize> {
    places_strip(size).show(ui, size, &place_items(size, names), chosen)
}

/// How wide `places` is in one row.
pub fn places_width(ui: &Ui, size: Size, names: &[(&str, Sticker)]) -> f32 {
    let strip = places_strip(size);
    let font = size.font(mono_bold, strip.units);
    place_items(size, names)
        .iter()
        .map(|item| {
            let before = if item.picture.is_some() { size.px(strip.picture.x + strip.gap) } else { 0.0 };
            let job = spaced_job(&item.name.to_uppercase(), font.clone(), Color32::PLACEHOLDER, strip.spacing);
            size.px(strip.pad.0 + strip.pad.1) + before + ui.painter().layout_job(job).size().x
        })
        .sum()
}

/// One of a few, side by side in an outline. The one newly pressed.
pub fn choice(ui: &mut Ui, size: Size, names: &[&str], chosen: usize) -> Option<usize> {
    let items: Vec<Item> = names.iter().map(|&name| Item { name, picture: None }).collect();
    choice_strip(size).show(ui, size, &items, chosen)
}

fn choice_strip(size: Size) -> Strip {
    let (pad, spacing) = if size.narrow() { (12.0, 0.02) } else { (18.0, 0.07) };
    Strip { height: 42.0, radius: 13.0, pad: (pad, pad), gap: 0.0, picture: Vec2::ZERO, units: 15.0, spacing }
}

/// How wide `choice` is in one row.
pub fn choice_width(ui: &Ui, size: Size, names: &[&str]) -> f32 {
    let strip = choice_strip(size);
    let words = |name: &&str| ui.painter().layout_job(spaced_job(&name.to_uppercase(), size.font(mono_bold, strip.units), Color32::PLACEHOLDER, strip.spacing)).size().x;
    names.iter().map(|name| words(name) + 2.0 * size.px(strip.pad.0)).sum()
}

/// A search field as wide as there is room, with a cross to empty it. `hint`
/// is also its accessible name.
pub fn search(ui: &mut Ui, size: Size, value: &mut String, hint: &str) -> Response {
    search_cornered(ui, size, value, hint, 13.0)
}

/// `search` with the square corners of the block pages.
pub fn search_square(ui: &mut Ui, size: Size, value: &mut String, hint: &str) -> Response {
    search_cornered(ui, size, value, hint, crate::blocks::CORNER)
}

fn search_cornered(ui: &mut Ui, size: Size, value: &mut String, hint: &str, corner: f32) -> Response {
    let id = ui.make_persistent_id(("pieces-search", hint));
    let focused = ui.memory(|m| m.has_focus(id));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(48.0)), Sense::hover());
    let radius = size.px(corner);
    if focused {
        shine(ui.painter(), size, rect, corner, accent(), (0.35, 16.0), (0.0, 0.0));
    }
    let line = if focused { accent() } else { look().line };
    ui.painter().rect_stroke(rect, radius, Stroke::new(size.px(1.5).max(1.0), line), StrokeKind::Inside);
    let pad = size.px(14.0);
    let square = Vec2::splat(size.px(21.0));
    glyph(ui.painter(), Rect::from_min_size(pos2(rect.left() + pad, rect.center().y - square.y / 2.0), square), Glyph::Find, pal::muted());
    let cross = if value.is_empty() { 0.0 } else { size.px(34.0) };
    let font = size.font(text, 17.0);
    let high = ui.fonts_mut(|f| f.row_height(&font));
    let inside = Rect::from_min_max(
        pos2(rect.left() + pad + square.x + size.px(10.0), rect.center().y - high / 2.0),
        pos2(rect.right() - pad - cross, rect.center().y + high / 2.0),
    );
    let mut field = ui.new_child(UiBuilder::new().id_salt(id).max_rect(inside).layout(Layout::left_to_right(Align::Center)));
    let response = field.add(
        egui::TextEdit::singleline(value)
            .id(id)
            .font(font)
            .frame(egui::Frame::NONE)
            .hint_text(egui::RichText::new(hint).color(pal::muted()))
            .desired_width(inside.width()),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, hint));
    if cross > 0.0 {
        let at = Rect::from_min_size(pos2(rect.right() - pad - cross, rect.center().y - cross / 2.0), Vec2::splat(cross));
        let clear = ui.interact(at, id.with("clear"), Sense::click());
        clear.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Clear the search"));
        let color = if clear.hovered() { pal::text() } else { pal::muted() };
        glyph(ui.painter(), at.shrink(size.px(7.0)), Glyph::Cross, color);
        focus_ring(ui.painter(), size, at, &clear);
        if pointer(clear, true).clicked() {
            value.clear();
            ui.memory_mut(|m| m.request_focus(id));
        }
    }
    response
}

/// What a tick shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tick {
    Off,
    On,
    /// Some of what it stands for.
    Partly,
}

/// A box to tick with its words (bold when `strong`). True when pressed.
pub fn tick(ui: &mut Ui, size: Size, state: Tick, words: &str, strong: bool, enabled: bool) -> bool {
    let enabled = enabled && ui.is_enabled();
    let (side, gap) = (size.px(23.0), size.px(12.0));
    let of = if strong { text_strong } else { text };
    let color = if enabled { pal::text() } else { pal::muted() };
    let room = ui.available_width() - side - gap;
    let galley = ui.painter().layout_job(job(words, size.font(of, 17.0), color, 0.0, room));
    // Rounded: a wrapped line's height is rarely a whole step of egui's.
    let height = galley.size().y.max(size.px(36.0)).round_ui();
    let (rect, response) = ui.allocate_exact_size(vec2(side + gap + galley.size().x, height), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, state == Tick::On, words));
    let square = Rect::from_min_size(pos2(rect.left(), rect.center().y - side / 2.0), Vec2::splat(side));
    let lit = state != Tick::Off || enabled && response.hovered();
    let painter = ui.painter();
    if state == Tick::On {
        shine(painter, size, square, 7.0, accent(), (0.5, 10.0), (0.0, 0.0));
    }
    let line = if lit { accent() } else { look().line };
    painter.rect_stroke(square, size.px(7.0), Stroke::new(size.px(2.0).max(1.0), line), StrokeKind::Inside);
    let at = |x: f32, y: f32| square.min + size.fit(Pos2::ZERO).vec(x, y);
    let mark = Stroke::new(size.px(3.0).max(1.5), accent());
    match state {
        Tick::On => drop(painter.add(Paint::line(vec![at(5.5, 11.5), at(10.0, 16.0), at(17.5, 6.5)], mark))),
        Tick::Partly => drop(painter.line_segment([at(6.0, 11.5), at(17.0, 11.5)], mark)),
        Tick::Off => {}
    }
    painter.galley(pos2(square.right() + gap, rect.center().y - galley.size().y / 2.0), galley, color);
    focus_ring(painter, size, rect, &response);
    pointer(response, enabled).clicked()
}

// ---------------------------------------------------------------- lines ---

/// A switch with its title and words, the whole line pressed. `tip` (may be
/// empty) is shown on hover; `ruled` draws the line under it that lists have.
/// True when pressed.
#[allow(clippy::too_many_arguments)]
pub fn switch(ui: &mut Ui, size: Size, on: bool, title: &str, words: &str, enabled: bool, tip: &str, ruled: bool) -> bool {
    let enabled = enabled && ui.is_enabled();
    let (wide, high, gap) = (size.px(52.0), size.px(28.0), size.px(16.0));
    let width = ui.available_width();
    let room = width - wide - gap;
    let lay = |words: &str, of: fn(f32) -> FontId, units: f32, color| ui.painter().layout_job(job(words, size.font(of, units), color, 1.35, room));
    let head = lay(title, text_strong, 18.0, Color32::PLACEHOLDER);
    let under = (!words.is_empty()).then(|| lay(words, text, 15.5, pal::muted()));
    let texts = head.size().y + under.as_ref().map_or(0.0, |g| g.size().y + size.px(2.0));
    let pad = if ruled { size.px(13.0) } else { 0.0 };
    let height = (texts + 2.0 * pad).max(size.px(62.0));
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, on, title));
    let painter = ui.painter();
    let mut y = rect.center().y - texts / 2.0;
    let title_color = if enabled && response.hovered() { accent() } else { pal::text() };
    painter.galley_with_override_text_color(pos2(rect.left(), y), head.clone(), title_color);
    y += head.size().y + size.px(2.0);
    if let Some(under) = under {
        painter.galley(pos2(rect.left(), y), under, pal::muted());
    }
    let knob = Rect::from_min_size(pos2(rect.right() - wide, rect.center().y - high / 2.0), vec2(wide, high));
    let at = ui.ctx().animate_bool(response.id, on);
    let fade = if enabled { 1.0 } else { 0.4 };
    let color = if on { pal::mint() } else { look().line };
    if on {
        shine(painter, size, knob, 14.0, pal::mint(), (0.45 * fade, 12.0), (0.0, 0.0));
    }
    painter.rect_stroke(knob, high / 2.0, Stroke::new(size.px(2.0).max(1.0), color.gamma_multiply(fade)), StrokeKind::Inside);
    let dot = if on { pal::mint() } else { pal::muted() };
    let centre = pos2(egui::lerp(knob.left() + size.px(14.0)..=knob.right() - size.px(14.0), at), knob.center().y);
    if on {
        shine(painter, size, Rect::from_center_size(centre, Vec2::splat(size.px(16.0))), 8.0, pal::mint(), (fade, 10.0), (0.0, 0.0));
    }
    painter.circle_filled(centre, size.px(8.0), dot.gamma_multiply(fade));
    if ruled {
        painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, look().line_soft));
    }
    focus_ring(painter, size, rect, &response);
    let response = if tip.is_empty() { response } else { response.tip(tip) };
    pointer(response, enabled).clicked()
}

/// A line of a list: a picture (or none), a title and words under it, and
/// `right` at its end. The right side is added first, from the right (as
/// `split_row` does), and the words wrap in what is left.
pub fn row<R>(ui: &mut Ui, size: Size, picture: Option<Sticker>, title: &str, words: &str, right: impl FnOnce(&mut Ui) -> R) -> R {
    let art = size.fit(Pos2::ZERO).vec(50.0, 46.0);
    let paint = |painter: &Painter, square: Rect| {
        if let Some(what) = picture {
            sticker::paint_in(painter, sticker::fitted(square, what, 0.5), what, Default::default());
        }
    };
    let art = picture.map(|_| (art, &paint as &dyn Fn(&Painter, Rect)));
    row_with(ui, size, art, RowWords { title, tag: "", words, color: pal::muted() }, right)
}

/// What a `row_with` says.
pub struct RowWords<'a> {
    pub title: &'a str,
    /// A small outlined word after the title; empty for none.
    pub tag: &'a str,
    pub words: &'a str,
    /// The words' colour.
    pub color: Color32,
}

/// A row's picture: its size, and what paints it.
pub type RowArt<'a> = (Vec2, &'a dyn Fn(&Painter, Rect));

/// `row` with a picture painted by the caller (its size, and the painter), a
/// tag after the title and the words in a colour.
pub fn row_with<R>(ui: &mut Ui, size: Size, art: Option<RowArt>, said: RowWords, right: impl FnOnce(&mut Ui) -> R) -> R {
    let RowWords { title, tag, words, color } = said;
    let id = ui.next_auto_id().with(("pieces-row", title));
    // The line's height and the right side's, as last laid out.
    let (last, high): (f32, f32) = ui.data(|d| d.get_temp(id)).unwrap_or((size.px(62.0), size.px(38.0)));
    let width = ui.available_width();
    let (from, pad, gap) = (ui.cursor().min, size.px(13.0), size.px(16.0));
    let before = art.map_or(0.0, |(of, _)| of.x + gap);
    let at = Rect::from_min_size(pos2(from.x + before, from.y + (last - high) / 2.0), vec2(width - before, high));
    let mut side = ui.new_child(UiBuilder::new().id_salt(id).max_rect(at).layout(Layout::right_to_left(Align::Min)));
    let out = right(&mut side);
    let (taken, side_high) = (side.min_rect().width(), side.min_rect().height());
    let room = width - before - if taken > 0.0 { taken + gap } else { 0.0 };
    let lay = |words: &str, of: fn(f32) -> FontId, units: f32, color, room: f32| ui.painter().layout_job(job(words, size.font(of, units), color, 1.35, room));
    let mark = size.fit(Pos2::ZERO).vec(9.0, 2.0);
    let tag_words = (!tag.is_empty()).then(|| ui.painter().layout_no_wrap(tag.to_owned(), size.font(mono_bold, 14.5), accent()));
    let tag_wide = tag_words.as_ref().map_or(0.0, |g| g.size().x + 2.0 * mark.x + size.px(8.0));
    let head = lay(title, text_strong, 18.0, pal::text(), room - tag_wide);
    let under = (!words.is_empty()).then(|| lay(words, text, 15.5, color, room));
    let texts = head.size().y + under.as_ref().map_or(0.0, |g| g.size().y + size.px(2.0));
    let height = (texts.max(side_high).max(art.map_or(0.0, |(of, _)| of.y)) + 2.0 * pad).max(size.px(62.0));
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let said = [title, tag, words].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join(", ");
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
    let painter = ui.painter();
    if let Some((of, paint)) = art {
        paint(painter, Rect::from_min_size(pos2(rect.left(), rect.center().y - of.y / 2.0), of));
    }
    let mut y = rect.center().y - texts / 2.0;
    let x = rect.left() + before;
    let (head_height, head_wide) = (head.size().y, head.size().x);
    painter.galley(pos2(x, y), head, pal::text());
    if let Some(tag) = tag_words {
        let at = Rect::from_min_size(pos2(x + head_wide + size.px(8.0), y + (head_height - tag.size().y) / 2.0 - mark.y), tag.size() + 2.0 * mark);
        painter.rect_stroke(at, size.px(8.0), Stroke::new(size.px(1.5).max(1.0), accent()), StrokeKind::Inside);
        painter.galley(at.min + mark, tag, accent());
    }
    y += head_height + size.px(2.0);
    if let Some(under) = under {
        painter.galley(pos2(x, y), under, color);
    }
    painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, look().line_soft));
    if (height - last).abs() > 0.5 || (side_high - high).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, (height, side_high)));
        ui.ctx().request_discard("a line changed height");
        ui.ctx().request_repaint();
    }
    out
}

/// A dashed rounded outline.
pub fn dashed(painter: &Painter, size: Size, rect: Rect, radius: f32, stroke: Stroke) {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), 3.0),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 1.0),
        (pos2(rect.left() + r, rect.top() + r), 2.0),
    ];
    let mut points: Vec<Pos2> = corners
        .iter()
        .flat_map(|&(at, from)| (0..=8).map(move |i| at + Vec2::angled((from + i as f32 / 8.0) * std::f32::consts::FRAC_PI_2) * r))
        .collect();
    points.push(points[0]);
    painter.extend(Paint::dashed_line(&points, stroke, size.px(7.0).max(3.0), size.px(6.0).max(3.0)));
}

/// Words laid out to wrap in `width`, for what a page paints itself.
pub fn lay(ui: &Ui, size: Size, words: &str, of: fn(f32) -> FontId, units: f32, color: Color32, width: f32) -> Arc<Galley> {
    ui.painter().layout_job(job(words, size.font(of, units), color, 1.35, width))
}

/// A small glowing spot of `color`, centred on `at`.
pub fn dot(painter: &Painter, size: Size, at: Pos2, color: Color32) {
    let rect = Rect::from_center_size(at, Vec2::splat(size.px(10.0)));
    shine(painter, size, rect, 5.0, color, (0.9, 10.0), (0.0, 0.0));
    painter.circle_filled(at, size.px(5.0), color);
}

/// An outlined field for a few lines of at most `most` letters. `hint` is
/// also its accessible name.
pub fn text_area(ui: &mut Ui, size: Size, value: &mut String, hint: &str, most: usize, enabled: bool) -> Response {
    let id = ui.make_persistent_id(("pieces-area", hint));
    let focused = ui.memory(|m| m.has_focus(id));
    let back = ui.painter().add(Paint::Noop);
    let response = egui::Frame::new()
        .inner_margin(Margin::symmetric(size.px(14.0).round() as i8, size.px(10.0).round() as i8))
        .show(ui, |ui| {
            ui.add_enabled(
                enabled,
                egui::TextEdit::multiline(value)
                    .id(id)
                    .font(size.font(text, 17.0))
                    .frame(egui::Frame::NONE)
                    .hint_text(egui::RichText::new(hint).font(size.font(text, 17.0)).color(pal::muted()))
                    .desired_rows(4)
                    .char_limit(most)
                    .desired_width(f32::INFINITY),
            )
        });
    response.inner.widget_info(|| WidgetInfo::labeled(Role::MultilineTextInput, enabled, hint));
    let rect = response.response.rect;
    if focused {
        shine(ui.painter(), size, rect, 13.0, accent(), (0.35, 16.0), (0.0, 0.0));
    }
    let line = if focused { accent() } else { look().line };
    ui.painter().set(back, Paint::rect_stroke(rect, size.px(13.0), Stroke::new(size.px(1.5).max(1.0), line), StrokeKind::Inside));
    response.inner
}

/// A small outlined word.
pub fn tag(ui: &mut Ui, size: Size, words: &str, color: Color32) -> Response {
    tag_cornered(ui, size, words, color, 8.0)
}

/// `tag` with the square corners of the block pages.
pub fn tag_square(ui: &mut Ui, size: Size, words: &str, color: Color32) -> Response {
    tag_cornered(ui, size, &words.to_uppercase(), color, 3.0)
}

fn tag_cornered(ui: &mut Ui, size: Size, words: &str, color: Color32, corner: f32) -> Response {
    let pad = size.fit(Pos2::ZERO).vec(9.0, 2.0);
    let room = (ui.max_rect().width() - 2.0 * pad.x).max(1.0);
    let galley = fit::line(ui.painter(), room, fit::LEAST_TEXT, size.font(mono_bold, 14.5), 0.0, color, words);
    let (rect, response) = ui.allocate_exact_size(galley.size() + 2.0 * pad, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    ui.painter().rect_stroke(rect, size.px(corner), Stroke::new(size.px(1.5).max(1.0), color), StrokeKind::Inside);
    ui.painter().galley(rect.min + pad, galley, color);
    response
}

/// A bar `frac` full, as wide as there is room.
pub fn bar(ui: &mut Ui, size: Size, frac: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(13.0)), Sense::hover());
    let frac = frac.clamp(0.0, 1.0);
    response.widget_info(|| WidgetInfo { value: Some(f64::from((frac * 100.0).round())), ..WidgetInfo::new(Role::ProgressIndicator) });
    let painter = ui.painter();
    painter.rect_stroke(rect, rect.height() / 2.0, Stroke::new(size.px(1.5).max(1.0), look().line), StrokeKind::Inside);
    let inside = rect.shrink(size.px(3.5).max(2.0));
    let full = Rect::from_min_size(inside.min, vec2((inside.width() * frac.max(0.02)).max(inside.height()), inside.height()));
    shine(painter, size, full, 6.0, color, (0.9, 12.0), (0.0, 0.0));
    painter.rect_filled(full, full.height() / 2.0, color);
    response
}

/// The thin line between rows.
pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, look().line_soft));
}

/// The lit line things stand on, as wide as there is room.
pub fn shelf(ui: &mut Ui, size: Size) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(3.0)), Sense::hover());
    let color = accent().lerp_to_gamma(pal::violet(), 0.5);
    let radius = rect.height() / 2.0;
    soft(ui.painter(), rect, radius, color.gamma_multiply(0.45 * look().glow), size.px(24.0), false);
    soft(ui.painter(), rect, radius, color.gamma_multiply(0.6 * look().glow), size.px(12.0), false);
    ui.painter().rect_filled(rect, radius, color);
}

// ---------------------------------------------------------------- cards ---

/// The one big card: a thick rounded line in `color` that glows out and in.
pub fn glow_card<R>(ui: &mut Ui, size: Size, color: Color32, body: impl FnOnce(&mut Ui) -> R) -> R {
    let (x, y) = if size.narrow() { (22.0, 20.0) } else { (30.0, 26.0) };
    let around = size.px(6.0).round() as i8;
    let inside = Margin::symmetric(size.px(x).round() as i8, size.px(y).round() as i8);
    let shown = egui::Frame::new().outer_margin(Margin::same(around)).inner_margin(inside).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = size.px(14.0);
        body(ui)
    });
    let rect = shown.response.rect.shrink(f32::from(around));
    let painter = ui.painter();
    shine(painter, size, rect, 30.0, color, (0.75, 14.0), (0.1, 40.0));
    shine(painter, size, rect, 30.0, color, (0.26, 46.0), (0.0, 0.0));
    painter.rect_stroke(rect, size.px(30.0), Stroke::new(size.px(3.0).max(1.5), color), StrokeKind::Inside);
    shown.inner
}

/// The buddy walking along the work, `frac` of the way: a bar, a sticker at
/// each end if given, and `buddy` painted in the square it stands in.
pub fn walk(ui: &mut Ui, size: Size, frac: f32, from: Option<Sticker>, to: Option<Sticker>, buddy: impl FnOnce(&Painter, Rect)) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, size.px(86.0)), Sense::hover());
    let foot = rect.bottom() + size.px(13.0);
    let painter = ui.painter();
    let high = size.px(64.0);
    for (what, left) in [(from, true), (to, false)] {
        if let Some(what) = what {
            let wide = high * what.size().x / what.size().y;
            let x = if left { rect.left() } else { rect.right() - wide };
            let at = Rect::from_min_size(pos2(x, foot - size.px(11.0) - high), vec2(wide, high));
            sticker::paint_in(painter, at, what, Default::default());
        }
    }
    let (low, far) = (if from.is_some() { 0.15 } else { 0.05 }, if to.is_some() { 0.85 } else { 0.95 });
    let x = rect.left() + width * egui::lerp(low..=far, frac.clamp(0.0, 1.0));
    let side = size.px(84.0);
    buddy(painter, Rect::from_min_size(pos2(x - side / 2.0, foot - size.px(9.0) - side), Vec2::splat(side)));
    let below = ui.spacing().item_spacing.y;
    ui.add_space(-below);
    bar(ui, size, frac, accent());
}

/// What a part with nothing in it says: a sticker, a title and some words, in
/// the middle.
pub fn nothing(ui: &mut Ui, size: Size, what: Sticker, title: &str, words: &str) {
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = size.px(12.0);
        let high = size.px(150.0).min(ui.available_width() * what.size().y / what.size().x);
        let (rect, _) = ui.allocate_exact_size(vec2(high * what.size().x / what.size().y, high), Sense::hover());
        sticker::paint_in(ui.painter(), rect, what, Default::default());
        say(ui, size, title, text_strong, 21.0, pal::text());
        say(ui, size, words, text, 17.0, pal::muted());
    });
}

/// A question over the page: a veil, a glowing card, and `body` under the
/// title (its buttons too). The flag is true when Escape or a click outside
/// asks to close it.
pub fn ask<R>(ui: &Ui, size: Size, salt: &str, color: Color32, title: &str, body: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    let ground = look().ground;
    let window = ui.ctx().content_rect().size();
    // Room round the card for its glow.
    let around = size.px(30.0);
    let modal = egui::Modal::new(Id::unique(("pieces-ask", salt)))
        .backdrop_color(ground.gamma_multiply(0.82))
        .frame(egui::Frame::new())
        .show(ui.ctx(), |ui| {
            size.style(ui);
            ui.set_width(size.px(660.0).min(window.x - size.px(48.0)) + 2.0 * around);
            let most = (window.y - TITLE_BAR_HEIGHT - size.px(48.0)).max(1.0);
            ScrollArea::vertical()
                .max_height(most)
                .min_scrolled_height(most)
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(Margin::same(around.round() as i8))
                        .show(ui, |ui| {
                            // The card's own ground, under what is in it.
                            let back = ui.painter().add(Paint::Noop);
                            let card = ui.scope(|ui| {
                                glow_card(ui, size, color, |ui| {
                                    say(ui, size, title, text_strong, 27.0, pal::text());
                                    body(ui)
                                })
                            });
                            let rect = card.response.rect.shrink(size.px(6.0).round());
                            ui.painter().set(back, Paint::rect_filled(rect, size.px(30.0), ground));
                            card.inner
                        })
                        .inner
                })
                .inner
        });
    let close = modal.should_close();
    (modal.inner, close)
}

/// Words at the end of a `head` line or beside a button, in grey.
pub fn muted(ui: &mut Ui, size: Size, words: &str) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(words).font(size.font(text, 17.0)).color(pal::muted())).selectable(false))
}

/// Text at `at` in the given corner or middle, in one line of at most `most`
/// points (it shrinks, then is cut).
#[allow(clippy::too_many_arguments)]
pub fn line(painter: &Painter, size: Size, at: Pos2, align: Align2, of: fn(f32) -> FontId, units: f32, color: Color32, most: f32, words: &str) -> Rect {
    let galley = fit::line(painter, most, fit::LEAST_TEXT, size.font(of, units), 0.0, color, words);
    let rect = align.anchor_size(at, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_follows_the_room() {
        // The page's room: the window less the signpost and the title bar.
        let of = |w: f32, h: f32| Size::of(vec2(w, h), vec2(w, h));
        assert_eq!(of(1704.0, 1044.0).shape, Shape::Usual);
        assert!((of(1704.0, 1044.0).u - 1.044).abs() < 0.001);
        assert_eq!((of(770.0, 624.0).shape, of(770.0, 624.0).u), (Shape::Narrow, 0.8));
        assert_eq!((of(3190.0, 1404.0).shape, of(3190.0, 1404.0).u), (Shape::Vast, 1.3));
        assert_eq!(of(500.0, 400.0).shape, Shape::Tiny);
    }

    #[test]
    fn a_roomy_page_grows_with_a_big_window_only() {
        let both = |w: f32, h: f32| (Size::of(vec2(w, h), vec2(w, h)), Size::roomy(vec2(w, h), vec2(w, h)));
        // The smallest window: nothing changes.
        let (plain, roomy) = both(770.0, 624.0);
        assert_eq!(plain.u, roomy.u);
        for (w, h) in [(890.0, 1264.0), (1704.0, 1044.0), (3190.0, 1404.0), (4870.0, 1404.0)] {
            let (plain, roomy) = both(w, h);
            assert!(roomy.u > plain.u && roomy.u <= ROOMY_MOST, "{w} by {h}");
            assert_eq!(plain.shape, roomy.shape);
        }
    }

    #[test]
    fn zoom_is_not_fitted_away() {
        // 1920 by 1080 zoomed 1.25: fewer points of room, the same without zoom.
        let plain = Size::of(vec2(1704.0, 1044.0), vec2(1704.0, 1044.0));
        let zoomed = Size::of(vec2(1704.0, 1044.0), vec2(1320.0, 828.0));
        assert!((plain.u - zoomed.u).abs() < 0.001);
        assert_eq!(zoomed.shape, Shape::Narrow);
    }

    #[test]
    fn units_become_points_and_text_has_a_floor() {
        let size = Size { u: 0.8, shape: Shape::Narrow };
        assert_eq!(size.px(50.0), 40.0);
        assert_eq!(size.font(text, 17.0).size, 13.5);
        assert_eq!(size.font(text, 9.0).size, fit::LEAST_TEXT);
    }

    #[test]
    fn everything_draws() {
        let ctx = egui::Context::default();
        crate::setup(&ctx);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960.0, 660.0))), ..Default::default() };
        let mut value = "a".to_owned();
        // A few frames: what is laid out by last time's sizes must settle.
        for n in 0..5 {
            let mut out = ctx.run_ui(input.clone(), |ui| {
                page(ui, "test", |ui, size| {
                    top(ui, size, |ui| { title(ui, size, "Title"); }, |ui| { Press::new("Again").quiet().small().icon(Glyph::Again).show(ui, size); });
                    columns(ui, size, "cols", &Plan { usual: &[1.0, 1.0], vast: &[1.0, 1.0], narrow: &[&[(0, 1.0), (1, 1.0)]] }, |ui, i| {
                        ui.push_id(i, |ui| {
                            head(ui, size, "Label", |ui| { link("A link").icon(Glyph::Out).quiet().show(ui, size); });
                            assert!(!call(ui, size, "Go", i == 0));
                            assert_eq!(choice(ui, size, &["One", "Two"], 0), None);
                            assert_eq!(places(ui, size, &[("Check my PC", Sticker::Spyglass)], 0), None);
                            search(ui, size, &mut value, "Search");
                            assert!(!tick(ui, size, Tick::Partly, "Tick", true, true));
                            assert!(!switch(ui, size, true, "Switch", "Words", true, "Tip", true));
                            row(ui, size, Some(Sticker::Spyglass), "Row", "Words", |ui| tag(ui, size, "Tag", accent()));
                            bar(ui, size, 0.4, accent());
                            rule(ui);
                            shelf(ui, size);
                            glow_card(ui, size, accent(), |ui| walk(ui, size, 0.5, Some(Sticker::Spyglass), None, |_, _| {}));
                            middle(ui, size, "middle", 620.0, |ui| nothing(ui, size, Sticker::IglooAsleep, "Nothing", "Words"));
                        });
                    });
                    ask(ui, size, "ask", accent(), "Sure?", |ui| Press::new("Yes").show(ui, size));
                });
                assert!(n < 3 || !ui.ctx().will_discard(), "still moving");
            });
            out.textures_delta.clear();
        }
    }
}
