//! The village's still ground as a picture: sky, far country, land and what is
//! dug into it, all of blocks. There are three of them (`views`), which the
//! owner changes for everybody. Nothing here moves; `backdrop` makes it a
//! picture once for a size, an hour and a village, and keeps it.
//!
//! Where the land, the hills and the paths are is one plan for all three
//! (`plan`), drawn flat in a colour for each kind and read tile by tile.

pub(super) mod aurora;
mod blocks;
mod dice;
mod land;
mod tone;
mod views;
mod walkways;

use banada_core::village::Scenery;
use eframe::egui::{pos2, Rect, Vec2};

use super::{
    alive::Daytime,
    layout::{Group, Layout},
};
use crate::{sprite, tokens::Theme};
use tone::Tone;

/// How far the village has come: its paths widen with it, and its square.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Growth {
    #[default]
    Start,
    Half,
    Full,
}

impl Growth {
    /// The paths' width, as a share of the trodden ones.
    fn tread(self) -> f32 {
        match self {
            Growth::Start => 0.62,
            Growth::Half => 0.85,
            Growth::Full => 1.0,
        }
    }

    /// The square's half width.
    fn square(self) -> f32 {
        match self {
            Growth::Start => 170.0,
            Growth::Half => 270.0,
            Growth::Full => 330.0,
        }
    }
}

/// What of the village is in the ground itself.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Built {
    pub growth: Growth,
    /// The frozen pond under the rink and the fishing hole.
    pub pond: bool,
    /// The crescent moon is bought: the sky is lit around it.
    pub moon: bool,
    /// The harbour is begun, so a path leads down to it.
    pub harbour_path: bool,
}

/// The part of the picture that is painted, in map units: it begins left of 0
/// where the country goes on beside the scene.
pub(super) fn view(layout: &Layout) -> Rect {
    Rect::from_min_size(pos2(-layout.beside_units(), 0.0), layout.ground().size() / layout.scale)
}

/// What of the layout the scenery goes by, in map units.
struct Place {
    left: f64,
    wide: f64,
    high: f64,
    /// The scene's own width, without what goes on beside it, and its middle.
    across: f64,
    middle: f64,
    /// How much sky was added.
    lift: f64,
    /// The land's far edge.
    rim: f64,
    village: f64,
    shore: [f64; 2],
    /// The friends' igloos and buddies: nothing grows in front of them.
    homes: Vec<Rect>,
}

impl Place {
    fn new(layout: &Layout) -> Place {
        let view = view(layout);
        let shore = layout.offset(Group::Shore);
        let across = f64::from(layout.map.x);
        Place {
            left: view.left().into(),
            wide: view.width().into(),
            high: view.height().into(),
            across,
            middle: across / 2.0,
            lift: layout.lift.into(),
            rim: 505.0 + f64::from(shore.y),
            village: layout.offset(Group::Village).x.into(),
            shore: [shore.x.into(), shore.y.into()],
            homes: layout.plots.iter().map(|plot| plot.room(layout)).collect(),
        }
    }
}

/// The ground, `size` pixels: RGBA, row by row.
pub(super) fn picture(layout: &Layout, built: Built, scenery: Scenery, theme: Theme, hour: Daytime, size: [u32; 2]) -> Option<Vec<u8>> {
    let place = Place::new(layout);
    let view = view(layout);
    let rgba = sprite::render([view.left(), view.top(), view.width(), view.height()], &plan(layout, built), size)?;
    let size = size.map(|v| v as usize);
    let plan = land::Plan { rgba, size, left: place.left, unit: size[0] as f64 / place.wide };
    let scene = views::scene(scenery, &place, &plan, Tone::new(theme, hour));
    Some(blocks::draw(&scene, place.left, place.wide, size))
}

