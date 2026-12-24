//! What is being changed for whoever is picked, apart from the screen: the
//! look and the rank as they are and as they will be, the gifts, the list of
//! changes (each can be undone) and the one `Gift` it all travels in. Only
//! what was changed is sent. An edit and a gift of the same thing are never
//! both in it: "Set exactly" is `Edit::purse`, "Give or take" the amounts and
//! the give and take lists.

use std::collections::BTreeMap;

use banada_admin::buddies::Row;
use banada_core::{
    aura::{Aura, Charm, Colours, Motion, Shape},
    buddy::{Buddy, Card, Edit, Gift, Glow, Purse, Species, Stage, Standing, Temper, Worn, WornRank, MAX_GIFT, NAME_CHARS},
    pretend::{hat_word, Chosen},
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

/// How old a tile makes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Age {
    Real,
    Stage(Stage),
    Starborn,
    /// One of the other three looks.
    Look(u8),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Draft {
    pub base: Base,
    pub look: Option<Look>,
    pub igloo: Igloo,
}

/// What one change is, to undo it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Name,
    Animal,
    Age,
    Glow,
    Accent,
    Temper,
    Aura,
    Hat,
    Hats,
    Rank,
    Gift(Amount),
    Set(Amount),
    Thing(Item),
}

impl Draft {
    pub fn new(base: Base) -> Draft {
        Draft { look: base.look.clone(), igloo: Igloo::fresh(base.purse.as_ref()), base }
    }

    /// The site has something new: what wasn't touched follows it, what was
    /// stays as it was picked.
    pub fn rebase(&mut self, new: Base) {
        if new == self.base {
            return;
        }
        let mut next = Draft::new(new);
        if let (Some(mine), Some(was), Some(to)) = (&self.look, &self.base.look, &mut next.look) {
            macro_rules! keep {
                ($($field:ident),+) => {
                    $(if mine.$field != was.$field {
                        to.$field.clone_from(&mine.$field);
                    })+
                };
            }
            keep!(name, species, alien, stage, night, look, glow, accent, temper, aura, hats, wearing, rank);
        }
        let old = Igloo::fresh(self.base.purse.as_ref());
        let mine = &self.igloo;
        let to = &mut next.igloo;
        (to.shells, to.unit, to.less) = (mine.shells.clone(), mine.unit, mine.less);
        (to.sardines, to.salmon, to.jellies, to.exact) = (mine.sardines, mine.salmon, mine.jellies, mine.exact);
        if mine.set_shells != old.set_shells {
            to.set_shells.clone_from(&mine.set_shells);
        }
        for i in 0..4 {
            if mine.set[i] != old.set[i] {
                to.set[i] = mine.set[i];
            }
        }
        // A thing that has arrived is no change any more.
        to.things = mine.things.iter().filter(|(item, give)| next.base.has(**item) != **give).map(|(a, b)| (*a, *b)).collect();
        *self = next;
    }

    pub fn clear(&mut self) {
        let exact = self.igloo.exact;
        *self = Draft::new(self.base.clone());
        self.igloo.exact = exact;
    }

    // ------------------------------------------------- What a click does ---

    pub fn pick_age(&mut self, age: Age) {
        let natural = self.base.natural;
        let was = self.base.look.clone();
        let (Some(look), Some(was)) = (&mut self.look, was) else { return };
        match age {
            Age::Real => (look.stage, look.night, look.look) = (None, false, 0),
            // Its own age again is no change.
            Age::Stage(s) => (look.stage, look.night, look.look) = ((s != natural || was.stage.is_some()).then_some(s), false, 0),
            Age::Starborn => (look.night, look.look, look.stage) = (true, 0, was.stage),
            // Worn for show: the real age stays underneath.
            Age::Look(n) => (look.look, look.night, look.stage) = (n.min(3), was.night, was.stage),
        }
    }

