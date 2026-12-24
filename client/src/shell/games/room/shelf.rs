//! The trophies, and the one a buddy carries. What a friend holds
//! is `Friend::holds`, newest first (`banada_core::talk`); a word this build
//! doesn't know is left out.
//!
//! Each game has a trophy of its own in `sticker`, in gold, silver or bronze;
//! until it has one it is a cup.

use banada_core::talk::{self, EVERY_FRIEND, EVERY_GAME, NIGHT_CROWN, THREE_NIGHTS, TUSK};
use banada_ui::{self as kit, igloo_art::paint_tusk, sprite::Pose, sticker::Sticker};
use eframe::egui::{Painter, Pos2, Rect, Vec2};

use super::lines;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Metal {
    Bronze,
    Silver,
    Gold,
}

/// A game's trophy in this metal.
fn sticker(game: &str, metal: Metal) -> Sticker {
    use Metal::{Bronze, Gold, Silver};
    use Sticker as S;
    let [bronze, silver, gold] = match game {
        "fourinarow" => [
            S::TrophyFourinarowBronze,
            S::TrophyFourinarowSilver,
            S::TrophyFourinarowGold,
        ],
        "fleet" => [
            S::TrophyFleetBronze,
            S::TrophyFleetSilver,
            S::TrophyFleetGold,
        ],
        "cards" => [
            S::TrophyCardsBronze,
            S::TrophyCardsSilver,
            S::TrophyCardsGold,
        ],
        "dice" => [S::TrophyDiceBronze, S::TrophyDiceSilver, S::TrophyDiceGold],
        "draw" => [S::TrophyDrawBronze, S::TrophyDrawSilver, S::TrophyDrawGold],
        "board" => [
            S::TrophyBoardBronze,
            S::TrophyBoardSilver,
            S::TrophyBoardGold,
        ],
        "chess" => [
            S::TrophyChessBronze,
            S::TrophyChessSilver,
            S::TrophyChessGold,
        ],
        _ => [S::TrophyCupBronze, S::TrophyCupSilver, S::TrophyCupGold],
    };
    match metal {
        Bronze => bronze,
        Silver => silver,
        Gold => gold,
    }
}

/// One thing on the shelf.
struct Trophy {
    /// What it is and how it was earned.
    words: String,
    /// Whose trophy; empty: none of a game's.
    game: String,
    metal: Option<Metal>,
}

fn trophy(word: &str) -> Option<Trophy> {
    let of = |game: &str, metal, words: String| {
        Some(Trophy {
            words,
            game: game.to_owned(),
            metal,
        })
    };
    match word {
        TUSK => {
            return of(
                "holdem",
                None,
                "The Lucky Tusk: won the last Hold'em game with friends.".into(),
            )
        }
        NIGHT_CROWN => {
            return of(
                "",
                Some(Metal::Gold),
                "The Night Crown: won the last Game Night.".into(),
            )
        }
        EVERY_FRIEND => return of("", None, "Beat every friend at something.".into()),
        EVERY_GAME => return of("", None, "Won at every game.".into()),
        THREE_NIGHTS => return of("", None, "Won three Game Nights.".into()),
        _ => {}
    }
    if let Some(title) = talk::night_game(word).and_then(|_| lines::title(word)) {
        return of(
            word,
            None,
            format!(
                "{title} trophy: won the latest game with friends. It moves to the next winner."
            ),
        );
    }
    let (game, kept) = word.rsplit_once('_')?;
    let title = talk::night_game(game).and_then(|_| lines::title(game))?;
    let (metal, how) = match kept {
        "bronze" => (Metal::Bronze, "a first win"),
        "silver" => (Metal::Silver, "10 wins"),
        "gold" => (Metal::Gold, "50 wins"),
        _ => return None,
    };
    of(
        game,
        Some(metal),
        format!("{title}, {kept}: {how} against friends. Yours to keep."),
    )
}

/// What a buddy carries: the newest trophy that moves. `tusk`: the lineup's
/// own word for the Lucky Tusk, which older sites send without `holds`.
pub fn in_hand(holds: &[String], tusk: bool) -> Option<&str> {
    holds
        .iter()
        .map(String::as_str)
        .find(|w| talk::is_hand(w))
        .or(tusk.then_some(TUSK))
}

