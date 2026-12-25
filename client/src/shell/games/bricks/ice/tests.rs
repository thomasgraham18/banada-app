use std::time::Duration;

use banada_core::buddy::Buddy;
use banada_ui::{self as kit, buddy::Dressed};
use eframe::egui::{self, pos2, vec2, Event, PointerButton, Pos2, Rect, ViewportId};
use rapier3d::prelude::Vector;

use super::{camera::CZ, world::{B, BH}, Block, Bud, Did, Ice, Now, Over};
use crate::games::bricks::Landmark;

struct Rig {
    ctx: egui::Context,
    ice: Ice,
    time: f64,
    size: egui::Vec2,
    blocks: Vec<Block>,
    buds: Vec<Bud>,
    meter: u32,
    flurry: Option<f32>,
    did: Vec<Did>,
}

impl Rig {
    fn new(w: f32, h: f32) -> Rig {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let blocks = Landmark::ALL.into_iter().enumerate().map(|(i, landmark)| Block { landmark, built: i < 5, next: i == 5 }).collect();
        let mut rig = Rig { ctx, ice: Ice::default(), time: 1.0, size: vec2(w, h), blocks, buds: Vec::new(), meter: 0, flurry: None, did: Vec::new() };
        rig.frame(Vec::new());
        rig
    }

    fn with_buds(mut self) -> Rig {
        self.buds = ["you", "Ada", "Bo"].iter().map(|&key| Bud { key: key.into(), dressed: Dressed::plain(Buddy::of(key)), friend: key != "you" }).collect();
        self.frame(Vec::new());
        self
    }

    fn area(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, self.size)
    }

    /// One frame; returns how long until the next is wanted.
    fn frame(&mut self, events: Vec<Event>) -> Duration {
        self.time += 1.0 / 60.0;
        let input = egui::RawInput { screen_rect: Some(self.area()), time: Some(self.time), focused: true, events, ..Default::default() };
        let area = self.area();
        let unit = (area.width() / 1440.0).min(area.height() / 850.0).max(0.45);
        let now = Now { blocks: &self.blocks, buds: &self.buds, meter: self.meter, flurry: self.flurry, unit, head: 82.0 * unit, moves: true, hunter: None, night: 1 };
        let (ice, did) = (&mut self.ice, &mut self.did);
        let mut out = self.ctx.run_ui(input, |ui| did.extend(ice.show(ui, area, &now)));
        out.textures_delta.clear();
        out.viewport_output[&ViewportId::ROOT].repaint_delay
    }

    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds * 60.0) as u32 {
            self.frame(Vec::new());
        }
    }

    fn add(&mut self, at: Vector) -> u64 {
        let id = self.ice.add_brick(super::ink::pink(), at, Vector::ZERO, 0.0);
        let i = self.ice.toy_index(id).unwrap();
        self.ice.set_free(i);
        self.ice.toys[i].used = 1;
        id
    }

    fn place(&self, id: u64) -> Vector {
        self.ice.body(self.ice.toy(id).unwrap()).translation()
    }

    fn cells_out(&self) -> usize {
        self.ice.cube.cells.iter().filter(|c| !c.on).count()
    }
}

#[test]
fn twenty_hits_burst_the_cube_and_it_comes_back_whole() {
    let mut rig = Rig::new(960.0, 660.0).with_buds();
    for n in 1..20 {
        rig.ice.hit(None, Some("+1".into()), false);
        rig.meter = n;
        rig.frame(Vec::new());
        assert_eq!(rig.cells_out(), n as usize);
    }
    rig.ice.hit(None, Some("+1".into()), true);
    (rig.meter, rig.flurry) = (0, Some(1.0));
    assert!(rig.ice.busy());
    rig.run(1.5);
    assert!(!rig.ice.busy());
    assert_eq!(rig.cells_out(), 0);
    rig.ice.hit(None, Some("+2".into()), false);
    rig.frame(Vec::new());
    assert_eq!(rig.cells_out(), 0, "a flurry leaves it whole");
    rig.flurry = None;
    rig.frame(Vec::new());
    assert!(rig.ice.cube.cells.iter().all(|c| c.on && c.color == super::ink::pink()));
}

#[test]
fn a_drained_meter_gives_bricks_back() {
    let mut rig = Rig::new(960.0, 660.0);
    for n in [7, 3, 0, 5] {
        rig.meter = n;
        rig.frame(Vec::new());
        assert_eq!(rig.cells_out(), n as usize);
    }
}

