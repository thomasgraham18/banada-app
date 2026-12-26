//! A button as a key of a keyboard: a dark cap on a thick edge of its colour,
//! which sinks when pressed. One that has just become usable flickers on like
//! a neon tube, then holds a steady glow while a soft light of its own colour
//! goes round it. The card tables, Brick by Brick and drawn pages share it.
//!
//! `go` is a page's one coral button, `key` a page's key with its word.

use eframe::egui::{
    self, epaint::Shadow, pos2, vec2, Color32, Id, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo,
};

use crate::{
    fit::{self, soft},
    fonts::mono_bold,
    look, pal,
    pieces::{focus_ring, Size},
};

/// The flicker's length.
const FLICKER: f64 = 0.8;
/// The light's way round, once.
const LAP: f64 = 3.0;
/// From one way round to the next: the key only glows in between.
const EVERY: f64 = 10.0;
/// How much of the outline the light covers.
const RUNNER: f32 = 0.22;
/// The glow's two halves: how wide (units) and how strong.
const GLOW: [(f32, f32); 2] = [(10.0, 0.75), (24.0, 0.45)];
/// How bright the light going round is.
const BRIGHT: f32 = 0.75;
/// How often it moves.
const STEP: std::time::Duration = std::time::Duration::from_millis(33);

/// Where the light going round is on a key lit for `since` seconds, and how
/// bright (0 to 1): one way round as it lights, then one every `EVERY`. `Err`
/// says how long it only glows.
fn light(since: f64) -> Result<(f32, f32), f64> {
    let lap = (since - FLICKER).rem_euclid(EVERY);
    if lap < LAP {
        // It comes up and goes down softly.
        Ok(((lap / LAP) as f32, (lap.min(LAP - lap) / 0.4).min(1.0) as f32))
    } else {
        Err(EVERY - lap)
    }
}

/// How much of a tube that is being lit shows, `t` of the way through.
fn flicker(t: f32) -> f32 {
    const FRAMES: [(f32, f32); 10] = [(0.0, 0.15), (0.08, 1.0), (0.13, 0.25), (0.26, 0.3), (0.30, 1.0), (0.38, 0.45), (0.46, 1.0), (0.52, 0.65), (0.60, 1.0), (1.0, 1.0)];
    let t = t.clamp(0.0, 1.0);
    let after = FRAMES.iter().position(|f| f.0 >= t).unwrap_or(FRAMES.len() - 1).max(1);
    let ((a, from), (b, to)) = (FRAMES[after - 1], FRAMES[after]);
    (from + (to - from) * (t - a) / (b - a)).clamp(0.0, 1.0)
}

/// Whether a key is one of those that light up.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lit {
    None,
    /// It comes on, and a light runs round it.
    Comes,
    /// The same light, with nothing running round it.
    Glows,
}

/// One key, in points. Card tables, Brick by Brick and the simple Banada press
/// the same one.
pub struct Key {
    pub rect: Rect,
    pub round: f32,
    /// How far the cap stands over its edge.
    pub depth: f32,
    /// The outline's width.
    pub edge: f32,
    pub color: Color32,
    pub lit: Lit,
    pub enabled: bool,
    /// Its colour when it can't be pressed, at full strength; `None`: its own,
    /// faint.
    pub dead: Option<Color32>,
    /// The cap's own colour, at rest and under the pointer.
    pub fill: [Color32; 2],
}

/// When a lit key was first seen, and the last frame it was.
#[derive(Clone, Copy)]
struct Seen {
    born: f64,
    frame: u64,
}

