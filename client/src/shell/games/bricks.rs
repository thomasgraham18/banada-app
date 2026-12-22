//! Brick by Brick: the village, the buddy at the brick button, the crew, and
//! the Thaw. The rules are in `crate::games::bricks`; here is what is on
//! screen, and the crew's clock while Banada is open.

use banada_core::shells::Shells;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use banada_core::buddy::Friend;
use banada_ui::{
    brick_art::{self, Icon, Place},
    igloo_art,
    sprite::Pose,
};

use super::*;
use crate::{
    games::bricks::{self as rules, Aim, Away, Buys, Coming, Crew, Flurry, Gain, Globe, Landmark, Memory, Tool},
    shell::buddy::talk::{self, BrickNews, Dice},
};

/// The crew's clock ticks this often on the page, and elsewhere.
const TICK: Duration = Duration::from_secs(1);
const IDLE_TICK: Duration = Duration::from_secs(10);
/// Longer than this between two ticks and it was away (the PC slept).
const SLEPT: Duration = Duration::from_secs(5 * 60);
/// The melt, in seconds.
const MELT: f64 = 20.0;
/// Taps between two remarks about a long run of them.
const STREAK: u32 = 60;
/// How long the buddy's words stay.
const SPOKEN: f64 = 7.0;
const HOP: f64 = 0.18;
/// A shorter time away isn't worth a line on Home, in seconds.
const HOME_HAUL: u64 = 10 * 60;
/// How long the thing a haul was for stays lit, in seconds.
const LIT: f64 = 4.0;
/// The crew panel's width.
const PANEL: f32 = 340.0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Side {
    #[default]
    Crew,
    Tools,
    Village,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Showing {
    #[default]
    Village,
    Confirm,
    /// Since when (egui's clock); 0 until the first frame.
    Melting(f64),
    Memory,
    Globes,
}

/// How many one press hires.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Many {
    #[default]
    One,
    Ten,
    /// Up to where the kind next doubles.
    Next,
    Max,
}

impl Many {
    const ALL: [Many; 4] = [Many::One, Many::Ten, Many::Next, Many::Max];

    /// How many of `crew` a press hires, and what they cost together
    /// (`Shells::MAX`: they can't be had). `Max` with nothing affordable
    /// says what one would cost.
    fn batch(self, save: &IglooSave, crew: Crew) -> (u32, Shells) {
        let k = match self {
            Many::One => 1,
            Many::Ten => 10,
            Many::Next => rules::to_next_doubling(&save.bricks, crew),
            Many::Max => rules::most(save, crew).max(1),
        };
        (k, rules::crew_price_for(&save.bricks, crew, k))
    }
}

/// What the "While you were away" card says.
struct Card {
    away: Away,
    sardine: bool,
    /// Mr. Walrus's head start, not a haul.
    start: bool,
}

