//! Pictures of the auras on buddies:
//! `cargo run --release -p banada-ui --example auras -- <out folder> <list>`,
//! the list a line each: file species stage(0-3) glow accent shape charm motion colours id play size frames fps [start]

use banada_core::{
    aura::{Aura, Charm, Colours, Motion, Shape},
    buddy::{Buddy, Glow, Species, Stage},
};
use banada_ui::{buddy::Dressed, buddy3d, sprite::Play};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let list = std::fs::read_to_string(&args[2]).unwrap();
    std::thread::scope(|s| {
        let lines: Vec<&str> = list.lines().filter(|l| !l.trim().is_empty()).collect();
        for part in 0..4 {
            let (lines, out) = (lines.clone(), &args[1]);
            s.spawn(move || lines.iter().skip(part).step_by(4).for_each(|l| one(out, l)));
        }
    });
}

fn one(out: &str, line: &str) {
    let w: Vec<&str> = line.split_whitespace().collect();
    let glow = |s: &str| *Glow::ALL.iter().find(|g| g.word() == s).expect("a glow");
    let species = *Species::ALL.iter().find(|x| x.word() == w[1]).expect("a species");
    let mut d = Dressed::plain(Buddy { species, glow: glow(w[3]), accent: glow(w[4]), ..Buddy::of("x") });
    d.stage = Stage::ALL[w[2].parse::<usize>().unwrap()];
    let aura = Aura {
        shape: *Shape::ALL.iter().find(|x| x.word() == w[5]).expect("a shape"),
        charm: *Charm::ALL.iter().find(|x| x.word() == w[6]).expect("a charm"),
        motion: *Motion::ALL.iter().find(|x| x.word() == w[7]).expect("a motion"),
        colours: *Colours::ALL.iter().find(|x| x.word() == w[8]).expect("colours"),
        ..Aura::of(w[9])
    }
    .tidy();
    d.buddy.aura = Some(aura);
    let play = *Play::ALL.iter().find(|p| p.clip() == w[10]).expect("a move");
    let side: usize = w[11].parse().unwrap();
    let (frames, fps): (usize, f64) = (w[12].parse().unwrap(), w[13].parse().unwrap());
    let start: f64 = w.get(14).map_or(3.0, |v| v.parse().unwrap());
    for i in 0..frames {
        let px = buddy3d::in_aura(&d, play, start + i as f64 / fps, [side; 2], side as f32 / 46.0, [side as f32 / 2.0, side as f32 * 0.83]).unwrap();
        let name = if frames == 1 { format!("{out}/{}.png", w[0]) } else { format!("{out}/{}-{i:03}.png", w[0]) };
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(name).unwrap()), side as u32, side as u32);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let straight: Vec<u8> = px.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [r, g, b].map(|v| (u32::from(v) * 255 / u32::from(a.max(1))).min(255) as u8).into_iter().chain([a])).collect();
        e.write_header().unwrap().write_image_data(&straight).unwrap();
    }
}
