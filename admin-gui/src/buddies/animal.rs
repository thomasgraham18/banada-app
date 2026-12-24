//! The Animal and Colours tabs: how old, which animal, its glow, its second
//! colour and its temper. Every tile is the buddy as it would be.

use banada_core::buddy::{Glow, Species, Stage, Temper};
use banada_ui::buddy::Dressed;
use eframe::egui::{self, pos2, Rect};

use super::{
    art,
    draft::{species_label, Age, Draft, Look, LOOKS},
    style::{self, Btn, Tile, Tone},
    Shown,
};

/// Younger ones are drawn smaller.
const SIZES: [f32; 4] = [0.62, 0.76, 0.9, 1.0];

/// Without its aura, as the tiles show it.
pub fn drawn(look: &Look, natural: Stage) -> Dressed {
    let mut d = look.dressed(natural);
    d.buddy.aura = None;
    d
}

pub fn animals(ui: &mut egui::Ui, s: &Shown, draft: &mut Draft, side: &str, cheer: &mut bool) {
    let k = s.k;
    let Some(look) = draft.look.clone() else { return };
    let natural = draft.base.natural;

    // How old.
    let real = look.stage.is_none() && !look.night && look.look == 0;
    let words = match () {
        _ if s.pretend => "",
        _ if real => "Growing at its own pace",
        _ => "",
    };
    let head = style::head(ui, k, "How old", words);
    if !s.pretend && !real {
        let how = style::SMALL_BUTTON;
        let text = "Back to its real age";
        let wide = style::button_width(ui.painter(), k, how, text);
        let at = Rect::from_min_size(pos2(head.right() - wide, head.center().y - k.l(15.0)), egui::vec2(wide, k.l(30.0)));
        if style::button(ui, k, at, Btn::Quiet, how, text, text).clicked() {
            draft.pick_age(Age::Real);
        }
    }

    let plain = |stage: Option<Stage>, night: bool, n: u8| {
        let mut l = look.clone();
        (l.stage, l.night, l.look) = (stage, night, n);
        drawn(&l, natural)
    };
    let mut ages: Vec<(Age, Dressed, f32)> = Vec::new();
    let mut tiles = Vec::new();
    for (i, stage) in Stage::ALL.into_iter().enumerate() {
        ages.push((Age::Stage(stage), plain(Some(stage), false, 0), SIZES[i]));
        let on = !look.starborn() && look.stage(natural) == stage;
        let under = if stage == natural && !s.pretend { "Its real age" } else { "" };
        tiles.push(Tile { name: stage.label(), under, label: stage.label().into(), on, tone: Tone::Plain, picture: 90.0 });
    }
    ages.push((Age::Starborn, plain(None, true, 0), 1.0));
    tiles.push(Tile { name: "Starborn", under: "", label: "Starborn".into(), on: look.night && look.look == 0, tone: Tone::Plain, picture: 90.0 });
    if s.everything() {
        for n in 1..=3u8 {
            ages.push((Age::Look(n), plain(None, false, n), 1.0));
            let name = LOOKS[usize::from(n)];
            tiles.push(Tile { name, under: "Starborn", label: name.into(), on: look.look == n, tone: Tone::Mine, picture: 90.0 });
        }
    }
    let picked = style::tiles(ui, k, 88.0, true, &tiles, |i, painter, rect, alpha| art::buddy(painter, &ages[i].1, rect, alpha, ages[i].2));
    if let Some(i) = picked {
        draft.pick_age(ages[i].0);
    }
    style::after(ui, k);

    // Which animal.
    style::head(ui, k, "Which animal", side);
    let mut kinds: Vec<(Option<Species>, Dressed, String)> = Vec::new();
    let animal = |alien: bool, species: Species| {
        let mut l = look.clone();
        (l.alien, l.species) = (alien, species);
        drawn(&l, natural)
    };
    if s.everything() {
        kinds.push((None, animal(true, look.species), if s.own && !s.pretend { "Yours alone".into() } else { String::new() }));
    }
    for &species in Species::ALL {
        let taken = s.taken(species).map(|who| format!("{who} has it")).unwrap_or_default();
        kinds.push((Some(species), animal(false, species), taken));
    }
    let tiles: Vec<Tile> = kinds
        .iter()
        .map(|(species, _, under)| {
            let name = species.map_or("Alien", species_label);
            let on = match species {
                None => look.alien,
                Some(x) => !look.alien && look.species == *x,
            };
            let tone = if species.is_none() { Tone::Mine } else { Tone::Plain };
            Tile { name, under, label: name.into(), on, tone, picture: s.picture(64.0) }
        })
        .collect();
    let picked = style::tiles(ui, k, s.least(92.0), false, &tiles, |i, painter, rect, alpha| art::buddy(painter, &kinds[i].1, rect, alpha, 1.0));
    if let Some(i) = picked {
        draft.pick_animal(kinds[i].0);
        *cheer = true;
    }
}

