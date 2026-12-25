//! Today's points: how many are left, the slots they light, and a bare
//! picture for each thing that earns them. One goes to where it is done; the
//! best one to do next is ringed.

use banada_ui::tip::Tip as _;
use banada_core::buddy::{Feat, DAY_POINTS, EXTRA_A_DAY};
use banada_ui::{
    self as kit,
    fit::{self, Fit},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, Align, CursorIcon, Rect, Sense, Shape, Stroke};

use super::{
    super::shelved_page,
    super::growth::{self, Help, Helps},
    figures, in_words, Me,
};
use crate::{
    games::save::IglooSave,
    services::{
        cuts::{cut, Cut},
        settings::BuddySave,
    },
    shell::{Nav, Page},
};

/// Every point a day can bring.
const DAY: u32 = DAY_POINTS + EXTRA_A_DAY;

/// One tile.
pub(super) struct Tile {
    /// The short name shown, and the whole of it.
    title: &'static str,
    full: &'static str,
    under: String,
    /// The small line in full.
    about: &'static str,
    sticker: Sticker,
    points: u32,
    pub done: bool,
    goes: Option<Page>,
    /// The achievement doing it would finish.
    wins: Option<Feat>,
}

impl Tile {
    pub(super) fn points(&self) -> u32 {
        self.points
    }
}

/// The points still to be had today.
pub(super) fn to_go(save: &BuddySave) -> u32 {
    EXTRA_A_DAY.saturating_sub(save.today_extra)
}

/// "Ten to go today".
pub(super) fn title(save: &BuddySave) -> String {
    match to_go(save) {
        0 => "All done today".to_owned(),
        n => format!("{} to go today", in_words(n)),
    }
}

/// What the next one of this thing would finish: one achievement short of it.
fn wins(what: Helps, save: &BuddySave, igloo: &IglooSave) -> Option<Feat> {
    let short = |feat: Feat| {
        !save.feats.contains(&feat) && growth::progress_with_visits(feat, save, igloo).is_some_and(|(have, need)| have + 1 == need)
    };
    let new = |feat: Feat| (!save.feats.contains(&feat)).then_some(feat);
    match what {
        Helps::Brought => short(Feat::ParcelService).then_some(Feat::ParcelService).or_else(|| new(Feat::Unpacked)),
        Helps::Tool => short(Feat::Handy).then_some(Feat::Handy).or_else(|| new(Feat::WeatherReport)),
        Helps::Hour => short(Feat::Marathon).then_some(Feat::Marathon),
        Helps::Visit => [Feat::OutVisiting, Feat::OpenDoor].into_iter().find(|f| short(*f)),
        Helps::TurnedUp | Helps::Pack | Helps::BuddyGame | Helps::CardHand | Helps::Slide => None,
    }
}

fn tile(help: &Help, save: &BuddySave, igloo: &IglooSave) -> Tile {
    let (title, under, full, about, sticker, goes) = match help.what {
        Helps::TurnedUp => ("Turned up", "Done", "You turned up", "Done", Sticker::IconOpen, None),
        Helps::Brought => ("Get an update", "Or a pack", "Bring in an update", "Or a new pack", Sticker::IconUpdates, Some(Page::Home)),
        Helps::Pack => ("Play a pack", "10 min", "Play a pack", "For 10 minutes", Sticker::SignMinecraft, Some(Page::Home)),
        Helps::Hour => ("Play an hour", "Any game", "Play for an hour", "Any game counts", Sticker::IconHours, Some(Page::Home)),
        Helps::BuddyGame => ("Buddy game", "3 min", "Play a buddy game", "For 3 minutes", Sticker::Holdem, Some(Page::GameNight)),
        Helps::CardHand => ("Win a hand", "Igloo 21", "Win a hand", "At Igloo 21", Sticker::Igloo21, Some(Page::Igloo21)),
        Helps::Tool => ("Use a tool", "Check, Repair", "Use a tool", "Check my PC, Repair", Sticker::IconCheck, Some(Page::CheckPc)),
        Helps::Slide => ("Slide 100 m", "Snow Run", "Slide 100 m", "In Snow Run", Sticker::SnowRun, Some(Page::SnowRun)),
        Helps::Visit => ("Go visiting", "A friend", "Go visiting", "Or get a visitor", Sticker::IconHelp, Some(Page::Home)),
    };
    let done = help.done >= help.of.max(1);
    let wins = (!done).then(|| wins(help.what, save, igloo)).flatten();
    let under = match wins {
        Some(_) => "A prize",
        None if done => "Done",
        None => under,
    };
    Tile { title, full, under: under.to_owned(), about, sticker, points: help.points, done, goes, wins }
}

