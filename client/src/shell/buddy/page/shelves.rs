//! Things standing on a lit shelf, their names under them; what doesn't fit
//! goes on the next shelf down. Trophies and keepsakes of every kind.

use banada_ui::tip::Tip as _;
use banada_core::{buddy::Moment, village::Goal};
use banada_ui::{
    self as kit,
    buddy::Dressed,
    fit::Fit,
    igloo_art,
    sticker::{self, Sticker},
    mono_bold, text, text_strong,
    village_art::{self, Piece},
};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Painter, Rect, Sense};

use crate::shell::{games, Nav};

/// A thing's least share of the width, and the gap to the shelf below, in units.
pub(super) const LEAST: f32 = 104.0;
const BETWEEN: f32 = 20.0;
/// How tall a shelf with nothing on it is: just its words.
const EMPTY: f32 = 70.0;
/// The first line of a thing's name and of what is under it, below the shelf's line.
const NAME: f32 = 30.0;
const UNDER: f32 = 26.0;
/// The sizes of those words.
const NAME_SIZE: f32 = 21.0;
const UNDER_SIZE: f32 = 19.0;
/// The one year whose card has its number on it.
const DRAWN_YEAR: u16 = 2026;

/// What a thing on a shelf is drawn as.
pub(super) enum Art {
    /// A trophy, by its word.
    Trophy(String),
    Globe,
    /// The "Founding friend" stamp.
    Stamp,
    /// A year's card.
    Year(u16),
    Moment(Moment, Dressed),
    Goal(Goal, Color32),
    Ledger,
}

impl Art {
    /// Standing on the bottom of `place`.
    fn paint(&self, painter: &Painter, place: Rect) {
        let block = |what: Sticker| sticker::paint_in(painter, sticker::fitted(place, what, 1.0), what, Default::default());
        // The widest of the rest never touches the next.
        let k = (place.height() / 150.0).min(place.width() / 140.0);
        let middle = |w: f32, h: f32| Rect::from_min_size(pos2(place.center().x - w * k / 2.0, place.bottom() - h * k), vec2(w * k, h * k));
        match self {
            Art::Trophy(word) => {
                games::room::shelf::paint_shelved(painter, place, word);
            }
            Art::Globe => block(Sticker::KeepGlobe),
            Art::Stamp => block(Sticker::KeepFounding),
            Art::Year(DRAWN_YEAR) => block(Sticker::KeepYear),
            Art::Year(year) => {
                let card = middle(130.0, 110.0);
                kit::paint::neon_rect(painter, card, 1.0, kit::pal::amber(), 0.4);
                painter.text(card.center(), egui::Align2::CENTER_CENTER, year, mono_bold((34.0 * k).max(8.0)), kit::pal::amber());
            }
            Art::Moment(moment, dressed) => igloo_art::paint_moment(painter, place, *moment, dressed),
            Art::Goal(goal, glow) => village_art::paint_fit(painter, Piece::Goal(*goal), middle(150.0, 140.0), *glow),
            Art::Ledger => block(Sticker::KeepLedger),
        }
    }
}

/// One thing on a shelf.
pub(super) struct Thing {
    pub art: Art,
    pub name: String,
    pub under: String,
    /// Its accessible name, and what the pointer says.
    pub words: String,
    /// What a click on it does.
    pub goes: Option<Nav>,
}

/// How many stand on one shelf `width` units wide, and how many shelves
/// `count` things take.
pub(super) fn split(width: f32, count: usize) -> (usize, usize) {
    let fit = ((width / LEAST) as usize).max(1);
    (fit.min(count.max(1)), count.max(1).div_ceil(fit))
}

/// How big the names on shelves with `each` units a thing are: all alike, and
/// so small that no word of them has to break and none takes a third line.
pub(super) fn name_size(ui: &egui::Ui, fit: Fit, each: f32, things: &[Thing]) -> f32 {
    let wide = |word: &str| ui.painter().layout_no_wrap(word.to_owned(), fit.font(text_strong, NAME_SIZE), Color32::WHITE).size().x / fit.k;
    let widest = things.iter().flat_map(|one| one.name.split(' ')).map(wide).fold(1.0, f32::max);
    let mut size = NAME_SIZE * ((each - 10.0) / widest).clamp(0.7, 1.0);
    let three = |size: f32| things.iter().any(|one| fit.second_line(ui.painter(), text_strong, size, each - 8.0, &one.name) > size * 1.9);
    while size > NAME_SIZE * 0.75 && three(size) {
        size -= 0.5;
    }
    size
}

