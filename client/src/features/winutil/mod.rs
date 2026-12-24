//! The WinUtil feature: Chris Titus Tech's Windows Utility, shown in
//! Banada's own look. The lists come straight from one GitHub release of the
//! project, the one checked for this Banada (`banada_core::winutil`); a newer
//! one comes with a Banada update.
//!
//! Everyone sees the tab (the owner's choice, 2026-12-21), friends who don't
//! know Windows well included, so risky tweaks must stay clearly marked.
//! Nothing is fetched until the page is opened.
//!
//! Choosing changes nothing. Every change goes through a `Plan` that is
//! shown first (`plan.rs`), and is then done by WinUtil's own code, as
//! administrator (`run.rs`, `runner.ps1`).

mod icons;
mod plan;
mod run;
mod view;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::winutil::{self, Saved};
use banada_ui as kit;
use eframe::egui;

use crate::{
    features::{Bar, Card, Cx, Feature},
    services::tasks::{Ended, TaskId, TaskState},
};
use plan::Plan;
use run::RESTORE_POINT;

const ID: &str = "winutil";
/// How many runs' logs stay on disk.
const KEEP_RUNS: usize = 10;
/// How often an open page reads again which preferences are on (and tries a
/// failed download again).
const RECHECK: Duration = Duration::from_secs(60 * 60);

/// The parts of the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Apps,
    Tweaks,
    Features,
    BuiltIn,
    Updates,
}

impl Part {
    const ALL: [(Part, &'static str); 5] = [
        (Part::Apps, "Apps"),
        (Part::Tweaks, "Tweaks"),
        (Part::Features, "Features and fixes"),
        (Part::BuiltIn, "Built-in apps"),
        (Part::Updates, "Windows Update"),
    ];
}

/// What the player has picked, by WinUtil's own keys.
#[derive(Default, Debug, PartialEq)]
struct Picks {
    ticked: BTreeSet<String>,
    /// Preferences to change, and to what (only ones that differ from now).
    toggles: BTreeMap<String, bool>,
    choices: BTreeMap<String, String>,
}

impl Picks {
    fn len(&self) -> usize {
        self.ticked.len() + self.toggles.len() + self.choices.len()
    }

    fn clear(&mut self) {
        *self = Picks::default();
    }

    /// Drop what the release no longer has.
    fn keep_known(&mut self, known: &BTreeSet<&str>) {
        self.ticked.retain(|k| known.contains(k.as_str()));
        self.toggles.retain(|k, _| known.contains(k.as_str()));
        self.choices.retain(|k, _| known.contains(k.as_str()));
    }
}

/// A finished load: what to show, and what went wrong if WinUtil couldn't be
/// had.
struct Loaded {
    saved: Option<Saved>,
    /// Which preferences are on right now.
    on: BTreeMap<String, bool>,
    problem: Option<String>,
}

pub struct WinUtil {
    saved: Option<Saved>,
    on: BTreeMap<String, bool>,
    problem: Option<String>,
    loader: Option<Receiver<Loaded>>,
    looked: Option<Instant>,
    part: Part,
    search: String,
    picks: Picks,
    icons: icons::Icons,
    /// Shown for a last look; nothing has run yet.
    plan: Option<Plan>,
    running: Option<TaskId>,
    /// What the run going on does, step by step.
    steps: Vec<String>,
    /// Bytes of the release downloaded so far.
    got: Arc<AtomicU64>,
    /// How the last run went.
    result: Option<Ended>,
}

/// What the player did this frame (handled after drawing).
enum Action {
    Refresh,
    Show(Part),
    Tick(String, bool),
    /// Tick exactly a preset's tweaks.
    Preset(String),
    Toggle(String, bool),
    Choose(String, String),
    Clear,
    /// Show what would happen.
    Review(Option<Plan>),
    RestorePoint(bool),
    /// Do what the plan on screen says.
    Go,
    Stop(TaskId),
}

impl WinUtil {
    pub fn new() -> Self {
        WinUtil {
            saved: None,
            on: BTreeMap::new(),
            problem: None,
            loader: None,
            looked: None,
            part: start_part(),
            search: String::new(),
            picks: Picks::default(),
            icons: icons::Icons::default(),
            plan: None,
            running: None,
            steps: Vec::new(),
            got: Arc::default(),
            result: None,
        }
    }

    fn load(&mut self, ctx: &egui::Context) {
        if self.loader.is_some() {
            return;
        }
        self.looked = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        self.got = Arc::default();
        let got = self.got.clone();
        thread::spawn(move || {
            let _ = tx.send(look(&got));
            ctx.request_repaint();
        });
        self.loader = Some(rx);
    }

