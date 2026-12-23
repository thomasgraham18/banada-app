//! Where the village goes in the space it gets: pure sums, nothing painted.
//!
//! The village is one picture in its own units. Three keyframes, by the shape
//! of the space (width / height), say where its groups sit; in between they
//! slide, and nothing inside a group moves or changes size. The numbers are
//! the approved drawing's.

use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

use super::plots::{self, Plot};

/// A group of things that move together as the space changes shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    /// The picture's own units: the sky and what hangs in it.
    Map,
    /// The square and the friends' hills.
    Village,
    /// The player's own yard.
    Yard,
    /// The sea, the lighthouse and the harbour.
    Shore,
    /// The long table.
    Table,
}

/// Where something stands: its foot in a group's units, and how wide it is
/// where the scale is 1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub group: Group,
    pub x: f32,
    pub y: f32,
    pub width: f32,
}

impl Place {
    pub const fn new(group: Group, x: f32, y: f32, width: f32) -> Place {
        Place { group, x, y, width }
    }

    /// The same, `right` and `down` from here.
    pub fn moved(self, right: f32, down: f32) -> Place {
        Place { x: self.x + right, y: self.y + down, ..self }
    }
}

/// The band under the scene that holds the feature tiles.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Strip {
    /// 0 in a low window: the tiles then come below the scene, by scrolling.
    pub height: f32,
    /// Tall enough to show the tiles as cards with pictures.
    pub cards: bool,
    pub columns: usize,
}

/// One keyframe. Offsets are each group's; the two paths are the way in from
/// the bottom (`way_in`) and the one through the yard (`yard_path`).
struct Key {
    aspect: f32,
    size: Vec2,
    village: Vec2,
    yard: Vec2,
    shore: Vec2,
    table: Vec2,
    kite: Vec2,
    way_in: [f32; 20],
    yard_path: [f32; 14],
}

const KEYS: [Key; 3] = [
    Key {
        aspect: 2.389,
        size: vec2(3440.0, 1440.0),
        village: vec2(0.0, 0.0),
        yard: vec2(0.0, 0.0),
        shore: vec2(0.0, 0.0),
        table: vec2(0.0, 0.0),
        kite: vec2(540.0, 330.0),
        way_in: [1790., 1480., 1790., 1440., 1790., 1400., 1790., 1370., 1790., 1330., 1790., 1290., 1790., 1240., 1790., 1130., 1790., 1050., 1790., 950.],
        yard_path: [650., 1045., 720., 1130., 960., 1130., 1130., 1080., 1330., 1020., 1480., 980., 1720., 930.],
    },
    Key {
        aspect: 1.72,
        size: vec2(2960.0, 1720.0),
        village: vec2(-300.0, 60.0),
        yard: vec2(20.0, 270.0),
        shore: vec2(-375.0, 60.0),
        table: vec2(370.0, 190.0),
        kite: vec2(420.0, 200.0),
        way_in: [1700., 1780., 1690., 1650., 1560., 1560., 1500., 1470., 1480., 1400., 1490., 1360., 1490., 1300., 1490., 1190., 1490., 1110., 1490., 1010.],
        yard_path: [670., 1315., 760., 1400., 1000., 1400., 1180., 1390., 1340., 1380., 1440., 1400., 1495., 1440.],
    },
    Key {
        aspect: 1.224,
        size: vec2(2400.0, 1960.0),
        village: vec2(-900.0, 30.0),
        yard: vec2(20.0, 540.0),
        shore: vec2(-975.0, 30.0),
        table: vec2(-185.0, 150.0),
        kite: vec2(215.0, 520.0),
        way_in: [1560., 2020., 1550., 1850., 1440., 1720., 1180., 1500., 960., 1400., 890., 1380., 890., 1270., 890., 1160., 890., 1080., 890., 980.],
        yard_path: [670., 1585., 760., 1670., 1000., 1690., 1150., 1660., 1290., 1630., 1330., 1640., 1395., 1670.],
    },
];

