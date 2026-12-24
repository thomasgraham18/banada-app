//! The page's columns. In a large window they fill what is left of the page and
//! each scrolls by itself; in a small one they wrap into fewer and are as high
//! as what is in them, so the page scrolls as one.

use eframe::egui::{self, pos2, vec2, Margin, Rect, UiBuilder};

use super::{page::thin_bars, style::K, Page};

/// One column's width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// A share of what the fixed ones leave.
    Fr(f32),
    /// So many units.
    Fix(f32),
}

/// The columns in each arrangement.
pub struct Tracks<'a> {
    large: &'a [Track],
    wide: Option<&'a [Track]>,
    small: Option<&'a [Track]>,
    tight: Option<&'a [Track]>,
}

const HALVES: &[Track] = &[Track::Fr(1.0), Track::Fr(1.0)];

impl<'a> Tracks<'a> {
    /// A small window gets two halves unless told otherwise.
    pub fn new(large: &'a [Track]) -> Self {
        Tracks { large, wide: None, small: None, tight: None }
    }

    pub fn wide(mut self, tracks: &'a [Track]) -> Self {
        self.wide = Some(tracks);
        self
    }

    pub fn small(mut self, tracks: &'a [Track]) -> Self {
        self.small = Some(tracks);
        self
    }

    pub fn tight(mut self, tracks: &'a [Track]) -> Self {
        self.tight = Some(tracks);
        self
    }

    pub fn of(&self, small: bool, tight: bool, wide: bool) -> &'a [Track] {
        let smaller = self.small.unwrap_or(HALVES);
        match () {
            _ if tight => self.tight.unwrap_or(smaller),
            _ if small => smaller,
            _ if wide => self.wide.unwrap_or(self.large),
            _ => self.large,
        }
    }
}

/// How one column behaves.
#[derive(Clone, Copy, Default)]
pub struct Cell {
    full: bool,
    span: bool,
    glow: bool,
}

impl Cell {
    /// An ordinary column: it scrolls when it is too long.
    pub fn scroll() -> Self {
        Cell::default()
    }

    /// Holds a card that takes its whole height.
    pub fn full() -> Self {
        Cell { full: true, ..Cell::default() }
    }

    /// Takes a whole row in a small window.
    pub fn span() -> Self {
        Cell { span: true, ..Cell::default() }
    }

    /// Has a neon card in a column that scrolls: the column is clipped further
    /// out, so the card's glow doesn't end in a hard edge. What stands in the
    /// column stays where it was.
    pub fn glow(mut self) -> Self {
        self.glow = true;
        self
    }
}

/// Each track's (left, width) in `room` points.
pub fn widths(tracks: &[Track], room: f32, gap: f32, k: K) -> Vec<(f32, f32)> {
    let fixed: f32 = tracks.iter().map(|t| if let Track::Fix(u) = t { k.l(*u) } else { 0.0 }).sum();
    let shares: f32 = tracks.iter().map(|t| if let Track::Fr(f) = t { *f } else { 0.0 }).sum();
    let gaps = gap * tracks.len().saturating_sub(1) as f32;
    let free = (room - gaps - fixed).max(0.0);
    // Fixed ones that don't fit beside the others give way.
    let give = if shares > 0.0 { (free / k.l(220.0 * tracks.len().saturating_sub(1).max(1) as f32)).min(1.0) } else { 1.0 };
    let fixed_scale = if fixed > 0.0 && (give < 1.0 || fixed + gaps > room) {
        ((room - gaps) * if shares > 0.0 { 0.6 } else { 1.0 } / fixed).min(1.0)
    } else {
        1.0
    };
    let free = (room - gaps - fixed * fixed_scale).max(0.0);
    let mut x = 0.0;
    tracks
        .iter()
        .map(|t| {
            let wide = match t {
                Track::Fix(u) => k.l(*u) * fixed_scale,
                Track::Fr(f) => free * f / shares.max(0.001),
            };
            let at = (x, wide);
            x += wide + gap;
            at
        })
        .collect()
}

