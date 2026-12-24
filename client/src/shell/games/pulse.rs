//! Polar Pulse: choosing a Night, and riding through it. The rides are
//! `games::pulse::world`'s; this page gives them time (from the music, when
//! there is any) and Space. `pulse_view` draws them.

use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use super::{pulse_view as view, *};
use crate::{
    games::{
        economy::{self, Haul, FIRST_CLEAR, REPLAY, REPLAYS_A_DAY},
        pulse::{
            level::{nights, Ground, Night},
            recording,
            synth::Sound,
            world::{World, BLOCK, CELL},
        },
    },
    services::{
        self, log,
        sound::{self, Player},
    },
    shell::buddy::lineup,
};
use banada_core::buddy::{Friend, NightBest};

/// Seconds of quiet before a ride goes on after a pause or in practice.
const COUNT_IN: f64 = 0.8;
/// A crash is looked at this long before Space starts again.
pub const OUCH: f64 = 0.35;
/// A window that hung longer than this gets a pause instead of a jump.
const HITCH: f64 = 0.25;
/// How far behind the buddy the trail reaches, in ticks.
const TRAIL: usize = 46;

type Song = Arc<OnceLock<Arc<sound::Song>>>;
/// How long until the music pack is looked at again.
const PACK_AGAIN: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    /// The band is still tuning.
    Tuning,
    Riding,
    Paused,
    /// For this many seconds.
    Crashed(f64),
    Home(Haul),
}

pub struct Ride {
    pub night: usize,
    pub practice: bool,
    /// The Night's best when this ride began: the one to beat.
    pub had_best: u32,
    pub phase: Phase,
    pub world: World,
    /// How high it was a tick ago, to draw between ticks.
    pub before: f32,
    /// Seconds into the song.
    pub clock: f64,
    /// Seconds to wait before it goes on.
    pub wait: f64,
    last: Instant,
    /// Space went down or up; one is used per tick, so none gets lost.
    keys: VecDeque<bool>,
    held: bool,
    /// Practice lanterns, the newest last.
    pub lanterns: Vec<World>,
    pub camera: f32,
    /// Its last heights, the newest first.
    pub trail: VecDeque<f32>,
}

impl Ride {
    fn new(night: usize, practice: bool, world: World) -> Ride {
        let n = &nights()[night];
        Ride {
            night,
            practice,
            had_best: 0,
            phase: Phase::Tuning,
            before: world.y,
            clock: f64::from(world.tick) / n.ticks_a_second(),
            camera: camera(n.ground_at(world.tick), world.y),
            world,
            wait: 0.0,
            last: Instant::now(),
            keys: VecDeque::new(),
            held: false,
            lanterns: vec![],
            trail: VecDeque::new(),
        }
    }

    fn remember(&mut self) {
        self.trail.push_front(self.world.y);
        self.trail.truncate(TRAIL);
    }
}

#[derive(Default)]
pub struct Pulse {
    /// The Night picked on the list.
    chosen: Option<usize>,
    ride: Option<Ride>,
    songs: HashMap<usize, Song>,
    player: Option<Player>,
    /// Windows had no sound output: don't ask at every start.
    silent: bool,
    /// Debug builds: this ride was only set up for a picture.
    posed: bool,
    /// Where the music pack would be.
    pack: Option<PathBuf>,
    /// When the site was last asked for it.
    asked: Option<Instant>,
    /// It changed: the songs made so far are old.
    new_music: Arc<AtomicBool>,
}

/// The height the camera looks at, for the ground the buddy is on.
fn camera(ground: Ground, y: f32) -> f32 {
    match ground {
        Ground::Ice(h) => 140.0 + 0.6 * f32::from(h) * BLOCK,
        Ground::Water => -104.0,
        Ground::Air => y.clamp(-40.0, 420.0) + 24.0,
    }
}

/// Those with wings fly a little better.
fn has_wings(d: &Dressed) -> bool {
    use banada_core::buddy::Species;
    matches!(
        d.buddy.species,
        Species::Owl
            | Species::Puffin
            | Species::Dragon
            | Species::Phoenix
            | Species::Griffin
            | Species::Mothman
    )
}

/// Each Night opens with the one before it.
fn open(save: &IglooSave, night: usize) -> bool {
    night == 0 || save.nights.get(night - 1).is_some_and(|n| n.cleared)
}

impl Pulse {
    /// A page that looks for recordings in Banada's data folder.
    pub fn with_data(data: Option<&std::path::Path>) -> Pulse {
        Pulse {
            pack: recording::folder(data),
            ..Pulse::default()
        }
    }

