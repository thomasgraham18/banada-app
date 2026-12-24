//! Publishing Polar Pulse's music pack (`banada_admin::music`), drawn by
//! Setup > Game music. Publishing it is its own, deliberate press.

use banada_admin::{access::Access, music, usage};

use crate::app::App;

/// What is published, and whether anyone can get it.
pub(crate) struct State {
    pub pack: Option<banada_core::music::Pack>,
    /// Access control is on: without it nobody gets the music.
    pub locked: bool,
}

pub(crate) fn state(app: &App) -> Option<State> {
    let site = app.ws.as_ref()?.site();
    Some(State { pack: music::published_music(&site), locked: Access::read(&usage::dir_for_site(&site)).is_ok_and(|a| a.on) })
}

/// Ask for the folder and publish what is in it.
pub(crate) fn publish(app: &mut App) {
    let title = "The folder with night-1.ogg to night-6.ogg";
    let Some(from) = rfd::FileDialog::new().set_title(title).pick_folder() else { return };
    app.job("publishing the music", move |ctx| {
        let pack = music::publish_music(&ctx.ws.site(), &from, &ctx.content_key()?)?;
        Ok(format!("Music published: {} Night(s).", pack.tracks.len()))
    });
}

pub(crate) fn remove(app: &mut App) {
    app.job("taking the music off", |ctx| {
        music::remove_music(&ctx.ws.site())?;
        Ok("Music taken off your site. Friends who have it keep it.".to_owned())
    });
}