pub(super) fn all(save: &BuddySave, igloo: &IglooSave) -> Vec<Tile> {
    // Not what is put away or cut.
    let can = |help: &&Help| match help.what {
        Helps::Slide => !shelved_page(Page::SnowRun),
        Helps::Tool => !cut(Cut::PcChores),
        _ => true,
    };
    growth::helps(save).iter().filter(can).map(|help| tile(help, save, igloo)).collect()
}

/// The one to do next: one that also wins something, else the most points.
/// None once the day is full.
pub(super) fn best(tiles: &[Tile], save: &BuddySave) -> Option<usize> {
    if to_go(save) == 0 {
        return None;
    }
    // The first of the equals.
    let open = tiles.iter().enumerate().rev().filter(|(_, t)| !t.done);
    open.max_by_key(|(_, t)| (t.wins.is_some(), t.points)).map(|(i, _)| i)
}

/// The script title with the count at the right, and what it is under it.
/// Units: `y` is the drawing's top of the block.
#[allow(clippy::too_many_arguments)]
pub(super) fn count(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, size: f32, me: &Me) {
    let painter = ui.painter().clone();
    let got = DAY - to_go(&me.save);
    let right = x + width;
    let of = figures(fit, &painter, right, y + 37.0, Align::Max, 44.0, kit::pal::muted(), &format!(" / {DAY}"));
    let got_at = fit.pos(0.0, 0.0).x;
    let got_right = (of.left() - got_at) / fit.k;
    let has = figures(fit, &painter, got_right, y + 37.0, Align::Max, 44.0, kit::pal::text(), &got.to_string());
    let all = of.union(has);
    let taken = (all.width() / fit.k + 30.0).max(200.0);
    fit.title(&painter, x + 6.0, y + size / 2.0 - 4.0, Align::Min, size, width - taken, &title(&me.save));
    let response = ui.interact(all, ui.scope_id().with("day-count"), Sense::hover());
    let words = format!("{got} of {DAY} points today");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
    let name = &me.save.name;
    response.tip(format!(
        "Each thing counts once a day, and doing things adds up to {EXTRA_A_DAY} points a day. Miss a day and nothing is lost: {name} never shrinks and has no streaks to lose."
    ));
}

/// The day as a long slot for turning up and ten short ones, lit by points;
/// those the best tile would light are marked.
#[allow(clippy::too_many_arguments)]
pub(super) fn slots(fit: Fit, painter: &egui::Painter, x: f32, y: f32, width: f32, tall: f32, save: &BuddySave, next: u32) {
    const FIRST: f32 = 180.0;
    let mint = kit::pal::mint();
    let round = fit.len(tall / 2.0);
    let lit = |rect: Rect| {
        fit::soft(painter, rect, round, mint.gamma_multiply(0.65 * kit::look().glow), fit.len(16.0), false);
        painter.rect_filled(rect, round, mint);
    };
    lit(fit.rect(x, y, FIRST, tall));
    let each = (width - FIRST - 10.0) / EXTRA_A_DAY as f32;
    for i in 0..EXTRA_A_DAY {
        let rect = fit.rect(x + FIRST + 10.0 + i as f32 * each, y, each - 10.0, tall);
        if i < save.today_extra {
            lit(rect);
            continue;
        }
        let soon = i < save.today_extra + next;
        let color = if soon { mint } else { kit::look().line };
        dashed(painter, rect, round, Stroke::new(fit.len(1.5).max(1.0), color));
    }
}

/// A dashed outline with round ends.
fn dashed(painter: &egui::Painter, rect: Rect, radius: f32, stroke: Stroke) {
    let r = radius.min(rect.height() / 2.0).min(rect.width() / 2.0);
    let quarter = std::f32::consts::FRAC_PI_2;
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), 3.0),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 1.0),
        (pos2(rect.left() + r, rect.top() + r), 2.0),
    ];
    let mut points: Vec<_> = corners.iter().flat_map(|&(c, from)| (0..=6).map(move |i| c + egui::Vec2::angled((from + i as f32 / 6.0) * quarter) * r)).collect();
    points.push(points[0]);
    painter.extend(Shape::dashed_line(&points, stroke, 4.0, 3.0));
}

