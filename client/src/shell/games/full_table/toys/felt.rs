//! The presses the toys hear: the bare felt, the cards' corners, the Walrus and
//! your buddy. Called right after the felt is painted, so that every button,
//! chip and ring laid on it afterwards takes the press first.

use eframe::egui::{self, pos2, vec2, CursorIcon, Rect, Sense};

use super::bend::Grip;
use super::knock::part_at;
use crate::services::{
    card_sounds::{self, Cue},
    voices,
};
use crate::shell::games::full_table::{Clip, Places, Scene};

/// The cards are left alone this long after a chip was in the air: a press that
/// just misses a chip must not take a card.
const SETTLED: f64 = 0.6;

pub(in crate::shell::games) fn felt(ui: &mut egui::Ui, places: &Places, scene: &mut Scene, friends: bool) {
    let (now, moves) = (scene.now(), scene.moves());
    if !moves {
        scene.grip = None;
        return;
    }
    if scene.chips_up() {
        scene.aloft = Some(now);
    }
    let up = scene.aloft.is_some_and(|t| now - t < SETTLED);
    let (pressed, down, pointer) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.latest_pos()));
    // (A quick click on a slow frame is down and up at once.)
    let mine = |r: &egui::Response| pressed && (r.is_pointer_button_down_on() || r.clicked());

    // The bare felt, under everything.
    let table = Rect::from_min_max(pos2(places.cx - places.rx, places.yb), pos2(places.cx + places.rx, places.cy + places.ry - places.rim));
    let knocked = ui.interact(places.area(table), ui.scope_id().with("felt"), Sense::click());
    if let Some(p) = pointer.filter(|_| mine(&knocked) && !up) {
        let at = ((p - places.rect.min) / places.s).to_pos2();
        let soft = scene.knocks.knock(at, now);
        let (step, near) = part_at(places, at);
        card_sounds::knock(step, near, soft);
        if let Some(words) = voices::knocked(now).filter(|_| !scene.hushed) {
            scene.pokes.say_aloud(words, now);
            scene.play(Clip::Nod);
        }
    }

    // A card's corner: the cards of the last frame, the later lying over.
    for (i, card) in scene.lay.iter().enumerate() {
        let area = places.area(card.rest);
        let response = ui.interact(area, ui.scope_id().with(("corner", i)), Sense::click_and_drag());
        if up {
            continue;
        }
        if let Some(p) = pointer.filter(|_| mine(&response)) {
            scene.grip = Some(Grip::new(card.rest, area, p, card.face.is_none()));
            card_sounds::play(Cue::Deal, now);
        }
    }
    if let Some(grip) = &mut scene.grip {
        if let Some(p) = pointer.filter(|_| down) {
            grip.drag(p, places.len(grip.rest.width()));
        }
        if !down {
            grip.let_go(now);
        }
        ui.ctx().request_repaint();
        if !grip.step(now) {
            card_sounds::play(Cue::Turn, now);
            if grip.face_down && grip.moved {
                scene.pokes.say("Hey. No peeking.", now);
                scene.play(Clip::Nod);
            }
            scene.grip = None;
        }
    }

    // Mr. Walrus, where a chip dropped tips him, and your buddy.
    if scene.drag.is_none() {
        let walrus = ui.interact(places.area(places.tip_zone()), ui.scope_id().with("poke-walrus"), Sense::click());
        if mine(&walrus.on_hover_cursor(CursorIcon::PointingHand)) {
            if let Some(clip) = scene.pokes.walrus(now) {
                if clip != Clip::Idle {
                    scene.play(clip);
                }
            }
        }
    }
    let (foot, size) = places.me(friends);
    let buddy = Rect::from_min_max(foot - vec2(size * 0.5, size * 0.9), foot + vec2(size * 0.5, size * 0.1));
    let poke = ui.interact(places.area(buddy), ui.scope_id().with("poke-buddy"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if mine(&poke) && scene.pokes.buddy(now) {
        card_sounds::play(Cue::Deal, now);
    }
    if scene.pokes.hopping(now) || scene.pokes.words(now).is_some() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
}

#[cfg(test)]
mod tests {
    use banada_core::blackjack::Card;
    use eframe::egui::{Event, PointerButton, Pos2, Shape};

    use super::*;
    use crate::shell::games::full_table::{cards::Cover, ice};

    /// Real presses on the toys, a frame at a time at 60 a second.
    #[test]
    fn the_felt_the_cards_and_the_two_of_them_answer_a_poke() {
        let ctx = egui::Context::default();
        banada_ui::setup(&ctx);
        let places = Places::new(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)));
        let mut scene = Scene::default();
        let mut time = 100.0;
        let mut frame = |scene: &mut Scene, events: Vec<Event>| {
            time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(places.rect),
                time: Some(time),
                predicted_dt: 1.0 / 60.0,
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                scene.begin(time, true, &[5, 25, 100]);
                ice::table(ui.painter(), &places);
                felt(ui, &places, scene, false);
                // His face down card.
                scene.card_covered(ui.painter(), &places, (1u32, 0u32, 0usize), places.dealer_card(2, 0), None, false, Cover::No);
                scene.card_covered(ui.painter(), &places, (1u32, 0u32, 1usize), places.dealer_card(2, 1), Some(Card(5)), false, Cover::No);
            });
            out.textures_delta.clear();
            out.shapes.into_iter().any(|s| matches!(s.shape, Shape::Noop))
        };
        let press = |at: Pos2, pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let click = |frame: &mut dyn FnMut(&mut Scene, Vec<Event>) -> bool, scene: &mut Scene, at: Pos2| {
            frame(scene, vec![Event::PointerMoved(at), press(at, true)]);
            frame(scene, vec![press(at, false)]);
            for _ in 0..30 {
                frame(scene, vec![]);
            }
        };
        click(&mut frame, &mut scene, pos2(0.0, 0.0));

        // The bare felt ripples.
        let bare = places.at(pos2(places.cx - places.rx * 0.6, places.cy));
        click(&mut frame, &mut scene, bare);
        assert!(scene.knocks.moving(), "no ripple");
        scene.knocks = Default::default();
        frame(&mut scene, vec![Event::PointerMoved(bare), press(bare, true), press(bare, false)]);
        assert!(scene.knocks.moving(), "a quick click was missed");

        // Mr. Walrus answers, and has had enough at the fourth.
        let walrus = places.area(places.tip_zone()).center();
        click(&mut frame, &mut scene, walrus);
        assert_eq!(scene.poked(), Some("Yes?"));
        for _ in 0..3 {
            click(&mut frame, &mut scene, walrus);
        }
        assert_eq!(scene.poked(), Some("Right. That\u{2019}s enough of that."));

        // Your buddy hops.
        let (foot, size) = places.me(false);
        click(&mut frame, &mut scene, places.at(foot - vec2(0.0, size * 0.4)));
        assert!(scene.hop().is_some(), "no hop");

        // His face down card's corner bends, and he says so.
        let card = places.area(places.dealer_card(2, 0));
        let corner = card.right_bottom() - vec2(3.0, 3.0);
        frame(&mut scene, vec![Event::PointerMoved(corner), press(corner, true)]);
        assert!(scene.grip.as_ref().is_some_and(|g| g.face_down), "no grip");
        let up = corner - vec2(card.width() * 0.4, card.height() * 0.3);
        frame(&mut scene, vec![Event::PointerMoved(up)]);
        assert!(frame(&mut scene, vec![]), "the card was not folded");
        frame(&mut scene, vec![press(up, false)]);
        for _ in 0..30 {
            frame(&mut scene, vec![]);
        }
        assert!(scene.grip.is_none(), "still bent");
        assert_eq!(scene.poked(), Some("Hey. No peeking."));
    }
}
