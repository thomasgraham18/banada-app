//! Igloo Hold'em: the page, with its two sides. Solo against buddies is in
//! `solo`; the friends' table on the site is in `friends` (the table) and
//! `lobby` (between games). Both draw a game on `table` (from a `TableView`
//! and the player's `Mine`), and so does the first-time `lesson`. While a game is on, the page is a stage
//! (`tabletop`): no scrolling and no menu.

mod friends;
mod lesson;
pub(super) mod lines;
mod lobby;
mod solo;
mod table;
mod words;

use banada_core::holdem::{Kind, HANDS_A_LEVEL};
use super::full_table::places::Places;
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
    /// The side picked; until then solo.
    side: Option<Side>,
    /// The list of hands is open: as it was left while the page is open.
    list: bool,
    solo: solo::SoloTable,
    /// A table's rules are open.
    rules: bool,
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
        (self.list, self.rules) = (false, false);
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

    /// A hand alone against the buddies is between its deal and its end.
    pub fn mid_hand(&self, save: &crate::games::save::IglooSave) -> bool {
        self.solo.mid_hand(save)
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<Nav> {
        // Until signing in is set up, only solo shows.
        let offered = crate::shell::sign_in::offered(desk.settings.get());
        let side = self.side.filter(|_| offered).unwrap_or(Side::Solo);
        // The table moves on only while it is on screen.
        let time = ui.input(|i| i.time);
        if side == Side::Solo {
            self.solo.advance(ui.ctx(), desk, friends);
        }
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            let page = ui.max_rect();
            let stage = tt::Stage::new(ui.ctx(), page);
            let open = side == Side::Solo;
            let learning = open && solo::SoloTable::learning(desk);
            let among = side == Side::Friends;
            if self.rules && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.rules = false;
            }
            // The table first, the top row over it.
            let mut whole = ui.new_child(egui::UiBuilder::new().id_salt("poker").max_rect(page));
            let go = match () {
                _ if among => self.friends.show(&mut whole, desk, friends, self.rules, time),
                _ if learning => {
                    self.solo.lesson(&mut whole, desk, time);
                    None
                }
                _ => {
                    self.solo.page(&mut whole, desk, friends, self.rules, time);
                    None
                }
            };
            nav = self.top(ui, &stage, desk, side, offered).or(go);
            let rules = if among { friends_rules(self.friends.kind()) } else { solo_rules(desk.igloo.get()) };
            if self.rules && rules_sheet::show(ui, page, "Igloo Hold\u{2019}em", &rules, desk.settings.get(), &mut self.rules) {
                nav = Some(Nav::Go(Page::Fair));
            }
        });
        nav
    }

    /// The top row: Igloo 21's, over the table's own room.
    fn top(&mut self, ui: &mut egui::Ui, stage: &tt::Stage, desk: &mut Desk, side: Side, offered: bool) -> Option<Nav> {
        let open = side == Side::Solo;
        let learning = open && solo::SoloTable::learning(desk);
        let among = side == Side::Friends;
        let playing = if among { self.friends.playing_here() } else { open && !learning && self.solo.playing(desk) };
        // Mr. Walrus's words come up to the purse at the smaller table.
        let short = stage.small || Places::poker(ui.max_rect()).small;
        // What the purse has to do with this table.
        let note = match side {
            Side::Solo if playing => Some("not used here, this table has its own chips".to_owned()),
            Side::Solo => None,
            Side::Friends => self.friends.purse_note(desk.igloo.get(), short),
        };
        let note = note.as_deref().map(|n| if n.starts_with(super::purse::UNUSED) { super::purse::UNUSED } else { n });
        let shown = if open && !learning { self.solo.purse(desk.igloo.get()) } else { desk.igloo.get().clone() };
        // A narrow window has no room for the switch beside a game's own keys;
        // "Leave game" is the way out of one.
        let tight = playing && ui.max_rect().width() < 800.0;
        let row = TopRow {
            title: "Igloo Hold'em",
            modes: if offered && !tight { &[("Solo", "Solo"), ("Friends' table", "Friends")] } else { &[] },
            chosen: usize::from(side == Side::Friends),
            right: Some(if learning { "Skip" } else { "Rules" }),
            also: tt::SOUND,
            extra: (playing && (among || !self.solo.leaving())).then_some("Leave game"),
            save: &shown,
            note: note.map(|n| (n, kit::pal::muted())),
            short,
            book: None,
        };
        let line = stage.raised(ui.max_rect().top()).at(0.0, stage.pick(44.0, 23.0)).y;
        let door = super::full_table::ice::door_sides(&Places::poker(ui.max_rect()), line, tt::row_foot(stage, ui.max_rect().top()));
        let pressed = tt::top_row_beside(ui, stage, &row, desk.moves, door);
        match pressed {
            Some(Top::AllGames) => return Some(Nav::Go(Page::GameNight)),
            Some(Top::Mode(picked)) => {
                (self.side, self.rules) = (Some([Side::Solo, Side::Friends][picked]), false);
                if picked == 0 {
                    self.friends.left();
                } else {
                    self.solo.put_aside();
                    self.solo.choose_again();
                }
                ui.ctx().request_repaint();
            }
            Some(Top::Right) if learning => solo::SoloTable::learned(ui, desk),
            Some(Top::Right) => {
                self.rules = !self.rules;
                ui.ctx().request_repaint();
            }
            Some(Top::Also(_)) => {
                crate::shell::sound_panel::pressed(ui.ctx());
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
    /// `won`, `lost`, `lesson` or `lesson1` to `lesson5`).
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
        ("Keys", "1 to 5 pick up a chip, and the same number again puts it in your ring. S check or fold, W call, D raise, Space to go on.".to_owned()),
        ("", "Your raise: Z undo, C clear, X ×2, A half the pot, Q the pot, F all in. H your hands, E Ask Mr. Walrus, V show your cards.".to_owned()),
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
pub const STATES: [&str; 12] = ["winning", "bluff", "jackpot", "new", "turn", "showdown", "won", "lost", "lesson", "folded", "allin", "rich"];

#[cfg(test)]
mod tests;
