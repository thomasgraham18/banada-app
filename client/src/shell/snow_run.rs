//! Snow Run: the buddy belly-slides along the violet ice. Space hops the ice
//! spikes, holding it slides under the icicles, fish add to the score. Each
//! run ends at the next igloo door, and the night gets faster.
//!
//! `World` is the game without a window (positions in the board's 1184 x 340
//! scene), so the tests can play it; `SnowRun` is the page.

use std::time::Duration;

use banada_core::buddy::Friend;
use banada_ui::{
    self as kit,
    buddy::{self as art, glow_color, Dressed, Scene, ICE_Y, SCENE},
    space,
    sprite::Pose,
    text,
};
use eframe::egui::{self, vec2, Align2, Event, Key, Rect, RichText, Sense, Stroke};

use super::{buddy, page_frame, Nav, Page};
use crate::services::settings::SettingsStore;

/// Scene units per metre.
const METRE: f32 = 20.0;
/// Metres between igloo doors.
const RUN: f32 = 250.0;
/// No obstacles this close before a door (scene units).
const CLEAR: f32 = 260.0;
/// A fish is worth this many metres.
const FISH: u32 = 5;
/// Where the buddy is in the scene (its middle).
const BUDDY_X: f32 = 198.0;
const START_SPEED: f32 = 330.0;
const FASTER: f32 = 35.0;
const TOP_SPEED: f32 = 640.0;
const GRAVITY: f32 = 2600.0;
const HOP: f32 = 790.0;
/// Space held longer than this is a slide, not a hop.
const HOLD: f32 = 0.17;
/// How far the icicles hang down here (on the board they are short, far
/// from any buddy): just too low to stand under.
const ICICLES_REACH: f32 = 236.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Thing {
    /// This many spikes, 18 wide each.
    Spikes(usize),
    Icicles,
    /// A fish this high above the ice.
    Fish(f32),
    Door,
}

