use super::*;

#[test]
fn the_two_layer_rides_wrap_on_the_song_clock() {
    for points in [PULSE, ICE] {
        assert!(points.windows(2).all(|p| p[1].0 > p[0].0));
        assert_eq!(contour(points, 0), contour(points, LAYER * 12));
        assert!((contour(points, LAYER * 12 - 1) - contour(points, 0)).abs() < 0.001);
    }
    assert_eq!(contour(ICE, 5 * LAYER), 1.0);
    assert!((contour(ICE, frames(78.0)) - 0.08).abs() < 0.001);
    assert!((contour(PULSE, frames(78.0)) - 0.56).abs() < 0.001);
}

#[test]
fn rare_music_respects_its_own_mute_and_cancel() {
    for (song, cancel, audible) in [(Some(1.0), false, true), (None, false, false), (Some(1.0), true, false)] {
        let mut mixer = Mixer::new(1);
        mixer.give("windowlight", click(100));
        mixer.set(Levels { song, ..loud() });
        mixer.hit(Hit::Rare, 500);
        if cancel { mixer.cancel(); }
        assert_eq!(left(&mut mixer, 2000).iter().any(|x| x.abs() > 0.0001), audible);
    }
}

fn clip(channels: u16, pcm: Vec<i16>) -> Song {
    Song { pcm, rate: RATE, channels }
}

/// One loud sample, then nothing.
fn click(len: u64) -> Song {
    let mut pcm = vec![0; len as usize];
    pcm[0] = 8000;
    clip(1, pcm)
}

fn flat(level: i16, len: u64) -> Song {
    clip(1, vec![level; len as usize])
}

fn loud() -> Levels {
    Levels { song: Some(1.0), room: Some(1.0), hits: Some(1.0), cards: Some(1.0) }
}

/// The left channel of the next `n` frames.
fn left(mixer: &mut Mixer, n: u64) -> Vec<f32> {
    let mut out = vec![0.0; 2 * n as usize];
    mixer.render(&mut out);
    out.into_iter().step_by(2).collect()
}

#[test]
fn a_sound_starts_on_its_frame() {
    let mut mixer = Mixer::new(1);
    mixer.give("land-good", click(100));
    mixer.set(loud());
    mixer.hit(Hit::Land(1), 1000);
    let out = left(&mut mixer, 2000);
    let first = out.iter().position(|&s| s != 0.0);
    assert_eq!(first, Some(1000 + LOOKAHEAD as usize));
}

#[test]
fn what_is_not_decoded_is_dropped_and_not_played_later() {
    let mut mixer = Mixer::new(1);
    mixer.set(loud());
    mixer.hit(Hit::Rare, 100);
    mixer.give("rare", click(100));
    assert!(left(&mut mixer, 1000).iter().all(|&s| s == 0.0));
}

#[test]
fn what_waits_can_be_skipped() {
    let mut mixer = Mixer::new(1);
    mixer.give("rare", flat(8000, 4000));
    mixer.set(loud());
    mixer.hit(Hit::Rare, 0);
    mixer.hit(Hit::Rare, 5000);
    left(&mut mixer, 100);
    mixer.cancel();
    assert_eq!(mixer.shots.len(), 1, "the one that rings stays");
    let out = left(&mut mixer, 8000);
    assert!(out[1000] > 0.0 && out[5000..].iter().all(|&s| s == 0.0));
}

#[test]
fn a_gain_goes_as_webaudios_does() {
    let mut ease = Ease::at(0.0);
    ease.to(1.0, 0.5);
    for _ in 0..frames(0.5) {
        ease.next();
    }
    assert!((ease.now - (1.0 - (-1.0f32).exp())).abs() < 1e-3, "{}", ease.now);
    // The bed is there, as good as, after the seconds asked for.
    let mut mixer = Mixer::new(1);
    mixer.bed(0.1, 0.6);
    left(&mut mixer, frames(0.6));
    assert!((mixer.bed.now - (0.1 + 0.9 * (-3.0f32).exp())).abs() < 1e-3, "{}", mixer.bed.now);
}

#[test]
fn a_tick_is_louder_each_step_and_no_take_comes_twice_running() {
    let mut mixer = Mixer::new(7);
    for name in ["tick-01-a", "tick-01-b", "tick-01-c", "tick-20-a"] {
        mixer.give(name, click(10));
    }
    let mut last = String::new();
    for _ in 0..200 {
        let name = mixer.take(1).unwrap();
        assert_ne!(name, last);
        last = name;
    }
    mixer.hit(Hit::Tick { step: 1, of: 20 }, 0);
    mixer.hit(Hit::Tick { step: 25, of: 25 }, 0);
    let gains: Vec<f32> = mixer.shots.iter().map(|s| s.gain).collect();
    assert!((gains[0] - 0.34).abs() < 1e-6 && (gains[1] - (0.34 + 0.16 * 24.0 / 25.0)).abs() < 1e-6, "{gains:?}");
}

