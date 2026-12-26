//! Igloo 21's mixing desk, in plain numbers: no Windows and no clock but the
//! count of frames made, so that every start is on the dot and all of it can
//! be tested. `igloo_sound` says what happens and feeds the output from
//! `render`. The mix is the approved page's (its WebAudio graph): the room and
//! the song with its layers make the "bed", which steps back as one; the
//! sounds of the table lie on top; a limiter ends it.

use std::{collections::HashMap, sync::Arc};

use super::{igloo_sound::Hit, sound::Song};

/// Frames a second, in and out. A recording at another rate is not played.
pub const RATE: u32 = 44_100;

pub const fn frames(secs: f64) -> u64 {
    (secs * RATE as f64) as u64
}

/// A layer goes round in exactly 12.8 s; the song is a whole number of those.
pub const LAYER: u64 = 564_480;
/// The layers start this long after the song.
const LAYER_AFTER: u64 = frames(0.02);
/// The layers, how many top bets bring each in, and how loud it is.
const LAYERS: [(&str, usize, f32); 2] = [("layer-pulse", 2, 0.55), ("layer-ice", 3, 0.5)];
const SONG_GAIN: f32 = 1.1;
/// The song under the cards.
const SONG_BUS: f32 = 0.44;
const ROOM_GAIN: f32 = 0.35;
const BURN_GAIN: f32 = 0.45;
/// A song starts this long after it may, so that it never bursts in.
const SONG_AFTER: u64 = frames(0.15);
/// How long a song that is stopped is still made: its .5 s of fading and the tail.
const SONG_OUT: u64 = frames(0.75);
const BURN_OUT: u64 = frames(1.5);
/// A sound this late is not played any more.
const LATE: u64 = frames(0.25);
/// No more sounds than this wait or ring.
const MOST: usize = 96;

/// A gain on its way to a target, as WebAudio's `setTargetAtTime` takes it
/// there: the rest of the way shrinks by 1/e every `tau` seconds.
#[derive(Clone, Copy)]
pub(super) struct Ease {
    now: f32,
    to: f32,
    step: f32,
}

impl Ease {
    pub(super) fn at(now: f32) -> Ease {
        Ease { now, to: now, step: 1.0 }
    }

    pub(super) fn to(&mut self, to: f32, tau: f32) {
        self.to = to;
        self.step = if tau > 0.0 { -(-1.0 / (tau * RATE as f32)).exp_m1() } else { 1.0 };
    }

    pub(super) fn next(&mut self) -> f32 {
        let gain = self.now;
        self.now += (self.to - self.now) * self.step;
        gain
    }
}

/// The frame `at` of a recording, a mono one on both sides.
fn frame_of(clip: &Song, at: u64) -> [f32; 2] {
    let channels = usize::from(clip.channels);
    let first = at as usize * channels;
    let sample = |i: usize| clip.pcm.get(first + i).map_or(0.0, |&s| f32::from(s) / 32768.0);
    [sample(0), sample(channels - 1)]
}

fn length(clip: &Song) -> u64 {
    (clip.pcm.len() / usize::from(clip.channels)) as u64
}

fn add(sum: &mut [f32; 2], sound: [f32; 2], gain: f32) {
    sum[0] += sound[0] * gain;
    sum[1] += sound[1] * gain;
}

/// A sound played once.
struct Shot {
    clip: Arc<Song>,
    start: u64,
    gain: f32,
    bus: Bus,
}

enum Bus {
    Cards,
    Chips,
    Music,
}

/// A sound that goes round until it has faded away.
struct Loop {
    clip: Arc<Song>,
    start: u64,
    end: Option<u64>,
    gain: Ease,
}

impl Loop {
    fn frame(&mut self, now: u64) -> [f32; 2] {
        let gain = self.gain.next();
        let [l, r] = frame_of(&self.clip, (now - self.start) % length(&self.clip));
        [l * gain, r * gain]
    }
}