/// Draw what a buddy carries standing on `foot`, `height` tall.
pub fn paint_in_hand(painter: &Painter, foot: Pos2, height: f32, holds: &[String], tusk: bool) {
    match in_hand(holds, tusk) {
        Some(TUSK) => paint_tusk(painter, foot, height),
        // The one that moves on is the golden one.
        Some(game) => {
            let what = sticker(game, Metal::Gold);
            let size = Vec2::splat(height * 0.95);
            let rect = Rect::from_min_size(foot - eframe::egui::vec2(size.x / 2.0, size.y), size);
            kit::sticker::paint_in(
                painter,
                kit::sticker::fitted(rect, what, 1.0),
                what,
                Pose::default(),
            );
        }
        None => {}
    }
}

/// Draw the trophy `word` names into `rect`, standing on its bottom. Returns
/// what it is and how it was earned; `None`: a trophy this build doesn't know,
/// and nothing is drawn.
pub fn paint_trophy(painter: &Painter, rect: Rect, word: &str) -> Option<String> {
    let one = trophy(word)?;
    if one.game == "holdem" && one.metal.is_none() {
        paint_tusk(
            painter,
            rect.center_bottom(),
            rect.height().min(rect.width()),
        );
    } else {
        let what = sticker(&one.game, one.metal.unwrap_or(Metal::Gold));
        kit::sticker::paint_in(
            painter,
            kit::sticker::fitted(rect, what, 1.0),
            what,
            Pose::default(),
        );
    }
    Some(one.words)
}

/// The name under a trophy on the Collection's shelf, and the line under it.
pub fn named(word: &str) -> Option<(&'static str, &'static str)> {
    let one = trophy(word)?;
    let special = match word {
        TUSK => Some(("Lucky Tusk", "Last Hold'em game")),
        NIGHT_CROWN => Some(("Night Crown", "Last Game Night")),
        EVERY_FRIEND => Some(("Every friend", "Beat them all")),
        EVERY_GAME => Some(("Every game", "Won at each")),
        THREE_NIGHTS => Some(("Three Nights", "Won three")),
        _ => None,
    };
    special.or_else(|| {
        let how = match one.metal {
            Some(Metal::Bronze) => "First win",
            Some(Metal::Silver) => "10 wins",
            Some(Metal::Gold) => "50 wins",
            None => "Won the last one",
        };
        Some((lines::title(&one.game)?, how))
    })
}

/// "Silver at Kings of the Ice, 10 wins": the next one the newest trophy
/// short of gold leads to.
pub fn next_to_win(holds: &[String]) -> Option<String> {
    holds.iter().filter_map(|w| trophy(w)).find_map(|one| {
        let (metal, wins) = match one.metal? {
            Metal::Bronze => ("Silver", 10),
            Metal::Silver => ("Gold", 50),
            Metal::Gold => return None,
        };
        Some(format!(
            "{metal} at {}, {wins} wins",
            lines::title(&one.game)?
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn the_shelf_and_the_hand_follow_holds() {
        let holds = words(&[
            "night_crown",
            "chess_gold",
            "fleet",
            "tusk",
            "every_game",
            "chutes",
            "chess_tin",
        ]);
        assert_eq!(holds.iter().filter(|w| trophy(w).is_some()).count(), 5);
        assert_eq!(
            in_hand(&holds, true),
            Some("fleet"),
            "newer than the tusk: only the one"
        );
        assert_eq!(in_hand(&words(&["tusk", "chess"]), true), Some("tusk"));
        assert_eq!(in_hand(&words(&["chess_gold"]), false), None);
        assert_eq!(in_hand(&[], true), Some("tusk"), "an older site");
    }

    #[test]
    fn a_trophy_has_a_name_and_leads_to_the_next() {
        assert_eq!(
            named("night_crown"),
            Some(("Night Crown", "Last Game Night"))
        );
        assert_eq!(
            named("chess_bronze"),
            Some((lines::title("chess").unwrap(), "First win"))
        );
        assert_eq!(named("chess_tin"), None);
        let holds = words(&["night_crown", "fleet_gold", "chess_bronze"]);
        assert_eq!(
            next_to_win(&holds),
            Some(format!(
                "Silver at {}, 10 wins",
                lines::title("chess").unwrap()
            ))
        );
        assert_eq!(next_to_win(&words(&["fleet_gold"])), None);
    }
}
