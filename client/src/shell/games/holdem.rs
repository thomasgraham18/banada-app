//! Igloo Hold'em: the page, with its two sides. Solo against buddies is in
//! `solo`; the friends' table on the site is in `friends` (the table) and
//! `lobby` (between games). Both draw a game on `table` (from a `TableView`
//! and the player's `Mine`); the lesson still uses `felt` and `controls`, and
//! `words` says what those say. While a game is on, the page is a stage
//! (`tabletop`): no scrolling and no menu.

mod controls;
mod felt;
mod friends;
mod guide;
mod lesson;
mod lines;
mod lobby;
mod solo;
mod table;
mod words;

use banada_core::holdem::{Kind, HANDS_A_LEVEL};
use crate::shell::presence::Scene;
use super::{
    rules_sheet,
    tabletop::{self as tt, Top, TopRow},
    *,
};
use crate::games::economy::holdem::solo_worth;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Solo,
    Friends,
}

#[derive(Default)]
pub struct Holdem {
    /// The side picked; until then solo, if it is open.
    side: Option<Side>,
    /// The list of hands is open: as it was left while the page is open.
    list: bool,
    solo: solo::SoloTable,
    /// A table's rules are open.
    rules: bool,
    /// The drawn table is what the page shows.
    at_table: bool,
    /// Its shells are settled on every page (`poll`).
    friends: friends::FriendsSide,
}

impl Holdem {
    /// Where the page is, for Discord.
    pub(super) fn scene(&self) -> Scene {
        if !self.friends.on_screen() {
            return Scene::Holdem;
        }
        let (friends, taken) = self.friends.company();
        Scene::HoldemFriends { friends, taken, seats: banada_core::holdem::SEATS }
    }

    pub fn left(&mut self) {
        (self.list, self.rules, self.at_table) = (false, false, false);
        self.solo = Default::default();
        // A game that is over gives way to the choice of the next.
        self.solo.choose_again();
        self.friends.left();
    }

    /// The window went to the tray: the seat at the friends' table plays itself.
    pub fn hidden(&mut self) {
        self.friends.left();
    }

    /// The friends' table is on screen.
    pub fn at_friends_table(&self) -> bool {
        self.friends.on_screen()
    }

