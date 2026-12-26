//! The card tables' sounds: Kenney's "Casino Audio" pack (CC0, its licence
//! lies beside the files in `assets/sounds/cards`; `chip-burst` adds a sparkle
//! of our own to them). A table says what happened
//! and when with `play`; the shell's `tick` plays what is due, so no table
//! needs the settings. A PC without a sound card stays silent.

use std::{cell::{Cell, RefCell}, io::Cursor, sync::Arc};

use eframe::egui;
use lewton::inside_ogg::OggStreamReader;

use super::{
    felt_knock,
    sound::{Player, Song},
    thock,
};

/// What happened on the table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cue {
    Shuffle,
    /// A card slides out.
    Deal,
    /// A card turns over.
    Turn,
    /// Chips put down.
    Bet,
    /// Chips swept off, or back to their owner.
    Sweep,
    /// Winnings.
    Win,
    /// The sound of a blackjack.
    Burst,
    /// Won chips landing on your stack.
    Land,
}

macro_rules! files {
    ($($name:literal),*) => { &[$(include_bytes!(concat!("../../../assets/sounds/cards/", $name, ".ogg")) as &[u8]),*] };
}

impl Cue {
    const ALL: [Cue; 8] = [Cue::Shuffle, Cue::Deal, Cue::Turn, Cue::Bet, Cue::Sweep, Cue::Win, Cue::Burst, Cue::Land];

    /// A card's own sound; the others are chips and shells.
    fn is_card(self) -> bool {
        matches!(self, Cue::Shuffle | Cue::Deal | Cue::Turn)
    }

    /// The takes of this sound, played in turn so that no two in a row are alike.
    fn takes(self) -> &'static [&'static [u8]] {
        match self {
            Cue::Shuffle => files!("card-shuffle"),
            Cue::Deal => files!("card-slide-1", "card-slide-2", "card-slide-3", "card-slide-4"),
            Cue::Turn => files!("card-place-1", "card-place-2", "card-place-3"),
            Cue::Bet => files!("chip-lay-1", "chip-lay-2", "chip-lay-3"),
            Cue::Sweep => files!("chips-collide-1", "chips-collide-2"),
            Cue::Win => files!("chips-handle-1", "chips-handle-5"),
            Cue::Burst => files!("chip-burst"),
            Cue::Land => files!("chips-land-1", "chips-land-2", "chips-land-3"),
        }
    }
}

/// The volume's notches, and the one a new player is on.
pub const NOTCHES: usize = 5;
pub const USUAL_NOTCH: u8 = 2;

/// How loud notch `n` is, as a share of the recording. The last one stays under
/// full scale: a table's sounds, the music and a voice add up (`balance`).
pub(super) fn level(notch: u8) -> f32 {
    [0.12, 0.25, 0.45, 0.62, 0.8][usize::from(notch).min(NOTCHES - 1)]
}

/// Igloo 21 is mixed to the page it was approved on: how loud each sound is
/// there at the usual notch, where the browser's limiter lifts all it is given
/// a little (as `mixer` does). The other notches scale as everywhere.
fn igloo_gain(cue: Cue, notch: u8) -> f32 {
    let usual = match cue {
        Cue::Deal | Cue::Turn => 0.3,
        Cue::Bet | Cue::Win | Cue::Sweep => 0.35,
        Cue::Burst | Cue::Land | Cue::Shuffle => 0.45,
    };
    // Chips fall on the song and a win's last hit: turned up all the way they
    // leave those room, or the sum would clip.
    let most = if matches!(cue, Cue::Deal | Cue::Turn) { 1.0 } else { 0.6 };
    (usual * LIFT * level(notch) / level(USUAL_NOTCH)).min(most)
}

/// 1.6 dB.
const LIFT: f32 = 1.2;

/// Two of one sound closer than this are heard as one.
const APART: f64 = 0.045;
/// A sound this late is not played any more (the window was away).
const STALE: f64 = 0.35;
/// No more than this wait at once.
const MOST: usize = 32;
/// Sounds that may ring at the same time.
const VOICES: usize = 6;

/// What waits to be played, by egui's time.
#[derive(Default)]
struct Queue {
    due: Vec<(f64, Cue)>,
}

impl Queue {
    fn add(&mut self, cue: Cue, at: f64) {
        if self.due.len() < MOST && !self.due.iter().any(|&(t, c)| c == cue && (t - at).abs() < APART) {
            self.due.push((at, cue));
        }
    }

    /// Takes what is due at `now`, and says when the next one is.
    fn take(&mut self, now: f64) -> (Vec<Cue>, Option<f64>) {
        let ready = self.due.iter().filter(|&&(t, _)| t <= now && now - t < STALE).map(|&(_, c)| c).collect();
        self.due.retain(|&(t, _)| t > now);
        (ready, self.due.iter().map(|&(t, _)| t).reduce(f64::min))
    }
}

/// A take of a sound at a volume: its notch, and whether it is Igloo 21's.
type Take = (Cue, (usize, usize), (u8, bool));

