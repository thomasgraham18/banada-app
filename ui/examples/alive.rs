//! Films of a face that acts and parts that swing, as numbered pictures:
//! `cargo run --release -p banada-ui --example alive -- <folder> [film] [pixels] [pictures a second] [file.glb]`.
//! Without a film's name (or `all`), all of them; without a file, Mr. Walrus.

use banada_ui::{
    living,
    model::{Mood, Paint},
    model_files::{villager, Figure, Villager},
};

/// What happens from a moment (seconds) on: the move, and the mood he is put in.
type Script = &'static [(f64, &'static str, Option<Mood>)];

/// What the mouse does at `now` in the films about that: `face` is where it is
/// in the picture, `s` how large that is.
fn hand(film: &str, now: f64, frame: f64, face: [f32; 2], s: f32) -> living::Shot<'static> {
    let t = now as f32;
    let ease = |from: f32, long: f32| {
        let f = ((t - from) / long).clamp(0.0, 1.0);
        f * f * (3.0 - 2.0 * f)
    };
    let at = |x: f32, y: f32| Some([face[0] + x * s, face[1] + y * s]);
    let just = |moment: f64| (moment..moment + frame).contains(&now);
    match film {
        // In from the side, back and forth over its head, and away.
        "stroke" => {
            let away = 0.45 * (1.0 - ease(0.2, 0.6) + ease(4.2, 0.7));
            let on = ease(0.7, 0.3) * (1.0 - ease(4.0, 0.3));
            living::Shot { mouse: at(away + 0.09 * on * ((t - 0.8) * 3.6).sin(), -0.12 - 0.02 * on * ((t - 0.8) * 7.2).cos()), ..Default::default() }
        }
        "poke" => {
            let side = 0.16 - 0.32 * ease(2.2, 0.4);
            let near = (ease(0.3, 0.4) - ease(1.0, 0.4) + ease(2.3, 0.4) - ease(3.0, 0.4)).clamp(0.0, 1.0);
            living::Shot { mouse: at(side * (2.4 - 1.6 * near), 0.02), pressed: just(0.8) || just(2.8), ..Default::default() }
        }
        "lift" => {
            let (up, drop) = (0.16 * s, 4.7);
            let sway = 0.16 * s * ease(1.5, 0.4) * (1.0 - ease(3.4, 0.3)) * ((t - 1.5) * 5.2).sin();
            let fall = (t - drop).max(0.0);
            let high = up * ease(0.8, 0.45) - 1.6 * s * fall * fall;
            let near = 0.5 * (1.0 - ease(0.1, 0.5));
            let lifted = (0.7..drop).contains(&t);
            let hand = if t < drop { at(near + sway / s, 0.17 - high / s) } else { at(0.5 * ease(drop + 0.1, 0.6), 0.17 - up / s) };
            living::Shot { mouse: hand, lifted, away: [sway, -high.max(0.0)], ..Default::default() }
        }
        _ => living::Shot::default(),
    }
}

