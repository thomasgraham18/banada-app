//! What can be bought now: each key's price, whether it can be paid, how long
//! until it can, and which one of them calls.

use banada_core::{buddy::Friend, shells::Shells};

use super::words;
use crate::games::{
    bricks::{self as rules, Crew, Ready, Tool},
    save::IglooSave,
};

/// Something with a key of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Buy {
    Hire(Crew),
    /// The next landmark, or the Thaw once the tower stands.
    Build,
    Page,
    Tool(Tool),
}

impl Buy {
    /// What is written in the key's little box.
    pub fn letter(self) -> &'static str {
        match self {
            Buy::Hire(crew) => ["1", "2", "3", "4", "5", "6"][crew as usize],
            Buy::Build => "E",
            Buy::Page => "R",
            Buy::Tool(Tool::Mittens) => "Z",
            Buy::Tool(Tool::IcePick) => "X",
        }
    }
}

/// How many one press hires.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Many {
    #[default]
    One,
    Ten,
    /// Up to where the kind next doubles.
    Double,
    Max,
}

impl Many {
    pub const ALL: [Many; 4] = [Many::One, Many::Ten, Many::Double, Many::Max];

    pub fn label(self) -> &'static str {
        ["1", "10", "Double", "Max"][self as usize]
    }

    pub fn after(self) -> Many {
        Many::ALL[(self as usize + 1) % Many::ALL.len()]
    }

    /// How many of `crew` a press hires, and what they cost together
    /// (`Shells::MAX`: they can't be had). `Max` with nothing affordable
    /// says what one would cost.
    pub fn batch(self, save: &IglooSave, crew: Crew) -> (u32, Shells) {
        let k = match self {
            Many::One => 1,
            Many::Ten => 10,
            Many::Double => rules::to_next_doubling(&save.bricks, crew),
            Many::Max => rules::most(save, crew).max(1),
        };
        (k, rules::crew_price_for(&save.bricks, crew, k))
    }
}

/// The page as it is this frame.
pub(super) struct View<'a> {
    pub save: IglooSave,
    pub friends: &'a [Friend],
    pub visitors: usize,
    /// A flurry is on.
    pub flurry: bool,
    pub many: Many,
    /// The buddy's age, 0 to 3.
    pub stage: u32,
    pub moves: bool,
    pub time: f64,
}

/// What a key says.
pub(super) struct Deal {
    pub face: String,
    /// The face is a price: a shell stands before it.
    pub shell: bool,
    pub can: bool,
    pub under: Option<String>,
}

impl Deal {
    fn word(face: &str, can: bool) -> Deal {
        Deal { face: face.to_owned(), shell: false, can, under: None }
    }
}

impl View<'_> {
    pub fn rate(&self) -> Shells {
        rules::rate(&self.save, self.visitors, self.flurry)
    }

    /// "in 7 h 16 min", when it can't be paid yet and something is earning.
    fn soon(&self, price: Shells) -> Option<String> {
        // Nothing earning, or paid already: nothing to wait for.
        rules::wait(&self.save, price, self.visitors).filter(|minutes| *minutes > 0)?;
        words::until(self.save.shells, price, self.rate()).map(|m| format!("in {}", words::wait(m)))
    }

    fn price(&self, price: Shells) -> Deal {
        if price == Shells::MAX {
            return Deal::word("Too many", false);
        }
        Deal { face: words::on_key(price), shell: true, can: self.save.shells >= price, under: self.soon(price) }
    }

    /// The tower stands: what is built next is a new Winter.
    pub fn thaws(&self) -> bool {
        rules::can_thaw(&self.save.bricks)
    }

    /// Minutes of work the next page still waits for.
    pub fn work_left(&self) -> f64 {
        match rules::page_ready(&self.save) {
            Ready::No { ms_left, .. } => ms_left as f64 / 60_000.0,
            _ => 0.0,
        }
    }

    fn page(&self) -> Deal {
        let price = rules::page_price(&self.save.bricks);
        let left = self.work_left();
        let paid = self.save.shells >= price;
        let can = rules::page_ready(&self.save) == Ready::Yes;
        let under = match words::until(self.save.shells, price, self.rate()) {
            _ if can => None,
            _ if paid => Some(left),
            Some(minutes) => Some(minutes.max(left)),
            None => None,
        };
        Deal { face: words::on_key(price), shell: true, can, under: under.map(|m| format!("in {}", words::wait(m))) }
    }

    /// `None`: there is no key.
    pub fn deal(&self, buy: Buy) -> Option<Deal> {
        let save = &self.save;
        match buy {
            Buy::Hire(crew) => rules::crew_shows(save, crew).then(|| self.price(self.many.batch(save, crew).1)),
            Buy::Build if self.thaws() => Some(Deal::word("Thaw", true)),
            Buy::Build => rules::next(&save.bricks, self.friends).map(|(_, price)| self.price(price)),
            Buy::Page => (save.bricks.pages < rules::PAGES).then(|| self.page()),
            Buy::Tool(tool) => Some(rules::tool_price(save, tool).map_or_else(|| Deal::word("Best", false), |p| self.price(p))),
        }
    }

    /// One thing calls, never two: a page that can be signed, else what can
    /// be built.
    pub fn lit(&self) -> Option<Buy> {
        if rules::page_ready(&self.save) == Ready::Yes {
            return Some(Buy::Page);
        }
        let land = self.thaws() || self.deal(Buy::Build).is_some_and(|d| d.can);
        land.then_some(Buy::Build)
    }

    /// The kind that pays for itself soonest, of those the purse can pay now:
    /// Hunter's paw is on its row.
    pub fn hunters(&self) -> Option<Crew> {
        Crew::ALL
            .into_iter()
            .filter(|c| rules::crew_shows(&self.save, *c))
            .filter_map(|crew| {
                let (k, price) = self.many.batch(&self.save, crew);
                let gain = rules::gain_of(&self.save, crew, k, self.visitors);
                (price <= self.save.shells && !gain.is_zero()).then(|| (price.roughly() / gain.roughly(), crew))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, crew)| crew)
    }
}
