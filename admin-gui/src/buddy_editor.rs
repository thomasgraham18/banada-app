//! The testing editor on the Buddies page: change anything about a friend's
//! buddy, to try out any combination. It travels like a gift
//! (`Gift::edit`) and only what was changed is sent. A tool for testing: it
//! may be taken out again.

use banada_admin::buddies::Row;
use banada_core::shells::Shells;
use banada_core::{
    aura::{Aura, Charm, Colours, Motion, Shape, PACE},
    buddy::{Buddy, Edit, Gift, Glow, Purse, Species, Stage, Temper, MAX_GIFT, NAME_CHARS},
};
use banada_ui::{
    self as kit,
    buddy::{paint_stage, Dressed, Hat},
    sprite::Pose,
    Item,
};
use eframe::egui::{self, vec2, RichText, Sense};

use crate::theme::*;

/// Everything the editor can set.
#[derive(Clone, PartialEq)]
struct Look {
    name: String,
    buddy: Buddy,
    /// `None`: as old as it really is.
    stage: Option<Stage>,
    hats: Vec<Hat>,
    wearing: Option<Hat>,
    purse: Option<Purse>,
    /// Starborn, as far as the site knows.
    night: bool,
}

pub struct EditForm {
    was: Look,
    now: Look,
    /// The shells field as typed: a purse holds far more than a drag reaches.
    shells: String,
    /// Its stage by its days, shown while none is set.
    natural: Stage,
    /// How often "Another aura" was pressed.
    rolled: u32,
}

impl EditForm {
    /// `None` without a card: then nothing is known about the buddy.
    pub fn new(row: &Row) -> Option<EditForm> {
        let card = row.card.as_ref()?;
        let hats: Vec<Hat> = Hat::ALL.into_iter().filter(|h| row.hats.iter().any(|w| w == h.word())).collect();
        let was = Look {
            name: card.name.clone(),
            buddy: card.buddy,
            stage: card.grown,
            wearing: card.hat.as_ref().and_then(|w| Hat::ALL.into_iter().find(|h| h.word() == w)),
            hats,
            purse: row.purse.clone(),
            night: card.night.is_some(),
        };
        let shells = was.purse.as_ref().map_or_else(String::new, |p| p.shells.to_string());
        Some(EditForm { now: was.clone(), was, shells, natural: card.natural_stage(), rolled: 0 })
    }

    /// Digits only (commas and spaces are dropped), at most a full purse.
    /// Nothing typed: the shells stay as they were.
    fn type_shells(&mut self) {
        self.shells.retain(|c| c.is_ascii_digit());
        self.shells.truncate(200);
        let Some(purse) = &mut self.now.purse else { return };
        match self.shells.parse::<Shells>() {
            Ok(n) => purse.shells = n.min(Shells::PURSE),
            Err(_) => purse.shells = self.was.purse.as_ref().map_or(Shells::ZERO, |p| p.shells),
        }
    }

    /// Only what differs from how it is.
    pub fn edit(&self) -> Edit {
        let (was, now) = (&self.was, &self.now);
        let hats_changed = now.hats != was.hats || now.wearing != was.wearing;
        Edit {
            name: (now.name.trim() != was.name && !now.name.trim().is_empty()).then(|| now.name.trim().to_owned()),
            buddy: (now.buddy != was.buddy).then_some(now.buddy),
            set_stage: now.stage != was.stage,
            stage: now.stage.filter(|_| now.stage != was.stage),
            hats: hats_changed.then(|| now.hats.iter().map(|h| h.word().to_owned()).collect()),
            wearing: now.wearing.filter(|_| hats_changed).map(|h| h.word().to_owned()),
            purse: now.purse.clone().filter(|_| now.purse != was.purse),
            night: (now.night != was.night).then_some(now.night),
            worn: None,
        }
    }
}

/// What an edit changes, in a few words.
pub fn describe(e: &Edit) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(name) = &e.name {
        parts.push(format!("name {name}"));
    }
    if let Some(b) = &e.buddy {
        parts.push(format!("buddy ({}, {}, {})", b.species.label(), b.glow.label().to_lowercase(), b.temper.label().to_lowercase()));
    }
    if e.set_stage {
        parts.push(e.stage.map_or_else(|| "real age".to_owned(), |s| format!("stage {}", s.label().to_lowercase())));
    }
    if e.hats.is_some() {
        parts.push("hats".to_owned());
    }
    if e.purse.is_some() {
        parts.push("igloo".to_owned());
    }
    if let Some(on) = e.night {
        parts.push(format!("Starborn {}", if on { "on" } else { "off" }));
    }
    format!("edits {}", parts.join(", "))
}

