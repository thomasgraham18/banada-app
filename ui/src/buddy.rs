//! Drawing the buddies and what belongs to them: the hatch's ice block, the
//! moods' props, the hats, the igloo they live beside and the Snow Run scene.
//! Props and scenery are the approved boards' SVG; hats and achievements are stickers.

use crate::sticker::Sticker;
use banada_core::{
    buddy::{Buddy, Card, Feat, Glow, Stage, Worn},
    ranks::Branch,
};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};

use crate::{
    aura::paint_glow,
    buddy3d,
    sprite::{self, hex, Play, Pose},
    Item,
};

// The boards' colours as SVG wants them (the same as the tokens).
const GROUND_HEX: &str = "#070b1f";
const CY: &str = "#7ff0ff";
const CO: &str = "#ff8a7a";
const MI: &str = "#5ef2c2";
const AM: &str = "#ffb36b";
const VI: &str = "#b49cff";
const WW: &str = "#fff3e0";

pub fn glow_color(glow: Glow) -> Color32 {
    match glow {
        Glow::Cyan => crate::pal::cyan(),
        Glow::Mint => crate::pal::mint(),
        Glow::Amber => crate::pal::amber(),
        Glow::Violet => crate::pal::violet(),
    }
}

/// Hats, earned by doing things. Never bought.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hat {
    Toque,
    Scarf,
    Goggles,
    Lantern,
    ChefHat,
    ExplorerCap,
    Visor,
}

impl Hat {
    pub const ALL: [Hat; 7] = [Hat::Toque, Hat::Scarf, Hat::Goggles, Hat::Lantern, Hat::ChefHat, Hat::ExplorerCap, Hat::Visor];

    pub fn label(self) -> &'static str {
        match self {
            Hat::Toque => "Toque",
            Hat::Scarf => "Scarf",
            Hat::Goggles => "Goggles",
            Hat::Lantern => "Lantern",
            Hat::ChefHat => "Chef hat",
            Hat::ExplorerCap => "Explorer cap",
            Hat::Visor => "Visor",
        }
    }

    /// The word used in files and in the lineup.
    pub fn word(self) -> &'static str {
        match self {
            Hat::Toque => "toque",
            Hat::Scarf => "scarf",
            Hat::Goggles => "goggles",
            Hat::Lantern => "lantern",
            Hat::ChefHat => "chef_hat",
            Hat::ExplorerCap => "explorer_cap",
            Hat::Visor => "visor",
        }
    }

    /// The achievement it comes with.
    pub fn feat(self) -> Feat {
        match self {
            Hat::Toque => Feat::Unpacked,
            Hat::Scarf => Feat::FullIgloo,
            Hat::Goggles => Feat::IceLegs,
            Hat::Lantern => Feat::NightWatch,
            Hat::ChefHat => Feat::OpenDoor,
            Hat::ExplorerCap => Feat::OutVisiting,
            Hat::Visor => Feat::CardShark,
        }
    }

    /// The hat an achievement comes with.
    pub fn of(feat: Feat) -> Option<Hat> {
        Hat::ALL.into_iter().find(|h| h.feat() == feat)
    }

    /// What it takes, as on the board.
    pub fn how(self) -> &'static str {
        self.feat().how()
    }

    /// How to win it, as a thing to do, in a line.
    pub fn todo(self) -> &'static str {
        match self {
            Hat::Toque => "Install a pack",
            Hat::Scarf => "Play with three friends",
            Hat::Goggles => "Slide 1,000 m",
            Hat::Lantern => "Come by when the server is off",
            Hat::ChefHat => "Have 5 friends over",
            Hat::ExplorerCap => "Visit 5 friends",
            Hat::Visor => "Beat 3 friends at Hold'em",
        }
    }

    fn sticker(self) -> Sticker {
        match self {
            Hat::Toque => Sticker::HatToque,
            Hat::Scarf => Sticker::HatScarf,
            Hat::Goggles => Sticker::HatGoggles,
            Hat::Lantern => Sticker::HatLantern,
            Hat::ChefHat => Sticker::HatChef,
            Hat::ExplorerCap => Sticker::HatExplorer,
            Hat::Visor => Sticker::HatVisor,
        }
    }
}

/// A buddy as it looks today.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Dressed {
    pub buddy: Buddy,
    pub stage: Stage,
    pub hat: Option<Hat>,
    /// Something bought at the Snow Market. Friends don't see it.
    pub wear: Option<Item>,
    /// Starborn: drawn as its own constellation, an elder's size.
    pub night: bool,
    /// The crown of the hands of the day. No hat: it can't be put on, and
    /// only Home and the board show it.
    pub crown: bool,
    /// With `crown`: it is Game Night's, with a star on top.
    pub star: bool,
    /// Drawn as the alien, whatever its animal (`banada_core::buddy::Worn`).
    pub alien: bool,
    /// Painted in one of the other three ways (1 to 3), as an elder; 0: none.
    pub look: u8,
    /// A branch worn instead of its animal's; `branch()` says which it has.
    pub worn_branch: Option<Branch>,
}

impl Dressed {
    /// Grown up, no hat: how it is shown on the drop.
    pub fn plain(buddy: Buddy) -> Self {
        Dressed { buddy, stage: Stage::Grown, hat: None, wear: None, night: false, crown: false, star: false, alien: false, look: 0, worn_branch: None }
    }

    /// A friend's, from the lineup.
    pub fn from_card(card: &Card) -> Self {
        let stage = card.stage();
        // A hat from a newer Banada is left off.
        let hat = card.hat.as_deref().and_then(|h| Hat::ALL.into_iter().find(|hat| hat.word() == h));
        Dressed { hat: hat.filter(|_| stage > Stage::Hatchling), stage, night: card.night.is_some(), ..Dressed::plain(card.buddy) }.worn(card.worn)
    }

    /// With what the owner put on it for show.
    pub fn worn(self, worn: Option<Worn>) -> Self {
        let Some(worn) = worn else { return self };
        Dressed { alien: worn.alien, look: worn.look, worn_branch: worn.branch, night: self.night || worn.look > 0, ..self }
    }

    /// Its size next to a grown one (the "Growing up" board: 56, 84, 116, 132).
    pub fn relative_size(&self) -> f32 {
        // How its species compares with the others at that age, softened: a
        // megalodon is big, but still fits beside a puffin.
        let (age, usual) = match if self.night { Stage::Elder } else { self.stage } {
            // A touch bigger than the board's 56, to stay readable on Home.
            Stage::Hatchling => (0.58, 1.0),
            Stage::Fledgling => (84.0 / 116.0, 1.1),
            Stage::Grown => (1.0, 1.25),
            Stage::Elder => (132.0 / 116.0, 1.45),
        };
        age * (buddy3d::size(self) / usual).sqrt()
    }

    /// The branch it serves in, as shown.
    pub fn branch(&self) -> Branch {
        self.worn_branch.unwrap_or_else(|| Branch::of(self.buddy.species))
    }