#[derive(Default)]
pub struct Bricks {
    side: Side,
    /// Kept until Banada closes.
    many: Many,
    showing: Showing,
    card: Option<Card>,
    flurry: Flurry,
    /// Flurry time the crew hasn't worked yet, in ms.
    owed: u64,
    /// When the meter and the crew last moved. `None`: Banada was just
    /// opened, or comes back from the tray.
    meter_clock: Option<Instant>,
    crew_clock: Option<Instant>,
    started: Option<Instant>,
    /// The page is showing, so the counter should move every second.
    on_page: bool,
    taps: u32,
    last_tap: f64,
    says: Option<String>,
    said_at: Option<f64>,
    dice: Dice,
    /// When the foreman was last clicked.
    nodded: Option<Instant>,
    /// What the player was just shown to, since when, and whether the page has
    /// still to scroll to it.
    lit: Option<(Aim, f64, bool)>,
    /// Which of Mr. Walrus's closing words is showing.
    page_of_book: usize,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Bricks {
    /// The player went elsewhere: what was half-way is dropped.
    pub fn left(&mut self) {
        self.showing = Showing::Village;
        self.on_page = false;
        self.lit = None;
        (self.taps, self.says, self.said_at) = (0, None, None);
    }

    /// Banada is in the tray: from now on the crew counts as alone.
    pub fn hidden(&mut self) {
        self.crew_clock = None;
        self.meter_clock = None;
        self.flurry = Flurry::default();
        self.owed = 0;
    }

    fn pass(&mut self) {
        let now = Instant::now();
        if let Some(before) = self.meter_clock {
            let ms = now.duration_since(before).as_millis() as u64;
            if ms == 0 {
                return;
            }
            self.owed = self.owed.saturating_add(self.flurry.pass(ms));
            self.meter_clock = before.checked_add(Duration::from_millis(ms));
        } else {
            self.meter_clock = Some(now);
        }
    }

    /// Every frame while the window is open. `sardine`: the fishing hut has
    /// just brought one. Returns when to come again.
    pub fn poll(&mut self, igloo: &mut Igloo, friends: &[Friend], sardine: bool, notes: &mut Notifications) -> Duration {
        self.pass();
        let now = Instant::now();
        // Elsewhere less often: every tick with a crew is a save.
        let tick = if self.on_page { TICK } else { IDLE_TICK };
        let away = match self.crew_clock {
            Some(before) if now.duration_since(before) < tick => None,
            Some(before) if now.duration_since(before) < SLEPT => {
                self.crew_clock = Some(now);
                let ms = now.duration_since(before).as_millis() as u64;
                let flurry = std::mem::take(&mut self.owed).min(ms);
                if !friends.is_empty() {
                    igloo.update(|s| rules::same_friends(&mut s.bricks, friends));
                }
                if igloo.get().bricks.crew.iter().any(|n| *n > 0) {
                    let visitors = rules::visitors(igloo.get(), friends).len();
                    igloo.update(|s| {
                        rules::work(s, ms, flurry, visitors);
                        rules::seen(&mut s.bricks, now_secs());
                    });
                }
                None
            }
            _ => {
                self.crew_clock = Some(now);
                self.owed = 0;
                igloo.update(|s| rules::back(s, now_secs()))
            }
        };
        if rules::names_due(igloo.get()) {
            igloo.update(|s| rules::names_heard(s, &crate::services::local_date()));
        }
        match (away.filter(|a| !a.gain.made.is_zero()), &mut self.card) {
            (Some(away), Some(card)) => {
                card.away.seconds += away.seconds;
                card.away.gain.made += away.gain.made;
                card.away.gain.bonus += away.gain.bonus;
                card.sardine |= sardine;
            }
            (Some(away), None) => self.card = Some(Card { away, sardine, start: false }),
            (None, _) if sardine => notes.push(Level::Info, "A sardine from the fishing hut", "It is in the Pantry."),
            _ => {}
        }
        if igloo.get().bricks.crew.iter().any(|n| *n > 0) { tick } else { Duration::from_secs(60) }
    }

    /// The haul still waiting to be looked at, for Home: not for a short gap.
    pub fn haul(&self) -> Option<Shells> {
        self.card.as_ref().filter(|c| !c.start && c.away.seconds >= HOME_HAUL).map(|c| c.away.gain.made)
    }

    /// Home's Collect. The shells are in the purse already.
    pub fn collect(&mut self) {
        self.card = None;
    }

    fn say(&mut self, news: BrickNews, desk: &mut Desk, time: f64) {
        if let Some(words) = talk::about_bricks(news, desk.settings, &mut self.dice) {
            (self.says, self.said_at) = (Some(words), Some(time));
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<Nav> {
        let mut nav = None;
        self.on_page = true;
        self.pass();
        let due = rules::head_start_due(&desk.igloo.get().bricks);
        if let Some(shells) = due.then(|| desk.igloo.update(|s| rules::head_start(s, now_secs()))).flatten() {
            let away = Away { seconds: 0, gain: Gain { made: shells, bonus: Shells::ZERO } };
            self.card = Some(Card { away, sardine: false, start: true });
        }
        ui.ctx().request_repaint_after(if self.flurry.meter > 0 { Duration::from_millis(200) } else { TICK });
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                nav = self.top(ui, desk, friends);
                bought_note(ui, desk);
                if self.card.is_some() {
                    self.away_card(ui, desk, friends);
                } else if self.name_card(ui, desk) || self.book_card(ui, desk) {
                } else {
                    match self.showing {
                        Showing::Village => self.game(ui, desk, friends),
                        Showing::Confirm => self.confirm(ui, desk),
                        Showing::Melting(since) => self.melt(ui, desk, since),
                        Showing::Memory => self.memory(ui, desk),
                        Showing::Globes => self.shelf(ui, desk),
                    }
                }
            });
        });
        nav
    }

    /// The title, and the shells at the top right.
    fn top(&mut self, ui: &mut egui::Ui, desk: &Desk, friends: &[Friend]) -> Option<Nav> {
        let save = desk.igloo.get();
        let visitors = rules::visitors(save, friends).len();
        let rate = rules::rate(save, visitors, self.flurry.on());
        let mut words = format!("{} a minute", rate.words());
        if visitors > 0 && !rate.is_zero() {
            words.push_str(&format!(" · crew + {}", kit::plural(visitors, "visitor")));
        }
        title_row(ui, "Mini-games · idle", "Brick by Brick", |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let total = kit::roll::roll(ui.ctx(), ui.scope_id().with("shells"), save.shown(), kit::roll::Form::Words);
            let size = total.size(ui.painter(), &mono(32.0), 0.04);
            let (rect, _) = ui.allocate_exact_size(vec2(size.x + 40.0, size.y), Sense::hover());
            let icon = Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), Vec2::splat(30.0));
            igloo_art::paint_shell(ui.painter(), icon);
            total.paint(ui.painter(), pos2(rect.left() + 40.0, rect.center().y), &mono(32.0), 0.04, kit::pal::warm_white());
            kit::mono_label(ui, &words, 11.0, kit::accent(), 0.1);
        });
        let nav = menu(ui, Page::Bricks, &Who::of(desk.settings.get()));
        ui.add_space(space::L);
        nav
    }

    // ------------------------------------------------------------ The game ---

    fn game(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) {
        let width = ui.available_width();
        // In a narrow window the panel goes underneath.
        let beside = width >= 760.0;
        let left = if beside { width - PANEL - space::L } else { width };
        let time = ui.input(|i| i.time);
        if self.lit.is_some_and(|(_, since, _)| time - since > LIT) {
            self.lit = None;
        }
        self.next_line(ui, desk, friends);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.vertical(|ui| {
                ui.set_width(left);
                self.village(ui, desk, friends);
                ui.add_space(space::M);
                self.tapping(ui, desk);
                ui.add_space(space::M);
                let lit = self.lit_now(Aim::Page);
                ledger(ui, desk, lit);
            });
            if beside {
                ui.add_space(space::L);
                ui.vertical(|ui| {
                    ui.set_width(PANEL);
                    self.panel(ui, desk, friends);
                });
            }
        });
        if !beside {
            ui.add_space(space::L);
            self.panel(ui, desk, friends);
        }
        ui.add_space(space::L);
        footer(ui, desk, friends);
    }

    /// At the top, always: the nearest thing to come and how long it takes.
    /// A press shows where it is bought.
    fn next_line(&mut self, ui: &mut egui::Ui, desk: &Desk, friends: &[Friend]) {
        let save = desk.igloo.get();
        let visitors = rules::visitors(save, friends).len();
        let (aim, words) = match rules::coming(save, friends, visitors) {
            Some(next) => (next.aim, next_words(save, next)),
            None => match rules::buys(save, friends) {
                Some(Buys::Enough { aim, .. }) => (aim, format!("Ready to buy: {}", title(save, aim))),
                _ => return,
            },
        };
        let response = ui.add(egui::Label::new(RichText::new(words).font(text_strong(15.0)).color(kit::accent())).sense(Sense::click()));
        if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Show me").clicked() {
            self.show_me(aim, ui.input(|i| i.time));
        }
        ui.add_space(space::M);
    }

    /// Open the tab `aim` is bought on and light its row.
    fn show_me(&mut self, aim: Aim, time: f64) {
        match aim {
            Aim::Crew(_) => self.side = Side::Crew,
            Aim::Tool(_) => self.side = Side::Tools,
            Aim::Landmark(_) => self.side = Side::Village,
            Aim::Page => {}
        }
        self.lit = Some((aim, time, true));
    }

    /// `Some` while `aim` is lit; true the first time, to scroll there.
    fn lit_now(&mut self, aim: Aim) -> Option<bool> {
        match &mut self.lit {
            Some((lit, _, scroll)) if *lit == aim => Some(std::mem::take(scroll)),
            _ => None,
        }
    }

    /// Landmarks at the back, the friends' street, and home at the front.
    fn village(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) {
        let width = ui.available_width();
        let save = desk.igloo.get().bricks.clone();
        let next = rules::next(&save, friends);
        let coming = |l: Landmark| next.filter(|(n, _)| *n == l).map(|(_, price)| price);
        let shells = desk.igloo.get().shells;
        let can = next.is_some_and(|(_, price)| shells >= price);
        let mut build = false;

        // The skyline.
        let places: Vec<(Landmark, Place)> = [
            (Landmark::Hut, Place::FishingHut),
            (Landmark::Depot, Place::Depot),
            (Landmark::Cocoa, Place::Cocoa),
            (Landmark::Rink, Place::Rink),
            (Landmark::Lighthouse, Place::Lighthouse),
            (Landmark::HotSpring, Place::HotSpring),
            (Landmark::Tower, Place::Tower),
        ]
        .into_iter()
        .filter(|(l, _)| save.has(*l) || coming(*l).is_some())
        .collect();
        if !places.is_empty() {
            let (rect, _) = ui.allocate_exact_size(vec2(width, 112.0), Sense::hover());
            let ground = rect.bottom() - 18.0;
            ui.painter().hline(rect.x_range(), ground, Stroke::new(1.0, kit::look().line));
            let each = width / 7.0;
            for (i, (landmark, place)) in places.iter().enumerate() {
                let x = rect.left() + each * (i as f32 + 0.5);
                let k = (each - 6.0) / (brick_art::place_height(*place) * place.shape());
                let height = brick_art::place_height(*place) * k.min(0.9);
                let price = coming(*landmark);
                let alpha = if price.is_some() { 0.4 } else { 1.0 };
                brick_art::paint_place(ui.painter(), pos2(x, ground), height, *place, alpha);
                let slot = Rect::from_min_max(pos2(x - each / 2.0, rect.top()), pos2(x + each / 2.0, rect.bottom()));
                if let Some(price) = price {
                    label(ui.painter(), pos2(x, rect.bottom() - 8.0), &fits(price), kit::pal::amber(), each * 1.4);
                    build |= build_spot(ui, slot, *landmark, price, can);
                } else {
                    ui.interact(slot, ui.scope_id().with(landmark.label()), Sense::hover()).on_hover_text(landmark.label());
                }
            }
            ui.add_space(space::S);
        }

        // The friends' street: one igloo each.
        let slots = save.guests.len() + usize::from(coming(Landmark::Guests).is_some());
        if slots > 0 {
            const PER_ROW: usize = 5;
            let rows = slots.div_ceil(PER_ROW);
            let each = width / PER_ROW as f32;
            let (rect, _) = ui.allocate_exact_size(vec2(width, rows as f32 * 78.0), Sense::hover());
            let time = ui.input(|i| i.time);
            let visiting: Vec<String> = rules::visitors(desk.igloo.get(), friends).iter().map(|f| f.key.clone()).collect();
            for i in 0..slots {
                let cell = Rect::from_min_size(rect.min + vec2((i % PER_ROW) as f32 * each, (i / PER_ROW) as f32 * 78.0), vec2(each, 78.0));
                let ground = cell.bottom() - 18.0;
                let x = cell.center().x;
                ui.painter().hline(cell.x_range(), ground, Stroke::new(1.0, kit::look().line));
                let Some(guest) = save.guests.get(i) else {
                    let price = coming(Landmark::Guests).unwrap_or(Shells::ZERO);
                    brick_art::paint_hut(ui.painter(), pos2(x, ground), 70.0, None, 0.4);
                    label(ui.painter(), pos2(x, cell.bottom() - 8.0), &fits(price), kit::pal::amber(), each);
                    build |= build_spot(ui, cell, Landmark::Guests, price, can);
                    continue;
                };
                let friend = friends.iter().find(|f| f.key == guest.key);
                let here = visiting.contains(&guest.key);
                let name = match (guest.name.as_str(), friend) {
                    ("", Some(f)) => f.card.name.clone(),
                    ("", None) => "A friend".to_owned(),
                    (name, _) => name.to_owned(),
                };
                let hut_x = if here { x - 14.0 } else { x };
                brick_art::paint_hut(ui.painter(), pos2(hut_x, ground), 66.0, here.then_some(kit::pal::amber()), if here { 1.0 } else { 0.6 });
                if let Some(friend) = friend {
                    let dressed = Dressed::from_card(&friend.card);
                    let size = 40.0 * (0.5 + 0.5 * dressed.relative_size().min(1.0));
                    let foot = pos2(hut_x + if here { 40.0 } else { 26.0 }, ground + if here { 0.0 } else { 1.0 });
                    let full = size / dressed.relative_size();
                    let pose = Pose { alpha: if here { 1.0 } else { 0.35 }, ..Pose::default() };
                    let aura = buddy::alive(ui, &dressed, desk.moves && here);
                    art::paint_stage(ui.painter(), &dressed, buddy::standing(&dressed, foot, size), full, pose, aura);
                }
                let words = if here { format!("{name} · here") } else { name };
                label(ui.painter(), pos2(x, cell.bottom() - 8.0), &words, if here { kit::pal::mint() } else { kit::pal::muted() }, each - 4.0);
                if let (true, Some(friend)) = (here, friend) {
                    let spot = ui.interact(cell.shrink(2.0), ui.scope_id().with(("guest", i)), Sense::click());
                    let waved = desk.igloo.get().today.waved;
                    let pal = &friend.card.name;
                    let hint = if waved {
                        format!("{pal} is visiting. You've had today's wave.")
                    } else if rules::base_rate(desk.igloo.get()).is_zero() {
                        format!("{pal} is visiting. Hire some crew, then wave.")
                    } else {
                        format!("Wave at {pal}: ten minutes of your crew's work, once a day.")
                    };
                    spot.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !waved, &hint));
                    let spot = if waved { spot } else { spot.on_hover_cursor(CursorIcon::PointingHand) };
                    if spot.on_hover_text(hint).clicked() {
                        if let Some(gain) = desk.igloo.update(rules::wave) {
                            (self.says, self.said_at) = (Some(format!("{pal} waved back. +{} shells.", gain.made.words())), Some(time));
                        }
                    }
                }
            }
            ui.add_space(space::S);
        }

        // Home.
        let (rect, _) = ui.allocate_exact_size(vec2(width, 112.0), Sense::hover());
        let ground = rect.bottom() - 18.0;
        kit::paint::neon_line(ui.painter(), vec![pos2(rect.left(), ground + 1.5), pos2(rect.right(), ground + 1.5)], 3.0, kit::pal::violet());
        let home = pos2(rect.left() + 82.0, ground);
        let home_slot = Rect::from_min_max(rect.min, pos2(rect.left() + 164.0, rect.bottom()));
        if save.has(Landmark::Igloo) {
            brick_art::paint_hut(ui.painter(), home, 160.0, Some(kit::pal::amber()), 1.0);
            label(ui.painter(), pos2(home.x, rect.bottom() - 7.0), "Your igloo", kit::accent(), 160.0);
        } else {
            brick_art::paint_hut(ui.painter(), home, 160.0, None, 0.4);
            let price = coming(Landmark::Igloo).unwrap_or_else(|| rules::price(&save, Landmark::Igloo));
            label(ui.painter(), pos2(home.x, rect.bottom() - 7.0), &format!("Your igloo · {}", fits(price)), kit::pal::amber(), 180.0);
            if coming(Landmark::Igloo).is_some() {
                build |= build_spot(ui, home_slot, Landmark::Igloo, price, can);
            }
        }
        // The lantern path, in this Winter's colour.
        let lamp = [kit::pal::amber(), kit::pal::mint(), kit::pal::violet(), kit::pal::coral_glow()][(save.night() as usize - 1) % 4];
        let lanterns = coming(Landmark::Lanterns);
        if save.has(Landmark::Lanterns) || lanterns.is_some() {
            let alpha = if lanterns.is_some() { 0.4 } else { 1.0 };
            for (i, tall) in [48.0, 38.0, 48.0].into_iter().enumerate() {
                brick_art::paint_lantern(ui.painter(), pos2(rect.left() + 182.0 + 18.0 * i as f32, ground), tall, lamp, alpha);
            }
            if let Some(price) = lanterns {
                label(ui.painter(), pos2(rect.left() + 200.0, rect.bottom() - 7.0), &fits(price), kit::pal::amber(), 80.0);
                let slot = Rect::from_min_max(pos2(rect.left() + 170.0, rect.top()), pos2(rect.left() + 232.0, rect.bottom()));
                build |= build_spot(ui, slot, Landmark::Lanterns, price, can);
            }
        }
        brick_art::paint_stack(ui.painter(), pos2(rect.right() - 46.0, ground), 50.0);

        self.foreman(ui, pos2(rect.right() - 126.0, ground), desk.moves);

        // The buddy's words, in the sky over home.
        let time = ui.input(|i| i.time);
        match (&self.says, self.said_at) {
            (Some(says), Some(at)) if time - at < SPOKEN => {
                let tag = Rect::from_min_max(pos2(rect.left() + 244.0, rect.top()), pos2((rect.left() + 500.0).min(rect.right() - 176.0), ground - 24.0));
                buddy::speech_tag(ui, tag, pos2(tag.left() + 14.0, ground - 8.0), says, None, false);
            }
            _ => self.says = None,
        }

        if build {
            self.build(desk, friends, time);
        }
    }

    /// Hunter, the foreman: sits on the half-built wall and watches the work.
    /// He says nothing; a click gets the slow blink.
    fn foreman(&mut self, ui: &mut egui::Ui, foot: Pos2, moves: bool) {
        const BLINK: f64 = 2.5;
        const WALL: f32 = 30.0;
        const SCALE: f32 = 2.6;
        brick_art::paint_half_wall(ui.painter(), foot, WALL);
        let moving = moves && kit::smooth::watched(ui.ctx());
        let since = self.nodded.map(|at| at.elapsed().as_secs_f64()).filter(|t| *t < BLINK);
        let (clip, t) = match since {
            Some(t) if moving => ("blink", t),
            _ => ("sit", if moving { ui.input(|i| i.time) } else { 0.0 }),
        };
        let seat = foot - vec2(0.0, brick_art::wall_seat(WALL));
        igloo_art::paint_foreman(ui.painter(), clip, t, moving, seat, SCALE);
        if moving {
            kit::smooth::next(ui.ctx());
        }
        let hit = Rect::from_min_max(seat - vec2(10.0, 22.0) * SCALE, foot + vec2(10.0 * SCALE, 0.0));
        let response = ui.interact(hit, ui.scope_id().with("foreman"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Hunter"));
        if response.on_hover_text("Hunter, the foreman").clicked() {
            self.nodded = Some(Instant::now());
            ui.ctx().request_repaint();
        }
    }

    fn build(&mut self, desk: &mut Desk, friends: &[Friend], time: f64) {
        if desk.igloo.update(|s| rules::build(s, friends)).is_some() {
            self.say(BrickNews::Built, desk, time);
        }
    }

    /// The buddy, the one coral button, and the flurry.
    fn tapping(&mut self, ui: &mut egui::Ui, desk: &mut Desk) {
        let dressed = desk.dressed();
        let stage = dressed.stage as u32;
        let time = ui.input(|i| i.time);
        let size = 92.0 * (0.4 + 0.6 * dressed.relative_size().min(1.0));
        // A big buddy's aura needs room above the row.
        let headroom = (1.45 * size - 90.0).max(0.0);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0 + headroom), Sense::hover());
        let rect = Rect::from_min_max(pos2(area.left(), area.bottom() - 96.0), area.max);
        let wide = rect.width() >= 500.0;

        let button = Rect::from_min_size(pos2(rect.left() + 108.0, rect.center().y - 32.0), vec2(if wide { 188.0 } else { 160.0 }, 64.0));
        let response = ui.interact(button, ui.scope_id().with("cut"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Or press Space");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Cut a brick"));
        // Space is for this button wherever the focus is on the page.
        let space = ui.input_mut(|i| {
            let pressed = i.focused && i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Space, pressed: true, repeat: false, .. }));
            i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
            pressed
        });
        if response.clicked() || space {
            let started = *self.started.get_or_insert_with(Instant::now);
            self.pass();
            if self.flurry.tap(started.elapsed().as_millis() as u64) {
                let was = desk.igloo.get().today.brick_first;
                desk.igloo.update(|s| rules::tap(s, stage));
                (self.taps, self.last_tap) = (self.taps.saturating_add(1), time);
                if self.taps.is_multiple_of(STREAK) || (!was && self.taps == 1) {
                    self.say(BrickNews::Streak, desk, time);
                }
            }
        }

        let since = time - self.last_tap;
        let hopping = desk.moves && self.taps > 0 && since < HOP;
        let mut pose = Pose::default();
        let mut foot = pos2(rect.left() + 48.0, rect.bottom() - 8.0);
        if hopping {
            let lift = (since / HOP * std::f64::consts::PI).sin() as f32;
            foot.y -= 9.0 * lift;
            pose.scale = vec2(1.0 - 0.06 * lift, 1.0 + 0.08 * lift);
        }
        let aura = buddy::alive(ui, &dressed, desk.moves);
        // Its aura stays off the village above.
        let own = ui.painter().with_clip_rect(area.expand2(vec2(32.0, 6.0)).intersect(ui.clip_rect()));
        art::paint_stage(&own, &dressed, buddy::standing(&dressed, foot, size), size / dressed.relative_size(), pose, aura);

        let painter = ui.painter();
        let hot = response.hovered() || hopping;
        // Solid ground first: a big aura reaches this far.
        painter.rect_filled(button, kit::radius::BUTTON, kit::look().ground);
        painter.rect_filled(button, kit::radius::BUTTON, kit::pal::coral().gamma_multiply(if hot { 0.14 } else { 0.05 }));
        kit::paint::neon_rect(painter, button, 2.0, kit::pal::coral(), if hot { 0.9 } else { 0.6 });
        brick_art::paint_icon(painter, Rect::from_center_size(pos2(button.left() + 34.0, button.center().y), Vec2::splat(36.0)), Icon::Brick, kit::pal::coral());
        centred(painter, pos2(button.center().x + 22.0, button.center().y), "Cut a brick", 13.0, kit::pal::coral(), 0.16);
        // A chip that rises from the button.
        let power = rules::tap_power(desk.igloo.get(), stage);
        if desk.moves && self.taps > 0 && since < 0.5 {
            let k = (since / 0.5) as f32;
            painter.text(pos2(button.right() - 14.0, button.top() - 2.0 - 14.0 * k), Align2::CENTER_CENTER, format!("+{}", fits(power)), mono(13.0), kit::pal::warm_white().gamma_multiply(1.0 - k));
            ui.ctx().request_repaint();
        }
        if hopping {
            ui.ctx().request_repaint();
        }

        let x = button.right() + space::M;
        let flurry_width = 180.0_f32.min(rect.right() - x - 130.0).max(120.0);
        let note_width = rect.right() - x - if wide { flurry_width + space::M } else { 0.0 };
        if note_width > 60.0 {
            let mut y = rect.center().y - 14.0;
            for (words, color) in [(format!("+{} a tap", fits(power)), kit::pal::mint()), (kit::plural(self.taps as usize, "tap"), kit::pal::muted())] {
                let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), mono(11.0), color, 0.1));
                painter.with_clip_rect(Rect::from_min_size(pos2(x, y - 4.0), vec2(note_width, 22.0)).intersect(ui.clip_rect())).galley(pos2(x, y), galley, color);
                y += 20.0;
            }
        }
        if wide {
            let left = rect.right() - flurry_width;
            let top = rect.center().y - 24.0;
            small(painter, pos2(left, top), Align2::LEFT_CENTER, "Flurry", kit::pal::amber());
            let status = if self.flurry.on() {
                format!("Crew ×2 · {} s", self.flurry.left.div_ceil(1000))
            } else {
                format!("{} / {}", self.flurry.meter, rules::FLURRY_TAPS)
            };
            small(painter, pos2(rect.right(), top), Align2::RIGHT_CENTER, &status, kit::pal::amber());
            let full = if self.flurry.on() { self.flurry.left as f32 / rules::FLURRY_MS as f32 } else { self.flurry.meter as f32 / rules::FLURRY_TAPS as f32 };
            line(painter, pos2(left, top + 16.0), flurry_width, full, kit::pal::amber());
            let hint = painter.layout("Fill it and the crew works double for a minute.".to_owned(), text(12.0), kit::pal::muted(), flurry_width);
            painter.galley(pos2(left, top + 26.0), hint, kit::pal::muted());
        }
    }

    // ------------------------------------------------------- Crew and tools ---

    fn panel(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let save = desk.igloo.get().bricks.clone();
        let night = save.night();
        let all: Vec<Landmark> = Landmark::ALL.into_iter().filter(|l| l.opens_in() <= night).collect();
        let standing = all.iter().filter(|l| save.has(**l)).count();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            let village = format!("Village {standing}/{}", all.len());
            for (side, words) in [(Side::Crew, "Crew"), (Side::Tools, "Tools"), (Side::Village, village.as_str())] {
                let on = self.side == side;
                let color = if on { kit::accent() } else { kit::pal::muted() };
                let galley = ui.painter().layout_job(kit::spaced_job(&words.to_uppercase(), mono(12.0), color, 0.16));
                let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(2.0, 14.0), Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, words));
                ui.painter().galley(rect.min + vec2(0.0, 4.0), galley, color);
                if on {
                    kit::paint::neon_line(ui.painter(), vec![rect.left_bottom(), rect.right_bottom()], 2.0, kit::accent());
                }
                if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.side = side;
                }
            }
        });
        kit::divider(ui);
        match self.side {
            Side::Crew => self.crew(ui, desk, friends),
            Side::Tools => {
                let lit = self.lit;
                if let Some((Aim::Tool(tool), ..)) = lit {
                    let scroll = self.lit_now(Aim::Tool(tool));
                    tools(ui, desk, scroll.map(|s| (tool, s)));
                } else {
                    tools(ui, desk, None);
                }
            }
            Side::Village => self.landmarks(ui, desk, friends),
        }
        ui.add_space(space::S);
        ui.label(RichText::new("Everything here is paid in shells.").font(text(12.0)).color(kit::pal::muted()));
    }

    fn crew(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) {
        ui.add_space(space::S);
        let labels = ["×1", "×10", "Next doubling", "Max"];
        let chosen = Many::ALL.iter().position(|m| *m == self.many).unwrap_or(0);
        if let Some(i) = kit::segmented(ui, labels, chosen, [kit::accent(); 4], true) {
            self.many = Many::ALL[i];
        }
        ui.add_space(space::XS);
        let save = desk.igloo.get().clone();
        let (visitors, flurry) = (rules::visitors(&save, friends).len(), self.flurry.on());
        for (crew, icon) in Crew::ALL.into_iter().zip([Icon::Snowman, Icon::Lemmings, Icon::Sled, Icon::Saw, Icon::Walrus, Icon::Kiln]) {
            if !rules::crew_shows(&save, crew) {
                continue;
            }
            let (k, price) = self.many.batch(&save, crew);
            let n = save.bricks.count(crew);
            let each = if n == 0 { " each" } else { "" };
            let rate = format!("{} / min{each}", rules::rate_of(&save, crew, visitors, flurry).words());
            let owned = if n > 0 { format!("×{}", Shells::from(n).words()) } else { String::new() };
            let can = price < Shells::MAX && save.shells >= price;
            let batch = match self.many {
                Many::Next => format!("+{k} to {}", n.saturating_add(k)),
                _ => format!("×{k}"),
            };
            let lit = self.lit_now(Aim::Crew(crew));
            let row = Row { icon, name: crew.label(), owned: &owned, note: &rate, batch: &batch, price: Some(price), can, lit };
            if row.show(ui, "Hire").on_hover_text(crew.about()).clicked() && can {
                desk.igloo.update(|s| rules::hire(s, crew, k, now_secs()));
            }
        }
    }

    fn landmarks(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) {
        let save = desk.igloo.get().bricks.clone();
        let next = rules::next(&save, friends);
        let shells = desk.igloo.get().shells;
        let time = ui.input(|i| i.time);
        let mut build = false;
        for landmark in Landmark::ALL.into_iter().filter(|l| l.opens_in() <= save.night()) {
            let coming = next.filter(|(n, _)| *n == landmark);
            let built = save.has(landmark);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            if let Some(scroll) = self.lit_now(Aim::Landmark(landmark)) {
                light(ui, rect, scroll);
            }
            let painter = ui.painter();
            painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, kit::look().line_soft));
            let name = if landmark == Landmark::Guests {
                format!("Guest igloos · {}", save.guests.len())
            } else {
                landmark.label().to_owned()
            };
            let color = if built || coming.is_some() { kit::pal::warm_white() } else { kit::pal::muted() };
            painter.text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, name, text_strong(14.0), color);
            if let Some((_, price)) = coming {
                let button = Rect::from_min_max(pos2(rect.right() - 98.0, rect.top() + 3.0), pos2(rect.right(), rect.bottom() - 4.0));
                build |= price_button(ui, button, &fits(price), shells >= price, &format!("Build {} for {} shells", landmark.label(), price.words()));
                if landmark.shells() > 0 && !save.paid.contains(&landmark) && (landmark != Landmark::Guests || save.guests.len() as u32 >= save.guests_paid) {
                    let at = pos2(button.left() - 46.0, rect.center().y);
                    amount(ui.painter(), at, 16.0, igloo_art::paint_shell, &format!("+{}", Shells::from(landmark.shells()).short()), kit::pal::amber());
                }
            } else if built {
                small(painter, pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, "Built", kit::pal::mint());
            } else {
                let words = if landmark == Landmark::Guests { "For friends" } else { &fits(rules::price(&save, landmark)) };
                small(painter, pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, words, kit::pal::muted());
            }
        }
        ui.add_space(space::S);
        if rules::can_thaw(&save) && kit::secondary_button(ui, "The Thaw", true) {
            self.showing = Showing::Confirm;
        }
        if !save.globes.is_empty() {
            ui.add_space(space::S);
            if kit::link(ui, &format!("Snow globes · {}", save.globes.len()), kit::accent(), true) {
                self.showing = Showing::Globes;
            }
        }
        if build {
            self.build(desk, friends, time);
        }
    }

    // ------------------------------------------------------------ Away card ---

    fn away_card(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) {
        let Some(card) = &self.card else { return };
        let (away, sardine, start) = (card.away, card.sardine, card.start);
        let buys = rules::buys(desk.igloo.get(), friends);
        let buys_words = buys.map(|b| buys_words(desk.igloo.get(), b));
        let dressed = desk.dressed();
        let visiting: Vec<(String, Dressed)> = rules::visitors(desk.igloo.get(), friends)
            .iter()
            .take(3)
            .map(|f| (f.card.name.clone(), Dressed::from_card(&f.card)))
            .collect();
        if self.says.is_none() && !start {
            let time = ui.input(|i| i.time);
            self.say(BrickNews::Haul, desk, time);
        }
        let mut hauled = false;
        boxed(ui, 440.0, |ui| {
            let heading = if start { "Mr. Walrus got you started" } else { "While you were away" };
            kit::mono_label(ui, heading, 11.0, kit::accent(), 0.24);
            ui.add_space(space::M);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(80.0, 80.0), Sense::hover());
                let size = 76.0 * (0.4 + 0.6 * dressed.relative_size().min(1.0));
                let foot = pos2(rect.center().x, rect.bottom() - 4.0);
                if start {
                    igloo_art::paint_walrus(ui.painter(), foot, 76.0, igloo_art::Walrus::Pleased, Pose::default());
                } else {
                    art::paint_stage(ui.painter(), &dressed, buddy::standing(&dressed, foot, size), size / dressed.relative_size(), Pose::default(), None);
                }
                ui.add_space(space::S);
                ui.vertical(|ui| {
                    ui.add_space(space::S);
                    let says = if start {
                        "\u{201c}Got you started. Don't tell the others.\u{201d}".to_owned()
                    } else {
                        self.says.clone().unwrap_or_else(|| "Your village kept earning.".to_owned())
                    };
                    ui.label(RichText::new(says).font(text_strong(17.0)).color(kit::pal::warm_white()));
                    let under = if start {
                        "A snowman is already earning shells for you.".to_owned()
                    } else {
                        format!("{} and the crew cut for {}.", desk.name(), span(away.seconds))
                    };
                    ui.label(RichText::new(under).font(text(14.0)).color(kit::pal::muted()));
                });
            });
            ui.add_space(space::S);
            let galley = ui.painter().layout_job(kit::spaced_job(&format!("+{}", away.gain.made.words()), mono(28.0), kit::pal::warm_white(), 0.04));
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
            igloo_art::paint_shell(ui.painter(), Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), Vec2::splat(28.0)));
            ui.painter().galley(pos2(rect.left() + 38.0, rect.top()), galley, kit::pal::warm_white());
            if let Some(words) = &buys_words {
                ui.add_space(space::XS);
                ui.label(RichText::new(words).font(text_strong(16.0)).color(kit::pal::mint()));
            }
            ui.add_space(space::S);
            kit::divider(ui);
            let line = |ui: &mut egui::Ui, picture: &dyn Fn(&Painter, Rect), words: &str, color: Color32| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    picture(ui.painter(), rect);
                    kit::mono_label(ui, words, 11.0, color, 0.1);
                });
            };
            if !away.gain.bonus.is_zero() {
                line(ui, &|p, r| igloo_art::paint_shell(p, r.shrink(2.0)), &format!("+{} daily bonus", away.gain.bonus.words()), kit::pal::amber());
            }
            if sardine {
                line(ui, &|p, r| igloo_art::paint_food(p, r, Food::Sardine, true), "1 sardine from the fishing hut", kit::pal::mint());
            }
            for (name, pal) in &visiting {
                line(ui, &|p, r| kit::buddy3d::paint_head(p, pal, Rect::from_center_size(r.center(), Vec2::splat(24.0)), 1.0), &format!("{name} is visiting"), kit::pal::mint());
            }
            ui.add_space(space::M);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                hauled = kit::primary_button(ui, "Collect", true);
            });
        });
        if hauled {
            self.card = None;
            (self.says, self.said_at) = (None, None);
            if let Some(Buys::Enough { aim, .. } | Buys::Toward { aim, .. }) = buys {
                self.show_me(aim, ui.input(|i| i.time));
            }
        }
    }

    // --------------------------------------------------- Names and the book ---

    /// The purse has a new name: said once, as big as it gets. True while it
    /// is on screen.
    fn name_card(&mut self, ui: &mut egui::Ui, desk: &mut Desk) -> bool {
        let b = &desk.igloo.get().bricks;
        if b.named <= b.cheered {
            return false;
        }
        let Some(word) = Shells::pow10(3 * (b.named + 1)).name().map(|(_, word)| word) else { return false };
        let dressed = desk.dressed();
        let an = if word.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
        let mut done = false;
        boxed(ui, 640.0, |ui| {
            ui.vertical_centered(|ui| {
                kit::mono_label(ui, "A new number", 11.0, kit::pal::amber(), 0.24);
                let size = (ui.available_width() / (word.len() as f32 * 0.55)).min(96.0);
                ui.label(RichText::new(word).font(kit::script(size)).color(kit::pal::warm_white()));
                ui.label(RichText::new(format!("You've got {an} {word} shells.")).font(text_strong(18.0)).color(kit::pal::mint()));
                let (rect, _) = ui.allocate_exact_size(vec2(120.0, 140.0), Sense::hover());
                let size = 88.0 * (0.4 + 0.6 * dressed.relative_size().min(1.0));
                let foot = pos2(rect.center().x, rect.bottom() - 16.0);
                art::paint_stage(ui.painter(), &dressed, buddy::standing(&dressed, foot, size), size / dressed.relative_size(), Pose::default(), buddy::alive(ui, &dressed, desk.moves));
                ui.label(RichText::new(format!("{}: \u{201c}{}! I counted twice.\u{201d}", desk.name(), capital(word))).font(text(14.0)).color(kit::pal::text()));
                ui.add_space(space::S);
                done = kit::primary_button(ui, "Nice", true);
            });
        });
        if done {
            desk.igloo.update(|s| s.bricks.cheered = s.bricks.named);
        }
        true
    }

    /// The ledger is full: Mr. Walrus closes it and gives it away. True while
    /// it is on screen.
    fn book_card(&mut self, ui: &mut egui::Ui, desk: &mut Desk) -> bool {
        let b = &desk.igloo.get().bricks;
        if b.pages < rules::PAGES || b.book_closed.is_some() {
            return false;
        }
        let (words, button) = BOOK[self.page_of_book.min(BOOK.len() - 1)];
        let mut on = false;
        boxed(ui, 520.0, |ui| {
            ui.vertical_centered(|ui| {
                kit::mono_label(ui, "The last page", 11.0, kit::pal::amber(), 0.24);
                let (rect, _) = ui.allocate_exact_size(vec2(120.0, 112.0), Sense::hover());
                let face = if self.page_of_book + 1 == BOOK.len() { igloo_art::Walrus::Pleased } else { igloo_art::Walrus::Calm };
                igloo_art::paint_walrus(ui.painter(), pos2(rect.center().x, rect.bottom()), 110.0, face, Pose::default());
                ui.add_space(space::S);
                ui.label(RichText::new(format!("\u{201c}{words}\u{201d}")).font(text_strong(17.0)).color(kit::pal::warm_white()));
                if self.page_of_book + 1 == BOOK.len() {
                    ui.add_space(space::S);
                    let (rect, _) = ui.allocate_exact_size(vec2(72.0, 56.0), Sense::hover());
                    paint_ledger(ui.painter(), rect);
                }
                ui.add_space(space::M);
                on = kit::primary_button(ui, button, true);
            });
        });
        if on {
            if self.page_of_book + 1 < BOOK.len() {
                self.page_of_book += 1;
            } else {
                self.page_of_book = 0;
                desk.igloo.update(|s| s.bricks.book_closed = Some(crate::services::local_date()));
            }
        }
        true
    }

    // ------------------------------------------------------------- The Thaw ---

    fn confirm(&mut self, ui: &mut egui::Ui, desk: &mut Desk) {
        let save = desk.igloo.get().bricks.clone();
        let mut answer = None;
        boxed(ui, 620.0, |ui| {
            kit::mono_label(ui, "The Thaw", 11.0, kit::pal::amber(), 0.24);
            ui.label(RichText::new("Start the village over for a permanent boost?").font(text_strong(18.0)).color(kit::pal::warm_white()));
            ui.add_space(space::M);
            let stars = u64::from(save.standing());
            ui.columns(2, |columns| {
                let goes = [
                    "The whole crew".to_owned(),
                    "Your mittens and ice pick".to_owned(),
                    "Every landmark but the guest igloos".to_owned(),
                ];
                let stays = [
                    "The guest igloos".to_owned(),
                    format!("NEW: {stars} frost stars. Your crew works {}% faster, forever", stars * rules::STAR_PERCENT),
                    "One memory, your pick".to_owned(),
                    "A snow globe of this Winter".to_owned(),
                    "Your shells, treats, Mr. Walrus upgrades and everything else".to_owned(),
                ];
                for (ui, (title, color, list)) in columns.iter_mut().zip([("You lose", kit::pal::amber(), &goes[..]), ("You keep", kit::pal::mint(), &stays[..])]) {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        kit::mono_label(ui, title, 11.0, color, 0.18);
                        ui.add_space(space::XS);
                        for words in list {
                            ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::text()));
                        }
                    });
                }
            });
            ui.add_space(space::S);
            ui.label(RichText::new("Rebuilt landmarks don't pay shells again. No rush: you can do this whenever you like.").font(text(13.0)).color(kit::pal::muted()));
            ui.add_space(space::M);
            ui.horizontal(|ui| {
                if kit::primary_button(ui, "Start over", true) {
                    answer = Some(true);
                }
                if kit::secondary_button(ui, "Not yet", true) {
                    answer = Some(false);
                }
            });
        });
        match answer {
            Some(true) => self.showing = Showing::Melting(0.0),
            Some(false) => self.showing = Showing::Village,
            None => {}
        }
    }

    /// The village sinks into meltwater. With reduced motion: one still
    /// picture, half melted.
    fn melt(&mut self, ui: &mut egui::Ui, desk: &mut Desk, since: f64) {
        let now = ui.input(|i| i.time);
        let since = if since == 0.0 { now } else { since };
        self.showing = Showing::Melting(since);
        let t = if desk.moves { ((now - since) / MELT) as f32 } else { 0.5 };
        let k = t.clamp(0.0, 1.0);
        let save = desk.igloo.get().bricks.clone();
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 300.0), Sense::hover());
        let ground = rect.bottom() - 60.0;
        let painter = ui.painter().with_clip_rect(rect.with_max_y(ground + 2.0).intersect(ui.clip_rect()));
        let sink = |depth: f32| (depth * k * k, 1.0 - 0.55 * k);
        let each = rect.width() / 7.0;
        for (i, place) in Place::ALL.into_iter().enumerate() {
            if place == Place::Rink && !save.has(Landmark::Rink) || place == Place::HotSpring && !save.has(Landmark::HotSpring) {
                continue;
            }
            let height = brick_art::place_height(place).min(80.0);
            let (down, alpha) = sink(height);
            brick_art::paint_place(&painter, pos2(rect.left() + each * (i as f32 + 0.5), ground - 74.0 + down), height, place, alpha);
        }
        let (down, alpha) = sink(70.0);
        brick_art::paint_hut(&painter, pos2(rect.center().x, ground + down), 180.0, Some(kit::pal::amber()), alpha);
        for (i, x) in [-230.0, -160.0, 160.0, 230.0].into_iter().enumerate().take(save.guests.len()) {
            brick_art::paint_hut(&painter, pos2(rect.center().x + x, ground + down * (0.7 + 0.1 * i as f32)), 66.0, None, 1.0);
        }
        // The meltwater, and drops falling.
        for row in 0..3 {
            let y = ground + 8.0 + 12.0 * row as f32;
            let points: Vec<Pos2> = (0..=60)
                .map(|i| {
                    let x = rect.left() + rect.width() * i as f32 / 60.0;
                    pos2(x, y + 2.5 * (i as f32 * 0.9 + row as f32 * 2.0 + (now * 1.4) as f32 * f32::from(desk.moves)).sin())
                })
                .collect();
            ui.painter().add(egui::Shape::line(points, Stroke::new(1.5, kit::accent().gamma_multiply((0.25 + 0.5 * k) / (row as f32 + 1.0)))));
        }
        let words = if t < 0.35 { "Spring comes to the village." } else if t < 0.7 { "Drip. Drop. The crew takes off its scarves." } else { "Only the good parts stay." };
        ui.painter().text(pos2(rect.center().x, rect.bottom() - 14.0), Align2::CENTER_CENTER, words, text(15.0), kit::pal::text());
        ui.add_space(space::S);
        let mut on = t >= 1.0;
        ui.vertical_centered(|ui| {
            if desk.moves {
                on |= kit::link(ui, "Skip", kit::accent(), true);
                ui.ctx().request_repaint();
            } else {
                on |= kit::secondary_button(ui, "Go on", true);
            }
        });
        if on {
            self.showing = Showing::Memory;
        }
    }

    fn memory(&mut self, ui: &mut egui::Ui, desk: &mut Desk) {
        let offers: Vec<Memory> = rules::memories(&desk.igloo.get().bricks).collect();
        let mut picked = None;
        kit::mono_label(ui, "The Thaw", 11.0, kit::pal::amber(), 0.24);
        ui.label(RichText::new("Keep one memory of this Winter.").font(text_strong(18.0)).color(kit::pal::warm_white()));
        ui.add_space(space::M);
        grid(ui, &offers, 220.0, 3, 130.0, |ui, rect, _, memory| {
            if pick_box(ui, rect, memory.label(), memory.label(), false, true).clicked() {
                picked = Some(*memory);
            }
            let painter = ui.painter();
            let icon = match memory {
                Memory::EarlyRisers => Icon::Snowman,
                Memory::LongNights => Icon::Star,
                Memory::WarmMittens => Icon::Mitten,
            };
            brick_art::paint_icon(painter, Rect::from_center_size(rect.min + vec2(28.0, 28.0), Vec2::splat(30.0)), icon, kit::accent());
            painter.text(rect.min + vec2(14.0, 60.0), Align2::LEFT_CENTER, memory.label(), text_strong(15.0), kit::pal::warm_white());
            let about = painter.layout(memory.about().to_owned(), text(13.0), kit::pal::text(), rect.width() - 28.0);
            painter.galley(rect.min + vec2(14.0, 76.0), about, kit::pal::text());
        });
        if let Some(memory) = picked {
            let day = desk.settings.get().buddy.days;
            if desk.igloo.update(|s| rules::thaw(s, memory, day)).is_some() {
                let time = ui.input(|i| i.time);
                self.say(BrickNews::Thaw, desk, time);
                self.side = Side::Crew;
            }
            self.showing = Showing::Village;
        }
    }

    fn shelf(&mut self, ui: &mut egui::Ui, desk: &mut Desk) {
        let globes = desk.igloo.get().bricks.globes.clone();
        kit::section_label(ui, "Snow globes");
        ui.label(RichText::new("One for every Winter that melted.").font(text(14.0)).color(kit::pal::text()));
        ui.add_space(space::M);
        let newest: Vec<Globe> = globes.into_iter().rev().collect();
        grid(ui, &newest, 160.0, 6, 176.0, |ui, rect, _, globe| {
            ui.painter().rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
            let painter = ui.painter();
            brick_art::paint_globe(painter, Rect::from_center_size(pos2(rect.center().x, rect.top() + 54.0), vec2(80.0, 90.0)));
            painter.text(pos2(rect.center().x, rect.top() + 116.0), Align2::CENTER_CENTER, format!("Winter {}", globe.night), text_strong(15.0), kit::pal::warm_white());
            centred(painter, pos2(rect.center().x, rect.top() + 138.0), &format!("Day {} · {}", globe.day, kit::plural(globe.landmarks as usize, "landmark")), 9.5, kit::pal::muted(), 0.08);
            let friends = globe.friends.join(", ");
            if !friends.is_empty() {
                label(painter, pos2(rect.center().x, rect.top() + 158.0), &friends, kit::pal::mint(), rect.width() - 12.0);
                ui.interact(rect, ui.scope_id().with(("globe", globe.night)), Sense::hover()).on_hover_text(format!("With {friends}"));
            }
        });
        ui.add_space(space::M);
        if kit::link(ui, "Back to the village", kit::accent(), true) {
            self.showing = Showing::Village;
        }
    }
}

