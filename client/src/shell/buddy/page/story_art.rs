//! The pictures of the Story tab: which place, things and pose go with each
//! line, and the two small drawings only the griffin's story needs. The cats of
//! `story/keeper.rs` are in none of them.

use banada_core::buddy::{Species, Stage};
use banada_ui::{
    backdrop::Place,
    buddy::Dressed,
    sprite::{self, Play, Pose},
    sticker::{self, Sticker},
};
use eframe::egui::{pos2, vec2, Color32, Painter, Rect, Shape, Stroke};

/// What stands in a picture besides the buddy.
#[derive(Clone, Copy)]
pub(super) enum Thing {
    Is(Sticker),
    /// Its species' own thing (`keepsake`).
    Own,
    Plane,
    Gold,
    /// The plane's flight, dashed.
    Trail,
    Sun,
    Moon,
}

/// A thing, its left edge and bottom as shares of the picture, how wide it is,
/// and how far it is turned (degrees).
#[derive(Clone, Copy)]
pub(super) struct Put(Thing, f32, f32, f32, f32);

/// How old it is in a picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Age {
    /// Before it shrank in the ice.
    Then,
    /// Just woken.
    Woke,
    Now,
}

#[derive(Clone, Copy)]
pub(super) struct Shot {
    pub place: Place,
    pub things: &'static [Put],
    pub pose: Play,
    pub age: Age,
    /// Where it stands, across and up (shares of the picture).
    pub x: f32,
    pub up: f32,
    /// Seen through ice.
    pub iced: bool,
}

const fn shot(place: Place, things: &'static [Put], pose: Play, age: Age, x: f32) -> Shot {
    Shot { place, things, pose, age, x, up: 0.0, iced: false }
}

const fn raised(mut shot: Shot, up: f32) -> Shot {
    shot.up = up;
    shot
}

const fn iced(mut shot: Shot, up: f32) -> Shot {
    (shot.up, shot.iced) = (up, true);
    shot
}

use Age::{Now, Then, Woke};
use Place::{Dusk, Room, Sky, Snow};
use Play::{Happy, Idle, Shiver, Sleep, Special, Walk, Wave};
use Sticker as S;
use Thing::{Gold, Is, Moon, Own, Plane, Sun, Trail};

// The griffin's three first chapters, as drawn.
const PLANE: [Shot; 4] = [
    shot(Room, &[Put(Plane, 0.62, 0.48, 0.22, 0.0)], Idle, Now, 0.40),
    shot(Room, &[Put(Trail, 0.26, 0.60, 0.62, 0.0), Put(Plane, 0.08, 0.62, 0.22, -8.0)], Idle, Now, 0.66),
    raised(shot(Snow, &[Put(Is(S::IglooAsleep), 0.02, 0.06, 0.50, 0.0), Put(Plane, 0.74, 0.66, 0.20, 0.0)], Special, Now, 0.62), 0.14),
    shot(Snow, &[Put(Plane, 0.78, 0.70, 0.14, 0.0), Put(Is(S::IceBlock0), 0.06, 0.07, 0.18, 0.0)], Shiver, Now, 0.48),
];
const HOARD: [Shot; 4] = [
    shot(Dusk, &[Put(Gold, -0.06, 0.04, 0.62, 0.0), Put(Gold, 0.50, 0.04, 0.60, 0.0)], Idle, Then, 0.50),
    shot(Dusk, &[Put(Sun, 0.73, 0.73, 0.13, 0.0), Put(Gold, 0.60, 0.03, 0.44, 0.0)], Wave, Then, 0.36),
    raised(shot(Sky, &[], Happy, Then, 0.50), 0.22),
    shot(Snow, &[Put(Moon, 0.72, 0.73, 0.11, 0.0), Put(Gold, 0.52, 0.03, 0.50, 0.0)], Idle, Then, 0.30),
];
const FLUFF: [Shot; 4] = [
    raised(shot(Snow, &[Put(Is(S::Spyglass), 0.74, 0.10, 0.16, 0.0)], Happy, Then, 0.44), 0.12),
    iced(shot(Snow, &[Put(Is(S::IceBlock2), 0.28, 0.08, 0.44, 0.0)], Sleep, Woke, 0.50), 0.07),
    shot(Room, &[Put(Is(S::IceBlock0), 0.64, 0.09, 0.26, 0.0), Put(Plane, 0.16, 0.10, 0.16, 12.0)], Shiver, Woke, 0.50),
    shot(Room, &[Put(Is(S::SnowGlobe), 0.70, 0.10, 0.16, 74.0), Put(Is(S::Lantern), 0.10, 0.09, 0.13, -80.0)], Happy, Woke, 0.46),
];

