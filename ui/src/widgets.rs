//! Shared widgets in the "Line Igloo" look: everything is a thin outline
//! on the dark ground, square-cornered, and glow is the only depth. Each
//! returns plain values (`bool` for "was clicked") so screens stay simple.
//! Hover and selection fade in over a few frames (`animate_bool_with_time`).

use crate::tip::Tip as _;
use crate::feel::bounce;
use eframe::egui::{
    self, text::LayoutJob, vec2, Align, Align2, Color32, CursorIcon, FontId, Frame, InnerResponse, Layout, Margin,
    Rect, Response, RichText, Sense, Stroke, StrokeKind, TextFormat, Ui, Vec2,
};

use crate::{fonts::*, paint, paint::Icon, tokens::*};

/// How long hover and selection fades take, in seconds.
const FADE: f32 = 0.12;

/// The colour family of a badge, dot or message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Neutral,
    /// Cyan: information, "all".
    Accent,
    /// Mint: OK, done, installed.
    Ok,
    /// Amber: updated, running, needs a look.
    Warn,
    Error,
    /// Coral: new. Use sparingly: coral is the call-to-action colour.
    New,
}

impl Tone {
    pub fn color(self) -> Color32 {
        match self {
            Tone::Neutral => crate::pal::muted(),
            Tone::Accent => accent(),
            Tone::Ok => crate::pal::mint(),
            Tone::Warn => crate::pal::amber(),
            Tone::Error => crate::pal::error(),
            Tone::New => crate::pal::coral(),
        }
    }
}

/// One line of text with extra space between the letters (the mono labels'
/// `letter-spacing`). `spacing` is in em, like CSS: 0.25 = a quarter of the
/// font size.
pub fn spaced_job(text: &str, font: FontId, color: Color32, spacing: f32) -> LayoutJob {
    let extra = font.size * spacing;
    let mut job = LayoutJob::default();
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: extra,
            ..Default::default()
        },
    );
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = false;
    job
}

/// A mono label in capitals with wide letter spacing, as a plain label
/// that takes layout space ("112 MODS · ALL MATCH").
pub fn mono_label(ui: &mut Ui, text: &str, size: f32, color: Color32, spacing: f32) -> Response {
    let job = spaced_job(&text.to_uppercase(), mono(size), color, spacing);
    ui.add(egui::Label::new(job).selectable(false))
}

// ------------------------------------------------------------------ Cards ---

/// The frame of a card: a 1 px outline on the ground, no fill, no shadow,
/// rounded corners.
pub fn card_frame() -> Frame {
    // Admin and Panel have open columns, not boxes (see `neon`).
    if crate::neon::on() {
        return Frame::new();
    }
    Frame::new()
        .stroke(Stroke::new(1.0, look().line))
        .corner_radius(radius::CARD)
        .inner_margin(Margin::symmetric(20, space::M as i8))
}

/// Two columns where the page is at least `from` wide, the left one `share`
/// of it, else one under the other. `draw` is called for each side in turn.
pub fn split_wide(ui: &mut Ui, from: f32, share: f32, mut draw: impl FnMut(&mut Ui, Side)) {
    let width = ui.available_width();
    if width < from {
        draw(ui, Side::Left);
        ui.add_space(space::L);
        draw(ui, Side::Right);
        return;
    }
    let left = ((width - space::XL) * share).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = space::XL;
        for (side, wide) in [(Side::Left, left), (Side::Right, width - space::XL - left)] {
            ui.vertical(|ui| {
                ui.set_width(wide);
                draw(ui, side);
            });
        }
    });
}

/// The gap between lines inside a card.
pub const CARD_LINE_GAP: f32 = 9.0;

/// A card that fills the available width.
pub fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    card_scaled(ui, 1.0, add_contents)
}

/// `card`, its margins and gaps `by` times their usual size.
pub fn card_scaled<R>(ui: &mut Ui, by: f32, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let frame = card_frame();
    let margin = frame.inner_margin * by;
    frame.inner_margin(margin).show(ui, |ui| {
        ui.set_width(ui.available_width());
        // Cards hold a few short lines (name, details, status): give them
        // more air than the default 6 px, so they don't read as one block.
        ui.spacing_mut().item_spacing.y = CARD_LINE_GAP * by;
        add_contents(ui)
    })
}

/// A fixed-size card the whole of which can be clicked (Home's feature
/// cards). Under the mouse its outline turns cyan and glows.
/// `add_contents` gets how hovered it is (0 to 1) to animate its own parts.
/// Widgets added inside (a button) get their own clicks: the card is
/// registered first, so they sit on top. Returns the card's click response.
pub fn clickable_card(ui: &mut Ui, size: Vec2, add_contents: impl FnOnce(&mut Ui, f32)) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let t = ui.ctx().animate_bool_with_time(response.id, response.contains_pointer(), FADE * 1.5);
    // It lifts under the pointer and gives when pressed.
    let face = rect.translate(vec2(0.0, bounce(ui, &response) - 2.0 * t));
    let painter = ui.painter();
    if t > 0.0 {
        painter.rect_filled(face, radius::CARD, accent().gamma_multiply(0.03 * t));
    }
    paint::neon_rect(painter, face, 1.0, look().line.lerp_to_gamma(accent().gamma_multiply(0.8), t), 0.6 * t);
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if response.has_focus() {
        painter.rect_stroke(rect.expand(3.0), radius::BUTTON + 3, Stroke::new(1.0, accent()), StrokeKind::Outside);
    }
    let inner = rect.shrink(space::L);
    // A child Ui that takes no space of its own: the card already
    // allocated its rect, so the next card starts right after it.
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
    child.set_clip_rect(inner.expand(space::L).intersect(ui.clip_rect()));
    add_contents(&mut child, t);
    response
}

