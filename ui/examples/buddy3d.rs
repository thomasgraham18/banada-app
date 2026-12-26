//! Draws GLB buddies the way the app would and times it, every clip in the
//! file too (12 pictures a second):
//! `cargo run --release -p banada-ui --example buddy3d -- <out folder> <file.glb>...`

use std::{path::Path, time::Instant};

use banada_ui::model::{Model, Move, Moves, Paint, Stance};

const CYAN: Paint = Paint { border: [0x7f, 0xf0, 0xff], glow: [0x7f, 0xd8, 0xf2], accent: [0xff, 0x8f, 0x52], accent_steps: [[0xd9, 0x60, 0x4f], [0xff, 0x8f, 0x52], [0xff, 0xc2, 0x85]] };
const MINT: Paint = Paint { border: [0x5e, 0xf2, 0xc2], glow: [0x6f, 0xe3, 0xbd], accent: [0x9a, 0x7d, 0xf0], accent_steps: [[0x6a, 0x50, 0xc0], [0x9a, 0x7d, 0xf0], [0xbb, 0xa6, 0xf7]] };
const AMBER: Paint = Paint { border: [0xff, 0xb3, 0x6b], glow: [0xff, 0xc2, 0x85], accent: [0x3f, 0xcf, 0x9f], accent_steps: [[0x24, 0x9a, 0x7d], [0x3f, 0xcf, 0x9f], [0x6f, 0xe3, 0xbd]] };
const VIOLET: Paint = Paint { border: [0xb4, 0x9c, 0xff], glow: [0xbb, 0xa6, 0xf7], accent: [0x4f, 0xc7, 0xea], accent_steps: [[0x2f, 0x8f, 0xc4], [0x4f, 0xc7, 0xea], [0x7f, 0xd8, 0xf2]] };

fn save(path: &Path, [w, h]: [usize; 2], rgba: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w as u32, h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    // Files hold colours as they are, not dimmed by how see-through they are.
    let straight: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [r, g, b].map(|v| (u32::from(v) * 255 / u32::from(a.max(1))).min(255) as u8).into_iter().chain([a])).collect();
    e.write_header().unwrap().write_image_data(&straight).unwrap();
}

/// One wave, `t` from 0 to 1.
fn wave(t: f32) -> Stance<'static> {
    let a = t * std::f32::consts::TAU;
    let up = ((t - 0.1) / 0.1).min((0.6 - t) / 0.1).clamp(0.0, 1.0);
    let up = up * up * (3.0 - 2.0 * up);
    let turn = |x, y, z| Move { turn: [x, y, z], ..Move::default() };
    let breath = 0.02 * (2.0 * a).sin();
    Stance {
        from: None,
        yaw: -0.2 + 0.25 * a.sin(),
        lies: Default::default(),
        without: &[],
        worn: Vec::new(),
        scarf: None,
        clip: None,
        look: None,
        edge: None,
        snow: 0.0,
        head_only: false,
        bare: false,
        dry: false,
        moves: vec![
            ("body", Move { stretch: [1.0 - breath / 2.0, 1.0 + breath, 1.0 - breath / 2.0], ..Move::default() }),
            ("head", Move { lift: 7.4 * breath, ..turn(0.04 * (2.0 * a).sin(), 0.22 * a.sin(), -0.15 * up) }),
            ("arm_l", turn(0.0, 0.0, up * (1.85 + 0.3 * (8.0 * a).sin()))),
            ("scarf_tail", turn(0.05 * (2.0 * a).sin(), 0.0, 0.07 * a.sin())),
            ("tail", turn(0.0, 0.1 * (4.0 * a).sin(), 0.05 * (2.0 * a).sin())),
        ],
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("a folder for the pictures");
    let out = Path::new(&out);
    for (file, paint) in args.zip([CYAN, AMBER, MINT, VIOLET].into_iter().cycle()) {
        let name = Path::new(&file).file_stem().unwrap().to_string_lossy().into_owned();
        let glb = std::fs::read(&file).unwrap();
        let start = Instant::now();
        let model = Model::read(&glb).expect("a buddy");
        println!("{name}: read in {:.1} ms, {} triangles", start.elapsed().as_secs_f64() * 1e3, model.triangles());
        let draw = |stance: &Stance, size: usize| {
            let scale = size as f32 / (34.0 * model.size);
            model.render(&paint, stance, [size, size], scale, [size as f32 * 0.5, size as f32 * 0.93])
        };
        for size in [32, 48, 64, 96, 160, 256, 512] {
            let still = Stance { yaw: model.turn, ..Stance::default() };
            save(&out.join(format!("{name}-{size}.png")), [size, size], &draw(&still, size));
            let start = Instant::now();
            for i in 0..40 {
                std::hint::black_box(draw(&wave(i as f32 / 40.0), size));
            }
            println!("  {size} px: {:.2} ms", start.elapsed().as_secs_f64() * 1e3 / 40.0);
        }
        let moves = Moves::read(&glb).expect("the same file");
        for clip in moves.names() {
            let length = moves.length(clip).unwrap();
            for i in 0..(length * 12.0).round() as usize {
                let stance = Stance { yaw: model.turn, clip: Some((&moves, clip, i as f32 / 12.0)), ..Stance::default() };
                save(&out.join(format!("{name}-{clip}-{i:02}.png")), [320, 320], &draw(&stance, 320));
            }
        }
        if moves.names().next().is_some() {
            continue;
        }
        for i in 0..48 {
            save(&out.join(format!("{name}-wave-{i:02}.png")), [320, 320], &draw(&wave(i as f32 / 48.0), 320));
        }
    }
}
