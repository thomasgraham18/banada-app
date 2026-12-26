//! What the Snow Market sells and the village builds, as pictures: which
//! sticker each is, how wide it stands beside the buddy's igloo, and where the
//! things that go on the igloo sit.

use banada_core::{
    buddy::Glow,
    village::{Decor, Goal, Once, Project},
};
use eframe::egui::{vec2, Painter, Pos2, Rect};

use crate::{
    sprite::Pose,
    sticker::{self, Sticker},
    Item,
};

/// The picture of a thing from the market's own shelves. `None`: a frame
/// (`tag_frame`), or one of the few that are drawn (`igloo_art::paint_item`).
pub fn item(item: Item) -> Option<Sticker> {
    Some(match item {
        Item::AuroraScarf => Sticker::AuroraScarf,
        Item::Earmuffs => Sticker::Earmuffs,
        Item::SnowShades => Sticker::SnowShades,
        Item::BowTie => Sticker::BowTie,
        Item::Sled => Sticker::Sled,
        Item::Snowman => Sticker::Snowman,
        Item::FishingHole => Sticker::FishingHole,
        Item::PaperStar => Sticker::PaperStar,
        Item::IceRink => Sticker::IceRink,
        Item::Mailbox => Sticker::Mailbox,
        Item::Kite => Sticker::Kite,
        Item::Snowdrops => Sticker::Snowdrops,
        Item::Campfire => Sticker::CampfireA,
        Item::StringLights => Sticker::LightsString,
        Item::LanternRow => Sticker::LightsLanterns,
        Item::AuroraLights => Sticker::LightsAurora,
        Item::IcicleLights => Sticker::LightsIcicle,
        Item::PathLamps => Sticker::PathLamps,
        Item::IceChips => Sticker::IceChips,
        _ => return None,
    })
}

/// `glow`: the buddy's, for the flag.
pub fn decor(thing: Decor, glow: Glow) -> Sticker {
    match thing {
        Decor::Flag => match glow {
            Glow::Cyan => Sticker::FlagCyan,
            Glow::Amber => Sticker::FlagAmber,
            Glow::Violet => Sticker::FlagViolet,
            Glow::Mint => Sticker::FlagMint,
        },
        Decor::Spruce => Sticker::Spruce,
        Decor::SnowLantern => Sticker::SnowLantern,
        Decor::Chimney => Sticker::Stovepipe,
        Decor::Vane => Sticker::Vane,
        Decor::Stones => Sticker::StoneStack,
        Decor::Chair => Sticker::DeckChair,
        Decor::FishRack => Sticker::FishRack,
        Decor::Window => Sticker::IceWindow,
        Decor::Fort => Sticker::SnowFort,
        Decor::Moon => Sticker::Moon,
        Decor::Snowfall => Sticker::Snowfall,
        Decor::Balloon => Sticker::Balloon,
        Decor::Terns => Sticker::Tern,
        Decor::Boardwalk => Sticker::Boardwalk,
        Decor::Paws => Sticker::Paws,
        Decor::Bunting => Sticker::Bunting,
    }
}

pub fn once(once: Once) -> Sticker {
    match once {
        Once::Firework => Sticker::Firework,
        Once::SkyLantern => Sticker::SkyLantern,
        Once::Sparkler => Sticker::Sparkler,
        Once::Cocoa => Sticker::Cocoa,
    }
}

pub fn project(project: Project) -> Sticker {
    match project {
        Project::Arch => Sticker::Gate,
        Project::GreatSpruce => Sticker::GreatSpruce,
        Project::Bell => Sticker::BellFrame,
        Project::Bandstand => Sticker::Bandstand,
        Project::Walrus => Sticker::SnowWalrus,
        Project::Wish => Sticker::WishingHole,
    }
}

pub fn goal(goal: Goal) -> Sticker {
    match goal {
        Goal::Harbour => Sticker::Harbour,
        Goal::Lighthouse => Sticker::Lighthouse,
        Goal::LongTable => Sticker::LongTable,
    }
}

