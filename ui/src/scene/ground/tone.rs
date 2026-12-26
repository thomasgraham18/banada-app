//! The scenery's colours at an hour and in a theme. All of it is painted as it
//! is by night; the other hours turn those colours, and a theme turns them
//! once more.

use eframe::egui::Color32;

use super::blocks::{mix, Paint, Rgb};
use crate::{
    scene::{alive::Daytime, palette},
    tokens::Theme,
};

pub fn rgb(hex: u32) -> Rgb {
    [hex >> 16, hex >> 8, hex].map(|v| (v & 255) as f32 / 255.0)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tone {
    pub hour: Daytime,
    theme: Theme,
}

impl Tone {
    /// A light theme is daytime, whatever the clock says.
    pub fn new(theme: Theme, hour: Daytime) -> Tone {
        Tone { hour: if theme.look().light { Daytime::Day } else { hour }, theme }
    }

    pub fn at(self, hour: Daytime) -> Tone {
        Tone { hour, ..self }
    }

    pub fn light(self) -> bool {
        self.theme.look().light
    }

    /// The theme's own turn of a colour that is right for the hour already.
    pub fn themed(self, c: Rgb) -> Rgb {
        let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        let mut c = palette::turned(self.theme, Color32::from_rgb(r, g, b));
        if self.theme == Theme::Hearth {
            // Cyan would come out grey: it is turned once more.
            let cyan = f32::from(g.min(b).saturating_sub(r)) / 100.0;
            c = c.lerp_to_gamma(palette::turned(self.theme, c), cyan.min(1.0));
        }
        [c.r(), c.g(), c.b()].map(|v| f32::from(v) / 255.0)
    }

    /// Light `k` falls on `c`: it never gets darker.
    fn lit(self, c: Rgb, k: Rgb) -> Rgb {
        self.themed(std::array::from_fn(|i| 1.0 - (1.0 - c[i].min(1.0)) * (1.0 - k[i])))
    }

    /// Snow and ice at this hour, painted by night.
    pub fn side(self, c: Rgb) -> Rgb {
        self.lit(c, palette::daylight(self.hour, self.light()))
    }

    /// Rock, trees and crystals: they keep more of their colour.
    fn deep(self, c: Rgb) -> Rgb {
        self.lit(c, match self.hour {
            Daytime::Night => [0.0; 3],
            Daytime::Dawn => [0.2, 0.12, 0.17],
            Daytime::Day if self.light() => [0.44, 0.58, 0.68],
            Daytime::Day => [0.16, 0.28, 0.34],
            Daytime::Dusk => [0.14, 0.04, 0.06],
        })
    }

    pub fn line(self, c: Rgb) -> Rgb {
        self.themed(match self.hour {
            Daytime::Night => c,
            Daytime::Dawn => mix(c, rgb(0xffd8d0), 0.3),
            Daytime::Day if self.light() => mix(c.map(|v| v * 0.62), rgb(0x7fa8d4), 0.5),
            Daytime::Day => mix(c, rgb(0xf4fbff), 0.45),
            Daytime::Dusk => mix(c, rgb(0xffb890), 0.3),
        })
    }

    fn painted(self, p: Paint, side: impl Fn(Rgb) -> Rgb) -> Paint {
        // By day a thing's own light hardly shows, and shade is softer.
        let (glow, shade) = match self.hour {
            Daytime::Day if self.light() => (0.0, 0.6),
            Daytime::Day => (0.3, 0.35),
            _ => (1.0, 0.0),
        };
        let soft = |v: f32| v + (1.0 - v) * shade;
        Paint { line: self.line(p.line), base: side(p.base), top: side(p.top), glow: p.glow * glow, front: soft(p.front), side: soft(p.side), ..p }
    }

    pub fn paint(self, p: Paint) -> Paint {
        self.painted(p, |c| self.side(c))
    }

    pub fn grown(self, p: Paint) -> Paint {
        self.painted(p, |c| self.deep(c))
    }
}