#[test]
fn loose_bricks_stay_within_the_cap_and_on_the_ice() {
    let mut rig = Rig::new(1366.0, 768.0).with_buds();
    for frame in 0..1200_u32 {
        if frame % 7 == 0 {
            rig.ice.hit(None, None, false);
        }
        if frame % 311 == 0 {
            rig.ice.deliver(None, 4);
            rig.ice.pour(6);
        }
        if frame % 37 == 0 && !rig.ice.toys.is_empty() {
            let i = frame as usize % rig.ice.toys.len();
            let at = rig.ice.cam.at(rig.ice.body(&rig.ice.toys[i]).translation()).at;
            rig.ice.down(at);
            if frame % 74 == 0 {
                for step in 1..6 {
                    rig.ice.moved(at + vec2(step as f32 * 60.0, step as f32 * -40.0));
                    rig.ice.pass(1.0 / 60.0);
                }
            }
            rig.ice.up();
        }
        rig.frame(Vec::new());
        let cam = rig.ice.cam;
        let live = rig.ice.toys.iter().filter(|t| t.gone.is_none() && Some(t.id) != rig.ice.held).count();
        assert!(live <= rig.ice.cap(), "{live} bricks, room for {}", rig.ice.cap());
        for toy in &rig.ice.toys {
            let p = rig.ice.body(toy).translation();
            let inside = p.x.abs() <= cam.hw + 0.1 && p.z >= cam.d0 - 0.1 && p.z <= cam.d1 + 0.1 && p.y >= -0.1 && p.y <= cam.roof + 2.1;
            assert!(inside, "frame {frame}: {p:?}");
        }
    }
}

#[test]
fn a_neat_stack_of_five_stands() {
    let mut rig = Rig::new(1366.0, 768.0);
    let x = rig.ice.cam.hw - 0.9;
    let ids: Vec<u64> = (0..5).map(|n| rig.add(Vector::new(x, BH + n as f32 * (B + 0.005), 1.5))).collect();
    rig.run(3.0);
    for (n, id) in ids.into_iter().enumerate() {
        let p = rig.place(id);
        assert!((p.y - BH - n as f32 * B).abs() < 0.12 && (p.x - x).abs() < 0.2 && (p.z - 1.5).abs() < 0.2, "{n}: {p:?}");
    }
}

#[test]
fn hitting_a_brick_in_the_air_keeps_the_streak() {
    let mut rig = Rig::new(1366.0, 768.0);
    let id = rig.add(Vector::new(3.0, BH, 2.0));
    rig.run(0.5);
    for n in 1..=10 {
        let i = rig.ice.toy_index(id).unwrap();
        let at = rig.ice.cam.at(rig.place(id)).at;
        rig.ice.bounce(i, at, 1.0);
        rig.run(0.4);
        assert_eq!(rig.ice.toy(id).unwrap().combo, n);
    }
    rig.run(4.0);
    assert_eq!(rig.ice.toy(id).unwrap().combo, 0, "landing ends it");
}

#[test]
fn tidied_bricks_dont_overlap() {
    let mut rig = Rig::new(1366.0, 768.0).with_buds();
    rig.ice.pour(24);
    rig.run(4.0);
    assert!(rig.ice.restack());
    rig.run(3.0);
    let at: Vec<Vector> = rig.ice.toys.iter().filter(|t| t.gone.is_none()).map(|t| rig.ice.body(t).translation()).collect();
    assert!(at.len() > 10);
    for (i, a) in at.iter().enumerate() {
        for b in &at[i + 1..] {
            let d = (*a - *b).abs();
            assert!(d.max_element() > B - 0.1, "{a:?} and {b:?}");
        }
    }
}

#[test]
fn what_is_left_alone_comes_to_rest() {
    let mut rig = Rig::new(960.0, 660.0);
    // Big landmark pictures have the app's own light moving in their ice.
    rig.blocks.clear();
    rig.ice.deliver(None, 5);
    rig.ice.hit(None, Some("+3".into()), false);
    rig.meter = 1;
    rig.run(12.0);
    assert!(!rig.ice.moving(), "still moving: {:?}", rig.ice.toys.iter().map(|t| rig.ice.body(t).linvel()).collect::<Vec<_>>());
}

