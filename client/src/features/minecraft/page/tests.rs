use std::sync::Arc;

use banada_core::detect::prism::Prism;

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
            let ctx = ui.ctx().clone();
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                let cx = Cx { tasks: &mut self.tasks, notes: &mut self.notes, settings: &mut self.settings, egui: &ctx, friends: &[] };
                ask(&self.mc, ui, &cx, &mut None);
            });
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
