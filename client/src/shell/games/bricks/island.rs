//! The village in the middle of the page: one island with each landmark on its
//! own plot, named, with what it gives; the next one staked out in amber and
//! the one after it as a faint plan; the friends' igloos round the square; and
//! Hunter's work site. Drawn with the shared scene (`banada_ui::scene`).

use banada_core::{
    buddy::{Friend, Glow},
    shells::Shells,
};
use banada_ui::{
    brick_art, igloo_art,
    scene::{depth, plate_bounds, Group, Layout, Place, Plate, Shown, Stage},
    sticker::Sticker,
};

use super::super::*;
use egui::Shape;
use crate::games::bricks::{self as rules, Landmark};

/// The island in its usual shape, in units, from `TOP` down.
const HIGH: f32 = 820.0;
const TOP: f32 = 620.0;
/// Never narrower in units than this: in a tall space the plots spread down
/// instead, so names keep their room.
const LEAST_ACROSS: f32 = 980.0;
/// Width by height the island is drawn in; a space of another shape leaves room
/// beside or above it.
/// The island's back and front edges, as shares of its height, and the sky
/// over it in units: the same in a tall space, which spreads the island only.
const BACK: f32 = 0.145;
const FRONT: f32 = 0.985;
const SKY: f32 = 80.0;
const NARROWEST: f32 = 0.7;
const WIDEST: f32 = 2.1;

/// Where friends' igloos stand, as shares of the island, in the order built.
const GUESTS: [(f32, f32); 10] =
    [(0.20, 0.52), (0.79, 0.47), (0.60, 0.84), (0.33, 0.27), (0.64, 0.28), (0.71, 0.80), (0.12, 0.68), (0.50, 0.99), (0.24, 0.64), (0.25, 0.39)];
/// The lantern path, from the player's door to the ice.
const LANTERNS: [(f32, f32); 3] = [(0.27, 0.85), (0.33, 0.79), (0.40, 0.73)];
/// An island narrower than this, in points, names only what is next and
/// Hunter's site: the rest is named on hover.
const ROOMY: f32 = 480.0;
/// Where the plates that aren't under a picture go.
const LANTERNS_NAMED: (f32, f32) = (0.27, 0.72);
/// Where the ice stands: the middle of the island.
const ICE: (f32, f32) = (0.50, 0.70);
const GUESTS_NAMED: (f32, f32) = (0.52, 0.87);
/// The igloo that name stands over, by its place in `GUESTS`.
const GUESTS_NAMED_OVER: usize = 7;
const TREES: [(f32, f32, f32); 5] = [(0.045, 0.25, 70.0), (0.085, 0.21, 50.0), (0.42, 0.17, 55.0), (0.945, 0.29, 75.0), (0.905, 0.24, 52.0)];

/// Where a landmark stands (shares of the island) and how wide it is.
fn plot(l: Landmark) -> (f32, f32, f32) {
    match l {
        Landmark::Igloo => (0.14, 0.89, 250.0),
        Landmark::Lanterns => (0.33, 0.79, 40.0),
        Landmark::Hut => (0.11, 0.35, 190.0),
        Landmark::Guests => (0.53, 0.78, 170.0),
        Landmark::Depot => (0.27, 0.24, 210.0),
        Landmark::Cocoa => (0.50, 0.24, 170.0),
        Landmark::Rink => (0.81, 0.69, 200.0),
        Landmark::Lighthouse => (0.89, 0.40, 135.0),
        Landmark::HotSpring => (0.90, 0.56, 180.0),
        Landmark::Tower => (0.73, 0.25, 135.0),
    }
}

fn picture(l: Landmark) -> Sticker {
    match l {
        Landmark::Igloo => Sticker::IglooAwake,
        Landmark::Lanterns => Sticker::Lantern,
        Landmark::Hut => Sticker::PlaceFishingHut,
        Landmark::Guests => Sticker::LittleCyan,
        Landmark::Depot => Sticker::PlaceDepot,
        Landmark::Cocoa => Sticker::PlaceCocoa,
        Landmark::Rink => Sticker::PlaceRink,
        Landmark::Lighthouse => Sticker::PlaceLighthouse,
        Landmark::HotSpring => Sticker::PlaceHotSpring,
        Landmark::Tower => Sticker::PlaceTower,
    }
}

