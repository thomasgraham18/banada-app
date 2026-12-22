//! The card on Banada Admin's main page that publishes Polar Pulse's music
//! pack (`banada_admin::music`). Publishing it is its own, deliberate press.

use banada_admin::{access::Access, music, usage};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::{app::App, theme::*};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let Some(site) = app.ws.as_ref().map(|ws| ws.site()) else { return };
    let busy = app.busy.is_some();
    let pack = music::published_music(&site);
    let locked = Access::read(&usage::dir_for_site(&site)).is_ok_and(|a| a.on);
    let (mut publish, mut remove) = (false, false);
    kit::card(ui, |ui| {
        ui.label(RichText::new("Music for Polar Pulse").font(bold(16.0)).color(kit::pal::text()));
        ui.label(
            RichText::new("Recordings only your approved friends' apps get. Everyone else hears the built-in music.")
                .color(kit::pal::muted()),
        );
        ui.add_space(8.0);
        let state = match &pack {
            None => "Not published.".to_owned(),
            Some(p) => {
                let nights: Vec<String> = p.tracks.iter().map(|t| t.night.to_string()).collect();
                let size = p.tracks.iter().map(|t| t.size).sum();
                format!("Published: Night {} ({}).", nights.join(", "), kit::format::human_size(size))
            }
        };
        ui.label(RichText::new(state).color(kit::pal::text()));
        if !locked {
            ui.label(
                RichText::new("Access control is off, so nobody gets the music. Turn it on to share it with approved friends.")
                    .color(kit::pal::amber()),
            );
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            publish = outline_button(ui, "Publish music from a folder…", !busy);
            remove = pack.is_some() && outline_button(ui, "Take it off", !busy);
        });
    });
    ui.add_space(16.0);
    if publish {
        let title = "The folder with night-1.ogg to night-6.ogg";
        let Some(from) = rfd::FileDialog::new().set_title(title).pick_folder() else { return };
        app.job("publishing the music", move |ctx| {
            let pack = music::publish_music(&ctx.ws.site(), &from, &ctx.content_key()?)?;
            Ok(format!("Music published: {} Night(s).", pack.tracks.len()))
        });
    } else if remove {
        app.job("taking the music off", |ctx| {
            music::remove_music(&ctx.ws.site())?;
            Ok("Music taken off your site. Friends who have it keep it.".to_owned())
        });
    }
}
