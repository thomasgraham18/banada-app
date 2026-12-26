use super::*;

#[test]
fn the_three_songs_take_turns_the_workshop_beat_first_and_never_the_same() {
    let beats = |p: &Piece| (p.bar as f32 / SR * 100.0).round() as u32;
    let turns: Vec<Piece> = (0..4).map(|n| piece(7, n)).collect();
    // 4 beats at 82, 4 at 70, 3 at 104, and round again.
    assert_eq!(turns.iter().map(beats).collect::<Vec<_>>(), [293, 343, 173, 293]);
    assert_ne!(turns[0].chords, turns[3].chords);
    assert!(turns[0].pcm == piece(7, 0).pcm, "a turn gone back to is the same");
    for p in &turns {
        let secs = p.pcm.len() as f32 / 2.0 / SR;
        assert!((70.0..100.0).contains(&secs), "{secs}");
        assert_eq!(p.chords.len() % 4, 0);
        assert!(p.chords.iter().all(|c| (1..=6).contains(c)));
        let top = p.pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        assert!((8_000..=29_500).contains(&top), "{top}");
    }
}

#[test]
fn a_brick_sings_in_tune_and_higher_up_is_never_lower() {
    assert_eq!(in_tune(300.0, 0), 300.0);
    for chord in 1..=6 {
        let mut last = 0.0;
        for step in -7..=12 {
            let f = in_tune(crate::services::brick_sounds::synth::pitch(step), chord);
            let midi = (69.0 + 12.0 * (f / 440.0).log2()).round() as u8;
            assert!(CHORDS[usize::from(chord) - 1].0.contains(&(midi % 12)));
            assert!(f >= last && f < 1_800.0, "{chord} {step} {f}");
            last = f;
        }
    }
}
