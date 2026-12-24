//! "Nearly yours": the achievements, hats and next rank closest to being won,
//! by how near they are.

use banada_core::{
    buddy::{Feat, Species, Standing},
    ranks::{self, Branch},
};
use banada_ui::{
    self as kit,
    buddy::{self as art, Hat},
    fit::Fit,
    text, text_strong,
};
use eframe::egui::{self, Align, Rect, Sense, Vec2};

use super::{super::growth, super::shelved_feat, figures, in_words};
use crate::{games::save::IglooSave, services::settings::BuddySave, shell::games::levels};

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

/// The words under one, and at its right.
fn told(feat: Feat, have: u32, need: u32) -> (String, String) {
    let left = need - have;
    let one = |thing: &str, things: &str| {
        format!(
            "{} more {} to go",
            in_words(left),
            if left == 1 { thing } else { things }
        )
    };
    let of = format!("{have} of {need}");
    let under = match feat {
        Feat::ParcelService if left <= 10 => one("update", "updates"),
        Feat::Handy => one("tool", "tools"),
        Feat::Marathon => one("hour", "hours"),
        Feat::Regular | Feat::Furniture if left <= 10 => one("day", "days"),
        Feat::Wardrobe => one("hat", "hats"),
        Feat::OpenDoor => format!("{} more friend's buddy over", in_words(left)),
        Feat::OutVisiting => format!(
            "Visit {} more",
            if left == 1 {
                "friend".to_owned()
            } else {
                format!("{} friends", left)
            }
        ),
        _ => feat.short().to_owned(),
    };
    match feat {
        Feat::IceLegs | Feat::Avalanche => (under, crate::shell::snow_run::metres(have)),
        _ => (under, of),
    }
}

/// Everything begun and not yet won, nearest first. `levels`: they are open.
pub(super) fn all(
    save: &BuddySave,
    igloo: &IglooSave,
    species: Species,
    levels: bool,
) -> Vec<Near> {
    let mut near: Vec<Near> = Feat::ALL
        .iter()
        .filter(|f| !save.feats.contains(f) && !shelved_feat(**f))
        .filter_map(|&feat| {
            let (have, need) = growth::progress_with_visits(feat, save, igloo)
                .filter(|(have, need)| *have > 0 && have < need)?;
            let (under, right) = told(feat, have, need);
            let hat = Hat::of(feat).filter(|h| !save.hats.contains(h));
            let (prize, name) = match hat {
                Some(hat) => (Prize::Hat(hat), hat.label().to_owned()),
                None => (Prize::Feat(feat), feat.label().to_owned()),
            };
            Some(Near {
                prize,
                name,
                under,
                right,
                near: have as f32 / need as f32,
            })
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
    let under = format!(
        "{} {} to go",
        in_words(left),
        if left == 1 { "level" } else { "levels" }
    );
    Some(Near {
        prize: Prize::Rank(standing),
        name: name.to_owned(),
        under,
        right: format!("{level} of {at}"),
        near: level as f32 / at as f32,
    })
}

/// How tall a card is that holds `picture` units of picture.
const AROUND_PICTURE: f32 = 166.0;

/// The room that a second line under a name takes in cards `width` wide, so
/// that the lines of a whole row stand level.
pub(super) fn second_line(ui: &egui::Ui, fit: Fit, width: f32, row: &[Near]) -> f32 {
    row.iter()
        .map(|one| fit.second_line(ui.painter(), text, 18.0, width - 44.0, &one.under))
        .fold(0.0, f32::max)
}

/// Card `n` of the row (its colour goes by it; the first shines) filling
/// `rect` (units); `more`: the room kept for a second line under its name.
pub(super) fn paint(ui: &mut egui::Ui, fit: Fit, rect: Rect, n: usize, one: &Near, more: f32) {
    let (x, y, w, h) = (rect.left(), rect.top(), rect.width(), rect.height());
    let color = [
        kit::pal::mint(),
        kit::pal::amber(),
        kit::accent(),
        kit::pal::violet(),
    ][n % 4];
    let painter = ui.painter().clone();
    let at = fit.rect(x, y, w, h);
    let line = if n == 0 { color } else { kit::look().line };
    fit.card(
        &painter,
        at,
        20.0,
        1.5,
        line,
        if n == 0 { 0.8 } else { 0.0 },
    );

    // The picture stands in the middle of what the words leave.
    let h = h - more;
    let room = (h - AROUND_PICTURE).max(40.0);
    let (wide, tall) = (w * 0.66, room.min(190.0));
    let picture = fit.rect(
        x + (w - wide) / 2.0,
        y + 28.0 + (room - tall) / 2.0,
        wide,
        tall,
    );
    match one.prize {
        Prize::Feat(feat) => art::paint_feat(&painter, picture, feat, 1.0),
        Prize::Hat(hat) => art::paint_hat(&painter, picture, hat, true),
        Prize::Rank(standing) => {
            let square = Rect::from_center_size(
                picture.center(),
                Vec2::splat(picture.width().min(picture.height())),
            );
            levels::emblem(&painter, square, &levels::rank_of(&standing));
        }
    }
    let bar = y + h - 100.0;
    fit.progress(
        &painter,
        fit.rect(x + 22.0, bar, w - 44.0, 4.0),
        one.near,
        color,
    );
    // How far it is stands beside the name, or over the line in a narrow card.
    let narrow = w < 300.0;
    let right = figures(
        fit,
        &painter,
        x + w - 22.0,
        if narrow { bar - 18.0 } else { bar + 33.0 },
        Align::Max,
        17.0,
        color,
        &one.right,
    );
    let room = if narrow {
        w - 44.0
    } else {
        w - 56.0 - right.width() / fit.k
    };
    fit.words(
        &painter,
        x + 22.0,
        bar + 33.0,
        Align::Min,
        text_strong,
        23.0,
        0.0,
        kit::pal::text(),
        room,
        &one.name,
    );
    fit.two_lines(
        &painter,
        x + 22.0,
        bar + 63.0,
        Align::Min,
        text,
        18.0,
        kit::pal::muted(),
        w - 44.0,
        &one.under,
    );
    let response = ui.interact(at, ui.scope_id().with(("nearly", n)), Sense::hover());
    let words = format!("{}: {}, {}", one.name, one.under, one.right);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
}

/// What stands where there is nothing on its way.
pub(super) fn nothing(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32) {
    let painter = ui.painter().clone();
    fit.words(
        &painter,
        x,
        y + 14.0,
        Align::Min,
        text,
        19.0,
        0.0,
        kit::pal::muted(),
        width,
        "Nothing is half won yet. Play a little and it shows up here.",
    );
}
