//! What belongs to the buddy games: treats and the Snow Market's things (3D
//! stickers), Mr. Walrus, the cards' suits and Polar Pulse's
//! pieces. All original; line colours are the tokens'.

use banada_core::buddy::{Glow, Moment};
use eframe::egui::{vec2, Color32, Id, Painter, Pos2, Rect, Stroke, Vec2};

use crate::{
    buddy::{feet, paint_buddy, Dressed},
    sprite::{self, hex, Pose},
    sticker::{self, Sticker},
    tag_frame, wares, Item,
};

const GR: &str = "#070b1f";
const CY: &str = "#7ff0ff";
const CO: &str = "#ff8a7a";
const MI: &str = "#5ef2c2";
const AM: &str = "#ffb36b";
const VI: &str = "#b49cff";
const WW: &str = "#fff3e0";

/// A drawing in its own box, filled with the ground, with round line ends.
struct Drawing {
    key: &'static str,
    size: Vec2,
    /// The line's and the glow's colour.
    color: Color32,
    /// The line width in its own units.
    line: f32,
    svg: String,
}

impl Drawing {
    fn new(key: &'static str, size: Vec2, color: Color32, svg: impl Into<String>) -> Self {
        Drawing { key, size, color, line: 2.0, svg: svg.into() }
    }

    fn lines(&self) -> String {
        format!(
            r##"<g fill="{GR}" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">{}</g>"##,
            hex(self.color),
            self.line,
            self.svg
        )
    }

    /// As large as fits in `rect`, in its middle.
    fn paint(&self, painter: &Painter, rect: Rect, blur: f32, pose: Pose) {
        let k = (rect.width() / self.size.x).min(rect.height() / self.size.y);
        let rect = Rect::from_center_size(rect.center(), self.size * k);
        // The blur is part of the picture, so it's part of the key.
        let key = format!("{}~{blur}", self.key);
        sprite::paint(painter, &key, [0.0, 0.0, self.size.x, self.size.y], blur * 3.0 + 3.0, rect, pose, |f| {
            if blur > 0.0 { f.glow(blur, self.color, &self.lines()) } else { self.lines() }
        });
    }
}

// ---------------------------------------------------------------- Treats ---

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Food {
    Sardine,
    Salmon,
    Jelly,
}

/// `have`: lit, else as something there is none of.
pub fn paint_food(painter: &Painter, rect: Rect, what: Food, have: bool) {
    let what = match what {
        Food::Sardine => Sticker::Sardine,
        Food::Salmon => Sticker::Salmon,
        Food::Jelly => Sticker::Jelly,
    };
    paint_still(painter, rect, what, if have { 1.0 } else { 0.35 });
}

/// As large as fits in the middle of `rect`, `alpha` there.
fn paint_still(painter: &Painter, rect: Rect, what: Sticker, alpha: f32) {
    sticker::paint_in(painter, sticker::fitted(rect, what, 0.5), what, Pose { alpha, ..Pose::default() });
}

/// The money: a scallop.
pub fn paint_shell(painter: &Painter, rect: Rect) {
    sticker::paint(painter, rect, Sticker::Shell);
}

// ------------------------------------------------------- The Snow Market ---