impl Key {
    /// Draws it, `unit` points to a unit. Returns where its cap is, for the words.
    pub fn paint(&self, ui: &egui::Ui, unit: f32, response: &Response, id: Id) -> Rect {
        let p = if self.enabled { crate::feel::press(ui, response).clamp(-0.3, 1.0) } else { 0.0 };
        let sunk = self.depth * p;
        let cap = self.rect.translate(vec2(0.0, sunk));
        let painter = ui.painter();
        let glowing = self.lit != Lit::None && self.enabled && ui.is_enabled();
        let lively = crate::smooth::lively() && ui.style().animation_time > 0.0;
        let (mut shows, mut since) = (1.0, None);
        if glowing && lively {
            let now = ui.input(|i| i.time);
            let frame = ui.ctx().cumulative_frame_nr();
            let seen = ui.data(|d| d.get_temp::<Seen>(id)).filter(|s| frame.saturating_sub(s.frame) <= 1);
            let born = seen.map_or(now, |s| s.born);
            ui.data_mut(|d| d.insert_temp(id, Seen { born, frame }));
            shows = flicker(((now - born) / FLICKER) as f32);
            since = Some(now - born);
            let lit = now - born;
            match light(lit) {
                Err(rest) if self.lit == Lit::Comes && lit > FLICKER => ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(rest)),
                _ => ui.ctx().request_repaint_after(STEP),
            }
        }
        let alpha = match () {
            _ if self.enabled => shows,
            _ if self.dead.is_some() => 1.0,
            _ => 0.34,
        };
        let color = self.dead.filter(|_| !self.enabled).unwrap_or(self.color);
        if glowing {
            for (blur, strong) in GLOW {
                let shadow = Shadow { offset: [0, 0], blur: (blur * unit).min(255.0) as u8, spread: 0, color: self.color.gamma_multiply(strong * shows) };
                painter.add(Shape::from(shadow.as_shape(cap, self.round)));
            }
        }
        // The edge it stands on, then the cap.
        let under = Rect::from_min_max(cap.min, pos2(cap.max.x, self.rect.max.y + self.depth));
        painter.rect_filled(under, self.round, color.gamma_multiply(alpha));
        let fill = self.fill[usize::from(self.enabled && response.hovered())];
        painter.rect_filled(cap, self.round, fill);
        painter.rect_stroke(cap, self.round, Stroke::new(self.edge, color.gamma_multiply(alpha * 0.9)), StrokeKind::Inside);
        if let Some((from, up)) = since.filter(|s| *s > FLICKER && self.lit == Lit::Comes).and_then(|s| light(s).ok()) {
            let fade = up * BRIGHT;
            let way = runner(cap.shrink(self.edge / 2.0), self.round, from, RUNNER);
            let pale = self.color.lerp_to_gamma(Color32::WHITE, 0.45);
            painter.add(Shape::line(way.clone(), Stroke::new(self.edge * 2.6, self.color.gamma_multiply(fade * 0.45))));
            painter.add(Shape::line(way, Stroke::new(self.edge, pale.gamma_multiply(fade))));
        }
        cap
    }
}

/// A word in mono capitals, in points.
fn word(ui: &Ui, size: Size, words: &str, units: f32, color: Color32, room: f32) -> std::sync::Arc<egui::Galley> {
    fit::line(ui.painter(), room, fit::LEAST_TEXT, size.font(mono_bold, units), 0.07, color, &words.to_uppercase())
}

/// How wide `go` is, its cap without the edge (points).
pub fn go_width(ui: &Ui, size: Size, words: &str) -> f32 {
    let units = if size.narrow() { 19.0 } else { 22.0 };
    let pad = size.px(if size.narrow() { 26.0 } else { 34.0 });
    word(ui, size, words, units, Color32::PLACEHOLDER, f32::INFINITY).size().x + 2.0 * pad
}

/// A page's one main button: filled coral on a darker edge, which it sinks
/// into when pressed. `rect` is its cap; the edge is 6 units under it.
pub fn go(ui: &mut Ui, size: Size, rect: Rect, words: &str, enabled: bool) -> Response {
    let enabled = enabled && ui.is_enabled();
    let depth = size.px(6.0);
    let whole = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.max.y + depth));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(whole, ui.scope_id().with(("key-go", words)), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, words));
    let p = if enabled { crate::feel::press(ui, &response).clamp(-0.3, 1.0) } else { 0.0 };
    let cap = rect.translate(vec2(0.0, depth * p));
    let round = size.px(15.0);
    let dark = |c: Color32, by: f32| c.lerp_to_gamma(Color32::BLACK, by);
    let coral = pal::coral();
    let (fill, edge, ink) = match () {
        _ if !enabled => (dark(coral, 0.35), dark(coral, 0.6), dark(coral, 0.85)),
        _ if response.hovered() => (coral.lerp_to_gamma(Color32::WHITE, 0.07), dark(coral, 0.33), pal::on_fill()),
        _ => (coral, dark(coral, 0.33), pal::on_fill()),
    };
    let painter = ui.painter();
    if enabled {
        soft(painter, cap, round, pal::coral_glow().gamma_multiply(0.5 * look().glow), size.px(26.0), false);
    }
    painter.rect_filled(Rect::from_min_max(cap.min, pos2(cap.max.x, whole.max.y)), round, edge);
    painter.rect_filled(cap, round, fill);
    let units = if size.narrow() { 19.0 } else { 22.0 };
    let galley = word(ui, size, words, units, ink, (cap.width() - size.px(12.0)).max(1.0));
    ui.painter().galley(cap.center() - galley.size() / 2.0, galley, ink);
    focus_ring(ui.painter(), size, cap, &response);
    crate::cursor::over_key(response, enabled)
}