    /// `None`: the alien, which leaves the real animal underneath.
    pub fn pick_animal(&mut self, species: Option<Species>) {
        let Some(look) = &mut self.look else { return };
        match species {
            None => look.alien = true,
            Some(s) => (look.alien, look.species) = (false, s),
        }
        if look.rank.branch == Some(look.own_branch()) {
            look.rank.branch = None;
        }
    }

    /// Change its aura, giving it one first if it has none.
    fn aura(&mut self, seed: &str, change: impl FnOnce(&mut Aura)) {
        let was = self.base.look.as_ref().and_then(|l| l.aura);
        let Some(look) = &mut self.look else { return };
        let mut aura = look.aura.unwrap_or_else(|| Aura::of(seed));
        change(&mut aura);
        let aura = aura.tidy();
        // Back to how it is: its own number of strands comes back too.
        look.aura = Some(was.filter(|w| Aura { strands: aura.strands, ..*w } == aura).unwrap_or(aura));
    }

    pub fn aura_shape(&mut self, seed: &str, shape: Shape) {
        self.aura(seed, |a| {
            a.shape = shape;
            a.strands = match shape {
                Shape::Blizzard => 6,
                Shape::Flare => 9,
                Shape::Shockwave | Shape::Bolts => 2,
            };
        });
    }

    pub fn aura_colours(&mut self, seed: &str, v: Colours) {
        self.aura(seed, |a| a.colours = v);
    }

    pub fn aura_charm(&mut self, seed: &str, v: Charm) {
        self.aura(seed, |a| a.charm = v);
    }

    pub fn aura_motion(&mut self, seed: &str, v: Motion) {
        self.aura(seed, |a| a.motion = v);
    }

    pub fn aura_pace(&mut self, seed: &str, v: u8) {
        self.aura(seed, |a| a.pace = v);
    }

    /// Another aura altogether.
    pub fn roll_aura(&mut self, seed: &str) {
        if let Some(look) = &mut self.look {
            look.aura = Some(Aura::of(seed));
        }
    }

    /// Put a hat on (giving it first), or none.
    pub fn wear(&mut self, hat: Option<Hat>) {
        let owned = self.base.look.as_ref().map(|l| l.hats.clone()).unwrap_or_default();
        let Some(look) = &mut self.look else { return };
        // One that was only given to try on goes back.
        if let Some(was) = look.wearing.filter(|w| !owned.contains(w)) {
            look.hats.retain(|h| *h != was);
        }
        look.wearing = hat;
        if let Some(hat) = hat.filter(|h| !look.hats.contains(h)) {
            look.hats.push(hat);
        }
        look.hats = Hat::ALL.into_iter().filter(|h| look.hats.contains(h)).collect();
    }

    /// The switch under "Hats it owns".
    pub fn own_hat(&mut self, hat: Hat) {
        let Some(look) = &mut self.look else { return };
        if look.hats.contains(&hat) {
            look.hats.retain(|h| *h != hat);
            look.wearing = look.wearing.filter(|h| *h != hat);
        } else {
            look.hats.push(hat);
        }
        look.hats = Hat::ALL.into_iter().filter(|h| look.hats.contains(h)).collect();
    }

    pub fn prestige(&mut self, n: u32) {
        let Some(look) = &mut self.look else { return };
        look.rank.prestige = n.min(Standing::PRESTIGES);
        if !look.rank.is_master() {
            (look.rank.envelope, look.rank.master) = (None, 0);
        }
    }

    pub fn level(&mut self, n: i64) {
        if let Some(look) = &mut self.look {
            look.rank.level = u32::try_from(n.clamp(1, i64::from(Standing::TOP))).unwrap_or(1);
        }
    }

    pub fn master(&mut self, n: i64) {
        let most = i64::from(MOST_MASTER.max(self.base.real.master));
        if let Some(look) = &mut self.look {
            look.rank.master = u32::try_from(n.clamp(0, most)).unwrap_or(0);
        }
    }

