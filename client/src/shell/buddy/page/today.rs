//! The Today tab. Full: what is behind it on the left, its card standing on
//! the line, today and the walk ahead on the right. Small: the card lying
//! down, and the rest under it.

use banada_ui::{
    self as kit,
    fit::{Arrangement, Fit, Sheet},
};
use eframe::egui::{self, pos2, vec2, Rect};

use super::{super::{lineup::You, *}, card, doors, nearly, tiles, walk, won, Me, TABS_Y};
use crate::shell::{Nav, Page};

/// The card's height in the full arrangement of the drawings, in units; a
/// taller page moves the line down with the room.
const CARD_AS_DRAWN: f32 = 1263.0;
/// How far under the top of the card the line runs, as drawn.
const LINE: f32 = 696.0;

/// How wide the column left of the card is, in units.
pub(super) fn left_width(sheet: &Sheet) -> f32 {
    sheet.wide([400.0, 480.0, 640.0])
}

/// Where everything stands in the full arrangement, in units.
#[derive(Debug)]
struct Columns {
    /// The column behind it.
    left: f32,
    /// The card: its left edge and width.
    card: (f32, f32),
    /// Where the column of today begins, and its width.
    right: (f32, f32),
    top: f32,
    bottom: f32,
    /// The line it stands on.
    ground: f32,
    /// What the page has beyond the drawing's height.
    extra: f32,
}

fn columns(sheet: &Sheet) -> Columns {
    let size = sheet.size;
    let left = left_width(sheet);
    let (wide, gap) = (sheet.wide([540.0, 640.0, 740.0]), sheet.wide([30.0, 48.0, 90.0]));
    let card = left + gap;
    let right = card + wide + gap;
    let (top, bottom) = (TABS_Y, size.y - 26.0);
    let extra = (bottom - top - CARD_AS_DRAWN).max(0.0);
    Columns { left, card: (card, wide), right: (right, size.x - right), top, bottom, ground: top + LINE + extra * 0.62, extra }
}

/// Returns what was chosen and how far down the page reaches, in units.
pub(super) fn show(buddy: &mut BuddyUi, ui: &mut egui::Ui, sheet: &Sheet, me: &Me, settings: &mut SettingsStore, you: Option<&You>) -> (Option<Nav>, f32) {
    match sheet.arrangement {
        Arrangement::Full => full(buddy, ui, sheet, me, settings, you),
        Arrangement::Small => small(buddy, ui, sheet, me, settings, you),
    }
}

/// What the guestbook needs to know of the settings.
fn door_flags(me: &Me, settings: &Settings) -> (bool, bool) {
    (settings.appear_offline, me.friends.others().is_empty() && settings.skip_usage_id)
}

fn full(buddy: &mut BuddyUi, ui: &mut egui::Ui, sheet: &Sheet, me: &Me, settings: &mut SettingsStore, you: Option<&You>) -> (Option<Nav>, f32) {
    let fit = sheet.fit;
    let at = columns(sheet);
    let Columns { left, card: (card_x, card_w), right: (x, wide), top, bottom, ground, extra } = at;
    let painter = ui.painter().clone();
    let width = sheet.size.x;
    let past_card = card_x + card_w;
    // The line: lit behind it, waiting ahead.
    fit.neon_line(&painter, -sheet.beside, card_x, ground, 3.0, kit::accent());
    painter.rect_filled(fit.rect(past_card, ground, width - past_card + sheet.beside, 3.0), 0.0, kit::look().line);
    fit.neon_line(&painter, past_card - 4.0, past_card + 26.0, ground, 3.0, kit::accent());

    won::show(ui, fit, 0.0, top + 92.0, left, &me.save, &buddy.talk.holds);
    // Older ages grow with a taller window.
    let grown = 1.0 + (extra / 1100.0).min(0.4);
    let oldest = 270.0;
    walk::behind(ui, fit, 0.0, left, ground, oldest * grown, me);

    let (hidden, alone) = door_flags(me, settings.get());
    let tall = bottom - ground - 138.0;
    let count = doors::rows(tall);
    let row = ((tall - 34.0) / count as f32).min(116.0);
    let mut all = buddy.all_guests;
    let mut nav = doors::show(ui, fit, 0.0, ground + 138.0, left, row, count, me, hidden, alone, &mut all);
    buddy.all_guests = all;

    let rect = Rect::from_min_size(pos2(card_x, top), vec2(card_w, bottom - top));
    nav = card::show(buddy, ui, fit, rect, false, me, settings, you).or(nav);

    // Today.
    tiles::count(ui, fit, x, top - 4.0, wide, 72.0, me);
    let all = tiles::all(&me.save, me.igloo);
    let best = tiles::best(&all, &me.save);
    let next = best.map_or(0, |i| all[i].points());
    tiles::slots(fit, &painter, x, top + 118.0, wide, 22.0, &me.save, next);
    let (tiles_tall, chosen) = bare_tiles(ui, fit, x, top + 156.0, wide, tiles::per_row(wide, all.len()), &all, best);
    nav = chosen.or(nav);

    // The walk ahead.
    let tiles_end = top + 156.0 + tiles_tall;
    let elder = (262.0 * grown).min(ground - tiles_end - 12.0);
    let ahead = walk::Ahead { from: past_card, to: width, ground, tall: elder };
    walk::ahead(buddy, ui, fit, ahead, me, settings);

    // Nearly yours fills the rest.
    let near = nearly::all(&me.save, me.igloo, me.dressed.buddy.species, me.opened.has(Page::Levels));
    let y = ground + 138.0;
    super::heading(ui, fit, x, y + 10.0, kit::accent(), "Nearly yours");
    nearly::row(ui, fit, x, y + 40.0, wide, (bottom - y - 40.0).min(nearly::TALL), &near);
    if near.is_empty() {
        nearly::nothing(ui, fit, x, y + 38.0, wide);
    }
    (nav, bottom)
}

