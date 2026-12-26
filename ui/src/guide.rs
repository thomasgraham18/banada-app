//! "Click here": a thin mint outline round the thing to press, and two
//! chevrons of loose neon cubes hopping at it. Whoever runs a tutorial says which keys are wanted this frame
//! ([`want`]); a widget that can be one of them says where it is ([`mark`]),
//! so the two never drift apart, at any window size or scroll.

use eframe::egui::{self, pos2, vec2, Color32, Context, Id, LayerId, Order, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2};

/// One cube's step, and so how long and wide the chevrons are, in a
/// full-sized window.
const CUBE: f32 = 9.5;
const LONG: f32 = 6.0 * CUBE;
const WIDE: f32 = 5.0 * CUBE;
/// Between the arrow's tip and the thing.
const GAP: f32 = 12.0;
/// How far the arrow dips toward the thing, and how long one dip takes. It
/// goes on hopping for as long as it points.
const BOB: f32 = 10.0;
const BEAT: f64 = 0.9;
/// What a page leaves free beside a thing for the arrow to stand in.
pub const ROOM: f32 = LONG + BOB + GAP;

/// `ROOM` in this window: the arrow is smaller in a low one.
pub fn room(ctx: &Context) -> f32 {
    ROOM * small(ctx)
}

fn small(ctx: &Context) -> f32 {
    (ctx.content_rect().height() / 900.0).clamp(0.75, 1.0)
}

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

/// Mint on the dark themes, deep enough to read on snow.
fn tint() -> Color32 {
    if crate::look().glow > 0.0 {
        crate::tokens::MINT
    } else {
        Color32::from_rgb(0x0a, 0x7a, 0x5e)
    }
}

