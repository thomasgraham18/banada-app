//! The friends' plots: one each, given out in the order they joined and kept
//! for good. Sixteen are drawn; a friend past that is counted on the last.
//! Where a plot is depends on the shape of the space: the far hills when it is
//! wide, the foreground or a corner when it isn't.

use banada_core::village::Goal;
use eframe::egui::{pos2, vec2, Pos2, Rect};

use super::{
    layout::{depth, lerp, Group, Layout, Place, WIDE_VILLAGE},
    places::goal,
};

pub const MOST_PLOTS: usize = 16;

/// How wide a friend's little igloo is where the scale is 1, unless its plot
/// says otherwise.
const IGLOO: f32 = 430.0;
/// A little igloo's picture, width to height.
const IGLOO_HIGH: f32 = 312.0 / 466.0;
/// How tall a friend's buddy is beside an igloo of the usual width.
const BUDDY_HIGH: f32 = 225.0;

/// A friend's place in the village.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plot {
    /// The little igloo's foot and width.
    pub igloo: Place,
    /// Where their buddy stands when they are in: its foot, and as its width
    /// how tall it is.
    pub buddy: Place,
    /// Where the thing they chose stands, on the other side.
    pub keepsake: Place,
    /// In front of the village: its path runs to the way in.
    pub front: bool,
    /// Friends beyond the plots, counted here: "+N".
    pub more: Option<usize>,
}

/// Where one friend's plot is when nothing moves it: x, y, width and the side
/// their buddy likes.
#[rustfmt::skip]
const HOMES: [(f32, f32, f32, f32); MOST_PLOTS] = [
    (2080.0, 602.0, IGLOO, 1.0), (1200.0, 700.0, IGLOO, -1.0), (1490.0, 600.0, IGLOO, -1.0), (2490.0, 738.0, IGLOO, -1.0),
    (2550.0, 1214.0, IGLOO, -1.0), (900.0, 562.0, IGLOO, 1.0), (2230.0, 1392.0, 300.0, -1.0), (430.0, 556.0, IGLOO, 1.0),
    (2605.0, 843.0, 280.0, -1.0), (1475.0, 1422.0, 280.0, -1.0), (170.0, 560.0, IGLOO, 1.0), (2575.0, 1420.0, 300.0, 1.0),
    (670.0, 552.0, IGLOO, 1.0), (1085.0, 574.0, IGLOO, 1.0), (1345.0, 640.0, IGLOO, 1.0), (2850.0, 1290.0, 300.0, -1.0),
];

// The plots that move, by their number in the order of joining.
const SIXTH: usize = 5;
const SEVENTH: usize = 6;
const EIGHTH: usize = 7;
const TENTH: usize = 9;
const ELEVENTH: usize = 10;
const TWELFTH: usize = 11;
const THIRTEENTH: usize = 12;
const FOURTEENTH: usize = 13;
const SIXTEENTH: usize = 15;

/// In the foreground, for the middle shape and the tall one: x, y and width in
/// map units without the added sky.
type Front = (usize, [f32; 3], [f32; 3]);
#[rustfmt::skip]
const FRONT: [Front; 6] = [
    (SIXTH, [1985.0, 1650.0, 270.0], [1580.0, 1650.0, 270.0]),
    (SEVENTH, [2350.0, 1655.0, 270.0], [1890.0, 1665.0, 265.0]),
    (FOURTEENTH, [2170.0, 1440.0, 255.0], [1520.0, 1425.0, 255.0]),
    (TWELFTH, [2530.0, 1425.0, 255.0], [1840.0, 1440.0, 255.0]),
    (SIXTEENTH, [2790.0, 1475.0, 255.0], [2165.0, 1355.0, 255.0]),
    (TENTH, [2690.0, 1625.0, 265.0], [2190.0, 1540.0, 260.0]),
];

