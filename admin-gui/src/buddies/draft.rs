//! What is being changed for whoever is picked, apart from the screen: the
//! look and the rank as they are and as they will be, the gifts, the list of
//! changes (each can be undone) and the one `Gift` it all travels in. Only
//! what was changed is sent. An edit and a gift of the same thing are never
//! both in it: "Set exactly" is `Edit::purse`, "Give or take" the amounts and
//! the give and take lists.

use std::collections::BTreeMap;

use banada_admin::buddies::Row;
use banada_core::{
    aura::Aura,
    buddy::{Buddy, Card, Glow, Purse, Species, Stage, Standing, Temper, Worn, WornRank, MAX_GIFT},
    ranks::{self, Branch, Envelope},
    shells::{ShellChange, Shells},
};
use banada_ui::{
    buddy::{same_spot, Dressed, Hat},
    Item,
};

/// The most levels a Master can be given here.
pub const MOST_MASTER: u32 = 500;
/// Shells are typed in millions unless another size is picked.
pub const MILLIONS: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rank {
    /// `None`: the animal's own.
    pub branch: Option<Branch>,
    pub level: u32,
    pub prestige: u32,
    pub master: u32,
    pub envelope: Option<Envelope>,
}

impl Rank {
    pub fn of(s: Standing) -> Rank {
        Rank { branch: None, level: s.level.clamp(1, Standing::TOP), prestige: s.prestige.min(Standing::PRESTIGES), master: s.master, envelope: s.envelope }
    }

    pub fn is_master(&self) -> bool {
        self.prestige >= Standing::PRESTIGES
    }

    /// The level that counts: a Master is at the top.
    pub fn top_level(&self) -> u32 {
        ranks::level_of(&Standing { level: self.level, prestige: self.prestige, ..Standing::default() })
    }

    /// Without the branch, which is kept apart from the numbers.
    fn numbers(&self) -> (u32, u32, u32, Option<Envelope>) {
        (self.level, self.prestige, if self.is_master() { self.master } else { 0 }, self.envelope)
    }
}

/// Everything about a buddy that can be set.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Look {
    pub name: String,
    pub species: Species,
    pub alien: bool,
    /// `None`: as old as it really is.
    pub stage: Option<Stage>,
    /// Starborn.
    pub night: bool,
    /// One of the other three looks (1 to 3); 0: none.
    pub look: u8,
    pub glow: Glow,
    pub accent: Glow,
    pub temper: Temper,
    pub aura: Option<Aura>,
    pub hats: Vec<Hat>,
    pub wearing: Option<Hat>,
    pub rank: Rank,
}

impl Look {
    pub fn buddy(&self) -> Buddy {
        Buddy { species: self.species, glow: self.glow, accent: self.accent, temper: self.temper, aura: self.aura }
    }

    /// Shown as Starborn: it is one, or it wears a look.
    pub fn starborn(&self) -> bool {
        self.night || self.look > 0
    }

    pub fn stage(&self, natural: Stage) -> Stage {
        if self.starborn() {
            Stage::Elder
        } else {
            self.stage.unwrap_or(natural)
        }
    }

    /// As Banada draws it.
    pub fn dressed(&self, natural: Stage) -> Dressed {
        let stage = self.stage(natural);
        Dressed {
            hat: self.wearing.filter(|_| stage > Stage::Hatchling),
            night: self.starborn(),
            alien: self.alien,
            look: self.look,
            stage,
            ..Dressed::plain(self.buddy())
        }
    }

    /// The branch whose ranks it goes by. The alien is nobody's animal: the
    /// Army's, unless another is picked.
    pub fn branch(&self) -> Branch {
        self.rank.branch.unwrap_or(self.own_branch())
    }

    pub fn own_branch(&self) -> Branch {
        if self.alien {
            Branch::Army
        } else {
            Branch::of(self.species)
        }
    }

