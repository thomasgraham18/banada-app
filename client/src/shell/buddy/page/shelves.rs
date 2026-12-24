//! Things standing on a lit shelf, their names under them; what doesn't fit
//! goes on the next shelf down. Trophies and keepsakes of every kind.

use banada_core::{buddy::Moment, village::Goal};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::Fit,
    igloo_art, mono_bold,
    sticker::{self, Sticker},
    text, text_strong,
    village_art::{self, Piece},
};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Painter, Rect, Sense};

use crate::shell::{games, Nav};

/// A picture's height, a thing's least share of the width, and the step to the
/// shelf below, in units.
const PICTURE: f32 = 176.0;
const LEAST: f32 = 112.0;
const STEP: f32 = 262.0;
/// How far under its picture a thing's words may reach before what follows has
/// to move down for them.
const WORDS: f32 = 100.0;
/// Where the line of an empty shelf made low runs.
const EMPTY_LOW: f32 = 62.0;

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
    fn paint(&self, painter: &Painter, place: Rect) {
        // The widest of them never touches the next.
        let k = (place.height() / 164.0).min(place.width() / 140.0);
        let middle = |w: f32, h: f32| {
            Rect::from_min_size(
                pos2(place.center().x - w * k / 2.0, place.bottom() - h * k),
                vec2(w * k, h * k),
            )
        };
        match self {
            Art::Trophy(word) => {
                games::room::shelf::paint_trophy(painter, middle(170.0, 164.0), word);
            }
            Art::Globe => sticker::paint_in(
                painter,
                sticker::fitted(middle(150.0, 150.0), Sticker::SnowGlobe, 1.0),
                Sticker::SnowGlobe,
                Default::default(),
            ),
            Art::Stamp => art::paint_stamp(painter, middle(130.0, 130.0)),
            Art::Year(year) => {
                let card = middle(150.0, 110.0);
                kit::paint::neon_rect(painter, card, 1.0, kit::pal::amber(), 0.4);
                painter.text(
                    card.center(),
                    egui::Align2::CENTER_CENTER,
                    year,
                    mono_bold((34.0 * k).max(8.0)),
                    kit::pal::amber(),
                );
            }
            Art::Moment(moment, dressed) => {
                igloo_art::paint_moment(painter, middle(180.0, 132.0), *moment, dressed)
            }
            Art::Goal(goal, glow) => {
                village_art::paint_fit(painter, Piece::Goal(*goal), middle(160.0, 150.0), *glow)
            }
            Art::Ledger => games::paint_ledger(painter, middle(170.0, 130.0)),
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

/// The height of `count` things on shelves `width` units wide; `low`: an
/// empty one takes less room.
pub(super) fn height(width: f32, count: usize, low: bool) -> f32 {
    if count == 0 && low {
        return EMPTY_LOW + 8.0;
    }
    PICTURE + 70.0 + (split(width, count).1 - 1) as f32 * STEP
}

/// The names are all one size: what most of them need to stay on one line.
fn name_size(each: f32) -> f32 {
    if each < 150.0 {
        18.0
    } else {
        21.0
    }
}

/// How much deeper each shelf has to be for the words under `things`: in small
/// windows letters stop shrinking before the page does, and take more lines.
pub(super) fn spill(ui: &egui::Ui, fit: Fit, width: f32, things: &[Thing]) -> f32 {
    let each = width / split(width, things.len()).0 as f32;
    let line = fit.size(17.0) * 1.3 / fit.k;
    let reach = things.iter().map(|one| {
        let name = fit.second_line(
            ui.painter(),
            text_strong,
            name_size(each),
            each - 8.0,
            &one.name,
        );
        let under = fit.second_line(ui.painter(), text, 17.0, each - 8.0, &one.under);
        56.0 + name + under + line / 2.0
    });
    (reach.fold(0.0, f32::max) - WORDS).max(0.0)
}

/// The shelves with their top at (x, y); `empty` is written on one with
/// nothing to stand on it. Returns what a click chose.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &mut egui::Ui,
    fit: Fit,
    x: f32,
    y: f32,
    width: f32,
    color: Color32,
    things: Vec<Thing>,
    empty: &str,
    low: bool,
) -> Option<Nav> {
    let painter = ui.painter().clone();
    let (per, shelves) = split(width, things.len());
    let each = width / per as f32;
    let step = STEP + spill(ui, fit, width, &things);
    let line = if things.is_empty() && low {
        EMPTY_LOW
    } else {
        PICTURE
    };
    for n in 0..shelves {
        fit.neon_line(
            &painter,
            x,
            x + width,
            y + n as f32 * step + line,
            3.0,
            color,
        );
    }
    if things.is_empty() {
        fit.words(
            &painter,
            x + width / 2.0,
            y + line - 30.0,
            Align::Center,
            text,
            19.0,
            0.0,
            kit::pal::muted(),
            width,
            empty,
        );
    }
    let size = name_size(each);
    let mut nav = None;
    for (i, thing) in things.into_iter().enumerate() {
        let (left, top) = (x + (i % per) as f32 * each, y + (i / per) as f32 * step);
        thing.art.paint(
            &painter,
            fit.rect(left + 3.0, top + PICTURE - 166.0, each - 6.0, 164.0),
        );
        let middle = left + each / 2.0;
        let more = fit.two_lines(
            &painter,
            middle,
            top + PICTURE + 30.0,
            Align::Center,
            text_strong,
            size,
            kit::pal::text(),
            each - 8.0,
            &thing.name,
        );
        fit.two_lines(
            &painter,
            middle,
            top + PICTURE + 56.0 + more,
            Align::Center,
            text,
            17.0,
            kit::pal::muted(),
            each - 8.0,
            &thing.under,
        );
        let place = fit.rect(left, top, each, PICTURE + 70.0);
        let click = thing.goes.is_some();
        let sense = if click {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(place, ui.scope_id().with(("shelf", &thing.words, i)), sense);
        let role = if click {
            egui::Role::Button
        } else {
            egui::Role::Label
        };
        response.widget_info(|| egui::WidgetInfo::labeled(role, true, &thing.words));
        let response = response.on_hover_text(thing.words.as_str());
        if click && response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            nav = thing.goes;
        }
    }
    nav
}
