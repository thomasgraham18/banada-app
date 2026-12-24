//! "Click here": a neon green glow round the thing to press, and a big green
//! arrow at it. Whoever runs a tutorial says which keys are wanted this frame
//! ([`want`]); a widget that can be one of them says where it is ([`mark`]),
//! so the two never drift apart, at any window size or scroll.

use eframe::egui::{self, pos2, vec2, Align, Color32, Context, Id, LayerId, Order, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2};

/// How long the arrow is, and how wide its head, in a full-sized window.
const LONG: f32 = 66.0;
const WIDE: f32 = 58.0;
/// Between the arrow's tip and the thing.
const GAP: f32 = 12.0;
/// How far the arrow dips toward the thing, and how long one dip takes.
const BOB: f32 = 10.0;
const BEAT: f64 = 0.9;

/// Which side of the thing the arrow stands on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}

impl Side {
    /// From the thing out to the arrow.
    fn out(self) -> Vec2 {
        match self {
            Side::Above => vec2(0.0, -1.0),
            Side::Below => vec2(0.0, 1.0),
            Side::Left => vec2(-1.0, 0.0),
            Side::Right => vec2(1.0, 0.0),
        }
    }
}

/// The green: bright on the dark themes, deep enough to read on snow.
pub fn green() -> Color32 {
    if crate::look().glow > 0.0 {
        Color32::from_rgb(0x39, 0xff, 0x14)
    } else {
        Color32::from_rgb(0x0b, 0x8a, 0x1f)
    }
}

#[derive(Clone, Default)]
struct Wanted {
    pass: u64,
    keys: Vec<&'static str>,
    moves: bool,
    /// Already pointed at this frame: one arrow to a key.
    shown: Vec<&'static str>,
    /// Already brought into view once.
    scrolled: Vec<&'static str>,
}

fn store() -> Id {
    Id::unique("banada-guide")
}

/// What to point at this frame. Say it before the pages are drawn.
pub fn want(ctx: &Context, keys: &[&'static str], moves: bool) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let wanted: &mut Wanted = d.get_temp_mut_or_default(store());
        (wanted.pass, wanted.moves) = (pass, moves);
        wanted.keys = keys.to_vec();
        wanted.shown.clear();
        wanted.scrolled.retain(|k| keys.contains(k));
    });
}

/// Is `key` being pointed at? For a page that would otherwise scroll away from
/// it by itself.
pub fn wanted(ctx: &Context, key: &str) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let wanted: &mut Wanted = d.get_temp_mut_or_default(store());
        wanted.pass == pass && wanted.keys.contains(&key)
    })
}

/// `rect` is where `key` is. Glows and gets the arrow if it is wanted now;
/// `side` is where the arrow would rather stand.
pub fn mark(ui: &Ui, key: &'static str, rect: Rect, side: Side) {
    let ctx = ui.ctx();
    let pass = ctx.cumulative_pass_nr();
    let Some((moves, scroll)) = ctx.data_mut(|d| {
        let wanted: &mut Wanted = d.get_temp_mut_or_default(store());
        if wanted.pass != pass || !wanted.keys.contains(&key) || wanted.shown.contains(&key) {
            return None;
        }
        wanted.shown.push(key);
        let hidden = !ui.clip_rect().expand(1.0).contains_rect(rect);
        let scroll = hidden && !wanted.scrolled.contains(&key);
        if scroll {
            wanted.scrolled.push(key);
        }
        Some((wanted.moves, scroll))
    }) else {
        return;
    };
    // A dialog over the page has the player's attention.
    if ctx.memory(|m| m.top_modal_layer()).is_some_and(|top| top != ui.layer_id()) {
        return;
    }
    if scroll {
        ui.scroll_to_rect(rect, Some(Align::Center));
    }
    let moves = moves && crate::smooth::watched(ctx);
    if moves {
        crate::smooth::next(ctx);
    }
    let time = ui.input(|i| i.time);
    let beat = if moves { (0.5 - 0.5 * (time / BEAT * std::f64::consts::TAU).cos()) as f32 } else { 1.0 };
    let screen = ctx.content_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, store()));
    let k = (screen.height() / 900.0).clamp(0.75, 1.0);
    let seen = ui.clip_rect().intersect(screen);

    if seen.intersects(rect) {
        glow(&painter, rect.intersect(seen).expand(4.0), beat);
        let side = place(rect, screen, side, (LONG + BOB + GAP) * k);
        let tip = edge(rect.expand(4.0), side) + side.out() * (GAP * k + BOB * k * (1.0 - beat));
        arrow(&painter, tip, side, k);
    } else {
        // Scrolled out of sight: at the edge of what shows, pointing after it.
        let side = if rect.center().y > seen.center().y { Side::Above } else { Side::Below };
        let x = rect.center().x.clamp(seen.left() + WIDE, (seen.right() - WIDE).max(seen.left() + WIDE));
        let y = if side == Side::Above { seen.bottom() - GAP } else { seen.top() + GAP };
        arrow(&painter, pos2(x, y) + side.out() * BOB * k * (1.0 - beat), side, k);
    }
}

