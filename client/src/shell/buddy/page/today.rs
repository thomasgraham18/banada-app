//! The Today tab. Full: what is behind it on the left, its card standing on
//! the line, today and the walk ahead on the right. Small: the card lying
//! down, and the rest under it.

use banada_ui::{
    self as kit,
    fit::{Arrangement, Fit, Sheet},
};
use eframe::egui::{self, pos2, vec2, Rect};

use super::{
    super::{lineup::You, profile, *},
    card, doors, link, nearly, tiles, walk, won, Me, TABS_Y,
};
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
    let (wide, gap) = (
        sheet.wide([540.0, 640.0, 740.0]),
        sheet.wide([30.0, 48.0, 90.0]),
    );
    let card = left + gap;
    let right = card + wide + gap;
    let (top, bottom) = (TABS_Y, size.y - 26.0);
    let extra = (bottom - top - CARD_AS_DRAWN).max(0.0);
    Columns {
        left,
        card: (card, wide),
        right: (right, size.x - right),
        top,
        bottom,
        ground: top + LINE + extra * 0.62,
        extra,
    }
}

/// Returns what was chosen and how far down the page reaches, in units.
pub(super) fn show(
    buddy: &mut BuddyUi,
    ui: &mut egui::Ui,
    sheet: &Sheet,
    me: &Me,
    settings: &mut SettingsStore,
    you: Option<&You>,
) -> (Option<Nav>, f32) {
    match sheet.arrangement {
        Arrangement::Full => full(buddy, ui, sheet, me, settings, you),
        Arrangement::Small => small(buddy, ui, sheet, me, settings, you),
    }
}

/// What the guestbook needs to know of the settings.
fn door_flags(me: &Me, settings: &Settings) -> (bool, bool) {
    (
        settings.appear_offline,
        me.friends.others().is_empty() && settings.skip_usage_id,
    )
}