/// What Mr. Walrus says as he closes the full ledger, and the button under it.
const BOOK: [(&str, &str); 3] = [
    ("That was the last page. I have been filling this book since your first brick.", "Go on"),
    ("Every lantern is in it, and every haul. I added them up twice.", "Go on"),
    ("There's nothing left for me to add. The village keeps itself now. Here. It's yours.", "Take the ledger"),
];

/// The ledger, closed: a cover, its spine and a clasp.
pub fn paint_ledger(painter: &Painter, rect: Rect) {
    let cover = rect.shrink2(vec2(rect.width() * 0.14, rect.height() * 0.06));
    kit::paint::neon_rect(painter, cover, 1.5, kit::pal::amber(), 0.8);
    let spine = cover.left() + cover.width() * 0.2;
    kit::paint::neon_line(painter, vec![pos2(spine, cover.top()), pos2(spine, cover.bottom())], 1.5, kit::pal::amber());
    for part in [0.3, 0.44] {
        let y = cover.top() + cover.height() * part;
        painter.line_segment([pos2(spine + 8.0, y), pos2(cover.right() - 8.0, y)], Stroke::new(1.5, kit::pal::violet()));
    }
    painter.circle_stroke(pos2(cover.right(), cover.center().y), 3.0, Stroke::new(1.5, kit::pal::amber()));
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

/// The footer: the daily bonus, who is visiting, and how long the crew goes on.
fn footer(ui: &mut egui::Ui, desk: &Desk, friends: &[Friend]) {
    let save = desk.igloo.get();
    kit::divider(ui);
    ui.add_space(space::S);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    let painter = ui.painter();
    let order = (rect.width() * 0.5).min(420.0);
    let (_, part) = rules::order(save);
    let words = if save.today.brick_order { "Daily bonus · paid today".to_owned() } else { "Daily bonus · fills itself".to_owned() };
    small(painter, pos2(rect.left(), rect.top() + 6.0), Align2::LEFT_CENTER, &words, kit::accent());
    let shells = format!("+{}", economy::worth(save, economy::BRICKS_ORDER_MINUTES, economy::BRICKS_ORDER).short());
    amount(painter, pos2(rect.left() + order - 40.0, rect.top() + 6.0), 14.0, igloo_art::paint_shell, &shells, kit::pal::amber());
    line(painter, pos2(rect.left(), rect.bottom() - 2.0), order, part, kit::accent());
    ui.interact(Rect::from_min_size(rect.min, vec2(order, 20.0)), ui.scope_id().with("order"), Sense::hover())
        .on_hover_text("Nothing to do: everything your village makes fills this bar. A full bar pays bonus shells, once a day.");

    if !save.bricks.names.is_empty() {
        ui.add_space(space::S);
        let reached: Vec<String> = save
            .bricks
            .names
            .iter()
            .filter_map(|n| {
                let word = Shells::pow10(3 * (n.step + 1)).name()?.1;
                let day = crate::shell::buddy::day_words(&n.day).unwrap_or_default();
                Some(format!("{word} {day}"))
            })
            .collect();
        ui.horizontal_wrapped(|ui| {
            kit::mono_label(ui, &format!("Numbers reached: {}", reached.join(" \u{b7} ")), 11.0, kit::pal::muted(), 0.1);
        });
    }
    let visiting = rules::visitors(save, friends);
    let words = match visiting.as_slice() {
        [] if save.bricks.guests.is_empty() => "Friends with an igloo here can visit".to_owned(),
        [] => "Nobody visiting just now".to_owned(),
        [one] => format!("{} is visiting · +{}%", one.card.name, rules::VISITOR_PERCENT),
        more => format!("{} visiting · +{}%", more.len(), rules::VISITOR_PERCENT * more.len() as u64),
    };
    let color = if visiting.is_empty() { kit::pal::muted() } else { kit::pal::mint() };
    ui.add_space(space::S);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::L;
        kit::mono_label(ui, &words, 11.0, color, 0.1);
        let hours = rules::away_cap(&save.bricks) / 3600;
        kit::mono_label(ui, &format!("Crew keeps going {hours} h after you leave"), 11.0, kit::pal::muted(), 0.1);
        if save.bricks.stars > 0 {
            let stars = u64::from(save.bricks.stars);
            kit::mono_label(ui, &format!("Winter {} · {stars} frost stars · +{}%", save.bricks.night(), stars * rules::STAR_PERCENT), 11.0, kit::pal::amber(), 0.1);
        }
    });
}

