//! What the player card draws with: the tall neon room a buddy stands in, the
//! little ones under it that hold a fact each, and the card's buttons. All in
//! a `Fit`'s units, as in reference/page-kit/player-card.html.

use std::f32::consts::TAU;

use banada_ui::{
    self as kit,
    fit::{self, Fit, Part},
    mono, mono_bold,
    sticker, text,
    tip::Tip as _,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, CornerRadius, CursorIcon, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Vec2};

use crate::shell::games::keys;

/// The back of a room, its floor and what they are cut from.
fn walls() -> [Color32; 3] {
    let look = kit::look();
    [look.surface, look.surface.lerp_to_gamma(look.run, 0.05), look.surface.lerp_to_gamma(look.run, 0.14)]
}

fn line(painter: &Painter, points: &[Pos2], width: f32, color: Color32) {
    painter.add(Shape::line(points.to_vec(), Stroke::new(width, color)));
}

/// How far from a corner rounded by `r` something that goes in `way` from it
/// gets to the round line.
fn cut(r: f32, way: Vec2) -> f32 {
    let way = way.abs().normalized();
    let along = way.x + way.y;
    r * (along - (along * along - 1.0).max(0.0).sqrt())
}

/// How far down the big room its wall ends and its floor begins.
pub(super) const WALL: f32 = 0.72;

/// The big room, `w` by `h` units from the sheet's (0, 0). `dim`: whoever
/// lives here is away.
/// `round`: its corners that are the card's own.
pub(super) fn big(painter: &Painter, fit: Fit, w: f32, h: f32, color: Color32, dim: bool, round: CornerRadius) {
    let (x0, x1, y0, y1) = (0.13 * w, 0.87 * w, 0.0955 * h, WALL * h);
    let at = |x: f32, y: f32| fit.pos(x, y);
    let [base, wall, floor] = walls();
    painter.rect_filled(fit.rect(0.0, 0.0, w, h), round, base);
    painter.rect_filled(Rect::from_min_max(at(x0, y0), at(x1, y1)), 0.0, wall);
    painter.add(Shape::convex_polygon(vec![at(x0, y1), at(x1, y1), at(w, h), at(if round.sw > 0 { 9.0 } else { 0.0 }, h - if round.sw > 0 { 2.0 } else { 0.0 }), at(0.0, h - if round.sw > 0 { 12.0 } else { 0.0 })], floor, Stroke::NONE));
    fit::pool(painter, at(w / 2.0, 0.55 * h), fit.vec(0.6 * w, 0.6 * h), color.gamma_multiply(if dim { 0.06 } else { 0.2 }));

    // The bricks, and the planks of the floor.
    let thin = fit.len(1.0).max(0.6);
    let grout = kit::look().line.gamma_multiply(0.26);
    let row = (y1 - y0) / 6.0;
    for r in 0..=6 {
        let y = y0 + row * r as f32;
        line(painter, &[at(x0, y), at(x1, y)], thin, grout);
        if r < 6 {
            for i in 0..7 {
                let x = x0 + (x1 - x0) * (i as f32 + if r % 2 == 1 { 0.5 } else { 0.0 }) / 6.0;
                if x > x0 + 4.0 && x < x1 - 4.0 {
                    line(painter, &[at(x, y), at(x, y + row)], thin, grout);
                }
            }
        }
        if (1..6).contains(&r) {
            for (near, far) in [(x0, 0.0), (x1, w)] {
                line(painter, &[at(near, y), at(far, h * r as f32 / 6.0)], thin, grout);
            }
        }
    }
    let plank = color.gamma_multiply(0.28);
    for i in 1..7 {
        let part = i as f32 / 7.0;
        line(painter, &[at(x0 + (x1 - x0) * part, y1), at(w * part, h)], thin, plank);
    }
    for t in [0.24, 0.55] {
        let (y, x) = (y1 + (h - y1) * t, x0 * (1.0 - t));
        line(painter, &[at(x, y), at(w - x, y)], thin, plank);
    }

    // Its neon.
    let tube = |points: &[Pos2]| {
        let thick = fit.len(2.5).max(1.0);
        if !dim {
            line(painter, points, thick * 3.0, color.gamma_multiply(0.12 * kit::look().glow));
        }
        line(painter, points, thick, color.gamma_multiply(if dim { 0.4 } else { 1.0 }));
    };
    tube(&[at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1), at(x0, y0)]);
    for (corner, near) in [((0.0, 0.0), (x0, y0)), ((w, 0.0), (x1, y0)), ((0.0, h), (x0, y1)), ((w, h), (x1, y1))] {
        let from = at(corner.0, corner.1);
        let to = at(near.0, near.1);
        let r = match (corner.0 > 0.0, corner.1 > 0.0) {
            (false, false) => round.nw,
            (true, false) => round.ne,
            (false, true) => round.sw,
            (true, true) => round.se,
        };
        // A little in, clear of the card's round corners.
        tube(&[from + (to - from).normalized() * (cut(f32::from(r), to - from) + fit.len(2.0)).max(fit.len(8.0)), to]);
    }
    // Where the card ends with it, the card's own line is there.
    if round.sw > 0 || round.se > 0 {
        return;
    }
    line(painter, &[at(0.0, h), at(w, h)], fit.len(3.0).max(1.0), color.gamma_multiply(if dim { 0.6 } else { 1.0 }));
}