// The others, by what a chapter is about.
/// The thing it keeps.
const OBJECT: [Shot; 4] = [
    shot(Room, &[Put(Own, 0.68, 0.12, 0.22, 0.0)], Idle, Now, 0.40),
    shot(Room, &[Put(Own, 0.10, 0.11, 0.22, 0.0)], Happy, Now, 0.62),
    shot(Snow, &[Put(Is(S::IglooAsleep), 0.02, 0.07, 0.46, 0.0), Put(Own, 0.74, 0.10, 0.18, 0.0)], Special, Now, 0.62),
    shot(Snow, &[Put(Own, 0.70, 0.10, 0.20, 0.0), Put(Is(S::Snowdrops), 0.08, 0.08, 0.16, 0.0)], Idle, Now, 0.46),
];
/// Long ago; the place is its species' (`past`).
const BEFORE: [Shot; 4] = [
    shot(Dusk, &[Put(Sun, 0.72, 0.72, 0.13, 0.0), Put(Is(S::Spruce), 0.06, 0.09, 0.22, 0.0)], Idle, Then, 0.56),
    shot(Dusk, &[Put(Is(S::StoneStack), 0.72, 0.09, 0.20, 0.0)], Wave, Then, 0.40),
    shot(Sky, &[Put(Moon, 0.72, 0.73, 0.11, 0.0)], Happy, Then, 0.50),
    shot(Dusk, &[Put(Is(S::Spruce), 0.72, 0.09, 0.22, 0.0), Put(Is(S::Snowballs), 0.06, 0.07, 0.22, 0.0)], Idle, Then, 0.44),
];
/// The big winter, asleep in the ice.
const WINTER: [Shot; 4] = [
    shot(Snow, &[Put(Is(S::Spruce), 0.72, 0.11, 0.20, 0.0)], Walk, Then, 0.44),
    iced(shot(Snow, &[Put(Is(S::IceBlock2), 0.24, 0.08, 0.52, 0.0)], Sleep, Woke, 0.50), 0.07),
    shot(Snow, &[Put(Moon, 0.72, 0.73, 0.11, 0.0), Put(Is(S::IceBlock1), 0.66, 0.09, 0.26, 0.0)], Sleep, Woke, 0.40),
    shot(Room, &[Put(Is(S::IceBlock0), 0.66, 0.09, 0.26, 0.0)], Shiver, Woke, 0.44),
];
/// The big winter, on the way north.
const MARCH: [Shot; 4] = [
    shot(Snow, &[Put(Is(S::Spruce), 0.70, 0.11, 0.22, 0.0)], Walk, Then, 0.40),
    shot(Snow, &[Put(Is(S::Spruce), 0.06, 0.11, 0.18, 0.0), Put(Own, 0.68, 0.10, 0.20, 0.0)], Walk, Then, 0.48),
    shot(Snow, &[Put(Is(S::Snowballs), 0.68, 0.09, 0.24, 0.0)], Shiver, Then, 0.40),
    shot(Snow, &[Put(Moon, 0.72, 0.73, 0.11, 0.0), Put(Is(S::Spruce), 0.72, 0.11, 0.20, 0.0)], Idle, Then, 0.44),
];
/// Waking under the player's lantern.
const WAKE: [Shot; 4] = [
    iced(shot(Snow, &[Put(Is(S::IceBlock2), 0.24, 0.08, 0.52, 0.0), Put(Is(S::Lantern), 0.80, 0.10, 0.12, 0.0)], Sleep, Woke, 0.50), 0.07),
    shot(Snow, &[Put(Is(S::Lantern), 0.72, 0.10, 0.15, 0.0), Put(Is(S::IceBlock0), 0.06, 0.08, 0.22, 0.0)], Shiver, Woke, 0.46),
    shot(Snow, &[Put(Is(S::IglooAwake), 0.02, 0.08, 0.46, 0.0), Put(Is(S::Lantern), 0.80, 0.10, 0.12, 0.0)], Wave, Woke, 0.62),
    shot(Room, &[Put(Is(S::Lantern), 0.12, 0.10, 0.13, 0.0), Put(Own, 0.70, 0.10, 0.18, 0.0)], Happy, Woke, 0.46),
];
/// The north's own, when the legends came out of the ice.
const CRACK: [Shot; 4] = [
    shot(Snow, &[Put(Is(S::IceBlock2), 0.64, 0.08, 0.34, 0.0)], Shiver, Now, 0.36),
    shot(Snow, &[Put(Is(S::IceBlock0), 0.08, 0.09, 0.26, 0.0), Put(Is(S::IceBlock1), 0.68, 0.09, 0.24, 0.0)], Special, Now, 0.50),
    shot(Sky, &[Put(Moon, 0.72, 0.73, 0.11, 0.0)], Happy, Now, 0.50),
    shot(Snow, &[Put(Is(S::IceBlock1), 0.06, 0.09, 0.26, 0.0)], Idle, Now, 0.60),
];
/// And when the north's own came to the village.
const VILLAGE: [Shot; 4] = [
    shot(Snow, &[Put(Is(S::IglooAwake), 0.46, 0.09, 0.52, 0.0)], Walk, Now, 0.30),
    shot(Snow, &[Put(Is(S::Lantern), 0.74, 0.10, 0.15, 0.0)], Idle, Now, 0.44),
    shot(Snow, &[Put(Is(S::IglooAwake), 0.02, 0.09, 0.46, 0.0), Put(Is(S::Lantern), 0.80, 0.10, 0.12, 0.0)], Wave, Now, 0.62),
    shot(Room, &[Put(Is(S::Lantern), 0.12, 0.10, 0.13, 0.0)], Happy, Now, 0.52),
];
/// By now.
const LATELY: [Shot; 4] = [
    shot(Room, &[Put(Own, 0.70, 0.11, 0.20, 0.0)], Happy, Now, 0.42),
    shot(Snow, &[Put(Is(S::IglooAwake), 0.02, 0.09, 0.46, 0.0)], Idle, Now, 0.64),
    shot(Snow, &[Put(Is(S::Snowman), 0.72, 0.10, 0.20, 0.0)], Special, Now, 0.42),
    shot(Room, &[Put(Is(S::Lantern), 0.12, 0.10, 0.13, 0.0), Put(Own, 0.70, 0.11, 0.18, 0.0)], Wave, Now, 0.48),
];