    pub fn rank_name(&self) -> &'static str {
        self.branch().rank(self.rank.top_level())
    }

    /// What the owner's buddy wears for show, on top of `real`.
    pub fn worn(&self, real: Rank) -> Worn {
        let r = self.rank;
        // Banada goes by the real animal unless told otherwise.
        let branch = Some(self.branch()).filter(|b| *b != Branch::of(self.species));
        let rank = (r.numbers() != real.numbers())
            .then_some(WornRank { level: r.level, prestige: r.prestige, master: if r.is_master() { r.master } else { 0 }, envelope: r.envelope });
        Worn { alien: self.alien, look: self.look, branch, rank }
    }

    /// `worn` put over the real one.
    fn put_on(&mut self, worn: Worn, real: Rank) {
        self.alien = worn.alien;
        self.look = worn.look.min(3);
        self.rank = match worn.rank {
            Some(w) => Rank { level: w.level.clamp(1, Standing::TOP), prestige: w.prestige.min(Standing::PRESTIGES), master: w.master, envelope: w.envelope, branch: None },
            None => real,
        };
        self.rank.branch = worn.branch.filter(|b| *b != self.own_branch());
    }
}

/// How it is now, as far as the site knows.
#[derive(Clone, PartialEq, Debug)]
pub struct Base {
    /// `None`: they don't share their buddy.
    pub look: Option<Look>,
    /// Its age by its days.
    pub natural: Stage,
    /// The rank underneath whatever it wears.
    pub real: Rank,
    /// `None`: their Banada is too old to say.
    pub purse: Option<Purse>,
    /// The owner's own buddy.
    pub own: bool,
}

impl Base {
    /// What is known of a friend. Edits still on their way count as made,
    /// except gifts of amounts, so that a second send can't put back what the
    /// first one changed.
    pub fn of(row: &Row, own: bool) -> Base {
        let real = Rank::of(row.standing.unwrap_or_default());
        let purse = row.purse.clone();
        let Some(card) = &row.card else {
            return Base { look: None, natural: Stage::Grown, real, purse, own };
        };
        let mut card: Card = card.clone();
        let mut hats: Vec<Hat> = Hat::ALL.into_iter().filter(|h| row.hats.iter().any(|w| w == h.word())).collect();
        let mut night = card.night.is_some();
        for edit in row.gifts.iter().filter(|(_, got)| !got).filter_map(|(g, _)| g.edit.as_ref()) {
            if let Some(name) = &edit.name {
                card.name.clone_from(name);
            }
            if let Some(buddy) = edit.buddy {
                card.buddy = buddy;
            }
            if edit.set_stage {
                card.grown = edit.stage;
            }
            if let Some(words) = &edit.hats {
                hats = Hat::ALL.into_iter().filter(|h| words.iter().any(|w| w == h.word())).collect();
                card.hat.clone_from(&edit.wearing);
            }
            if let Some(on) = edit.night {
                night = on;
            }
            if let Some(worn) = edit.worn {
                card.worn = Some(worn);
            }
        }
        let wearing = card.hat.as_ref().and_then(|w| Hat::ALL.into_iter().find(|h| h.word() == w));
        if let Some(hat) = wearing.filter(|h| !hats.contains(h)) {
            hats = Hat::ALL.into_iter().filter(|h| *h == hat || hats.contains(h)).collect();
        }
        let b = card.buddy;
        let mut look = Look {
            name: card.name.clone(),
            species: b.species,
            alien: false,
            stage: card.grown,
            night,
            look: 0,
            glow: b.glow,
            accent: b.accent,
            temper: b.temper,
            aura: b.aura,
            hats,
            wearing,
            rank: real,
        };
        if let Some(worn) = card.worn {
            look.put_on(worn, real);
        }
        Base { look: Some(look), natural: card.natural_stage(), real, purse, own }
    }

    pub fn has(&self, item: Item) -> bool {
        let word = word(item);
        self.purse.as_ref().is_some_and(|p| p.owned.contains(&word))
    }
}

/// A Snow Market thing's file word (`bow_tie`).
pub fn word(item: Item) -> String {
    serde_json::to_value(item).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

pub fn item_of(word: &str) -> Option<Item> {
    serde_json::from_value::<Item>(serde_json::Value::String(word.to_owned())).ok()
}

/// The amounts in an igloo, in the order they are listed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Amount {
    Shells,
    Sardines,
    Salmon,
    Jellies,
    Jar,
}