/// Something on the island that answers the pointer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Spot {
    /// One that stands.
    Built(Landmark),
    /// The next one, and what it costs.
    Next(Landmark, Shells),
    /// A friend's igloo, by its place in the save.
    Guest(usize),
    Hunter,
    /// The block of ice in the middle, which the page draws and taps.
    Ice,
}

/// The ice block's picture, height for width.
pub(super) const ICE_TALL: f32 = 466.0 / 440.0;

/// What the island shows.
pub(super) struct Isle<'a> {
    pub save: &'a rules::BrickSave,
    pub friends: &'a [Friend],
    /// The keys of the friends who are here now.
    pub visiting: &'a [String],
    pub next: Option<(Landmark, Shells)>,
    /// Seconds, for what moves; `None` holds it still.
    pub time: Option<f64>,
    /// Hunter's clip and its seconds.
    pub hunter: (&'static str, f64),
}

/// The landmark after the next one: the faint plan.
fn after(save: &rules::BrickSave, next: Option<Landmark>) -> Option<Landmark> {
    let night = save.night();
    Landmark::ALL.into_iter().find(|l| l.opens_in() <= night && !save.has(*l) && Some(*l) != next && *l != Landmark::Guests)
}

/// The space the island takes of `rect`, centred.
fn fit(rect: Rect) -> Rect {
    let high = rect.height().min(rect.width() / NARROWEST);
    let wide = rect.width().min(high * WIDEST);
    Rect::from_center_size(rect.center(), vec2(wide, high))
}

