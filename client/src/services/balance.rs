//! The balance of all Banada's sound, measured: the app's own mixing written
//! down (`tape`), page by page (`scenes`), and read as broadcasters do
//! (`meter`). A number can't say that it sounds good: Thomas's ears do that.
//! It says when something gets out of line with what they approved.
//!
//! The recordings that may not be public are only in a build with
//! `BANADA_SOUNDS`; without them what is made in the repo is measured alone.

mod meter;
mod scenes;

use std::thread;

use super::{card_sounds::NOTCHES, card_sounds::USUAL_NOTCH, voices};
use meter::{jump, loudest, overall, peak};
use scenes::Page;

/// Plays every page at `notch`, several at once, and hands each to `look`.
fn each(notch: u8, look: impl Fn(&str, &Page) + Sync) {
    let look = &look;
    thread::scope(|scope| {
        for scene in scenes::all() {
            scope.spawn(move || {
                let name = scene.name;
                look(name, &scenes::play(scene, notch));
            });
        }
    });
}

/// However loud it is set and however much happens at once, the sum stays
/// under full scale.
#[test]
fn nothing_clips_when_things_pile_up() {
    for notch in USUAL_NOTCH..NOTCHES as u8 {
        each(notch, |name, page| {
            let most = peak(&scenes::together(page));
            assert!(most <= -0.1, "{name} at volume {notch}: {most:.1} dB from full scale");
        });
    }
}

/// The volume of the whole app goes over all of it: silent at mute, and turned
/// down by the same everywhere. (The songs and Plinko have streams of their
/// own, which `sound` tries.)
#[test]
fn every_sound_follows_the_volume_of_the_app() {
    thread::scope(|scope| {
        for (full, half) in scenes::all().into_iter().zip(scenes::all()) {
            scope.spawn(move || {
                let streams = ["igloo", "fire", "music", "plinko", "village"];
                let name = full.name;
                super::sound::set_volume(0.0);
                for (bus, sound) in scenes::play(full, USUAL_NOTCH).iter().filter(|b| !streams.contains(b.0)) {
                    assert!(peak(sound) < -90.0, "{name}: {bus} is heard at mute");
                }
                super::sound::set_volume(0.25);
                let quiet = scenes::play(half, USUAL_NOTCH);
                for (bus, sound) in quiet.iter().filter(|b| !streams.contains(b.0)) {
                    assert!(peak(sound) < -11.0, "{name}: {bus} is as loud as ever");
                }
            });
        }
    });
}

/// The knock on the felt is as loud as the take the owner picked, and
/// knocking fast hardly adds up to more: a run stays even, as in that take, so
/// its first two knocks together may come to 2 dB over one (today's build-up came to 6).
#[test]
fn knocking_fast_is_no_louder_than_knocking_once() {
    use super::felt_knock::{knock, soft};
    let both = |mono: Vec<f32>| mono.into_iter().map(|s| [s; 2]).collect::<meter::Frames>();
    let single: Vec<f64> = (0..36).map(|i| loudest(&both(knock(i % 9, i % 2 == 0, i as u32)))).collect();
    let one = single.iter().copied().fold(f64::MIN, f64::max);
    assert!((-23.5..=-20.5).contains(&one), "one knock is {one:.1}");
    for gap in [0.34, 0.26, 0.2, 0.16, 0.1] {
        let mut run = vec![0.0f32; 4 * 44_100];
        for i in 0..11 {
            let how = soft(if i == 0 { 9.0 } else { gap });
            let from = (i as f64 * gap * 44_100.0) as usize;
            run[from..].iter_mut().zip(knock(3 + i % 2, true, i as u32)).for_each(|(o, s)| *o += s * how);
        }
        let fast = loudest(&both(run));
        assert!(fast <= one + 2.0, "knocks {gap} s apart come to {fast:.1}, one is {one:.1}");
    }
}