/// Said once, to a save from when bricks were their own money.
fn bought_note(ui: &mut egui::Ui, desk: &mut Desk) {
    let bought = desk.igloo.get().bricks.walrus_bought;
    if bought.is_zero() {
        return;
    }
    let mut close = false;
    kit::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Mr. Walrus bought all your bricks: {}.", bought.count())).font(text(14.0)).color(kit::pal::warm_white()));
            close = kit::small_button(ui, "Close", true);
        });
    });
    ui.add_space(space::M);
    if close {
        desk.igloo.update(|s| s.bricks.walrus_bought = Shells::ZERO);
    }
}

/// Mr. Walrus's doublings (his ledger, in the rules): what is on sale, when and for how much.
fn ledger(ui: &mut egui::Ui, desk: &mut Desk, lit: Option<bool>) {
    let save = desk.igloo.get();
    let bought = save.bricks.pages.min(rules::PAGES);
    let ready = rules::page_ready(save);
    let price = rules::page_price(&save.bricks);
    let mut buy = false;
    let top = ui.cursor().top();
    kit::card(ui, |ui| {
        let words = |ui: &mut egui::Ui, words: &str, color: Color32| {
            ui.label(RichText::new(words).font(text(14.0)).color(color));
        };
        kit::split_row(
            ui,
            |ui| kit::mono_label(ui, "Mr. Walrus's upgrade", 11.0, kit::pal::amber(), 0.18),
            |ui| kit::mono_label(ui, &format!("{bought} bought so far"), 11.0, kit::pal::muted(), 0.12),
        );
        if ready == rules::Ready::Full {
            words(ui, "The book is full. The village keeps earning.", kit::pal::warm_white());
            return;
        }
        ui.label(RichText::new("Double your shells, forever").font(text_strong(18.0)).color(kit::pal::warm_white()));
        words(ui, "Your village earns twice as much.", kit::pal::text());
        match ready {
            rules::Ready::No { .. } if !save.bricks.has_crew() => words(ui, "Hire crew to start unlocking it.", kit::pal::text()),
            rules::Ready::No { hours_left, .. } => {
                words(ui, &format!("Unlocks in {}", kit::plural(hours_left as usize, "hour")), kit::pal::text());
                let cap = rules::away_cap(&save.bricks) / 3600;
                words(ui, &format!("Counts down with Banada closed too, up to {cap} h each time."), kit::pal::muted());
            }
            rules::Ready::Short(short) => words(ui, &format!("{} more to go.", short.count()), kit::pal::muted()),
            _ => {}
        }
        ui.add_space(space::XS);
        ui.horizontal(|ui| {
            price_box(ui, price);
            buy = kit::secondary_button(ui, "Buy", ready == rules::Ready::Yes);
        });
    });
    if let Some(scroll) = lit {
        let rect = Rect::from_min_max(pos2(ui.min_rect().left(), top), pos2(ui.min_rect().right(), ui.cursor().top() - ui.spacing().item_spacing.y));
        light(ui, rect, scroll);
    }
    if buy {
        desk.igloo.update(rules::sign_page);
    }
}

