//! Brick by Brick: the cube of ice that is tapped, the crew, the village, Mr.
//! Walrus's book and the Thaw, all in one window. The rules are in
//! `crate::games::bricks`; here is what is on screen, what a press does and
//! the crew's clock while Banada is open.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use banada_core::{buddy::Friend, shells::Shells};
use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Painter, Rect, Stroke};

use super::*;

mod act;
mod art;
mod cards;
mod crew;
mod deals;
mod head;
mod ice;
mod layout;
mod moments;
mod parts;
#[cfg(debug_assertions)]
mod preview;
mod records;
mod spring;
mod stage;
#[cfg(test)]
mod tests;
mod tips;
mod village;
mod walrus;
mod words;

use deals::{Buy, Many, View};
use layout::Layout;
use moments::Moment;

use crate::{
    games::bricks::{self as rules, Away, Crew, Flurry, Gain},
    services::{
        voices,
    },
    shell::buddy::talk::Dice,
};

/// The crew's clock ticks this often where the purse shows, and elsewhere.
const TICK: Duration = Duration::from_secs(1);
const IDLE_TICK: Duration = Duration::from_secs(10);
/// Longer than this between two ticks and it was away (the PC slept).
const SLEPT: Duration = Duration::from_secs(5 * 60);
/// Taps between two remarks about a long run of them.
const STREAK: u32 = 60;
/// A shorter time away isn't worth a line on Home, in seconds.
const HOME_HAUL: u64 = 10 * 60;

/// What the player is being asked or shown, over the village.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Showing {
    #[default]
    Village,
    Confirm,
    /// Since when (egui's clock; `None` until the first frame), and how many
    /// drips have fallen.
    Spring { since: Option<f64>, drips: u32 },
    Memory,
    Records,
}

/// Crew or Village, where they share a place.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Tab {
    #[default]
    Crew,
    Village,
}

/// Something pressed on the page.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Press {
    Buy(Buy),
    Many(Many),
    Tab(Tab),
    Records,
    /// The igloo's fire and wind, on or off.
    RoomSound,
    Leave,
}

/// What the "While you were away" card says.
struct Card {
    away: Away,
    sardine: bool,
    /// Mr. Walrus's head start, not a haul.
    start: bool,
}

/// A buddy's words over its head.
struct Says {
    who: String,
    words: String,
    until: f64,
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
    says: Option<Says>,
    dice: Dice,
    ice: ice::Ice,
    moments: moments::Moments,
    book: walrus::Book,
    /// Which of Mr. Walrus's closing words is showing.
    page_of_book: usize,
    /// The number that has had its fanfare.
    fussed: u32,
    /// The bricks that lie on the ice from the start are there.
    seeded: bool,
    /// When the crew slides in its next brick, and how many times it has.
    next_brick: f64,
    delivered: usize,
    /// As the last frame had them, to see them change.
    paid: Option<bool>,
    rate: Option<Shells>,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Bricks {
    /// The player went elsewhere: what was half-way is dropped.
    pub fn left(&mut self) {
        self.showing = Showing::Village;
        (self.taps, self.says, self.paid, self.rate) = (0, None, None, None);
        self.moments.clear();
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
    pub fn haul(&self, save: &IglooSave) -> Option<rules::Haul> {
        self.card.as_ref().filter(|c| !c.start && c.away.seconds >= HOME_HAUL).map(|c| rules::haul_of(&save.bricks, c.away.gain))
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

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<Nav> {
        voices::hunter_watching(ui.input(|i| i.time));
        self.pass();
        let due = rules::head_start_due(&desk.igloo.get().bricks);
        if let Some(shells) = due.then(|| desk.igloo.update(|s| rules::head_start(s, now_secs()))).flatten() {
            let away = Away { seconds: 0, gain: Gain { made: shells, bonus: Shells::ZERO } };
            self.card = Some(Card { away, sardine: false, start: true });
        }
        ui.ctx().request_repaint_after(if self.flurry.meter > 0 { Duration::from_millis(200) } else { TICK });
        let mut nav = None;
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| nav = self.page(ui, desk, friends));
        nav
    }

    fn view<'a>(&self, desk: &Desk, friends: &'a [Friend], time: f64) -> View<'a> {
        let save = desk.igloo.get().clone();
        let visitors = rules::visitors(&save, friends).len();
        let stage = desk.dressed().stage as u32;
        View { save, friends, visitors, flurry: self.flurry.on(), many: self.many, stage, moves: desk.moves, time }
    }