/// The twelve who were never frozen (`story/north.rs`).
fn northern(species: Species) -> bool {
    use Species as A;
    matches!(species, A::Puffin | A::Fox | A::Seal | A::Owl | A::Narwhal | A::Penguin | A::Bear | A::Hare | A::Reindeer | A::Lynx | A::Otter | A::Crab)
}

/// Its third chapter is a walk north, not a sleep.
fn marched(species: Species) -> bool {
    use Species as A;
    matches!(species, A::Trex | A::Yeti | A::Sabertooth | A::Fenrir | A::Minotaur | A::Sloth)
}

/// What stands for the thing its first chapter is about, as near as the
/// stickers have one: the thing itself is on its model.
pub(super) fn keepsake(species: Species) -> Sticker {
    use Species as A;
    match species {
        A::Puffin => S::Salmon,
        A::Fox | A::Seal | A::Otter | A::Crab => S::Shell,
        A::Owl => S::Mailbox,
        A::Narwhal | A::Kraken | A::Megalodon | A::Nessie => S::FishingHole,
        A::Bear | A::Penguin => S::Snowman,
        A::Hare | A::Mammoth => S::Snowdrops,
        A::Reindeer => S::Spruce,
        A::Lynx => S::DeckChair,
        A::Dragon => S::IceBlock1,
        A::Trex => S::AuroraScarf,
        A::Yeti | A::Sabertooth | A::Fenrir => S::Snowballs,
        A::Phoenix | A::Mothman => S::Lantern,
        A::Cerberus => S::Gate,
        A::Minotaur => S::FlagAmber,
        _ => S::PaperStar,
    }
}