// Classic B. Pair a recording with a small independent speed and level change.
// Keep the number of cached combinations bounded even at a busy table.
const CLASSIC: [(f32, f32); 5] = [(1.0, 0.0), (0.992, -0.35), (1.008, 0.25), (0.996, -0.2), (1.004, 0.35)];

fn classic(song: &mut Song, variation: usize) -> f32 {
    let (speed, db) = CLASSIC[variation];
    if speed != 1.0 {
        let channels = usize::from(song.channels);
        let frames = song.pcm.len() / channels;
        let mut pcm = Vec::with_capacity((frames as f32 / speed).ceil() as usize * channels);
        for i in 0..(frames as f32 / speed) as usize {
            let at = i as f32 * speed;
            let first = at as usize * channels;
            for ch in 0..channels {
                let a = f32::from(song.pcm[first + ch]);
                let b = f32::from(song.pcm.get(first + ch + channels).copied().unwrap_or(0));
                pcm.push((a + (b - a) * at.fract()) as i16);
            }
        }
        song.pcm = pcm;
    }
    10f32.powf(db / 20.0)
}

#[derive(Default)]
struct Voices {
    players: Vec<Player>,
    next: usize,
    take: [usize; Cue::ALL.len()],
    chips: super::chip_sounds::Maker,
    /// The decoded takes at the volume they were last asked for.
    made: Vec<(Take, Arc<Song>)>,
}

impl Voices {
    /// Play a made sound on the next player in turn.
    fn send(&mut self, song: &Arc<Song>) {
        if self.players.len() < VOICES {
            self.players.extend(Player::open());
        }
        if !self.players.is_empty() {
            self.next = (self.next + 1) % self.players.len();
            self.players[self.next].play(song, 0.0);
        }
    }

    fn play(&mut self, cue: Cue, notch: u8, igloo: bool) {
        if self.players.len() < VOICES {
            self.players.extend(Player::open());
        }
        if self.players.is_empty() {
            return;
        }
        let takes = cue.takes();
        let turn = &mut self.take[cue as usize];
        let which = *turn % takes.len();
        *turn += 1;
        let variation = if cue.is_card() || cue == Cue::Burst { 0 } else { (*turn - 1) % CLASSIC.len() };
        let key = (cue, (which, variation), (notch, igloo));
        let song = match self.made.iter().find(|m| m.0 == key) {
            Some(m) => m.1.clone(),
            None => {
                let Some(mut song) = decode(takes[which]) else { return };
                let gain = classic(&mut song, variation) * if igloo { igloo_gain(cue, notch) } else { level(notch) };
                song.pcm.iter_mut().for_each(|s| *s = (f32::from(*s) * gain) as i16);
                let song = Arc::new(song);
                self.made.retain(|m| m.0 .0 != cue || m.0 .2 == key.2);
                self.made.push((key, song.clone()));
                song
            }
        };
        self.next = (self.next + 1) % self.players.len();
        self.players[self.next].play(&song, 0.0);
    }
}

pub(super) fn decode(bytes: &[u8]) -> Option<Song> {
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).ok()?;
    let (rate, channels) = (reader.ident_hdr.audio_sample_rate, u16::from(reader.ident_hdr.audio_channels));
    let mut pcm = Vec::new();
    while let Some(packet) = reader.read_dec_packet_itl().ok()? {
        pcm.extend(packet);
    }
    Some(Song { pcm, rate, channels })
}

thread_local! {
    // The UI thread's alone: tables are drawn and ticked there.
    static QUEUE: RefCell<Queue> = RefCell::default();
    static PLAYING: RefCell<Voices> = RefCell::default();
    /// Knocks on the felt, not yet played: which part, the near half, how hard.
    static KNOCKS: RefCell<Vec<(usize, bool, f32)>> = RefCell::default();
    /// How many knocks there have been: each is made a little differently.
    static KNOCKED: Cell<u32> = const { Cell::new(0) };
}

/// A knock on part `step` of the table (`felt_knock`), `soft` under 1 in a
/// fast run.
pub fn knock(step: usize, near: bool, soft: f32) {
    KNOCKS.with_borrow_mut(|k| {
        if k.len() < 4 {
            k.push((step, near, soft));
        }
    });
}

/// The knock as it is played at `notch`.
fn thud(step: usize, near: bool, soft: f32, notch: u8, turn: u32) -> Song {
    let gain = soft * level(notch) / level(USUAL_NOTCH);
    let pcm = felt_knock::knock(step, near, turn).into_iter().map(|s| ((s * gain).clamp(-0.95, 0.95) * f32::from(i16::MAX)) as i16).collect();
    Song { pcm, rate: thock::RATE, channels: 1 }
}

/// Something happens on a table at egui's time `at`.
pub fn play(cue: Cue, at: f64) {
    QUEUE.with_borrow_mut(|q| q.add(cue, at));
}

