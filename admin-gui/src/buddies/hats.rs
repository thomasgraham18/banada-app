//! The Hats tab: what it wears and what it has. The pretend friend's also
//! has the Snow Market's things to wear and the crowns, which its Banada can
//! be told.

use banada_core::buddy::Stage;
use banada_ui::{
    buddy::{Dressed, Hat},
    Item,
};
use eframe::egui::{self, Rect};

use super::{
    animal::drawn,
    art,
    draft::{one_to_a_spot, Draft, Extras},
    style::{self, Tile, Tone},
    Shown,
};

pub fn draw(ui: &mut egui::Ui, s: &Shown, draft: &mut Draft, extras: Option<&mut Extras>, cheer: &mut bool) {
    let k = s.k;
    let Some(look) = draft.look.clone() else { return };
    let natural = draft.base.natural;
    let baby = look.stage(natural) == Stage::Hatchling;
    let base = drawn(&look, natural);
    // A hatchling shows no hat: the tiles show it grown a little.
    let shown = |hat: Option<Hat>| Dressed { hat, stage: if baby { Stage::Fledgling } else { base.stage }, ..base };

    let side = if baby {
        "A hatchling shows no hat. It puts it on once it grows".to_owned()
    } else {
        format!("Has {} of {}", look.hats.len(), Hat::ALL.len())
    };
    style::head(ui, k, "Hats", &side);
    let choices: Vec<Option<Hat>> = std::iter::once(None).chain(Hat::ALL.map(Some)).collect();
    let pictures: Vec<Dressed> = choices.iter().map(|&h| shown(h)).collect();
    let tiles: Vec<Tile> = choices
        .iter()
        .map(|&hat| {
            let name = hat.map_or("No hat", Hat::label);
            let worn = look.wearing == hat;
            let (under, dim) = match hat {
                None => ("", false),
                Some(_) if worn => ("Wearing it", false),
                Some(h) if look.hats.contains(&h) => ("Put it on", false),
                Some(_) => ("Give it, and put it on", true),
            };
            let tone = if dim { Tone::Dim } else { Tone::Plain };
            Tile { name, under, label: name.into(), on: worn, tone, picture: s.picture(130.0) }
        })
        .collect();
    let mut extras = extras;
    if let Some(i) = style::tiles(ui, k, s.least(180.0), false, &tiles, |i, painter, rect, alpha| art::buddy(painter, &pictures[i], rect, alpha, 1.0)) {
        draft.wear(choices[i]);
        if let (Some(extras), Some(look)) = (extras.as_deref_mut(), &mut draft.look) {
            one_to_a_spot(look, extras, true);
        }
        *cheer = true;
    }
    style::after(ui, k);

    if let Some(extras) = extras {
        pretend_wear(ui, s, draft, extras, &shown, cheer);
        return;
    }

    style::head(ui, k, "Hats it owns", "Its player can put these on");
    let mut picked = None;
    style::grid(ui, k, s.least(150.0), false, Hat::ALL.len(), |_, _, _| k.l(48.0), |ui, i, rect| {
        let hat = Hat::ALL[i];
        style::rule(ui.painter(), rect.x_range(), rect.bottom());
        if style::switch(ui, k, rect, look.hats.contains(&hat), hat.label(), &format!("Owns {}", hat.label())) {
            picked = Some(hat);
        }
    });
    if let Some(hat) = picked {
        draft.own_hat(hat);
    }
}

fn pretend_wear(ui: &mut egui::Ui, s: &Shown, draft: &mut Draft, extras: &mut Extras, shown: &dyn Fn(Option<Hat>) -> Dressed, cheer: &mut bool) {
    let k = s.k;
    let Some(look) = draft.look.clone() else { return };
    let on = look.wearing;
    let worn = shown(on);

    style::head(ui, k, "Market wear", "From the Snow Market");
    let choices: Vec<Option<Item>> = std::iter::once(None).chain(Item::ALL.iter().copied().filter(|i| i.is_worn()).map(Some)).collect();
    let tiles: Vec<Tile> = choices
        .iter()
        .map(|&item| {
            let name = item.map_or("Nothing", Item::label);
            let chosen = extras.wear == item;
            let under = if chosen && item.is_some() { "Wearing it" } else { "" };
            Tile { name, under, label: name.into(), on: chosen, tone: Tone::Plain, picture: s.picture(100.0) }
        })
        .collect();
    let picture = |i: usize, painter: &egui::Painter, rect: Rect, alpha: f32| {
        art::buddy(painter, &Dressed { wear: choices[i], ..worn }, rect, alpha, 1.0);
    };
    if let Some(i) = style::tiles(ui, k, s.least(150.0), false, &tiles, picture) {
        extras.wear = choices[i];
        if let Some(look) = &mut draft.look {
            one_to_a_spot(look, extras, false);
        }
        *cheer = true;
    }
    style::after(ui, k);

    style::head(ui, k, "Crown", "");
    let crowns = ["No crown", "Hands of the day", "Game Night"];
    let tiles: Vec<Tile> = crowns
        .iter()
        .enumerate()
        .map(|(i, &name)| Tile { name, under: "", label: name.into(), on: usize::from(extras.crown) == i, tone: Tone::Plain, picture: s.picture(100.0) })
        .collect();
    let picture = |i: usize, painter: &egui::Painter, rect: Rect, alpha: f32| {
        let d = Dressed { wear: extras.wear, crown: i > 0, star: i == 2, ..worn };
        // Room over its head for the crown.
        art::buddy(painter, &d, rect, alpha, 0.94);
    };
    if let Some(i) = style::tiles(ui, k, s.least(150.0), false, &tiles, picture) {
        extras.crown = i as u8;
    }
}