    /// Every frame, on any page and in the tray. True: someone sits at the
    /// table whom `friends` doesn't have yet.
    pub fn poll(&mut self, ctx: &egui::Context, friends: &[Friend], igloo: &mut Igloo, notes: &mut Notifications) -> bool {
        self.friends.poll(ctx, igloo, notes);
        self.friends.stranger(friends)
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<Nav> {
        let opened = Opened::of(&desk.settings.get().buddy);
        // Until signing in is set up, only solo shows (once it is open).
        let offered = crate::shell::sign_in::offered(desk.settings.get()) || !opened.solo_holdem();
        let side = self.side.filter(|_| offered).unwrap_or(if opened.solo_holdem() { Side::Solo } else { Side::Friends });
        // The table moves on only while it is on screen.
        let time = ui.input(|i| i.time);
        if side == Side::Solo && opened.solo_holdem() {
            self.solo.advance(ui.ctx(), desk, friends);
        }
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            let page = ui.max_rect();
            let stage = tt::Stage::new(ui.ctx(), page);
            let open = side == Side::Solo && opened.solo_holdem();
            let learning = open && solo::SoloTable::learning(desk);
            let at_table = open && solo::SoloTable::at_table(desk);
            let among = side == Side::Friends && self.friends.has_game();
            self.at_table = at_table || among;
            if self.at_table {
                if self.rules && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                    self.rules = false;
                }
                // The table first, the top row over it.
                let mut whole = ui.new_child(egui::UiBuilder::new().id_salt("poker").max_rect(page));
                let go = if among {
                    self.friends.show(&mut whole, desk, friends, self.rules, time)
                } else {
                    self.solo.page(&mut whole, desk, friends, self.rules, time);
                    None
                };
                nav = self.top(ui, &stage, desk, side, offered, &opened).or(go);
                let rules = if among { friends_rules(self.friends.kind()) } else { solo_rules(desk.igloo.get()) };
                if self.rules && rules_sheet::show(ui, page, "Igloo Hold\u{2019}em", &rules, desk.settings.get(), &mut self.rules) {
                    nav = Some(Nav::Go(Page::Fair));
                }
                return;
            }
            nav = self.top(ui, &stage, desk, side, offered, &opened);
            match side {
                Side::Friends => {
                    if let Some(go) = self.friends.show(ui, desk, friends, false, time) {
                        nav = Some(go);
                    }
                }
                Side::Solo if !opened.solo_holdem() => below(ui, &stage, |ui, page| locked(ui, page, &desk.name())),
                Side::Solo => {
                    debug_assert!(learning);
                    self.solo.lesson(ui, desk, time);
                }
            }
        });
        nav
    }

    /// A game is on the drawn table, solo or among friends.
    pub fn at_poker_table(&self) -> bool {
        self.at_table
    }

    /// The top row. A table has Igloo 21's, over its own room.
    fn top(&mut self, ui: &mut egui::Ui, stage: &tt::Stage, desk: &mut Desk, side: Side, offered: bool, opened: &Opened) -> Option<Nav> {
        let open = side == Side::Solo && opened.solo_holdem();
        let learning = open && solo::SoloTable::learning(desk);
        let among = side == Side::Friends && self.friends.has_game();
        let at_table = open && !learning || among;
        let playing = if among { self.friends.playing_here() } else { at_table && self.solo.playing(desk) };
        // What the purse has to do with this table.
        let note = match side {
            Side::Solo if playing => Some("not used here, this table has its own chips".to_owned()),
            Side::Solo => None,
            Side::Friends => self.friends.purse_note(desk.igloo.get(), stage.small),
        };
        let note = note.as_deref().map(|n| if n.starts_with(super::purse::UNUSED) { super::purse::UNUSED } else { n });
        let shown = if at_table && !among { self.solo.purse(desk.igloo.get()) } else { desk.igloo.get().clone() };
        let sound = at_table && crate::services::place_sounds::has_room();
        // A narrow window has no room for the switch beside a game's own keys;
        // "Leave game" is the way out of one.
        let tight = playing && ui.max_rect().width() < 800.0;
        let row = TopRow {
            title: "Igloo Hold'em",
            modes: if offered && !tight { &[("Solo", "Solo"), ("Friends' table", "Friends")] } else { &[] },
            chosen: usize::from(side == Side::Friends),
            right: if at_table { Some("Rules") } else if learning { Some("Skip") } else { None },
            also: sound.then(|| if desk.settings.get().skip_room_sound { "Room sound off" } else { "Room sound on" }),
            extra: (playing && (among || !self.solo.leaving())).then_some("Leave game"),
            save: &shown,
            note: note.map(|n| (n, kit::pal::muted())),
            book: None,
        };
        let pressed = if at_table { tt::top_row_bare(ui, stage, &row, desk.moves) } else { tt::top_row(ui, stage, &row, desk.moves) };
        match pressed {
            Some(Top::AllGames) => return Some(Nav::Go(Page::GameNight)),
            Some(Top::Mode(picked)) => {
                (self.side, self.rules) = (Some([Side::Solo, Side::Friends][picked]), false);
                if picked == 0 {
                    self.friends.left();
                } else {
                    self.solo.choose_again();
                }
                ui.ctx().request_repaint();
            }
            Some(Top::Right) if learning => solo::SoloTable::learned(ui, desk),
            Some(Top::Right) => {
                self.rules = !self.rules;
                ui.ctx().request_repaint();
            }
            Some(Top::Also) => {
                desk.settings.update(|s| s.skip_room_sound = !s.skip_room_sound);
                ui.ctx().request_repaint();
            }
            Some(Top::Extra) => {
                if among {
                    self.friends.ask_to_leave();
                } else {
                    self.solo.ask_to_leave();
                }
                ui.ctx().request_repaint();
            }
            Some(Top::Book) | None => {}
        }
        None
    }

    /// Debug builds and UI testing: a solo state (`new`, `turn`, `showdown`,
    /// `won`, `lost`, `locked`, `lesson` or `lesson1` to `lesson5`).
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn preview(&mut self, state: &str, igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.side = Some(Side::Solo);
        self.solo = Default::default();
        if let Some(step) = state.strip_prefix("lesson") {
            self.solo.lesson_at(step.parse::<usize>().unwrap_or(1).saturating_sub(1));
        }
        solo::set_up(state, igloo, settings, friends);
    }

    /// Debug builds and UI testing: the friends' table in one of the fake
    /// site's states (`services::holdem::fake`), or `live`.
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn preview_friends(&mut self, state: &str, igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.side = Some(Side::Friends);
        self.friends = Default::default();
        self.friends.preview(state, igloo, settings, friends);
    }
}

