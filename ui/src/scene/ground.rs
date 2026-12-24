//! The village's still ground as SVG: sky, mountains, sea, land and what is
//! trodden into it. Nothing here moves; `backdrop` turns it into a picture
//! once for a size and keeps it.

mod land;
mod sky;
mod walkways;

use eframe::egui::{pos2, vec2, Color32, Rect, Vec2};

use super::{layout::Layout, palette::Palette};
use crate::sprite::hex;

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
    /// The crescent moon is bought.
    pub moon: bool,
    /// The harbour is begun, so a path leads down to it.
    pub harbour_path: bool,
}

/// The part of the picture that is painted, in map units: it begins left of 0
/// where the country goes on beside the scene.
pub(super) fn view(layout: &Layout) -> Rect {
    Rect::from_min_size(pos2(-layout.beside_units(), 0.0), layout.ground().size() / layout.scale)
}

/// As an SVG's `viewBox`.
pub(super) fn view_box(view: Rect) -> [f32; 4] {
    [view.left(), view.top(), view.width(), view.height()]
}

/// The sky's height in map units, without what is added to it.
pub(super) const SKY: f32 = 560.0;

/// The ground, as the body of an SVG over `view`.
pub(super) fn body(layout: &Layout, built: Built, palette: &Palette) -> String {
    let mut out = String::new();
    sky::sky(&mut out, layout, built, palette);
    land::country(&mut out, layout, palette);
    walkways::walkways(&mut out, layout, built, palette);
    out
}

/// The aurora alone, as the body of an SVG over `aurora_view`: it is soft, so
/// it is made small and can be dimmed.
pub(super) fn aurora(palette: &Palette) -> String {
    sky::aurora(palette)
}

pub(super) fn aurora_view(layout: &Layout) -> Vec2 {
    vec2(layout.map.x, SKY)
}

/// A colour and how opaque, as two SVG attributes' values.
fn stop(offset: f32, color: Color32, opacity: f32) -> String {
    format!(r#"<stop offset="{offset}" stop-color="{}" stop-opacity="{opacity}"/>"#, hex(color))
}

/// A top-to-bottom gradient from `y0` to `y1` in the shape's own units.
fn fall(id: &str, y0: f32, y1: f32, stops: &[(f32, Color32)]) -> String {
    let stops: String = stops.iter().map(|&(at, c)| stop(at, c, 1.0)).collect();
    format!(r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="0" y1="{y0}" x2="0" y2="{y1}">{stops}</linearGradient>"#)
}

/// What `inner` draws, moved by `offset`.
fn group(out: &mut String, offset: Vec2, inner: &str) {
    out.push_str(&format!(r#"<g transform="translate({} {})">{inner}</g>"#, offset.x, offset.y));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{sprite, tokens::Theme};

    #[test]
    fn the_ground_draws_in_every_theme() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1660.0, 1044.0));
        let built = Built { growth: Growth::Full, pond: true, moon: true, harbour_path: true };
        for theme in Theme::ALL {
            let layout = Layout::new(area, 16).going_on(240.0);
            let palette = Palette::of(theme);
            assert!(sprite::render(view_box(view(&layout)), &body(&layout, built, &palette), [166, 104]).is_some(), "{theme:?}");
            let [w, h] = aurora_view(&layout).into();
            assert!(sprite::render([0.0, 0.0, w, h], &aurora(&palette), [166, 28]).is_some(), "{theme:?}");
        }
    }

    /// How long the biggest picture takes:
    /// `cargo test --release -p banada-ui ground_speed -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn ground_speed() {
        let layout = Layout::new(Rect::from_min_size(pos2(0.0, 0.0), vec2(3440.0, 1440.0)), 16);
        let built = Built { growth: Growth::Full, pond: true, moon: true, harbour_path: true };
        let palette = Palette::of(Theme::Igloo);
        let began = std::time::Instant::now();
        assert!(sprite::render(view_box(view(&layout)), &body(&layout, built, &palette), [3440, 1440]).is_some());
        let ground = began.elapsed();
        let [w, h] = aurora_view(&layout).into();
        let small = [(w * 0.2) as u32, (h * 0.2) as u32];
        assert!(sprite::render([0.0, 0.0, w, h], &aurora(&palette), small).is_some());
        println!("ground {ground:?}, aurora {:?}", began.elapsed() - ground);
    }
}
