//! The mountain of ranks: a camp where each rank starts, the way walked lit,
//! and the buddy standing at its level.

use banada_core::ranks::{self, Branch};
use banada_ui::{
    buddy::{self as art, Dressed},
    fit::Fit,
    sprite::{self, Play, Pose},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{epaint::PathShape, Shape};

use super::*;

/// The drawing's own sheet.
const WIDE: f32 = 1300.0;
pub(super) const HIGH: f32 = 850.0;
const CAMPS: usize = ranks::STARTS.len();
/// How long a cheer lasts after arriving, in seconds.
const CHEER: f64 = 2.0;

/// Where camp `i` is.
fn camp(i: usize) -> Pos2 {
    let t = i as f32 / (CAMPS - 1) as f32;
    let i = i as f32;
    pos2(70.0 + t * 1130.0 + (i * 1.75).sin() * 26.0, 760.0 - t.powf(1.25) * 650.0 - (i * 1.3).sin() * 12.0)
}

fn camp_of(level: f32) -> usize {
    ranks::STARTS.iter().rposition(|&from| from as f32 <= level + 0.001).unwrap_or(0)
}

/// Where `level` is on the way.
fn spot(level: f32) -> Pos2 {
    let i = camp_of(level);
    let next = (i + 1).min(CAMPS - 1);
    let (from, to) = (ranks::STARTS[i] as f32, ranks::STARTS[next] as f32);
    let t = if to > from { ((level - from) / (to - from)).clamp(0.0, 1.0) } else { 0.0 };
    camp(i).lerp(camp(next), t)
}

/// The buddy between the level it was drawn at and the one it has.
#[derive(Default)]
pub(super) struct Climb {
    level: Option<u32>,
    /// When it arrives, having bought its way up.
    arrives: f64,
    /// It has just started over.
    starts_over: Option<f64>,
}

impl Climb {
    /// The level to draw it at now, and its move.
    fn now(&mut self, ui: &egui::Ui, level: u32, moves: bool) -> (f32, Option<(Play, f64)>) {
        let now = ui.input(|i| i.time);
        let id = ui.scope_id().with("climb");
        let mut secs = 0.0;
        if let Some(before) = self.level.replace(level).filter(|b| *b != level) {
            if level > before && moves {
                secs = (0.16 * (level - before) as f32).clamp(0.35, 1.6);
                self.arrives = now + f64::from(secs);
            } else if moves && level < before {
                self.starts_over = Some(now);
            }
        }
        let secs = if moves { ((self.arrives - now).max(f64::from(secs))) as f32 } else { 0.0 };
        let at = ui.ctx().animate_value_with_time(id, level as f32, secs);
        let play = match () {
            _ if !moves => None,
            _ if (at - level as f32).abs() > 0.01 => Some((Play::Walk, now)),
            _ if self.starts_over.is_some_and(|since| now - since < CHEER) => Some((Play::Special, now - self.starts_over.unwrap_or(now))),
            _ if self.arrives > 0.0 && (0.0..CHEER).contains(&(now - self.arrives)) => Some((Play::Happy, now - self.arrives)),
            _ => None,
        };
        (at, play)
    }
}

/// The ground of it, as a picture: sky, rock and snow.
fn rock() -> String {
    let way: Vec<String> = (0..CAMPS).map(|i| format!("{} {}", camp(i).x, camp(i).y + 5.0)).collect();
    let cap: Vec<String> = (CAMPS - 4..CAMPS).map(|i| format!("{} {}", camp(i).x, camp(i).y + 5.0)).collect();
    let stars: String = (0..30_u32)
        .map(|i| {
            // Scattered, the same every time.
            let hash = |n: u32| n.wrapping_mul(2_654_435_761) >> 16;
            let (x, y) = (hash(i + 1) % 1180 + 60, hash(i + 101) % 320 + 10);
            format!(r##"<circle cx="{x}" cy="{y}" r="{}" fill="#c9d1f2" opacity=".6"/>"##, 1 + i % 2 * 2)
        })
        .collect();
    format!(
        r##"<defs><linearGradient id="mg" x2="0" y2="1"><stop stop-color="#5877c8"/><stop offset=".55" stop-color="#223070"/><stop offset="1" stop-color="#0a1030"/></linearGradient>
<linearGradient id="fade" x1="0" x2="1300" y1="0" y2="0" gradientUnits="userSpaceOnUse"><stop stop-color="#000"/><stop offset=".08" stop-color="#fff"/><stop offset=".94" stop-color="#fff"/><stop offset="1" stop-color="#000"/></linearGradient>
<mask id="sides" maskUnits="userSpaceOnUse" x="0" y="0" width="1300" height="850"><rect width="1300" height="850" fill="url(#fade)"/></mask></defs>
<g mask="url(#sides)">{stars}
<path d="M0 850V800L{}L1240 84L1262 190L1300 260V850Z" fill="url(#mg)" stroke="#7f9be6" stroke-width="3" stroke-linejoin="round"/>
<path d="M{}L1240 84L1262 190L1300 260L1262 250L1232 296L1190 232L1150 300L1108 262L1070 330L1040 290Z" fill="#eaf4ff"/>
<path d="M0 850V830Q300 780 560 812T1300 760V850Z" fill="#0d1540"/></g>"##,
        way.join("L"),
        cap.join("L"),
    )
}

/// What the mountain is drawn for.
pub(super) struct Scene<'a> {
    pub level: u32,
    pub branch: Branch,
    pub dressed: &'a Dressed,
    pub moves: bool,
}

/// The mountain in `area` (units), its foot on the area's foot. Returns the
/// level of the camp clicked.
pub(super) fn show(ui: &mut egui::Ui, fit: Fit, area: Rect, scene: &Scene, climb: &mut Climb) -> Option<u32> {
    let scale = (area.width() / WIDE).min(area.height() / HIGH);
    let origin = pos2(area.center().x - WIDE * scale / 2.0, area.bottom() - HIGH * scale);
    // The mountain's own units to points.
    let map = Fit::new(fit.pos(origin.x, origin.y), fit.k * scale);
    let painter = ui.painter().clone();
    sprite::paint(&painter, "ranks-mountain", [0.0, 0.0, WIDE, HIGH], 0.0, map.rect(0.0, 0.0, WIDE, HIGH), Pose::default(), |_| rock());

    let flag = map.rect(1227.0, 13.0, 75.0, 75.0);
    sticker::paint_in(&painter, sticker::fitted(flag, Sticker::FlagCyan, 1.0), Sticker::FlagCyan, Pose::default());

    let (at, play) = climb.now(ui, scene.level, scene.moves);
    let point = |p: Pos2| map.pos(p.x, p.y);
    let way: Vec<Pos2> = (0..CAMPS).map(|i| point(camp(i))).collect();
    painter.extend(Shape::dashed_line(&way, Stroke::new(map.len(4.0).max(1.0), kit::look().line), map.len(4.0).max(1.5), map.len(12.0).max(3.0)));
    let mut walked: Vec<Pos2> = way[..=camp_of(at)].to_vec();
    walked.push(point(spot(at)));
    let mint = kit::pal::mint();
    for (wide, alpha) in [(22.0, 0.12), (14.0, 0.25), (7.0, 1.0)] {
        let color = mint.gamma_multiply(if alpha < 1.0 { alpha * kit::look().glow } else { 1.0 });
        painter.add(PathShape::line(walked.clone(), Stroke::new(map.len(wide), color)));
    }

    let reached = camp_of(scene.level as f32);
    let mut clicked = None;
    let mut told = None;
    for (i, &from) in ranks::STARTS.iter().enumerate() {
        let c = camp(i);
        let place = Rect::from_center_size(point(c), Vec2::splat(map.len(26.0)));
        let response = ui.interact(place, ui.scope_id().with(("camp", i)), Sense::click());
        let rank = scene.branch.rank(from);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{rank}, level {from}")));
        let pointed = response.hovered() || response.has_focus();
        let radius = map.len(9.0).max(3.0);
        let line = map.len(3.0).max(1.0);
        if i <= reached {
            painter.circle_filled(point(c), radius + map.len(5.0), mint.gamma_multiply(0.3 * kit::look().glow));
            painter.circle(point(c), radius, mint, Stroke::new(line, kit::look().ground));
        } else {
            painter.circle(point(c), radius, kit::look().ground, Stroke::new(line, kit::pal::muted()));
        }
        if pointed {
            painter.circle_stroke(point(c), radius + line, Stroke::new(line, kit::accent()));
            told = Some((i, rank, from));
        }
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            clicked = Some(from);
        }
    }

    // The buddy on the way, its feet on the line.
    let full = map.len(170.0).max(fit.len(120.0));
    let size = full * scene.dressed.relative_size();
    let mut foot = point(spot(at));
    // Not past the mountain's side, with an aura's rings.
    let (left, right) = (fit.pos(area.left(), 0.0).x + size * 0.5, fit.pos(area.right(), 0.0).x - size * 0.62);
    foot.x = foot.x.max(left).min(right);
    let time = buddy::alive(ui, scene.dressed, scene.moves);
    let pose = Pose { play, flip: at > 40.0, ..Pose::default() };
    art::paint_stage(&painter, scene.dressed, buddy::standing(scene.dressed, foot, size), full, pose, time);

    if let Some((i, rank, from)) = told {
        // Above the camp, or beside it near the top and the sides.
        let name = painter.layout_no_wrap(rank.to_owned(), fit.font(text_strong, 23.0), kit::pal::warm_white());
        let level = painter.layout_no_wrap(format!("Level {from}"), fit.font(text, 19.0), kit::pal::muted());
        let pad = fit.vec(16.0, 8.0);
        let card = vec2(name.size().x.max(level.size().x), name.size().y + level.size().y) + pad * 2.0;
        let c = point(camp(i));
        let min = if i > 14 { c + vec2(-card.x - map.len(30.0), -card.y / 2.0) } else { c - vec2(card.x / 2.0, card.y + map.len(24.0)) };
        let card = Rect::from_min_size(min, card);
        painter.rect_filled(card, fit.len(12.0), kit::look().ground);
        fit.card(&painter, card, 12.0, 1.5, kit::accent(), 0.0);
        let mut y = card.top() + pad.y;
        for galley in [name, level] {
            let tall = galley.size().y;
            painter.galley(pos2(card.center().x - galley.size().x / 2.0, y), galley, kit::pal::text());
            y += tall;
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_goes_up_through_every_camp() {
        for (i, &from) in ranks::STARTS.iter().enumerate() {
            assert_eq!(spot(from as f32), camp(i));
        }
        assert!((2..=50).all(|l| spot(l as f32).y < spot(l as f32 - 1.0).y));
    }
}
