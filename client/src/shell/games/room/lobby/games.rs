//! The games on the shelf, "Pick a game": every game that isn't held, standing
//! on lit lines.

use std::collections::BTreeSet;

use banada_core::{gamenight_result::NightGame, rooms::GameKind};
use banada_ui::{self as kit, fit::Fit, text, text_strong};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Painter, Rect, Response, Sense};

use super::super::{kind_of, kinds, look_of};
use crate::shell::{
    buddy::{shelved_page, Opened},
    games::{pictures, place_color, press_give, Page},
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
        matches!(self, Choice::Page(Page::PolarPulse | Page::SnowRun))
    }

    /// What it is, in a sentence under the table.
    pub fn about(self) -> &'static str {
        match self {
            Choice::Table(game) => look_of(game).map_or("", |l| l.about),
            Choice::Page(Page::Igloo21) => "Get closer to 21 than Mr. Walrus, without going over.",
            Choice::Page(Page::Holdem) => "The best five cards take the pot. Bluffing allowed.",
            Choice::Page(Page::PolarPulse) => "Ride the beat over the ice, as far as it goes.",
            Choice::Page(Page::SnowRun) => "Slide as far as you can, and jump what's in the way.",
            Choice::Page(_) => "",
        }
    }
}

/// A game's drawing, fitted into the rect.
pub type Picture = fn(&Painter, Rect, Color32);

#[derive(Clone, Copy)]
pub struct Tile {
    pub choice: Choice,
    pub name: &'static str,
    /// What it is, in a few words.
    pub short: &'static str,
    pub color: Color32,
    pub picture: Picture,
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
    pub const ALL: [(Filter, &'static str); 3] = [
        (Filter::All, "All"),
        (Filter::Table, "Table"),
        (Filter::Solo, "Solo"),
    ];

    fn shows(self, choice: Choice) -> bool {
        match self {
            Filter::All => true,
            Filter::Table => !choice.alone(),
            Filter::Solo => choice.alone(),
        }
    }
}

/// The order they stand in. A game not named here goes to the end.
const ORDER: [Choice; 12] = [
    Choice::Page(Page::Igloo21),
    Choice::Table(NightGame::Igloo21),
    Choice::Page(Page::Holdem),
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
            let (name, short, picture): (_, _, Picture) = match page {
                Page::Igloo21 => ("Igloo 21", "Blackjack", pictures::igloo21),
                Page::Holdem => ("Igloo Hold'em", "Poker", pictures::holdem),
                Page::PolarPulse => ("Polar Pulse", "Ride the beat, solo", pictures::polar_pulse),
                Page::SnowRun => ("Snow Run", "Endless slide, solo", pictures::snow_run),
                _ => return None,
            };
            Some(Tile {
                choice,
                name,
                short,
                color: place_color(page),
                picture,
            })
        }
        Choice::Table(game) => {
            let (kind, look) = (kind_of(game)?, look_of(game)?);
            Some(Tile {
                choice,
                name: kind.name,
                short: look.short,
                color: (look.color)(),
                picture: look.picture,
            })
        }
    }
}

/// What there is to play: the games with pages of their own and every game
/// with a screen.
pub fn shelf() -> Vec<Tile> {
    let others = kinds()
        .map(|k: &GameKind| Choice::Table(k.game))
        .filter(|c| !ORDER.contains(c));
    ORDER.into_iter().chain(others).filter_map(tile).collect()
}

/// Tiles of games that are held back aren't there at all.
pub fn shown(held: &BTreeSet<NightGame>, filter: Filter) -> Vec<Tile> {
    let mut tiles = shelf();
    tiles.retain(|t| {
        filter.shows(t.choice)
            && match t.choice {
                Choice::Table(game) => !held.contains(&game),
                Choice::Page(page) => !shelved_page(page),
            }
    });
    tiles
}

/// How the shelf is drawn: units.
pub struct Shelf {
    pub cols: usize,
    /// A row's height and its picture's, above the line.
    pub row: f32,
    pub picture: f32,
    pub font: f32,
    /// The full arrangement writes what each game is under its name.
    pub told: bool,
}