/// A price in its own amber box.
fn price_box(ui: &mut egui::Ui, price: Shells) {
    let color = kit::pal::amber();
    egui::Frame::new().fill(color.gamma_multiply(0.08)).stroke(Stroke::new(1.0, color)).inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            igloo_art::paint_shell(ui.painter(), rect.shrink(1.0));
            ui.add_space(space::XS);
            ui.label(RichText::new(price.count()).font(text_strong(16.0)).color(color));
        });
    });
}

/// An outline round what the player was shown to.
fn light(ui: &egui::Ui, rect: Rect, scroll: bool) {
    kit::paint::neon_rect(ui.painter(), rect, 1.0, kit::pal::mint(), 0.8);
    if scroll {
        ui.scroll_to_rect(rect, None);
    }
}

fn crew_name(crew: Crew, many: bool) -> &'static str {
    let (one, more) = match crew {
        Crew::Snowman => ("snowman", "snowmen"),
        Crew::Lemmings => ("lemming crew", "lemming crews"),
        Crew::Sled => ("sled team", "sled teams"),
        Crew::Saw => ("ice saw", "ice saws"),
        Crew::Walrus => ("walrus foreman", "walrus foremen"),
        Crew::Kiln => ("aurora kiln", "aurora kilns"),
    };
    if many { more } else { one }
}