#[test]
fn every_press_in_a_frame_counts() {
    let mut rig = Rig::new(960.0, 660.0).with_buds();
    let at = rig.ice.cam.see(0.0, 1.5, CZ + 1.5).at;
    rig.frame(vec![Event::PointerMoved(at)]);
    let button = |button, pressed| Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
    let click = [button(PointerButton::Primary, true), button(PointerButton::Primary, false)];
    rig.frame([click.clone(), click.clone(), click].concat());
    assert_eq!(rig.did, vec![Did::Tapped(at); 3]);
    rig.did.clear();
    rig.frame(vec![button(PointerButton::Secondary, true), button(PointerButton::Secondary, false)]);
    rig.frame(Vec::new());
    assert!(rig.did.is_empty());
}

#[test]
fn blocks_and_buddies_are_pressed_and_hovered() {
    let mut rig = Rig::new(1366.0, 768.0).with_buds();
    for over in [Over::Block(2), Over::Bud("you".into())] {
        let at = match &over {
            // The top of a block is inside its bounding box, the middle may not be.
            Over::Block(i) => rig.ice.spot(&Over::Block(*i)).center(),
            Over::Bud(_) | Over::Hunter => rig.ice.spot(&over).center(),
        };
        rig.frame(vec![Event::PointerMoved(at)]);
        rig.frame(Vec::new());
        assert_eq!(rig.ice.hovered(), Some(over.clone()));
        rig.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Default::default() }]);
        rig.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
    }
    assert_eq!(rig.did, vec![Did::Block(2), Did::Bud("you".into())]);
}

#[test]
fn it_lays_out_at_any_size() {
    for (w, h) in [(960.0, 660.0), (1366.0, 768.0), (1920.0, 1080.0), (3440.0, 1440.0), (620.0, 500.0)] {
        let rig = Rig::new(w, h).with_buds();
        let area = rig.area().expand(1.0);
        let cam = rig.ice.cam;
        assert!([cam.u, cam.hw, cam.d0, cam.d1, cam.roof, cam.door.r, cam.door.t, cam.door.at.x, cam.door.at.y].iter().all(|v| v.is_finite()), "{w}x{h}");
        let mut rects = vec![("cube", rig.ice.cube_rect(&cam)), ("left foot", rig.ice.block_rect(0)), ("right foot", rig.ice.block_rect(8)), ("top", rig.ice.block_rect(4))];
        rects.extend(["you", "Ada", "Bo"].map(|k| (k, rig.ice.spot(&Over::Bud(k.into())))));
        for (what, rect) in rects {
            assert!(rect.is_finite() && area.contains_rect(rect), "{w}x{h} {what}: {rect:?}");
        }
        assert!(cam.door.r > rig.ice.cube_rect(&cam).width() / 2.0, "{w}x{h}: the arch goes round the cube");
    }
}

#[test]
fn a_still_ice_is_where_it_ends() {
    let mut ice = Ice::default();
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 660.0));
    let now = Now { blocks: &[], buds: &[], meter: 0, flurry: None, unit: 0.7, head: 60.0, moves: false, hunter: None, night: 1 };
    let input = || egui::RawInput { screen_rect: Some(area), ..Default::default() };
    ctx.run_ui(input(), |ui| drop(ice.show(ui, area, &now))).textures_delta.clear();
    ice.hit(None, Some("+1".into()), true);
    assert!(!ice.busy(), "no breath and no falling cube");
    ice.pour(5);
    assert!(ice.rain.is_empty() && ice.fx.sparks.is_empty() && ice.fx.shake == 0.0);
}

/// How long a busy frame takes, buddies aside (the graphics card draws those):
/// `cargo test -p client ice::tests::speed -- --ignored --nocapture`.
#[test]
#[ignore]
fn speed() {
    let mut rig = Rig::new(1440.0, 850.0);
    rig.ice.pour(24);
    rig.meter = 8;
    rig.run(1.0);
    let (mut show, mut mesh) = (Duration::ZERO, Duration::ZERO);
    let frames = 300;
    for n in 0..frames {
        if n % 20 == 0 {
            rig.ice.shock();
        }
        rig.time += 1.0 / 60.0;
        let area = rig.area();
        let input = egui::RawInput { screen_rect: Some(area), time: Some(rig.time), ..Default::default() };
        let now = Now { blocks: &rig.blocks, buds: &[], meter: 8, flurry: None, unit: 1.0, head: 82.0, moves: true, hunter: None, night: 1 };
        let ice = &mut rig.ice;
        let start = std::time::Instant::now();
        let mut out = rig.ctx.run_ui(input, |ui| drop(ice.show(ui, area, &now)));
        show += start.elapsed();
        out.textures_delta.clear();
        let start = std::time::Instant::now();
        let meshes = rig.ctx.tessellate(out.shapes, out.pixels_per_point);
        mesh += start.elapsed();
        assert!(!meshes.is_empty());
    }
    println!("{} bricks: frame {:?}, tessellating {:?}", rig.ice.toys.len(), show / frames, mesh / frames);
}