/// The mouse's arrow, its point at `at`.
fn arrow(on: &mut resvg::tiny_skia::Pixmap, [x, y]: [f32; 2], s: f32) {
    use resvg::tiny_skia::{FillRule, Paint, PathBuilder, Stroke, Transform};
    let k = s / 560.0 * 1.7;
    let mut path = PathBuilder::new();
    path.move_to(x, y);
    [(0.0, 17.0), (4.0, 13.2), (6.9, 19.5), (9.6, 18.2), (6.8, 12.2), (12.2, 12.0)].iter().for_each(|(a, b)| path.line_to(x + a * k, y + b * k));
    path.close();
    let path = path.finish().unwrap();
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color_rgba8(255, 255, 255, 255);
    on.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    paint.set_color_rgba8(20, 26, 50, 255);
    on.stroke_path(&path, &paint, &Stroke { width: 1.4 * k, ..Stroke::default() }, Transform::identity(), None);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = std::path::PathBuf::from(args.next().expect("a folder"));
    let (only, size) = (args.next().filter(|a| a != "all"), args.next().and_then(|a| a.parse().ok()).unwrap_or(320u32));
    let rate: f64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(25.0);
    let films: [(&str, f64, Script); 12] = [
        // Every move of his, two seconds each.
        ("moves", 40.0, &[(0.0, "wake", None), (2.0, "walk", None), (4.0, "wave", None), (6.0, "happy", None), (8.0, "shiver", None), (10.0, "special", None), (12.0, "pleased", None), (14.0, "surprised", None), (16.0, "wink", None), (18.0, "think", None), (20.0, "idle_look", None), (22.0, "idle_stretch", None), (24.0, "idle_scratch", None), (26.0, "idle_shift", None), (28.0, "idle_sniff", None), (30.0, "deal", None), (32.0, "count", None), (34.0, "groan", None), (36.0, "nod", None), (38.0, "sleep", None)]),
        ("moods", 12.5, &[(0.0, "idle", Some(Mood::Calm)), (2.5, "idle", Some(Mood::Happy)), (5.0, "idle", Some(Mood::Smug)), (7.5, "idle", Some(Mood::Worried)), (10.0, "idle", Some(Mood::Sleepy))]),
        ("looks", 6.0, &[(0.0, "idle", Some(Mood::Calm))]),
        ("happy", 4.0, &[(0.0, "idle", None), (0.5, "happy", None), (2.5, "idle", None)]),
        ("shift", 5.0, &[(0.0, "idle_shift", None)]),
        ("wave", 4.0, &[(0.0, "idle", None), (0.5, "wave", None), (2.9, "idle", None)]),
        ("walk", 3.2, &[(0.0, "idle", None), (0.4, "walk", None), (2.4, "idle", None)]),
        ("special", 5.0, &[(0.0, "special", None), (3.6, "idle", None)]),
        ("stroke", 6.0, &[(0.0, "idle", Some(Mood::Calm)), (0.1, "idle", None)]),
        ("poke", 5.0, &[(0.0, "idle", Some(Mood::Calm))]),
        ("lift", 7.5, &[(0.0, "idle", None)]),
        ("deal", 4.0, &[(0.0, "deal", None), (3.0, "idle", None)]),
    ];
    let f = args.next().map_or_else(
        || villager(Villager::Walrus).expect("Mr. Walrus"),
        |file| std::sync::Arc::new(Figure::read(&std::fs::read(file).unwrap()).expect("a buddy")),
    );
    let paint = Paint { border: [0xb7, 0x9c, 0xff], glow: [0x7d, 0xf0, 0xff], accent: [0xff, 0x9e, 0x5e], accent_steps: [[0xb2, 0x3f, 0x45], [0xec, 0x71, 0x3f], [0xff, 0x9a, 0x4d]] };
    std::fs::create_dir_all(&folder).unwrap();
    for (name, long, script) in films {
        if only.as_deref().is_some_and(|o| o != name) || script.iter().any(|(_, clip, _)| f.moves.length(clip).is_none()) {
            continue;
        }
        let frames: Vec<_> = (0..(long * rate) as usize)
            .map(|n| {
                let now = n as f64 / rate;
                let (since, clip, mood) = *script.iter().rev().find(|(at, ..)| *at <= now).unwrap();
                // A mood that changes does not start the move again.
                let since = if script.iter().all(|(_, c, _)| *c == clip) { 0.0 } else { since };
                // The mouse goes round him, stopping on the way.
                let turn = ((now / 6.0 * 6.0).floor() + (now.fract() * 2.0).min(1.0)) / 6.0 * std::f64::consts::TAU;
                let s = f64::from(size);
                let held = hand(name, now, 1.0 / rate, living::face_in_film(&f, size), size as f32);
                let look = held.mouse.or_else(|| (name == "looks").then(|| [(s * (0.5 + 0.9 * turn.cos())) as f32, (s * (0.5 - 0.6 * turn.sin())) as f32]));
                living::Shot { now, clip, t: now - since, mood, mouse: look, ..held }
            })
            .collect();
        let mut n = 0;
        living::film(&f, size, &paint, &frames, |px| {
            let at = resvg::tiny_skia::IntSize::from_wh(size, size).unwrap();
            let mut picture = resvg::tiny_skia::Pixmap::from_vec(px, at).unwrap();
            if let Some(mouse) = frames[n].mouse.filter(|_| name != "looks") {
                arrow(&mut picture, mouse, size as f32);
            }
            picture.save_png(folder.join(format!("{name}-{n:03}.png"))).unwrap();
            n += 1;
        });
        println!("{name}: {n} pictures");
    }
}
