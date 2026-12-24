//! The buddy dances to what the player listens to (`services::media`): `Jam`
//! knows whether music is on, keeps time for the dance (`ui::dance`) by the
//! beat heard (`services::beat`) or one of its own, and knows when to say
//! something about a song; `act` is the dance and `paint_notes` the notes
//! around it.

use std::{
    cell::Cell,
    f32::consts::PI,
    time::{Duration, Instant},
};

use banada_core::buddy::Temper;
use banada_ui::{
    buddy::{self as art, Dressed},
    sprite::{Play, Pose},
};
use eframe::egui::{pos2, Painter, Pos2};

use super::Act;
use crate::services::{beat::Beat, media::Playing};

/// It dances on through a silence this short: the gap between two songs.
const GRACE: Duration = Duration::from_secs(3);
/// A player names a new song a moment after it starts: wait for that.
const SETTLE: Duration = Duration::from_secs(3);
/// At least this long between two remarks about songs.
const REMARK_EVERY: Duration = Duration::from_secs(6 * 60);
/// The tempo it dances at when it can't hear one.
const OWN_BPM: f64 = 116.0;

/// What a remark can be about. Empty words: not known to be a song.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Song {
    pub title: String,
    pub artist: String,
    /// The song before was by the same artist.
    pub again: bool,
}

#[derive(Default)]
pub struct Jam {
    /// What plays, and since when.
    song: Option<(Song, Instant)>,
    /// Since when nothing does (while it still dances on).
    silent: Option<Instant>,
    /// This song had its chance of a remark.
    told: bool,
    remarked: Option<Instant>,
    time: Cell<Time>,
}

/// Where the dance is: how many beats in, when that was, and how fast it goes
/// (eased from one tempo to the next).
#[derive(Clone, Copy, Default)]
struct Time {
    beats: f64,
    counted: Option<Instant>,
    bpm: f64,
}

impl Jam {
    /// Every frame: what plays now. Returns how soon to look again.
    pub fn hear(&mut self, now: Instant, playing: Option<&Playing>) -> Option<Duration> {
        let Some(playing) = playing else {
            self.song.as_ref()?;
            let left = GRACE.saturating_sub(now.duration_since(*self.silent.get_or_insert(now)));
            if left.is_zero() {
                self.song = None;
                self.silent = None;
                return None;
            }
            return Some(left);
        };
        self.silent = None;
        let before = self.song.as_ref().map(|(song, _)| song);
        if before.is_none_or(|b| (&b.title, &b.artist) != (&playing.title, &playing.artist)) {
            let again = playing.is_song() && before.is_some_and(|b| b.artist == playing.artist);
            self.song = Some((Song { title: playing.title.clone(), artist: playing.artist.clone(), again }, now));
            // One that comes too soon after a remark goes by without.
            self.told = self.remarked.is_some_and(|at| now.duration_since(at) < REMARK_EVERY);
        }
        let (_, since) = self.song.as_ref()?;
        (!self.told).then(|| SETTLE.saturating_sub(now.duration_since(*since))).filter(|wait| !wait.is_zero())
    }

    /// Every frame it dances: how many beats in it is now. It never jumps:
    /// a beat heard elsewhere is drifted to.
    pub fn count(&self, now: Instant, heard: Option<Beat>) -> f64 {
        let mut time = self.time.get();
        let passed = time.counted.replace(now).map(|at| now.saturating_duration_since(at).as_secs_f64());
        let want = heard.map_or(OWN_BPM, |b| b.bpm);
        // After a while away it starts from the top.
        match passed.filter(|p| *p < 1.0) {
            None => (time.bpm, time.beats) = (want, heard.map_or(0.0, |b| b.phase(now))),
            Some(passed) => {
                time.bpm += (want - time.bpm) * (passed * 2.0).min(1.0);
                let step = passed * time.bpm / 60.0;
                time.beats += step;
                if let Some(beat) = heard {
                    // How far off it is, the short way round; never backwards.
                    let off = (beat.phase(now) - time.beats + 0.5).rem_euclid(1.0) - 0.5;
                    time.beats += (off * (passed * 3.0).min(1.0)).max(-step * 0.5);
                }
            }
        }
        self.time.set(time);
        time.beats
    }

    pub fn on(&self) -> bool {
        self.song.is_some()
    }

    /// The song to say something about now, once per song and not often.
    pub fn remark(&mut self, now: Instant) -> Option<Song> {
        let (song, since) = self.song.as_ref()?;
        if self.told || self.silent.is_some() || now.duration_since(*since) < SETTLE {
            return None;
        }
        self.told = true;
        self.remarked = Some(now);
        Some(song.clone())
    }
}

/// Its dance `beats` beats in. A sleepy one takes it at half the pace.
pub(super) fn act(time: f64, beats: f64, d: &Dressed) -> Act {
    let beats = if d.buddy.temper == Temper::Sleepy { beats / 2.0 } else { beats };
    Act { play: Some((Play::Idle, time)), dance: Some(beats), next: 0.0, ..Act::default() }
}