/// The market's picture of what is drawn in lines. `None`: a sticker.
fn picture(item: Item) -> Option<Drawing> {
    let size = vec2(60.0, 44.0);
    Some(match item {
        Item::FloeColours => {
            let floes = [(3, 5, CY), (27, 14, MI), (3, 24, AM), (27, 33, VI)].map(|(x, y, c)| format!(r##"<path d="M{x} {y} h29 l-5 7 h-18 Z" stroke="{c}"/>"##));
            Drawing::new("floes", size, crate::pal::cyan(), floes.concat())
        }
        Item::CardBacks => Drawing::new(
            "card-backs",
            size,
            crate::pal::violet(),
            format!(r##"<g transform="rotate(-10 20 24)"><rect x="8" y="6" width="24" height="34"/></g><g transform="rotate(8 38 24)"><rect x="26" y="5" width="25" height="35"/><path d="M29 26 Q34 12 39 22 T48 16" fill="none" stroke="{MI}"/><path d="M29 33 Q35 19 40 29 T48 24" fill="none"/></g>"##),
        ),
        Item::RunTrail => Drawing::new(
            "run-trail",
            size,
            crate::pal::mint(),
            format!(r##"<path d="M3 36 Q16 36 22 26 T40 14" fill="none"/><path d="M3 41 Q19 42 26 32 T43 20" fill="none" stroke="{VI}"/><path d="M3 31 Q12 31 18 21 T36 8" fill="none" stroke="{CY}"/><circle cx="49" cy="13" r="6"/>"##),
        ),
        _ => return None,
    })
}

pub fn paint_item(painter: &Painter, rect: Rect, item: Item) {
    if item.is_frame() {
        tag_frame::paint_sample(painter, rect, item);
        return;
    }
    match wares::item(item) {
        Some(what) => paint_still(painter, rect.shrink(rect.height() * 0.04), what, 1.0),
        None => {
            if let Some(drawing) = picture(item) {
                drawing.paint(painter, rect, 5.0, Pose::default());
            }
        }
    }
}

// ------------------------------------------------------- Moment keepsakes ---

/// A moment's keepsake as the block that stands on a shelf, its foot on the
/// bottom of `rect`. The ice statue is `d` on its plinth.
pub fn paint_moment(painter: &Painter, rect: Rect, moment: Moment, d: &Dressed) {
    let what = match (moment, d.buddy.glow) {
        (Moment::Snowball, _) => Sticker::KeepSnowballs,
        (Moment::Stargazer, _) => Sticker::KeepSpyglass,
        (Moment::SnowAngel, Glow::Cyan) => Sticker::KeepPennantCyan,
        (Moment::SnowAngel, Glow::Mint) => Sticker::KeepPennantMint,
        (Moment::SnowAngel, Glow::Amber) => Sticker::KeepPennantAmber,
        (Moment::SnowAngel, Glow::Violet) => Sticker::KeepPennantViolet,
        (Moment::Sculptor, _) => Sticker::KeepPlinth,
    };
    let block = sticker::fitted(rect, what, 1.0);
    sticker::paint_in(painter, block, what, Pose::default());
    if moment != Moment::Sculptor {
        return;
    }
    // The middle of the plinth's top is this far up.
    let per_unit = block.width() / what.units().x;
    let top = sticker::join(block.max - vec2(block.width() / 2.0, (what.units().y - what.from_foot().y) * per_unit), per_unit, 0.0, 10.2);
    let statue = Dressed { hat: None, wear: None, ..*d };
    let size = block.height() * 0.66;
    let alpha = if crate::look().light { 0.8 } else { 0.6 };
    paint_buddy(painter, &statue, top + vec2(0.0, feet(size)), size, Pose { alpha, ..Pose::default() });
}

// -------------------------------------------------------- Mr. Walrus ---

/// The dealer's face.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Walrus {
    Calm,
    /// It deals cards.
    Dealing,
    /// It lost.
    Groaning,
    /// Somebody won, and not from it.
    Pleased,
    /// A blackjack across the table.
    Surprised,
    /// It won, and winks: no hard feelings.
    Winking,
    /// It thinks while it draws.
    Thinking,
}

/// Mr. Walrus's face, as large as fits in `rect`.
pub fn paint_walrus_face(painter: &Painter, rect: Rect, pose: Pose) {
    let side = rect.width().min(rect.height());
    crate::buddy3d::paint_villager_head(painter, crate::model_files::Villager::Walrus, Rect::from_center_size(rect.center(), Vec2::splat(side)), pose);
}

/// Nana Moss's head, as large as fits in `rect`.
pub fn paint_nana_face(painter: &Painter, rect: Rect) {
    let side = rect.width().min(rect.height());
    crate::buddy3d::paint_villager_head(painter, crate::model_files::Villager::NanaMoss, Rect::from_center_size(rect.center(), Vec2::splat(side)), Pose::default());
}

/// Nana Moss and Pip as they stand beside their counters: `t` seconds into
/// standing about, `scale` points to a unit of their model, on `foot`. Unless
/// `moves`, they stay at that moment.
pub fn paint_nana(painter: &Painter, t: f64, moves: bool, foot: Pos2, scale: f32) {
    crate::buddy3d::paint_villager(painter, crate::model_files::Villager::NanaMoss, "idle", t, moves, foot, scale, 0.0, Pose::default());
}

pub fn paint_pip(painter: &Painter, clip: &str, t: f64, moves: bool, foot: Pos2, scale: f32) {
    use crate::{buddy3d, model_files::Villager};
    let (clip, t) = if moves && buddy3d::villager_plays(Villager::Pip, clip, t) { (clip, t) } else { ("idle", t.max(0.0)) };
    buddy3d::paint_villager(painter, Villager::Pip, clip, t, moves, foot, scale, 0.0, Pose::default());
}

/// Ellie Mae, the keeper of Banada, standing on `foot` (about 24 units high,
/// `scale` points to a unit), `t` seconds into her move `clip`. Unless `moves`,
/// she stays at that moment.
#[allow(clippy::too_many_arguments)]
pub fn paint_keeper(painter: &Painter, clip: &str, t: f64, moves: bool, foot: Pos2, scale: f32, flip: bool) {
    crate::buddy3d::paint_villager(painter, crate::model_files::Villager::Ellie, clip, t, moves, foot, scale, 0.0, Pose { flip, ..Pose::default() });
}

/// Mr. Walrus at Igloo 21's full table: `t` seconds into his move `clip`
/// ("idle", "deal", "nod", "groan", "pleased"), `scale` points to a unit of his
/// model, his feet `under` units below `foot`. The table is painted over him.
/// Unless `moves`, he stays at that moment.
#[allow(clippy::too_many_arguments)]
pub fn paint_walrus_move(painter: &Painter, foot: Pos2, scale: f32, under: f32, clip: &str, t: f64, moves: bool) {
    crate::buddy3d::paint_villager(painter, crate::model_files::Villager::Walrus, clip, t, moves, foot, scale, under, Pose::default());
}

/// How high `paint_host`'s Mr. Walrus gets over his foot in any of his moves,
/// his border included, in units of `scale`. Words over him start above it.
pub const WALRUS_REACHES: f32 = 24.0;

/// Mr. Walrus on his own feet at `foot`, showing somebody round: `t` seconds
/// into his move `clip`, which plays once (then he stands, and fidgets).
/// Unless `moves`, he stands still.
pub fn paint_host(painter: &Painter, clip: &str, t: f64, moves: bool, foot: Pos2, scale: f32) {
    use crate::{buddy3d, model_files::Villager};
    let (clip, t) = if moves && buddy3d::villager_plays(Villager::Walrus, clip, t) { (clip, t) } else { ("idle", t.max(0.0)) };
    buddy3d::paint_villager(painter, Villager::Walrus, clip, t, moves, foot, scale, 0.0, Pose::default());
}

/// Hunter, the foreman, on `foot`, `t` seconds into "sit" or "blink".
/// Unless `moves`, he stays at that moment.
pub fn paint_foreman(painter: &Painter, clip: &str, t: f64, moves: bool, foot: Pos2, scale: f32) {
    crate::buddy3d::paint_villager(painter, crate::model_files::Villager::Hunter, clip, t, moves, foot, scale, 0.0, Pose::default());
}

/// Hunter's head, filling `rect`.
pub fn paint_hunter_face(painter: &Painter, rect: Rect) {
    crate::buddy3d::paint_villager_head(painter, crate::model_files::Villager::Hunter, rect, Pose::default());
}

/// And Pip's.
pub fn paint_pip_face(painter: &Painter, rect: Rect) {
    let side = rect.width().min(rect.height());
    crate::buddy3d::paint_villager_head(painter, crate::model_files::Villager::Pip, Rect::from_center_size(rect.center(), Vec2::splat(side)), Pose::default());
}

/// The Lucky Tusk: one walrus tusk in line style, `height` tall, its point
/// down and its middle above `foot`. The band at the root says it is a prize.
pub fn paint_tusk(painter: &Painter, foot: Pos2, height: f32) {
    let at = |x: f32, y: f32| foot + vec2((x - 0.36) * height * 0.9, (y - 1.0) * height);
    // Down the outer side to the point, and back up the inner one.
    let outline = [(0.08, 0.0), (0.05, 0.3), (0.13, 0.6), (0.32, 0.85), (0.72, 1.0), (0.55, 0.72), (0.48, 0.45), (0.50, 0.2), (0.52, 0.0), (0.08, 0.0)];
    let line = (height / 14.0).clamp(1.0, 2.0);
    crate::paint::neon_line(painter, outline.iter().map(|&(x, y)| at(x, y)).collect(), line, crate::pal::warm_white());
    painter.line_segment([at(0.06, 0.2), at(0.50, 0.2)], Stroke::new(line, crate::pal::amber()));
}

impl Walrus {
    /// What it does about it, one move after the other.
    fn acts(self) -> &'static [&'static str] {
        match self {
            Walrus::Calm | Walrus::Thinking => &[],
            Walrus::Dealing => &["deal"],
            Walrus::Groaning => &["groan", "count"],
            Walrus::Pleased => &["pleased", "count"],
            Walrus::Surprised => &["surprised", "nod"],
            Walrus::Winking => &["wink", "count"],
        }
    }

    /// The move it is in after `since` seconds, and how far. `None`: all done.
    fn acting(self, mut since: f64) -> Option<(&'static str, f64)> {
        let figure = crate::model_files::villager(crate::model_files::Villager::Walrus)?;
        for clip in self.acts() {
            let length = f64::from(figure.moves.length(clip)?);
            if since < length {
                return Some((clip, since.max(0.0)));
            }
            since -= length;
        }
        None
    }
}

/// Mr. Walrus behind its table, whose edge is `foot`'s height: what is under
/// the edge is hidden. It moves when `pose.play` says how late it is.
pub fn paint_walrus(painter: &Painter, foot: Pos2, width: f32, face: Walrus, pose: Pose) {
    // Without movement: the moment of the move that shows the face best.
    let (clip, still) = match face {
        Walrus::Calm => ("idle", 0.0),
        Walrus::Dealing => ("idle", 0.0),
        Walrus::Groaning => ("groan", 1.2),
        Walrus::Pleased => ("pleased", 0.7),
        Walrus::Surprised => ("surprised", 0.4),
        Walrus::Winking => ("wink", 0.5),
        Walrus::Thinking => ("think", 1.2),
    };
    let (clip, t) = match pose.play {
        None => (clip, still),
        Some((_, now)) => {
            let (face, since) = painter.ctx().data_mut(|d| {
                let held = d.get_temp_mut_or(Id::unique("walrus-face"), (face, now));
                // What it began, it finishes, unless something new happens.
                let done = held.0.acting(now - held.1).is_none();
                if now < held.1 || held.0 != face && (face != Walrus::Calm || done) {
                    *held = (face, now);
                }
                (held.0, now - held.1)
            });
            match face {
                Walrus::Thinking => ("think", since),
                _ => face.acting(since).unwrap_or(("idle", now)),
            }
        }
    };
    let painter = painter.with_clip_rect(painter.clip_rect().with_max_y(foot.y));
    crate::buddy3d::paint_villager(&painter, crate::model_files::Villager::Walrus, clip, t, pose.play.is_some(), foot, width * 0.045, 4.5, pose);
}

// ----------------------------------------------------------------- Cards ---

fn suit(suit: u8) -> Drawing {
    let size = vec2(24.0, 24.0);
    match suit {
        0 => Drawing::new("suit-snow", size, crate::pal::cyan(), r##"<path d="M12 2 V22 M3.3 7 L20.7 17 M3.3 17 L20.7 7 M9 3.5 L12 6.5 L15 3.5 M9 20.5 L12 17.5 L15 20.5" fill="none"/>"##),
        1 => Drawing::new("suit-fish", size, crate::pal::mint(), r##"<path d="M2 12 Q9 4 16 12 L22 7 V17 L16 12 Q9 20 2 12 Z"/><circle cx="6.5" cy="11.5" r="1" fill="#5ef2c2" stroke="none"/>"##),
        2 => Drawing::new("suit-moon", size, crate::pal::violet(), r##"<path d="M15 3 Q5 5 5 13 Q6 21 14 21.5 Q19 21 20.5 17 Q12 18 11.5 11 Q11.5 6 15 3 Z"/>"##),
        _ => Drawing::new("suit-star", size, crate::pal::amber(), r##"<path d="M12 2.5 L14.8 9 L21.8 9.6 L16.5 14.2 L18.1 21 L12 17.4 L5.9 21 L7.5 14.2 L2.2 9.6 L9.2 9 Z"/>"##),
    }
}

/// Snowflake, fish, moon, star.
pub fn suit_color(s: u8) -> Color32 {
    suit(s).color
}

pub fn paint_suit(painter: &Painter, rect: Rect, s: u8) {
    suit(s).paint(painter, rect, 0.0, Pose::default());
}

/// A card's shape, width by height.
pub const CARD: Vec2 = Vec2::new(84.0, 118.0);

fn card_back(aurora: bool) -> Drawing {
    if aurora {
        Drawing::new(
            "back-aurora",
            CARD,
            crate::pal::violet(),
            format!(
                r##"<rect x="1" y="1" width="82" height="116"/><g fill="none"><path d="M9 52 Q26 14 44 40 T75 26" stroke="{MI}"/><path d="M9 66 Q28 28 46 54 T75 40"/><path d="M9 80 Q30 44 48 68 T75 54" stroke="{CY}"/><path d="M9 106 L28 86 L40 97 L54 80 L75 106" stroke-width="1.5"/></g><g fill="{WW}" stroke="none"><circle cx="18" cy="18" r="1.3"/><circle cx="60" cy="13" r="1.3"/><circle cx="38" cy="22" r="1"/></g>"##
            ),
        )
    } else {
        Drawing::new(
            "back-igloo",
            CARD,
            crate::pal::violet(),
            r##"<rect x="1" y="1" width="82" height="116"/><rect x="8" y="8" width="68" height="102" stroke-width="1" opacity=".6"/><g fill="none"><path d="M20 72 A22 22 0 0 1 64 72 Z"/><path d="M46 72 V65 A5 5 0 0 1 56 65 V72"/><path d="M16 78 H68" stroke-width="1.2"/></g>"##,
        )
    }
}

/// A card's back: a small igloo, or with `aurora` the bought one.
pub fn paint_card_back(painter: &Painter, rect: Rect, aurora: bool, pose: Pose) {
    card_back(aurora).paint(painter, rect, 3.0, pose);
}

// ----------------------------------------------------------- Polar Pulse ---

/// The floe under the buddy; `foot` is the middle of its top.
pub fn paint_floe(painter: &Painter, foot: Pos2, width: f32, color: Color32, pose: Pose) {
    let k = width / 104.0;
    let rect = Rect::from_min_size(foot - vec2(52.0, 3.0) * k, vec2(104.0, 30.0) * k);
    let c = hex(color);
    sprite::paint(painter, &format!("floe{c}"), [0.0, 0.0, 104.0, 30.0], 16.0, rect, pose, |f| {
        let floe = format!(r##"<g fill="{GR}" stroke="{c}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"><path d="M3 3 H101 L90 17 L74 15 L62 27 L44 20 L28 25 L14 16 Z"/><path d="M22 9 H50 M60 9 H78 M40 14 H56" fill="none" stroke-width="1.3" opacity=".6"/></g>"##);
        f.glow(5.0, color, &floe)
    });
}

/// A pearl; `have` = already brought home once.
pub fn paint_pearl(painter: &Painter, at: Pos2, radius: f32, have: bool) {
    let color = if have { crate::pal::muted() } else { crate::pal::warm_white() };
    let c = hex(color);
    let rect = Rect::from_center_size(at, Vec2::splat(radius * 2.0));
    sprite::paint(painter, &format!("pearl{have}"), [0.0, 0.0, 24.0, 24.0], 15.0, rect, Pose::default(), |f| {
        let pearl = format!(r##"<circle cx="12" cy="12" r="10" fill="{GR}" stroke="{c}" stroke-width="2"/><path d="M7 11 Q8 7 12 6.5" fill="none" stroke="{c}" stroke-width="1.8" stroke-linecap="round"/>"##);
        if have { pearl } else { f.glow(4.0, color, &pearl) }
    });
}

/// The practice checkpoint: a coral lantern on a pole.
pub fn paint_checkpoint(painter: &Painter, foot: Pos2, height: f32) {
    let k = height / 64.0;
    let rect = Rect::from_min_size(foot - vec2(14.0, 64.0) * k, vec2(28.0, 64.0) * k);
    sprite::paint(painter, "checkpoint", [0.0, 0.0, 28.0, 64.0], 18.0, rect, Pose::default(), |f| {
        f.glow(6.0, crate::pal::coral_glow(), &format!(r##"<g fill="{GR}" stroke="{CO}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 30 V63 M8 63 H20" fill="none"/><path d="M8 8 Q14 0 20 8" fill="none"/><rect x="6" y="8" width="16" height="22"/><path d="M14 13 Q10 20 14 25 Q18 20 14 13"/></g>"##))
    });
}

/// Two paws over its eyes; `eyes` is the middle between them.
pub fn paint_paws(painter: &Painter, eyes: Pos2, width: f32, color: Color32) {
    let k = width / 60.0;
    let rect = Rect::from_center_size(eyes + vec2(0.0, 4.0) * k, vec2(60.0, 34.0) * k);
    let c = hex(color);
    sprite::paint(painter, &format!("paws{c}"), [0.0, 0.0, 60.0, 34.0], 8.0, rect, Pose::default(), |_| {
        format!(r##"<g fill="{GR}" stroke="{c}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M2 32 Q2 6 16 4 Q29 5 27 18 Q25 28 14 33"/><path d="M58 32 Q58 6 44 4 Q31 5 33 18 Q35 28 46 33"/><path d="M13 5 V13 M21 6 V13 M39 6 V13 M47 5 V13" fill="none" stroke-width="1.8"/></g>"##)
    });
}

/// The treat jar, `full` 0 to 1: the fuller, the more of its treats show.
pub fn paint_jar(painter: &Painter, rect: Rect, full: f32) {
    let rect = sticker::fitted(rect, Sticker::TreatJar, 0.5);
    sticker::paint_in(painter, rect, Sticker::TreatJar, Pose::default());
    let full = full.clamp(0.0, 1.0);
    if full > 0.0 {
        // The treats lie in the lower part of the full one.
        let top = rect.top() + rect.height() * (0.83 - 0.36 * full);
        let shown = painter.with_clip_rect(painter.clip_rect().intersect(rect.with_min_y(top)));
        sticker::paint_in(&shown, rect, Sticker::TreatJarFull, Pose::default());
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn all() -> Vec<Drawing> {
        let mut all: Vec<_> = Item::ALL.iter().filter_map(|i| picture(*i)).collect();
        all.extend([card_back(false), card_back(true)]);
        all.extend((0..4).map(suit));
        all
    }

    #[test]
    fn everything_draws() {
        let mut keys = std::collections::HashSet::new();
        for d in all() {
            assert!(keys.insert(d.key), "{} twice", d.key);
            let size = [d.size.x as u32, d.size.y as u32];
            let rgba = sprite::render([0.0, 0.0, d.size.x, d.size.y], &d.lines(), size).unwrap_or_else(|| panic!("{}: bad SVG", d.key));
            let lit = rgba.chunks(4).filter(|p| p[3] > 0).count();
            assert!(lit * 60 > rgba.len() / 4, "{}: {lit} pixels", d.key);
        }
    }

    #[test]
    fn everything_for_sale_has_one_picture() {
        for item in Item::ALL {
            let pictures = [wares::item(*item).is_some(), picture(*item).is_some(), item.is_frame()];
            assert_eq!(pictures.into_iter().filter(|p| *p).count(), 1, "{item:?}");
        }
    }
}

#[cfg(test)]
mod walrus_tests {
    use super::Walrus;

    #[test]
    fn mr_walrus_has_every_move_and_does_them_in_order() {
        for face in [Walrus::Dealing, Walrus::Groaning, Walrus::Pleased, Walrus::Surprised, Walrus::Winking] {
            let mut done: Vec<&str> = (0..2000).map_while(|n| face.acting(f64::from(n) / 100.0)).map(|(clip, _)| clip).collect();
            done.dedup();
            assert_eq!(done, face.acts(), "{face:?}");
        }
        assert_eq!(Walrus::Calm.acting(0.0), None);
    }
}
