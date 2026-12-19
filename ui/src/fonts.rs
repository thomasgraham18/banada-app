//! Fonts, all embedded in the exe so every PC looks the same. UI text uses
//! Inter 4.1 (SIL OFL, see `assets/fonts/Inter-OFL.txt`); JetBrains Mono
//! (SIL OFL, see `assets/fonts/OFL.txt`) is for versions, paths, sizes and
//! logs. egui's bundled fonts stay behind them for missing symbols.

use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};

const TEXT_STRONG: &str = "text-strong";
const MONO_BOLD: &str = "mono-bold";

/// Sans-serif UI text.
pub fn text(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Sans-serif semibold: headings, card titles, button labels.
pub fn text_strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(TEXT_STRONG.into()))
}

/// Monospace: versions, paths, sizes, logs.
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn mono_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MONO_BOLD.into()))
}

pub(crate) fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, data: FontData| {
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
    };
    add(
        &mut fonts,
        "inter",
        FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf")),
    );
    add(
        &mut fonts,
        "inter-semibold",
        FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
    );
    add(
        &mut fonts,
        "jbm",
        FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf")),
    );
    add(
        &mut fonts,
        "jbm-bold",
        FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf")),
    );

    // egui's own fonts stay at the back of every stack as fallbacks for
    // symbols our fonts don't have.
    let fallbacks = fonts.families[&FontFamily::Proportional].clone();
    let mut text_stack = vec!["inter".to_owned()];
    let mut strong_stack = vec!["inter-semibold".to_owned()];
    text_stack.extend(fallbacks.iter().cloned());
    strong_stack.extend(fallbacks.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, text_stack);
    fonts.families.insert(FontFamily::Name(TEXT_STRONG.into()), strong_stack);

    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "jbm".into());
    let mut mono_bold_stack = vec!["jbm-bold".to_owned()];
    mono_bold_stack.extend(fonts.families[&FontFamily::Monospace].iter().cloned());
    fonts.families.insert(FontFamily::Name(MONO_BOLD.into()), mono_bold_stack);

    ctx.set_fonts(fonts);
}
