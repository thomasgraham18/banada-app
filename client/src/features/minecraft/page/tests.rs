use std::sync::Arc;

use banada_core::detect::prism::Prism;

use banada_ui::island;

use super::*;
use crate::{
    features::{minecraft::made_up, Feature},
    services::{notify::Notifications, settings::SettingsStore, tasks::Tasks},
};

fn friend(n: usize, name: &str, status: Option<&str>) -> Friend {
    let status = status.map(|s| format!(r#","status":"{s}""#)).unwrap_or_default();
    let text = format!(r#"{{"friends":[{{"key":"f{n}","name":"{name}","owner":"{name}","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":40,"here":true{status}}}]}}"#);
    banada_core::buddy::parse_lineup(text.as_bytes()).unwrap().remove(0)
}

fn playing(n: usize) -> Vec<Friend> {
    (0..n).map(|i| friend(i, &format!("Bartholomew{i}"), Some("playing"))).collect()
}

fn up(players: u32) -> Option<servers::State> {
    Some(servers::State::Online(mccp_core::mcping::Online { players, max: 20 }))
}

fn names<'a>(crowd: &Crowd<'a>) -> Vec<&'a str> {
    crowd.friends.iter().map(|f| f.owner.as_str()).collect()
}

#[test]
fn who_stands_on_the_island() {
    let friends = [friend(0, "Jo", Some("playing")), friend(1, "Sam", Some("updating")), friend(2, "Kim", Some("playing")), friend(3, "Alex", None)];
    let seen = crowd(&friends, up(3), true, false);
    assert_eq!((names(&seen), seen.more), (vec!["Jo", "Kim"], 1));
    // The player's own game is in the server's count, and not in "more".
    assert_eq!(crowd(&friends, up(3), true, true).more, 0);
    // A count that is behind never goes below nothing.
    assert_eq!(crowd(&friends, up(1), true, true).more, 0);
    // Offline, not asked yet or a hidden count: the friends, no snowman.
    for server in [Some(servers::State::Offline), up(0), None] {
        let seen = crowd(&friends, server, true, false);
        assert_eq!((names(&seen).len(), seen.more), (2, 0));
    }
    assert_eq!(crowd(&friends, up(3), false, false), Crowd::default(), "a pack without a server");
}

#[test]
fn five_friends_at_the_most_and_the_rest_counted() {
    let friends = playing(8);
    let seen = crowd(&friends, up(10), true, true);
    assert_eq!((seen.friends.len(), seen.more), (5, 4));
}

struct Rig {
    mc: Minecraft,
    tasks: Tasks,
    notes: Notifications,
    settings: SettingsStore,
    ctx: egui::Context,
}

impl Rig {
    fn new(state: &str) -> Rig {
        let mut rig = Rig { mc: Minecraft::unread(), tasks: Tasks::new(Arc::new(|| {})), notes: Notifications::default(), settings: SettingsStore::open(None).0, ctx: egui::Context::default() };
        rig.settings.update(|s| s.buddy.name = "Biscuit".into());
        let mut cx = Cx { tasks: &mut rig.tasks, notes: &mut rig.notes, settings: &mut rig.settings, egui: &rig.ctx, friends: &[] };
        assert!(rig.mc.pretend(state, &mut cx));
        rig
    }

    fn fits(&mut self, name: &str, friends: &[Friend]) {
        crate::shell::sizes::fits(name, |ui| {
            let ctx = ui.ctx().clone();
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                let mut cx = Cx { tasks: &mut self.tasks, notes: &mut self.notes, settings: &mut self.settings, egui: &ctx, friends };
                self.mc.ui(ui, &mut cx);
            });
        });
    }

    /// The question alone: the page behind it can't be reached meanwhile.
    fn asks(&mut self, name: &str) {
        crate::shell::sizes::fits(name, |ui| {
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| ask(&self.mc, ui, &mut None));
        });
    }

    fn packs(&mut self) -> &mut Vec<Pack> {
        match &mut self.mc.list {
            List::Loaded(packs) => packs,
            _ => panic!("no packs"),
        }
    }
}

#[test]
fn the_page_fits_every_window() {
    let friends = playing(5);
    // "keep" is a question, looked at with the others.
    for state in made_up::STATES.iter().filter(|s| **s != "keep") {
        let mut rig = Rig::new(state);
        rig.fits(state, &friends);
    }
}

#[test]
fn what_is_not_drawn_fits_too() {
    let long = "Banada couldn't finish the last install of this pack because a file of it was in use. Close Minecraft and Prism Launcher, then try again. Nothing was changed.";
    let mut rig = Rig::new("two");
    rig.packs()[0].installed = Installed::Damaged;
    rig.mc.failed.insert("banada".into(), long.into());
    rig.mc.message = Some(long.into());
    rig.mc.prism = Some(Prism { exe: "prismlauncher.exe".into(), data_dir: "prism".into(), version: Some("1.0".into()), portable: true });
    rig.settings.update(|s| s.prism_exe = Some("prismlauncher.exe".into()));
    rig.fits("damaged, with messages", &[]);

    let mut rig = Rig::new("new");
    rig.mc.prism = None;
    rig.fits("no Prism", &[]);

    let mut rig = Rig::new("ready");
    rig.mc.list = List::Loading;
    rig.fits("loading", &[]);
    rig.mc.list = List::Failed(long.into());
    rig.fits("no list", &[]);
    rig.mc.list = List::Loaded(Vec::new());
    rig.fits("no packs", &[]);
}