    /// As new, but still knowing where the pack is.
    pub fn fresh(&mut self) {
        *self = Pulse {
            pack: self.pack.take(),
            asked: self.asked,
            new_music: self.new_music.clone(),
            ..Pulse::default()
        };
    }

    pub fn left(&mut self, igloo: &mut Igloo) {
        self.keep_best(igloo);
        // The songs stay: they take a moment to make.
        *self = Pulse {
            songs: std::mem::take(&mut self.songs),
            chosen: self.chosen,
            pack: self.pack.take(),
            asked: self.asked,
            new_music: self.new_music.clone(),
            ..Pulse::default()
        };
    }

    /// Debug builds: `ride` shows a run on its way, `swim` and `glide` further
    /// in, `crash` its end, `home` a clear and `practice` one with lanterns.
    #[cfg(debug_assertions)]
    pub fn preview(&mut self, words: &[&str]) {
        let has = |w: &str| words.contains(&w);
        let (night, tick) = match () {
            _ if has("glide") => (3, 70 * CELL),
            _ if has("swim") => (2, 76 * CELL),
            _ if has("ride") || has("crash") || has("practice") => (1, 45 * CELL + 10),
            _ if has("home") => (0, 0),
            _ => return,
        };
        let mut ride = Ride::new(night, has("practice"), World::new(false));
        let n = &nights()[night];
        let mut way = n.way.iter().peekable();
        let mut held = false;
        while ride.world.tick < tick {
            while way.next_if(|t| **t == ride.world.tick).is_some() {
                held = !held;
            }
            ride.world.step(n, held);
            ride.remember();
            if ride.practice && ride.world.tick == tick - 6 * CELL {
                ride.lanterns.push(ride.world.clone());
            }
        }
        ride.before = ride.world.y;
        ride.camera = camera(n.ground_at(tick), ride.world.y);
        ride.phase = match () {
            _ if has("home") => Phase::Home(Haul {
                shells: 175u32.into(),
                first: true,
                pearls: 3,
                jelly: true,
            }),
            _ if has("crash") => Phase::Crashed(OUCH),
            // Riding, but its time stands still.
            _ => Phase::Riding,
        };
        (self.ride, self.posed) = (Some(ride), true);
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        desk: &mut Desk,
        friends: &[Friend],
        rides: &[NightBest],
    ) -> Option<Nav> {
        if !desk.igloo.get().muted {
            self.get_pack(ui.ctx());
        }
        if self.ride.is_none() && self.new_music.swap(false, Ordering::Relaxed) {
            self.songs.clear();
        }
        // Songs take a moment to make, so the picked one is made ahead.
        let chosen = self.pick(desk.igloo.get());
        if !desk.igloo.get().muted {
            self.make_song(chosen, ui.ctx());
        }
        if self.ride.is_some() {
            self.ride_page(ui, desk);
            return None;
        }
        self.list_page(ui, desk, friends, rides)
    }

    /// The Night picked on the list: at first the newest one that is open.
    fn pick(&mut self, save: &IglooSave) -> usize {
        *self.chosen.get_or_insert_with(|| {
            (0..nights().len())
                .rev()
                .find(|i| open(save, *i))
                .unwrap_or(0)
        })
    }

    // ------------------------------------------------------------ Music ---

    /// Bring the music pack up to date, in the background and without a word
    /// about it: with none, the synth plays.
    fn get_pack(&mut self, ctx: &egui::Context) {
        if cfg!(test) || self.asked.is_some_and(|at| at.elapsed() < PACK_AGAIN) {
            return;
        }
        let Some(folder) = self.pack.clone() else {
            return;
        };
        self.asked = Some(Instant::now());
        let (new_music, ctx) = (self.new_music.clone(), ctx.clone());
        let _ = std::thread::Builder::new()
            .name("polar-pulse-pack".into())
            .spawn(move || {
                match services::server().and_then(|server| services::music::sync(&server, &folder))
                {
                    Ok(true) => {
                        log::info("Polar Pulse: the music pack is up to date");
                        new_music.store(true, Ordering::Relaxed);
                        ctx.request_repaint();
                    }
                    Ok(false) => {}
                    Err(e) => log::info(format!("Polar Pulse: no music pack: {e}")),
                }
            });
    }

    /// Make a Night's song in the background, the first time it is needed.
    fn make_song(&mut self, night: usize, ctx: &egui::Context) {
        let pack = self.pack.clone();
        self.songs.entry(night).or_insert_with(|| {
            let song = Song::default();
            let (made, ctx) = (song.clone(), ctx.clone());
            let started = std::thread::Builder::new()
                .name("polar-pulse-band".into())
                .spawn(move || {
                    let _ = made.set(Arc::new(recording::song(
                        pack.as_deref(),
                        night,
                        &nights()[night],
                    )));
                    ctx.request_repaint();
                });
            if started.is_err() {
                // No band tonight.
                let _ = song.set(Arc::default());
            }
            song
        });
    }

