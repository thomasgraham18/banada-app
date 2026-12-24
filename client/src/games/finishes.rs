//! Finishes: a better version of a thing already owned, bought one after the
//! other, each at a price far above the last. For what code draws by the
//! igloo and in the village (not what is worn, the games' things, what is
//! used once or the friends' projects). How one looks is `banada_ui::finish`.

use std::collections::BTreeMap;

use banada_core::{shells::Shells, village::Decor};
use banada_ui::{finish::MOST, Item};
use serde::{Deserialize, Deserializer, Serialize};

use super::{market, save::IglooSave, village};

/// A finish costs the thing's own price, times 10 to this.
const TENS: [u32; MOST as usize] = [6, 14, 23, 32, 41, 50, 60, 70];

/// What of one thing has been bought, and which is on it (0: as it comes).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Finished {
    pub best: u8,
    pub shown: u8,
}

/// By `Thing::key`.
pub type Finishes = BTreeMap<String, Finished>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    Item(Item),
    Decor(Decor),
}

impl Thing {
    /// Everything that can have a finish.
    pub fn all() -> impl Iterator<Item = Thing> {
        Item::ALL
            .iter()
            .map(|i| Thing::Item(*i))
            .chain(Decor::ALL.iter().map(|d| Thing::Decor(*d)))
            .filter(|t| t.can())
    }

    pub fn can(self) -> bool {
        match self {
            Thing::Item(item) => market::tab(item) == market::Tab::Corner,
            Thing::Decor(_) => true,
        }
    }

    /// Its word in `igloo.json`; the two kinds can't clash.
    pub fn key(self) -> String {
        match self {
            Thing::Item(item) => {
                let word = serde_json::to_value(item)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned));
                format!("item:{}", word.unwrap_or_default())
            }
            Thing::Decor(decor) => format!("decor:{}", decor.word()),
        }
    }

    pub fn price(self) -> u32 {
        match self {
            Thing::Item(item) => market::price(item),
            Thing::Decor(decor) => village::price(decor),
        }
    }

    pub fn owned(self, save: &IglooSave) -> bool {
        match self {
            Thing::Item(item) => save.owned.contains(&item),
            Thing::Decor(decor) => save.village.owned.contains(&decor),
        }
    }
}

/// What finish `n` (1 to `MOST`) of a thing with this `base` price costs.
pub fn finish_price(base: u32, n: u8) -> Shells {
    let tens = TENS[usize::from(n.clamp(1, MOST) - 1)];
    Shells::pow10(tens).times(u64::from(base))
}

/// The dearest finish bought of this thing.
pub fn best(finishes: &Finishes, thing: Thing) -> u8 {
    finishes.get(&thing.key()).map_or(0, |f| f.best.min(MOST))
}

/// The finish on it now.
pub fn shown(finishes: &Finishes, thing: Thing) -> u8 {
    finishes
        .get(&thing.key())
        .map_or(0, |f| f.shown.min(f.best).min(MOST))
}

/// The next one and its price. `None`: not yours, can't have any, or all got.
pub fn next(save: &IglooSave, thing: Thing) -> Option<(u8, Shells)> {
    let n = best(&save.finishes, thing) + 1;
    (thing.can() && thing.owned(save) && n <= MOST).then(|| (n, finish_price(thing.price(), n)))
}

/// Buy the next finish; it goes on at once.
pub fn buy_finish(save: &mut IglooSave, thing: Thing) -> bool {
    let Some((n, price)) = next(save, thing) else {
        return false;
    };
    if !save.shells.pay(price) {
        return false;
    }
    save.finishes
        .insert(thing.key(), Finished { best: n, shown: n });
    true
}

/// Put one of those bought on it (0: as it comes).
pub fn show(save: &mut IglooSave, thing: Thing, n: u8) {
    if let Some(f) = save.finishes.get_mut(&thing.key()) {
        f.shown = n.min(f.best);
    }
}

