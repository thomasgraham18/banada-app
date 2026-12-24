//! What is pressed: the three chips with the picked one ringed, Undo, Clear,
//! ×2 and Max, the coral button and the moves.

use eframe::egui::{
    self, epaint::Shadow, pos2, vec2, Align2, Color32, CursorIcon, Id, Pos2, Rect, Response, Sense,
    Shape, Stroke, StrokeKind, Vec2,
};

use super::{
    chips,
    draw::{self, ink, rgb, rgba, Xf},
    labels::{mono, sans},
    motion,
    places::{Move, Places},
    Scene,
};
use crate::shell::games::tabletop as top;

/// The rack's lift: quick, and a little past where it stops.
const LIFT: [f32; 4] = [0.3, 1.6, 0.5, 1.0];
/// The ring round what has the keyboard.
pub(super) const FOCUS: Color32 = Color32::from_rgb(0xc4, 0xf8, 0xff);

/// Something to press at `rect` (points), with its accessible name.
pub(super) fn press(ui: &egui::Ui, id: Id, rect: Rect, name: &str, enabled: bool) -> Response {
    let enabled = enabled && ui.is_enabled();
    let response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

fn id(of: impl std::hash::Hash + std::fmt::Debug) -> Id {
    motion::key("press", of)
}

/// A chip of the rack as it is written and named.
#[derive(Clone, Copy)]
pub(in crate::shell::games) struct RackChip<'a> {
    pub label: &'a str,
    /// "60M chip"; ", picked" is added to the picked one's.
    pub name: &'a str,
}

/// The three chips. Returns the one clicked, 0 to 2.
pub(in crate::shell::games) fn rack(
    ui: &mut egui::Ui,
    places: &Places,
    scene: &mut Scene,
    chips_shown: &[RackChip; 3],
    picked: usize,
    enabled: bool,
) -> Option<usize> {
    let mut clicked = None;
    for (i, chip) in chips_shown.iter().enumerate() {
        let d = places.len(places.rack_d);
        let centre = places.at(places.rack_chip(i));
        let on = i == picked;
        let name = if on {
            format!("{}, picked", chip.name)
        } else {
            chip.name.to_owned()
        };
        let round = Rect::from_center_size(centre, Vec2::splat(d));
        let response = press(ui, id(("chip", i)), round, &name, enabled);
        // Only the chip itself is it, not its square's corners.
        let near = |p: Option<Pos2>| p.is_none_or(|p| p.distance(centre) <= d / 2.0 + 1.0);
        let over = enabled && response.hovered() && near(response.hover_pos());
        let down = over && response.is_pointer_button_down_on();
        // The small table's picked chip stays put.
        let (lift, scale) = if on && places.small {
            (0.0, 1.0)
        } else if down {
            (2.0, 0.95)
        } else if over {
            (-8.0, 1.0)
        } else if on {
            (-6.0, 1.0)
        } else {
            (0.0, 1.0)
        };
        let at = scene
            .motion
            .glide(motion::key("rack", i), pos2(lift, scale), 0.16, LIFT);
        let mut shapes = chips::face(ui.painter(), centre, d, i, chip.label);
        if on {
            let (out, wide) = places.pick((5.5, 3.0), (2.75, 2.5));
            shapes.push(draw::closed(
                draw::ellipse(centre, d / 2.0 + places.len(out), d / 2.0 + places.len(out)),
                places.len(wide),
                ink::WARM,
            ));
        }
        if response.has_focus() {
            shapes.push(draw::closed(
                draw::ellipse(centre, d / 2.0 + places.len(4.0), d / 2.0 + places.len(4.0)),
                places.len(2.0),
                FOCUS,
            ));
        }
        let alpha = if enabled { 1.0 } else { 0.3 };
        draw::paint(
            ui.painter(),
            shapes,
            Xf {
                scale: Vec2::splat(at.y),
                shift: vec2(0.0, places.len(at.x)),
                alpha,
                ..Xf::about(centre)
            },
        );
        if response.clicked() && enabled && near(response.interact_pointer_pos()) {
            clicked = Some(i);
        }
    }
    clicked
}

