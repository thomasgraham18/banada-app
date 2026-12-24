//! Where everything stands, from the window's size alone: one scale as in the
//! drawing, so the buddy is large and nothing scrolls but the tab's own pane.
//! A small window has the card at the left, full height, and the friends
//! along the top of the tabs.

use eframe::egui::{pos2, vec2, Rect, Vec2};

/// The drawing's page at a scale of 1.
const DRAWN: Vec2 = Vec2::new(1684.0, 1046.0);
/// Below this much of it, the small arrangement.
const SMALL_BELOW: f32 = 0.66;
/// The least room, in units, the full arrangement needs (less when zoomed in).
const FULL_NEEDS: Vec2 = Vec2::new(1300.0, 820.0);

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// Points to a unit.
    pub k: f32,
    pub small: bool,
    /// An ultrawide: wider columns and tiles.
    pub wide: bool,
    /// The places and the purse.
    pub bar: Rect,
    pub people: Rect,
    pub card: Rect,
    /// The tabs and, under them, their pane.
    pub tabs: Rect,
    /// Under the bar, all of it: the other places.
    pub body: Rect,
}

/// `area`: the page in points; `usual`: its size without Admin's zoom;
/// `boost`: how much Admin draws everything bigger on its own, on a big screen
/// (`kit::neon::boost`), which the scale here already does.
pub fn frame(area: Rect, usual: Vec2, boost: f32) -> Frame {
    let z = (usual.y / DRAWN.y).min(usual.x / DRAWN.x);
    let full_k = z.clamp(0.7, 1.36) / boost;
    let small = z < SMALL_BELOW || area.width() / full_k < FULL_NEEDS.x || area.height() / full_k < FULL_NEEDS.y;
    let k = if small { (area.width() / 760.0).min(area.height() / 540.0).clamp(0.78, 1.0) } else { full_k };
    let u = |units: f32| units * k;
    let wide = !small && area.width() / k > 2100.0;
    let (top, side) = if small { (14.0, 20.0) } else { (20.0, 32.0) };
    let bar = Rect::from_min_size(area.min + vec2(u(side), u(top)), vec2(area.width() - u(2.0 * side), u(if small { 50.0 } else { 56.0 })));
    let gap = if small { 12.0 } else { 20.0 };
    let foot = area.bottom() - u(if small { 16.0 } else { 24.0 });
    let body = Rect::from_min_max(pos2(bar.left(), bar.bottom() + u(gap)), pos2(bar.right(), foot));
    let (people, card, tabs) = if small {
        let card = Rect::from_min_size(body.min, vec2(u(300.0), body.height()));
        let x = card.right() + u(20.0);
        let people = Rect::from_min_max(pos2(x, body.top()), pos2(body.right(), body.top() + u(62.0)));
        let tabs = Rect::from_min_max(pos2(x, people.bottom() + u(12.0)), body.max);
        (people, card, tabs)
    } else {
        let (first, second, between) = if wide { (340.0, 580.0, 44.0) } else { (250.0, 470.0, 30.0) };
        let people = Rect::from_min_size(body.min, vec2(u(first), body.height()));
        let card = Rect::from_min_size(pos2(people.right() + u(between), body.top()), vec2(u(second), body.height()));
        let tabs = Rect::from_min_max(pos2(card.right() + u(between), body.top()), body.max);
        (people, card, tabs)
    };
    Frame { k, small, wide, bar, people, card, tabs, body }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page inside a window: without the sidebar, the title bar and the
    /// status bar.
    fn page(w: f32, h: f32, zoom: f32) -> (Rect, Frame) {
        let boost = banada_ui::neon::boost(w);
        let zoom = zoom * boost;
        let area = Rect::from_min_size(pos2(208.0, 34.0), vec2(w, h) / zoom - vec2(208.0, 66.0));
        (area, frame(area, vec2(w, h) - vec2(208.0, 66.0), boost))
    }

    #[test]
    fn nothing_is_off_the_page_or_over_another() {
        let windows = [
            (960.0, 600.0), (960.0, 660.0), (1024.0, 700.0), (1200.0, 609.0), (1280.0, 720.0), (1280.0, 800.0), (1366.0, 768.0),
            (1440.0, 900.0), (1500.0, 850.0), (1600.0, 900.0), (1920.0, 1080.0), (1920.0, 1200.0), (2560.0, 1080.0), (2560.0, 1440.0),
            (3440.0, 1440.0), (3840.0, 2160.0),
        ];
        for (w, h) in windows {
            for zoom in [0.8, 1.0, 1.25, 1.5] {
                let (area, f) = page(w, h, zoom);
                if area.width() < 700.0 || area.height() < 450.0 {
                    continue;
                }
                let parts = [f.bar, f.people, f.card, f.tabs];
                for (i, a) in parts.iter().enumerate() {
                    assert!(area.expand(0.5).contains_rect(*a), "{w}x{h} at {zoom}: part {i} off the page: {a:?}");
                    for (j, b) in parts.iter().enumerate().skip(i + 1) {
                        assert!(!a.shrink(0.5).intersects(*b), "{w}x{h} at {zoom}: {i} over {j}");
                    }
                }
                // Room enough for what stands in them.
                assert!(f.card.height() / f.k >= 440.0, "{w}x{h} at {zoom}: card {}", f.card.height() / f.k);
                assert!(f.tabs.width() / f.k >= 340.0, "{w}x{h} at {zoom}: tabs {}", f.tabs.width() / f.k);
            }
        }
    }

    #[test]
    fn the_arrangement_follows_the_drawing() {
        assert!(!page(1920.0, 1080.0, 1.0).1.small && !page(1920.0, 1080.0, 1.0).1.wide);
        // An ultrawide, where Admin already draws bigger: not twice.
        let f = page(3440.0, 1440.0, 1.0).1;
        assert!(f.wide && !f.small && (f.k * banada_ui::neon::boost(3440.0) - 1.31).abs() < 0.02);
        for (w, h) in [(960.0, 660.0), (960.0, 600.0), (1280.0, 800.0)] {
            assert!(page(w, h, 1.0).1.small, "{w}x{h}");
        }
        // The buddy is large: the card takes the page's full height.
        let f = page(1920.0, 1080.0, 1.0).1;
        assert_eq!(f.card.height(), f.body.height());
        // Zoomed in, things are bigger on the screen or the small arrangement
        // takes over.
        assert!(page(1920.0, 1080.0, 1.5).1.small);
    }
}