// Gain rides of the approved 48-bar arrangement. Use the song clock, even
// when a layer is turned down, so rejoining never restarts its phrase.
const ICE: &[(f32, f32)] = &[
    (0.0, 0.14), (8.0, 0.14), (12.0, 0.45), (18.0, 0.45), (22.0, 0.08),
    (25.0, 0.08), (30.0, 0.68), (34.0, 0.68), (38.0, 0.19), (44.0, 0.19),
    (48.0, 0.84), (53.0, 0.84), (57.0, 0.24), (60.0, 0.24), (64.0, 1.0),
    (66.96, 1.0), (67.48, 0.19), (70.15, 0.19), (70.52, 0.84), (73.4, 0.84),
    (74.0, 0.26), (76.6, 0.26), (77.12, 0.08), (82.8, 0.08), (83.4, 0.64),
    (86.2, 0.64), (86.7, 0.16), (89.6, 0.16), (94.0, 0.04), (98.0, 0.31),
    (102.0, 0.31), (107.0, 0.76), (110.0, 0.76), (115.0, 0.12), (119.0, 0.12),
    (123.0, 0.52), (128.0, 0.52), (134.0, 0.16), (139.0, 0.16), (144.0, 0.81),
    (149.0, 0.81), (153.6, 0.14),
];
const PULSE: &[(f32, f32)] = &[
    (0.0, 0.47), (11.0, 0.56), (23.0, 0.9), (39.0, 0.68), (50.0, 0.72),
    (62.0, 1.0), (75.2, 1.0), (77.0, 0.56), (89.6, 0.56), (97.0, 0.32),
    (104.0, 0.83), (128.0, 1.0), (141.0, 0.91), (151.0, 0.47), (153.6, 0.47),
];

fn contour(points: &[(f32, f32)], at: u64) -> f32 {
    let seconds = (at % (12 * LAYER)) as f32 / RATE as f32;
    let next = points.partition_point(|&(t, _)| t <= seconds).min(points.len() - 1);
    let (a, low) = points[next - 1];
    let (b, high) = points[next];
    low + (high - low) * ((seconds - a) / (b - a))
}

/// One playing of the song with its layers, which keep time with it by
/// counting from the same start.
struct Band {
    start: u64,
    end: Option<u64>,
    fade: Ease,
    song: (Arc<Song>, Ease),
    layers: [Option<(Arc<Song>, Ease)>; 2],
}

impl Band {
    /// Joining layers make the rest give way, so the whole stays as loud.
    fn stakes(&mut self, top_bets: usize) {
        let room = match top_bets {
            0 | 1 => 1.0,
            2 => 0.97,
            _ => 0.943,
        };
        self.song.1.to(SONG_GAIN * room, 1.2);
        for (layer, (_, from, loud)) in self.layers.iter_mut().zip(LAYERS) {
            if let Some((_, gain)) = layer {
                let joins = top_bets >= from;
                gain.to(if joins { loud * room } else { 0.0 }, if joins { 1.2 } else { 0.9 });
            }
        }
    }

    fn frame(&mut self, now: u64) -> [f32; 2] {
        let mut sum = [0.0; 2];
        if now < self.start {
            return sum;
        }
        let at = now - self.start;
        add(&mut sum, frame_of(&self.song.0, at % length(&self.song.0)), self.song.1.next());
        for (layer, points) in self.layers.iter_mut().zip([PULSE, ICE]) {
            let Some((clip, gain)) = layer else { continue };
            let gain = gain.next();
            if gain > 0.0 && at >= LAYER_AFTER {
                let pos = at - LAYER_AFTER;
                let shape = if length(&self.song.0) == 12 * LAYER { contour(points, at) } else { 1.0 };
                add(&mut sum, frame_of(clip, pos % LAYER), gain * shape);
            }
        }
        let fade = self.fade.next();
        [sum[0] * fade, sum[1] * fade]
    }
}

/// What is left of the song and the room while somebody speaks: 5 dB less.
pub(super) const ASIDE: f32 = 0.55;

