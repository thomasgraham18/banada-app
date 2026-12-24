//! Setup > Game music: your own recordings for Polar Pulse.

use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Cta, Page, Row, Track::*, Tracks, AM, MI, MUT, VI},
    sticker::Sticker,
};
use eframe::egui;

use crate::{app::App, music_card};

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) {
    super::bar(app, ui, p, false);
    let k = p.k;
    let Some(state) = music_card::state(app) else {
        panes::fade(ui, k, "Choose a workspace first.");
        return;
    };
    let busy = app.busy.is_some();
    let (mut publish, mut remove) = (false, false);
    let tracks = Tracks::new(&[Fix(470.0), Fr(1.0), Fr(1.0)]).wide(&[Fix(580.0), Fr(1.0), Fr(1.0)]);
    panes::grid(ui, p, "setup-music-cols", &tracks, &[Cell::full(), Cell::scroll(), Cell::span()], |ui, column| match column {
        0 => {
            Card::new("Game music", VI).art(Art::Sticker(Sticker::PolarPulse)).show(ui, p, |ui| {
                panes::says(ui, k, "Your own recordings for Polar Pulse.", "Only friends you let in hear them.");
                panes::gap(ui, k, 16.0);
                publish = panes::cta(ui, k, Cta::Full, "Pick the music folder", !busy).clicked();
            });
        }
        1 => panes::sec(ui, k, "What friends hear", "", |ui| {
            for night in 1..=banada_core::music::NIGHTS {
                let track = state.pack.as_ref().and_then(|p| p.tracks.iter().find(|t| t.night == night));
                let name = format!("Night {night}");
                let (color, sub) = match track {
                    Some(t) => (MI, format!("Your recording, {}", banada_ui::format::human_size(t.size))),
                    None => (MUT, "The built-in music".to_owned()),
                };
                Row::new(&name).sub(&sub).dot(color).thin().show(ui, k);
            }
            if state.pack.is_some() {
                panes::bt(ui, k, |ui| remove = panes::btn(ui, k, if busy { Btn::Off } else { Btn::Quiet }, "Take mine off").clicked());
            }
        }),
        _ => panes::sec(ui, k, "Good to know", "", |ui| {
            if !state.locked {
                panes::say(ui, k, 15.0, AM, "Access control is off, so nobody gets the music. Turn it on to share it with approved friends.");
                panes::gap(ui, k, 10.0);
            }
            panes::note(ui, k, "Pick a folder with night-1.ogg to night-6.ogg. Friends who already have the music keep it after you take it off.");
        }),
    });
    if publish {
        music_card::publish(app);
    } else if remove {
        music_card::remove(app);
    }
}
