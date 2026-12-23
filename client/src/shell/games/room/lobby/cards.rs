//! The two ways further in, as cards: the boards with this month's top three on
//! a podium, and Thaw & Order with its newest ruling. A card is one button.

use banada_ui::{self as kit, buddy::Dressed, fit::Fit, mono_bold, script, text, text_strong};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Painter, Sense, Stroke, StrokeKind};

use super::{games::Picture, stand_buddy};

pub enum Open {
    Boards,
    Rulings,
}

pub struct Boards {
    /// First, second and third this month.
    pub podium: Vec<Dressed>,
    /// Where things stand, in a sentence.
    pub line: String,
}

pub struct Thaw {
    pub line: String,
    /// The newest ruling's game.
    pub game: Option<(Picture, Color32)>,
    /// Who it was done to, and by whom.
    pub about: Option<Dressed>,
    pub by: Option<Dressed>,
}

/// Where the cards go, in units of `fit`: two beside each other on a wide page
/// with their art on top, else two rows with the art at the left.
pub struct Place {
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub columns: bool,
}

/// The least a card may be.
pub const LEAST_COLUMN: f32 = 330.0;
pub const LEAST_ROW: f32 = 150.0;
const GAP: f32 = 20.0;

pub fn show(ui: &mut egui::Ui, fit: Fit, place: &Place, boards: &Boards, thaw: &Thaw) -> Option<Open> {
    let Place { y, width, height, columns } = *place;
    let (first, second) = if columns {
        let wide = (width - GAP) / 2.0;
        ([0.0, y, wide, height], [wide + GAP, y, wide, height])
    } else {
        let tall = (height - GAP) / 2.0;
        ([0.0, y, width, tall], [0.0, y + tall + GAP, width, tall])
    };
    let mut open = None;
    if card(ui, fit, first, "Boards") {
        open = Some(Open::Boards);
    }
    if card(ui, fit, second, "Thaw & Order") {
        open = Some(Open::Rulings);
    }
    let painter = ui.painter();
    for ([x, y, w, h], podium_card) in [(first, true), (second, false)] {
        // A tall card is laid out upright, whichever way the two stand.
        let upright = columns || h > 0.7 * w;
        // The art is drawn on a board of its own, scaled to the card.
        // A row's art: taller cards draw it larger, while the words keep room.
        let row = ((h - 20.0) / 205.0).min((w - 284.0) / 260.0).min(1.5);
        let (art, ground) = if upright {
            // 370 wide, its ground line `room` under its top. The words keep
            // their place under the line, however small a low card's art is.
            let words = (150.0 * w / 370.0).max(140.0);
            let k = (w / 370.0).min((h - words) / 290.0);
            let room = ((h - words) / k).min(350.0);
            let art = Fit::new(fit.pos(x + (w - 370.0 * k) / 2.0, y + h - words - room * k), fit.k * k);
            (art, room)
        } else {
            // The art is 205 tall and its line 260 wide.
            (Fit::new(fit.pos(x + 18.0, y + (h - 205.0 * row) / 2.0), fit.k * row), 200.0)
        };
        if podium_card {
            podium(painter, art, ground, upright, &boards.podium);
        } else {
            versus(painter, art, ground, upright, thaw);
        }
        let color = if podium_card { kit::pal::amber() } else { kit::pal::violet() };
        let (left, span) = if upright { (12.0, 346.0) } else { (0.0, 260.0) };
        art.neon_line(painter, left, left + span, ground, 2.5, color);
        let (name, words) = if podium_card { ("Boards", &boards.line) } else { ("Thaw & Order", &thaw.line) };
        let (left, top, wide) = if upright {
            let under = 112.0 * (w / 370.0).clamp(0.9, 1.0);
            (x + 20.0, y + h - under, w - 30.0)
        } else {
            (x + 36.0 + 260.0 * row, f32::NAN, w - 260.0 * row - 54.0)
        };
        let size = if upright { 18.0 } else { 17.5 };
        let mut job = kit::spaced_job(words, fit.font(text, size), kit::pal::muted(), 0.0);
        job.wrap.max_width = fit.len(wide);
        job.wrap.max_rows = 4;
        let galley = painter.layout_job(job);
        let tall = 34.0 + galley.size().y / fit.k;
        let top = if top.is_nan() { y + (h - tall) / 2.0 } else { top };
        fit.words(painter, left, top + 14.0, Align::Min, text_strong, if upright { 24.0 } else { 23.0 }, 0.0, kit::pal::text(), wide, name);
        painter.galley(fit.pos(left, top + 32.0), galley, kit::pal::muted());
    }
    open
}

