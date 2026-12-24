//! Brick by Brick: the village, the buddy at the brick button, the crew, and
//! the Thaw. The rules are in `crate::games::bricks`; here is what is on
//! screen, and the crew's clock while Banada is open.

use banada_core::shells::Shells;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use banada_core::buddy::Friend;
use banada_ui::{
    sticker::{self, Sticker},
    brick_art::{self, Icon, Place},
    igloo_art,
    sprite::Pose,
};

use super::*;

mod island;
mod view;

use island::Spot;
use view::Tab;
use crate::{
    games::bricks::{self as rules, Aim, Away, Buys, Crew, Flurry, Gain, Globe, Landmark, Memory, Tool},
    shell::buddy::talk::{self, BrickNews, Dice},
};

/// The crew's clock ticks this often where the purse shows, and elsewhere.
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
/// The ice gives under a tap for this long, a tap's shells float this long,
/// and a burst flies this long, in seconds.
const PUSH: f64 = 0.14;
const CHIP: f64 = 0.8;
const BURST: f64 = 0.7;
/// A shorter time away isn't worth a line on Home, in seconds.
const HOME_HAUL: u64 = 10 * 60;
/// How long the thing a haul was for stays lit, in seconds.
const LIT: f64 = 4.0;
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
    tab: Tab,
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
    taps: u32,
    last_tap: f64,
    /// The taps whose shells are still floating off the ice: when, and which.
    chips: Vec<(f64, u32)>,
    /// When the ice last burst, and whether a flurry was on the frame before.
    burst: f64,
    was_on: bool,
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

/// What is in the ice: coloured light, a golden shell frozen in it, clearer
/// with every crack, and glints.
fn inside(painter: &Painter, block: Rect, cracks: u32, time: f64) {
    let (wide, middle) = (block.width(), block.center());
    let turn = (time * 0.6) as f32;
    for (i, colour) in [kit::pal::violet(), kit::pal::mint(), kit::accent()].into_iter().enumerate() {
        let a = turn + i as f32 * std::f32::consts::TAU / 3.0;
        let at = middle + vec2(a.cos(), a.sin()) * wide * 0.13;
        for grow in [0.25, 0.19, 0.13, 0.07] {
            painter.circle_filled(at, wide * grow, colour.gamma_multiply(0.12));
        }
    }
    let shell = Rect::from_center_size(middle + vec2(0.0, wide * 0.02), Vec2::splat(wide * 0.42));
    let clear = 0.55 + 0.17 * cracks as f32;
    sticker::paint_in(painter, shell, Sticker::Shell, kit::sprite::Pose { alpha: clear, ..Default::default() });
    for (i, (x, y)) in [(-0.27, -0.2), (0.24, -0.27), (0.29, 0.14), (-0.2, 0.24)].into_iter().enumerate() {
        let k = ((time * 1.3 + i as f64 * 0.9).sin() as f32 * 0.5 + 0.5).powi(3);
        let (at, long) = (middle + vec2(x, y) * wide, wide * (0.025 + 0.04 * k));
        let line = Stroke::new((wide * 0.012).max(1.0), Color32::WHITE.gamma_multiply(0.35 + 0.65 * k));
        painter.line_segment([at - vec2(long, 0.0), at + vec2(long, 0.0)], line);
        painter.line_segment([at - vec2(0.0, long), at + vec2(0.0, long)], line);
    }
}

