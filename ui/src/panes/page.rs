//! The page itself and its one scale. A large window has the drawing's columns,
//! each scrolling by itself; a small one (below .66 of the drawing, or zoomed
//! in) has fewer columns and the page scrolls as one.

use eframe::egui::{self, Margin, Rect, Vec2};

use super::{style::K, BACK};
use crate::{fit, neon};

/// The drawing's page at a scale of 1.
const DRAWN: Vec2 = Vec2::new(1684.0, 1046.0);
/// Below this much of it, the small arrangement.
const SMALL_BELOW: f32 = 0.66;
/// The least room, in units, the full arrangement needs (less when zoomed in).
const FULL_NEEDS: Vec2 = Vec2::new(1300.0, 820.0);
/// A small window narrower than this many units is tight.
const TIGHT_BELOW: f32 = 860.0;
/// An ultrawide, in units.
const WIDE_ABOVE: f32 = 2100.0;

/// What a piece needs to know about the page it is on.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    /// Units to points.
    pub k: K,
    pub small: bool,
    /// Small, and short of width too.
    pub tight: bool,
    /// An ultrawide.
    pub wide: bool,
    /// The page's room in points.
    pub area: Rect,
}

impl Page {
    /// `area`: the page in points; `usual`: its size without the app's zoom;
    /// `boost`: how much Admin draws everything bigger on its own on a big
    /// screen (`neon::boost`), which the scale here already does.
    pub fn new(area: Rect, usual: Vec2, boost: f32) -> Page {
        let z = (usual.y / DRAWN.y).min(usual.x / DRAWN.x);
        let full = z.clamp(0.7, 1.36) / boost;
        let small = z < SMALL_BELOW || area.width() / full < FULL_NEEDS.x || area.height() / full < FULL_NEEDS.y;
        let k = if small { (area.width() / 1000.0).clamp(0.86, 1.12) } else { full };
        let units = area.width() / k;
        Page { k: K(k), small, tight: small && units < TIGHT_BELOW, wide: !small && units > WIDE_ABOVE, area }
    }

    /// The page that fills what is left of `ui`.
    pub fn of(ui: &egui::Ui) -> Page {
        let area = ui.max_rect();
        let ctx = ui.ctx();
        let boost = neon::boost(ctx.content_rect().width() * ctx.zoom_factor());
        Page::new(area, fit::unzoomed(ctx, area.size()), boost)
    }

    /// The margins at the sides and the top, in points.
    pub fn margins(self) -> (f32, f32) {
        let (side, top) = if self.small { (20.0, 14.0) } else { (32.0, 20.0) };
        (self.k.l(side), self.k.l(top))
    }
}

/// The scale for what stands outside a page (the menu's banners, pop-ups).
pub fn window_scale(ctx: &egui::Context) -> K {
    let area = ctx.content_rect();
    let boost = neon::boost(area.width() * ctx.zoom_factor());
    let page = Page::new(area, fit::unzoomed(ctx, area.size()), boost);
    K(page.k.0.clamp(0.86, 1.12_f32.max(1.36 / boost)))
}

/// Thin scroll bars that stand in the margin, so that nothing shifts when one
/// comes.
pub(super) fn thin_bars(ui: &mut egui::Ui, k: K) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle {
        bar_width: k.l(6.0).max(4.0),
        floating_width: k.l(5.0).max(3.0),
        dormant_handle_opacity: 0.6,
        dormant_background_opacity: 0.0,
        ..egui::style::ScrollStyle::floating()
    };
    ui.visuals_mut().widgets.inactive.bg_fill = super::EDGE;
}

/// A whole page on the drawing's ground, in the rest of the window. The body
/// starts under the top margin, with no spacing of egui's own between pieces.
pub fn page<R>(ui: &mut egui::Ui, id: &str, body: impl FnOnce(&mut egui::Ui, Page) -> R) -> R {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BACK))
        .show(ui, |ui| {
            let p = Page::of(ui);
            let (side, top) = p.margins();
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let margin = Margin { left: side as i8, right: side as i8, top: top as i8, bottom: 0 };
            let inside = |ui: &mut egui::Ui| {
                egui::Frame::new()
                    .inner_margin(margin)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        body(ui, p)
                    })
                    .inner
            };
            if p.small {
                thin_bars(ui, p.k);
                egui::ScrollArea::vertical().id_salt(("page", id)).auto_shrink([false, false]).show(ui, inside).inner
            } else {
                ui.push_id(("page", id), inside).inner
            }
        })
        .inner
}

#[cfg(test)]
pub(super) mod tests {
    use eframe::egui::{pos2, vec2};

    use super::*;

    /// The page inside a window: without the menu and the title bar.
    pub(crate) fn inside(w: f32, h: f32, zoom: f32) -> Page {
        let boost = neon::boost(w);
        let zoom = zoom * boost;
        let area = Rect::from_min_size(pos2(236.0, 36.0), vec2(w, h) / zoom - vec2(236.0, 36.0));
        Page::new(area, vec2(w, h) - vec2(236.0, 36.0), boost)
    }

    #[test]
    fn the_arrangement_follows_the_drawing() {
        let p = inside(1920.0, 1080.0, 1.0);
        assert!(!p.small && !p.wide && (p.k.0 - 1.0).abs() < 0.01);
        let p = inside(960.0, 600.0, 1.0);
        assert!(p.small && p.tight && p.k.0 == 0.86);
        let p = inside(1280.0, 800.0, 1.0);
        assert!(p.small && !p.tight && (p.k.0 - 1.044).abs() < 0.01);
        // An ultrawide, where Admin already draws bigger: not twice.
        let p = inside(3440.0, 1440.0, 1.0);
        assert!(p.wide && !p.small && (p.k.0 * neon::boost(3440.0) - 1.34).abs() < 0.02);
        assert!(!inside(2560.0, 1440.0, 1.0).small);
        // Zoomed in, the small arrangement takes over.
        assert!(inside(1920.0, 1080.0, 1.5).small);
    }

    /// Text is never made too small to read, and every size the brief names has
    /// a scale within the drawing's bounds.
    #[test]
    fn the_scale_stays_readable() {
        for (w, h) in [(960.0, 600.0), (1280.0, 800.0), (1920.0, 1080.0), (2560.0, 1440.0), (3440.0, 1440.0)] {
            for zoom in [0.8, 1.0, 1.25, 1.5] {
                let p = inside(w, h, zoom);
                let on_screen = p.k.0 * zoom * neon::boost(w);
                assert!((0.68..=2.25).contains(&on_screen), "{w}x{h} at {zoom}: {on_screen}");
                assert!(p.k.size(10.5) >= fit::LEAST_TEXT);
                assert!(!(p.small && p.wide) && (p.small || !p.tight));
            }
        }
    }
}