/// Paint the island in `rect`; gives what is on it and where.
/// `most`: points to a unit, at most: in a larger space there is more snow
/// between things, not larger things.
pub(super) fn paint(painter: &Painter, rect: Rect, isle: &Isle<'_>, most: f32) -> Vec<(Rect, Spot)> {
    let area = fit(rect);
    let across = (HIGH * area.width() / area.height().max(1.0)).max(LEAST_ACROSS).max(area.width() / most.max(0.1));
    let high = across * area.height() / area.width().max(1.0);
    let layout = Layout::plain(area, across, TOP);
    let mut stage = Stage::new(&layout);
    stage.time = isle.time;
    // Narrow islands shrink what stands on them.
    let size = (across / 1300.0).clamp(0.72, 1.0);
    let sky = SKY.min(BACK * high);
    let deep = (FRONT * high - sky) / (FRONT - BACK);
    let back = TOP + sky - BACK * deep;
    // Sizes come from where a thing would stand in the usual shape, not from
    // how far a tall space has spread it.
    let place = |u: f32, v: f32, width: f32| {
        let y = back + v * deep;
        Place::new(Group::Village, u * across, y, width * size * depth(TOP + v * HIGH) / depth(y))
    };
    let under = |u: f32, v: f32| layout.to_screen(Group::Village, u * across, back + v * deep + 6.0);
    let named = |name: &str, line: &str, colour: Color32| {
        let mut plate = Plate::new(name, line, colour);
        (plate.beside, plate.above) = (true, false);
        plate
    };
    let roomy = area.width() >= ROOMY;
    let save = isle.save;
    let next = isle.next.map(|(l, _)| l);
    let later = after(save, next);
    let look = kit::look();
    let percent = format!("+{}%", rules::STAR_PERCENT);
    let mut spots = Vec::new();

    ground(&mut stage, &layout, (across, back, deep), save, next);
    let mut names = Names::default();
    // The ice is the largest thing on the island, in any shape of it.
    let wide = (across * 0.34).min(high * 0.38);
    let block = Place::new(Group::Village, ICE.0 * across, back + ICE.1 * deep, wide / depth(back + ICE.1 * deep));
    let ice = layout.rect(block, vec2(1.0, ICE_TALL));
    stage.lights.glow(&layout, block.moved(0.0, -wide * 0.3), wide * 0.8, kit::accent(), 0.5, 0.8);
    names.bodies.push(body(ice));
    for (u, v, width) in TREES {
        stage.sticker(Sticker::Spruce, place(u, v, width), Shown::default());
    }

    for l in Landmark::ALL {
        let (u, v, width) = plot(l);
        let at = place(u, v, width);
        let built = l != Landmark::Guests && save.has(l);
        let coming = next == Some(l);
        if !(built || coming || later == Some(l)) || l == Landmark::Guests {
            continue;
        }
        let parts: Vec<Place> = match l {
            Landmark::Lanterns => LANTERNS.iter().map(|&(u, v)| place(u, v, width)).collect(),
            _ => vec![at],
        };
        let mut hit: Option<Rect> = None;
        for part in parts {
            let shown = if built {
                stage.sticker(picture(l), part, Shown::default())
            } else {
                if coming {
                    stage.stakes(part.moved(0.0, -6.0), part.width * depth(part.y) * 0.6, Some(look.amber), true);
                }
                stage.ghost(picture(l), part, if coming { 0.7 } else { 0.3 });
                layout.rect(part, picture(l).size())
            };
            hit = Some(hit.map_or(shown, |r| r.union(shown)));
            names.bodies.push(body(shown));
        }
        if built {
            lit(&mut stage, l, at, &place);
        }
        let Some(hit) = hit else { continue };
        let plate = match () {
            _ if built => named(l.label(), &percent, look.mint),
            _ if coming => named(l.label(), "build next", look.amber),
            _ => {
                let mut plate = named(l.label(), "later", look.muted);
                plate.away = true;
                plate
            }
        };
        let (u, v) = if l == Landmark::Lanterns { LANTERNS_NAMED } else { (u, v) };
        if roomy || coming {
            // The path's name belongs to no one picture.
            let over = (l != Landmark::Lanterns).then(|| pos2(hit.center().x, hit.top()));
            names.tags.push(Tag { rank: if coming { 0 } else { 2 }, under: under(u, v), over, plate });
        }
        if built {
            spots.push((hit, Spot::Built(l)));
        } else if let Some((l, price)) = isle.next.filter(|_| coming) {
            spots.push((hit, Spot::Next(l, price)));
        }
    }

    spots.extend(guests(&mut stage, &layout, isle, &place, &under, &mut names, roomy));
    let (wall, stack) = (place(0.85, 0.89, 195.0), place(0.93, 0.95, 100.0));
    let seat = hunter(&mut stage, wall, stack, isle);
    spots.push((seat, Spot::Hunter));
    names.bodies.extend([body(seat.union(layout.rect(wall, Sticker::HalfWall.size()))), body(layout.rect(stack, Sticker::BrickStack.size()))]);
    names.tags.push(Tag { rank: 0, under: under(0.80, 0.93), over: None, plate: named("Hunter's work site", "", look.amber) });

    // A tag goes under its thing, or over it, where it covers nothing; else
    // the thing is named on hover. What is next and Hunter's always show.
    let Names { bodies, mut tags } = names;
    tags.sort_by_key(|t| t.rank);
    let mut taken: Vec<Rect> = Vec::new();
    let at = |u: f32, v: f32| layout.to_screen(Group::Village, u * across, back + v * deep);
    let (middle, half) = (at(0.5, 0.565), at(0.992, FRONT) - at(0.5, 0.565));
    let on_island = |r: Rect| {
        [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()].iter().all(|c| {
            let d = *c - middle;
            (d.x / half.x).abs().powf(3.6) + (d.y / half.y).abs().powf(3.6) <= 1.15
        })
    };
    for tag in tags {
        let free = |r: Rect| on_island(r) && !bodies.iter().chain(&taken).any(|b| b.intersects(r));
        let over = tag.over.map(|p| (p, Plate { above: true, ..tag.plate.clone() }));
        let found = std::iter::once((tag.under, tag.plate.clone()))
            .chain(over)
            .map(|(p, plate)| (plate_bounds(painter, &layout, p, &plate), p, plate))
            .find(|(r, ..)| free(*r));
        let shown = match found {
            Some((r, p, plate)) => Some((r, p, plate)),
            None if tag.rank == 0 => Some((plate_bounds(painter, &layout, tag.under, &tag.plate), tag.under, tag.plate)),
            None => None,
        };
        if let Some((r, p, plate)) = shown {
            taken.push(r);
            stage.plate(p, plate);
        }
    }

    stage.paint(painter);
    // Last, so a click on the ice is never taken by a neighbour.
    spots.push((ice, Spot::Ice));
    spots
}

/// What stands on the island, and the tags that ask for room beside it.
#[derive(Default)]
struct Names {
    bodies: Vec<Rect>,
    tags: Vec<Tag>,
}