    /// What people read for its animal.
    pub fn animal(&self) -> &'static str {
        if self.alien { "Alien" } else { self.buddy.species.label() }
    }

    /// What its age at `stage` is called: "Owlet", "Grown fox".
    pub fn stage_name(&self, stage: Stage) -> &'static str {
        match stage {
            _ if !self.alien => stage.name(self.buddy.species),
            Stage::Hatchling => "Little alien",
            Stage::Fledgling => "Young alien",
            Stage::Grown => "Grown alien",
            Stage::Elder => "Elder alien",
        }
    }

    /// What people read for its age: "Grown fox", "Elder fox", "Starborn fox".
    pub fn age_name(&self) -> String {
        // A special skin is a secret: it never names itself.
        if self.night && self.look == 0 {
            self.stage_name(Stage::Elder).replacen("Elder", "Starborn", 1)
        } else {
            self.stage_name(self.stage).to_owned()
        }
    }
}

/// Where its eyes are on the drawing (0 to 1), and how far they reach.
pub fn eyes(d: &Dressed) -> (Vec2, f32) {
    let [x, y] = buddy3d::spot(d, "at_eyes").unwrap_or([0.5, 0.4]);
    (vec2(x, y), 0.34)
}

/// Only one of these two fits: they sit in the same place.
pub fn same_spot(hat: Hat, item: Item) -> bool {
    matches!(
        (hat, item),
        (Hat::Scarf, Item::AuroraScarf | Item::BowTie)
            | (Hat::Goggles, Item::SnowShades)
            | (Hat::Visor, Item::SnowShades | Item::Earmuffs)
            | (Hat::Toque | Hat::ChefHat | Hat::ExplorerCap, Item::Earmuffs)
    )
}

/// A little star: its middle, reach, and where its line goes.
type Star = (f32, f32, f32, Option<[f32; 4]>);