/// The bottom right corner of a narrow space: from the picture's right edge and
/// its bottom, then width; and where the same friend is when it is a bit wider.
const CORNER: [(usize, [f32; 3], f32, f32); 3] = [
    (ELEVENTH, [-790.0, -60.0, 260.0], 110.0, 1.34),
    (EIGHTH, [-505.0, -70.0, 290.0], 300.0, 1.36),
    (THIRTEENTH, [-170.0, -120.0, 270.0], 495.0, 1.45),
];

/// Narrower than this (width / height), the plots move off their wide places.
const MIDDLE: f32 = 1.9;

/// The plot's place in the space's shape: x, y and width in the village's
/// units, and whether it is out in front.
fn home(layout: &Layout, n: usize) -> ([f32; 3], bool) {
    let (x, y, width, _) = HOMES[n];
    let (first, t) = layout.between;
    let mixed = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| lerp(a[i], b[i], t));
    let corner = CORNER.iter().find(|c| c.0 == n);
    // The picture's height here, without the added sky.
    let bottom = layout.map.y - layout.lift;
    let moved: Option<[f32; 3]> = match corner {
        Some(&(_, [from_right, from_bottom, w], _, until)) if layout.aspect < until => {
            Some([layout.map.x + from_right, bottom + from_bottom, w])
        }
        Some(&(_, _, x, _)) if layout.aspect < 2.1 => Some([x, 618.0, width]),
        _ => FRONT.iter().find(|f| f.0 == n).and_then(|&(_, middle, tall)| {
            let moved = if first == 1 {
                Some(mixed(middle, tall))
            } else if y > 1200.0 && n != TENTH {
                // Already in front when wide: it slides towards its middle place.
                Some(mixed([x + WIDE_VILLAGE, y, width], middle))
            } else {
                (layout.aspect < MIDDLE).then_some(middle)
            };
            // Never below the picture's edge, which is higher when wider.
            moved.map(|[x, y, width]| [x + layout.spread, y.min(bottom - 40.0), width])
        }),
    };
    match moved {
        Some([x, y, width]) => {
            let village = layout.offset(Group::Village);
            ([x - village.x, y + layout.lift - village.y, width], y > 1200.0)
        }
        None => {
            let village = layout.offset(Group::Village);
            // The one in front by the yard moves along with it, and no far
            // plot slides off the picture's left edge.
            let along = if n == TENTH && first == 0 { 520.0 * t } else { 0.0 };
            let least = width * depth(y) / 2.0 + 4.0 - village.x;
            ([(x + along).max(least), y, width], false)
        }
    }
}

/// The room a little igloo takes, in map units.
fn igloo_room(at: Pos2, place: Place) -> Rect {
    let width = place.width * depth(place.y);
    Rect::from_min_max(at - vec2(width / 2.0, width * IGLOO_HIGH), at + vec2(width / 2.0, 0.0))
}

/// The room a buddy of this height takes, in map units.
fn buddy_room(layout: &Layout, buddy: Place) -> Rect {
    let high = buddy.width * depth(buddy.y);
    let at = layout.in_map(Group::Village, buddy.x, buddy.y);
    Rect::from_min_max(at - vec2(high * 0.45, high), at + vec2(high * 0.45, 0.0))
}

/// About where the name over an igloo is, with something on its roof.
fn name_room(igloo: Rect) -> Rect {
    Rect::from_min_max(igloo.center_top() - vec2(65.0, 110.0), igloo.center_top() + vec2(65.0, 0.0))
}

fn shared(a: Rect, b: Rect) -> f32 {
    let both = a.intersect(b);
    both.width().max(0.0) * both.height().max(0.0)
}

