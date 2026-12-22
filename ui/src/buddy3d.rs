//! A trial: the buddies as 3D models (`model.rs`) where the app draws them
//! today. Debug builds only, with `BANADA_3D=1` set; without it nothing
//! changes. Seven species have a model so far, three of them
//! (the otter, the crab, and a stand-in for a grown reindeer on all fours) with
//! moves of their own; hats aren't modelled yet.

use std::{env, sync::LazyLock};

use banada_core::buddy::{Buddy, Glow, Species, Stage};
use eframe::egui::{Painter, Rect};

use crate::{
    buddy::Dressed,
    model::{Model, Move, Moves, Paint, Rgb, Stance},
    sprite::{self, Pose},
};

static ON: LazyLock<bool> = LazyLock::new(|| cfg!(debug_assertions) && env::var_os("BANADA_3D").is_some());

static MODELS: LazyLock<Vec<(Species, Model, Moves)>> = LazyLock::new(|| {
    let files: [(Species, &[u8]); 7] = [
        (Species::Bear, include_bytes!("../models/bear.glb")),
        (Species::Fox, include_bytes!("../models/fox.glb")),
        (Species::Owl, include_bytes!("../models/owl.glb")),
        (Species::Hare, include_bytes!("../models/hare.glb")),
        (Species::Otter, include_bytes!("../models/otter.glb")),
        (Species::Crab, include_bytes!("../models/crab.glb")),
        (Species::Reindeer, include_bytes!("../models/reindeer-grown.glb")),
    ];
    files.into_iter().filter_map(|(s, glb)| Some((s, Model::read(glb)?, Moves::read(glb)?))).collect()
});

/// Border, soft fill, and its three steps, for one of the four colours.
fn shades(glow: Glow) -> (Rgb, Rgb, [Rgb; 3]) {
    match glow {
        Glow::Cyan => ([0x7f, 0xf0, 0xff], [0x7f, 0xd8, 0xf2], [[0x2f, 0x8f, 0xc4], [0x4f, 0xc7, 0xea], [0x7f, 0xd8, 0xf2]]),
        Glow::Mint => ([0x5e, 0xf2, 0xc2], [0x6f, 0xe3, 0xbd], [[0x24, 0x9a, 0x7d], [0x3f, 0xcf, 0x9f], [0x6f, 0xe3, 0xbd]]),
        Glow::Amber => ([0xff, 0xb3, 0x6b], [0xff, 0xc2, 0x85], [[0xd9, 0x60, 0x4f], [0xff, 0x8f, 0x52], [0xff, 0xc2, 0x85]]),
        Glow::Violet => ([0xb4, 0x9c, 0xff], [0xbb, 0xa6, 0xf7], [[0x6a, 0x50, 0xc0], [0x9a, 0x7d, 0xf0], [0xbb, 0xa6, 0xf7]]),
    }
}

fn paint_of(buddy: &Buddy) -> Paint {
    let (border, glow, _) = shades(buddy.glow);
    let (_, _, accent_steps) = shades(buddy.accent);
    Paint { border, glow, accent: accent_steps[1], accent_steps }
}

/// Seconds for one round of standing about, and the pictures it is made of.
/// Each is drawn once per size and kept, so going round again costs nothing.
const ROUND: f64 = 4.0;
const STEPS: u32 = 48;

/// Breathing and looking about. A hatchling has a bigger head.
fn standing(step: u32, stage: Stage) -> Stance<'static> {
    let a = step as f32 / STEPS as f32 * std::f32::consts::TAU;
    let turn = |x, y, z| Move { turn: [x, y, z], ..Move::default() };
    let breath = 0.02 * (2.0 * a).sin();
    let head = if stage == Stage::Hatchling { 1.14 } else { 1.0 };
    Stance {
        yaw: -0.2,
        moves: vec![
            ("body", Move { stretch: [1.0 - breath / 2.0, 1.0 + breath, 1.0 - breath / 2.0], ..Move::default() }),
            ("head", Move { stretch: [head; 3], lift: 7.4 * breath, ..turn(0.03 * (2.0 * a).sin(), 0.22 * a.sin(), 0.03 * a.sin()) }),
            ("scarf_tail", turn(0.05 * (2.0 * a).sin(), 0.0, 0.07 * a.sin())),
            ("tail", turn(0.0, 0.1 * (4.0 * a).sin(), 0.05 * (2.0 * a).sin())),
        ],
        ..Stance::default()
    }
}

/// What a rigged buddy goes through in the trial, one after the other.
const SHOW: [&str; 7] = ["idle", "wave", "idle", "special", "happy", "walk", "walk"];
/// Pictures a second of a move.
const FRAMES: f64 = 15.0;

/// The move and the moment in it at `time`, if this one has moves.
fn showing(moves: &Moves, time: f64) -> Option<(&'static str, u32)> {
    let lengths: Vec<f64> = SHOW.iter().map(|clip| moves.length(clip).map(f64::from)).collect::<Option<_>>()?;
    let mut t = time % lengths.iter().sum::<f64>();
    for (clip, length) in SHOW.into_iter().zip(lengths) {
        if t < length {
            return Some((clip, (t * FRAMES) as u32));
        }
        t -= length;
    }
    None
}

/// Draw it in the 120 x 120 square its line drawing would fill. False: this
/// one has no model (or the trial is off), so draw the lines.
pub(crate) fn paint(painter: &Painter, d: &Dressed, rect: Rect, pose: Pose) -> bool {
    if !*ON || d.night {
        return false;
    }
    let Some((_, model, moves)) = MODELS.iter().find(|(s, ..)| *s == d.buddy.species) else {
        return false;
    };
    let time = painter.ctx().input(|i| i.time);
    let show = showing(moves, time);
    let (clip, step) = show.unwrap_or(("standing", (time / ROUND * f64::from(STEPS)) as u32 % STEPS));
    let b = &d.buddy;
    let key = format!("3d/{}/{}/{}/{}/{clip}/{step}", b.species.word(), b.glow.word(), b.accent.word(), d.stage == Stage::Hatchling);
    let pad = rect.width() * 0.5;
    sprite::paint_pixels(painter, &key, pad, rect, pose, |[wide, high]| {
        // The bear's height in the old drawing is most of its square; the feet stay where they were.
        let point = high as f32 / (rect.height() + 2.0 * pad);
        let scale = rect.height() * point * 0.86 / 18.5;
        let foot = [wide as f32 / 2.0, (pad + rect.height() * 104.0 / 120.0) * point];
        let stance = match show {
            Some((clip, step)) => Stance { yaw: model.turn, clip: Some((moves, clip, step as f32 / FRAMES as f32)), ..Stance::default() },
            None => standing(step, d.stage),
        };
        Some(model.render(&paint_of(b), &stance, [wide as usize, high as usize], scale, foot))
    });
    true
}
