//! What stands in the village and the light each thing gives: the player's
//! igloo, the yard, the friends' plots and what the group raised. The caller
//! says what there is; where it goes and how it is lit is here.

use banada_core::{
    buddy::Glow,
    village::{Decor, Goal, Project},
};
use eframe::egui::{vec2, Color32, Pos2, Rect};

use super::{
    layout::{depth, Group, Place},
    light::FLAT,
    palette::ink,
    places,
    plate::Plate,
    plots::Plot,
    spots::Spot,
    stand::{Shown, Stage},
};
use crate::{
    buddy::Dressed,
    finish, igloo_art,
    sticker::{self, Sticker},
    tokens::{look, Look},
    Item,
};

/// What a project looks like: the thing itself, and the bell that hangs in
/// its frame.
pub fn project_sticker(project: Project) -> Sticker {
    match project {
        Project::Arch => Sticker::Gate,
        Project::GreatSpruce => Sticker::GreatSpruce,
        Project::Bell => Sticker::BellFrame,
        Project::Bandstand => Sticker::Bandstand,
        Project::Walrus => Sticker::SnowWalrus,
        Project::Wish => Sticker::WishingHole,
    }
}

pub fn goal_sticker(goal: Goal) -> Sticker {
    match goal {
        Goal::Lighthouse => Sticker::Lighthouse,
        Goal::LongTable => Sticker::LongTable,
        Goal::Harbour => Sticker::Harbour,
    }
}

/// A friend as their plot shows them.
pub struct Neighbour {
    pub name: String,
    pub line: String,
    /// Their buddy's glow: the igloo's colour and the plate's.
    pub glow: Glow,
    pub away: bool,
    /// Doing what the line says right now.
    pub live: bool,
    /// Their buddy, when they are in.
    pub buddy: Option<Dressed>,
    /// The thing they chose to show.
    pub keepsake: Option<(Sticker, f32)>,
}

/// What of a project moves.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Lively {
    /// The bell's angle.
    pub swing: f32,
}

/// What was bought for the second igloo: each its finish.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct SecondIgloo {
    pub chimney: Option<u8>,
    /// And whether the wind has turned it round.
    pub vane: Option<(u8, bool)>,
    /// And whether it is lit.
    pub window: Option<(u8, bool)>,
}

/// A spot thing a friend shows: its picture, and how wide it stands. `None`:
/// it is on their igloo, or nowhere on the ground.
pub fn keepsake_of(thing: Decor, glow: Glow) -> Option<(Sticker, f32)> {
    Some(match thing {
        Decor::Flag => (
            match glow {
                Glow::Cyan => Sticker::FlagCyan,
                Glow::Amber => Sticker::FlagAmber,
                Glow::Violet => Sticker::FlagViolet,
                Glow::Mint => Sticker::FlagMint,
            },
            120.0,
        ),
        Decor::Spruce => (Sticker::Spruce, 150.0),
        Decor::SnowLantern => (Sticker::SnowLantern, 130.0),
        Decor::Stones => (Sticker::StoneStack, 120.0),
        Decor::Chair => (Sticker::DeckChair, 135.0),
        Decor::FishRack => (Sticker::FishRack, 170.0),
        Decor::Fort => (Sticker::SnowFort, 180.0),
        _ => return None,
    })
}

fn glow_of(look: &Look, glow: Glow) -> Color32 {
    match glow {
        Glow::Cyan => look.cyan,
        Glow::Amber => look.amber,
        Glow::Violet => look.violet,
        Glow::Mint => look.mint,
    }
}

impl<'a> Stage<'a> {
    fn glow(&mut self, at: Place, radius: f32, color: Color32, strength: f32, tall: f32) {
        self.lights.glow(self.layout, at, radius, color, strength, tall);
    }

    /// The player's igloo, asleep or awake.
    pub fn home(&mut self, awake: bool) {
        let home = places::HOME;
        let what = if awake { Sticker::IglooAwake } else { Sticker::IglooAsleep };
        self.sticker(what, home, Shown::default());
        if awake {
            self.glow(home.moved(-45.0, 26.0), 300.0, ink::WARM, 0.8, FLAT);
            self.glow(home.moved(-45.0, -75.0), 110.0, ink::WARM, 0.55, 0.9);
        }
    }

    /// Where the player's igloo's picture is on screen.
    pub fn home_rect(&self) -> Rect {
        self.layout.rect(places::HOME, Sticker::IglooAwake.size())
    }

