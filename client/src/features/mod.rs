//! The app's features ("experiences"), e.g. Mods. Each owns its screens and
//! logic; the shell (`crate::shell`) only knows them through `Feature`.
//!
//! To add a feature: write a module with a type that implements `Feature`,
//! and add it to `all()`. Nothing else in the shell needs to change.

pub mod downloads;
pub mod minecraft;
pub mod mods;
pub mod requests;
pub mod send;
pub mod winutil;

use banada_core::{buddy::Friend, catalog::Catalog};
use banada_ui::Tone;
use eframe::egui;

use crate::services::{notify::Notifications, settings::SettingsStore, tasks::Tasks};

/// What a feature can use from the app: the shared services.
pub struct Cx<'a> {
    pub tasks: &'a mut Tasks,
    pub notes: &'a mut Notifications,
    pub settings: &'a mut SettingsStore,
    pub egui: &'a egui::Context,
    /// The other friends, as the lineup last said.
    pub friends: &'a [Friend],
}

/// How the game server the player's packs join is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameServer {
    Asleep,
    /// Up, with this many playing.
    Awake { players: u32 },
}

/// A feature's card on Home.
pub struct Card {
    pub title: String,
    /// One line, e.g. "2 packs installed".
    pub status: String,
    /// e.g. ("1 update", Tone::Accent).
    pub badge: Option<(String, Tone)>,
    /// Label of a button on the card; pressing it calls `Feature::card_action`.
    pub action: Option<String>,
}

/// A newer version of something the player has (a pack they installed, a
/// pack they downloaded). Features report these; the shell lists them on
/// Home and announces each new version once. Nothing is ever applied
/// without the player pressing the button.
#[derive(Clone, Debug, PartialEq)]
pub struct ContentUpdate {
    /// The feature that offers it (`Feature::id`).
    pub feature_id: &'static str,
    /// The pack's id in the catalog.
    pub entry_id: String,
    pub name: String,
    pub installed_version: String,
    pub available_version: String,
    /// What the update will download, if known.
    pub download_bytes: Option<u64>,
    /// One line on what changes, e.g. "2 files changed, 1 added".
    pub summary: String,
    /// "What's new", in the owner's words (from the catalog), if he wrote any.
    pub notes: Option<String>,
    /// The button, e.g. "Update" or "Download new version".
    pub action: String,
    /// Why the last try failed, in plain words (the button then retries).
    pub problem: Option<String>,
    /// Set while it can't start: what's happening instead ("Updating…").
    pub busy: Option<String>,
}

/// Something installed that can be started straight from Home ("Play").
#[derive(Clone, Debug, PartialEq)]
pub struct Playable {
    /// The pack's id in the catalog.
    pub entry_id: String,
    pub name: String,
    /// One quiet line, e.g. "Minecraft 1.21.1 · Fabric · joins play.example.com".
    pub detail: String,
    /// A newer version is waiting: the button says "Update and play".
    pub update: bool,
    /// It can start right now (nothing else is changing its files).
    pub ready: bool,
    /// How the last try went ("Prism Launcher is starting the game.").
    pub status: Option<(String, bool)>,
}

/// A game being played right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    /// The pack's name.
    pub name: String,
    /// e.g. "Minecraft 1.21.1".
    pub detail: String,
    /// Since when, in Unix seconds.
    pub since: u64,
}

/// One step of the first-run guide on Home.
#[derive(Clone, Debug, PartialEq)]
pub struct GuideStep {
    pub title: String,
    /// A sentence on what to expect.
    pub detail: String,
    pub done: bool,
}

/// The simple Banada's one big button (`Feature::sign`): a pack that goes from
/// nothing to playing with one press.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    /// The pack's id in the catalog.
    pub entry_id: String,
    pub state: SignState,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SignState {
    /// The pack list isn't here yet.
    Loading,
    /// Nothing installed: "Install and play".
    Install,
    /// Everything between the press and playing, as one piece of work.
    Working {
        /// 0 to 1 over all of it, never going back; `None`: can't be said.
        share: Option<f32>,
        /// Time left, once it can be said honestly.
        left: Option<std::time::Duration>,
        /// What is happening, in plain words.
        words: String,
    },
    /// Installed: "Play".
    Ready,
    /// "Update and play".
    Update,
    /// Why it stopped, in plain words; a press tries again.
    Failed(String),
    /// It needs an answer that only the feature's own page can ask for.
    Asks,
}

/// Is `available` a newer version than `installed`? Compared as semver;
/// if either isn't semver, any difference counts.
pub fn is_newer(available: &str, installed: &str) -> bool {
    banada_core::update::is_newer(available, installed).unwrap_or(available != installed)
}

/// Take in a list re-loaded in the background. Each fresh item is matched
/// with the old one of the same `key`: if the fresh one came back broken
/// (`ok` false: say its manifest couldn't be fetched) and the old one
/// wasn't, the old one stays, so a short drop-out changes nothing on
/// screen. Otherwise `carry` moves what's on screen from the old item to
/// the fresh one. Items no longer offered are dropped.
pub fn merge_fresh<T>(
    mut old: Vec<T>,
    fresh: Vec<T>,
    key: impl Fn(&T) -> &str,
    ok: impl Fn(&T) -> bool,
    carry: impl Fn(T, &mut T),
) -> Vec<T> {
    fresh
        .into_iter()
        .map(|mut item| match old.iter().position(|o| key(o) == key(&item)) {
            Some(i) => {
                let o = old.swap_remove(i);
                if !ok(&item) && ok(&o) {
                    o
                } else {
                    carry(o, &mut item);
                    item
                }
            }
            None => item,
        })
        .collect()
}

