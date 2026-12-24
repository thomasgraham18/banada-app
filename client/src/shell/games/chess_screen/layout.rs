//! Where everything on the chess page stands: the approved drawing's `layout()`
//! number for number, with its view of the board from a little in front. All
//! of it is in the drawing's units, `s` points each, from the page's top left.
//!
//! One function (`at`) says where a point of the board is on screen, and its
//! inverse (`square_at`) reads clicks and drops, so the two cannot disagree.

use banada_core::chess::Square;
use eframe::egui::{pos2, vec2, Pos2, Rect};

use crate::shell::games::tabletop::{LEAST_LABEL, LEAST_WORDS};

/// How far down its row a piece's feet are.
const FEET: f32 = 0.86;
/// The square a piece is drawn on, to the width of its row.
const PIECE: f32 = 1.035;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Layout {
    /// The page, in points.
    pub rect: Rect,
    /// Points a unit.
    pub s: f32,
    pub small: bool,
    /// The page in units.
    pub vw: f32,
    pub vh: f32,
    pub cx: f32,
    /// How far down a high page moves everything.
    pub e: f32,
    /// The board's near and far widths, its far edge and its depth.
    pub near: f32,
    pub far: f32,
    pub top: f32,
    pub depth: f32,
    /// The snow rim's width.
    pub rim: f32,
    /// The doorway's half width and height.
    pub arch: f32,
    pub arch_h: f32,
    /// Black at the bottom.
    pub flip: bool,
}

impl Layout {
    pub fn new(rect: Rect, flip: bool) -> Layout {
        let (w, h) = (rect.width().max(1.0), rect.height().max(1.0));
        let small = (w / 1240.0).min(h / 900.0) < 0.8;
        let (bw, bh) = if small { (890.0, 620.0) } else { (1240.0, 900.0) };
        let s = (w / bw).min(h / bh).min(if small { 9.0 } else { 1.4 });
        let (vw, vh) = (w / s, h / s);
        let e = (vh - bh).max(0.0) * 0.4;
        let pick = |big: f32, little: f32| if small { little } else { big };
        Layout {
            rect,
            s,
            small,
            vw,
            vh,
            cx: vw / 2.0,
            e,
            near: pick(806.0, 548.0),
            far: pick(656.0, 446.0),
            top: pick(226.0, 142.0) + e,
            depth: pick(604.0, 420.0),
            rim: pick(28.0, 19.0),
            arch: pick(120.0, 74.0),
            arch_h: pick(140.0, 82.0),
            flip,
        }
    }

    /// `big` on the big page, `little` on the small one.
    pub fn pick<T>(&self, big: T, little: T) -> T {
        if self.small { little } else { big }
    }

    /// Where the doorway stands: a little behind the board's far edge.
    pub fn sill(&self) -> f32 {
        self.top - self.rim * 0.7
    }

    pub fn len(&self, units: f32) -> f32 {
        units * self.s
    }

    /// A point in units as one on the screen.
    pub fn point(&self, p: Pos2) -> Pos2 {
        self.rect.min + p.to_vec2() * self.s
    }

    pub fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.point(pos2(x, y)), vec2(w, h) * self.s)
    }

    /// The size in points of a sentence written `units` high.
    pub fn font(&self, units: f32) -> f32 {
        self.len(units).max(LEAST_WORDS)
    }

    /// The same for a mono label.
    pub fn label(&self, units: f32) -> f32 {
        self.len(units).max(LEAST_LABEL)
    }

    /// The board's width `v` rows from its far edge.
    fn wide(&self, v: f32) -> f32 {
        self.far * self.near / (self.near - (self.near - self.far) * v / 8.0)
    }

    /// Board coordinates to the screen: `u` columns from the left, `v` rows
    /// from the far edge, as seen. Beyond 0 to 8 is the rim.
    pub fn at(&self, u: f32, v: f32) -> Pos2 {
        let wide = self.wide(v);
        let y = self.top + self.depth * (wide - self.far) / (self.near - self.far);
        self.point(pos2(self.cx + (u / 8.0 - 0.5) * wide, y))
    }

    /// `at` backwards.
    pub fn board(&self, p: Pos2) -> (f32, f32) {
        let p = (p - self.rect.min) / self.s;
        let wide = self.far + (p.y - self.top) * (self.near - self.far) / self.depth;
        let v = (self.near - self.far * self.near / wide) / (self.near - self.far) * 8.0;
        (((p.x - self.cx) / wide + 0.5) * 8.0, v)
    }

    /// The column and row a square is seen in.
    pub fn cell(&self, s: Square) -> (u8, u8) {
        if self.flip { (7 - s.file(), s.rank()) } else { (s.file(), 7 - s.rank()) }
    }

    /// The square seen in that column and row.
    pub fn seen(&self, col: u8, row: u8) -> Option<Square> {
        if col > 7 || row > 7 {
            return None;
        }
        if self.flip { Square::new(7 - col, row) } else { Square::new(col, 7 - row) }
    }

    /// The square under a point of the screen.
    pub fn square_at(&self, p: Pos2) -> Option<Square> {
        let (u, v) = self.board(p);
        if !(0.0..8.0).contains(&u) || !(0.0..8.0).contains(&v) {
            return None;
        }
        self.seen(u as u8, v as u8)
    }

    /// A square's corners, far left first and round, `inset` of a square in.
    pub fn quad(&self, s: Square, inset: f32) -> Vec<Pos2> {
        let (col, row) = self.cell(s);
        let (u, v) = (f32::from(col), f32::from(row));
        let (a, b) = (inset, 1.0 - inset);
        [(a, a), (b, a), (b, b), (a, b)].map(|(x, y)| self.at(u + x, v + y)).to_vec()
    }

    /// The upright rectangle round a square.
    pub fn bounds(&self, s: Square) -> Rect {
        Rect::from_points(&self.quad(s, 0.0))
    }

    /// The middle of a square.
    pub fn centre(&self, s: Square) -> Pos2 {
        let (col, row) = self.cell(s);
        self.at(f32::from(col) + 0.5, f32::from(row) + 0.5)
    }

    /// A square's width in points at its middle row.
    pub fn width(&self, s: Square) -> f32 {
        self.len(self.wide(f32::from(self.cell(s).1) + 0.5) / 8.0)
    }

    /// The side of the square a piece on `s` is drawn on. Whole points, so
    /// that a piece has one picture for each row.
    pub fn piece(&self, s: Square) -> f32 {
        let row = f32::from(self.cell(s).1) + FEET;
        self.len(self.wide(row) / 8.0 * PIECE).round().max(8.0)
    }

    /// Where a piece on `s` stands: the middle of its square's bottom edge.
    pub fn foot(&self, s: Square) -> Pos2 {
        let (col, row) = self.cell(s);
        let v = f32::from(row) + FEET;
        self.at(f32::from(col) + 0.5, v) + vec2(0.0, self.len(self.wide(v) / 8.0 * 0.05))
    }
}
