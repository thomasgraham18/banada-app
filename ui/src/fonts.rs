//! Fonts, all embedded in the exe so every PC looks the same ("Line Igloo",
//! see `reference/DESIGN.md`):
//! - DM Sans (SIL OFL, `assets/fonts/DMSans-OFL.txt`) for body text and names.
//!   Google ships it as a variable font; these are static cuts of it at
//!   weights 400, 500 and 700 (egui can't pick a weight from a variable font).
//! - DM Mono (SIL OFL, `assets/fonts/DMMono-OFL.txt`) for everything
//!   functional: labels, navigation, tags, buttons, versions, paths.
//! - Yellowtail (Apache 2.0, `assets/fonts/Yellowtail-LICENSE.txt`), a neon
//!   script, for the logo and page titles only.
//!
//! egui's bundled fonts stay behind them for symbols they don't have.

use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};

const TEXT_MEDIUM: &str = "text-medium";
const TEXT_STRONG: &str = "text-strong";
const MONO_BOLD: &str = "mono-bold";
const SCRIPT: &str = "script";

/// DM Sans regular: body text.
pub fn text(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// DM Sans medium (500): names in lists, row titles.
pub fn text_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(TEXT_MEDIUM.into()))
}

/// DM Sans bold (700): the few strong words (a version in the changelog,
/// a card's title).
pub fn text_strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(TEXT_STRONG.into()))
}

/// DM Mono: labels, navigation, tags, versions, paths, logs.
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// DM Mono medium: button labels and selected labels.
pub fn mono_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MONO_BOLD.into()))
}

/// Yellowtail: the logo and page titles. Nothing else.
pub fn script(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SCRIPT.into()))
}

pub(crate) fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, data: FontData| {
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
    };
    add(&mut fonts, "dm-sans", FontData::from_static(include_bytes!("../assets/fonts/DMSans-Regular.ttf")));
    add(&mut fonts, "dm-sans-medium", FontData::from_static(include_bytes!("../assets/fonts/DMSans-Medium.ttf")));
    add(&mut fonts, "dm-sans-bold", FontData::from_static(include_bytes!("../assets/fonts/DMSans-Bold.ttf")));
    add(&mut fonts, "dm-mono", FontData::from_static(include_bytes!("../assets/fonts/DMMono-Regular.ttf")));
    add(&mut fonts, "dm-mono-medium", FontData::from_static(include_bytes!("../assets/fonts/DMMono-Medium.ttf")));
    add(&mut fonts, "yellowtail", FontData::from_static(include_bytes!("../assets/fonts/Yellowtail-Regular.ttf")));

    // egui's own fonts stay at the back of every stack as fallbacks for
    // symbols ours don't have (arrows, ✓, ▸).
    let sans_fallbacks = fonts.families[&FontFamily::Proportional].clone();
    let stack = |first: &str, fallbacks: &[String]| {
        let mut stack = vec![first.to_owned()];
        stack.extend(fallbacks.iter().cloned());
        stack
    };
    fonts.families.insert(FontFamily::Proportional, stack("dm-sans", &sans_fallbacks));
    fonts.families.insert(FontFamily::Name(TEXT_MEDIUM.into()), stack("dm-sans-medium", &sans_fallbacks));
    fonts.families.insert(FontFamily::Name(TEXT_STRONG.into()), stack("dm-sans-bold", &sans_fallbacks));
    fonts.families.insert(FontFamily::Name(SCRIPT.into()), stack("yellowtail", &sans_fallbacks));

    let mono_fallbacks = fonts.families[&FontFamily::Monospace].clone();
    fonts.families.insert(FontFamily::Monospace, stack("dm-mono", &mono_fallbacks));
    fonts.families.insert(FontFamily::Name(MONO_BOLD.into()), stack("dm-mono-medium", &mono_fallbacks));

    ctx.set_fonts(fonts);
}