/// A thing as it is named in a sentence.
fn thing(save: &IglooSave, aim: Aim) -> String {
    match aim {
        Aim::Crew(crew @ Crew::Saw | crew @ Crew::Kiln) => format!("an {}", crew_name(crew, false)),
        Aim::Crew(crew) => format!("a {}", crew_name(crew, false)),
        Aim::Tool(Tool::Mittens) if save.bricks.level(Tool::Mittens) == 0 => "mittens".to_owned(),
        Aim::Tool(Tool::Mittens) => "better mittens".to_owned(),
        Aim::Tool(Tool::IcePick) if save.bricks.level(Tool::IcePick) == 0 => "an ice pick".to_owned(),
        Aim::Tool(Tool::IcePick) => "a better ice pick".to_owned(),
        Aim::Landmark(Landmark::Igloo) => "your igloo".to_owned(),
        Aim::Landmark(Landmark::Guests) => "a guest igloo".to_owned(),
        Aim::Landmark(l) => format!("the {}", l.label().to_lowercase()),
        Aim::Page => "doubling your shells".to_owned(),
    }
}

/// A thing as it is named on its own.
fn title(save: &IglooSave, aim: Aim) -> String {
    match aim {
        Aim::Crew(crew) => crew.label().to_owned(),
        Aim::Landmark(l) => l.label().to_owned(),
        Aim::Page => "Double your shells".to_owned(),
        Aim::Tool(_) => {
            let words = thing(save, aim);
            let words = words.strip_prefix("an ").or_else(|| words.strip_prefix("a ")).unwrap_or(&words);
            let mut letters = words.chars();
            letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
        }
    }
}