/// A feature's line icon at the top of its Home card, in cyan. `lit`
/// (0 to 1) adds its glow.
pub fn icon_tile(ui: &mut Ui, icon: Icon, lit: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
    let painter = ui.painter();
    paint::neon_rect(painter, rect, 1.0, accent().gamma_multiply(0.35 + 0.5 * lit), lit);
    paint::icon(painter, Rect::from_center_size(rect.center(), Vec2::splat(22.0)), icon, accent());
    response
}

// ---------------------------------------------------------------- Buttons ---

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Secondary,
    Small,
}

const PRIMARY_HEIGHT: f32 = 42.0;

/// The three buttons share one drawing: an outline, a mono label in
/// capitals with wide letter spacing, a glow that grows on hover, and a
/// focus ring for the keyboard. None of them is filled.
/// How round a filled call to action is.
const FILLED_RADIUS: u8 = 10;

/// A button's hotkey: a small badge over its top left corner. A hotkey is
/// never written in the label, which stays in the middle of its button.
pub fn hotkey_badge(painter: &egui::Painter, corner: egui::Pos2, key: &str, ink: Color32, fill: Color32, by: f32) {
    let galley = painter.layout_no_wrap(key.to_uppercase(), mono_bold(9.0 * by), ink);
    let tall = (14.0 * by).max(galley.size().y);
    let area = Rect::from_center_size(corner + vec2(1.0, 1.0) * by, vec2(tall.max(galley.size().x + 6.0 * by), tall));
    painter.rect(area, 4.0 * by, fill, Stroke::new(1.0, ink), StrokeKind::Inside);
    painter.galley(area.center() - galley.size() / 2.0, galley, ink);
}

/// `small_button` that also answers to a key, shown on its corner. The caller
/// reads the key: what it does depends on the page.
pub fn small_button_keyed(ui: &mut Ui, label: &str, key: &str, enabled: bool) -> bool {
    button_keyed(ui, label, enabled, ButtonKind::Small, None, 1.0, Some(key))
}

fn button(ui: &mut Ui, label: &str, enabled: bool, kind: ButtonKind, wide: Option<f32>, by: f32) -> bool {
    button_keyed(ui, label, enabled, kind, wide, by, None)
}

#[allow(clippy::too_many_arguments)]
fn button_keyed(ui: &mut Ui, label: &str, enabled: bool, kind: ButtonKind, wide: Option<f32>, by: f32, key: Option<&str>) -> bool {
    let enabled = enabled && ui.is_enabled();
    let (font, spacing, height, pad, min_width, color, line) = match kind {
        ButtonKind::Primary => (mono_bold(14.0), 0.25, PRIMARY_HEIGHT, 24.0, 120.0, crate::pal::coral(), 1.5),
        ButtonKind::Secondary => (mono_bold(13.0), 0.15, 38.0, 18.0, 0.0, accent(), 1.0),
        ButtonKind::Small => (mono_bold(12.0), 0.12, 30.0, 12.0, 0.0, accent(), 1.0),
    };
    let color = if enabled { color } else { crate::pal::muted().gamma_multiply(0.7) };
    let font = FontId::new(font.size * by, font.family);
    let (height, pad, min_width) = (height * by, pad * by, min_width * by);
    // In Banada itself the one call to action is filled, on every page.
    let filled = enabled && kind == ButtonKind::Primary && !crate::neon::on();
    let ink = if filled { crate::pal::on_fill() } else { color };
    let job = spaced_job(&label.to_uppercase(), font, ink, spacing);
    let galley = ui.painter().layout_job(job);
    // Letter spacing also follows the last letter; leave it out when centring.
    let text_width = galley.size().x - galley.job.sections[0].format.extra_letter_spacing;
    // In Admin and Panel the quiet actions are plain cyan words.
    let plain = crate::neon::on() && kind != ButtonKind::Primary && wide.is_none();
    let pad = if plain { 8.0 } else { pad };
    let size = match wide {
        // One of a row of equals: all one height, whichever is coral.
        Some(width) => vec2(width.max(text_width + 16.0), 42.0),
        None => vec2((text_width + 2.0 * pad).max(min_width), height),
    };
    // In a row a cyan button takes the coral one's height and sits in the
    // middle of it, so that the two stand level.
    let beside = kind == ButtonKind::Secondary && wide.is_none() && ui.layout().main_dir().is_horizontal();
    let room = if beside { vec2(size.x, PRIMARY_HEIGHT * by) } else { size };
    let (rect, response) = ui.allocate_exact_size(room, if enabled { Sense::click() } else { Sense::hover() });
    let rect = Rect::from_center_size(rect.center(), size);
    // It gives under the finger and springs back.
    let rect = crate::feel::give(ui, &response, rect);
    // The words are painted, so they are named here: as written, not in capitals.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let hover = ui.ctx().animate_bool_with_time(response.id, enabled && response.hovered(), FADE);
    let pressed = enabled && response.is_pointer_button_down_on();
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let round = if filled {
            FILLED_RADIUS
        } else if !crate::neon::on() {
            0
        } else if kind == ButtonKind::Primary {
            crate::neon::CALL_RADIUS
        } else {
            crate::neon::RADIUS
        };
        if filled {
            crate::fit::soft(painter, rect, f32::from(round), color.gamma_multiply((0.53 + 0.27 * hover) * look().glow), 14.0, false);
            painter.rect_filled(rect, round, color);
            if pressed {
                painter.rect_filled(rect, round, look().ground.gamma_multiply(0.18));
            }
        } else if enabled {
            let fill = if pressed { 0.16 } else { 0.07 * hover };
            if fill > 0.0 {
                painter.rect_filled(rect, round, color.gamma_multiply(fill));
            }
            // The primary button always glows a little; the others only
            // under the mouse.
            let resting = if kind == ButtonKind::Primary { 0.6 } else { 0.0 };
            let line_color = if kind == ButtonKind::Primary { color } else { color.gamma_multiply(0.55 + 0.45 * hover) };
            if !crate::neon::on() {
                paint::neon_rect(painter, rect, line, line_color, resting + (1.0 - resting) * hover);
            } else if !plain {
                let line = if kind == ButtonKind::Primary { 2.0 } else { line };
                crate::neon::small_outline(painter, rect, round, line, line_color, resting + (1.0 - resting) * hover);
            }
        } else if !plain {
            painter.rect_stroke(rect, round, Stroke::new(1.0, look().line), StrokeKind::Inside);
        }
        if response.has_focus() {
            painter.rect_stroke(rect.expand(3.0), round, Stroke::new(1.0, look().accent_hover), StrokeKind::Outside);
        }
        let pos = egui::pos2(rect.center().x - text_width / 2.0, rect.center().y - galley.size().y / 2.0);
        if enabled && !filled && kind == ButtonKind::Primary {
            paint::glow_galley(painter, pos, &galley, crate::pal::coral_glow());
        }
        painter.galley(pos, galley, ink);
        if let Some(key) = key {
            hotkey_badge(painter, rect.left_top(), key, color, look().ground, by);
        }
    }
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

