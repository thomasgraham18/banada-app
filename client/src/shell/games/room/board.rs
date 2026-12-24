//! The game room's side pages: the boards, and Thaw & Order's list.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::mpsc::Receiver,
};

use banada_core::{
    buddy::{Friend, Standing},
    gamenight_result::NightGame,
    talk::TalkAnswer,
};
use banada_ui::{self as kit, fit, space};
use eframe::egui;

use super::{super::Desk, talk};
use crate::services::talk::fetch_board;

mod page;

/// The picker: a game's id, and `""` for all of them together.
const PICKS: [&str; 9] = ["", "chess", "board", "fourinarow", "fleet", "dice", "cards", "draw", "holdem"];

/// The village's boards: from the lineup in hand, nothing asked of the site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Village {
    Richest,
    Level,
    Collector,
}

impl Village {
    // Richest last: a newcomer can catch the others at the first two.
    pub(crate) const ALL: [Village; 3] = [Village::Level, Village::Collector, Village::Richest];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Village::Richest => "Richest igloo",
            Village::Level => "Highest level",
            Village::Collector => "Collector",
        }
    }

    /// Whoever has the most is first.
    pub(crate) fn score(self, s: &Standing) -> (banada_core::shells::Shells, [u32; 3]) {
        match self {
            Village::Richest => (s.purse, [0; 3]),
            // `master` only counts after the last prestige, where the level
            // starts over at 1.
            Village::Level => (Default::default(), [s.prestige, s.master, s.level]),
            Village::Collector => (Default::default(), [s.things, 0, 0]),
        }
    }
}