pub(super) fn lay(layout: &Layout, friends: usize) -> Vec<Plot> {
    let count = friends.min(MOST_PLOTS);
    let homes: Vec<([f32; 3], bool)> = (0..count).map(|n| home(layout, n)).collect();
    let igloos: Vec<Place> = homes.iter().map(|&([x, y, width], _)| Place::new(Group::Village, x, y, width)).collect();
    let rooms: Vec<Rect> = igloos.iter().map(|p| igloo_room(layout.in_map(p.group, p.x, p.y), *p)).collect();
    let reach = if count > 6 { 0.44 } else { 0.56 };
    let harbour = goal(Goal::Harbour);
    let pier = igloo_room(layout.in_map(harbour.group, harbour.x, harbour.y), harbour);
    let mut buddies: Vec<Rect> = Vec::new();
    let mut plots = Vec::new();
    for (n, &igloo) in igloos.iter().enumerate() {
        let scale = depth(igloo.y);
        let width = igloo.width * scale;
        let liked = HOMES[n].3;
        let buddy_at = |side: f32, reach: f32| {
            let high = BUDDY_HIGH * igloo.width / IGLOO;
            // Never below the picture's own edge.
            let lowest = layout.map.y - layout.offset(Group::Village).y - 4.0;
            let y = (igloo.y + 20.0 * scale).min(lowest);
            // Nor past its right one.
            let most = layout.map.x - layout.offset(Group::Village).x - high * depth(y) * 0.5;
            Place::new(Group::Village, (igloo.x + side * width * reach).min(most), y, high)
        };
        // Their own side, unless that hides a neighbour: then the side with
        // room, or closer in.
        let choices = [(liked, reach), (-liked, reach), (liked, 0.36), (-liked, 0.36), (liked, 0.24), (-liked, 0.24), (liked, 0.1), (-liked, 0.1)];
        let hidden = |&(side, reach): &(f32, f32)| {
            let room = buddy_room(layout, buddy_at(side, reach));
            // Over a neighbour's igloo counts against that igloo's size;
            // behind one, or into another buddy, against the buddy's own.
            let igloos: f32 = rooms
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != n)
                .map(|(_, o)| {
                    let spare = if room.bottom() >= o.bottom() { o.area() * 0.08 } else { room.area() * 0.25 };
                    (shared(room, *o) - spare).max(0.0)
                })
                .sum();
            let others: f32 = buddies.iter().map(|o| (shared(room, *o) - room.area() * 0.12).max(0.0)).sum();
            // The name over an igloo in front lies on whoever is behind it.
            let names: f32 = rooms.iter().filter(|o| o.bottom() > room.bottom()).map(|o| shared(room, name_room(*o))).sum();
            let pier = if room.bottom() < pier.bottom() { shared(room, pier) } else { 0.0 };
            igloos + others + names * 0.5 + pier + room.area() - shared(room, Rect::from_min_size(Pos2::ZERO, layout.map))
        };
        let (mut best, mut least) = (choices[0], hidden(&choices[0]));
        for choice in &choices[1..] {
            let cost = hidden(choice);
            if cost < least {
                (best, least) = (*choice, cost);
            }
        }
        let buddy = buddy_at(best.0, best.1);
        buddies.push(buddy_room(layout, buddy));
        let keepsake = Place::new(Group::Village, igloo.x - best.0 * width * 0.62, igloo.y + 6.0 * scale, 120.0);
        let more = (n == MOST_PLOTS - 1 && friends > MOST_PLOTS).then(|| friends - (MOST_PLOTS - 1));
        plots.push(Plot { igloo, buddy, keepsake, front: homes[n].1, more });
    }
    plots
}

impl Plot {
    /// The little igloo's foot in the village's units.
    pub fn foot(&self) -> Pos2 {
        pos2(self.igloo.x, self.igloo.y)
    }

    /// The room the igloo and the buddy take together, in map units.
    pub fn room(&self, layout: &Layout) -> Rect {
        let igloo = self.igloo;
        igloo_room(layout.in_map(igloo.group, igloo.x, igloo.y), igloo).union(buddy_room(layout, self.buddy))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The rooms of the plot's igloo and buddy, in map units.
    pub fn rooms(layout: &Layout, plot: &Plot) -> (Rect, Rect) {
        let p = plot.igloo;
        (igloo_room(layout.in_map(p.group, p.x, p.y), p), buddy_room(layout, plot.buddy))
    }
}
