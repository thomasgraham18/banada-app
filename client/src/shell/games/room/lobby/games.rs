//! The games of "Pick a game": every game that isn't held, in order, and why
//! to play each one now, said only with what is really known.

use std::collections::BTreeSet;

use banada_core::{gamenight_result::NightGame, rooms::GameKind};
use banada_ui as kit;
use eframe::egui::{Color32, Painter, Rect};

use super::super::{kind_of, kinds, look_of};
use crate::shell::{
    buddy::shelved_page,
    games::{place_color, Page},
};

/// A tile on the shelf.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    /// A game with a page of its own, which Play opens.
    Page(Page),
    /// A game at the shared table.
    Table(NightGame),
}

impl Choice {
    /// The game, when it is one at the shared table.
    pub fn table(self) -> Option<NightGame> {
        match self {
            Choice::Table(game) => Some(game),
            Choice::Page(_) => None,
        }
    }

    /// Ridden alone.
    pub fn alone(self) -> bool {
        matches!(self, Choice::Page(Page::Plinko | Page::PolarPulse | Page::SnowRun))
    }

    /// What it is, in a sentence under the table.
    pub fn about(self) -> &'static str {
        match self {
            Choice::Table(game) => look_of(game).map_or("", |l| l.about),
            Choice::Page(Page::Igloo21) => "Get closer to 21 than Mr. Walrus, without going over.",
            Choice::Page(Page::Holdem) => "The best five cards take the pot. Bluffing allowed.",
            Choice::Page(Page::Plinko) => "Drop a chip down the ice and see where it lands.",
            Choice::Page(Page::PolarPulse) => "Ride the beat over the ice, as far as it goes.",
            Choice::Page(Page::SnowRun) => "Slide as far as you can, and jump what's in the way.",
            Choice::Page(_) => "",
        }
    }
}

/// A game's drawing, fitted into the rect, for its ticket.
pub type Picture = fn(&Painter, Rect, Color32);

#[derive(Clone, Copy)]
pub struct Tile {
    pub choice: Choice,
    pub name: &'static str,
    pub color: Color32,
}

/// Which games the shelf shows.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Filter {
    #[default]
    All,
    /// Played at a table.
    Table,
    /// Ridden alone.
    Solo,
}

