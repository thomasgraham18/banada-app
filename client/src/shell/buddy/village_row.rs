//! What Home's village draws in more than one place: what is on a little igloo,
//! the use-once things, the bunting, and the clocks of what moves.
//!
//! What moves does so only by the time given: with movement off, or the window
//! in the background, everything stands as a still drawing.

use std::f32::consts::TAU;

use banada_core::{buddy::Friend, village::Decor};
use banada_ui::{self as kit, sticker, sprite::Pose, sticker::Sticker, wares};
use eframe::egui::{self, pos2, vec2, Painter, Pos2, Rect, Shape, Stroke};

use crate::{
    games::{
        finishes::{self, Finishes, Thing},
    },
    services::{
        media::Media,
        village::BURST_SECS,
    },
};

/// How long the bell swings for a friend who came in.
pub const SWING: f32 = 2.0;
/// How often what moves is drawn again.
pub const FRAME: f64 = 1.0 / 15.0;

/// Is anybody playing music? The one question the bandstand asks: the player's
/// own, or the song of a friend who is here and shares it (a paused song isn't
/// sent, and the site keeps it from someone appearing offline).
pub fn anybody_playing(media: &Media, friends: &[Friend]) -> bool {
    media.track().is_some_and(|t| t.playing) || media.playing().is_some() || friends.iter().any(|f| f.here && f.song.is_some())
}

/// The time for what moves; `None` draws it still.
pub fn clock(ui: &egui::Ui, moves: bool) -> Option<f64> {
    (moves && kit::smooth::watched(ui.ctx())).then(|| ui.input(|i| i.time))
}

// -------------------------------------------------------------- Finishes ---

/// Draw `thing` in the finish that is on it.
pub fn finished<R>(painter: &Painter, finishes: &Finishes, thing: Decor, time: Option<f64>, draw: impl FnOnce(&Painter) -> R) -> R {
    kit::finish::paint(painter, finishes::shown(finishes, Thing::Decor(thing)), time, draw)
}

// ----------------------------------------------------------------- Spots ---

/// What of a spot is on a little igloo, whose picture is over `igloo`. `vane`:
/// see `wares::VANE`. `lit`: its owner is here. True if something of it moves.
pub fn paint_mounted(painter: &Painter, spot: &[Decor], igloo: Rect, vane: f32, lit: bool, time: Option<f64>, finishes: &Finishes) -> bool {
    let mut moving = false;
    for &thing in spot {
        // The wind changes now and then.
        let turned = thing == Decor::Vane && time.is_some_and(|t| (t / 6.5) as u64 % 3 == 1);
        finished(painter, finishes, thing, time, |painter| wares::paint_mounted(painter, thing, igloo, vane, lit, turned));
        if thing == Decor::Chimney {
            smoke(painter, wares::chimney_top(igloo), igloo.width() / 84.0, time);
        }
        moving |= matches!(thing, Decor::Chimney | Decor::Vane);
    }
    moving
}

/// A curl that rises a little and thins, over and over.
fn smoke(painter: &Painter, top: Pos2, k: f32, time: Option<f64>) {
    let (rise, alpha) = time.map_or((0.0, 0.8), |t| {
        let p = ((t * 0.3) % 1.0) as f32;
        (4.0 * p, 0.2 + 0.6 * (p * std::f32::consts::PI).sin())
    });
    let curl = (0..=14).map(|i| top + vec2((i as f32 * 0.7).sin() * 2.2, -2.0 - rise - i as f32 * 1.6) * k).collect();
    painter.add(Shape::line(curl, Stroke::new((1.6 * k).max(1.0), kit::pal::violet().gamma_multiply(alpha))));
}

// -------------------------------------------------------------- Use once ---

/// A mug of cocoa on the ground, its middle at `x`.
pub fn paint_mug(painter: &Painter, x: f32, ground: f32, size: f32) {
    let rect = wares::standing(Sticker::Cocoa, pos2(x, ground), 27.0 * size);
    sticker::paint_in(painter, rect, Sticker::Cocoa, Pose::default());
}

/// A sparkler held beside the buddy who stands at `foot`. It flickers.
pub fn paint_sparkler(painter: &Painter, foot: Pos2, size: f32, time: Option<f64>) {
    let alpha = time.map_or(1.0, |t| 0.75 + 0.25 * (t * 11.0).sin() as f32 * (t * 7.0).cos() as f32);
    let rect = wares::standing(Sticker::Sparkler, foot + vec2(39.0, -20.0) * size, 47.0 * size);
    sticker::paint_in(painter, rect, Sticker::Sparkler, Pose { alpha, ..Pose::default() });
}

