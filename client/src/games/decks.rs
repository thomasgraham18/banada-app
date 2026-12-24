//! Card decks: what each costs, buying one and picking which is in use. How
//! one looks is `banada_ui::decks`.
//!
//! A deck costs one number name more than the last, so that a new one comes
//! into reach every week or few weeks of saving for the first couple of months
//! (by the simulated year, `cargo economy`).

use banada_core::shells::Shells;
use banada_ui::{chip_sets::ChipSet, decks::Deck};
use serde::{Deserialize, Deserializer, Serializer};

use super::save::IglooSave;

pub fn price(deck: Deck) -> Shells {
    Shells::pow10(match deck {
        Deck::Campfire => 9,
        Deck::EightBit => 12,
        Deck::Kraken => 15,
        Deck::NightDrive => 18,
        Deck::DragonKeep => 21,
        Deck::HighRoller => 24,
        Deck::BuddyCourt => 27,
        Deck::Tactical => 30,
    })
}

pub fn owns(save: &IglooSave, deck: Deck) -> bool {
    save.decks.contains(&deck)
}

/// Buy it; it is in use at once. `false`: had already, or too dear.
pub fn buy(save: &mut IglooSave, deck: Deck) -> bool {
    if owns(save, deck) || !save.shells.pay(price(deck)) {
        return false;
    }
    save.decks.push(deck);
    save.deck = Some(deck);
    true
}

/// Play with a deck of one's own, or with `None` the plain one.
pub fn play_with(save: &mut IglooSave, deck: Option<Deck>) {
    if deck.is_none_or(|d| owns(save, d)) {
        save.deck = deck;
    }
}

/// A chip set costs what its deck does, and is bought on its own.
pub fn chips_price(set: ChipSet) -> Shells {
    price(set.deck())
}

pub fn owns_chips(save: &IglooSave, set: ChipSet) -> bool {
    save.chip_sets.contains(&set)
}

/// Buy it; it is in use at once. `false`: had already, or too dear.
pub fn buy_chips(save: &mut IglooSave, set: ChipSet) -> bool {
    if owns_chips(save, set) || !save.shells.pay(chips_price(set)) {
        return false;
    }
    save.chip_sets.push(set);
    save.chip_set = Some(set);
    true
}

/// Play with a chip set of one's own, or with `None` the plain chips.
pub fn chips_with(save: &mut IglooSave, set: Option<ChipSet>) {
    if set.is_none_or(|s| owns_chips(save, s)) {
        save.chip_set = set;
    }
}

/// The chip sets in `igloo.json`, by their words.
pub(super) mod set_words {
    use super::*;

    pub fn serialize<S: Serializer>(sets: &[ChipSet], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(sets.iter().map(|d| d.word()))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<ChipSet>, D::Error> {
        Ok(Vec::<serde_json::Value>::deserialize(d)?.iter().filter_map(|v| v.as_str().and_then(ChipSet::from_word)).collect())
    }
}

/// The chip set in use, by its word.
pub(super) mod set_word {
    use super::*;

    pub fn serialize<S: Serializer>(set: &Option<ChipSet>, s: S) -> Result<S::Ok, S::Error> {
        match set {
            Some(set) => s.serialize_str(set.word()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<ChipSet>, D::Error> {
        Ok(serde_json::Value::deserialize(d)?.as_str().and_then(ChipSet::from_word))
    }
}

/// The decks in `igloo.json`, by their words. One this version doesn't know is
/// left out.
pub(super) mod words {
    use super::*;

    pub fn serialize<S: Serializer>(decks: &[Deck], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(decks.iter().map(|d| d.word()))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Deck>, D::Error> {
        Ok(Vec::<serde_json::Value>::deserialize(d)?.iter().filter_map(|v| v.as_str().and_then(Deck::from_word)).collect())
    }
}

/// The deck in use, by its word.
pub(super) mod word {
    use super::*;

    pub fn serialize<S: Serializer>(deck: &Option<Deck>, s: S) -> Result<S::Ok, S::Error> {
        match deck {
            Some(deck) => s.serialize_str(deck.word()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Deck>, D::Error> {
        Ok(serde_json::Value::deserialize(d)?.as_str().and_then(Deck::from_word))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chip_sets_are_bought_alone_at_their_deck_s_price_and_saved() {
        let mut save = IglooSave { shells: chips_price(ChipSet::Tactical).times(2), ..Default::default() };
        chips_with(&mut save, Some(ChipSet::Tactical));
        assert_eq!(save.chip_set, None, "not one's own");
        assert!(buy_chips(&mut save, ChipSet::Tactical) && !buy_chips(&mut save, ChipSet::Tactical));
        assert_eq!((save.chip_set, save.shells, owns(&save, Deck::Tactical)), (Some(ChipSet::Tactical), price(Deck::Tactical), false));
        let back: IglooSave = serde_json::from_str(&serde_json::to_string(&save).unwrap()).unwrap();
        assert_eq!((back.chip_sets, back.chip_set), (vec![ChipSet::Tactical], Some(ChipSet::Tactical)));
    }

    #[test]
    fn a_deck_is_bought_once_and_goes_on_at_once() {
        let mut save = IglooSave::default();
        assert!(!buy(&mut save, Deck::Campfire), "too dear for an empty purse");
        save.shells = price(Deck::Campfire).times(2);
        assert!(buy(&mut save, Deck::Campfire));
        assert_eq!((save.deck, save.shells), (Some(Deck::Campfire), price(Deck::Campfire)));
        assert!(!buy(&mut save, Deck::Campfire));
        assert_eq!(save.shells, price(Deck::Campfire));
        play_with(&mut save, Some(Deck::BuddyCourt));
        assert_eq!(save.deck, Some(Deck::Campfire), "not one's own");
        play_with(&mut save, None);
        assert_eq!((save.deck, owns(&save, Deck::Campfire)), (None, true));
    }

    #[test]
    fn each_is_dearer_than_the_last() {
        assert!(Deck::ALL.windows(2).all(|d| price(d[0]) < price(d[1])));
    }

    #[test]
    fn the_save_keeps_them_and_drops_a_deck_it_does_not_know() {
        let save = IglooSave { decks: vec![Deck::Kraken], deck: Some(Deck::Kraken), ..Default::default() };
        let mut json = serde_json::to_value(&save).unwrap();
        assert_eq!((json["decks"][0].as_str(), json["deck"].as_str()), (Some("kraken"), Some("kraken")));
        json["decks"] = serde_json::json!(["marbles", "kraken", 4]);
        json["deck"] = serde_json::json!("marbles");
        let back: IglooSave = serde_json::from_value(json).unwrap();
        assert_eq!((back.decks, back.deck), (vec![Deck::Kraken], None));
    }
}
