//! The real 3D beast of each camo, drawn once by the app's own renderer, with
//! the light and the shadow round it. Drawn on a thread of its own the first
//! time, so that no page stands still for it.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    OnceLock,
};

use banada_core::buddy::{Buddy, Glow, Species, Temper};
use resvg::tiny_skia::Pixmap;

use super::{Camo, COUNT};
use crate::{buddy::Dressed, buddy3d};

/// The side of the square the beast is drawn in.
const DRAWN: u32 = 520;

pub(super) struct Beast {
    /// Cut to the pixels it fills.
    pub picture: Pixmap,
    /// The camo's light and a dark shadow round its shape, `pad` of the
    /// picture's pixels wider on every side.
    pub halo: Pixmap,
    pub pad: f32,
    /// Less colour, for the one frozen in ice.
    pub dulled: Pixmap,
}

fn species(camo: Camo) -> Option<Species> {
    Some(match camo {
        Camo::Yeti => Species::Yeti,
        Camo::Mothman => Species::Mothman,
        Camo::Minotaur => Species::Minotaur,
        Camo::Griffin => Species::Griffin,
        Camo::Cerberus => Species::Cerberus,
        Camo::Kraken => Species::Kraken,
        Camo::Megalodon => Species::Megalodon,
        Camo::FrostDragon => Species::Dragon,
        Camo::Fenrir => Species::Fenrir,
        Camo::Walrus => return None,
    })
}

/// The box a picture's pixels fill, as a picture of its own.
fn cut(from: &Pixmap) -> Option<Pixmap> {
    let wide = from.width();
    let filled = from.data().as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] > 24).fold(None, |found: Option<[u32; 4]>, (i, _)| {
        let (x, y) = (i as u32 % wide, i as u32 / wide);
        let [l, t, r, b] = found.unwrap_or([x, y, x + 1, y + 1]);
        Some([l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)])
    })?;
    let [l, t, r, b] = filled;
    let mut out = Pixmap::new(r - l, b - t)?;
    for y in 0..b - t {
        let from_at = (((t + y) * wide + l) * 4) as usize;
        let to_at = (y * (r - l) * 4) as usize;
        let row = ((r - l) * 4) as usize;
        out.data_mut()[to_at..to_at + row].copy_from_slice(&from.data()[from_at..from_at + row]);
    }
    Some(out)
}

/// One pass of a running mean, across then down.
fn blur(values: &mut [f32], wide: usize, high: usize, reach: usize) {
    let mut line = vec![0.0; wide.max(high)];
    let pass = |values: &mut [f32], line: &mut [f32], count: usize, len: usize, at: &dyn Fn(usize, usize) -> usize| {
        for n in 0..count {
            for i in 0..len {
                line[i] = values[at(n, i)];
            }
            let mut sum: f32 = line[..len.min(reach)].iter().sum();
            for i in 0..len {
                if i + reach < len {
                    sum += line[i + reach];
                }
                if i > reach {
                    sum -= line[i - reach - 1];
                }
                values[at(n, i)] = sum / (2 * reach + 1) as f32;
            }
        }
    };
    pass(values, &mut line, high, wide, &|y, x| y * wide + x);
    pass(values, &mut line, wide, high, &|x, y| y * wide + x);
}

fn halo(picture: &Pixmap, light: [f32; 3]) -> Option<(Pixmap, f32)> {
    // In units of the card the beast is about 80 wide: the glow reaches 3 of them.
    let unit = picture.width().max(picture.height()) as f32 / 90.0;
    let pad = (6.0 * unit) as usize;
    let (w, h) = (picture.width() as usize + 2 * pad, picture.height() as usize + 2 * pad);
    let drop = (2.0 * unit) as usize;
    let mut shape = vec![0.0; w * h];
    let mut shadow = vec![0.0; w * h];
    for (i, p) in picture.data().as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (i % picture.width() as usize, i / picture.width() as usize);
        let a = f32::from(p[3]) / 255.0;
        shape[(y + pad) * w + x + pad] = a;
        shadow[(y + pad + drop).min(h - 1) * w + x + pad] = a;
    }
    for _ in 0..2 {
        blur(&mut shape, w, h, (2.0 * unit) as usize);
        blur(&mut shadow, w, h, (1.2 * unit) as usize);
    }
    let mut out = Pixmap::new(w as u32, h as u32)?;
    for (i, p) in out.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let glow = (shape[i] * 1.5).min(1.0);
        let dark = shadow[i].min(1.0) * 0.8;
        let a = dark + glow * (1.0 - dark);
        let lit = glow * (1.0 - dark);
        *p = [(light[0] * lit) as u8, (light[1] * lit) as u8, (light[2] * lit) as u8, (a * 255.0) as u8];
    }
    Some((out, pad as f32))
}

fn draw(camo: Camo) -> Option<Beast> {
    let rgba = match species(camo) {
        None => buddy3d::walrus_picture(DRAWN),
        Some(species) => {
            let buddy = Buddy { species, glow: Glow::Cyan, accent: Glow::Amber, temper: Temper::Nosy, aura: None };
            buddy3d::bare_picture(&Dressed::plain(buddy), DRAWN, camo == Camo::Megalodon)
        }
    }?;
    let whole = Pixmap::from_vec(rgba, resvg::tiny_skia::IntSize::from_wh(DRAWN, DRAWN)?)?;
    let picture = cut(&whole)?;
    let c = camo.light();
    let (halo, pad) = halo(&picture, [c.0, c.1, c.2])?;
    let mut dulled = picture.clone();
    for p in dulled.data_mut().as_chunks_mut::<4>().0 {
        let grey = 0.213 * f32::from(p[0]) + 0.715 * f32::from(p[1]) + 0.072 * f32::from(p[2]);
        for v in &mut p[..3] {
            *v = (grey + (f32::from(*v) - grey) * 0.75) as u8;
        }
    }
    Some(Beast { picture, halo, pad, dulled })
}

static BEASTS: [OnceLock<Option<Beast>>; COUNT] = [const { OnceLock::new() }; COUNT];
static ASKED: [AtomicBool; COUNT] = [const { AtomicBool::new(false) }; COUNT];

/// The beast, waiting for it to be drawn.
pub(super) fn now(camo: Camo) -> Option<&'static Beast> {
    BEASTS[camo as usize].get_or_init(|| draw(camo)).as_ref()
}

/// The beast if it has been drawn; else it is set going. `false` in the second
/// place: still coming.
pub(super) fn ready(camo: Camo) -> (Option<&'static Beast>, bool) {
    if let Some(done) = BEASTS[camo as usize].get() {
        return (done.as_ref(), true);
    }
    if !ASKED[camo as usize].swap(true, Ordering::Relaxed) {
        let spawned = std::thread::Builder::new().name("camo-beast".to_owned()).spawn(move || {
            now(camo);
        });
        if spawned.is_err() {
            return (now(camo), true);
        }
    }
    (None, false)
}
