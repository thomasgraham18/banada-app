//! The total bet in neon, under "Place your bet" (Thomas, December 25): our
//! cursive lit as one solid tube, its colour by how much is riding, and a
//! small "BET" line beside Mr. Walrus's cards once they are dealt. With nothing
//! bet there is nothing at all.
//!
//! The measures are the approved sketch's, in the table's units below the
//! title's middle.

use super::{draw::ink, labels, Places};
use crate::shell::games::tabletop as top;
use banada_ui::sprite;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Pos2, Rect};

/// The colour from this many of your smallest chips riding.
const TIERS: [(f32, Color32); 3] = [(0.0, ink::NEON), (20.0, Color32::from_rgb(255, 82, 224)), (80.0, Color32::from_rgb(255, 77, 141))];

/// How a figure comes on: seconds after it starts, and how lit it is.
const WARM: [(f64, f32); 6] = [(0.0, 0.1), (0.06, 0.75), (0.11, 0.25), (0.19, 0.95), (0.24, 0.55), (0.42, 1.0)];
/// Seconds from one figure to the next.
const NEXT: f64 = 0.045;
/// Seconds the sign takes to power down into the small line.
const DOWN: f64 = 0.55;

/// What was lit last frame, and since when.
#[derive(Clone, Default)]
struct Lights {
    shown: Vec<char>,
    since: Vec<f64>,
    riding: f32,
    /// When the cards were dealt.
    down: Option<f64>,
}

fn id() -> Id {
    Id::unique("banada-total-bet")
}

fn tint(riding: f32) -> Color32 {
    TIERS.iter().rev().find(|t| riding >= t.0).map_or(ink::NEON, |t| t.1)
}

/// How brightly it burns, 0 to 1.
fn level(riding: f32) -> f32 {
    (riding.max(0.0).ln_1p() / 121f32.ln()).min(1.0)
}

fn warm(age: f64) -> f32 {
    let mut from = WARM[0];
    for to in WARM {
        if age < to.0 {
            let part = ((age - from.0) / (to.0 - from.0).max(1e-6)).clamp(0.0, 1.0) as f32;
            return from.1 + (to.1 - from.1) * part;
        }
        from = to;
    }
    1.0
}

/// Nearly white, with a little of `color` left.
fn pale(color: Color32) -> Color32 {
    let core = ink::NEON_CORE;
    let mix = |c: u8, to: u8| (f32::from(c) + (f32::from(to) - f32::from(c)) * 0.74).round() as u8;
    Color32::from_rgb(mix(color.r(), core.r()), mix(color.g(), core.g()), mix(color.b(), core.b()))
}

/// The middle of the title, in units.
fn middle(places: &Places) -> f32 {
    places.title + places.pick(22.0, 15.0) / 2.0
}

/// How far a figure of our cursive moves the pen, at size 100.
fn advance(ctx: &egui::Context, c: char) -> f32 {
    let key = Id::unique(("banada-total-bet-advance", c));
    if let Some(w) = ctx.data(|d| d.get_temp::<f32>(key)) {
        return w;
    }
    let w = sprite::text_width(&c.to_string(), "Yellowtail", 400, 100.0);
    ctx.data_mut(|d| d.insert_temp(key, w));
    w
}

/// Each figure's room at font `size`. A 1 or a 5 leans under what follows it,
/// so those get more.
fn widths(ctx: &egui::Context, chars: &[char], size: f32) -> Vec<f32> {
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let more = match c {
                '1' if i + 1 < chars.len() => 0.15,
                '5' if i + 1 < chars.len() => 0.075,
                _ => 0.035,
            };
            size * (advance(ctx, c) / 100.0 + more)
        })
        .collect()
}

/// The box of a figure `high` tall from its top at `at` to about its foot.
fn figure_box(ctx: &egui::Context, c: char, at: egui::Pos2, high: f32) -> Rect {
    let wide = high / 0.68 * advance(ctx, c) / 100.0;
    Rect::from_min_size(at, vec2(wide.max(1.0), high * 1.25))
}

