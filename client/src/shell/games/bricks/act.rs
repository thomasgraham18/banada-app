//! What a press does: the keys, a tap, a wave and the things bought.

use std::time::Instant;

use banada_core::buddy::Friend;
use eframe::egui::{self, Pos2};

use super::{
    crew,
    deals::{Buy, View},
    ice,
    layout::Layout,
    moments::Moment,
    now_secs, stage,
    stage::YOU,
    words, Bricks, Desk, Says, Showing, STREAK,
};
use crate::{
    games::bricks::{self as rules, Crew},
    services::brick_sounds::{self as sounds, Cue},
    shell::buddy::talk::BrickNews,
};

impl Bricks {
    /// Space cuts; the others press the key with their letter. Only Space does
    /// while a card is open, and that is the card's.
    pub(super) fn keys(&mut self, ui: &mut egui::Ui, desk: &mut Desk, lay: &Layout, view: &View, card: bool) {
        if card || ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        // Space is for the cube wherever the focus is on the page.
        let space = ui.input_mut(|i| {
            let pressed = i.focused && i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Space, pressed: true, repeat: false, .. }));
            i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
            pressed
        });
        if space {
            self.tap(None, desk, view.time);
        }
        let pressed: Vec<(egui::Key, bool)> = ui.input(|i| {
            let plain = |m: &egui::Modifiers| !(m.ctrl || m.command || m.alt);
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, repeat, modifiers, .. } if plain(modifiers) => Some((*key, *repeat)),
                    _ => None,
                })
                .collect()
        });
        use egui::Key as K;
        for (key, repeat) in pressed {
            if repeat && key != K::Q {
                continue;
            }
            let buy = match key {
                K::Num1 => Buy::Hire(Crew::Snowman),
                K::Num2 => Buy::Hire(Crew::Lemmings),
                K::Num3 => Buy::Hire(Crew::Sled),
                K::Num4 => Buy::Hire(Crew::Saw),
                K::Num5 => Buy::Hire(Crew::Walrus),
                K::Num6 => Buy::Hire(Crew::Kiln),
                K::E => Buy::Build,
                K::R => Buy::Page,
                K::Z => Buy::Tool(rules::Tool::Mittens),
                K::X => Buy::Tool(rules::Tool::IcePick),
                K::Q => {
                    self.many = self.many.after();
                    continue;
                }
                K::W => {
                    let friend = rules::visitors(&view.save, view.friends).first().map(|f| f.key.clone());
                    if let Some(key) = friend {
                        self.greet(&key, desk, view.time);
                    }
                    continue;
                }
                K::C => {
                    if self.ice.restack() {
                        sounds::play(Cue::Lift);
                    }
                    continue;
                }
                _ => continue,
            };
            // A key that just opened a card must not press on behind it.
            if self.over(desk).is_some() {
                return;
            }
            let view = self.view(desk, view.friends, view.time);
            self.buy(buy, desk, lay, &view, view.time);
        }
    }

    pub(super) fn did(&mut self, did: ice::Did, desk: &mut Desk, friends: &[Friend], view: &View, time: f64) {
        match did {
            ice::Did::Tapped(at) => self.tap(Some(at), desk, time),
            ice::Did::Bud(key) if key == YOU => sounds::play(Cue::Hello),
            ice::Did::Bud(key) => self.greet(&key, desk, time),
            ice::Did::Bumped(_) => sounds::play(Cue::Knock),
            ice::Did::Block(i) => {
                sounds::play(Cue::Spot(i as u8));
                let next = rules::next(&view.save.bricks, friends).map(|(l, _)| l);
                if next.is_some() && stage::landmarks(view.save.bricks.night()).get(i).copied() == next {
                    self.build(desk, friends, time);
                }
            }
        }
    }

    /// A tap on the ice, or Space (`at` `None`). Every one shows; only
    /// `Flurry::tap` says whether it pays.
    pub(super) fn tap(&mut self, at: Option<Pos2>, desk: &mut Desk, time: f64) {
        let started = *self.started.get_or_insert_with(Instant::now);
        self.pass();
        let was_on = self.flurry.on();
        let save = desk.igloo.get();
        let stage = desk.dressed().stage as u32;
        let lasts = rules::flurry_ms(&save.bricks);
        // While the ice bursts and comes back, taps pay but don't fill.
        let held = self.ice.busy().then_some(self.flurry.meter);
        let pays = self.flurry.tap(started.elapsed().as_millis() as u64, lasts);
        if let Some(meter) = held {
            self.flurry.meter = meter;
        }
        let mut paid = None;
        if pays {
            let first = !save.today.brick_first;
            paid = Some(format!("+{}", words::brief(rules::tap_power(save, stage))));
            desk.igloo.update(|s| rules::tap(s, stage));
            self.taps = self.taps.saturating_add(1);
            let burst = !was_on && self.flurry.on();
            if burst || self.taps.is_multiple_of(STREAK) || (first && self.taps == 1) {
                self.say_own(BrickNews::Streak, desk, time);
            }
        }
        let burst = !was_on && self.flurry.on();
        if burst {
            sounds::play(Cue::Burst);
        } else if pays {
            let note = if self.flurry.on() { 8 + (self.taps % 9) } else { self.flurry.meter };
            sounds::play(Cue::Tap(note as u8));
        }
        self.ice.hit(at, paid, burst);
    }

    /// A friend on the ice is waved at. The first wave of a day pays.
    pub(super) fn greet(&mut self, key: &str, desk: &mut Desk, time: f64) {
        self.ice.cheer(key);
        sounds::play(Cue::Hello);
        match desk.igloo.update(rules::wave) {
            Some(gain) => {
                self.ice.pop(key, format!("+{}", gain.made.short()));
                let words = ["Hey!", "Nice cube.", "Hi! Need a hand?"][self.taps as usize % 3];
                self.say(key, words.to_owned(), time, 2.0);
            }
            None => {
                let words = ["Hey again.", "Still here."][self.taps as usize % 2];
                self.say(key, words.to_owned(), time, 1.6);
            }
        }
    }

    pub(super) fn say(&mut self, who: &str, words: String, time: f64, lasts: f64) {
        self.says = Some(Says { who: who.to_owned(), words, until: time + lasts });
    }

    /// The buddy and everybody visiting jump for joy.
    pub(super) fn cheer_all(&mut self, desk: &Desk) {
        self.ice.cheer(YOU);
        for guest in &desk.igloo.get().bricks.guests {
            self.ice.cheer(&guest.key);
        }
    }

    pub(super) fn buy(&mut self, buy: Buy, desk: &mut Desk, lay: &Layout, view: &View, time: f64) {
        let Some(deal) = view.deal(buy) else { return };
        if !deal.can {
            self.moments.start(Moment::Shake(buy));
            sounds::play(Cue::No);
            return;
        }
        match buy {
            Buy::Hire(crew) => self.hire(crew, desk, lay, view),
            Buy::Build if view.thaws() => self.showing = Showing::Confirm,
            Buy::Build => self.build(desk, view.friends, time),
            Buy::Page => {
                if desk.igloo.update(rules::sign_page) {
                    sounds::play(Cue::Page);
                    self.book.play("pleased", time);
                    self.moments.start(Moment::Stamp);
                    self.ice.shock();
                    self.cheer_all(desk);
                    self.ice.pour(8);
                }
            }
            Buy::Tool(tool) => {
                if desk.igloo.update(|s| rules::buy_tool(s, tool)) {
                    self.moments.start(Moment::Hop(buy));
                    sounds::play(Cue::Double);
                }
            }
        }
    }

    pub(super) fn hire(&mut self, kind: Crew, desk: &mut Desk, lay: &Layout, view: &View) {
        let (k, _) = view.many.batch(&view.save, kind);
        let before = rules::doublings(view.save.bricks.count(kind));
        if !desk.igloo.update(|s| rules::hire(s, kind, k, now_secs())) {
            return;
        }
        self.ice.deliver(Some(crew::color(kind)), k.min(5));
        self.moments.start(Moment::Hop(Buy::Hire(kind)));
        if rules::doublings(desk.igloo.get().bricks.count(kind)) > before {
            sounds::play(Cue::Double);
            self.moments.start(Moment::Double(kind));
            self.cheer_all(desk);
            self.moments.float(crew::key_middle(lay, kind), "\u{d7}2".to_owned(), crew::color(kind), lay.fit.size(30.0));
        }
    }

    pub(super) fn build(&mut self, desk: &mut Desk, friends: &[Friend], time: f64) {
        let Some(landmark) = desk.igloo.update(|s| rules::build(s, friends)) else { return };
        let night = desk.igloo.get().bricks.night();
        if let Some(i) = stage::landmarks(night).iter().position(|l| *l == landmark) {
            self.ice.build(i);
        }
        sounds::play(Cue::Build);
        self.ice.deliver(None, 3);
        self.say_own(BrickNews::Built, desk, time);
    }
}
