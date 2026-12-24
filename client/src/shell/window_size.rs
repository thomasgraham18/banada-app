//! How big the window opens: as the player left it, or, the first time, big
//! enough for the buddy's pages to show whole where the screen allows.

use eframe::egui::{self, pos2, vec2, Vec2, ViewportCommand};

use crate::services::settings::SettingsStore;

/// The size asked for where the screen has room for it.
const WANTED: Vec2 = vec2(1600.0, 960.0);
/// The same as `with_min_inner_size` in `main`.
const LEAST: Vec2 = vec2(960.0, 660.0);
/// Left free around a window that opens for the first time: the taskbar,
/// mostly.
const MARGIN: Vec2 = vec2(64.0, 72.0);
/// A size is written down once it has stayed this long, in seconds.
const SETTLED: f64 = 1.0;

#[derive(Default)]
pub struct WindowSize {
    placed: bool,
    /// A new size, and since when.
    pending: Option<(Vec2, f64)>,
}

/// The first window on a screen of `monitor`.
fn first(monitor: Vec2) -> Vec2 {
    (monitor - MARGIN).min(WANTED).max(LEAST)
}

impl WindowSize {
    /// Every frame the window can be seen. Sizes are kept as at 100 % zoom.
    pub fn update(&mut self, ctx: &egui::Context, settings: &mut SettingsStore) {
        // A picture's word asks for a size of its own.
        if cfg!(debug_assertions) && std::env::var_os("BANADA_BUDDY_PREVIEW").is_some() {
            return;
        }
        let zoom = ctx.zoom_factor();
        let (view, now) = ctx.input(|i| (i.viewport().clone(), i.time));
        if view.minimized == Some(true) {
            return;
        }
        if !self.placed {
            let Some(monitor) = view.monitor_size.map(|m| m * zoom) else {
                return;
            };
            self.placed = true;
            let size = settings.get().window.map_or_else(
                || first(monitor),
                |(w, h)| vec2(w, h).max(LEAST).min(monitor),
            );
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size / zoom));
            // Where Windows put it, it may now hang off the screen.
            if let Some(at) = view
                .outer_rect
                .map(|r| pos2(r.min.x * zoom, r.min.y * zoom))
            {
                let on_main = at.x >= 0.0 && at.y >= 0.0 && at.x < monitor.x && at.y < monitor.y;
                if on_main
                    && (at.x + size.x > monitor.x || at.y + size.y > monitor.y - MARGIN.y / 2.0)
                {
                    let to = ((monitor - size - vec2(0.0, MARGIN.y / 2.0)) / 2.0).max(Vec2::ZERO);
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(
                        to.x / zoom,
                        to.y / zoom,
                    )));
                }
            }
            if settings.get().window_maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
            return;
        }
        let maximized = view.maximized == Some(true);
        let Some(size) = view.inner_rect.map(|r| (r.size() * zoom).round()) else {
            return;
        };
        // A change of the player's own: what is on screen at the first look
        // after placing is only what was asked for.
        let pending = *self.pending.get_or_insert((size, -SETTLED));
        if pending.0 != size {
            self.pending = Some((size, now));
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(SETTLED + 0.1));
            return;
        }
        if pending.1 < 0.0 || now - pending.1 < SETTLED {
            return;
        }
        let kept = if maximized {
            settings.get().window
        } else {
            Some((size.x, size.y))
        };
        if (kept, maximized) != (settings.get().window, settings.get().window_maximized) {
            settings.update(|s| (s.window, s.window_maximized) = (kept, maximized));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_window_fits_the_screen() {
        assert_eq!(first(vec2(3440.0, 1440.0)), WANTED);
        assert_eq!(first(vec2(1536.0, 864.0)), vec2(1472.0, 792.0));
        assert_eq!(first(vec2(1024.0, 600.0)), LEAST);
    }
}
