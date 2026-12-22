//! The music half of a Night's file: the tunes, who plays them and how.
//! Nothing here touches what is played (the obstacles), only how it sounds.
//!
//! A tune block in a `.night` file:
//!
//! ```text
//! tune B
//! chords Am7 Fmaj7 Gsus4 F/A      one a bar
//! lead 5..3-...|...             the scale's steps: 1-9, a-f higher, z y x lower
//! lead2 ...                     a second tune over or under it
//! acid 1.1_8...                 the acid line; `_` slides into the next note
//! bass 1..1..5.                 the chord's notes 1 3 5 7 8; `_` holds longer
//! arp  13581358                 (the same)
//! chd  x..x..x.                 chord stabs; without it the chord is held
//! drum k...k...                 any number of drum lines, on top of each other
//! kit pad=strings               a second player holding the chord under stabs
//! kit kick=thud                 which kick: punch, thud, long or rumble
//! duck 0.6                      how far every kick pushes the music down
//! sweep 0.1 1                   the filter on chords and bass, closed to open
//! open 0.5                      how far the acid line's filter is open
//! kit bass=reese                another player for this tune only
//! rise / hit / under / wind     a build into the next group, a crash on the
//!                               first beat, under water, a howling wind
//! cut                           silence for the last beat, before a drop
//! ```
//!
//! A lane is one bar (played in every bar) or four, each bar written in 8 or
//! 16 steps. In a melody `.` lets the note ring and `-` stops it; in the bass,
//! arp and chord lanes `.` is a rest. In drum lanes: k kick, b heartbeat,
//! s snare, c clap, h hat, o open hat, q shaker, r ride, C crash, t tom,
//! n snap, m rim, T taiko, P timpani (on the chord's root), g and j high and
//! low conga, a tambourine, u brush.

/// Sixteenths in a bar, and in a group.
pub const STEPS: usize = 16;
#[cfg(test)]
pub const LANE_STEPS: usize = 4 * STEPS;

/// Who plays a part.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Inst {
    Supersaw,
    SoftSaw,
    Pad,
    Pluck,
    Funk,
    Marimba,
    Acid,
    Reese,
    SawBass,
    Sub,
    PluckBass,
    Square,
    Bell,
    Glass,
    Organ,
    Strings,
    /// Strings bowed short.
    Spicc,
    Cello,
    Pizz,
    Harp,
    Kalimba,
    Upright,
    Piano,
    Felt,
    Rhodes,
    Brass,
    Horn,
    Choir,
    Flute,
    /// A booming bass that drops into its note.
    Boom,
}