/// The one call to action of a screen ("ENTER →", "INSTALL"): filled
/// with coral (outlined in Admin). At most one per screen; use `secondary_button` or
/// `small_button` for the rest.
pub fn primary_button(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    button(ui, label, enabled, ButtonKind::Primary, None, 1.0)
}

/// `primary_button`, `by` times its usual size.
pub fn primary_button_scaled(ui: &mut Ui, label: &str, enabled: bool, by: f32) -> bool {
    button(ui, label, enabled, ButtonKind::Primary, None, by)
}

/// Any other action: outlined in cyan, glowing under the mouse.
pub fn secondary_button(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    button(ui, label, enabled, ButtonKind::Secondary, None, 1.0)
}

/// `secondary_button` on a flowing page drawn `by` times its usual size.
pub fn secondary_button_scaled(ui: &mut Ui, label: &str, enabled: bool, by: f32) -> bool {
    button(ui, label, enabled, ButtonKind::Secondary, None, by)
}

/// A compact action inside a row or a banner.
pub fn small_button(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    button(ui, label, enabled, ButtonKind::Small, None, 1.0)
}

/// `small_button`, `by` times its usual size (`secondary_button_scaled`).
pub fn small_button_scaled(ui: &mut Ui, label: &str, enabled: bool, by: f32) -> bool {
    button(ui, label, enabled, ButtonKind::Small, None, by)
}

/// A move at the card table: every one as wide as the next, so a row of
/// them sits evenly under the cards. `primary`: coral.
pub fn move_button(ui: &mut Ui, label: &str, enabled: bool, primary: bool, width: f32) -> bool {
    let kind = if primary { ButtonKind::Primary } else { ButtonKind::Secondary };
    button(ui, label, enabled, kind, Some(width), 1.0)
}

/// How wide each of `moves` buttons is, so that they fit in one row.
pub fn move_width(ui: &Ui, moves: usize) -> f32 {
    let gaps = space::S * moves.saturating_sub(1) as f32;
    ((ui.available_width() - gaps) / moves.max(1) as f32).floor().min(116.0)
}

/// A row in the middle of the space there is. Its width is only known once it
/// is laid out, so a row that changed is drawn over before it is shown.
pub fn centred_row<R>(ui: &mut Ui, salt: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.scope_id().with(("centred", salt));
    let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let pad = ((ui.available_width() - last) / 2.0).max(0.0);
    let (inner, width) = ui
        .horizontal(|ui| {
            ui.add_space(pad);
            let row = ui.scope(add);
            (row.inner, row.response.rect.width())
        })
        .inner;
    if (width - last).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, width));
        ui.ctx().request_discard("a centred row changed width");
        ui.ctx().request_repaint();
    }
    inner
}

/// Text that acts like a link: underlined on hover, dimmed when disabled.
pub fn link(ui: &mut Ui, label: &str, color: Color32, enabled: bool) -> bool {
    let color = if enabled { color } else { crate::pal::muted().gamma_multiply(0.5) };
    let response = ui.add(
        egui::Label::new(RichText::new(label).color(color))
            .selectable(false)
            .sense(if enabled { Sense::click() } else { Sense::hover() }),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, enabled && ui.is_enabled(), label));
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .hline(response.rect.x_range(), response.rect.bottom(), Stroke::new(1.0, color));
    }
    enabled && response.clicked()
}

/// A two-sided outline switch ("KEEP MINE | REPLACE"). The chosen side is
/// filled with its colour (`colors`) and dark text. Returns the side that
/// was clicked this frame, if any (0 = left, 1 = right).
pub fn segmented<const N: usize>(ui: &mut Ui, labels: [&str; N], chosen: usize, colors: [Color32; N], enabled: bool) -> Option<usize> {
    segmented_as(ui, labels, labels, chosen, colors, enabled)
}