/// Under the haul: what it is good for.
fn buys_words(save: &IglooSave, buys: Buys) -> String {
    match buys {
        Buys::Enough { aim: Aim::Crew(crew), count } => {
            let more = if save.bricks.count(crew) > 0 { " more" } else { "" };
            format!("Enough for {}{more} {}", Shells::from(count).words(), crew_name(crew, count != 1))
        }
        Buys::Enough { aim: aim @ Aim::Landmark(_), .. } => format!("Enough to build {}", thing(save, aim)),
        Buys::Enough { aim: Aim::Page, .. } => "Enough to double your shells forever".to_owned(),
        Buys::Enough { aim, .. } => format!("Enough for {}", thing(save, aim)),
        Buys::Toward { aim, percent: 45..=55 } => format!("Halfway to {}", thing(save, aim)),
        Buys::Toward { aim, percent } => format!("{percent}% of the way to {}", thing(save, aim)),
    }
}

/// "Next: Sled team · 1,100 shells · in 12 minutes".
fn next_words(save: &IglooSave, next: Coming) -> String {
    let wait = match next.minutes {
        Some(m) => wait_words(m),
        None => "tap to earn it".to_owned(),
    };
    format!("Next: {} \u{b7} {} shells \u{b7} {wait}", title(save, next.aim), fits(next.price))
}

fn wait_words(minutes: u64) -> String {
    match minutes {
        0..=1 => "in a minute".to_owned(),
        2..60 => format!("in {minutes} minutes"),
        60..2_880 if minutes.is_multiple_of(60) || minutes >= 600 => format!("in {}", kit::plural(minutes.div_ceil(60) as usize, "hour")),
        60..2_880 => format!("in {} h {} min", minutes / 60, minutes % 60),
        2_880..525_600 => format!("in {} days", minutes.div_ceil(1_440)),
        _ => "in over a year".to_owned(),
    }
}

fn tools(ui: &mut egui::Ui, desk: &mut Desk, lit: Option<(Tool, bool)>) {
    let save = desk.igloo.get().clone();
    for (tool, icon) in Tool::ALL.into_iter().zip([Icon::Mitten, Icon::Pick]) {
        let price = rules::tool_price(&save.bricks, tool).map(Shells::from);
        let level = save.bricks.level(tool);
        let owned = format!("{level} / {}", rules::TOOL_LEVELS);
        let mut after = save.clone();
        after.shells = Shells::MAX;
        let note = if rules::buy_tool(&mut after, tool) {
            let more = rules::tap_power(&after, 0).saturating_sub(rules::tap_power(&save, 0));
            format!("Next: +{} a tap", more.words())
        } else {
            "As good as it gets".to_owned()
        };
        let can = price.is_some_and(|p| save.shells >= p);
        let lit = lit.filter(|(t, _)| *t == tool).map(|(_, scroll)| scroll);
        let row = Row { icon, name: tool.label(), owned: &owned, note: &note, batch: "", price, can, lit };
        if row.show(ui, "Buy").clicked() && can {
            desk.igloo.update(|s| rules::buy_tool(s, tool));
        }
    }
}

/// A crew member or a tool.
struct Row<'a> {
    icon: Icon,
    name: &'a str,
    owned: &'a str,
    note: &'a str,
    /// How many the price is for, over it. "" for one thing.
    batch: &'a str,
    price: Option<Shells>,
    can: bool,
    /// Lit, and whether to scroll to it.
    lit: Option<bool>,
}

impl Row<'_> {
    /// The row; its response is the price button's.
    fn show(&self, ui: &mut egui::Ui, verb: &str) -> Response {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        let button = Rect::from_min_max(pos2(rect.right() - 98.0, rect.top() + 8.0), pos2(rect.right(), rect.bottom() - 8.0));
        let sense = if self.price.is_some() { Sense::click() } else { Sense::hover() };
        let response = ui.interact(button, ui.scope_id().with(self.name), sense);
        if let Some(scroll) = self.lit {
            light(ui, rect.expand2(vec2(4.0, -1.0)), scroll);
        }
        let painter = ui.painter();
        painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, kit::look().line_soft));
        let color = if self.can { kit::pal::mint() } else if self.owned.is_empty() || self.price.is_none() { kit::pal::muted() } else { kit::accent() };
        brick_art::paint_icon(painter, Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), Vec2::splat(26.0)), self.icon, color);
        let left = rect.left() + 38.0;
        let name = painter.text(pos2(left, rect.top() + 18.0), Align2::LEFT_CENTER, self.name, text_strong(14.0), kit::pal::warm_white());
        painter.text(pos2(name.right() + 7.0, rect.top() + 18.0), Align2::LEFT_CENTER, self.owned, mono(11.0), kit::pal::muted());
        kit::paint::text_elided(painter, pos2(left, rect.top() + 36.0), self.note, mono(10.5), color, button.left() - left - 6.0);
        match self.price {
            Some(price) => {
                let words = if price == Shells::MAX { "Too many".to_owned() } else { fits(price) };
                draw_price(painter, button, self.batch, &words, self.can, response.hovered());
                let many = if self.batch.is_empty() { String::new() } else { format!(" {}", self.batch) };
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, self.can, format!("{verb} {}{many} for {words} shells", self.name)));
                if self.can { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
            }
            None => response,
        }
    }
}

fn draw_price(painter: &Painter, rect: Rect, over: &str, words: &str, can: bool, hovered: bool) {
    let color = if can { kit::pal::mint() } else { kit::pal::muted() };
    if can {
        painter.rect_filled(rect, kit::radius::BUTTON, color.gamma_multiply(if hovered { 0.14 } else { 0.05 }));
        kit::paint::neon_rect(painter, rect, 1.0, color, if hovered { 0.8 } else { 0.4 });
    } else {
        painter.rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
    }
    let size = if words.chars().count() > 11 { 9.5 } else { 11.0 };
    let mut middle = rect.center();
    if !over.is_empty() {
        painter.text(middle - vec2(0.0, 8.0), Align2::CENTER_CENTER, over, mono(9.5), color);
        middle.y += 7.0;
    }
    painter.text(middle, Align2::CENTER_CENTER, words, mono(size), color);
}

