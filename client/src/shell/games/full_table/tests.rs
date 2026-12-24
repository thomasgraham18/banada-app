//! The whole of the pieces drawn, clicked and left to move.

use banada_ui as kit;
use eframe::egui::{self, vec2, Event, PointerButton, Pos2, Rect};

use super::{
    places::Place,
    rack, spot,
    spot::{At, PlaceLook, TabLook},
    *,
};

struct Table {
    ctx: egui::Context,
    scene: Scene,
    size: eframe::egui::Vec2,
    time: f64,
}

impl Table {
    fn new(w: f32, h: f32) -> Table {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        ctx.enable_accesskit();
        Table { ctx, scene: Scene::default(), size: vec2(w, h), time: 100.0 }
    }

    fn places(&self) -> Places {
        Places::new(Rect::from_min_size(Pos2::ZERO, self.size))
    }

    fn frame(&mut self, events: Vec<Event>) -> (egui::FullOutput, Option<At>, Option<usize>) {
        self.time += 0.05;
        let places = self.places();
        let input = egui::RawInput { screen_rect: Some(places.rect), time: Some(self.time), events, ..Default::default() };
        let (mut pressed, mut chip) = (None, None);
        let (scene, time) = (&mut self.scene, self.time);
        let mut out = self.ctx.run_ui(input, |ui| {
            let say = |n: u64| n.to_string();
            scene.begin(time, true, [5, 25, 100]);
            ice::wall(ui.painter(), &places);
            scene.walrus(ui.painter(), &places);
            ice::table(ui.painter(), &places, true);
            let tabs = [TabLook { name: "Pairs", says: "Pairs rule", on: true }, TabLook { name: "21+3", says: "Poker rule", on: false }, TabLook { name: "Bounty", says: "Bounty rule", on: false }];
            let look = PlaceLook { name: "Your bet", empty: false, tabs: Some(tabs), names_inside: false, enabled: true };
            pressed = spot::place(ui, &places, scene, Place::Middle, &look);
            let chips = [rack::RackChip { label: "5", name: "5 chip" }, rack::RackChip { label: "25", name: "25 chip" }, rack::RackChip { label: "100", name: "100 chip" }];
            chip = rack::rack(ui, &places, scene, &chips, 1, true);
            scene.pile(ui.painter(), &places, Pile::Bet(Place::Middle), 130, Spot::Bet(Place::Middle), Width::BET, &say, false);
            scene.card(ui.painter(), &places, 1, places.card(0, 1, 2, 0), None, false);
            scene.finish(ui, &places, &say);
        });
        out.textures_delta.clear();
        (out, pressed, chip)
    }

    /// Move there, press and let go.
    fn click(&mut self, at: Pos2) -> (Option<At>, Option<usize>) {
        let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Event::PointerMoved(at)]);
        let down = self.frame(vec![button(true)]);
        let up = self.frame(vec![button(false)]);
        (down.1.or(up.1), down.2.or(up.2))
    }
}

#[test]
fn a_press_counts_on_the_shape_that_is_drawn() {
    for size in [(1920.0, 1080.0), (960.0, 620.0)] {
        let mut table = Table::new(size.0, size.1);
        table.frame(vec![]);
        let p = table.places();
        for i in 0..3 {
            let at = p.at(p.tab(Place::Middle, i));
            assert_eq!(table.click(at).0, Some(At::Tab(i as u8)), "tab {i} at {size:?}");
        }
        assert_eq!(table.click(p.at(p.ring(Place::Middle))).0, Some(At::Ring));
        // Next to the top of the left tab, in its box and the middle one's: the
        // left one, where its shape is.
        for i in 0..3u8 {
            let shape = spot::shape_of(&p, Place::Middle, At::Tab(i));
            let box_of = Rect::from_points(&shape);
            let corners = [box_of.left_top(), box_of.right_top(), box_of.left_bottom(), box_of.right_bottom()];
            for corner in corners {
                let just_in = corner + (box_of.center() - corner) * 0.04;
                let on: Vec<At> = [At::Ring, At::Tab(0), At::Tab(1), At::Tab(2)].into_iter().filter(|&a| spot::inside(&spot::shape_of(&p, Place::Middle, a), just_in)).collect();
                assert_eq!(table.click(just_in).0, on.first().copied(), "corner {corner:?} of tab {i}");
            }
        }
        assert_eq!(table.click(p.at(p.rack_chip(2))).1, Some(2));
        let corner = p.rack_chip(0) - egui::Vec2::splat(p.rack_d * 0.46);
        assert_eq!(table.click(p.at(corner)).1, None);
    }
}

#[test]
fn everything_to_press_has_a_name_and_the_ice_is_laid_out_once() {
    let mut table = Table::new(1920.0, 1080.0);
    table.frame(vec![]);
    let built = ice::kept(&table.ctx);
    let (out, ..) = table.frame(vec![]);
    assert!(built.is_some() && ice::kept(&table.ctx) == built);
    let update = out.platform_output.accesskit_update.expect("accesskit is on");
    let names: Vec<_> = update.nodes.iter().filter(|(_, n)| n.role() == egui::accesskit::Role::Button).filter_map(|(_, n)| n.label().map(str::to_owned)).collect();
    for name in ["Your bet", "Pairs rule", "Poker rule", "Bounty rule", "5 chip", "25 chip, picked", "100 chip"] {
        assert!(names.iter().any(|n| n == name), "{name}: {names:?}");
    }
    table.size = vec2(960.0, 620.0);
    table.frame(vec![]);
    assert_ne!(ice::kept(&table.ctx), built);
}

#[test]
fn the_walrus_finishes_his_move_and_goes_back_to_standing() {
    let mut table = Table::new(960.0, 620.0);
    table.frame(vec![]);
    table.scene.play(Clip::Nod);
    table.frame(vec![]);
    assert_eq!(table.scene.clip, Clip::Nod);
    table.time += 3.0;
    table.frame(vec![]);
    assert_eq!(table.scene.clip, Clip::Idle);
}
