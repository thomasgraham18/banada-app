//! Films of Mr. Walrus's face and swinging parts, as numbered pictures:
//! `cargo run --release -p banada-ui --example alive -- <folder> [film] [pixels] [pictures a second]`.
//! Without a film's name, all of them.

use banada_ui::{
    living,
    model::{Mood, Paint},
    model_files::{villager, Villager},
};

/// What happens from a moment (seconds) on: the move, and the mood he is put in.
type Script = &'static [(f64, &'static str, Option<Mood>)];

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = std::path::PathBuf::from(args.next().expect("a folder"));
    let (only, size) = (args.next().filter(|a| a != "all"), args.next().and_then(|a| a.parse().ok()).unwrap_or(320u32));
    let rate: f64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(25.0);
    let films: [(&str, f64, Script); 5] = [
        ("moods", 12.5, &[(0.0, "idle", Some(Mood::Calm)), (2.5, "idle", Some(Mood::Happy)), (5.0, "idle", Some(Mood::Smug)), (7.5, "idle", Some(Mood::Worried)), (10.0, "idle", Some(Mood::Sleepy))]),
        ("looks", 6.0, &[(0.0, "idle", Some(Mood::Calm))]),
        ("happy", 4.0, &[(0.0, "idle", None), (0.5, "happy", None), (2.5, "idle", None)]),
        ("shift", 5.0, &[(0.0, "idle_shift", None)]),
        ("deal", 4.0, &[(0.0, "deal", None), (3.0, "idle", None)]),
    ];
    let f = villager(Villager::Walrus).expect("Mr. Walrus");
    let paint = Paint { border: [0xb7, 0x9c, 0xff], glow: [0x7d, 0xf0, 0xff], accent: [0xff, 0x9e, 0x5e], accent_steps: [[0xb2, 0x3f, 0x45], [0xec, 0x71, 0x3f], [0xff, 0x9a, 0x4d]] };
    std::fs::create_dir_all(&folder).unwrap();
    for (name, long, script) in films {
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let frames: Vec<_> = (0..(long * rate) as usize)
            .map(|n| {
                let now = n as f64 / rate;
                let (since, clip, mood) = *script.iter().rev().find(|(at, ..)| *at <= now).unwrap();
                // The mouse goes round him, stopping on the way.
                let turn = ((now / 6.0 * 6.0).floor() + (now.fract() * 2.0).min(1.0)) / 6.0 * std::f64::consts::TAU;
                let s = f64::from(size);
                let look = (name == "looks").then(|| [(s * (0.5 + 0.9 * turn.cos())) as f32, (s * (0.5 - 0.6 * turn.sin())) as f32]);
                (now, clip, now - since, look, mood)
            })
            .collect();
        let mut n = 0;
        living::film(&f, size, &paint, &frames, |px| {
            let at = resvg::tiny_skia::IntSize::from_wh(size, size).unwrap();
            resvg::tiny_skia::Pixmap::from_vec(px, at).unwrap().save_png(folder.join(format!("{name}-{n:03}.png"))).unwrap();
            n += 1;
        });
        println!("{name}: {n} pictures");
    }
}