/// A plain outlined button (`.out`) in `rect` (units): Undo, Rules, ...
pub(in crate::shell::games) fn out_button(
    ui: &mut egui::Ui,
    places: &Places,
    rect: Rect,
    face: &str,
    name: &str,
    enabled: bool,
) -> bool {
    let area = places.area(rect);
    let response = press(ui, id(("out", name)), area, name, enabled);
    let hot = enabled && response.hovered();
    let alpha = if enabled { 1.0 } else { 0.38 };
    let painter = ui.painter();
    let round = places.len(12.0);
    painter.rect_filled(area, round, rgba(0x070b_1fcc).gamma_multiply(alpha));
    let edge = if hot { ink::CYAN } else { ink::LINE };
    painter.rect_stroke(
        area,
        round,
        Stroke::new(places.len(1.0), edge.gamma_multiply(alpha)),
        StrokeKind::Inside,
    );
    let color = if hot { ink::CYAN } else { ink::TEXT };
    let style = mono(places, places.pick(13.0, 11.5), 0.08, true);
    top::words(
        painter,
        area.center(),
        Align2::CENTER_CENTER,
        area.width() - 4.0,
        face,
        &style,
        color.gamma_multiply(alpha),
    );
    if response.has_focus() {
        painter.rect_stroke(
            area.expand(places.len(3.0)),
            round,
            Stroke::new(places.len(2.0), FOCUS),
            StrokeKind::Outside,
        );
    }
    response.clicked() && enabled
}

/// What the Undo, Clear, ×2 and Max buttons may do, and how ×2 and Max are
/// named ("Double your bet", "The most: 2.4B").
pub(in crate::shell::games) struct RackButtons<'a> {
    pub enabled: [bool; 4],
    pub double_name: &'a str,
    pub max_name: &'a str,
}

/// Returns the one clicked: 0 Undo, 1 Clear, 2 ×2, 3 Max.
pub(in crate::shell::games) fn rack_buttons(
    ui: &mut egui::Ui,
    places: &Places,
    look: &RackButtons,
) -> Option<usize> {
    let faces = [
        ("Undo", "Undo"),
        ("Clear", "Clear"),
        ("×2", look.double_name),
        ("Max", look.max_name),
    ];
    let mut clicked = None;
    for (i, (rect, (face, name))) in places.rack_buttons().into_iter().zip(faces).enumerate() {
        if out_button(ui, places, rect, face, name, look.enabled[i]) {
            clicked = Some(i);
        }
    }
    clicked
}

/// A soft light round a box, as `box-shadow: 0 0 blur color`.
fn light(places: &Places, area: Rect, round: f32, blur: f32, color: Color32) -> Shape {
    Shadow {
        offset: [0, 0],
        blur: places.len(blur).min(255.0) as u8,
        spread: 0,
        color,
    }
    .as_shape(area, round)
    .into()
}

/// A button's two lines, one over the other in its middle. `air`: units the
/// name keeps free on each side.
#[allow(clippy::too_many_arguments)]
fn two_lines(
    painter: &egui::Painter,
    places: &Places,
    area: Rect,
    air: f32,
    (name, size, spacing): (&str, f32, f32),
    (under, under_size): (&str, f32),
    gap: f32,
    color: Color32,
    under_color: Color32,
) {
    let tall = size + gap + under_size;
    let top_y = area.center().y - places.len(tall) / 2.0;
    let style = mono(places, size, spacing, true);
    let room = area.width() - places.len(2.0 * air);
    top::words(
        painter,
        pos2(area.center().x, top_y + places.len(size) / 2.0),
        Align2::CENTER_CENTER,
        room,
        name,
        &style,
        color,
    );
    let under_at = pos2(
        area.center().x,
        top_y + places.len(size + gap + under_size / 2.0),
    );
    top::words(
        painter,
        under_at,
        Align2::CENTER_CENTER,
        area.width() - places.len(12.0),
        under,
        &sans(places, under_size),
        under_color,
    );
}

/// What the coral button's large words keep free on each side, in units.
const CORAL_AIR: f32 = 18.0;