/// Song and layers as long as the real ones are, to the frame.
fn band() -> Mixer {
    let mut mixer = Mixer::new(1);
    let marked = |len: u64| {
        let mut pcm = vec![0; len as usize];
        pcm[0] = 16384;
        clip(1, pcm)
    };
    // One frame off either way, as a decoder might be.
    mixer.give("layer-pulse", marked(LAYER + 1));
    mixer.give("layer-ice", marked(LAYER - 1));
    mixer.give("song", clip(1, vec![0; (2 * LAYER - 3) as usize]));
    mixer.stakes(3);
    mixer.set(loud());
    mixer
}

#[test]
fn the_layers_stay_with_the_song_for_an_hour() {
    let mut mixer = band();
    let band = &mut mixer.bands[0];
    assert_eq!((length(&band.song.0), length(&band.layers[0].as_ref().unwrap().0)), (2 * LAYER, LAYER));
    // The gains arrive.
    for at in 0..frames(30.0) {
        band.frame(band.start + at);
    }
    // An hour is 281 layers: each still begins .02 s after a bar of the song.
    for round in [1, 2, 100, 281] {
        let begins = band.start + LAYER_AFTER + round * LAYER;
        assert_eq!(band.frame(begins - 1)[0], 0.0, "round {round}");
        assert!(band.frame(begins)[0] > 0.4, "round {round}");
        assert_eq!(band.frame(begins + 1)[0], 0.0, "round {round}");
        assert_eq!((begins - LAYER_AFTER - band.start) % length(&band.song.0) % LAYER, 0);
    }
}

#[test]
fn joining_layers_make_the_rest_give_way() {
    let mut mixer = band();
    let targets = |m: &Mixer| {
        let b = &m.bands[0];
        [b.song.1.to, b.layers[0].as_ref().unwrap().1.to, b.layers[1].as_ref().unwrap().1.to]
    };
    for (stakes, want) in [(0, [1.1, 0.0, 0.0]), (2, [1.1 * 0.97, 0.55 * 0.97, 0.0]), (3, [1.1 * 0.943, 0.55 * 0.943, 0.5 * 0.943])] {
        mixer.stakes(stakes);
        assert!(targets(&mixer).iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6), "{stakes}: {:?}", targets(&mixer));
    }
}

#[test]
fn a_stopped_song_fades_and_comes_back_from_its_start() {
    let mut mixer = band();
    left(&mut mixer, frames(3.0));
    mixer.set(Levels { song: None, ..loud() });
    left(&mut mixer, frames(0.5));
    assert!(mixer.bands[0].fade.now < 0.02);
    left(&mut mixer, frames(0.3));
    assert!(mixer.bands.is_empty());
    mixer.set(loud());
    assert_eq!(mixer.bands[0].start, mixer.now() + SONG_AFTER);
    assert_eq!(mixer.bands[0].fade.now, 0.0);
}

#[test]
fn a_volume_change_is_heard_without_a_new_start() {
    let mut mixer = band();
    left(&mut mixer, frames(1.0));
    let start = mixer.bands[0].start;
    mixer.set(Levels { song: Some(2.0), ..loud() });
    left(&mut mixer, frames(0.5));
    assert_eq!((mixer.bands.len(), mixer.bands[0].start), (1, start));
    assert!((mixer.song_volume.now - 2.0).abs() < 1e-3);
}

#[test]
fn the_fire_of_the_number_goes_round_and_out() {
    let mut mixer = Mixer::new(1);
    mixer.give("burn-loop", flat(8000, 100));
    mixer.set(loud());
    mixer.burn(true);
    assert!(left(&mut mixer, 2000)[1500] > 0.0);
    mixer.burn(false);
    left(&mut mixer, BURN_OUT);
    assert!(mixer.burns.is_empty());
}

#[test]
fn leaving_is_silent_in_under_half_a_second() {
    let mut mixer = Mixer::new(1);
    mixer.give("room", flat(8000, 100));
    mixer.set(loud());
    left(&mut mixer, frames(1.0));
    mixer.leave();
    let out = left(&mut mixer, frames(0.4));
    assert!(out[out.len() - 1].abs() < 0.001);
}

