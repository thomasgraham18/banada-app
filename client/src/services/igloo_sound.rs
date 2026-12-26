//! The igloo's band. The room (wind and the fire) sounds under every game played
//! in the igloo and in the game room, one sound that runs on from game to game. The rest is Igloo 21's
//! own: the song that never ends, the layers that join when
//! much is riding, and the sounds of a big win, all mixed here so
//! that they can step back for each other and start on the dot. The table says
//! what happens; the shell's `tick` says what may be heard.
//!
//! The mixing is `mixer`'s. It runs on a thread of its own, which holds an
//! output open while there may be something to hear; another thread decodes.
//! The recordings may not lie in the public repo, so `build.rs` packs them
//! from the release PC's sounds folder; a build without them is silent. A PC
//! without a sound card stays silent too.

use std::{
    cell::RefCell,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use eframe::egui;

use super::{
    card_sounds::{decode, level, USUAL_NOTCH},
    mixer::{self, Levels, Mixer},
    place_sounds::{self, ROOM},
    sound::{Song, Stream, BLOCK},
};

include!(concat!(env!("OUT_DIR"), "/igloo21.rs"));

/// Was the song packed into this build? Without it the card tables' music
/// plays at Igloo 21 too.
pub fn has_song() -> bool {
    IGLOO21.iter().any(|&(name, _)| name == "song")
}

/// A sound of a big win.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    /// Step `1..=20` of a count, a note higher each time.
    Tick { step: u8, of: u8 },
    /// The count's last hit: 1 good, 2 big, 3 huge.
    Land(u8),
    /// His hidden card is lifted slowly, and comes down.
    Lift,
    Snap,
    /// The same for a card he draws in the hush.
    QuickSnap,
    /// His hidden card turned in the usual way.
    Turn,
    /// A rare hand is called out.
    Rare,
    /// The table's heartbeat, this strong (0 to 1).
    Thump(f32),
}

/// As table music does: this long with nothing else playing before the song
/// starts, so that a player only just heard of isn't talked over.
const WAIT: f64 = 2.5;
/// Between tries for a sound output.
const RETRY: Duration = Duration::from_secs(3);
/// An output that takes no block for this long is gone.
const STUCK: Duration = Duration::from_secs(2);
/// What leaving takes.
const LEAVE: u64 = mixer::frames(0.4);

/// What the UI tells the band.
#[derive(Clone, Copy)]
enum Word {
    Levels(Levels),
    /// Heard at this moment.
    Hit(Hit, Instant),
    Cancel,
    Bed(f32, f32),
    Stakes(usize),
    Burn(bool),
    Talk(bool),
}

/// The UI's side: what was last said, for a band that starts later.
struct Table {
    band: Option<Sender<Word>>,
    levels: Levels,
    /// egui's time and the clock at the same moment.
    clock: Option<(f64, Instant)>,
    /// Since when the song may be heard.
    since: Option<f64>,
    bed: f32,
    stakes: usize,
    burn: bool,
    talk: bool,
    table: bool,
}

impl Default for Table {
    fn default() -> Table {
        Table { band: None, levels: Levels::default(), clock: None, since: None, bed: 1.0, stakes: 0, burn: false, talk: false, table: false }
    }
}

impl Table {
    fn say(&self, word: Word) {
        if let Some(band) = &self.band {
            // A band that could not be kept is silence.
            let _ = band.send(word);
        }
    }

    /// The band goes: it fades out by itself once nobody talks to it. The
    /// count's hush and fire are over with it.
    fn close(&mut self) {
        (self.band, self.bed, self.burn) = (None, 1.0, false);
    }

    /// The table is left, and the fire goes on: nothing of a win stays with it.
    fn stand_up(&mut self) {
        (self.bed, self.burn) = (1.0, false);
        self.say(Word::Cancel);
        self.say(Word::Bed(1.0, 0.5));
        self.say(Word::Burn(false));
    }

    fn open(&mut self) {
        let (say, heard) = mpsc::channel();
        if thread::Builder::new().name("igloo-sound".into()).spawn(move || run(heard)).is_ok() {
            self.band = Some(say);
            self.say(Word::Levels(self.levels));
            self.say(Word::Bed(self.bed, 0.0));
            self.say(Word::Stakes(self.stakes));
            self.say(Word::Burn(self.burn));
            self.say(Word::Talk(self.talk));
        }
    }
}