    fn song_ready(&self, night: usize) -> bool {
        self.songs.get(&night).is_some_and(|s| s.get().is_some())
    }

    /// Play the ride's song from where the ride is.
    fn play_from_here(&mut self, muted: bool) {
        let Some(ride) = &self.ride else { return };
        if muted || self.silent {
            self.player = None;
            return;
        }
        if self.player.is_none() {
            self.player = Player::open();
            self.silent = self.player.is_none();
        }
        let song = self.songs.get(&ride.night).and_then(|s| s.get());
        if let (Some(player), Some(song)) = (&mut self.player, song) {
            player.play(song, ride.clock);
        }
    }

    fn hush(&mut self) {
        if let Some(p) = &mut self.player {
            p.stop();
        }
    }

    // ------------------------------------------------------------- Ride ---

    fn start(&mut self, night: usize, practice: bool, desk: &mut Desk) {
        self.keep_best(desk.igloo);
        let lanterns = match self.ride.take() {
            Some(r) if practice && r.practice && r.night == night => r.lanterns,
            _ => vec![],
        };
        self.chosen = Some(night);
        self.hush();
        let from = lanterns.last().cloned();
        let wait = if from.is_some() { COUNT_IN } else { 0.0 };
        let world = from.unwrap_or_else(|| World::new(has_wings(&desk.dressed())));
        let had_best = desk.igloo.get().night(night).best;
        self.ride = Some(Ride {
            lanterns,
            wait,
            had_best,
            ..Ride::new(night, practice, world)
        });
        if !practice {
            desk.igloo.update(|s| s.night_mut(night).attempts += 1);
        }
    }

    /// Note how far a ride came, if that is a new best.
    fn keep_best(&mut self, igloo: &mut Igloo) {
        let Some(ride) = self.ride.as_ref().filter(|r| !r.practice && !self.posed) else {
            return;
        };
        let night = &nights()[ride.night];
        let percent = ride.world.percent(night);
        let (best, had_aurora) = igloo
            .get()
            .nights
            .get(ride.night)
            .map_or((0, false), |n| (n.best, n.aurora));
        // An Aurora clear is better than any other.
        if percent > best || ride.world.aurora(night) && !had_aurora {
            let run = ride.world.run(night);
            igloo.update(|s| {
                let n = s.night_mut(ride.night);
                (n.best, n.run) = (percent, Some(run));
            });
        }
    }

    /// Give the ride its time and its keys.
    fn play(&mut self, ui: &egui::Ui, response: &Response, desk: &mut Desk) {
        if self.posed {
            return;
        }
        let muted = desk.igloo.get().muted;
        let Some(ride) = &mut self.ride else { return };
        let night = &nights()[ride.night];
        let now = Instant::now();
        let passed = now
            .duration_since(std::mem::replace(&mut ride.last, now))
            .as_secs_f64();
        let mut pressed = false;
        let on_it = response.contains_pointer();
        ui.input(|i| {
            for e in &i.events {
                let key = match e {
                    egui::Event::Key {
                        key: egui::Key::Space | egui::Key::ArrowUp,
                        pressed,
                        repeat: false,
                        ..
                    } => *pressed,
                    // Letting go counts wherever the mouse is by then.
                    egui::Event::PointerButton {
                        button: egui::PointerButton::Primary,
                        pressed,
                        ..
                    } if on_it || !pressed => *pressed,
                    _ => continue,
                };
                ride.keys.push_back(key);
                pressed |= key;
            }
        });
        if ride.phase != Phase::Riding {
            ride.keys.clear();
        }
        let focused = ui.input(|i| i.focused);
        match ride.phase {
            Phase::Tuning => {
                let which = ride.night;
                if muted || self.silent || self.song_ready(which) {
                    if let Some(ride) = &mut self.ride {
                        ride.phase = Phase::Riding;
                        if ride.wait <= 0.0 {
                            self.play_from_here(muted);
                        }
                    }
                }
                ui.ctx().request_repaint();
            }
            Phase::Riding if !focused || passed > HITCH => {
                ride.phase = Phase::Paused;
                self.hush();
            }
            Phase::Riding if ride.wait > 0.0 => {
                ride.wait -= passed;
                if ride.wait <= 0.0 {
                    self.play_from_here(muted);
                }
                ui.ctx().request_repaint();
            }
            Phase::Riding => {
                ride.clock += passed;
                // The music says how late it really is. Follow it gently, so
                // the ice doesn't jerk; wait for one that hasn't begun.
                if let Some(heard) = self.player.as_ref().and_then(Player::position) {
                    let off = heard - ride.clock;
                    ride.clock += if off < -0.12 {
                        -passed
                    } else {
                        (off * 0.12).clamp(-0.6 * passed, 0.6 * passed)
                    };
                }
                self.steps(night, desk);
                ui.ctx().request_repaint();
            }
            Phase::Paused if pressed && focused => {
                (ride.phase, ride.wait) = (Phase::Riding, COUNT_IN);
                ui.ctx().request_repaint();
            }
            Phase::Crashed(since) => {
                ride.phase = Phase::Crashed(since + passed.min(0.1));
                let (which, practice) = (ride.night, ride.practice);
                if since < OUCH {
                    ui.ctx().request_repaint();
                } else if pressed || practice {
                    self.start(which, practice, desk);
                    ui.ctx().request_repaint();
                }
            }
            Phase::Paused | Phase::Home(_) => {}
        }
    }