/// A place on a village board: the number, whose (an index into the friends,
/// `None`: the player) and where they stand. Equals share a number, the
/// player first; friends without a standing are left out.
fn ranked(board: Village, mine: Standing, friends: &[Friend]) -> Vec<(usize, Option<usize>, Standing)> {
    let mut rows: Vec<(Option<usize>, Standing)> = std::iter::once((None, mine))
        .chain(friends.iter().enumerate().filter_map(|(i, f)| Some((Some(i), f.standing?))))
        .collect();
    rows.sort_by_key(|(_, s)| std::cmp::Reverse(board.score(s)));
    let mut place = 0;
    let mut before = None;
    rows.into_iter()
        .enumerate()
        .map(|(i, (who, s))| {
            if before.replace(board.score(&s)) != Some(board.score(&s)) {
                place = i + 1;
            }
            (place, who, s)
        })
        .collect()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Open {
    #[default]
    Tables,
    Boards,
    Rulings,
}

#[derive(Default)]
pub struct Side {
    open: Open,
    /// Games held back from this player: they have no board to pick.
    pub held: BTreeSet<NightGame>,
    pub(super) pick: &'static str,
    /// A village board is shown instead of a game's.
    pub(super) village: Option<Village>,
    /// The switch is at "all time" (All games: Game Nights won).
    pub(super) ever: bool,
    /// Whose buddy was clicked (empty: the player's), and when.
    cheer: Option<(String, f64)>,
    /// The boards asked for since the page was opened (`None`: no answer).
    pub(super) got: BTreeMap<&'static str, Option<TalkAnswer>>,
    asking: Option<(&'static str, Receiver<Option<TalkAnswer>>)>,
    /// Thaw & Order, kept up to date by the shell (`App::talk_news`).
    pub rulings: Vec<talk::Ruling>,
    /// UI testing: made-up boards.
    #[cfg(feature = "ui-testing")]
    pub fake: bool,
}

impl Side {
    pub fn open_rulings(&mut self) {
        self.open = Open::Rulings;
    }

    /// Is Thaw & Order's list what the game room shows?
    pub fn reading(&self) -> bool {
        self.open == Open::Rulings
    }

    /// Back to the tables.
    pub fn close(&mut self) {
        self.open = Open::Tables;
        self.got.clear();
    }

    pub(super) fn open_boards(&mut self) {
        self.got.clear();
        self.open = Open::Boards;
    }

    /// Is one of these pages what the room shows?
    pub(super) fn open(&self) -> bool {
        self.open != Open::Tables
    }

    /// The month's board of all games for the room's card. `None`: still
    /// asking; `Some(None)`: no answer.
    pub(super) fn month(&mut self, ctx: &egui::Context, desk: &Desk, friends: &[Friend]) -> Option<Option<&TalkAnswer>> {
        self.hear(ctx, desk, friends, "");
        self.got.get("").map(Option::as_ref)
    }

    /// Are the boards what the room shows? They are a page on a sheet.
    pub(super) fn boards_open(&self) -> bool {
        self.open == Open::Boards
    }

    /// Thaw & Order's list.
    /// `by`: how much bigger than usual, for this window (`fit::comfort`).
    pub(super) fn show(&mut self, ui: &mut egui::Ui, by: f32) {
        // A column of its own: the bar above keeps its size.
        ui.vertical(|ui| {
            fit::flow(ui, by);
            if kit::secondary_button_scaled(ui, "All tables", true, by) {
                self.close();
            }
            ui.add_space(space::M * by);
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            talk::list(ui, &self.rulings, now, by);
        });
    }

    /// Ask for `pick`'s board, once, and take what has come.
    fn hear(&mut self, ctx: &egui::Context, desk: &Desk, friends: &[Friend], pick: &'static str) {
        #[cfg(feature = "ui-testing")]
        if self.fake {
            self.got.insert(pick, Some(made_up(pick, &crate::shell::buddy::key(desk.settings.get()), friends)));
            return;
        }
        let _ = (desk, friends);
        if let Some((id, rx)) = &self.asking {
            match rx.try_recv() {
                Ok(answer) => {
                    self.got.insert(id, answer);
                    self.asking = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.got.insert(id, None);
                    self.asking = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.asking.is_none() && !self.got.contains_key(pick) {
            let game = (!pick.is_empty()).then(|| pick.to_owned());
            let wake = ctx.clone();
            self.asking = Some((pick, fetch_board(game, move || wake.request_repaint())));
        }
    }
}

/// UI testing: a board with the lineup on it; nobody has won at drawing.
#[cfg(feature = "ui-testing")]
fn made_up(game: &str, me: &str, friends: &[Friend]) -> TalkAnswer {
    use banada_core::talk::{AllBoard, GameBoard, Tally};
    let keys: Vec<&str> = friends.iter().map(|f| f.key.as_str()).chain([me]).collect();
    let rows = |wins: &[u32]| if game == "draw" { Vec::new() } else { keys.iter().zip(wins).map(|(k, &wins)| Tally { key: (*k).to_owned(), wins }).collect() };
    match game {
        "" => TalkAnswer { all: Some(AllBoard { month: rows(&[14, 11, 9, 4]), nights: rows(&[3, 2, 1]) }), ..TalkAnswer::default() },
        _ => {
            let holder = (game != "draw").then(|| keys[0].to_owned());
            TalkAnswer { board: Some(GameBoard { game: game.to_owned(), month: rows(&[6, 4, 3, 1]), all: rows(&[23, 19, 8, 2]), holder }), ..TalkAnswer::default() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_village_boards_order_and_share_places() {
        let friend = |key: &str, standing: Option<Standing>| {
            let text = format!(r#"{{"friends":[{{"key":"{key}","name":"Pixel","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":2}}]}}"#);
            Friend { standing, ..banada_core::buddy::parse_lineup(text.as_bytes()).unwrap().remove(0) }
        };
        let of = |level, prestige, master, purse: u32, things| Standing { level, prestige, master, purse: purse.into(), things, envelope: None, ..Standing::default() };
        let friends = [
            friend("a", Some(of(50, 3, 0, 900, 4))),
            friend("b", None),
            friend("c", Some(of(1, 10, 2, 40, 9))),
            friend("d", Some(of(2, 4, 0, 40, 4))),
        ];
        let mine = of(1, 10, 0, 900, 4);
        // A rank worn for show moves nobody.
        let mut friends = friends;
        let rank = banada_core::buddy::WornRank { level: 50, prestige: 10, master: 99, envelope: None };
        friends[3].card.worn = Some(banada_core::buddy::Worn { rank: Some(rank), ..Default::default() });
        let order = |board| ranked(board, mine, &friends).iter().map(|(place, who, _)| (*place, *who)).collect::<Vec<_>>();
        assert_eq!(order(Village::Richest), [(1, None), (1, Some(0)), (3, Some(2)), (3, Some(3))]);
        assert_eq!(order(Village::Level), [(1, Some(2)), (2, None), (3, Some(3)), (4, Some(0))]);
        assert_eq!(order(Village::Collector), [(1, Some(2)), (2, None), (2, Some(0)), (2, Some(3))]);
    }
}