/// The one call to action, filled coral ("Deal 360M + 480M" over a line).
/// Its accessible name is `words`.
pub(in crate::shell::games) fn coral(
    ui: &mut egui::Ui,
    places: &Places,
    words: &str,
    under: &str,
    enabled: bool,
) -> bool {
    let area = places.area(places.coral());
    let response = press(ui, id("coral"), area, words, enabled);
    let down = enabled && response.is_pointer_button_down_on();
    let k = if down { 0.98 } else { 1.0 };
    let shown = Rect::from_center_size(area.center(), area.size() * k);
    let painter = ui.painter();
    let round = places.len(16.0);
    let (size, under_size) = places.pick((27.0, 14.5), (20.0, 12.5));
    if enabled {
        painter.add(light(places, shown, round, 26.0, rgba(0xff6a_5c80)));
        // Under the pointer: a little brighter.
        let fill = if response.hovered() {
            Color32::from_rgb(0xff, 0x94, 0x83)
        } else {
            ink::CORAL
        };
        painter.rect_filled(shown, round, fill);
        two_lines(
            painter,
            places,
            shown,
            CORAL_AIR,
            (words, size * k, 0.08),
            (under, under_size * k),
            5.0,
            ink::GROUND,
            ink::GROUND,
        );
    } else {
        painter.rect_stroke(
            shown,
            round,
            Stroke::new(places.len(1.0), ink::LINE),
            StrokeKind::Inside,
        );
        two_lines(
            painter,
            places,
            shown,
            CORAL_AIR,
            (words, size, 0.08),
            (under, under_size),
            5.0,
            ink::MUTED,
            ink::MUTED,
        );
    }
    if response.has_focus() {
        painter.rect_stroke(
            shown.expand(places.len(3.0)),
            round,
            Stroke::new(places.len(2.0), FOCUS),
            StrokeKind::Outside,
        );
    }
    response.clicked() && enabled
}

/// A move of the hand in `rect` (units, from `Places::moves`): its name, which
/// is its accessible name too, and a line.
pub(in crate::shell::games) fn move_button(
    ui: &mut egui::Ui,
    places: &Places,
    rect: Rect,
    which: Move,
    name: &str,
    under: &str,
    enabled: bool,
) -> bool {
    framed(ui, places, rect, which, which.big(), name, under, enabled)
}

/// An answer to a question where Hit and Stand are: as large as they are, in
/// the colour of `like`.
pub(in crate::shell::games) fn answer_button(
    ui: &mut egui::Ui,
    places: &Places,
    rect: Rect,
    like: Move,
    name: &str,
    under: &str,
    enabled: bool,
) -> bool {
    framed(ui, places, rect, like, true, name, under, enabled)
}

/// A move's colour: its button's, and its name's on the "By the book" line.
pub(super) fn move_color(which: Move) -> Color32 {
    match which {
        Move::Double => ink::AMBER,
        Move::Hit => ink::MINT,
        Move::Stand => ink::CORAL,
        Move::Split => ink::VIOLET,
        Move::Surrender => ink::CYAN,
    }
}

#[allow(clippy::too_many_arguments)]
fn framed(
    ui: &mut egui::Ui,
    places: &Places,
    rect: Rect,
    which: Move,
    big: bool,
    name: &str,
    under: &str,
    enabled: bool,
) -> bool {
    let area = places.area(rect);
    let response = press(ui, id(("move", name)), area, name, enabled);
    let color = move_color(which);
    let down = enabled && response.is_pointer_button_down_on();
    let k = if down { 0.98 } else { 1.0 };
    let shown = Rect::from_center_size(area.center(), area.size() * k);
    let painter = ui.painter();
    let round = places.len(15.0);
    let alpha = if enabled { 1.0 } else { 0.38 };
    if big && enabled {
        painter.add(light(
            places,
            shown,
            round,
            16.0,
            color.gamma_multiply(0.25),
        ));
    }
    let fill = if enabled && response.hovered() {
        rgb(0x101c40)
    } else {
        rgba(0x070b_1fe6)
    };
    painter.rect_filled(shown, round, fill);
    let edge = places.len(if big { 2.0 } else { 1.5 });
    painter.rect_stroke(
        shown,
        round,
        Stroke::new(edge, color.gamma_multiply(alpha)),
        StrokeKind::Inside,
    );
    let size = if big {
        places.pick(28.0, 21.0)
    } else {
        places.pick(16.0, 13.0)
    };
    let under_size = if places.small {
        12.5
    } else if big {
        15.0
    } else {
        14.0
    };
    two_lines(
        painter,
        places,
        shown,
        6.0,
        (name, size * k, 0.08),
        (under, under_size * k),
        places.pick(7.0, 5.0),
        color.gamma_multiply(alpha),
        ink::TEXT.gamma_multiply(alpha),
    );
    if response.has_focus() {
        painter.rect_stroke(
            shown.expand(places.len(3.0)),
            round,
            Stroke::new(places.len(2.0), FOCUS),
            StrokeKind::Outside,
        );
    }
    response.clicked() && enabled
}
