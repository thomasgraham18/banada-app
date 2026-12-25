//! "Won so far": the newest trophies and the latest achievements, on one shelf.

use banada_core::buddy::Feat;
use banada_ui::tip::Tip as _;
use banada_ui::{self as kit, buddy as art, fit::Fit, text};
use eframe::egui::{self, Align, Sense};

use super::{super::feats_shown, heading};
use crate::{services::settings::BuddySave, shell::games::room::shelf};

/// How tall the block is, in units, with things on the shelf and without.
const TALL: f32 = 156.0;
const EMPTY: f32 = 80.0;
/// A thing's least share of the shelf, and its picture's height.
const SHARE: f32 = 82.0;
const PICTURE: f32 = 100.0;
/// The trophies on it, when there are achievements to stand beside them.
const TROPHIES: usize = 2;

/// What stands on the shelf.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Won {
    Trophy(String),
    Feat(Feat),
}

/// What a shelf with `places` shows: the newest trophies, and the achievements
/// won last (they are kept in the order won) in the rest.
pub(super) fn shelved(holds: &[String], feats: &[Feat], places: usize) -> Vec<Won> {
    // Only trophies this build knows.
    let known: Vec<&String> = holds.iter().filter(|w| shelf::named(w).is_some()).collect();
    let trophies = known.len().min(TROPHIES.max(places.saturating_sub(feats.len()))).min(places);
    let won = known.into_iter().take(trophies).map(|w| Won::Trophy(w.clone()));
    won.chain(feats.iter().rev().take(places - trophies).map(|f| Won::Feat(*f))).collect()
}

/// The block with its top at `y`, `width` units wide. Returns its height.
pub(super) fn show(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, save: &BuddySave, holds: &[String]) -> f32 {
    heading(ui, fit, x, y + 10.0, kit::accent(), "Won so far");
    let painter = ui.painter().clone();
    let all = feats_shown(&save.feats).count();
    fit.label(&painter, x + width, y + 10.0, Align::Max, 16.0, kit::pal::amber(), &format!("{} of {all}", save.feats.len()));

    let things = shelved(holds, &save.feats, ((width / SHARE) as usize).max(1));
    if things.is_empty() {
        fit.words(&painter, x, y + 52.0, Align::Min, text, 19.0, 0.0, kit::pal::muted(), width, "Your first trophy will stand here.");
        return EMPTY;
    }
    let each = width / things.len() as f32;
    for (i, thing) in things.iter().enumerate() {
        let place = fit.rect(x + i as f32 * each + 2.0, y + 38.0, each - 4.0, PICTURE);
        let words = match thing {
            Won::Trophy(word) => shelf::paint_shelved(&painter, place, word).unwrap_or_default(),
            Won::Feat(feat) => {
                art::paint_feat(&painter, place, *feat, 1.0);
                format!("{}: {}", feat.label(), feat.short())
            }
        };
        let response = ui.interact(place, ui.scope_id().with(("won", i)), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        response.tip(words.as_str());
    }
    painter.rect_filled(fit.rect(x, y + 143.0, width, 3.0), fit.len(1.5), kit::look().line);
    TALL
}