/// `segmented` that writes `labels` (short names, say) while each side keeps
/// its `names` for screen readers and tests.
pub fn segmented_as<const N: usize>(ui: &mut Ui, labels: [&str; N], names: [&str; N], chosen: usize, colors: [Color32; N], enabled: bool) -> Option<usize> {
    let enabled = enabled && ui.is_enabled();
    let by = crate::fit::flowing(ui);
    let font = mono_bold((12.0 * by).max(crate::fit::LEAST_TEXT));
    let galleys = labels.map(|l| ui.painter().layout_job(spaced_job(&l.to_uppercase(), font.clone(), crate::pal::text(), 0.08)));
    let widths: [f32; N] = std::array::from_fn(|i| galleys[i].size().x + 24.0 * by);
    let height = 30.0 * by;
    let (rect, _) = ui.allocate_exact_size(vec2(widths.iter().sum(), height), Sense::hover());
    let mut clicked = None;
    let mut x = rect.left();
    for (i, galley) in galleys.into_iter().enumerate() {
        let side = Rect::from_min_size(egui::pos2(x, rect.top()), vec2(widths[i], height));
        x += widths[i];
        let response = ui.interact(side, ui.scope_id().with(("segmented", names[i])), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, i == chosen, names[i]));
        let painter = ui.painter();
        let text_color = if i == chosen {
            let color = if enabled { colors[i] } else { crate::pal::muted() };
            // No filled boxes in Admin and Panel: the chosen one is ringed.
            if crate::neon::on() {
                crate::neon::small_outline(painter, side.shrink(1.0), crate::neon::RADIUS, 1.5, color, 0.6);
                color
            } else {
                painter.rect_filled(side, radius::BUTTON, color);
                crate::pal::on_fill()
            }
        } else {
            if enabled && response.hovered() {
                painter.rect_filled(side, radius::BUTTON, colors[i].gamma_multiply(0.10));
            }
            crate::pal::muted()
        };
        painter.galley_with_override_text_color(side.center() - galley.size() / 2.0, galley, text_color);
        if enabled && response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if response.clicked() && i != chosen {
            clicked = Some(i);
        }
    }
    if !crate::neon::on() {
        ui.painter().rect_stroke(rect, radius::BUTTON, Stroke::new(1.0, crate::pal::muted().gamma_multiply(0.5)), StrokeKind::Inside);
    }
    clicked
}

/// One place in a `menu`.
pub struct MenuItem<'a> {
    pub label: &'a str,
    /// Its fill when chosen.
    pub color: Color32,
    /// Not open yet: dimmed, and `hint` says when.
    pub enabled: bool,
    pub hint: Option<String>,
}

/// Between a menu and the group set apart from it, at least.
const MENU_APART: f32 = 24.0;

/// The same switch for a whole menu of places: one strip, the chosen one
/// filled, and the last `apart` items as a strip of their own at the right
/// end. The words close up before anything breaks onto a second row. Returns
/// the one clicked, the chosen one too.
pub fn menu(ui: &mut Ui, items: &[MenuItem], chosen: usize, apart: usize) -> Option<usize> {
    strip(ui, items, chosen, apart, Words::Places)
}

/// The tabs over a page: the boxes of `segmented`, which shrink and then wrap
/// as a `menu` does. Returns the one clicked, the chosen one too.
pub fn tabs(ui: &mut Ui, labels: &[&str], chosen: usize) -> Option<usize> {
    strip(ui, &tab_items(labels), chosen, 0, Words::Tabs)
}

/// `tabs` for names that are written as they are, such as files'.
pub fn name_tabs(ui: &mut Ui, names: &[&str], chosen: usize) -> Option<usize> {
    strip(ui, &tab_items(names), chosen, 0, Words::Names)
}

fn tab_items<'a>(labels: &[&'a str]) -> Vec<MenuItem<'a>> {
    labels.iter().map(|&label| MenuItem { label, color: accent(), enabled: true, hint: None }).collect()
}

/// What a strip's boxes hold: a menu's words are in each one's colour, tabs'
/// are quiet until chosen.
#[derive(Clone, Copy, PartialEq)]
enum Words {
    Places,
    Tabs,
    Names,
}