/// Where the land, the friends' hills, your own bank, the paths and the pond
/// are: an SVG over `view`, black where there is only water (or sky).
fn plan(layout: &Layout, built: Built) -> String {
    const LAND: &str = "#f00";
    const BANK: &str = "#0f0";
    const PATH: &str = "#00f";
    const POND: &str = "#fff";
    let (village, shore) = (layout.offset(Group::Village), layout.offset(Group::Shore));
    let low = layout.map.y.max(view(layout).height()) + 200.0;
    let left = -layout.beside_units() - 10.0;
    let mut out = format!(r#"<rect x="{left}" width="{}" height="{low}"/>"#, layout.map.x + 20.0 - left);
    let main = format!("M-4000 505L-20 505C300 470 700 520 1000 500C1300 480 1600 470 1900 478C2100 482 2300 480 2400 488C2560 500 2700 560 2720 640C2740 720 2660 760 2670 830C2680 900 2800 930 2810 1010C2820 1080 2900 1110 2920 1190C2940 1290 3120 1320 3460 1330L4700 1345V{low}H-4000Z");
    // The lighthouse's.
    let rock = "M2925 632C2960 596 3060 580 3150 584C3260 588 3330 612 3335 640C3330 668 3220 684 3110 680C3010 678 2935 662 2925 632Z";
    group(&mut out, shore, &format!(r#"<path d="{main}{rock}" fill="{LAND}" stroke="{LAND}" stroke-width="4"/>"#));
    let mut bank = |offset: Vec2, d: &str| group(&mut out, offset, &format!(r#"<path d="{d}" fill="{BANK}"/>"#));
    // The friends' hills rise as they move in: the first plot is on the right
    // one, the second on the left, the fifth on the low one.
    let friends = layout.plots.len();
    if friends > 1 {
        bank(village, "M1010 700C1040 600 1120 560 1290 556C1420 552 1440 520 1560 512C1690 506 1720 560 1700 600C1680 650 1520 650 1440 670C1370 690 1360 735 1250 745C1120 752 1020 740 1010 700Z");
    }
    if friends > 0 {
        bank(village, "M1890 610C1890 540 1990 510 2110 512C2260 516 2300 560 2400 590C2540 620 2650 660 2645 720C2640 790 2520 800 2420 790C2320 780 2300 720 2220 690C2100 660 1890 680 1890 610Z");
    }
    bank(
        layout.offset(Group::Yard),
        "M-1300 900L-90 880C120 800 300 790 480 800C700 812 960 850 1080 930C1190 1000 1290 1080 1290 1170C1290 1250 1330 1330 1180 1460V2200H-1300Z",
    );
    if friends > 4 {
        bank(village, "M2290 1130C2300 1040 2420 1010 2560 1012C2720 1016 2800 1060 2800 1120C2800 1190 2680 1220 2540 1220C2400 1218 2280 1200 2290 1130Z");
    }
    walkways::walkways(&mut out, layout, built, PATH, POND);
    out
}

/// What `inner` draws, moved by `offset`.
fn group(out: &mut String, offset: Vec2, inner: &str) {
    out.push_str(&format!(r#"<g transform="translate({} {})">{inner}</g>"#, offset.x, offset.y));
}

#[cfg(test)]
mod tests {
    use eframe::egui::vec2;

    use super::*;

    const ALL: Built = Built { growth: Growth::Full, pond: true, moon: true, harbour_path: true };
    const HOURS: [Daytime; 4] = [Daytime::Night, Daytime::Dawn, Daytime::Day, Daytime::Dusk];

    fn mean(rgba: &[u8]) -> f32 {
        let sum: u64 = rgba.as_chunks::<4>().0.iter().map(|p| p[..3].iter().map(|v| u64::from(*v)).sum::<u64>()).sum();
        sum as f32 / (rgba.len() / 4 * 3) as f32
    }

    #[test]
    fn every_scenery_draws_at_every_hour_and_in_every_theme() {
        let layout = Layout::new(Rect::from_min_size(pos2(0.0, 0.0), vec2(1660.0, 1044.0)), 16).going_on(240.0);
        for scenery in Scenery::ALL {
            for theme in Theme::ALL {
                for hour in HOURS {
                    let rgba = picture(&layout, ALL, scenery, theme, hour, [166, 104]).unwrap();
                    let light = mean(&rgba);
                    let case = format!("{scenery:?} {theme:?} {hour:?}: {light}");
                    assert_eq!(rgba.len(), 166 * 104 * 4, "{case}");
                    assert!(if theme.look().light { light > 150.0 } else if hour == Daytime::Night { light < 90.0 } else { light < 200.0 }, "{case}");
                }
            }
        }
    }

    /// How long the biggest picture takes:
    /// `cargo test --release -p banada-ui ground_speed -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn ground_speed() {
        let layout = Layout::new(Rect::from_min_size(pos2(0.0, 0.0), vec2(3440.0, 1440.0)), 16);
        for scenery in Scenery::ALL {
            let began = std::time::Instant::now();
            assert!(picture(&layout, ALL, scenery, Theme::Igloo, Daytime::Night, [3440, 1440]).is_some());
            println!("{scenery:?} {:?}", began.elapsed());
        }
    }
}
