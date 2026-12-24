//! What a click on a tile does, and undoing it.

use banada_core::{
    aura::{Aura, Charm, Colours, Motion, Shape},
    buddy::{Species, Stage, Standing},
    ranks::{Branch, Envelope},
};

use super::*;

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
}