fn strip(ui: &mut Ui, items: &[MenuItem], chosen: usize, apart: usize, words_are: Words) -> Option<usize> {
    let room = ui.available_width();
    // The largest lettering that fits on one row: (size, spacing, least room
    // beside a word).
    let mut fitted = None;
    for (size, spacing, least) in [(12.0, 0.08, 12.0), (11.0, 0.03, 10.0), (10.5, 0.0, 8.0)] {
        let galleys: Vec<_> = items
            .iter()
            .map(|i| {
                let label = if words_are == Words::Names { i.label.to_owned() } else { i.label.to_uppercase() };
                ui.painter().layout_job(spaced_job(&label, mono_bold(size), crate::pal::text(), spacing))
            })
            .collect();
        let words: f32 = galleys.iter().map(|g| g.size().x).sum();
        let split = if apart > 0 { MENU_APART } else { 0.0 };
        let pad = ((room - words - split) / items.len().max(1) as f32).floor();
        let fits = pad >= least;
        // Too many even for the smallest: rows of the usual size.
        if fitted.is_none() || fits {
            fitted = Some((galleys, pad.clamp(least, 24.0)));
        }
        if fits {
            break;
        }
    }
    let (galleys, pad) = fitted?;
    let height = 32.0;
    let gap = 6.0;
    let width = |i: usize| galleys[i].size().x + pad;
    // Where each one goes: (row, left edge from the menu's).
    let first_apart = items.len().saturating_sub(apart);
    let mut places = Vec::with_capacity(items.len());
    let (mut row, mut x) = (0, 0.0);
    for i in 0..first_apart {
        if x + width(i) > room && x > 0.0 {
            (row, x) = (row + 1, 0.0);
        }
        places.push((row, x));
        x += width(i);
    }
    // The group apart stays together, on the last row if there is room.
    let wide: f32 = (first_apart..items.len()).map(width).sum();
    if apart > 0 && x + MENU_APART + wide > room && x > 0.0 {
        row += 1;
    }
    let mut x = (room - wide).max(0.0);
    for i in first_apart..items.len() {
        places.push((row, x));
        x += width(i);
    }
    let (all, _) = ui.allocate_exact_size(vec2(room, (row + 1) as f32 * (height + gap) - gap), Sense::hover());
    let mut clicked = None;
    // Each strip's outline: one for every run in a row.
    let mut strips: Vec<((usize, bool), Rect)> = Vec::new();
    for (i, &(row, x)) in places.iter().enumerate() {
        let item = &items[i];
        let enabled = item.enabled && ui.is_enabled();
        let side = Rect::from_min_size(all.min + vec2(x, row as f32 * (height + gap)), vec2(width(i), height));
        let strip = (row, i >= first_apart);
        match strips.last_mut() {
            Some((last, rect)) if *last == strip => *rect = rect.union(side),
            _ => strips.push((strip, side)),
        }
        let response = ui.interact(side, ui.scope_id().with(("menu", i, item.label)), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, i == chosen, item.label));
        let painter = ui.painter();
        let underlined = crate::neon::on() && words_are != Words::Places;
        let text_color = if underlined {
            if i == chosen {
                painter.hline(side.shrink2(vec2(pad / 2.0 - 2.0, 0.0)).x_range(), side.bottom() - 1.0, Stroke::new(2.0, item.color));
                item.color
            } else {
                if response.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    crate::pal::text()
                } else {
                    crate::pal::muted()
                }
            }
        } else if i == chosen {
            painter.rect_filled(side, radius::BUTTON, item.color);
            crate::pal::on_fill()
        } else if !enabled {
            crate::pal::muted().gamma_multiply(0.45)
        } else {
            if response.hovered() {
                painter.rect_filled(side, radius::BUTTON, item.color.gamma_multiply(0.10));
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if words_are == Words::Places { item.color } else { crate::pal::muted() }
        };
        painter.galley_with_override_text_color(side.center() - galleys[i].size() / 2.0, galleys[i].clone(), text_color);
        if enabled && response.clicked() {
            clicked = Some(i);
        }
        if let Some(hint) = &item.hint {
            response.tip(hint);
        }
    }
    if crate::neon::on() && words_are != Words::Places {
        return clicked;
    }
    for (_, rect) in strips {
        ui.painter().rect_stroke(rect, radius::BUTTON, Stroke::new(1.0, crate::pal::muted().gamma_multiply(0.5)), StrokeKind::Inside);
    }
    clicked
}

// -------------------------------------------------------- Badges and dots ---

/// A tag: mono capitals in a 1 px outline of its tone's colour, with a
/// faint glow ("OK", "NEW", "UPDATED", "1 update").
pub fn badge(ui: &mut Ui, label: &str, tone: Tone) -> Response {
    tag(ui, label, tone.color())
}

/// A badge in any of the design's colours.
pub fn tag(ui: &mut Ui, label: &str, color: Color32) -> Response {
    tag_scaled(ui, label, color, 1.0)
}

/// `tag`, `by` times its usual size.
pub fn tag_scaled(ui: &mut Ui, label: &str, color: Color32, by: f32) -> Response {
    let galley = ui.painter().layout_job(spaced_job(&tag_case(label), mono(11.0 * by), color, 0.12));
    let size = galley.size() + vec2(16.0, 6.0) * by;
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if crate::neon::on() {
        crate::neon::small_outline(ui.painter(), rect, 6, 1.0, color, 0.35);
    } else {
        paint::neon_rect(ui.painter(), rect, 1.0, color, 0.35);
    }
    // Centre on the letters, not on the spacing after the last one.
    let shift = galley.job.sections[0].format.extra_letter_spacing / 2.0;
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0 + vec2(shift, 0.0), galley, color);
    response
}

/// Tags are in capitals, except a version ("v1.0.0" stays as it is).
fn tag_case(label: &str) -> String {
    let mut chars = label.chars();
    if chars.next() == Some('v') && chars.next().is_some_and(|c| c.is_ascii_digit()) {
        label.to_owned()
    } else {
        label.to_uppercase()
    }
}

/// A small glowing dot (online, unread).
pub fn dot(ui: &mut Ui, color: Color32, diameter: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    ui.painter().circle_filled(rect.center(), diameter * 1.1, color.gamma_multiply(0.10));
    ui.painter().circle_filled(rect.center(), diameter * 0.75, color.gamma_multiply(0.20));
    ui.painter().circle_filled(rect.center(), diameter / 2.0, color);
    response
}

// --------------------------------------------------------------- Progress ---

/// A progress line `width` wide, `fraction` (0 to 1) along: 3 px of cyan
/// with a glow. For work that is running right now, use
/// `progress_bar_live`.
pub fn progress_bar(ui: &mut Ui, fraction: f32, width: f32) -> Response {
    bar(ui, fraction, width, false)
}

/// A progress line for work that is running right now: a brighter light
/// travels along the lit part. It keeps the window repainting, so only
/// while running.
pub fn progress_bar_live(ui: &mut Ui, fraction: f32, width: f32) -> Response {
    bar(ui, fraction, width, true)
}

