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
