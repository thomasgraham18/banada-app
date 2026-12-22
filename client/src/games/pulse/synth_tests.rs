use std::collections::HashSet;

use super::{super::level::nights, *};

#[test]
fn every_night_has_its_tune_and_a_sound_for_every_hop() {
    for n in nights() {
        let all = notes(n);
        let of = |p: Part| all.iter().filter(move |n| n.part == p);
        assert!(of(Part::Lead).count() + of(Part::Acid).count() > 60, "{}", n.name);
        assert_eq!(of(Part::Cue).count(), n.cues.len(), "a sound for each hop");
        // Nothing too low for small speakers or too high for ears.
        assert!(all.iter().filter(|n| matches!(n.by, Sounds::Tone(_))).all(|n| (24..=100).contains(&n.pitch)), "{}", n.name);
        // Every melody note is in the Night's scale.
        for p in [Part::Lead, Part::Lead2, Part::Acid] {
            assert!(of(p).all(|x| n.scale.contains(&(x.pitch - n.key).rem_euclid(12))), "{}", n.name);
        }
    }
}

#[test]
fn the_nights_really_differ() {
    let (mut drums, mut chords, mut kits) = (HashSet::new(), HashSet::new(), HashSet::new());
    for n in nights() {
        let used: Vec<&Tune> = (0..n.song.len()).map(|g| tune_of(n, g)).collect();
        let mut patterns: Vec<Vec<u8>> = used.iter().flat_map(|t| t.drums.clone()).collect();
        patterns.sort();
        patterns.dedup();
        assert!(drums.insert(patterns), "{}: the same drums as another Night", n.name);
        assert!(chords.insert(used.iter().map(|t| t.chords.clone()).collect::<Vec<_>>()), "{}: the same chords", n.name);
        assert!(kits.insert(used[0].kit), "{}: the same players", n.name);
    }
}

#[test]
fn nothing_sounds_like_two_groups_before() {
    for n in nights() {
        // What a group plays, told from its own start. The hops aren't the band's choice.
        let group = |g: usize| {
            let mut notes = vec![];
            group_notes(n, g, tune_of(n, g), &mut notes);
            notes.iter().map(|x| format!("{:?}", Note { at: x.at - (g * GROUP) as f32, ..*x })).collect::<Vec<_>>()
        };
        for g in 2..n.song.len() {
            assert_ne!(group(g), group(g - 2), "{}: group {}", n.name, g + 1);
        }
    }
}

/// Energy of a stretch: all of it, and below 150 Hz, between, and above 2 kHz.
struct Heard {
    rms: f64,
    crest: f64,
    low: f64,
    mid: f64,
    high: f64,
}

fn hear(pcm: &[i16]) -> Heard {
    let (mut low, mut mid_from, mut mid_to, mut high) = (Filter::default(), Filter::default(), Filter::default(), Filter::default());
    low.set(150.0, 0.707);
    mid_from.set(150.0, 0.707);
    mid_to.set(2000.0, 0.707);
    high.set(2000.0, 0.707);
    let (mut all, mut bands, mut peak) = (0.0, [0.0f64; 3], 0.0f64);
    for s in pcm {
        let x = f32::from(*s);
        let parts = [low.run(x).0, mid_to.run(mid_from.run(x).2).0, high.run(x).2];
        bands.iter_mut().zip(parts).for_each(|(b, p)| *b += f64::from(p).powi(2));
        all += f64::from(x).powi(2);
        peak = peak.max(f64::from(x).abs());
    }
    let rms = (all / pcm.len() as f64).sqrt();
    let sum = bands.iter().sum::<f64>().max(1.0);
    Heard { rms, crest: peak / rms.max(1.0), low: bands[0] / sum, mid: bands[1] / sum, high: bands[2] / sum }
}

/// The mix by numbers, since nobody listens while it is built.
/// `-- --nocapture the_mix` prints it.
#[test]
fn the_mix_holds_up() {
    let songs: Vec<Vec<i16>> = std::thread::scope(|s| {
        let all: Vec<_> = nights().iter().map(|n| s.spawn(move || render(n))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let db = |x: f64| 20.0 * x.max(1.0).log10();
    let mut faults = vec![];
    for (n, pcm) in nights().iter().zip(songs) {
        let cell = f64::from(CELL) / n.ticks_a_second() * f64::from(RATE);
        let seconds = pcm.len() as f64 / f64::from(RATE);
        assert!((seconds - f64::from(n.len()) / n.ticks_a_second() - f64::from(TAIL)).abs() < 0.01);
        let loudest = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap();
        if !(12_000..=26_000).contains(&loudest) {
            faults.push(format!("{}: loudest {loudest}", n.name));
        }
        // No bar is silent, and none is pressed flat against the ceiling.
        for (i, bar) in pcm.chunks((cell * BAR as f64) as usize).take(n.ground.len() / BAR).enumerate() {
            let heard = hear(bar);
            if !(700.0..11_000.0).contains(&heard.rms) || heard.crest < 1.8 {
                faults.push(format!("{} bar {}: rms {:.0}, crest {:.1}", n.name, i + 1, heard.rms, heard.crest));
            }
        }
        let (mut drops, mut breaks) = (vec![], vec![]);
        println!("{}, peak {loudest}", n.name);
        for (g, chunk) in pcm.chunks((cell * GROUP as f64) as usize).take(n.song.len()).enumerate() {
            let (name, h) = (&tune_of(n, g).name, hear(chunk));
            println!("  {:>2} {name:<10} rms {:>5.0} ({:>5.1} dB)  crest {:.1}  low {:>3.0}%  mid {:>3.0}%  high {:>4.1}%", g + 1, h.rms, db(h.rms) - db(32_767.0), h.crest, h.low * 100.0, h.mid * 100.0, h.high * 100.0);
            if name.starts_with("drop") {
                if h.low > 0.55 {
                    faults.push(format!("{} {name}: bass swamps, {:.0}%", n.name, h.low * 100.0));
                }
                if h.high < 0.03 {
                    faults.push(format!("{} {name}: no highs, {:.1}%", n.name, h.high * 100.0));
                }
                drops.push(db(h.rms));
            } else if name.starts_with("break") {
                breaks.push(db(h.rms));
            }
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let step = mean(&drops) - mean(&breaks);
        println!("  drops {step:.1} dB over breaks");
        if drops.is_empty() || breaks.is_empty() || step < 2.0 {
            faults.push(format!("{}: drops only {step:.1} dB over breaks", n.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn short_sounds_ring_out() {
    for s in [Sound::Crash, Sound::Pearl, Sound::Home] {
        let pcm = sound(s);
        assert!(pcm.iter().any(|s| s.unsigned_abs() > 3000));
        assert!(pcm[pcm.len() - 200..].iter().all(|s| s.unsigned_abs() < 900), "{s:?} is cut off");
    }
}

/// `BANADA_TUNES=<folder> cargo test -p client write_tunes -- --ignored`: to listen to them.
#[test]
#[ignore = "writes six WAV files"]
fn write_tunes() {
    let Some(dir) = std::env::var_os("BANADA_TUNES").map(std::path::PathBuf::from) else { return };
    for (i, n) in nights().iter().enumerate() {
        let start = std::time::Instant::now();
        let pcm = render(n);
        println!("{}: made in {:.2} s", n.name, start.elapsed().as_secs_f64());
        std::fs::write(dir.join(format!("night-{}.wav", i + 1)), crate::services::sound::wav(&pcm)).unwrap();
    }
}
