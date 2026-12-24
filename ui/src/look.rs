//! Three other ways an elder can be painted, over the same model: nothing is
//! added to the files but where the third one's points go (`assets/points.json`).
//! All of them move and come round again in `ROUND` seconds. The processor
//! draws them (`model.rs`); the graphics card never does.
//!
//! In a pretend friend's run (`pretend_look`), or on the owner's own buddy
//! (`Dressed::look`): nothing else turns one on.

use std::{
    collections::HashMap,
    f32::consts::TAU,
    sync::{LazyLock, OnceLock},
};

use banada_core::buddy::Species;

use crate::{buddy::Dressed, model::Rgb};

/// Seconds its effect takes to come round.
pub(crate) const ROUND: f64 = 4.0;

static SHOWN: OnceLock<(Species, u8)> = OnceLock::new();

/// For a pretend friend's run only: paint `species`, once it is all it can be,
/// in look 1, 2 or 3.
pub fn pretend_look(species: Species, look: u8) {
    if (1..=3).contains(&look) {
        let _ = SHOWN.set((species, look));
    }
}

/// The look this one wears: 1, 2 or 3.
pub(crate) fn of(d: &Dressed) -> Option<u8> {
    if (1..=3).contains(&d.look) {
        return Some(d.look);
    }
    SHOWN.get().filter(|(species, _)| d.night && *species == d.buddy.species).map(|s| s.1)
}

/// How much bigger than the elder each is.
pub(crate) fn bigger(look: u8) -> f32 {
    [1.09, 1.18, 1.28][usize::from(look.clamp(1, 3) - 1)]
}

/// What a part of a model is, for painting it over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Coat,
    Part,
    /// Eyes, the nose.
    Face,
    /// Claws and all that is drawn on.
    Mark,
    Scarf,
    Water,
    Ripple,
    /// The light in an eye: white in every look, so an eye never looks blank.
    Glint,
    /// Left off: cheeks.
    Gone,
}

pub(crate) fn kind(node: &str, material: &str, neck: bool) -> Kind {
    let first = |s: &str| s.split('.').next().unwrap_or_default().to_owned();
    let (node, material) = (first(node), first(material));
    match (node.as_str(), material.as_str()) {
        ("cheek", _) => Kind::Gone,
        ("glint" | "glint2" | "shine", _) => Kind::Glint,
        ("water", _) => Kind::Water,
        ("ripple", _) => Kind::Ripple,
        ("eye" | "nose", _) | (_, "eye" | "nose") => Kind::Face,
        // Not by "fringe": hair has one too.
        ("scarf" | "stripe", _) | (_, "wool") => Kind::Scarf,
        _ if neck => Kind::Scarf,
        (_, "ink" | "rune" | "scar" | "scale") => Kind::Mark,
        (_, m) if m.contains("line") => Kind::Mark,
        (_, "coat") => Kind::Coat,
        _ => Kind::Part,
    }
}

const RAINBOW: [Rgb; 8] = [[0x5f, 0xf0, 0xb8], [0x59, 0xd8, 0xff], [0x7d, 0x8b, 0xff], [0xc0, 0x7b, 0xff], [0xff, 0x7f, 0xc8], [0xff, 0xb3, 0x7a], [0xff, 0xf0, 0x8a], [0x9d, 0xf5, 0x8f]];
const WHITE: Rgb = [255; 3];
const BLACK: Rgb = [0x04, 0x05, 0x0a];
/// Eyes and nose under the northern lights.
const EYE: Rgb = [0x1b, 0x14, 0x3c];

fn rainbow(f: f32) -> Rgb {
    let f = f.rem_euclid(1.0) * 8.0;
    let (i, t) = (f as usize % 8, f.fract());
    mix(RAINBOW[i], RAINBOW[(i + 1) % 8], t)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8)
}

/// A look at one moment.
#[derive(Clone, Copy)]
pub struct LookAt {
    pub look: u8,
    /// How far round its effect is, 0 to 1.
    pub t: f32,
    /// The buddy's own glow colour.
    pub accent: Rgb,
    /// Its file's name, for its points.
    pub name: &'static str,
}

impl LookAt {
    /// What the graphics card needs for a part of this kind, in the five rows
    /// that otherwise say how it is drawn (`gpu.rs`, `LOOKS`). The last number
    /// of the fourth says which look, below zero.
    pub(crate) fn rows(&self, kind: Kind) -> [[f32; 4]; 5] {
        let [r, g, b] = self.accent.map(|v| f32::from(v) / 255.0);
        [[self.t, kind as u8 as f32, r, g], [b, 0.0, 0.0, 0.0], [0.0; 4], [0.0, 0.0, 0.0, -f32::from(self.look)], [0.0; 4]]
    }

    /// The band's place in the rainbow before it is turned into a colour.
    /// `at` is in the model's units: sideways, up, front.
    fn band(&self, [x, up, front]: [f32; 3], facing: f32) -> f32 {
        0.042 * up + 0.018 * x - 0.02 * front + 0.5 * facing + 0.07 * (0.55 * up + 0.35 * x + TAU * self.t).sin() - self.t
    }