impl Thing {
    fn width(self) -> f32 {
        match self {
            Thing::Spikes(n) => 18.0 * n as f32,
            Thing::Icicles => 62.0,
            Thing::Fish(_) => 30.0,
            Thing::Door => 124.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Phase {
    /// The board's scene, waiting for Space.
    #[default]
    Ready,
    Sliding,
    Over,
}

/// What the player does this moment.
#[derive(Clone, Copy, Default)]
struct Input {
    hop: bool,
    slide: bool,
}

#[derive(Default)]
struct World {
    /// How far the buddy has come, in scene units.
    x: f32,
    /// Its height above the ice, and how fast that changes.
    y: f32,
    rise: f32,
    low: bool,
    fish: u32,
    /// Igloo doors passed.
    doors: u32,
    things: Vec<(f32, Thing)>,
    /// Where the next obstacle goes.
    next: f32,
    /// Seconds since the last door.
    since_door: f32,
    seed: u64,
    hit: bool,
    /// Its score and fish were added up.
    counted: bool,
}

impl World {
    fn new(seed: u64) -> World {
        World {
            next: 900.0,
            since_door: 99.0,
            seed: seed | 1,
            ..World::default()
        }
    }

    fn random(&mut self) -> f32 {
        // xorshift: plenty for snow.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }

    fn speed(&self) -> f32 {
        (START_SPEED + FASTER * self.doors as f32).min(TOP_SPEED)
    }

    /// The score: metres, fish included.
    fn metres(&self) -> u32 {
        (self.x / METRE) as u32 + self.fish * FISH
    }

    /// Lay out what comes next, a screen ahead.
    fn build(&mut self) {
        while self.next < self.x + SCENE.x + 200.0 {
            let door = (self.next / (RUN * METRE)).ceil().max(1.0) * RUN * METRE;
            let at = self.next;
            // Clear ice around each door.
            if door - at <= CLEAR {
                self.things
                    .push((door - Thing::Door.width() / 2.0, Thing::Door));
                self.next = door + 330.0;
                continue;
            }
            let kind = self.random();
            if kind < 0.38 {
                self.things.push((at, Thing::Icicles));
                if self.random() < 0.6 {
                    // Low fish: reachable lying down.
                    self.things.push((at - 10.0, Thing::Fish(22.0)));
                    self.things.push((at + 34.0, Thing::Fish(22.0)));
                }
            } else {
                let n = if kind < 0.70 { 2 } else { 3 };
                self.things.push((at, Thing::Spikes(n)));
                if self.random() < 0.6 {
                    // An arc over them, as on the board.
                    for (dx, y) in [(-62.0, 94.0), (-18.0, 114.0), (26.0, 120.0)] {
                        self.things.push((at + dx, Thing::Fish(y)));
                    }
                }
            }
            // Always time to land and get ready again.
            let gap = 1.15 + 0.9 * self.random();
            self.next = (at + gap * self.speed()).min(door - CLEAR);
        }
        let behind = self.x - 400.0;
        self.things.retain(|(x, _)| *x > behind);
    }

    fn step(&mut self, dt: f32, input: Input) {
        self.build();
        if input.hop && self.y == 0.0 {
            self.rise = HOP;
        }
        let before = self.x;
        self.x += self.speed() * dt;
        self.since_door += dt;
        if self.rise != 0.0 || self.y > 0.0 {
            self.y += self.rise * dt - 0.5 * GRAVITY * dt * dt;
            self.rise -= GRAVITY * dt;
            if self.y <= 0.0 {
                self.y = 0.0;
                self.rise = 0.0;
            }
        }
        self.low = input.slide && self.y == 0.0;

        // The buddy's box: smaller than it looks, so near misses are misses.
        let (half, tall) = if self.low { (30.0, 40.0) } else { (18.0, 76.0) };
        let (left, right) = (self.x - half, self.x + half);
        let (bottom, top) = (self.y, self.y + tall);
        let (mut fish, mut doors, mut hit) = (0, 0, false);
        self.things.retain(|&(x, thing)| {
            let over = |inset: f32| right > x + inset && left < x + thing.width() - inset;
            match thing {
                Thing::Spikes(_) => hit |= over(7.0) && bottom < 36.0,
                Thing::Icicles => hit |= over(10.0) && top > ICE_Y - ICICLES_REACH + 4.0,
                Thing::Fish(y) => {
                    if over(-8.0) && top > y - 12.0 && bottom < y + 12.0 {
                        fish += 1;
                        return false;
                    }
                }
                Thing::Door => {
                    // Passed as the buddy's middle goes through.
                    let middle = x + thing.width() / 2.0;
                    doors += u32::from(before < middle && self.x >= middle);
                }
            }
            true
        });
        self.fish += fish;
        if doors > 0 {
            self.doors += doors;
            self.since_door = 0.0;
        }
        self.hit |= hit;
    }
}

/// "1,412 m", "866 m", as on the board.
pub fn metres(n: u32) -> String {
    format!("{} m", banada_ui::format::thousands(n))
}

/// The best distance is written down this often on the way, so a slide cut off
/// by Banada closing or crashing still counts that far.
const KEEP_EVERY: u32 = 25;

#[derive(Default)]
pub struct SnowRun {
    phase: Phase,
    world: World,
    /// How long Space has been held, if it is.
    held: Option<f32>,
    slid: Option<(u32, u32)>,
    /// The best when this slide began.
    had_best: u32,
    /// Fish of this slide already written down, and those the Pantry is still owed.
    kept_fish: u32,
    caught: u32,
    /// Sardines the fish of this run came to.
    sardines: u32,
    /// What the buddy says about the slide that just ended.
    says: Option<String>,
    dice: buddy::talk::Dice,
}

impl SnowRun {
    /// The player left the page, or Banada is closing: a slide on its way ends
    /// here and counts. The next visit starts afresh.
    pub fn left(&mut self, settings: &mut SettingsStore) {
        if self.phase == Phase::Sliding {
            self.end(settings);
        }
        *self = SnowRun {
            slid: self.slid,
            caught: self.caught,
            ..SnowRun::default()
        };
    }

    /// Write down what the slide has so far.
    fn keep(&mut self, settings: &mut SettingsStore) {
        let (metres, fish) = (
            self.world.metres(),
            self.world.fish.saturating_sub(self.kept_fish),
        );
        if fish == 0 && metres < settings.get().buddy.best.saturating_add(KEEP_EVERY) {
            return;
        }
        settings.update(|s| {
            s.buddy.best = s.buddy.best.max(metres);
            s.buddy.fish = s.buddy.fish.saturating_add(fish);
        });
        self.kept_fish += fish;
        self.caught += fish;
    }

    /// The slide is over: count it, once.
    fn end(&mut self, settings: &mut SettingsStore) {
        if std::mem::replace(&mut self.world.counted, true) {
            return;
        }
        self.keep(settings);
        let metres = self.world.metres();
        settings.update(|s| {
            s.buddy.best = s.buddy.best.max(metres);
            s.buddy.slides = s.buddy.slides.saturating_add(1);
        });
        self.slid = Some((metres, self.world.fish));
    }

    /// Fish caught since last asked, for the Pantry.
    pub fn take_fish(&mut self) -> u32 {
        std::mem::take(&mut self.caught)
    }

    /// Debug builds: `over` in `BANADA_BUDDY_PREVIEW` shows a run that ended.
    #[cfg(debug_assertions)]
    pub fn preview_from_env(&mut self) {
        if !std::env::var("BANADA_BUDDY_PREVIEW")
            .is_ok_and(|v| v.split_whitespace().any(|w| w == "over"))
        {
            return;
        }
        self.world = World::new(7);
        self.phase = Phase::Over;
        self.world.x = 700.0;
        self.world.build();
    }

    /// The metres and the fish of a slide that just ended.
    pub fn just_slid(&mut self) -> Option<(u32, u32)> {
        self.slid.take()
    }

    /// Some of this run's fish came to this many sardines for the Pantry.
    pub fn brought(&mut self, sardines: u32) {
        self.sardines += sardines;
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut SettingsStore,
        server_asleep: bool,
        friends: &[Friend],
        trail: bool,
    ) -> Option<Nav> {
        let dressed = buddy::of(settings.get());
        let mut nav = None;
        egui::CentralPanel::default()
            .frame(page_frame())
            .show(ui, |ui| {
                kit::page_scroll(ui, |ui| {
                    let best = settings.get().buddy.best;
                    let small = if server_asleep {
                        "Server's napping. Go for a slide?"
                    } else {
                        "Go for a slide?"
                    };
                    nav = super::games::menu(
                        ui,
                        Page::SnowRun,
                        &super::games::Who::of(settings.get()),
                        None,
                    );
                    ui.add_space(space::S);
                    super::games::title_row(ui, small, "Snow Run", |ui| {
                        ui.add_space(space::M);
                        kit::mono_label(
                            ui,
                            &match self.world.metres() {
                                m @ 0..1000 => format!("{m:04} m"),
                                m => metres(m),
                            },
                            22.0,
                            kit::pal::warm_white(),
                            0.14,
                        );
                        kit::mono_label(
                            ui,
                            &format!("Fish {:02} · best {}", self.world.fish, metres(best)),
                            12.0,
                            kit::pal::muted(),
                            0.14,
                        );
                    });
                    ui.add_space(space::L);
                    // As large as the window allows, in the middle, with room left
                    // for the words under it.
                    let used = ui.next_widget_position().y - ui.min_rect().top();
                    let page = ui.available_width();
                    let room = ui.clip_rect().height() - used - 200.0;
                    let width = page
                        .min(SCENE.x.max(room * SCENE.x / SCENE.y))
                        .min(SCENE.x * 2.4);
                    let size = vec2(width, width * SCENE.y / SCENE.x);
                    let (row, _) = ui.allocate_exact_size(vec2(page, size.y), Sense::hover());
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(row.center().x - width / 2.0, row.top()),
                        size,
                    );
                    let response =
                        ui.interact(rect, ui.scope_id().with("slide"), Sense::click_and_drag());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, "Snow Run: jump")
                    });
                    if self.phase != Phase::Sliding {
                        self.had_best = best;
                    }
                    self.play(ui, &response);
                    if self.phase == Phase::Sliding {
                        self.keep(settings);
                    } else if self.phase == Phase::Over && !self.world.counted {
                        self.end(settings);
                        let metres = self.world.metres();
                        self.says = buddy::talk::after_slide(
                            metres,
                            metres > self.had_best,
                            settings,
                            &mut self.dice,
                        );
                    }
                    self.draw(ui, rect, &dressed, trail);
                    if let (Phase::Over, Some(says)) = (self.phase, &self.says) {
                        // Over its head, in the empty sky.
                        let k = rect.width() / SCENE.x;
                        let tag =
                            Rect::from_min_size(rect.min + vec2(24.0, 16.0), vec2(230.0, 92.0));
                        buddy::speech_tag(
                            ui,
                            tag,
                            rect.min + vec2(BUDDY_X, 190.0) * k,
                            says,
                            None,
                            false,
                        );
                    }
                    ui.add_space(space::L);
                    words(ui, settings, dressed, friends);
                });
            });
        nav
    }

