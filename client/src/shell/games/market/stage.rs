//! The village the thing looked at stands in, at the size it has at Home: the
//! buddy's own igloo, the thing where it goes, and the buddy beside it.

use banada_core::{
    stall::Place as Kind,
    village::{Decor, Once},
};
use banada_ui::{backdrop, sprite::Pose, tag_frame::Tag, wares};

use super::*;
use crate::shell::signpost;

/// Everything here is measured where the buddy's igloo is `wares::IGLOO` wide,
/// from the middle of the igloo's foot, down being more.
type At = (f32, f32);

/// How a thing is shown among the rest.
struct World {
    /// Where the igloo stands, if it does.
    house: Option<f32>,
    /// Others that stand there: what, where, and how many times its size.
    others: Vec<(Sticker, At, f32)>,
    /// The thing itself, how large, and how faint.
    thing: (At, f32, f32),
    /// The buddy's feet and height.
    buddy: (At, f32),
    /// What has to be seen: its middle, and how wide it is.
    middle: At,
    span: f32,
}

impl World {
    fn new(house: Option<f32>, thing: At, times: f32, buddy: (At, f32), middle: At, span: f32) -> World {
        World { house, others: Vec::new(), thing: (thing, times, 1.0), buddy, middle, span }
    }

    /// On the igloo.
    fn dome(at: At, times: f32, middle: f32) -> World {
        World::new(Some(0.0), at, times, ((212.0, 30.0), 150.0), (62.0, middle), 470.0)
    }

    fn sky(at: At, times: f32) -> World {
        World::new(Some(-70.0), at, times, ((120.0, 34.0), 140.0), (22.0, -150.0), 500.0)
    }

    /// Between two igloos.
    fn path(at: At, times: f32) -> World {
        let others = vec![(Sticker::LittleViolet, (-205.0, -44.0), 1.0), (Sticker::LittleAmber, (215.0, -44.0), 1.0)];
        World { others, ..World::new(None, at, times, ((0.0, 92.0), 125.0), (0.0, -34.0), 590.0) }
    }

    /// Beside the igloo, `wide` across.
    fn ground(wide: f32) -> World {
        let x = 145.0 + wide / 2.0 + 16.0;
        World::new(Some(0.0), (x, 26.0), 1.0, ((x + wide / 2.0 + 66.0, 34.0), 140.0), (x - 10.0, -58.0), 390.0 + wide * 0.4)
    }

    /// Beside the igloo, its picture's middle where `ground` has its foot: a
    /// flag flies to one side of its pole, and the buddy may not stand on it.
    fn beside(what: Sticker) -> World {
        let wide = wares::width(what);
        let mut world = World::ground(wide);
        world.thing.0 .0 += (what.foot().x - 0.5) * wide;
        world.buddy.0 .0 += (70.0 - wide).max(0.0) * 0.5;
        world
    }

    /// Something for the whole village, by itself.
    fn alone(wide: f32, high: f32, faint: f32) -> World {
        let span = (high * 1.36).max(wide + 230.0).max(400.0);
        let world = World::new(None, (0.0, 0.0), 1.0, ((wide / 2.0 + 62.0, 26.0), 130.0), (38.0, -high / 2.0 + 6.0), span);
        World { thing: ((0.0, 0.0), 1.0, faint), ..world }
    }
}

fn high(what: Sticker) -> f32 {
    wares::width(what) * what.size().y / what.size().x
}

