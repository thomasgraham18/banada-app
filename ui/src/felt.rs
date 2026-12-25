//! What a card table is made of: real felt, the deck's four suits woven into
//! it and "Banada" outlined faintly in the app's script (the approved
//! `table-surface` drawing). It knows no game: a table gives its cloth's
//! outline, and lays the one picture this makes over its own colour.
//!
//! Painted once for a size, into pixels: one of them is one of the screen's,
//! or the weave would shimmer.

use std::fmt::Write;

use crate::sprite;

/// A cloth, in the table's own units.
#[derive(Clone, Debug, PartialEq)]
pub struct Cloth {
    /// Its outline, all the way round.
    pub outline: Vec<[f32; 2]>,
    /// The middle, the far and near edges, and half the width.
    pub cx: f32,
    pub top: f32,
    pub bottom: f32,
    pub half: f32,
    /// The size of things: 1 on a big table, less on a small one.
    pub q: f32,
    /// The height the pattern is built round.
    pub focus: f32,
}

impl Cloth {
    /// The box round the outline: left, top, width, height.
    pub fn bounds(&self) -> [f32; 4] {
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for p in &self.outline {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        [lo[0], lo[1], (hi[0] - lo[0]).max(1.0), (hi[1] - lo[1]).max(1.0)]
    }

    fn path(&self) -> String {
        let mut d = String::from("M");
        for p in &self.outline {
            let _ = write!(d, "{:.2} {:.2} ", p[0], p[1]);
        }
        d.push('Z');
        d
    }
}

/// How strong the felt itself lies.
const FELT: f32 = 0.85;
/// The suits, and the lettering's outline.
const SUITS_ALPHA: f32 = 0.13;
const NAME_ALPHA: f32 = 0.2 * 0.62;
const DARK: [f32; 3] = [2.0, 5.0, 20.0];
const LIGHT: [f32; 3] = [150.0, 186.0, 255.0];
const INK: &str = "#96baff";

/// The deck's four suits, in boxes of 24.
const SUITS: [&str; 4] = [
    "M12 2V22M3.3 7L20.7 17M3.3 17L20.7 7M9 3.5L12 6.5L15 3.5M9 20.5L12 17.5L15 20.5",
    "M2 12Q9 4 16 12L22 7V17L16 12Q9 20 2 12Z",
    "M15 3Q5 5 5 13Q6 21 14 21.5Q19 21 20.5 17Q12 18 11.5 11Q11.5 6 15 3Z",
    "M12 2.5L14.8 9L21.8 9.6L16.5 14.2L18.1 21L12 17.4L5.9 21L7.5 14.2L2.2 9.6L9.2 9Z",
];

struct Random(u64);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0 * 48271 % 2_147_483_647;
        self.0 as f32 / 2_147_483_647.0
    }
}