/// How a little room looks.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Air {
    Lit(Color32),
    /// Nothing in it yet.
    Dark,
    /// Chosen.
    On,
}

/// A little room filling `at` (units). Returns its back wall, where what is
/// in it stands: that is its middle, not the box's.
pub(super) fn little(painter: &Painter, fit: Fit, at: Rect, air: Air, hot: bool, edge: f32) -> Rect {
    let (w, h) = (at.width(), at.height());
    let d = w.min(h) * 0.09;
    let back = Rect::from_min_max(at.min + vec2(d, d * 0.7) + Vec2::splat(edge), at.max - vec2(d, d * 1.35) - Vec2::splat(edge));
    let place = |r: Rect| fit.rect(r.left(), r.top(), r.width(), r.height());
    let (outer, inner) = (place(at), place(back));
    let round = fit.len(12.0);
    let [base, _, floor] = walls();
    let color = match air {
        Air::Lit(color) => color,
        Air::Dark => kit::look().line.gamma_multiply(0.5),
        Air::On => kit::pal::cyan(),
    };
    if air == Air::On {
        fit::soft(painter, outer, round, color.gamma_multiply(0.4 * kit::look().glow), fit.len(18.0), false);
    }
    painter.rect_filled(outer, round, base);
    painter.add(Shape::convex_polygon(vec![inner.left_bottom(), inner.right_bottom(), outer.right_bottom() - vec2(round * 0.3, fit.len(1.0)), outer.left_bottom() + vec2(round * 0.3, -fit.len(1.0))], floor, Stroke::NONE));
    if air != Air::Dark {
        painter.rect_filled(inner, 0.0, color.gamma_multiply(if hot || air == Air::On { 0.2 } else { 0.08 }));
    }
    let thin = fit.len(1.2).max(0.7);
    let faint = color.gamma_multiply(if air == Air::Dark { 0.7 } else { 0.42 });
    painter.rect_stroke(inner, 0.0, Stroke::new(thin, faint), StrokeKind::Middle);
    let slip = round * 0.29;
    for (far, near, way) in [
        (outer.left_top(), inner.left_top(), vec2(slip, slip)),
        (outer.right_top(), inner.right_top(), vec2(-slip, slip)),
        (outer.left_bottom(), inner.left_bottom(), vec2(slip, -slip)),
        (outer.right_bottom(), inner.right_bottom(), vec2(-slip, -slip)),
    ] {
        line(painter, &[far + way, near], thin, faint);
    }
    painter.rect_stroke(outer, round, Stroke::new(fit.len(edge).max(1.0), color), StrokeKind::Inside);
    back
}

