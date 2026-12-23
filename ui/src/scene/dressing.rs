//! What stands in the village and the light each thing gives: the player's
//! igloo, the yard, the friends' plots and what the group raised. The caller
//! says what there is; where it goes and how it is lit is here.

use banada_core::{
    buddy::Glow,
    village::{Goal, Project},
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
    sticker::{self, Sticker},
    tokens::{look, Look},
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

    /// The player's igloo and their buddy beside it, their name over it.
    /// `decked`: the dome lights and the paper star are bought.
    pub fn home(&mut self, awake: bool, pal: Dressed, decked: bool, line: &str) {
        let home = places::HOME;
        let what = if awake { Sticker::IglooAwake } else { Sticker::IglooAsleep };
        self.sticker(what, home, Shown::default());
        if awake {
            self.glow(home.moved(10.0, 26.0), 300.0, ink::WARM, 0.8, FLAT);
            self.glow(home.moved(10.0, -60.0), 90.0, ink::WARM, 0.55, 0.9);
        }
        self.buddy(pal, places::PAL);
        let top = self.home_top();
        if decked {
            self.lamps(Place::new(Group::Yard, home.x - 205.0, home.y - 215.0, 0.0), (home.x + 205.0, home.y - 215.0), -66.0, 40.0, 0.95, 1026.0);
            self.hung(Sticker::PaperStar, Place::new(Group::Yard, home.x, top - 38.0, 62.0), 0.0, 1027.0);
        }
        let at = self.layout.to_screen(Group::Yard, home.x, top - if decked { 32.0 } else { 8.0 });
        self.plate(at, Plate::new("Your place", line, look().cyan));
    }

    /// The igloo older buddies live in, with its chimney and vane, and one of
    /// them outside.
    pub fn second_igloo(&mut self, older: Option<Dressed>) {
        let at = places::SECOND_IGLOO;
        let what = Sticker::LittleCyan;
        self.sticker(what, at, Shown::default());
        let width = at.width * depth(at.y);
        let high = width * what.size().y / what.size().x;
        self.door(at);
        self.glow(at.moved(2.0, 4.0), width * 0.6, ink::WARM, 0.7, FLAT);
        let pipe = Place::new(at.group, 262.0, at.y - high * 1.24, width * 0.2);
        self.hung(Sticker::Stovepipe, pipe, 0.0, at.y);
        self.smoke(pipe, 0.7);
        let s = self.layout.scale;
        let [a, b] = [1.1, 0.85].map(|k| self.layout.to_screen(at.group, 352.0, at.y - high * k));
        self.add(at.moved(0.0, -1.0), move |painter| {
            painter.line_segment([a, b], (7.0 * s, Color32::from_rgb(0xb9, 0x84, 0x52)));
        });
        self.hung(Sticker::VaneFish, Place::new(at.group, 352.0, at.y - high * 1.3, width * 0.25), 0.0, at.y);
        if let Some(older) = older {
            self.buddy(older, places::OLDER_BUDDY);
        }
    }

    /// The kite on its line from beside the second igloo.
    pub fn kite(&mut self) {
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
        self.hung(Sticker::Kite, Place::new(Group::Map, top.x, top.y, 122.0), 0.25 + lean, 701.0);
    }

    /// The balloon and the terns, while the sky has room for them.
    pub fn sky(&mut self) {
        if self.layout.crowded() {
            return;
        }
        let balloon = self.layout.balloon_at();
        self.hung(Sticker::Balloon, Place::new(Group::Map, balloon.x, balloon.y, 120.0), 0.0, 3.0);
        for tern in self.layout.terns_at() {
            self.hung(Sticker::Tern, Place::new(Group::Map, tern.x, tern.y, 46.0), 0.0, 3.0);
        }
    }

    /// A picture that hangs or flies: `at` its top middle and width, with no
    /// ground under it. `turn` leans it about its middle, `row` is how far down
    /// it stands among the things.
    pub fn hung(&mut self, what: Sticker, at: Place, turn: f32, row: f32) {
        let width = at.width * self.layout.scale;
        let size = vec2(width, width * what.size().y / what.size().x);
        let top = self.layout.to_screen(at.group, at.x, at.y);
        let rect = Rect::from_min_size(top - vec2(size.x / 2.0, 0.0), size);
        let spin = eframe::egui::emath::Rot2::from_angle(turn);
        self.add(Place { y: row, ..at }, move |painter| {
            let middle = rect.center();
            sticker::paint_warped(painter, rect, what, Color32::WHITE, |p: Pos2| middle + spin * (p - middle));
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

    /// A place in the yard for something bought, with the thing on it.
    pub fn yard(&mut self, spot: Spot, what: Sticker, shown: Shown) {
        self.thing(what, places::spot(spot), shown);
    }

    /// A friend's plot: their igloo, lit and smoking while they are in, their
    /// buddy and chosen thing, and their name over the roof.
    pub fn neighbour(&mut self, plot: Plot, n: Neighbour) {
        let at = plot.igloo;
        let what = match n.glow {
            Glow::Cyan => Sticker::LittleCyan,
            Glow::Amber => Sticker::LittleAmber,
            Glow::Violet => Sticker::LittleViolet,
            Glow::Mint => Sticker::LittleMint,
        };
        if let Some((keepsake, width)) = n.keepsake {
            self.thing(keepsake, Place { width, ..plot.keepsake }, Shown { away: n.away, finish: 0 });
        }
        self.sticker(what, at, Shown { away: n.away, finish: 0 });
        let width = at.width * depth(at.y);
        if !n.away {
            self.door(at);
            self.glow(at.moved(width * 0.09, 8.0), width * 0.62, ink::WARM, 0.75, FLAT);
            self.glow(at.moved(width * 0.09, -width * 0.12), width * 0.2, ink::WARM, 0.75, 1.0);
            self.smoke(at.moved(-width * 0.12, -width * 0.62), depth(at.y));
        }
        if let Some(buddy) = n.buddy {
            self.buddy(buddy, plot.buddy);
        }
        let over = self.layout.to_screen(at.group, at.x, at.y - width * 0.67 - 10.0);
        let colour = glow_of(look(), n.glow);
        let mut plate = Plate::new(n.name, n.line, colour);
        (plate.away, plate.live) = (n.away, n.live);
        if let Some(more) = plot.more {
            (plate.name, plate.line, plate.live) = (format!("+{more}"), "more friends".to_owned(), false);
        }
        self.plate(over, plate);
    }

    /// A project the group finished. `name` is the village's, lit on the gate.
    pub fn project(&mut self, project: Project, name: &str) {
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
                self.glow(at.moved(0.0, -352.0), 150.0, ink::WARM, 0.9, 1.0);
            }
            Project::Bell => {
                let high = rect.height() / self.layout.scale;
                let bell = Place { y: at.y - high * 0.6, width: at.width * depth(at.y) * 0.36, ..at };
                self.hung(Sticker::Bell, bell, 0.0, at.y);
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
        // The lighthouse's name clears its rock.
        let below = if what == Sticker::Lighthouse { 52.0 } else { 34.0 };
        let mut plate = Plate::new(name, line, ink::AMBER_LINE);
        (plate.raised, plate.above) = (Some(done), false);
        if look().light {
            plate.colour = look().amber;
        }
        self.plate(self.layout.to_screen(at.group, at.x, at.y + below), plate);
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
