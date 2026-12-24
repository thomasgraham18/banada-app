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
            scene.begin(time, true, &[5, 25, 100]);
            ice::wall(ui.painter(), &places);
            scene.walrus(ui.painter(), &places);
            ice::table(ui.painter(), &places, true);
                scene.shoe(ui.painter(), &places);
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

/// Where each text of a frame was inked, in points.
fn inked(out: &egui::FullOutput) -> Vec<(String, Rect)> {
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.galley.mesh_bounds.translate(t.pos.to_vec2()))),
            _ => None,
        })
        .collect()
}

/// One frame of `draw` in a room of `size`.
fn drawn(size: (f32, f32), draw: impl FnMut(&mut egui::Ui, &Places, &mut Scene)) -> (Places, Vec<(String, Rect)>) {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let places = Places::new(Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1)));
    let (mut scene, mut draw) = (Scene::default(), draw);
    scene.begin(1.0, false, &[5, 25, 100]);
    let input = egui::RawInput { screen_rect: Some(places.rect), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| draw(ui, &places, &mut scene));
    out.textures_delta.clear();
    (places, inked(&out))
}

#[test]
fn long_words_stay_clear_of_the_coral_buttons_edges() {
    for size in [(1920.0, 1080.0), (960.0, 620.0), (700.0, 560.0)] {
        for words in ["Deal 1.68B + 540M", "Deal 300M + 600M", "Bet 888.8B + 888.8B"] {
            let (places, texts) = drawn(size, |ui, places, _| {
                rack::coral(ui, places, words, "your bet and your side bets", true);
            });
            let button = places.area(places.coral());
            assert_eq!(texts.len(), 2);
            // The large words, not the line under them.
            for (text, at) in texts.into_iter().take(1) {
                let free = places.len(16.0) - 0.5;
                assert!(at.left() - button.left() >= free && button.right() - at.right() >= free, "{size:?} {text:?} {at:?} in {button:?}");
                assert!(!text.contains('…'), "{text:?} is cut");
            }
        }
    }
}

#[test]
fn the_side_bets_names_fit_inside_their_tabs() {
    let tab = |name| TabLook { name, says: name, on: false };
    for size in [(1920.0, 1080.0), (1280.0, 720.0), (960.0, 620.0), (700.0, 560.0)] {
        for place in Place::ALL {
            let (places, texts) = drawn(size, |ui, places, scene| {
                let tabs = [tab("Pairs"), tab("21+3"), tab("Bounty")];
                let look = PlaceLook { name: "Your bet", empty: false, tabs: Some(tabs), names_inside: true, enabled: true };
                spot::place(ui, places, scene, place, &look);
            });
            for (i, name) in ["PAIRS", "21+3", "BOUNTY"].into_iter().enumerate() {
                let at = texts.iter().find(|t| t.0 == name).unwrap_or_else(|| panic!("{name}: {texts:?}")).1;
                let outline = spot::shape_of(&places, place, At::Tab(i as u8));
                // With a little room: a point further out is inside still.
                let out = at.expand(1.0);
                for corner in [out.left_top(), out.right_top(), out.left_bottom(), out.right_bottom()] {
                    assert!(spot::inside(&outline, corner), "{size:?} {place:?} {name} at {at:?} reaches the tab's edge at {corner:?}");
                }
            }
        }
    }
}

/// A table with 30 on the ring, whose chips can be dragged: the middle of the
/// three spots takes them, and the Pairs tab chips 0 to 2.
fn dragged(table: &mut Table, events: Vec<Event>, open: bool) -> Option<drag::Dropped> {
    table.time += 0.05;
    let places = table.places();
    let input = egui::RawInput { screen_rect: Some(places.rect), time: Some(table.time), events, ..Default::default() };
    let (scene, time) = (&mut table.scene, table.time);
    let mut said = None;
    let mut out = table.ctx.run_ui(input, |ui| {
        scene.begin(time, true, &[5, 10, 25, 50, 100]);
        let spots = [(Place::Middle, At::Ring), (Place::Middle, At::Tab(0))];
        let lies = [(Place::Middle, At::Ring, 30), (Place::Middle, At::Tab(0), 0)];
        let takes = |chip: usize| spots[..if chip < 3 { 2 } else { 1 }].to_vec();
        let labels = ["5", "10", "25", "50", "100"];
        said = scene.drag(ui, &places, &drag::Draggable { open, labels: &labels, bets: &lies, takes: &takes, spots: &spots });
        let _ = ui.allocate_rect(places.rect, egui::Sense::hover());
    });
    out.textures_delta.clear();
    said
}

fn button(at: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() }
}

/// Press at `from`, move to `to`, let go.
fn drag_to(table: &mut Table, from: Pos2, to: Pos2, open: bool) -> Option<drag::Dropped> {
    let down = dragged(table, vec![Event::PointerMoved(from), button(from, PointerButton::Primary, true)], open);
    let on_the_way = dragged(table, vec![Event::PointerMoved(to)], open);
    assert_eq!((down, on_the_way), (None, None));
    dragged(table, vec![button(to, PointerButton::Primary, false)], open)
}

#[test]
fn a_chip_is_dragged_to_a_spot_that_takes_it_and_a_bet_off_the_table() {
    for size in [(1920.0, 1080.0), (960.0, 620.0)] {
        let mut table = Table::new(size.0, size.1);
        dragged(&mut table, vec![], true);
        let p = table.places();
        let (ring, pairs, rack) = (p.at(p.ring(Place::Middle)), p.at(p.tab(Place::Middle, 0)), |i| p.at(p.rack_chip(i)));
        let nowhere = p.at(Pos2::new(60.0, 200.0));

        let put = |said: Option<drag::Dropped>| match said {
            Some(drag::Dropped::Put { chip, at, .. }) => Some((chip, at)),
            _ => None,
        };
        assert_eq!(put(drag_to(&mut table, rack(4), ring, true)), Some((4, At::Ring)), "{size:?}");
        assert_eq!(put(drag_to(&mut table, rack(2), pairs, true)), Some((2, At::Tab(0))));
        // The 100 is not for a side bet, and a chip let go on the ice is not bet.
        assert!(matches!(drag_to(&mut table, rack(4), pairs, true), Some(drag::Dropped::Refused { chip: 4, .. })));
        assert_eq!(drag_to(&mut table, rack(1), nowhere, true), None);
        assert_eq!(drag_to(&mut table, rack(1), ring, false), None, "betting is shut");

        assert!(matches!(drag_to(&mut table, ring, nowhere, true), Some(drag::Dropped::Off { at: At::Ring, .. })));
        // On another spot, or back on its own, it stays where it was.
        assert_eq!(drag_to(&mut table, ring, pairs, true), None);
        assert_eq!(drag_to(&mut table, ring, ring + vec2(20.0, 0.0), true), None);
        // A press that hardly moves is a click, not a drag.
        assert_eq!(drag_to(&mut table, ring, ring + vec2(2.0, 1.0), true), None);
        // Nothing lies on the tab to drag.
        assert_eq!(drag_to(&mut table, pairs, nowhere, true), None);

        // A right click takes the chip on top: 30 is a 25 with a 5 on it.
        dragged(&mut table, vec![Event::PointerMoved(ring), button(ring, PointerButton::Secondary, true)], true);
        let said = dragged(&mut table, vec![button(ring, PointerButton::Secondary, false)], true);
        assert_eq!(said, Some(drag::Dropped::Peel { place: Place::Middle, at: At::Ring, chip: 5 }));
    }
}