    /// Where the name over the player's igloo goes. `star`: the paper star is
    /// on top, under it.
    pub fn home_name(&self, star: bool) -> Pos2 {
        let top = self.home_top();
        self.layout.to_screen(Group::Yard, places::HOME.x, top - if star { 32.0 } else { 8.0 })
    }

    /// A set of the Snow Market's lights over the dome, in the finish `coat`.
    pub fn dome_lights(&mut self, item: Item, coat: u8) {
        let dome = crate::buddy::igloo_box(self.home_rect());
        let time = self.time;
        self.add(places::HOME.moved(0.0, 1.0), move |painter| {
            finish::paint(painter, coat, time, |painter| igloo_art::paint_lights(painter, item, dome));
        });
    }

    /// The paper star on the dome.
    pub fn paper_star(&mut self, coat: u8) {
        let top = self.home_top() - 38.0;
        self.hung(Sticker::PaperStar, Place::new(Group::Yard, places::HOME.x, top, 62.0), 0.0, places::HOME.y + 2.0, coat);
    }

    /// The igloo older buddies live in, with what was bought for it.
    pub fn second_igloo(&mut self, bought: SecondIgloo) {
        let at = places::SECOND_IGLOO;
        let what = Sticker::LittleCyan;
        self.sticker(what, at, Shown::default());
        let width = at.width * depth(at.y);
        let high = width * what.size().y / what.size().x;
        self.glow(at.moved(-width * 0.23, 4.0), width * 0.6, ink::WARM, 0.7, FLAT);
        if let Some((coat, lit)) = bought.window {
            let pane = if lit { Sticker::IceWindow } else { Sticker::IceWindowDark };
            self.hung(pane, Place::new(at.group, at.x - width * 0.27, at.y - high * 0.5, width * 0.2), 0.0, at.y + 1.0, coat);
        }
        if let Some(coat) = bought.chimney {
            let pipe = Place::new(at.group, 262.0, at.y - high * 1.24, width * 0.2);
            self.hung(Sticker::Stovepipe, pipe, 0.0, at.y, coat);
            self.smoke(pipe, 0.7);
        }
        if let Some((coat, turned)) = bought.vane {
            let s = self.layout.scale;
            let [a, b] = [1.1, 0.85].map(|k| self.layout.to_screen(at.group, 352.0, at.y - high * k));
            self.add(at.moved(0.0, -1.0), move |painter| {
                painter.line_segment([a, b], (7.0 * s, Color32::from_rgb(0xb9, 0x84, 0x52)));
            });
            let fish = Place::new(at.group, 352.0, at.y - high * 1.3, width * 0.25);
            // The wind turns it round.
            self.hung_turned(Sticker::VaneFish, fish, 0.0, at.y, coat, turned);
        }
    }

    /// The kite on its line from beside the second igloo.
    pub fn kite(&mut self, coat: u8) {
        let layout = self.layout;
        let top = layout.kite_at();
        let lean = self.time.map_or(0.0, |t| (t * 0.8).sin() as f32 * 0.06);
        let s = layout.scale;
        let screen = move |x: f32, y: f32| layout.scene.min + vec2(x, y) * s;
        let start = screen(top.x + 12.0, top.y + 225.0);
        let yard = layout.offset(Group::Yard);
        let end = screen(392.0 + yard.x, 850.0 + yard.y);
        let handles = [screen(top.x, top.y + 360.0), screen(440.0 + yard.x, 760.0 + yard.y)];
        self.add(Place::new(Group::Yard, 392.0, 700.0, 0.0), move |painter| {
            let string = eframe::egui::epaint::CubicBezierShape::from_points_stroke(
                [start, handles[0], handles[1], end],
                false,
                Color32::TRANSPARENT,
                eframe::egui::Stroke::new(2.5 * s, Color32::from_rgb(0xcf, 0xea, 0xff).gamma_multiply(0.75)),
            );
            painter.add(string);
        });
        self.hung(Sticker::Kite, Place::new(Group::Map, top.x, top.y, 122.0), 0.25 + lean, 701.0, coat);
    }

    /// The balloon, `across` map units along from its own place and `down`
    /// from it.
    pub fn balloon(&mut self, across: f32, down: f32, coat: u8) {
        let at = self.layout.balloon_at();
        self.hung(Sticker::Balloon, Place::new(Group::Map, at.x + across, at.y + down, 120.0), 0.0, 3.0, coat);
    }

    /// The line of terns, `across` map units along from its own place.
    pub fn terns(&mut self, across: f32, coat: u8) {
        for tern in self.layout.terns_at() {
            self.hung(Sticker::Tern, Place::new(Group::Map, tern.x + across, tern.y, 46.0), 0.0, 3.0, coat);
        }
    }