#[test]
fn the_limiter_is_the_pages() {
    // Make-up: quiet things come out 1.575 dB up.
    let mut limiter = Limiter::new();
    assert!((limiter.makeup - 1.575).abs() < 1e-3, "{}", limiter.makeup);
    let mut out = [0.0; 2];
    for _ in 0..=LOOKAHEAD {
        out = limiter.next([0.1, -0.1]);
    }
    assert!((out[0] - 0.1 * 10f32.powf(1.575 / 20.0)).abs() < 1e-4, "{out:?}");
    // Full scale, held, comes out at -2.625 dB and the make-up.
    for _ in 0..frames(1.0) {
        out = limiter.next([1.0, 1.0]);
    }
    assert!((20.0 * out[0].log10() + 1.05).abs() < 0.01, "{out:?}");
    // The knee meets both lines.
    assert_eq!(curve(THRESHOLD), THRESHOLD);
    assert!((curve(THRESHOLD + KNEE - 1e-3) - curve(THRESHOLD + KNEE + 1e-3)).abs() < 1e-2);
}

#[test]
fn nothing_goes_over_full_scale() {
    let mut mixer = Mixer::new(1);
    mixer.give("land-huge", flat(i16::MAX, 2000));
    mixer.set(Levels { hits: Some(0.8 / 0.45), cards: Some(0.8 / 0.45), ..loud() });
    for i in 0..20 {
        mixer.hit(Hit::Land(3), i * 37);
    }
    let out = left(&mut mixer, 4000);
    // Turned down to the ceiling, and not cut off flat there.
    let most = highest(0.8 / 0.45);
    assert!(out.iter().all(|s| s.abs() <= most + 1e-4), "{most}");
    assert!(out.iter().any(|s| s.abs() > most * 0.8));
}

#[test]
fn the_fire_runs_on_from_game_to_game() {
    let mut mixer = Mixer::new(1);
    mixer.give("room", flat(8000, 50_000));
    mixer.set(loud());
    left(&mut mixer, frames(3.0));
    let (from, level) = (mixer.room.as_ref().unwrap().start, *left(&mut mixer, 100).last().unwrap());
    // Igloo 21 is left for another game: not a dip.
    mixer.set(Levels { room: Some(1.0), ..Levels::default() });
    assert!(left(&mut mixer, frames(1.0)).iter().all(|s| (s - level).abs() < 0.01));
    // Switched off and on it is the same one still.
    mixer.set(Levels::default());
    assert!(left(&mut mixer, frames(1.5)).last().unwrap().abs() < 0.001);
    mixer.set(Levels { room: Some(1.0), ..Levels::default() });
    assert!((left(&mut mixer, frames(3.0)).last().unwrap() - level).abs() < 0.01);
    assert_eq!(mixer.room.as_ref().unwrap().start, from);
}

#[test]
fn a_ceiling_is_there_in_time_and_leaves_the_rest_alone() {
    let mut ceiling = Ceiling::new();
    let sound: Vec<f32> = (0..4000).map(|i| if i % 1000 == 500 { 1.6 } else { 0.4 * (i as f32 * 0.05).sin() }).collect();
    let out: Vec<f32> = sound.iter().map(|&s| ceiling.next([s; 2], 0.8)[0]).collect();
    assert!(out.iter().all(|s| s.abs() <= 0.8001));
    // Up to the first peak's coming it is the sound itself, only later.
    let late = CEILING as usize;
    assert_eq!(out[late..500], sound[..500 - late]);
    // At the usual volume the approved mix never meets it.
    assert_eq!(highest(1.0), HIGHEST);
}

#[test]
fn the_song_gives_way_to_a_voice_and_a_hush_stays_a_hush() {
    let mut mixer = Mixer::new(1);
    mixer.give("room", flat(8000, 50_000));
    mixer.set(loud());
    let level = |mixer: &mut Mixer| left(mixer, frames(3.0)).last().copied().unwrap();
    let alone = level(&mut mixer);
    mixer.talk(true);
    let under = level(&mut mixer);
    assert!((under / alone - ASIDE).abs() < 0.03, "{under} {alone}");
    mixer.bed(0.1, 0.5);
    assert!((level(&mut mixer) / alone - 0.1).abs() < 0.02);
    mixer.talk(false);
    mixer.bed(1.0, 0.5);
    assert!((level(&mut mixer) / alone - 1.0).abs() < 0.02);
}

#[test]
fn a_sound_is_heard_when_it_is_due() {
    // 2000 frames made, 1000 of them heard: half a second from now.
    let start = start_for(0.5, 1000, 2000).unwrap();
    assert_eq!(start + LOOKAHEAD, 1000 + 22_050);
    // Due now: as soon as can be.
    assert_eq!(start_for(0.0, 1000, 2000), Some(2000));
    assert_eq!(start_for(-0.2, 1000, 2000), Some(2000));
    assert_eq!(start_for(-0.3, 1000, 2000), None, "too late");
}
