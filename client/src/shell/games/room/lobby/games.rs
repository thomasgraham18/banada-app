//! The games on the shelf, "Pick a game": every game that isn't held, as a
//! board of rows. A row says why to play now, only with what is really known,
//! and its block plays while pointed at (Thomas, December 25).

use banada_ui::tip::Tip as _;
use std::collections::BTreeSet;

use banada_ui::{
    sprite::Pose,
    sticker::{self, moving::Kind, Sticker},
};

use banada_core::{gamenight_result::NightGame, rooms::GameKind};
use banada_ui::{self as kit, fit::Fit, text, text_strong};
use eframe::egui::{self, emath::Rot2, vec2, Align, Color32, CursorIcon, Painter, Rect, Response, Sense, Shape, Stroke};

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

/// A game's drawing, fitted into the rect.
pub type Picture = fn(&Painter, Rect, Color32);

#[derive(Clone, Copy)]
pub struct Tile {
    pub choice: Choice,
    pub name: &'static str,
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
            let (name, picture): (_, Picture) = match page {
                Page::Igloo21 => ("Igloo 21", pictures::igloo21),
                Page::Holdem => ("Igloo Hold'em", pictures::holdem),
                Page::Plinko => ("Plinko", pictures::plinko),
                Page::PolarPulse => ("Polar Pulse", pictures::polar_pulse),
                Page::SnowRun => ("Snow Run", pictures::snow_run),
                _ => return None,
            };
            // The name in its picture's colour.
            let color = match page {
                Page::Igloo21 => kit::pal::mint(),
                Page::Holdem => kit::pal::violet(),
                _ => place_color(page),
            };
            Some(Tile { choice, name, color, picture })
        }
        Choice::Table(game) => {
            let (kind, look) = (kind_of(game)?, look_of(game)?);
            let color = if game == NightGame::Igloo21 { kit::pal::coral() } else { (look.color)() };
            Some(Tile { choice, name: kind.name, color, picture: look.picture })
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

/// How the board is drawn: units.
pub struct Shelf {
    /// A row's height and its block's side.
    pub row: f32,
    pub art: f32,
    /// The name, what is going on, and what goes with that.
    pub fonts: [f32; 3],
}

impl Shelf {
    /// The full page's rows, sized to what there is room for.
    pub fn full(room: f32, games: usize) -> Shelf {
        // Room is kept for four, so that a new game doesn't move the others.
        let row = (room / games.max(4) as f32).min(250.0);
        let by = (row / 250.0).max(0.6);
        Shelf { row, art: 158.0 * by, fonts: [29.0, 25.0, 22.0].map(|f| f * by.max(0.75)) }
    }

    pub fn small() -> Shelf {
        Shelf { row: 122.0, art: 100.0, fonts: [21.0, 18.0, 17.0] }
    }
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

/// The icon a game's block is, when it comes in pieces.
fn block(choice: Choice) -> Option<Sticker> {
    match choice {
        Choice::Page(Page::Igloo21) => Some(Sticker::Igloo21),
        Choice::Page(Page::Holdem) => Some(Sticker::Holdem),
        Choice::Page(Page::Plinko) => Some(Sticker::Plinko),
        Choice::Table(NightGame::Igloo21) => Some(Sticker::Igloo21Pot),
        _ => None,
    }
}

/// What the board needs to know of each game.
pub struct Marks<'a> {
    pub opened: Opened,
    /// Hold'em has no table for this player yet (`no_holdem`).
    pub no_holdem: bool,
    /// The buddy's name, for when a closed one opens.
    pub buddy: &'a str,
    /// The game on the table.
    pub on_table: Option<Choice>,
    pub why: &'a [(Choice, Why)],
    pub moves: bool,
}

#[derive(Default)]
pub struct Pointed {
    pub clicked: Option<Choice>,
    /// The game under the pointer, when it isn't the one on the table.
    pub hovered: Option<Choice>,
}

/// The rows, the first at `(0, y)`, `width` units wide.
pub fn draw(ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, how: &Shelf, tiles: &[Tile], marks: &Marks) -> Pointed {
    let mut pointed = Pointed::default();
    let painter = ui.painter().clone();
    let opened = |choice: Choice| !matches!(choice, Choice::Page(page) if !marks.opened.has(page) || page == Page::Holdem && marks.no_holdem);
    for (i, one) in tiles.iter().enumerate() {
        let top = y + i as f32 * how.row;
        let open = opened(one.choice);
        let sense = if open { Sense::click() } else { Sense::hover() };
        let id = ui.scope_id().with(("shelf", one.name));
        let response: Response = ui.interact(fit.rect(0.0, top, width, how.row - 4.0), id, sense);
        let cell = response.rect;
        let on = marks.on_table == Some(one.choice);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, open, on, one.name));
        let over = open && response.hovered();
        if over && !on {
            pointed.hovered = Some(one.choice);
        }
        if over || on {
            lit(&painter, cell, fit.len(5.0), one.color);
        }
        painter.hline(cell.x_range(), fit.pos(0.0, top + how.row - 2.0).y, Stroke::new(fit.len(1.0).max(1.0), kit::look().line));

        // Since when it has been pointed at.
        let now = ui.input(|i| i.time);
        let since = ui.data_mut(|d| {
            if !over {
                d.remove::<f64>(id);
                return None;
            }
            Some(now - *d.get_temp_mut_or_insert_with(id, || now))
        });
        let art = fit.rect(16.0, top + (how.row - how.art) / 2.0 - 2.0, how.art, how.art);
        let art = art.shrink(press_give(ui, &response, open && marks.moves) * fit.k);
        let played = since.filter(|_| marks.moves).is_some_and(|t| {
            let moving = play(&painter, art, one.choice, t);
            if moving.unwrap_or(false) {
                kit::smooth::next(ui.ctx());
            }
            moving.is_some()
        });
        if !played {
            (one.picture)(&painter, art, Color32::from_white_alpha(if open { 255 } else { 90 }));
        }

        let why = marks.why.iter().find(|w| w.0 == one.choice && open).map(|w| w.1.clone()).unwrap_or_default();
        let [name, now_size, more_size] = how.fonts;
        let left = 16.0 + how.art + 22.0;
        let most = width - left - 8.0;
        let color = if open { one.color } else { one.color.gamma_multiply(0.35) };
        // Long names wrap; the words are never made smaller.
        let lay = |words: &Option<String>, size: f32, color: Color32| words.as_ref().map(|w| painter.layout(w.clone(), fit.font(text, size), color, fit.len(most)));
        let now_color = if why.hot { kit::pal::mint() } else { kit::pal::text() };
        let said: Vec<_> = [lay(&why.now, now_size, now_color), lay(&why.more, more_size, kit::pal::muted())].into_iter().flatten().collect();
        let tall = name * 1.35 + said.iter().map(|g| g.size().y / fit.k).sum::<f32>();
        let mut line = top + (how.row - tall) / 2.0 - 2.0;
        fit.words(&painter, left, line + name * 0.675, Align::Min, text_strong, name, 0.0, color, most, one.name);
        line += name * 1.35;
        for galley in said {
            let height = galley.size().y / fit.k;
            painter.galley(fit.pos(left, line), galley, color);
            line += height;
        }

        if !open {
            if let Choice::Page(page) = one.choice {
                response.tip(Opened::when(page, marks.buddy));
            }
        } else if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            pointed.clicked = Some(one.choice);
        }
    }
    pointed
}