    fn take(&mut self, loaded: Loaded) {
        self.problem = loaded.problem;
        let Some(saved) = loaded.saved else { return };
        self.on = loaded.on;
        if self.saved.as_ref().is_some_and(|old| old.sha256 != saved.sha256) {
            self.icons = icons::Icons::default();
        }
        let l = &saved.lists;
        let known: BTreeSet<&str> = (l.apps.iter().map(|a| a.key.as_str()))
            .chain(l.tweaks.iter().chain(&l.features).map(|i| i.key.as_str()))
            .chain(l.built_in.iter().map(|b| b.key.as_str()))
            .collect();
        self.picks.keep_known(&known);
        // A plan made from another release may name things that are gone.
        if self.saved.as_ref().is_some_and(|old| old.sha256 != saved.sha256) {
            self.plan = None;
        }
        self.saved = Some(saved);
        #[cfg(debug_assertions)]
        if std::env::var("BANADA_WINUTIL_PART").as_deref() == Ok("review") {
            self.preview_review();
        }
    }

    /// Debug builds: a made-up choice, for a picture of the review.
    #[cfg(debug_assertions)]
    fn preview_review(&mut self) {
        let Some(saved) = &self.saved else { return };
        if let Some(keys) = saved.lists.presets.get("Advanced") {
            pick_preset(&mut self.picks, &saved.lists, keys);
        }
        self.picks.ticked.extend(saved.lists.apps.iter().take(3).map(|a| a.key.clone()));
        self.plan = plan::apply(&self.picks, &saved.lists);
    }

    fn start(&mut self, cx: &mut Cx) {
        if self.running.is_some() {
            return;
        }
        let (Some(plan), Some(saved)) = (self.plan.take(), self.saved.clone()) else { return };
        let Ok(data) = crate::services::dirs::data_dir() else { return };
        let runs = data.join("winutil").join("runs");
        let steps = plan.all_steps();
        self.steps = steps.iter().map(|s| s.label.clone()).collect();
        self.result = None;
        self.running = Some(cx.tasks.spawn("WinUtil", move |r| {
            keep_newest(&runs, KEEP_RUNS);
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
            run::run(&saved, &steps, &runs.join(stamp.to_string()), r)
        }));
    }

    fn perform(&mut self, cx: &mut Cx, action: Action) {
        match action {
            Action::Refresh => self.load(cx.egui),
            Action::Show(part) => {
                self.part = part;
                self.search.clear();
            }
            Action::Tick(key, true) => {
                self.picks.ticked.insert(key);
            }
            Action::Tick(key, false) => {
                self.picks.ticked.remove(&key);
            }
            Action::Preset(name) => {
                let Some(saved) = &self.saved else { return };
                let Some(keys) = saved.lists.presets.get(&name) else { return };
                pick_preset(&mut self.picks, &saved.lists, keys);
            }
            Action::Toggle(key, on) => {
                // Back to how it is now: nothing to do for it.
                if self.on.get(&key) == Some(&on) {
                    self.picks.toggles.remove(&key);
                } else {
                    self.picks.toggles.insert(key, on);
                }
            }
            Action::Choose(key, choice) => {
                if choice.is_empty() {
                    self.picks.choices.remove(&key);
                } else {
                    self.picks.choices.insert(key, choice);
                }
            }
            Action::Clear => self.picks.clear(),
            Action::Review(plan) => {
                self.plan = plan;
                self.result = None;
            }
            Action::RestorePoint(on) => {
                if let Some(plan) = &mut self.plan {
                    plan.restore_point = Some(on);
                }
            }
            Action::Go => self.start(cx),
            Action::Stop(task) => cx.tasks.cancel(task),
        }
    }
}

/// Delete the oldest runs' folders (request, progress, WinUtil's log), which
/// are named by their time, so that `keep` stay.
fn keep_newest(runs: &std::path::Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(runs) else { return };
    // Only names this feature makes itself.
    let mut stamps: Vec<u128> = entries.flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).collect();
    stamps.sort_unstable();
    for old in stamps.iter().rev().skip(keep) {
        let _ = std::fs::remove_dir_all(runs.join(old.to_string()));
    }
}

/// Apps; debug builds can open another part for a picture of it
/// (`BANADA_WINUTIL_PART=tweaks|features|builtin|updates|review`, with `BANADA_SCREENSHOT`).
fn start_part() -> Part {
    #[cfg(debug_assertions)]
    match std::env::var("BANADA_WINUTIL_PART").as_deref() {
        Ok("tweaks") => return Part::Tweaks,
        Ok("features") => return Part::Features,
        Ok("builtin") => return Part::BuiltIn,
        Ok("updates") => return Part::Updates,
        _ => {}
    }
    Part::Apps
}

