//! "Nearly yours": the achievements, hats and next rank closest to being won,
//! by how near they are, three in a row.

use banada_core::{
    buddy::{Feat, Species, Standing},
    ranks::{self, Branch},
};
use banada_ui::tip::Tip as _;
use banada_ui::{
    self as kit,
    badge::{self, Badge},
    buddy::{self as art, Hat},
    fit::Fit,
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Rect, Sense, Stroke, Vec2};

use super::{super::growth, super::shelved_feat, in_words};
use crate::{games::save::IglooSave, services::settings::BuddySave};

/// What a card shows a picture of.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Prize {
    Feat(Feat),
    Hat(Hat),
    Rank(Standing),
}

/// Something on its way.
pub(super) struct Near {
    prize: Prize,
    pub name: String,
    pub under: String,
    /// "9 of 10".
    pub right: String,
    /// How near, below 1.
    pub near: f32,
}

/// The words under one, and what the pointer says of it.
fn told(feat: Feat, have: u32, need: u32) -> (String, String) {
    let left = need - have;
    let one = |thing: &str, things: &str| format!("{} more {} to go", in_words(left), if left == 1 { thing } else { things });
    let of = format!("{have} of {need}");
    let under = match feat {
        Feat::ParcelService | Feat::Wardrobe | Feat::OpenDoor | Feat::OutVisiting => format!("{} more to go", in_words(left)),
        Feat::Handy => one("tool", "tools"),
        Feat::Marathon => one("hour", "hours"),
        Feat::Regular | Feat::Furniture if left <= 10 => one("day", "days"),
        _ => feat.short().to_owned(),
    };
    match feat {
        Feat::IceLegs | Feat::Avalanche => (under, crate::shell::snow_run::metres(have)),
        _ => (under, of),
    }
}

/// Everything begun and not yet won, nearest first. `levels`: they are open.
pub(super) fn all(save: &BuddySave, igloo: &IglooSave, species: Species, levels: bool) -> Vec<Near> {
    let mut near: Vec<Near> = Feat::ALL
        .iter()
        .filter(|f| !save.feats.contains(f) && !shelved_feat(**f))
        .filter_map(|&feat| {
            let (have, need) = growth::progress_with_visits(feat, save, igloo).filter(|(have, need)| *have > 0 && have < need)?;
            let (under, right) = told(feat, have, need);
            let hat = Hat::of(feat).filter(|h| !save.hats.contains(h));
            let (prize, name) = match hat {
                Some(hat) => (Prize::Hat(hat), hat.label().to_owned()),
                None => (Prize::Feat(feat), feat.label().to_owned()),
            };
            Some(Near { prize, name, under, right, near: have as f32 / need as f32 })
        })
        .collect();
    near.extend(rank(igloo, species).filter(|_| levels));
    near.sort_by(|a, b| b.near.total_cmp(&a.near));
    near
}

/// The next rank, where there is one to come.
fn rank(igloo: &IglooSave, species: Species) -> Option<Near> {
    if igloo.rank.is_master() {
        return None;
    }
    let standing = crate::games::levels::standing(igloo);
    let level = ranks::level_of(&standing);
    let (name, at) = Branch::of(species).next(level)?;
    let left = at.saturating_sub(level);
    let under = format!("{} {} to go", in_words(left), if left == 1 { "level" } else { "levels" });
    Some(Near { prize: Prize::Rank(standing), name: name.to_owned(), under, right: format!("{level} of {at}"), near: level as f32 / at as f32 })
}

/// One of them standing in `rect` (units), no box round it: its picture, its
/// name, how near it is and what is left.
pub(super) fn paint(ui: &mut egui::Ui, fit: Fit, rect: Rect, n: usize, one: &Near) {
    let (x, y, w, h) = (rect.left(), rect.top(), rect.width(), rect.height());
    let painter = ui.painter().clone();
    let at = fit.rect(x, y, w, h);
    let tall = (h - WORDS).clamp(60.0, 150.0);
    let picture = fit.rect(x, y, w, tall);
    match one.prize {
        Prize::Feat(feat) => art::paint_feat(&painter, picture, feat, 1.0),
        Prize::Hat(hat) => art::paint_hat(&painter, picture, hat, true),
        Prize::Rank(standing) => {
            let square = Rect::from_center_size(picture.center(), Vec2::splat(picture.width().min(picture.height())));
            badge::paint(&painter, square, Badge::new(standing.prestige, standing.level), Some(standing.level));
        }
    }
    fit.words(&painter, x, y + tall + 28.0, Align::Min, text_strong, 25.0, 0.0, kit::pal::text(), w, &one.name);
    fit.progress(&painter, fit.rect(x, y + tall + 50.0, w, 8.0), one.near, kit::accent());
    fit.two_lines(&painter, x, y + tall + 82.0, Align::Min, text, 21.0, kit::pal::muted(), w, &one.under);
    let response = ui.interact(at, ui.scope_id().with(("nearly", n)), Sense::hover());
    let words = format!("{}: {}, {}", one.name, one.under, one.right);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
    response.tip(one.right.as_str());
}

/// Three in a row from (x, y), thin upright lines between them.
pub(super) fn row(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, tall: f32, near: &[Near]) {
    const BETWEEN: f32 = 26.0;
    let each = width / 3.0;
    for (i, one) in near.iter().take(3).enumerate() {
        let left = x + i as f32 * each;
        let from = if i > 0 { BETWEEN } else { 0.0 };
        let to = if i < 2 { BETWEEN } else { 0.0 };
        if i > 0 {
            let line = Stroke::new(fit.len(1.5).max(1.0), kit::look().track);
            ui.painter().vline(fit.pos(left, 0.0).x, fit.pos(0.0, y).y..=fit.pos(0.0, y + tall).y, line);
        }
        paint(ui, fit, Rect::from_min_size(pos2(left + from, y), vec2(each - from - to, tall)), i, one);
    }
}

/// What a row's words take under its picture, in units.
const WORDS: f32 = 112.0;
/// A row with its picture at full size.
pub(super) const TALL: f32 = 150.0 + WORDS;

/// What stands where there is nothing on its way.
pub(super) fn nothing(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32) {
    let painter = ui.painter().clone();
    fit.words(&painter, x, y + 14.0, Align::Min, text, 19.0, 0.0, kit::pal::muted(), width, "Nothing is half won yet. Play a little and it shows up here.");
}