/// At the volumes a new friend starts with: the wind and the fire under the
/// music, the music under voices and what you do, and no page far from another.
#[test]
fn every_page_keeps_its_order() {
    each(USUAL_NOTCH, |name, page| {
        let all = scenes::together(page);
        let whole = overall(&all);
        // The clicks alone are left where the recordings are missing.
        if voices::HAVE {
            assert!((-34.0..=-14.0).contains(&whole), "{name}: {whole:.1}");
        }
        if let Some(taps) = page.get("clicks").filter(|t| peak(t) > -90.0) {
            let taps = loudest(taps);
            assert!((-37.0..=-31.0).contains(&taps), "{name}: a click is {taps:.1}");
        }
        for (toys, most) in [("bricks", -16.0), ("island", -16.0), ("cards", -16.0), ("plinko", -12.0)] {
            if let Some(toys) = page.get(toys).filter(|t| peak(t) > -90.0) {
                let loud = loudest(toys);
                // A hundred chips are Plinko's own big win, as loud as on the
                // page Thomas approved.
                assert!((-27.0..=most).contains(&loud), "{name}: what you do is {loud:.1}");
                if let Some(music) = page.get("music") {
                    let under = overall(toys) - overall(music);
                    // Brick by Brick's own songs: Thomas had them turned up
                    // slightly on 2026-12-26.
                    let least = if name == "Brick by Brick" { 3.5 } else { 4.0 };
                    assert!(under >= least, "{name}: the music is only {under:.1} under what you do");
                }
            }
        }
        // The fire is under every game: heard beside the music, never over it.
        if let (Some(fire), Some(music)) = (page.get("fire"), page.get("music")) {
            let under = overall(music) - overall(fire);
            assert!((1.5..=7.0).contains(&under), "{name}: the fire is {under:.1} under the music");
        }
        // While somebody speaks, and nothing else of the page's own does.
        if let (Some(voice), Some(bed)) = (page.get("voice"), page.get("igloo").or(page.get("music"))) {
            let (from, to) = spoken(voice);
            let over = overall(&voice[from..to]) - overall(&bed[from..to]);
            // A grumble in the middle of a huge win is allowed to drown.
            assert!(over >= 8.0 || name.contains("huge"), "{name}: the voice is only {over:.1} over the music");
            let rest: Page = page.iter().filter(|b| *b.0 != "voice").map(|(bus, sound)| (*bus, sound[from..to].to_vec())).collect();
            let over = overall(&voice[from..to]) - overall(&scenes::together(&rest));
            // Bricks land right on it there.
            let least = if name == "Brick by Brick" { 5.0 } else { 8.0 };
            assert!(over >= least || name.contains("huge"), "{name}: the voice is only {over:.1} over everything else");
        }
    });
}

/// Where the voice of a page starts and ends.
fn spoken(voice: &[[f32; 2]]) -> (usize, usize) {
    let heard = |f: &[f32; 2]| f[0].abs() > 0.003;
    let from = voice.iter().position(heard).unwrap_or(0);
    let to = voice.iter().rposition(heard).unwrap_or(0);
    (from, to.max(from + super::tape::RATE as usize).min(voice.len()))
}

/// The wind and the fire lie under the music around Banada, and the room at
/// Igloo 21 under its song.
#[test]
fn the_places_lie_under_the_music() {
    let Some((places, music)) = scenes::beds(USUAL_NOTCH) else { return };
    let under = overall(&music) - overall(&places);
    assert!((4.0..=9.0).contains(&under), "Home: {under:.1}");
}

/// No line of any voice is far louder or softer than the others.
#[test]
fn the_voices_are_alike() {
    for (who, line, song) in voices::levelled_clips() {
        let sound: meter::Frames = song.pcm.iter().map(|&s| [f32::from(s) / 32768.0; 2]).collect();
        let loud = loudest(&sound);
        // Mr. Walrus's hums and grumbles may be softer than words.
        let least = if line.starts_with("react-") { -22.0 } else { -19.5 };
        assert!((least..=-12.5).contains(&loud), "{who} {line}: {loud:.1}");
        assert!(peak(&sound) < -1.0, "{who} {line}: {:.1}", peak(&sound));
    }
}

/// `BANADA_SOUNDS=<sounds> [NOTCH=0..4] [BANADA_BALANCE=<folder>] cargo test -p client balance -- --ignored --nocapture`
///
/// With a folder it also writes what each page gives, as raw 32-bit stereo at
/// 44100, to listen to.
#[test]
#[ignore = "prints every page's loudness"]
fn report() {
    let notch = std::env::var("NOTCH").ok().and_then(|n| n.parse().ok()).unwrap_or(USUAL_NOTCH);
    each(notch, |name, page| {
        let all = scenes::together(page);
        let mut out = format!("\n{name}\n");
        for (bus, sound) in page.iter().chain([(&"ALL", &all)]).filter(|b| peak(b.1) > -90.0) {
            let (whole, loud, top, sudden) = (overall(sound), loudest(sound), peak(sound), jump(sound));
            out += &format!("  {bus:8} overall {whole:6.1}  loudest {loud:6.1}  peak {top:6.1}  jump {sudden:5.1}\n");
            if let Some(folder) = std::env::var_os("BANADA_BALANCE") {
                let raw: Vec<u8> = sound.iter().flatten().flat_map(|s| s.to_le_bytes()).collect();
                std::fs::write(std::path::Path::new(&folder).join(format!("{name}, {bus}.f32")), raw).unwrap();
            }
        }
        print!("{out}");
    });
}
