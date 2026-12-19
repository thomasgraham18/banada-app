//! Shared widgets. Each returns plain values (`bool` for "was clicked") so
//! screens stay simple. Hover and selection fade in over a few frames
//! (`animate_bool_with_time`), which is what makes the app feel alive.

use eframe::egui::{
    self, vec2, Align, Align2, Color32, CursorIcon, Frame, InnerResponse, Layout, Margin, Rect, Response,
    RichText, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2,
};

use crate::{fonts::*, paint, paint::Icon, tokens::*};

/// How long hover and selection fades take, in seconds.
const FADE: f32 = 0.12;

/// The colour family of a badge, dot or message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Neutral,
    Accent,
    Ok,
    Warn,
    Error,
}

impl Tone {
    pub fn color(self) -> Color32 {
        match self {
            Tone::Neutral => MUTED,
            Tone::Accent => ACCENT,
            Tone::Ok => OK,
            Tone::Warn => WARN,
            Tone::Error => ERROR,
        }
    }
}

/// The soft shadow under cards.
fn card_shadow() -> Shadow {
    Shadow {
        offset: [0, 6],
        blur: 22,
        spread: 0,
        color: Color32::from_black_alpha(90),
    }
}

/// The frame of a card: raised surface, 1 px border, rounded corners, a
/// soft shadow.
pub fn card_frame() -> Frame {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(radius::CARD)
        .shadow(card_shadow())
        .inner_margin(Margin::same(space::L as i8))
}

/// A card that fills the available width.
pub fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        add_contents(ui)
    })
}

/// A fixed-size card the whole of which can be clicked (Home's feature
/// cards). Under the mouse it lifts a little, glows and its border turns
/// accent. `add_contents` gets how hovered it is (0 to 1) to animate its
/// own parts. Widgets added inside (a button) get their own clicks: the
/// card is registered first, so they sit on top. Returns the card's click
/// response.
pub fn clickable_card(ui: &mut Ui, size: Vec2, add_contents: impl FnOnce(&mut Ui, f32)) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let t = ui.ctx().animate_bool_with_time(response.id, response.contains_pointer(), FADE * 1.5);
    let card = rect.translate(vec2(0.0, -3.0 * t));
    let painter = ui.painter();
    let shadow = Shadow {
        offset: [0, (6.0 + 6.0 * t) as i8],
        blur: (22.0 + 14.0 * t) as u8,
        spread: 0,
        color: Color32::from_black_alpha(90).lerp_to_gamma(ACCENT.gamma_multiply(0.30), t),
    };
    painter.add(shadow.as_shape(card, radius::CARD));
    let top = SURFACE.lerp_to_gamma(SELECTED_BG, 0.25 + 0.55 * t);
    paint::gradient_rect(painter, card, radius::CARD as f32, true, |y| top.lerp_to_gamma(SURFACE, y));
    painter.rect_stroke(
        card,
        radius::CARD,
        Stroke::new(1.0, LINE.lerp_to_gamma(ACCENT.gamma_multiply(0.8), t)),
        StrokeKind::Inside,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let inner = card.shrink(space::L);
    // A child Ui that takes no space of its own: the card already
    // allocated its rect, so the next card starts right after it.
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
    child.set_clip_rect(inner.expand(space::L).intersect(ui.clip_rect()));
    add_contents(&mut child, t);
    response
}

/// A rounded square with a feature's icon, at the top of its Home card.
/// `lit` (0 to 1) fills it with the brand gradient.
pub fn icon_tile(ui: &mut Ui, icon: Icon, lit: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
    let painter = ui.painter();
    paint::gradient_rect(painter, rect, radius::CARD as f32, false, |t| {
        paint::brand(t, 0.20 + 0.80 * lit)
    });
    if lit < 1.0 {
        painter.rect_stroke(rect, radius::CARD, Stroke::new(1.0, ACCENT.gamma_multiply(0.35 * (1.0 - lit))), StrokeKind::Inside);
    }
    let color = ACCENT_HOVER.lerp_to_gamma(ON_ACCENT, lit);
    paint::icon(painter, Rect::from_center_size(rect.center(), Vec2::splat(22.0)), icon, color);
    response
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Secondary,
    Small,
}