    pub fn branch(&mut self, branch: Branch) {
        if let Some(look) = &mut self.look {
            look.rank.branch = Some(branch).filter(|b| *b != look.own_branch());
        }
    }

    /// An envelope is only a Master's.
    pub fn envelope(&mut self, envelope: Option<Envelope>) {
        if let Some(look) = &mut self.look {
            look.rank.envelope = envelope;
            if envelope.is_some() {
                look.rank.prestige = Standing::PRESTIGES;
            }
        }
    }

    pub fn back_to_real_rank(&mut self) {
        let real = self.base.real;
        if let Some(look) = &mut self.look {
            look.rank = real;
        }
    }

    pub fn thing(&mut self, item: Item) {
        if self.igloo.things.remove(&item).is_none() {
            let give = !self.base.has(item);
            self.igloo.things.insert(item, give);
        }
    }

    pub fn undo(&mut self, part: Part) {
        let fresh = Igloo::fresh(self.base.purse.as_ref());
        let was = self.base.look.clone();
        match part {
            Part::Gift(Amount::Shells) => (self.igloo.shells, self.igloo.less) = (String::new(), false),
            Part::Gift(a) => self.igloo.put_treat(a, 0, None),
            Part::Set(Amount::Shells) => self.igloo.set_shells = fresh.set_shells,
            Part::Set(a) => {
                let n = fresh.set_of(a);
                self.igloo.put_set(a, i64::from(n));
            }
            Part::Thing(item) => {
                self.igloo.things.remove(&item);
            }
            _ => {
                let (Some(look), Some(was)) = (&mut self.look, was) else { return };
                match part {
                    Part::Name => look.name = was.name,
                    Part::Animal => (look.species, look.alien) = (was.species, was.alien),
                    Part::Age => (look.stage, look.night, look.look) = (was.stage, was.night, was.look),
                    Part::Glow => look.glow = was.glow,
                    Part::Accent => look.accent = was.accent,
                    Part::Temper => look.temper = was.temper,
                    Part::Aura => look.aura = was.aura,
                    Part::Hat | Part::Hats => (look.wearing, look.hats) = (was.wearing, was.hats),
                    Part::Rank => look.rank = was.rank,
                    Part::Gift(_) | Part::Set(_) | Part::Thing(_) => {}
                }
            }
        }
    }

    // ------------------------------------------------------ What changed ---

    /// The purse as it is to be, under "Set exactly".
    fn wanted(&self, purse: &Purse) -> Purse {
        let mut p = purse.clone();
        p.shells = self.igloo.exact_shells(purse.shells);
        [p.sardines, p.salmon, p.jellies, p.jar] = self.igloo.set;
        p
    }

