//! What is the player's own around their igloo: what came from the Snow Market
//! and the village's decorations, each at its own place in the yard, the
//! second igloo with whoever lives there, and what is in their sky.

use banada_core::{
    account::Resident,
    buddy::Glow,
    village::Decor,
};
use banada_ui::{
    buddy::{self as art, Dressed},
    scene::{self, spots::Spot, Layout, SecondIgloo, Shown, Stage},
    sprite::Pose,
    sticker::{self, Sticker},
    village_art::{self, Piece},
    Item,
};
use eframe::egui::{self, pos2, vec2, Painter, Pos2, Rect, Sense};

use super::super::village_row::{self, crossing, finished};
use crate::{
    games::{
        finishes::{self, Finishes, Thing},
        market,
        save::IglooSave,
        village::VillageSave,
    },
    services::stall::Shelf,
    shell::games as games_ui,
};

/// Where a thing of the Snow Market's that stands on the ground goes, and its
/// picture.
pub fn item_spot(item: Item) -> Option<(Spot, Sticker)> {
    Some(match item {
        Item::Sled => (Spot::Sled, Sticker::Sled),
        Item::Snowman => (Spot::Snowman, Sticker::Snowman),
        Item::FishingHole => (Spot::FishingHole, Sticker::FishingHole),
        Item::IceRink => (Spot::IceRink, Sticker::IceRink),
        Item::Mailbox => (Spot::Mailbox, Sticker::Mailbox),
        Item::Snowdrops => (Spot::Snowdrops, Sticker::Snowdrops),
        Item::Campfire => (Spot::Campfire, Sticker::CampfireA),
        _ => return None,
    })
}

/// The same for a village decoration. `glow`: the buddy's, for the flag.
pub fn decor_spot(thing: Decor, glow: Glow) -> Option<(Spot, Sticker)> {
    let spot = match thing {
        Decor::Flag => Spot::Flag,
        Decor::Spruce => Spot::Spruce,
        Decor::SnowLantern => Spot::SnowLantern,
        Decor::Stones => Spot::Stones,
        Decor::Chair => Spot::Chair,
        Decor::FishRack => Spot::FishRack,
        Decor::Fort => Spot::Fort,
        _ => return None,
    };
    Some((spot, scene::keepsake_of(thing, glow)?.0))
}

/// The wind turns the vane this often, and the sky's travellers come by.
const VANE: f64 = 6.5;
/// Where the older buddies stand, the newer first, and how tall.
const OLDER: [scene::Place; 2] = [scene::OLDER_BUDDY, scene::Place::new(scene::Group::Yard, 318.0, 942.0, 105.0)];
/// How large a picture from the owner's stall is, high and at most wide, in
/// the village's units where the scale is 1: on the ground, and in the sky.
const STANDS: (f32, f32) = (158.0, 190.0);
const HANGS: (f32, f32) = (118.0, 235.0);
/// Where the stall's thing in the sky hangs: over the bear's left ear.
const STALL_SKY: (f32, f32) = (430.0, 640.0);

pub struct Yard<'a> {
    pub igloo: &'a IglooSave,
    pub stall: &'a Shelf,
    pub residents: &'a [Resident],
    /// The player's buddy's glow.
    pub glow: Glow,
    pub time: Option<f64>,
    /// Movement is wanted.
    pub moves: bool,
}

fn coat(finishes: &Finishes, thing: Thing) -> u8 {
    finishes::shown(finishes, thing)
}