/// Which cells stand in which row, as (cell, first track, tracks taken).
fn rows(cells: &[Cell], tracks: usize, small: bool) -> Vec<Vec<(usize, usize, usize)>> {
    let mut rows: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new()];
    let mut at = 0;
    for (i, cell) in cells.iter().enumerate() {
        let take = if small && cell.span { tracks } else { 1 };
        if at + take > tracks {
            rows.push(Vec::new());
            at = 0;
        }
        rows.last_mut().expect("a row").push((i, at, take));
        at += take;
    }
    rows
}

/// The room a column's glow and hairlines have past its edges.
const BLEED: f32 = 10.0;
/// The room a card's glow needs, at the sides and above. Above is less: it
/// comes out of the space under the bar, where scrolled rows would show.
const GLOW_SIDE: f32 = 30.0;
const GLOW_ABOVE: f32 = 14.0;

/// The page's columns, filling what is left of it. `draw` is called once for
/// each cell, with its number; inside, `ui.available_height()` of a full cell
/// in a large window is the column's height.
pub fn grid(ui: &mut egui::Ui, p: Page, id: &str, tracks: &Tracks<'_>, cells: &[Cell], mut draw: impl FnMut(&mut egui::Ui, usize)) {
    let k = p.k;
    let list = tracks.of(p.small, p.tight, p.wide);
    let gap = k.l(match () {
        _ if p.small => 26.0,
        _ if p.wide => 50.0,
        _ => 36.0,
    });
    let room = ui.available_width();
    let at = widths(list, room, gap, k);
    let bleed = k.l(BLEED);
    let rows = rows(cells, list.len(), p.small);
    let origin = ui.cursor().min;
    let span = |first: usize, take: usize| {
        let last = first + take - 1;
        (at[first].0, at[last].0 + at[last].1 - at[first].0)
    };
    if !p.small {
        // One row, or the cells that don't fit wrap below in equal height.
        let high = (ui.available_height() - k.l(8.0)).max(k.l(200.0));
        let each = (high - gap * (rows.len() - 1) as f32) / rows.len() as f32;
        for (r, row) in rows.iter().enumerate() {
            let top = origin.y + r as f32 * (each + gap);
            for &(i, first, take) in row {
                let (x, wide) = span(first, take);
                let glow = cells[i].glow && !cells[i].full;
                let (side, above) = if glow { (k.l(GLOW_SIDE).min(100.0), k.l(GLOW_ABOVE)) } else { (bleed, 0.0) };
                let rect = Rect::from_min_size(pos2(origin.x + x - side, top - above), vec2(wide + 2.0 * side, each + above));
                let mut child = ui.new_child(UiBuilder::new().id_salt((id, i)).max_rect(rect));
                let ui = &mut child;
                let margin = Margin { left: side as i8, right: side as i8, top: (k.l(4.0) + above) as i8, bottom: k.l(16.0) as i8 };
                if cells[i].full {
                    ui.set_clip_rect(rect.expand(k.l(50.0)).intersect(ui.ctx().content_rect()));
                    egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                        ui.set_width(wide);
                        ui.set_height((each - k.l(20.0)).max(0.0));
                        draw(ui, i);
                    });
                } else {
                    let out = if glow { ui.ctx().content_rect() } else { ui.clip_rect() };
                    ui.set_clip_rect(rect.intersect(out));
                    thin_bars(ui, k);
                    egui::ScrollArea::vertical().id_salt((id, i)).auto_shrink([false, false]).show(ui, |ui| {
                        egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                            ui.set_width(wide);
                            draw(ui, i);
                        });
                    });
                }
            }
        }
        ui.allocate_rect(Rect::from_min_size(origin, vec2(room, high)), egui::Sense::hover());
        return;
    }
    let mut top = origin.y + k.l(4.0);
    for row in &rows {
        let mut low = top;
        for &(i, first, take) in row {
            let (x, wide) = span(first, take);
            let rect = Rect::from_min_size(pos2(origin.x + x, top), vec2(wide, f32::INFINITY));
            let mut child = ui.new_child(UiBuilder::new().id_salt((id, i)).max_rect(rect));
            child.set_width(wide);
            draw(&mut child, i);
            low = low.max(child.min_rect().bottom());
        }
        top = low + k.l(24.0);
    }
    ui.allocate_rect(Rect::from_min_max(origin, pos2(origin.x + room, top)), egui::Sense::hover());
}

