//! Where everything stands for a window, as on the approved page. The board is
//! drawn in units, 1000 high (more in a tall window) and at least 1180 wide,
//! scaled to the window. Pure, so it is tested without one.

use banada_ui::burner;
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

use crate::games::plinko::ROWS;

/// Between two blocks of a row, and two slots.
pub const DX: f32 = 80.0;
/// A slot's key.
pub const SLOT: Vec2 = Vec2::new(72.0, 44.0);
/// A chip at the side.
pub const CHIP: f32 = 84.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Layout {
    /// Points to a unit, and where unit 0, 0 is.
    pub u: f32,
    pub origin: Pos2,
    /// The window in units.
    pub w: f32,
    pub h: f32,
    pub cx: f32,
    /// Half the board's width, its top, and the first row.
    pub half: f32,
    pub top: f32,
    pub y0: f32,
    pub dy: f32,
    pub slots: f32,
    pub bottom: f32,
    pub wide: bool,
    pub upright: bool,
}

/// The row of keys under the board, in units.
#[derive(Clone, Copy, Debug)]
pub struct Keys {
    pub line: Rect,
    pub drop: Rect,
    pub auto: Rect,
    pub many: Step,
    pub floor: Step,
    pub ceiling: Step,
    /// How much larger than drawn (an upright window).
    pub grown: f32,
}

/// A number with a smaller and a larger beside it.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub less: Rect,
    pub label: Rect,
    pub value: Rect,
    pub more: Rect,
}

impl Step {
    pub fn all(&self) -> Rect {
        self.less.union(self.label).union(self.value).union(self.more)
    }
}