fn bar(ui: &mut Ui, fraction: f32, width: f32, live: bool) -> Response {
    let height = 3.0;
    // Some room above and below for the glow.
    let (outer, response) = ui.allocate_exact_size(vec2(width, height + 8.0), Sense::hover());
    let rect = Rect::from_center_size(outer.center(), vec2(width, height));
    let painter = ui.painter();
    painter.rect_filled(rect, 0, look().track);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        let filled = rect.width() * fraction;
        let y = rect.center().y;
        let points = vec![egui::pos2(rect.left(), y), egui::pos2(rect.left() + filled, y)];
        paint::neon_line(painter, points, height, accent());
        if live && fraction < 1.0 {
            // A light 40 points wide that runs along the lit part every 1.6 s.
            let time = ui.input(|i| i.time) as f32;
            let x = rect.left() + (time / 1.6).fract() * filled;
            let spot = Rect::from_center_size(egui::pos2(x, y), vec2(40.0, height)).intersect(rect);
            paint::gradient_rect(painter, spot, 0.0, false, |t| {
                Color32::from_white_alpha((150.0 * (1.0 - (2.0 * t - 1.0).abs())) as u8)
            });
            ui.ctx().request_repaint();
        }
    }
    response
}

/// A progress line with its labels above it: what is happening on the left
/// ("UPDATING"), how far on the right ("41 / 96"), both mono cyan.
pub fn progress_line(ui: &mut Ui, label: &str, count: &str, fraction: f32, width: f32, live: bool) -> Response {
    let (row, _) = ui.allocate_exact_size(vec2(width, 16.0), Sense::hover());
    let painter = ui.painter();
    painter.text(row.left_center(), Align2::LEFT_CENTER, label.to_uppercase(), mono(12.0), accent());
    painter.text(row.right_center(), Align2::RIGHT_CENTER, count, mono(12.0), accent());
    bar(ui, fraction, width, live)
}

// ---------------------------------------------------------------- Headers ---

/// The logo: "Banada" in the neon script, warm white with a coral glow.
pub fn logo(ui: &mut Ui, size: f32) -> Response {
    script_title(ui, "Banada", size)
}

/// Words in the neon script, warm white with a coral glow: the logo and
/// page titles only.
pub fn script_title(ui: &mut Ui, title: &str, size: f32) -> Response {
    let galley = ui.painter().layout_no_wrap(title.to_owned(), script(size), crate::pal::warm_white());
    // The script's letters reach out of their box a little; leave room so
    // the glow isn't clipped.
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(size * 0.2, 0.0), Sense::hover());
    let pos = rect.min + vec2(size * 0.05, 0.0);
    paint::glow_galley(ui.painter(), pos, &galley, crate::pal::coral_glow());
    ui.painter().galley(pos, galley, crate::pal::warm_white());
    response
}

/// The small mono label over a page title ("WHAT CHANGED"), in cyan.
pub fn eyebrow(ui: &mut Ui, label: &str) -> Response {
    mono_label(ui, label, 12.0, accent(), 0.25)
}

/// A page title in the neon script.
pub fn heading(ui: &mut Ui, title: &str) {
    script_title(ui, title, 52.0);
    ui.add_space(4.0);
}

/// A page's header: title, an optional line under it, and actions on the
/// right (whatever `actions` returns, e.g. which button was pressed). A
/// long subtitle wraps before the actions instead of running under them.
pub fn page_header<A>(ui: &mut Ui, title: &str, subtitle: Option<&str>, actions: impl FnOnce(&mut Ui) -> A) -> A {
    page_header_with(ui, None, title, subtitle, actions)
}

/// `page_header` with a mono eyebrow over the title ("4 FILES CHANGED").
pub fn page_header_with<A>(
    ui: &mut Ui,
    eyebrow_text: Option<&str>,
    title: &str,
    subtitle: Option<&str>,
    actions: impl FnOnce(&mut Ui) -> A,
) -> A {
    let ((), pressed) = split_row_or_stack(
        ui,
        title,
        |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some(e) = eyebrow_text {
                eyebrow(ui, e);
            }
            heading(ui, title);
            if let Some(subtitle) = subtitle {
                ui.add_space(2.0);
                ui.label(RichText::new(subtitle).font(text(15.0)).color(crate::pal::text_body()));
            }
        },
        actions,
    );
    ui.add_space(space::M);
    pressed
}

/// A small label above a group of things ("RECENT ACTIVITY"): mono
/// capitals in cyan.
pub fn section_label(ui: &mut Ui, label: &str) {
    section_label_scaled(ui, label, 1.0);
}

/// `section_label` on a flowing page drawn `by` times its usual size.
pub fn section_label_scaled(ui: &mut Ui, label: &str, by: f32) {
    mono_label(ui, label, 12.0 * by, accent(), 0.2);
}

/// A row with words on the left and actions (buttons, links) on the right.
/// The actions are laid out first, from the right, and the words get only
/// the width that is left, wrapping onto more lines rather than running
/// under the buttons. Returns what each side returned.
pub fn split_row<B, A>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> B, actions: impl FnOnce(&mut Ui) -> A) -> (B, A) {
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        let pressed = actions(ui);
        ui.add_space(space::M);
        let words = ui
            .with_layout(Layout::top_down(Align::Min), |ui| {
                // Never squeezed to nothing; on a very narrow window the
                // words would rather go under the buttons' row.
                ui.set_min_width(ui.available_width().max(120.0));
                body(ui)
            })
            .inner;
        (words, pressed)
    })
    .inner
}

/// Less than this for the words and the buttons go under them.
const WORDS_MIN: f32 = 300.0;

/// Would buttons this wide squeeze the words? Not before they are measured.
fn stacks(available: f32, buttons: f32) -> bool {
    buttons > 0.0 && available - buttons - space::M < WORDS_MIN
}