/// What the shelf needs to know of each game.
pub struct Marks<'a> {
    pub opened: Opened,
    /// The buddy's name, for when a closed one opens.
    pub buddy: &'a str,
    /// The game on the table.
    pub on_table: Option<Choice>,
    /// Who waits at an open table of a game.
    pub waiting: &'a [(NightGame, String)],
    pub moves: bool,
}

#[derive(Default)]
pub struct Pointed {
    pub clicked: Option<Choice>,
    /// The game under the pointer, when it isn't the one on the table.
    pub hovered: Option<Choice>,
}

/// The tiles in rows, the first at `(0, y)`, `width` units wide.
pub fn draw(
    ui: &mut egui::Ui,
    fit: Fit,
    y: f32,
    width: f32,
    how: &Shelf,
    tiles: &[Tile],
    marks: &Marks,
) -> Pointed {
    let mut pointed = Pointed::default();
    let each = width / how.cols as f32;
    let painter = ui.painter().clone();
    for row in 0..tiles.len().div_ceil(how.cols) {
        fit.neon_line(
            &painter,
            0.0,
            width,
            y + row as f32 * how.row + how.picture,
            2.5,
            kit::pal::run().gamma_multiply(0.9),
        );
    }
    let place = |i: usize| {
        (
            (i % how.cols) as f32 * each + 6.0,
            y + (i / how.cols) as f32 * how.row,
        )
    };
    let (wide, tall) = (each - 12.0, how.row - 18.0);
    let opened = |choice: Choice| !matches!(choice, Choice::Page(page) if !marks.opened.has(page));
    let responses: Vec<Response> = tiles
        .iter()
        .enumerate()
        .map(|(i, one)| {
            let (left, top) = place(i);
            let sense = if opened(one.choice) {
                Sense::click()
            } else {
                Sense::hover()
            };
            ui.interact(
                fit.rect(left, top, wide, tall),
                ui.scope_id().with(("shelf", one.name)),
                sense,
            )
        })
        .collect();
    // The outline follows the pointer, so that it always matches the table.
    pointed.hovered = tiles
        .iter()
        .zip(&responses)
        .find(|(t, r)| r.hovered() && opened(t.choice))
        .map(|(t, _)| t.choice)
        .filter(|c| marks.on_table != Some(*c));
    let marked = pointed.hovered.or(marks.on_table);
    for (i, (one, response)) in tiles.iter().zip(responses).enumerate() {
        let (left, top) = place(i);
        let cell = response.rect;
        let open = opened(one.choice);
        let on = marks.on_table == Some(one.choice);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, open, on, one.name));
        let color = if open {
            one.color
        } else {
            one.color.gamma_multiply(0.35)
        };
        if marked == Some(one.choice) {
            kit::fit::soft(
                &painter,
                cell,
                fit.len(20.0),
                one.color.gamma_multiply(0.14 * kit::look().glow),
                fit.len(24.0),
                true,
            );
            fit.card(&painter, cell, 20.0, 2.5, one.color, 1.0);
        }
        // It stands on the line, a little over it.
        let art = fit.rect(
            left + wide * 0.09,
            top + 16.0,
            wide * 0.82,
            how.picture - 10.0,
        );
        let art = art.shrink(press_give(ui, &response, open && marks.moves) * fit.k);
        stand(&painter, art, one, open);
        let middle = left + wide / 2.0;
        let under = top + how.picture + 14.0 + how.font * 0.7;
        if how.told {
            let more = fit.two_lines(
                &painter,
                middle,
                under,
                Align::Center,
                text_strong,
                how.font,
                color,
                wide - 16.0,
                one.name,
            );
            let color = kit::pal::muted().gamma_multiply(if open { 1.0 } else { 0.5 });
            fit.two_lines(
                &painter,
                middle,
                under + how.font * 0.7 + 12.0 + more,
                Align::Center,
                text,
                17.0,
                color,
                wide - 16.0,
                one.short,
            );
        } else {
            fit.words(
                &painter,
                middle,
                under,
                Align::Center,
                text_strong,
                how.font,
                0.0,
                color,
                wide - 16.0,
                one.name,
            );
        }
        if let Some((_, who)) = marks
            .waiting
            .iter()
            .find(|w| one.choice == Choice::Table(w.0))
        {
            // Just over the drawing, which stands low in a tall narrow tile.
            let drawn = top + 6.0 + how.picture - (how.picture - 10.0).min(wide * 0.82);
            tag(
                &painter,
                fit,
                left + wide - 6.0,
                (drawn - 16.0).max(top + 4.0),
                wide - 12.0,
                &format!("{who} waits"),
            );
        }
        if !open {
            if let Choice::Page(page) = one.choice {
                response.on_hover_text(Opened::when(page, marks.buddy));
            }
        } else if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            pointed.clicked = Some(one.choice);
        }
    }
    pointed
}