    /// A picture that hangs or flies: `at` its top middle and width, with no
    /// ground under it. `turn` leans it about its middle, `row` is how far down
    /// it stands among the things, `coat` is its finish.
    pub fn hung(&mut self, what: Sticker, at: Place, turn: f32, row: f32, coat: u8) {
        self.hung_turned(what, at, turn, row, coat, false);
    }

    /// `hung`, mirrored if `turned`.
    fn hung_turned(&mut self, what: Sticker, at: Place, turn: f32, row: f32, coat: u8, turned: bool) {
        let width = at.width * self.layout.scale;
        let size = vec2(width, width * what.size().y / what.size().x);
        let top = self.layout.to_screen(at.group, at.x, at.y);
        let rect = Rect::from_min_size(top - vec2(size.x / 2.0, 0.0), size);
        let spin = eframe::egui::emath::Rot2::from_angle(turn);
        let way = if turned { -1.0 } else { 1.0 };
        let time = self.time;
        self.add(Place { y: row, ..at }, move |painter| {
            let middle = rect.center();
            let warp = |p: Pos2| {
                let from = p - middle;
                middle + spin * vec2(from.x * way, from.y)
            };
            finish::paint(painter, coat, time, |painter| sticker::paint_warped(painter, rect, what, Color32::WHITE, warp));
        });
    }

    /// Something bought, at its place in the yard (or `at`, if moved), with
    /// the light it gives. `shown.finish` is the one it was bought in.
    pub fn thing(&mut self, what: Sticker, at: Place, shown: Shown) {
        // The campfire's flame changes its shape.
        let what = match what {
            Sticker::CampfireA if self.time.is_some_and(|t| (t * 2.5) as i64 % 2 == 1) => Sticker::CampfireB,
            other => other,
        };
        let rect = self.sticker(what, at, shown);
        match what {
            Sticker::CampfireA | Sticker::CampfireB => {
                self.glow(at.moved(0.0, -15.0), 380.0, ink::FIRE, 0.95, FLAT);
                self.glow(at.moved(0.0, -50.0), 120.0, ink::FIRE, 0.7, 1.0);
            }
            Sticker::SnowLantern => self.glow(at.moved(0.0, -57.0), 95.0, ink::WARM, 0.6, 0.9),
            Sticker::Lantern => {
                let flame = rect.height() * 0.68 / self.layout.scale;
                self.glow(at.moved(0.0, -flame), 110.0, ink::WARM, 0.65, 0.9);
            }
            _ => {}
        }
    }

    /// A friend's plot: their igloo, lit and smoking while they are in, their
    /// buddy and chosen thing, and their name over the roof.
    pub fn neighbour(&mut self, plot: Plot, n: Neighbour) {
        if let Some((keepsake, width)) = n.keepsake {
            self.thing(keepsake, Place { width, ..plot.keepsake }, Shown { away: n.away, finish: 0 });
        }
        self.neighbour_house(plot, n.glow, n.away);
        if let Some(buddy) = n.buddy {
            self.buddy(buddy, plot.buddy);
        }
        let colour = glow_of(look(), n.glow);
        let mut plate = Plate::new(n.name, n.line, colour);
        (plate.away, plate.live) = (n.away, n.live);
        if let Some(more) = plot.more {
            (plate.name, plate.line, plate.live) = (format!("+{more}"), "more friends".to_owned(), false);
        }
        self.plate(self.roof(plot), plate);
    }

    /// The little igloo of a plot, in its buddy's `glow`: lit and smoking
    /// unless they are `away`. Gives where its picture is.
    pub fn neighbour_house(&mut self, plot: Plot, glow: Glow, away: bool) -> Rect {
        let at = plot.igloo;
        let what = match (glow, away) {
            (Glow::Cyan, false) => Sticker::LittleCyan,
            (Glow::Amber, false) => Sticker::LittleAmber,
            (Glow::Violet, false) => Sticker::LittleViolet,
            (Glow::Mint, false) => Sticker::LittleMint,
            (Glow::Cyan, true) => Sticker::LittleCyanAway,
            (Glow::Amber, true) => Sticker::LittleAmberAway,
            (Glow::Violet, true) => Sticker::LittleVioletAway,
            (Glow::Mint, true) => Sticker::LittleMintAway,
        };
        // An empty one has a picture of its own, dimmer already.
        let rect = self.sticker(what, at, Shown::default());
        let width = at.width * depth(at.y);
        if !away {
            self.glow(at.moved(-width * 0.23, 8.0), width * 0.62, ink::WARM, 0.75, FLAT);
            self.glow(at.moved(-width * 0.23, -width * 0.14), width * 0.2, ink::WARM, 0.75, 1.0);
            self.smoke(at.moved(0.0, -width * 0.66), depth(at.y));
        }
        rect
    }