/// True when pressed and affordable.
fn price_button(ui: &mut egui::Ui, rect: Rect, words: &str, can: bool, hint: &str) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(hint), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can, hint));
    draw_price(ui.painter(), rect, "", words, can, response.hovered());
    let response = if can { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    response.on_hover_text(hint).clicked() && can
}

/// A dim landmark in the scene can be built by clicking it.
fn build_spot(ui: &mut egui::Ui, rect: Rect, landmark: Landmark, price: Shells, can: bool) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("spot", landmark.label())), Sense::click());
    if can && response.hovered() {
        kit::paint::neon_rect(ui.painter(), rect.shrink(2.0), 1.0, kit::pal::mint(), 0.4);
    }
    let response = if can { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    let words = format!("{}: {} shells{}", landmark.label(), price.words(), if can { ". Click to build it." } else { "" });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can, &words));
    response.on_hover_text(words).clicked() && can
}

/// An outlined card in the middle of the page.
fn boxed(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    let width = width.min(ui.available_width());
    let side = (ui.available_width() - width) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(side);
        let response = egui::Frame::new()
            .inner_margin(24)
            .show(ui, |ui| {
                ui.set_width(width - 48.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(space::S, 6.0);
                    add(ui);
                });
            })
            .response;
        kit::paint::neon_rect(ui.painter(), response.rect, 1.0, kit::accent(), 0.5);
    });
}

/// Small mono capitals under something, cut off with "…" if too wide.
fn label(painter: &Painter, at: Pos2, words: &str, color: Color32, width: f32) {
    let mut words = words.to_uppercase();
    loop {
        let galley = painter.layout_job(kit::spaced_job(&words, mono(10.0), color, 0.06));
        if galley.size().x <= width || words.chars().count() <= 2 {
            painter.galley(at - galley.size() / 2.0, galley, color);
            return;
        }
        words = words.trim_end_matches('…').to_owned();
        words.pop();
        words.push('…');
    }
}

fn small(painter: &Painter, at: Pos2, align: Align2, words: &str, color: Color32) {
    let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), mono(11.0), color, 0.1));
    let rect = align.anchor_size(at, galley.size());
    painter.galley(rect.min, galley, color);
}

/// A 3 px line, `full` 0 to 1.
fn line(painter: &Painter, from: Pos2, width: f32, full: f32, color: Color32) {
    painter.line_segment([from, from + vec2(width, 0.0)], Stroke::new(3.0, kit::look().track));
    if full > 0.0 {
        kit::paint::neon_line(painter, vec![from, from + vec2(width * full.min(1.0), 0.0)], 3.0, color);
    }
}

/// The amount in words where they are short, else "12.5Zg".
fn fits(n: Shells) -> String {
    let words = n.words();
    if words.len() <= 12 { words } else { n.short() }
}

/// "6 h 12 min".
fn span(seconds: u64) -> String {
    let (h, m) = (seconds / 3600, seconds % 3600 / 60);
    match (h, m) {
        (0, m) => format!("{} min", m.max(1)),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

#[cfg(debug_assertions)]
impl Bricks {
    /// `bricks`, `bricks-away`, `thaw` and `globes` in `BANADA_BUDDY_PREVIEW`:
    /// a village for a picture. They change the data of the copy they run in.
    pub fn preview(&mut self, words: &[&str], igloo: &mut Igloo, days: u32) -> bool {
        use crate::games::bricks::{BrickSave, Guest};
        let has = |w: &str| words.contains(&w);
        if !["bricks", "bricks-away", "thaw", "globes", "ledger", "ledger-full", "walrus-note", "billion"].iter().any(|w| has(w)) {
            return false;
        }
        let tower = has("thaw") || has("globes");
        // Keys and names of `Friends`' own made-up lineup.
        let guests = [("Pixel", "Sam"), ("Bolt", "Alex"), ("Moose", "Jo"), ("Comet", "Kim")];
        igloo.update(|s| {
            economy::opened(s, days);
            (s.today.brick_first, s.today.loads, s.today.load_made) = (!has("bricks-away"), 1, Shells::from(2_000u32));
            s.shells = Shells::from(41_820u32);
            let mut b = BrickSave { crew: [8, 4, 1, 0, 0, 0], tools: [2, 0], ..Default::default() };
            b.guests = guests.iter().map(|(key, name)| Guest { key: (*key).into(), name: (*name).into() }).collect();
            b.guests.truncate(if tower { 4 } else { 2 });
            (b.guests_paid, b.last) = (b.guests.len() as u32, now_secs());
            b.built = vec![Landmark::Igloo, Landmark::Lanterns, Landmark::Hut];
            if tower {
                b.built.extend([Landmark::Depot, Landmark::Cocoa, Landmark::Lighthouse, Landmark::Tower]);
                (s.shells, b.crew) = (Shells::from(184_500_000u32), [31, 24, 18, 12, 7, 3]);
            }
            b.paid = b.built.clone();
            if has("globes") {
                (b.night, b.stars, b.built) = (3, 17, vec![Landmark::Igloo]);
                b.globes = (1..=2).map(|n| Globe { night: n, day: 30 * n, landmarks: 7 + n, friends: vec!["Sam".into(), "Alex".into(), "Jo".into()] }).collect();
            }
            if has("bricks-away") {
                b.last -= 6 * 3600 + 12 * 60;
            }
            if has("ledger") {
                (b.pages, b.read_ms, s.shells) = (4, u64::MAX / 2, Shells::from(20_000_000_000u64));
                b.crew = [120, 60, 30, 10, 2, 0];
            }
            if has("ledger-full") {
                b.pages = rules::PAGES;
            }
            if has("walrus-note") {
                b.walrus_bought = Shells::from(1_284_300u32);
            }
            if has("billion") {
                (b.names_counted, b.named) = (true, 2);
                b.names = vec![rules::Named { step: 2, day: "2026-12-23".into() }];
                s.shells = Shells::pow10(9);
            }
            s.bricks = b;
        });
        if has("thaw") {
            self.showing = Showing::Confirm;
        }
        if has("globes") {
            self.showing = Showing::Globes;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        assert_eq!([Shells::from(62_480u32), Shells::pow10(9), Shells::pow10(40)].map(fits), ["62,480", "1 billion", "10Wa"]);
        assert_eq!([30, 60 * 45, 8 * 3600, 22_320].map(span), ["1 min", "45 min", "8 h", "6 h 12 min"]);
    }

    #[test]
    fn the_button_takes_the_price_it_shows() {
        let mut save = IglooSave { shells: Shells::from(5_000_000u32), ..Default::default() };
        save.bricks.crew = [20, 3, 0, 0, 0, 0];
        for many in Many::ALL {
            for crew in [Crew::Snowman, Crew::Lemmings] {
                let (k, price) = many.batch(&save, crew);
                assert_eq!(price, (0..k).fold((Shells::ZERO, save.bricks.clone()), |(sum, mut b), _| {
                    let p = rules::crew_price(&b, crew);
                    b.crew[crew as usize] += 1;
                    (sum + p, b)
                }).0, "{many:?}");
                let mut after = save.clone();
                assert!(rules::hire(&mut after, crew, k, 1), "{many:?}");
                assert_eq!((after.bricks.count(crew), save.shells.checked_sub(after.shells)), (save.bricks.count(crew) + k, Some(price)));
            }
        }
        assert_eq!(Many::Next.batch(&save, Crew::Snowman).0, 5);
        let (max, _) = Many::Max.batch(&save, Crew::Snowman);
        assert!(!rules::hire(&mut save.clone(), Crew::Snowman, max + 1, 1));
    }

    #[test]
    fn the_crew_rows_add_up_to_the_total() {
        let mut save = IglooSave::default();
        save.bricks.crew = [101, 33, 27, 3, 1, 1];
        (save.bricks.pages, save.bricks.stars, save.rank.prestige) = (7, 13, 3);
        for (visitors, flurry) in [(0, false), (3, false), (10, true)] {
            let total = rules::rate(&save, visitors, flurry);
            let rows: Shells = Crew::ALL.iter().map(|c| rules::rate_of(&save, *c, visitors, flurry)).sum();
            let short = total.checked_sub(rows).expect("rows never say more than the total");
            assert!(short < Shells::from(12u32), "{rows} of {total}");
        }
    }

    /// Every view of the page, empty and full, narrow and wide, lays out.
    #[test]
    fn every_view_draws() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut settings = super::super::tests::settings();
        let mut notes = Notifications::default();
        let mut igloo = Igloo::open(None, "test");
        for words in [vec![], vec!["bricks"], vec!["bricks-away"], vec!["thaw"], vec!["globes"], vec!["ledger", "walrus-note"], vec!["ledger-full"]] {
            let mut page = Bricks::default();
            page.preview(&words, &mut igloo, 12);
            page.poll(&mut igloo, &[], false, &mut notes);
            assert_eq!(page.card.is_some(), words == ["bricks-away"]);
            for showing in [page.showing, Showing::Melting(0.0), Showing::Memory] {
                page.showing = showing;
                for (size, side) in [(vec2(700.0, 600.0), Side::Village), (vec2(1280.0, 800.0), Side::Crew), (vec2(1280.0, 800.0), Side::Tools)] {
                    page.side = side;
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                    let mut out = ctx.run_ui(input, |ui| {
                        let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
                        page.show(ui, &mut desk, &[]);
                    });
                    out.textures_delta.clear();
                    assert!(out.shapes.len() > 10, "{words:?}");
                }
            }
        }
    }
}