/// A line of words in a little room: the lettering, its size, colour and how
/// far below the last one it stands.
pub(super) struct Line<'a> {
    pub words: &'a str,
    pub of: fn(f32) -> egui::FontId,
    pub units: f32,
    pub color: Color32,
    pub tall: f32,
}

impl<'a> Line<'a> {
    /// The big one: a number.
    pub fn number(words: &'a str, units: f32) -> Self {
        Line { words, of: mono, units, color: kit::pal::warm_white(), tall: units * 1.15 }
    }

    /// The small one that says what of.
    pub fn small(words: &'a str) -> Self {
        Line { words, of: text, units: 17.0, color: kit::pal::muted(), tall: 21.0 }
    }

    /// What they lead the group in, or a prestige: small amber capitals.
    pub fn crown(words: &'a str) -> Self {
        Line { words, of: mono, units: 17.0, color: kit::pal::amber(), tall: 21.0 }
    }
}

/// Lines of words, one under the other, in the middle of `at` (units).
pub(super) fn lines(painter: &Painter, fit: Fit, at: Rect, all: &[Line]) {
    let tall: f32 = all.iter().map(|l| l.tall).sum();
    let mut y = at.center().y - tall / 2.0;
    for one in all {
        let spacing = if one.color == kit::pal::amber() { 0.04 } else { 0.0 };
        fit.words(painter, at.center().x, y + one.tall / 2.0, Align::Center, one.of, one.units, spacing, one.color, at.width() - 6.0, one.words);
        y += one.tall;
    }
}

/// Which button: the page's one call, or something to do.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Call,
    Key(Color32),
}

/// A button on its thick edge, `at` in units (the edge comes under it), with
/// words (shown in capitals) and pictures in a row.
pub(super) fn button(ui: &mut egui::Ui, fit: Fit, at: Rect, kind: Kind, name: &str, parts: &[Part], enabled: bool) -> Response {
    let rect = fit.rect(at.left(), at.top(), at.width(), at.height());
    let id = ui.scope_id().with(("card-key", name));
    let response = ui.interact(rect.with_max_y(rect.bottom() + fit.len(6.0)), id, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    let look = kit::look();
    let (cap, ink) = match kind {
        Kind::Call => {
            let p = if enabled { kit::feel::press(ui, &response).clamp(-0.3, 1.0) } else { 0.0 };
            let depth = fit.len(6.0);
            let cap = rect.translate(vec2(0.0, depth * p));
            let round = fit.len(14.0);
            // Off, it keeps its colour, only duller.
            let fill = if enabled { kit::pal::coral() } else { look.ground.lerp_to_gamma(kit::pal::coral(), 0.62) };
            let painter = ui.painter();
            if enabled {
                let hot = if response.hovered() { 0.75 } else { 0.5 };
                fit::soft(painter, cap, round, kit::pal::coral_glow().gamma_multiply(hot * look.glow), fit.len(26.0), false);
            }
            painter.rect_filled(Rect::from_min_max(cap.min, pos2(cap.right(), rect.bottom() + depth)), round, fill.lerp_to_gamma(look.ground, 0.36));
            painter.rect_filled(cap, round, fill);
            (cap, kit::pal::on_fill())
        }
        Kind::Key(color) => {
            let [base, wall, _] = walls();
            let key = keys::Key { rect, round: fit.len(12.0), depth: fit.len(5.0), edge: fit.len(2.0).max(1.0), color, lit: keys::Lit::None, enabled, dead: None, fill: [base, wall.lerp_to_gamma(color, 0.08)] };
            (key.paint(ui, fit.k, &response, id), color.gamma_multiply(if enabled { 1.0 } else { 0.34 }))
        }
    };
    let units = if kind == Kind::Call { 18.0 } else { 17.0 };
    put(ui.painter(), fit, cap, parts, units, ink, enabled, kind == Kind::Call);
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(fit.len(3.0)), fit.len(14.0), Stroke::new(fit.len(2.0).max(1.5), look.accent_hover), StrokeKind::Outside);
    }
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// How wide words are, in units.
pub(super) fn wide(painter: &Painter, fit: Fit, of: fn(f32) -> egui::FontId, units: f32, words: &str) -> f32 {
    painter.layout_no_wrap(words.to_owned(), fit.font(of, units), Color32::WHITE).size().x / fit.k
}