/// An elliptical glow round (`x`, `y`): its stops as (offset, rgb, alpha).
#[allow(clippy::too_many_arguments)]
fn glow(defs: &mut String, body: &mut String, n: &mut u32, x: f32, y: f32, rx: f32, ry: f32, stops: &[(f32, [f32; 3], f32)]) {
    *n += 1;
    let _ = write!(defs, r#"<radialGradient id="g{n}">"#);
    for &(at, c, a) in stops {
        let _ = write!(defs, r#"<stop offset="{at}" stop-color="rgb({},{},{})" stop-opacity="{a}"/>"#, c[0], c[1], c[2]);
    }
    defs.push_str("</radialGradient>");
    let _ = write!(body, r#"<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="url(#g{n})"/>"#);
}

/// The unevenness, the lamp and the dark edges.
fn ground(c: &Cloth) -> String {
    let (mut defs, mut body, mut n) = (String::new(), String::new(), 0);
    let high = c.bottom - c.top;
    let mut r = Random(9);
    for i in 0..26 {
        let s = (90.0 + r.next() * 170.0) * c.q;
        let (color, a) = if i % 2 == 1 { (LIGHT, 0.035 * FELT) } else { (DARK, 0.12 * FELT) };
        let x = c.cx + (r.next() - 0.5) * 2.0 * c.half;
        let y = c.top + r.next() * high;
        glow(&mut defs, &mut body, &mut n, x, y, s, s * 0.7, &[(0.0, color, a), (1.0, color, 0.0)]);
    }
    let lamp = [(0.0, [110.0, 160.0, 255.0], 0.17 * FELT), (0.45, [90.0, 135.0, 245.0], 0.08 * FELT), (1.0, [90.0, 135.0, 245.0], 0.0)];
    glow(&mut defs, &mut body, &mut n, c.cx, c.top + high * 0.4, c.half * 0.8, high * 0.62, &lamp);
    // Dark from just over half way out, to the corners and past them.
    let edge = (0.4 * FELT).min(0.6);
    let (ex, ey) = (c.half * 1.25, high * 0.95);
    let (mx, my) = (c.cx, c.top + high * 0.45);
    n += 1;
    let _ = write!(
        defs,
        r##"<radialGradient id="g{n}" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate({mx} {my}) scale({ex} {ey})"><stop offset="0.55" stop-color="#020514" stop-opacity="0"/><stop offset="1" stop-color="#020514" stop-opacity="{edge}"/></radialGradient>"##
    );
    let [x, y, w, h] = c.bounds();
    let _ = write!(body, r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="url(#g{n})"/>"#);
    format!("<defs>{defs}</defs>{body}")
}

/// The rim's shadow on the cloth.
fn sunk(c: &Cloth) -> String {
    let d = c.path();
    [(34.0, 0.05), (22.0, 0.07), (12.0, 0.1), (5.0, 0.14)]
        .iter()
        .map(|&(w, a)| format!(r##"<path d="{d}" fill="none" stroke="#020514" stroke-opacity="{}" stroke-width="{}"/>"##, a * FELT, w * c.q))
        .collect()
}

/// The suits, each in its own curved window.
fn suits(c: &Cloth) -> String {
    let q = c.q;
    let (w, h) = (56.0 * q, 62.0 * q);
    let pane = |x: f32, y: f32, s: f32| {
        let (pw, ph) = (w * s, h * s);
        format!(
            "M{x} {}C{} {} {} {} {} {y}C{} {} {} {} {x} {}C{} {} {} {} {} {y}C{} {} {} {} {x} {}Z",
            y - ph,
            x + pw * 0.16, y - ph * 0.5, x + pw * 0.84, y - ph * 0.5, x + pw,
            x + pw * 0.84, y + ph * 0.5, x + pw * 0.16, y + ph * 0.5, y + ph,
            x - pw * 0.16, y + ph * 0.5, x - pw * 0.84, y + ph * 0.5, x - pw,
            x - pw * 0.84, y - ph * 0.5, x - pw * 0.16, y - ph * 0.5, y - ph,
        )
    };
    let nx = (c.half / w).ceil() as i32 + 1;
    let up = ((c.focus - c.top) / h).ceil() as i32 + 2;
    let down = ((c.bottom - c.focus) / h).ceil() as i32 + 2;
    let mut body = format!(r#"<g fill="none" stroke="{INK}" stroke-linecap="round" stroke-linejoin="round">"#);
    for j in -up..=down {
        for i in -nx..=nx {
            if (i + j).rem_euclid(2) != 0 {
                continue;
            }
            let (x, y) = (c.cx + i as f32 * w, c.focus + j as f32 * h);
            let n = ((i + j) / 2 + j * 2).rem_euclid(4) as usize;
            let _ = write!(body, r#"<path d="{}" stroke-width="{}" opacity=".8"/>"#, pane(x, y, 1.0), 1.5 * q);
            if j.rem_euclid(2) == 1 {
                let _ = write!(body, r#"<path d="{}" stroke="none" fill="{INK}" opacity=".17"/>"#, pane(x, y, 0.84));
            } else {
                let _ = write!(body, r#"<path d="{}" stroke-width="{q}" opacity=".5"/>"#, pane(x, y, 0.84));
            }
            let _ = write!(body, r#"<circle cx="{x}" cy="{}" r="{}" stroke="none" fill="{INK}"/>"#, y - h, 3.4 * q);
            let k = 1.32 * q;
            let fill = if n == 0 { String::new() } else { format!(r#" fill="{INK}" fill-opacity=".45""#) };
            let _ = write!(body, r#"<path transform="translate({} {}) scale({k})" d="{}" stroke-width="1.8"{fill}/>"#, x - 12.0 * k, y - 12.0 * k, SUITS[n]);
        }
    }
    body.push_str("</g>");
    body
}

/// "Banada", centred by its ink, filled or as the line round it.
fn name(c: &Cloth, outline: bool) -> String {
    let size = 330.0 * c.q;
    let text = |x: f32, y: f32, paint: &str| format!(r#"<text x="{x}" y="{y}" font-family="Yellowtail" font-size="{size}" {paint}>Banada</text>"#);
    let probe = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="4000" height="2000">{}</svg>"#, text(1000.0, 1000.0, ""));
    let Some(ink) = sprite::ink_box(&probe) else { return String::new() };
    let x = 1000.0 + c.cx - (ink[0] + ink[2]) / 2.0;
    let y = 1000.0 + c.focus - 190.0 * c.q - (ink[1] + ink[3]) / 2.0;
    let paint = if outline {
        format!(r#"fill="none" stroke="{INK}" stroke-width="{}" stroke-linejoin="round""#, 4.0 * c.q)
    } else {
        format!(r#"fill="{INK}""#)
    };
    text(x, y, &paint)
}

/// The cloth of twill threads and loose fibres: a square tile of `n` pixels,
/// each how far up (+) or down (-) it stands.
fn weave(thread: usize) -> (usize, Vec<f32>) {
    let n = thread * (560.0 / thread as f32).round() as usize;
    let mut r = Random(77);
    let t = thread as f32;
    let mut v = vec![0.0_f32; n * n];
    for y in 0..n {
        for x in 0..n {
            let over = ((x + y) as f32 / t * std::f32::consts::PI).sin();
            let across = ((x as f32 - y as f32) / t * std::f32::consts::FRAC_PI_2).sin();
            v[y * n + x] = over * 0.34 + across * 0.16 + (r.next() - 0.5) * 0.75;
        }
    }
    // Fibres lie every way, a few threads long.
    let wrap = n as f32;
    for _ in 0..n * n / (thread * thread * 9) {
        let (mut x, mut y, mut a) = (r.next() * wrap, r.next() * wrap, r.next() * std::f32::consts::TAU);
        let up = if r.next() < 0.5 { 0.55 } else { -0.5 };
        for _ in 0..thread * 4 {
            v[(y as usize % n) * n + x as usize % n] += up;
            a += (r.next() - 0.5) * 0.3;
            x = (x + a.cos() + wrap) % wrap;
            y = (y + a.sin() + wrap) % wrap;
        }
    }
    (n, v)
}

/// One premultiplied pixel of `color` at `a` laid over `dst`.
fn over(dst: &mut [u8], color: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let a = a.min(1.0);
    for i in 0..3 {
        dst[i] = (color[i] * a + f32::from(dst[i]) * (1.0 - a)).round().min(255.0) as u8;
    }
    dst[3] = (255.0 * a + f32::from(dst[3]) * (1.0 - a)).round().min(255.0) as u8;
}

/// The whole surface at `size` pixels over the cloth's `bounds`:
/// premultiplied RGBA, row by row, clear outside the outline.
pub fn paint(c: &Cloth, size: [u32; 2]) -> Option<Vec<u8>> {
    let view = c.bounds();
    let layer = |body: &str| sprite::render(view, body, size);
    let (w, h) = (size[0] as usize, size[1] as usize);
    // Pixels a unit.
    let px = size[0] as f32 / view[2];
    let mask = layer(&format!(r##"<path d="{}" fill="#fff"/>"##, c.path()))?;
    let mut out = layer(&ground(c))?;

    let thread = (1.7 * px).round().max(2.0) as usize;
    let (n, tile) = weave(thread);
    for y in 0..h {
        for x in 0..w {
            let v = tile[(y % n) * n + x % n];
            let (color, a) = if v > 0.0 { (LIGHT, (v * 30.0).min(255.0)) } else { (DARK, (-v * 62.0).min(255.0)) };
            over(&mut out[(y * w + x) * 4..][..4], color, a / 255.0 * (0.62 * FELT));
        }
    }
    let rim = layer(&sunk(c))?;
    for (dst, src) in out.as_chunks_mut::<4>().0.iter_mut().zip(rim.as_chunks::<4>().0) {
        over(dst, DARK, f32::from(src[3]) / 255.0);
    }

    let filled = layer(&name(c, false))?;
    // The suits are calmer in the middle, clear of the letters, and woven.
    let mut woven: Vec<f32> = layer(&suits(c))?.as_chunks::<4>().0.iter().map(|p| f32::from(p[3]) / 255.0).collect();
    let (mx, my) = (c.cx, c.focus - 90.0 * c.q);
    let thread = (1.6 * px).round().max(2.0) as usize;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let dx = (view[0] + x as f32 / px - mx) / (520.0 * c.q);
            let dy = (view[1] + y as f32 / px - my) / (330.0 * c.q);
            let far = (dx * dx + dy * dy).sqrt();
            let calm = match () {
                _ if far < 0.55 => 0.6 - 0.15 * far / 0.55,
                _ if far < 1.0 => 0.45 * (1.0 - far) / 0.45,
                _ => 0.0,
            };
            let cleared = 0.7 * f32::from(filled[i * 4 + 3]) / 255.0;
            let gap = if (x + y) % (2 * thread) < thread { 0.38 } else { 0.0 };
            woven[i] *= (1.0 - calm) * (1.0 - cleared) * (1.0 - gap);
        }
    }
    let line: Vec<f32> = layer(&name(c, true))?.as_chunks::<4>().0.iter().zip(filled.as_chunks::<4>().0).map(|(s, f)| f32::from(s[3]) / 255.0 * (1.0 - f32::from(f[3]) / 255.0)).collect();
    // Each light line has a dark copy a pixel above it: it looks sewn in.
    let shift = (px * c.q).round().max(1.0) as usize;
    let sewn = |out: &mut [u8], alphas: &[f32], under: f32, light: f32| {
        for y in 0..h {
            for x in 0..w {
                let dst = &mut out[(y * w + x) * 4..][..4];
                if let Some(a) = alphas.get((y + shift) * w + x) {
                    over(dst, DARK, a * under);
                }
                over(dst, LIGHT, alphas[y * w + x] * light);
            }
        }
    };
    sewn(&mut out, &woven, (SUITS_ALPHA * 2.4).min(1.0), SUITS_ALPHA);
    sewn(&mut out, &line, (NAME_ALPHA * 2.0).min(1.0), NAME_ALPHA);

    for (dst, m) in out.as_chunks_mut::<4>().0.iter_mut().zip(mask.as_chunks::<4>().0) {
        let a = u16::from(m[3]);
        dst.iter_mut().for_each(|v| *v = ((u16::from(*v) * a + 127) / 255) as u8);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn felt_lies_inside_the_outline_only() {
        let outline = vec![[100.0, 100.0], [700.0, 100.0], [700.0, 500.0], [100.0, 500.0]];
        let mut c = Cloth { outline, cx: 400.0, top: 100.0, bottom: 500.0, half: 300.0, q: 0.7, focus: 400.0 };
        assert_eq!(c.bounds(), [100.0, 100.0, 600.0, 400.0]);
        // A corner cut off.
        c.outline = vec![[100.0, 200.0], [200.0, 100.0], [700.0, 100.0], [700.0, 500.0], [100.0, 500.0]];
        let out = paint(&c, [600, 400]).unwrap();
        assert_eq!(out.len(), 600 * 400 * 4);
        assert_eq!(out[3], 0);
        assert!(out[(200 * 600 + 300) * 4 + 3] > 0);
        // The lettering's line is somewhere over the middle.
        assert!(!name(&c, true).is_empty());
    }
}