impl Yard<'_> {
    fn coat(&self, thing: Decor) -> u8 {
        coat(&self.igloo.finishes, Thing::Decor(thing))
    }

    /// Does anything here move by itself?
    pub fn moving(&self) -> bool {
        let village = &self.igloo.village;
        self.igloo.uses(Item::Campfire)
            || self.igloo.uses(Item::Kite)
            || !self.residents.is_empty()
            || [Decor::Chimney, Decor::Vane, Decor::Snowfall, Decor::Balloon, Decor::Terns].into_iter().any(|d| shows(village, d))
    }

    /// Put it all on the stage.
    pub fn add<'s>(&'s self, stage: &mut Stage<'s>) {
        let layout = stage.layout;
        let (igloo, village) = (self.igloo, &self.igloo.village);
        let item = |i: Item| coat(&igloo.finishes, Thing::Item(i));
        if let Some(light) = igloo.dome_light() {
            stage.dome_lights(light, item(light));
        }
        if igloo.uses(Item::PaperStar) {
            stage.paper_star(item(Item::PaperStar));
        }
        for (thing, ..) in market::ground_places(igloo) {
            if let Some((spot, what)) = item_spot(thing) {
                stage.yard(spot, what, Shown { away: false, finish: item(thing) });
            }
        }
        if igloo.uses(Item::PathLamps) {
            for at in scene::PATH_LAMPS {
                stage.thing(Sticker::Lantern, at, Shown { away: false, finish: item(Item::PathLamps) });
            }
        }
        for thing in village.spot() {
            if let Some((spot, what)) = decor_spot(thing, self.glow) {
                stage.yard(spot, what, Shown { away: false, finish: self.coat(thing) });
            }
        }
        if igloo.uses(Item::Kite) {
            stage.kite(item(Item::Kite));
        }
        self.second_igloo(stage);
        self.sky(stage);
        let mut free = Spot::FREE.into_iter();
        for (entry, picture, place) in games_ui::stall_at_home(igloo, self.stall) {
            let (at, (tall, wide), hangs) = match place {
                banada_core::stall::Place::Sky => (scene::Place::new(scene::Group::Yard, STALL_SKY.0, STALL_SKY.1, HANGS.1), HANGS, true),
                banada_core::stall::Place::Ground => {
                    let Some(spot) = free.next() else { continue };
                    (scene::spot(spot), STANDS, false)
                }
            };
            let k = layout.per_unit(at.y);
            let size = games_ui::fit_stall(picture, tall * k, wide * k);
            let foot = layout.to_screen(at.group, at.x, at.y);
            let middle = if hangs { foot } else { foot - vec2(0.0, size.y / 2.0) };
            let rect = Rect::from_center_size(middle, size);
            let moves = self.moves;
            let draw = move |painter: &Painter| games_ui::draw_stall(painter, entry, picture, rect, moves);
            if hangs {
                stage.add(at, draw);
            } else {
                stage.custom(at, size.x, draw);
            }
        }
    }

    fn second_igloo<'s>(&'s self, stage: &mut Stage<'s>) {
        let village = &self.igloo.village;
        let bought = |d: Decor| village.spot().contains(&d).then(|| self.coat(d));
        let turned = self.time.is_some_and(|t| (t / VANE) as u64 % 3 == 1);
        let second = SecondIgloo {
            chimney: bought(Decor::Chimney),
            vane: bought(Decor::Vane).map(|c| (c, turned)),
            window: bought(Decor::Window).map(|c| (c, true)),
        };
        if self.residents.is_empty() && second == SecondIgloo::default() {
            return;
        }
        stage.second_igloo(second);
        for (n, (resident, at)) in self.residents.iter().rev().zip(OLDER).enumerate() {
            let dressed = Dressed::plain(resident.buddy);
            let size = at.width * stage.layout.per_unit(at.y) / 0.92;
            let angle = self.time.map_or(0.0, |time| wave(time, n).0);
            stage.stand_buddy(dressed, at, size, move |painter, ground| {
                art::paint_buddy(painter, &dressed, ground + vec2(0.0, art::feet(size)), size, Pose { angle, ..Pose::default() });
            });
        }
    }

    /// The crossing balloon and terns.
    fn sky(&self, stage: &mut Stage) {
        let village = &self.igloo.village;
        let width = stage.layout.map.x;
        // How far across, from off one edge to off the other; `None`: away.
        let along = |period, lasts, still: f32| match self.time {
            Some(t) => crossing(t, period, lasts, 20.0).ok(),
            None => Some(still),
        };
        if village.uses(Decor::Balloon) {
            let home = stage.layout.balloon_at().x;
            let (from, to) = (width + 100.0, -100.0);
            if let Some(p) = along(240.0, 60.0, (from - home) / (from - to)) {
                let bob = self.time.map_or(0.0, |t| (t * 0.7).sin() as f32 * 6.0);
                stage.balloon(from + (to - from) * p - home, bob, self.coat(Decor::Balloon));
            }
        }
        if village.uses(Decor::Terns) {
            let home = stage.layout.terns_at()[1].x;
            let (from, to) = (-100.0, width + 100.0);
            if let Some(p) = along(90.0, 45.0, (home - from) / (to - from)) {
                stage.terns(from + (to - from) * p - home, self.coat(Decor::Terns));
            }
        }
    }

    /// Their hover words, over the older buddies.
    pub fn name_older(&self, ui: &mut egui::Ui, layout: &Layout) {
        for (n, (resident, at)) in self.residents.iter().rev().zip(OLDER).enumerate() {
            let high = at.width * layout.per_unit(at.y);
            let foot = layout.to_screen(at.group, at.x, at.y);
            let hit = Rect::from_min_max(foot - vec2(high * 0.4, high), foot + vec2(high * 0.4, 0.0));
            let words = format!("{} lives in the village now", resident.name);
            let response = ui.interact(hit, ui.scope_id().with(("resident", n)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
            response.on_hover_text(words);
        }
    }

    /// How soon an older buddy's wave needs drawing again.
    pub fn next_wave(&self) -> Option<f64> {
        let time = self.time?;
        (0..self.residents.len().min(OLDER.len())).map(|n| wave(time, n).1).reduce(f64::min)
    }

    /// What lies flat under everything: the paw trail or the boardwalk, and the
    /// bunting between the `igloos` of neighbours.
    pub fn paths<'s>(&'s self, stage: &mut Stage<'s>, igloos: &[Rect]) {
        let layout = stage.layout;
        let s = layout.scale;
        let Some(path) = self.igloo.village.path() else { return };
        let time = self.time;
        let steps = layout.yard_walk(if path == Decor::Boardwalk { 56.0 } else { 70.0 });
        let pairs = neighbours(igloos, s);
        stage.lay(move |painter| {
            finished(painter, &self.igloo.finishes, path, time, |painter| match path {
                Decor::Boardwalk => {
                    for at in &steps {
                        let size = Sticker::Boardwalk.units() * (70.0 * s / Sticker::Boardwalk.units().x);
                        sticker::paint_in(painter, Rect::from_center_size(*at, size), Sticker::Boardwalk, Pose::default());
                    }
                }
                Decor::Paws => {
                    for (i, at) in steps.iter().enumerate() {
                        let aside = if i % 2 == 0 { -12.0 } else { 12.0 };
                        village_art::paint_small(painter, Piece::Paw, *at + vec2(0.0, aside * s), 40.0 * s, Pose::default());
                    }
                }
                _ => {
                    for (a, b) in &pairs {
                        let ground = (a.bottom() + b.bottom()) / 2.0;
                        village_row::paint_bunting(painter, &[*a, *b], ground, a.width() / 84.0);
                    }
                }
            });
        });
    }

    /// What is in front of everything: snow falling, and the use-once things at
    /// the player's own door and buddy (`foot`, `k` of its stage). `lantern`,
    /// `sparkler`, `cocoa`: which of them they have.
    #[allow(clippy::too_many_arguments)]
    pub fn front(&self, painter: &Painter, layout: &Layout, foot: Pos2, k: f32, lantern: bool, sparkler: bool, cocoa: bool) {
        let s = layout.scale;
        if self.igloo.village.uses(Decor::Snowfall) {
            let area = layout.scene;
            finished(painter, &self.igloo.finishes, Decor::Snowfall, self.time, |painter| {
                for i in 0..36 {
                    let n = f64::from(i);
                    let fall = self.time.map_or(n * 0.618, |t| n * 0.618 + t * (0.02 + 0.005 * f64::from(i % 3))) % 1.0;
                    let sway = self.time.map_or(0.0, |t| (t * 0.8 + n).sin() as f32 * 8.0 * s);
                    let x = area.left() + (i as f32 + 0.5 + 0.4 * (n * 2.3).sin() as f32) / 36.0 * area.width() + sway;
                    let size = (22.0 + 8.0 * (i % 3) as f32) * s;
                    let at = pos2(x, area.top() + fall as f32 * area.height());
                    village_art::paint_small(painter, Piece::Flake { violet: i % 2 == 1 }, at, size, Pose { alpha: 0.8, ..Pose::default() });
                }
            });
        }
        if cocoa {
            let door = layout.to_screen(scene::Group::Yard, 805.0, 1062.0);
            village_row::paint_mug(painter, door.x, door.y, k);
        }
        if sparkler {
            village_row::paint_sparkler(painter, foot, k, self.time);
        }
        if lantern {
            let top = layout.to_screen(scene::Group::Yard, 640.0, 520.0);
            village_row::paint_lantern(painter, top.x, top.y, 130.0 * s, self.time);
        }
    }
}