/// How far behind the limiter hears what goes in, so that it is down in time.
const LIMITER: u64 = frames(0.006);
/// And the ceiling behind that.
const CEILING: u64 = frames(0.002);
/// How late the whole desk is.
pub const LOOKAHEAD: u64 = LIMITER + CEILING;
const THRESHOLD: f32 = -5.0;
const KNEE: f32 = 4.0;
const RATIO: f32 = 8.0;

/// What a level of `db` leaves the limiter as, before the make-up.
fn curve(db: f32) -> f32 {
    let over = db - THRESHOLD;
    let slope = 1.0 / RATIO - 1.0;
    if over <= 0.0 {
        db
    } else if over < KNEE {
        db + slope * over * over / (2.0 * KNEE)
    } else {
        db + slope * (over - KNEE / 2.0)
    }
}

/// WebAudio's compressor with the page's numbers, its make-up gain too:
/// (1 / what full scale comes out as) to the power of 0.6.
struct Limiter {
    late: Vec<[f32; 2]>,
    at: usize,
    /// How far it is turned down now, in dB.
    down: f32,
    makeup: f32,
}

impl Limiter {
    fn new() -> Limiter {
        Limiter { late: vec![[0.0; 2]; LIMITER as usize], at: 0, down: 0.0, makeup: -0.6 * curve(0.0) }
    }

    fn next(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let level = 20.0 * frame[0].abs().max(frame[1].abs()).max(1e-6).log10();
        let want = level - curve(level);
        let tau = if want > self.down { 0.002 } else { 0.12 };
        self.down += (want - self.down) * -(-1.0 / (tau * RATE as f32)).exp_m1();
        let gain = 10f32.powf((self.makeup - self.down) / 20.0);
        let out = std::mem::replace(&mut self.late[self.at], frame);
        self.at = (self.at + 1) % self.late.len();
        out.map(|s| s * gain)
    }
}

/// The highest the desk goes at the usual volume. The approved mix stays under
/// it, so there it changes nothing.
const HIGHEST: f32 = 0.89;

/// The ceiling when the volume is `louder` times the usual: lower, as the
/// cards and voices that Windows adds to this are louder then too.
fn highest(louder: f32) -> f32 {
    HIGHEST / louder.max(1.0).powf(0.7)
}

/// What the limiter lets through at a high volume would be cut off flat, which
/// is heard as a crackle. This turns it down just before instead.
struct Ceiling {
    late: Vec<[f32; 2]>,
    /// What each frame that waits may be turned up to at most, and the frames'
    /// own share of the turning down.
    may: Vec<f32>,
    at: usize,
    gain: f32,
}

impl Ceiling {
    fn new() -> Ceiling {
        Ceiling { late: vec![[0.0; 2]; CEILING as usize], may: vec![1.0; CEILING as usize], at: 0, gain: 1.0 }
    }

    fn next(&mut self, frame: [f32; 2], highest: f32) -> [f32; 2] {
        let level = frame[0].abs().max(frame[1].abs());
        let may = if level > highest { highest / level } else { 1.0 };
        if may < 1.0 || self.gain < 1.0 {
            // Down in a straight line, to be there when the loudest of those
            // that wait comes out, the one that does now first; up again over
            // a tenth of a second.
            let n = self.may.len();
            let waiting = (0..n).map(|i| self.may[(self.at + i) % n]).chain([may]);
            let step = waiting.zip(1u16..).map(|(may, ahead)| (may - self.gain) / f32::from(ahead)).fold(f32::INFINITY, f32::min);
            self.gain += step.min((1.0 - self.gain) * 0.000_25);
            if self.gain > 0.999_9 {
                self.gain = 1.0;
            }
        }
        let out = std::mem::replace(&mut self.late[self.at], frame);
        self.may[self.at] = may;
        self.at = (self.at + 1) % self.late.len();
        out.map(|s| (s * self.gain).clamp(-1.0, 1.0))
    }
}