const PART_GAP: f32 = 9.0;

/// How wide `button`'s parts are, in units.
pub(super) fn parts_wide(painter: &Painter, fit: Fit, parts: &[Part], units: f32) -> f32 {
    let each = parts.iter().map(|part| match part {
        Part::Words(words) => painter.layout_job(kit::spaced_job(&words.to_uppercase(), fit.font(mono_bold, units), Color32::WHITE, 0.07)).size().x / fit.k,
        Part::Picture(what, tall) => what.size().x / what.size().y * tall,
    });
    each.sum::<f32>() + PART_GAP * parts.len().saturating_sub(1) as f32
}

/// `coral`: the words sit on the filled coral key.
#[allow(clippy::too_many_arguments)]
fn put(painter: &Painter, fit: Fit, cap: Rect, parts: &[Part], units: f32, ink: Color32, enabled: bool, coral: bool) {
    // Words too wide for the cap are written smaller.
    let room = cap.width() / fit.k - 20.0;
    let units = units * (room / parts_wide(painter, fit, parts, units)).min(1.0);
    let mut x = cap.center().x - fit.len(parts_wide(painter, fit, parts, units)) / 2.0;
    for part in parts {
        let wide = match part {
            Part::Words(words) => {
                let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), fit.font(mono_bold, units), ink, 0.07));
                let wide = galley.size().x;
                painter.galley(pos2(x, cap.center().y - galley.size().y / 2.0), galley, ink);
                wide
            }
            Part::Picture(what, tall) => {
                let size = vec2(what.size().x / what.size().y, 1.0) * fit.len(*tall);
                let rect = Rect::from_min_size(pos2(x, cap.center().y - size.y / 2.0), size);
                let alpha = if enabled { 1.0 } else { 0.4 };
                if coral {
                    sticker::on_coral(painter, rect, *what, alpha);
                }
                sticker::paint_in(painter, rect, *what, kit::sprite::Pose { alpha, ..Default::default() });
                size.x
            }
        };
        x += wide + fit.len(PART_GAP);
    }
}

