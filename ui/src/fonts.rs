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

/// The embedded faces, also for the SVG renderer (`sprite`), which must never
/// use the PC's own fonts.
pub(crate) const SANS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/DMSans-Regular.ttf"),
    include_bytes!("../assets/fonts/DMSans-Medium.ttf"),
    include_bytes!("../assets/fonts/DMSans-Bold.ttf"),
];
pub(crate) const MONO: [&[u8]; 2] =
    [include_bytes!("../assets/fonts/DMMono-Regular.ttf"), include_bytes!("../assets/fonts/DMMono-Medium.ttf")];
pub(crate) const YELLOWTAIL: &[u8] = include_bytes!("../assets/fonts/Yellowtail-Regular.ttf");

const EMOJI: &str = "pc-emoji";

/// Segoe UI Emoji, if this PC has it.
fn emoji_font() -> Option<Vec<u8>> {
    let windows = std::env::var_os("WINDIR")?;
    std::fs::read(std::path::Path::new(&windows).join("Fonts").join("seguiemj.ttf")).ok()
}

pub(crate) fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, data: FontData| {
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
    };
    add(&mut fonts, "dm-sans", FontData::from_static(SANS[0]));
    add(&mut fonts, "dm-sans-medium", FontData::from_static(SANS[1]));
    add(&mut fonts, "dm-sans-bold", FontData::from_static(SANS[2]));
    add(&mut fonts, "dm-mono", FontData::from_static(MONO[0]));
    add(&mut fonts, "dm-mono-medium", FontData::from_static(MONO[1]));
    add(&mut fonts, "yellowtail", FontData::from_static(YELLOWTAIL));

    // Colour emoji, from the PC (Windows has them; egui's own set is small and
    // shows the rest as empty boxes). Names and Discord text are full of them.
    let emoji = emoji_font();
    if let Some(data) = emoji {
        add(&mut fonts, EMOJI, FontData::from_owned(data));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(family).or_default().insert(0, EMOJI.to_owned());
        }
    }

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