/// The world of a thing with a sticker, and its sticker.
fn world(pick: &Pick, desk: &Desk) -> Option<(Sticker, World)> {
    let save = desk.igloo.get();
    Some(match pick {
        Pick::Item(item) if item.is_worn() => return None,
        Pick::Item(item) => {
            let what = wares::item(*item).filter(|_| *item != Item::IceChips)?;
            let world = match item {
                _ if item.is_dome_light() => {
                    let (at, times) = wares::on_the_dome(*item);
                    World::dome(at, times, -100.0)
                }
                Item::PaperStar => World::dome((8.0, -146.0), 1.35, -128.0),
                Item::Kite => World::sky((130.0, -330.0), 1.15),
                _ => World::beside(what),
            };
            (what, world)
        }
        Pick::Decor(thing) => {
            let what = wares::decor(*thing, desk.dressed().buddy.glow);
            let world = match thing {
                Decor::Vane => World::dome((62.0, -128.0), 1.15, -128.0),
                Decor::Chimney => World::dome((-52.0, -128.0), 1.15, -128.0),
                Decor::Moon => World::sky((130.0, -190.0), 1.15),
                Decor::Snowfall => World::sky((20.0, -90.0), 2.2),
                Decor::Balloon => World::sky((130.0, -345.0), 1.15),
                Decor::Terns => World::sky((130.0, -300.0), 1.5),
                Decor::Boardwalk => World::path((0.0, 16.0), 1.4),
                // Whoever left it has walked on, or it would stand in its own trail.
                Decor::Paws => World { buddy: ((-165.0, 96.0), 125.0), ..World::path((20.0, 40.0), 1.6) },
                Decor::Bunting => World::path((0.0, 8.0), 1.75),
                _ => World::beside(what),
            };
            (what, world)
        }
        Pick::Once(once) => {
            let what = wares::once(*once);
            let world = match once {
                Once::Firework => World::new(Some(-70.0), (110.0, -110.0), 1.7, ((120.0, 34.0), 140.0), (22.0, -165.0), 540.0),
                Once::SkyLantern => World::sky((130.0, -330.0), 1.15),
                Once::Sparkler => World::new(Some(-190.0), (122.0, -30.0), 1.05, ((28.0, 26.0), 175.0), (10.0, -90.0), 380.0),
                Once::Cocoa => World::beside(what),
            };
            (what, world)
        }
        Pick::Project(project) => {
            let what = wares::project(*project);
            // Fainter until it is nearer.
            let share = pots::share(*project, desk.village.pot(*project).as_ref());
            let faint = if save.village.built(*project) || share >= 1.0 { 1.0 } else { 0.35 + 0.5 * share };
            (what, World::alone(wares::width(what), high(what), faint))
        }
        Pick::Goal(goal) => {
            let what = wares::goal(*goal);
            let faint = if save.village.raised.contains(goal) { 1.0 } else { 0.6 };
            (what, World::alone(wares::width(what), high(what), faint))
        }
        Pick::Deck(_) | Pick::Chips(_) | Pick::CardCamo(_) | Pick::ChipCamo(_) | Pick::Stall(_) => return None,
    })
}

/// The scene in `rect`. `panel`: what stands over it at the right.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(ui: &mut egui::Ui, size: Size, rect: Rect, panel: Option<Rect>, pick: Option<&Pick>, trying: Option<u8>, desk: &Desk, shelf: &Shelf, pip: &str) {
    let narrow = size.narrow();
    let px = |units: f32| size.px(units);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    backdrop::paint(&painter, rect, backdrop::Place::Market);
    let ground = rect.top() + rect.height() * backdrop::MARKET_GROUND;
    // The room left of the panel, and Pip's corner of it.
    let left = px(if narrow { 90.0 } else { 150.0 });
    let right = panel.map_or(rect.right() - px(14.0), |p| p.left());
    let room = Rect::from_min_max(pos2(rect.left() + left, rect.top()), pos2(right - px(10.0), rect.bottom()));
    // What Pip says, laid out first: tall things keep under it in a low window.
    let (at, units, most) = if narrow { (vec2(12.0, 8.0), 36.0, 270.0) } else { (vec2(22.0, 16.0), 58.0, 310.0) };
    let from = rect.min + vec2(px(at.x), px(at.y));
    let wrap = px(most).min((right - from.x - px(20.0)).max(px(160.0)));
    let lay = |line: String| painter.layout(line, size.font(text, 17.0), backdrop::INK, wrap);
    let words = lay(pip.to_owned());
    let start = pos2(from.x + px(6.0), from.y + px(units * 1.24 + 10.0));
    let said = Rect::from_min_size(start, words.size());
    // Room for the longest thing he says, so nothing moves when he says another.
    let most = tale::pips(&desk.name()).map(|line| lay(line).size()).fold(words.size(), Vec2::max);
    let kept = Rect::from_min_size(start, most).expand(px(8.0));
    let scene = Scene { ui, painter: &painter, rect, unit: size.u, room, ground, said: kept, desk, trying };
    match pick {
        None => {}
        Some(pick) => scene.paint(pick, shelf),
    }

    // Pip keeps the stall, in his corner.
    let moves = desk.moves && kit::smooth::watched(ui.ctx());
    if moves {
        kit::smooth::next(ui.ctx());
    }
    let tall = (rect.height() * 0.3).min(px(150.0));
    let foot = pos2(rect.left() + px(if narrow { 14.0 } else { 26.0 }) + tall * 0.36, rect.bottom() - px(24.0));
    igloo_art::paint_pip(&painter, "idle", if moves { ui.input(|i| i.time) } else { 0.0 }, moves, foot, tall / PIP);

    let title = size.fit(from).title_in(&painter, 4.0, units * 0.62, egui::Align::Min, units, 420.0, backdrop::TITLE, "Open all night");
    painter.galley(said.min, words, backdrop::INK);
    named(ui, title, "title", "Open all night");
    named(ui, said, "pip-says", &format!("Pip: {pip}"));

    backdrop::frame(ui.painter(), rect, px(9.0), kit::look().ground, Stroke::new(px(2.0).max(1.5), kit::accent()));
    let name = pick.map_or("Nothing", |p| p.name(shelf));
    named(ui, rect, "stage", &format!("{name} on the stage"));
}

