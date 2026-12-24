//! The buddies' voices: short made-up words ("Driftish") under the speech tag,
//! Mr. Walrus at his table, and Hunter's rare remarks. A page says what
//! happens; the shell's `tick` plays it, never over another voice and never
//! the same thing again soon. The recordings are packed in by `build.rs`
//! where the building PC has them; without them everything here is silent.

use std::{
    cell::RefCell,
    collections::{hash_map::DefaultHasher, HashMap},
    hash::{Hash, Hasher},
    sync::Arc,
    time::Duration,
};

use banada_core::buddy::Species;
use eframe::egui;

use super::{
    card_sounds::{decode, level},
    sound::{Player, Song},
};

include!(concat!(env!("OUT_DIR"), "/voices.rs"));

/// Is there anybody to hear?
pub const HAVE: bool = !CLIPS.is_empty();

pub const WALRUS: &str = "mr-walrus";
pub const ELLIE: &str = "ellie";
const HUNTER: &str = "hunter";

/// Which voice a buddy of this kind has (the voice plan's table).
pub fn of(species: Species) -> &'static str {
    use Species::*;
    match species {
        Bear | Mammoth | Yeti => "john-north",
        Dragon | Kraken | Megalodon | Fenrir => "burnt-umber",
        Minotaur | Cerberus | Trex => "dublin-grit",
        Otter | Seal | Narwhal => "mick",
        Gremlin | Sabertooth => "northern-terry",
        Owl | Sloth | Griffin => "cornelius",
        Hare | Lynx | Puffin => "taylor",
        Nessie | Phoenix | Mothman => "laura",
        Fox | Penguin => "elowen",
        Crab => "jimbo",
        Reindeer => "josh",
    }
}

/// What there is to say.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Line {
    Hello,
    Packs,
    Installing,
    Chatter,
    Asleep,
    Broke,
    FriendIn,
    Fed,
    /// Mr. Walrus: cards are dealt, and the player wins.
    Deal,
    YouWin,
    // Ellie's own.
    CaughtSinging,
    BellyRubs,
    HooahAgain,
    // Hunter's.
    Hooah,
    Jersey,
    BackAtTheTable,
    Hatched,
    Gabagool,
    Penguins,
    Egg,
}

impl Line {
    /// The starts of its recordings' names.
    fn names(self) -> &'static [&'static str] {
        match self {
            Line::Hello => &["a01", "a02", "a03"],
            Line::Packs => &["a04", "a05", "a06"],
            Line::Installing => &["a07", "a08"],
            Line::Chatter => &["a26", "a09", "a30", "a27", "a31"],
            Line::Asleep => &["a11", "a12"],
            Line::Broke => &["a13", "a14"],
            Line::FriendIn => &["a15", "a16"],
            Line::Fed => &["a21", "a22"],
            Line::Deal => &["b03"],
            Line::YouWin => &["b10"],
            Line::CaughtSinging => &["1"],
            Line::BellyRubs => &["3"],
            Line::HooahAgain => &["5"],
            Line::Hooah => &["hooah"],
            Line::Jersey => &["jersey"],
            Line::BackAtTheTable => &["card-table"],
            Line::Hatched => &["new-hatch"],
            Line::Gabagool => &["feeding"],
            Line::Penguins => &["penguins"],
            Line::Egg => &["egg"],
        }
    }
}

/// A voice does not say the same kind of thing again sooner than this.
const REPEAT: f64 = 120.0;
/// Quiet between two voices.
const BREATH: f64 = 3.0;

