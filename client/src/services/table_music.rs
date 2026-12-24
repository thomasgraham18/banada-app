//! Quiet music at the card tables, going round without a gap. The shell says
//! each frame whether it may be heard (`tick`): on a table's page, at the
//! window, switched on, and nothing else playing on this PC. The tracks may not
//! lie in the public repo, so `build.rs` packs them from the release PC's sounds
//! folder; a build without them is silent.

use std::{
    cell::RefCell,
    sync::{mpsc, Arc},
    thread,
    time::Duration,
};

use eframe::egui;

use super::{
    card_sounds::{decode, level},
    sound::{Player, Song},
};

include!(concat!(env!("OUT_DIR"), "/music.rs"));

/// Is there anything to hear?
pub const HAVE: bool = !MUSIC.is_empty();

/// Under the cards and the voices.
const SOFT: f32 = 0.35;
/// This long at a table with nothing else playing before it starts, so that a
/// player that is only just heard of isn't talked over.
const WAIT: f64 = 2.5;
/// It comes in over this long.
const IN_SECS: f64 = 2.0;

/// The track cut to start from silence: its first seconds rising, once, and
/// then round and round from where they end. Only those seconds are held twice.
fn faded_in(mut song: Song) -> (Song, Song) {
    let channels = usize::from(song.channels).max(1);
    let over = f64::from(song.rate) * IN_SECS;
    let head = (over as usize * channels).min(song.pcm.len());
    let rising = song.pcm[..head].iter().enumerate();
    let rising = rising.map(|(i, &s)| (f64::from(s) * ((i / channels) as f64 / over).min(1.0)) as i16).collect();
    let first = Song { pcm: rising, rate: song.rate, channels: song.channels };
    song.pcm.rotate_left(head);
    (first, song)
}

/// The start and the loop of a track at its volume: made off the UI's thread,
/// as minutes of music take a moment to unpack.
type Made = (Arc<Song>, Arc<Song>);

fn make(bytes: &'static [u8], notch: u8) -> Option<Made> {
    let mut song = decode(bytes)?;
    let gain = level(notch) * SOFT;
    song.pcm.iter_mut().for_each(|s| *s = (f32::from(*s) * gain) as i16);
    let (first, around) = faded_in(song);
    Some((Arc::new(first), Arc::new(around)))
}

#[derive(Default)]
struct Band {
    player: Option<Player>,
    /// Since when it may be heard.
    since: Option<f64>,
    /// The notch of what plays or is being made.
    notch: Option<u8>,
    making: Option<mpsc::Receiver<Option<Made>>>,
    playing: bool,
    /// Each visit plays the next track.
    next: usize,
}

impl Band {
    fn hush(&mut self) {
        if self.playing {
            if let Some(player) = &mut self.player {
                player.stop();
            }
            self.next += 1;
        }
        (self.playing, self.making, self.notch) = (false, None, None);
    }

    fn tick(&mut self, ctx: &egui::Context, notch: Option<u8>) {
        let Some(notch) = notch.filter(|_| HAVE) else {
            self.since = None;
            self.hush();
            return;
        };
        let now = ctx.input(|i| i.time);
        let since = *self.since.get_or_insert(now);
        if self.notch.is_some_and(|n| n != notch) {
            // A new volume: start again with it.
            self.hush();
        }
        if now - since < WAIT {
            ctx.request_repaint_after(Duration::from_secs_f64(WAIT - (now - since)));
            return;
        }
        if self.notch.is_none() {
            let bytes = MUSIC[self.next % MUSIC.len()];
            let (tell, made) = mpsc::channel();
            let _ = thread::Builder::new().name("table-music".into()).spawn(move || tell.send(make(bytes, notch)));
            (self.notch, self.making) = (Some(notch), Some(made));
        }
        let Some(making) = &self.making else { return };
        match making.try_recv() {
            Ok(Some((first, around))) => {
                self.making = None;
                self.player = self.player.take().or_else(Player::open);
                if let Some(player) = &mut self.player {
                    self.playing = player.play_looped(&first, &around);
                }
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            _ => self.making = None,
        }
    }
}

thread_local! {
    // The UI thread's alone.
    static BAND: RefCell<Band> = RefCell::default();
}

/// Every frame: play at `notch`, or stop (`None`).
pub fn tick(ctx: &egui::Context, notch: Option<u8>) {
    BAND.with_borrow_mut(|b| b.tick(ctx, notch));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packed_tracks_are_sounds() {
        for track in MUSIC {
            assert!(decode(track).is_some_and(|song| song.seconds() > 5.0), "not a track");
        }
    }

    #[test]
    fn it_comes_in_from_silence_and_goes_round() {
        let flat = Song { pcm: (1000..1040).collect(), rate: 10, channels: 1 };
        let (first, around) = faded_in(flat);
        assert_eq!((first.pcm.len(), first.pcm[0], first.pcm[10]), (20, 0, 505));
        assert_eq!((around.pcm.len(), around.pcm[0], around.pcm[39]), (40, 1020, 1019));
    }
}