/// The three buttons share one drawing: sized to their label, with a fade
/// on hover, darker while pressed, and a focus ring for the keyboard.
fn button(ui: &mut Ui, label: &str, enabled: bool, kind: ButtonKind) -> bool {
    let enabled = enabled && ui.is_enabled();
    let (font, height, pad, min_width) = match kind {
        ButtonKind::Primary => (text_strong(14.0), 36.0, 18.0, 104.0),
        ButtonKind::Secondary => (text(14.0), 36.0, 16.0, 0.0),
        ButtonKind::Small => (text_strong(13.0), 28.0, 12.0, 0.0),
    };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let size = vec2((galley.size().x + 2.0 * pad).max(min_width), height);
    let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let hover = ui.ctx().animate_bool_with_time(response.id, enabled && response.hovered(), FADE);
    let pressed = enabled && response.is_pointer_button_down_on();
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let r = radius::BUTTON;
        let text_color = match (kind, enabled) {
            (ButtonKind::Primary, true) => {
                if hover > 0.0 {
                    let glow = Shadow {
                        offset: [0, 4],
                        blur: 18,
                        spread: 0,
                        color: ACCENT.gamma_multiply(0.45 * hover),
                    };
                    painter.add(glow.as_shape(rect, r));
                }
                paint::gradient_rect(painter, rect, r as f32, false, |t| {
                    let c = paint::brand(t, 1.0);
                    if pressed {
                        c.lerp_to_gamma(Color32::BLACK, 0.12)
                    } else {
                        c.lerp_to_gamma(Color32::WHITE, 0.14 * hover)
                    }
                });
                ON_ACCENT
            }
            (ButtonKind::Primary, false) => {
                painter.rect_filled(rect, r, TRACK);
                MUTED
            }
            (ButtonKind::Secondary, _) => {
                let fill = SURFACE_HOVER.lerp_to_gamma(SELECTED_BG, if pressed { 1.0 } else { hover });
                let line = LINE.lerp_to_gamma(ACCENT.gamma_multiply(0.7), hover);
                painter.rect_filled(rect, r, if enabled { fill } else { Color32::TRANSPARENT });
                painter.rect_stroke(rect, r, Stroke::new(1.0, line), StrokeKind::Inside);
                if enabled { TEXT } else { MUTED }
            }
            (ButtonKind::Small, _) => {
                let color = if enabled { ACCENT } else { MUTED };
                let fill = ACCENT.gamma_multiply(if pressed { 0.22 } else { 0.14 * hover });
                painter.rect_filled(rect, r, fill);
                let line = if enabled { ACCENT.gamma_multiply(0.45 + 0.45 * hover) } else { LINE };
                painter.rect_stroke(rect, r, Stroke::new(1.0, line), StrokeKind::Inside);
                if enabled { ACCENT.lerp_to_gamma(ACCENT_HOVER, hover) } else { color }
            }
        };
        if response.has_focus() {
            painter.rect_stroke(rect.expand(2.0), r + 2, Stroke::new(1.5, ACCENT_HOVER), StrokeKind::Outside);
        }
        painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    }
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

/// The main action of a screen or card: the brand gradient, dark text,
/// a glow under the mouse.
pub fn primary_button(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    button(ui, label, enabled, ButtonKind::Primary)
}

/// A quieter action next to a primary one: raised, outlined.
pub fn secondary_button(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    button(ui, label, enabled, ButtonKind::Secondary)
}

/// A small action inside a table row: outlined in the accent, compact.
pub fn small_button(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    button(ui, label, enabled, ButtonKind::Small)
}

/// Text that acts like a link: underlined on hover, dimmed when disabled.
pub fn link(ui: &mut Ui, label: &str, color: Color32, enabled: bool) -> bool {
    let color = if enabled { color } else { MUTED.gamma_multiply(0.5) };
    let response = ui.add(
        egui::Label::new(RichText::new(label).color(color))
            .selectable(false)
            .sense(if enabled { Sense::click() } else { Sense::hover() }),
    );
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .hline(response.rect.x_range(), response.rect.bottom(), Stroke::new(1.0, color));
    }
    enabled && response.clicked()
}

/// A small rounded label, e.g. "Installed", "1 update".
pub fn badge(ui: &mut Ui, label: &str, tone: Tone) -> Response {
    let color = tone.color();
    let galley = ui.painter().layout_no_wrap(label.to_owned(), text_strong(12.0), color);
    let size = galley.size() + vec2(16.0, 6.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, radius::PILL, color.gamma_multiply(0.16));
    ui.painter()
        .rect_stroke(rect, radius::PILL, Stroke::new(1.0, color.gamma_multiply(0.22)), StrokeKind::Inside);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

/// A small filled circle (online dot, unread dot), with a faint halo.
pub fn dot(ui: &mut Ui, color: Color32, diameter: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    ui.painter().circle_filled(rect.center(), diameter * 0.9, color.gamma_multiply(0.15));
    ui.painter().circle_filled(rect.center(), diameter / 2.0, color);
    response
}

/// A rounded progress bar `width` wide, `fraction` (0 to 1) full, in the
/// brand gradient. For work that is still running, use `progress_bar_live`.
pub fn progress_bar(ui: &mut Ui, fraction: f32, width: f32) -> Response {
    bar(ui, fraction, width, false)
}

/// A progress bar for work that is running right now: a light sweeps along
/// the filled part. It keeps the window repainting, so only while running.
pub fn progress_bar_live(ui: &mut Ui, fraction: f32, width: f32) -> Response {
    bar(ui, fraction, width, true)
}

fn bar(ui: &mut Ui, fraction: f32, width: f32, live: bool) -> Response {
    let height = 8.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, radius::PILL, TRACK);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        // Never narrower than its height, so a small fraction still looks round.
        let filled = (rect.width() * fraction).max(height);
        let fill = Rect::from_min_size(rect.min, vec2(filled, height));
        let share = filled / rect.width();
        let glow = Shadow {
            offset: [0, 0],
            blur: 12,
            spread: 0,
            color: ACCENT.gamma_multiply(0.35),
        };
        painter.add(glow.as_shape(fill, radius::PILL));
        paint::gradient_rect(painter, fill, height / 2.0, false, |t| paint::brand(t * share, 1.0));
        if live && fraction < 1.0 {
            // A highlight 60 points wide that crosses the filled part every 1.6 s.
            let time = ui.input(|i| i.time) as f32;
            let x = (time / 1.6).fract() * (filled + 120.0) - 60.0;
            paint::gradient_rect(painter, fill, height / 2.0, false, |t| {
                let d = ((t * filled - x) / 60.0).abs();
                Color32::from_white_alpha((70.0 * (1.0 - d).max(0.0)) as u8)
            });
            ui.ctx().request_repaint();
        }
    }
    response
}

