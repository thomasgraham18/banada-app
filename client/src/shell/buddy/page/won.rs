//! "Won so far": the newest trophies on their shelf, and a tick for each
//! achievement.

use banada_ui::{self as kit, fit::Fit, text};
use eframe::egui::{self, Align, Sense, Stroke, StrokeKind};

use super::{super::feats_shown, heading};
use crate::{services::settings::BuddySave, shell::games::room::shelf};

/// How tall the whole block is, in units, and how much less with an empty
/// shelf made low.
const TALL: f32 = 190.0;
const LOWER: f32 = 50.0;
/// A trophy's share of the shelf.
const TROPHY: f32 = 92.0;

/// The block with its top at `y`, `width` units wide; `low`: an empty shelf
/// takes less room. Returns its height.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &mut egui::Ui,
    fit: Fit,
    x: f32,
    y: f32,
    width: f32,
    save: &BuddySave,
    holds: &[String],
    low: bool,
) -> f32 {
    let amber = kit::pal::amber();
    heading(ui, fit, x, y + 10.0, kit::accent(), "Won so far");
    let painter = ui.painter().clone();
    let all = feats_shown(&save.feats).count();
    let of = format!("{} of {all}", save.feats.len());
    let of = if width >= 560.0 {
        format!("{of} achievements")
    } else {
        of
    };
    fit.label(&painter, x + width, y + 10.0, Align::Max, 16.0, amber, &of);

    // As many as fit, newest first; only those this build knows.
    let fits = (width / TROPHY) as usize;
    let each = width / fits.max(1) as f32;
    let mut shown = 0;
    for (i, word) in holds.iter().enumerate() {
        if shown == fits {
            break;
        }
        let place = fit.rect(x + shown as f32 * each + 2.0, y + 40.0, each - 4.0, 108.0);
        if let Some(words) = shelf::paint_trophy(&painter, place, word) {
            let response = ui.interact(place, ui.scope_id().with(("won", i)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
            response.on_hover_text(words);
            shown += 1;
        }
    }
    let less = if shown == 0 && low { LOWER } else { 0.0 };
    if shown == 0 {
        fit.words(
            &painter,
            x + width / 2.0,
            y + 108.0 - less,
            Align::Center,
            text,
            18.0,
            0.0,
            kit::pal::muted(),
            width,
            "Win a game with friends and it stands here.",
        );
    }
    fit.neon_line(&painter, x, x + width, y + 148.0 - less, 3.0, amber);

    let step = (width - 6.0 * (all - 1) as f32) / all as f32;
    for i in 0..all {
        let tick = fit.rect(x + i as f32 * (step + 6.0), y + 172.0 - less, step, 10.0);
        if i < save.feats.len() {
            kit::fit::soft(
                &painter,
                tick,
                fit.len(3.0),
                amber.gamma_multiply(0.8 * kit::look().glow),
                fit.len(10.0),
                false,
            );
            painter.rect_filled(tick, fit.len(3.0), amber);
        } else {
            painter.rect_stroke(
                tick,
                fit.len(3.0),
                Stroke::new(fit.len(1.5).max(1.0), kit::look().line),
                StrokeKind::Inside,
            );
        }
    }
    TALL - less
}