fn full(
    buddy: &mut BuddyUi,
    ui: &mut egui::Ui,
    sheet: &Sheet,
    me: &Me,
    settings: &mut SettingsStore,
    you: Option<&You>,
) -> (Option<Nav>, f32) {
    let fit = sheet.fit;
    let at = columns(sheet);
    let Columns {
        left,
        card: (card_x, card_w),
        right: (x, wide),
        top,
        bottom,
        ground,
        extra,
    } = at;
    let painter = ui.painter().clone();
    let width = sheet.size.x;
    let past_card = card_x + card_w;
    // The line: lit behind it, waiting ahead.
    fit.neon_line(&painter, -sheet.beside, card_x, ground, 3.0, kit::accent());
    painter.rect_filled(
        fit.rect(past_card, ground, width - past_card + sheet.beside, 3.0),
        0.0,
        kit::look().line,
    );
    fit.neon_line(
        &painter,
        past_card - 4.0,
        past_card + 26.0,
        ground,
        3.0,
        kit::accent(),
    );

    won::show(
        ui,
        fit,
        0.0,
        top + 92.0,
        left,
        &me.save,
        &buddy.talk.holds,
        false,
    );
    // Older ages grow with a taller window.
    let grown = 1.0 + (extra / 1100.0).min(0.4);
    let oldest = 240.0;
    walk::behind(ui, fit, 0.0, left, ground, oldest * grown, me);

    let (hidden, alone) = door_flags(me, settings.get());
    let tall = bottom - ground - 138.0;
    let count = doors::rows(tall);
    let row = (tall - 34.0) / count as f32;
    let mut all = buddy.all_guests;
    let mut nav = doors::show(
        ui,
        fit,
        0.0,
        ground + 138.0,
        left,
        row,
        count,
        me,
        hidden,
        alone,
        &mut all,
    );
    buddy.all_guests = all;

    let rect = Rect::from_min_size(pos2(card_x, top), vec2(card_w, bottom - top));
    nav = card::show(
        buddy,
        ui,
        fit,
        rect,
        profile::Shape::Standing,
        me,
        settings,
        you,
    )
    .or(nav);

    // Today.
    let size = 72.0;
    let note = "Miss a day and nothing is lost.";
    tiles::count(ui, fit, x, top - 4.0, wide, size, note, me);
    let all = tiles::all(&me.save, me.igloo);
    let best = tiles::best(&all, &me.save);
    let next = best.map_or(0, |i| all[i].points());
    tiles::slots(fit, &painter, x, top + 118.0, wide, 22.0, &me.save, next);
    let grow = (extra * 0.16).min(70.0);
    let each = (wide - 60.0) / 4.0;
    // Narrow ones are taller: their words may take two lines.
    let (tall, gap) = (if each < 190.0 { 146.0 } else { 122.0 } + grow, 16.0);
    for (i, one) in all.iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(
                x + (i % 4) as f32 * (each + 20.0),
                top + 162.0 + (i / 4) as f32 * (tall + gap),
            ),
            vec2(each, tall),
        );
        nav = tiles::paint(ui, fit, rect, one, best == Some(i)).or(nav);
    }

    // The walk ahead.
    let tiles_end = top + 162.0 + 2.0 * tall + gap;
    let elder = (262.0 * grown).min(ground - tiles_end - 12.0);
    let title = ground - 228.0;
    walk::title(ui, fit, x, title.max(tiles_end + 44.0), me);
    let ahead = walk::Ahead {
        from: past_card,
        to: width,
        ground,
        tall: elder,
    };
    walk::ahead(buddy, ui, fit, ahead, me, settings);

    // Nearly yours fills the rest.
    let near = nearly::all(
        &me.save,
        me.igloo,
        me.dressed.buddy.species,
        me.opened.has(Page::Levels),
    );
    let y = ground + 138.0;
    super::heading(ui, fit, x, y + 10.0, kit::accent(), "Nearly yours");
    let cards = 3;
    let each = (wide - 20.0 * (cards - 1) as f32) / cards as f32;
    let more = nearly::second_line(ui, fit, each, &near[..near.len().min(cards)]);
    for (i, one) in near.iter().take(cards).enumerate() {
        let rect = Rect::from_min_size(
            pos2(x + i as f32 * (each + 20.0), y + 38.0),
            vec2(each, bottom - y - 38.0),
        );
        nearly::paint(ui, fit, rect, i, one, more);
    }
    if near.is_empty() {
        nearly::nothing(ui, fit, x, y + 38.0, wide);
    }
    (nav, bottom)
}

/// The small arrangement's heights, in units.
const LYING_Y: f32 = 148.0;
const LYING_TALL: f32 = 390.0;
const TITLE_Y: f32 = 556.0;
const SLOTS_Y: f32 = 622.0;
const TILES_Y: f32 = 658.0;
/// A tile and the step to the next row.
const TILE_TALL: f32 = 102.0;
const TILE_STEP: f32 = 116.0;
/// Under this width there are two columns, else four.
const TWO_COLUMNS: f32 = 1200.0;

/// The walk on a small page: its ages, a mark for today, and what is ahead,
/// on one line where there is room and on two where there is not. Returns
/// where the page goes on.
fn small_walk(
    buddy: &mut BuddyUi,
    ui: &mut egui::Ui,
    fit: Fit,
    y: f32,
    width: f32,
    me: &Me,
    settings: &mut SettingsStore,
) -> f32 {
    let painter = ui.painter().clone();
    walk::title(ui, fit, 0.0, y + 10.0, me);
    let first = y + 300.0;
    let one_line = width >= TWO_COLUMNS;
    let split = if one_line { width * 0.36 } else { width };
    let (from, ground) = if one_line {
        (split, first)
    } else {
        (0.0, first + 340.0)
    };
    fit.neon_line(&painter, 0.0, split, first, 3.0, kit::accent());
    painter.rect_filled(
        fit.rect(from, ground, width - from, 3.0),
        0.0,
        kit::look().line,
    );
    let ages = if one_line { split - 20.0 } else { width };
    walk::behind(ui, fit, 0.0, ages, first, 220.0, me);
    let ahead = walk::Ahead {
        from,
        to: width,
        ground,
        tall: 230.0,
    };
    walk::ahead(buddy, ui, fit, ahead, me, settings);
    ground + 110.0
}