/// The card's outline and its click. True: pressed.
fn card(ui: &mut egui::Ui, fit: Fit, [x, y, w, h]: [f32; 4], name: &str) -> bool {
    let rect = fit.rect(x, y, w, h);
    let response = ui.interact(rect, ui.scope_id().with(("room-card", name)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let line = if response.hovered() { kit::accent() } else { kit::look().line };
    ui.painter().rect_stroke(rect, fit.len(20.0), Stroke::new(fit.len(1.5).max(1.0), line), StrokeKind::Inside);
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Third, first and second on their blocks, standing on the line at `ground`.
fn podium(painter: &Painter, fit: Fit, ground: f32, columns: bool, who: &[Dressed]) {
    // (place, left, buddy's width, block's height)
    let blocks = if columns { [(3, 22.0, 96.0, 58.0), (1, 118.0, 134.0, 150.0), (2, 246.0, 104.0, 96.0)] } else { [(3, 0.0, 78.0, 44.0), (1, 84.0, 96.0, 104.0), (2, 178.0, 80.0, 70.0)] };
    let (block, number) = if columns { (108.0, 30.0) } else { (80.0, 25.0) };
    for (place, left, wide, tall) in blocks {
        let color = [kit::pal::amber(), kit::accent(), kit::pal::coral()][place - 1];
        let x = left + wide / 2.0 - block / 2.0;
        let outline = fit.rect(x, ground - tall, block, tall);
        let line = Stroke::new(fit.len(2.0).max(1.0), color);
        painter.with_clip_rect(outline.intersect(painter.clip_rect())).rect_stroke(outline.expand2(vec2(0.0, fit.len(4.0))).translate(vec2(0.0, fit.len(4.0))), fit.len(10.0), line, StrokeKind::Inside);
        fit.text(painter, x + block / 2.0, ground - tall + 12.0 + number / 2.0, Align::Center, mono_bold, number, color, &place.to_string());
        if let Some(d) = who.get(place - 1) {
            stand_buddy(painter, d, fit.pos(left + wide / 2.0, ground - tall), fit.len(wide), false);
        }
    }
}

/// The two in the newest case, facing each other under the game.
fn versus(painter: &Painter, fit: Fit, ground: f32, columns: bool, thaw: &Thaw) {
    let (first, second, mark, size) = if columns { ((97.0, 166.0), (278.0, 156.0), 190.0, 44.0) } else { ((63.0, 126.0), (201.0, 118.0), 132.0, 38.0) };
    if columns && ground > 300.0 {
        if let Some((picture, color)) = thaw.game {
            picture(painter, fit.rect(125.0, ground - 310.0, 120.0, 120.0), color);
        }
    }
    match (&thaw.about, &thaw.by) {
        (Some(about), Some(by)) => {
            stand_buddy(painter, about, fit.pos(first.0, ground), fit.len(first.1), true);
            stand_buddy(painter, by, fit.pos(second.0, ground), fit.len(second.1), false);
            let galley = painter.layout_no_wrap("v.".to_owned(), fit.font(script, size), kit::pal::warm_white());
            let middle = ground - if columns { 114.0 - size / 2.0 } else { 92.0 - size / 2.0 };
            let at = fit.pos(mark, middle) - galley.size() / 2.0;
            kit::paint::glow_galley(painter, at, &galley, kit::pal::coral_glow());
            painter.galley(at, galley, kit::pal::warm_white());
        }
        (Some(one), None) | (None, Some(one)) => {
            let middle = if columns { 185.0 } else { 130.0 };
            stand_buddy(painter, one, pos2(fit.pos(middle, 0.0).x, fit.pos(0.0, ground).y), fit.len(first.1), false);
        }
        (None, None) => {}
    }
}