impl Amount {
    pub const TREATS: [Amount; 4] = [Amount::Sardines, Amount::Salmon, Amount::Jellies, Amount::Jar];

    pub fn label(self) -> &'static str {
        match self {
            Amount::Shells => "Shells",
            Amount::Sardines => "Sardines",
            Amount::Salmon => "Salmon",
            Amount::Jellies => "Aurora jellies",
            Amount::Jar => "Treat jar",
        }
    }

    pub fn of(self, p: &Purse) -> u32 {
        match self {
            Amount::Shells => 0,
            Amount::Sardines => p.sardines,
            Amount::Salmon => p.salmon,
            Amount::Jellies => p.jellies,
            Amount::Jar => p.jar,
        }
    }
}

/// What is typed and clicked on the Igloo tab.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Igloo {
    /// Shells to give or take, as typed, and the size picked.
    pub shells: String,
    pub unit: usize,
    pub less: bool,
    /// Treats to give (or, below 0, to take).
    pub sardines: i64,
    pub salmon: i64,
    pub jellies: i64,
    /// "Set exactly" rather than "Give or take".
    pub exact: bool,
    /// The exact numbers: shells as typed (empty: left as they are).
    pub set_shells: String,
    pub set: [u32; 4],
    /// Things to give (`true`) or take.
    pub things: BTreeMap<Item, bool>,
}

impl Igloo {
    fn fresh(purse: Option<&Purse>) -> Igloo {
        let set = purse.map_or([0; 4], |p| Amount::TREATS.map(|a| a.of(p)));
        Igloo {
            shells: String::new(),
            unit: MILLIONS,
            less: false,
            sardines: 0,
            salmon: 0,
            jellies: 0,
            exact: false,
            set_shells: purse.map_or_else(String::new, |p| p.shells.to_string()),
            set,
            things: BTreeMap::new(),
        }
    }

    /// The shells to give or take. `None`: what is typed isn't an amount.
    pub fn change(&self) -> Option<ShellChange> {
        let text = self.shells.trim();
        if text.is_empty() {
            return Some(ShellChange::default());
        }
        let by = Shells::typed(text, self.unit)?;
        Some(ShellChange { less: self.less && !by.is_zero(), by })
    }

    /// The exact shells asked for, at most a full purse.
    pub fn exact_shells(&self, was: Shells) -> Shells {
        let digits: String = self.set_shells.chars().filter(char::is_ascii_digit).take(200).collect();
        digits.parse::<Shells>().map_or(was, |n| n.min(Shells::PURSE))
    }

    pub fn treat(&self, a: Amount) -> i64 {
        match a {
            Amount::Sardines => self.sardines,
            Amount::Salmon => self.salmon,
            Amount::Jellies => self.jellies,
            Amount::Shells | Amount::Jar => 0,
        }
    }

    pub fn set_of(&self, a: Amount) -> u32 {
        Amount::TREATS.iter().position(|t| *t == a).map_or(0, |i| self.set[i])
    }

    /// Give or take: never more taken than they have.
    pub fn put_treat(&mut self, a: Amount, n: i64, purse: Option<&Purse>) {
        let have = purse.map_or(MAX_GIFT, |p| i64::from(a.of(p)));
        let n = n.clamp(-have.min(MAX_GIFT), MAX_GIFT);
        match a {
            Amount::Sardines => self.sardines = n,
            Amount::Salmon => self.salmon = n,
            Amount::Jellies => self.jellies = n,
            Amount::Shells | Amount::Jar => {}
        }
    }

    pub fn put_set(&mut self, a: Amount, n: i64) {
        if let Some(i) = Amount::TREATS.iter().position(|t| *t == a) {
            self.set[i] = u32::try_from(n.clamp(0, MAX_GIFT)).unwrap_or(0);
        }
    }
}

mod change;
mod pretend;
mod send;

pub use change::{Age, Draft, Part};
pub use pretend::{chosen, one_to_a_spot, pretend_base, Extras};
pub use send::{describe, species_label, words, LOOKS};

#[cfg(test)]
use pretend::UNDER_ALIEN;
#[cfg(test)]
mod tests;