    fn page(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<Nav> {
        let page = ui.max_rect();
        let lay = Layout::of(page);
        let time = ui.input(|i| i.time);
        self.moments.tick(time, desk.moves);
        let over = self.over(desk);
        let spring = match self.showing {
            Showing::Spring { since, .. } => Some(since.map_or(0.0, |s| time - s)),
            _ => None,
        };
        if spring.is_none() {
            let view = self.view(desk, friends, time);
            self.keys(ui, desk, &lay, &view, over.is_some());
        }

        let view = self.view(desk, friends, time);
        for did in self.ice_show(ui, desk, &lay, &view) {
            self.did(did, desk, friends, &view, time);
        }
        // Spring takes the page away and leaves the village.
        if let Some(passed) = spring {
            ui.set_opacity(if view.moves { (1.0 - passed / 0.6).max(0.0) as f32 } else { 0.0 });
        }
        let mut presses = Vec::new();
        head::show(ui, &lay, &view, super::tabletop::room_sound(desk.settings), &mut presses);
        self.income(ui, &lay, &view);
        village::tabs(ui, &lay, self.tab, view.lit().is_some(), &mut presses);
        if lay.both() || self.tab == Tab::Crew {
            crew::show(ui, &lay, &view, &self.moments, &mut presses);
        }
        let mut daily = None;
        if lay.both() || self.tab == Tab::Village {
            daily = Some(village::show(ui, &lay, &view, &self.moments, &mut self.book, &mut presses));
        }
        ui.set_opacity(1.0);
        self.happenings(&lay, daily, &view);
        self.bubble(ui, &lay, time);
        self.moments.paint(ui);
        self.spring(ui, &lay, page, time, view.moves);

        let mut nav = None;
        for press in presses {
            match press {
                Press::Buy(buy) => self.buy(buy, desk, &lay, &view, time),
                Press::Many(many) => self.many = many,
                Press::Tab(tab) => self.tab = tab,
                Press::RoomSound => super::tabletop::turn_room_sound(desk.settings),
                Press::Records => self.showing = Showing::Records,
                Press::Leave => nav = Some(Nav::Go(Page::GameNight)),
            }
        }
        match self.over(desk) {
            Some(card) => self.card_show(ui.ctx(), desk, friends, card, lay.fit.k),
            None if spring.is_none() => self.ice_tips(ui, &view),
            None => {}
        }
        nav
    }

    /// What happens by itself: the crew slides bricks in, Mr. Walrus nods, the
    /// day's bonus is paid and the income goes up.
    fn happenings(&mut self, lay: &Layout, daily: Option<Rect>, view: &View) {
        let save = &view.save;
        let own: Vec<Crew> = Crew::ALL.into_iter().filter(|c| save.bricks.count(*c) > 0).collect();
        if !std::mem::replace(&mut self.seeded, true) && !own.is_empty() {
            self.ice.deliver(None, 9);
        }
        if view.time >= self.next_brick {
            if self.next_brick > 0.0 && !own.is_empty() && view.moves {
                self.delivered = self.delivered.wrapping_add(1);
                self.ice.deliver(Some(crew::color(own[self.delivered % own.len()])), 1);
                if self.delivered.is_multiple_of(3) {
                    self.book.play("nod", view.time);
                }
            }
            self.next_brick = view.time + 7.0 + (self.delivered * 37 % 60) as f64 / 10.0;
        }
        let paid = save.today.brick_order;
        if self.paid.replace(paid) == Some(false) && paid {
            let bonus = economy::worth(save, economy::BRICKS_ORDER_MINUTES, economy::BRICKS_ORDER);
            let at = daily.unwrap_or_else(|| lay.points(lay.stage)).center();
            self.moments.float(at, format!("+{}", bonus.short()), kit::pal::amber(), lay.fit.size(30.0));
            self.book.play("nod", view.time);
        }
        let rate = rules::rate(save, view.visitors, false);
        if self.rate.replace(rate).is_some_and(|before| rate > before) {
            self.moments.start(Moment::Rate);
        }
    }
}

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