/// `split_row` for a card with much to say: where the buttons would squeeze
/// the words into a thin column, they get their own row under the words.
/// `actions` adds them from the most to the least important one.
pub fn split_row_or_stack<B, A>(ui: &mut Ui, salt: &str, body: impl FnOnce(&mut Ui) -> B, actions: impl FnOnce(&mut Ui) -> A) -> (B, A) {
    // How wide the buttons are is only known once they are laid out, so a
    // change is drawn over before it is shown.
    let id = ui.scope_id().with(("split", salt));
    let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let mut width = 0.0;
    let mut wrapped = false;
    let out = if stacks(ui.available_width(), last) {
        let words = body(ui);
        ui.add_space(space::S);
        let row = ui.horizontal_wrapped(|ui| {
            let out = actions(ui);
            (width, wrapped) = (ui.min_rect().width(), ui.min_rect().height() > PRIMARY_HEIGHT + 2.0);
            out
        });
        (words, row.inner)
    } else {
        split_row(ui, body, |ui| {
            let out = actions(ui);
            width = ui.min_rect().width();
            out
        })
    };
    // Wrapped, they are narrower than they would be in one row.
    if (width - last).abs() > 0.5 && !(wrapped && width < last) {
        ui.data_mut(|d| d.insert_temp(id, width));
        ui.ctx().request_discard("a row's buttons changed width");
        ui.ctx().request_repaint();
    }
    out
}

/// Which column of a `board` a card goes in when there are two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// With less room than this a `board` is one column.
pub const BOARD_TWO: f32 = 820.0;
/// Between a board's cards and its columns.
pub const BOARD_GAP: f32 = 12.0;

/// Cards in two columns where there is room, each column stacking its own,
/// else in one column in the list's order. `share` is the left column's part
/// of the width. A card that draws nothing leaves no gap.
pub fn board<T: Copy>(ui: &mut Ui, share: f32, cards: &[(T, Side)], mut draw: impl FnMut(&mut Ui, T)) {
    let spacing = ui.spacing().item_spacing;
    let mut one = |ui: &mut Ui, card: T| {
        let top = ui.cursor().top();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = spacing;
            draw(ui, card);
        });
        if ui.min_rect().bottom() > top + 1.0 {
            ui.add_space(BOARD_GAP);
        }
    };
    let room = ui.available_width();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if room < BOARD_TWO {
            for &(card, _) in cards {
                one(ui, card);
            }
            return;
        }
        let left = ((room - BOARD_GAP) * share).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = BOARD_GAP;
            for (side, width) in [(Side::Left, left), (Side::Right, room - BOARD_GAP - left)] {
                ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(spacing.x, 0.0);
                    for &(card, _) in cards.iter().filter(|c| c.1 == side) {
                        one(ui, card);
                    }
                });
            }
        });
    });
}

/// The cards of a list dealt left, right, left...
pub fn alternating<T: Copy>(cards: impl IntoIterator<Item = T>) -> Vec<(T, Side)> {
    cards.into_iter().enumerate().map(|(i, c)| (c, if i % 2 == 0 { Side::Left } else { Side::Right })).collect()
}

/// A page's scrolling area. The page margins are inside it, so its scroll
/// bar sits at the far right of the window, clear of the content.
pub fn page_scroll<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin {
                    left: PAGE_MARGIN_X as i8,
                    right: PAGE_MARGIN_X as i8,
                    top: PAGE_MARGIN_TOP as i8,
                    bottom: space::XL as i8,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    add_contents(ui)
                })
                .inner
        })
        .inner
}

/// A 1 px divider across the available width, in the soft line colour
/// (between list rows).
pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, look().line_soft));
}

/// A dashed box with a coral mono label over a line of body text (the
/// "NEVER TOUCHED" reassurance under the settings choice).
pub fn dashed_note(ui: &mut Ui, label: &str, body: &str) -> Response {
    dashed_note_scaled(ui, label, body, 1.0)
}

/// `dashed_note`, `by` times its usual size.
pub fn dashed_note_scaled(ui: &mut Ui, label: &str, body: &str, by: f32) -> Response {
    let response = Frame::new()
        .inner_margin(Margin::symmetric(18, 14) * by)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0 * by;
            mono_label(ui, label, 12.0 * by, crate::pal::coral(), 0.15);
            ui.label(RichText::new(body).font(text(14.0 * by)).color(crate::pal::muted()));
        })
        .response;
    let r = response.rect;
    let points = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    ui.painter()
        .extend(egui::Shape::dashed_line(&points, Stroke::new(1.0, crate::pal::muted().gamma_multiply(0.5)), 4.0, 4.0));
    response
}

/// The admin's "ON AIR" neon sign: coral and glowing while `on`, a dim
/// outline reading "OFF AIR" otherwise.
pub fn on_air_sign(ui: &mut Ui, on: bool) -> Response {
    let (label, color) = if on { ("ON AIR", crate::pal::coral()) } else { ("OFF AIR", crate::pal::muted()) };
    let galley = ui.painter().layout_job(spaced_job(label, mono_bold(15.0), color, 0.3));
    let shift = galley.job.sections[0].format.extra_letter_spacing;
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x - shift + 36.0, 44.0), Sense::hover());
    let painter = ui.painter();
    paint::neon_rect(painter, rect, if on { 2.0 } else { 1.0 }, if on { color } else { look().line }, if on { 1.0 } else { 0.0 });
    let pos = rect.center() - galley.size() / 2.0 + vec2(shift / 2.0, 0.0);
    if on {
        paint::glow_galley(painter, pos, &galley, crate::pal::coral_glow());
    }
    painter.galley(pos, galley, color);
    response
}

// ------------------------------------------------------------- Navigation ---

/// One entry in a left navigation: mono, with a divider under it; the
/// selected one turns cyan with a glowing underline. `dot` shows a small
/// cyan dot (e.g. unread notifications).
pub fn nav_item(ui: &mut Ui, label: &str, selected: bool, dot: bool) -> Response {
    nav_entry(ui, None, label, selected, dot)
}

