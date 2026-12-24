//! The ice of Brick by Brick: the pink cube of 27 bricks, the igloo arch round
//! it, the buddies, and the loose bricks to play with. It draws, hears presses
//! and keeps its own weight and movement; it knows no save, no price and no
//! rule. Loose bricks never earn anything.

use banada_ui::buddy::Dressed;
use eframe::egui::{self, Color32, Pos2, Rect};

use crate::games::bricks::Landmark;

/// A block of the arch.
#[derive(Clone, PartialEq)]
pub(super) struct Block {
    pub landmark: Landmark,
    pub built: bool,
    /// The one that is built next.
    pub next: bool,
}

/// Who stands on the ice: the player's own buddy first, then friends.
#[derive(Clone)]
pub(super) struct Bud {
    /// Which one, for as long as they stay.
    pub key: String,
    pub dressed: Dressed,
    pub friend: bool,
}

/// What the player did on the ice this frame.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Did {
    /// The cube was hit here. The page counts it and answers with `hit`.
    Tapped(Pos2),
    /// A buddy was clicked (its key).
    Bud(String),
    /// A brick flew into a buddy.
    Bumped(String),
    /// A block of the arch was clicked.
    Block(usize),
}

/// What on the ice the pointer is over, for its tip.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Over {
    Block(usize),
    Bud(String),
}

/// What the page tells the ice each frame.
pub(super) struct Now<'a> {
    pub blocks: &'a [Block],
    pub buds: &'a [Bud],
    /// Bricks out of the cube, 0 to 20.
    pub meter: u32,
    /// How much of a flurry is left, 0 to 1. `None`: none is on.
    pub flurry: Option<f32>,
    /// Points a drawing unit.
    pub unit: f32,
    /// Room kept free at the top for the income, in points.
    pub head: f32,
    pub moves: bool,
    /// The Winter, for the lanterns' colour.
    pub night: u32,
}

#[derive(Default)]
pub(super) struct Ice {
    area: Option<Rect>,
}

impl Ice {
    /// Draws the ice in `area` and says what was done on it.
    pub fn show(&mut self, _ui: &mut egui::Ui, area: Rect, _now: &Now) -> Vec<Did> {
        self.area = Some(area);
        Vec::new()
    }

    /// The cube was hit at `at` (`None`: with a key, somewhere on it) and gave
    /// `paid` ("+12"). `burst`: that was the twentieth brick.
    pub fn hit(&mut self, _at: Option<Pos2>, _paid: Option<String>, _burst: bool) {}

    /// While the cube bursts or falls, taps pay but don't count.
    pub fn busy(&self) -> bool {
        false
    }

    /// Block `i` of the arch has just been built.
    pub fn build(&mut self, _i: usize) {}

    /// The crew slides `n` bricks on to the ice (`None`: mixed colours).
    pub fn deliver(&mut self, _color: Option<Color32>, _n: u32) {}

    /// Bricks rain down: a haul, a page.
    pub fn pour(&mut self, _n: u32) {}

    /// Something heavy happened: everybody hops, everything jumps a little.
    pub fn shock(&mut self) {}

    pub fn cheer(&mut self, _bud: &str) {}

    /// Words that float up from a buddy, e.g. "+120".
    pub fn pop(&mut self, _bud: &str, _words: String) {}

    /// Every loose brick goes back into tidy piles. False: there was none.
    pub fn restack(&mut self) -> bool {
        false
    }

    /// Spring, 0 to 1: the cube melts from the top and the blocks go dark.
    pub fn thaw(&mut self, _share: f32) {}

    /// Nothing loose lies about.
    pub fn clear(&mut self) {}

    /// The block or buddy under the pointer.
    pub fn hovered(&self) -> Option<Over> {
        None
    }

    /// Where `over` stands, in points.
    pub fn spot(&self, _over: &Over) -> Rect {
        self.area.unwrap_or(Rect::NOTHING)
    }

    /// The point over a buddy's head, for their words.
    pub fn over(&self, _bud: &str) -> Option<Pos2> {
        self.area.map(|a| a.center())
    }
}