/// How wide `key` is (points).
pub fn key_width(ui: &Ui, size: Size, words: &str) -> f32 {
    (word(ui, size, words, 15.0, Color32::PLACEHOLDER, f32::INFINITY).size().x + size.px(40.0)).max(size.px(112.0))
}

/// A key with its word, in its colour. `rect` is its cap; the edge is 5 units
/// under it.
pub fn key(ui: &mut Ui, size: Size, rect: Rect, words: &str, color: Color32, enabled: bool) -> Response {
    let enabled = enabled && ui.is_enabled();
    let depth = size.px(5.0);
    let whole = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.max.y + depth));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(whole, ui.scope_id().with(("key-key", words)), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, words));
    let ground = look().ground;
    let shape = Key {
        rect,
        round: size.px(13.0),
        depth,
        edge: size.px(2.0).max(1.0),
        color,
        lit: Lit::None,
        enabled,
        dead: None,
        fill: [ground.lerp_to_gamma(color, 0.05), ground.lerp_to_gamma(color, 0.14)],
    };
    let cap = shape.paint(ui, size.u, &response, response.id);
    let ink = if enabled { color } else { color.gamma_multiply(0.34) };
    let galley = word(ui, size, words, 15.0, ink, (cap.width() - size.px(10.0)).max(1.0));
    ui.painter().galley(cap.center() - galley.size() / 2.0, galley, ink);
    focus_ring(ui.painter(), size, cap, &response);
    crate::cursor::over_key(response, enabled)
}

/// The stretch of a rounded box's outline that starts `from` of the way round
/// and covers `long` of it, clockwise.
pub fn runner(rect: Rect, round: f32, from: f32, long: f32) -> Vec<Pos2> {
    const CORNER: usize = 6;
    let r = round.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -90.0_f32),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    let mut ring: Vec<Pos2> = corners.iter().flat_map(|&(c, a)| (0..=CORNER).map(move |i| c + r * egui::Vec2::angled((a + 90.0 * i as f32 / CORNER as f32).to_radians()))).collect();
    ring.push(ring[0]);
    let all: f32 = ring.windows(2).map(|w| w[0].distance(w[1])).sum();
    let (start, end) = (from * all, (from + long) * all);
    let mut out = Vec::new();
    let mut gone = 0.0;
    // Twice round: a stretch may run past where it began.
    for w in ring.windows(2).chain(ring.windows(2)) {
        let step = w[0].distance(w[1]);
        if step > 0.0 && gone + step >= start && gone <= end {
            if out.is_empty() {
                out.push(w[0].lerp(w[1], ((start - gone) / step).clamp(0.0, 1.0)));
            }
            out.push(w[0].lerp(w[1], ((end - gone) / step).clamp(0.0, 1.0)));
        }
        gone += step;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_covers_its_share_wherever_it_is() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 60.0));
        let round = 12.0;
        let around = 2.0 * (200.0 + 60.0) - 8.0 * round + std::f32::consts::TAU * round;
        for from in [0.0, 0.3, 0.77, 0.95] {
            let way = runner(rect, round, from, RUNNER);
            let long: f32 = way.windows(2).map(|w| w[0].distance(w[1])).sum();
            assert!((long - around * RUNNER).abs() < 3.0, "{from}: {long}");
            assert!(way.iter().all(|p| rect.expand(0.1).contains(*p)));
        }
    }

    #[test]
    fn a_tube_ends_lit() {
        assert_eq!(flicker(1.0), 1.0);
        assert!((0..=100).all(|i| (0.0..=1.0).contains(&flicker(i as f32 / 100.0))));
    }
}

#[cfg(test)]
mod light_tests {
    use super::*;

    #[test]
    fn the_light_goes_round_once_and_then_only_now_and_then() {
        let at = |t: f64| light(FLICKER + t);
        assert!(at(1.5).is_ok_and(|(from, up)| (from - 0.5).abs() < 1e-3 && up == 1.0));
        for t in [3.1, 6.0, 9.9] {
            assert!(at(t).is_err(), "still going round at {t}");
        }
        assert!(at(11.5).is_ok(), "no second way round");
        assert!(at(5.0).is_err_and(|rest| (rest - 5.0).abs() < 1e-9));
    }
}
