//! Igloo 21's hands of the day: the same ten hands for every friend, with play
//! chips. The site deals (`services::hands`); this shows what it sends: before
//! a run (`intro`), a hand on solo's table (`table`), the board once the
//! player's own run is finished (`board`, `details`), and Home's line (`home`).

use std::time::Duration;

mod board;
mod details;
mod home;
mod intro;
mod pieces;
mod table;
mod words;

pub(in crate::shell) use home::Line;
use table::Bet;

use banada_core::{
    account::Me,
    blackjack::{self as rules, Round, Table},
    hands::{Answer, Play, BET_STEP, HANDS, MAX_BET, MIN_BET},
};

use super::{
    cards::{
        self,
        solo::{
            fly,
            show::{self, Show, Stage as At, Step},
            words::{move_words, result_of},
        },
        Money, REST, SPLIT_STANDS, STANDS,
    },
    tabletop::{self, Stage, Type},
    *,
};
use crate::{
    games::{economy, stats},
    services::hands::{Hands, Problem},
};

/// How often the site is asked while the finished board is open.
const AGAIN: Duration = Duration::from_secs(60);
pub(super) const CHIPS: [u32; 3] = [10, 50, 100];
pub struct Daily {
    hands: Hands,
    /// Whose run this is (`Me::key`).
    who: String,
    /// The site was asked since the mode was opened.
    opened: bool,
    /// The day (this PC's) Home last looked, or the page asked.
    looked: String,
    /// The table (`table`).
    felt: table::Felt,
    /// At the table, not on the page before it or the board.
    playing: bool,
    /// The last hand "Next hand" was pressed for.
    moved: u32,
    bet: Bet,
    /// The chip of the rack that is picked, and whether it is picked up (lit).
    chip: usize,
    up: bool,
    /// The hand picked on the board, from 0.
    picked: usize,
    yesterday: bool,
}

impl Default for Daily {
    fn default() -> Self {
        Daily { hands: Hands::default(), who: String::new(), opened: false, looked: String::new(), felt: Default::default(), playing: false, moved: 0, bet: Bet::default(), chip: 1, up: false, picked: 0, yesterday: false }
    }
}

/// Why the site's table can't be heard, in words.
fn words_of(problem: Problem) -> &'static str {
    match problem {
        Problem::SignedOut => "Sign in with Discord to play the hands of the day. You can do that in Settings.",
        Problem::NotLetIn => "You're signed in, but not let in yet. This opens once you are.",
        Problem::NoCard => "Friends can't see your buddy, so there is no board to join. Turn \"Who uses Banada\" back on in Settings.",
        Problem::SiteOff => "The server is off right now. Your hands are kept there, so try again later.",
        Problem::TooOld => "The server needs an update before this works.",
        Problem::TooMany => "Too many tries just now. Give it a minute.",
        Problem::Trouble => "Something went wrong at the server.",
    }
}

fn repaint(ctx: &egui::Context) -> impl Fn() + Send + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}

impl Daily {
    /// The page or the mode was left: ask again next time.
    pub fn left(&mut self) {
        (self.opened, self.playing, self.yesterday, self.felt) = (false, false, false, Default::default());
    }

    /// The hand on the table. None once "Next hand" cleared it.
    fn round(&self) -> Option<&Round> {
        let answer = self.hands.answer()?;
        answer.round.as_ref().filter(|r| !(r.over() && self.moved == answer.hand))
    }