    /// All ticks up to the clock.
    fn steps(&mut self, night: &Night, desk: &mut Desk) {
        let muted = desk.igloo.get().muted;
        let Some(ride) = &mut self.ride else { return };
        let due = (ride.clock * night.ticks_a_second()) as u32;
        while ride.world.tick < due && !ride.world.crashed && !ride.world.home {
            if let Some(key) = ride.keys.pop_front() {
                ride.held = key;
            }
            ride.before = ride.world.y;
            let had = ride.world.pearls;
            ride.world.step(night, ride.held);
            ride.remember();
            let goal = camera(night.ground_at(ride.world.tick + CELL), ride.world.y);
            ride.camera += (goal - ride.camera) * 0.045;
            if ride.world.pearls != had && !muted {
                sound::play_once(Sound::Pearl);
            }
        }
        // As far as it gets is kept at once: closing Banada, an update or a
        // crash of it mid-ride loses nothing.
        self.keep_best(desk.igloo);
        let Some(ride) = &mut self.ride else { return };
        if ride.world.crashed {
            ride.phase = Phase::Crashed(0.0);
            self.hush();
            if !muted {
                sound::play_once(Sound::Crash);
            }
        } else if ride.world.home {
            let mut haul = Haul::default();
            if !ride.practice {
                let (which, pearls, aurora) =
                    (ride.night, ride.world.pearls, ride.world.aurora(night));
                haul = desk
                    .igloo
                    .update(|s| economy::cleared(s, which, pearls, aurora));
            }
            if let Some(ride) = &mut self.ride {
                ride.phase = Phase::Home(haul);
            }
            if !muted {
                sound::play_once(Sound::Home);
            }
        }
    }

    fn mute(&mut self, muted: bool, ctx: &egui::Context, desk: &mut Desk) {
        desk.igloo.update(|s| s.muted = muted);
        let Some(ride) = &self.ride else { return };
        let (night, riding) = (ride.night, ride.phase == Phase::Riding && ride.wait <= 0.0);
        if !muted {
            // It joins in once it is made: at the next start.
            self.make_song(night, ctx);
        }
        if riding {
            self.play_from_here(muted);
        } else {
            self.hush();
        }
    }

    fn ride_page(&mut self, ui: &mut egui::Ui, desk: &mut Desk) {
        // Space belongs to the game, not to the button pressed last.
        ui.ctx().memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        let key = |ui: &egui::Ui, key| ui.input(|i| i.key_pressed(key));
        let mut leave = key(ui, egui::Key::Escape);
        let mut again = None;
        egui::CentralPanel::default()
            .frame(page_frame())
            .show(ui, |ui| {
                let area = ui
                    .available_rect_before_wrap()
                    .shrink2(vec2(space::L, space::M));
                let bar = Rect::from_min_max(pos2(area.left(), area.bottom() - 40.0), area.max);
                let rect = Rect::from_min_max(area.min, pos2(area.right(), bar.top() - space::S));
                let response =
                    ui.interact(rect, ui.scope_id().with("pulse"), Sense::click_and_drag());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "Polar Pulse: the ride")
                });
                self.play(ui, &response, desk);
                let Some(ride) = &mut self.ride else { return };
                view::draw(ui, rect, ride, desk);
                let (night, practice, over) = (
                    ride.night,
                    ride.practice,
                    matches!(ride.phase, Phase::Home(_)),
                );

