//! The Minecraft page's island: a block broken out, put down or picked. Made
//! by us from code. Takes are used in turn.

use std::{cell::RefCell, sync::Arc};

use banada_ui::island::{Heard, Kind};
use eframe::egui;

use super::{
    card_sounds::{decode, level},
    sound::{Player, Song},
};

macro_rules! takes {
    ($name:literal) => {
        [
            &include_bytes!(concat!("../../../assets/sounds/island/", $name, "-1.ogg"))[..],
            &include_bytes!(concat!("../../../assets/sounds/island/", $name, "-2.ogg"))[..],
            &include_bytes!(concat!("../../../assets/sounds/island/", $name, "-3.ogg"))[..],
        ]
    };
}

/// Sounds that may ring at the same time.
const VOICES: usize = 4;
/// A sound this late is not played any more (the page was left).
const STALE: f64 = 0.35;

/// The three takes of a sound.
fn takes(heard: Heard) -> [&'static [u8]; 3] {
    match (heard.dug, heard.kind) {
        (true, Kind::Ice | Kind::Stone | Kind::Lamp) => takes!("dig-hard"),
        (true, Kind::Snow | Kind::Earth | Kind::Wood) => takes!("dig-soft"),
        (false, Kind::Snow) => takes!("put-snow"),
        (false, Kind::Earth) => takes!("put-earth"),
        (false, Kind::Stone) => takes!("put-stone"),
        (false, Kind::Wood) => takes!("put-wood"),
        (false, Kind::Ice) => takes!("put-ice"),
        (false, Kind::Lamp) => takes!("put-lamp"),
    }
}

/// Breaking is quieter than putting down.
fn loudness(heard: Heard) -> f32 {
    if heard.dug { 0.5 } else { 0.75 }
}

/// How much faster than recorded it plays, `chance` being 0 to 1: a block
/// put on a tower sounds higher, and no two are quite alike.
fn pitch(heard: Heard, chance: f32) -> f32 {
    if heard.dug {
        0.94 + 0.12 * chance
    } else {
        0.96 + 0.025 * f32::from(heard.high.min(6)) + 0.03 * chance
    }
}

/// One channel to two: `faster`, at `gain`, and `pan` to the side. In the
/// middle each side is as loud as `gain` says.
fn placed(song: &Song, faster: f32, gain: f32, pan: f32) -> Song {
    let turn = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
    let sides = [turn.cos(), turn.sin()].map(|side| side * std::f32::consts::SQRT_2 * gain);
    let frames = (song.pcm.len() as f32 / faster) as usize;
    let sample = |i: usize| song.pcm.get(i).map_or(0.0, |&s| f32::from(s));
    let pcm = (0..frames)
        .flat_map(|i| {
            let at = i as f32 * faster;
            let (n, part) = (at as usize, at.fract());
            let s = sample(n) + (sample(n + 1) - sample(n)) * part;
            sides.map(|side| (s * side) as i16)
        })
        .collect();
    Song { pcm, rate: song.rate, channels: 2 }
}

#[derive(Default)]
struct Voices {
    /// What waits, with egui's time it is due.
    asked: Vec<(Heard, f64)>,
    players: Vec<Player>,
    next: usize,
    random: u32,
}

impl Voices {
    fn play(&mut self, heard: Heard, notch: u8) {
        if self.players.len() < VOICES {
            self.players.extend(Player::open());
        }
        if self.players.is_empty() {
            return;
        }
        let Some(song) = self.make(heard, notch) else { return };
        let player = self.next % self.players.len();
        self.players[player].play(&Arc::new(song), 0.0);
    }

    /// The next take of it, as it is to be heard at `notch`.
    fn make(&mut self, heard: Heard, notch: u8) -> Option<Song> {
        self.next = self.next.wrapping_add(1);
        // Xorshift: plenty for a little difference.
        self.random = self.random.max(1);
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        let chance = (self.random % 1000) as f32 / 1000.0;
        let song = decode(takes(heard)[self.next % 3]).filter(|s| s.channels == 1)?;
        Some(placed(&song, pitch(heard, chance), level(notch) * loudness(heard), heard.pan))
    }