    /// Take the keys and the mouse, and move the game along.
    fn play(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let (mut pressed, mut released, mut up) = (
            response.is_pointer_button_down_on() && self.held.is_none(),
            false,
            false,
        );
        let mouse = response.is_pointer_button_down_on();
        let (down, dt, focused) = ui.input(|i| {
            for e in &i.events {
                if let Event::Key {
                    key,
                    pressed: p,
                    repeat: false,
                    ..
                } = e
                {
                    match (key, p) {
                        (Key::Space, true) => pressed = true,
                        (Key::Space, false) => released = true,
                        (Key::ArrowUp, true) => up = true,
                        _ => {}
                    }
                }
            }
            (i.key_down(Key::ArrowDown), i.stable_dt.min(0.05), i.focused)
        });
        released |= response.drag_stopped() || response.clicked();
        if self.phase != Phase::Sliding {
            if pressed || up {
                let seed = (ui.input(|i| i.time) * 1e6) as u64;
                self.world = World::new(seed);
                self.phase = Phase::Sliding;
                self.sardines = 0;
                // This press only starts the run.
                self.held = None;
                ui.ctx().request_repaint();
            }
            return;
        }
        if !focused {
            // Paused until the player is back.
            self.held = None;
            ui.ctx().request_repaint_after(Duration::from_millis(300));
            return;
        }
        if pressed {
            self.held = Some(0.0);
        }
        let mut input = Input {
            hop: up,
            slide: down,
        };
        if let Some(held) = &mut self.held {
            *held += dt;
            if released || !(mouse || ui.input(|i| i.key_down(Key::Space))) {
                input.hop |= *held < HOLD + dt;
                self.held = None;
            } else {
                input.slide |= *held >= HOLD;
            }
        }
        // Small steps, so nothing is jumped through on a slow PC.
        let steps = (dt / 0.008).ceil().max(1.0);
        for _ in 0..steps as usize {
            self.world.step(dt / steps, input);
            input.hop = false;
            if self.world.hit {
                self.phase = Phase::Over;
                break;
            }
        }
        ui.ctx().request_repaint();
    }

