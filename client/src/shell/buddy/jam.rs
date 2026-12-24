//! The buddy dances to what the player listens to (`services::media`): `Jam`
//! knows whether music is on and when to say something about it, `act` is the
//! dance and `paint_notes` the notes around it. It doesn't hear the music
//! itself, so everybody dances to one steady beat, each temper its own way.

use std::{
    f32::consts::PI,
    time::{Duration, Instant},
};

use banada_core::buddy::{Species, Temper};
use banada_ui::{
    buddy::{self as art, Dressed},
    sprite::Pose,
};
use eframe::egui::{pos2, vec2, Painter, Pos2};

use super::Act;
use crate::services::media::Playing;

/// It dances on through a silence this short: the gap between two songs.
const GRACE: Duration = Duration::from_secs(3);
/// A player names a new song a moment after it starts: wait for that.
const SETTLE: Duration = Duration::from_secs(3);
/// At least this long between two remarks about songs.
const REMARK_EVERY: Duration = Duration::from_secs(6 * 60);
const BEATS_A_SECOND: f64 = 116.0 / 60.0;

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
            self.song = Some((
                Song {
                    title: playing.title.clone(),
                    artist: playing.artist.clone(),
                    again,
                },
                now,
            ));
            // One that comes too soon after a remark goes by without.
            self.told = self
                .remarked
                .is_some_and(|at| now.duration_since(at) < REMARK_EVERY);
        }
        let (_, since) = self.song.as_ref()?;
        (!self.told)
            .then(|| SETTLE.saturating_sub(now.duration_since(*since)))
            .filter(|wait| !wait.is_zero())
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

/// How a buddy dances. Sizes are in its own size, angles in radians.
struct Style {
    /// Beats it takes per beat of the music.
    tempo: f64,
    /// How deep it bobs.
    bob: f32,
    lean: f32,
    sway: f32,
    /// It hops every so many beats, this high.
    hop: (u64, f32),
    /// It turns around every so many beats (0 = never).
    turn: u64,
}

fn style(temper: Temper, species: Species) -> Style {
    let mut s = match temper {
        Temper::Sleepy => Style {
            tempo: 0.5,
            bob: 0.05,
            lean: 0.07,
            sway: 0.02,
            hop: (16, 0.05),
            turn: 0,
        },
        Temper::Nosy => Style {
            tempo: 1.0,
            bob: 0.05,
            lean: 0.09,
            sway: 0.03,
            hop: (16, 0.12),
            turn: 8,
        },
        // Feet on the ground, mostly.
        Temper::Brave => Style {
            tempo: 1.0,
            bob: 0.09,
            lean: 0.05,
            sway: 0.01,
            hop: (8, 0.10),
            turn: 0,
        },
        Temper::Chatty => Style {
            tempo: 1.0,
            bob: 0.07,
            lean: 0.12,
            sway: 0.04,
            hop: (8, 0.13),
            turn: 0,
        },
        Temper::Gremlin => Style {
            tempo: 1.0,
            bob: 0.06,
            lean: 0.14,
            sway: 0.05,
            hop: (8, 0.16),
            turn: 4,
        },
    };
    match species {
        // Low down: they slide more than they tilt.
        _ if species.slides() => {
            (s.lean, s.sway, s.hop.1) = (s.lean * 0.6, s.sway + 0.03, s.hop.1 * 0.6)
        }
        Species::Hare => s.hop = (s.hop.0 / 2, s.hop.1 * 1.4),
        Species::Penguin | Species::Puffin => s.lean *= 1.2,
        Species::Bear | Species::Mammoth | Species::Sloth | Species::Yeti => {
            (s.bob, s.hop.1) = (s.bob * 1.2, s.hop.1 * 0.7)
        }
        _ => {}
    }
    s
}

/// Where it is in its dance at this time. `size`: how large it is drawn.
pub fn act(time: f64, d: &Dressed, size: f32) -> Act {
    let s = style(d.buddy.temper, d.buddy.species);
    let beats = time * BEATS_A_SECOND * s.tempo;
    let (count, phase) = (beats as u64, beats.fract() as f32);
    // To one side on one beat, to the other on the next.
    let side = (phase * PI).sin() * if count.is_multiple_of(2) { 1.0 } else { -1.0 };
    // Down on the beat, up between two.
    let down = 1.0 - (phase * PI).sin();
    let hops = count % s.hop.0 == s.hop.0 - 1;
    Act {
        play: None,
        x: side * s.sway * size,
        lift: if hops {
            (phase * PI).sin() * s.hop.1 * size
        } else {
            0.0
        },
        angle: side * s.lean,
        scale: vec2(1.0 + 0.6 * s.bob * down, 1.0 - s.bob * down),
        away: s.turn > 0 && (count / s.turn) % 2 == 1,
        turned: false,
        extra: None,
        next: 1.0 / 30.0,
    }
}