    /// Takes out what is due at `now`, and says when the next one is.
    fn due(&mut self, now: f64) -> (Vec<Heard>, Option<f64>) {
        let due = self.asked.iter().filter(|a| a.1 <= now && now - a.1 < STALE).map(|a| a.0).collect();
        self.asked.retain(|a| a.1 > now);
        (due, self.asked.iter().map(|a| a.1).reduce(f64::min))
    }
}

thread_local! {
    // The UI thread's alone: the page is drawn and ticked there.
    static VOICES_NOW: RefCell<Voices> = RefCell::default();
}

/// Something is heard, `heard.after` seconds after `now` (egui's time).
pub fn play(heard: Heard, now: f64) {
    VOICES_NOW.with_borrow_mut(|v| v.asked.push((heard, now + heard.after)));
}

/// Every frame: play what is due at `notch` (`None`: switched off).
pub fn tick(ctx: &egui::Context, notch: Option<u8>) {
    let now = ctx.input(|i| i.time);
    let next = VOICES_NOW.with_borrow_mut(|v| {
        let (due, next) = v.due(now);
        if let Some(notch) = notch {
            due.into_iter().for_each(|heard| v.play(heard, notch));
        }
        next
    });
    if let Some(next) = next {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((next - now).max(0.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_take_is_a_short_sound() {
        for kind in [Kind::Snow, Kind::Earth, Kind::Ice, Kind::Stone, Kind::Wood, Kind::Lamp] {
            for dug in [false, true] {
                for take in takes(Heard { dug, kind, after: 0.0, high: 0, pan: 0.0 }) {
                    let song = decode(take).expect("an ogg file");
                    assert_eq!(song.channels, 1);
                    assert!(song.seconds() > 0.02 && song.seconds() < 1.0, "{kind:?}: {}", song.seconds());
                }
            }
        }
    }

    #[test]
    fn a_block_is_heard_when_it_lands() {
        let mut voices = Voices::default();
        let heard = Heard { dug: false, kind: Kind::Wood, after: 0.11, high: 0, pan: 0.0 };
        voices.asked.push((heard, 1.11));
        assert_eq!(voices.due(1.0), (Vec::new(), Some(1.11)));
        assert_eq!(voices.due(1.12), (vec![heard], None));
    }

    #[test]
    fn higher_blocks_sound_higher_and_sides_differ() {
        let put = |high| Heard { dug: false, kind: Kind::Ice, after: 0.0, high, pan: 0.0 };
        assert!(pitch(put(0), 0.0) < pitch(put(3), 0.0) && pitch(put(6), 0.0) == pitch(put(9), 0.0));
        let song = Song { pcm: vec![10_000; 100], rate: 44_100, channels: 1 };
        let middle = placed(&song, 1.0, 0.5, 0.0);
        assert_eq!((middle.pcm.len(), middle.channels), (200, 2));
        assert!((middle.pcm[0] - 5000).abs() < 3 && (middle.pcm[1] - 5000).abs() < 3);
        let left = placed(&song, 2.0, 0.5, -0.6);
        assert!(left.pcm.len() == 100 && left.pcm[0] > 2 * left.pcm[1] && left.pcm[1] > 0);
        // The loudest take, on the loudest notch, all the way to one side.
        for kind in [Kind::Snow, Kind::Earth, Kind::Ice, Kind::Stone, Kind::Wood, Kind::Lamp] {
            for take in takes(Heard { kind, ..put(0) }) {
                let peak = decode(take).unwrap().pcm.iter().map(|s| f32::from(s.unsigned_abs())).fold(0.0, f32::max);
                assert!(peak * 0.75 * 1.35 < 32_767.0, "{kind:?}: {peak}");
            }
        }
    }

    /// Plays the real island and writes down what its outputs would play:
    /// `BANADA_ISLAND_SOUNDS=<file.wav> cargo test -p client --bin banada island_sounds -- --ignored`
    #[test]
    #[ignore = "writes a file to listen to"]
    fn write_it_down() {
        use banada_ui::island::{Isle, Spot, Thing};
        use eframe::egui::{vec2, PointerButton as B};
        const RATE: usize = 44_100;
        let things = [
            Thing { who: "tree".into(), spot: Spot::new(5, 1, 118.0, 128.0), gives: Some(Kind::Wood) },
            Thing { who: "fire".into(), spot: Spot::new(2, 2, 100.0, 70.0), gives: Some(Kind::Lamp) },
        ];
        let mut isle = Isle::default();
        isle.build(1.0, 0.0, false);
        // When, which button, on which column.
        let mut steps: Vec<(f64, B, (usize, usize))> = Vec::new();
        let mut t = 0.4;
        let mut then = |gap: f64, button, at| {
            steps.push((t, button, at));
            t += gap;
        };
        for at in [(1, 5), (2, 5), (3, 5), (5, 3)] {
            then(0.35, B::Primary, at); // snow, left to right
        }
        (0..5).for_each(|_| then(0.3, B::Secondary, (3, 3))); // a tower, climbing
        then(0.5, B::Primary, (3, 3));
        for from in [(1, 6), (5, 1), (2, 2)] {
            then(0.45, B::Middle, from); // ice, the tree's wood, the fire's lamp
            for at in [(1, 5), (3, 5), (5, 3), (6, 2)] {
                then(0.3, B::Secondary, at);
            }
            then(0.4, B::Primary, (6, 2));
            then(0.6, B::Primary, (1, 5));
        }
        let mut voices = Voices::default();
        let mut mix = vec![0.0f32; ((t + 1.0) * RATE as f64) as usize * 2];
        let mut playing: [Option<(usize, Song)>; VOICES] = Default::default();
        // An output plays its sound until the next one it is given.
        let lay = |mix: &mut [f32], sound: Option<(usize, Song)>, end: usize| {
            if let Some((start, song)) = sound {
                assert_eq!(song.rate as usize, RATE);
                let room = &mut mix[start * 2..end * 2];
                room.iter_mut().zip(&song.pcm).for_each(|(m, &s)| *m += f32::from(s));
            }
        };
        for (at, button, (x, y)) in steps {
            let high = isle.land.tall(x, y);
            // On its body if something stands there.
            let up = if things.iter().any(|t| (t.spot.x, t.spot.y) == (x, y)) { 40.0 } else { 14.0 };
            let p = banada_ui::island::at(x, y, f32::from(high)) + vec2(5.0, -up);
            let heard = isle.press(button, p, &things, at, true);
            isle.hold(None, |_| false, &things, at, true);
            let heard = heard.unwrap_or_else(|| panic!("nothing heard at {at} on {x},{y}"));
            let song = voices.make(heard, 2).unwrap();
            let start = ((at + heard.after) * RATE as f64) as usize;
            let output = voices.next % VOICES;
            lay(&mut mix, playing[output].replace((start, song)), start);
        }
        let end = mix.len() / 2;
        playing.into_iter().for_each(|last| lay(&mut mix, last, end));
        assert!(mix.iter().all(|s| s.abs() < 32_767.0), "too loud together");
        // `sound::wav` writes one channel at a rate of its own: say what this is.
        let mut file = crate::services::sound::wav(&mix.iter().map(|&s| s as i16).collect::<Vec<_>>());
        file[22] = 2;
        file[24..28].copy_from_slice(&(RATE as u32).to_le_bytes());
        file[28..32].copy_from_slice(&(RATE as u32 * 4).to_le_bytes());
        file[32] = 4;
        std::fs::write(std::env::var("BANADA_ISLAND_SOUNDS").unwrap(), file).unwrap();
    }
}
