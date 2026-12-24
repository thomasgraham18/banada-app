//! The Aura tab: its signature beside the edge light, and its two colours.

use banada_core::aura::{Aura, Colours, Signature};
use banada_ui::{buddy::Dressed, sprite};
use eframe::egui::{self, pos2, Rect};

use super::{
    animal::drawn,
    art,
    draft::Draft,
    style::{self, Btn, Tile, Tone},
    Shown,
};

/// The drawing's two colours of each pair.
fn pair(c: Colours) -> (&'static str, &'static str, &'static str) {
    const C: &str = "#7ff0ff";
    const V: &str = "#b49cff";
    const M: &str = "#5ef2c2";
    const A: &str = "#ffb36b";
    const O: &str = "#ff8a73";
    const W: &str = "#fff3e0";
    match c {
        Colours::CyanViolet => ("Cyan + violet", C, V),
        Colours::CyanMint => ("Cyan + mint", C, M),
        Colours::MintAmber => ("Mint + amber", M, A),
        Colours::MintCyan => ("Mint + cyan", M, C),
        Colours::AmberCoral => ("Amber + coral", A, O),
        Colours::AmberWhite => ("Amber + white", A, W),
        Colours::VioletMint => ("Violet + mint", V, M),
        Colours::VioletCoral => ("Violet + coral", V, O),
    }
}

/// The band of a pair of colours, slanted where they meet.
fn swatch(painter: &egui::Painter, rect: Rect, k: f32, c: Colours) {
    let (_, x, y) = pair(c);
    let (w, h) = (rect.width() / k, rect.height() / k);
    let key = format!("buddies-swatch-{}-{}", c.word(), w.round());
    sprite::paint_fixed(painter, &key, [0.0, 0.0, w, h], 0.0, rect, sprite::Pose::default(), |_| {
        format!(
            r##"<defs><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="{w}" y2="{}"><stop offset=".48" stop-color="{x}"/><stop offset=".52" stop-color="{y}"/></linearGradient></defs><rect width="{w}" height="{h}" rx="8" fill="url(#g)"/>"##,
            w * 0.18
        )
    });
}

pub fn draw(ui: &mut egui::Ui, s: &Shown, draft: &mut Draft, rolls: &mut u32) {
    let k = s.k;
    let Some(look) = draft.look.clone() else { return };
    let natural = draft.base.natural;
    let seed = s.key;
    let aura = look.aura.unwrap_or_else(|| Aura::of(seed));
    let base = drawn(&look, natural);
    let with = |change: &dyn Fn(&mut Aura)| -> Dressed {
        let mut a = aura;
        change(&mut a);
        let mut d = base;
        d.buddy.aura = Some(a.tidy());
        d
    };

    let head = style::head_high(ui, k, "Signature", "", 36.0);
    let how = style::SMALL_BUTTON;
    let wide = style::button_width(ui.painter(), k, how, "Surprise me");
    let at = Rect::from_min_size(pos2(head.right() - wide, head.top()), egui::vec2(wide, k.l(36.0)));
    if style::button(ui, k, at, Btn::Line(style::CY), how, "Surprise me", "Surprise me").clicked() {
        *rolls += 1;
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        draft.roll_aura(&format!("{seed}-{time}-{rolls}"));
    }
    let shapes: Vec<Dressed> = Signature::ALL.iter().map(|one| with(&|a| a.shape = one.shape())).collect();
    let on = |same: bool| same && look.aura.is_some();
    let tiles: Vec<Tile> = Signature::ALL
        .iter()
        .map(|v| Tile { name: v.label(), under: "", label: v.label().into(), on: on(aura.shape.signature() == *v), tone: Tone::Plain, picture: 140.0 })
        .collect();
    if let Some(i) = style::tiles(ui, k, 150.0, true, &tiles, |i, painter, rect, _| art::in_aura(painter, &shapes[i], rect)) {
        draft.aura_shape(seed, Signature::ALL[i].shape());
    }
    style::after(ui, k);

    style::head(ui, k, "Colours", "");
    let tiles: Vec<Tile> = Colours::ALL
        .iter()
        .map(|&v| Tile { name: pair(v).0, under: "", label: pair(v).0.into(), on: on(aura.colours == v), tone: Tone::Plain, picture: 34.0 })
        .collect();
    // Always four or two to a row: the swatches keep their width.
    if let Some(i) = style::tiles(ui, k, s.least(180.0).min(ui.available_width() / k.0 / 2.0 - 6.0), false, &tiles, |i, painter, rect, _| {
        swatch(painter, rect, k.0, Colours::ALL[i]);
    }) {
        draft.aura_colours(seed, Colours::ALL[i]);
    }
}