/// One figure in `rect`, drawn `high` tall and shown at `scale` of that: the
/// picture is made once, however it then moves.
fn figure(ui: &egui::Ui, c: char, rect: Rect, high: f32, color: Color32, level: f32, alpha: f32, scale: f32) {
    let size = high / 0.68;
    let wide = size * advance(ui.ctx(), c) / 100.0;
    let base = high * 0.97;
    let step = (level * 20.0).round() / 20.0;
    // A canvas's blur is twice the standard deviation the sketch drew with.
    let blur = high * (0.10 + 0.22 * step) / 2.0;
    let view = [0.0, 0.0, rect.width(), rect.height()];
    let key = format!("total-bet {c} {} {step} {high:.1}", sprite::hex(color));
    let pose = sprite::Pose { alpha, scale: egui::Vec2::splat(scale), ..Default::default() };
    sprite::paint_fixed(ui.painter(), &key, view, size * 0.3 + blur * 3.0, rect, pose, |f| {
        let (tube, core) = (sprite::hex(color), sprite::hex(pale(color)));
        // The cursive's own nought has a flick that reads as a Q: ours is a
        // plain leaning ring.
        if c == '0' {
            let (x, y) = (wide * 0.54, base - size * 0.335);
            let ring = |stroke: &str, line: f32| {
                format!(
                    r#"<ellipse cx="{x}" cy="{y}" rx="{}" ry="{}" transform="rotate(24 {x} {y})" fill="none" stroke="{stroke}" stroke-width="{}"/>"#,
                    size * 0.135,
                    size * 0.29,
                    size * line
                )
            };
            return format!("{}{}", f.glow(blur, color, &ring(&tube, 0.13)), ring(&core, 0.085));
        }
        let text = |paint: String| format!(r#"<text x="0" y="{base}" font-family="Yellowtail" font-size="{size}" {paint}>{}</text>"#, sprite::escape(&c.to_string()));
        let edge = text(format!(r#"fill="{tube}" stroke="{tube}" stroke-width="{}" stroke-linejoin="round""#, size * 0.045));
        format!("{}{}", f.glow(blur, color, &edge), text(format!(r#"fill="{core}""#)))
    });
}

/// Where the figures stand: their centre's x, their top, their height and the
/// most they may be across, in points.
struct Room {
    x: f32,
    top: f32,
    high: f32,
    wide: f32,
}

fn room(places: &Places) -> Room {
    let top = places.at(pos2(places.cx, middle(places) + places.pick(75.0, 54.0)));
    Room { x: top.x, top: top.y, high: places.len(places.pick(90.0, 56.0)), wide: places.len(places.pick(608.0, 400.0)) }
}

/// The whole number; `shrunk` shows it that much smaller about a new middle.
fn figures(ui: &egui::Ui, room: &Room, chars: &[char], riding: f32, alpha: impl Fn(usize) -> f32, shrunk: Option<(f32, Pos2)>) -> Rect {
    let mut high = room.high;
    let mut each = widths(ui.ctx(), chars, high / 0.68);
    let mut all: f32 = each.iter().sum();
    if all > room.wide {
        high *= room.wide / all;
        each = widths(ui.ctx(), chars, high / 0.68);
        all = each.iter().sum();
    }
    let mut x = room.x - all / 2.0;
    let area = Rect::from_min_size(pos2(x, room.top), vec2(all, high));
    for (i, &c) in chars.iter().enumerate() {
        let mut rect = figure_box(ui.ctx(), c, pos2(x, room.top), high);
        let mut scale = 1.0;
        if let Some((kept, middle)) = shrunk {
            // A picture scales about the middle of its bottom edge.
            let foot = middle + (rect.center_bottom() - area.center()) * kept;
            rect = rect.translate(foot - rect.center_bottom());
            scale = kept;
        }
        figure(ui, c, rect, high, tint(riding), level(riding), alpha(i), scale);
        x += each[i];
    }
    area
}

/// The betting screen's sign: `words` is the total as the table writes it,
/// `riding` how many of its smallest chips that is (0: nothing is bet).
pub(in crate::shell::games) fn total(ui: &egui::Ui, places: &Places, moves: bool, words: &str, riding: f32) {
    let now = ui.input(|i| i.time);
    let mut lights: Lights = ui.data(|d| d.get_temp(id())).unwrap_or_default();
    if riding <= 0.0 || lights.down.is_some() {
        lights = Lights::default();
    }
    if riding <= 0.0 {
        ui.data_mut(|d| d.insert_temp(id(), lights));
        return;
    }
    let chars: Vec<char> = words.chars().collect();
    let relit = tint(riding) != tint(lights.riding);
    if chars != lights.shown || relit {
        let n = chars.len();
        let old = &lights.shown;
        lights.since = (0..n)
            .map(|i| {
                // Figures are matched from the right, as a number grows.
                let back = n - 1 - i;
                let was = old.len().checked_sub(back + 1);
                match was {
                    _ if relit => now + i as f64 * NEXT,
                    Some(w) if old[w] == chars[i] => lights.since.get(w).copied().unwrap_or(now),
                    _ => now + back as f64 * NEXT,
                }
            })
            .collect();
        lights.shown = chars.clone();
    }
    lights.riding = riding;
    let lit: Vec<f32> = lights.since.iter().map(|&since| if moves { warm(now - since) } else { 1.0 }).collect();
    if lit.iter().any(|&a| a < 1.0) {
        ui.ctx().request_repaint();
    }
    let area = figures(ui, &room(places), &chars, riding, |i| lit[i], None);
    top::named(ui, area, &format!("Total bet {words}"));
    let y = middle(places) + places.pick(196.0, 129.0);
    labels::line(ui.painter(), places, places.cx, y, Align2::CENTER_CENTER, 300.0, "Total bet", &labels::mono(places, places.pick(15.0, 11.0), 0.12, true), ink::MUTED);
    ui.data_mut(|d| d.insert_temp(id(), lights));
}

/// Once the cards are dealt: the sign powers down into a small "BET" line that
/// ends at `by` (units), just left of the dealer's cards: under the title, where
/// there is no hand yet, it would lie on them.
pub(in crate::shell::games) fn dealt(ui: &egui::Ui, places: &Places, by: Pos2, moves: bool, words: &str, riding: f32) {
    if riding <= 0.0 {
        return;
    }
    let now = ui.input(|i| i.time);
    let mut lights: Lights = ui.data(|d| d.get_temp(id())).unwrap_or_default();
    let since = *lights.down.get_or_insert(now);
    let part = if moves { ((now - since) / DOWN).clamp(0.0, 1.0) as f32 } else { 1.0 };
    let at = places.at(by);
    if part < 1.0 {
        ui.ctx().request_repaint();
        if !lights.shown.is_empty() {
            let big = room(places);
            // About where the middle of the line will be.
            let to = at - vec2(places.len(50.0), 0.0);
            let middle = pos2(big.x, big.top + big.high / 2.0);
            figures(ui, &big, &lights.shown, lights.riding, |_| 1.0 - part, Some((1.0 - part * 0.6, middle + (to - middle) * part)));
        }
    }
    ui.data_mut(|d| d.insert_temp(id(), lights));
    let color = tint(riding).gamma_multiply(part);
    let said = format!("Bet {words}");
    let area = labels::line(ui.painter(), places, by.x, by.y, Align2::RIGHT_CENTER, 200.0, &said, &labels::mono(places, places.pick(18.0, 13.0), 0.12, true), color);
    top::named(ui, area, &said);
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_ui as kit;

    #[test]
    fn the_colour_goes_purple_magenta_hot_pink_and_is_never_yellow() {
        assert_eq!(tint(1.0), ink::NEON);
        assert_eq!(tint(19.0), ink::NEON);
        assert_eq!(tint(20.0), TIERS[1].1);
        assert_eq!(tint(80.0), TIERS[2].1);
        for (_, c) in TIERS {
            // Yellow has red and green over blue.
            assert!(c.b() > c.g(), "{c:?}");
        }
    }

    /// One frame of the betting screen's sign: what it wrote in text, and
    /// whether it asked for another frame.
    fn drawn(riding: f32, words: &str, moves: bool) -> (String, bool) {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)));
        let input = egui::RawInput { max_texture_side: Some(8192), screen_rect: Some(places.rect), time: Some(1.0), ..Default::default() };
        // The first frame of a context asks for a second one by itself.
        let mut first = ctx.run_ui(input.clone(), |_| {});
        first.textures_delta.clear();
        let mut first = ctx.run_ui(input.clone(), |_| {});
        first.textures_delta.clear();
        let mut out = ctx.run_ui(input, |ui| total(ui, &places, moves, words, riding));
        out.textures_delta.clear();
        let text = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        });
        let pictures = out.shapes.iter().filter(|s| matches!(s.shape, egui::Shape::Mesh(_))).count();
        let again = out.viewport_output.values().any(|v| v.repaint_delay.is_zero());
        (format!("{} pictures {}", pictures, text.collect::<Vec<_>>().join(" ")), again)
    }

    #[test]
    fn with_nothing_bet_there_is_nothing_at_all() {
        assert_eq!(drawn(0.0, "0", true).0, "0 pictures ");
    }

    #[test]
    fn it_lights_up_and_stands_still_when_animations_are_off() {
        let (lit, moving) = drawn(5.0, "125", true);
        assert_eq!(lit, "3 pictures TOTAL BET");
        assert!(moving);
        assert_eq!(drawn(5.0, "125", false), ("3 pictures TOTAL BET".to_owned(), false));
    }

    #[test]
    fn a_figure_warms_up_to_full_and_stays() {
        assert_eq!(warm(-1.0), 0.1);
        assert_eq!(warm(0.0), 0.1);
        assert_eq!(warm(0.42), 1.0);
        assert_eq!(warm(60.0), 1.0);
        assert!((0..50).all(|i| (0.0..=1.0).contains(&warm(f64::from(i) * 0.01))));
    }
}