thread_local! {
    // The UI thread's alone.
    static TABLE: RefCell<Table> = RefCell::default();
}

/// Play `hit` at egui's time `at`.
pub fn hit(hit: Hit, at: f64) {
    TABLE.with_borrow(|t| {
        if let Some((time, clock)) = t.clock {
            let due = if at >= time {
                clock.checked_add(Duration::try_from_secs_f64(at - time).unwrap_or_default())
            } else {
                clock.checked_sub(Duration::try_from_secs_f64(time - at).unwrap_or_default())
            };
            t.say(Word::Hit(hit, due.unwrap_or(clock)));
        }
    });
}

/// What waits is not played: the player skipped it.
pub fn cancel() {
    TABLE.with_borrow(|t| t.say(Word::Cancel));
}

/// The song and the room go to `level` (1: as they are) in about `secs`.
pub fn bed(level: f32, secs: f32) {
    TABLE.with_borrow_mut(|t| {
        t.bed = level;
        t.say(Word::Bed(level, secs));
    });
}

/// This many top bets are riding (0 to 3): layers of the song join.
pub fn stakes(top_bets: usize) {
    TABLE.with_borrow_mut(|t| {
        if t.stakes != top_bets {
            t.stakes = top_bets;
            t.say(Word::Stakes(top_bets));
        }
    });
}

/// The number burns, or no longer.
pub fn burn(on: bool) {
    TABLE.with_borrow_mut(|t| {
        if t.burn != on {
            t.burn = on;
            t.say(Word::Burn(on));
        }
    });
}

/// Somebody speaks, or no longer: the song and the room give way.
pub fn talk(on: bool) {
    TABLE.with_borrow_mut(|t| {
        if t.talk != on {
            t.talk = on;
            t.say(Word::Talk(on));
        }
    });
}

/// What may be heard in the igloo: the volume notch of each, `None` when it may
/// not.
#[derive(Clone, Copy, Default)]
pub struct Want {
    pub song: Option<u8>,
    pub room: Option<u8>,
    /// The count of a big win, with the chips.
    pub hits: Option<u8>,
    /// The card he turns slowly, with the cards.
    pub cards: Option<u8>,
    /// Igloo 21 or Hold'em is on screen.
    pub table: bool,
}

/// Every frame: `None` when neither the game room nor a game of the igloo is on
/// screen.
pub fn tick(ctx: &egui::Context, want: Option<Want>) {
    let now = ctx.input(|i| i.time);
    TABLE.with_borrow_mut(|t| {
        t.clock = Some((now, Instant::now()));
        let want = want.unwrap_or_default();
        let share = |notch: u8| level(notch) / level(USUAL_NOTCH);
        let song = want.song.filter(|_| has_song());
        let since = song.map(|_| *t.since.get_or_insert(now));
        if since.is_none() {
            t.since = None;
        }
        let waits = since.map_or(0.0, |since| WAIT - (now - since));
        if waits > 0.0 {
            ctx.request_repaint_after(Duration::from_secs_f64(waits));
        }
        let levels = Levels {
            song: song.filter(|_| waits <= 0.0).map(share),
            room: want.room.filter(|_| ROOM.is_some()).map(share),
            hits: want.hits.filter(|_| !IGLOO21.is_empty()).map(share),
            cards: want.cards.filter(|_| !IGLOO21.is_empty()).map(share),
        };
        if std::mem::replace(&mut t.table, want.table) && !want.table {
            t.stand_up();
        }
        let changed = std::mem::replace(&mut t.levels, levels) != levels;
        if song.is_none() && levels.room.is_none() && levels.hits.is_none() && levels.cards.is_none() {
            t.close();
        } else if t.band.is_none() {
            t.open();
        } else if changed {
            t.say(Word::Levels(levels));
        }
    });
}

