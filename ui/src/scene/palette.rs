//! Every colour of the village's ground, sky and water, per theme. Igloo is the
//! approved drawing; Dark shares it, Hearth and Aurora turn it, and Daylight
//! is the same place by day.

use eframe::egui::Color32;

use banada_core::village::Scenery;

use super::alive::Daytime;
use crate::tokens::{theme, Theme};

/// The colours that are the same by night and by day.
pub mod ink {
    use eframe::egui::Color32;

    pub const WARM: Color32 = Color32::from_rgb(0xff, 0x9f, 0x4d);
    pub const FIRE: Color32 = Color32::from_rgb(0xff, 0x7a, 0x35);
    pub const GOLD: Color32 = Color32::from_rgb(0xff, 0xb4, 0x50);
    pub const AMBER_LINE: Color32 = Color32::from_rgb(0xff, 0xcf, 0x6b);
    pub const WIRE: Color32 = Color32::from_rgb(0x0a, 0x12, 0x38);
    pub const WIRE_SHINE: Color32 = Color32::from_rgb(0x7d, 0x8f, 0xd6);
    pub const LAMPS: [Color32; 5] = [
        AMBER_LINE,
        Color32::from_rgb(0x7e, 0xee, 0xff),
        Color32::from_rgb(0xff, 0x9d, 0x7a),
        Color32::from_rgb(0x5f, 0xf0, 0xc0),
        Color32::from_rgb(0xc4, 0xad, 0xff),
    ];
}

macro_rules! palette {
    ($($name:ident: $night:literal, $day:literal;)+) => {
        #[derive(Clone, Copy, PartialEq, Debug)]
        pub struct Palette {
            $(pub $name: Color32),+
        }

        const NIGHT: Palette = Palette { $($name: rgb($night)),+ };
        const DAY: Palette = Palette { $($name: rgb($day)),+ };

        impl Palette {
            fn map(&self, turn: impl Fn(Color32) -> Color32) -> Palette {
                Palette { $($name: turn(self.$name)),+ }
            }
        }
    };
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

palette! {
    sky_mid: 0x0b1540, 0xbcdcf6;
    aurora_mint: 0x3affc0, 0x8fe8d0;
    aurora_mint_foot: 0x9affea, 0xc8f4e8;
    aurora_violet: 0x8d6bff, 0xb9a8ee;
    aurora_violet_foot: 0x7eeeff, 0xc4ecf6;
    mountain: 0x142458, 0x8fb0d8;
    sea_top: 0x1b3b86, 0x84bce4;
    sea_mid: 0x0f2560, 0x5a9bd0;
    wave_glint: 0x7eeeff, 0xffffff;
    snow_near: 0x2a4692, 0xf4f9ff;
    snow_far: 0x111d4e, 0xd3e5f7;
    lake: 0x2c4b98, 0xcfe4f8;
    path_edge: 0x0d1a4c, 0x9fbde0;
    lip_edge: 0xa9defc, 0x9dbfe2;
    stakes_hole: 0x0c1848, 0x9db9dc;
    stakes_rim: 0x8fd0fa, 0xffffff;
    stakes_snow: 0x294a94, 0xd8e8f8;
    stakes_lit: 0x4a78cb, 0xfff1d8;
    cord: 0x8fdcff, 0x3f8fc0;
    shade: 0x050b2c, 0x45628c;
    vignette: 0x040817, 0x7f9cc4;
    flake: 0xe8f7ff, 0xffffff;
}

/// How much a colour is worth to the eye, 0 to 255.
fn light(c: Color32) -> f32 {
    0.3 * f32::from(c.r()) + 0.4 * f32::from(c.g()) + 0.3 * f32::from(c.b())
}

/// Espresso night and lamp-lit, mauve snow.
fn hearth(c: Color32) -> Color32 {
    let l = light(c);
    let warm = |v: f32| v.min(255.0) as u8;
    c.lerp_to_gamma(Color32::from_rgb(warm(l * 1.25), warm(l * 0.98), warm(l * 0.9)), 0.72)
}

/// The blue turned towards spruce green.
fn spruce(c: Color32) -> Color32 {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(f32::from);
    let turned = |v: f32| v.min(255.0) as u8;
    Color32::from_rgb(turned(r * 0.7), turned(g * 0.55 + b * 0.45), turned(b * 0.7 + g * 0.08))
}

/// A night's colour as `theme` has it.
pub(super) fn turned(theme: Theme, c: Color32) -> Color32 {
    match theme {
        Theme::Hearth => hearth(c),
        Theme::Aurora => spruce(c),
        Theme::Igloo | Theme::Dark | Theme::Daylight => c,
    }
}

/// How much light falls on snow and water at `hour`, of each colour.
pub(super) fn daylight(hour: Daytime, light: bool) -> [f32; 3] {
    match hour {
        Daytime::Night => [0.0; 3],
        Daytime::Dawn => [0.32, 0.22, 0.28],
        Daytime::Day if light => [0.66, 0.77, 0.9],
        Daytime::Day => [0.42, 0.55, 0.66],
        Daytime::Dusk => [0.2, 0.06, 0.09],
    }
}

/// The blue of the snow turned to the scenery's.
fn within(scenery: Scenery, c: Color32) -> Color32 {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(f32::from);
    let v = |x: f32| x.min(255.0) as u8;
    match scenery {
        Scenery::Mountains => c,
        Scenery::Sunset => Color32::from_rgb(v(r * 0.6 + b * 0.38), v(g * 0.72), v(b * 0.82)),
        Scenery::Waterfall => Color32::from_rgb(v(r * 0.7), v(g * 0.7 + b * 0.22), v(b * 0.78)),
    }
}

impl Palette {
    /// The running app's: its theme's, in the scenery Home has now.
    pub fn now() -> Palette {
        let night = NIGHT.map(|c| within(super::scenery(), c));
        match theme() {
            Theme::Daylight => DAY,
            Theme::Igloo | Theme::Dark => night,
            theme => night.map(|c| turned(theme, c)),
        }
    }

    pub fn of(theme: Theme) -> Palette {
        match theme {
            Theme::Igloo | Theme::Dark => NIGHT,
            Theme::Hearth => NIGHT.map(hearth),
            Theme::Aurora => NIGHT.map(spruce),
            Theme::Daylight => DAY,
        }
    }

    /// Snow and water as light as they are at `hour` (a light theme's are).
    pub fn at(self, hour: Daytime) -> Palette {
        if theme().look().light {
            return self;
        }
        let k = daylight(hour, false);
        let lit = |c: Color32| {
            let v = |c: u8, k: f32| (255.0 - f32::from(255 - c) * (1.0 - k)) as u8;
            Color32::from_rgb(v(c.r(), k[0]), v(c.g(), k[1]), v(c.b(), k[2]))
        };
        Palette {
            snow_near: lit(self.snow_near),
            snow_far: lit(self.snow_far),
            lake: lit(self.lake),
            lip_edge: lit(self.lip_edge),
            sea_top: lit(self.sea_top),
            sea_mid: lit(self.sea_mid),
            ..self
        }
    }

    /// Open snow at depth `y` (in the village's units): darker the further off.
    pub fn snow(&self, y: f32) -> Color32 {
        self.snow_far.lerp_to_gamma(self.snow_near, ((y - 480.0) / 900.0).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daylight_is_light_and_the_nights_are_dark() {
        for theme in Theme::ALL {
            let p = Palette::of(theme);
            let day = theme == Theme::Daylight;
            for c in [p.sky_mid, p.snow_far, p.snow_near] {
                assert_eq!(light(c) > 128.0, day, "{theme:?} {c:?}");
            }
        }
    }
}