/// A game's drawing standing on the bottom of `art`: the pictures centre
/// themselves, so each gets a box of its own shape there.
fn stand(painter: &Painter, art: Rect, one: &Tile, open: bool) {
    let side = art.height().min(art.width());
    let art = Rect::from_min_max(pos2(art.left(), art.bottom() - side), art.max);
    let alpha = if open { 255 } else { 90 };
    (one.picture)(painter, art, Color32::from_white_alpha(alpha));
}

/// "Alex waits", its right top corner at `(right, top)`.
fn tag(painter: &Painter, fit: Fit, right: f32, top: f32, most: f32, words: &str) {
    let mint = kit::pal::mint();
    let font = fit.font(kit::mono_bold, 14.0);
    let mut job = kit::spaced_job(words, font, mint, 0.06);
    job.wrap = egui::text::TextWrapping {
        max_width: fit.len(most - 18.0),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    };
    let galley = painter.layout_job(job);
    let size = galley.size() + vec2(fit.len(18.0), fit.len(10.0));
    let at = fit.pos(right, top);
    let plate = Rect::from_min_size(pos2(at.x - size.x, at.y), size);
    painter.rect_filled(plate, fit.len(8.0), kit::look().ground);
    fit.card(painter, plate, 8.0, 1.5, mint, 0.6);
    painter.galley(plate.center() - galley.size() / 2.0, galley, mint);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_game_with_a_screen_has_a_tile() {
        let tiles = shelf();
        for kind in kinds().filter(|k| look_of(k.game).is_some()) {
            assert!(
                tiles.iter().any(|t| t.choice == Choice::Table(kind.game)),
                "{}",
                kind.name
            );
        }
        // The owner's order (2026-12-24), then the ones put away.
        let names: Vec<&str> = shown(&BTreeSet::new(), Filter::All)
            .iter()
            .map(|t| t.name)
            .take(4)
            .collect();
        assert_eq!(
            names,
            [
                "Igloo 21",
                "Igloo 21 for the pot",
                "Igloo Hold'em",
                "Kings of the Ice"
            ]
        );
    }

    #[test]
    fn held_and_shelved_games_are_not_there() {
        let held = BTreeSet::from([NightGame::Chess]);
        let all = shown(&held, Filter::All);
        assert!(all
            .iter()
            .all(|t| t.choice != Choice::Table(NightGame::Chess)));
        // Both games ridden alone are put away.
        assert!(shown(&held, Filter::Solo).is_empty());
        assert_eq!(shown(&held, Filter::Table).len(), all.len());
        let real = shown(
            &banada_core::open_games::Closed::default().shelve().held,
            Filter::All,
        );
        for gone in [
            "The Walrus's Cut",
            "Cold Bluff",
            "Snow Doodle",
            "Snowballs",
            "Doodles",
            "Polar Pulse",
            "Snow Run",
        ] {
            assert!(real.iter().all(|t| t.name != gone), "{gone}");
        }
    }
}