/// Where its life before the village was.
fn past(species: Species) -> Place {
    use Species as A;
    match species {
        A::Puffin | A::Dragon => Sky,
        _ if northern(species) => Snow,
        A::Kraken | A::Nessie | A::Megalodon | A::Yeti | A::Sabertooth | A::Fenrir | A::Mothman => Snow,
        _ => Dusk,
    }
}

/// The picture of line `beat` of chapter `chapter`.
pub(super) fn of(species: Species, chapter: usize, beat: usize) -> Shot {
    let north = northern(species);
    let set = match (species, chapter) {
        (Species::Griffin, 0) => &PLANE,
        (Species::Griffin, 1) => &HOARD,
        (Species::Griffin, 2) => &FLUFF,
        (_, 0) => &OBJECT,
        (_, 1) => &BEFORE,
        (_, 2) if north => &CRACK,
        (_, 2) if marched(species) => &MARCH,
        (_, 2) => &WINTER,
        (_, 3) if north => &VILLAGE,
        (_, 3) => &WAKE,
        _ => &LATELY,
    };
    let mut shot = set[beat % set.len()];
    // Never frozen: one size all along.
    if north {
        shot.age = Now;
    }
    if chapter == 1 && species != Species::Griffin {
        // A sky stays a sky; the rest are where it lived.
        shot.place = if shot.place == Sky { Sky } else { past(species) };
    }
    // The sloth ends its walk north asleep.
    if species == Species::Sloth && chapter == 2 && beat % 4 == 3 {
        shot = WINTER[1];
    }
    shot
}

/// The buddy as that picture has it. A stage it hasn't reached stays a
/// surprise (`walk` keeps it in ice), so long ago it is then as it is today.
pub(super) fn at_age(d: &Dressed, age: Age) -> Dressed {
    let (stage, hat) = match age {
        Age::Then if d.stage >= Stage::Elder => (Stage::Elder, None),
        Age::Woke => (Stage::Hatchling, None),
        Age::Then | Age::Now => (d.stage, d.hat),
    };
    Dressed { stage, hat, night: d.night && age == Age::Now, ..*d }
}

/// The paper plane (100 x 70) and the heap of gold (200 x 90).
const PLANE_SVG: &str = r##"<path d="M4 34L96 6L62 64L44 44Z" fill="#dfe9ff" stroke="#101941" stroke-width="4" stroke-linejoin="round"/><path d="M96 6L44 44L42 62L54 52" fill="#a9bdec" stroke="#101941" stroke-width="4" stroke-linejoin="round"/>"##;

