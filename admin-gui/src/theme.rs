//! The admin tool's look: Banada's shared "Line Igloo" design from
//! `banada-ui` (colours, fonts, buttons, links; see `reference/DESIGN.md`),
//! so the editor and the app look like one product. Only the widgets this editor alone needs
//! live here, built from the same tokens.

use banada_ui as kit;
use eframe::egui::{self, Color32};

pub use kit::plural;

pub const BG: Color32 = kit::ARCTIC.ground;

/// Banada's fonts and dark style, plus the editor's taller controls.
pub fn setup(ctx: &egui::Context) {
    kit::set_theme(kit::Theme::Igloo);
    kit::setup(ctx);
    kit::neon::use_neon(ctx);
    // Right-hand sides measure themselves in a pass that isn't shown; a page
    // that then needs a scroll bar takes one more.
    ctx.options_mut(|o| o.max_passes = 3.try_into().expect("not zero"));
    ctx.all_styles_mut(|style| {
        style.spacing.interact_size.y = 36.0;
        style.text_styles.insert(egui::TextStyle::Body, kit::text(13.0));
        style.text_styles.insert(egui::TextStyle::Button, kit::text(13.0));
    });
}



/// The logo ("Banada" in the neon script) with an "Admin" tag, at the top
/// of the sidebar and the setup screen.
pub fn brand(ui: &mut egui::Ui, size: f32) {
    ui.horizontal(|ui| {
        kit::logo(ui, size);
        kit::badge(ui, "Admin", kit::Tone::Accent);
    });
}

#[cfg(test)]
mod tests {
    /// Admin's colours are set in this file: a `kit::NAME` for a ground,
    /// line or accent in a screen here should be `BG`, `LINE`, `ACCENT`, ...
    #[test]
    fn screens_take_their_colours_from_the_theme() {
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
