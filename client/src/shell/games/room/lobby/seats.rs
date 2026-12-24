//! Who is coming to the night, round its table: a row behind it and a row in
//! front, so that no name lies on a buddy.

use banada_core::{
    buddy::Friend,
    gamenight::{NightState, NightView, Phase, Rsvp},
};
use banada_ui::{self as kit, buddy as art, buddy::Dressed, fit::Fit, text, text_strong};
use eframe::egui::{self, pos2, vec2, Align, Stroke};

use super::night::name_of;
use crate::shell::{
    buddy::{self, lineup},
    games::Desk,
};

/// The room the table takes.
pub const TALL: f32 = 226.0;
/// Where the game's name stands on it.
const MIDDLE: f32 = 107.0;
/// Each row's name and buddy's feet: behind the table, then in front of it.
const ROWS: [(f32, f32); 2] = [(10.0, 86.0), (212.0, 198.0)];
const BUDDY: f32 = 72.0;
/// The most a name may take.
const NAME: f32 = 130.0;

/// The seated and IN buddies, and the MAYBEs at the back, dimmed.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &egui::Ui,
    fit: Fit,
    top: f32,
    width: f32,
    state: &NightState,
    night: &NightView,
    desk: &Desk,
    friends: &[Friend],
) {
    let painter = ui.painter();
    let radius = vec2((width * 0.4).min(320.0), 46.0) * fit.k;
    painter.add(egui::epaint::EllipseShape::stroke(
        fit.pos(width / 2.0, top + MIDDLE),
        radius * 0.72,
        Stroke::new(fit.len(2.0).max(1.0), kit::accent()),
    ));
    if let Some(game) = night.chosen() {
        fit.text(
            painter,
            width / 2.0,
            top + MIDDLE,
            Align::Center,
            text_strong,
            19.0,
            kit::pal::warm_white(),
            name_of(game),
        );
    }
    if night.guests.is_empty() {
        fit.text(
            painter,
            width / 2.0,
            top + MIDDLE,
            Align::Center,
            text,
            17.0,
            kit::pal::muted(),
            "Nobody yet",
        );
    }
    let mut guests: Vec<_> = night
        .guests
        .iter()
        .filter(|g| g.seated || matches!(g.rsvp, Some(Rsvp::In | Rsvp::Maybe)))
        .collect();
    // The unsure stand at the back.
    guests.sort_by_key(|g| u8::from(!g.seated && g.rsvp == Some(Rsvp::Maybe)));
    let (front, back) = guests.split_at(guests.len().div_ceil(2));
    // Behind first, so that the front row is over it.
    for (row, (name_at, ground)) in [(back, ROWS[0]), (front, ROWS[1])] {
        let each = (width / row.len().max(1) as f32).min(NAME + 30.0);
        let left = (width - each * row.len() as f32) / 2.0;
        for (i, guest) in row.iter().enumerate() {
            let you = guest.key == state.you;
            let friend = friends.iter().find(|f| f.key == guest.key);
            let (name, dressed) = match friend {
                _ if you => ("You", Some(desk.dressed())),
                Some(f) => (lineup::owner(f), Some(Dressed::from_card(&f.card))),
                None => ("A friend", None),
            };
            let waiting =
                !guest.seated && (night.phase != Phase::Planned || guest.rsvp == Some(Rsvp::Maybe));
            let alpha = if waiting { 0.4 } else { 1.0 };
            let middle = left + each * (i as f32 + 0.5);
            if let Some(d) = dressed {
                let crowned = state.crown.contains(&guest.key);
                let d = Dressed {
                    crown: d.crown || crowned,
                    star: crowned,
                    ..d
                };
                let size =
                    fit.len(BUDDY) * (0.65 + 0.35 * d.relative_size().min(1.0)).min(each / BUDDY);
                let foot = buddy::standing(&d, fit.pos(middle, top + ground), size);
                art::paint_buddy(
                    painter,
                    &d,
                    foot,
                    size,
                    kit::sprite::Pose {
                        alpha,
                        ..Default::default()
                    },
                );
            }
            let color = if you {
                kit::accent()
            } else {
                kit::pal::warm_white()
            };
            let galley = kit::fit::line(
                painter,
                fit.len(NAME.min(each - 8.0)),
                kit::fit::LEAST_TEXT,
                fit.font(text_strong, 16.0),
                0.0,
                color.gamma_multiply(alpha),
                name,
            );
            let at = fit.pos(middle, top + name_at);
            painter.galley(
                pos2(at.x - galley.size().x / 2.0, at.y - galley.size().y / 2.0),
                galley,
                color,
            );
        }
    }
}