impl Filter {
    pub const ALL: [(Filter, &'static str); 3] = [(Filter::All, "All"), (Filter::Table, "Table"), (Filter::Solo, "Solo")];

    fn shows(self, choice: Choice) -> bool {
        match self {
            Filter::All => true,
            Filter::Table => !choice.alone(),
            Filter::Solo => choice.alone(),
        }
    }
}

/// The order they stand in. A game not named here goes to the end.
const ORDER: [Choice; 13] = [
    Choice::Page(Page::Igloo21),
    Choice::Table(NightGame::Igloo21),
    Choice::Page(Page::Holdem),
    Choice::Page(Page::Plinko),
    Choice::Table(NightGame::Chess),
    Choice::Table(NightGame::FourInARow),
    Choice::Table(NightGame::Fleet),
    Choice::Table(NightGame::Cards),
    Choice::Table(NightGame::Dice),
    Choice::Table(NightGame::Board),
    Choice::Table(NightGame::Draw),
    Choice::Page(Page::PolarPulse),
    Choice::Page(Page::SnowRun),
];

fn tile(choice: Choice) -> Option<Tile> {
    match choice {
        Choice::Page(page) => {
            let name = match page {
                Page::Igloo21 => "Igloo 21",
                Page::Holdem => "Igloo Hold'em",
                Page::Plinko => "Plinko",
                Page::PolarPulse => "Polar Pulse",
                Page::SnowRun => "Snow Run",
                _ => return None,
            };
            // The name in its picture's colour.
            let color = match page {
                Page::Igloo21 => kit::pal::mint(),
                Page::Holdem => kit::pal::violet(),
                // As the approved table has it.
                Page::Plinko => kit::pal::amber(),
                _ => place_color(page),
            };
            Some(Tile { choice, name, color })
        }
        Choice::Table(game) => {
            let (kind, look) = (kind_of(game)?, look_of(game)?);
            let color = if game == NightGame::Igloo21 { kit::pal::coral() } else { (look.color)() };
            Some(Tile { choice, name: kind.name, color })
        }
    }
}

/// What there is to play: the games with pages of their own and every game
/// with a screen.
pub fn shelf() -> Vec<Tile> {
    let others = kinds().map(|k: &GameKind| Choice::Table(k.game)).filter(|c| !ORDER.contains(c));
    ORDER.into_iter().chain(others).filter_map(tile).collect()
}

/// Tiles of games that are held back aren't there at all. `plinko`: the owner
/// has opened it to this player (it is no table game, so not in `held`).
pub fn shown(held: &BTreeSet<NightGame>, plinko: bool, filter: Filter) -> Vec<Tile> {
    let mut tiles = shelf();
    tiles.retain(|t| {
        filter.shows(t.choice)
            && match t.choice {
                Choice::Table(game) => !held.contains(&game),
                Choice::Page(page) => !shelved_page(page) && (plinko || page != Page::Plinko),
            }
    });
    tiles
}

/// Why to play a game now. A line with nothing real to say is left out.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Why {
    pub now: Option<String>,
    /// Someone is there, or it's your turn.
    pub hot: bool,
    pub more: Option<String>,
}

/// What is known of the games, to say why to play one.
#[derive(Default)]
pub struct Known<'a> {
    /// Friends sitting at Igloo 21's table and at Hold'em's.
    pub at_igloo: &'a [String],
    pub at_holdem: &'a [String],
    /// What the site last said of the hands of the day.
    pub today: Option<&'a str>,
    /// Your own table of the pot game, in a word or two.
    pub yours: Option<(&'a str, bool)>,
    /// Who waits at an open table of the pot game, and what a seat takes.
    pub waiting: Option<(&'a str, Option<&'a str>)>,
}

/// "Alex is at the table".
fn at_table(who: &[String]) -> Option<String> {
    match who {
        [] => None,
        [one] => Some(format!("{one} is at the table")),
        [one, two] => Some(format!("{one} and {two} are at the table")),
        many => Some(format!("{} friends are at the table", many.len())),
    }
}

pub fn why(choice: Choice, known: &Known) -> Why {
    match choice {
        Choice::Page(Page::Igloo21) => match (at_table(known.at_igloo), known.today) {
            (Some(there), today) => Why { now: Some(there), hot: true, more: today.map(str::to_owned) },
            (None, today) => Why { now: today.map(str::to_owned), ..Why::default() },
        },
        Choice::Page(Page::Holdem) => {
            let now = at_table(known.at_holdem);
            Why { hot: now.is_some(), now, more: None }
        }
        Choice::Table(NightGame::Igloo21) => match (known.yours, known.waiting) {
            (Some((yours, hot)), _) => Why { now: Some(yours.to_owned()), hot, more: None },
            (None, Some((who, seat))) => Why { now: Some(format!("{who} is waiting")), hot: true, more: seat.map(str::to_owned) },
            (None, None) => Why::default(),
        },
        _ => Why::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_game_with_a_screen_has_a_tile() {
        let tiles = shelf();
        for kind in kinds().filter(|k| look_of(k.game).is_some()) {
            assert!(tiles.iter().any(|t| t.choice == Choice::Table(kind.game)), "{}", kind.name);
        }
        // The owner's order (2026-12-24), then the ones put away.
        let names: Vec<&str> = shown(&BTreeSet::new(), false, Filter::All).iter().map(|t| t.name).take(4).collect();
        assert_eq!(names, ["Igloo 21", "Igloo 21 for the pot", "Igloo Hold'em", "Kings of the Ice"]);
    }

    #[test]
    fn a_row_says_only_what_is_known() {
        let nothing = Known::default();
        for choice in [Choice::Page(Page::Igloo21), Choice::Page(Page::Holdem), Choice::Table(NightGame::Igloo21)] {
            assert_eq!(why(choice, &nothing), Why::default());
        }
        let two = ["Alex".to_owned(), "Jo".to_owned()];
        let known = Known { at_igloo: &two, at_holdem: &two[..1], today: Some("Today's ten hands are ready"), waiting: Some(("Kim", Some("Costs 40"))), ..Known::default() };
        let solo = why(Choice::Page(Page::Igloo21), &known);
        assert_eq!((solo.now.as_deref(), solo.hot, solo.more.as_deref()), (Some("Alex and Jo are at the table"), true, Some("Today's ten hands are ready")));
        assert_eq!(why(Choice::Page(Page::Holdem), &known).now.as_deref(), Some("Alex is at the table"));
        let pot = why(Choice::Table(NightGame::Igloo21), &known);
        assert_eq!((pot.now.as_deref(), pot.more.as_deref()), (Some("Kim is waiting"), Some("Costs 40")));
        let mine = why(Choice::Table(NightGame::Igloo21), &Known { yours: Some(("Your move", true)), ..known });
        assert_eq!((mine.now.as_deref(), mine.more), (Some("Your move"), None));
    }

    #[test]
    fn held_and_shelved_games_are_not_there() {
        let held = BTreeSet::from([NightGame::Chess]);
        let all = shown(&held, false, Filter::All);
        assert!(all.iter().all(|t| t.choice != Choice::Table(NightGame::Chess)));
        // Both games ridden alone are put away.
        assert!(shown(&held, false, Filter::Solo).is_empty());
        assert_eq!(shown(&held, false, Filter::Table).len(), all.len());
        let real = shown(&banada_core::open_games::Closed::default().shelve().held, false, Filter::All);
        for gone in ["The Walrus's Cut", "Cold Bluff", "Snow Doodle", "Snowballs", "Doodles", "Polar Pulse", "Snow Run", "Kings of the Ice", "Icefall", "Under the Ice", "Whiteout", "Plinko"] {
            assert!(real.iter().all(|t| t.name != gone), "{gone}");
        }
    }

    #[test]
    fn plinko_is_on_the_shelf_only_once_opened() {
        let held = banada_core::open_games::Closed::at_first().held;
        let names = |plinko, filter| shown(&held, plinko, filter).iter().map(|t| t.name).collect::<Vec<_>>();
        assert!(!names(false, Filter::All).contains(&"Plinko"));
        let all = names(true, Filter::All);
        let holdem = all.iter().position(|n| *n == "Igloo Hold'em").unwrap();
        assert_eq!(all[holdem + 1], "Plinko");
        assert_eq!(names(true, Filter::Solo), ["Plinko"]);
        assert!(!names(true, Filter::Table).contains(&"Plinko"));
    }
}