const SIZES: [(f32, f32); 6] = [(960.0, 660.0), (1366.0, 768.0), (1920.0, 1080.0), (1720.0, 1300.0), (3440.0, 1440.0), (760.0, 1200.0)];

#[test]
fn a_new_cube_starts_below_the_income() {
    for (w, h) in SIZES {
        let lay = super::super::layout::Layout::of(Rect::from_min_size(Pos2::ZERO, vec2(w, h - 40.0)));
        let area = lay.points(lay.stage);
        let cam = super::camera::Camera::fit(area, lay.fit.k, lay.fit.len(82.0));
        let top = cam.see(0.0, 3.0 + cam.drop(), CZ - 2.1).at.y;
        assert!(top >= area.top() + cam.head - 1.0, "{w}x{h}: {top}");
    }
}

/// He has his place at every size, in view and clear of the cube.
#[test]
fn hunter_sits_in_view_everywhere() {
    for (w, h) in SIZES {
        let page = Rect::from_min_size(Pos2::ZERO, vec2(w, h - 40.0));
        let lay = super::super::layout::Layout::of(page);
        let mut rig = Rig::new(w, h);
        let area = lay.points(lay.stage);
        let now = Now { blocks: &[], buds: &[], meter: 0, flurry: None, unit: lay.fit.k, head: lay.fit.len(82.0), hunter: lay.wall.map(|r| lay.points(r)), moves: true, night: 1 };
        rig.ice.begin(area, &now);
        let him = rig.ice.hunter_rect();
        assert!(page.contains_rect(him) && him.width() > 40.0, "{w}x{h}: {him:?}");
        match lay.wall {
            Some(wall) => assert!(lay.points(wall).expand(1.0).contains_rect(him) && !area.intersects(him), "{w}x{h}: {him:?}"),
            None => {
                assert!(area.contains_rect(him) && him.right() < rig.ice.cube_rect(&rig.ice.cam).center().x, "{w}x{h}: {him:?}");
                assert_eq!(rig.ice.what(him.center()), super::hands::What::Hunter);
            }
        }
    }
}

/// Bricks thrown, rained and slid about never end up in his wall.
#[test]
fn no_brick_stays_in_hunters_wall() {
    let mut rig = Rig::new(960.0, 660.0).with_buds();
    for _ in 0..6 {
        rig.ice.deliver(None, 4);
        rig.ice.pour(6);
        rig.run(2.0);
    }
    rig.run(3.0);
    let wall = rig.ice.hunter_on_ice().unwrap();
    for toy in &rig.ice.toys {
        let p = rig.ice.body(toy).translation();
        // Half the wall and half a brick, less a little.
        assert!(p.y > 1.0 || (p.x - wall.x).abs() > 1.2 || (p.z - wall.z).abs() > 0.5, "{p:?} in {wall:?}");
    }
}

/// The brick the eye sees at `at`: the last one painted over it.
fn seen(ice: &Ice, at: Pos2) -> Option<usize> {
    let (cube, turn) = (&ice.cube, ice.cube.pose());
    let eye = super::camera::Camera::eye();
    let middle = |i: usize| {
        let c = cube.cells[i].at.map(|v| v as f32);
        turn * Vector::new(c[0], c[1] + 1.5, c[2]) + Vector::new(0.0, cube.fall + cube.y, CZ)
    };
    let mut order: Vec<usize> = (0..27).filter(|&i| cube.cells[i].on).collect();
    order.sort_by(|&a, &b| middle(a).dot(eye).total_cmp(&middle(b).dot(eye)));
    order.into_iter().rev().find(|&i| {
        let half = if cube.cells[i].grow < 1.0 { 0.15 + 0.35 * cube.cells[i].grow } else { 0.5 };
        let corner = |x: f32, y: f32, z: f32| ice.cam.at(middle(i) + turn * Vector::new(x, y, z) * half).at;
        let faces = [-1.0, 1.0].into_iter().flat_map(|s| {
            let around = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0_f32)];
            [around.map(|(a, b)| corner(s, a, b)), around.map(|(a, b)| corner(a, s, b)), around.map(|(a, b)| corner(a, b, s))]
        });
        faces.into_iter().any(|quad| {
            let sides = [0, 1, 2, 3].map(|n| {
                let (a, b) = (quad[n], quad[(n + 1) % 4]);
                (b - a).x * (at - a).y - (b - a).y * (at - a).x
            });
            sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
        })
    })
}

