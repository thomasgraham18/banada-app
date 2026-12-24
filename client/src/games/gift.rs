//! The owner's gifts from Banada Admin's Buddies page: shells, treats and
//! Snow Market things given or taken away. They come with the friends'
//! lineup (`services::friends`); each is put in once, by its id, and taking
//! never goes below nothing.

use banada_core::{
    buddy::{Gift, Purse},
    shells::Shells,
};
use banada_ui::Item;

use super::{market, save::IglooSave};

/// Gift ids remembered as put in.
const REMEMBERED: usize = 200;

/// What the owner sees of this igloo.
pub fn purse(save: &IglooSave) -> Purse {
    let owned = save.owned.iter().filter_map(|i| word(*i)).collect();
    Purse {
        shells: save.shown(),
        sardines: save.sardines,
        salmon: save.salmon,
        jellies: save.jellies,
        jar: save.jar,
        owned,
    }
}

fn word(item: Item) -> Option<String> {
    match serde_json::to_value(item).ok()? {
        serde_json::Value::String(w) => Some(w),
        _ => None,
    }
}

fn item(word: &str) -> Option<Item> {
    serde_json::from_value(serde_json::Value::String(word.to_owned())).ok()
}

fn add(n: &mut u32, by: i64) {
    let now = (i64::from(*n) + by).clamp(0, i64::from(u32::MAX));
    *n = u32::try_from(now).unwrap_or(0);
}

