//! The trophy shelf, and the one trophy a buddy carries. What a friend holds
//! is `Friend::holds`, newest first (`banada_core::talk`); a word this build
//! doesn't know is left out.
//!
//! A game gives its trophy a drawing of its own in `drawing`; until then it
//! is a cup in the game's colour.

use banada_core::talk::{self, EVERY_FRIEND, EVERY_GAME, NIGHT_CROWN, THREE_NIGHTS, TUSK};
use banada_ui::{self as kit, igloo_art::paint_tusk, paint::neon_line, space};
use eframe::egui::{self, pos2, Color32, Painter, Pos2, Rect, Sense, Vec2};

use super::{super::{place_color, Page}, lines, screens};

/// A game's own trophy, drawn inside the rectangle in the given colour.
pub type Drawing = fn(&Painter, Rect, Color32);

/// A game adds its line here: `"chess" => Some(chess::trophy),`.
fn drawing(game: &str) -> Option<Drawing> {
    match game {
        // Four blocks climbing.
        "fourinarow" => Some(|p, r, c| sketch(p, r, c, &[&[(0.08,0.72),(0.28,0.72),(0.28,0.92),(0.08,0.92),(0.08,0.72)], &[(0.29,0.51),(0.49,0.51),(0.49,0.71),(0.29,0.71),(0.29,0.51)], &[(0.5,0.3),(0.7,0.3),(0.7,0.5),(0.5,0.5),(0.5,0.3)], &[(0.71,0.09),(0.91,0.09),(0.91,0.29),(0.71,0.29),(0.71,0.09)]])),
        // A tail coming up out of a drill hole.
        "fleet" => Some(|p, r, c| sketch(p, r, c, &[&[(0.12,0.82),(0.3,0.72),(0.7,0.72),(0.88,0.82),(0.7,0.92),(0.3,0.92),(0.12,0.82)], &[(0.44,0.74),(0.48,0.45),(0.22,0.2),(0.42,0.22),(0.52,0.34),(0.62,0.12),(0.82,0.1),(0.6,0.46),(0.58,0.74)]])),
        // A card with a snowflake.
        "cards" => Some(|p, r, c| sketch(p, r, c, &[&[(0.24,0.08),(0.76,0.08),(0.76,0.92),(0.24,0.92),(0.24,0.08)], &[(0.5,0.3),(0.5,0.7)], &[(0.33,0.4),(0.67,0.6)], &[(0.33,0.6),(0.67,0.4)]])),
        // A die under a tipped cup.
        "dice" => Some(|p, r, c| sketch(p, r, c, &[&[(0.2,0.55),(0.3,0.08),(0.78,0.18),(0.82,0.66),(0.2,0.55)], &[(0.12,0.66),(0.38,0.66),(0.38,0.92),(0.12,0.92),(0.12,0.66)], &[(0.23,0.79),(0.27,0.79)]])),
        // A star drawn in one line, and the stick that drew it.
        "draw" => Some(|p, r, c| sketch(p, r, c, &[&[(0.42,0.1),(0.55,0.62),(0.1,0.3),(0.7,0.28),(0.22,0.66),(0.42,0.1)], &[(0.58,0.92),(0.9,0.55)]])),
        // An igloo with a flag on it.
        "board" => Some(|p, r, c| sketch(p, r, c, &[&[(0.08,0.92),(0.12,0.68),(0.26,0.5),(0.5,0.42),(0.74,0.5),(0.88,0.68),(0.92,0.92),(0.08,0.92)], &[(0.38,0.92),(0.38,0.74),(0.5,0.68),(0.62,0.74),(0.62,0.92)], &[(0.5,0.42),(0.5,0.08),(0.74,0.16),(0.5,0.26)]])),
        "chess" => Some(crate::shell::games::chess_screen::trophy),
        _ => None,
    }
}

fn sketch(painter: &Painter, rect: Rect, color: Color32, paths: &[&[(f32, f32)]]) {
    let at = |x: f32, y: f32| pos2(rect.left() + x * rect.width(), rect.top() + y * rect.height());
    let line = (rect.height() / 22.0).clamp(1.0, 2.0);
    for path in paths {
        neon_line(painter, path.iter().map(|&(x, y)| at(x, y)).collect(), line, color);
    }
}

fn cup(painter: &Painter, rect: Rect, color: Color32) {
    let at = |x: f32, y: f32| pos2(rect.left() + x * rect.width(), rect.top() + y * rect.height());
    let line = (rect.height() / 22.0).clamp(1.0, 2.0);
    let paths: [&[(f32, f32)]; 5] = [
        &[(0.24, 0.1), (0.76, 0.1), (0.72, 0.42), (0.58, 0.58), (0.42, 0.58), (0.28, 0.42), (0.24, 0.1)],
        &[(0.25, 0.18), (0.1, 0.2), (0.13, 0.37), (0.3, 0.45)],
        &[(0.75, 0.18), (0.9, 0.2), (0.87, 0.37), (0.7, 0.45)],
        &[(0.5, 0.58), (0.5, 0.78)],
        &[(0.3, 0.92), (0.36, 0.78), (0.64, 0.78), (0.7, 0.92), (0.3, 0.92)],
    ];
    for path in paths {
        neon_line(painter, path.iter().map(|&(x, y)| at(x, y)).collect(), line, color);
    }
}