/// How wide each stands where the buddy's igloo is `IGLOO` wide.
pub fn width(what: Sticker) -> f32 {
    match what {
        Sticker::IglooAwake => IGLOO,
        Sticker::LittleCyan | Sticker::LittleAmber | Sticker::LittleViolet | Sticker::LittleMint => 175.0,
        Sticker::CampfireA | Sticker::CampfireB | Sticker::Spruce => 105.0,
        Sticker::GreatSpruce => 200.0,
        Sticker::Gate => 245.0,
        Sticker::BellFrame | Sticker::PathLamps => 130.0,
        Sticker::Bell => 50.0,
        Sticker::Bandstand | Sticker::LongTable => 175.0,
        Sticker::SnowWalrus | Sticker::Snowdrops | Sticker::SnowLantern | Sticker::Balloon | Sticker::Moon | Sticker::Sparkler => 110.0,
        Sticker::WishingHole => 135.0,
        Sticker::Lighthouse => 180.0,
        Sticker::Harbour => 240.0,
        Sticker::FlagCyan | Sticker::FlagAmber | Sticker::FlagViolet | Sticker::FlagMint => 52.0,
        Sticker::Sled | Sticker::FishRack | Sticker::Paws => 140.0,
        Sticker::Snowman | Sticker::StoneStack | Sticker::IceWindow | Sticker::Cocoa | Sticker::Vane => 95.0,
        Sticker::FishingHole | Sticker::Bunting => 150.0,
        Sticker::PaperStar => 62.0,
        Sticker::IceRink | Sticker::Boardwalk => 190.0,
        Sticker::Mailbox => 85.0,
        Sticker::Kite => 80.0,
        Sticker::Stovepipe => 60.0,
        Sticker::DeckChair | Sticker::Tern => 90.0,
        Sticker::SnowFort => 160.0,
        Sticker::SkyLantern => 70.0,
        Sticker::LightsString | Sticker::LightsLanterns | Sticker::LightsAurora | Sticker::LightsIcicle | Sticker::Firework => 130.0,
        Sticker::Snowfall => 120.0,
        _ => 100.0,
    }
}

/// The width of the buddy's igloo in `width`'s units.
pub const IGLOO: f32 = 290.0;

/// The place of `what` with its foot (or its hook) `at` from a point on
/// screen, `times` its own width, `k` points to a unit.
pub fn place(what: Sticker, origin: Pos2, at: (f32, f32), times: f32, k: f32) -> Rect {
    standing(what, origin + vec2(at.0, at.1) * k, width(what) * times * k)
}

/// Where a set of dome lights hangs from the igloo's own foot, and how many
/// times its width it is: between the igloo's two ears, which it would hide.
pub const ON_THE_DOME: ((f32, f32), f32) = ((-17.0, -66.0), 1.0);

/// A set of dome lights on the buddy's igloo, whose picture is over `igloo`.
pub fn paint_dome_lights(painter: &Painter, lights: Item, igloo: Rect) {
    let Some(what) = item(lights).filter(|_| lights.is_dome_light()) else { return };
    let (at, times) = ON_THE_DOME;
    let foot = igloo.min + Sticker::IglooAwake.foot() * igloo.size();
    sticker::paint_in(painter, place(what, foot, at, times, igloo.width() / IGLOO), what, Pose::default());
}

/// The place of `what`, `wide` points wide, with its foot (or its hook) on `foot`.
pub fn standing(what: Sticker, foot: Pos2, wide: f32) -> Rect {
    let size = vec2(wide, wide * what.size().y / what.size().x);
    Rect::from_min_size(foot - what.foot() * size, size)
}

/// `wide` points wide around `middle`, fainter by `alpha`.
pub fn paint_around(painter: &Painter, what: Sticker, middle: Pos2, wide: f32, alpha: f32) {
    let rect = Rect::from_center_size(middle, vec2(wide, wide * what.size().y / what.size().x));
    sticker::paint_in(painter, rect, what, Pose { alpha, ..Pose::default() });
}

/// How wide the fish vane is on a friend's little igloo, as a share of it.
pub const VANE: f32 = 0.27;

/// Where a thing of a spot goes on a friend's little igloo, whose picture is
/// over `igloo`. `vane`: the vane's share of its width, `VANE` or less.
/// None for what stands on the ground.
fn mounted(thing: Decor, igloo: Rect, lit: bool, vane: f32) -> Option<(Sticker, Rect)> {
    let (what, x, y, wide) = match thing {
        Decor::Chimney => (Sticker::Stovepipe, 0.34, 0.27, 0.16),
        Decor::Vane => (Sticker::Vane, 0.62, 0.20, vane),
        Decor::Window => (if lit { Sticker::IceWindow } else { Sticker::IceWindowDark }, 0.32, 0.55, 0.14),
        _ => return None,
    };
    Some((what, standing(what, igloo.lerp_inside(vec2(x, y)), wide * igloo.width())))
}

/// What of a spot goes on a friend's little igloo, over the igloo's own
/// picture: `turned` when the wind has. False for what stands on the ground.
pub fn paint_mounted(painter: &Painter, thing: Decor, igloo: Rect, vane: f32, lit: bool, turned: bool) -> bool {
    let Some((what, rect)) = mounted(thing, igloo, lit, vane) else { return false };
    sticker::paint_in(painter, rect, what, Pose { flip: turned, ..Pose::default() });
    true
}

/// The highest the picture of what is mounted reaches over `igloo`, on screen.
pub fn mounted_top(thing: Decor, igloo: Rect, vane: f32) -> Option<f32> {
    mounted(thing, igloo, true, vane).map(|(_, rect)| rect.top())
}

/// The top of the stovepipe `paint_mounted` puts there, where smoke begins.
pub fn chimney_top(igloo: Rect) -> Pos2 {
    standing(Sticker::Stovepipe, igloo.lerp_inside(vec2(0.34, 0.27)), 0.16 * igloo.width()).center_top()
}