/// The light on the row picked or pointed at: a bar at its left, fading off.
fn lit(painter: &Painter, cell: Rect, bar: f32, color: Color32) {
    let mut wash = egui::Mesh::default();
    let (from, to) = (color.gamma_multiply(0.16), Color32::TRANSPARENT);
    for (at, shade) in [(cell.left_top(), from), (cell.right_top(), to), (cell.right_bottom(), to), (cell.left_bottom(), from)] {
        wash.colored_vertex(at, shade);
    }
    wash.add_triangle(0, 1, 2);
    wash.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(wash));
    painter.rect_filled(Rect::from_min_size(cell.min, vec2(bar, cell.height())), 0.0, color);
}

/// The block in its pieces, `t` seconds after the pointer came: cards fan out,
/// stacks hop, and Plinko's chip falls. `None`: it has no pieces, or is too
/// small to show them. Else whether anything is still moving.
fn play(painter: &Painter, rect: Rect, choice: Choice, t: f64) -> Option<bool> {
    let what = block(choice)?;
    let moving = sticker::moving::moving(what)?;
    // Narrower than this an icon is its simpler drawing, which has no pieces.
    if rect.width() < 64.0 {
        return None;
    }
    let square = sticker::fitted(rect, what, 0.5);
    let side = square.width();
    let t = t as f32;
    sticker::paint_in(painter, square, moving.base, Pose::default());
    let cards: Vec<f32> = moving.pieces.iter().filter(|p| p.kind == Kind::Card).map(|p| p.at[0]).collect();
    let middle = cards.iter().sum::<f32>() / cards.len().max(1) as f32;
    let (mut card, mut stack, mut going) = (0, 0, false);
    for piece in moving.pieces {
        let (mut shift, mut angle, mut alpha) = (vec2(0.0, 0.0), 0.0, 1.0);
        match piece.kind {
            Kind::Card => {
                let p = ((t - 0.07 * card as f32) / 0.3).clamp(0.0, 1.0);
                card += 1;
                going |= p < 1.0;
                // A little past, and back.
                let u = p - 1.0;
                let eased = 1.0 + 2.7 * u * u * u + 1.7 * u * u;
                let way = if piece.at[0] < middle { -1.0 } else { 1.0 };
                shift = vec2(way * 0.05, -0.08) * eased;
                angle = way * 0.21 * eased;
            }
            Kind::Stack => {
                let p = ((t - 0.09 * stack as f32) / 0.55).clamp(0.0, 1.0);
                stack += 1;
                going |= p < 1.0;
                shift.y = keys(p, &[(0.0, 0.0), (0.4, -0.1), (0.72, 0.012), (1.0, 0.0)]);
            }
            Kind::Drop => {
                let p = (t / 1.5).fract();
                going = true;
                shift.x = keys(p, &[(0.0, 0.0), (0.08, 0.0), (0.22, 0.04), (0.44, -0.04), (0.66, 0.02), (0.9, -0.05), (1.0, -0.05)]);
                shift.y = keys(p, &[(0.0, -0.06), (0.08, -0.06), (0.22, 0.06), (0.3, 0.02), (0.44, 0.17), (0.52, 0.13), (0.66, 0.27), (0.74, 0.23), (0.9, 0.36), (1.0, 0.36)]);
                alpha = keys(p, &[(0.0, 0.0), (0.08, 1.0), (0.9, 1.0), (1.0, 0.0)]);
            }
        }
        // Turned about its own middle; a sticker turns about its foot.
        let mid = square.min + vec2(piece.at[0], piece.at[1]) * side;
        let foot = square.min + what.foot() * square.size();
        let by = mid + shift * side + Rot2::from_angle(angle) * (foot - mid) - foot;
        sticker::paint_in(painter, square.translate(by), piece.picture, Pose { angle, alpha, ..Pose::default() });
    }
    Some(going)
}

/// The value at `p` along the points `(place, value)`.
fn keys(p: f32, points: &[(f32, f32)]) -> f32 {
    let after = points.iter().position(|k| k.0 >= p).unwrap_or(points.len() - 1).max(1);
    let ((a, from), (b, to)) = (points[after - 1], points[after]);
    from + (to - from) * ((p - a) / (b - a)).clamp(0.0, 1.0)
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