/// Words that are pressed, their middle at `y`. `quiet`: grey.
#[allow(clippy::too_many_arguments)]
pub(super) fn link(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, align: Align, most: f32, quiet: bool, words: &str) -> bool {
    let id = ui.scope_id().with(("card-link", words));
    let hot = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let color = if hot { kit::pal::text() } else if quiet { kit::pal::muted() } else { kit::accent() };
    let said = fit.words(ui.painter(), x, y, align, text, 18.0, 0.0, color, most, words);
    let response = ui.interact(said.expand2(fit.vec(4.0, 5.0)), id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    if response.has_focus() {
        ui.painter().rect_stroke(said.expand(fit.len(4.0)), fit.len(6.0), Stroke::new(1.5, kit::look().accent_hover), StrokeKind::Outside);
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A corner button of the room: `draw` puts its picture in the square.
pub(super) fn corner(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, name: &str, draw: impl FnOnce(&Painter, Rect, Color32)) -> bool {
    let rect = fit.rect(x, y, 44.0, 44.0);
    let response = ui.interact(rect, ui.scope_id().with(("card-corner", name)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let hot = response.hovered() || response.has_focus();
    let (ink, edge) = if hot { (kit::pal::cyan(), kit::pal::cyan()) } else { (kit::pal::muted(), kit::look().line) };
    let round = fit.len(12.0);
    ui.painter().rect(rect, round, kit::look().ground, Stroke::new(fit.len(1.0).max(1.0), edge), StrokeKind::Inside);
    draw(ui.painter(), rect.shrink(fit.len(11.0)), ink);
    response.on_hover_cursor(CursorIcon::PointingHand).tip(name).clicked()
}

/// A pencil in the square `rect`.
pub(super) fn pencil(painter: &Painter, rect: Rect, color: Color32) {
    let k = rect.width() / 24.0;
    let at = |points: &[(f32, f32)]| line(painter, &points.iter().map(|&(x, y)| rect.min + vec2(x, y) * k).collect::<Vec<_>>(), (1.8 * k).max(1.0), color);
    at(&[(5.0, 19.0), (6.0, 15.0), (16.0, 5.0), (19.0, 8.0), (9.0, 18.0), (5.0, 19.0)]);
    at(&[(14.0, 7.0), (17.0, 10.0)]);
}

/// Three neon Zs drifting up from a sleeper's head at (x, y), one after the
/// other. `time`: `None` holds them still.
pub(super) fn zs(painter: &Painter, fit: Fit, x: f32, y: f32, time: Option<f64>) {
    const EVERY: f64 = 3.6;
    for i in 0..3 {
        let n = i as f32;
        let t = time.map_or(0.5, |t| ((t - f64::from(i) * 0.55).rem_euclid(EVERY) / EVERY) as f32);
        // In, there for a while, and out.
        let alpha = (t / 0.3).min((1.0 - t) / 0.35).clamp(0.0, 1.0) * 0.95;
        let (shift, turn, grown) = if t < 0.5 {
            let p = 1.0 - t * 2.0;
            (vec2(-14.0, 20.0) * p, 0.1 - 0.28 * p, 1.0 - 0.3 * p)
        } else {
            let p = t * 2.0 - 1.0;
            (vec2(10.0, -22.0) * p, 0.1 - 0.2 * p, 1.0 + 0.08 * p)
        };
        let side = (24.0 + n * 9.0) * grown;
        let middle = vec2(x + n * 34.0 + 12.0, y - n * 36.0 - 12.0) + shift;
        let (sin, cos) = turn.sin_cos();
        let points: Vec<Pos2> = [(-0.33, -0.33), (0.33, -0.33), (-0.33, 0.33), (0.33, 0.33)]
            .iter()
            .map(|&(a, b)| fit.pos(middle.x + (a * cos - b * sin) * side, middle.y + (a * sin + b * cos) * side))
            .collect();
        let color = kit::pal::cyan();
        let thick = fit.len(side * 0.14).max(1.0);
        line(painter, &points, thick * 3.2, color.gamma_multiply(0.14 * alpha * kit::look().glow));
        line(painter, &points, thick, color.gamma_multiply(alpha));
    }
}

/// The milestone's button, the only one that shines by itself: `at` in units.
/// `time`: `None` keeps it still.
pub(super) fn prestige(ui: &mut egui::Ui, fit: Fit, at: Rect, time: Option<f64>) -> bool {
    let rect = fit.rect(at.left(), at.top(), at.width(), at.height());
    let response = ui.interact(rect, ui.scope_id().with("prestige"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Prestige"));
    let look = kit::look();
    let (coral, amber, pink) = (kit::pal::coral(), kit::pal::amber(), look.cards);
    let depth = fit.len(6.0);
    let cap = rect.translate(vec2(0.0, depth * kit::feel::press(ui, &response).clamp(-0.3, 1.0)));
    let round = fit.len(15.0);
    let painter = ui.painter();
    let glow = if response.hovered() { 1.0 } else { 0.75 } * look.glow;
    fit::soft(painter, cap, round, pink.gamma_multiply(0.45 * glow), fit.len(60.0), false);
    fit::soft(painter, cap, round, amber.gamma_multiply(0.8 * glow), fit.len(24.0), false);
    painter.rect_filled(Rect::from_min_max(cap.min, pos2(cap.right(), rect.bottom() + depth)), round, coral.lerp_to_gamma(look.ground, 0.36));
    shimmer(painter, cap, round, [coral, amber, pink, amber], time.unwrap_or(0.0));
    if let Some(time) = time {
        // The light that goes round it.
        let way = keys::runner(cap.expand(fit.len(1.0)), round, (time / 4.0).fract() as f32, 0.14);
        line(painter, &way, fit.len(8.0), amber.gamma_multiply(0.35 * look.glow));
        line(painter, &way, fit.len(3.0).max(1.0), kit::pal::warm_white());
        for i in 0..12 {
            let n = i as f32;
            let t = ((time + f64::from(i * 7 % 12) * 0.23) / 2.8).fract() as f32;
            let alpha = (t / 0.2).min(1.0 - t).clamp(0.0, 1.0);
            let drift = ((i % 3) as f32 - 1.0) * 14.0;
            let at = pos2(cap.left() + cap.width() * (0.05 + n * 0.082) + fit.len(drift * t), cap.top() + fit.len(8.0 - 40.0 * t));
            speck(painter, at, fit.len(6.0) * (1.0 - 0.5 * t), t * 2.4, amber.lerp_to_gamma(kit::pal::warm_white(), 0.4).gamma_multiply(alpha));
        }
    }
    fit.words(painter, at.center().x, at.center().y + (cap.top() - rect.top()) / fit.k, Align::Center, mono_bold, 25.0, 0.2, kit::pal::on_fill(), at.width() - 40.0, "PRESTIGE");
    if response.has_focus() {
        painter.rect_stroke(rect.expand(fit.len(4.0)), round, Stroke::new(fit.len(2.0).max(1.5), look.accent_hover), StrokeKind::Outside);
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A rounded bar whose four colours wander along it, once round in 5 seconds.
fn shimmer(painter: &Painter, rect: Rect, round: f32, colors: [Color32; 4], time: f64) {
    let color_at = |x: f32| {
        let along = ((x - rect.left()) / rect.width() / 1.4 + (time / 5.0).fract() as f32).rem_euclid(1.0) * 4.0;
        let i = along as usize % 4;
        colors[i].lerp_to_gamma(colors[(i + 1) % 4], along.fract())
    };
    // Upright slices, so the colours lie straight and the corners are round.
    let mut xs: Vec<f32> = (0..=8).map(|i| round * (1.0 - (i as f32 / 8.0 * TAU / 4.0).cos())).collect();
    let middle = (rect.width() - 2.0 * round).max(1.0);
    xs.extend((1..32).map(|i| round + middle * i as f32 / 32.0));
    xs.extend((0..=8).rev().map(|i| rect.width() - round * (1.0 - (i as f32 / 8.0 * TAU / 4.0).cos())));
    let mut mesh = Mesh::default();
    for (i, &x) in xs.iter().enumerate() {
        let from_end = x.min(rect.width() - x).max(0.0);
        let cut = if from_end < round { round - (round * round - (round - from_end).powi(2)).max(0.0).sqrt() } else { 0.0 };
        let color = color_at(rect.left() + x);
        mesh.colored_vertex(pos2(rect.left() + x, rect.top() + cut), color);
        mesh.colored_vertex(pos2(rect.left() + x, rect.bottom() - cut), color);
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n + 1, n);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// A small square, turned.
fn speck(painter: &Painter, at: Pos2, side: f32, turn: f32, color: Color32) {
    let points = (0..4).map(|i| at + Vec2::angled(turn + TAU * (i as f32 + 0.5) / 4.0) * side * 0.7).collect();
    painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

/// The burst when Prestige is pressed, `t` of the way through, out from (x, y).
pub(super) fn burst(painter: &Painter, fit: Fit, x: f32, y: f32, t: f32) {
    let out = 1.0 - (1.0 - t).powi(3);
    let colors = [kit::pal::amber(), kit::pal::coral(), kit::look().cards, kit::pal::cyan(), kit::pal::mint()];
    for i in 0..26 {
        let way = Vec2::angled(i as f32 / 26.0 * TAU) * (190.0 + (i % 3) as f32 * 55.0) * out;
        let alpha = (t / 0.12).min((1.0 - t) / 0.5).clamp(0.0, 1.0);
        speck(painter, fit.pos(x + way.x, y + way.y), fit.len(12.0), t * 4.5, colors[i % 5].gamma_multiply(alpha));
    }
}
