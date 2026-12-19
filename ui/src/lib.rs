//! Banada's look: design tokens (colours, radii, spacing), fonts, and the
//! small widgets every screen shares (cards, buttons, badges, progress bars,
//! navigation items), plus the window's own title bar. The spec is
//! `reference/DESIGN.md`; keep the two in step.
//!
//! Screens should use these instead of picking their own colours or sizes,
//! so every feature looks like part of one app.

pub mod fonts;
pub mod format;
pub mod paint;
pub mod tokens;
pub mod widgets;
pub mod window;

pub use fonts::{mono, mono_bold, text, text_strong};
pub use format::{human_size, plural};
pub use paint::Icon;
pub use tokens::*;
pub use widgets::*;

use eframe::egui::{self, style::ScrollStyle, Color32, Shadow, Stroke, Vec2};

/// Install the fonts and the dark style. Call once at startup.
pub fn setup(ctx: &egui::Context) {
    fonts::install(ctx);
    ctx.all_styles_mut(|style| {
        use egui::TextStyle::*;
        style.text_styles = [
            (Heading, text_strong(22.0)),
            (Body, text(14.0)),
            (Button, text(14.0)),
            (Small, text(12.0)),
            (Monospace, mono(13.0)),
        ]
        .into();
        style.spacing.item_spacing = Vec2::new(space::S, 6.0);
        style.spacing.button_padding = Vec2::new(14.0, 6.0);
        // Scroll bars take their own space (rather than floating over the
        // text) and pages put their margins inside the scroll area, so the
        // bar sits at the window's right edge.
        style.spacing.scroll = ScrollStyle {
            bar_width: SCROLL_BAR_WIDTH,
            handle_min_length: 32.0,
            bar_inner_margin: 2.0,
            bar_outer_margin: 2.0,
            ..ScrollStyle::solid()
        };
        style.animation_time = 0.12;

        let v = &mut style.visuals;
        v.dark_mode = true;
        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.extreme_bg_color = FIELD_BG;
        v.faint_bg_color = SURFACE;
        v.override_text_color = Some(TEXT);
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = ACCENT.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_shadow = Shadow {
            offset: [0, 10],
            blur: 30,
            spread: 0,
            color: Color32::from_black_alpha(140),
        };
        v.popup_shadow = Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(120),
        };
        // `bg_fill` is also the scroll bar's handle and the inside of
        // checkboxes and radio buttons.
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        v.widgets.noninteractive.bg_fill = TRACK;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
        v.widgets.inactive.bg_fill = TRACK;
        v.widgets.inactive.weak_bg_fill = SURFACE;
        v.widgets.hovered.bg_fill = ACCENT.gamma_multiply(0.55);
        v.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
        v.widgets.active.bg_fill = ACCENT;
        v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
        v.widgets.active.fg_stroke = Stroke::new(1.5, ON_ACCENT);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = radius::BUTTON.into();
        }
        v.window_corner_radius = radius::CARD.into();
        v.menu_corner_radius = radius::BUTTON.into();
    });
}