/// A name asking for a place: under its thing, or else over it.
struct Tag {
    /// Who gets room first; 0 always shows.
    rank: u8,
    under: Pos2,
    over: Option<Pos2>,
    plate: Plate,
}

/// What a tag must not cover of a picture: all but its clear margin.
fn body(picture: Rect) -> Rect {
    picture.shrink2(picture.size() * 0.12)
}

/// The light a landmark gives, and its smoke.
fn lit(stage: &mut Stage<'_>, l: Landmark, at: Place, place: &impl Fn(f32, f32, f32) -> Place) {
    let warm = Color32::from_rgb(0xff, 0x9f, 0x4d);
    let (layout, wide) = (stage.layout, at.width * depth(at.y));
    match l {
        Landmark::Igloo => stage.lights.glow(layout, at.moved(10.0, 10.0), wide * 0.55, warm, 0.7, 0.42),
        Landmark::Lanterns => {
            for (u, v) in LANTERNS {
                let part = place(u, v, 0.0).moved(0.0, -40.0);
                stage.lights.glow(layout, part, 60.0, warm, 0.5, 0.9);
            }
        }
        Landmark::Tower => stage.lights.glow(layout, at.moved(0.0, -wide), wide, kit::look().violet, 0.5, 1.0),
        _ => stage.lights.glow(layout, at.moved(0.0, -wide * 0.2), wide * 0.6, warm, 0.45, 0.6),
    }
}

/// The friends' igloos round the square, and the plot for the next one.
fn guests(
    stage: &mut Stage<'_>,
    layout: &Layout,
    isle: &Isle<'_>,
    place: &impl Fn(f32, f32, f32) -> Place,
    under: &impl Fn(f32, f32) -> Pos2,
    names: &mut Names,
    roomy: bool,
) -> Vec<(Rect, Spot)> {
    const IGLOO: f32 = 170.0;
    let look = kit::look();
    let mut spots = Vec::new();
    for (i, guest) in isle.save.guests.iter().take(GUESTS.len()).enumerate() {
        let (u, v) = GUESTS[i];
        let at = place(u, v, IGLOO);
        let friend = isle.friends.iter().find(|f| f.key == guest.key);
        let here = isle.visiting.contains(&guest.key);
        let what = match friend.map(|f| f.card.buddy.glow) {
            Some(Glow::Amber) => Sticker::LittleAmber,
            Some(Glow::Violet) => Sticker::LittleViolet,
            Some(Glow::Mint) => Sticker::LittleMint,
            _ => Sticker::LittleCyan,
        };
        let shown = Shown { away: !here, finish: 0 };
        let rect = stage.sticker(what, at, shown);
        let name = match (guest.name.as_str(), friend) {
            ("", Some(f)) => f.card.name.clone(),
            ("", None) => "A friend".to_owned(),
            (name, _) => name.to_owned(),
        };
        let wide = at.width * depth(at.y);
        if here {
            stage.door(at);
            stage.smoke(at.moved(-wide * 0.12, -wide * 0.62), depth(at.y));
            stage.lights.glow(layout, at.moved(wide * 0.1, 6.0), wide * 0.6, Color32::from_rgb(0xff, 0x9f, 0x4d), 0.6, 0.42);
            if let Some(friend) = friend {
                let tall = at.width * 0.62;
                let beside = Place { width: tall, ..at.moved(wide * 0.55, 8.0) };
                names.bodies.push(body(layout.rect(beside, vec2(1.0, 1.0))));
                stage.buddy(Dressed::from_card(&friend.card), beside);
            }
        }
        // With many friends only those here are named; the others on hover.
        if roomy && (here || isle.save.guests.len() <= 6) {
            let line = if here { format!("+{}%", rules::VISITOR_PERCENT) } else { String::new() };
            let mut plate = Plate::new(name, line, if here { look.mint } else { look.cyan });
            (plate.beside, plate.above, plate.away) = (true, false, !here);
            names.tags.push(Tag { rank: if here { 1 } else { 3 }, under: under(u, v), over: Some(pos2(rect.center().x, rect.top())), plate });
        }
        names.bodies.push(body(rect));
        spots.push((rect, Spot::Guest(i)));
    }
    let count = isle.save.guests.len();
    if let Some((l, price)) = isle.next.filter(|(l, _)| *l == Landmark::Guests && count < GUESTS.len()) {
        let (u, v) = GUESTS[count];
        let at = place(u, v, IGLOO);
        stage.stakes(at.moved(0.0, -6.0), at.width * depth(at.y) * 0.6, Some(look.amber), true);
        stage.ghost(Sticker::LittleCyan, at, 0.7);
        let mut plate = Plate::new(l.label(), "build next", look.amber);
        (plate.beside, plate.above) = (true, false);
        let rect = layout.rect(at, Sticker::LittleCyan.size());
        names.bodies.push(body(rect));
        names.tags.push(Tag { rank: 0, under: under(u, v), over: Some(pos2(rect.center().x, rect.top())), plate });
        spots.push((rect, Spot::Next(l, price)));
    }
    // Only where an igloo stands under it: it floats over bare snow before.
    if roomy && count > GUESTS_NAMED_OVER {
        let mut plate = Plate::new("Guest igloos", format!("+{}%", rules::STAR_PERCENT), look.mint);
        (plate.beside, plate.above) = (true, false);
        names.tags.push(Tag { rank: 4, under: under(GUESTS_NAMED.0, GUESTS_NAMED.1), over: None, plate });
    }
    spots
}

