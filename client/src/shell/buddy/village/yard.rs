//! What is the player's own around their igloo: what came from the Snow Market
//! and the village's decorations, each at its own place in the yard, the
//! second igloo with whoever lives there, and what is in their sky.

use banada_core::{account::Resident, buddy::Glow, stall::Picture, village::Decor};
use banada_ui::{
    self as kit,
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
        finishes::{self, Finishes},
        save::IglooSave,
        village::VillageSave,
        yard as rules,
    },
    services::stall::{Entry, Shelf},
    shell::games as games_ui,
};

/// The picture of a thing from the Snow Market or the village that stands in
/// the yard. `glow`: the buddy's, for the flag.
fn picture(thing: finishes::Thing, glow: Glow) -> Option<Sticker> {
    Some(match thing {
        finishes::Thing::Item(item) => match item {
            Item::Sled => Sticker::Sled,
            Item::Snowman => Sticker::Snowman,
            Item::FishingHole => Sticker::FishingHole,
            Item::IceRink => Sticker::IceRink,
            Item::Mailbox => Sticker::Mailbox,
            Item::Snowdrops => Sticker::Snowdrops,
            Item::Campfire => Sticker::CampfireA,
            _ => return None,
        },
        finishes::Thing::Decor(decor) => scene::keepsake_of(decor, glow)?.0,
    })
}

/// How a thing in the yard looks.
#[derive(Clone, Copy)]
pub enum Look<'a> {
    /// And the finish it is in.
    Sticker(Sticker, u8),
    Stall(&'a Entry, &'a Picture),
}

/// Where a thing stands when it is at `spot`: it keeps its own width.
fn place(thing: &rules::Thing, spot: Spot) -> scene::Place {
    scene::Place {
        width: thing.home().map_or(spot.width(), Spot::width),
        ..scene::spot(spot)
    }
}

/// The wind turns the vane this often, and the sky's travellers come by.
const VANE: f64 = 6.5;
/// How far from the left the balloon starts to climb, in map units.
const BALLOON_CLIMBS: f32 = 1250.0;
/// Where the older buddies stand, the newer first, and how tall.
const OLDER: [scene::Place; 2] = [
    scene::OLDER_BUDDY,
    scene::Place::new(scene::Group::Yard, 318.0, 942.0, 105.0),
];
/// How large a picture from the owner's stall is, high and at most wide, in
/// the village's units where the scale is 1: on the ground, and in the sky.
const STANDS: (f32, f32) = (158.0, 190.0);
const HANGS: (f32, f32) = (118.0, 235.0);
/// Where the stall's thing in the sky hangs: over the bear's left ear.
const STALL_SKY: (f32, f32) = (430.0, 640.0);

pub struct Yard<'a> {
    pub igloo: &'a IglooSave,
    pub stall: &'a Shelf,
    /// What is out, and where (`games::yard::standing`).
    pub standing: &'a [(rules::Thing, Spot)],
    /// Picked up in Arrange: it isn't drawn in its place.
    pub held: Option<&'a rules::Thing>,
    pub residents: &'a [Resident],
    /// The player's buddy's glow.
    pub glow: Glow,
    pub time: Option<f64>,
    /// Movement is wanted.
    pub moves: bool,
}

fn coat(finishes: &Finishes, thing: finishes::Thing) -> u8 {
    finishes::shown(finishes, thing)
}

impl<'a> Yard<'a> {
    fn coat(&self, thing: Decor) -> u8 {
        coat(&self.igloo.finishes, finishes::Thing::Decor(thing))
    }

    /// Does anything here move by itself?
    pub fn moving(&self) -> bool {
        let village = &self.igloo.village;
        self.igloo.uses(Item::Campfire)
            || self.igloo.uses(Item::Kite)
            || !self.residents.is_empty()
            || [
                Decor::Chimney,
                Decor::Vane,
                Decor::Snowfall,
                Decor::Balloon,
                Decor::Terns,
            ]
            .into_iter()
            .any(|d| shows(village, d))
    }