    fn draw(&self, ui: &egui::Ui, rect: Rect, dressed: &Dressed, trail: bool) {
        kit::paint::neon_rect(
            ui.painter(),
            rect,
            1.0,
            kit::accent().gamma_multiply(0.4),
            0.5,
        );
        let painter = ui
            .painter()
            .with_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect()));
        let scene = Scene {
            painter: &painter,
            rect,
        };
        let w = &self.world;
        let ready = self.phase == Phase::Ready;
        scene.sky();
        // The mountains drift by slowly.
        const HILLS: f32 = 1260.0;
        let drift = -(w.x * 0.2) % HILLS;
        for lap in [0.0, HILLS] {
            scene.mountain(drift + lap - 10.0, false);
            scene.mountain(drift + lap + 620.0, true);
        }
        let color = glow_color(dressed.buddy.glow);
        if ready {
            // Exactly the board.
            scene.spikes(420.0, 3);
            scene.spikes(770.0, 2);
            scene.icicles(560.0, 56.0);
            for (x, y) in [
                (330.0, 206.0),
                (374.0, 186.0),
                (418.0, 180.0),
                (680.0, 250.0),
                (724.0, 250.0),
            ] {
                scene.fish(x, y);
            }
            scene.door(1010.0);
            let hop: Vec<_> = (0..=24)
                .map(|i| {
                    let t = i as f32 / 24.0;
                    let q = |a: f32, b: f32, c: f32| {
                        (1.0 - t).powi(2) * a + 2.0 * t * (1.0 - t) * b + t * t * c
                    };
                    scene.at(q(236.0, 300.0, 372.0), q(300.0, 150.0, 214.0))
                })
                .collect();
            painter.extend(egui::Shape::dashed_line(
                &hop,
                Stroke::new(1.5, color.gamma_multiply(0.6)),
                3.0,
                7.0,
            ));
        } else {
            for (x, thing) in &w.things {
                let x = x - w.x + BUDDY_X;
                match thing {
                    Thing::Spikes(n) => scene.spikes(x, *n),
                    Thing::Icicles => scene.icicles(x, ICICLES_REACH),
                    Thing::Fish(y) => scene.fish(x, ICE_Y - y),
                    Thing::Door => scene.door(x),
                }
            }
        }
        scene.ice();
        if trail && self.phase != Phase::Over {
            // From the market. It hangs in the air behind a hop.
            let speed = w.speed();
            let points = (0..34).map(|i| {
                let back = i as f32 * 6.0;
                let rise = w.rise + GRAVITY * back / speed;
                let lift =
                    (w.y - w.rise * back / speed - 0.5 * GRAVITY * (back / speed).powi(2)).max(0.0);
                scene.at(
                    BUDDY_X - 40.0 - back,
                    ICE_Y - 26.0 - if rise > HOP { 0.0 } else { lift },
                )
            });
            super::games::trail(&painter, points, scene.scale());
        } else if w.y == 0.0 && self.phase != Phase::Over {
            scene.wind(BUDDY_X - 48.0, 0.0, color);
        }
        self.draw_buddy(&scene, dressed);

        let caption = match self.phase {
            Phase::Ready => "Space to hop · hold to slide".to_owned(),
            Phase::Over if self.sardines > 0 => format!(
                "{} · {} for the Pantry · Space to go again",
                metres(w.metres()),
                kit::plural(self.sardines as usize, "sardine")
            ),
            Phase::Over => format!("{} · Space to go again", metres(w.metres())),
            Phase::Sliding if !ui.input(|i| i.focused) => "Paused".to_owned(),
            Phase::Sliding if w.since_door < 2.0 => {
                format!("Igloo {}. The night gets faster.", w.doors)
            }
            Phase::Sliding => String::new(),
        };
        let galley = painter.layout_job(kit::spaced_job(
            &caption.to_uppercase(),
            kit::mono(12.0),
            kit::accent(),
            0.3,
        ));
        let at = Align2::CENTER_CENTER.anchor_size(scene.at(SCENE.x / 2.0, 322.0), galley.size());
        painter.galley(at.min, galley, kit::accent());
    }

    /// 96 wide on the board, leaning back a little.
    fn draw_buddy(&self, scene: &Scene, dressed: &Dressed) {
        let w = &self.world;
        let k = scene.scale();
        let size = 96.0 * k;
        // In the game everybody is the same size: it would not be fair.
        let mut pose = Pose {
            angle: -14f32.to_radians(),
            ..Pose::default()
        };
        let mut x = BUDDY_X;
        let mut lift = w.y;
        if w.low {
            if dressed.buddy.species.slides() {
                // Already low down: just flatter.
                pose = Pose {
                    scale: vec2(1.08, 0.66),
                    ..Pose::default()
                };
            } else {
                // Face first, belly down.
                pose = Pose {
                    angle: 84f32.to_radians(),
                    ..Pose::default()
                };
                x -= 50.0;
                lift += 24.0;
            }
        } else if self.phase == Phase::Over {
            pose.angle = -70f32.to_radians();
            lift += 20.0;
            x += 30.0;
        } else if w.y > 0.0 {
            pose.angle = (-w.rise / HOP * 16.0 - 6.0).to_radians();
        }
        // The board has it 8 off the ice (its feet a little above the line).
        let foot = scene.at(x, ICE_Y - 8.0 - lift)
            + vec2(
                0.0,
                if w.low || self.phase == Phase::Over {
                    0.0
                } else {
                    6.0 * k
                },
            );
        art::paint_buddy(scene.painter, dressed, foot, size, pose);
    }
}