impl Rig {
    /// A press and its release at each of `at`, all in one frame, counted as
    /// the page does. `pays`: not too fast for that.
    fn click(&mut self, at: &[Pos2], pays: bool) {
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        self.did.clear();
        self.frame(at.iter().flat_map(|&at| [Event::PointerMoved(at), button(at, true), button(at, false)]).collect());
        for did in std::mem::take(&mut self.did) {
            let Did::Tapped(at) = did else { continue };
            self.meter += u32::from(pays && !self.ice.busy() && self.flurry.is_none());
            self.ice.hit(Some(at), pays.then(|| "+1".into()), false);
        }
    }

    fn on(&self) -> Vec<bool> {
        self.ice.cube.cells.iter().map(|c| c.on).collect()
    }

    /// Points all over the cube, the same ones every time.
    fn points(&self) -> impl Iterator<Item = Pos2> + use<> {
        let rect = self.ice.cube_rect(&self.ice.cam);
        let mut n = 7_u32;
        std::iter::from_fn(move || {
            let mut roll = || {
                n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (n >> 8) as f32 / (1 << 24) as f32
            };
            Some(rect.lerp_inside(vec2(roll(), roll())))
        })
    }
}

/// Thomas: "when I click, it should delete that block."
#[test]
fn the_brick_under_the_pointer_is_the_one_that_goes() {
    let mut rig = Rig::new(1366.0, 768.0);
    let mut points = rig.points();
    let (mut clicks, mut tilted, mut grew) = (0, 0, 0);
    while clicks < 1500 {
        rig.ice.clear();
        if rig.meter >= 19 {
            rig.meter = 0;
            rig.run(0.5);
        }
        let at = points.next().unwrap();
        let Some(brick) = seen(&rig.ice, at) else {
            rig.frame(Vec::new());
            continue;
        };
        clicks += 1;
        tilted += u32::from(rig.ice.cube.rx.abs() + rig.ice.cube.rz.abs() > 0.03);
        let before = rig.on();
        // Now and then the meter drains in the very frame of the click.
        let drains = clicks % 5 == 0 && rig.meter > 0;
        let back = drains.then(|| *rig.ice.cube.out.last().unwrap());
        rig.meter -= u32::from(drains);
        grew += u32::from(drains);
        rig.click(&[at], true);
        let mut want = before;
        if let Some(back) = back {
            want[back] = true;
        }
        want[brick] = false;
        assert_eq!(rig.on(), want, "click {clicks} at {at:?} on brick {brick}");
        // The next click comes while the cube still wobbles.
        rig.frame(Vec::new());
        assert_eq!(rig.on(), want, "click {clicks}: the count takes no other brick");
    }
    assert!(tilted > 300 && grew > 100, "{tilted} {grew}");
}

#[test]
fn two_clicks_in_a_frame_take_two_seen_bricks() {
    let mut rig = Rig::new(1366.0, 768.0);
    let mut points = rig.points();
    for _ in 0..200 {
        rig.ice.clear();
        rig.meter = 0;
        rig.run(0.4);
        let (a, b) = (points.next().unwrap(), points.next().unwrap());
        let (Some(first), Some(second)) = (seen(&rig.ice, a), seen(&rig.ice, b)) else { continue };
        rig.click(&[a, b], true);
        assert!(!rig.ice.cube.cells[first].on && !rig.ice.cube.cells[second].on, "{first} and {second}");
        assert_eq!(rig.cells_out(), 2);
    }
}

/// Too fast to pay, in a flurry, or while a new cube falls: still that one,
/// and it grows back.
#[test]
fn a_click_that_fills_nothing_still_takes_the_seen_brick() {
    let mut rig = Rig::new(1366.0, 768.0);
    let mut points = rig.points();
    let mut takes = |rig: &mut Rig, pays: bool, what: &str| {
        rig.ice.clear();
        let (at, brick) = points.by_ref().find_map(|at| Some((at, seen(&rig.ice, at)?))).unwrap();
        let had = rig.ice.toys.len();
        rig.click(&[at], pays);
        assert_eq!(rig.ice.toys.len(), had + 1, "{what}");
        let fresh: Vec<usize> = (0..27).filter(|&i| rig.ice.cube.cells[i].grow == 0.0).collect();
        assert_eq!(fresh, [brick], "{what} at {at:?}");
    };
    for _ in 0..60 {
        takes(&mut rig, false, "too fast");
        rig.run(0.05);
    }
    rig.flurry = Some(1.0);
    for _ in 0..60 {
        takes(&mut rig, true, "in a flurry");
        rig.run(0.05);
    }
    rig.ice.cube.fall = 2.0;
    rig.frame(Vec::new());
    assert!(rig.ice.cube.fall > 1.0);
    // Where it will land there is nothing to break yet.
    rig.ice.clear();
    let low = rig.ice.cam.see(0.0, 0.2, CZ + 2.0).at;
    assert_eq!(seen(&rig.ice, low), None);
    rig.click(&[low], true);
    assert!(rig.ice.toys.is_empty());
}

