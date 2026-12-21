//! The admin tool's look: Banada's shared "Line Igloo" design from
//! `banada-ui` (colours, fonts, buttons, links; see `reference/DESIGN.md`),
//! so the editor and the app look like one product. Only the widgets this editor alone needs
//! live here, built from the same tokens.

use banada_ui as kit;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Rect, Shape, Stroke};

pub use kit::{human_size, link, plural, primary_button, MUTED, TEXT};

/// Admin's own look: violet lines on black. Screens here use these constants,
/// never `kit::CYAN` or `kit::BG`, which are the Banada app's colours.
pub const ACCENT: Color32 = kit::BLACK.accent;
pub const BG: Color32 = kit::BLACK.ground;
pub const LINE: Color32 = kit::BLACK.line;

/// Body text in rows and descriptions.
pub const DESC: Color32 = kit::TEXT_BODY;
/// Lines between table rows.
pub const ROW_LINE: Color32 = kit::BLACK.line_soft;
pub const SEL_BG: Color32 = kit::BLACK.selected;
pub const HOVER_BG: Color32 = kit::BLACK.hover;
pub const GREEN: Color32 = kit::OK;
pub const AMBER: Color32 = kit::WARN;
pub const RED: Color32 = kit::ERROR;


/// UI text.
pub fn regular(size: f32) -> FontId {
    kit::text(size)
}

/// Semibold UI text: titles, selected rows.
pub fn bold(size: f32) -> FontId {
    kit::text_strong(size)
}

/// Paths and file names in trees (also has the ▸ ▾ arrows).
pub fn mono(size: f32) -> FontId {
    kit::mono(size)
}

pub fn mono_bold(size: f32) -> FontId {
    kit::mono_bold(size)
}

/// Banada's fonts and dark style, plus the editor's taller controls.
pub fn setup(ctx: &egui::Context) {
    kit::set_theme(kit::Theme::Dark);
    kit::setup(ctx);
    ctx.all_styles_mut(|style| {
        style.spacing.interact_size.y = 36.0;
        style.text_styles.insert(egui::TextStyle::Body, kit::text(13.0));
        style.text_styles.insert(egui::TextStyle::Button, kit::text(13.0));
    });
}

// ---------------------------------------------------------------- Widgets ---

/// A quiet outlined button.
pub fn outline_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    kit::secondary_button(ui, text, enabled)
}

// Form fields: shared with the Server panel, so they live in `banada-ui`.
pub use kit::form::{dropdown, field_label, text_field, text_field_hint};

/// A dashed rectangle outline (used for "new game" and the drop zone).
pub fn dashed_rect(painter: &Painter, rect: Rect, color: Color32) {
    let points = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    painter.extend(Shape::dashed_line(&points, Stroke::new(1.0, color), 4.0, 4.0));
}

/// The logo ("Banada" in the neon script) with an "Admin" tag, at the top
/// of the sidebar and the setup screen.
pub fn brand(ui: &mut egui::Ui, size: f32) {
    ui.horizontal(|ui| {
        kit::logo(ui, size);
        kit::badge(ui, "Admin", kit::Tone::Accent);
    });
}

/// Draw text at a point with the painter (used by hand-drawn tables and trees).
pub fn paint_text(
    painter: &Painter,
    pos: egui::Pos2,
    align: Align2,
    text: impl ToString,
    font: FontId,
    color: Color32,
) {
    painter.text(pos, align, text.to_string(), font, color);
}

#[cfg(test)]
mod tests {
    /// Admin is black and violet; the Banada app's own ground, lines and
    /// cyan would look out of place on it. `kit::NAME` for one of those in a
    /// screen here should be this file's `BG`, `LINE`, `ACCENT`, ...
    #[test]
    fn screens_use_the_admin_look() {
        const APP_ONLY: [&str; 13] = [
            "GROUND", "BG", "NAV_BG", "FIELD_BG", "SURFACE", "SURFACE_HOVER", "SELECTED_BG", "LINE", "LINE_SOFT",
            "TRACK", "CYAN", "ACCENT", "ACCENT_HOVER",
        ];
        let mut folders = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let source = std::fs::read_to_string(&path).unwrap();
                for (n, line) in source.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
                    for after in line.split("kit::").skip(1) {
                        let name = after.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or("");
                        assert!(!APP_ONLY.contains(&name), "{}:{}: kit::{name}", path.display(), n + 1);
                    }
                }
            }
        }
    }
}