pub trait Feature {
    /// Stable id: used in settings ("last page") and for tasks. Never shown.
    fn id(&self) -> &'static str;
    /// Name in the navigation and on Home.
    fn title(&self) -> &str;
    /// The sidebar section it is listed in; `None`: a line of its own.
    fn group(&self) -> Option<Group> {
        None
    }
    /// Its icon in the navigation and on its Home card.
    fn icon(&self) -> banada_ui::Icon {
        banada_ui::Icon::Layers
    }
    /// `do <id> <state>` of the screen tests: show a made-up state.
    #[cfg(feature = "ui-testing")]
    fn test_show(&mut self, _state: &str, _cx: &mut Cx) -> Result<(), String> {
        Err("This feature has no made-up states.".into())
    }
    /// The feature's card on Home.
    fn card(&self) -> Card;
    /// In a few words, what it is doing or what of it waits on the player: a
    /// line on Home, as long as it lasts. Updates have their own.
    fn news(&self) -> Option<String> {
        None
    }
    /// The card's button was pressed. Return true to open the feature too.
    fn card_action(&mut self, _cx: &mut Cx) -> bool {
        true
    }
    /// Draw the feature's page (only called while it is shown).
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx);
    /// Called every frame whether or not the page is shown: pick up results
    /// from background work so tasks and notifications stay current.
    fn poll(&mut self, _cx: &mut Cx) {}
    /// A fresh `catalog.json` from the background content check. Look for
    /// new versions of what the player has (quietly: the check repeats).
    fn catalog_changed(&mut self, _catalog: &Catalog, _cx: &mut Cx) {}
    /// Newer versions of what the player has, right now.
    fn updates(&self) -> Vec<ContentUpdate> {
        Vec::new()
    }
    /// The player pressed an update's button (from Home). Start it the
    /// feature's usual way. Return true to open the feature's page.
    fn start_update(&mut self, _entry_id: &str, _cx: &mut Cx) -> bool {
        false
    }
    /// Does the player have anything of this feature's installed?
    fn has_installed(&self) -> bool {
        false
    }
    /// The game server its packs join, once it is known how that is doing.
    fn game_server(&self) -> Option<GameServer> {
        None
    }
    /// What can be played from Home right now (installed and usable).
    fn playables(&self) -> Vec<Playable> {
        Vec::new()
    }
    /// Home's Play button: start it, or update first and then start it.
    /// Return true to open the feature's page (to show questions or progress).
    fn play(&mut self, _entry_id: &str, _cx: &mut Cx) -> bool {
        false
    }
    /// What the player is playing right now, if anything.
    fn playing(&self) -> Option<Playing> {
        None
    }
    /// The pack being played, for the buddy's growth. It stays on this PC, so
    /// it can know more than `playing`, which others get to see.
    fn played(&self) -> Option<String> {
        self.playing().map(|p| p.name)
    }
    /// The pack for the simple Banada's sign, if this feature has one. `None`:
    /// not this feature, or it has no pack to offer.
    fn sign(&self) -> Option<Sign> {
        None
    }
    /// The sign's button: whatever is still missing is got, then the game
    /// starts if `start` (else it stops at `Ready`).
    fn press_sign(&mut self, _start: bool, _cx: &mut Cx) {}
    /// "Start the game when it's done" was switched while it works.
    fn start_after(&mut self, _start: bool) {}
    /// The first-run steps, while the player has nothing to play yet and
    /// this feature has something to offer. `None` once it doesn't apply.
    fn guide(&self) -> Option<Vec<GuideStep>> {
        None
    }
}

/// Every feature, in navigation order.
/// A section of the sidebar that folds away, so the list stays short.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group {
    Play,
    Files,
    Tools,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Play => "Play",
            Group::Files => "Files",
            Group::Tools => "Tools",
        }
    }

    /// The name it is remembered by in the settings.
    pub fn id(self) -> &'static str {
        match self {
            Group::Play => "play",
            Group::Files => "files",
            Group::Tools => "tools",
        }
    }

    /// Before the player has opened or closed it.
    pub fn open_at_first(self) -> bool {
        self == Group::Play
    }
}

pub fn all(cx: &mut Cx) -> Vec<Box<dyn Feature>> {
    let mut all: Vec<Box<dyn Feature>> = vec![
        Box::new(mods::Mods::new(cx)),
        Box::new(minecraft::Minecraft::new(cx)),
        Box::new(downloads::Downloads::new(cx)),
        Box::new(send::SendFiles::new()),
        Box::new(winutil::WinUtil::new()),
        Box::new(requests::Requests::new()),
    ];
    // These two reach past a pretend friend's folder: WinUtil changes this
    // PC, and Movies & shows asks the owner's real server.
    if crate::services::pretend::on() {
        all.retain(|f| !matches!(f.id(), "winutil" | "requests"));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::merge_fresh;

    /// (id, loaded, shown-on-screen state)
    type Item = (&'static str, bool, u8);

    fn merge(old: Vec<Item>, fresh: Vec<Item>) -> Vec<Item> {
        merge_fresh(old, fresh, |i| i.0, |i| i.1, |o, n| n.2 = o.2)
    }

    #[test]
    fn a_broken_reload_keeps_the_good_row() {
        let old = vec![("a", true, 7), ("b", true, 8), ("gone", true, 9)];
        let fresh = vec![("a", false, 0), ("b", true, 0), ("new", false, 0)];
        // a: fresh is broken, old kept. b: fresh taken, screen state carried.
        // new: added even though broken. gone: dropped.
        assert_eq!(merge(old, fresh), vec![("a", true, 7), ("b", true, 8), ("new", false, 0)]);
    }

    #[test]
    fn a_good_reload_replaces_a_broken_row() {
        assert_eq!(merge(vec![("a", false, 3)], vec![("a", true, 0)]), vec![("a", true, 3)]);
    }
}