/// `n` equal parts side by side, `gap` units apart, as high as the highest.
pub fn split(ui: &mut egui::Ui, k: K, n: usize, gap: f32, mut draw: impl FnMut(&mut egui::Ui, usize)) {
    let gap = k.l(gap);
    let origin = ui.cursor().min;
    let room = ui.available_width();
    let wide = (room - gap * n.saturating_sub(1) as f32) / n.max(1) as f32;
    let mut low = origin.y;
    for i in 0..n {
        let rect = Rect::from_min_size(pos2(origin.x + i as f32 * (wide + gap), origin.y), vec2(wide, ui.available_height()));
        let mut child = ui.new_child(UiBuilder::new().id_salt(("split", i)).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_width(wide);
        draw(&mut child, i);
        low = low.max(child.min_rect().bottom());
    }
    ui.allocate_rect(Rect::from_min_max(origin, pos2(origin.x + room, low)), egui::Sense::hover());
}

#[cfg(test)]
mod tests {
    use super::{super::page::tests::inside, *};
    use Track::{Fix, Fr};

    /// Every page's columns in the drawing, at the brief's sizes and zooms:
    /// side by side, inside the page, and wide enough to hold a row.
    #[test]
    fn columns_fit_the_page() {
        let shapes: [Tracks; 5] = [
            Tracks::new(&[Fr(1.0), Fix(470.0), Fr(1.0)]).wide(&[Fr(1.0), Fix(580.0), Fr(1.0)]),
            Tracks::new(&[Fix(470.0), Fr(1.0), Fr(1.0)]).wide(&[Fix(580.0), Fr(1.0), Fr(1.0)]),
            Tracks::new(&[Fix(340.0), Fr(1.0), Fr(0.8)]).small(&[Fix(280.0), Fr(1.0)]),
            Tracks::new(&[Fr(1.7), Fr(0.9), Fr(0.9)]).small(&[Fr(1.5), Fr(1.0)]),
            Tracks::new(&[Fr(1.15), Fr(1.1), Fr(0.9)]),
        ];
        for (w, h) in [(960.0, 600.0), (1280.0, 800.0), (1920.0, 1080.0), (2560.0, 1440.0), (3440.0, 1440.0)] {
            for zoom in [0.8, 1.0, 1.25, 1.5] {
                let p = inside(w, h, zoom);
                if p.area.width() < 500.0 {
                    continue;
                }
                let (side, _) = p.margins();
                let room = p.area.width() - 2.0 * side;
                for (n, shape) in shapes.iter().enumerate() {
                    let tracks = shape.of(p.small, p.tight, p.wide);
                    let at = widths(tracks, room, p.k.l(36.0), p.k);
                    let mut x = 0.0;
                    for (left, wide) in &at {
                        assert!(*left >= x - 0.5 && left + wide <= room + 0.5, "{w}x{h} at {zoom}, {n}: {at:?}");
                        assert!(*wide / p.k.0 >= 180.0, "{w}x{h} at {zoom}, {n}: {at:?}");
                        x = left + wide;
                    }
                }
            }
        }
    }

    #[test]
    fn spanning_cells_take_their_own_row_when_small() {
        let cells = [Cell::scroll(), Cell::full(), Cell::span()];
        assert_eq!(rows(&cells, 3, false), [vec![(0, 0, 1), (1, 1, 1), (2, 2, 1)]]);
        assert_eq!(rows(&cells, 2, true), [vec![(0, 0, 1), (1, 1, 1)], vec![(2, 0, 2)]]);
    }
}