fn line_of(temper: Temper) -> &'static str {
    match temper {
        Temper::Sleepy => "Yawns a lot",
        Temper::Nosy => "Into everything",
        Temper::Brave => "First in line",
        Temper::Chatty => "Never quiet",
        Temper::Gremlin => "Up to something",
    }
}

/// The pretend friend's Banada is told a glow only: the rest comes with its
/// hatch.
pub fn colours(ui: &mut egui::Ui, s: &Shown, draft: &mut Draft) {
    let k = s.k;
    let Some(look) = draft.look.clone() else { return };
    let natural = draft.base.natural;
    let with = |glow: Glow, accent: Glow| {
        let mut l = look.clone();
        (l.glow, l.accent) = (glow, accent);
        drawn(&l, natural)
    };
    let glows = |ui: &mut egui::Ui, second: bool| -> Option<Glow> {
        let pictures: Vec<Dressed> = Glow::ALL.iter().map(|&g| if second { with(look.glow, g) } else { with(g, look.accent) }).collect();
        let tiles: Vec<Tile> = Glow::ALL
            .iter()
            .map(|&g| {
                let on = g == if second { look.accent } else { look.glow };
                let label = if second { format!("{} second colour", g.label()) } else { format!("{} glow", g.label()) };
                Tile { name: g.label(), under: "", label, on, tone: Tone::Plain, picture: 110.0 }
            })
            .collect();
        style::tiles(ui, k, 140.0, true, &tiles, |i, painter, rect, alpha| art::buddy(painter, &pictures[i], rect, alpha, 1.0)).map(|i| Glow::ALL[i])
    };

    style::head(ui, k, "Glow", "Its outline, and the frame of its card");
    let picked = glows(ui, false);
    if let (Some(g), Some(l)) = (picked, &mut draft.look) {
        l.glow = g;
    }
    style::after(ui, k);
    if s.pretend {
        return;
    }

    let baby = look.stage(natural) == Stage::Hatchling;
    let side = if baby { "A hatchling has one colour, so this shows once it grows" } else { "Beak, nose and feet" };
    style::head(ui, k, "Second colour", side);
    let picked = glows(ui, true);
    if let (Some(g), Some(l)) = (picked, &mut draft.look) {
        l.accent = g;
    }
    style::after(ui, k);

    style::head(ui, k, "Temper", "How it talks");
    let tiles: Vec<Tile> = Temper::ALL
        .iter()
        .map(|&t| Tile { name: t.label(), under: line_of(t), label: t.label().into(), on: look.temper == t, tone: Tone::Plain, picture: 0.0 })
        .collect();
    let picked = style::tiles(ui, k, 130.0, true, &tiles, |_, _, _, _| ());
    if let (Some(i), Some(l)) = (picked, &mut draft.look) {
        l.temper = Temper::ALL[i];
    }
}