/// Hunter on the half-built wall, the cut bricks beside it: where taps land.
fn hunter(stage: &mut Stage<'_>, at: Place, stack: Place, isle: &Isle<'_>) -> Rect {
    let wall = stage.sticker(Sticker::HalfWall, at, Shown::default());
    stage.sticker(Sticker::BrickStack, stack, Shown::default());
    // The wall's own picture is `brick_art`'s: the seat is where it has it.
    let high = wall.height() / brick_art::WALL_RISE;
    let seat = pos2(wall.center().x, wall.bottom() - brick_art::wall_seat(high));
    let scale = high * 2.6 / 30.0;
    let ((clip, t), moving) = (isle.hunter, isle.time.is_some());
    stage.add(at.moved(0.0, 2.0), move |painter| igloo_art::paint_foreman(painter, clip, t, moving, seat, scale));
    Rect::from_min_max(seat - vec2(10.0, 22.0) * scale, wall.right_bottom())
}

/// The island itself: its cliff of ice, the snow, the square and the paths.
fn ground(stage: &mut Stage<'_>, layout: &Layout, (across, back, deep): (f32, f32, f32), save: &rules::BrickSave, next: Option<Landmark>) {
    let p = stage.palette;
    let at = move |u: f32, v: f32| layout.to_screen(Group::Village, u * across, back + v * deep);
    // A rounded square, a little uneven.
    let edge = |down: f32| -> Vec<Pos2> {
        (0..72)
            .map(|i| {
                let a = i as f32 / 72.0 * std::f32::consts::TAU;
                let (s, c) = a.sin_cos();
                let round = |v: f32| v.signum() * v.abs().powf(0.55);
                at(0.5 + 0.492 * round(c), 0.565 + 0.42 * round(s)) + vec2(0.0, down * layout.scale)
            })
            .collect()
    };
    let s = layout.scale;
    let paths: Vec<Pos2> = Landmark::ALL
        .into_iter()
        .filter(|l| !matches!(l, Landmark::Lanterns | Landmark::Guests | Landmark::Cocoa))
        .filter(|l| save.has(*l) || next == Some(*l))
        .map(|l| {
            let (u, v, _) = plot(l);
            at(u, v)
        })
        .chain([at(0.82, 0.87)])
        .collect();
    let square = at(ICE.0, ICE.1 - 0.02);
    let (top, side, deep) = (edge(0.0), edge(14.0), edge(30.0));
    stage.lay(move |painter| {
        painter.add(Shape::convex_polygon(deep, p.cliff_low, Stroke::NONE));
        painter.add(Shape::convex_polygon(side, p.cliff_high, Stroke::NONE));
        painter.add(Shape::convex_polygon(top, p.land_mid, Stroke::new((3.0 * s).max(1.0), p.shore_edge)));
        painter.add(Shape::ellipse_filled(square, vec2(across * 0.2, 60.0) * s, p.path));
        for door in paths {
            let line = [door, square];
            painter.extend(Shape::dashed_line(&line, Stroke::new((12.0 * s).max(3.0), p.path), 16.0 * s, 9.0 * s));
        }
    });
}
