//! Films and the check of the emotes (`banada_ui::emote`), by the app's own code.
//!
//! A film, as raw rgb24 frames on standard out, 60 a second, the buddies side by side
//! (`raw` after the names: as written, nothing turned out of the body):
//! `cargo run --release -p banada-ui --example emotes -- <emote> <pixels> <name:age>... [raw]`
//!
//! Every emote on every kind at one age (0 to 3), plain or in a hat, glasses and a scarf:
//! `cargo run --release -p banada-ui --example emotes -- check <age> [dressed]`

use std::io::Write;

use banada_core::buddy::{Buddy, Species, Stage};
use banada_ui::{
    buddy::{Dressed, Hat},
    buddy3d,
    emote::{Emote, Routine},
    living,
    model::Paint,
    model_files, Item,
};

const RATE: f64 = 60.0;

fn emote_of(word: &str) -> Emote {
    Emote::ALL.into_iter().find(|e| e.word() == word).unwrap_or_else(|| panic!("an emote: {}", Emote::ALL.map(Emote::word).join(", ")))
}

/// Every emote on every kind at one age: how deep the arms and legs go into the
/// body (and what it wears) as written, and after they are turned out of it.
fn check(age: usize, dressed: bool) {
    let stage = [Stage::Hatchling, Stage::Fledgling, Stage::Grown, Stage::Elder][age];
    let todo = std::sync::Mutex::new(Species::ALL.iter());
    let lines = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            scope.spawn(|| loop {
                let Some(species) = todo.lock().unwrap().next() else { return };
                let mut d = Dressed::plain(Buddy { species: *species, ..Buddy::of("someone") });
                d.stage = stage;
                if dressed {
                    (d.hat, d.wear, d.crown) = (Some(Hat::Toque), Some(Item::SnowShades), true);
                }
                for emote in Emote::ALL {
                    let Some(Routine { deep: [before, after], sharp: [calm, sharp], twitch, .. }) = buddy3d::emote_make(&d, emote) else { continue };
                    lines.lock().unwrap().push((after, twitch, format!("{:12} {:8} deep {:5.2} -> {:5.2}   sharpest {:4.2} -> {:4.2}{}", species.word(), emote.word(), before, after, calm, sharp, if twitch { "  TWITCH" } else { "" })));
                }
            });
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort_by(|a, b| b.0.total_cmp(&a.0));
    let still = lines.iter().filter(|l| l.0 > 0.3).count();
    let twitches = lines.iter().filter(|l| l.1).count();
    for (_, _, line) in &lines {
        println!("{line}");
    }
    println!("{} of {} still more than 0.3 deep (a buddy is about 20 tall), {} twitch", still, lines.len(), twitches);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let emote = args.next().expect("an emote");
    if emote == "check" {
        return check(args.next().and_then(|a| a.parse().ok()).unwrap_or(2), args.next().is_some());
    }
    let emote = emote_of(&emote);
    let size: u32 = args.next().and_then(|a| a.parse().ok()).expect("pixels");
    let named: Vec<String> = args.collect();
    // "raw" among the names: as written, arms not turned out of the body.
    let raw = named.iter().any(|a| a == "raw");
    let named: Vec<String> = named.into_iter().filter(|a| a != "raw").collect();
    let figures: Vec<_> = named
        .iter()
        .map(|a| {
            let (name, age) = a.split_once(':').expect("name:age");
            let species = *Species::ALL.iter().find(|s| s.word() == name).expect("a kind");
            let stage = [Stage::Hatchling, Stage::Fledgling, Stage::Grown, Stage::Elder][age.parse::<usize>().unwrap()];
            model_files::of(species, false, stage).expect("its model")
        })
        .collect();
    // Half a second of standing still before and after.
    let count = ((f64::from(emote.long()) + 1.0) * RATE).round() as usize;
    let paint = Paint { border: [0x7d, 0xf0, 0xff], glow: [0x7d, 0xf0, 0xff], accent: [0xff, 0x9e, 0x5e], accent_steps: [[0xb2, 0x3f, 0x45], [0xec, 0x71, 0x3f], [0xff, 0x9a, 0x4d]] };
    let films: Vec<Vec<Vec<u8>>> = std::thread::scope(|scope| {
        let jobs: Vec<_> = figures
            .iter()
            .zip(&named)
            .map(|(f, name)| {
                let paint = &paint;
                scope.spawn(move || {
                    let made = if raw { Routine::raw(f, emote) } else { Routine::make(f, &[], emote) };
                    if !raw {
                        eprintln!("{name} {}: {:.2} deep before, {:.2} after", emote.word(), made.deep[0], made.deep[1]);
                    }
                    let posed = (0..count).map(|n| made.at(n as f64 / RATE - 0.5)).map(|step| (step.moves, step.turn));
                    let shots: Vec<_> = posed
                        .enumerate()
                        .map(|(n, (moves, turn))| living::Shot { now: n as f64 / RATE, clip: "idle", t: 0.0, moves, turn, room: 9.0, ..Default::default() })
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
    let mut row = vec![0u8; side * figures.len() * 3];
    for n in 0..count {
        for y in 0..side {
            for (i, film) in films.iter().enumerate() {
                for x in 0..side {
                    let from = &film[n][(y * side + x) * 4..][..4];
                    let ground: [u32; 3] = [0x07, 0x0b, 0x1f];
                    let at = (i * side + x) * 3;
                    let clear = 255 - u32::from(from[3]);
                    for c in 0..3 {
                        row[at + c] = (u32::from(from[c]) + ground[c] * clear / 255).min(255) as u8;
                    }
                }
            }
            out.write_all(&row).unwrap();
        }
    }
    eprintln!("{count} frames, {} x {side}", side * figures.len());
}