/// Half of the little stars around a Starborn buddy (two halves, so they can
/// twinkle in turn), each with its faint line towards it.
fn stars(half: usize) -> String {
    const STARS: [[Star; 3]; 2] = [
        [(8.0, 34.0, 6.5, Some([16.0, 37.0, 32.0, 44.0])), (115.0, 72.0, 3.8, Some([108.0, 72.0, 94.0, 72.0])), (103.0, 110.0, 2.8, None)],
        [(111.0, 26.0, 5.8, Some([104.0, 30.0, 90.0, 37.0])), (-1.0, 66.0, 3.8, Some([5.0, 67.0, 17.0, 68.0])), (17.0, 110.0, 2.0, None)],
    ];
    let light = hex(crate::pal::warm_white());
    STARS[half]
        .iter()
        .map(|&(x, y, r, line)| {
            let line = line.map_or_else(String::new, |[a, b, c, d]| {
                format!(r#"<path d="M{a} {b} L{c} {d}" fill="none" stroke="{light}" stroke-width="0.9" stroke-linecap="round" opacity=".32"/>"#)
            });
            let (l, t, right, under) = (x - r, y - r, x + r, y + r);
            format!(r#"{line}<path d="M{x} {t} Q{x} {y} {right} {y} Q{x} {y} {x} {under} Q{x} {y} {l} {y} Q{x} {y} {x} {t} Z" fill="{light}"/>"#)
        })
        .collect()
}

/// The one ribbon of northern light above its head.
fn ribbon() -> String {
    let line = |down: f32, color: Color32, opacity: f32| {
        format!(
            r#"<path transform="translate(0 {down})" d="M-4 6 C14 -10 34 -12 56 -2 S96 8 124 -16" fill="none" stroke="{}" stroke-width="1.8" stroke-linecap="round" opacity="{opacity}"/>"#,
            hex(color)
        )
    };
    format!("{}{}", line(0.0, crate::pal::mint(), 0.6), line(8.0, crate::pal::violet(), 0.45))
}

/// What goes around a Starborn buddy, behind it. `time` makes the stars
/// twinkle, very slowly; `alpha` fades all of it, and `sweep` (0 to 1) is how
/// far across the ribbon has come.
fn paint_around(painter: &Painter, rect: Rect, pose: Pose, time: Option<f64>, alpha: f32, sweep: f32) {
    let view = [0.0, 0.0, 120.0, 120.0];
    let pad = rect.width() * 0.3;
    let around = Pose { flip: false, alpha: pose.alpha * alpha, ..pose };
    if sweep > 0.0 {
        let outer = rect.expand(pad);
        let shown = painter.with_clip_rect(outer.with_max_x(outer.left() + outer.width() * sweep.min(1.0)).intersect(painter.clip_rect()));
        sprite::paint(&shown, "night-ribbon", view, pad, rect, around, |f| f.glow(3.0, crate::pal::mint(), &ribbon()));
    }
    for (half, key) in ["night-stars-0", "night-stars-1"].into_iter().enumerate() {
        let light = time.map_or(1.0, |t| 0.78 + 0.22 * ((t * 0.9) as f32 + half as f32 * std::f32::consts::PI).sin());
        let pose = Pose { alpha: around.alpha * light, ..around };
        sprite::paint(painter, key, view, pad, rect, pose, |f| f.glow(3.0, crate::pal::warm_white(), &stars(half)));
    }
}

/// Draw the buddy `size` points square, standing on `foot` (the middle of
/// its bottom edge), or a little smaller where it reaches out of that with its
/// antlers or hat. Without its aura, see `paint_stage`.
pub fn paint_buddy(painter: &Painter, d: &Dressed, foot: Pos2, size: f32, pose: Pose) {
    let ground = foot - vec2(0.0, feet(size));
    let size = size * (0.92 / buddy3d::tall(d)).min(1.0);
    let foot = ground + vec2(0.0, feet(size));
    if d.night {
        paint_around(painter, square(foot, size), pose, None, 1.0, 1.0);
    }
    paint_body(painter, d, foot, size, pose, None);
}

fn square(foot: Pos2, size: f32) -> Rect {
    Rect::from_min_size(pos2(foot.x - size / 2.0, foot.y - size), Vec2::splat(size))
}

fn paint_body(painter: &Painter, d: &Dressed, foot: Pos2, size: f32, pose: Pose, aura: Option<Option<f64>>) {
    let rect = square(foot, size);
    if !buddy3d::paint(painter, d, rect, pose, aura) {
        paint_ice(painter, rect.shrink(size * 0.1), 0, pose);
    }
}

/// How far above its drawing's bottom edge its feet are, for a buddy of
/// `size`.
pub fn feet(size: f32) -> f32 {
    size * (1.0 - buddy3d::FEET)
}

/// The buddy in its aura (an elder's is brighter). `size` is a grown one's; younger ones come out smaller. `time` moves
/// the aura, `None` keeps it still.
pub fn paint_stage(painter: &Painter, d: &Dressed, foot: Pos2, size: f32, pose: Pose, time: Option<f64>) {
    let own = size * d.relative_size();
    if let Some(aura) = &d.buddy.aura {
        paint_glow(painter, aura, foot, own, pose.alpha, d.stage == Stage::Elder || d.night);
    }
    if d.night {
        paint_around(painter, square(foot, own), pose, time, 1.0, 1.0);
    }
    // Where its picture moves, it breathes.
    let play = pose.play.or(time.map(|t| (Play::Idle, t)));
    paint_body(painter, d, foot, own, Pose { play, ..pose }, Some(time));
}

/// The change into a Starborn, `t` from 0 to 1: the solid line fades while
/// the dots and stars come in, then the ribbon sweeps across once. `size` as
/// for `paint_stage`.
pub fn paint_reveal(painter: &Painter, d: &Dressed, foot: Pos2, size: f32, pose: Pose, time: Option<f64>, t: f32) {
    let after = Dressed { night: true, ..*d };
    let own = size * after.relative_size();
    if let Some(aura) = &d.buddy.aura {
        paint_glow(painter, aura, foot, own, pose.alpha, true);
    }
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let fade = ease((t - 0.08) / 0.5);
    paint_around(painter, square(foot, own), pose, time, fade, ease((t - 0.45) / 0.45));
    let before = Dressed { night: false, ..*d };
    paint_body(painter, &before, foot, own, Pose { alpha: pose.alpha * (1.0 - fade), ..pose }, Some(time));
    paint_body(painter, &after, foot, own, Pose { alpha: pose.alpha * fade, ..pose }, Some(time));
}

/// The hatch's ice block after `taps` taps (0 to 3): it cracks further and
/// glows warmer each time. What is inside doesn't show: draw it with a `pose`
/// that lets it through.
pub fn paint_ice(painter: &Painter, rect: Rect, taps: u8, pose: Pose) {
    let taps = taps.min(3);
    let color = crate::pal::cyan().lerp_to_gamma(crate::pal::amber(), f32::from(taps) / 3.0);
    paint_warmth(painter, rect.expand(rect.width() * 0.2), color, 0.28 + 0.14 * f32::from(taps), pose.alpha);
    let what = [Sticker::IceBlock0, Sticker::IceBlock1, Sticker::IceBlock2][usize::from(taps.min(2))];
    crate::sticker::paint_in(painter, crate::sticker::fitted(rect.shrink(rect.width() * 0.04), what, 0.5), what, pose);
}

/// A soft round glow filling `rect`, `strength` at its middle. None on a
/// ground that shows no light.
pub(crate) fn paint_warmth(painter: &Painter, rect: Rect, color: Color32, strength: f32, alpha: f32) {
    if crate::look().glow <= 0.0 {
        return;
    }
    let c = hex(color);
    let strength = (strength * 100.0).round() / 100.0;
    sprite::paint(painter, &format!("warmth{c}{strength}"), [0.0, 0.0, 100.0, 100.0], 2.0, rect, Pose { alpha, ..Pose::default() }, |_| {
        format!(r##"<radialGradient id="g"><stop offset="0" stop-color="{c}" stop-opacity="{strength}"/><stop offset=".55" stop-color="{c}" stop-opacity="{}"/><stop offset="1" stop-color="{c}" stop-opacity="0"/></radialGradient><circle cx="50" cy="50" r="50" fill="url(#g)"/>"##, strength * 0.55)
    });
}

/// The rays and ring around the drop (300 x 300), `lit` 0 to 1.
pub fn paint_rays(painter: &Painter, rect: Rect, color: Color32, lit: f32) {
    let c = hex(color);
    sprite::paint(painter, &format!("rays{c}"), [0.0, 0.0, 300.0, 300.0], 2.0, rect, Pose { alpha: lit, ..Pose::default() }, |_| {
        let rays: String = (0..12)
            .map(|a| {
                let (s, k) = (a as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
                let at = |r: f32| format!("{:.0} {:.0}", 150.0 + r * k, 150.0 + r * s);
                format!(r#"<path d="M{} L{}"/>"#, at(118.0), at(140.0))
            })
            .collect();
        format!(r##"<g fill="none" stroke="{c}" stroke-width="2" stroke-linecap="round" opacity=".55">{rays}</g><circle cx="150" cy="150" r="104" fill="none" stroke="{c}" stroke-width="1" opacity=".35"/>"##)
    });
}

/// The box of Home's Sleepy Bear (404 x 190, from -12) and its ground.
const BEAR_VIEW: [f32; 4] = [-12.0, 0.0, 404.0, 190.0];
pub(crate) const BEAR_CX: f32 = 190.0;
pub(crate) const BEAR_GROUND: f32 = 183.0;

/// The player's igloo, a Sleepy Bear, on its violet ground line (404 x 190):
/// round ears, a snow cap, and the door in the middle as its muzzle. Awake
/// while a friend is here.
pub fn paint_igloo(painter: &Painter, rect: Rect, awake: bool) {
    let k = rect.width() / BEAR_VIEW[2];
    let at = |x: f32, y: f32| rect.min + vec2(x - BEAR_VIEW[0], y) * k;
    crate::paint::neon_line(painter, vec![at(-10.0, BEAR_GROUND), at(390.0, BEAR_GROUND)], 3.0 * k, crate::pal::violet());
    // The drifts at its foot lie over the line. `igloo_art` hangs its lights
    // on the outline this gives.
    let what = if awake { Sticker::IglooAwake } else { Sticker::IglooAsleep };
    let place = Rect::from_min_max(at(BEAR_CX - 154.0, BEAR_GROUND - 260.0), at(BEAR_CX + 154.0, BEAR_GROUND + 9.0));
    crate::sticker::paint_in(painter, crate::sticker::fitted(place, what, 1.0), what, Pose::default());
}

/// The box of `paint_igloo` around an igloo whose sticker was drawn in
/// `picture`: what hangs on the dome is placed by it.
pub fn igloo_box(picture: Rect) -> Rect {
    let what = Sticker::IglooAwake.size();
    let (wide, high) = (308.0, 269.0);
    // How many of the box's units the picture was wide.
    let across = what.x * (wide / what.x).min(high / what.y);
    let k = picture.width() / across;
    let min = picture.center_bottom() - vec2(BEAR_CX - BEAR_VIEW[0], BEAR_GROUND + 9.0) * k;
    Rect::from_min_size(min, vec2(BEAR_VIEW[2], BEAR_VIEW[3]) * k)
}

/// The igloo at the end of a Night of Polar Pulse, in lines as everything
/// there is (the box of `paint_igloo`).
pub fn paint_run_igloo(painter: &Painter, rect: Rect) {
    let ground = hex(crate::look().ground);
    sprite::paint(painter, &format!("run-igloo{ground}"), BEAR_VIEW, 26.0, rect, Pose::default(), |f| neon(f.unit, &bear(&ground)));
}

/// The sleeping bear's "Z z", over its right ear. `rect` as for `paint_igloo`.
pub fn paint_snooze(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "bear-snooze", BEAR_VIEW, 26.0, rect, Pose::default(), |f| {
        neon(f.unit, &format!(r##"<path d="M348 6 h22 l-22 22 h22 M376 38 h14 l-14 14 h14" fill="none" stroke="{MI}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>"##))
    });
}

/// The aurora that comes out while friends are here (640 x 70).
pub fn paint_aurora(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "home-aurora", [0.0, 0.0, 640.0, 70.0], 16.0, rect, Pose::default(), |f| {
        neon(f.unit, &format!(r##"<g fill="none" stroke="{MI}" stroke-linecap="round"><path d="M40 37 C115 9 175 54 265 29 S430 4 595 39" stroke-width="2.4" opacity=".85"/><path d="M85 53 C160 31 220 64 302 45 S445 27 550 55" stroke-width="1.6" opacity=".45"/></g>"##))
    });
}

/// A friend's little igloo (84 x 44, standing on the bottom edge), its door
/// in their buddy's glow.
pub fn paint_little_igloo(painter: &Painter, rect: Rect, door: Color32) {
    let what = match Glow::ALL.iter().find(|g| glow_color(**g) == door) {
        Some(Glow::Cyan) => Sticker::LittleCyan,
        Some(Glow::Amber) => Sticker::LittleAmber,
        Some(Glow::Violet) => Sticker::LittleViolet,
        _ => Sticker::LittleMint,
    };
    let (foot, per_unit) = little_igloo_foot(rect);
    crate::sticker::place(painter, foot, per_unit, what, Pose::default());
}

/// Where the little igloo over `rect` stands, and how long one of its model
/// units is: what sits on it is placed by these.
pub(crate) fn little_igloo_foot(rect: Rect) -> (Pos2, f32) {
    let what = Sticker::LittleCyan;
    let k = rect.height() / 44.0;
    let per_unit = 82.0 * k / what.units().x;
    // Its drifts lie a little over the ground.
    let bottom = rect.bottom() + 3.0 * k;
    let foot = pos2(rect.center().x, bottom) - vec2((0.5 - what.foot().x) * 82.0 * k, (1.0 - what.foot().y) * what.units().y * per_unit);
    (foot, per_unit)
}

/// Each line with a glow of its own colour around it (one blur of the whole
/// drawing, laid under it).
pub(crate) fn neon(unit: f32, inner: &str) -> String {
    if crate::look().glow <= 0.0 {
        return inner.to_owned();
    }
    format!(
        r##"<filter id="neon" filterUnits="userSpaceOnUse" x="-60" y="-60" width="760" height="320" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="{}" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter><g filter="url(#neon)">{inner}</g>"##,
        3.5 * unit
    )
}

/// The bear igloo in lines, its eyes open. Sizes are the approved drawing's,
/// for a dome of radius 172, scaled.
fn bear(ground: &str) -> String {
    let (cx, g, r) = (BEAR_CX, BEAR_GROUND, 156.0_f32);
    let k = r / 172.0;
    let x = |v: f32| cx + v * k;
    let y = |v: f32| g - v * k;
    // Half the dome's width at this height above the ground.
    let half = |h: f32| (r * r - h * h).max(0.0).sqrt();

    // Bricks on the upper part only, above the eyes.
    let rows = [94.0 * k, 134.0 * k];
    let mut bricks = String::new();
    for h in rows {
        let w = half(h) - 1.0;
        bricks.push_str(&format!("M{} {} H{} ", cx - w, g - h, cx + w));
    }
    for (bottom, top, step, shift) in [(rows[0], rows[1], 61.0 * k, 0.5), (rows[1], r, 56.0 * k, 0.0)] {
        let w = half(bottom) - 1.0;
        let mut at = -(w / step).floor() * step - shift * step;
        while at < w {
            let top = top.min(half(at.abs()) - 1.0);
            if at.abs() < w - 8.0 && top > bottom + 4.0 {
                bricks.push_str(&format!("M{} {} V{} ", cx + at, g - bottom, g - top));
            }
            at += step;
        }
    }

    let ears = format!(
        "M{} {} A{e} {e} 0 1 1 {} {} M{} {} A{e} {e} 0 1 1 {} {}",
        x(-150.0), y(118.0), x(-82.0), y(170.0), x(82.0), y(170.0), x(150.0), y(118.0),
        e = 44.0 * k
    );
    let cap: String = [
        ('M', vec![(-78.0, 150.0)]),
        ('C', vec![(-50.0, 178.0), (50.0, 178.0), (78.0, 150.0)]),
        ('C', vec![(62.0, 136.0), (48.0, 150.0), (34.0, 138.0)]),
        ('C', vec![(18.0, 150.0), (6.0, 134.0), (-8.0, 142.0)]),
        ('C', vec![(-24.0, 130.0), (-40.0, 150.0), (-54.0, 138.0)]),
        ('C', vec![(-64.0, 148.0), (-70.0, 142.0), (-78.0, 150.0)]),
    ]
    .into_iter()
    .map(|(command, points)| {
        let points: String = points.iter().map(|(a, b)| format!("{} {} ", x(*a), y(*b))).collect();
        format!("{command}{points}")
    })
    .collect();
    let eyes = [-68.0, 68.0].map(|a| format!(r##"<circle cx="{}" cy="{}" r="{}" fill="{WW}"/>"##, x(a), y(80.0), 7.0 * k)).concat();
    let (left, right, spring, arch) = (x(-52.0), x(52.0), y(30.0), 52.0 * k);
    format!(
        r##"<g stroke-linecap="round" stroke-linejoin="round"><path d="{ears}" fill="none" stroke="{CY}" stroke-width="3"/><path d="M{dl} {g} A{r} {r} 0 0 1 {dr} {g} Z" fill="{ground}"/><path d="{bricks}" fill="none" stroke="{CY}" stroke-width="1.4" opacity=".5"/><path d="M{dl} {g} A{r} {r} 0 0 1 {dr} {g}" fill="none" stroke="{CY}" stroke-width="3"/><path d="{cap}Z" fill="{WW}" fill-opacity=".12" stroke="{WW}" stroke-width="2.4"/>{eyes}<path d="M{left} {g} V{spring} A{arch} {arch} 0 0 1 {right} {spring} V{g}" fill="{ground}" stroke="{WW}" stroke-width="2.6"/><ellipse cx="{cx}" cy="{ny}" rx="{nx}" ry="{nh}" fill="{CO}"/><path d="M{cx} {m0} V{m1} M{s0} {s} Q{cx} {sq} {s1} {s}" fill="none" stroke="{WW}" stroke-width="2.2"/><path d="M-10 {line} H390" stroke="{VI}" stroke-width="3"/></g>"##,
        dl = cx - r,
        dr = cx + r,
        ny = y(50.0),
        nx = 17.0 * k,
        nh = 12.0 * k,
        m0 = y(38.0),
        m1 = y(26.0),
        s0 = x(-14.0),
        s1 = x(14.0),
        s = y(22.0),
        sq = y(8.0),
        line = g,
    )
}

/// The parcel it carries while an update waits (40 x 40): solid, like the
/// stickers it stands among, so it reads as a box and not as a missing picture.
pub fn paint_parcel(painter: &Painter, rect: Rect) {
    const BOX: &str = "M4 14 H36 V20 H34 V36 H6 V20 H4 Z";
    const BOW: &str = "M20 14 C14 3 6 4 8 9 C9 13 15 14 20 14 C25 14 31 13 32 9 C34 4 26 3 20 14 Z";
    sprite::paint(painter, "parcel", [0.0, 0.0, 40.0, 40.0], 16.0, rect, Pose::default(), |f| {
        let edge = f.glow(4.0, crate::pal::amber(), &format!(r##"<g stroke="{AM}" stroke-width="6" stroke-linejoin="round" fill="{AM}"><path d="{BOX}"/><path d="{BOW}"/></g>"##));
        format!(r##"{edge}<g stroke="{GROUND_HEX}" stroke-width="1.6" stroke-linejoin="round"><rect x="6" y="19" width="28" height="17" fill="#c98a54"/><rect x="4" y="14" width="32" height="6" fill="#e3ab74"/><path d="M17 14 H23 V36 H17 Z" fill="{CO}"/><path d="{BOW}" fill="{CO}"/></g>"##)
    });
}

/// The wrapped parcel by the door on Home, for Banada Wrapped.
pub fn paint_gift(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "gift", [0.0, 0.0, 60.0, 60.0], 20.0, rect, Pose::default(), |f| {
        f.glow(5.0, crate::pal::coral(), &format!(r##"<g fill="{GROUND_HEX}" stroke="{CO}" stroke-width="2.2" stroke-linejoin="round"><rect x="7" y="20" width="46" height="36"/><path d="M30 20 V56 M7 36 H53"/><path d="M30 20 Q17 2 11 14 Q15 22 30 20 Q45 22 49 14 Q43 2 30 20"/></g>"##))
    });
}

/// The round "Founding friend, winter 2026" stamp, the same for everyone.
pub fn paint_stamp(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "founding", [0.0, 0.0, 170.0, 170.0], 14.0, rect, Pose::default(), |f| {
        f.glow(4.0, crate::pal::amber(), &format!(r##"<g fill="none" stroke="{AM}" stroke-width="2"><circle cx="85" cy="85" r="78"/><circle cx="85" cy="85" r="49" stroke-dasharray="3 5"/><path d="M61 101 Q61 62 85 62 Q109 62 109 101 Z M78 101 V91 Q78 84 85 84 Q92 84 92 91 V101 M55 101 H115"/></g><path id="top" d="M22 85 A63 63 0 0 1 148 85" fill="none"/><path id="bottom" d="M13 85 A72 72 0 0 0 157 85" fill="none"/><g font-family="DM Mono" font-size="12" letter-spacing="2.5" fill="{AM}" text-anchor="middle"><text><textPath href="#top" startOffset="50%">FOUNDING FRIEND</textPath></text><text><textPath href="#bottom" startOffset="50%">WINTER 2026</textPath></text></g>"##))
    });
}

/// The lantern it holds while the server sleeps (34 x 48).
pub fn paint_lantern(painter: &Painter, rect: Rect) {
    sprite::paint(painter, "lantern", [0.0, 0.0, 34.0, 48.0], 24.0, rect, Pose::default(), |f| {
        f.glow(8.0, crate::pal::amber(), &format!(r##"<g fill="none" stroke="{AM}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 14 Q17 0 25 14"/><rect x="7" y="14" width="20" height="26"/><path d="M17 22 Q12 30 17 34 Q22 30 17 22"/><path d="M5 40 H29"/></g>"##))
    });
}

/// A music note `tall` points high around `at`: one, or (`pair`) two tied together.
pub fn paint_note(painter: &Painter, at: Pos2, tall: f32, pair: bool, color: Color32, pose: Pose) {
    let (w, lines) = if pair {
        (34.0, r##"<ellipse cx="8" cy="26" rx="5" ry="3.8" transform="rotate(-20 8 26)"/><ellipse cx="25" cy="23" rx="5" ry="3.8" transform="rotate(-20 25 23)"/><path d="M12.7 24.5 V7 L29.7 4 V21.5 M12.7 12 L29.7 9" fill="none"/>"##)
    } else {
        (24.0, r##"<ellipse cx="8" cy="26" rx="5" ry="3.8" transform="rotate(-20 8 26)"/><path d="M12.7 24.5 V3 Q13.5 9 18 11 Q21 13 18.5 18" fill="none"/>"##)
    };
    let rect = Rect::from_center_size(at, vec2(w, 32.0) * tall / 32.0);
    let c = hex(color);
    sprite::paint(painter, &format!("note{pair}{c}"), [0.0, 0.0, w, 32.0], 13.0, rect, pose, |f| {
        let width = 1.8 * f.unit;
        f.glow(4.0, color, &format!(r##"<g fill="{GROUND_HEX}" stroke="{c}" stroke-width="{width:.2}" stroke-linecap="round" stroke-linejoin="round">{lines}</g>"##))
    });
}

/// A hat on its own, for the list of hats; dim until earned.
pub fn paint_hat(painter: &Painter, rect: Rect, hat: Hat, earned: bool) {
    let what = hat.sticker();
    let pose = Pose { alpha: if earned { 1.0 } else { 0.35 }, ..Pose::default() };
    let rect = rect.shrink2(rect.size() * 0.06);
    crate::sticker::paint_in(painter, crate::sticker::fitted(rect, what, 0.5), what, pose);
}

/// Only its shape: a hat still to be won.
pub fn paint_hat_shape(painter: &Painter, rect: Rect, hat: Hat, color: Color32) {
    let what = hat.sticker();
    let rect = rect.shrink2(rect.size() * 0.06);
    crate::sticker::paint_shape(painter, crate::sticker::fitted(rect, what, 0.5), what, color);
}

/// Each achievement's picture, as the Collection's drawing has them.
fn feat_sticker(feat: Feat) -> Sticker {
    match feat {
        Feat::Unpacked => Sticker::Hut,
        Feat::IceLegs => Sticker::SnowRun,
        Feat::Marathon => Sticker::Bell,
        Feat::GoneFishing => Sticker::Salmon,
        Feat::Regular => Sticker::FlagAmber,
        Feat::ParcelService => Sticker::PlaceDepot,
        Feat::OpenDoor => Sticker::HatChef,
        Feat::FullIgloo => Sticker::IglooAwake,
        Feat::Wardrobe => Sticker::HatToque,
        Feat::Furniture => Sticker::DeckChair,
        Feat::Avalanche => Sticker::GreatSpruce,
        Feat::OutVisiting => Sticker::Mailbox,
        Feat::Handy => Sticker::Spyglass,
        Feat::NightWatch => Sticker::SnowLantern,
        Feat::WeatherReport => Sticker::VanePost,
        Feat::ClearSkies => Sticker::Balloon,
        Feat::DugOut => Sticker::Snowballs,
        Feat::Lookout => Sticker::Lighthouse,
        Feat::MendedNet => Sticker::FishRack,
        Feat::CalmWinter => Sticker::Snowman,
        Feat::DealtIn => Sticker::Igloo21,
        Feat::CardShark => Sticker::Holdem,
        Feat::StoneFace => Sticker::StoneStack,
        Feat::NorthernLights => Sticker::AuroraScarf,
    }
}

/// An achievement's picture. `near`: how far along it is, full colour when
/// done (1), a bit dimmed when begun, dark when not.
pub fn paint_feat(painter: &Painter, rect: Rect, feat: Feat, near: f32) {
    let alpha = match () {
        _ if near >= 1.0 => 1.0,
        _ if near > 0.0 => 0.7,
        _ => 0.38,
    };
    let what = feat_sticker(feat);
    crate::sticker::paint_in(painter, crate::sticker::fitted(rect, what, 0.5), what, Pose { alpha, ..Pose::default() });
}

/// The buddy's head looking out of an open ice cube, `size` pixels square,
/// premultiplied. The lines are never thinner than a pixel and a bit, and lie
/// on a dark edge, so it shows on a light taskbar too.
fn in_a_cube(d: &Dressed, size: u32) -> Option<Vec<u8>> {
    const VIEW: [f32; 4] = [0.0, 0.0, 64.0, 64.0];
    const CUBE: &str = "32,3 57.1,17.5 57.1,46.5 32,61 6.9,46.5 6.9,17.5";
    let line = (80.0 / size as f32).max(3.2);
    let draw = |body: &str| sprite::render(VIEW, body, [size; 2]);
    let mut out = draw(&format!(
        r##"<g stroke-linejoin="round"><polygon points="{CUBE}" fill="#070b1f" stroke="#070b1f" stroke-width="{}"/>
        <polygon points="32,3 57.1,17.5 32,32 6.9,17.5" fill="#14283e"/><polygon points="6.9,17.5 32,32 32,61 6.9,46.5" fill="#1b394f"/>
        <polygon points="32,32 57.1,17.5 57.1,46.5 32,61" fill="#224a62"/></g>"##,
        line + 2.4
    ))?;
    let inside = draw(&format!(r##"<polygon points="{CUBE}" fill="#fff"/>"##))?;
    // The front of the cube comes up to its chin.
    let front = draw(&format!(
        r##"<polygon points="6.9,37.5 32,52 32,61 6.9,46.5" fill="#397e9a"/><polygon points="32,52 57.1,37.5 57.1,46.5 32,61" fill="#28566f"/>
        <g fill="none" stroke="#62dcff" stroke-linejoin="round" stroke-linecap="round"><path d="M6.9,37.5 32,52 57.1,37.5M32,52V61" stroke-width="{}"/>
        <polygon points="{CUBE}" stroke-width="{line}"/></g>"##,
        line * 0.8
    ))?;
    let head = buddy3d::head_in(d, size, 64.0 / 45.0)?;
    let up = (size as f32 * 3.0 / 64.0).round() as usize * size as usize * 4;
    let over = |to: &mut u8, c: u8, a: u8, share: u8| {
        let share = f32::from(share) / 255.0;
        *to = (f32::from(c) * share + f32::from(*to) * (1.0 - f32::from(a) / 255.0 * share)).round().min(255.0) as u8;
    };
    for i in (0..out.len()).step_by(4) {
        if let Some(h) = head.get(i + up..i + up + 4) {
            (0..4).for_each(|c| over(&mut out[i + c], h[c], h[3], inside[i + 3]));
        }
        (0..4).for_each(|c| over(&mut out[i + c], front[i + c], front[i + 3], 255));
    }
    Some(out)
}

/// The tray icon: the buddy in its ice cube, with an amber dot when it holds
/// something for you. Plain (not premultiplied) RGBA, `size` pixels square.
pub fn tray_icon(d: &Dressed, holding: bool, size: u32) -> Option<Vec<u8>> {
    let mut rgba = in_a_cube(d, size)?;
    if holding {
        // Bottom to top of the corner, over whatever is there.
        let (s, r) = (size as f32, size as f32 * 0.15);
        for (i, p) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = ((i as u32 % size) as f32 + 0.5, (i as u32 / size) as f32 + 0.5);
            let far = (x - s * 0.83).hypot(y - s * 0.17);
            for (color, reach) in [(crate::GROUND, r + s * 0.025), (crate::AMBER, r - s * 0.025)] {
                let over = (reach + 0.5 - far).clamp(0.0, 1.0);
                for (to, c) in p.iter_mut().zip([color.r(), color.g(), color.b(), 255]) {
                    *to = (f32::from(*to) * (1.0 - over) + f32::from(c) * over).round() as u8;
                }
            }
        }
    }
    plain(&mut rgba);
    Some(rgba)
}

/// From premultiplied to plain RGBA.
fn plain(rgba: &mut [u8]) {
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        for c in &mut p[..3] {
            *c = (u32::from(*c) * 255).checked_div(a).unwrap_or(0).min(255) as u8;
        }
    }
}

// --------------------------------------------------------------- Snow Run ---

/// The Snow Run scene is drawn on this grid; `Scene` puts it on screen.
pub const SCENE: Vec2 = Vec2::new(1184.0, 340.0);
/// Where the ice is.
pub const ICE_Y: f32 = 300.0;

/// Draws Snow Run's pieces at scene positions.
pub struct Scene<'a> {
    pub painter: &'a Painter,
    /// Where the whole scene goes (it has `SCENE`'s shape).
    pub rect: Rect,
}

impl Scene<'_> {
    pub fn scale(&self) -> f32 {
        self.rect.width() / SCENE.x
    }

    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + vec2(x, y) * self.scale()
    }

    /// A piece at `[x, y, width, height]`, with a glow if given (its size and colour).
    fn piece(&self, key: &str, [x, y, w, h]: [f32; 4], glow: Option<(f32, Color32)>, body: impl FnOnce() -> String) {
        let rect = Rect::from_min_size(self.at(x, y), vec2(w, h) * self.scale());
        let blur = glow.map_or(0.0, |(b, _)| b);
        let pad = (blur * 3.0 + 3.0) * self.scale();
        sprite::paint(self.painter, key, [0.0, 0.0, w, h], pad, rect, Pose::default(), |f| match glow {
            // The scene's glows scale with it, as the board's do.
            Some((blur, color)) => f.glow(blur / f.unit, color, &body()),
            None => body(),
        });
    }

    /// The stars and two aurora lines.
    pub fn sky(&self) {
        // The board's own stars.
        const STARS: [(u16, u16); 22] = [(503, 91), (231, 115), (1000, 53), (204, 31), (60, 116), (1145, 88), (140, 70), (1085, 106), (586, 58), (237, 81), (459, 20), (553, 83), (416, 56), (654, 88), (782, 36), (711, 113), (1056, 77), (384, 77), (989, 85), (202, 90), (34, 88), (658, 144)];
        self.piece("run-sky", [0.0, 0.0, SCENE.x, 160.0], None, || {
            let stars: String = STARS
                .iter()
                .map(|(x, y)| format!(r##"<circle cx="{x}" cy="{y}" r="1.4" fill="#fff3e0" opacity=".8"/>"##))
                .collect();
            format!(r##"{stars}<g fill="none" stroke-linecap="round" opacity=".5"><path d="M40 96 Q200 30 380 84 T760 70 T1150 92" stroke="{MI}" stroke-width="2"/><path d="M40 116 Q220 56 400 106 T780 92 T1150 116" stroke="{VI}" stroke-width="2"/></g>"##)
        });
    }

    /// The board's mountains: the range, or (`peak`) the lone one.
    pub fn mountain(&self, x: f32, peak: bool) {
        let (key, w, d) = if peak {
            ("run-peak", 280.0, "M0 104 L140 16 L280 104")
        } else {
            ("run-range", 470.0, "M0 104 L160 0 L260 66 L340 20 L470 104")
        };
        self.piece(key, [x, ICE_Y - 104.0, w, 104.0], None, || {
            format!(r##"<path d="{d}" fill="none" stroke="{CY}" stroke-width="2" opacity=".35"/>"##)
        });
    }

    /// `n` ice spikes from `x`, 18 wide each, 38 and 50 high in turn.
    pub fn spikes(&self, x: f32, n: usize) {
        let w = 18.0 * n as f32;
        self.piece(&format!("run-spikes{n}"), [x, ICE_Y - 60.0, w, 60.0], Some((5.0, crate::pal::cyan())), || {
            (0..n)
                .map(|i| {
                    let (x, top) = (18 * i, if i % 2 == 1 { 10 } else { 22 });
                    format!(
                        r##"<path d="M{x} 60 L{} {top} L{} 60" fill="{GROUND_HEX}" stroke="{CY}" stroke-width="2" stroke-linejoin="round"/>"##,
                        x + 9,
                        x + 18
                    )
                })
                .collect()
        });
    }

    /// Three icicles from `x`; the longest hangs to `reach` (56 on the board).
    pub fn icicles(&self, x: f32, reach: f32) {
        self.piece(&format!("run-icicles{reach}"), [x, 0.0, 62.0, reach], Some((5.0, crate::pal::cyan())), || {
            let k = reach / 56.0;
            format!(
                r##"<path d="M0 0 L8 {} L16 0 M24 0 L30 {} L36 0 M44 0 L53 {reach} L62 0" fill="none" stroke="{CY}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"##,
                44.0 * k,
                30.0 * k
            )
        });
    }

    /// A fish with its nose at `x`, `y`.
    pub fn fish(&self, x: f32, y: f32) {
        self.piece("run-fish", [x, y - 9.0, 30.0, 18.0], Some((5.0, crate::pal::mint())), || {
            format!(r##"<path d="M0 9 Q10 0 22 9 Q10 18 0 9 Z M22 9 L30 3 V15 Z" fill="none" stroke="{MI}" stroke-width="2" stroke-linejoin="round"/>"##)
        });
    }

    /// The small igloo that ends a run, 124 wide.
    pub fn door(&self, x: f32) {
        self.piece("run-door", [x, ICE_Y - 68.0, 124.0, 68.0], None, || {
            format!(r##"<g fill="none" stroke-linecap="round"><path d="M0 68 A62 62 0 0 1 124 68" stroke="{CY}" stroke-width="2.5"/><path d="M76 68 V50 A13 13 0 0 1 102 50 V68" stroke="{CO}" stroke-width="2.5"/></g>"##)
        });
    }

    /// The violet ice.
    pub fn ice(&self) {
        self.piece("run-ice", [0.0, ICE_Y - 1.0, SCENE.x, 4.0], Some((6.0, crate::pal::violet())), || {
            format!(r##"<path d="M0 2 H1184" stroke="{VI}" stroke-width="3"/>"##)
        });
    }

    /// The speed lines behind a buddy whose left edge is `x`, `lift` above the ice.
    pub fn wind(&self, x: f32, lift: f32, color: Color32) {
        let c = hex(color);
        self.piece(&format!("run-wind{c}"), [x - 68.0, 260.0 - lift, 54.0, 32.0], None, || {
            format!(r##"<path d="M14 2 H50 M0 16 H44 M18 30 H54" fill="none" stroke="{c}" stroke-width="2" stroke-linecap="round" opacity=".6"/>"##)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::GROUND;
    use banada_core::buddy::Species;

    #[test]
    fn a_buddy_worn_as_the_alien_reads_as_one() {
        let real = Dressed::plain(Buddy::of("x"));
        let alien = real.worn(Some(Worn { alien: true, branch: Some(Branch::Navy), ..Worn::default() }));
        assert_eq!((alien.animal(), alien.age_name(), alien.branch()), ("Alien", "Grown alien".to_owned(), Branch::Navy));
        let at = |stage, night| Dressed { stage, night, ..alien }.age_name();
        assert_eq!([at(Stage::Hatchling, false), at(Stage::Fledgling, false), at(Stage::Elder, false), at(Stage::Elder, true)], ["Little alien", "Young alien", "Elder alien", "Starborn alien"]);
        assert_eq!((real.worn(None), real.branch()), (real, Branch::of(real.buddy.species)));
    }

    #[test]
    fn everything_to_wear_fits_everybody() {
        for species in Species::ALL {
            let mut d = Dressed::plain(Buddy::of("x"));
            d.buddy.species = *species;
            let draw = |d: &Dressed| buddy3d::picture(d, 64, false, None).unwrap().0;
            let plain = draw(&d);
            for item in Item::ALL.iter().filter(|i| i.is_worn()) {
                d.wear = Some(*item);
                assert_ne!(draw(&d), plain, "{species:?} {item:?}");
            }
            d.wear = None;
            for hat in Hat::ALL {
                d.hat = Some(hat);
                assert_ne!(draw(&d), plain, "{species:?} {hat:?}");
            }
        }
    }

    /// Every buddy at every age, or (`BANADA_WORN`) grown ones in everything,
    /// on one sheet to look at: `BANADA_SHEET=<file.png> cargo test -p
    /// banada-ui buddy_sheet -- --ignored`.
    #[test]
    #[ignore = "writes a picture"]
    fn buddy_sheet() {
        let Ok(file) = std::env::var("BANADA_SHEET") else { return };
        let some: Option<Vec<String>> = std::env::var("BANADA_WORN").ok().map(|w| w.split(',').map(str::to_owned).collect());
        let mut looks: Vec<Vec<Dressed>> = Vec::new();
        for (i, &species) in Species::ALL.iter().enumerate() {
            let at = |i: usize| Glow::ALL[i % 4];
            let bare = Dressed::plain(Buddy { species, glow: at(i), accent: at(i + 1), ..Buddy::of("x") });
            match &some {
                None => looks.push(Stage::ALL.map(|stage| Dressed { stage, ..bare }).to_vec()),
                Some(some) if some.iter().any(|s| s == species.word()) => {
                    let mut row: Vec<Dressed> = Hat::ALL.map(|h| Dressed { hat: Some(h), ..bare }).to_vec();
                    row.extend(Item::ALL.iter().filter(|i| i.is_worn()).map(|i| Dressed { wear: Some(*i), ..bare }));
                    row.extend([Dressed { crown: true, ..bare }, Dressed { crown: true, star: true, hat: Some(Hat::Toque), ..bare }]);
                    looks.push(row);
                }
                _ => {}
            }
        }
        const SIDE: usize = 180;
        let (across, per_row) = if some.is_some() { (looks[0].len(), looks[0].len()) } else { (16, 4) };
        let all: Vec<Dressed> = looks.into_iter().flatten().collect();
        let _ = per_row;
        let high = all.len().div_ceil(across);
        let mut px = [GROUND.r(), GROUND.g(), GROUND.b()].repeat(across * high * SIDE * SIDE);
        for (i, d) in all.iter().enumerate() {
            let one = buddy3d::picture(d, SIDE as u32, false, None).unwrap().0;
            for (n, p) in one.as_chunks::<4>().0.iter().enumerate() {
                let o = (((i / across) * SIDE + n / SIDE) * across * SIDE + (i % across) * SIDE + n % SIDE) * 3;
                for c in 0..3 {
                    px[o + c] = p[c] + (u32::from(px[o + c]) * (255 - u32::from(p[3])) / 255) as u8;
                }
            }
        }
        let mut png = png::Encoder::new(std::fs::File::create(file).unwrap(), (across * SIDE) as u32, (high * SIDE) as u32);
        png.set_color(png::ColorType::Rgb);
        png.write_header().unwrap().write_image_data(&px).unwrap();
    }

    #[test]
    fn the_run_igloo_draws() {
        let pixels = sprite::render(BEAR_VIEW, &neon(1.0, &bear(GROUND_HEX)), [404, 190]).expect("valid SVG");
        assert!(pixels.chunks(4).filter(|p| p[3] > 0).count() > 4000);
    }

    #[test]
    fn the_tray_icon_shows_what_it_holds() {
        let d = Dressed::plain(Buddy::of("x"));
        let (empty, holding) = (tray_icon(&d, false, 32).unwrap(), tray_icon(&d, true, 32).unwrap());
        assert_eq!(empty.len(), 32 * 32 * 4);
        // The dot, top right.
        let at = (5 * 32 + 26) * 4;
        assert_eq!(&holding[at..at + 4], &[0xff, 0xb3, 0x6b, 0xff]);
        assert_ne!(empty, holding);
    }

    /// At every size Windows asks for, the cube is whole and the same around
    /// every buddy. With `BANADA_TRAY_SHEET` set to a file it writes them all
    /// there, raw, a row for each size: 32 px cells.
    #[test]
    fn every_buddy_sits_in_the_same_cube() {
        let all: Vec<_> = Species::ALL.iter().map(|&species| Dressed { stage: Stage::Grown, ..Dressed::plain(Buddy { species, ..Buddy::of("x") }) }).collect();
        let mut sheet = vec![0; all.len() * 32 * 32 * 4 * 4];
        for (row, size) in [16_usize, 20, 24, 32].into_iter().enumerate() {
            let shape = |p: &[u8]| p.chunks(4).map(|p| p[3] > 127).collect::<Vec<_>>();
            let first = shape(&tray_icon(&all[0], false, size as u32).unwrap());
            for (i, d) in all.iter().enumerate() {
                let rgba = tray_icon(d, i % 2 == 1, size as u32).unwrap();
                if i % 2 == 0 {
                    assert_eq!(shape(&rgba), first, "{:?} at {size}", d.buddy.species);
                }
                for (y, line) in rgba.chunks(size * 4).enumerate() {
                    let at = ((row * 32 + y) * all.len() + i) * 32 * 4;
                    sheet[at..at + line.len()].copy_from_slice(line);
                }
            }
        }
        if let Some(file) = std::env::var_os("BANADA_TRAY_SHEET") {
            std::fs::write(file, sheet).unwrap();
        }
    }

    /// The buddies' heads as Discord shows them, on the app's ground, into
    /// `assets/buddies/3d/` (the folder above is what 0.32.0 and older show): `cargo test -p banada-ui write_buddy_pictures -- --ignored`.
    /// Discord fetches them from the public repository's main branch.
    #[test]
    #[ignore = "writes assets/buddies"]
    fn write_buddy_pictures() {
        const SIZE: usize = 128;
        // Room around the head: Discord cuts the picture to a circle.
        const HEAD: usize = 88;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/buddies/3d");
        std::fs::create_dir_all(&dir).unwrap();
        for &species in Species::ALL {
            for &glow in Glow::ALL {
                for &accent in Glow::ALL {
                    let buddy = Buddy { species, glow, accent, ..Buddy::of("x") };
                    let mut head = buddy3d::head(&Dressed { stage: Stage::Fledgling, ..Dressed::plain(buddy) }, HEAD as u32).unwrap();
                    plain(&mut head);
                    let ground = [crate::GROUND.r(), crate::GROUND.g(), crate::GROUND.b()];
                    let mut picture = ground.repeat(SIZE * SIZE);
                    for (i, p) in head.as_chunks::<4>().0.iter().enumerate() {
                        let edge = (SIZE - HEAD) / 2;
                        let at = ((i / HEAD + edge) * SIZE + i % HEAD + edge) * 3;
                        for c in 0..3 {
                            let (over, under, a) = (u32::from(p[c]), u32::from(ground[c]), u32::from(p[3]));
                            picture[at + c] = ((over * a + under * (255 - a)) / 255) as u8;
                        }
                    }
                    let name = format!("{}-{}-{}.png", species.word(), glow.word(), accent.word());
                    let file = std::fs::File::create(dir.join(&name)).unwrap();
                    let mut png = png::Encoder::new(file, SIZE as u32, SIZE as u32);
                    png.set_color(png::ColorType::Rgb);
                    png.write_header().unwrap().write_image_data(&picture).unwrap();
                    // The bot's posts take theirs from the folder above.
                    if !Species::BASIC.contains(&species) {
                        std::fs::copy(dir.join(&name), dir.join("..").join(&name)).unwrap();
                    }
                }
            }
        }
    }
}
