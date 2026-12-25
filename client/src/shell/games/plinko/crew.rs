//! Mr. Walrus in his arch and the friends on the rim: what they are doing.

use banada_core::buddy::{Buddy, Glow, Species, Temper};
use banada_ui::{self as kit, buddy::Dressed, igloo_art, sprite};

use super::{brush::Brush, layout::Layout};

/// Who is on the rim.
const FRIENDS: [(Species, Glow, Glow); 3] = [(Species::Hare, Glow::Amber, Glow::Violet), (Species::Fox, Glow::Amber, Glow::Mint), (Species::Griffin, Glow::Cyan, Glow::Amber)];

/// Seconds a move of his takes.
fn long_of(clip: &str) -> f64 {
    if clip == "nod" { 2.3 } else { 1.5 }
}

#[derive(Default)]
pub struct Crew {
    /// The walrus's move and since when; `None`: he stands.
    walrus: Option<(&'static str, f64)>,
    /// Each friend's hop: from when.
    happy: [Option<f64>; 3],
    cheer: f64,
}

impl Crew {
    /// "nod" or "pleased", if he is doing nothing else.
    pub fn walrus(&mut self, clip: &'static str, now: f64) {
        if self.walrus.is_none_or(|(on, at)| now - at >= long_of(on)) {
            self.walrus = Some((clip, now));
        }
    }

    fn hop(&mut self, i: usize, from: f64) {
        if self.happy[i].is_none_or(|at| from - at >= 1.2) {
            self.happy[i] = Some(from);
        }
    }

    /// All three, one after the other.
    pub fn all_happy(&mut self, now: f64) {
        (0..3).for_each(|i| self.hop(i, now + i as f64 * 0.07));
    }

    /// The friends on the rim can't sit still while the room is wild.
    pub fn wild(&mut self, wild: f32, now: f64, roll: (f32, f32)) {
        if wild > 0.7 && now > self.cheer {
            self.cheer = now + 1.6 + f64::from(roll.0) * 1.6;
            self.hop((roll.1 * 3.0) as usize % 3, now);
        }
    }

    pub fn paint(&self, brush: &Brush, wild: f32, now: f64, moves: bool) {
        let lay: &Layout = &brush.lay;
        let (cx, top) = (lay.cx, lay.top);
        // Clipped to his arch.
        let arch = brush.rect(cx - 158.0, top - 166.0, 316.0, 166.0);
        let mut painter = brush.painter.with_clip_rect(brush.painter.clip_rect().intersect(arch));
        painter.multiply_opacity(1.0 - 0.35 * wild);
        let (clip, t) = match self.walrus {
            Some((clip, at)) if now - at < long_of(clip) => (clip, now - at),
            _ => ("idle", now),
        };
        let foot = brush.at(cx + 4.0, top + 26.0);
        igloo_art::paint_walrus_move(&painter, foot, brush.len(6.9), 0.0, if moves { clip } else { "idle" }, if moves { t } else { 0.0 }, moves);
        let out = if lay.wide { [-440.0, -300.0, 456.0] } else { [-452.0, -300.0, 456.0] };
        let size = if lay.wide { 98.0 } else { 88.0 };
        let mut painter = brush.painter.clone();
        painter.multiply_opacity(1.0 - 0.7 * wild);
        for (i, ((species, glow, accent), dx)) in FRIENDS.into_iter().zip(out).enumerate() {
            let friend = Dressed::plain(Buddy { species, glow, accent, temper: Temper::ALL[0], aura: None });
            let play = match self.happy[i].filter(|at| now >= *at) {
                Some(at) if now - at < 1.2 => (sprite::Play::Happy, now - at),
                _ => (sprite::Play::Idle, now + i as f64 * 1.3),
            };
            let pose = sprite::Pose { play: moves.then_some(play), ..Default::default() };
            let foot = brush.at(cx + dx, top + 5.0);
            kit::buddy::paint_buddy(&painter, &friend, foot, brush.len(size), pose);
        }
    }
}