    /// Every change, in the order of the tabs, as a chip says it.
    pub fn changes(&self) -> Vec<(Part, String)> {
        let mut out = Vec::new();
        let mut add = |part, words: String| out.push((part, words));
        if let (Some(a), Some(b)) = (&self.base.look, &self.look) {
            let name = b.name.trim();
            if !name.is_empty() && name != a.name {
                add(Part::Name, format!("Name: {name}"));
            }
            if (a.species, a.alien) != (b.species, b.alien) {
                add(Part::Animal, if b.alien { "Alien".into() } else { species_label(b.species).into() });
            }
            if (a.stage, a.night, a.look) != (b.stage, b.night, b.look) {
                let words = match b.look {
                    0 if b.night => "Starborn",
                    0 => b.stage.map_or("Its real age", Stage::label),
                    n => LOOKS[usize::from(n.min(3))],
                };
                add(Part::Age, words.into());
            }
            if a.glow != b.glow {
                add(Part::Glow, format!("{} glow", b.glow.label()));
            }
            if a.accent != b.accent {
                add(Part::Accent, format!("{} second colour", b.accent.label()));
            }
            if a.temper != b.temper {
                add(Part::Temper, b.temper.label().into());
            }
            if let Some(aura) = b.aura.filter(|_| a.aura != b.aura) {
                add(Part::Aura, format!("Aura: {}", aura.shape.label()));
            }
            if a.wearing != b.wearing {
                add(Part::Hat, b.wearing.map_or_else(|| "No hat on".into(), |h| format!("Wears the {}", h.label().to_lowercase())));
            }
            let got = b.hats.iter().filter(|h| !a.hats.contains(h) && Some(**h) != b.wearing).map(|h| format!("+ {}", h.label()));
            let gone = a.hats.iter().filter(|h| !b.hats.contains(h)).map(|h| format!("\u{2212} {}", h.label()));
            let hats: Vec<String> = got.chain(gone).collect();
            if !hats.is_empty() {
                add(Part::Hats, hats.join(", "));
            }
            if a.rank != b.rank {
                add(Part::Rank, if b.rank.envelope.is_some() { "Rank: classified".into() } else { format!("Rank: {}", b.rank_name()) });
            }
        }
        match (&self.base.purse, self.igloo.exact) {
            (Some(purse), true) => {
                let wanted = self.wanted(purse);
                if wanted.shells != purse.shells {
                    add(Part::Set(Amount::Shells), format!("Shells: {}", words(wanted.shells)));
                }
                for a in Amount::TREATS {
                    if a.of(&wanted) != a.of(purse) {
                        add(Part::Set(a), format!("{}: {}", a.label(), a.of(&wanted)));
                    }
                }
            }
            _ => {
                if let Some(c) = self.igloo.change().filter(|c| !c.is_zero()) {
                    add(Part::Gift(Amount::Shells), format!("{}{} shells", sign(c.less), words(c.by)));
                }
                for a in [Amount::Sardines, Amount::Salmon, Amount::Jellies] {
                    let n = self.igloo.treat(a);
                    if n != 0 {
                        add(Part::Gift(a), format!("{}{} {}", sign(n < 0), n.unsigned_abs(), a.label().to_lowercase()));
                    }
                }
            }
        }
        for (item, give) in &self.igloo.things {
            add(Part::Thing(*item), format!("{} {}", if *give { "Gives" } else { "Takes" }, item.label().to_lowercase()));
        }
        out
    }

    /// The one gift that sends every change. `None`: nothing to send, or what
    /// is typed isn't an amount.
    pub fn gift(&self) -> Option<Gift> {
        let mut gift = Gift::default();
        let mut edit = Edit::default();
        if let (Some(was), Some(now)) = (&self.base.look, &self.look) {
            let name = now.name.trim();
            edit.name = (!name.is_empty() && name != was.name).then(|| name.chars().take(NAME_CHARS).collect());
            edit.buddy = (now.buddy() != was.buddy()).then(|| now.buddy());
            edit.set_stage = now.stage != was.stage;
            edit.stage = now.stage.filter(|_| edit.set_stage);
            if now.hats != was.hats || now.wearing != was.wearing {
                edit.hats = Some(now.hats.iter().map(|h| h.word().to_owned()).collect());
                edit.wearing = now.wearing.map(|h| h.word().to_owned());
            }
            edit.night = (now.night != was.night).then_some(now.night);
            // Only the owner's own buddy wears things for show; all of it goes.
            if self.base.own {
                let worn = now.worn(self.base.real);
                edit.worn = (worn != was.worn(self.base.real)).then_some(worn);
            }
        }
        // Set exactly: the whole igloo goes, unless no number differs.
        let exact = self.base.purse.as_ref().filter(|_| self.igloo.exact).map(|p| (self.wanted(p), p));
        let numbers = exact.as_ref().is_some_and(|(wanted, was)| wanted != *was);
        let things = |give: bool| self.igloo.things.iter().filter(|(_, g)| **g == give).map(|(i, _)| word(*i)).collect::<Vec<_>>();
        if numbers {
            let (mut purse, _) = exact?;
            purse.owned.retain(|w| !things(false).contains(w));
            purse.owned.extend(things(true).into_iter().filter(|w| !purse.owned.contains(w)).collect::<Vec<_>>());
            edit.purse = Some(purse);
        } else {
            if !self.igloo.exact || self.base.purse.is_none() {
                gift.shells = self.igloo.change()?;
                (gift.sardines, gift.salmon, gift.jellies) = (self.igloo.sardines, self.igloo.salmon, self.igloo.jellies);
            }
            (gift.give, gift.take) = (things(true), things(false));
        }
        gift.edit = (edit != Edit::default()).then_some(edit);
        (!gift.is_empty()).then_some(gift)
    }
}