fn gold_svg() -> String {
    let coins: String = [(50, 58), (84, 40), (108, 26), (130, 50), (154, 62), (72, 72), (110, 74), (36, 78)]
        .iter()
        .map(|(x, y)| format!(r##"<ellipse cx="{x}" cy="{y}" rx="11" ry="6" fill="#ffe08a" stroke="#101941" stroke-width="2.5"/>"##))
        .collect();
    format!(r##"<path d="M4 88Q40 30 74 44Q102 -8 134 34Q170 30 196 88Z" fill="#ffc654" stroke="#101941" stroke-width="4"/><path d="M4 88Q50 58 92 66T196 88Z" fill="#e8932f"/>{coins}"##)
}

/// Width by height.
fn shape(thing: Thing, species: Species) -> f32 {
    match thing {
        Thing::Is(what) => what.size().x / what.size().y,
        Thing::Own if species == Species::Griffin => 100.0 / 70.0,
        Thing::Own => shape(Thing::Is(keepsake(species)), species),
        Thing::Plane => 100.0 / 70.0,
        Thing::Gold => 200.0 / 90.0,
        Thing::Trail => 100.0 / 40.0,
        Thing::Sun | Thing::Moon => 1.0,
    }
}

/// A thing filling `rect`, which has its shape.
pub(super) fn thing(painter: &Painter, rect: Rect, what: Thing, species: Species, turn: f32) {
    let pose = Pose { angle: turn.to_radians(), ..Pose::default() };
    // A thing turns about its middle, not its foot.
    let about = |rect: Rect| {
        let half = vec2(0.0, rect.height() / 2.0);
        let turned = eframe::egui::emath::Rot2::from_angle(pose.angle) * -half;
        rect.translate(rect.center() - (rect.center_bottom() + turned))
    };
    match what {
        Thing::Is(what) => sticker::paint_in(painter, if turn == 0.0 { rect } else { about(rect) }, what, pose),
        Thing::Own if species == Species::Griffin => thing(painter, rect, Thing::Plane, species, turn),
        Thing::Own => thing(painter, rect, Thing::Is(keepsake(species)), species, turn),
        Thing::Plane => sprite::paint_fixed(painter, "story-plane", [0.0, 0.0, 100.0, 70.0], 2.0, about(rect), pose, |_| PLANE_SVG.to_owned()),
        Thing::Gold => sprite::paint_fixed(painter, "story-gold", [0.0, 0.0, 200.0, 90.0], 2.0, about(rect), pose, |_| gold_svg()),
        Thing::Trail => {
            let at = |x: f32, y: f32| pos2(rect.left() + x / 100.0 * rect.width(), rect.top() + y / 40.0 * rect.height());
            let (from, over, to) = (at(4.0, 12.0), at(40.0, 34.0), at(96.0, 8.0));
            let points: Vec<_> = (0..=30).map(|i| {
                let t = i as f32 / 30.0;
                from.lerp(over, t).lerp(over.lerp(to, t), t)
            }).collect();
            let dash = rect.width() / 26.0;
            painter.extend(Shape::dashed_line(&points, Stroke::new((dash * 0.35).max(1.0), Color32::from_rgb(0x7f, 0xf0, 0xff)), dash, dash));
        }
        Thing::Sun => {
            painter.circle_filled(rect.center(), rect.width() / 2.0, Color32::from_rgb(0xff, 0xdc, 0xa0));
        }
        Thing::Moon => {
            painter.circle_filled(rect.center(), rect.width() / 2.0, Color32::from_rgb(0xee, 0xf4, 0xff));
        }
    }
}

/// The things of `shot`, in the picture `rect`.
pub(super) fn things(painter: &Painter, rect: Rect, shot: &Shot, species: Species) {
    // A wide picture does not make them huge.
    let unit = rect.width().min(rect.height() * 0.75);
    for &Put(what, x, y, wide, turn) in shot.things {
        let size = vec2(wide * unit, wide * unit / shape(what, species));
        let min = pos2(rect.left() + x * rect.width(), rect.bottom() - y * rect.height() - size.y);
        thing(painter, Rect::from_min_size(min, size), what, species, turn);
    }
}