/// A navigation entry. The icon is no longer drawn (Line Igloo numbers its
/// navigation instead, see `nav_entry`); kept so older callers still build.
pub fn nav_item_with_icon(ui: &mut Ui, _icon: Option<Icon>, label: &str, selected: bool, dot: bool) -> Response {
    nav_entry(ui, None, label, selected, dot)
}

/// A navigation entry, numbered when `number` is given ("02  Mods").
pub fn nav_entry(ui: &mut Ui, number: Option<usize>, label: &str, selected: bool, dot: bool) -> Response {
    nav_entry_sized(ui, number, label, selected, dot, NAV_ENTRY_HEIGHT)
}

pub const NAV_ENTRY_HEIGHT: f32 = 42.0;

/// A bare icon to press, with what it does as its tip.
pub fn icon_button(ui: &mut Ui, icon: Icon, size: Vec2, hint: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), FADE);
    let at = Rect::from_center_size(rect.center(), Vec2::splat(20.0));
    paint::icon(ui.painter(), at, icon, crate::pal::muted().lerp_to_gamma(accent(), hover));
    beside(response, hint)
}

/// What something on the signpost has in common: a hand, a focus ring, its name
/// for screen readers, and a tip to its right (under it, it would cover the
/// next one).
pub fn beside(response: Response, label: &str) -> Response {
    if response.has_focus() {
        let ring = egui::Shape::rect_stroke(response.rect, radius::BUTTON, Stroke::new(1.0, accent()), StrokeKind::Outside);
        response.ctx.layer_painter(response.layer_id).add(ring);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response.clone().tip_beside(label);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// `nav_entry`, lower when the window is too small for all of them.
pub fn nav_entry_sized(ui: &mut Ui, number: Option<usize>, label: &str, selected: bool, dot: bool, height: f32) -> Response {
    let text = match number {
        Some(n) => format!("{n:02}  {label}"),
        None => label.to_owned(),
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), FADE);
    let chosen = ui.ctx().animate_bool_with_time(response.id.with("selected"), selected, FADE * 1.5);
    let painter = ui.painter();
    let color = crate::pal::muted().lerp_to_gamma(crate::pal::text(), hover * (1.0 - chosen)).lerp_to_gamma(accent(), chosen);
    // The divider under every entry; the chosen one's is cyan and glows.
    let y = rect.bottom() - 0.5;
    let line = vec![egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)];
    painter.hline(rect.left()..=rect.right(), y, Stroke::new(1.0, look().line));
    if chosen > 0.0 {
        paint::neon_line(painter, line, 1.0, accent().gamma_multiply(chosen));
    }
    let galley = painter.layout_no_wrap(text, mono(14.0), color);
    let text_pos = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    let text_right = text_pos.x + galley.size().x;
    if chosen > 0.0 {
        paint::glow_galley(painter, text_pos, &galley, accent().gamma_multiply(0.6 * chosen));
    }
    painter.galley(text_pos, galley, color);
    if dot {
        let c = egui::pos2(text_right + 10.0, rect.center().y);
        painter.circle_filled(c, 6.0, accent().gamma_multiply(0.15));
        painter.circle_filled(c, 3.0, accent());
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if response.has_focus() {
        painter.rect_stroke(rect.expand(2.0), radius::BUTTON, Stroke::new(1.0, accent()), StrokeKind::Outside);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response
}

/// Text placed at a point without taking layout space (for painted tables).
pub fn paint_text(
    ui: &Ui,
    pos: egui::Pos2,
    anchor: Align2,
    label: impl ToString,
    font: egui::FontId,
    color: Color32,
) -> Rect {
    ui.painter().text(pos, anchor, label.to_string(), font, color)
}

#[cfg(test)]
mod split_tests {
    use super::*;

    #[test]
    fn buttons_go_under_words_they_would_squeeze() {
        // The Mods card in the smallest window, and in a usual one.
        assert!(stacks(320.0, 233.0) && stacks(320.0, 125.0));
        assert!(!stacks(640.0, 233.0));
        // No buttons, or not measured yet: side by side.
        assert!(!stacks(200.0, 0.0));
    }
}

#[cfg(test)]
mod hotkey_tests {
    /// No button's words carry its hotkey ("Remove (X)", "Esc · Close"): the
    /// key goes on the corner (`small_button_keyed`, the card tables' `badge`).
    #[test]
    fn no_label_has_its_hotkey_written_in_it() {
        fn carries(line: &str) -> bool {
            let keys = ["Esc", "ESC", "Enter", "ENTER", "Space", "SPACE"];
            let bracketed = ('A'..='Z').map(|c| c.to_string()).chain(keys.map(String::from)).any(|k| line.contains(&format!("({k})\"")));
            let led = keys.iter().any(|k| ["\\u{b7}", "\\u{2192}", "·", "→"].iter().any(|mark| line.contains(&format!("\"{k} {mark}"))));
            bracketed || led
        }
        fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("widgets.rs") {
                    let code = std::fs::read_to_string(&path).unwrap();
                    found.extend(code.lines().enumerate().filter(|(_, l)| carries(l)).map(|(n, l)| format!("{}:{}: {}", path.display(), n + 1, l.trim())));
                }
            }
        }
        assert!(carries("small_button(\"Remove (X)\")") && carries("\"Esc \\u{b7} Close\""));
        let mut found = Vec::new();
        for dir in ["src", "../client/src", "../admin/src"] {
            walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(dir), &mut found);
        }
        assert!(found.is_empty(), "a hotkey in a label:\n{}", found.join("\n"));
    }
}