/// The game's colour in the menu.
fn game_color(game: &str) -> Color32 {
    let own = talk::night_game(game).and_then(screens::screen).map(|s| (s.0.color)());
    own.unwrap_or_else(|| {
        place_color(match game {
            "holdem" => Page::Holdem,
            "igloo21" => Page::Igloo21,
            _ => Page::GameNight,
        })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Metal {
    Bronze,
    Silver,
    Gold,
}

impl Metal {
    fn ink(self) -> Color32 {
        match self {
            Metal::Bronze => kit::pal::amber().lerp_to_gamma(kit::pal::error(), 0.45),
            Metal::Silver => kit::pal::text_body(),
            Metal::Gold => kit::pal::amber(),
        }
    }
}

/// One thing on the shelf.
struct Trophy {
    /// What it is and how it was earned.
    words: String,
    /// Whose drawing and colour; empty: none of a game's.
    game: String,
    metal: Option<Metal>,
}

fn trophy(word: &str) -> Option<Trophy> {
    let of = |game: &str, metal, words: String| Some(Trophy { words, game: game.to_owned(), metal });
    match word {
        TUSK => return of("holdem", None, "The Lucky Tusk: won the last Hold'em game with friends.".into()),
        NIGHT_CROWN => return of("", Some(Metal::Gold), "The Night Crown: won the last Game Night.".into()),
        EVERY_FRIEND => return of("", None, "Beat every friend at something.".into()),
        EVERY_GAME => return of("", None, "Won at every game.".into()),
        THREE_NIGHTS => return of("", None, "Won three Game Nights.".into()),
        _ => {}
    }
    if let Some(title) = talk::night_game(word).and_then(|_| lines::title(word)) {
        return of(word, None, format!("{title} trophy: won the latest game with friends. It moves to the next winner."));
    }
    let (game, kept) = word.rsplit_once('_')?;
    let title = talk::night_game(game).and_then(|_| lines::title(game))?;
    let (metal, how) = match kept {
        "bronze" => (Metal::Bronze, "a first win"),
        "silver" => (Metal::Silver, "10 wins"),
        "gold" => (Metal::Gold, "50 wins"),
        _ => return None,
    };
    of(game, Some(metal), format!("{title}, {kept}: {how} against friends. Yours to keep."))
}

/// What a buddy carries: the newest trophy that moves. `tusk`: the lineup's
/// own word for the Lucky Tusk, which older sites send without `holds`.
pub fn in_hand(holds: &[String], tusk: bool) -> Option<&str> {
    holds.iter().map(String::as_str).find(|w| talk::is_hand(w)).or(tusk.then_some(TUSK))
}

/// Draw what a buddy carries standing on `foot`, `height` tall.
pub fn paint_in_hand(painter: &Painter, foot: Pos2, height: f32, holds: &[String], tusk: bool) {
    match in_hand(holds, tusk) {
        Some(TUSK) => paint_tusk(painter, foot, height),
        Some(game) => {
            let size = Vec2::splat(height * 0.85);
            let rect = Rect::from_min_size(foot - egui::vec2(size.x / 2.0, size.y), size);
            drawing(game).unwrap_or(cup)(painter, rect, game_color(game));
        }
        None => {}
    }
}

/// How large a trophy is on the shelf.
const TROPHY: f32 = 48.0;

/// The shelf: everything held, newest first. Nothing if there is nothing.
pub fn row(ui: &mut egui::Ui, holds: &[String]) {
    let shown: Vec<Trophy> = holds.iter().filter_map(|w| trophy(w)).collect();
    if shown.is_empty() {
        return;
    }
    ui.add_space(space::M);
    kit::section_label(ui, "Trophies");
    ui.add_space(space::S);
    ui.horizontal_wrapped(|ui| {
        for one in shown {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(TROPHY), Sense::hover());
            let painter = ui.painter();
            let ink = one.metal.map_or_else(|| if one.game.is_empty() { kit::accent() } else { game_color(&one.game) }, Metal::ink);
            if one.game == "holdem" && one.metal.is_none() {
                paint_tusk(painter, rect.center_bottom() - egui::vec2(0.0, 4.0), TROPHY - 8.0);
            } else {
                drawing(&one.game).unwrap_or(cup)(painter, rect.shrink(2.0), ink);
            }
            painter.hline(rect.x_range().expand(ui.spacing().item_spacing.x / 2.0), rect.bottom(), egui::Stroke::new(1.0, kit::look().line));
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &one.words));
            response.on_hover_text(one.words);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn the_shelf_and_the_hand_follow_holds() {
        let holds = words(&["night_crown", "chess_gold", "fleet", "tusk", "every_game", "chutes", "chess_tin"]);
        assert_eq!(holds.iter().filter(|w| trophy(w).is_some()).count(), 5);
        assert_eq!(in_hand(&holds, true), Some("fleet"), "newer than the tusk: only the one");
        assert_eq!(in_hand(&words(&["tusk", "chess"]), true), Some("tusk"));
        assert_eq!(in_hand(&words(&["chess_gold"]), false), None);
        assert_eq!(in_hand(&[], true), Some("tusk"), "an older site");
    }
}