#[derive(Clone, Default)]
struct Wanted {
    pass: u64,
    keys: Vec<&'static str>,
    moves: bool,
    /// Already pointed at this frame: one arrow to a key.
    shown: Vec<&'static str>,
    /// Where each was last, and what showed of its page then. The first of the
    /// two is as it was when it was last brought into view.
    placed: Vec<Placed>,
    /// When each was first pointed at.
    since: Vec<(&'static str, f64)>,
}

#[derive(Clone, Copy)]
struct Placed {
    key: &'static str,
    brought: Option<(Rect, Vec2)>,
    rect: Rect,
    clip: Rect,
}

/// Where `key` was last drawn, and what shows of the page it is on: for a
/// test that it can be seen.
pub fn last(ctx: &Context, key: &str) -> Option<(Rect, Rect)> {
    ctx.data_mut(|d| {
        let wanted: &mut Wanted = d.get_temp_mut_or_default(store());
        wanted.placed.iter().find(|p| p.key == key).map(|p| (p.rect, p.clip))
    })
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
        wanted.placed.retain(|p| keys.contains(&p.key));
        wanted.since.retain(|(k, _)| keys.contains(k));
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
    point(ui, key, rect, Some(side), true, rect);
}

/// The arrow alone, for a thing that is no box: an outline would run across
/// whatever lies round it.
pub fn arrow(ui: &Ui, key: &'static str, rect: Rect, side: Side) {
    point(ui, key, rect, Some(side), false, rect);
}

/// As `arrow`, standing out past `clear`, for a thing with words beside it
/// that the arrow must not lie on.
pub fn arrow_past(ui: &Ui, key: &'static str, rect: Rect, clear: Rect, side: Side) {
    point(ui, key, rect, Some(side), false, clear);
}

fn point(ui: &Ui, key: &'static str, rect: Rect, side: Option<Side>, framed: bool, clear: Rect) {
    let ctx = ui.ctx();
    let pass = ctx.cumulative_pass_nr();
    let now = ui.input(|i| i.time);
    let Some((moves, scroll, since)) = ctx.data_mut(|d| {
        let wanted: &mut Wanted = d.get_temp_mut_or_default(store());
        if wanted.pass != pass || !wanted.keys.contains(&key) || wanted.shown.contains(&key) {
            return None;
        }
        wanted.shown.push(key);
        // Brought into view once, and again only if it is hidden because the
        // room for the page changed (the window, or Mr. Walrus's strip under
        // it). A player who scrolls away is left alone.
        let clip = ui.clip_rect();
        let hidden = !clip.expand(1.0).contains_rect(rect);
        let brought = wanted.placed.iter().find(|p| p.key == key).and_then(|p| p.brought);
        let scroll = hidden && brought.is_none_or(|(was, size)| was != clip || size != rect.size());
        let brought = if scroll { Some((clip, rect.size())) } else { brought };
        wanted.placed.retain(|p| p.key != key);
        wanted.placed.push(Placed { key, brought, rect, clip });
        let since = match wanted.since.iter().find(|s| s.0 == key) {
            Some(&(_, at)) => at,
            None => {
                wanted.since.push((key, now));
                now
            }
        };
        Some((wanted.moves, scroll, since))
    }) else {
        return;
    };
    // A dialog over the page has the player's attention.
    if ctx.memory(|m| m.top_modal_layer()).is_some_and(|top| top != ui.layer_id()) {
        return;
    }
    if scroll {
        // Only as far as it takes, the arrow too, so that the page's top stays
        // on screen where it can.
        let arrow = side.map_or(Vec2::ZERO, |s| s.out() * room(ctx));
        ui.scroll_to_rect(rect.union(rect.translate(arrow)).expand(GAP), None);
    }
    let moves = moves && crate::smooth::watched(ctx);
    if moves {
        crate::smooth::next(ctx);
    }
    // 0 at the top of a hop, 1 at rest against the thing.
    let beat = if moves { (0.5 - 0.5 * ((now - since) / BEAT * std::f64::consts::TAU).cos()) as f32 } else { 1.0 };
    let lit = 1.0;
    let screen = ctx.content_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, store()));
    let k = small(ctx);
    let seen = ui.clip_rect().intersect(screen);

    if seen.intersects(rect) {
        if framed {
            glow(&painter, rect.intersect(seen).expand(4.0), lit);
        }
        let Some(side) = side else { return };
        let side = place(rect, screen, side, ROOM * k);
        // Out past what it must stay off, level with the thing itself.
        let out = side.out();
        let past = (edge(clear.expand(4.0), side) - edge(rect.expand(4.0), side)).dot(out).max(0.0);
        let tip = edge(rect.expand(4.0), side) + out * (past + GAP * k + BOB * k * (1.0 - beat));
        chevrons(&painter, tip, side, k, lit);
    } else {
        // Scrolled out of sight: at the edge of what shows, pointing after it.
        let side = if rect.center().y > seen.center().y { Side::Above } else { Side::Below };
        let x = rect.center().x.clamp(seen.left() + WIDE, (seen.right() - WIDE).max(seen.left() + WIDE));
        let y = if side == Side::Above { seen.bottom() - GAP } else { seen.top() + GAP };
        chevrons(&painter, pos2(x, y) + side.out() * BOB * k * (1.0 - beat), side, k, lit);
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

fn glow(painter: &egui::Painter, rect: Rect, lit: f32) {
    let color = tint().gamma_multiply(lit);
    let corner = 10.0_f32.min(rect.height() / 2.0);
    for (wide, alpha) in [(7.0, 0.10), (4.0, 0.22)] {
        painter.rect_stroke(rect.expand(1.0), corner, Stroke::new(wide, color.gamma_multiply(alpha)), StrokeKind::Middle);
    }
    painter.rect_stroke(rect.expand(1.0), corner, Stroke::new(1.5, color), StrokeKind::Middle);
}

/// Two chevrons of loose cubes, the far one dimmer, the near one's point at
/// `tip`, coming from `side`.
fn chevrons(painter: &egui::Painter, tip: Pos2, side: Side, k: f32, lit: f32) {
    let out = side.out();
    let across = vec2(-out.y, out.x);
    let size = CUBE * k;
    let ground = crate::look().ground;
    let color = tint();
    let mix = |t: f32| {
        let m = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Color32::from_rgb(m(ground.r(), color.r()), m(ground.g(), color.g()), m(ground.b(), color.b()))
    };
    let face = size * 0.78;
    // How far a cube's sides reach back, up and to the right.
    let e = vec2(size * 0.32, -size * 0.32);
    // (steps from the tip, steps across), and how brightly each is lit.
    let chevron = |from: i32, lit: f32| [(from, 0, lit), (from + 1, -1, lit), (from + 1, 1, lit), (from + 2, -2, lit), (from + 2, 2, lit)];
    let cubes: Vec<(Rect, f32)> = chevron(0, lit)
        .into_iter()
        .chain(chevron(3, lit * 0.5))
        .map(|(a, s, lit)| (Rect::from_center_size(tip + out * ((a as f32 + 0.5) * size) + across * (s as f32 * size), Vec2::splat(face)), lit))
        .collect();
    for &(r, lit) in &cubes {
        painter.rect_stroke(r.translate(e * 0.5).expand(size * 0.25), 4.0, Stroke::new(size * 0.6, color.gamma_multiply(0.05 * lit)), StrokeKind::Middle);
    }
    // The sides first: every front face stands before every side.
    for &(r, lit) in &cubes {
        let line = Stroke::new(1.3 * k, mix(0.9 * lit));
        painter.add(Shape::convex_polygon(vec![r.left_top(), r.left_top() + e, r.right_top() + e, r.right_top()], mix(0.42 * lit), line));
        painter.add(Shape::convex_polygon(vec![r.right_top(), r.right_top() + e, r.right_bottom() + e, r.right_bottom()], mix(0.12 * lit), line));
    }
    for &(r, lit) in &cubes {
        painter.rect_filled(r, 0.0, mix(0.34 * lit));
        painter.rect_stroke(r, 0.0, Stroke::new(2.0 * k, mix(lit)), StrokeKind::Middle);
    }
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