/// A preset replaces the ticks of its own kind (tweaks, or built-in apps)
/// and leaves the rest alone.
fn pick_preset(picks: &mut Picks, lists: &winutil::Lists, keys: &[String]) {
    let built_in = |k: &str| lists.built_in.iter().any(|b| b.key == k);
    let tweak = |k: &str| lists.tweaks.iter().any(|t| t.key == k);
    let has_built_in = keys.iter().any(|k| built_in(k));
    let has_tweaks = keys.iter().any(|k| tweak(k));
    picks.ticked.retain(|k| !((has_built_in && built_in(k)) || (has_tweaks && tweak(k))));
    // A name the release doesn't have (a retired tweak) is skipped.
    picks.ticked.extend(keys.iter().filter(|k| built_in(k) || tweak(k)).cloned());
}

/// The saved copy (checked again on reading), else the checked release from
/// GitHub.
fn look(got: &AtomicU64) -> Loaded {
    let result = crate::services::dirs::data_dir().map(|data| {
        let dir = data.join("winutil");
        match winutil::saved(&dir) {
            Some(have) => (Some(have), None),
            None => match winutil::download(&winutil::checked(), &dir, &AtomicBool::new(false), &mut |n| got.store(n, Ordering::Relaxed)) {
                Ok(fresh) => (Some(fresh), None),
                Err(e) => (None, Some(e)),
            },
        }
    });
    let (saved, problem) = result.unwrap_or_else(|e| (None, Some(e)));
    let on = saved
        .iter()
        .flat_map(|s| &s.lists.tweaks)
        .filter(|t| t.kind == winutil::Kind::Toggle)
        .map(|t| (t.key.clone(), winutil::is_on(&t.settings)))
        .collect();
    let problem = problem.map(|e| {
        crate::services::log::error(format!("winutil: {e}"));
        e.user_message()
    });
    Loaded { saved, on, problem }
}

impl Feature for WinUtil {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &str {
        "WinUtil"
    }

    fn icon(&self) -> kit::Icon {
        kit::Icon::Wrench
    }

    fn card(&self) -> Card {
        Card {
            title: "WinUtil".into(),
            status: match &self.saved {
                Some(s) => format!("Apps and Windows tweaks · {}", s.version),
                None => "Apps and Windows tweaks".into(),
            },
            badge: None,
            action: None,
        }
    }