    /// Where the name over a plot goes.
    pub fn roof(&self, plot: Plot) -> Pos2 {
        let at = plot.igloo;
        let width = at.width * depth(at.y);
        self.layout.to_screen(at.group, at.x, at.y - width * 0.67 - 10.0)
    }

    /// A project the group finished. `name` is the village's, lit on the gate.
    pub fn project(&mut self, project: Project, name: &str, lively: Lively) {
        let at = places::project(project);
        let what = project_sticker(project);
        let rect = self.sticker(what, at, Shown::default());
        match project {
            Project::Arch => {
                self.glow(at.moved(0.0, -8.0), 300.0, ink::WARM, 0.4, FLAT);
                self.sign_name(at, rect, name.to_owned());
            }
            Project::GreatSpruce => {
                self.glow(at.moved(0.0, 58.0), 560.0, ink::GOLD, 0.75, FLAT);
                // The star.
                self.glow(at.moved(0.0, -rect.height() / self.layout.scale * 0.92), 150.0, ink::WARM, 0.9, 1.0);
            }
            Project::Bell => {
                let high = rect.height() / self.layout.scale;
                let bell = Place { y: at.y - high * 0.6, width: at.width * depth(at.y) * 0.36, ..at };
                self.hung(Sticker::Bell, bell, lively.swing, at.y, 0);
                self.glow(at.moved(0.0, -high * 0.35), 120.0, ink::WARM, 0.6, 1.0);
            }
            Project::Bandstand => self.glow(at.moved(0.0, -15.0), 250.0, ink::WARM, 0.45, FLAT),
            Project::Walrus | Project::Wish => {}
        }
    }

    /// The lamps strung over the square, from the bandstand by the spruce to
    /// the bell: up once all three stand.
    pub fn square_lamps(&mut self) {
        for (from, to, sag) in [((1415.0, 630.0), (1786.0, 480.0), 48.0), ((1794.0, 480.0), (2140.0, 602.0), 46.0)] {
            self.lamps(Place::new(Group::Village, from.0, from.1, 0.0), to, sag, 42.0, 1.0, 813.0);
        }
    }

    /// What the group raised together.
    pub fn goal(&mut self, goal: Goal) {
        let at = places::goal(goal);
        let what = goal_sticker(goal);
        match goal {
            Goal::Lighthouse => {
                self.on_water(what, at);
                self.beam = Some(at);
            }
            Goal::Harbour => {
                self.on_water(what, at);
            }
            Goal::LongTable => {
                self.sticker(what, at, Shown::default());
                self.glow(at.moved(10.0, -90.0), 220.0, ink::WARM, 0.5, FLAT);
            }
        }
    }

    /// Something the group is still raising, `done` 0 to 1 of it, with its
    /// name and a line under it.
    pub fn raising(&mut self, what: Sticker, at: Place, done: f32, name: &str, line: &str) {
        self.site(what, at, done);
        // Names go under a site: the lighthouse's clears its rock, and the
        // great spruce's goes over its tip, clear of the gate before it.
        let above = what == Sticker::GreatSpruce;
        let mark = match what {
            Sticker::GreatSpruce => self.layout.rect(at, what.size()).center_top(),
            Sticker::Lighthouse => self.layout.to_screen(at.group, at.x, at.y + 52.0),
            _ => self.layout.to_screen(at.group, at.x, at.y + 34.0),
        };
        let mut plate = Plate::new(name, line, ink::AMBER_LINE);
        (plate.raised, plate.above) = (Some(done), above);
        if look().light {
            plate.colour = look().amber;
        }
        self.plate(mark, plate);
    }

    /// The next thing the player could have, as a plan on its plot, with what
    /// it costs under it.
    pub fn offer(&mut self, what: Sticker, spot: Spot, name: &str, line: &str) {
        let at = places::spot(spot);
        self.stakes(at.moved(0.0, 105.0), 120.0 * depth(at.y), Some(self.palette.cord), true);
        self.ghost(what, at.moved(0.0, 119.0), 0.75);
        let mut plate = Plate::new(name, line, look().cyan);
        plate.above = false;
        self.plate(self.layout.to_screen(at.group, at.x, at.y + 153.0), plate);
    }
}