/// Is this decoration out where Home shows it?
fn shows(village: &VillageSave, thing: Decor) -> bool {
    village.uses(thing)
}

/// An older buddy's wave now and then, each at its own time: the angle, and how
/// soon to draw again.
fn wave(time: f64, n: usize) -> (f32, f64) {
    const EVERY: f64 = 9.0;
    let into = (time + n as f64 * 3.7) % EVERY;
    if into < 1.2 { ((into * 16.0).sin() as f32 * 0.16, 1.0 / 30.0) } else { (0.0, EVERY - into) }
}

/// Little igloos close enough to string bunting between, as their bunting's
/// pictures.
fn neighbours(igloos: &[Rect], s: f32) -> Vec<(Rect, Rect)> {
    let mut across = igloos.to_vec();
    across.sort_by(|a, b| a.left().total_cmp(&b.left()));
    across
        .windows(2)
        .filter(|w| (w[1].bottom() - w[0].bottom()).abs() < 90.0 * s && w[1].left() - w[0].right() < 420.0 * s && w[1].left() > w[0].right())
        .map(|w| (w[0], w[1]))
        .collect()
}

/// The use-once things that are the player's own to show.
pub(super) fn once(place: Option<&super::super::lineup::Place>) -> (bool, bool, bool) {
    place.map_or((false, false, false), |p| (p.lantern, p.sparkler, !p.cocoa.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::village::Place;

    #[test]
    fn every_thing_that_stands_has_a_place_of_its_own() {
        let items = Item::ALL.iter().filter(|i| i.on_the_ground()).map(|i| item_spot(*i).unwrap_or_else(|| panic!("{i:?}")).0);
        let decor = Decor::ALL
            .iter()
            .filter(|d| d.place() == Place::Spot && !d.on_igloo())
            .map(|d| decor_spot(*d, Glow::Cyan).unwrap_or_else(|| panic!("{d:?}")).0);
        let mut all: Vec<Spot> = items.chain(decor).collect();
        let many = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), many, "no two share one");
        assert_eq!(all, Spot::ALL.iter().copied().filter(|s| !s.is_free()).collect::<Vec<_>>());
    }
}