fn small(
    buddy: &mut BuddyUi,
    ui: &mut egui::Ui,
    sheet: &Sheet,
    me: &Me,
    settings: &mut SettingsStore,
    you: Option<&You>,
) -> (Option<Nav>, f32) {
    let fit = sheet.fit;
    let width = sheet.size.x;
    let painter = ui.painter().clone();
    // The card lying down has no Rename of its own: it goes beside the tabs.
    let rect = Rect::from_min_size(pos2(0.0, LYING_Y), vec2(width, LYING_TALL));
    let mut nav = card::show(
        buddy,
        ui,
        fit,
        rect,
        profile::Shape::LyingDown,
        me,
        settings,
        you,
    );
    if link(ui, fit, width, 104.0, kit::accent(), "Rename") {
        buddy.open_rename(&me.save.name);
        ui.ctx().request_repaint();
    }

    tiles::count(ui, fit, -2.0, TITLE_Y - 4.0, width + 2.0, 54.0, "", me);
    let mut all = tiles::all(&me.save, me.igloo);
    // What is left to do comes first where not all is in sight.
    all.sort_by_key(|t| t.done);
    let best = tiles::best(&all, &me.save);
    let next = best.map_or(0, |i| all[i].points());
    tiles::slots(fit, &painter, 0.0, SLOTS_Y, width, 18.0, &me.save, next);
    let columns = if width < TWO_COLUMNS { 2 } else { 4 };
    let each = (width - 16.0 * (columns - 1) as f32) / columns as f32;
    for (i, one) in all.iter().enumerate() {
        let at = pos2(
            (i % columns) as f32 * (each + 16.0),
            TILES_Y + (i / columns) as f32 * TILE_STEP,
        );
        nav = tiles::paint(
            ui,
            fit,
            Rect::from_min_size(at, vec2(each, TILE_TALL)),
            one,
            best == Some(i),
        )
        .or(nav);
    }
    let mut y = TILES_Y + all.len().div_ceil(columns) as f32 * TILE_STEP + 26.0;

    y += won::show(ui, fit, 0.0, y, width, &me.save, &buddy.talk.holds, true) + 40.0;

    y = small_walk(buddy, ui, fit, y, width, me, settings);

    let near = nearly::all(
        &me.save,
        me.igloo,
        me.dressed.buddy.species,
        me.opened.has(Page::Levels),
    );
    super::heading(ui, fit, 0.0, y + 10.0, kit::accent(), "Nearly yours");
    y += 38.0;
    let cards = columns;
    let each = (width - 20.0 * (cards - 1) as f32) / cards as f32;
    const CARD_TALL: f32 = 330.0;
    for (i, one) in near.iter().take(4).enumerate() {
        let at = pos2(
            (i % cards) as f32 * (each + 20.0),
            y + (i / cards) as f32 * (CARD_TALL + 20.0),
        );
        nearly::paint(
            ui,
            fit,
            Rect::from_min_size(at, vec2(each, CARD_TALL)),
            i,
            one,
            0.0,
        );
    }
    if near.is_empty() {
        nearly::nothing(ui, fit, 0.0, y, width);
        y += 60.0;
    } else {
        y += near.len().min(4).div_ceil(cards) as f32 * (CARD_TALL + 20.0) + 20.0;
    }

    let (hidden, alone) = door_flags(me, settings.get());
    let count = 3;
    let row = 116.0;
    let mut open = buddy.all_guests;
    nav = doors::show(
        ui, fit, 0.0, y, width, row, count, me, hidden, alone, &mut open,
    )
    .or(nav);
    buddy.all_guests = open;
    (nav, y + doors::height(count + usize::from(alone)))
}