    /// A point's colour. `plain` is what it would be without a look, `lit` how
    /// lit (0 to 1), `normal` which way it faces as seen, `at` where it is
    /// standing straight.
    pub(crate) fn fill(&self, kind: Kind, plain: Rgb, lit: f32, normal: [f32; 3], at: [f32; 3]) -> Rgb {
        if kind == Kind::Glint {
            return WHITE;
        }
        match self.look {
            1 => {
                if kind == Kind::Face {
                    return EYE;
                }
                if kind == Kind::Mark {
                    return WHITE;
                }
                if kind == Kind::Scarf {
                    return plain;
                }
                let f = self.band(at, 1.0 - normal[2].abs().min(1.0)) + if kind == Kind::Coat { 0.0 } else { 0.16 };
                let shade = if lit < 0.42 { [0x5a, 0x4f, 0xb0] } else if lit < 0.7 { [0xb9, 0xb2, 0xea] } else { WHITE };
                let c = rainbow((f.rem_euclid(1.0) * 16.0).floor() / 16.0);
                std::array::from_fn(|i| (u16::from(c[i]) * u16::from(shade[i]) / 255) as u8)
            }
            2 => match kind {
                Kind::Face | Kind::Mark | Kind::Scarf | Kind::Ripple => self.accent,
                Kind::Water => BLACK,
                _ => {
                    // A light that walks round it.
                    let (s, c) = (TAU * self.t).sin_cos();
                    let l = [0.8 * s, 0.55, 0.55 * (c + 0.35)];
                    let long = l.iter().map(|v| v * v).sum::<f32>().sqrt();
                    let lit = 0.5 + 0.5 * normal.iter().zip(l).map(|(n, l)| n * l).sum::<f32>() / long;
                    if lit >= if kind == Kind::Coat { 0.84 } else { 0.8 } { WHITE } else { BLACK }
                }
            },
            _ => {
                let steps = |c: [Rgb; 3]| c[if lit < 0.42 { 0 } else if lit < 0.74 { 1 } else { 2 }];
                match kind {
                    Kind::Face => WHITE,
                    Kind::Mark => rainbow(self.band(at, 0.0)),
                    Kind::Scarf => plain,
                    Kind::Coat => steps([[0x0a, 0x10, 0x40], [0x12, 0x1b, 0x5c], [0x1e, 0x2c, 0x86]]),
                    _ => steps([[0x1a, 0x14, 0x58], [0x2a, 0x1f, 0x7c], [0x3d, 0x2f, 0x9f]]),
                }
            }
        }
    }

    /// The thin inner lines.
    pub fn line(&self, at: [f32; 3]) -> Rgb {
        match self.look {
            1 => [0xe4, 0xe2, 0xf4],
            2 => [0xe8, 0xe8, 0xea],
            _ => mix([0x12, 0x1b, 0x5c], rainbow(self.band(at, 1.0)), 0.6),
        }
    }

    /// The outline round all of it, at a place as seen.
    pub fn border(&self, x: f32, up: f32) -> Rgb {
        if self.look == 3 { rainbow(self.band([x, up, 0.0], 1.0)) } else { WHITE }
    }

    /// A point's colour and size at `way` (0 to 1, from the body outward).
    pub fn star(&self, way: f32) -> (Rgb, f32) {
        let g = (1.0 - (way - 2.0 * self.t).rem_euclid(1.0)).powi(5);
        (mix(rainbow(way - self.t), WHITE, 0.8 * g), if way > 0.2 { 0.62 } else { 0.45 })
    }

    /// The third look's points for this one.
    pub(crate) fn points(&self) -> Option<&'static Points> {
        type All = HashMap<String, Points>;
        static ALL: LazyLock<All> = LazyLock::new(|| serde_json::from_str(include_str!("../assets/points.json")).unwrap_or_default());
        ALL.get(self.name).filter(|_| self.look == 3)
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct Points {
    /// Which part it sits in, where (sideways, up, front, at size 1), how far
    /// out from the body, and whether it is the head's.
    pub p: Vec<(String, f32, f32, f32, f32, u8)>,
    /// The lines, by number.
    pub l: Vec<[usize; 2]>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_species_has_its_points() {
        for species in Species::ALL {
            let at = LookAt { look: 3, t: 0.0, accent: WHITE, name: species.word() };
            let points = at.points().unwrap_or_else(|| panic!("{}", species.word()));
            assert!(points.l.iter().all(|l| l.iter().all(|&i| i < points.p.len())));
        }
        assert!(LookAt { look: 3, t: 0.0, accent: WHITE, name: "alien" }.points().is_some());
    }

    #[test]
    fn parts_are_told_apart() {
        for (node, material, neck, want) in [("trunk.001", "coat.001", false, Kind::Coat), ("eye.002", "eye.001", false, Kind::Face), ("claw.012", "ink.001", false, Kind::Mark), ("tail.004", "wool.001", false, Kind::Scarf), ("cheek.002", "cheek.001", false, Kind::Gone), ("paw.004", "part.024", false, Kind::Part)] {
            assert_eq!(kind(node, material, neck), want, "{node}");
        }
    }
}
