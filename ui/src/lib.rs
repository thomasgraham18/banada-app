//! Banada's look, "Line Igloo": design tokens (colours, spacing), fonts,
//! and the small widgets every screen shares (outline cards, buttons, tags,
//! progress lines, navigation), plus the window's own title bar. The spec is
//! `reference/DESIGN.md`; keep the two in step.
//!
//! Screens should use these instead of picking their own colours or sizes,
//! so every feature looks like part of one app.

pub mod buddy;
mod buddy_art;
pub mod fonts;
pub mod form;
pub mod format;
pub mod paint;
pub mod sprite;
pub mod tokens;
pub mod widgets;
pub mod window;

pub use fonts::{mono, mono_bold, script, text, text_medium, text_strong};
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
            (Heading, script(40.0)),
            (Body, text(14.0)),
            (Button, mono(13.0)),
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
        v.code_bg_color = FIELD_BG;
        v.override_text_color = Some(TEXT);
        v.hyperlink_color = CYAN;
        v.selection.bg_fill = CYAN.gamma_multiply(0.25);
        v.selection.stroke = Stroke::new(1.0, CYAN);
        v.text_cursor.stroke = Stroke::new(2.0, CYAN);
        // Menus and pop-ups: an outline, and a dark shadow only to lift
        // them off the page (no coloured glow).
        v.window_stroke = Stroke::new(1.0, CYAN.gamma_multiply(0.45));
        v.window_shadow = Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(160),
        };
        v.popup_shadow = Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(150),
        };
        // egui's own widgets (text fields, check boxes, drop-downs): cyan
        // outlines on the ground. `bg_fill` is also the scroll bar's handle
        // and the inside of check boxes and radio buttons.
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        v.widgets.noninteractive.bg_fill = TRACK;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_BODY);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, CYAN.gamma_multiply(0.40));
        v.widgets.inactive.bg_fill = TRACK;
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.hovered.bg_fill = CYAN.gamma_multiply(0.45);
        v.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, CYAN);
        v.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT);
        v.widgets.active.bg_fill = CYAN;
        v.widgets.active.weak_bg_fill = SELECTED_BG;
        v.widgets.active.bg_stroke = Stroke::new(1.0, CYAN);
        v.widgets.active.fg_stroke = Stroke::new(1.5, ON_ACCENT);
        v.widgets.open.weak_bg_fill = SELECTED_BG;
        v.widgets.open.bg_stroke = Stroke::new(1.0, CYAN);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = 0.into();
            w.expansion = 0.0;
        }
        v.window_corner_radius = 0.into();
        v.menu_corner_radius = 0.into();
    });
}

/// The Banada icon (256 x 256 RGBA) for the window and taskbar.
pub fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../../assets/icon/banada-256.rgba").to_vec(),
        width: 256,
        height: 256,
    }
}