/// Under the game: how it plays, when it shows, and the board of scores.
fn words(ui: &mut egui::Ui, settings: &SettingsStore, dressed: Dressed, friends: &[Friend]) {
    ui.spacing_mut().item_spacing.x = 40.0;
    ui.columns(3, |columns| {
        for (ui, (title, body)) in columns.iter_mut().zip([
            (
                "How it plays",
                "Space to hop the ice spikes, hold to belly-slide under icicles. Fish add to your score, and 25 of them \
                 are a sardine for the Pantry (3 a day). You pass an igloo door every 250 m, and the night gets faster.",
            ),
            if buddy::Opened::of(&settings.get().buddy).has(Page::PolarPulse) {
                (
                    "Or Polar Pulse?",
                    "Snow Run goes on until you hit something. Polar Pulse has levels set to music, with a friends' board for each Night.",
                )
            } else {
                (
                    "Later",
                    "Snow Run goes on until you hit something, and friends' best slides are on the board. Polar Pulse, with levels set to music, thaws in a few days.",
                )
            },
        ]) {
            kit::eyebrow(ui, title);
            ui.add_space(space::XS);
            // Columns stretch their text to both edges unless told not to.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(RichText::new(body).font(text(14.0)).color(kit::pal::text()));
            });
        }
        let ui = &mut columns[2];
        kit::eyebrow(ui, "Igloo board");
        ui.spacing_mut().item_spacing.y = 0.0;
        for (name, buddy, best) in buddy::lineup::board(dressed, settings.get().buddy.best, friends) {
            let width = ui.available_width();
            buddy::lineup::board_row(ui, width, &name, &buddy, &metres(best), 0.0, kit::pal::warm_white());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 120.0;

    /// A steady player: hops when spikes are near, lies down for icicles.
    fn bot(w: &World) -> Input {
        let mut input = Input::default();
        for (x, thing) in &w.things {
            let ahead = x - w.x;
            match thing {
                // In the air for 0.6 s: be highest over the middle of them.
                Thing::Spikes(_) => {
                    let middle = ahead + thing.width() / 2.0;
                    input.hop |= middle > 0.0 && middle < w.speed() * 0.31;
                }
                Thing::Icicles => input.slide |= ahead < 60.0 && ahead + thing.width() > -40.0,
                _ => {}
            }
        }
        input
    }

    #[test]
    fn every_night_can_be_slid_through() {
        for seed in 1..=60 {
            let mut w = World::new(seed * 7919);
            while w.x < 3010.0 * METRE {
                let input = bot(&w);
                w.step(DT, input);
                assert!(
                    !w.hit,
                    "seed {seed}: stuck at {} m, {:?}",
                    w.metres(),
                    w.things.first()
                );
            }
            assert_eq!(w.doors, 12, "a door every 250 m");
            assert!(w.speed() > START_SPEED);
            assert!(w.fish > 10, "seed {seed}: {} fish", w.fish);
        }
    }

    #[test]
    fn a_slide_cut_off_in_the_middle_still_counts() {
        let (mut settings, _) = SettingsStore::open(None);
        let mut run = SnowRun {
            phase: Phase::Sliding,
            world: World::new(7919),
            ..SnowRun::default()
        };
        while run.world.fish < 3 {
            let input = bot(&run.world);
            run.world.step(DT, input);
            run.keep(&mut settings);
        }
        // Banada crashes here: nearly all of it is already written down.
        let (metres, fish) = (run.world.metres(), run.world.fish);
        assert!(settings.get().buddy.best + KEEP_EVERY > metres);
        assert_eq!((settings.get().buddy.fish, run.take_fish()), (fish, fish));
        // Closed or left instead: all of it, and the slide counts once.
        run.left(&mut settings);
        run.left(&mut settings);
        assert_eq!(
            (
                settings.get().buddy.best,
                settings.get().buddy.fish,
                settings.get().buddy.slides
            ),
            (metres, fish, 1)
        );
        assert_eq!(
            (run.just_slid(), run.just_slid()),
            (Some((metres, fish)), None)
        );
    }

    #[test]
    fn doing_nothing_ends_at_the_first_obstacle() {
        let mut w = World::new(3);
        while !w.hit && w.x < 5000.0 {
            w.step(DT, Input::default());
        }
        assert!(w.hit);
        assert!(w.metres() < 80);
    }

    #[test]
    fn a_hop_clears_and_lands() {
        let mut w = World::new(5);
        w.step(
            DT,
            Input {
                hop: true,
                slide: false,
            },
        );
        let (mut highest, mut frames) = (0.0f32, 0);
        while w.y > 0.0 {
            highest = highest.max(w.y);
            frames += 1;
            // Pressing again in the air does nothing.
            w.step(
                DT,
                Input {
                    hop: true,
                    slide: true,
                },
            );
            assert!(!w.low || w.y == 0.0);
        }
        assert!((105.0..130.0).contains(&highest), "{highest}");
        assert!((60..90).contains(&frames), "{frames}");
    }

    /// The page with real key presses, without a window.
    #[test]
    fn space_starts_hops_and_slides() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (mut settings, _) = SettingsStore::open(None);
        let mut run = SnowRun::default();
        let mut time = 0.0;
        let mut frame = |run: &mut SnowRun, pressed: Option<bool>| {
            time += 1.0 / 60.0;
            let key = |pressed| Event::Key {
                key: Key::Space,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            };
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Default::default(), vec2(1280.0, 764.0))),
                time: Some(time),
                focused: true,
                events: pressed.map(key).into_iter().collect(),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                run.show(ui, &mut settings, false, &[], true);
            })
            .textures_delta
            .clear();
        };
        frame(&mut run, None);
        frame(&mut run, Some(true));
        frame(&mut run, Some(false));
        assert_eq!(run.phase, Phase::Sliding);
        frame(&mut run, None);
        assert_eq!(
            (run.world.y, run.world.low),
            (0.0, false),
            "the first press only starts it"
        );
        // A tap hops.
        frame(&mut run, Some(true));
        frame(&mut run, None);
        frame(&mut run, Some(false));
        assert!(run.world.y > 0.0);
        while run.world.y > 0.0 {
            frame(&mut run, None);
        }
        // Holding slides, and letting go then doesn't hop.
        frame(&mut run, Some(true));
        for _ in 0..20 {
            frame(&mut run, None);
        }
        assert!(run.world.low);
        frame(&mut run, Some(false));
        frame(&mut run, None);
        assert_eq!((run.world.y, run.world.low), (0.0, false));
        assert_eq!(run.phase, Phase::Sliding);
    }

    #[test]
    fn scores_read_like_the_board() {
        assert_eq!(metres(1412), "1,412 m");
        assert_eq!(metres(866), "866 m");
    }
}
