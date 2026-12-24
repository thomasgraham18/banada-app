//! Everyone on one sheet, to look over after a change to the drawing code or the models:
//! `cargo run --release -p banada-ui --example cast -- <folder> [pixels] [species ...]`.
//! A picture for each species, its four ages below each other: standing,
//! asleep, laughing in the air, landing, lifted by the mouse, walking.

use banada_core::buddy::{Species, Stage};
use banada_ui::{
    living::{self, Shot},
    model::{Mood, Paint},
    model_files,
};
use resvg::tiny_skia::{Color, IntSize, Pixmap, PixmapPaint, Transform};

/// The move, the seconds into it, and whether it is lifted.
const SHOWN: [(&str, f64, bool); 6] = [("idle", 0.8, false), ("sleep", 1.6, false), ("happy", 0.55, false), ("happy", 0.8, false), ("idle", 1.1, true), ("walk", 0.8, false)];

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = std::path::PathBuf::from(args.next().expect("a folder"));
    let side: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(240);
    let only: Vec<String> = args.collect();
    std::fs::create_dir_all(&folder).unwrap();
    let paint = Paint { border: [0xb7, 0x9c, 0xff], glow: [0x7d, 0xf0, 0xff], accent: [0xff, 0x9e, 0x5e], accent_steps: [[0xb2, 0x3f, 0x45], [0xec, 0x71, 0x3f], [0xff, 0x9a, 0x4d]] };
    let kinds: Vec<Species> = Species::ALL.iter().copied().filter(|s| only.is_empty() || only.iter().any(|o| o == s.word())).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
            scope.spawn(|| {
                while let Some(species) = kinds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let mut sheet = Pixmap::new(side * SHOWN.len() as u32, side * 4).unwrap();
                    sheet.fill(Color::from_rgba8(0x24, 0x2c, 0x50, 255));
                    for (row, stage) in Stage::ALL.iter().enumerate() {
                        let Some(f) = model_files::of(*species, false, *stage) else { continue };
                        for (column, (clip, long, lifted)) in SHOWN.iter().enumerate() {
                            let frames: Vec<Shot> = (0..=(long * 30.0) as usize)
                                .map(|n| {
                                    let now = n as f64 / 30.0;
                                    // Pulled up and to the right.
                                    let away = if *lifted { [(now as f32 * 40.0).min(30.0), -(now as f32 * 60.0).min(30.0)].map(|v| v * side as f32 / 240.0) } else { [0.0; 2] };
                                    Shot { now, clip, t: now, mood: (*clip == "idle").then_some(Mood::Calm), lifted: *lifted, away, ..Default::default() }
                                })
                                .collect();
                            let mut last = None;
                            living::film(&f, side, &paint, &frames, |px| last = Some(px));
                            let one = Pixmap::from_vec(last.unwrap(), IntSize::from_wh(side, side).unwrap()).unwrap();
                            sheet.draw_pixmap((column as u32 * side) as i32, (row as u32 * side) as i32, one.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                        }
                    }
                    sheet.save_png(folder.join(format!("{}.png", species.word()))).unwrap();
                }
            });
        }
    });
}
