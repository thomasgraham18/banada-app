use std::collections::HashSet;

use super::{super::{level::nights, tune::LANE_STEPS}, *};

#[test]
fn every_night_has_its_tune_and_a_sound_for_every_hop() {
    for n in nights() {
        let all = notes(n);
        let of = |p: Part| all.iter().filter(move |n| n.part == p);
        assert!(of(Part::Lead).count() + of(Part::Acid).count() > 60, "{}", n.name);
        assert_eq!(of(Part::Cue).count(), n.cues.len(), "a sound for each hop");
        // Every melody note is in the Night's scale.
        for p in [Part::Lead, Part::Lead2, Part::Acid] {
            assert!(of(p).all(|x| n.scale.contains(&(x.pitch - n.key).rem_euclid(12))), "{}", n.name);
        }
    }
}

/// Nothing squeals, and the bass sits where it is felt.
#[test]
fn nothing_is_high_pitched() {
    for n in nights() {
        let all = notes(n);
        for x in all.iter().filter(|x| matches!(x.by, Sounds::Tone(_))) {
            assert!((24..=CEILING).contains(&x.pitch), "{}: {:?}", n.name, x);
            match x.part {
                Part::Cue => assert!((67..=78).contains(&x.pitch), "{}: {:?}", n.name, x),
                Part::Bass => assert!((28..=52).contains(&x.pitch), "{}: {:?}", n.name, x),
                _ => {}
            }
        }
        // The tunes live in the middle: above E5 only for peaks.
        let tunes: Vec<i32> = all.iter().filter(|x| matches!(x.part, Part::Lead | Part::Arp | Part::Acid)).map(|x| x.pitch).collect();
        let high = tunes.iter().filter(|p| **p > 76).count();
        assert!(high * 8 < tunes.len(), "{}: {high} of {} high", n.name, tunes.len());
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
        // Its own tune, bass and hop players, and real ones among them.
        let kit = used[0].kit;
        assert!(kits.insert(format!("lead {:?}", kit.lead)) && kits.insert(format!("bass {:?}", kit.bass)) && kits.insert(format!("cue {:?}", kit.cue)), "{}: a player another Night has", n.name);
        let acoustic = |i: Inst| matches!(i, Inst::Strings | Inst::Spicc | Inst::Cello | Inst::Pizz | Inst::Harp | Inst::Kalimba | Inst::Upright | Inst::Piano | Inst::Felt | Inst::Brass | Inst::Horn | Inst::Choir | Inst::Flute | Inst::Marimba);
        let players: HashSet<Inst> = used.iter().flat_map(|t| [Some(t.kit.lead), Some(t.kit.lead2), Some(t.kit.chords), Some(t.kit.bass), Some(t.kit.cue), t.kit.pad]).flatten().filter(|i| acoustic(*i)).collect();
        assert!(players.len() >= 2, "{}: {players:?}", n.name);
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

/// The two sides as one.
fn mono(pcm: &[i16]) -> Vec<f32> {
    pcm.chunks(SIDES).map(|s| s.iter().map(|x| f32::from(*x)).sum::<f32>() / SIDES as f32).collect()
}

/// What of `x` is below or above `hz`, taken out steeply.
fn cut(x: &[f32], hz: f32, above: bool) -> Vec<f32> {
    let (mut one, mut two) = (Filter::default(), Filter::default());
    one.set(hz, 0.54);
    two.set(hz, 1.31);
    let side = |p: (f32, f32, f32)| if above { p.2 } else { p.0 };
    x.iter().map(|s| side(two.run(side(one.run(*s))))).collect()
}

fn energy(x: &[f32]) -> f64 {
    x.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / x.len().max(1) as f64
}

fn db(energy: f64) -> f64 {
    10.0 * (energy.max(1.0) / (32_767.0 * 32_767.0)).log10()
}

/// The mix by numbers, since nobody listens while it is built.
/// `-- --nocapture the_mix` prints it.
#[test]
fn the_mix_holds_up() {
    let songs: Vec<Vec<i16>> = std::thread::scope(|s| {
        let all: Vec<_> = nights().iter().map(|n| s.spawn(move || render(n))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut faults = vec![];
    let mut loudness = vec![];
    for (n, pcm) in nights().iter().zip(songs) {
        let cell = f64::from(CELL) / n.ticks_a_second() * f64::from(RATE);
        let seconds = (pcm.len() / SIDES) as f64 / f64::from(RATE);
        assert!((seconds - f64::from(n.len()) / n.ticks_a_second() - f64::from(TAIL)).abs() < 0.01);
        let loudest = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap();
        if !(14_000..=26_000).contains(&loudest) {
            faults.push(format!("{}: loudest {loudest}", n.name));
        }
        // Wide, but the two sides still add up.
        assert!(pcm.chunks(SIDES).any(|s| s[0] != s[1]), "{}: not stereo", n.name);
        let one = mono(&pcm);
        let (deep, lows) = (cut(&one, 150.0, false), cut(&one, 250.0, false));
        let (bright, highs) = (cut(&one, 2000.0, true), cut(&one, 6000.0, true));
        let small = cut(&one, 200.0, true);
        // No bar is silent, and none is pressed flat against the ceiling.
        for (i, bar) in one.chunks((cell * BAR as f64) as usize).take(n.ground.len() / BAR).enumerate() {
            let rms = energy(bar).sqrt();
            if !(700.0..12_000.0).contains(&rms) {
                faults.push(format!("{} bar {}: rms {rms:.0}", n.name, i + 1));
            }
        }
        let group = (cell * GROUP as f64) as usize;
        let (mut drops, mut before): (Vec<f64>, Option<(f64, f64)>) = (vec![], None);
        println!("{}, peak {loudest}", n.name);
        for g in 0..n.song.len() {
            let tune = tune_of(n, g);
            let part = |x: &[f32]| x[g * group..(g + 1) * group].to_vec();
            let all = energy(&part(&one));
            let share = |x: &[f32]| energy(&part(x)) / all;
            let peak = part(&one).iter().fold(0.0f32, |p, s| p.max(s.abs()));
            let crest = f64::from(peak) / all.sqrt();
            // How much the low end jumps on each kick.
            let low = part(&lows);
            let window = (0.08 * f64::from(RATE)) as usize;
            let jumps: Vec<f64> = tune.drums.first().map_or(vec![], |_| {
                (0..LANE_STEPS)
                    .filter(|i| tune.drums.iter().any(|d| d[*i] == b'k'))
                    .map(|i| (i as f64 * cell / 2.0) as usize)
                    .filter(|at| *at >= window && at + window <= low.len())
                    .map(|at| db(energy(&low[at..at + window])) - db(energy(&low[at - window..at])))
                    .collect()
            });
            let jump = jumps.iter().sum::<f64>() / jumps.len().max(1) as f64;
            println!(
                "  {:>2} {:<10} {:>5.1} dB  crest {crest:.1}  <150 {:>3.0}%  <250 {:>3.0}%  >2k {:>4.1}%  >6k {:>4.1}%  small {:>5.1} dB  kick +{jump:.1} dB",
                g + 1, tune.name, db(all), share(&deep) * 100.0, share(&lows) * 100.0, share(&bright) * 100.0, share(&highs) * 100.0, db(energy(&part(&small))) - db(all)
            );
            let fault = |what: String| format!("{} {}: {what}", n.name, tune.name);
            if share(&bright) > 0.09 {
                faults.push(fault(format!("too bright, {:.1}% above 2 kHz", share(&bright) * 100.0)));
            }
            let now = (db(all), db(energy(&low)));
            if tune.name.starts_with("drop") {
                if !(0.40..=0.75).contains(&share(&deep)) {
                    faults.push(fault(format!("{:.0}% below 150 Hz", share(&deep) * 100.0)));
                }
                if crest < 2.5 {
                    faults.push(fault(format!("flattened, crest {crest:.1}")));
                }
                if let Some(quiet) = before {
                    if now.0 - quiet.0 < 3.0 || now.1 - quiet.1 < 4.0 {
                        faults.push(fault(format!("only {:.1} dB and {:.1} dB of low end over the break", now.0 - quiet.0, now.1 - quiet.1)));
                    }
                }
                drops.push(now.0);
            } else if tune.name.starts_with("break") {
                before = Some(now);
            }
        }
        loudness.push(drops.iter().sum::<f64>() / drops.len() as f64);
    }
    let spread = loudness.iter().fold(f64::MIN, |a, b| a.max(*b)) - loudness.iter().fold(f64::MAX, |a, b| a.min(*b));
    println!("drops {loudness:.1?} dB, {spread:.1} apart");
    if spread > 2.5 {
        faults.push(format!("the drops are {spread:.1} dB apart"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn short_sounds_ring_out() {
    for s in [Sound::Crash, Sound::Pearl, Sound::Home] {
        let pcm = sound(s);
        assert!(pcm.iter().any(|s| s.unsigned_abs() > 3000));
        assert!(pcm[pcm.len() - 200 * SIDES..].iter().all(|s| s.unsigned_abs() < 900), "{s:?} is cut off");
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
