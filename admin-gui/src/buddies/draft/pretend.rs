//! The pretend friend's buddy, as a draft and as their Banada is told it.

use banada_core::{
    aura::{Aura, Charm, Colours, Motion, Shape},
    buddy::{Glow, Species, Stage, Temper},
    pretend::{hat_word, Chosen},
    ranks::Branch,
};

use super::*;

/// The animal the alien borrows the ages and moves of: one on two legs.
pub(super) const UNDER_ALIEN: Species = Species::Yeti;

/// The pretend friend's buddy, beside what a `Look` holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Extras {
    /// Something from the Snow Market that it wears.
    pub wear: Option<Item>,
    /// 1: the crown of the hands of the day. 2: Game Night's.
    pub crown: u8,
}

/// The pretend friend as the drawing starts it: a grown yeti with every hat.
pub fn pretend_base() -> Base {
    let real = Rank { branch: None, level: 1, prestige: 0, master: 0, envelope: None };
    let mut aura = Aura::of("pretend");
    (aura.shape, aura.colours, aura.charm, aura.motion, aura.pace, aura.strands) = (Shape::Blizzard, Colours::VioletCoral, Charm::Stars, Motion::Drift, 2, 6);
    let look = Look {
        name: "Pretend".into(),
        species: UNDER_ALIEN,
        alien: false,
        stage: None,
        night: false,
        look: 0,
        glow: Glow::Violet,
        accent: Glow::Cyan,
        temper: Temper::Brave,
        aura: Some(aura.tidy()),
        hats: Hat::ALL.to_vec(),
        wearing: None,
        rank: real,
    };
    Base { look: Some(look), natural: Stage::Grown, real, purse: None, own: true }
}

/// What the pretend friend's Banada is told.
pub fn chosen(look: &Look, extras: Extras) -> Chosen {
    let species = if look.alien { UNDER_ALIEN } else { look.species };
    let stage = look.stage(Stage::Grown);
    Chosen {
        species,
        alien: look.alien,
        stage,
        starborn: look.starborn(),
        look: look.look,
        hat: look.wearing.filter(|_| stage > Stage::Hatchling).map(|h| hat_word(h.word())),
        wear: extras.wear.map(|i| hat_word(i.label())),
        crown: extras.crown,
        glow: look.glow,
        accent: Some(look.accent),
        temper: Some(look.temper),
        aura: look.aura.unwrap_or_else(|| Aura::of("pretend")),
        branch: Some(look.branch()).filter(|b| *b != Branch::of(species)),
        level: look.rank.level,
        prestige: look.rank.prestige,
        master: look.rank.master,
        envelope: look.rank.envelope,
    }
}

/// Only one thing fits a spot: the one just picked stays.
pub fn one_to_a_spot(look: &mut Look, extras: &mut Extras, hat_picked: bool) {
    if look.wearing.zip(extras.wear).is_some_and(|(h, i)| same_spot(h, i)) {
        if hat_picked {
            extras.wear = None;
        } else {
            look.wearing = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_second_colour_and_temper_reach_banada() {
        let mut look = pretend_base().look.unwrap();
        (look.accent, look.temper) = (Glow::Amber, Temper::Nosy);
        let told = serde_json::to_vec(&chosen(&look, Extras::default())).unwrap();
        let heard: Chosen = serde_json::from_slice(&told).unwrap();
        assert_eq!((heard.accent, heard.temper), (Some(Glow::Amber), Some(Temper::Nosy)));
    }
}