/// The tiles from (x, y), `per` to a row. Returns how tall they are and what
/// was chosen.
#[allow(clippy::too_many_arguments)]
fn bare_tiles(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, per: usize, all: &[tiles::Tile], best: Option<usize>) -> (f32, Option<Nav>) {
    let each = (width - tiles::GAP * (per - 1) as f32) / per as f32;
    let common = tiles::common(ui, fit, each, per >= all.len(), all);
    let tall = common.tall;
    let mut nav = None;
    for (i, one) in all.iter().enumerate() {
        let at = pos2(x + (i % per) as f32 * (each + tiles::GAP), y + (i / per) as f32 * (tall + tiles::GAP));
        nav = tiles::paint(ui, fit, Rect::from_min_size(at, vec2(each, tall)), one, common, best == Some(i)).or(nav);
    }
    let rows = all.len().div_ceil(per);
    (rows as f32 * (tall + tiles::GAP) - tiles::GAP, nav)
}

/// The small arrangement's heights, in units.
const LYING_Y: f32 = 148.0;
const LYING_TALL: f32 = 390.0;
const TITLE_Y: f32 = 556.0;
const SLOTS_Y: f32 = 622.0;
const TILES_Y: f32 = 654.0;
/// From this width the walk goes on one line, and from this one what was won
/// and who came stand side by side.
const ONE_LINE: f32 = 1000.0;
const SIDE_BY_SIDE: f32 = 900.0;

/// The walk on a small page: its ages, a mark for today, and what is ahead,
/// on one line where there is room and on two where there is not. Returns
/// where the page goes on.
fn small_walk(buddy: &mut BuddyUi, ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, me: &Me, settings: &mut SettingsStore) -> f32 {
    let painter = ui.painter().clone();
    walk::title(ui, fit, 0.0, y + 10.0, me);
    let first = y + 300.0;
    let one_line = width >= ONE_LINE;
    let split = if one_line { width * 0.42 } else { width };
    let (from, ground) = if one_line { (split, first) } else { (0.0, first + 340.0) };
    fit.neon_line(&painter, 0.0, split, first, 3.0, kit::accent());
    painter.rect_filled(fit.rect(from, ground, width - from, 3.0), 0.0, kit::look().line);
    let ages = if one_line { split - 20.0 } else { width };
    walk::behind(ui, fit, 0.0, ages, first, 220.0, me);
    let ahead = walk::Ahead { from, to: width, ground, tall: 230.0 };
    walk::ahead(buddy, ui, fit, ahead, me, settings);
    ground + 120.0
}

fn small(buddy: &mut BuddyUi, ui: &mut egui::Ui, sheet: &Sheet, me: &Me, settings: &mut SettingsStore, you: Option<&You>) -> (Option<Nav>, f32) {
    let fit = sheet.fit;
    let width = sheet.size.x;
    let painter = ui.painter().clone();
    let rect = Rect::from_min_size(pos2(0.0, LYING_Y), vec2(width, LYING_TALL));
    let mut nav = card::show(buddy, ui, fit, rect, true, me, settings, you);

    tiles::count(ui, fit, -2.0, TITLE_Y - 4.0, width + 2.0, 54.0, me);
    let all = tiles::all(&me.save, me.igloo);
    let best = tiles::best(&all, &me.save);
    let next = best.map_or(0, |i| all[i].points());
    tiles::slots(fit, &painter, 0.0, SLOTS_Y, width, 18.0, &me.save, next);
    // Never all in one row here.
    let per = tiles::per_row(width, all.len()).min(4);
    let (tall, chosen) = bare_tiles(ui, fit, 0.0, TILES_Y, width, per, &all, best);
    nav = chosen.or(nav);
    let mut y = TILES_Y + tall + 30.0;

    let near = nearly::all(&me.save, me.igloo, me.dressed.buddy.species, me.opened.has(Page::Levels));
    super::heading(ui, fit, 0.0, y + 10.0, kit::accent(), "Nearly yours");
    y += 40.0;
    if near.is_empty() {
        nearly::nothing(ui, fit, 0.0, y, width);
        y += 60.0;
    } else {
        nearly::row(ui, fit, 0.0, y, width, nearly::TALL, &near);
        y += nearly::TALL + 30.0;
    }

    y = small_walk(buddy, ui, fit, y, width, me, settings);

    let pair = width >= SIDE_BY_SIDE;
    let half = if pair { (width - 40.0) / 2.0 } else { width };
    let won = won::show(ui, fit, 0.0, y, half, &me.save, &buddy.talk.holds);
    let (x, door_y) = if pair { (half + 40.0, y) } else { (0.0, y + won + 40.0) };
    let (hidden, alone) = door_flags(me, settings.get());
    let count = 3;
    let mut open = buddy.all_guests;
    nav = doors::show(ui, fit, x, door_y, half, 112.0, count, me, hidden, alone, &mut open).or(nav);
    buddy.all_guests = open;
    let doors_end = door_y + doors::height(count + usize::from(alone));
    (nav, doors_end.max(y + won))
}