/// What waits to be heard comes `by` seconds sooner, with the table it
/// belongs to.
pub fn hasten(by: f64) {
    QUEUE.with_borrow_mut(|q| q.due.iter_mut().for_each(|(at, _)| *at -= by));
}

/// Every frame: play what is due, the cards at the notch `cards` and the chips
/// at `chips` (`None`: muted), `igloo` saying that Igloo 21 is on screen.
pub fn tick(ctx: &egui::Context, cards: Option<u8>, chips: Option<u8>, igloo: bool) {
    let now = ctx.input(|i| i.time);
    let (ready, next) = QUEUE.with_borrow_mut(|q| q.take(now));
    let knocks = KNOCKS.take();
    let handled = super::chip_sounds::take();
    if let Some(notch) = chips {
        PLAYING.with_borrow_mut(|v| {
            for (step, near, soft) in knocks {
                let turn = KNOCKED.get();
                KNOCKED.set(turn.wrapping_add(1));
                v.send(&Arc::new(thud(step, near, soft, notch, turn)));
            }
            for (what, count, force) in handled {
                let song = v.chips.make(what, count, force, igloo_gain(Cue::Bet, notch));
                v.send(&Arc::new(song));
            }
        });
    }
    PLAYING.with_borrow_mut(|v| {
        for cue in ready {
            if let Some(notch) = if cue.is_card() { cards } else { chips } {
                v.play(cue, notch, igloo);
            }
        }
    });
    if let Some(next) = next {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((next - now).max(0.0)));
    }
}

/// Whether a card or chip sound waits to be played by egui's time `by`.
pub fn due_by(by: f64) -> bool {
    QUEUE.with_borrow(|q| q.due.iter().any(|&(at, _)| at <= by))
}

/// What waits, for the tests of the tables.
#[cfg(test)]
pub fn waiting() -> Vec<(f64, Cue)> {
    QUEUE.with_borrow_mut(|q| std::mem::take(&mut q.due))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_retains_the_first_take_and_keeps_the_pitch_close() {
        for bytes in Cue::Bet.takes() {
            let original = decode(bytes).unwrap();
            for i in 0..CLASSIC.len() {
                let mut song = decode(bytes).unwrap();
                let gain = classic(&mut song, i);
                assert!((0.949..1.042).contains(&gain));
                assert!((song.seconds() / original.seconds() - 1.0).abs() < 0.009);
                if i == 0 { assert_eq!(song.pcm, original.pcm); }
            }
        }
    }

    #[test]
    fn every_take_is_a_sound() {
        for cue in Cue::ALL {
            for take in cue.takes() {
                let song = decode(take).expect("an ogg file");
                assert!(song.seconds() > 0.05 && song.seconds() < 4.0, "{cue:?} {}", song.seconds());
            }
        }
    }

    #[test]
    fn at_the_igloo_the_usual_notch_is_the_pages_mix() {
        assert_eq!(igloo_gain(Cue::Deal, USUAL_NOTCH), 0.3 * LIFT);
        assert_eq!(igloo_gain(Cue::Burst, USUAL_NOTCH), 0.45 * LIFT);
        assert!((igloo_gain(Cue::Deal, 4) - 0.3 * LIFT * level(4) / level(USUAL_NOTCH)).abs() < 1e-6);
        assert!(Cue::ALL.iter().all(|&cue| igloo_gain(cue, 4) <= 1.0), "the samples would clip");
    }

    #[test]
    fn a_sound_waits_for_its_time_and_doubles_are_one() {
        let mut queue = Queue::default();
        queue.add(Cue::Bet, 1.0);
        queue.add(Cue::Bet, 1.01);
        queue.add(Cue::Win, 2.0);
        assert_eq!(queue.take(0.5), (vec![], Some(1.0)));
        assert_eq!(queue.take(1.0), (vec![Cue::Bet], Some(2.0)));
        // Long past: dropped, not played late.
        assert_eq!(queue.take(9.0), (vec![], None));
    }

    /// Muting the one leaves the other as it was.
    #[test]
    fn cards_and_chips_are_muted_apart() {
        let heard = |cue, cards, chips| {
            crate::services::tape::start();
            let ctx = egui::Context::default();
            for frame in 0..30 {
                let now = 1.0 + f64::from(frame) / 60.0;
                let input = egui::RawInput { time: Some(now), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    if frame == 1 {
                        play(cue, now);
                    }
                    crate::services::tape::at(now, "all");
                    tick(ui.ctx(), cards, chips, false);
                });
                out.textures_delta.clear();
            }
            crate::services::tape::at(2.0, "end");
            crate::services::tape::take().buses.remove("all").is_some_and(|b| b.iter().any(|f| f[0].abs() > 0.001))
        };
        for cue in Cue::ALL {
            let card = matches!(cue, Cue::Shuffle | Cue::Deal | Cue::Turn);
            assert_eq!((heard(cue, Some(2), None), heard(cue, None, Some(2))), (card, !card), "{cue:?}");
        }
    }
}