                let mut row = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(bar)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let row = &mut row;
                leave |= kit::small_button(row, "Leave", true);
                if practice && !over {
                    let riding = ride.phase == Phase::Riding;
                    if (kit::small_button(row, "Checkpoint (C)", riding) || key(row, egui::Key::C))
                        && riding
                    {
                        ride.lanterns.push(ride.world.clone());
                    }
                    if kit::small_button(row, "Remove (X)", !ride.lanterns.is_empty())
                        || key(row, egui::Key::X)
                    {
                        ride.lanterns.pop();
                    }
                }
                if over {
                    let next = night + 1;
                    if kit::small_button(row, "Once more", true) {
                        again = Some((night, practice));
                    }
                    if next < nights().len()
                        && open(desk.igloo.get(), next)
                        && kit::small_button(row, &format!("On to {}", nights()[next].name), true)
                    {
                        again = Some((next, false));
                    }
                }
                let muted = desk.igloo.get().muted;
                if kit::small_button(
                    row,
                    if muted {
                        "Sound on (M)"
                    } else {
                        "Sound off (M)"
                    },
                    true,
                ) || key(row, egui::Key::M)
                {
                    self.mute(!muted, row.ctx(), desk);
                }
            });
        if let Some((night, practice)) = again {
            if !desk.igloo.get().muted {
                self.make_song(night, ui.ctx());
            }
            self.start(night, practice, desk);
        } else if leave {
            self.keep_best(desk.igloo);
            (self.player, self.ride) = (None, None);
        }
    }

    // ------------------------------------------------------------- List ---

    fn list_page(
        &mut self,
        ui: &mut egui::Ui,
        desk: &mut Desk,
        friends: &[Friend],
        rides: &[NightBest],
    ) -> Option<Nav> {
        let mut nav = None;
        let mut start = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                nav = header(ui, Page::PolarPulse, "A music run over the ice", "Polar Pulse", desk.igloo.get(), &Who::of(desk.settings.get()));
                let chosen = self.pick(desk.igloo.get());
                // Over the Nights, so that they are in sight in the smallest window.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::M;
                    if kit::primary_button(ui, &format!("Ride {}", nights()[chosen].name), true) {
                        start = Some(false);
                    }
                    if kit::secondary_button(ui, "Practice", true) {
                        start = Some(true);
                    }
                    let muted = desk.igloo.get().muted;
                    if kit::small_button(ui, if muted { "Sound on" } else { "Sound off" }, true) {
                        self.mute(!muted, ui.ctx(), desk);
                    }
                });
                ui.add_space(space::S);
                let pays = if desk.igloo.get().night(chosen).cleared {
                    format!("Finish it again: {} shells, {REPLAYS_A_DAY} times a day. Pearls and a perfect run still count.", economy::worth(desk.igloo.get(), economy::REPLAY_MINUTES, REPLAY).words())
                } else {
                    let save = desk.igloo.get();
                    format!("First finish: {} shells. Each pearl: {}.", economy::worth(save, economy::FIRST_CLEAR_MINUTES, FIRST_CLEAR[chosen]).words(), economy::worth(save, economy::PEARL_MINUTES, economy::PEARL).words())
                };
                ui.label(RichText::new(pays).font(text(14.0)).color(kit::pal::text()));
                ui.add_space(space::M);
                // In a big window the friends' board stands beside the Nights.
                let width = ui.available_width();
                let wide = width >= 1100.0;
                let mut nights_and_how = |ui: &mut egui::Ui, then: &mut dyn FnMut(&mut egui::Ui)| {
                    let all: Vec<usize> = (0..nights().len()).collect();
                    grid(ui, &all, 220.0, 3, 150.0, |ui, rect, _, i| {
                        if night_box(ui, rect, *i, *i == chosen, desk.igloo.get()) {
                            self.chosen = Some(*i);
                            ui.ctx().request_repaint();
                        }
                    });
                    ui.add_space(space::L);
                    then(ui);
                };
                if wide {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = space::XL;
                        ui.vertical(|ui| {
                            ui.set_width(width - BOARD_WIDE - space::XL);
                            nights_and_how(ui, &mut |ui| how_it_plays(ui));
                        });
                        ui.vertical(|ui| {
                            ui.set_width(BOARD_WIDE);
                            friends_board(ui, chosen, desk, friends, rides);
                        });
                    });
                } else {
                    nights_and_how(ui, &mut |_| {});
                    friends_board(ui, chosen, desk, friends, rides);
                    ui.add_space(space::XL);
                    how_it_plays(ui);
                }
            });
        });
        if let Some(practice) = start {
            let night = self.pick(desk.igloo.get());
            self.start(night, practice, desk);
        }
        nav
    }
}

/// The board's width where it has a column of its own.
const BOARD_WIDE: f32 = 360.0;