#[derive(Default)]
struct Cast {
    queued: Option<(&'static str, Line)>,
    said: HashMap<(&'static str, Line), f64>,
    /// Nobody speaks before this.
    free_at: f64,
    /// The speech tag that was last heard.
    tag: u64,
    turn: HashMap<(&'static str, Line), usize>,
    dice: u64,
    /// When Hunter was last looked at, and when he may speak.
    hunter_seen: f64,
    hunter_next: f64,
    table_seen: Option<f64>,
    home_seen: Option<f64>,
    /// When Ellie answers Hunter's "hooah".
    answer_at: Option<f64>,
}

impl Cast {
    /// One time in `n`.
    fn one_in(&mut self, n: u64) -> bool {
        // xorshift: nothing here needs better.
        let mut x = self.dice | 1;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.dice = x;
        x.is_multiple_of(n)
    }

    fn say(&mut self, voice: &'static str, line: Line, now: f64) {
        let again = self.said.get(&(voice, line)).is_some_and(|at| now - at < REPEAT);
        if self.queued.is_none() && now >= self.free_at && !again {
            self.queued = Some((voice, line));
            self.said.insert((voice, line), now);
        }
    }

    /// The recording to play for `line`, the takes in turn.
    fn pick<'a>(&mut self, clips: &[(&str, &str, &'a [u8])], voice: &'static str, line: Line) -> Option<&'a [u8]> {
        let named = |name: &str| line.names().iter().position(|n| name == *n || name.strip_prefix(n).is_some_and(|r| r.starts_with('-')));
        let mut takes: Vec<_> = clips.iter().filter(|c| c.0 == voice).filter_map(|c| named(c.1).map(|at| (at, c.2))).collect();
        takes.sort_by_key(|t| t.0);
        let turn = self.turn.entry((voice, line)).or_default();
        let take = takes.get(*turn % takes.len().max(1))?.1;
        *turn += 1;
        Some(take)
    }

    /// Brick by Brick is on screen, where Hunter watches.
    fn hunter_watching(&mut self, now: f64) {
        if now - self.hunter_seen > 5.0 {
            self.hunter_next = now + 20.0;
        }
        self.hunter_seen = now;
        if now < self.hunter_next {
            return;
        }
        self.hunter_next = now + 90.0;
        if self.one_in(200) {
            self.say(HUNTER, Line::Egg, now);
        } else if self.one_in(8) {
            self.say(HUNTER, Line::Jersey, now);
        } else if self.one_in(3) {
            self.say(HUNTER, Line::Hooah, now);
        }
    }

    /// The card table is on screen; rarely a word on coming back to it.
    fn card_table(&mut self, now: f64) {
        let back = self.table_seen.is_some_and(|at| now - at > 600.0);
        self.table_seen = Some(now);
        if back && self.one_in(4) {
            self.say(HUNTER, Line::BackAtTheTable, now);
        }
    }

    /// Home is on screen, with a penguin or without.
    fn home(&mut self, penguin: bool, now: f64) {
        let arrived = self.home_seen.is_none_or(|at| now - at > 60.0);
        self.home_seen = Some(now);
        if arrived && penguin && self.one_in(8) {
            self.say(HUNTER, Line::Penguins, now);
        } else if arrived && self.one_in(10) {
            self.say(ELLIE, Line::CaughtSinging, now);
        }
    }

    /// `voice` has begun `line`, over at `until`.
    fn began(&mut self, voice: &str, line: Line, until: f64) {
        self.free_at = until + BREATH;
        // Now and then she has had enough of it. Rare, so it stays funny.
        if voice == HUNTER && line == Line::Hooah && self.one_in(3) {
            self.answer_at = Some(until + 1.2);
        }
    }

    /// What is to be played at `now`.
    fn due(&mut self, now: f64) -> Option<(&'static str, Line)> {
        if self.answer_at.is_some_and(|at| now >= at) {
            self.answer_at = None;
            self.queued = None;
            return Some((ELLIE, Line::HooahAgain));
        }
        self.queued.take()
    }

    fn tag(&mut self, voice: &'static str, words: &str, line: Line, now: f64) {
        let mut hasher = DefaultHasher::new();
        (voice, words).hash(&mut hasher);
        let tag = hasher.finish();
        if tag != self.tag {
            self.tag = tag;
            self.say(voice, line, now);
        }
    }
}

thread_local! {
    // The UI thread's alone.
    static CAST: RefCell<Cast> = RefCell::default();
    static MOUTH: RefCell<Option<Player>> = RefCell::default();
}

fn cast(f: impl FnOnce(&mut Cast)) {
    if HAVE {
        CAST.with_borrow_mut(f);
    }
}

/// Something worth saying, at egui's time `now`.
pub fn say(voice: &'static str, line: Line, now: f64) {
    cast(|c| c.say(voice, line, now));
}

/// A speech tag shows `words`: heard once, when the words are new.
pub fn tag(voice: &'static str, words: &str, line: Line, now: f64) {
    cast(|c| c.tag(voice, words, line, now));
}

/// Mr. Walrus says it one time in `n`.
pub fn walrus(line: Line, n: u64, now: f64) {
    cast(|c| {
        if c.one_in(n) {
            c.say(WALRUS, line, now);
        }
    });
}

/// One of Hunter's lines, one time in `n`.
pub fn hunter(line: Line, n: u64, now: f64) {
    cast(|c| {
        if c.one_in(n) {
            c.say(HUNTER, line, now);
        }
    });
}

pub fn hunter_watching(now: f64) {
    cast(|c| c.hunter_watching(now));
}

pub fn card_table(now: f64) {
    cast(|c| c.card_table(now));
}

pub fn home(penguin: bool, now: f64) {
    cast(|c| c.home(penguin, now));
}

/// Ellie is rubbed; sometimes she says so herself.
pub fn belly_rub(now: f64) {
    cast(|c| {
        if c.one_in(3) {
            c.say(ELLIE, Line::BellyRubs, now);
        }
    });
}

/// Say hello now, whatever was said before: a newly picked volume.
pub fn sample(voice: &'static str, now: f64) {
    cast(|c| (c.queued, c.free_at) = (Some((voice, Line::Hello)), now));
}

/// Every frame: play what waits, at `notch` (`None`: switched off, or nobody
/// is at the window). `rude`: Hunter's crude one may be heard.
pub fn tick(ctx: &egui::Context, notch: Option<u8>, rude: bool) {
    let now = ctx.input(|i| i.time);
    if let Some(at) = CAST.with_borrow(|c| c.answer_at) {
        ctx.request_repaint_after(Duration::from_secs_f64((at - now).max(0.0)));
    }
    let Some((voice, line, bytes)) = CAST.with_borrow_mut(|c| {
        let (voice, line) = c.due(now)?;
        notch?;
        if line == Line::Egg && !rude {
            return None;
        }
        Some((voice, line, c.pick(CLIPS, voice, line)?))
    }) else {
        return;
    };
    let (Some(mut song), Some(notch)) = (decode(bytes), notch) else { return };
    let gain = level(notch);
    song.pcm.iter_mut().for_each(|s| *s = (f32::from(*s) * gain) as i16);
    let song: Arc<Song> = Arc::new(song);
    CAST.with_borrow_mut(|c| c.began(voice, line, now + song.seconds()));
    if CAST.with_borrow(|c| c.answer_at).is_some() {
        ctx.request_repaint();
    }
    MOUTH.with_borrow_mut(|m| {
        *m = m.take().or_else(Player::open);
        if let Some(player) = m {
            player.play(&song, 0.0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the recordings are packed in, each must be one that plays, and
    /// every kind of buddy must have a voice among them.
    #[test]
    fn the_packed_voices_are_sounds() {
        for clip in CLIPS {
            assert!(decode(clip.2).is_some_and(|song| song.seconds() > 0.05), "{} {}", clip.0, clip.1);
        }
        for &species in Species::ALL.iter().filter(|_| HAVE) {
            assert!(Cast::default().pick(CLIPS, of(species), Line::Hello).is_some(), "{species:?}");
        }
    }

    #[test]
    fn takes_go_in_turn_and_only_the_right_voices() {
        let clips: &[(&str, &str, &[u8])] = &[("mick", "a02-hello", b"2"), ("mick", "a01-hello", b"1"), ("josh", "a01-hello", b"j"), ("hunter", "eggs", b"no")];
        let mut cast = Cast::default();
        let next = |cast: &mut Cast| cast.pick(clips, "mick", Line::Hello).map(<[u8]>::to_vec);
        assert_eq!([next(&mut cast), next(&mut cast), next(&mut cast)], [Some(b"1".to_vec()), Some(b"2".to_vec()), Some(b"1".to_vec())]);
        assert_eq!(cast.pick(clips, "hunter", Line::Egg), None, "a longer name is another recording");
        assert_eq!(cast.pick(clips, "laura", Line::Hello), None);
    }

    #[test]
    fn ellie_answers_a_hooah_after_it_now_and_then() {
        let mut cast = Cast::default();
        let answered = (0..300)
            .filter(|_| {
                cast.began(HUNTER, Line::Hooah, 10.0);
                assert_eq!(cast.due(10.5), None, "not over him");
                cast.due(12.0) == Some((ELLIE, Line::HooahAgain))
            })
            .count();
        assert!((40..200).contains(&answered), "{answered}");
    }

    #[test]
    fn a_tag_is_heard_once_and_not_too_often() {
        let mut cast = Cast::default();
        cast.tag("mick", "Hello!", Line::Hello, 10.0);
        assert_eq!(cast.queued.take(), Some(("mick", Line::Hello)));
        cast.tag("mick", "Hello!", Line::Hello, 500.0);
        assert_eq!(cast.queued, None, "the same tag, still there");
        cast.tag("mick", "Hi again!", Line::Hello, 60.0);
        assert_eq!(cast.queued, None, "too soon after the last hello");
        cast.tag("mick", "Lovely day.", Line::Chatter, 60.0);
        assert_eq!(cast.queued, Some(("mick", Line::Chatter)));
    }
}
