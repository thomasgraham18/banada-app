//! The prestige camos for cards and chips: who may wear which. Each prestige
//! opens one (the tenth is Master's); they are earned only, never sold, and
//! change looks alone. Cards and chips are picked separately. How one looks
//! is `banada_ui::camos`.

use banada_ui::camos::Camo;

use super::save::IglooSave;

pub fn earned(save: &IglooSave, camo: Camo) -> bool {
    camo.earned(save.rank.prestige())
}

/// The camo on the cards, if it is one they have reached.
pub fn cards(save: &IglooSave) -> Option<Camo> {
    save.card_camo.filter(|c| earned(save, *c))
}

/// The camo on the chips, if it is one they have reached.
pub fn chips(save: &IglooSave) -> Option<Camo> {
    save.chip_camo.filter(|c| earned(save, *c))
}

/// Put a camo on the cards, or with `None` take it off. One not reached yet
/// changes nothing.
pub fn wear_cards(save: &mut IglooSave, camo: Option<Camo>) {
    if camo.is_none_or(|c| earned(save, c)) {
        save.card_camo = camo;
    }
}

/// The same for the chips.
pub fn wear_chips(save: &mut IglooSave, camo: Option<Camo>) {
    if camo.is_none_or(|c| earned(save, c)) {
        save.chip_camo = camo;
    }
}

/// A camo in `igloo.json`, by its word. One this version doesn't know reads as none.
pub(super) mod word {
    use super::Camo;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(camo: &Option<Camo>, s: S) -> Result<S::Ok, S::Error> {
        match camo {
            Some(camo) => s.serialize_str(camo.word()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Camo>, D::Error> {
        Ok(serde_json::Value::deserialize(d)?.as_str().and_then(Camo::from_word))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::levels::Rank;

    fn at(prestige: u32) -> IglooSave {
        IglooSave { rank: Rank { level: 1, prestige, master: 0 }, ..Default::default() }
    }

    #[test]
    fn a_camo_not_reached_can_t_be_worn() {
        let mut save = at(2);
        wear_cards(&mut save, Some(Camo::Minotaur));
        wear_chips(&mut save, Some(Camo::Walrus));
        assert_eq!((save.card_camo, save.chip_camo), (None, None));
        wear_cards(&mut save, Some(Camo::Mothman));
        wear_chips(&mut save, Some(Camo::Yeti));
        assert_eq!((cards(&save), chips(&save)), (Some(Camo::Mothman), Some(Camo::Yeti)), "cards and chips apart");
        wear_cards(&mut save, None);
        assert_eq!((cards(&save), chips(&save)), (None, Some(Camo::Yeti)));
        // One written into the file by hand shows nothing either.
        save.chip_camo = Some(Camo::Kraken);
        assert_eq!(chips(&save), None);
        for (n, camo) in Camo::ALL.into_iter().enumerate() {
            assert!(!earned(&at(n as u32), camo) && earned(&at(n as u32 + 1), camo), "{camo:?} opens at {}", n + 1);
        }
    }

    #[test]
    fn camos_are_saved_and_old_saves_load() {
        let mut save = at(10);
        wear_cards(&mut save, Some(Camo::Walrus));
        wear_chips(&mut save, Some(Camo::FrostDragon));
        let back: IglooSave = serde_json::from_str(&serde_json::to_string(&save).unwrap()).unwrap();
        assert_eq!((back.card_camo, back.chip_camo), (Some(Camo::Walrus), Some(Camo::FrostDragon)));
        let old: IglooSave = serde_json::from_str(r#"{"shells":1}"#).unwrap();
        assert_eq!((old.card_camo, old.chip_camo), (None, None));
        let odd: IglooSave = serde_json::from_str(r#"{"card_camo":"unicorn","chip_camo":7}"#).unwrap();
        assert_eq!((odd.card_camo, odd.chip_camo), (None, None));
        assert!(!serde_json::to_string(&IglooSave::default()).unwrap().contains("camo"));
    }
}