/// The notes around a buddy of `size` that stands on `ground`, in its glow.
/// `time`: `None` while nothing may move; then two hang still.
pub fn paint_notes(painter: &Painter, d: &Dressed, ground: Pos2, size: f32, time: Option<f64>) {
    let color = art::glow_color(d.buddy.glow);
    let at = |x: f32, up: f32| pos2(ground.x + x * size, ground.y - up * size);
    let tall = (size * 0.26).clamp(14.0, 28.0);
    let Some(time) = time else {
        art::paint_note(painter, at(0.58, 0.92), tall, false, color, Pose { alpha: 0.9, ..Pose::default() });
        art::paint_note(painter, at(-0.60, 0.78), tall, true, color, Pose { alpha: 0.7, ..Pose::default() });
        return;
    };
    const NOTES: usize = 3;
    const LIFE: f64 = 2.8;
    for i in 0..NOTES {
        let along = time / LIFE + i as f64 / NOTES as f64;
        let (n, t) = (along as u64 + i as u64, along.fract() as f32);
        let side = if n.is_multiple_of(2) { 1.0 } else { -1.0 };
        let out = 0.48 + 0.07 * (n * 7 % 3) as f32 + 0.05 * (t * 2.0 * PI).sin();
        let pose = Pose { alpha: (t * PI).sin().max(0.0).powf(0.5), angle: 0.22 * (t * 3.0 * PI).sin(), ..Pose::default() };
        art::paint_note(painter, at(side * out, 0.6 + 0.5 * t), tall, n.is_multiple_of(3), color, pose);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, artist: &str) -> Playing {
        Playing { title: title.into(), artist: artist.into(), tellable: true }
    }

    struct Clock(Instant);

    impl Clock {
        fn at(&self, seconds: f32) -> Instant {
            self.0 + Duration::from_secs_f32(seconds)
        }
    }

    #[test]
    fn it_dances_through_a_short_gap_only() {
        let (clock, mut jam) = (Clock(Instant::now()), Jam::default());
        assert_eq!(jam.hear(clock.at(0.0), None), None);
        assert!(!jam.on());
        jam.hear(clock.at(1.0), Some(&song("A", "X")));
        assert!(jam.on(), "at once");
        assert_eq!(jam.hear(clock.at(10.0), None), Some(GRACE));
        jam.hear(clock.at(12.5), None);
        assert!(jam.on());
        jam.hear(clock.at(12.75), Some(&song("B", "X")));
        // A new gap has its own three seconds.
        jam.hear(clock.at(14.0), None);
        jam.hear(clock.at(16.75), None);
        assert!(jam.on());
        assert_eq!(jam.hear(clock.at(17.0), None), None);
        assert!(!jam.on());
    }

    #[test]
    fn a_pause_is_not_another_song() {
        let (clock, mut jam) = (Clock(Instant::now()), Jam::default());
        jam.hear(clock.at(0.0), Some(&song("A", "X")));
        assert!(jam.remark(clock.at(4.0)).is_some());
        jam.hear(clock.at(400.0), None);
        jam.hear(clock.at(401.0), Some(&song("A", "X")));
        assert_eq!(jam.remark(clock.at(405.0)), None);
    }

    #[test]
    fn it_speaks_of_songs_rarely() {
        let (clock, mut jam) = (Clock(Instant::now()), Jam::default());
        assert_eq!(jam.hear(clock.at(0.0), Some(&song("A", "X"))), Some(SETTLE));
        assert_eq!(jam.remark(clock.at(1.0)), None, "its name may still change");
        assert_eq!(jam.remark(clock.at(3.0)), Some(Song { title: "A".into(), artist: "X".into(), again: false }));
        assert_eq!(jam.remark(clock.at(4.0)), None, "once");
        // Two hours of songs of three minutes.
        let mut remarks = Vec::new();
        for second in 180..7200u32 {
            let now = clock.at(second as f32);
            jam.hear(now, Some(&song(&format!("Song {}", second / 180), "X")));
            remarks.extend(jam.remark(now).map(|s| (second, s)));
        }
        assert!((10..=20).contains(&remarks.len()), "{}", remarks.len());
        assert!(remarks.windows(2).all(|w| w[1].0 - w[0].0 >= REMARK_EVERY.as_secs() as u32));
        // Never in the middle of a song.
        assert!(remarks.iter().all(|(second, s)| second % 180 == 3 && s.again));
    }

    #[test]
    fn the_same_artist_again_takes_a_name() {
        let (clock, mut jam) = (Clock(Instant::now()), Jam::default());
        jam.hear(clock.at(0.0), Some(&Playing::default()));
        jam.hear(clock.at(9.0), Some(&song("A", "X")));
        jam.hear(clock.at(20.0), Some(&song("B", "Y")));
        assert!(!jam.remark(clock.at(30.0)).unwrap().again);
        jam.hear(clock.at(400.0), Some(&song("C", "Y")));
        assert!(jam.remark(clock.at(410.0)).unwrap().again);
    }

    #[test]
    fn it_keeps_time_and_follows_the_beat_it_hears() {
        let (clock, jam) = (Clock(Instant::now()), Jam::default());
        let mut last = jam.count(clock.at(0.0), None);
        for frame in 1..600u32 {
            let now = jam.count(clock.at(frame as f32 / 60.0), None);
            assert!((now - last - OWN_BPM / 3600.0).abs() < 0.001);
            last = now;
        }
        // A beat comes in: it gets there without a jump or a step back.
        let beat = Beat { bpm: 90.0, at: clock.at(10.3) };
        for frame in 600..900u32 {
            let now = jam.count(clock.at(frame as f32 / 60.0), Some(beat));
            assert!(now > last && now - last < 0.08, "{frame}: {}", now - last);
            last = now;
        }
        let off = (beat.phase(clock.at(899.0 / 60.0)) - last + 0.5).rem_euclid(1.0) - 0.5;
        assert!(off.abs() < 0.05, "{off}");
    }
}
