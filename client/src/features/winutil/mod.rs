//! The WinUtil feature: Chris Titus Tech's Windows Utility, shown in
//! Banada's own look. The lists come straight from the project's newest
//! GitHub release (`banada_core::winutil`), so what Chris changes shows up
//! here without a Banada update.
//!
//! Off until it is switched on in Settings: some of its tweaks can break
//! things for someone who doesn't know what they do. While it is off,
//! nothing is fetched.
//!
//! So far this browses and chooses; nothing here changes Windows.

mod icons;
mod view;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::AtomicBool,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::winutil::{self, Saved};
use banada_ui as kit;
use eframe::egui;

use crate::{
    features::{Card, Cx, Feature},
    services::settings::Settings,
};

const ID: &str = "winutil";
/// How often an open page asks GitHub again (its API allows 60 questions
/// an hour from one address).
const RECHECK: Duration = Duration::from_secs(60 * 60);

/// The parts of the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Apps,
    Tweaks,
    Features,
    BuiltIn,
}

impl Part {
    const ALL: [(Part, &'static str); 4] = [
        (Part::Apps, "Apps"),
        (Part::Tweaks, "Tweaks"),
        (Part::Features, "Windows features"),
        (Part::BuiltIn, "Built-in apps"),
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

    /// Drop what a newer release no longer has.
    fn keep_known(&mut self, known: &BTreeSet<&str>) {
        self.ticked.retain(|k| known.contains(k.as_str()));
        self.toggles.retain(|k, _| known.contains(k.as_str()));
        self.choices.retain(|k, _| known.contains(k.as_str()));
    }
}

/// A finished look at GitHub: what to show, and what went wrong if the
/// newest couldn't be had.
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
        }
    }

    fn load(&mut self, ctx: &egui::Context) {
        if self.loader.is_some() {
            return;
        }
        self.looked = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(look());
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
        self.saved = Some(saved);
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
        }
    }
}

/// Apps; debug builds can open another part for a picture of it
/// (`BANADA_WINUTIL_PART=tweaks|features|builtin`, with `BANADA_SCREENSHOT`).
fn start_part() -> Part {
    #[cfg(debug_assertions)]
    match std::env::var("BANADA_WINUTIL_PART").as_deref() {
        Ok("tweaks") => return Part::Tweaks,
        Ok("features") => return Part::Features,
        Ok("builtin") => return Part::BuiltIn,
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

/// Get the newest release if it isn't the saved one. Without a connection
/// the saved copy (checked again on reading) still does.
fn look() -> Loaded {
    let result = crate::services::dirs::data_dir().map(|data| {
        let dir = data.join("winutil");
        let have = winutil::saved(&dir);
        let newest = winutil::latest().and_then(|release| match &have {
            Some(s) if s.sha256 == release.sha256 => Ok(None),
            _ => winutil::download(&release, &dir, &AtomicBool::new(false), &mut |_| {}).map(Some),
        });
        match newest {
            Ok(Some(fresh)) => (Some(fresh), None),
            Ok(None) => (have, None),
            Err(e) => (have, Some(e)),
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
        kit::Icon::Sliders
    }

    fn visible(&self, settings: &Settings) -> bool {
        settings.show_winutil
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

    fn poll(&mut self, _cx: &mut Cx) {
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
        // Only an open page asks GitHub.
        if self.looked.is_none_or(|t| t.elapsed() >= RECHECK) {
            self.load(cx.egui);
        }
        let mut action = None;
        kit::page_scroll(ui, |ui| self.draw(ui, &mut action));
        if let Some(action) = action {
            self.perform(cx, action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::winutil::{BuiltIn, Item, Kind, Lists, Undo};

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