impl Layout {
    pub fn new(area: Rect) -> Layout {
        let u = (area.height() / 1000.0).min(area.width() / 1180.0).max(0.05);
        let (w, h) = (area.width() / u, area.height() / u);
        let upright = h > w * 1.25;
        let tallest = if upright { 52.0 } else { 22.0 };
        let spare = h - 1000.0;
        let dy = 42.0 + (spare * 0.6 / 12.0).min(tallest);
        let left = (spare - (dy - 42.0) * 12.0).max(0.0);
        let half = (w / 2.0 - 34.0).min(850.0);
        let top = 216.0 + left * 0.42;
        let y0 = top + 86.0;
        let slots = y0 + dy * (ROWS - 1) as f32 + 40.0;
        Layout { u, origin: area.min, w, h, cx: w / 2.0, half, top, y0, dy, slots, bottom: slots + 78.0, wide: w >= 1440.0, upright }
    }

    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.u
    }

    pub fn len(&self, units: f32) -> f32 {
        units * self.u
    }

    pub fn rect(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.at(r.min.x, r.min.y), self.at(r.max.x, r.max.y))
    }

    /// Block `i` of row `r`; -1 and `r + 1` are the ones at its ends.
    pub fn peg(&self, r: usize, i: i32) -> Pos2 {
        pos2(self.cx + (i as f32 - r as f32 / 2.0) * DX, self.y0 + r as f32 * self.dy)
    }

    /// The middle of slot `k`.
    pub fn slot_x(&self, k: usize) -> f32 {
        self.cx + (k as f32 - ROWS as f32 / 2.0) * DX
    }

    #[cfg(test)]
    pub fn board(&self) -> Rect {
        Rect::from_min_max(pos2(self.cx - self.half, self.top), pos2(self.cx + self.half, self.bottom))
    }

    /// Mr. Walrus's arch of blocks, and what the pointer finds it by.
    pub fn arch(&self) -> Rect {
        Rect::from_min_size(pos2(self.cx - 184.0, self.top - 192.0), vec2(368.0, 190.0))
    }

    /// How far from the middle the two lamps hang on the rim.
    pub fn lamp(&self) -> f32 {
        self.half * 0.6
    }

    /// The middle of what stands at each side: in a narrow window between the
    /// lamp and the rim, so that nothing is ever in a beam.
    fn side(&self) -> f32 {
        if self.wide { (self.half + 560.0) / 2.0 } else { (self.lamp() + 26.0 + self.half - 16.0) / 2.0 }
    }

    /// The five chips at the side: a column, close to the rim in a narrow
    /// window. In twos only where a column would stand on the blocks.
    /// Low enough that their fire stays off the rim and the buddies.
    pub fn chips(&self) -> [Pos2; 5] {
        let step = CHIP + 16.0;
        if self.wide {
            let top = (self.top + self.bottom) / 2.0 - 222.0;
            return std::array::from_fn(|i| pos2(self.cx - self.side(), top + CHIP / 2.0 + i as f32 * step));
        }
        let x = self.cx - self.half + 45.0 + CHIP / 2.0;
        let column = std::array::from_fn(|i| pos2(x, self.top + 79.0 + CHIP / 2.0 + i as f32 * (CHIP + 9.0)));
        let clear = |at: &Pos2| (0..ROWS).all(|r| Rect::from_center_size(self.peg(r, -1), vec2(30.0, 18.0)).distance_to_pos(*at) > CHIP / 2.0 + 10.0);
        if column.iter().all(clear) {
            return column;
        }
        let across = (self.half - self.lamp() - 42.0 - CHIP).min(step);
        let (x, top) = (self.cx - self.side(), self.top + 104.0 + CHIP / 2.0);
        std::array::from_fn(|i| pos2(x + [-0.5, 0.5, -0.5, 0.5, 0.0][i] * across, top + (i / 2) as f32 * step))
    }

    /// Dropped, Best and Tonight: each a label over its number, and under it
    /// the name of a large one ("million"). As far from the rim as "−999,999"
    /// needs, so nothing moves when a number grows.
    pub fn stats(&self) -> [Rect; 3] {
        let x = self.cx + if self.wide { self.side().min(self.half - 118.0) } else { self.side() };
        let (top, gap, tall) = if self.wide { ((self.top + self.bottom) / 2.0 - 150.0, 21.0, 95.0) } else { (self.top + 30.0, 20.0, 84.0) };
        std::array::from_fn(|i| Rect::from_min_size(pos2(x - 90.0, top + i as f32 * (tall + gap)), vec2(180.0, tall)))
    }

    /// `many`: how wide the typed number of chips at once is.
    pub fn keys(&self, many: f32) -> Keys {
        let grown = if self.upright { 1.5 } else { 1.0 };
        let top = self.bottom + if self.upright { 50.0 } else { 18.0 };
        let place = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(self.cx + x * grown, top + y * grown), vec2(w, h) * grown);
        let step = |x: f32, y: f32, value: f32, wide: f32| Step {
            less: place(x, y + 8.0, 34.0, 34.0),
            label: place(x + 42.0, y, wide, 19.0),
            value: place(x + 42.0 + (wide - value) / 2.0, y + 22.0, value, 28.0),
            more: place(x + 50.0 + wide, y + 8.0, 34.0, 34.0),
        };
        let many_wide = many.max(88.0);
        let many_all = many_wide + 84.0;
        // Floor and Ceiling side by side, a little narrower if need be. A
        // window without the room has Ceiling under Floor, and an upright one
        // has Floor in the middle of its second row.
        let room = (self.w / 2.0 - 24.0 - 360.0 - 8.0) / 2.0 - 84.0;
        let beside = !self.upright && room >= 90.0;
        let floor_wide = if beside { room.min(124.0) } else { 124.0 };
        let floor_all = floor_wide + 84.0;
        let (left, right, y) = if self.upright { (-344.0, -floor_all / 2.0, 100.0) } else { (-370.0 - many_all, if beside { 360.0 } else { 370.0 }, 12.0) };
        let (floor_y, over, over_y) = if self.upright {
            (y, 344.0 - floor_all, y)
        } else if beside {
            (y, right + floor_all + 8.0, y)
        } else {
            (-10.0, right, 46.0)
        };
        Keys {
            line: place(-344.0, 6.5, 150.0, 56.0),
            drop: place(-160.0, 0.0, 320.0, 68.0),
            auto: place(194.0, 6.5, 150.0, 56.0),
            many: step(left, y, many, many_wide),
            floor: step(right, floor_y, floor_wide, floor_wide),
            ceiling: step(over, over_y, floor_wide, floor_wide),
            grown,
        }
    }

    /// Where the slots' fire is drawn.
    pub fn fire(&self) -> Rect {
        let x = self.slot_x(0) - SLOT.x / 2.0 - burner::SIDE;
        Rect::from_min_size(pos2(x, self.slots - burner::UP), vec2(ROWS as f32 * DX + SLOT.x + 2.0 * burner::SIDE, burner::UP + burner::DOWN))
    }

    /// And the chips'.
    pub fn chip_fire(&self) -> Rect {
        let at = self.chips();
        let mut all = Rect::from_min_max(at[0], at[0]);
        at.iter().for_each(|&p| all.extend_with(p));
        Rect::from_min_max(all.min - vec2(150.0, 150.0), all.max + vec2(150.0, 100.0))
    }
}
