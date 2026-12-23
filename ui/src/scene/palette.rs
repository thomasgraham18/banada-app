//! Every colour of the village's ground, sky and water, per theme. Igloo is the
//! approved drawing; Dark shares it, Hearth and Aurora turn it, and Daylight
//! is the same place by day.

use eframe::egui::Color32;

use crate::tokens::Theme;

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
    sky_top: 0x040817, 0x8fc1ee;
    sky_mid: 0x0b1540, 0xbcdcf6;
    sky_low: 0x25408f, 0xe6f2fc;
    star: 0xcfeaff, 0xffffff;
    star_violet: 0xb79bff, 0xffffff;
    aurora_mint: 0x3affc0, 0x8fe8d0;
    aurora_mint_foot: 0x9affea, 0xc8f4e8;
    aurora_violet: 0x8d6bff, 0xb9a8ee;
    aurora_violet_foot: 0x7eeeff, 0xc4ecf6;
    moon: 0xeef8ff, 0xffffff;
    moon_edge: 0xffe9b0, 0xd5e6f7;
    moon_halo: 0xbfe6ff, 0xffffff;
    mountain: 0x142458, 0x8fb0d8;
    mountain_edge: 0x3a5cae, 0x6d93c4;
    mountain_cap: 0x3e64bd, 0xffffff;
    sea_top: 0x1b3b86, 0x84bce4;
    sea_mid: 0x0f2560, 0x5a9bd0;
    sea_low: 0x081338, 0x3f7fb8;
    sea_edge: 0x6fb9ff, 0xffffff;
    wave: 0x4d84d8, 0xd8eefc;
    wave_glint: 0x7eeeff, 0xffffff;
    floe_side: 0x5e95dc, 0x9cc4ea;
    floe_edge: 0x7eeeff, 0x6fa3cf;
    snow_near: 0x2a4692, 0xf4f9ff;
    snow_far: 0x111d4e, 0xd3e5f7;
    bank_face: 0x0a1440, 0x9dbbe0;
    bank_edge: 0x8fdcff, 0x7fa8d4;
    land_far: 0x31529f, 0xdcebfa;
    land_mid: 0x1d3278, 0xe9f3fd;
    land_near: 0x101c4d, 0xf6faff;
    cliff_high: 0x7db4ee, 0xbcd8f2;
    cliff_low: 0x3f6cbb, 0x8fb4dc;
    shore_edge: 0x9fe6ff, 0x6fa0cc;
    lake: 0x2c4b98, 0xcfe4f8;
    wood_far: 0x193a70, 0x6f9bb8;
    wood_near: 0x122c5c, 0x4f7f9c;
    wood_light: 0x4f7fc4, 0xe4f2fb;
    path_edge: 0x0d1a4c, 0x9fbde0;
    path_rim: 0x86c8f6, 0xffffff;
    path: 0x3f67b8, 0xbdd5ef;
    print: 0x2a4a94, 0x93b3da;
    print_rim: 0x83b4ee, 0xffffff;
    pond_face: 0x0c1a4d, 0x8db0d8;
    pond: 0x2a63b0, 0x9ccdee;
    pond_edge: 0x8fe9ff, 0x5f95c4;
    drift: 0x5b8ad6, 0xa9c8ea;
    drift_edge: 0xa5dcff, 0xffffff;
    sparkle: 0xd5f3ff, 0x8fb6dc;
    lip_edge: 0xa9defc, 0x9dbfe2;
    stakes_hole: 0x0c1848, 0x9db9dc;
    stakes_rim: 0x8fd0fa, 0xffffff;
    stakes_snow: 0x294a94, 0xd8e8f8;
    stakes_lit: 0x4a78cb, 0xfff1d8;
    cord: 0x8fdcff, 0x3f8fc0;
    shade: 0x050b2c, 0x45628c;
    vignette: 0x040817, 0x7f9cc4;
    near_tree: 0x12256a, 0x3f6f95;
    near_tree_light: 0x4a78c8, 0xcfe6f6;
    near_tree_edge: 0x071034, 0x2c5272;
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

impl Palette {
    pub fn of(theme: Theme) -> Palette {
        match theme {
            Theme::Igloo | Theme::Dark => NIGHT,
            Theme::Hearth => NIGHT.map(hearth).with_moon_of(NIGHT),
            Theme::Aurora => NIGHT.map(spruce).with_moon_of(NIGHT),
            Theme::Daylight => DAY,
        }
    }

    /// The moon is the same moon whatever the night's colour.
    fn with_moon_of(self, other: Palette) -> Palette {
        Palette { moon: other.moon, moon_edge: other.moon_edge, ..self }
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
            for c in [p.sky_top, p.land_mid, p.snow_near] {
                assert_eq!(light(c) > 128.0, day, "{theme:?} {c:?}");
            }
        }
    }
}
