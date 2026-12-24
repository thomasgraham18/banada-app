//! A film of `dance`'s routine, as raw RGBA frames on standard out:
//! `cargo run --release -p banada-ui --example dance -- <beats a minute> <pixels> <file.glb or name:age>...`

use std::io::Write;

use banada_core::buddy::{Species, Stage};
use banada_ui::{
    dance, living,
    model::Paint,
    model_files,
};

const RATE: f64 = 60.0;

fn main() {
    let mut args = std::env::args().skip(1);
    let bpm: f64 = args.next().and_then(|a| a.parse().ok()).expect("beats a minute");
    let size: u32 = args.next().and_then(|a| a.parse().ok()).expect("pixels");
    let figures: Vec<_> = args
        .map(|a| {
            let (name, age) = a.split_once(':').expect("name:age");
            let species = *Species::ALL.iter().find(|s| s.word() == name).expect("a kind");
            let stage = [Stage::Hatchling, Stage::Fledgling, Stage::Grown, Stage::Elder][age.parse::<usize>().unwrap()];
            model_files::of(species, false, stage).expect("its model")
        })
        .collect();
    let beats: f64 = dance::PARTS.iter().map(|p| p.1).sum();
    let count = (beats * 60.0 / bpm * RATE).round() as usize;
    let paint = Paint { border: [0x7d, 0xf0, 0xff], glow: [0x7d, 0xf0, 0xff], accent: [0xff, 0x9e, 0x5e], accent_steps: [[0xb2, 0x3f, 0x45], [0xec, 0x71, 0x3f], [0xff, 0x9a, 0x4d]] };
    let films: Vec<Vec<Vec<u8>>> = std::thread::scope(|scope| {
        let jobs: Vec<_> = figures
            .iter()
            .map(|f| {
                let paint = &paint;
                scope.spawn(move || {
                    let dancer = dance::Dancer::new(&f.model);
                    let shots: Vec<_> = (0..count)
                        .map(|n| {
                            let now = n as f64 / RATE;
                            let step = dancer.step(now * bpm / 60.0);
                            living::Shot { now, clip: "idle", t: now, moves: step.moves, turn: step.turn, room: 7.0, ..Default::default() }
                        })
                        .collect();
                    let mut out = Vec::with_capacity(count);
                    living::film(f, size, paint, &shots, |px| out.push(px));
                    out
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let side = size as usize;
    let mut out = std::io::stdout().lock();
    let mut row = vec![0u8; side * figures.len() * 4];
    for n in 0..count {
        for y in 0..side {
            for (i, film) in films.iter().enumerate() {
                for x in 0..side {
                    let from = &film[n][(y * side + x) * 4..][..4];
                    // Over a night blue, the floor a shade lighter.
                    let ground: [u32; 3] = if y as f32 > side as f32 * 0.88 { [0x14, 0x1f, 0x44] } else { [0x0b, 0x10, 0x2a] };
                    let at = (i * side + x) * 4;
                    let clear = 255 - u32::from(from[3]);
                    for c in 0..3 {
                        row[at + c] = (u32::from(from[c]) + ground[c] * clear / 255).min(255) as u8;
                    }
                    row[at + 3] = 255;
                }
            }
            out.write_all(&row).unwrap();
        }
    }
    eprintln!("{count} frames, {} x {side}", side * figures.len());
}