/// About where a buddy `tall` high on `foot` is, tail and all.
fn about(foot: Pos2, tall: f32) -> Rect {
    Rect::from_min_max(foot - vec2(tall * 0.62, tall), foot + vec2(tall * 0.62, 0.0))
}

/// How high Pip is in his model's units, cap and all.
const PIP: f32 = 20.0;

struct Scene<'a> {
    ui: &'a egui::Ui,
    painter: &'a Painter,
    rect: Rect,
    /// Points to one of the page's units.
    unit: f32,
    /// Where the thing may be.
    room: Rect,
    ground: f32,
    /// Where Pip's words stand, whichever they are.
    said: Rect,
    desk: &'a Desk<'a>,
    trying: Option<u8>,
}

impl Scene<'_> {
    fn paint(&self, pick: &Pick, shelf: &Shelf) {
        let (painter, h) = (self.painter, self.rect.height());
        let at = |y: f32| pos2(self.room.center().x, self.rect.top() + h * y);
        let around = |wide: f32, tall: f32, y: f32| {
            let mut place = Rect::from_center_size(at(y), vec2(self.room.width() * wide, h * tall));
            if place.intersects(self.said) {
                place.min.y = self.said.bottom();
            }
            place
        };
        match pick {
            Pick::Item(item) if item.is_worn() => self.worn(*item),
            Pick::Item(item) if item.is_frame() => self.sign(*item),
            Pick::Deck(deck) => cards::fan(painter, around(0.86, 0.5, 0.47), &cards::look(self.desk, *deck), &[("A", 0), ("J", 1), ("Q", 2), ("K", 3)]),
            Pick::Chips(set) => {
                // The five values, and the big chip after them.
                let (above, below) = around(0.7, 0.7, 0.47).split_top_bottom_at_fraction(0.5);
                cards::piles(painter, above, *set, None, &[&[0, 0], &[1, 1, 1], &[2, 2]]);
                cards::piles(painter, below, *set, None, &[&[3, 3, 3], &[4, 4], &[banada_ui::chip_sets::BIG]]);
            }
            Pick::CardCamo(camo) => cards::fan(painter, around(0.86, 0.5, 0.47), &cards::camo_look(self.desk, *camo), &[("A", 0), ("J", 1), ("Q", 2), ("K", 3)]),
            Pick::ChipCamo(camo) => {
                // On the chips they play with.
                let set = self.desk.igloo.get().chip_set;
                let (above, below) = around(0.7, 0.7, 0.47).split_top_bottom_at_fraction(0.5);
                cards::piles(painter, above, set, *camo, &[&[0, 0], &[1, 1, 1], &[2, 2]]);
                cards::piles(painter, below, set, *camo, &[&[3, 3, 3], &[4, 4], &[banada_ui::chip_sets::BIG]]);
            }
            Pick::Stall(_) => self.stall(pick, shelf),
            _ => match world(pick, self.desk) {
                Some((what, world)) => {
                    let coat = self.trying.unwrap_or_else(|| pick.thing().map_or(0, |t| finishes::shown(&self.desk.igloo.get().finishes, t)));
                    let time = shimmer(self.ui, self.desk);
                    let (foot, times, alpha) = world.thing;
                    let place = |origin, k| wares::place(what, origin, foot, times, k);
                    self.world(&world, place, |origin, k| {
                        kit::finish::paint(painter, coat, time, |p| kit::sticker::paint_in(p, place(origin, k), what, Pose { alpha, ..Pose::default() }));
                    });
                }
                // The few that are drawn: card backs, chips, the trail.
                None => {
                    if let Pick::Item(item) = pick {
                        igloo_art::paint_item(painter, around(0.5, 0.4, 0.5), *item);
                    }
                }
            },
        }
    }

    /// Points to a unit, for `span` units to fit.
    fn scale(&self, span: f32) -> f32 {
        // No larger than this in a tall window: the rest of it is sky.
        (self.room.width() / span).min(self.rect.height() / (span * 0.94)).min(1.35 * self.unit)
    }

    /// How much smaller, and how far to the right, all of it has to be to stay
    /// clear of Pip's words. `places`: where everything is at a share of its size.
    fn clear(&self, places: impl Fn(f32) -> Vec<Rect>) -> (f32, f32) {
        let mut found = (1.0, 0.0);
        for step in 0..=20 {
            let share = 1.0 - step as f32 * 0.025;
            let all = places(share);
            let over = all.iter().filter(|r| r.intersects(self.said)).map(|r| self.said.right() - r.left()).fold(0.0, f32::max);
            let free = self.room.right() - all.iter().map(|r| r.right()).fold(f32::MIN, f32::max);
            found = (share, over.min(free.max(0.0)));
            if over <= free.max(0.0) {
                break;
            }
        }
        #[cfg(test)]
        for place in places(found.0) {
            if place.translate(vec2(found.1 + 0.1, 0.0)).shrink(0.2).intersects(self.said) {
                tests::COVERED.with_borrow_mut(|c| c.push(format!("{place:?} moved {} over {:?}", found.1, self.said)));
            }
        }
        found
    }

    /// The igloo and what is around it, `thing` between that and the buddy.
    /// `at`: where the thing is.
    fn world(&self, world: &World, at: impl Fn(Pos2, f32) -> Rect, thing: impl FnOnce(Pos2, f32)) {
        let full = self.scale(world.span);
        let origin = |k: f32| pos2(self.room.center().x - world.middle.0 * k, self.ground);
        let (share, right) = self.clear(|share| {
            let k = full * share;
            let origin = origin(k);
            let ((x, y), tall) = world.buddy;
            let mut all = vec![at(origin, k), about(origin + vec2(x, y) * k, tall * k)];
            all.extend(world.others.iter().map(|(what, at, times)| wares::place(*what, origin, *at, *times, k)));
            all.extend(world.house.map(|x| wares::place(Sticker::IglooAwake, origin, (x, 0.0), 1.0, k)));
            all
        });
        let k = full * share;
        let middle = self.room.center().x + right;
        let paint = |what: Sticker, origin: Pos2, at: At, times: f32, k: f32| {
            kit::sticker::paint_in(self.painter, wares::place(what, origin, at, times, k), what, Pose::default());
        };
        // Neighbours far off, where there is room beside it all: whole, or not
        // at all, and a little closer where that is what it takes.
        let far = (k * 0.8).min((middle - self.rect.left() - 10.0) / 555.0);
        let far = if far < k * 0.6 { k * 0.8 } else { far };
        for (what, at) in [(Sticker::Spruce, (-500.0_f32, -40.0_f32)), (Sticker::LittleCyan, (-370.0, -66.0))] {
            let place = wares::place(what, pos2(middle, self.ground), at, 1.0, far);
            if at.0.abs() > world.span / 2.0 + 40.0 && place.left() > self.rect.left() + 8.0 {
                kit::sticker::paint_in(self.painter, place, what, Pose::default());
            }
        }
        let origin = origin(k) + vec2(right, 0.0);
        for &(what, at, times) in &world.others {
            paint(what, origin, at, times, k);
        }
        if let Some(x) = world.house {
            paint(Sticker::IglooAwake, origin, (x, 0.0), 1.0, k);
        }
        thing(origin, k);
        let ((x, y), tall) = world.buddy;
        self.buddy(&self.desk.dressed(), origin + vec2(x, y) * k, tall * k);
    }

    /// The player's own buddy on `foot`, `tall` high if it is grown: a small
    /// one is smaller here too, but never too small to see.
    fn buddy(&self, d: &Dressed, foot: Pos2, tall: f32) {
        let tall = tall * d.relative_size().clamp(0.62, 1.0);
        let own = tall / kit::buddy3d::tall(d).max(0.8);
        let time = buddy::alive(self.ui, d, self.desk.moves);
        art::paint_stage(self.painter, d, buddy::standing(d, foot, own), own / d.relative_size(), Pose::default(), time);
    }

    /// The buddy close up, wearing it.
    fn worn(&self, item: Item) {
        let mut d = self.desk.dressed();
        d.wear = Some(item);
        d.hat = d.hat.filter(|h| !same_spot(*h, item));
        d.stage = d.stage.max(Stage::Fledgling);
        // An aura reaches far over its buddy: smaller, so all of it fits.
        let share = if d.buddy.aura.is_some() { 0.6 } else { 0.66 };
        let own = (self.rect.height() * share / kit::buddy3d::tall(&d).max(0.8)).min(self.room.width() * 0.78);
        let time = buddy::alive(self.ui, &d, self.desk.moves);
        let foot = pos2(self.room.center().x, self.ground + self.rect.height() * 0.05);
        let high = own * kit::buddy3d::tall(&d);
        let (share, right) = self.clear(|share| vec![about(foot, high * share)]);
        let (own, foot) = (own * share, foot + vec2(right, 0.0));
        art::paint_stage(self.painter, &d, buddy::standing(&d, foot, own), own / d.relative_size(), Pose::default(), time);
    }

    /// The buddy's sign, as it hangs on the post, with the frame around its name.
    fn sign(&self, frame: Item) {
        let (painter, h) = (self.painter, self.rect.height());
        let k = (self.room.width() / 420.0).min(h / 330.0);
        let mut board = Rect::from_center_size(pos2(self.room.center().x, self.rect.top() + h * 0.43), vec2(376.0, 112.0) * k);
        if board.expand(10.0 * k).intersects(self.said) {
            board = board.translate(vec2(0.0, self.said.bottom() + 10.0 * k - board.top()));
        }
        let middle = board.center();
        let stake = Rect::from_min_max(pos2(middle.x - 40.0 * k, board.bottom() - 6.0 * k), pos2(middle.x - 20.0 * k, self.ground + 10.0 * k));
        kit::paint::gradient_rect(painter, stake, 0.0, false, |t| backdrop::WOOD.0.lerp_to_gamma(backdrop::WOOD.1, t));
        painter.rect_stroke(stake, 0.0, Stroke::new(2.0 * k, backdrop::WOOD_EDGE), egui::StrokeKind::Outside);
        painter.add(egui::Shape::convex_polygon(signpost::board(board), backdrop::BOARD, Stroke::new(4.0 * k, backdrop::BOARD_EDGE)));
        let head = Rect::from_center_size(pos2(board.left() + 58.0 * k, middle.y), Vec2::splat(84.0 * k));
        kit::buddy3d::paint_head(painter, &self.desk.dressed(), head, 1.0);
        let tag = Tag::fitted(painter, frame, &self.desk.name(), vec2(222.0, 92.0) * k);
        tag.paint(painter, pos2(head.right() + 8.0 * k, middle.y - tag.size().y / 2.0), signpost::frame_time(self.ui, self.desk.moves));
    }

    /// One of the owner's own things, by the igloo or over it.
    fn stall(&self, pick: &Pick, shelf: &Shelf) {
        let Some(entry) = pick.entry(shelf) else { return };
        let Some(picture) = entry.picture.as_deref() else {
            return self.world(&World::ground(100.0), |origin, _| Rect::from_pos(origin), |_, _| {});
        };
        let natural = super::super::stall::fitted(picture, 120.0, 160.0);
        let sky = entry.thing.place() == Some(Kind::Sky);
        let world = if sky { World::sky((130.0, -270.0), 1.15) } else { World::ground(natural.x) };
        let ((x, y), times, _) = world.thing;
        let place = |origin: Pos2, k: f32| {
            let size = natural * times * k;
            let foot = origin + vec2(x, y) * k;
            if sky { Rect::from_center_size(foot, size) } else { Rect::from_min_size(foot - vec2(size.x / 2.0, size.y), size) }
        };
        self.world(&world, place, |origin, k| {
            super::super::stall::draw(self.painter, entry, picture, place(origin, k), self.desk.moves);
        });
    }
}

/// Three glowing lines after something that moves; the points go from it
/// backwards. `k`: how big a unit is.
pub fn trail(painter: &Painter, points: impl Iterator<Item = Pos2>, k: f32) {
    let points: Vec<Pos2> = points.collect();
    for (dy, color) in [(-8.0, kit::pal::mint()), (0.0, art::glow_color(banada_core::buddy::Glow::Cyan)), (8.0, kit::pal::violet())] {
        for (i, two) in points.windows(2).enumerate() {
            let alpha = 0.75 * (1.0 - i as f32 / points.len() as f32);
            let two = [two[0] + vec2(0.0, dy * k), two[1] + vec2(0.0, dy * k)];
            painter.line_segment(two, Stroke::new(5.0 * k, color.gamma_multiply(alpha * 0.25)));
            painter.line_segment(two, Stroke::new(1.8 * k, color.gamma_multiply(alpha)));
        }
    }
}