#[test]
fn in_a_gap_the_nearest_brick_goes_and_the_sparks_are_on_it() {
    let mut rig = Rig::new(1366.0, 768.0);
    for (i, c) in rig.ice.cube.cells.iter_mut().enumerate() {
        c.on = c.at[1] < 1;
        if !c.on {
            rig.ice.cube.out.push(i);
        }
    }
    rig.meter = 9;
    rig.frame(Vec::new());
    let gap = rig.ice.cam.see(0.0, 2.9, CZ - 1.9).at;
    assert_eq!(seen(&rig.ice, gap), None);
    rig.click(&[gap], true);
    assert_eq!(rig.cells_out(), 10);
    let gone = &rig.ice.cube.cells[*rig.ice.cube.out.last().unwrap()];
    assert_eq!(gone.at, [1, 0, -1], "the back corner is the nearest");
    assert!(rig.ice.fx.sparks.iter().all(|s| s.at.distance(gap) > 5.0));
}

/// A full ice of bricks left lying in view, the first put down the oldest.
fn full_ice(rig: &mut Rig) -> Vec<u64> {
    let (hw, d1) = (rig.ice.cam.hw, rig.ice.cam.d1);
    let n = rig.ice.cap();
    let ids = (0..n)
        .map(|i| {
            let (side, step) = (if i % 2 == 0 { -1.0 } else { 1.0 }, i / 2);
            let at = Vector::new(side * (hw - 0.6 - (step / 5) as f32), BH, d1 - 0.6 - (step % 5) as f32);
            let id = rig.add(at);
            rig.ice.toys.last_mut().unwrap().used = 0;
            id
        })
        .collect();
    rig.run(2.0);
    // Those behind Hunter count as played with, so that the rest all show.
    for i in 0..rig.ice.toys.len() {
        rig.ice.toys[i].used = u32::from(rig.ice.hidden(i));
    }
    ids
}

/// The ones in `ids` that lie in full view, oldest first.
fn in_view(ice: &Ice, ids: &[u64]) -> Vec<u64> {
    ids.iter().copied().filter(|&id| ice.toy(id).unwrap().used == 0).collect()
}

fn melting(ice: &Ice) -> Vec<u64> {
    ice.toys.iter().filter(|t| t.gone.is_some()).map(|t| t.id).collect()
}

#[test]
fn a_brick_nobody_can_see_melts_first() {
    let mut rig = Rig::new(1366.0, 768.0);
    let ids = full_ice(&mut rig);
    assert!(melting(&rig.ice).is_empty());
    // The newest of the old ones goes round behind the cube.
    let behind = *ids.last().unwrap();
    let i = rig.ice.toy_index(behind).unwrap();
    let body = rig.ice.toys[i].body;
    rig.ice.world.phys.bodies[body].set_translation(Vector::new(0.0, BH, CZ - 2.2), true);
    rig.run(2.0);
    assert!(rig.ice.hidden(rig.ice.toy_index(behind).unwrap()));
    rig.add(Vector::new(0.0, 3.5, 2.0));
    assert_eq!(melting(&rig.ice), [behind]);
}

#[test]
fn with_all_in_view_the_oldest_melts_but_not_by_the_pointer() {
    let mut rig = Rig::new(1366.0, 768.0);
    let ids = full_ice(&mut rig);
    let ids = in_view(&rig.ice, &ids);
    rig.add(Vector::new(0.0, 3.5, 2.0));
    assert_eq!(melting(&rig.ice), [ids[0]]);
    rig.run(1.0);
    rig.ice.mouse = Some(rig.ice.cam.at(rig.place(ids[1])).at);
    rig.add(Vector::new(0.0, 3.5, 2.0));
    let gone = melting(&rig.ice);
    assert!(gone.len() == 1 && gone[0] != ids[1], "{gone:?}");
}