    /// Every frame of Igloo 21: take the site's answer, lay its cards, and pay
    /// the shells for a finished run.
    pub fn poll(&mut self, ui: &egui::Ui, desk: &mut Desk) {
        if let Some(before) = self.hands.poll() {
            self.heard(before);
        }
        if let Some(answer) = self.hands.answer().filter(|a| stats::daily_due(desk.igloo.get(), a)) {
            desk.igloo.update(|i| stats::daily(i, answer));
        }
        // Nothing is paid before the cards lie there.
        if self.hands.answer().is_some_and(|a| self.felt.busy(a)) {
            return;
        }
        if let Some(day) = self.hands.answer().filter(|a| a.reward).map(|a| a.day) {
            desk.igloo.update(|i| economy::hands(i, day));
            // The site is told once it is on disk: a save that failed doesn't
            // count, or the site would close a day this PC forgot.
            if desk.igloo.kept() {
                self.hands.got(day, repaint(ui.ctx()));
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(20));
            }
        }
    }

    /// A new answer: a new day starts over, a new hand is laid step by step.
    fn heard(&mut self, before: Option<Answer>) {
        let (Some(before), Some(now)) = (before, self.hands.answer()) else { return };
        if before.day != now.day {
            (self.felt, self.moved, self.picked, self.playing, self.yesterday) = (Default::default(), 0, 0, false, false);
        } else if now.hand > before.hand && self.opened {
            self.felt.dealt(now.hand);
        }
    }

    /// At the table, not on the page before it or the board.
    pub fn at_table(&self) -> bool {
        // The last hand stays on the table until "See the board".
        self.hands.answer().is_some_and(|a| {
            (self.playing || !a.finished && a.hand > 0) && !(a.finished && self.moved == a.hand)
        })
    }

    /// The page is the full table, top to bottom: there is an answer to lay on
    /// it, for this player.
    pub fn on_ice(&self, settings: &Settings) -> bool {
        self.hands.answer().is_some() && settings.account.as_ref().is_some_and(|a| a.key == self.who)
    }

    /// Somebody else's run says nothing about this one.
    fn belongs_to(&mut self, me: &str) {
        if self.who != me {
            if !self.who.is_empty() {
                *self = Daily::default();
            }
            self.who = me.to_owned();
        }
    }

    /// Draws all of `ui` but the top row: the table as a stage, or while there
    /// is nothing to lay on it a page under the row.
    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], time: f64) -> Option<Nav> {
        let stage = Stage::new(ui.ctx(), ui.max_rect());
        let under = cards::under_row(ui.max_rect(), &stage);
        let under_page = |ui: &mut egui::Ui, least: Vec2, add: &mut dyn FnMut(&mut egui::Ui, &Stage)| {
            tabletop::on_page(ui, under, least, "daily", |ui, page| add(ui, page));
        };
        let Some(me) = desk.settings.get().account.as_ref().map(|a: &Me| a.key.clone()) else {
            let mut nav = None;
            under_page(ui, tabletop::PAGE, &mut |ui, page| nav = self.trouble(ui, page, Problem::SignedOut));
            return nav;
        };
        self.belongs_to(&me);
        if !std::mem::replace(&mut self.opened, true) {
            self.looked = crate::services::local_date();
            self.hands.ask(None, repaint(ui.ctx()));
        }
        let mut nav = None;
        let Some(answer) = self.hands.answer().cloned() else {
            match self.hands.problem().filter(|_| !self.hands.busy()) {
                Some(problem) => under_page(ui, tabletop::PAGE, &mut |ui, page| nav = self.trouble(ui, page, problem)),
                None => under_page(ui, tabletop::PAGE, &mut |ui, page| {
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        tabletop::say(ui, page, "Asking the server for today's hands.", 18.0, kit::pal::text_body());
                    });
                }),
            }
            return nav;
        };
        self.playing |= !answer.finished && answer.hand > 0;
        if self.at_table() {
            self.table_page(ui, desk, &answer, time);
            return None;
        }
        // Trouble is said where Mr. Walrus speaks.
        if answer.finished || self.yesterday && !answer.yesterday.is_empty() {
            self.board(ui, desk, friends, &answer, time);
            if answer.finished {
                if self.hands.age().is_none_or(|age| age >= AGAIN) {
                    self.hands.ask(None, repaint(ui.ctx()));
                }
                ui.ctx().request_repaint_after(AGAIN);
            }
        } else {
            self.intro(ui, desk, friends, &answer, time);
        }
        None
    }

    fn trouble(&mut self, ui: &mut egui::Ui, page: &Stage, problem: Problem) -> Option<Nav> {
        let line = words_of(problem);
        let mut nav = None;
        tabletop::column(ui, page, 640.0, |ui| {
            tabletop::say(ui, page, line, 19.0, kit::pal::text());
            tabletop::say(ui, page, "Solo works as always.", 17.0, kit::pal::muted());
            tabletop::gap(ui, page, 8.0);
            if matches!(problem, Problem::SignedOut | Problem::NoCard) && tabletop::button(ui, page, "Open Settings", "", tabletop::Weight::Other, true, 200.0, false) {
                nav = Some(Nav::Go(Page::Settings));
            }
            if problem != Problem::SignedOut && tabletop::button(ui, page, "Try again", "", tabletop::Weight::Other, !self.hands.busy(), 200.0, false) {
                self.hands.ask(None, repaint(ui.ctx()));
            }
        });
        nav
    }

    fn play(&mut self, ui: &egui::Ui, play: Play) {
        self.felt.played = true;
        self.hands.ask(Some(play), repaint(ui.ctx()));
    }
}

impl Daily {
    /// UI testing and debug pictures (`Cards::show_hands`).
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn preview(&mut self, state: &str, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        use crate::services::hands::fake;
        if friends.others().is_empty() {
            friends.make_up(5);
        }
        *self = Daily::default();
        if state == "signed-out" {
            settings.update(|s| (s.account, s.sign_in_ready, s.sign_in_needed) = (None, true, false));
            return;
        }
        let own = buddy::of(settings.get()).buddy;
        settings.update(|s| {
            s.sign_in_ready = true;
            if s.account.is_none() {
                s.account = Some(Me { key: "preview".into(), name: "Sammy".into(), avatar: None, approved: true, buddy: own, pick_key: String::new(), suggested_name: String::new(), keep: None, minecraft: None });
            }
        });
        if state == "live" {
            return;
        }
        let me = settings.get().account.as_ref().map(|a| a.key.clone()).unwrap_or_default();
        let keys: Vec<String> = friends.others().iter().map(|f| f.key.clone()).collect();
        let site = if state == "picked" { "board" } else { state };
        self.hands = Hands::fake(fake::new(site, &me, &keys));
        self.picked = if state == "picked" { 6 } else { 0 };
        self.yesterday = state == "yesterday";
        self.playing = matches!(state, "playing" | "insurance" | "over" | "last");
        // Nine hands are behind them: the tenth is about to be bet.
        self.moved = if state == "last" { HANDS as u32 - 1 } else { 0 };
    }
}

#[cfg(test)]
mod tests;