pub(super) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The one ruler: how large something is drawn comes only from how near it is.
pub fn depth(y: f32) -> f32 {
    0.5 + (y.min(1440.0) - 600.0) / 1300.0
}

/// The village laid out in a given space.
#[derive(Clone, Debug)]
pub struct Layout {
    /// The whole space: the scene and, under it, the strip.
    pub area: Rect,
    /// The part of `area` the scene is painted in.
    pub scene: Rect,
    /// Points to a unit of the picture.
    pub scale: f32,
    /// The picture's size in its own units.
    pub map: Vec2,
    pub strip: Strip,
    /// How large the sign and the words at the top are, 0.42 to 1.
    pub sign_scale: f32,
    /// Width by height of the space above the strip, within the keyframes.
    pub(super) aspect: f32,
    /// How far into which pair of keyframes this shape falls.
    pub(super) between: (usize, f32),
    /// How much lower the ground is than the keyframes have it, for more sky.
    pub(super) lift: f32,
    village: Vec2,
    yard: Vec2,
    shore: Vec2,
    table: Vec2,
    pub(super) kite: Vec2,
    pub(super) way_in: [f32; 20],
    pub(super) yard_path: [f32; 14],
    /// A plot for each friend, in the order they joined.
    pub plots: Vec<Plot>,
}

impl Layout {
    /// `area`: everything the page has beside the sidebar and under the title
    /// bar, the strip's room included. `friends`: how many there are.
    pub fn new(area: Rect, friends: usize) -> Layout {
        let (cw, ch) = (area.width().max(1.0), area.height().max(1.0));
        let low = ch < 720.0;
        let strip_least = if low { 0.0 } else { 73.0 };
        let aspect = (cw / (ch - strip_least)).clamp(KEYS[2].aspect, KEYS[0].aspect);
        let first = usize::from(aspect <= KEYS[1].aspect);
        let (a, b) = (&KEYS[first], &KEYS[first + 1]);
        let t = (a.aspect - aspect) / (a.aspect - b.aspect);
        let mix = |p: Vec2, q: Vec2| p + (q - p) * t;
        let size = mix(a.size, b.size);
        let shore = mix(a.shore, b.shore);
        let sign_scale = (cw / 2900.0).clamp(0.42, 1.0);
        // Sky is added until the sign at the top clears the lighthouse.
        let mut sky = 0.0;
        for _ in 0..16 {
            let scale = (cw / size.x).min((ch - strip_least) / (size.y + sky));
            sky = (292.0 * sign_scale / scale - 285.0 - shore.y).max(0.0);
        }
        let scale = (cw / size.x).min((ch - strip_least) / (size.y + sky));
        let down = |p: Vec2| (p + vec2(0.0, sky)).round();
        let mut way_in: [f32; 20] = std::array::from_fn(|i| lerp(a.way_in[i], b.way_in[i], t));
        let mut yard_path: [f32; 14] = std::array::from_fn(|i| lerp(a.yard_path[i], b.yard_path[i], t));
        for path in [&mut way_in[..], &mut yard_path[..]] {
            path.iter_mut().skip(1).step_by(2).for_each(|y| *y += sky);
        }
        let map = vec2((size.x.max(cw / scale)).round(), (size.y + sky).round());
        let high = if low { ch } else { (ch - strip_least).min((map.y * scale).round()) };
        let strip_height = if low { 0.0 } else { ch - high };
        let columns = match cw {
            w if w >= 1000.0 => 5,
            _ if strip_height > 170.0 => 2,
            _ => 3,
        };
        let mut layout = Layout {
            area,
            scene: Rect::from_min_size(area.min, vec2(cw, high)),
            scale,
            map,
            strip: Strip { height: strip_height, cards: strip_height > 150.0, columns },
            sign_scale,
            aspect,
            between: (first, t),
            lift: map.y - lerp(a.size.y, b.size.y, t),
            village: down(mix(a.village, b.village)),
            yard: down(mix(a.yard, b.yard)),
            shore: down(shore),
            table: down(mix(a.table, b.table)),
            kite: mix(a.kite, b.kite),
            way_in,
            yard_path,
            plots: Vec::new(),
        };
        layout.plots = plots::lay(&layout, friends);
        layout
    }