    /// Put it all on the stage.
    pub fn add<'s>(&'s self, stage: &mut Stage<'s>)
    where
        'a: 's,
    {
        let layout = stage.layout;
        let igloo = self.igloo;
        let item = |i: Item| coat(&igloo.finishes, finishes::Thing::Item(i));
        if let Some(light) = igloo.dome_light() {
            stage.dome_lights(light, item(light));
        }
        if igloo.uses(Item::PaperStar) {
            stage.paper_star(item(Item::PaperStar));
        }
        if igloo.uses(Item::PathLamps) {
            for at in scene::PATH_LAMPS {
                stage.thing(
                    Sticker::Lantern,
                    at,
                    Shown {
                        away: false,
                        finish: item(Item::PathLamps),
                    },
                );
            }
        }
        if igloo.uses(Item::Kite) {
            stage.kite(item(Item::Kite));
        }
        self.second_igloo(stage);
        self.sky(stage);
        for (thing, spot) in self.standing.iter().filter(|(t, _)| self.held != Some(t)) {
            let Some(look) = self.look(thing) else {
                continue;
            };
            let at = place(thing, *spot);
            match look {
                Look::Sticker(what, finish) => stage.thing(
                    what,
                    at,
                    Shown {
                        away: false,
                        finish,
                    },
                ),
                Look::Stall(..) => {
                    let rect = self.rect(layout, thing, look, *spot);
                    stage.custom(at, rect.width(), move |painter| {
                        self.paint(painter, look, rect)
                    });
                }
            }
        }
        for (entry, picture, hung) in games_ui::stall_at_home(igloo, self.stall) {
            if hung != banada_core::stall::Place::Sky {
                continue;
            }
            let at = scene::Place::new(scene::Group::Yard, STALL_SKY.0, STALL_SKY.1, HANGS.1);
            let k = layout.per_unit(at.y);
            let size = games_ui::fit_stall(picture, HANGS.0 * k, HANGS.1 * k);
            let rect = Rect::from_center_size(layout.to_screen(at.group, at.x, at.y), size);
            stage.add(at, move |painter| {
                self.paint(painter, Look::Stall(entry, picture), rect)
            });
        }
    }