/// A sky lantern in the `room` over the place whose buddy stands at `x`.
pub fn paint_lantern(painter: &Painter, x: f32, top: f32, room: f32, time: Option<f64>) {
    let bob = time.map_or(0.0, |t| (t * 0.9 + f64::from(x) * 0.05).sin() as f32 * 1.5);
    sticker::stand(painter, pos2(x, top + room + bob), room, Sticker::SkyLantern, Pose::default());
}

/// The firework over the middle of `area`: it opens, hangs and fades. Without
/// `time` it is the still picture.
pub fn paint_burst(painter: &Painter, area: Rect, since: f32, time: Option<f64>) {
    let (grow, alpha) = match time {
        Some(_) => {
            let open = (since / 0.8).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - open) * (1.0 - open);
            (0.4 + 0.6 * ease, ((BURST_SECS - since) / 1.5).clamp(0.0, 1.0))
        }
        None => (1.0, 1.0),
    };
    let what = Sticker::Firework;
    let size = vec2(1.0, what.size().y / what.size().x) * area.height() * grow;
    // Its heart, over the trail it rose on, is at the middle.
    let rect = Rect::from_min_size(area.center() - vec2(0.5 * size.x, 0.36 * size.y), size);
    sticker::paint_in(painter, rect, what, Pose { alpha, ..Pose::default() });
}

// --------------------------------------------------------------- Sky, path ---

/// Something that crosses for `lasts` seconds of every `period`, `ahead` of
/// its time: how far across it is, or how long until it starts.
pub fn crossing(t: f64, period: f64, lasts: f64, ahead: f64) -> Result<f32, f64> {
    let at = (t + ahead) % period;
    if at < lasts { Ok((at / lasts) as f32) } else { Err(period - at) }
}

/// Little flags from each igloo of a row to the next, on short poles beside
/// them. Low, and drawn before the buddies, so it never crosses a head or hat.
pub fn paint_bunting(painter: &Painter, igloos: &[Rect], ground: f32, size: f32) {
    let what = Sticker::Bunting;
    for pair in igloos.windows(2) {
        let (from, to) = (pair[0].right() + 3.0, pair[1].left() - 3.0);
        let each = 72.0 * size;
        // As many strings as the gap is wide, each a little longer or shorter.
        let many = ((to - from) / each).round().max(1.0);
        let wide = (to - from) / many;
        let high = (each * what.size().y / what.size().x).min(wide * 0.9);
        for i in 0..many as usize {
            let rect = Rect::from_min_size(pos2(from + i as f32 * wide, ground - high), vec2(wide, high));
            sticker::paint_in(painter, rect, what, Pose::default());
        }
    }
}

/// The bell's angle, this long after a friend came in.
pub fn swing(since: f32) -> f32 {
    if since < SWING { 0.35 * (since * TAU * 1.25).sin() * (1.0 - since / SWING) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bandstand_hears_ones_own_music_and_friends_songs() {
        use crate::services::media::{Controls, Repeat, Track};
        use banada_core::{
            buddy::{Buddy, Card},
            song::Song,
        };

        let friend = |here: bool, song: bool| {
            let card = Card { name: "Moose".into(), buddy: Buddy::of("jo"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
            let song = song.then(|| Song { title: "One Dance".into(), artist: "Drake".into() });
            Friend { key: "jo".into(), owner: "Jo".into(), card, here, treats: false, status: None, standing: None, at_table: false, pc: None, news: None, song, jam: None, spot: vec![], crown: false, at_holdem: false, tusk: false, night_crown: false, holds: vec![], at: None }
        };
        let own = |playing: bool| {
            let mut media = Media::default();
            media.make_up(Track { title: "Night Drive".into(), artist: "The Floes".into(), art: None, playing, time: None, controls: Controls::default(), shuffle: false, repeat: Repeat::Off, volume: None });
            media
        };
        let quiet = Media::default();
        assert!(anybody_playing(&own(true), &[]));
        assert!(anybody_playing(&quiet, &[friend(true, false), friend(true, true)]));
        // Away, or here with nothing playing (a paused song isn't sent).
        assert!(!anybody_playing(&quiet, &[friend(false, true)]));
        assert!(!anybody_playing(&own(false), &[friend(true, false)]));
        assert!(!anybody_playing(&quiet, &[]));
    }

    #[test]
    fn what_crosses_the_sky_takes_its_turn() {
        assert_eq!(crossing(0.0, 240.0, 60.0, 20.0), Ok(1.0 / 3.0));
        assert_eq!(crossing(40.0, 240.0, 60.0, 20.0), Err(180.0));
        assert_eq!(crossing(220.0, 240.0, 60.0, 20.0), Ok(0.0));
    }

    #[test]
    fn the_bell_swings_for_two_seconds() {
        assert!(swing(0.2).abs() > 0.2);
        assert_eq!((swing(2.0), swing(60.0)), (0.0, 0.0));
    }
}