/// A page title, with a short brand-gradient stroke under it.
pub fn heading(ui: &mut Ui, title: &str) {
    let response = ui.label(RichText::new(title).font(text_strong(26.0)).color(TEXT));
    let bar = Rect::from_min_size(response.rect.left_bottom() + vec2(1.0, 4.0), vec2(28.0, 3.0));
    paint::gradient_rect(ui.painter(), bar, 1.5, false, |t| paint::brand(t, 1.0));
    ui.add_space(8.0);
}

/// A page's header: title, an optional line under it, and actions on the
/// right (whatever `actions` returns, e.g. which button was pressed). A
/// long subtitle wraps before the actions instead of running under them.
pub fn page_header<A>(ui: &mut Ui, title: &str, subtitle: Option<&str>, actions: impl FnOnce(&mut Ui) -> A) -> A {
    let ((), pressed) = split_row(
        ui,
        |ui| {
            heading(ui, title);
            if let Some(subtitle) = subtitle {
                ui.label(RichText::new(subtitle).font(text(15.0)).color(TEXT_BODY));
            }
        },
        actions,
    );
    ui.add_space(space::L);
    pressed
}

/// A small muted label above a group of things ("Recent activity").
pub fn section_label(ui: &mut Ui, label: &str) {
    ui.label(RichText::new(label).font(text_strong(13.0)).color(MUTED));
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

/// A page's scrolling area. The page margins are inside it, so its scroll
/// bar sits at the far right of the window, clear of the content.
pub fn page_scroll<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin {
                    left: space::XL as i8,
                    right: space::XL as i8,
                    top: space::L as i8,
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

/// One entry in the app's left navigation. `dot` shows a small accent dot
/// (e.g. unread notifications).
pub fn nav_item(ui: &mut Ui, label: &str, selected: bool, dot: bool) -> Response {
    nav_item_with_icon(ui, None, label, selected, dot)
}

/// A navigation entry with an icon before its label. The selected one gets
/// a tinted background that fades to the right and a gradient bar on its
/// left edge; both slide in when it becomes selected.
pub fn nav_item_with_icon(ui: &mut Ui, icon: Option<Icon>, label: &str, selected: bool, dot: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), FADE);
    let chosen = ui.ctx().animate_bool_with_time(response.id.with("selected"), selected, FADE * 1.5);
    let painter = ui.painter();
    if hover > 0.0 {
        painter.rect_filled(rect, radius::BUTTON, SURFACE_HOVER.gamma_multiply(hover * (1.0 - chosen)));
    }
    if chosen > 0.0 {
        paint::gradient_rect(painter, rect, radius::BUTTON as f32, false, |t| {
            ACCENT.gamma_multiply(0.22 * chosen * (1.0 - 0.8 * t))
        });
        let bar_height = (rect.height() - 18.0) * chosen;
        let bar = Rect::from_center_size(egui::pos2(rect.left() + 1.5, rect.center().y), vec2(3.0, bar_height));
        paint::gradient_rect(painter, bar, 1.5, true, |t| paint::brand(t, 1.0));
    }
    let mut x = rect.left() + space::M;
    if let Some(icon) = icon {
        let color = TEXT_BODY.lerp_to_gamma(TEXT, hover).lerp_to_gamma(ACCENT_HOVER, chosen);
        paint::icon(painter, Rect::from_center_size(egui::pos2(x + 9.0, rect.center().y), Vec2::splat(18.0)), icon, color);
        x += 18.0 + 12.0;
    }
    let galley = painter.layout_no_wrap(
        label.to_owned(),
        if selected { text_strong(14.0) } else { text(14.0) },
        TEXT_BODY.lerp_to_gamma(TEXT, hover.max(chosen)),
    );
    let text_pos = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
    let text_right = text_pos.x + galley.size().x;
    painter.galley(text_pos, galley, TEXT);
    if dot {
        let c = egui::pos2(text_right + 9.0, rect.center().y);
        painter.circle_filled(c, 6.0, ACCENT.gamma_multiply(0.18));
        painter.circle_filled(c, 3.5, ACCENT);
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