    pub fn look(&self, thing: &rules::Thing) -> Option<Look<'a>> {
        Some(match thing {
            rules::Thing::Own(own) => {
                Look::Sticker(picture(*own, self.glow)?, coat(&self.igloo.finishes, *own))
            }
            rules::Thing::Stall(id) => {
                let entry = self.stall.entry(id)?;
                Look::Stall(entry, entry.picture.as_deref()?)
            }
        })
    }

    /// Its picture's place on screen when it stands at `spot`.
    pub fn rect(&self, layout: &Layout, thing: &rules::Thing, look: Look, spot: Spot) -> Rect {
        let at = place(thing, spot);
        let size = match look {
            Look::Sticker(what, _) => return layout.rect(at, what.size()),
            Look::Stall(_, picture) => {
                let k = layout.per_unit(at.y);
                games_ui::fit_stall(picture, STANDS.0 * k, STANDS.1 * k)
            }
        };
        Rect::from_min_size(
            layout.to_screen(at.group, at.x, at.y) - vec2(size.x / 2.0, size.y),
            size,
        )
    }

    /// Its picture alone, in `rect`: for the tray and for what is dragged.
    pub fn paint(&self, painter: &Painter, look: Look, rect: Rect) {
        match look {
            Look::Sticker(what, finish) => {
                kit::finish::paint(painter, finish, self.time, |painter| {
                    sticker::paint_in(painter, rect, what, Pose::default());
                })
            }
            Look::Stall(entry, picture) => {
                games_ui::draw_stall(painter, entry, picture, rect, self.moves)
            }
        }
    }

    fn second_igloo<'s>(&'s self, stage: &mut Stage<'s>) {
        let village = &self.igloo.village;
        let bought = |d: Decor| village.uses(d).then(|| self.coat(d));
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
                art::paint_buddy(
                    painter,
                    &dressed,
                    ground + vec2(0.0, art::feet(size)),
                    size,
                    Pose {
                        angle,
                        ..Pose::default()
                    },
                );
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
                let x = from + (to - from) * p;
                // It climbs out of sight before the words at the top left.
                let climb = (BALLOON_CLIMBS - x).max(0.0) * 0.8;
                stage.balloon(x - home, bob - climb, self.coat(Decor::Balloon));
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
            let hit =
                Rect::from_min_max(foot - vec2(high * 0.4, high), foot + vec2(high * 0.4, 0.0));
            let words = format!("{} lives in the village now", resident.name);
            let response = ui.interact(hit, ui.scope_id().with(("resident", n)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
            response.on_hover_text(words);
        }
    }

    /// How soon an older buddy's wave needs drawing again.
    pub fn next_wave(&self) -> Option<f64> {
        let time = self.time?;
        (0..self.residents.len().min(OLDER.len()))
            .map(|n| wave(time, n).1)
            .reduce(f64::min)
    }

    /// What lies flat under everything: the paw trail or the boardwalk, and the
    /// bunting between the `igloos` of neighbours.
    pub fn paths<'s>(&'s self, stage: &mut Stage<'s>, igloos: &[Rect]) {
        let layout = stage.layout;
        let s = layout.scale;
        let Some(path) = self.igloo.village.path() else {
            return;
        };
        let time = self.time;
        let steps = layout.yard_walk(if path == Decor::Boardwalk { 56.0 } else { 70.0 });
        let pairs = neighbours(igloos, s);
        stage.lay(move |painter| {
            finished(
                painter,
                &self.igloo.finishes,
                path,
                time,
                |painter| match path {
                    Decor::Boardwalk => {
                        for at in &steps {
                            let size = Sticker::Boardwalk.units()
                                * (70.0 * s / Sticker::Boardwalk.units().x);
                            sticker::paint_in(
                                painter,
                                Rect::from_center_size(*at, size),
                                Sticker::Boardwalk,
                                Pose::default(),
                            );
                        }
                    }
                    Decor::Paws => {
                        for (i, at) in steps.iter().enumerate() {
                            let aside = if i % 2 == 0 { -12.0 } else { 12.0 };
                            village_art::paint_small(
                                painter,
                                Piece::Paw,
                                *at + vec2(0.0, aside * s),
                                40.0 * s,
                                Pose::default(),
                            );
                        }
                    }
                    _ => {
                        for (a, b) in &pairs {
                            let ground = (a.bottom() + b.bottom()) / 2.0;
                            village_row::paint_bunting(
                                painter,
                                &[*a, *b],
                                ground,
                                a.width() / 84.0,
                            );
                        }
                    }
                },
            );
        });
    }

    /// What is in front of everything: snow falling, and the use-once things at
    /// the player's own door and buddy (`foot`, `k` of its stage). `lantern`,
    /// `sparkler`, `cocoa`: which of them they have.
    #[allow(clippy::too_many_arguments)]
    pub fn front(
        &self,
        painter: &Painter,
        layout: &Layout,
        foot: Pos2,
        k: f32,
        lantern: bool,
        sparkler: bool,
        cocoa: bool,
    ) {
        let s = layout.scale;
        if self.igloo.village.uses(Decor::Snowfall) {
            let area = layout.scene;
            finished(
                painter,
                &self.igloo.finishes,
                Decor::Snowfall,
                self.time,
                |painter| {
                    for i in 0..36 {
                        let n = f64::from(i);
                        let fall = self.time.map_or(n * 0.618, |t| {
                            n * 0.618 + t * (0.02 + 0.005 * f64::from(i % 3))
                        }) % 1.0;
                        let sway = self
                            .time
                            .map_or(0.0, |t| (t * 0.8 + n).sin() as f32 * 8.0 * s);
                        let x = area.left()
                            + (i as f32 + 0.5 + 0.4 * (n * 2.3).sin() as f32) / 36.0 * area.width()
                            + sway;
                        let size = (22.0 + 8.0 * (i % 3) as f32) * s;
                        let at = pos2(x, area.top() + fall as f32 * area.height());
                        village_art::paint_small(
                            painter,
                            Piece::Flake { violet: i % 2 == 1 },
                            at,
                            size,
                            Pose {
                                alpha: 0.8,
                                ..Pose::default()
                            },
                        );
                    }
                },
            );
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
    if into < 1.2 {
        ((into * 16.0).sin() as f32 * 0.16, 1.0 / 30.0)
    } else {
        (0.0, EVERY - into)
    }
}

/// Little igloos close enough to string bunting between, as their bunting's
/// pictures.
fn neighbours(igloos: &[Rect], s: f32) -> Vec<(Rect, Rect)> {
    let mut across = igloos.to_vec();
    across.sort_by(|a, b| a.left().total_cmp(&b.left()));
    across
        .windows(2)
        .filter(|w| {
            (w[1].bottom() - w[0].bottom()).abs() < 90.0 * s
                && w[1].left() - w[0].right() < 420.0 * s
                && w[1].left() > w[0].right()
        })
        .map(|w| (w[0], w[1]))
        .collect()
}

/// The use-once things that are the player's own to show.
pub(super) fn once(place: Option<&super::super::lineup::Place>) -> (bool, bool, bool) {
    place.map_or((false, false, false), |p| {
        (p.lantern, p.sparkler, !p.cocoa.is_empty())
    })
}
