//! The pretend friend's buddy and rank, as the owner picks them: every animal
//! (and the alien), age, hat, aura and rank there is, locked or not. It goes
//! to the pretend friend's run and nowhere else.

use banada_core::{
    aura::{Aura, Charm, Colours, Motion, Shape},
    buddy::{Glow, Species, Stage, Standing},
    pretend::{hat_word, Chosen, HatWord},
    ranks::{self, Branch, Envelope},
};
use banada_ui::{
    self as kit,
    buddy::{same_spot, Hat},
    Item,
};
use eframe::egui::{self, RichText};

use crate::theme::*;

/// What the form starts from.
pub fn first() -> Chosen {
    Chosen {
        species: Species::Fox,
        alien: false,
        stage: Stage::Grown,
        starborn: false,
        look: 0,
        hat: None,
        wear: None,
        crown: 0,
        glow: Glow::ALL[0],
        aura: Aura::of("pretend"),
        branch: None,
        level: 1,
        prestige: 0,
        master: 0,
        envelope: None,
    }
}

/// Whose ages and moves the alien borrows: an animal on two legs.
const UNDER_ALIEN: Species = Species::Yeti;

/// A labelled list to pick one of `all` from.
fn pick<T: Copy + PartialEq>(ui: &mut egui::Ui, label: &str, value: &mut T, all: &[T], name: impl Fn(T) -> String) {
    ui.horizontal(|ui| {
        let title = ui.add_sized([110.0, 20.0], egui::Label::new(RichText::new(label).color(kit::pal::muted())));
        egui::ComboBox::from_id_salt(("pretend-buddy", label))
            .selected_text(name(*value))
            .width(260.0)
            .show_ui(ui, |ui| {
                for &one in all {
                    ui.selectable_value(value, one, name(one));
                }
            })
            .response
            .labelled_by(title.id);
    });
}

