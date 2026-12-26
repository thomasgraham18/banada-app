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

use banada_core::buddy::{Buddy, Species, Stage, Temper, Voice};
use eframe::egui;

use super::{
    card_sounds::{decode, level},
    mixer, said,
    sound::{Player, Song},
};

include!(concat!(env!("OUT_DIR"), "/voices.rs"));

/// Is there anybody to hear?
pub const HAVE: bool = !CLIPS.is_empty();

pub const WALRUS: &str = "mr-walrus";
pub const ELLIE: &str = "ellie";
const HUNTER: &str = "hunter";
pub const TOUR: &str = "walrus-tour";
const NANA: &str = "nana-moss";
#[allow(dead_code)] // Their exchanges are silent while Hunter is off Home; the recordings stay.
const SIBLINGS: &str = "siblings";
/// Between the two of them.
const GAP_SECS: f64 = 0.35;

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

/// Where a picked voice's recordings lie: `voices/<folder>/`.
fn folder(voice: Voice) -> &'static str {
    match voice {
        Voice::SouthernWoman => "buddy-sw",
        Voice::GravellyWoman => "buddy-lg",
        Voice::Diva => "buddy-dv",
        Voice::CanadianWoman => "buddy-ca",
        Voice::AtlanticMan => "buddy-at",
        Voice::SouthernMan => "buddy-sm",
        Voice::HeroMan => "buddy-ah",
        Voice::AustralianMan => "buddy-au",
    }
}

/// The player's own buddy, as far as its voice goes.
#[derive(Clone, Copy)]
struct Mine {
    species: Species,
    stage: Stage,
    temper: Temper,
}

impl Mine {
    /// The names of its recordings of `line`: the line's number, its age, and
    /// for the lines that sound different by temper, the temper.
    fn names(self, line: Line) -> Vec<String> {
        /// The lines recorded once for each temper.
        const BY_TEMPER: [u8; 6] = [1, 9, 10, 12, 14, 16];
        let age = match self.stage {
            Stage::Hatchling => "baby",
            Stage::Fledgling => "young",
            Stage::Grown => "grown",
            Stage::Elder => "elder",
        };
        let numbers: Vec<u8> = match line {
            Line::Hello => vec![1, 2, 3],
            Line::Packs => vec![4, 5, 6],
            Line::Installing => vec![7, 8],
            Line::Chatter => {
                // Small talk: the everyday line, what suits where its kind
                // lives, and a noise.
                let from = home_lines(self.species);
                std::iter::once(9).chain(from..from + 6).chain(42..=45).collect()
            }
            Line::Asleep => vec![10, 11],
            Line::Broke => vec![12, 13],
            Line::FriendIn => vec![14, 15],
            Line::Fed => vec![16, 17],
            _ => Vec::new(),
        };
        numbers
            .into_iter()
            .map(|n| match BY_TEMPER.contains(&n) {
                true => format!("{n:02}-{age}-{}", self.temper.word()),
                false => format!("{n:02}-{age}"),
            })
            .collect()
    }
}

