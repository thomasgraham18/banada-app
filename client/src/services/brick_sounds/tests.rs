use super::*;

const ALL: [Cue; 14] = [
    Cue::Tap(19), Cue::Spot(8), Cue::Knock, Cue::Clack(9.0), Cue::Lift, Cue::Toss(14), Cue::No,
    Cue::Burst, Cue::Slam, Cue::Build, Cue::Double, Cue::Page, Cue::Drip(3), Cue::Hello,
];

fn heard(cue: Cue, way: Way) -> Vec<i16> {
    let key = key(cue, 0, way);
    synth::make(cue, key.1, key.2, way, 1.0)
}

fn loudest(pcm: &[i16]) -> u16 {
    pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0)
}

#[test]
fn every_sound_is_short_heard_and_ends_quietly() {
    for cue in ALL {
        let pcm = heard(cue, Way { quick: false, sings: true, chord: 0 });
        let seconds = pcm.len() as f32 / RATE as f32;
        assert!(seconds > 0.02 && seconds < 2.6, "{cue:?}: {seconds}");
        let top = loudest(&pcm);
        assert!((300..=20_000).contains(&top), "{cue:?}: {top}");
        let end = loudest(&pcm[pcm.len() - 40..]);
        assert!(end < 100, "{cue:?} clicks at its end: {end}");
    }
}

#[test]
fn a_tap_climbs_stays_low_and_is_softer_when_fast() {
    assert!((0..24).all(|n| synth::pitch(n - 7) < synth::pitch(n - 6)));
    // Thomas finds notes above about 1.8 kHz harsh.
    assert!(synth::pitch(19 - 7) < 1_800.0);
    let slow = heard(Cue::Tap(5), Way { quick: false, sings: true, chord: 0 });
    let fast = heard(Cue::Tap(5), Way { quick: true, sings: true, chord: 0 });
    assert!(loudest(&fast) < loudest(&slow));
}

#[test]
fn takes_differ_and_fast_taps_are_told_apart() {
    let mut v = Voices { notch: 2, ..Voices::default() };
    let a = v.song(Cue::Tap(3), 1.0);
    let b = v.song(Cue::Tap(3), 1.1);
    assert!(a.pcm != b.pcm);
    assert_ne!(key(Cue::Clack(2.0), 0, Way::default()), key(Cue::Clack(8.0), 0, Way::default()));
    assert_ne!(key(Cue::Clack(8.0), 0, Way::default()), key(Cue::Clack(8.0), 1, Way::default()));
}

/// `BANADA_BRICK_SOUNDS=<folder> cargo test -p client brick_sounds -- --ignored`
///
/// Writes each sound alone, and `session.wav`: a made-up minute of play through
/// the same choosing and the same ten voices as in the app.
#[test]
#[ignore = "writes files to listen to"]
fn write_them_down() {
    let folder = std::path::PathBuf::from(std::env::var("BANADA_BRICK_SOUNDS").unwrap());
    for (i, cue) in ALL.into_iter().enumerate() {
        let pcm = heard(cue, Way { quick: false, sings: true, chord: 0 });
        std::fs::write(folder.join(format!("{i:02}.wav")), crate::services::sound::wav(&pcm)).unwrap();
    }
    let mut plan: Vec<(f64, Cue)> = Vec::new();
    let mut at = 0.3;
    let mut add = |at: &mut f64, cue: Cue, wait: f64| {
        plan.push((*at, cue));
        *at += wait;
    };
    // Unhurried taps to the burst.
    for n in 1..20 {
        add(&mut at, Cue::Tap(n), 0.3);
    }
    add(&mut at, Cue::Burst, 1.6);
    // Fast clicking, eight a second, for twenty seconds of flurry.
    for i in 0..160u32 {
        add(&mut at, Cue::Tap((8 + i % 9) as u8), 0.125);
    }
    at += 0.8;
    add(&mut at, Cue::Slam, 1.4);
    for n in 1..9 {
        add(&mut at, Cue::Tap(n), 0.125);
    }
    at += 0.6;
    for i in 0..5 {
        add(&mut at, Cue::Spot(i), 0.25);
    }
    add(&mut at, Cue::Build, 2.0);
    add(&mut at, Cue::Double, 1.2);
    add(&mut at, Cue::Page, 2.2);
    add(&mut at, Cue::Lift, 0.4);
    for n in 1..9 {
        add(&mut at, Cue::Toss(n), 0.3);
    }
    for hit in [8.0, 5.0, 7.0, 3.0, 5.0, 2.0, 3.0, 1.0] {
        add(&mut at, Cue::Clack(hit), 0.085);
    }
    at += 0.6;
    for (cue, wait) in [(Cue::Knock, 0.3), (Cue::Knock, 0.8), (Cue::No, 0.8), (Cue::Hello, 1.0)] {
        add(&mut at, cue, wait);
    }
    for i in 0..4 {
        add(&mut at, Cue::Drip(i), 0.45);
    }
    let mut voices = Voices { notch: 2, ..Voices::default() };
    let mut slots: [(usize, Option<Arc<Song>>); VOICES] = std::array::from_fn(|_| (0, None));
    let mut out = vec![0i32; ((at + 3.0) * f64::from(RATE)) as usize];
    let lay = |out: &mut Vec<i32>, (from, song): &(usize, Option<Arc<Song>>), until: usize| {
        let Some(song) = song else { return };
        for (o, s) in out.iter_mut().skip(*from).take(until.saturating_sub(*from)).zip(&song.pcm) {
            *o += i32::from(*s);
        }
    };
    for (when, cue) in plan {
        let from = (when * f64::from(RATE)) as usize;
        let song = voices.song(cue, when);
        let slot = voices.next % VOICES;
        // What that voice was still playing is cut off here.
        lay(&mut out, &slots[slot], from);
        slots[slot] = (from, Some(song));
    }
    let end = out.len();
    for slot in &slots {
        lay(&mut out, slot, end);
    }
    let pcm: Vec<i16> = out.iter().map(|s| (*s).clamp(-32_768, 32_767) as i16).collect();
    std::fs::write(folder.join("session.wav"), crate::services::sound::wav(&pcm)).unwrap();
}