pub fn draw(ui: &mut egui::Ui, chosen: &mut Chosen) {
    ui.add_space(6.0);
    // The alien first: the list is long, and it is the one only seen here.
    let animals: Vec<(Species, bool)> = std::iter::once((UNDER_ALIEN, true)).chain(Species::ALL.iter().map(|&s| (s, false))).collect();
    let mut animal = (chosen.species, chosen.alien);
    pick(ui, "Animal", &mut animal, &animals, |(s, alien)| if alien { "Alien (yours alone)".into() } else { s.label().into() });
    (chosen.species, chosen.alien) = animal;

    // The four ages, then Starborn, which is an Elder.
    let ages: Vec<(Stage, bool)> = Stage::ALL.iter().map(|&s| (s, false)).chain([(Stage::Elder, true)]).collect();
    let mut age = (chosen.stage, chosen.starborn);
    pick(ui, "Age", &mut age, &ages, |(s, starborn)| if starborn { "Starborn".into() } else { s.label().into() });
    (chosen.stage, chosen.starborn) = age;
    if chosen.starborn {
        pick(ui, "Its look", &mut chosen.look, &[0, 1, 2, 3], |look| ["Plain", "Northern lights", "Black and white", "Galaxy"][usize::from(look.min(3))].into());
    } else {
        chosen.look = 0;
    }

    if chosen.stage == Stage::Hatchling {
        chosen.hat = None;
    } else {
        let hats: Vec<Option<HatWord>> = std::iter::once(None).chain(Hat::ALL.into_iter().map(|h| Some(hat_word(h.word())))).collect();
        pick(ui, "Hat", &mut chosen.hat, &hats, |word| {
            Hat::ALL.into_iter().find(|h| Some(hat_word(h.word())) == word).map_or("None".into(), |h| h.label().into())
        });
    }
    let item_of = |word: Option<HatWord>| Item::ALL.iter().copied().find(|i| Some(hat_word(i.label())) == word);
    let worn: Vec<Option<HatWord>> = std::iter::once(None).chain(Item::ALL.iter().filter(|i| i.is_worn()).map(|i| Some(hat_word(i.label())))).collect();
    let before = chosen.wear;
    pick(ui, "Market wear", &mut chosen.wear, &worn, |word| item_of(word).map_or("None".into(), |i| i.label().into()));
    // Two things for one spot: the one just picked stays.
    let hat = Hat::ALL.into_iter().find(|h| Some(hat_word(h.word())) == chosen.hat);
    if hat.zip(item_of(chosen.wear)).is_some_and(|(hat, item)| same_spot(hat, item)) {
        if chosen.wear != before {
            chosen.hat = None;
        } else {
            chosen.wear = None;
        }
    }
    pick(ui, "Crown", &mut chosen.crown, &[0, 1, 2], |crown| ["None", "Hands of the day", "Game Night"][usize::from(crown.min(2))].into());
    pick(ui, "Colour", &mut chosen.glow, Glow::ALL, |g| g.label().into());
    pick(ui, "Aura shape", &mut chosen.aura.shape, Shape::ALL, |v| v.label().into());
    pick(ui, "Aura moves", &mut chosen.aura.motion, Motion::ALL, |v| v.label().into());
    pick(ui, "Aura colours", &mut chosen.aura.colours, Colours::ALL, |v| v.label().into());
    pick(ui, "Aura charm", &mut chosen.aura.charm, Charm::ALL, |v| v.label().into());

    ui.add_space(8.0);
    field_label(ui, "Rank");
    let branches: Vec<Option<Branch>> = std::iter::once(None).chain(Branch::ALL.into_iter().map(Some)).collect();
    let own = if chosen.alien { Branch::of(UNDER_ALIEN) } else { Branch::of(chosen.species) };
    pick(ui, "Branch", &mut chosen.branch, &branches, |b| b.map_or_else(|| format!("Their animal's ({})", own.label()), |b| b.label().into()));
    ui.add(egui::Slider::new(&mut chosen.level, 1..=Standing::TOP).text("Level"));
    ui.add(egui::Slider::new(&mut chosen.prestige, 0..=Standing::PRESTIGES).text("Prestige"));
    if chosen.prestige >= Standing::PRESTIGES {
        ui.add(egui::Slider::new(&mut chosen.master, 0..=500).text("Master levels"));
    }
    let envelopes = [None, Some(Envelope::Maple), Some(Envelope::Eagle)];
    let branch = chosen.branch.unwrap_or(own);
    let before = chosen.envelope;
    pick(ui, "Classified", &mut chosen.envelope, &envelopes, |e| e.map_or("No".into(), |e| format!("Yes, {}", e.unit(branch))));
    // Only a Master opens an envelope.
    if chosen.envelope != before && chosen.envelope.is_some() {
        chosen.prestige = Standing::PRESTIGES;
    } else if chosen.prestige < Standing::PRESTIGES {
        (chosen.envelope, chosen.master) = (None, 0);
    }
    ui.label(RichText::new(reads(chosen, branch)).color(kit::pal::mint()));
}

/// The rank these choices come to, in words.
fn reads(chosen: &Chosen, branch: Branch) -> String {
    let standing = Standing { level: chosen.level, prestige: chosen.prestige, ..Standing::default() };
    let mut words = format!("{} · {}", branch.label(), branch.rank(ranks::level_of(&standing)));
    if chosen.prestige >= ranks::TITLE_FROM {
        words.push_str(&format!(" · {}", branch.title()));
    }
    if let Some(envelope) = chosen.envelope {
        words.push_str(&format!(" · classified ({})", envelope.unit(branch)));
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rank_reads_as_the_app_would_say_it() {
        let mut chosen = Chosen { level: 8, ..first() };
        assert_eq!(reads(&chosen, Branch::Army), "Army · Sergeant");
        (chosen.prestige, chosen.envelope) = (10, Some(Envelope::Eagle));
        assert_eq!(reads(&chosen, Branch::Navy), "Navy · Admiral · Frogman · classified (Navy SEALs)");
    }

    /// The alien borrows an animal that is one of those on two legs.
    #[test]
    fn the_form_goes_to_the_app_and_back() {
        let chosen = Chosen { alien: true, species: UNDER_ALIEN, starborn: true, stage: Stage::Elder, ..first() };
        let told = serde_json::to_string(&chosen).unwrap();
        assert_eq!(serde_json::from_str::<Chosen>(&told).unwrap(), chosen);
    }
}
