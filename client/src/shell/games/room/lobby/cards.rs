//! The two ways further in, as cards: the boards with this month's top three on
//! a podium, and Thaw & Order with its newest ruling. A card is one button.

use banada_ui::{
    self as kit, buddy::Dressed, fit::Fit, igloo_art, mono_bold, script, text, text_strong,
};
use eframe::egui::{self, vec2, Align, CursorIcon, Painter, Sense, Stroke, StrokeKind};

use super::stand_buddy;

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
    /// Who it was done to, and by whom.
    pub about: Option<Dressed>,
    pub by: Option<Dressed>,
}

/// Where the two cards go, in units of `fit`: one over the other, the art at
/// the left.
pub struct Place {
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The least a card is tall, and what is between two.
pub const LEAST_ROW: f32 = 140.0;
pub const GAP: f32 = 20.0;
/// The art's board.
const ART: egui::Vec2 = vec2(260.0, 205.0);

/// The most a card `width` wide is tall: what its picture can fill.
pub fn most_row(width: f32) -> f32 {
    ((width - 220.0) / ART.x * ART.y + 20.0).clamp(200.0, 320.0)
}

pub fn show(
    ui: &mut egui::Ui,
    fit: Fit,
    place: &Place,
    boards: &Boards,
    thaw: &Thaw,
) -> Option<Open> {
    let Place {
        y,
        width: w,
        height,
    } = *place;
    let h = (height - GAP) / 2.0;
    let (first, second) = (y, y + h + GAP);
    let mut open = None;
    if card(ui, fit, [0.0, first, w, h], "Boards") {
        open = Some(Open::Boards);
    }
    if card(ui, fit, [0.0, second, w, h], "Thaw & Order") {
        open = Some(Open::Rulings);
    }
    let painter = ui.painter();
    // The words keep room beside the art.
    let k = ((h - 20.0) / ART.y).min((w - 220.0) / ART.x).max(0.4);
    let ground = 192.0;
    for (y, name, line, color) in [
        (first, "Boards", &boards.line, kit::pal::amber()),
        (second, "Thaw & Order", &thaw.line, kit::pal::violet()),
    ] {
        let art = Fit::new(fit.pos(18.0, y + (h - ART.y * k) / 2.0), fit.k * k);
        if y == first {
            podium(painter, art, ground, &boards.podium);
        } else {
            versus(painter, art, ground, thaw);
        }
        art.neon_line(painter, 0.0, ART.x, ground, 2.5, color);
        let left = 18.0 + ART.x * k + 20.0;
        let wide = w - left - 16.0;
        let mut job = kit::spaced_job(line, fit.font(text, 17.5), kit::pal::muted(), 0.0);
        job.wrap.max_width = fit.len(wide);
        job.wrap.max_rows = 4;
        let galley = painter.layout_job(job);
        let top = y + (h - 34.0 - galley.size().y / fit.k) / 2.0;
        fit.words(
            painter,
            left,
            top + 14.0,
            Align::Min,
            text_strong,
            23.0,
            0.0,
            kit::pal::text(),
            wide,
            name,
        );
        painter.galley(fit.pos(left, top + 32.0), galley, kit::pal::muted());
    }
    open
}

/// The card's outline and its click. True: pressed.
fn card(ui: &mut egui::Ui, fit: Fit, [x, y, w, h]: [f32; 4], name: &str) -> bool {
    let rect = fit.rect(x, y, w, h);
    let response = ui.interact(
        rect,
        ui.scope_id().with(("room-card", name)),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let line = if response.hovered() {
        kit::accent()
    } else {
        kit::look().line
    };
    ui.painter().rect_stroke(
        rect,
        fit.len(20.0),
        Stroke::new(fit.len(1.5).max(1.0), line),
        StrokeKind::Inside,
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Third, first and second on their blocks, standing on the line at `ground`.
/// A place nobody has yet is a dim block.
fn podium(painter: &Painter, fit: Fit, ground: f32, who: &[Dressed]) {
    const BLOCK: f32 = 80.0;
    // (place, left, buddy's width, block's height)
    for (place, left, wide, tall) in [
        (3, 0.0, 78.0, 44.0),
        (1, 84.0, 96.0, 96.0),
        (2, 178.0, 80.0, 70.0),
    ] {
        let taken = who.get(place - 1);
        let color = [kit::pal::amber(), kit::accent(), kit::pal::coral()][place - 1]
            .gamma_multiply(if taken.is_some() { 1.0 } else { 0.45 });
        let x = left + (wide - BLOCK) / 2.0;
        let outline = fit.rect(x, ground - tall, BLOCK, tall);
        let line = Stroke::new(fit.len(2.0).max(1.0), color);
        painter
            .with_clip_rect(outline.intersect(painter.clip_rect()))
            .rect_stroke(
                outline
                    .expand2(vec2(0.0, fit.len(4.0)))
                    .translate(vec2(0.0, fit.len(4.0))),
                fit.len(10.0),
                line,
                StrokeKind::Inside,
            );
        fit.text(
            painter,
            x + BLOCK / 2.0,
            ground - tall + 24.5,
            Align::Center,
            mono_bold,
            25.0,
            color,
            &place.to_string(),
        );
        if let Some(d) = taken {
            stand_buddy(
                painter,
                d,
                fit.pos(left + wide / 2.0, ground - tall),
                fit.len(wide),
                false,
            );
        }
    }
}

/// The two in the newest case facing each other; with no case the judge
/// waits alone.
fn versus(painter: &Painter, fit: Fit, ground: f32, thaw: &Thaw) {
    const WIDE: f32 = 126.0;
    match (&thaw.about, &thaw.by) {
        (Some(about), Some(by)) => {
            stand_buddy(painter, about, fit.pos(63.0, ground), fit.len(WIDE), true);
            stand_buddy(painter, by, fit.pos(201.0, ground), fit.len(118.0), false);
            let galley = painter.layout_no_wrap(
                "v.".to_owned(),
                fit.font(script, 38.0),
                kit::pal::warm_white(),
            );
            let at = fit.pos(132.0, ground - 73.0) - galley.size() / 2.0;
            kit::paint::glow_galley(painter, at, &galley, kit::pal::coral_glow());
            painter.galley(at, galley, kit::pal::warm_white());
        }
        (Some(one), None) | (None, Some(one)) => stand_buddy(
            painter,
            one,
            fit.pos(ART.x / 2.0, ground),
            fit.len(WIDE),
            false,
        ),
        (None, None) => igloo_art::paint_walrus(
            painter,
            fit.pos(ART.x / 2.0, ground),
            fit.len(170.0),
            igloo_art::Walrus::Calm,
            Default::default(),
        ),
    }
}
