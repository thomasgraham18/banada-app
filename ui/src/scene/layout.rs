//! Where the village goes in the space it gets: pure sums, nothing painted.
//!
//! The village is one picture in its own units. Three keyframes, by the shape
//! of the space (width / height), say where its groups sit; in between they
//! slide, and nothing inside a group moves or changes size. The numbers are
//! the approved drawing's.

use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

use super::{
    plots::{self, Plot},
    spots::Spot,
};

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
        village: vec2(WIDE_VILLAGE, 0.0),
        yard: vec2(0.0, 0.0),
        shore: vec2(70.0, 0.0),
        table: vec2(-92.0, 0.0),
        kite: vec2(540.0, 330.0),
        way_in: [1890., 1480., 1890., 1440., 1890., 1400., 1890., 1370., 1890., 1330., 1890., 1290., 1890., 1240., 1890., 1130., 1890., 1050., 1890., 950.],
        yard_path: [650., 1045., 720., 1130., 960., 1130., 1130., 1100., 1360., 1060., 1540., 1000., 1820., 930.],
    },
    Key {
        aspect: 1.72,
        size: vec2(2960.0, 1720.0),
        village: vec2(-200.0, 60.0),
        yard: vec2(20.0, 270.0),
        shore: vec2(-290.0, 60.0),
        table: vec2(650.0, 190.0),
        kite: vec2(420.0, 200.0),
        way_in: [1760., 1780., 1750., 1650., 1650., 1560., 1600., 1470., 1580., 1400., 1590., 1360., 1590., 1300., 1590., 1190., 1590., 1110., 1590., 1010.],
        yard_path: [670., 1315., 760., 1400., 1000., 1400., 1190., 1390., 1380., 1380., 1520., 1400., 1590., 1440.],
    },
    Key {
        aspect: 1.224,
        size: vec2(2400.0, 1960.0),
        village: vec2(-800.0, 30.0),
        yard: vec2(20.0, 540.0),
        shore: vec2(-890.0, 30.0),
        table: vec2(50.0, 150.0),
        kite: vec2(215.0, 520.0),
        way_in: [1600., 2020., 1590., 1850., 1500., 1720., 1270., 1510., 1040., 1400., 990., 1380., 990., 1270., 990., 1160., 990., 1080., 990., 980.],
        yard_path: [670., 1585., 760., 1670., 1000., 1690., 1150., 1660., 1310., 1630., 1370., 1640., 1450., 1670.],
    },
];

/// The most points to a unit, at the usual comfort (`kit::comfort`): past it
/// the village stops growing and a window's room goes to the sky and the land.
const MOST_SCALE: f32 = 0.7;
/// The most sky that is added for it.
const MOST_SKY: f32 = 650.0;
/// Less than this left under the scene is filled with sky as well: it is too
/// little to show what comes there.
const SLIVER: f32 = 160.0;
/// The sign's scale on a 1080 screen, where it is as large as it gets at that
/// comfort, and how wide a page is for a sign of full size.
const SIGN: f32 = 0.573;
const SIGN_WIDE: f32 = 2420.0;
/// The most points to a unit of words at the usual comfort.
const WORDS: f32 = 0.6;
/// How much of a wide space's extra width goes to the left of the yard, of
/// the village and of the shore.
const SPREAD: [f32; 3] = [0.12, 0.42, 0.5];

/// How far right the village is in the widest keyframe.
pub(super) const WIDE_VILLAGE: f32 = 100.0;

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
    /// The whole space. The scene fills it, unless it is so tall that the
    /// page goes on under the scene.
    pub area: Rect,
    /// The part of `area` the scene is painted in.
    pub scene: Rect,
    /// How many points the country goes on to the left of `scene`, behind the
    /// sidebar: only land, sky and snow, nothing anybody owns (`going_on`).
    pub beside: f32,
    /// Points to a unit of the picture.
    pub scale: f32,
    /// The picture's size in its own units.
    pub map: Vec2,
    /// How large the sign and the words at the top are, 0.42 to 1.
    pub sign_scale: f32,
    /// Width by height of the space, within the keyframes.
    pub(super) aspect: f32,
    /// How far into which pair of keyframes this shape falls.
    pub(super) between: (usize, f32),
    /// How much lower the ground is than the keyframes have it, for more sky.
    pub(super) lift: f32,
    pub comfort: f32,
    /// How far right of its keyframe the village is, in a very wide space.
    pub(super) spread: f32,
    village: Vec2,
    yard: Vec2,
    shore: Vec2,
    table: Vec2,
    pub(super) kite: Vec2,
    pub(super) way_in: [f32; 20],
    pub(super) yard_path: [f32; 14],
    /// A plot for each friend, in the order they joined.
    pub plots: Vec<Plot>,
    /// A page's own ground (`plain`): nothing of Home's is painted in front.
    pub(super) bare: bool,
}

