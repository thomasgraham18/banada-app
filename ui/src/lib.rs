//! Banada's look, "Line Igloo": design tokens (colours, spacing), fonts,
//! and the small widgets every screen shares (outline cards, buttons, tags,
//! progress lines, navigation), plus the window's own title bar. The spec is
//! `reference/DESIGN.md`; keep the two in step.
//!
//! Screens should use these instead of picking their own colours or sizes,
//! so every feature looks like part of one app.

pub mod aura;
pub mod backdrop;
pub mod badge;
pub mod blocks;
pub mod brick_art;
pub mod burner;
pub mod camos;
pub mod boxed;
pub mod buddy;
pub mod buddy3d;
pub mod chess_art;
pub mod chip_sets;
pub mod crate_art;
pub mod cursor;
pub mod dance;
pub mod decks;
pub mod emote;
mod drawn;
pub mod feel;
pub mod felt;
pub mod finish;
pub mod fire;
pub mod fit;
pub mod fonts;
pub mod form;
pub mod format;
pub mod gpu;
pub mod guide;
pub mod igloo_art;
pub mod island;
pub mod keycap;
mod item;
pub mod ice;
pub mod lit;
pub mod living;
pub mod look;
pub mod model;
pub mod model_files;
pub mod motion;
pub mod neon;
pub mod paint;
pub mod panes;
pub mod pieces;
pub mod notch;
pub mod portrait;
pub mod quiz_art;
pub mod real;
pub mod roll;
pub mod scene;
pub mod sealed;
pub mod signature;
pub mod smooth;
pub mod sound_desk;
pub mod sprite;
pub mod sticker;
pub mod tag_frame;
pub mod tip;
pub mod tokens;
pub mod wares;
pub mod whiteout_art;
pub mod walrus;
pub mod widgets;
pub mod window;
pub mod zoom;

pub use fonts::{mono, mono_bold, script, text, text_medium, text_strong};
pub use format::{human_size, plural, round_size};
pub use item::Item;
pub use paint::Icon;
pub use tokens::*;
pub use feel::bounce;
pub use widgets::*;
pub use zoom::Zoom;

use eframe::egui::{self, style::ScrollStyle, Color32, Shadow, Stroke, Vec2};

/// Install the fonts and the style. Call once at startup.
pub fn setup(ctx: &egui::Context) {
    fonts::install(ctx);
    cursor::install(ctx);
    // Ctrl +, - and 0 are `zoom`'s: its sizes are kept and fit the window.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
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
    });
    apply_look(ctx);
}

/// Change the theme of a running app, from the next frame on.
pub fn switch_theme(ctx: &egui::Context, theme: Theme) {
    set_theme(theme);
    apply_look(ctx);
    ctx.request_repaint();
}

/// The current look on egui's own widgets. Only colours, so an app's own
/// sizes and fonts stay.
fn apply_look(ctx: &egui::Context) {
    let look = look();
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        v.dark_mode = !look.light;
        v.panel_fill = look.ground;
        v.window_fill = look.surface;
        v.extreme_bg_color = look.field;
        v.faint_bg_color = look.surface;
        v.code_bg_color = look.field;
        v.override_text_color = Some(crate::pal::text());
        v.hyperlink_color = look.accent;
        v.selection.bg_fill = look.accent.gamma_multiply(0.25);
        v.selection.stroke = Stroke::new(1.0, look.accent);
        v.text_cursor.stroke = Stroke::new(2.0, look.accent);
        // Menus and pop-ups: an outline, and a dark shadow only to lift
        // them off the page (no coloured glow).
        v.window_stroke = Stroke::new(1.0, look.accent.gamma_multiply(0.45));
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
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, look.line);
        v.widgets.noninteractive.bg_fill = look.track;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, crate::pal::text_body());
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, look.accent.gamma_multiply(0.40));
        // A shade under the track, or an empty check box would look ticked.
        v.widgets.inactive.bg_fill = look.ground.lerp_to_gamma(look.track, 0.45);
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, crate::pal::text());
        v.widgets.hovered.bg_fill = look.accent.gamma_multiply(0.45);
        v.widgets.hovered.weak_bg_fill = look.hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, look.accent);
        v.widgets.hovered.fg_stroke = Stroke::new(1.5, crate::pal::text());
        v.widgets.active.bg_fill = look.accent;
        v.widgets.active.weak_bg_fill = look.selected;
        v.widgets.active.bg_stroke = Stroke::new(1.0, look.accent);
        v.widgets.active.fg_stroke = Stroke::new(1.5, crate::pal::on_fill());
        v.widgets.open.weak_bg_fill = look.selected;
        v.widgets.open.bg_stroke = Stroke::new(1.0, look.accent);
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

/// The small drawing of Banada's cube for the notification area. Its sides are
/// dark, so it shows on a light taskbar too.
pub fn tray_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../../assets/icon/banada-tray-64.rgba").to_vec(),
        width: 64,
        height: 64,
    }
}

/// The Banada icon (256 x 256 RGBA) for the window and taskbar.
pub fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../../assets/icon/banada-256.rgba").to_vec(),
        width: 256,
        height: 256,
    }
}

/// A soft round shape, for `examples/campfire.rs`.
pub use scene::soft_ellipse as scene_soft_ellipse;