/// A button made by `add`, marked as `key`: for the ones that only say
/// whether they were pressed.
pub fn button(ui: &mut Ui, key: &'static str, side: Side, add: impl FnOnce(&mut Ui) -> bool) -> bool {
    let made = ui.scope(add);
    // In a centred row the scope is as tall as the row; the button isn't.
    let area = made.response.rect;
    mark(ui, key, Rect::from_center_size(area.center(), vec2(area.width(), area.height().min(40.0))), side);
    made.inner
}

/// The asked side if the arrow fits there, else the first that does.
fn place(target: Rect, screen: Rect, asked: Side, need: f32) -> Side {
    let room = |side: Side| match side {
        Side::Above => target.top() - screen.top(),
        Side::Below => screen.bottom() - target.bottom(),
        Side::Left => target.left() - screen.left(),
        Side::Right => screen.right() - target.right(),
    };
    let others = [Side::Above, Side::Below, Side::Right, Side::Left];
    std::iter::once(asked).chain(others).find(|&s| room(s) >= need).unwrap_or(asked)
}

fn edge(rect: Rect, side: Side) -> Pos2 {
    let c = rect.center();
    match side {
        Side::Above => pos2(c.x, rect.top()),
        Side::Below => pos2(c.x, rect.bottom()),
        Side::Left => pos2(rect.left(), c.y),
        Side::Right => pos2(rect.right(), c.y),
    }
}

fn glow(painter: &egui::Painter, rect: Rect, beat: f32) {
    let color = green();
    let corner = 10.0_f32.min(rect.height() / 2.0);
    for i in 1..=8 {
        let d = i as f32 * 2.0;
        let alpha = (0.34 * (1.0 - i as f32 / 9.0)) * (0.45 + 0.55 * beat);
        painter.rect_stroke(rect.expand(d), corner + d, Stroke::new(2.0, color.gamma_multiply(alpha)), StrokeKind::Middle);
    }
    painter.rect_filled(rect, corner, color.gamma_multiply(0.06 + 0.08 * beat));
    painter.rect_stroke(rect, corner, Stroke::new(3.0, color), StrokeKind::Outside);
}

/// A fat arrow with its point at `tip`, coming from `side`.
fn arrow(painter: &egui::Painter, tip: Pos2, side: Side, k: f32) {
    let out = side.out();
    let across = vec2(-out.y, out.x);
    let at = |along: f32, off: f32| tip + out * (along * k) + across * (off * k);
    let (neck, half, stem) = (LONG * 0.5, WIDE / 2.0, WIDE * 0.22);
    let head = vec![tip, at(neck, half), at(neck, -half)];
    let shaft = vec![at(neck - 1.0, stem), at(LONG, stem), at(LONG, -stem), at(neck - 1.0, -stem)];
    let outline = vec![tip, at(neck, half), at(neck, stem), at(LONG, stem), at(LONG, -stem), at(neck, -stem), at(neck, -half)];
    // A dark rim keeps it readable over anything.
    painter.add(Shape::closed_line(outline.clone(), Stroke::new(8.0 * k, crate::look().ground)));
    for i in [3.0, 2.0, 1.0] {
        painter.add(Shape::closed_line(outline.clone(), Stroke::new((8.0 + i * 5.0) * k, green().gamma_multiply(0.07))));
    }
    painter.add(Shape::convex_polygon(head, green(), Stroke::NONE));
    painter.add(Shape::convex_polygon(shaft, green(), Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_takes_the_asked_side_and_moves_only_for_want_of_room() {
        let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(960.0, 660.0));
        let mid = Rect::from_center_size(screen.center(), vec2(120.0, 40.0));
        assert_eq!(place(mid, screen, Side::Above, 90.0), Side::Above);
        let top = Rect::from_min_size(pos2(400.0, 10.0), vec2(120.0, 40.0));
        assert_eq!(place(top, screen, Side::Above, 90.0), Side::Below);
        let sign = Rect::from_min_size(pos2(10.0, 200.0), vec2(160.0, 40.0));
        assert_eq!(place(sign, screen, Side::Right, 90.0), Side::Right);
    }
}
