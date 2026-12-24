//! What makes the village feel alive: depth as the pointer moves, snow that
//! falls and settles, sparks by a fire, and the sky of the hour and the
//! weather. A page keeps one `Alive`, asks it for the frame's `Frame` and
//! hands that to its `Backdrop` and `Stage`. `Frame::default()` is the village
//! standing still, under tonight's clear sky.

mod depth;
mod sky;
pub(super) mod snow;
pub(super) mod sparks;

use eframe::egui::{Pos2, Vec2};

pub use depth::Depth;
pub use snow::{Dust, Dusting};
pub(super) use sky::{grade, moved};
pub use sky::{Air, Daytime, Light, Weather};

use super::layout::Layout;

/// Seconds of snowfall until the roofs are full, and of dry weather until
/// they are bare again.
const FILLS: f32 = 600.0;
const CLEARS: f32 = 180.0;
/// What is already lying when the village is first seen in a snowfall.
const LYING: f32 = 0.35;
/// How fast the view follows the pointer, a share of the way a second.
const FOLLOWS: f32 = 4.0;

/// One frame of it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Frame {
    pub depth: Depth,
    pub air: Air,
    /// Seconds, for what falls and flies; `None`: nothing does.
    pub time: Option<f64>,
    /// How much snow lies on roofs and hats, 0 to 1.
    pub lying: f32,
    /// The view is still on its way to the pointer.
    pub settling: bool,
}

impl Frame {
    /// Something in it moves by itself, so another frame is wanted.
    pub fn moving(&self) -> bool {
        self.time.is_some()
    }
}

/// What a page keeps between frames.
#[derive(Default)]
pub struct Alive {
    /// Where the view is, -1 to 1 each way from the middle.
    view: Vec2,
    lying: Option<f32>,
    last: Option<f64>,
}

impl Alive {
    /// The next frame. `time`: seconds, `None` while things are to stand
    /// still. `pointer`: where it is, `None` when it is away (the view then
    /// stays where it was).
    pub fn frame(&mut self, layout: &Layout, air: Air, time: Option<f64>, pointer: Option<Pos2>) -> Frame {
        let Some(now) = time else {
            self.last = None;
            return Frame { air, lying: self.lying.unwrap_or(0.0), ..Frame::default() };
        };
        // A page left and come back to has had weather meanwhile.
        let passed = self.last.map_or(0.0, |last| (now - last).max(0.0)) as f32;
        self.last = Some(now);

        let lying = self.lying.get_or_insert(if air.weather.snows() { LYING } else { 0.0 });
        let rate = if air.weather.snows() { 1.0 / FILLS } else { -1.0 / CLEARS };
        *lying = (*lying + rate * passed).clamp(0.0, 1.0);
        let lying = *lying;

        let toward = pointer.map(|p| {
            let half = layout.scene.size() / 2.0;
            let from = p - layout.scene.center();
            Vec2::new((from.x / half.x).clamp(-1.0, 1.0), (from.y / half.y).clamp(-1.0, 1.0))
        });
        let mut settling = false;
        if let Some(toward) = toward {
            let step = (FOLLOWS * passed.clamp(1.0 / 240.0, 0.1)).min(1.0);
            self.view += (toward - self.view) * step;
            // Near enough is there: still when the pointer is still.
            if (toward - self.view).length() < 0.004 {
                self.view = toward;
            } else {
                settling = true;
            }
        }
        Frame { depth: Depth::new(layout, self.view), air, time, lying, settling }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2, Rect};

    fn layout() -> Layout {
        Layout::new(Rect::from_min_size(pos2(0.0, 0.0), vec2(1660.0, 1044.0)), 5)
    }

    #[test]
    fn near_things_move_more_and_it_comes_to_rest() {
        let (mut alive, layout) = (Alive::default(), layout());
        let pointer = Some(layout.scene.right_center());
        let mut frame = Frame::default();
        for i in 0..400 {
            frame = alive.frame(&layout, Air::default(), Some(f64::from(i) / 60.0), pointer);
        }
        assert!(!frame.settling);
        let (sky, far, near) = (frame.depth.at(0.0).x, frame.depth.at(450.0).x, frame.depth.at(1044.0).x);
        assert!(sky > 0.0 && far < 0.0 && near < far, "{sky} {far} {near}");
        assert!(near.abs() <= depth::MOST, "gentle: {near}");
        let again = alive.frame(&layout, Air::default(), Some(10.0), None);
        assert_eq!(again.depth, frame.depth, "it stays when the pointer leaves");
    }

    #[test]
    fn snow_settles_slowly_and_clears() {
        let (mut alive, layout) = (Alive::default(), layout());
        let snow = Air { weather: Weather::Snow, ..Air::default() };
        let dry = Air { weather: Weather::Rain, ..Air::default() };
        let first = alive.frame(&layout, snow, Some(0.0), None).lying;
        assert_eq!(first, LYING);
        let minute = alive.frame(&layout, snow, Some(60.0), None).lying;
        assert!(minute > first && minute < 0.5);
        assert_eq!(alive.frame(&layout, dry, Some(600.0), None).lying, 0.0);
    }

    #[test]
    fn standing_still_there_is_no_depth() {
        let frame = Alive::default().frame(&layout(), Air::default(), None, Some(pos2(0.0, 0.0)));
        assert_eq!(frame.depth, Depth::default());
        assert!(!frame.moving());
    }
}