/// Unpacks the recordings, the fire and those of a win first, until nobody wants
/// them.
fn unpack(give: &Sender<(&'static str, Song)>) {
    let long = |name: &str| name == "song" || name.starts_with("layer-");
    let send = |name, song: Option<Song>| song.is_none_or(|song| give.send((name, song)).is_ok());
    if !send("room", ROOM.and_then(decode).map(place_sounds::seamless)) {
        return;
    }
    for &(name, bytes) in IGLOO21.iter().filter(|s| !long(s.0)) {
        if !send(name, decode(bytes)) {
            return;
        }
    }
    if !send("windowlight", super::signatures::RARE_HAND.and_then(decode)) {
        return;
    }
    // The song after its layers, as it starts with those that are there.
    for name in ["layer-pulse", "layer-ice", "song"] {
        let Some(&(name, bytes)) = IGLOO21.iter().find(|s| s.0 == name) else { continue };
        if !send(name, decode(bytes)) {
            return;
        }
    }
}

/// The band with everything unpacked: for `balance`.
#[cfg(test)]
pub fn rehearsal() -> Option<Mixer> {
    if !has_song() {
        return None;
    }
    let (give, given) = mpsc::channel();
    unpack(&give);
    let mut mixer = Mixer::new(21);
    given.try_iter().for_each(|(name, song)| mixer.give(name, song));
    Some(mixer)
}

/// Passes on one word. `played`: how much of the mixer's frames has been
/// heard; `None` without an output, when a hit has nowhere to go.
fn pass_on(mixer: &mut Mixer, word: Word, played: Option<u64>, now: Instant) {
    match word {
        Word::Levels(levels) => mixer.set(levels),
        Word::Hit(hit, due) => {
            let secs = match due.checked_duration_since(now) {
                Some(ahead) => ahead.as_secs_f64(),
                None => -now.duration_since(due).as_secs_f64(),
            };
            if let Some(start) = played.and_then(|played| mixer::start_for(secs, played, mixer.now())) {
                mixer.hit(hit, start);
            }
        }
        Word::Cancel => mixer.cancel(),
        Word::Bed(level, secs) => mixer.bed(level, secs),
        Word::Stakes(top_bets) => mixer.stakes(top_bets),
        Word::Burn(on) => mixer.burn(on),
        Word::Talk(on) => mixer.talk(on),
    }
}

/// The output and what the mixer had made when it was opened.
struct Output {
    stream: Stream,
    from: u64,
    /// When it last took a block.
    took: Instant,
}

impl Output {
    fn played(&mut self) -> u64 {
        self.from + self.stream.played()
    }

    /// Fill what is free. `false`: the device is gone.
    fn feed(&mut self, mixer: &mut Mixer, until: Option<u64>) -> bool {
        let mut mix = [0.0; 2 * BLOCK];
        while self.stream.free() && until.is_none_or(|until| mixer.now() < until) {
            mixer.render(&mut mix);
            if !self.stream.write(&mix.map(|s| (s * 32767.0) as i16)) {
                return false;
            }
            self.took = Instant::now();
        }
        self.took.elapsed() < STUCK
    }
}

/// The band's thread: until the UI hangs up and the last of it has faded.
fn run(words: Receiver<Word>) {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos());
    let mut mixer = Mixer::new(seed);
    let mut output: Option<Output> = None;
    let mut unpacked: Option<Receiver<(&'static str, Song)>> = None;
    let mut tried: Option<Instant> = None;
    // Where the mixer's frames end, once leaving.
    let mut until = None;
    loop {
        while until.is_none() {
            match words.try_recv() {
                Ok(word) => {
                    let played = output.as_mut().map(Output::played);
                    pass_on(&mut mixer, word, played, Instant::now());
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    mixer.leave();
                    until = Some(mixer.now() + LEAVE);
                }
            }
        }
        for (name, song) in unpacked.iter().flat_map(|u| u.try_iter()) {
            mixer.give(name, song);
        }
        if output.is_none() && until.is_none() && tried.is_none_or(|t| t.elapsed() >= RETRY) {
            tried = Some(Instant::now());
            output = Stream::open().map(|stream| Output { stream, from: mixer.now(), took: Instant::now() });
            if output.is_some() && unpacked.is_none() {
                let (give, given) = mpsc::channel();
                let _ = thread::Builder::new().name("igloo-unpack".into()).spawn(move || unpack(&give));
                unpacked = Some(given);
            }
        }
        match &mut output {
            Some(out) => {
                if !out.feed(&mut mixer, until) {
                    output = None;
                    continue;
                }
                // Gone once the last block written has been heard too.
                if until.is_some_and(|until| mixer.now() >= until && out.played() >= until) {
                    return;
                }
                out.stream.wait();
            }
            None if until.is_some() => return,
            // No sound card, or it was taken away: wait without spinning.
            None => match words.recv_timeout(RETRY) {
                Ok(word) => pass_on(&mut mixer, word, None, Instant::now()),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packed_recordings_are_sounds() {
        for &(name, bytes) in IGLOO21 {
            let song = decode(bytes).expect(name);
            assert!(song.rate == mixer::RATE && song.seconds() > 0.05, "{name}: {} Hz", song.rate);
            let frames = song.pcm.len() as u64 / u64::from(song.channels);
            if name.starts_with("layer-") {
                assert_eq!(frames, mixer::LAYER, "{name}");
            } else if name == "song" {
                assert_eq!(frames % mixer::LAYER, 0, "{name}");
            }
        }
    }

    /// A round with a huge win, to listen to and measure:
    /// `BANADA_SOUNDS=... cargo test -p client app_mix -- --ignored`
    #[test]
    #[ignore = "writes /tmp/w/app-mix.wav from the real sounds"]
    fn app_mix() {
        assert!(has_song() && ROOM.is_some(), "build with BANADA_SOUNDS");
        let (give, given) = mpsc::channel();
        unpack(&give);
        let mut mixer = Mixer::new(21);
        for (name, song) in given.try_iter() {
            mixer.give(name, song);
        }
        mixer.set(Levels { song: Some(1.0), room: Some(1.0), hits: Some(1.0), cards: Some(1.0) });

        enum Do {
            Stakes(usize),
            Bed(f32, f32),
            Burn(bool),
            Hit(Hit),
        }
        let mut plan = vec![
            (6.0, Do::Stakes(2)),
            (10.0, Do::Stakes(3)),
            (14.0, Do::Bed(0.1, 0.5)),
            (14.3 + 0.45 * 1.55, Do::Hit(Hit::Lift)),
            (14.3 + 1.55 + 0.62 * 0.3, Do::Hit(Hit::Snap)),
            (16.0, Do::Bed(0.45, 0.5)),
        ];
        // The count's steps, as the page spaces them: 700 chips, so it burns
        // from 500 on.
        let weights: Vec<f64> = (0..20).map(|i| 1.0 - 0.62 * (f64::from(i) / 19.0).powf(0.8)).collect();
        let sum: f64 = weights.iter().sum();
        let mut at = 16.3;
        for i in 0..20u8 {
            plan.push((at, Do::Hit(Hit::Tick { step: i + 1, of: 20 })));
            if i == 14 {
                plan.extend([(at, Do::Bed(0.3, 0.4)), (at, Do::Burn(true))]);
            }
            if i < 19 {
                at += weights[usize::from(i)] / sum * 2.9;
            }
        }
        let land = at + 0.26;
        plan.extend([(land, Do::Hit(Hit::Land(3))), (land, Do::Bed(1.0, 2.2)), (land + 0.42, Do::Hit(Hit::Rare)), (land + 3.4, Do::Burn(false))]);
        plan.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut out = vec![0.0f32; 2 * mixer::frames(24.0) as usize];
        let mut done = 0;
        for (at, what) in plan {
            let upto = 2 * mixer::frames(at) as usize;
            mixer.render(&mut out[done..upto]);
            done = upto;
            match what {
                Do::Stakes(n) => mixer.stakes(n),
                Do::Bed(level, secs) => mixer.bed(level, secs),
                Do::Burn(on) => mixer.burn(on),
                Do::Hit(hit) => mixer.hit(hit, mixer.now()),
            }
        }
        mixer.render(&mut out[done..]);

        let peak = out.iter().fold(0.0f32, |p, s| p.max(s.abs()));
        println!("peak {peak:.4} = {:.2} dBFS", 20.0 * peak.log10());
        let pcm: Vec<i16> = out.iter().map(|s| (s * 32767.0) as i16).collect();
        let mut file = super::super::sound::wav(&pcm);
        // `wav` writes the synth's one channel: say two, at our rate.
        file[22..24].copy_from_slice(&2u16.to_le_bytes());
        file[24..28].copy_from_slice(&mixer::RATE.to_le_bytes());
        file[28..32].copy_from_slice(&(mixer::RATE * 4).to_le_bytes());
        file[32..34].copy_from_slice(&4u16.to_le_bytes());
        let folder = std::env::var_os("BANADA_BALANCE").map(std::path::PathBuf::from).unwrap_or_else(|| "/tmp/w".into());
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("app-mix.wav"), file).unwrap();
        assert!(peak <= 1.0);
    }
}