#[test]
fn the_questions_fit_every_window() {
    let mut rig = Rig::new("update");
    let files = ["options.txt", "config/xaerominimap.txt", ".minecraft/config/a-mod-with-a-very-long-name/settings.properties", "a.json", "b.json", "c.json", "d.json"];
    rig.mc.choice = Some(super::super::Choice { pack: "banada".into(), files: files.iter().map(|f| ((*f).to_owned(), true)).collect() });
    rig.asks("settings to keep");
    rig.mc.choice = None;
    rig.mc.ask_close = Some(super::super::AskClose { pack: "banada".into(), job: Job::Install, keep: Default::default(), reset: false });
    rig.asks("Prism is open");
    rig.mc.ask_close = None;
    rig.mc.confirm_repair = Some("banada".into());
    rig.asks("repair");
    rig.mc.confirm_repair = None;
    rig.mc.confirm_remove = Some("banada".into());
    rig.asks("remove");
}

impl Rig {
    /// One frame of the page in a 1600 by 900 window, `events` happening in
    /// it. Returns where the things that are named stand.
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
        self.ctx.enable_accesskit();
        let time = self.ctx.input(|i| i.time) + 0.05;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), focused: true, events, ..Default::default() };
        let ctx = self.ctx.clone();
        let mut out = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                let mut cx = Cx { tasks: &mut self.tasks, notes: &mut self.notes, settings: &mut self.settings, egui: &ctx, friends: &[] };
                self.mc.ui(ui, &mut cx);
            });
        });
        out.textures_delta.clear();
        let nodes = out.platform_output.accesskit_update.map(|u| u.nodes).unwrap_or_default();
        nodes
            .iter()
            .filter_map(|(_, n)| {
                let b = n.bounds()?;
                Some((n.label()?.to_owned(), egui::pos2((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0)))
            })
            .collect()
    }

    fn at(&mut self, name: &str) -> Option<egui::Pos2> {
        self.frame(Vec::new());
        self.frame(Vec::new()).into_iter().find(|n| n.0 == name).map(|n| n.1)
    }

    fn click(&mut self, pos: egui::Pos2, button: egui::PointerButton) {
        let press = |pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
        self.frame(vec![egui::Event::PointerMoved(pos)]);
        self.frame(vec![press(true)]);
        self.frame(vec![press(false)]);
    }

    fn key(&mut self, key: egui::Key) {
        let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        self.frame(vec![event(true), event(false)]);
    }

    fn wheel(&mut self, at: egui::Pos2, notches: f32) {
        let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, notches), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Default::default() };
        self.frame(vec![egui::Event::PointerMoved(at), wheel]);
        self.frame(Vec::new());
    }
}

#[test]
fn keys_and_the_wheel_choose_a_block() {
    let mut rig = Rig::new("ready");
    let lamp = rig.at("Lamp").expect("the row");
    let island = rig.at("The island. Left click breaks, right click places.").expect("the island");
    let chosen = |rig: &Rig| rig.mc.show.isle.hand();
    assert_eq!(chosen(&rig), island::Kind::Snow);
    rig.key(egui::Key::Num4);
    assert_eq!(chosen(&rig), island::Kind::Planks);
    // Down is the next one, over the island and over the row.
    rig.wheel(island, -1.0);
    assert_eq!(chosen(&rig), island::Kind::Ice);
    rig.wheel(lamp, 1.0);
    assert_eq!(chosen(&rig), island::Kind::Planks);
    // Elsewhere the wheel is the page's.
    rig.wheel(egui::pos2(5.0, 5.0), -1.0);
    assert_eq!(chosen(&rig), island::Kind::Planks);
    rig.click(lamp, egui::PointerButton::Primary);
    assert_eq!(chosen(&rig), island::Kind::Lamp);
    // Not while a question lies over the page.
    rig.mc.confirm_repair = Some("banada".into());
    rig.frame(Vec::new());
    rig.frame(Vec::new());
    rig.key(egui::Key::Num1);
    assert_eq!(chosen(&rig), island::Kind::Lamp);
}

#[test]
fn start_over_asks_first() {
    let mut rig = Rig::new("ready");
    assert!(rig.at("Start over").is_none(), "nothing to clear");
    let island = rig.at("The island. Left click breaks, right click places.").expect("the island");
    rig.click(island + egui::vec2(0.0, 40.0), egui::PointerButton::Secondary);
    assert!(rig.mc.show.isle.has_built());
    let link = rig.at("Start over").expect("the link");
    rig.click(link, egui::PointerButton::Primary);
    let keep = rig.at("Keep it").expect("the question");
    rig.click(keep, egui::PointerButton::Primary);
    assert!(rig.mc.show.isle.has_built() && !rig.mc.show.asking);
    rig.click(link, egui::PointerButton::Primary);
    rig.key(egui::Key::Escape);
    assert!(rig.mc.show.isle.has_built() && !rig.mc.show.asking);
    rig.click(link, egui::PointerButton::Primary);
    rig.frame(Vec::new());
    // The link behind the question has the same words: the answer is the other one.
    let yes = rig.frame(Vec::new()).into_iter().filter(|n| n.0 == "Start over").map(|n| n.1).find(|p| p.distance(link) > 20.0).expect("the answer");
    rig.click(yes, egui::PointerButton::Primary);
    assert!(!rig.mc.show.isle.has_built() && !rig.mc.show.asking);
}

#[test]
fn the_start_over_question_fits_every_window() {
    crate::shell::sizes::fits("start over", |ui| {
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| ask::start_over(ui));
    });
}

#[test]
fn the_house_stays_for_the_next_states() {
    let mut rig = Rig::new("house");
    let mut cx = Cx { tasks: &mut rig.tasks, notes: &mut rig.notes, settings: &mut rig.settings, egui: &rig.ctx, friends: &[] };
    assert!(rig.mc.pretend("busy", &mut cx));
    assert!(rig.mc.show.isle.is_example() && rig.mc.show.isle.has_built());
    rig.fits("house, downloading", &playing(5));
}