/// How many finishes are bought, on things still owned.
pub fn bought(save: &IglooSave) -> u32 {
    Thing::all()
        .filter(|t| t.owned(save))
        .map(|t| u32::from(best(&save.finishes, t)))
        .sum()
}

/// A bad entry is dropped, never the igloo.
pub(super) fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Finishes, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    let Some(entries) = value.as_object() else {
        return Ok(Finishes::new());
    };
    let number = |v: &serde_json::Value, key: &str| {
        v.get(key)
            .and_then(serde_json::Value::as_u64)
            .map(|n| n.min(u64::from(MOST)) as u8)
    };
    Ok(entries
        .iter()
        .filter_map(|(key, v)| {
            let (best, shown) = (number(v, "best")?, number(v, "shown")?);
            Some((
                key.clone(),
                Finished {
                    best,
                    shown: shown.min(best),
                },
            ))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_far_dearer_than_the_last_and_all_fit_in_a_purse() {
        assert_eq!(finish_price(600, 1), Shells::from(600_000_000u32));
        assert_eq!(finish_price(250, 2), Shells::pow10(14).times(250));
        assert!(Thing::all().all(|t| finish_price(t.price(), MOST) < Shells::PURSE));
        assert_eq!(Thing::Item(Item::PaperStar).key(), "item:paper_star");
        assert!(
            !Thing::Item(Item::BowTie).can()
                && !Thing::Item(Item::CardBacks).can()
                && Thing::Item(Item::Kite).can()
        );
    }

    #[test]
    fn bought_in_order_and_picked_among_those_owned() {
        let sled = Thing::Item(Item::Sled);
        let mut save = IglooSave {
            shells: Shells::PURSE,
            ..Default::default()
        };
        assert!(!buy_finish(&mut save, sled), "not yours yet");
        save.owned.push(Item::Sled);
        assert!(buy_finish(&mut save, sled) && buy_finish(&mut save, sled));
        assert_eq!(
            Shells::PURSE.checked_sub(save.shells),
            Some(finish_price(600, 1) + finish_price(600, 2))
        );
        show(&mut save, sled, 0);
        assert_eq!(
            (
                best(&save.finishes, sled),
                shown(&save.finishes, sled),
                bought(&save)
            ),
            (2, 0, 2)
        );
        show(&mut save, sled, 8);
        assert_eq!(shown(&save.finishes, sled), 2);
        save.shells = finish_price(600, 3).saturating_sub(1u32);
        assert!(!buy_finish(&mut save, sled) && best(&save.finishes, sled) == 2);
        save.shells = Shells::PURSE;
        while buy_finish(&mut save, sled) {}
        assert_eq!(
            (best(&save.finishes, sled), next(&save, sled)),
            (MOST, None)
        );
        // Taken away by a gift: no longer counted.
        save.owned.clear();
        assert_eq!(bought(&save), 0);
    }

    #[test]
    fn a_bad_entry_is_dropped_never_the_igloo() {
        let file = r#"{"shells": 7, "finishes": {"item:sled": {"best": 99, "shown": 300}, "decor:flag": {"best": 2, "shown": 5},
            "decor:moon": {"best": -1, "shown": 0}, "item:kite": 4, "x": {}}}"#;
        let save: IglooSave = serde_json::from_str(file).unwrap();
        assert_eq!(save.shells, Shells::from(7u32));
        let got: Vec<(&str, u8, u8)> = save
            .finishes
            .iter()
            .map(|(k, f)| (k.as_str(), f.best, f.shown))
            .collect();
        assert_eq!(got, [("decor:flag", 2, 2), ("item:sled", 8, 8)]);
        for bad in ["3", "[1]", "null", "\"x\""] {
            let save: IglooSave =
                serde_json::from_str(&format!(r#"{{"shells": 7, "finishes": {bad}}}"#)).unwrap();
            assert!(save.finishes.is_empty() && save.shells == 7u32);
        }
    }
}