/// How the friends did on the picked Night, and the player among them.
fn friends_board(
    ui: &mut egui::Ui,
    night: usize,
    desk: &Desk,
    friends: &[Friend],
    rides: &[NightBest],
) {
    kit::eyebrow(ui, &format!("Igloo board · {}", nights()[night].name));
    // This PC's rides, and what the site has from the player's other PCs.
    let mut mine = desk.igloo.get().pulse_bests();
    NightBest::merge(&mut mine, rides);
    let mine = mine.get(night).copied().unwrap_or_default();
    for (name, buddy, best) in lineup::pulse_board(desk.dressed(), mine, night, friends) {
        let width = ui.available_width().min(480.0);
        let words = match best {
            b if b.aurora => "Aurora clear".to_owned(),
            b if b.percent >= 100 => "Cleared".to_owned(),
            b if b.percent == 0 => "Not tried yet".to_owned(),
            b => format!("{} %", b.percent),
        };
        let color = if best.percent >= 100 {
            kit::pal::mint()
        } else {
            kit::pal::warm_white()
        };
        let (row, score) = lineup::board_row(ui, width, &name, &buddy, &words, 64.0, color);
        // Pearls only come home with a clear.
        if best.percent >= 100 {
            for n in 0..3u8 {
                let at = pos2(
                    row.right() - score - 52.0 + 18.0 * f32::from(n),
                    row.center().y,
                );
                if n < best.pearls {
                    igloo_art::paint_pearl(ui.painter(), at, 7.0, false);
                } else {
                    ui.painter().circle_stroke(
                        at,
                        6.0,
                        Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.6)),
                    );
                }
            }
        }
    }
}

fn how_it_plays(ui: &mut egui::Ui) {
    let parts = [
        (
            "How it plays",
            "One key: Space (or a click). On the ice it hops, always just before the thing in your way. In a dive hole, hold it to rise and \
             let go to sink. Off a cliff, tap to flap.",
        ),
        (
            "On the beat",
            "The violet marks show where to press. Hit every one for an Aurora clear (a perfect run): you get an aurora jelly \
             and a trail on that Night.",
        ),
        (
            "Pearls and practice",
            "Three pearls hide off the safe way through each Night. They're yours if you get home with them. In practice you can set checkpoints \
             and restart from them, but nothing counts.",
        ),
    ];
    let part = |ui: &mut egui::Ui, (title, body): (&str, &str)| {
        kit::eyebrow(ui, title);
        ui.add_space(space::XS);
        // Columns stretch their text to both edges unless told not to.
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.label(RichText::new(body).font(text(14.0)).color(kit::pal::text()));
        });
    };
    // Three across only where each is wide enough for its heading.
    if ui.available_width() < 620.0 * kit::fit::flowing(ui) {
        for words in parts {
            part(ui, words);
            ui.add_space(space::M);
        }
        return;
    }
    ui.spacing_mut().item_spacing.x = 40.0;
    ui.columns(3, |columns| {
        columns
            .iter_mut()
            .zip(parts)
            .for_each(|(ui, words)| part(ui, words))
    });
}