/// The first of the six lines about where a kind lives: snow, sea, legend or
/// wild.
fn home_lines(species: Species) -> u8 {
    use Species::*;
    match species {
        Puffin | Fox | Owl | Penguin | Bear | Hare => 18,
        Seal | Narwhal | Otter | Crab | Kraken | Megalodon | Nessie => 24,
        Dragon | Yeti | Phoenix | Fenrir | Cerberus | Minotaur | Griffin | Mothman => 30,
        Reindeer | Lynx | Trex | Sabertooth | Mammoth | Gremlin | Sloth => 36,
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
    /// Mr. Walrus at his tables.
    Deal,
    YouWin,
    /// "Well played. Now tip the dealer."; what he says when nobody does, and
    /// when somebody does.
    TipAsk,
    NoTip,
    TipThanks,
    /// The other thanks, now and then.
    TipThanksKindly,
    YouLose,
    ThreeWins,
    Streak,
    Losing,
    DeepLosing,
    Folded,
    AllIn,
    BigPot,
    Back,
    VeryLate,
    /// Quiet until Mr. Walrus is drawn where it is said.
    #[allow(dead_code)]
    Fireside,
    NewBuddy,
    /// Levels are bought.
    LevelUp,
    Lore,
    /// Somebody won't stop knocking on his table: one of three.
    Knocked(u8),
    /// Mr. Walrus's noises over a round of Igloo 21: a laugh after three
    /// losses, at a bad one, a hum at a risky card, at a bust, while the player
    /// thinks, at a blackjack, and a grumble at a big win.
    Chuckle,
    Laugh,
    Hmm,
    Ohh,
    Hum,
    Ha,
    Grumble,
    /// Nana Moss over her counter.
    Cawfee,
    /// One recording, by the start of its name.
    Said(&'static [&'static str]),
    /// Ellie and Hunter, to and fro. Quiet until Hunter is drawn somewhere.
    #[allow(dead_code)]
    Exchange(u8),
    // Ellie's own.
    CaughtSinging,
    /// A treat is out: is that for her?
    Churu,
    BellyRubs,
    /// She has found a spring.
    Spring,
    HooahAgain,
    // Hunter's.
    Hooah,
    Jersey,
    BackAtTheTable,
    Hatched,
    Gabagool,
    /// Quiet until Hunter is drawn somewhere.
    #[allow(dead_code)]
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
            Line::Deal => &["01"],
            Line::YouWin => &["06"],
            Line::TipAsk => &["21"],
            Line::NoTip => &["22"],
            Line::TipThanks => &["23"],
            Line::TipThanksKindly => &["24"],
            Line::YouLose => &["07", "02", "08"],
            Line::ThreeWins => &["14"],
            Line::Streak => &["13"],
            Line::Losing => &["15"],
            Line::DeepLosing => &["16"],
            Line::Folded => &["03", "04"],
            Line::AllIn => &["10"],
            Line::BigPot => &["09"],
            Line::Back => &["11", "12"],
            Line::VeryLate => &["18"],
            Line::Fireside => &["17"],
            Line::NewBuddy => &["20"],
            Line::LevelUp => &["19"],
            Line::Lore => &["1-walrus", "3-walrus"],
            Line::Knocked(0) => &["25"],
            Line::Knocked(1) => &["26"],
            Line::Knocked(_) => &["27"],
            Line::Chuckle => &["react-chuckle"],
            Line::Laugh => &["react-laugh"],
            Line::Hmm => &["react-hmm"],
            Line::Ohh => &["react-ohh"],
            Line::Hum => &["react-hum"],
            Line::Ha => &["react-ha"],
            Line::Grumble => &["react-grumble"],
            Line::Cawfee => &["2-nana"],
            Line::Said(names) => names,
            Line::Exchange(1) => &["1a", "1b"],
            Line::Exchange(2) => &["2a", "2b"],
            Line::Exchange(3) => &["3a", "3b"],
            Line::Exchange(_) => &["4a", "4b", "4c"],
            Line::CaughtSinging => &["1"],
            Line::Churu => &["2"],
            Line::BellyRubs => &["3"],
            Line::Spring => &["4"],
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
/// A total this high makes another card a risk.
const RISKY: u32 = 15;
/// Seconds over one decision before he hums.
const PATIENCE: f64 = 20.0;
/// How long he waits for a tip once he has asked, in seconds, drawn anew each
/// time between these.
const TIP_WAIT: (f64, f64) = (5.0, 10.0);
/// Knocks closer together than this, in seconds, are one run of knocking. Only
/// past `KNOCKS_BORNE` of them may he speak, one knock in `REMARKS_ONE_IN` by
/// chance, so it is never the same count; then not again for a time drawn
/// between these.
const KNOCK_RUN: f64 = 3.0;
const KNOCKS_BORNE: u32 = 6;
const REMARKS_ONE_IN: u64 = 5;
const KNOCK_REST: (f64, f64) = (240.0, 600.0);
/// What he says, as it is recorded and as it is lettered.
const KNOCK_WORDS: [&str; 3] = [
    "Knock all you like. I\u{2019}m a walrus, not a door.",
    "Somebody at the door? Oh. It\u{2019}s only you.",
    "Wake the penguins and you\u{2019}re explaining it.",
];
/// His thanks are "thank you kindly" one time in this many, by chance.
const KINDLY_ONE_IN: u64 = 4;
/// A wait with no tip ends in his grumble one time in this many (otherwise in
/// nothing), and never twice in `GRUMBLE_APART` seconds.
const GRUMBLE_ONE_IN: u64 = 4;
const GRUMBLE_APART: f64 = 900.0;
/// His table unseen this long: the player has left it.
const GONE: f64 = 1.0;
/// How often frames are asked for while he waits, so that leaving is noticed.
const LOOK: f64 = 0.25;

/// He has asked for a tip, and the next hand isn't dealt yet.
#[derive(Clone, Copy, Debug)]
struct TipWait {
    /// What he says at `due`.
    line: Line,
    /// `None`: nothing more, unless a tip comes.
    due: Option<f64>,
    /// When his table was last on screen.
    seen: f64,
}

/// How a round ended, beyond won or lost.
#[derive(Clone, Copy, Default)]
pub struct Ended {
    pub blackjack: bool,
    pub bust: bool,
    /// Much was won or lost.
    pub big: bool,
}

/// Quiet between two voices.
const BREATH: f64 = 3.0;
/// The tour's next line starts this soon after whoever is speaking.
const PAUSE: f64 = 0.4;
/// And is left unsaid once it has waited this long.
const WAIT_MOST: f64 = 10.0;

#[derive(Default)]
struct Cast {
    queued: Option<(&'static str, Line)>,
    mine: Option<Mine>,
    /// The recorded line in a buddy's box: what it is for, and its words.
    shown: Option<(u64, &'static str)>,
    /// The very take those words are of, to be played.
    fixed: Option<(&'static str, Line, &'static [u8])>,
    said: HashMap<(&'static str, Line), f64>,
    /// Nobody speaks before this.
    free_at: f64,
    /// When whoever is speaking has finished.
    busy_until: f64,
    /// Who that is, and what kind of thing they are saying.
    speaker: Option<(&'static str, Line)>,
    /// The queued line is the tour's, waiting since then.
    waiting: Option<f64>,
    /// The speech tag that was last heard.
    tag: u64,
    turn: HashMap<(&'static str, Line), usize>,
    dice: u64,
    /// When Hunter was last looked at, and when he may speak.
    hunter_seen: f64,
    hunter_next: f64,
    table_seen: Option<f64>,
    home_seen: Option<f64>,
    /// Hands won in a row, or lost (below zero).
    run: i32,
    /// This round's end has been spoken of.
    round_over: bool,
    /// The noise he made last: never twice running.
    noise: Option<Line>,
    /// The hand being decided (which, how many cards, its total) and since
    /// when. No time: he has hummed about this one.
    deciding: Option<((usize, usize, u32), Option<f64>)>,
    pantry_seen: f64,
    /// When Ellie answers Hunter's "hooah".
    answer_at: Option<f64>,
    tip: Option<TipWait>,
    grumbled_at: Option<f64>,
    /// The run of knocks: how many, and the last one's time. Then when he may
    /// remark on knocking again, and which of the three is next.
    knocks: (u32, f64),
    knock_rested: f64,
    knock_said: u8,
    /// The last word about a win was the ask.
    asked_last: bool,
}

impl Cast {
    /// One time in `n`.
    fn one_in(&mut self, n: u64) -> bool {
        self.roll().is_multiple_of(n)
    }

    fn roll(&mut self) -> u64 {
        // xorshift: nothing here needs better.
        let mut x = self.dice | 1;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.dice = x;
        x
    }

    fn say(&mut self, voice: &'static str, line: Line, now: f64) {
        let again = self.said.get(&(voice, line)).is_some_and(|at| now - at < REPEAT);
        if self.queued.is_none() && now >= self.free_at && !again {
            self.queued = Some((voice, line));
            self.said.insert((voice, line), now);
        }
    }

    /// A knock on his table. What he says to it, if he does.
    fn knocked(&mut self, now: f64) -> Option<&'static str> {
        let (run, last) = self.knocks;
        let run = if run > 0 && now - last <= KNOCK_RUN { run + 1 } else { 1 };
        self.knocks = (run, now);
        // Not while a tip is waited for.
        let waiting = self.tip.is_some_and(|t| t.due.is_some() && now - t.seen <= GONE);
        if run <= KNOCKS_BORNE || waiting || now < self.knock_rested || now < self.busy_until || !self.one_in(REMARKS_ONE_IN) {
            return None;
        }
        let line = Line::Knocked(self.knock_said % 3);
        self.say(WALRUS, line, now);
        if self.queued != Some((WALRUS, line)) {
            return None;
        }
        self.knock_said = self.knock_said.wrapping_add(1);
        self.knock_rested = now + KNOCK_REST.0 + (self.roll() % 1001) as f64 / 1000.0 * (KNOCK_REST.1 - KNOCK_REST.0);
        Some(KNOCK_WORDS[usize::from((self.knock_said.wrapping_sub(1)) % 3)])
    }

    /// One of his noises.
    fn react(&mut self, noise: Line, now: f64) {
        if self.noise == Some(noise) {
            return;
        }
        let quiet = self.queued.is_none();
        self.say(WALRUS, noise, now);
        if quiet && self.queued == Some((WALRUS, noise)) {
            self.noise = Some(noise);
        }
    }

    /// The hand the player is deciding on, or `None` when it is not their turn.
    fn hand(&mut self, hand: Option<(usize, usize, u32)>, now: f64) {
        let Some(hand) = hand else {
            self.deciding = None;
            return;
        };
        match self.deciding {
            Some((was, since)) if was == hand => {
                if since.is_some_and(|at| now - at >= PATIENCE) {
                    self.deciding = Some((hand, None));
                    self.react(Line::Hum, now);
                }
            }
            was => {
                // Another card onto a high total.
                let risked = was.is_some_and(|((h, cards, total), _)| h == hand.0 && hand.1 == cards + 1 && total >= RISKY);
                self.deciding = Some((hand, Some(now)));
                if risked && self.one_in(2) {
                    self.react(Line::Hmm, now);
                }
            }
        }
    }

    /// The recording to play for `line`, the takes in turn.
    fn pick<'a>(&mut self, clips: &[(&str, &str, &'a [u8])], voice: &'static str, line: Line) -> Option<&'a [u8]> {
        if let Some((_, _, take)) = self.fixed.take_if(|f| (f.0, f.1) == (voice, line)) {
            return Some(take);
        }
        // A picked voice has a whole file name for each age and temper; every
        // other voice has the start of one.
        let own = self.mine.filter(|_| voice.starts_with("buddy-")).map(|m| m.names(line));
        let named = |name: &str| match &own {
            Some(names) => names.iter().position(|n| name == n),
            None => line.names().iter().position(|n| name == *n || name.strip_prefix(n).is_some_and(|r| r.starts_with('-'))),
        };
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
    fn card_table(&mut self, hour: u16, now: f64) {
        let back = self.table_seen.is_some_and(|at| now - at > 600.0);
        let arrived = self.table_seen.is_none_or(|at| now - at > 600.0);
        self.table_seen = Some(now);
        if arrived && (1..5).contains(&hour) {
            self.say(WALRUS, Line::VeryLate, now);
        } else if back && self.one_in(4) {
            self.say(HUNTER, Line::BackAtTheTable, now);
        } else if back && self.one_in(3) {
            self.say(WALRUS, Line::Back, now);
        } else if back && self.one_in(6) {
            self.say(WALRUS, Line::Lore, now);
        }
    }

    /// Nana Moss's Pantry is on screen.
    fn pantry(&mut self, now: f64) {
        let arrived = now - self.pantry_seen > 60.0;
        self.pantry_seen = now;
        if arrived && self.one_in(8) {
            self.say(NANA, Line::Cawfee, now);
        }
    }

    /// A new hand is dealt: too late for a tip, or for a word about one.
    fn dealt(&mut self) {
        self.tip = None;
    }

    /// A tip was given. What he says aloud to thank for it, if he had asked.
    fn tipped(&mut self, now: f64) -> Option<Line> {
        let tip = self.tip.filter(|t| matches!(t.line, Line::TipAsk | Line::NoTip) && now - t.seen <= GONE)?;
        // An ask that hasn't begun is left unsaid.
        if self.queued == Some((WALRUS, Line::TipAsk)) {
            self.queued = None;
        }
        // Right after what he is saying, never over it.
        let line = if self.one_in(KINDLY_ONE_IN) { Line::TipThanksKindly } else { Line::TipThanks };
        self.tip = Some(TipWait { line, due: Some(now.max(self.busy_until + PAUSE)), ..tip });
        Some(line)
    }

    /// The wait after his ask is over: what he says now, if anything.
    fn tip_due(&mut self, now: f64) -> Option<Line> {
        let tip = self.tip.as_mut()?;
        if now - tip.seen > GONE {
            self.tip = None;
            return None;
        }
        tip.due.filter(|&at| now >= at)?;
        tip.due = None;
        let line = tip.line;
        // Somebody else has the floor: left unsaid rather than said late.
        if now < self.busy_until || self.queued.is_some() {
            return None;
        }
        if line == Line::NoTip {
            self.grumbled_at = Some(now);
        }
        Some(line)
    }

    /// A round of Igloo 21 lies on the table. `over`: it has ended, `won` or
    /// lost (`None`: neither).
    fn round(&mut self, over: bool, won: Option<bool>, how: Ended, now: f64) {
        if let Some(tip) = &mut self.tip {
            tip.seen = now;
        }
        if !std::mem::replace(&mut self.round_over, over) && over {
            let Some(won) = won else { return };
            self.run = match won {
                true => self.run.max(0) + 1,
                false => self.run.min(0) - 1,
            };
            // Three losses running: half the time he says so instead of
            // chuckling or laughing. Never both.
            if self.run == -3 && self.one_in(2) {
                self.say(WALRUS, Line::Losing, now);
                return;
            }
            let noise = match won {
                true if how.blackjack => Some(Line::Ha),
                true if how.big => Some(Line::Grumble),
                false if how.big => Some(Line::Laugh),
                false if self.run == -3 => Some(Line::Chuckle),
                false if how.bust && self.one_in(2) => Some(Line::Ohh),
                _ => None,
            };
            // A run is worth words; anything else gets the noise.
            if let Some(noise) = noise.filter(|&n| n == Line::Chuckle || !matches!(self.run, 3 | -6) && self.run % 5 != 0) {
                self.react(noise, now);
                return;
            }
            let chance = self.one_in(3);
            let line = match self.run {
                3 => Line::ThreeWins,
                n if n >= 5 && n % 5 == 0 => Line::Streak,
                -6 => Line::DeepLosing,
                _ if !chance => return,
                _ if won && self.asked_last => Line::YouWin,
                _ if won => Line::TipAsk,
                _ => Line::YouLose,
            };
            self.say(WALRUS, line, now);
            if won && self.queued == Some((WALRUS, line)) {
                self.asked_last = line == Line::TipAsk;
                if line == Line::TipAsk {
                    self.tip = Some(TipWait { line: Line::NoTip, due: None, seen: now });
                }
            }
        }
    }

    /// Home is on screen at `hour`. Only Ellie is drawn there to be seen
    /// saying something: nobody off screen speaks.
    fn home(&mut self, hour: u16, now: f64) {
        let arrived = self.home_seen.is_none_or(|at| now - at > 60.0);
        self.home_seen = Some(now);
        if !arrived {
        } else if self.one_in(10) {
            self.say(ELLIE, Line::CaughtSinging, now);
        // By day she sleeps: springs are for her rounds.
        } else if !(7..18).contains(&hour) && self.one_in(10) {
            self.say(ELLIE, Line::Spring, now);
        }
    }

    /// Every part of an exchange, in order. Empty if one is missing.
    fn parts<'a>(&self, clips: &[(&str, &str, &'a [u8])], voice: &str, line: Line) -> Vec<&'a [u8]> {
        let part = |n: &&str| clips.iter().find(|c| c.0 == voice && c.1.strip_prefix(*n).is_some_and(|r| r.starts_with('-'))).map(|c| c.2);
        line.names().iter().map(part).collect::<Option<_>>().unwrap_or_default()
    }

    /// `voice` has begun `line`, over at `until`.
    fn began(&mut self, voice: &'static str, line: Line, until: f64) {
        (self.busy_until, self.free_at) = (until, until + BREATH);
        self.speaker = Some((voice, line));
        self.answer_at = None;
        if voice == WALRUS && line == Line::TipAsk {
            // Whether this one ends in a grumble, and after how long.
            let rested = self.grumbled_at.is_none_or(|at| until - at >= GRUMBLE_APART);
            let grumbles = self.one_in(GRUMBLE_ONE_IN) && rested;
            let wait = TIP_WAIT.0 + (self.roll() % 1001) as f64 / 1000.0 * (TIP_WAIT.1 - TIP_WAIT.0);
            if let Some(tip) = self.tip.as_mut().filter(|t| t.line == Line::NoTip) {
                tip.due = grumbles.then_some(until + wait);
            }
        } else if let Some(tip) = self.tip.as_mut().filter(|t| t.line == Line::NoTip) {
            // Something else was said since he asked: no grumble after it.
            tip.due = None;
        }
        // Now and then she has had enough of it. Rare, so it stays funny.
        if voice == HUNTER && line == Line::Hooah && self.one_in(3) {
            self.answer_at = Some(until + 1.2);
        }
    }

    /// What is to be played at `now`.
    fn due(&mut self, now: f64) -> Option<(&'static str, Line)> {
        if let Some(since) = self.waiting {
            if now - since > WAIT_MOST {
                (self.queued, self.waiting) = (None, None);
            } else if self.held(now) {
                return None;
            }
        } else if self.answer_at.is_some_and(|at| now >= at) {
            self.answer_at = None;
            self.queued = None;
            return Some((ELLIE, Line::HooahAgain));
        }
        self.waiting = None;
        if let Some(line) = self.tip_due(now) {
            return Some((WALRUS, line));
        }
        self.queued.take()
    }

    /// Is the tour's line still waiting for another to finish?
    fn held(&self, now: f64) -> bool {
        self.waiting.is_some_and(|since| now - since <= WAIT_MOST && now < self.busy_until + PAUSE)
    }

    /// The words of one of a picked voice's recordings of `line`, to be shown
    /// while that very take plays. The same words for as long as `about` is.
    fn spoken(&mut self, clips: &[(&str, &str, &'static [u8])], voice: &'static str, about: &str, line: Line, now: f64) -> Option<&'static str> {
        let mut hasher = DefaultHasher::new();
        (voice, about).hash(&mut hasher);
        let key = hasher.finish();
        if let Some((_, words)) = self.shown.filter(|s| s.0 == key) {
            return Some(words);
        }
        self.fixed = None;
        let take = self.pick(clips, voice, line)?;
        let name = clips.iter().find(|c| std::ptr::eq(c.2, take))?.1;
        let words = said::words(voice, name.get(..2)?.parse().ok()?)?;
        self.shown = Some((key, words));
        let free = self.queued.is_none();
        self.say(voice, line, now);
        if free && self.queued == Some((voice, line)) {
            self.fixed = Some((voice, line, take));
        }
        Some(words)
    }

    fn tag(&mut self, voice: &'static str, words: &str, line: Line, now: f64) {
        let mut hasher = DefaultHasher::new();
        (voice, words).hash(&mut hasher);
        let tag = hasher.finish();
        if tag != self.tag {
            self.tag = tag;
            if voice != TOUR {
                self.say(voice, line, now);
            } else if self.said.get(&(voice, line)).is_none_or(|at| now - at >= REPEAT) {
                // The tour's next step is what counts: it takes the place of
                // whatever hasn't started, and waits for whatever has.
                (self.queued, self.waiting) = (Some((voice, line)), Some(now));
                self.said.insert((voice, line), now);
            }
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

/// Has this voice been recorded in this build?
pub fn has(voice: Voice) -> bool {
    CLIPS.iter().any(|c| c.0 == folder(voice))
}

/// The voice the player's own buddy speaks with now: the picked one (or its
/// kind's own), grown and tempered as the buddy is. A build without that
/// recording keeps the kind's older voice.
pub fn mine(buddy: &Buddy, stage: Stage, picked: Option<Voice>) -> &'static str {
    let voice = picked.unwrap_or_else(|| Voice::of(buddy.species));
    if !has(voice) {
        return of(buddy.species);
    }
    cast(|c| c.mine = Some(Mine { species: buddy.species, stage, temper: buddy.temper }));
    folder(voice)
}

/// Something worth saying, at egui's time `now`.
pub fn say(voice: &'static str, line: Line, now: f64) {
    cast(|c| c.say(voice, line, now));
}

/// A speech tag shows `words`: heard once, when the words are new.
pub fn tag(voice: &'static str, words: &str, line: Line, now: f64) {
    cast(|c| c.tag(voice, words, line, now));
}

/// For a picked voice: what it says now, in the words of the recording that
/// plays. `None` for any other voice, whose box keeps its written words.
pub fn spoken(voice: &'static str, about: &str, line: Line, now: f64) -> Option<&'static str> {
    if !voice.starts_with("buddy-") {
        return None;
    }
    CAST.with_borrow_mut(|c| c.spoken(CLIPS, voice, about, line, now))
}

/// Is Mr. Walrus waiting to say the tour's line? Its words wait with him.
pub fn held(now: f64) -> bool {
    HAVE && CAST.with_borrow(|c| c.held(now))
}

pub fn round(over: bool, won: Option<bool>, how: Ended, now: f64) {
    cast(|c| c.round(over, won, how, now));
}

pub fn hand(hand: Option<(usize, usize, u32)>, now: f64) {
    cast(|c| c.hand(hand, now));
}

pub fn pantry(now: f64) {
    cast(|c| c.pantry(now));
}

/// A new hand is dealt at a card table.
pub fn dealt() {
    cast(Cast::dealt);
}

/// Mr. Walrus was tipped. The words he says aloud for it, if he does.
pub fn tipped(now: f64) -> Option<&'static str> {
    let line = HAVE.then(|| CAST.with_borrow_mut(|c| c.tipped(now))).flatten()?;
    Some(if line == Line::TipThanksKindly { "Oh, thank you kindly." } else { "Oh, thank you." })
}

/// Somebody knocked on his table. The words he says aloud to it, if he does.
pub fn knocked(now: f64) -> Option<&'static str> {
    HAVE.then(|| CAST.with_borrow_mut(|c| c.knocked(now))).flatten()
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

pub fn card_table(hour: u16, now: f64) {
    cast(|c| c.card_table(hour, now));
}

pub fn home(hour: u16, now: f64) {
    cast(|c| c.home(hour, now));
}

/// One of Ellie's lines, one time in `n`.
pub fn ellie(line: Line, n: u64, now: f64) {
    cast(|c| {
        if c.one_in(n) {
            c.say(ELLIE, line, now);
        }
    });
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
    cast(|c| (c.queued, c.free_at, c.waiting) = (Some((voice, Line::Hello)), now, None));
}

/// The takes one after another, a breath between them.
fn joined(takes: &[&[u8]]) -> Option<Song> {
    let mut all: Option<Song> = None;
    for take in takes {
        let next = levelled(take)?;
        match &mut all {
            None => all = Some(next),
            Some(song) => {
                let gap = (f64::from(song.rate) * GAP_SECS) as usize * usize::from(song.channels);
                song.pcm.resize(song.pcm.len() + gap, 0);
                song.pcm.extend(next.pcm);
            }
        }
    }
    all
}

/// Is `voice` the one being heard? Its owner hops while it is.
pub fn speaking(voice: &str, now: f64) -> bool {
    HAVE && CAST.with_borrow(|c| now < c.busy_until && c.speaker.is_some_and(|s| s.0 == voice))
}

/// How far up a speaker is at `now`, in the points of a 92-point buddy.
pub fn hop(now: f64) -> f32 {
    8.0 * (now * 9.0).sin().abs() as f32
}

/// What Ellie is saying of her own accord on Home, for the box over her head.
pub fn ellie_says(now: f64) -> Option<&'static str> {
    let speaker = CAST.with_borrow(|c| c.speaker.filter(|_| now < c.busy_until))?;
    ellie_words(speaker).filter(|_| HAVE)
}

/// Word for word as `ellie/1-`, `3-` and `4-` were recorded.
fn ellie_words(speaker: (&str, Line)) -> Option<&'static str> {
    match speaker {
        (ELLIE, Line::CaughtSinging) => Some("La, the snow is mine, all mine. Oh, hello. I didn't see you there."),
        (ELLIE, Line::Spring) => Some("A springle! Get it! Get it! Ahem, ahem. How undignified."),
        (ELLIE, Line::BellyRubs) => Some("You may rub the belly. That is enough. No more."),
        _ => None,
    }
}

/// Is somebody speaking? Music gives way until they are done.
pub fn talking(now: f64) -> bool {
    HAVE && CAST.with_borrow(|c| now < c.busy_until)
}

/// The recordings that came out much louder or softer than the rest, brought
/// near them: the whispers are the loudest of all, and Mr. Walrus's noises were
/// lost under the song (`balance` measures them).
fn trim(name: &str) -> f32 {
    match name {
        n if n.starts_with("a11-") => 0.66,
        "5-hooah" | "2-nana-moss-cawfee" => 0.66,
        "react-hmm" | "react-hum" => 1.8,
        "react-chuckle" | "react-grumble" => 1.5,
        "react-ohh" => 1.25,
        // Their loudest instant came a hair over the voices' ceiling.
        "18-very-late" | "20-hatch" => 0.97,
        _ => 1.0,
    }
}

/// Every voice is this much over its recording (4 dB): Thomas wanted them
/// louder in the mix (December 26).
const LOUDER: f32 = 1.585;
/// His noises over a big win stay as they were: that moment is loud already, and
/// more on top of it would clip.
fn louder(line: Line) -> f32 {
    if matches!(line, Line::Grumble | Line::Ha) { 1.0 } else { LOUDER }
}
/// Where their peaks are held. Only the loudest volumes come up to it, so that
/// a voice, the music and the table still add up without clipping.
const HIGHEST: f32 = 0.72;

/// A packed recording at the loudness it is played with.
fn levelled(take: &[u8]) -> Option<Song> {
    let mut song = decode(take)?;
    let gain = CLIPS.iter().find(|c| std::ptr::eq(c.2, take)).map_or(1.0, |c| trim(c.1));
    if gain != 1.0 {
        song.pcm.iter_mut().for_each(|s| *s = (f32::from(*s) * gain) as i16);
    }
    Some(song)
}

/// Every packed clip as it is played, for `balance`.
#[cfg(test)]
pub fn levelled_clips() -> impl Iterator<Item = (&'static str, &'static str, Song)> {
    CLIPS.iter().filter_map(|c| Some((c.0, c.1, levelled(c.2)?)))
}

/// Every frame: play what waits, at `notch` (`None`: switched off, or nobody
/// is at the window). `rude`: Hunter's crude one may be heard.
pub fn tick(ctx: &egui::Context, notch: Option<u8>, rude: bool) {
    let now = ctx.input(|i| i.time);
    let next = CAST.with_borrow(|c| if c.held(now) { Some(c.busy_until + PAUSE) } else { c.answer_at });
    let tip = CAST.with_borrow(|c| c.tip.and_then(|t| t.due)).map(|at| at.min(now + LOOK));
    if let Some(at) = next.into_iter().chain(tip).reduce(f64::min) {
        ctx.request_repaint_after(Duration::from_secs_f64((at - now).max(0.0)));
    }
    let Some((voice, line, takes)) = CAST.with_borrow_mut(|c| {
        let (voice, line) = c.due(now)?;
        notch?;
        if line == Line::Egg && !rude {
            return None;
        }
        let takes = match line {
            Line::Exchange(_) => c.parts(CLIPS, voice, line),
            _ => vec![c.pick(CLIPS, voice, line)?],
        };
        Some((voice, line, takes))
    }) else {
        return;
    };
    let (Some(mut song), Some(notch)) = (joined(&takes), notch) else { return };
    mixer::raised(&mut song.pcm, level(notch) * louder(line), HIGHEST);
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
            let song = decode(clip.2);
            assert!(song.as_ref().is_some_and(|song| song.seconds() > 0.05), "{} {}", clip.0, clip.1);
            // And it is found again when it is played, to be levelled.
            let most = |song: &Song| song.pcm.iter().map(|s| f32::from(s.unsigned_abs())).fold(0.0, f32::max);
            let (as_it_is, played) = (most(&song.unwrap()), most(&levelled(clip.2).unwrap()));
            assert!((played - (as_it_is * trim(clip.1)).min(32_767.0)).abs() <= 2.0, "{} {}", clip.0, clip.1);
        }
        for &species in Species::ALL.iter().filter(|_| HAVE) {
            assert!(Cast::default().pick(CLIPS, of(species), Line::Hello).is_some(), "{species:?}");
        }
    }

    /// At the volume everybody starts on, a line is 4 dB up and otherwise as it
    /// was recorded; at the loudest its peaks stop at the ceiling.
    #[test]
    fn a_voice_is_louder_and_never_too_loud() {
        let line: Vec<i16> = (0..44_100).map(|i| ((i as f32 * 0.03).sin() * 29_000.0 * (i as f32 / 44_100.0)) as i16).collect();
        let at = |notch| {
            let mut out = line.clone();
            mixer::raised(&mut out, level(notch) * LOUDER, HIGHEST);
            out
        };
        let usual = at(crate::services::card_sounds::USUAL_NOTCH);
        assert!(line.iter().zip(&usual).all(|(a, b)| (f32::from(*a) * 0.45 * LOUDER - f32::from(*b)).abs() <= 1.0));
        let (loud, louder) = (at(3), at(4));
        let most = |s: &[i16]| s.iter().map(|s| s.unsigned_abs()).max().unwrap();
        // The ceiling may be missed by a hair.
        let highest = (HIGHEST * 32768.0 * 1.01) as u16;
        assert!(most(&loud) <= highest && most(&louder) <= highest, "{} {} {highest}", most(&loud), most(&louder));
        let sum = |s: &[i16]| s.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>();
        assert!(sum(&louder) > sum(&loud) * 1.1, "the last notch is still the loudest");
        assert_eq!(louder.len(), line.len());
    }

    /// Nothing is asked for that the recordings don't have. (A line is dropped
    /// by deleting its file: then drop it here too.)
    #[test]
    fn every_line_has_its_recording() {
        use Line::*;
        let walrus = [Deal, YouWin, TipAsk, NoTip, TipThanks, TipThanksKindly, YouLose, ThreeWins, Streak, Losing, DeepLosing, Folded, AllIn, BigPot, Back, VeryLate, Fireside, NewBuddy, LevelUp, Lore, Knocked(0), Knocked(1), Knocked(2)];
        // 07 and 14 are words only until a take keeps his accent.
        let tour = ["01", "02", "03", "04", "05", "06", "08", "09", "10", "11", "12", "13", "15", "16", "17", "18", "19"];
        let mut wanted: Vec<(&str, &str)> = walrus.iter().flat_map(|l| l.names().iter().map(|n| (WALRUS, *n))).collect();
        wanted.extend(tour.iter().map(|n| (TOUR, *n)));
        wanted.extend((1..=4).flat_map(|i| Exchange(i).names().iter().map(|n| (SIBLINGS, *n))));
        wanted.extend([CaughtSinging, Churu, BellyRubs, Spring, HooahAgain].iter().flat_map(|l| l.names().iter().map(|n| (ELLIE, *n))));
        wanted.extend([Hooah, Jersey, BackAtTheTable, Hatched, Gabagool, Penguins, Egg].iter().flat_map(|l| l.names().iter().map(|n| (HUNTER, *n))));
        wanted.extend(Cawfee.names().iter().map(|n| (NANA, *n)));
        wanted.extend([Chuckle, Laugh, Hmm, Ohh, Hum, Ha, Grumble].iter().flat_map(|l| l.names().iter().map(|n| (WALRUS, *n))));
        for (voice, name) in wanted.into_iter().filter(|_| HAVE) {
            let found = CLIPS.iter().any(|c| c.0 == voice && (c.1 == name || c.1.starts_with(&format!("{name}-"))));
            assert!(found, "{voice} {name}");
        }
    }

    /// The lines each voice is asked for.
    fn asked() -> Vec<(&'static str, Line)> {
        use Line::*;
        let buddy = [Hello, Packs, Installing, Chatter, Asleep, Broke, FriendIn, Fed];
        let walrus = [Deal, YouWin, TipAsk, NoTip, TipThanks, TipThanksKindly, YouLose, ThreeWins, Streak, Losing, DeepLosing, Folded, AllIn, BigPot, Back, VeryLate, NewBuddy, LevelUp, Lore, Knocked(0), Knocked(1), Knocked(2)];
        let noises = [Chuckle, Laugh, Hmm, Ohh, Hum, Ha, Grumble];
        let mut all: Vec<(&str, Line)> = Species::ALL.iter().flat_map(|&s| buddy.map(|l| (of(s), l))).collect();
        all.extend(walrus.into_iter().chain(noises).map(|l| (WALRUS, l)));
        all.extend([Chatter, CaughtSinging, Churu, BellyRubs, Spring, HooahAgain].map(|l| (ELLIE, l)));
        all.extend([Hooah, Jersey, BackAtTheTable, Hatched, Gabagool, Egg].map(|l| (HUNTER, l)));
        all.push((NANA, Cawfee));
        all
    }

    /// Recorded with every voice's set, and asked for by nothing (Mr. Walrus
    /// and Ellie have their own lines: their sets of made-up words stay quiet).
    fn spare(voice: &str, name: &str) -> bool {
        // Kept for when their speaker is drawn: nobody off screen speaks.
        if voice == SIBLINGS || (voice == WALRUS && name.starts_with("17-")) || (voice == HUNTER && name.starts_with("penguins")) {
            return true;
        }
        let id = name.split('-').next().unwrap_or_default();
        let of_the_set = id.starts_with('a') || id.starts_with('b');
        ["a10", "a17", "a18", "a19", "a20", "a23", "a24", "a25", "a28", "a29"].contains(&id) || (of_the_set && (voice == WALRUS || voice == ELLIE))
    }

    /// Every file name a picked voice can be asked for.
    fn picked_names() -> std::collections::HashSet<String> {
        use Line::*;
        let mut all = std::collections::HashSet::new();
        for &species in Species::ALL {
            for stage in Stage::ALL {
                for &temper in Temper::ALL {
                    let mine = Mine { species, stage, temper };
                    all.extend([Hello, Packs, Installing, Chatter, Asleep, Broke, FriendIn, Fed].into_iter().flat_map(|l| mine.names(l)));
                }
            }
        }
        all
    }

    #[test]
    fn a_picked_voices_box_shows_the_words_of_the_take_that_plays() {
        static CLIPS: [(&str, &str, &[u8]); 3] = [("buddy-au", "04-grown", b"a"), ("buddy-au", "05-grown", b"b"), ("buddy-au", "06-grown", b"c")];
        let mine = Mine { species: Species::Fox, stage: Stage::Grown, temper: Temper::Sleepy };
        let mut c = Cast { mine: Some(mine), ..Cast::default() };
        let words = c.spoken(&CLIPS, "buddy-au", "news", Line::Packs, 1.0).unwrap();
        assert_eq!(words, said::words("buddy-au", 4).unwrap());
        // Shown again the next frame, and the same take is the one heard.
        assert_eq!(c.spoken(&CLIPS, "buddy-au", "news", Line::Packs, 1.1), Some(words));
        let (voice, line) = c.due(1.1).unwrap();
        assert_eq!(c.pick(&CLIPS, voice, line), Some(CLIPS[0].2));
        // The next piece of news has the next words, too soon to be heard.
        assert_eq!(c.spoken(&CLIPS, "buddy-au", "more", Line::Packs, 30.0), said::words("buddy-au", 5));
        assert!(c.queued.is_none() && c.fixed.is_none());
    }

    /// Every recording the list packs has a line that asks for it.
    /// A cast whose table is on screen, having just asked for a tip.
    fn asked_for_a_tip(dice: u64) -> Cast {
        let mut c = Cast { dice, ..Cast::default() };
        c.run = 0;
        c.tip = Some(TipWait { line: Line::NoTip, due: None, seen: 0.0 });
        c.began(WALRUS, Line::TipAsk, 3.0);
        c
    }

    /// Frames at the table from `from` to `to`; what he says, and when.
    fn watched(c: &mut Cast, from: f64, to: f64) -> Vec<(f64, Line)> {
        let mut heard = Vec::new();
        let mut now = from;
        while now <= to {
            c.round(true, Some(true), Ended::default(), now);
            if let Some((_, line)) = c.due(now) {
                heard.push((now, line));
                c.began(WALRUS, line, now + 2.0);
            }
            now += 0.1;
        }
        heard
    }

    #[test]
    fn no_tip_is_grumbled_about_late_and_seldom() {
        let mut waits = Vec::new();
        for dice in 1..=400u64 {
            let mut c = asked_for_a_tip(dice * 7919);
            c.round_over = true;
            if let [(at, Line::NoTip)] = watched(&mut c, 3.0, 20.0)[..] {
                waits.push(at - 3.0);
            }
        }
        // One ask in four, more or less, and never sooner than five seconds or
        // later than ten.
        assert!((60..=140).contains(&waits.len()), "{}", waits.len());
        assert!(waits.iter().all(|&w| (4.9..=10.2).contains(&w)), "{waits:?}");
        assert!(waits.iter().any(|&w| w < 6.5) && waits.iter().any(|&w| w > 8.5), "the wait varies");
    }

    /// The first dice whose ask ends in a grumble.
    fn grumbling() -> Cast {
        let mut c = (1..).map(|d| asked_for_a_tip(d * 7919)).find(|c| c.tip.unwrap().due.is_some()).unwrap();
        c.round_over = true;
        c
    }

    #[test]
    fn a_tip_is_thanked_for_once_and_stops_the_grumble() {
        // While he is still asking: the thanks wait for him to finish.
        let mut c = grumbling();
        c.tip.as_mut().unwrap().seen = 2.0;
        c.busy_until = 3.0;
        let thanks = c.tipped(2.0).unwrap();
        assert_eq!(c.tipped(2.0), None, "once");
        let heard = watched(&mut c, 2.0, 30.0);
        assert!(matches!(heard[..], [(at, line)] if line == thanks && (3.0..4.0).contains(&at)), "{heard:?}");
        // With no ask, a tip gets no words.
        assert_eq!(Cast::default().tipped(1.0), None);
    }

    #[test]
    fn he_mostly_says_thank_you_and_now_and_then_kindly() {
        let mut c = Cast::default();
        let said: Vec<Line> = (0..400)
            .map(|n| {
                let now = f64::from(n);
                c.tip = Some(TipWait { line: Line::NoTip, due: None, seen: now });
                c.tipped(now).unwrap()
            })
            .collect();
        let kindly = said.iter().filter(|&&l| l == Line::TipThanksKindly).count();
        assert!((60..=140).contains(&kindly), "{kindly}");
    }

    #[test]
    fn a_new_hand_leaving_or_another_line_stops_the_grumble() {
        let mut c = grumbling();
        c.dealt();
        assert!(watched(&mut c, 3.0, 30.0).is_empty());
        // Away from the table, then back.
        let mut c = grumbling();
        assert!(c.due(30.0).is_none() && c.tip.is_none());
        // Somebody else has spoken since he asked.
        let mut c = grumbling();
        c.began(NANA, Line::Cawfee, 4.0);
        assert!(watched(&mut c, 4.0, 30.0).is_empty());
    }

    #[test]
    fn two_grumbles_are_far_apart() {
        let mut c = grumbling();
        assert_eq!(watched(&mut c, 3.0, 20.0).len(), 1);
        for n in 0..100 {
            let at = 100.0 + f64::from(n);
            c.tip = Some(TipWait { line: Line::NoTip, due: None, seen: at });
            c.began(WALRUS, Line::TipAsk, at);
            assert!(c.tip.unwrap().due.is_none());
        }
    }

    #[test]
    fn every_packed_line_can_be_reached() {
        let asked = asked();
        let mut lost = Vec::new();
        for path in include_str!("../../sounds.txt").lines().filter_map(|l| l.trim().strip_prefix("voices/")) {
            let (voice, file) = path.split_once('/').expect("voices/<voice>/<name>");
            let name = file.trim_end_matches(".ogg");
            let starts = |n: &str| name == n || name.strip_prefix(n).is_some_and(|r| r.starts_with('-'));
            if voice.starts_with("buddy-") {
                if !picked_names().contains(name) {
                    lost.push(path);
                }
                continue;
            }
            // The tour asks for its lines by number (`tour.rs` and its pages).
            let tour = voice == TOUR && (1..=19).any(|n| starts(&format!("{n:02}")));
            if !tour && !spare(voice, name) && !asked.iter().any(|&(v, l)| v == voice && l.names().iter().any(|n| starts(n))) {
                lost.push(path);
            }
        }
        assert!(lost.is_empty(), "nothing can play: {lost:?}");
    }

    /// And every line in that list is said somewhere: naming it is not enough.
    #[test]
    fn every_line_asked_for_is_said_somewhere() {
        fn read(dir: &std::path::Path, into: &mut String) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    read(&path, into);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("services/voices.rs") {
                    into.push_str(&std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let mut source = String::new();
        read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut source);
        // This file without its table of names and without these tests.
        let own = include_str!("voices.rs").split("#[cfg(test)]").next().unwrap();
        let (before, rest) = own.split_once("fn names(self)").unwrap();
        source.push_str(before);
        source.push_str(rest.split_once("const REPEAT").unwrap().1);
        for (_, line) in asked() {
            let word = format!("{line:?}");
            let word = word.split('(').next().unwrap();
            let said = source.match_indices(word).any(|(at, _)| {
                source[..at].ends_with("Line::") && !source[at + word.len()..].starts_with(char::is_alphanumeric)
            });
            assert!(said, "{word} is never said");
        }
        for n in 1..=19 {
            assert!(source.contains(&format!("&[\"{n:02}\"]")), "the tour never says {n:02}");
        }
    }

    #[test]
    fn a_picked_voice_follows_the_buddys_age_temper_and_home() {
        let mine = Mine { species: Species::Seal, stage: Stage::Hatchling, temper: Temper::Sleepy };
        assert_eq!(mine.names(Line::Hello), ["01-baby-sleepy", "02-baby", "03-baby"]);
        assert_eq!(mine.names(Line::Fed), ["16-baby-sleepy", "17-baby"]);
        assert!(mine.names(Line::Chatter).contains(&"24-baby".to_owned()), "a seal talks of the sea");
        assert!(mine.names(Line::Deal).is_empty());
        // The takes come in turn, and only its own age and temper.
        let clips: &[(&str, &str, &[u8])] = &[
            ("buddy-au", "01-baby-brave", b"brave"),
            ("buddy-au", "01-baby-sleepy", b"sleepy"),
            ("buddy-au", "02-baby", b"here"),
            ("buddy-au", "02-grown", b"grown"),
        ];
        let mut cast = Cast { mine: Some(mine), ..Cast::default() };
        let heard: Vec<&[u8]> = (0..3).filter_map(|_| cast.pick(clips, "buddy-au", Line::Hello)).collect();
        assert_eq!(heard, [&b"sleepy"[..], b"here", b"sleepy"]);
    }

    #[test]
    fn he_remarks_only_on_knocking_that_goes_on_and_then_leaves_it_alone() {
        let mut counts = std::collections::BTreeSet::new();
        for seed in 1..60 {
            let mut cast = Cast { dice: seed * 7919, ..Cast::default() };
            // Now and then is never remarked on.
            assert!((0..50).all(|n| cast.knocked(f64::from(n) * 5.0).is_none()));
            let spoke = (0..200).find(|&n| cast.knocked(1000.0 + f64::from(n) * 0.5).is_some()).expect("in the end");
            assert!(spoke >= KNOCKS_BORNE, "{spoke}");
            counts.insert(spoke);
            cast.queued = None;
            let rest = 1000.0 + f64::from(spoke) * 0.5;
            assert!((1..400).all(|n| cast.knocked(rest + f64::from(n) * 0.5).is_none()));
        }
        assert!(counts.len() > 5, "not a fixed count: {counts:?}");
        let mut cast = Cast { tip: Some(TipWait { line: Line::NoTip, due: Some(1e6), seen: 100.0 }), ..Cast::default() };
        assert!((0..100).all(|n| cast.knocked(100.0 + f64::from(n) * 0.001).is_none()));
    }

    #[test]
    fn a_third_loss_is_worth_words_or_a_noise_never_both() {
        for big in [false, true] {
            let noise = if big { Line::Laugh } else { Line::Chuckle };
            let mut cast = Cast::default();
            let mut heard = [0, 0];
            for n in 0..200 {
                let now = f64::from(n) * 600.0;
                cast.run = -2;
                cast.noise = None;
                cast.queued = None;
                cast.round(false, None, Ended::default(), now);
                cast.round(true, Some(false), Ended { big, ..Ended::default() }, now);
                match cast.queued {
                    Some((WALRUS, Line::Losing)) => heard[0] += 1,
                    Some((WALRUS, said)) if said == noise => heard[1] += 1,
                    other => panic!("{other:?}"),
                }
            }
            assert!(heard.iter().all(|&n| n > 60), "{heard:?}");
        }
    }

    #[test]
    fn only_whoever_is_drawn_on_home_speaks_there() {
        for hour in [12, 21] {
            let mut cast = Cast::default();
            for n in 0..5000 {
                cast.queued = None;
                cast.home(hour, f64::from(n) * 200.0);
                if let Some(speaker) = cast.queued {
                    assert_eq!(speaker.0, ELLIE);
                    assert!(ellie_words(speaker).is_some(), "{speaker:?} has no words for her box");
                }
            }
        }
    }

    /// Ellie's two that wait for their moment.
    #[test]
    fn the_spring_is_for_her_rounds() {
        let heard = |hour| {
            let mut cast = Cast::default();
            (0..2000).any(|n| {
                cast.queued = None;
                cast.home(hour, f64::from(n) * 200.0);
                cast.queued == Some((ELLIE, Line::Spring))
            })
        };
        assert!(heard(21) && heard(2));
        assert!(!heard(12), "she is asleep");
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
    fn the_tour_waits_its_turn_and_gives_up_in_the_end() {
        let mut cast = Cast::default();
        cast.began("mick", Line::Fed, 10.0);
        cast.tag(TOUR, "03", Line::Said(&["03"]), 8.0);
        assert!(cast.held(8.0));
        assert_eq!(cast.due(10.2), None, "not over the buddy");
        assert_eq!(cast.due(10.5), Some((TOUR, Line::Said(&["03"]))));
        cast.began(TOUR, Line::Said(&["03"]), 60.0);
        cast.tag(TOUR, "04", Line::Said(&["04"]), 30.0);
        assert!(!cast.held(41.0));
        assert_eq!(cast.due(41.0), None);
        assert_eq!(cast.due(61.0), None, "too late to be said");
    }

    #[test]
    fn a_run_of_rounds_is_noticed_once_each() {
        let mut cast = Cast::default();
        for n in 0..3 {
            let now = f64::from(n) * 200.0;
            cast.queued = None;
            cast.round(true, Some(true), Ended::default(), now);
            cast.round(true, Some(true), Ended::default(), now + 1.0);
            cast.round(false, None, Ended::default(), now + 2.0);
        }
        assert_eq!(cast.run, 3);
        assert_eq!(cast.queued, Some((WALRUS, Line::ThreeWins)));
        cast.round(true, Some(false), Ended::default(), 900.0);
        assert_eq!(cast.run, -1);
    }

    #[test]
    fn his_noises_fit_the_hand_and_never_repeat() {
        let mut cast = Cast::default();
        let natural = Ended { blackjack: true, ..Ended::default() };
        cast.round(true, Some(true), natural, 10.0);
        assert_eq!(cast.queued.take(), Some((WALRUS, Line::Ha)));
        cast.round(false, None, Ended::default(), 200.0);
        cast.round(true, Some(true), natural, 300.0);
        assert_eq!(cast.queued, None, "not the same noise twice running");

        cast.hand(Some((0, 2, 16)), 400.0);
        cast.hand(Some((0, 2, 16)), 400.0 + PATIENCE);
        assert_eq!(cast.queued.take(), Some((WALRUS, Line::Hum)));
        cast.hand(Some((0, 2, 16)), 900.0);
        assert_eq!(cast.queued, None, "one hum a decision");
        let hummed_at_risk = (0..20).any(|n| {
            let now = 1000.0 + f64::from(n) * 200.0;
            cast.queued = None;
            cast.noise = None;
            cast.hand(Some((0, 2, 16)), now);
            cast.hand(Some((0, 3, 19)), now + 1.0);
            cast.queued == Some((WALRUS, Line::Hmm))
        });
        assert!(hummed_at_risk);
    }

    #[test]
    fn an_exchange_needs_every_part() {
        let clips: &[(&str, &str, &[u8])] = &[("siblings", "1b-hunter", b"b"), ("siblings", "1a-ellie", b"a"), ("siblings", "2a-hunter", b"c")];
        let cast = Cast::default();
        assert_eq!(cast.parts(clips, "siblings", Line::Exchange(1)), [b"a", b"b"]);
        assert!(cast.parts(clips, "siblings", Line::Exchange(2)).is_empty());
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