/// Put `gift` in, unless it already was. Returns what it gave, in words, for
/// the player's note ("" when it only took something away); `None` when it
/// was already in.
pub fn apply(save: &mut IglooSave, gift: &Gift) -> Option<String> {
    if save.gifts.contains(&gift.id) {
        return None;
    }
    save.gifts.push(gift.id.clone());
    let over = save.gifts.len().saturating_sub(REMEMBERED);
    save.gifts.drain(..over);
    let before = save.shells;
    gift.shells.apply(&mut save.shells);
    let came = save.shells.saturating_sub(before);
    add(&mut save.sardines, gift.sardines);
    add(&mut save.salmon, gift.salmon);
    add(&mut save.jellies, gift.jellies);
    let mut given: Vec<String> = Vec::new();
    let mut count = |n: i64, one: &str, many: &str| {
        if n > 0 {
            given.push(if n == 1 {
                format!("1 {one}")
            } else {
                format!("{n} {many}")
            });
        }
    };
    count(gift.sardines, "sardine", "sardines");
    count(gift.salmon, "salmon", "salmon");
    count(gift.jellies, "aurora jelly", "aurora jellies");
    if !came.is_zero() {
        given.insert(0, came.count());
    }
    for thing in gift.give.iter().filter_map(|w| item(w)) {
        if !save.owned.contains(&thing) {
            save.owned.push(thing);
            market::note_got(save, thing, &crate::services::local_date());
            given.push(thing.label().to_lowercase());
        }
    }
    for thing in gift.take.iter().filter_map(|w| item(w)) {
        save.owned.retain(|i| *i != thing);
        save.out.retain(|i| *i != thing);
        save.got_on.retain(|(i, _)| *i != thing);
        if thing == Item::FloeColours {
            save.floe = None;
        }
    }
    // The testing editor's exact contents, after anything given or taken.
    if let Some(exact) = gift.edit.as_ref().and_then(|e| e.purse.as_ref()) {
        (
            save.shells,
            save.sardines,
            save.salmon,
            save.jellies,
            save.jar,
        ) = (
            exact.shells,
            exact.sardines,
            exact.salmon,
            exact.jellies,
            exact.jar,
        );
        // What was set aside is part of those shells: nothing comes back.
        if let Some(pending) = &mut save.village.pending {
            pending.held = Shells::ZERO;
        }
        save.owned = exact.owned.iter().filter_map(|w| item(w)).collect();
        let owned = &save.owned;
        save.out.retain(|i| owned.contains(i));
        save.got_on.retain(|(i, _)| owned.contains(i));
        if !save.owned.contains(&Item::FloeColours) {
            save.floe = None;
        }
    }
    Some(given.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_sets_the_igloo_exactly() {
        let mut save = IglooSave {
            shells: 900u32.into(),
            jar: 3,
            owned: vec![Item::BowTie, Item::FloeColours],
            out: vec![Item::BowTie],
            ..IglooSave::default()
        };
        save.floe = Some(banada_core::buddy::Glow::Mint);
        let purse = Purse {
            shells: 5u32.into(),
            salmon: 2,
            jar: 40,
            owned: vec!["sled".into()],
            ..Purse::default()
        };
        let edit = banada_core::buddy::Edit {
            purse: Some(purse),
            ..Default::default()
        };
        let gift = Gift {
            id: "e1".into(),
            edit: Some(edit),
            ..Gift::default()
        };
        assert_eq!(apply(&mut save, &gift).as_deref(), Some(""), "quietly");
        assert_eq!((save.shells, save.salmon, save.jar), (5u32.into(), 2, 40));
        assert_eq!(save.owned, [Item::Sled]);
        assert!(save.out.is_empty() && save.floe.is_none());
    }

    /// The site and Banada Admin keep a thing by its word, so a newer app's
    /// things pass through them; an app that doesn't know one leaves it out.
    #[test]
    fn every_thing_travels_and_unknown_ones_are_left_out() {
        let owned: Vec<String> = Item::ALL.iter().filter_map(|i| word(*i)).collect();
        let mut newer = owned.clone();
        newer.push("jetpack".into());
        let purse_of = |owned: &[String]| Purse {
            owned: owned.to_vec(),
            ..Purse::default()
        };
        assert_eq!(purse_of(&newer).tidy().owned, newer);
        let gift = Gift {
            id: "n1".into(),
            give: newer.clone(),
            ..Gift::default()
        }
        .cleaned()
        .unwrap();
        let mut save = IglooSave::default();
        apply(&mut save, &gift);
        assert_eq!(save.owned.len(), Item::ALL.len());
        assert_eq!(save.got_on.len(), 6, "the monthly things");
        let edit = banada_core::buddy::Edit {
            purse: Some(purse_of(&["jetpack".into(), "paper_star".into()])),
            ..Default::default()
        };
        apply(
            &mut save,
            &Gift {
                id: "n2".into(),
                edit: Some(edit),
                ..Gift::default()
            },
        );
        assert_eq!(
            (save.owned.clone(), save.got_on.len()),
            (vec![Item::PaperStar], 1)
        );
        assert_eq!(purse(&save).owned, ["paper_star"]);
    }

    #[test]
    fn a_gift_counts_once_and_taking_stops_at_nothing() {
        let mut save = IglooSave {
            shells: 30u32.into(),
            sardines: 1,
            owned: vec![Item::BowTie, Item::FloeColours],
            out: vec![Item::BowTie],
            ..IglooSave::default()
        };
        save.floe = Some(banada_core::buddy::Glow::Mint);
        let gift = Gift {
            id: "g1".into(),
            shells: 50.into(),
            sardines: -5,
            jellies: 1,
            give: vec!["sled".into(), "bow_tie".into(), "no_such_thing".into()],
            take: vec!["floe_colours".into()],
            ..Gift::default()
        };
        assert_eq!(
            apply(&mut save, &gift).as_deref(),
            Some("50 shells, 1 aurora jelly, little sled")
        );
        assert_eq!(
            (save.shells, save.sardines, save.jellies),
            (80u32.into(), 0, 1)
        );
        assert_eq!(save.owned, [Item::BowTie, Item::Sled]);
        assert_eq!(save.floe, None);
        assert_eq!(apply(&mut save, &gift), None, "only once");
        assert_eq!(save.shells, 80);
        let take = Gift {
            id: "g2".into(),
            shells: (-1000).into(),
            take: vec!["bow_tie".into()],
            ..Gift::default()
        };
        assert_eq!(apply(&mut save, &take).as_deref(), Some(""));
        assert_eq!(save.shells, 0);
        assert!(save.out.is_empty() && save.owned == [Item::Sled]);
        assert_eq!(purse(&save).owned, ["sled"]);
    }
}