/// A whole mono sound times `gain`, its peaks kept under `highest`.
pub(super) fn raised(sound: &mut [i16], gain: f32, highest: f32) {
    let most = sound.iter().map(|s| s.unsigned_abs()).max().map_or(0.0, |s| f32::from(s) / 32768.0);
    if most * gain <= highest {
        sound.iter_mut().for_each(|s| *s = (f32::from(*s) * gain) as i16);
        return;
    }
    // The ceiling hears ahead: what comes out is `late` frames old.
    let mut ceiling = Ceiling::new();
    let late = ceiling.late.len();
    for i in 0..sound.len() + late {
        let coming = sound.get(i).map_or(0.0, |&s| f32::from(s) / 32768.0 * gain);
        let [out, _] = ceiling.next([coming; 2], highest);
        if let Some(at) = i.checked_sub(late) {
            sound[at] = (out * 32767.0) as i16;
        }
    }
}

/// Where a sound starts that is to be heard `due` seconds from now, when
/// `played` frames have been heard and `made` rendered. `None`: too late.
pub fn start_for(due: f64, played: u64, made: u64) -> Option<u64> {
    let at = played as i64 + (due * f64::from(RATE)).round() as i64 - LOOKAHEAD as i64;
    (at + LATE as i64 >= made as i64).then(|| at.max(made as i64) as u64)
}

/// What the settings allow: each the share of the usual volume notch's gain,
/// `None` when it is not to be heard.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Levels {
    pub song: Option<f32>,
    pub room: Option<f32>,
    /// The count and the last hit of a win, with the chips.
    pub hits: Option<f32>,
    /// A card turned slowly.
    pub cards: Option<f32>,
}

pub struct Mixer {
    /// The recordings decoded so far, by file name; the room's is "room".
    clips: HashMap<&'static str, Arc<Song>>,
    /// Frames rendered.
    now: u64,
    levels: Levels,
    bed: Ease,
    song_volume: Ease,
    room_volume: Ease,
    hits_volume: Ease,
    cards_volume: Ease,
    /// The whole, which goes when the page is left.
    out: Ease,
    bands: Vec<Band>,
    top_bets: usize,
    room: Option<Loop>,
    burning: bool,
    burns: Vec<Loop>,
    shots: Vec<Shot>,
    /// 1, or less while somebody speaks.
    talk: Ease,
    limiter: Limiter,
    ceiling: Ceiling,
    highest: f32,
    random: u32,
    last_take: usize,
}

impl Mixer {
    pub fn new(seed: u32) -> Mixer {
        Mixer {
            clips: HashMap::new(),
            now: 0,
            levels: Levels::default(),
            bed: Ease::at(1.0),
            song_volume: Ease::at(0.0),
            room_volume: Ease::at(1.0),
            hits_volume: Ease::at(0.0),
            cards_volume: Ease::at(0.0),
            out: Ease::at(1.0),
            bands: Vec::new(),
            top_bets: 0,
            room: None,
            burning: false,
            burns: Vec::new(),
            shots: Vec::new(),
            talk: Ease::at(1.0),
            limiter: Limiter::new(),
            ceiling: Ceiling::new(),
            highest: HIGHEST,
            random: seed.max(1),
            last_take: usize::MAX,
        }
    }

    pub fn now(&self) -> u64 {
        self.now
    }

    /// A recording is decoded.
    pub fn give(&mut self, name: &'static str, mut clip: Song) {
        if clip.rate != RATE || !(1..=2).contains(&clip.channels) || clip.pcm.len() < usize::from(clip.channels) {
            return;
        }
        let channels = usize::from(clip.channels);
        if LAYERS.iter().any(|l| l.0 == name) {
            clip.pcm.resize(LAYER as usize * channels, 0);
        } else if name == "song" {
            // To a whole number of layers, or they would drift apart.
            let rounds = (length(&clip) + LAYER / 2) / LAYER;
            if rounds > 0 && length(&clip).abs_diff(rounds * LAYER) < frames(0.1) {
                clip.pcm.resize((rounds * LAYER) as usize * channels, 0);
            }
        }
        self.clips.insert(name, Arc::new(clip));
        self.follow();
    }