impl Bricks {
    /// The player went elsewhere: what was half-way is dropped.
    pub fn left(&mut self) {
        self.showing = Showing::Village;
        self.lit = None;
        (self.taps, self.says, self.said_at) = (0, None, None);
        self.chips.clear();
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
    /// just brought one. `counting`: the purse is on show, so it should go up
    /// all the time. Returns when to come again.
    pub fn poll(&mut self, igloo: &mut Igloo, friends: &[Friend], sardine: bool, counting: bool, notes: &mut Notifications) -> Duration {
        self.pass();
        let now = Instant::now();
        let tick = if counting { TICK } else { IDLE_TICK };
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
                    igloo.update_often(IDLE_TICK, |s| {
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

    /// UI testing: `do haul <shells>`, as after a night away.
    #[cfg(feature = "ui-testing")]
    pub fn test_haul(&mut self, made: Shells) {
        let gain = rules::Gain { made, bonus: Shells::default() };
        self.card = Some(Card { away: rules::Away { seconds: HOME_HAUL, gain }, sardine: false, start: false });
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
        self.pass();
        let due = rules::head_start_due(&desk.igloo.get().bricks);
        if let Some(shells) = due.then(|| desk.igloo.update(|s| rules::head_start(s, now_secs()))).flatten() {
            let away = Away { seconds: 0, gain: Gain { made: shells, bonus: Shells::ZERO } };
            self.card = Some(Card { away, sardine: false, start: true });
        }
        ui.ctx().request_repaint_after(if self.flurry.meter > 0 { Duration::from_millis(200) } else { TICK });
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            kit::fit::bar_in_margin(ui);
            kit::page_scroll(ui, |ui| {
                let who = Who::of(desk.settings.get());
                let sheet = kit::fit::Fit::page(ui);
                // The island's page has its own sign; the cards over it are
                // titled as any page is.
                let village = self.card.is_none() && matches!(self.showing, Showing::Village);
                if village {
                    sheet.walls(ui);
                    nav = menu(ui, Page::Bricks, &who, Some(&Purse { save: desk.igloo.get(), change: None }));
                } else {
                    nav = header(ui, Page::Bricks, "Mini-games \u{b7} idle", "Brick by Brick", desk.igloo.get(), &who);
                }
                bought_note(ui, desk);
                if self.card.is_some() {
                    self.away_card(ui, desk, friends);
                } else if self.name_card(ui, desk) || self.book_card(ui, desk) {
                } else {
                    match self.showing {
                        Showing::Village => self.game(ui, desk, friends, &sheet),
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

    /// Open the tab `aim` is bought on and light its row.
    fn show_me(&mut self, aim: Aim, time: f64) {
        self.tab = Tab::of(aim);
        self.lit = Some((aim, time, true));
    }

    /// `Some` while `aim` is lit; true the first time, to scroll there.
    fn lit_now(&mut self, aim: Aim) -> Option<bool> {
        match &mut self.lit {
            Some((lit, _, scroll)) if *lit == aim => Some(std::mem::take(scroll)),
            _ => None,
        }
    }

    /// The island in `rect`, and what a click on it does.
    fn village(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], rect: Rect, most: f32) {
        let save = desk.igloo.get().bricks.clone();
        let next = rules::next(&save, friends);
        let shells = desk.igloo.get().shells;
        let visiting: Vec<String> = rules::visitors(desk.igloo.get(), friends).iter().map(|f| f.key.clone()).collect();
        let time = ui.input(|i| i.time);
        let moving = desk.moves && kit::smooth::watched(ui.ctx());
        let hunter = self.hunter_clip(ui, moving);
        let isle = island::Isle { save: &save, friends, visiting: &visiting, next, time: moving.then_some(time), hunter };
        let spots = island::paint(ui.painter(), rect, &isle, most);
        if moving {
            kit::smooth::next(ui.ctx());
        }

        let mut build = false;
        let mut ice = None;
        for (slot, spot) in spots {
            match spot {
                Spot::Ice => ice = Some(slot),
                Spot::Built(landmark) => {
                    ui.interact(slot, ui.scope_id().with(("spot", landmark.label())), Sense::hover()).on_hover_text(format!("{} +{}%", landmark.label(), rules::STAR_PERCENT));
                }
                Spot::Next(landmark, price) => build |= build_spot(ui, slot, landmark, price, shells >= price),
                Spot::Hunter => {
                    let response = ui.interact(slot, ui.scope_id().with("foreman"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Hunter"));
                    if response.on_hover_text("Hunter, the foreman").clicked() {
                        self.nod(ui);
                    }
                }
                Spot::Guest(i) => {
                    let Some(guest) = save.guests.get(i) else { continue };
                    let Some(friend) = friends.iter().find(|f| f.key == guest.key && visiting.contains(&f.key)) else {
                        let name = friends.iter().find(|f| f.key == guest.key).map_or(guest.name.as_str(), |f| f.card.name.as_str());
                        let name = if name.is_empty() { "A friend" } else { name };
                        let dark = format!("{name}'s igloo. It lights up, +{}%, while they're in Banada.", rules::VISITOR_PERCENT);
                        ui.interact(slot, ui.scope_id().with(("guest", i)), Sense::hover()).on_hover_text(dark);
                        continue;
                    };
                    let spot = ui.interact(slot, ui.scope_id().with(("guest", i)), Sense::click());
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
        }

        // Over everything on the island, so its shells float past the rest.
        if let Some(slot) = ice {
            self.ice(ui, desk, slot);
        }

        // The buddy's words, in the sky over the island.
        match (&self.says, self.said_at) {
            (Some(says), Some(at)) if time - at < SPOKEN => {
                let tag = Rect::from_center_size(pos2(rect.center().x, rect.top() + 92.0), vec2(rect.width().min(320.0), 52.0));
                buddy::speech_tag(ui, tag, pos2(tag.left() + 14.0, tag.bottom()), says, None, false);
            }
            _ => self.says = None,
        }

        if build {
            self.build(desk, friends, time);
        }
    }

    /// The block of ice, which is what is tapped (or Space). It cracks as the
    /// flurry fills, bursts when it starts and freezes whole again; the buddy
    /// stands beside it.
    fn ice(&mut self, ui: &mut egui::Ui, desk: &mut Desk, rect: Rect) {
        let dressed = desk.dressed();
        let stage = dressed.stage as u32;
        let time = ui.input(|i| i.time);
        let save = desk.igloo.get().clone();
        let power = rules::tap_power(&save, stage);
        let block = ui.interact(rect.shrink(rect.width() * 0.05), ui.scope_id().with("ice"), Sense::click());
        block.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Cut a brick"));
        let block = block.on_hover_cursor(CursorIcon::PointingHand);
        // Space is for the ice wherever the focus is on the page.
        let space = ui.input_mut(|i| {
            let pressed = i.focused && i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Space, pressed: true, repeat: false, .. }));
            i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
            pressed
        });
        if block.clicked() || space {
            let started = *self.started.get_or_insert_with(Instant::now);
            self.pass();
            if self.flurry.tap(started.elapsed().as_millis() as u64, rules::flurry_ms(&save.bricks)) {
                let was = desk.igloo.get().today.brick_first;
                desk.igloo.update(|s| rules::tap(s, stage));
                (self.taps, self.last_tap) = (self.taps.saturating_add(1), time);
                self.chips.push((time, self.taps));
                if self.taps.is_multiple_of(STREAK) || (!was && self.taps == 1) {
                    self.say(BrickNews::Streak, desk, time);
                }
            }
        }
        let on = self.flurry.on();
        if on && !self.was_on {
            self.burst = time;
        }
        self.was_on = on;
        self.chips.retain(|(at, _)| time - at < CHIP);

        let moves = desk.moves;
        let painter = ui.painter().clone();
        let wide = rect.width();
        let glow = if on { kit::pal::amber() } else { kit::accent() };
        for (grow, strength) in [(0.62, 0.05), (0.54, 0.07), (0.47, 0.09)] {
            painter.circle_filled(rect.center(), wide * grow, glow.gamma_multiply(if on { strength * 2.4 } else { strength }));
        }
        // It gives under the finger and springs back.
        let since = time - self.last_tap;
        let push = if moves && self.taps > 0 && since < PUSH { (since / PUSH * std::f64::consts::PI).sin() as f32 } else { 0.0 };
        let side = if self.taps.is_multiple_of(2) { 1.0 } else { -1.0 };
        let size = vec2(rect.width() * (1.0 + 0.04 * push), rect.height() * (1.0 - 0.07 * push));
        let drawn = Rect::from_min_size(pos2(rect.center().x - size.x / 2.0 + side * wide * 0.015 * push, rect.bottom() - size.y), size);
        let cracks = if on { 0 } else { (self.flurry.meter * 3 / rules::FLURRY_TAPS).min(2) };
        let lift = if block.hovered() && moves { wide * 0.012 } else { 0.0 };
        let drawn = drawn.translate(vec2(0.0, -lift));
        sticker::paint(&painter, drawn, [Sticker::IceBlock0, Sticker::IceBlock1, Sticker::IceBlock2][cracks as usize]);
        inside(&painter, drawn, cracks, if moves { time } else { 0.0 });
        if moves && kit::smooth::watched(ui.ctx()) {
            kit::smooth::next(ui.ctx());
        }

        // The buddy beside it, hopping as it cuts.
        let mut pose = Pose::default();
        let tall = rect.height() * 0.4 * (0.55 + 0.45 * dressed.relative_size().min(1.0));
        let mut foot = pos2(rect.left() + wide * 0.02, rect.bottom() - 2.0);
        if moves && self.taps > 0 && since < HOP {
            let up = (since / HOP * std::f64::consts::PI).sin() as f32;
            foot.y -= tall * 0.12 * up;
            pose.scale = vec2(1.0 - 0.06 * up, 1.0 + 0.08 * up);
        }
        let aura = buddy::alive(ui, &dressed, moves);
        art::paint_stage(&painter, &dressed, buddy::standing(&dressed, foot, tall), tall / dressed.relative_size(), pose, aura);

        // What each tap gave, floating off the top: a shell and the number.
        let font = egui::FontId::monospace((wide * 0.17).clamp(20.0, 40.0));
        for &(at, n) in &self.chips {
            let k = ((time - at) / CHIP) as f32;
            let across = ((n * 37) % 70) as f32 / 100.0 - 0.35;
            let rise = if moves { rect.height() * 0.3 * k } else { 0.0 };
            let at = pos2(rect.center().x + across * wide, rect.top() + rect.height() * 0.1 - rise);
            // Whole for most of the way, then gone.
            let shown = ((1.0 - k) * 3.0).min(1.0);
            let words = format!("+{}", fits(power));
            let outline = kit::look().ground.gamma_multiply(shown);
            for off in [vec2(-2.0, 0.0), vec2(2.0, 0.0), vec2(0.0, -2.0), vec2(0.0, 2.0)] {
                painter.text(at + off, Align2::LEFT_CENTER, &words, font.clone(), outline);
            }
            let said = painter.text(at, Align2::LEFT_CENTER, &words, font.clone(), kit::pal::amber().gamma_multiply(shown));
            let shell = Rect::from_center_size(pos2(at.x - font.size * 0.65, said.center().y), Vec2::splat(font.size * 1.1));
            sticker::paint_in(&painter, shell, Sticker::Shell, kit::sprite::Pose { alpha: shown, ..Default::default() });
        }
        // Little blocks flying out as it bursts.
        let since_burst = time - self.burst;
        if moves && self.burst > 0.0 && since_burst < BURST {
            let k = (since_burst / BURST) as f32;
            for i in 0..12 {
                let turn = i as f32 / 12.0 * std::f32::consts::TAU + 0.3;
                let far = wide * (0.35 + 0.55 * k) * if i % 2 == 0 { 1.0 } else { 0.78 };
                let at = rect.center() + vec2(turn.cos() * far, turn.sin() * far + wide * 0.5 * k * k);
                let size = wide * 0.26 * (1.0 - k);
                sticker::paint(&painter, Rect::from_center_size(at, vec2(size, size * island::ICE_TALL)), Sticker::IceBlock0);
            }
        }
        if moves && (!self.chips.is_empty() || push > 0.0 || since < HOP || (self.burst > 0.0 && since_burst < BURST)) {
            ui.ctx().request_repaint();
        }
    }

    /// What Hunter is doing: sitting, or the slow blink after a click.
    fn hunter_clip(&self, ui: &egui::Ui, moving: bool) -> (&'static str, f64) {
        const BLINK: f64 = 2.5;
        match self.nodded.map(|at| at.elapsed().as_secs_f64()).filter(|t| *t < BLINK) {
            Some(t) if moving => ("blink", t),
            _ => ("sit", if moving { ui.input(|i| i.time) } else { 0.0 }),
        }
    }

    fn nod(&mut self, ui: &egui::Ui) {
        self.nodded = Some(Instant::now());
        ui.ctx().request_repaint();
    }

    /// Hunter, the foreman: sits on the half-built wall and watches the work.
    /// He says nothing; a click gets the slow blink.
    fn foreman(&mut self, ui: &mut egui::Ui, foot: Pos2, moves: bool, k: f32) {
        let (wall, scale) = (30.0 * k, 2.6 * k);
        brick_art::paint_half_wall(ui.painter(), foot, wall);
        let moving = moves && kit::smooth::watched(ui.ctx());
        let (clip, t) = self.hunter_clip(ui, moving);
        let seat = foot - vec2(0.0, brick_art::wall_seat(wall));
        igloo_art::paint_foreman(ui.painter(), clip, t, moving, seat, scale);
        if moving {
            kit::smooth::next(ui.ctx());
        }
        let hit = Rect::from_min_max(seat - vec2(10.0, 22.0) * scale, foot + vec2(10.0 * scale, 0.0));
        let response = ui.interact(hit, ui.scope_id().with("foreman"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Hunter"));
        if response.on_hover_text("Hunter, the foreman").clicked() {
            self.nod(ui);
        }
    }

    fn build(&mut self, desk: &mut Desk, friends: &[Friend], time: f64) {
        if desk.igloo.update(|s| rules::build(s, friends)).is_some() {
            self.say(BrickNews::Built, desk, time);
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
                    "Every landmark but the guest igloos, to build again".to_owned(),
                ];
                let stays = [
                    "The guest igloos".to_owned(),
                    format!("NEW: {stars} frost stars, +{}% for good. Building the landmarks again adds to it", stars * rules::STAR_PERCENT),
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
            ui.label(RichText::new("No rush: you can do this whenever you like.").font(text(13.0)).color(kit::pal::muted()));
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
                self.tab = Tab::Crew;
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
                label(painter, pos2(rect.center().x, rect.top() + 158.0), &friends, kit::pal::mint(), rect.width() - 12.0, 1.0);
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

/// An outline round what the player was shown to.
fn light(ui: &egui::Ui, rect: Rect, scroll: bool) {
    kit::paint::neon_rect(ui.painter(), rect, 1.0, kit::pal::mint(), 0.8);
    if scroll {
        ui.scroll_to_rect(rect, None);
    }
}

/// The lantern path's colour this Winter.
fn lamp(night: u32) -> Color32 {
    [kit::pal::amber(), kit::pal::mint(), kit::pal::violet(), kit::pal::coral_glow()][(night.max(1) as usize - 1) % 4]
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
fn label(painter: &Painter, at: Pos2, words: &str, color: Color32, width: f32, k: f32) {
    let size = (10.0 * k).clamp(10.0, 18.0);
    let mut words = words.to_uppercase();
    loop {
        let galley = painter.layout_job(kit::spaced_job(&words, mono(size), color, 0.06));
        if galley.size().x <= width || words.chars().count() <= 2 {
            painter.galley(at - galley.size() / 2.0, galley, color);
            return;
        }
        words = words.trim_end_matches('…').to_owned();
        words.pop();
        words.push('…');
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
            if has("full") {
                b.night = 3;
                b.built = Landmark::ALL.into_iter().filter(|l| *l != Landmark::Guests).collect();
                (b.paid, b.guests_paid) = (b.built.clone(), 10);
                let names = ["Sam", "Alex", "Jo", "Kim", "Waffle", "Christopher", "Max", "Riley", "Noor", "Bo"];
                b.guests = names.iter().enumerate().map(|(i, name)| Guest { key: guests.get(i).map_or_else(|| (*name).to_owned(), |g| g.0.into()), name: (*name).into() }).collect();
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

    /// Space taps the ice, wherever the focus is.
    #[test]
    fn space_taps_the_ice() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut settings = super::super::tests::settings();
        let mut notes = Notifications::default();
        let mut igloo = Igloo::open(None, "test");
        let mut page = Bricks::default();
        page.preview(&["bricks"], &mut igloo, 12);
        let space = |pressed| egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
        let before = igloo.get().shells;
        // Both layouts: the ice on the island, and over the lists in one column.
        for (n, size) in [vec2(1920.0, 1080.0), vec2(700.0, 600.0)].into_iter().enumerate() {
            for events in [vec![], vec![space(true)], vec![space(false)]] {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), focused: true, events, ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
                    page.show(ui, &mut desk, &[]);
                });
                out.textures_delta.clear();
            }
            assert_eq!(page.taps, n as u32 + 1, "{size:?}");
        }
        assert!(igloo.get().shells > before);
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
            page.poll(&mut igloo, &[], false, true, &mut notes);
            assert_eq!(page.card.is_some(), words == ["bricks-away"]);
            for showing in [page.showing, Showing::Melting(0.0), Showing::Memory] {
                page.showing = showing;
                for (size, tab) in [(vec2(700.0, 600.0), Tab::Build), (vec2(960.0, 660.0), Tab::Walrus), (vec2(1280.0, 800.0), Tab::Tools), (vec2(3440.0, 1440.0), Tab::Crew)] {
                    page.tab = tab;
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

    /// The page at many window sizes, in points (a Windows scale of 125% or
    /// 150% is a smaller size in points): nothing reaches past the sides, and
    /// no words lie over other words.
    #[test]
    fn the_page_fits_every_window() {
        let mut settings = super::super::tests::settings();
        let mut notes = Notifications::default();
        // A young village, a book of the Walrus's pages with big numbers, and
        // every landmark's and friend's place taken.
        // A narrow window shows one list at a time: the full village goes
        // through all four, the others show the crew.
        let tabs: &[Tab] = &[Tab::Crew, Tab::Build, Tab::Walrus, Tab::Tools];
        for (words, tabs) in [(vec!["bricks"], &tabs[..1]), (vec!["ledger"], &tabs[..1]), (vec!["bricks", "full"], tabs)] {
            let mut igloo = Igloo::open(None, "test");
            let mut page = Bricks::default();
            page.preview(&words, &mut igloo, 12);
            page.showing = Showing::Village;
            page.poll(&mut igloo, &[], false, true, &mut notes);
            for &tab in tabs {
                page.tab = tab;
                crate::shell::sizes::fits("Brick by Brick", |ui| {
                    let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
                    page.show(ui, &mut desk, &[]);
                });
            }
        }
    }
}