/// The notes around a buddy of `size` that stands on `ground`, in its glow.
/// `time`: `None` while nothing may move; then two hang still.
pub fn paint_notes(painter: &Painter, d: &Dressed, ground: Pos2, size: f32, time: Option<f64>) {
    let color = art::glow_color(d.buddy.glow);
    let at = |x: f32, up: f32| pos2(ground.x + x * size, ground.y - up * size);
    let tall = (size * 0.26).clamp(14.0, 28.0);
    let Some(time) = time else {
        art::paint_note(
            painter,
            at(0.58, 0.92),
            tall,
            false,
            color,
            Pose {
                alpha: 0.9,
                ..Pose::default()
            },
        );
        art::paint_note(
            painter,
            at(-0.60, 0.78),
            tall,
            true,
            color,
            Pose {
                alpha: 0.7,
                ..Pose::default()
            },
        );
        return;
    };
    const NOTES: usize = 3;
    const LIFE: f64 = 2.8;
    for i in 0..NOTES {
        let along = time / LIFE + i as f64 / NOTES as f64;
        let (n, t) = (along as u64 + i as u64, along.fract() as f32);
        let side = if n.is_multiple_of(2) { 1.0 } else { -1.0 };
        let out = 0.48 + 0.07 * (n * 7 % 3) as f32 + 0.05 * (t * 2.0 * PI).sin();
        let pose = Pose {
            alpha: (t * PI).sin().max(0.0).powf(0.5),
            angle: 0.22 * (t * 3.0 * PI).sin(),
            ..Pose::default()
        };
        art::paint_note(
            painter,
            at(side * out, 0.6 + 0.5 * t),
            tall,
            n.is_multiple_of(3),
            color,
            pose,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::{Buddy, Glow};
    use eframe::egui::Vec2;

    fn song(title: &str, artist: &str) -> Playing {
        Playing {
            title: title.into(),
            artist: artist.into(),
            tellable: true,
        }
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
        assert_eq!(
            jam.remark(clock.at(3.0)),
            Some(Song {
                title: "A".into(),
                artist: "X".into(),
                again: false
            })
        );
        assert_eq!(jam.remark(clock.at(4.0)), None, "once");
        // Two hours of songs of three minutes.
        let mut remarks = Vec::new();
        for second in 180..7200u32 {
            let now = clock.at(second as f32);
            jam.hear(now, Some(&song(&format!("Song {}", second / 180), "X")));
            remarks.extend(jam.remark(now).map(|s| (second, s)));
        }
        assert!((10..=20).contains(&remarks.len()), "{}", remarks.len());
        assert!(remarks
            .windows(2)
            .all(|w| w[1].0 - w[0].0 >= REMARK_EVERY.as_secs() as u32));
        // Never in the middle of a song.
        assert!(remarks
            .iter()
            .all(|(second, s)| second % 180 == 3 && s.again));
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
    fn everybody_dances_and_nobody_leaves_the_floor() {
        for &temper in Temper::ALL {
            for &species in Species::ALL {
                let d = Dressed::plain(Buddy {
                    species,
                    temper,
                    glow: Glow::Mint,
                    accent: Glow::Cyan,
                    aura: None,
                });
                let acts: Vec<Act> = (0..1200)
                    .map(|i| act(1000.0 + f64::from(i) / 30.0, &d, 100.0))
                    .collect();
                assert!(acts.iter().all(|a| a.x.abs() < 10.0
                    && (0.0..30.0).contains(&a.lift)
                    && a.angle.abs() < 0.2));
                assert!(acts
                    .iter()
                    .all(|a| (a.scale - Vec2::splat(1.0)).length() < 0.15));
                assert!(
                    acts.iter().any(|a| a.lift > 1.0)
                        && acts.iter().any(|a| a.angle > 0.02)
                        && acts.iter().any(|a| a.angle < -0.02)
                );
                // Smooth: no jump from one picture to the next.
                for w in acts.windows(2) {
                    assert!(
                        (w[0].x - w[1].x).abs() < 3.0 && (w[0].lift - w[1].lift).abs() < 6.0,
                        "{temper:?} {species:?}"
                    );
                    assert!(
                        (w[0].angle - w[1].angle).abs() < 0.05
                            && (w[0].scale - w[1].scale).length() < 0.05
                    );
                }
            }
        }
    }
}