    pub fn set(&mut self, levels: Levels) {
        self.levels = levels;
        self.highest = highest([levels.song, levels.room, levels.hits, levels.cards].into_iter().flatten().fold(1.0, f32::max));
        self.follow();
    }

    /// Starts and stops what goes round, to match what is wanted and decoded.
    fn follow(&mut self) {
        // Before the first frame there is nothing to glide from.
        let tau = if self.now == 0 { 0.0 } else { 0.05 };
        let now = self.now;
        self.hits_volume.to(self.levels.hits.unwrap_or(0.0), tau);
        self.cards_volume.to(self.levels.cards.unwrap_or(0.0), tau);

        if let Some(volume) = self.levels.song {
            self.song_volume.to(volume, tau);
            if self.bands.iter().all(|b| b.end.is_some()) {
                if let Some(song) = self.clips.get("song") {
                    let mut fade = Ease::at(0.0);
                    fade.to(1.0, 1.3);
                    let layers = LAYERS.map(|l| self.clips.get(l.0).map(|c| (c.clone(), Ease::at(0.0))));
                    let song = (song.clone(), Ease::at(SONG_GAIN));
                    let mut band = Band { start: now + SONG_AFTER, end: None, fade, song, layers };
                    band.stakes(self.top_bets);
                    self.bands.push(band);
                }
            }
        } else {
            self.song_volume.to(0.0, tau);
            for band in self.bands.iter_mut().filter(|b| b.end.is_none()) {
                band.end = Some(now + SONG_OUT);
                band.fade.to(0.0, 0.12);
            }
        }

        if let Some(volume) = self.levels.room {
            self.room_volume.to(volume, tau);
            if self.room.is_none() {
                self.room = self.clips.get("room").map(|c| Loop { clip: c.clone(), start: now, end: None, gain: Ease::at(0.0) });
            }
        }
        if let Some(room) = &mut self.room {
            let on = self.levels.room.is_some();
            room.gain.to(if on { ROOM_GAIN } else { 0.0 }, if on { 0.4 } else { 0.12 });
        }

        let burning = self.burns.iter().any(|b| b.end.is_none());
        if self.burning && !burning {
            if let Some(clip) = self.clips.get("burn-loop") {
                self.burns.push(Loop { clip: clip.clone(), start: now, end: None, gain: Ease::at(BURN_GAIN) });
            }
        } else if !self.burning && burning {
            for burn in self.burns.iter_mut().filter(|b| b.end.is_none()) {
                burn.end = Some(now + BURN_OUT);
                burn.gain.to(0.0, 0.25);
            }
        }
    }

    /// Play `hit` from frame `start`. A sound not decoded yet is left out.
    pub fn hit(&mut self, hit: Hit, start: u64) {
        let bus = if matches!(hit, Hit::Lift | Hit::Snap | Hit::QuickSnap | Hit::Turn) { Bus::Cards } else { Bus::Chips };
        if let Some(clip) = self.clips.get("windowlight").filter(|_| matches!(hit, Hit::Rare) && self.levels.song.is_some() && self.shots.len() + 1 < MOST) {
            self.shots.push(Shot { clip: clip.clone(), start: start.max(self.now), gain: 0.24, bus: Bus::Music });
        }
        let (name, gain) = match hit {
            Hit::Tick { step, of } => {
                let gain = 0.34 + 0.16 * f32::from(step.saturating_sub(1)) / f32::from(of.max(1));
                let Some(name) = self.take(step.clamp(1, 20)) else { return };
                (name, gain)
            }
            Hit::Land(tier) => match tier {
                0 | 1 => ("land-good".to_owned(), 0.5),
                2 => ("land-big".to_owned(), 0.62),
                _ => ("land-huge".to_owned(), 0.75),
            },
            Hit::Lift => ("flip-lift".to_owned(), 0.8),
            Hit::Snap => ("flip-snap".to_owned(), 1.0),
            Hit::QuickSnap => ("flip-snap".to_owned(), 0.8),
            Hit::Turn => ("flip-turn".to_owned(), 0.5),
            Hit::Rare => ("rare".to_owned(), 0.5),
            Hit::Thump(strength) => ("thump".to_owned(), 0.85 * strength.clamp(0.0, 1.0)),
        };
        if let Some(clip) = self.clips.get(name.as_str()).filter(|_| self.shots.len() < MOST) {
            self.shots.push(Shot { clip: clip.clone(), start: start.max(self.now), gain, bus });
        }
    }

