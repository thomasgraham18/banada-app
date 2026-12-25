//! The card tables' sounds: Kenney's "Casino Audio" pack (CC0, its licence
//! lies beside the files in `assets/sounds/cards`; `chip-burst` adds a sparkle
//! of our own to them). A table says what happened
//! and when with `play`; the shell's `tick` plays what is due, so no table
//! needs the settings. A PC without a sound card stays silent.

use std::{cell::RefCell, io::Cursor, sync::Arc};

use eframe::egui;
use lewton::inside_ogg::OggStreamReader;

use super::sound::{Player, Song};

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
    /// Chips bursting out: a blackjack.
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
type Take = (Cue, usize, (u8, bool));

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
        let key = (cue, which, (notch, igloo));
        let song = match self.made.iter().find(|m| m.0 == key) {
            Some(m) => m.1.clone(),
            None => {
                let Some(mut song) = decode(takes[which]) else { return };
                let gain = if igloo { igloo_gain(cue, notch) } else { level(notch) };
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
    /// Knocks on the felt, not yet played: hertz and how loud.
    static KNOCKS: RefCell<Vec<(f32, f32)>> = RefCell::default();
}

/// A knock on the felt: a note falling to `pitch` hertz. Made here and not
/// recorded, as the page the owner approved made it.
pub fn knock(pitch: f32, loud: f32) {
    KNOCKS.with_borrow_mut(|k| {
        if k.len() < 4 {
            k.push((pitch, loud));
        }
    });
}

/// The knock's sound: from 1.8 times the note down to it in 50 ms, dying away
/// over 240.
fn thud(pitch: f32, loud: f32) -> Song {
    const RATE: u32 = 44_100;
    let mut phase = 0.0f32;
    let pcm = (0..RATE / 4)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let hertz = pitch * 1.8f32.powf(1.0 - (t / 0.05).min(1.0));
            phase += std::f32::consts::TAU * hertz / RATE as f32;
            // Two milliseconds in, so that it starts without a click.
            let fade = (t / 0.002).min(1.0) * (0.001f32 / loud).powf((t / 0.24).min(1.0));
            (phase.sin() * loud * fade * f32::from(i16::MAX)) as i16
        })
        .collect();
    Song { pcm, rate: RATE, channels: 1 }
}

/// Something happens on a table at egui's time `at`.
pub fn play(cue: Cue, at: f64) {
    QUEUE.with_borrow_mut(|q| q.add(cue, at));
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
            for (pitch, loud) in knocks {
                let loud = (loud * LIFT * level(notch) / level(USUAL_NOTCH)).min(0.9);
                v.send(&Arc::new(thud(pitch, loud)));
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

    #[test]
    fn a_knock_is_short_and_never_clips() {
        let song = thud(110.0, 0.9);
        assert!((song.seconds() - 0.25).abs() < 0.001);
        assert_eq!(song.pcm[0], 0);
        assert!(song.pcm.iter().all(|&s| s.unsigned_abs() < 30_000));
        assert!(song.pcm[song.pcm.len() - 200..].iter().all(|&s| s.unsigned_abs() < 100), "it dies away");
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
