//! The changes as they are listed, the one gift that sends them, and what a
//! gift says it does.

use banada_core::{
    buddy::{Edit, Gift, Purse, Species, Stage, NAME_CHARS},
    shells::Shells,
};

use super::*;

impl Draft {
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
