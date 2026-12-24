//! Everyone on one sheet, to look over after a change to the drawing code or the models:
//! `cargo run --release -p banada-ui --example cast -- <folder> [pixels] [species ...]`,
//! or with `skins` for only the last picture.
//! A picture for each species, its four ages below each other: standing,
//! asleep, laughing in the air, landing, lifted by the mouse, walking. And
//! `skins.png`: every elder in its three skins.

use banada_core::buddy::{Buddy, Species, Stage};
use banada_ui::{
    buddy::Dressed,
    buddy3d,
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
    let kinds: Vec<Species> = Species::ALL.iter().copied().filter(|s| only.is_empty() || only[0] == "skins" || only.iter().any(|o| o == s.word())).collect();
    let mut skins = Pixmap::new(side * 12, side * kinds.len().div_ceil(4) as u32).unwrap();
    skins.fill(Color::from_rgba8(0x24, 0x2c, 0x50, 255));
    for (n, species) in kinds.iter().enumerate() {
        for look in 1..=3u32 {
            let d = Dressed { stage: Stage::Elder, look: look as u8, ..Dressed::plain(Buddy { species: *species, ..Buddy::of("someone") }) };
            let Some((px, _)) = buddy3d::picture(&d, side, false, None) else { continue };
            let wide = ((px.len() / 4) as f64).sqrt() as u32;
            let one = Pixmap::from_vec(px, IntSize::from_wh(wide, wide).unwrap()).unwrap();
            let k = side as f32 / wide as f32;
            let at = Transform::from_row(k, 0.0, 0.0, k, ((n as u32 % 4 * 3 + look - 1) * side) as f32, (n as u32 / 4 * side) as f32);
            skins.draw_pixmap(0, 0, one.as_ref(), &PixmapPaint { quality: resvg::tiny_skia::FilterQuality::Bilinear, ..Default::default() }, at, None);
        }
    }
    skins.save_png(folder.join("skins.png")).unwrap();
    if only.iter().any(|o| o == "skins") {
        return;
    }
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