impl Inst {
    fn named(name: &str) -> Option<Inst> {
        Some(match name {
            "supersaw" => Inst::Supersaw,
            "softsaw" => Inst::SoftSaw,
            "pad" => Inst::Pad,
            "pluck" => Inst::Pluck,
            "funk" => Inst::Funk,
            "marimba" => Inst::Marimba,
            "acid" => Inst::Acid,
            "reese" => Inst::Reese,
            "sawbass" => Inst::SawBass,
            "sub" => Inst::Sub,
            "pluckbass" => Inst::PluckBass,
            "square" => Inst::Square,
            "bell" => Inst::Bell,
            "glass" => Inst::Glass,
            "organ" => Inst::Organ,
            "strings" => Inst::Strings,
            "spicc" => Inst::Spicc,
            "cello" => Inst::Cello,
            "pizz" => Inst::Pizz,
            "harp" => Inst::Harp,
            "kalimba" => Inst::Kalimba,
            "upright" => Inst::Upright,
            "piano" => Inst::Piano,
            "felt" => Inst::Felt,
            "rhodes" => Inst::Rhodes,
            "brass" => Inst::Brass,
            "horn" => Inst::Horn,
            "choir" => Inst::Choir,
            "flute" => Inst::Flute,
            "boom" => Inst::Boom,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kick {
    Punch,
    /// Soft, no click.
    Thud,
    /// Rings on, for half time.
    Long,
    /// With a low tail behind it.
    Rumble,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Kit {
    pub lead: Inst,
    pub lead2: Inst,
    pub chords: Inst,
    pub bass: Inst,
    pub arp: Inst,
    /// What rings on every hop.
    pub cue: Inst,
    /// Holds the chord under the stabs.
    pub pad: Option<Inst>,
    pub kick: Kick,
}

impl Default for Kit {
    fn default() -> Kit {
        Kit { lead: Inst::Square, lead2: Inst::Pluck, chords: Inst::Pad, bass: Inst::Sub, arp: Inst::Pluck, cue: Inst::Bell, pad: None, kick: Kick::Punch }
    }
}

impl Kit {
    /// `lead=bell chords=supersaw`
    pub fn read(&mut self, text: &str) -> Option<()> {
        for pair in text.split_whitespace() {
            let (part, inst) = pair.split_once('=')?;
            if part == "kick" {
                self.kick = match inst {
                    "punch" => Kick::Punch,
                    "thud" => Kick::Thud,
                    "long" => Kick::Long,
                    "rumble" => Kick::Rumble,
                    _ => return None,
                };
                continue;
            }
            if part == "pad" {
                self.pad = if inst == "none" { None } else { Some(Inst::named(inst)?) };
                continue;
            }
            let inst = Inst::named(inst)?;
            *match part {
                "lead" => &mut self.lead,
                "lead2" => &mut self.lead2,
                "chords" => &mut self.chords,
                "bass" => &mut self.bass,
                "arp" => &mut self.arp,
                "cue" => &mut self.cue,
                _ => return None,
            } = inst;
        }
        Some(())
    }
}

/// How the whole Night swings and rings.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Echo {
    /// How late every other sixteenth comes, 0 to 0.5 of a sixteenth.
    pub swing: f32,
    /// In sixteenths, and how much comes back.
    pub time: f32,
    pub back: f32,
    pub reverb: f32,
    /// How loud the Night is as a whole, so all six match.
    pub level: f32,
}

impl Default for Echo {
    fn default() -> Echo {
        Echo { swing: 0.0, time: 6.0, back: 0.25, reverb: 0.15, level: 1.0 }
    }
}

impl Echo {
    pub fn read(&mut self, word: &str, rest: &str) -> Option<()> {
        let mut numbers = rest.split_whitespace().map(|n| n.parse::<f32>().ok().filter(|n| (0.0..=16.0).contains(n)));
        match word {
            "swing" => self.swing = numbers.next()??.min(0.5),
            "reverb" => self.reverb = numbers.next()??.min(1.0),
            "level" => self.level = numbers.next()??.min(2.0),
            "echo" => {
                self.time = numbers.next()??;
                self.back = numbers.next()??.min(0.7);
            }
            _ => return None,
        }
        Some(())
    }
}

/// A chord: its notes as semitones above the key's note, and the one below.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Chord {
    pub notes: Vec<i32>,
    pub bass: i32,
}

impl Chord {
    /// "Am", "F", "C#m7", "Gsus4", "D/F#".
    pub fn read(name: &str, key: i32) -> Option<Chord> {
        let (name, under) = name.split_once('/').map_or((name, None), |(n, u)| (n, Some(u)));
        let cut = if matches!(name.as_bytes().get(1), Some(b'#' | b'b')) { 2 } else { 1 };
        let (root, kind) = name.split_at_checked(cut)?;
        let above = |n: &str| Some((note(n)? - key).rem_euclid(12));
        let root = above(root)?;
        let shape: &[i32] = match kind {
            "" => &[0, 4, 7],
            "m" => &[0, 3, 7],
            "7" => &[0, 4, 7, 10],
            "maj7" => &[0, 4, 7, 11],
            "m7" => &[0, 3, 7, 10],
            "maj9" => &[0, 4, 7, 11, 14],
            "m9" => &[0, 3, 7, 10, 14],
            "add9" => &[0, 4, 7, 14],
            "sus2" => &[0, 2, 7],
            "sus4" => &[0, 5, 7],
            "5" => &[0, 7, 12],
            _ => return None,
        };
        let bass = match under {
            Some(u) => above(u)?,
            None => root,
        };
        Some(Chord { notes: shape.iter().map(|s| root + s).collect(), bass })
    }

    /// The note a `1 3 5 7 8` in a lane stands for. `low`: a bass line, which
    /// starts from the note below a slash.
    pub fn tone(&self, step: u8, low: bool) -> Option<i32> {
        let root = if low { self.bass } else { self.notes[0] };
        Some(match step {
            b'1' => root,
            b'3' => self.notes[1],
            b'5' => self.notes[2],
            b'7' => *self.notes.get(3).unwrap_or(&(self.notes[0] + 10)),
            b'8' => root + 12,
            _ => return None,
        })
    }
}

pub fn note(name: &str) -> Option<i32> {
    let mut letters = name.chars();
    let base = match letters.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    match letters.next() {
        None => Some(base),
        Some('#') => Some(base + 1),
        Some('b') => Some(base - 1),
        _ => None,
    }
}

/// Semitones of a scale's steps.
pub fn scale(name: &str) -> Option<[i32; 7]> {
    Some(match name {
        "major" => [0, 2, 4, 5, 7, 9, 11],
        "minor" => [0, 2, 3, 5, 7, 8, 10],
        "dorian" => [0, 2, 3, 5, 7, 9, 10],
        "phrygian" => [0, 1, 3, 5, 7, 8, 10],
        "harmonic" => [0, 2, 3, 5, 7, 8, 11],
        "lydian" => [0, 2, 4, 6, 7, 9, 11],
        "mixolydian" => [0, 2, 4, 5, 7, 9, 10],
        _ => return None,
    })
}

/// A melody character as a step of the scale, 0 being the key's note.
pub fn step(c: u8) -> Option<i32> {
    Some(match c {
        b'1'..=b'9' => i32::from(c - b'1'),
        b'a'..=b'f' => i32::from(c - b'a') + 9,
        b'z' => -1,
        b'y' => -2,
        b'x' => -3,
        _ => return None,
    })
}

/// A lane as `LANE` sixteenths. `fill` is what goes between the eighths of a
/// bar written in 8.
fn lane(text: &str, fill: impl Fn(u8) -> u8, allowed: &[u8]) -> Option<Vec<u8>> {
    let bars: Vec<&str> = text.trim().split('|').collect();
    let mut out = vec![];
    for bar in &bars {
        if !bar.bytes().all(|c| allowed.contains(&c)) {
            return None;
        }
        match bar.len() {
            STEPS => out.extend(bar.bytes()),
            n if n == STEPS / 2 => bar.bytes().for_each(|c| out.extend([c, fill(c)])),
            _ => return None,
        }
    }
    match bars.len() {
        1 => Some(out.repeat(4)),
        4 => Some(out),
        _ => None,
    }
}

const MELODY: &[u8] = b"123456789abcdefzyx.-_";
const TONES: &[u8] = b"13578._";
const STABS: &[u8] = b"xX._";
const DRUMS: &[u8] = b"kbschoqrCtnmTPgjau.";

#[derive(Clone, PartialEq, Debug)]
pub struct Tune {
    pub name: String,
    /// One per bar.
    pub chords: Vec<Chord>,
    pub lead: Vec<u8>,
    pub lead2: Vec<u8>,
    pub acid: Vec<u8>,
    pub bass: Vec<u8>,
    pub arp: Vec<u8>,
    /// Empty: the chord is held.
    pub chd: Vec<u8>,
    pub drums: Vec<Vec<u8>>,
    pub kit: Kit,
    pub duck: f32,
    pub sweep: Option<(f32, f32)>,
    pub open: f32,
    pub rise: bool,
    pub hit: bool,
    pub under: bool,
    pub wind: bool,
    pub cut: bool,
}

impl Tune {
    pub fn new(name: &str, kit: Kit) -> Tune {
        Tune {
            name: name.to_owned(),
            chords: vec![],
            lead: vec![],
            lead2: vec![],
            acid: vec![],
            bass: vec![],
            arp: vec![],
            chd: vec![],
            drums: vec![],
            kit,
            duck: 0.0,
            sweep: None,
            open: 0.4,
            rise: false,
            hit: false,
            under: false,
            wind: false,
            cut: false,
        }
    }

    pub fn knows(word: &str) -> bool {
        ["chords", "lead", "lead2", "acid", "bass", "arp", "chd", "drum", "duck", "sweep", "open", "kit", "rise", "hit", "under", "wind", "cut"].contains(&word)
    }

    /// One line of the tune's block. `None`: it can't be read.
    pub fn read(&mut self, word: &str, rest: &str, key: i32) -> Option<()> {
        let number = |n: &str| n.parse::<f32>().ok().filter(|n| (0.0..=1.0).contains(n));
        let melody = |_| b'.';
        let tones = |c| if c == b'.' { b'.' } else { b'_' };
        match word {
            "chords" => {
                self.chords = rest.split_whitespace().map(|c| Chord::read(c, key)).collect::<Option<_>>()?;
                return (self.chords.len() == 4).then_some(());
            }
            "lead" => self.lead = lane(rest, melody, MELODY)?,
            "lead2" => self.lead2 = lane(rest, melody, MELODY)?,
            "acid" => self.acid = lane(rest, melody, MELODY)?,
            "bass" => self.bass = lane(rest, tones, TONES)?,
            "arp" => self.arp = lane(rest, tones, TONES)?,
            "chd" => self.chd = lane(rest, tones, STABS)?,
            "drum" => self.drums.push(lane(rest, |_| b'.', DRUMS)?),
            "duck" => self.duck = number(rest)?,
            "open" => self.open = number(rest)?,
            "sweep" => {
                let (from, to) = rest.split_once(' ')?;
                self.sweep = Some((number(from)?, number(to.trim())?));
            }
            "kit" => self.kit.read(rest)?,
            "rise" => self.rise = true,
            "hit" => self.hit = true,
            "under" => self.under = true,
            "wind" => self.wind = true,
            "cut" => self.cut = true,
            _ => return None,
        }
        Some(())
    }
}