impl Layout {
    /// `area`: everything the page has beside the sidebar and under the title
    /// bar. `friends`: how many there are.
    pub fn new(area: Rect, friends: usize) -> Layout {
        Layout::at_comfort(area, friends, 1.0)
    }

    /// `new` in a window where things are `comfort` times their usual size
    /// (`kit::comfort`).
    pub fn at_comfort(area: Rect, friends: usize, comfort: f32) -> Layout {
        let (cw, ch) = (area.width().max(1.0), area.height().max(1.0));
        let aspect = (cw / ch).clamp(KEYS[2].aspect, KEYS[0].aspect);
        let first = usize::from(aspect <= KEYS[1].aspect);
        let (a, b) = (&KEYS[first], &KEYS[first + 1]);
        let t = (a.aspect - aspect) / (a.aspect - b.aspect);
        let mix = |p: Vec2, q: Vec2| p + (q - p) * t;
        let size = mix(a.size, b.size);
        let shore = mix(a.shore, b.shore);
        let sign_scale = (cw / SIGN_WIDE).clamp(0.42, SIGN * comfort);
        // Sky is added until the sign at the top clears the lighthouse.
        let mut sky = 0.0;
        let most = MOST_SCALE * comfort;
        let scaled = |sky: f32| (cw / size.x).min(ch / (size.y + sky)).min(most);
        for _ in 0..16 {
            sky = (292.0 * sign_scale / scaled(sky) - 285.0 - shore.y).max(0.0);
        }
        // What the ground doesn't fill, more sky does.
        let all = ch / scaled(sky) - size.y;
        let sliver = (all - MOST_SKY) * scaled(sky) < SLIVER;
        sky = if sliver { all.max(sky) } else { MOST_SKY.max(sky) };
        let scale = scaled(sky);
        let map = vec2((size.x.max(cw / scale)).round(), (size.y + sky).round());
        // What a wide space has over its keyframe spreads the groups out.
        let extra = map.x - size.x.round();
        let [to_yard, to_village, to_shore] = SPREAD.map(|share| (extra * share).round());
        let down = |p: Vec2, right: f32| (p + vec2(right, sky)).round();
        let mut way_in: [f32; 20] = std::array::from_fn(|i| lerp(a.way_in[i], b.way_in[i], t));
        let mut yard_path: [f32; 14] = std::array::from_fn(|i| lerp(a.yard_path[i], b.yard_path[i], t));
        for path in [&mut way_in[..], &mut yard_path[..]] {
            path.iter_mut().skip(1).step_by(2).for_each(|y| *y += sky);
        }
        way_in.iter_mut().step_by(2).for_each(|x| *x += to_village);
        // From the one group to the other, bit by bit.
        for (i, x) in yard_path.iter_mut().step_by(2).enumerate() {
            *x += lerp(to_yard, to_village, (i as f32 - 2.0).max(0.0) / 4.0);
        }
        // Rounding leaves no gap.
        let high = map.y * scale;
        let high = if high > ch - 4.0 { ch } else { high.round() };
        let mut layout = Layout {
            area,
            scene: Rect::from_min_size(area.min, vec2(cw, high)),
            beside: 0.0,
            scale,
            map,
            sign_scale,
            aspect,
            between: (first, t),
            lift: map.y - lerp(a.size.y, b.size.y, t),
            comfort,
            spread: to_village,
            village: down(mix(a.village, b.village), to_village),
            yard: down(mix(a.yard, b.yard), to_yard),
            shore: down(shore, to_shore),
            table: down(mix(a.table, b.table), to_village),
            kite: mix(a.kite, b.kite),
            way_in,
            yard_path,
            plots: Vec::new(),
            bare: false,
        };
        layout.plots = plots::lay(&layout, friends);
        layout
    }

    /// The same with the country going on `beside` points to the left of it.
    /// Nothing in the scene moves for it.
    pub fn going_on(self, beside: f32) -> Layout {
        Layout { beside: beside.max(0.0), ..self }
    }