fn combo<T: Copy + PartialEq>(ui: &mut egui::Ui, id: &str, all: &[T], now: &mut T, label: impl Fn(T) -> &'static str) {
    egui::ComboBox::from_id_salt(id).selected_text(label(*now)).width(170.0).show_ui(ui, |ui| {
        for one in all {
            ui.selectable_value(now, *one, label(*one));
        }
    });
}

fn name_of(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(kit::pal::text()));
}

/// Draw it. Returns the gift to send when "Send changes" was pressed.
pub fn draw(ui: &mut egui::Ui, key: &str, f: &mut EditForm) -> Option<Gift> {
    ui.add_space(10.0);
    kit::mono_label(ui, "TESTING TOOL (MAY BE REMOVED LATER)", 11.0, kit::pal::amber(), 0.06);
    ui.label(
        RichText::new(
            "Change anything and send. Only what you changed is sent. It arrives while their Banada is open, \
             and needs a Banada new enough to take it (until then it waits). A hatchling shows no hat.",
        )
        .color(kit::pal::text_body()),
    );
    ui.add_space(6.0);

    ui.horizontal_top(|ui| {
        // How it will look.
        let dressed = Dressed {
            star: false,
            alien: false,
            look: 0,
            worn_branch: None,
            buddy: f.now.buddy,
            stage: f.now.stage.unwrap_or(f.natural),
            hat: f.now.wearing.filter(|_| f.now.stage.unwrap_or(f.natural) > Stage::Hatchling),
            wear: None,
            night: f.now.night,
            crown: false,
        };
        let (rect, _) = ui.allocate_exact_size(vec2(150.0, 170.0), Sense::hover());
        paint_stage(ui.painter(), &dressed, rect.center_bottom() - vec2(0.0, 12.0), 100.0, Pose::default(), None);
        ui.add_space(14.0);
        egui::Grid::new(("edit", key)).num_columns(2).spacing(vec2(12.0, 6.0)).show(ui, |ui| {
            let now = &mut f.now;
            name_of(ui, "Name");
            ui.add(egui::TextEdit::singleline(&mut now.name).char_limit(NAME_CHARS).desired_width(170.0));
            ui.end_row();
            name_of(ui, "Animal");
            combo(ui, "species", Species::ALL, &mut now.buddy.species, Species::label);
            ui.end_row();
            name_of(ui, "Glow");
            combo(ui, "glow", Glow::ALL, &mut now.buddy.glow, Glow::label);
            ui.end_row();
            name_of(ui, "Second colour");
            combo(ui, "accent", Glow::ALL, &mut now.buddy.accent, Glow::label);
            ui.end_row();
            name_of(ui, "Temper");
            combo(ui, "temper", Temper::ALL, &mut now.buddy.temper, Temper::label);
            ui.end_row();
            name_of(ui, "Growth stage");
            let stages: Vec<Option<Stage>> = std::iter::once(None).chain(Stage::ALL.map(Some)).collect();
            combo(ui, "stage", &stages, &mut now.stage, |s| s.map_or("Its real age", Stage::label));
            ui.end_row();
            name_of(ui, "");
            ui.checkbox(&mut now.night, "Starborn (testing)");
            ui.end_row();
        });
    });

    ui.add_space(8.0);
    name_of(ui, "Aura");
    let now = &mut f.now;
    match &mut now.buddy.aura {
        None => {
            if kit::small_button(ui, "Give it an aura", true) {
                now.buddy.aura = Some(Aura::of(key));
            }
        }
        Some(aura) => {
            ui.horizontal_wrapped(|ui| {
                combo(ui, "shape", Shape::ALL, &mut aura.shape, Shape::label);
                combo(ui, "motion", Motion::ALL, &mut aura.motion, Motion::label);
                combo(ui, "colours", Colours::ALL, &mut aura.colours, Colours::label);
                combo(ui, "charm", Charm::ALL, &mut aura.charm, Charm::label);
                ui.add(egui::Slider::new(&mut aura.pace, 0..=PACE).text("pace"));
                if kit::small_button(ui, "Another aura", true) {
                    f.rolled += 1;
                    *aura = Aura::of(&format!("{key}-{}", f.rolled));
                }
            });
            // A shape has its own number of strands.
            *aura = aura.tidy();
        }
    }

    ui.add_space(8.0);
    name_of(ui, "Hats it has");
    ui.horizontal_wrapped(|ui| {
        for hat in Hat::ALL {
            let mut has = now.hats.contains(&hat);
            if ui.checkbox(&mut has, hat.label()).changed() {
                if has {
                    now.hats.push(hat);
                } else {
                    now.hats.retain(|h| *h != hat);
                }
            }
        }
    });
    // The same order whatever was ticked first, so no change is seen as none.
    now.hats = Hat::ALL.into_iter().filter(|h| now.hats.contains(h)).collect();
    now.wearing = now.wearing.filter(|h| now.hats.contains(h));
    ui.horizontal(|ui| {
        name_of(ui, "Wearing");
        let worn: Vec<Option<Hat>> = std::iter::once(None).chain(now.hats.iter().copied().map(Some)).collect();
        combo(ui, "wearing", &worn, &mut now.wearing, |h| h.map_or("Nothing", Hat::label));
    });

    if f.now.purse.is_some() {
        ui.add_space(8.0);
        name_of(ui, "Igloo (exact numbers, replacing what is there)");
        ui.horizontal_wrapped(|ui| {
            let label = ui.label(RichText::new("Shells").color(kit::pal::text_body()));
            if ui.add(egui::TextEdit::singleline(&mut f.shells).desired_width(220.0)).labelled_by(label.id).changed() {
                f.type_shells();
            }
            if let Some(purse) = &f.now.purse {
                ui.label(RichText::new(purse.shells.words()).color(kit::pal::muted()));
            }
        });
    }
    let now = &mut f.now;
    if let Some(purse) = &mut now.purse {
        ui.horizontal_wrapped(|ui| {
            for (label, n) in [
                ("Sardines", &mut purse.sardines),
                ("Salmon", &mut purse.salmon),
                ("Aurora jellies", &mut purse.jellies),
                ("Treat jar", &mut purse.jar),
            ] {
                ui.label(RichText::new(label).color(kit::pal::text_body()));
                ui.add(egui::DragValue::new(n).range(0..=u32::try_from(MAX_GIFT).unwrap_or(u32::MAX)).speed(1.0));
            }
        });
        ui.horizontal_wrapped(|ui| {
            for item in Item::ALL {
                let Some(word) = serde_json::to_value(item).ok().and_then(|v| v.as_str().map(str::to_owned)) else { continue };
                let mut owns = purse.owned.contains(&word);
                if ui.checkbox(&mut owns, item.label()).changed() {
                    if owns {
                        purse.owned.push(word);
                    } else {
                        purse.owned.retain(|w| *w != word);
                    }
                }
            }
        });
    }

    ui.add_space(10.0);
    let edit = f.edit();
    let ready = edit != Edit::default();
    let mut send = None;
    ui.horizontal(|ui| {
        if primary_button(ui, "Send changes", ready) {
            send = Some(Gift { edit: Some(edit.clone()), ..Gift::default() });
        }
        if ready {
            ui.label(RichText::new(describe(&edit)).color(kit::pal::text_body()));
        }
    });
    send
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::Card;

    #[test]
    fn only_what_was_changed_is_sent() {
        let card = Card {
            name: "Pixel".into(),
            buddy: Buddy::of("x"),
            days: 2,
            hat: None,
            best: 0,
            extra: 0,
            feats: vec![],
            grown: None,
            night: None, worn: None,
            pulse: Vec::new(),
        };
        let row = Row {
            key: "k".into(),
            card: Some(card),
            purse: Some(Purse { shells: 10u32.into(), ..Purse::default() }),
            pc: None,
            hatched: 0,
            hats: vec!["toque".into()],
            reroll: None,
            visits: 0,
            spot: Vec::new(),
            last: 0,
            gifts: vec![],
        };
        let mut f = EditForm::new(&row).unwrap();
        assert_eq!(f.edit(), Edit::default());
        f.now.stage = Some(Stage::Elder);
        let e = f.edit();
        assert!(e.set_stage && e.stage == Some(Stage::Elder));
        assert_eq!((e.name, e.buddy, e.hats, e.purse), (None, None, None, None));
        // The shells field takes typed digits, up to a full purse.
        for (typed, shells) in [("12,000,000,000", Shells::pow10(9).times(12)), ("", Shells::from(10u32)), (&*"9".repeat(90), Shells::PURSE)] {
            f.shells = typed.into();
            f.type_shells();
            assert_eq!(f.now.purse.as_ref().map(|p| p.shells), Some(shells), "{typed}");
        }
        f.shells = "10".into();
        f.type_shells();
        f.now.hats.clear();
        f.now.name = " Comet ".into();
        let e = f.edit();
        assert_eq!((e.name.as_deref(), e.hats), (Some("Comet"), Some(vec![])));
        assert_eq!(describe(&f.edit()), "edits name Comet, stage elder, hats");
        f.now.night = true;
        assert_eq!(f.edit().night, Some(true));
        assert!(describe(&f.edit()).ends_with("Starborn on"));
        assert!(EditForm::new(&Row { card: None, ..row }).is_none());
    }
}