    /// A place for something `wide` points wide at the picture's foot, `up`
    /// points above it, with no friend there: the middle, else on the way in,
    /// else before the player's pond.
    pub fn clear_at_foot(&self, wide: f32, up: f32) -> Pos2 {
        let middle = self.scene.center().x;
        let way_in = self.scene.left() + self.way_in[0] * self.scale;
        let x = [middle, way_in].into_iter().find(|x| self.no_friend_at(*x, wide)).unwrap_or(self.scene.left() + self.scene.width() * 0.25);
        pos2(x, self.scene.bottom() - up)
    }

    /// No friend in front stands within something `wide` points wide at `x`.
    fn no_friend_at(&self, x: f32, wide: f32) -> bool {
        self.plots.iter().filter(|p| p.front).flat_map(|p| [p.igloo, p.buddy]).all(|at| {
            let from = self.to_screen(at.group, at.x, at.y).x - x;
            from.abs() > (at.width * self.per_unit(at.y) + wide) * 0.6
        })
    }

    /// The same from the right: as near that corner as there is room, and
    /// clear of whatever stands at `taken`, `theirs` points wide.
    pub fn clear_at_right(&self, wide: f32, up: f32, (taken, theirs): (f32, f32)) -> Pos2 {
        let right = self.scene.right() - wide / 2.0 - 16.0;
        let free = |x: &f32| (x - taken).abs() > (wide + theirs) / 2.0 + 4.0 && self.no_friend_at(*x, wide);
        let x = (0..40).map(|n| right - n as f32 * wide / 4.0).find(free).unwrap_or(right);
        pos2(x, self.scene.bottom() - up)
    }

    /// Too small for more than names on the plates.
    pub fn small(&self) -> bool {
        self.scale < 0.45
    }

    /// So many friends that the plots are close and the sky is left empty.
    pub fn crowded(&self) -> bool {
        self.plots.len() > 6
    }

    pub fn offset(&self, group: Group) -> Vec2 {
        match group {
            Group::Map => Vec2::ZERO,
            Group::Village => self.village,
            Group::Yard => self.yard,
            Group::Shore => self.shore,
            Group::Table => self.table,
        }
    }

    /// A group's point in the picture's own units.
    pub fn in_map(&self, group: Group, x: f32, y: f32) -> Pos2 {
        pos2(x, y) + self.offset(group)
    }

    /// Where a group's point is on screen.
    pub fn to_screen(&self, group: Group, x: f32, y: f32) -> Pos2 {
        self.scene.min + self.in_map(group, x, y).to_vec2() * self.scale
    }

    /// Points to a unit of the width of something standing at `y`.
    pub fn per_unit(&self, y: f32) -> f32 {
        depth(y) * self.scale
    }

    /// Where a sticker of this width to height stands at `place`: its bottom
    /// middle on the place's foot.
    pub fn rect(&self, place: Place, shape: Vec2) -> Rect {
        let width = place.width * self.per_unit(place.y);
        let size = vec2(width, width * shape.y / shape.x);
        let foot = self.to_screen(place.group, place.x, place.y);
        Rect::from_min_size(foot - vec2(size.x / 2.0, size.y), size)
    }

    /// Points along the path from the player's door to the way in, `step` map
    /// units apart, on screen.
    pub fn yard_walk(&self, step: f32) -> Vec<Pos2> {
        let flat = super::curve::Flat::new(&self.yard_path);
        let count = (flat.length() / step) as usize;
        (1..count).map(|i| self.scene.min + flat.at(step * i as f32).to_vec2() * self.scale).collect()
    }

    /// The Play sign, hung from the top right.
    pub fn sign(&self) -> Rect {
        let z = self.sign_scale;
        let size = vec2(560.0, 244.0) * z;
        Rect::from_min_size(pos2(self.area.right() - 50.0 * z - size.x, self.area.top() + 22.0 * z), size)
    }
}