/// The rules of both tables.
fn rules_with(turn: Option<&str>, prizes: String) -> Vec<(String, String)> {
    let mut all = vec![
        ("The idea", "Best five cards out of seven: your two and the five shared ones. Or be the last one still in.".to_owned()),
        ("A hand", "You bet when your cards arrive, then after three, four and five shared cards.".to_owned()),
        ("Your bet", "Drop chips in your ring to size a raise. Nothing is bet until you press Raise. Right-click takes a chip back.".to_owned()),
    ];
    all.extend(turn.map(|t| ("Your turn", t.to_owned())));
    all.extend([
        ("Blinds", format!("The two after the dealer button put chips in first. They rise every {HANDS_A_LEVEL} hands.")),
        ("The game", table::says::start()),
        ("Prizes", prizes),
    ]);
    all.into_iter().map(|(name, what)| (name.to_owned(), what)).collect()
}

/// What the Rules say at the friends' table.
fn friends_rules(kind: Kind) -> Vec<(String, String)> {
    let prizes = match kind {
        Kind::Chips => "A chips game is free, and Mr. Walrus pays the places.".to_owned(),
        Kind::Shells(_) => "A shell game: everyone bets the same. With four or more, first gets 65% of the pot and second 35%; with fewer, the winner takes all.".to_owned(),
    };
    rules_with(Some("You have 20 seconds. After that you check, or fold."), prizes)
}

/// What the Rules say at solo's table.
fn solo_rules(save: &IglooSave) -> Vec<(String, String)> {
    let prize = if save.today.poker_solo {
        "Just for fun today: today\u{2019}s prize has been played for.".to_owned()
    } else {
        let [first, second] = [1, 2].map(|place| solo_worth(save, place).words());
        format!("{first} shells for 1st, {second} for 2nd, in today\u{2019}s first game.")
    };
    rules_with(None, prize)
}

/// The states `do poker` knows.
#[cfg(feature = "ui-testing")]
pub const STATES: [&str; 10] = ["new", "turn", "showdown", "won", "lost", "locked", "lesson", "folded", "allin", "rich"];

/// The page under the top row, where no table is being played on: it grows
/// with the window, and scrolls.
fn below<R>(ui: &mut egui::Ui, stage: &tt::Stage, add: impl FnOnce(&mut egui::Ui, &tt::Stage) -> R) -> R {
    let all = ui.max_rect();
    let top = stage.raised(all.top()).at(0.0, stage.pick(130.0, 56.0)).y.max(all.top());
    let rect = Rect::from_min_max(pos2(all.left(), top), all.max);
    tt::on_page(ui, rect, vec2(760.0, 660.0), "holdem-below", add)
}

/// Solo, before the day it opens.
fn locked(ui: &mut egui::Ui, page: &tt::Stage, buddy: &str) {
    notice(ui, page, "In a few days", &format!("{buddy} is still learning the rules. Solo opens in a few days."));
}

fn notice(ui: &mut egui::Ui, page: &tt::Stage, label: &str, words: &str) {
    tt::column(ui, page, 640.0, |ui| {
        tt::heading(ui, page, label, kit::accent());
        tt::gap(ui, page, 8.0);
        tt::say(ui, page, words, 20.0, kit::pal::text());
    });
}

#[cfg(test)]
mod tests;