/// Is `width` too narrow for them: a second shelf, or lines under them that
/// keep breaking?
pub(super) fn crowded(ui: &egui::Ui, fit: Fit, width: f32, things: &[Thing]) -> bool {
    let (per, shelves) = split(width, things.len());
    let breaks = |one: &&Thing| fit.second_line(ui.painter(), text, UNDER_SIZE, width / per as f32 - 8.0, &one.under) > 0.0;
    shelves > 1 || things.iter().filter(breaks).count() > 1
}

/// How far under its line the words on a shelf reach.
pub(super) fn words(ui: &egui::Ui, fit: Fit, width: f32, things: &[Thing]) -> f32 {
    let each = width / split(width, things.len()).0 as f32;
    let size = name_size(ui, fit, each, things);
    let reach = things.iter().map(|one| {
        let name = fit.second_line(ui.painter(), text_strong, size, each - 8.0, &one.name);
        let under = fit.second_line(ui.painter(), text, UNDER_SIZE, each - 8.0, &one.under);
        NAME + UNDER + name + under + 14.0
    });
    reach.fold(0.0, f32::max)
}

/// The height of `count` things on shelves `width` units wide, with pictures
/// `picture` tall and `words` under each line.
pub(super) fn height(width: f32, count: usize, picture: f32, words: f32) -> f32 {
    if count == 0 {
        return EMPTY;
    }
    let shelves = split(width, count).1;
    shelves as f32 * (picture + words) + (shelves - 1) as f32 * BETWEEN
}

/// The shelves with their top at (x, y), the pictures `picture` units tall;
/// `empty` is written where there is nothing to stand on one. Returns what a
/// click chose.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, picture: f32, color: Color32, things: Vec<Thing>, empty: &str) -> Option<Nav> {
    let painter = ui.painter().clone();
    if things.is_empty() {
        fit.words(&painter, x, y + 24.0, Align::Min, text, 20.0, 0.0, kit::pal::muted(), width, empty);
        return None;
    }
    let (per, shelves) = split(width, things.len());
    let each = width / per as f32;
    let step = picture + words(ui, fit, width, &things) + BETWEEN;
    let size = name_size(ui, fit, each, &things);
    for n in 0..shelves {
        fit.neon_line(&painter, x, x + width, y + n as f32 * step + picture, 3.0, color);
    }
    let mut nav = None;
    for (i, thing) in things.into_iter().enumerate() {
        let (left, top) = (x + (i % per) as f32 * each, y + (i / per) as f32 * step);
        let place = fit.rect(left, top, each, step - BETWEEN);
        let click = thing.goes.is_some();
        let sense = if click { Sense::click() } else { Sense::hover() };
        let response = ui.interact(place, ui.scope_id().with(("shelf", &thing.words, i)), sense);
        let over = click && response.hovered();
        let lift = if over { 6.0 } else { 0.0 };
        thing.art.paint(&painter, fit.rect(left + 3.0, top + 2.0 - lift, each - 6.0, picture));
        let middle = left + each / 2.0;
        let name = if over { kit::accent() } else { kit::pal::text() };
        let more = fit.two_lines(&painter, middle, top + picture + NAME, Align::Center, text_strong, size, name, each - 8.0, &thing.name);
        fit.two_lines(&painter, middle, top + picture + NAME + UNDER + more, Align::Center, text, UNDER_SIZE, kit::pal::muted(), each - 8.0, &thing.under);
        let role = if click { egui::Role::Button } else { egui::Role::Label };
        response.widget_info(|| egui::WidgetInfo::labeled(role, true, &thing.words));
        let response = response.tip(thing.words.as_str());
        if click && response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            nav = thing.goes;
        }
    }
    nav
}
