//! The rare hands of a finished round: counted into the little book once, and
//! the words they are called out with. The rules are `banada_core::rare`.

use banada_core::{
    blackjack::{Hand, Table},
    rare::{found, Rare},
};

use crate::games::save::IglooSave;

/// The rare hands on a table, the rarest first; none before it is over.
pub fn on(table: &Table) -> Vec<Rare> {
    if !table.over() {
        return Vec::new();
    }
    let places: Vec<&[Hand]> = table.rounds().map(|r| r.hands.as_slice()).collect();
    table.round.as_ref().map_or_else(Vec::new, |r| found(&places, &r.dealer))
}

/// Put a round's rare hands in the book. Once a round: in the same save as
/// what ends it, or by a marker of the caller's own.
pub fn note(save: &mut IglooSave, found: &[Rare]) {
    for rare in found {
        let times = save.rare_hands.entry(rare.word().to_owned()).or_default();
        *times = times.saturating_add(1);
    }
}

/// Something was done at the solo table, `before` as it was: a table that
/// ended just now goes into the book, so a restart finds it counted.
pub fn solo(save: &mut IglooSave, before: &Table) {
    if save.table != *before && !before.rounds().eq(save.table.rounds()) {
        let round = on(&save.table);
        note(save, &round);
    }
}

/// The book as it was before this table ended, for the screen: until the
/// result is said, the count would tell what is still to be turned over.
pub fn unsaid(shown: &mut IglooSave, table: &Table) {
    take_out(shown, &on(table));
}

/// The book without `found`, which `note` has counted and nothing told yet.
pub fn take_out(shown: &mut IglooSave, found: &[Rare]) {
    for rare in found {
        if let Some(times) = shown.rare_hands.get_mut(rare.word()) {
            *times = times.saturating_sub(1);
        }
    }
}

/// How many of the twelve are in the book.
pub fn have(save: &IglooSave) -> usize {
    Rare::ALL.iter().filter(|r| save.found(**r) > 0).count()
}

/// The call-out over a round's result.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Called {
    pub name: &'static str,
    pub under: String,
}

/// What to call out for `found` (from `on`), once `note` has counted them:
/// the rarest, and the next one in passing.
pub fn called(save: &IglooSave, found: &[Rare]) -> Option<Called> {
    let first = *found.first()?;
    let mut under = match save.found(first) {
        0 | 1 => "New in your book".to_owned(),
        times => format!("{times} times now"),
    };
    if let Some(next) = found.get(1) {
        under = format!("{under} · and {}", next.name());
    }
    Some(Called { name: first.name(), under })
}

#[cfg(test)]
mod tests {
    use banada_core::blackjack::{self as rules, Stake};

    use super::*;

    /// Three sevens against nineteen, stood on: a Good Catch.
    fn sevens() -> (IglooSave, Table) {
        let mut save = IglooSave { shells: 100u32.into(), ..Default::default() };
        rules::set_up(&mut save, Stake::Shells(25), &[9, 8], &[&[6, 19, 45]]);
        let before = save.table.clone();
        rules::stand(&mut save);
        (save, before)
    }

    #[test]
    fn a_round_is_counted_once_when_it_ends_and_called_by_its_count() {
        let (mut save, before) = sevens();
        solo(&mut save, &before);
        assert_eq!((save.found(Rare::GoodCatch), have(&save)), (1, 1));
        // Nothing happens to a table that is already over.
        let over = save.table.clone();
        solo(&mut save, &over);
        assert_eq!(save.found(Rare::GoodCatch), 1);
        let round = on(&save.table);
        assert_eq!(called(&save, &round), Some(Called { name: "Good Catch", under: "New in your book".into() }));
        note(&mut save, &[Rare::GoodCatch, Rare::GoodCatch, Rare::GoodCatch]);
        assert_eq!(called(&save, &[Rare::GoodCatch, Rare::ThinIce]).map(|c| c.under), Some("4 times now · and Thin Ice".to_owned()));
        assert_eq!(called(&save, &[]), None);
    }

    #[test]
    fn the_book_on_screen_waits_for_the_result() {
        let (mut save, before) = sevens();
        solo(&mut save, &before);
        let mut shown = save.clone();
        unsaid(&mut shown, &save.table);
        assert_eq!((have(&shown), have(&save)), (0, 1));
    }
}