fn sign(less: bool) -> &'static str {
    if less {
        "\u{2212}"
    } else {
        "+"
    }
}

/// Shells in full under a billion, then "46.4 billion".
pub fn words(n: Shells) -> String {
    if n >= 1_000_000_000u32 {
        return n.long();
    }
    banada_ui::format::thousands(n.up_to_u32())
}

pub const LOOKS: [&str; 4] = ["Plain", "Northern lights", "Black and white", "Galaxy"];

/// The names short enough for a tile.
pub fn species_label(s: Species) -> &'static str {
    match s {
        Species::Nessie => "Nessie",
        Species::Sloth => "Ground sloth",
        other => other.label(),
    }
}

/// What a gift does, in a few words: "+50 shells, −1 sardine, gives Little sled".
pub fn describe(g: &Gift) -> String {
    let mut parts = Vec::new();
    if !g.shells.is_zero() {
        parts.push(format!("{}{} shells", sign(g.shells.less), words(g.shells.by)));
    }
    for (n, one, many) in [
        (g.sardines, "sardine", "sardines"),
        (g.salmon, "salmon", "salmon"),
        (g.jellies, "aurora jelly", "aurora jellies"),
    ] {
        if n != 0 {
            parts.push(format!("{}{} {}", sign(n < 0), n.unsigned_abs(), if n.abs() == 1 { one } else { many }));
        }
    }
    let label = |w: &String| item_of(w).map_or_else(|| w.replace('_', " "), |i| i.label().to_owned());
    if !g.give.is_empty() {
        parts.push(format!("gives {}", g.give.iter().map(label).collect::<Vec<_>>().join(", ")));
    }
    if !g.take.is_empty() {
        parts.push(format!("takes {}", g.take.iter().map(label).collect::<Vec<_>>().join(", ")));
    }
    if let Some(e) = &g.edit {
        if let Some(name) = &e.name {
            parts.push(format!("name {name}"));
        }
        if let Some(b) = &e.buddy {
            parts.push(format!("{}, {} glow, {}", species_label(b.species), b.glow.label().to_lowercase(), b.temper.label().to_lowercase()));
        }
        if e.set_stage {
            parts.push(e.stage.map_or_else(|| "its real age".to_owned(), |s| s.label().to_lowercase()));
        }
        if e.hats.is_some() {
            parts.push("hats".to_owned());
        }
        if let Some(p) = &e.purse {
            parts.push(format!("igloo set to {} shells", words(p.shells)));
        }
        if let Some(on) = e.night {
            parts.push(format!("Starborn {}", if on { "on" } else { "off" }));
        }
        if let Some(w) = e.worn {
            let mut wears = Vec::new();
            if w.alien {
                wears.push("the alien");
            }
            if w.look > 0 {
                wears.push(LOOKS[usize::from(w.look.min(3))]);
            }
            if w.branch.is_some() || w.rank.is_some() {
                wears.push("a rank");
            }
            parts.push(if wears.is_empty() { "takes off what was worn for show".to_owned() } else { format!("wears {}", wears.join(", ")) });
        }
    }
    let mut out = parts.join(", ");
    if let Some(first) = out.chars().next() {
        out.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
    }
    out
}

// ------------------------------------------------------ The pretend friend ---

/// The animal the alien borrows the ages and moves of: one on two legs.
const UNDER_ALIEN: Species = Species::Yeti;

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
mod tests;