    fn poll(&mut self, cx: &mut Cx) {
        if let Some(id) = self.running {
            let ended = match cx.tasks.get(id).map(|t| &t.state) {
                Some(TaskState::Running) => None,
                Some(TaskState::Ended(ended)) => Some(ended.clone()),
                None => Some(Ended::Failed("Something unexpected went wrong. Please try again.".into())),
            };
            if let Some(ended) = ended {
                self.running = None;
                if matches!(ended, Ended::Finished(_)) {
                    self.picks.clear();
                }
                self.result = Some(ended);
                // The preferences may be different now.
                self.load(cx.egui);
            }
        }
        let Some(rx) = &self.loader else { return };
        match rx.try_recv() {
            Ok(loaded) => {
                self.loader = None;
                self.take(loaded);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.loader = None;
                self.problem = Some("Something unexpected went wrong. Please try again.".into());
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        self.page(ui, cx, None);
    }

    fn ui_with_bar(&mut self, ui: &mut egui::Ui, cx: &mut Cx, bar: &mut Bar) {
        self.page(ui, cx, Some(bar));
    }
}

impl WinUtil {
    fn page(&mut self, ui: &mut egui::Ui, cx: &mut Cx, bar: Option<&mut Bar>) {
        // Only an open page fetches anything.
        if self.looked.is_none_or(|t| t.elapsed() >= RECHECK) {
            self.load(cx.egui);
        }
        let mut action = None;
        self.draw(ui, cx, bar, &mut action);
        if let Some(action) = action {
            self.perform(cx, action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::winutil::{App, BuiltIn, Item, Kind, Lists, Undo};

    fn lists() -> Lists {
        let tweak = |key: &str| Item {
            key: key.into(),
            name: key.into(),
            description: String::new(),
            category: String::new(),
            caution: false,
            kind: Kind::Tick,
            undo: Undo::Yes,
            link: String::new(),
            settings: Vec::new(),
        };
        Lists {
            tweaks: vec![tweak("T1"), tweak("T2")],
            built_in: vec![BuiltIn {
                key: "B1".into(),
                name: "B".into(),
                description: String::new(),
                category: String::new(),
                package: String::new(),
            }],
            ..Default::default()
        }
    }

    fn ticked(keys: &[&str]) -> Picks {
        Picks { ticked: keys.iter().map(|k| k.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn fits_every_window() {
        let mut winutil = WinUtil::new();
        let text = |s: &str| s.to_owned();
        let item = |key: &str, category: &str, kind: Kind, undo: Undo, caution: bool| Item {
            key: key.into(),
            name: format!("{key}: a tweak with quite a long name that has to wrap somewhere"),
            description: "Says in a sentence or two what it does to Windows, and what to watch out for afterwards.".into(),
            category: category.into(),
            caution,
            kind,
            undo,
            link: String::new(),
            settings: Vec::new(),
        };
        let mut l = lists();
        l.apps = (0..40)
            .map(|i| App {
                key: format!("A{i}"),
                name: format!("App number {i} with a long name"),
                description: text("An app."),
                category: text(if i < 20 { "Utilities" } else { "Games" }),
                link: text("https://example.com"),
                foss: i % 2 == 0,
                installable: i % 7 != 0,
            })
            .collect();
        l.tweaks = vec![
            item(RESTORE_POINT, "Essential", Kind::Tick, Undo::Partly, false),
            item("T1", "Essential", Kind::Tick, Undo::No, false),
            item("P1", "Preferences", Kind::Toggle, Undo::Yes, false),
            item("C1", "Preferences", Kind::Choice(vec![text("Default"), text("Some_very_long_choice")]), Undo::Yes, false),
            item("B1", "Fixes", Kind::Button, Undo::Yes, true),
        ];
        l.presets = [(text("Standard"), vec![text("T1")]), (text("Minimal"), vec![text("T1")])].into();
        winutil.saved = Some(Saved { version: text("26.12.13"), path: Default::default(), sha256: winutil::checked().sha256, lists: l });
        winutil.picks.ticked = ["A1", "A2", "A3", "A4", "A5", "T1", RESTORE_POINT].map(text).into();
        winutil.picks.toggles.insert(text("P1"), true);
        winutil.result = Some(Ended::Failed(text("Finished, but one thing went wrong. Installing apps: it didn't work.")));
        // Nothing is fetched: the page is only drawn.
        let mut tasks = crate::services::tasks::Tasks::new(std::sync::Arc::new(|| {}));
        let draw = |winutil: &mut WinUtil, tasks: &mut crate::services::tasks::Tasks, bar: bool, what: &str| {
            let mut notes = Default::default();
            let mut settings = crate::services::settings::SettingsStore::open(None).0;
            crate::shell::sizes::fits(what, |ui| {
                let ctx = ui.ctx().clone();
                let cx = Cx { tasks: &mut *tasks, notes: &mut notes, settings: &mut settings, egui: &ctx, friends: &[] };
                let mut bar_draw = |ui: &mut egui::Ui, size: kit::pieces::Size| {
                    let _ = crate::shell::pc_tools::bar(ui, size, crate::shell::Page::Feature(0), Some(crate::shell::Page::Feature(0)));
                };
                let mut action = None;
                winutil.draw(ui, &cx, bar.then_some(&mut bar_draw as &mut Bar), &mut action);
            });
        };
        for (part, name) in Part::ALL {
            winutil.part = part;
            draw(&mut winutil, &mut tasks, part == Part::Apps || part == Part::Tweaks, name);
        }
        winutil.plan = plan::apply(&winutil.picks, &winutil.saved.as_ref().expect("saved above").lists);
        draw(&mut winutil, &mut tasks, true, "WinUtil's review");
        // A run that goes on until the test lets it end.
        let (end, waits) = mpsc::channel::<()>();
        winutil.running = Some(tasks.spawn("WinUtil", move |r| {
            r.progress(Some(0.4), "Installing apps: a program with a long name (3 of 12)");
            let _ = waits.recv();
            Ended::Finished(String::new())
        }));
        winutil.steps = vec!["Making a restore point".into(), "Applying tweaks".into(), "Installing apps".into()];
        draw(&mut winutil, &mut tasks, true, "WinUtil running");
        drop(end);
        (winutil.running, winutil.plan, winutil.saved) = (None, None, None);
        winutil.problem = Some("Couldn't download WinUtil. Check your internet connection and try again.".into());
        draw(&mut winutil, &mut tasks, true, "WinUtil not here");
        winutil.loader = Some(mpsc::channel().1);
        draw(&mut winutil, &mut tasks, false, "WinUtil loading");
    }

    #[test]
    fn a_preset_replaces_only_its_own_kind() {
        let l = lists();
        let mut p = ticked(&["T1", "B1", "SomeApp"]);
        pick_preset(&mut p, &l, &["T2".into(), "Retired".into()]);
        assert_eq!(p, ticked(&["T2", "B1", "SomeApp"]));
        pick_preset(&mut p, &l, &["B1".into()]);
        assert_eq!(p, ticked(&["T2", "B1", "SomeApp"]));
    }

    #[test]
    fn picks_a_newer_release_dropped_are_forgotten() {
        let mut p = ticked(&["T1", "Gone"]);
        p.toggles.insert("GoneToo".into(), true);
        p.keep_known(&BTreeSet::from(["T1"]));
        assert_eq!(p, ticked(&["T1"]));
        assert_eq!(p.len(), 1);
    }
}