    /// All that is painted: `scene` and what goes on beside it.
    pub fn ground(&self) -> Rect {
        Rect::from_min_max(self.scene.min - vec2(self.beside, 0.0), self.scene.max)
    }

    /// `beside` in the picture's own units.
    pub(super) fn beside_units(&self) -> f32 {
        self.beside / self.scale
    }

    /// A place for something `wide` points wide at the picture's foot, `up`
    /// points above it, with no friend and nothing of the yard there: the
    /// middle, else on the way in, else as near the middle as there is room.
    pub fn clear_at_foot(&self, wide: f32, up: f32) -> Pos2 {
        let middle = self.scene.center().x;
        let way_in = self.scene.left() + self.way_in[0] * self.scale;
        let beside = (1..40).flat_map(|n| [-1.0, 1.0].map(|side| middle + side * n as f32 * wide / 4.0));
        let places = || [middle, way_in].into_iter().chain(beside.clone());
        let friendless = |x: &f32| self.no_friend_at(*x, wide, up);
        let x = places().find(|x| friendless(x) && self.no_spot_at(*x, wide, up)).or_else(|| places().find(friendless)).unwrap_or(middle);
        pos2(x, self.scene.bottom() - up)
    }

    /// No friend stands within something `wide` points wide at `x`, whose
    /// middle is `up` points above the picture's foot.
    fn no_friend_at(&self, x: f32, wide: f32, up: f32) -> bool {
        // Feet above it are behind it.
        let above = self.scene.bottom() - 2.0 * up;
        // An igloo and its buddy are one thing to click, and so is what is
        // between them.
        self.plots.iter().map(|p| p.room(self) * self.scale).all(|room| {
            let room = room.translate(self.scene.min.to_vec2());
            room.bottom() < above || (room.center().x - x).abs() > (room.width() * 1.1 + wide) / 2.0 + 4.0
        })
    }

    /// None of the yard's places is there either, whether something stands on
    /// it or not, so that it keeps its place when the yard changes.
    fn no_spot_at(&self, x: f32, wide: f32, up: f32) -> bool {
        let above = self.scene.bottom() - 2.0 * up;
        Spot::ALL.iter().filter(|spot| !spot.is_free()).all(|spot| {
            let (at, y) = spot.at();
            let foot = self.to_screen(Group::Yard, at, y);
            foot.y < above || (foot.x - x).abs() > (spot.width() * self.per_unit(y) + wide) * 0.5 + 4.0
        })
    }

    /// The same from the right: as near that corner as there is room, and
    /// clear of whatever stands at `taken`, `theirs` points wide.
    pub fn clear_at_right(&self, wide: f32, up: f32, (taken, theirs): (f32, f32)) -> Pos2 {
        let right = self.scene.right() - wide / 2.0 - 16.0;
        let free = |x: &f32| (x - taken).abs() > (wide + theirs) / 2.0 + 4.0 && self.no_friend_at(*x, wide, up);
        let left = self.scene.left() + wide / 2.0;
        let mut places = (0..40).map(|n| right - n as f32 * wide / 4.0).take_while(|x| *x > left);
        let x = places.clone().find(|x| free(x) && self.no_spot_at(*x, wide, up)).or_else(|| places.find(free)).unwrap_or(right);
        pos2(x, self.scene.bottom() - up)
    }

    /// Points to a unit of the words on the plates: they stop growing before
    /// the village does. A page's own scene says itself how large it is.
    pub fn words(&self) -> f32 {
        if self.bare { self.scale } else { self.scale.min(WORDS * self.comfort) }
    }

    /// A page's own scene in `area`, with its own ground: `across` units wide,
    /// shown from `top` units down (`depth` sizes things between 600 and 1440).
    /// Places are given in `Group::Village`.
    pub fn plain(area: Rect, across: f32, top: f32) -> Layout {
        let scale = area.width().max(1.0) / across;
        let map = vec2(across, area.height() / scale);
        Layout {
            area,
            scene: area,
            beside: 0.0,
            scale,
            map,
            sign_scale: 1.0,
            comfort: 1.0,
            spread: 0.0,
            aspect: map.x / map.y.max(1.0),
            between: (0, 0.0),
            lift: 0.0,
            village: vec2(0.0, -top),
            yard: Vec2::ZERO,
            shore: Vec2::ZERO,
            table: Vec2::ZERO,
            kite: Vec2::ZERO,
            way_in: [0.0; 20],
            yard_path: [0.0; 14],
            plots: Vec::new(),
            bare: true,
        }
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