/// One Night on the list. True when picked.
fn night_box(ui: &mut egui::Ui, rect: Rect, i: usize, on: bool, save: &IglooSave) -> bool {
    let night = &nights()[i];
    let open = open(save, i);
    let clicked = pick_box(ui, rect, ("night", i), &night.name, on, open).clicked();
    let painter = ui.painter();
    let mine = save.night(i);
    let left = rect.left() + 16.0;
    let small = |at: Pos2, words: &str, color: Color32| {
        let galley = painter.layout_job(kit::spaced_job(
            &words.to_uppercase(),
            mono(10.5),
            color,
            0.12,
        ));
        painter.galley(at, galley, color);
    };
    small(
        pos2(left, rect.top() + 14.0),
        &format!("Night {} · {} bpm", i + 1, night.bpm),
        kit::pal::muted(),
    );
    let color = if open {
        kit::pal::warm_white()
    } else {
        kit::pal::muted()
    };
    kit::paint::text_elided(
        painter,
        pos2(left, rect.top() + 44.0),
        &night.name,
        text_strong(18.0),
        color,
        rect.width() - 30.0,
    );
    if !open {
        small(
            pos2(left, rect.top() + 64.0),
            &format!("Opens after {}", nights()[i - 1].name),
            kit::pal::muted(),
        );
        return false;
    }
    let mut ways = "Slide".to_owned();
    for (ground, word) in [(Ground::Water, ", swim"), (Ground::Air, ", glide")] {
        if night.ground.contains(&ground) {
            ways.push_str(word);
        }
    }
    painter.text(
        pos2(left, rect.top() + 70.0),
        Align2::LEFT_CENTER,
        ways,
        text(13.0),
        kit::pal::text_body(),
    );
    let y = rect.bottom() - 46.0;
    let (from, to) = (pos2(left, y), pos2(rect.right() - 16.0, y));
    painter.line_segment([from, to], Stroke::new(3.0, kit::look().track));
    if mine.best > 0 {
        let color = if mine.cleared {
            kit::pal::mint()
        } else {
            kit::accent()
        };
        kit::paint::neon_line(
            painter,
            vec![from, from.lerp(to, mine.best as f32 / 100.0)],
            3.0,
            color,
        );
    }
    let words = match (mine.aurora, mine.cleared, mine.attempts) {
        (true, ..) => "Aurora clear".to_owned(),
        (_, true, _) => "Cleared".to_owned(),
        (_, _, 0) => "Not tried yet".to_owned(),
        (_, _, 1) => format!("Best {} % · 1 try", mine.best),
        (_, _, n) => format!("Best {} % · {n} tries", mine.best),
    };
    small(
        pos2(left, rect.bottom() - 30.0),
        &words,
        if mine.cleared {
            kit::pal::mint()
        } else {
            kit::pal::muted()
        },
    );
    for (n, have) in mine.pearls.into_iter().enumerate() {
        let at = pos2(rect.right() - 62.0 + 20.0 * n as f32, rect.bottom() - 23.0);
        if have {
            igloo_art::paint_pearl(painter, at, 7.0, false);
        } else {
            painter.circle_stroke(
                at,
                6.0,
                Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.6)),
            );
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nights_open_one_after_the_other() {
        let mut save = IglooSave::default();
        assert_eq!((0..6).filter(|i| open(&save, *i)).count(), 1);
        save.night_mut(0).cleared = true;
        assert_eq!((0..6).filter(|i| open(&save, *i)).count(), 2);
        // Having cleared a later one opens nothing in between.
        save.night_mut(3).cleared = true;
        assert!(!open(&save, 2) && open(&save, 4));
    }

    struct Rig {
        ctx: egui::Context,
        pulse: Pulse,
        igloo: Igloo,
        settings: SettingsStore,
        notes: Notifications,
    }

    impl Rig {
        fn new() -> Rig {
            let ctx = egui::Context::default();
            kit::setup(&ctx);
            let mut igloo = Igloo::open(None, "x");
            igloo.update(|s| s.muted = true);
            Rig {
                ctx,
                pulse: Pulse::default(),
                igloo,
                settings: super::super::tests::settings(),
                notes: Notifications::default(),
            }
        }

        fn with<R>(&mut self, f: impl FnOnce(&mut Pulse, &mut Desk) -> R) -> R {
            let mut desk = Desk {
                igloo: &mut self.igloo,
                settings: &mut self.settings,
                notes: &mut self.notes,
                moves: true,
                village: &mut Default::default(),
            };
            f(&mut self.pulse, &mut desk)
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 760.0))),
                focused: true,
                events,
                ..Default::default()
            };
            let ctx = self.ctx.clone();
            self.with(|pulse, desk| {
                ctx.run_ui(input, |ui| {
                    pulse.show(ui, desk, &[], &[]);
                })
                .textures_delta
                .clear();
            });
        }

        fn start(&mut self, practice: bool) {
            self.with(|pulse, desk| pulse.start(0, practice, desk));
            self.frame(vec![]);
        }

        /// Ride from here to `until` at once, as the way through goes.
        fn ride(&mut self, until: u32) {
            let night = &nights()[0];
            while self.get().world.tick < until && self.get().phase == Phase::Riding {
                let ride = self.pulse.ride.as_mut().unwrap();
                let tick = ride.world.tick;
                if night.way.contains(&tick) {
                    ride.keys.push_back(!ride.held);
                }
                ride.clock = (f64::from(tick) + 1.01) / night.ticks_a_second();
                self.with(|pulse, desk| pulse.steps(night, desk));
            }
            // That took no time, as far as the page knows.
            self.change(|r| r.last = Instant::now());
        }

        fn get(&self) -> &Ride {
            self.pulse.ride.as_ref().unwrap()
        }

        fn change(&mut self, f: impl FnOnce(&mut Ride)) {
            f(self.pulse.ride.as_mut().unwrap());
        }
    }

    fn key(key: egui::Key, pressed: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn a_whole_night_pays_once_and_keeps_its_run() {
        let mut rig = Rig::new();
        for round in 0..2 {
            rig.start(false);
            assert_eq!(rig.get().phase, Phase::Riding);
            rig.ride(u32::MAX);
            let Phase::Home(haul) = rig.get().phase else {
                panic!("{:?}", rig.get().phase)
            };
            assert_eq!(
                (haul.shells, haul.jelly),
                if round == 0 {
                    (100u32.into(), true)
                } else {
                    (10u32.into(), false)
                }
            );
            rig.frame(vec![]);
        }
        let save = rig.igloo.get();
        assert_eq!((save.shells, save.jellies), (110u32.into(), 1));
        let night = save.night(0);
        assert_eq!(
            (night.best, night.attempts, night.cleared, night.aurora),
            (100, 2, true, true)
        );
        assert_eq!(
            save.pulse_bests(),
            [NightBest {
                aurora: true,
                percent: 100,
                pearls: night.pearls.iter().filter(|p| **p).count() as u8
            }]
        );
        // The first account signed in here keeps the rides.
        let mut shared = save.clone();
        assert_eq!(shared.claim_rides(""), save.pulse_bests());
        assert_eq!(shared.claim_rides("sam"), save.pulse_bests());
        assert!(shared.claim_rides("jo").is_empty());
        // The kept inputs really lead home.
        let again = crate::games::pulse::world::replay(&nights()[0], &night.run.unwrap()).unwrap();
        assert!(again.home && again.aurora(&nights()[0]));
    }

    #[test]
    fn a_ride_cut_off_in_the_middle_keeps_how_far_it_got() {
        let mut rig = Rig::new();
        rig.start(false);
        rig.ride(1200);
        // Banada closes, updates or crashes here: nothing more runs.
        let night = &nights()[0];
        let percent = rig.get().world.percent(night);
        assert!(percent > 0 && rig.get().phase == Phase::Riding);
        assert_eq!(rig.igloo.get().night(0).best, percent);
        assert_eq!(rig.igloo.get().pulse_bests()[0].percent, percent as u8);
        // The one to beat is still the one from before this ride.
        assert_eq!(rig.get().had_best, 0);

        // Practice keeps nothing.
        let mut rig = Rig::new();
        rig.start(true);
        rig.ride(1200);
        assert_eq!(rig.igloo.get().night(0).best, 0);
    }

    #[test]
    fn a_crash_keeps_the_best_and_space_goes_again() {
        let mut rig = Rig::new();
        rig.start(false);
        rig.ride(1200);
        // Hands off the key.
        rig.change(|r| r.clock = 60.0);
        rig.with(|pulse, desk| pulse.steps(&nights()[0], desk));
        assert!(matches!(rig.get().phase, Phase::Crashed(_)));
        let best = rig.igloo.get().night(0).best;
        assert!((15..40).contains(&best), "{best}");
        rig.change(|r| r.phase = Phase::Crashed(OUCH));
        rig.frame(vec![key(egui::Key::Space, true)]);
        rig.frame(vec![key(egui::Key::Space, false)]);
        assert_eq!(
            (rig.get().phase, rig.igloo.get().night(0).attempts),
            (Phase::Riding, 2)
        );
        assert_eq!(rig.igloo.get().shells, 0);
    }

    #[test]
    fn practice_starts_at_the_lantern_and_never_counts() {
        let mut rig = Rig::new();
        rig.start(true);
        rig.ride(1000);
        rig.frame(vec![key(egui::Key::C, true)]);
        let lantern = rig.get().lanterns[0].tick;
        assert!(lantern >= 1000);
        rig.change(|r| r.phase = Phase::Crashed(OUCH));
        rig.frame(vec![]);
        assert_eq!(
            (rig.get().world.tick, rig.get().lanterns.len()),
            (lantern, 1)
        );
        assert!(rig.get().wait > 0.0);
        rig.frame(vec![]);
        rig.change(|r| r.wait = 0.0);
        rig.ride(u32::MAX);
        assert_eq!(rig.get().phase, Phase::Home(Haul::default()));
        let save = rig.igloo.get();
        assert_eq!(
            (save.shells, save.jellies, save.night(0)),
            (0u32.into(), 0, Default::default())
        );
    }

    #[test]
    fn a_window_that_hung_pauses_instead_of_jumping() {
        let mut rig = Rig::new();
        rig.start(false);
        let then = Instant::now() - std::time::Duration::from_secs(2);
        rig.change(|r| r.last = then);
        rig.frame(vec![]);
        assert_eq!((rig.get().phase, rig.get().world.tick), (Phase::Paused, 0));
        rig.frame(vec![key(egui::Key::Space, true)]);
        assert_eq!(rig.get().phase, Phase::Riding);
        assert!(rig.get().wait > 0.0);
    }

    #[test]
    fn a_quick_tap_between_two_frames_still_counts() {
        let mut rig = Rig::new();
        rig.start(false);
        rig.change(|r| r.keys.extend([true, false]));
        rig.ride(60);
        assert_eq!(rig.get().world.presses.len(), 2);
        assert!(!rig.get().held);
    }
}