/// A tile's picture and its two lines of words, in units.
const PICTURE: f32 = 92.0;
/// The picture where the tiles take two rows.
const PICTURE_LOW: f32 = 80.0;
const NAME: f32 = 24.0;
/// How much smaller the names may be written to stay on one line.
const NAME_LEAST: f32 = 0.88;
const UNDER: f32 = 21.0;
/// The least a tile is wide for all of them to stand in one row.
const LEAST: f32 = 112.0;
/// What their words keep clear of the ring, and the room they have at the
/// least: the longest word in one piece.
const INSET: f32 = 28.0;
const WORD: f32 = 98.0;
/// Where the picture begins: under the figure at the top right, also while it
/// is lifted.
const TOP: f32 = 36.0;
/// The room between tiles.
pub(super) const GAP: f32 = 6.0;

/// How many stand in a row `width` units wide: all of them, else four (two on
/// a very narrow page).
pub(super) fn per_row(width: f32, count: usize) -> usize {
    let each = (width - GAP * count.saturating_sub(1) as f32) / count.max(1) as f32;
    match () {
        _ if each >= LEAST => count.max(1),
        _ if width >= 4.0 * LEAST => 4,
        _ => 2,
    }
}

/// What all tiles on the page have in common, in units.
#[derive(Clone, Copy)]
pub(super) struct Common {
    picture: f32,
    /// How large the names are written.
    name: f32,
    /// How wide the words may be.
    room: f32,
    pub tall: f32,
}

/// The tiles, each `width` wide, in one row or more: all as tall as the one
/// with most words, and every name in the same size.
pub(super) fn common(ui: &egui::Ui, fit: Fit, width: f32, one_row: bool, tiles: &[Tile]) -> Common {
    let room = (width - INSET).max(WORD);
    let picture = if one_row { PICTURE } else { PICTURE_LOW };
    let second = |font: fn(f32) -> egui::FontId, size: f32, words: &str| fit.second_line(ui.painter(), font, size, room, words);
    let one_line = |size: f32| tiles.iter().all(|one| second(text_strong, size, one.title) == 0.0);
    let name = if one_line(NAME * NAME_LEAST) && !one_line(NAME) { NAME * NAME_LEAST } else { NAME };
    let words = tiles.iter().map(|one| second(text_strong, name, one.title) + second(text, UNDER, &one.under));
    Common { picture, name, room, tall: TOP + picture + 78.0 + words.fold(0.0, f32::max) }
}

/// One bare tile in `rect` (units): picture, name, a small line, and what it
/// brings at the top right. Returns where it goes when clicked.
pub(super) fn paint(ui: &mut egui::Ui, fit: Fit, rect: Rect, one: &Tile, all: Common, best: bool) -> Option<Nav> {
    let (x, y, w, h) = (rect.left(), rect.top(), rect.width(), rect.height());
    let at = fit.rect(x, y, w, h);
    let goes = one.goes.filter(|_| !one.done);
    let sense = if goes.is_some() { Sense::click() } else { Sense::hover() };
    let response = ui.interact(at, ui.scope_id().with(("help", one.title)), sense);
    let wins = one.wins.map(|feat| format!("Wins {}", feat.label()));
    let about = match &wins {
        _ if one.done => "Done".to_owned(),
        Some(wins) => format!("{}, {wins}", one.about),
        None => one.about.to_owned(),
    };
    let said = format!("{}: {about}, +{}", one.full, one.points);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, goes.is_some(), &said));
    let painter = ui.painter().clone();
    let mint = kit::pal::mint();
    if best {
        fit.card(&painter, at, 20.0, 2.5, mint, 0.7);
    }
    let over = goes.is_some() && response.hovered();
    let alpha = if one.done { 0.45 } else { 1.0 };
    let lift = if over { 4.0 } else { 0.0 };
    let picture = fit.rect(x + 4.0, y + TOP - lift, w - 8.0, all.picture);
    let pose = kit::sprite::Pose { alpha, ..Default::default() };
    sticker::paint_in(&painter, sticker::fitted(picture, one.sticker, 0.5), one.sticker, pose);
    let name = if over { kit::accent() } else { kit::pal::text().gamma_multiply(alpha) };
    let under = if one.done { mint } else { kit::pal::muted() };
    let middle = x + w / 2.0;
    let first = y + TOP + all.picture + 21.0;
    let more = fit.two_lines(&painter, middle, first, Align::Center, text_strong, all.name, name, all.room, one.title);
    fit.two_lines(&painter, middle, first + 30.0 + more, Align::Center, text, UNDER, under, all.room, &one.under);
    figures(fit, &painter, x + w - 16.0, y + 23.0, Align::Max, 21.0, mint.gamma_multiply(alpha), &format!("+{}", one.points));
    let go = goes.filter(|_| response.clicked()).map(Nav::Go);
    let response = match wins {
        Some(wins) => response.tip(wins),
        None => response,
    };
    if goes.is_some() {
        response.on_hover_cursor(CursorIcon::PointingHand);
    }
    go
}