    /// One of a tick's three takes, never the same as the last.
    fn take(&mut self, step: u8) -> Option<String> {
        let name = |take: usize| format!("tick-{step:02}-{}", ['a', 'b', 'c'][take]);
        let there: Vec<usize> = (0..3).filter(|&t| self.clips.contains_key(name(t).as_str())).collect();
        let others: Vec<usize> = there.iter().copied().filter(|&t| t != self.last_take).collect();
        let from = if others.is_empty() { there } else { others };
        // Xorshift: plenty for picking a take.
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        let take = *from.get(self.random as usize % from.len().max(1))?;
        self.last_take = take;
        Some(name(take))
    }

    /// Sounds that have not started are not played.
    pub fn cancel(&mut self) {
        let now = self.now;
        self.shots.retain(|s| s.start < now);
    }

    /// The song and the room go to `level` in about `secs`.
    pub fn bed(&mut self, level: f32, secs: f32) {
        self.bed.to(level, secs / 3.0);
    }

    pub fn stakes(&mut self, top_bets: usize) {
        if top_bets != self.top_bets {
            self.top_bets = top_bets;
            self.bands.iter_mut().for_each(|b| b.stakes(top_bets));
        }
    }

    /// The song and the room give way to a voice. Where a big win has hushed
    /// them already they stay as they are.
    pub fn talk(&mut self, on: bool) {
        self.talk.to(if on { ASIDE } else { 1.0 }, if on { 0.1 } else { 0.5 });
    }

    pub fn burn(&mut self, on: bool) {
        self.burning = on;
        self.follow();
    }

    /// All of it goes, in about .4 s.
    pub fn leave(&mut self) {
        self.out.to(0.0, 0.08);
    }

    /// The next frames, left and right taking turns.
    pub fn render(&mut self, out: &mut [f32]) {
        for pair in out.as_chunks_mut::<2>().0 {
            let now = self.now;
            let mut song = [0.0; 2];
            for band in &mut self.bands {
                add(&mut song, band.frame(now), 1.0);
            }
            let music = SONG_BUS * self.song_volume.next();
            let mut bed = [song[0] * music, song[1] * music];
            let volume = self.room_volume.next();
            if let Some(room) = &mut self.room {
                add(&mut bed, room.frame(now), volume);
            }
            let level = self.bed.next().min(self.talk.next());

            let (mut hits, mut cards) = ([0.0; 2], [0.0; 2]);
            for shot in &self.shots {
                if let Some(at) = now.checked_sub(shot.start) {
                    let frame = frame_of(&shot.clip, at);
                    match shot.bus {
                        Bus::Cards => add(&mut cards, frame, shot.gain),
                        Bus::Chips => add(&mut hits, frame, shot.gain),
                        Bus::Music => add(&mut bed, frame, shot.gain * music),
                    }
                }
            }
            for burn in &mut self.burns {
                add(&mut hits, burn.frame(now), 1.0);
            }
            let (chips, turned) = (self.hits_volume.next(), self.cards_volume.next());

            let mix = [0, 1].map(|i| bed[i] * level + hits[i] * chips + cards[i] * turned);
            let [l, r] = self.ceiling.next(self.limiter.next(mix), self.highest);
            let whole = self.out.next();
            (pair[0], pair[1]) = (l * whole, r * whole);
            self.now += 1;
        }
        let now = self.now;
        self.shots.retain(|s| now < s.start + length(&s.clip));
        self.bands.retain(|b| b.end.is_none_or(|end| now < end));
        self.burns.retain(|b| b.end.is_none_or(|end| now < end));
    }
}

#[cfg(test)]
mod tests;
