//! Settings that persist between launches: `settings.json` in the app's data
//! folder (next to the install records).
//!
//! - Missing file: defaults.
//! - File that isn't JSON at all: set aside as `settings.json.damaged-<time>`
//!   (never deleted, never overwritten), then defaults. The player is told
//!   once. If it can't be moved, the app uses defaults and doesn't save, so
//!   the file stays as it was.
//! - Fields this version doesn't know (written by a newer version) are kept
//!   and written back unchanged. A known field with a value this version
//!   doesn't understand falls back to its default on its own; the rest of
//!   the file still counts.
//! - Saving writes a temp file and renames it over the real one, on a
//!   background thread so the UI never waits on the disk.

use crate::shell::tour::Tour;
use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
};

use banada_core::{
    account::{Keep, Me, Outcome, Resident},
    aura::Aura,
    buddy::{Buddy, Edit, Feat, Made, Reroll, Voice, Worn},
    pc_card::PackNews,
    quiz::Answers,
};
use banada_ui::{buddy::Hat, smooth::Graphics, Item, Theme, Zoom};
use serde::{Deserialize, Serialize};

use super::{memories::Memories, year};

const FILE: &str = "settings.json";

#[cfg(test)]
mod editor_tests {
    use super::*;
    use banada_core::buddy::{Species, Stage};

    #[test]
    fn starborn_is_saved_with_its_scene_and_the_testing_switch_clears_it() {
        let mut save = BuddySave { name: "Pixel".into(), night: Some(5), night_played: true, ..BuddySave::default() };
        let back = lenient_buddy(serde_json::to_value(&save).unwrap());
        assert_eq!((back.night, back.night_played), (Some(5), true));
        let plain = serde_json::to_string(&BuddySave::default()).unwrap();
        assert!(!plain.contains("night"), "{plain}");
        // What another PC sends never takes it away.
        save.take(&Keep { name: "Pixel".into(), ..Keep::default() });
        assert_eq!((save.night, save.night_played), (Some(5), true));
        save.edit(&Edit { night: Some(false), ..Edit::default() }, 100);
        assert_eq!((save.night, save.night_played), (None, false));
        save.edit(&Edit { night: Some(true), ..Edit::default() }, 200);
        assert!(save.night.is_some() && !save.night_played);
    }

    #[test]
    fn the_owners_edit_goes_in_and_goes_with_the_account() {
        let mut save = BuddySave { name: "Pixel".into(), hats: vec![Hat::Toque], wearing: Some(Hat::Toque), styled: 900, ..BuddySave::default() };
        let buddy = Buddy { species: Species::Bear, ..Buddy::of("x") };
        let edit = Edit {
            name: Some("Comet".into()),
            buddy: Some(buddy),
            set_stage: true,
            stage: Some(Stage::Elder),
            hats: Some(vec!["goggles".into(), "no_such_hat".into()]),
            wearing: Some("goggles".into()),
            purse: None,
            night: None, worn: None,
        };
        save.edit(&edit, 500);
        assert_eq!((save.name.as_str(), save.made.buddy, save.made.stage), ("Comet", Some(buddy), Some(Stage::Elder)));
        assert_eq!((save.hats.clone(), save.wearing), (vec![Hat::Goggles], Some(Hat::Goggles)));
        assert!(save.styled > 900, "the newer name");
        // Another PC still has the toque: it stays gone.
        let mut other = Keep { name: "Pixel".into(), hats: vec!["toque".into()], styled: 900, ..Keep::default() };
        other.merge(&save.keep());
        assert_eq!((other.name.as_str(), other.hats.clone(), other.made), ("Comet", vec!["goggles".to_owned()], save.made));
        // Back to its real age.
        save.edit(&Edit { set_stage: true, ..Edit::default() }, 600);
        assert_eq!((save.made.stage, save.made.buddy), (None, Some(buddy)));
    }

    #[test]
    fn the_owners_edit_puts_things_on_for_show_and_takes_them_off() {
        let mut save = BuddySave::default();
        let worn = Worn { alien: true, look: 2, ..Worn::default() };
        save.edit(&Edit { worn: Some(worn), ..Edit::default() }, 500);
        assert_eq!((save.made.worn, save.made.at), (Some(worn), 500));
        // An edit that says nothing of it leaves it on.
        save.edit(&Edit::default(), 600);
        assert_eq!(save.made.worn, Some(worn));
        save.edit(&Edit { worn: Some(Worn::default()), ..Edit::default() }, 700);
        assert_eq!((save.made.worn, save.made.at), (None, 700));
    }
}

/// Which page the app opens on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartPage {
    #[default]
    Home,
    /// Wherever the player was when they last closed the app.
    LastUsed,
}

/// The player's buddy (`shell::buddy`): what it can't work out again.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BuddySave {
    /// Its name. Empty = the player hasn't met it yet.
    pub name: String,
    /// On how many days Banada was opened since. It only goes up.
    pub days: u32,
    /// The last of those days, "YYYY-MM-DD".
    pub last_day: String,
    /// Hats earned, in that order.
    pub hats: Vec<Hat>,
    pub wearing: Option<Hat>,
    /// From the Snow Market (`games::market`), worn besides the hat.
    pub wear: Option<Item>,
    /// When the player last chose its name or hat (seconds since 1970).
    pub styled: u64,
    /// The best Snow Run, in metres.
    pub best: u32,
    /// The day it moved in ("" for one from before this was kept).
    pub since: String,
    /// Growth points besides the days' (`shell::buddy::growth`).
    pub extra: u32,
    /// The week (of its days, from 1) treats last brought a bonus day
    /// (`growth::treated`).
    pub bonus_week: u32,
    /// How many of those it had.
    pub bonus_days: u32,
    /// What already counted today (`Deed::key`), the points that gave, and
    /// the minutes played today. Reset by the next `last_day`.
    pub today: Vec<String>,
    pub today_extra: u32,
    pub today_played: u32,
    pub feats: Vec<Feat>,
    /// Its numbers so far: packs and updates brought in, minutes played,
    /// fish caught, slides, and the tools used (`Tool::word`).
    pub brought: u32,
    pub played: u32,
    pub fish: u32,
    pub slides: u32,
    /// How grown up it was when its page was last seen (0 = a hatchling): the
    /// ice around a stage breaks once, while the player looks.
    pub seen_stage: u8,
    pub tools: Vec<String>,
    /// For the tech achievements, of this PC only: what the last check left
    /// to sort out (`Checkup::open`), and the months ("YYYY-MM") with a
    /// check, and with one that found nothing.
    pub pc_open: Vec<String>,
    pub checked_months: Vec<String>,
    pub clear_months: Vec<String>,
    /// The Banada it last ran in, to notice an update.
    pub version: String,
    /// The owner picked this one by hand (from the pack list).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pick: Option<Buddy>,
    /// `None`: the four questions were neither answered nor skipped yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub met: Option<Met>,
    /// What it remembers of the player, for its small talk.
    pub memories: Memories,
    /// The moments it has announced (`Moment::word`), and how many days
    /// Banada had been opened at each.
    pub moments_told: Vec<String>,
    pub moment_days: Vec<u32>,
    /// What it was changed to since (the reroll, or the owner's editor).
    #[serde(skip_serializing_if = "Made::is_unset")]
    pub made: Made,
    /// When the owner last set the hats by hand (`Keep::hats_set`).
    pub hats_set: u64,
    /// The one reroll, once used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reroll: Option<Reroll>,
    /// Starborn since then: the site said so once, and it stays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub night: Option<u64>,
    /// The skin it wears (`banada_core::skins`), 0 for none; shows only once
    /// open.
    pub skin: u8,
    /// Since when the site has seen it an Elder: its skins open from then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elder_since: Option<u64>,
    /// The second skin was paid for.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub skin_bought: bool,
    /// Friends whose buddies have visited since it became an Elder.
    pub skin_guests: u32,
    /// The scene for it on Home has played.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub night_played: bool,
    /// When it was named at its hatch (seconds since 1970; 0: before this was
    /// kept). A wipe from before then leaves it be.
    pub hatched_at: u64,
    /// `Some(true)`: hatched with its games and shop opening as it grows
    /// (`shell::buddy::Opened`). `Some(false)`: here from before that, with
    /// everything open. `None`: not looked at yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gradual: Option<bool>,
    /// Picked from the three shapes in the ice: no reroll after that.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub chosen: bool,
    /// Buddies from before a reset (`shell::buddy::wipe`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub residents: Vec<Resident>,
    /// The openings this PC has announced (`shell::buddy::Opened::news`).
    pub told_open: u8,
    /// Mr. Walrus's tour, while it is on (`shell::tour`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tour: Option<Tour>,
    /// He has paid for the tour: once for each buddy.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub toured: bool,
    /// Mr. Walrus's rigged practice hand has been laid out: never twice.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub practised: bool,
    /// The tour's free treat was handed over.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tour_treat: bool,
    /// The voice picked for it; `None`: its kind's own (`Voice::of`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<Voice>,
}

/// How the player and the buddy met. The answers and traits are never sent
/// anywhere: friends only get the buddy itself, with its aura
/// (`shell::buddy::card`), and the player's other PCs its `outcome`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Met {
    /// `None`: they were skipped.
    #[serde(default)]
    pub answers: Option<Answers>,
    #[serde(default)]
    pub traits: Vec<String>,
    /// Who hatched because of them. `None`: the install id's own, for those
    /// who skipped or whose buddy hatched before there were questions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Buddy>,
    pub aura: Aura,
}

impl Met {
    /// The part that goes with the account: who hatched, not why.
    fn outcome(&self) -> Outcome {
        Outcome { own: self.own, aura: self.aura }
    }
}

impl BuddySave {
    /// Put in what the owner's testing editor changed, sent at `at`.
    pub fn edit(&mut self, edit: &Edit, at: u64) {
        let at = at.max(self.made.at + 1);
        if let Some(name) = edit.name.as_ref().filter(|n| !n.is_empty()) {
            self.name = name.clone();
            self.styled = at.max(self.styled + 1);
        }
        if let Some(buddy) = edit.buddy {
            (self.made.buddy, self.made.at) = (Some(buddy), at);
        }
        if edit.set_stage {
            (self.made.stage, self.made.at) = (edit.stage, at);
        }
        if let Some(hats) = &edit.hats {
            self.hats = Hat::ALL.into_iter().filter(|h| hats.iter().any(|w| w == h.word())).collect();
            self.wearing = edit.wearing.as_ref().and_then(|w| self.hats.iter().copied().find(|h| h.word() == w));
            self.hats_set = at.max(self.hats_set + 1);
            self.styled = at.max(self.styled + 1);
        }
        if let Some(worn) = edit.worn {
            (self.made.worn, self.made.at) = (Some(worn).filter(|w| *w != Worn::default()), at);
        }
        // The owner's testing switch. Off forgets the scene, to try it again.
        match edit.night {
            Some(true) => self.night = self.night.or(Some(at)),
            Some(false) => (self.night, self.night_played) = (None, false),
            None => {}
        }
    }

    /// The player changes its name or hat: the newest choice wins on all
    /// their PCs.
    pub fn style(&mut self, change: impl FnOnce(&mut BuddySave)) {
        change(self);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.styled = now.max(self.styled + 1);
    }

    /// The part that goes with the account.
    pub fn keep(&self) -> Keep {
        Keep {
            wipe: 0,
            gradual: self.gradual,
            chosen: self.chosen,
            residents: self.residents.clone(),
            name: self.name.clone(),
            wearing: self.wearing.map(|h| h.word().to_owned()),
            styled: self.styled,
            skin: self.skin,
            skin_bought: self.skin_bought,
            since: self.since.clone(),
            days: self.days,
            last_day: self.last_day.clone(),
            today: self.today.clone(),
            today_extra: self.today_extra,
            extra: self.extra,
            bonus_week: self.bonus_week,
            bonus_days: self.bonus_days,
            hats: self.hats.iter().map(|h| h.word().to_owned()).collect(),
            feats: self.feats.iter().map(|f| f.word().to_owned()).collect(),
            tools: self.tools.clone(),
            best: self.best,
            brought: self.brought,
            played: self.played,
            fish: self.fish,
            slides: self.slides,
            met: self.met.as_ref().map(Met::outcome),
            made: self.made,
            hats_set: self.hats_set,
            reroll: self.reroll,
            toured: self.toured,
        }
    }

    /// The other way round. Hats and feats of a newer Banada stay out.
    pub fn take(&mut self, keep: &Keep) {
        let hat = |word: &String| Hat::ALL.into_iter().find(|h| h.word() == word);
        if self.last_day != keep.last_day {
            self.today_played = 0;
        }
        self.name = keep.name.clone();
        self.wearing = keep.wearing.as_ref().and_then(hat);
        self.toured = keep.toured;
        self.styled = keep.styled;
        self.skin = keep.skin;
        self.skin_bought |= keep.skin_bought;
        self.since = keep.since.clone();
        self.days = keep.days;
        self.last_day = keep.last_day.clone();
        self.today = keep.today.clone();
        self.today_extra = keep.today_extra;
        self.extra = keep.extra;
        self.bonus_week = keep.bonus_week;
        self.bonus_days = keep.bonus_days;
        self.hats = keep.hats.iter().filter_map(hat).collect();
        self.feats = keep.feats.iter().filter_map(|f| Feat::of(f)).collect();
        self.tools = keep.tools.clone();
        self.best = keep.best;
        self.brought = keep.brought;
        self.played = keep.played;
        self.fish = keep.fish;
        self.slides = keep.slides;
        self.made = keep.made;
        self.hats_set = keep.hats_set;
        self.reroll = keep.reroll;
        // What is open here is never closed again.
        if self.gradual != Some(false) {
            self.gradual = keep.gradual.or(self.gradual);
        }
        self.chosen |= keep.chosen;
        banada_core::account::move_in(&mut self.residents, &keep.residents);
        // What another PC knows without the answers: those never leave it.
        if let Some(o) = keep.met.filter(|o| self.met.as_ref().map(Met::outcome) != Some(*o)) {
            self.met = Some(Met { answers: None, traits: Vec::new(), own: o.own, aura: o.aura });
        }
    }
}

/// A friend's plot in Home's village. Its number is its place in the list.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VillagePlot {
    /// Their key in the lineup.
    pub key: String,
    /// The last day they were seen here, "YYYY-MM-DD"; empty: never.
    pub here: String,
    /// The village's lantern hangs at their igloo.
    #[serde(default)]
    pub lantern: bool,
    /// The day they came back to find it there.
    #[serde(default)]
    pub back: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Banada's colours.
    pub theme: Theme,
    /// How smoothly things move.
    pub graphics: Graphics,
    /// Nothing moves while another window is in use.
    pub rest_when_away: bool,
    /// No fire on the chips at Igloo 21.
    pub plain_chips: bool,
    /// How big everything is (Ctrl + and -).
    pub zoom: Zoom,
    /// Your shells are written as "46.4 billion" (a click on them).
    pub shells_in_words: bool,
    /// The window's size as the player left it, at 100 % zoom. `None`: never
    /// changed, so it opens as big as the screen allows (`shell::window_size`).
    pub window: Option<(f32, f32)>,
    pub window_maximized: bool,
    pub start_page: StartPage,
    /// The signpost shows only its pictures.
    pub sidebar_folded: bool,
    /// The friends' plots on Home, in the order first seen, so that each
    /// keeps theirs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub village_plots: Vec<VillagePlot>,
    /// The town whose weather the village on Home shows. Stays on this PC;
    /// `None` until the player types one (see `banada_core::weather`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather_town: Option<banada_core::weather::Town>,
    /// The page open last (a page id: "home", "activity", a feature id).
    pub last_page: String,
    /// The player turned off automatic update checks (stored this way
    /// round so a missing field means "check").
    pub skip_update_checks: bool,
    /// Where Downloads saves files; `None` = the Windows Downloads folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloads_folder: Option<PathBuf>,
    /// The player turned off the 15-minute check for new content.
    pub skip_content_checks: bool,
    /// Content updates already announced, "<feature>/<pack>" -> version,
    /// so each new version is announced once.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub announced_updates: BTreeMap<String, String>,
    /// Prism Launcher's program, when the player pointed Banada at it
    /// ("Locate Prism"); `None` = find it by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prism_exe: Option<PathBuf>,
    /// A random id made on first run. It is sent to Banada's own site so
    /// the owner can see which installs are in use (see `identity`); it holds
    /// nothing about the person. Empty until made.
    pub install_id: String,
    /// The player turned off sending that id (stored this way round so a
    /// missing field means "send").
    pub skip_usage_id: bool,
    /// A random id Plex knows this PC by, made at the first Plex sign-in (not
    /// the install id, which works like a password).
    pub plex_client_id: String,
    /// Closing the window quits Banada instead of keeping it in the tray
    /// (stored this way round so a missing field means "keep in the tray").
    pub quit_on_close: bool,
    /// The one-time "Banada is still in the tray" pop-up was shown.
    pub tray_hint_shown: bool,
    /// The player's Discord profile says nothing about Banada (stored this
    /// way round so a missing field means "show").
    pub hide_from_discord: bool,
    /// They were told once that it does, and where to turn it off.
    pub discord_hint_shown: bool,
    /// The buddy doesn't listen for music to dance to (stored this way round
    /// so a missing field means "dance").
    pub skip_buddy_dance: bool,
    /// The music player at the bottom of the window. Off until ticked.
    pub show_player: bool,
    /// The buddy strolls along the bottom of the main screen, also while
    /// Banada is in the tray (`services::desk_buddy`). Off until turned on.
    pub desk_buddy: bool,
    /// Friends keep the player's buddy in their lineup, but never see them
    /// online or what their PC is busy with.
    pub appear_offline: bool,
    /// "Let buddies visit" is off (stored this way round so a missing field
    /// means "let them"): no visitors, and the buddy doesn't wander off.
    pub skip_visits: bool,
    /// No word when a friend opens or sits down at a table, in any game
    /// (stored this way round so a missing field means "say so").
    pub skip_table_news: bool,
    /// Game hours aren't counted (stored this way round so a missing field
    /// means they are).
    pub skip_game_hours: bool,
    /// "Friends hear about my games" is off (stored this way round so a
    /// missing field means they do).
    pub skip_games_talk: bool,
    /// Igloo 21's "By the book" line: never (stored this way round so a
    /// missing field, or one from before there were three choices, keeps what
    /// was chosen).
    pub skip_book: bool,
    /// The line always, not only when losing. Ask `book`.
    pub book_always: bool,
    /// The rulings and away news already shown (`services::talk`).
    pub talk: super::talk::Seen,
    /// No Windows pop-ups, no chat from the buddy. Ask `may_disturb`.
    pub do_not_disturb: bool,
    /// What the daily look over this PC found (`services::pc_watch`).
    pub pc_watch: super::pc_watch::Saved,
    /// Opt-in: friends see this PC's card (processor, graphics, memory,
    /// storage type and the spec score). Off until the player turns it on.
    pub share_pc_card: bool,
    /// Opt-in: friends see what this PC last installed or updated
    /// ("Sam updated to 2.0.3"). Off until the player turns it on.
    pub share_pack_activity: bool,
    /// Opt-in: friends see the song playing on this PC (`services::optins`).
    pub share_song: bool,
    /// The newest pack installed or updated here: its name and version only.
    /// Sent to friends only while `share_pack_activity` is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pack_news: Option<PackNews>,
    /// Opt-in: the Discord profile shows the game being played on this PC
    /// (not only Banada's packs). Off until the player turns it on; never
    /// sent to Banada's site.
    pub discord_show_game: bool,
    /// The opt-in choices (`services::optins`, by id) the player was already
    /// asked about, so the choices screen only shows new ones.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub optins_seen: Vec<String>,
    /// The buddy never says anything unhinged (stored this way round so a
    /// missing field means "it may").
    pub skip_unhinged: bool,
    /// How loud all of Banada is, 0 to 100 (`Settings::loudness`). `None`: never
    /// touched, `START_VOLUME`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_volume: Option<u8>,
    /// All of it is silent; `app_volume` stays for when it isn't.
    pub app_muted: bool,
    /// Every kind of sound has a volume and a mute of its own below
    /// (`services::volumes`, which reads and sets them). False in settings from
    /// before that.
    pub sound_kinds: bool,
    /// Windows' pop-ups come without a sound.
    pub mute_popups: bool,
    /// The cards are silent (this way round so a missing field means they play).
    pub skip_card_sounds: bool,
    /// Their volume's notch (`card_sounds::NOTCHES`). `None`: the usual one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_volume: Option<u8>,
    pub skip_chip_sounds: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chip_volume: Option<u8>,
    /// Plinko, Brick by Brick and the island's blocks are silent.
    pub skip_game_sounds: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_volume: Option<u8>,
    /// No tap on the buttons.
    pub skip_clicks: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub click_volume: Option<u8>,
    /// Windows' own mouse pointer, not the mitten.
    pub skip_mitten: bool,
    /// No music anywhere.
    pub mute_music: bool,
    /// No music at the card tables.
    pub skip_table_music: bool,
    /// Its volume's notch, as for the cards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub music_volume: Option<u8>,
    /// The music around Banada is paused (the key in the title bar).
    pub pause_music: bool,
    /// No wind, fire or steps anywhere.
    pub mute_fire: bool,
    /// No wind and fire in the igloo, at every game played there. Its volume is `place_volume`.
    pub skip_room_sound: bool,
    /// Igloo 21 doesn't ask about insurance or even money.
    pub skip_insurance: bool,
    /// "No thanks" to it by hand, in a row.
    pub insurance_noes: u8,
    /// Home stays quiet: no wind, fire or steps. Only from older settings; now
    /// it is `mute_fire`.
    pub skip_place_sounds: bool,
    /// Their volume's notch, as for the cards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place_volume: Option<u8>,
    /// The buddies keep their voices to themselves.
    pub skip_voices: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice_volume: Option<u8>,
    /// Never Hunter's crude surprise.
    pub skip_rude_surprise: bool,
    pub buddy: BuddySave,
    /// Who is signed in with Discord (`services::account`; the token isn't
    /// here). What the site last said about them, for when it is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<Me>,
    /// The account (`Me::key`) `buddy` belongs to. Empty: nobody's yet.
    pub buddy_of: String,
    /// The newest of the owner's buddy wipes (`Wipe::number`) this PC has
    /// been through.
    pub buddy_wipe: u32,
    /// The site said friends can sign in (the last thing heard). Until then
    /// Banada shows nothing of it, and buddies go by the install id.
    pub sign_in_ready: bool,
    /// They signed out, or the site wants a sign-in: no buddy without.
    pub sign_in_needed: bool,
    /// "Not now" at the door: don't stand in the way again.
    pub door_later: bool,
    /// They pressed "Crack the ice": no more of the simple Banada
    /// (`shell::simple`).
    pub wants_buddy: bool,
    /// "Just the useful stuff": the simple Banada again, the buddy kept. This
    /// PC's own, never sent.
    pub just_useful: bool,
    /// Mr. Walrus made his offer during the first download: only once.
    pub offer_made: bool,
    /// "Not now": he stays, quiet and small.
    pub offer_declined: bool,
    /// The big button was pressed before this PC was let in.
    pub press_pending: bool,
    /// The lights coming on are still to be seen.
    pub reveal_due: bool,
    /// Fields from a newer version, kept as they are.
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

/// The stops of the slider of `Settings::app_volume`: one every 5.
pub const VOLUME_STOPS: usize = 21;
/// Where that slider starts: 10.4 dB under the full mix, about half as loud. At
/// full Thomas found that anybody would turn it down at once.
pub const START_VOLUME: u8 = 55;
/// About 1.5 dB of reconstruction headroom when the device sums the
/// independent music, voice and game outputs. Never modulate a playing song.
const MASTER_TOP: f32 = 0.8414;

impl Settings {
    /// Where the slider of the whole app's volume stands, of `VOLUME_STOPS`.
    pub fn volume_stop(&self) -> usize {
        usize::from(self.app_volume.unwrap_or(START_VOLUME).min(100)) * (VOLUME_STOPS - 1) / 100
    }

    /// The slider was put at `stop`. Whoever moves it wants to hear it.
    pub fn set_volume_stop(&mut self, stop: usize) {
        let to = (stop.min(VOLUME_STOPS - 1) * 100 / (VOLUME_STOPS - 1)) as u8;
        self.app_volume = Some(to);
        self.app_muted = false;
    }

    /// What every sound is multiplied by. Squared, as ears go by ratios: the
    /// middle of the slider sounds about half as loud.
    pub fn loudness(&self) -> f32 {
        if self.app_muted {
            return 0.0;
        }
        let slider = f32::from(self.app_volume.unwrap_or(START_VOLUME).min(100)) / 100.0;
        // Preserve the entire quiet half, including the approved starting mix.
        let start = f32::from(START_VOLUME) / 100.0;
        let upper = ((slider - start) / (1.0 - start)).max(0.0);
        slider * slider - (1.0 - MASTER_TOP) * upper * upper
    }

    /// May Banada come up with something by itself: a Windows pop-up, a buddy
    /// that speaks up, a friend at the door? The one place that decides it.
    pub fn may_disturb(&self) -> bool {
        !self.do_not_disturb
    }

    /// May the buddy chat? Not after "Shh" either.
    pub fn buddy_may_chat(&self) -> bool {
        self.may_disturb() && !self.buddy.memories.quiet
    }
}

/// What loading found.
#[derive(Debug, PartialEq)]
#[allow(clippy::large_enum_variant)] // made once, at start-up
pub enum Loaded {
    Ok(Settings),
    /// No file yet (first launch) or no data folder.
    Defaults,
    /// The file couldn't be read; it was moved to `settings.json.damaged-<time>`.
    SetAside,
    /// The file is there but couldn't be read or moved aside (locked, no
    /// permission). Use defaults and don't save over it.
    LeaveAlone,
}

pub fn load(dir: &Path) -> Loaded {
    let path = dir.join(FILE);
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Loaded::Defaults,
        // Can't even read it (locked, permissions): leave it alone.
        Err(_) => return Loaded::LeaveAlone,
    };
    match serde_json::from_slice::<serde_json::Value>(&bytes) {
        Ok(serde_json::Value::Object(fields)) => Loaded::Ok(lenient(fields)),
        // Not JSON, or not an object: set it aside under a name of its own,
        // so an earlier damaged copy is never replaced.
        _ => {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            let aside = dir.join(format!("{FILE}.damaged-{stamp}"));
            match fs::rename(&path, aside) {
                Ok(()) => Loaded::SetAside,
                Err(_) => Loaded::LeaveAlone,
            }
        }
    }
}

/// Settings from a JSON object, field by field: a field this version can't
/// read gets its default instead of failing the whole file.
pub(super) fn lenient(mut fields: serde_json::Map<String, serde_json::Value>) -> Settings {
    fn take<T: serde::de::DeserializeOwned + Default>(
        fields: &mut serde_json::Map<String, serde_json::Value>,
        name: &str,
    ) -> T {
        fields
            .remove(name)
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    }
    Settings {
        theme: take(&mut fields, "theme"),
        graphics: take(&mut fields, "graphics"),
        rest_when_away: take(&mut fields, "rest_when_away"),
        plain_chips: take(&mut fields, "plain_chips"),
        zoom: take(&mut fields, "zoom"),
        shells_in_words: take(&mut fields, "shells_in_words"),
        start_page: take(&mut fields, "start_page"),
        window: take(&mut fields, "window"),
        window_maximized: take(&mut fields, "window_maximized"),
        sidebar_folded: take(&mut fields, "sidebar_folded"),
        village_plots: take(&mut fields, "village_plots"),
        weather_town: take(&mut fields, "weather_town"),
        last_page: take(&mut fields, "last_page"),
        skip_update_checks: take(&mut fields, "skip_update_checks"),
        downloads_folder: take(&mut fields, "downloads_folder"),
        skip_content_checks: take(&mut fields, "skip_content_checks"),
        announced_updates: take(&mut fields, "announced_updates"),
        prism_exe: take(&mut fields, "prism_exe"),
        install_id: take(&mut fields, "install_id"),
        skip_usage_id: take(&mut fields, "skip_usage_id"),
        plex_client_id: take(&mut fields, "plex_client_id"),
        quit_on_close: take(&mut fields, "quit_on_close"),
        tray_hint_shown: take(&mut fields, "tray_hint_shown"),
        hide_from_discord: take(&mut fields, "hide_from_discord"),
        discord_hint_shown: take(&mut fields, "discord_hint_shown"),
        skip_buddy_dance: take(&mut fields, "skip_buddy_dance"),
        show_player: take(&mut fields, "show_player"),
        desk_buddy: take(&mut fields, "desk_buddy"),
        appear_offline: take(&mut fields, "appear_offline"),
        skip_visits: take(&mut fields, "skip_visits"),
        skip_table_news: take(&mut fields, "skip_table_news"),
        skip_game_hours: take(&mut fields, "skip_game_hours"),
        skip_games_talk: take(&mut fields, "skip_games_talk"),
        skip_book: take(&mut fields, "skip_book"),
        book_always: take(&mut fields, "book_always"),
        talk: take(&mut fields, "talk"),
        do_not_disturb: take(&mut fields, "do_not_disturb"),
        pc_watch: take(&mut fields, "pc_watch"),
        share_pc_card: take(&mut fields, "share_pc_card"),
        share_pack_activity: take(&mut fields, "share_pack_activity"),
        share_song: take(&mut fields, "share_song"),
        pack_news: take(&mut fields, "pack_news"),
        discord_show_game: take(&mut fields, "discord_show_game"),
        optins_seen: take(&mut fields, "optins_seen"),
        skip_unhinged: take(&mut fields, "skip_unhinged"),
        sound_kinds: take(&mut fields, "sound_kinds"),
        mute_popups: take(&mut fields, "mute_popups"),
        skip_card_sounds: take(&mut fields, "skip_card_sounds"),
        card_volume: take(&mut fields, "card_volume"),
        skip_chip_sounds: take(&mut fields, "skip_chip_sounds"),
        chip_volume: take(&mut fields, "chip_volume"),
        skip_game_sounds: take(&mut fields, "skip_game_sounds"),
        game_volume: take(&mut fields, "game_volume"),
        skip_clicks: take(&mut fields, "skip_clicks"),
        click_volume: take(&mut fields, "click_volume"),
        skip_mitten: take(&mut fields, "skip_mitten"),
        mute_music: take(&mut fields, "mute_music"),
        skip_table_music: take(&mut fields, "skip_table_music"),
        music_volume: take(&mut fields, "music_volume"),
        pause_music: take(&mut fields, "pause_music"),
        app_volume: take(&mut fields, "app_volume"),
        app_muted: take(&mut fields, "app_muted"),
        mute_fire: take(&mut fields, "mute_fire"),
        skip_room_sound: take(&mut fields, "skip_room_sound"),
        skip_insurance: take(&mut fields, "skip_insurance"),
        insurance_noes: take(&mut fields, "insurance_noes"),
        skip_place_sounds: take(&mut fields, "skip_place_sounds"),
        place_volume: take(&mut fields, "place_volume"),
        skip_voices: take(&mut fields, "skip_voices"),
        voice_volume: take(&mut fields, "voice_volume"),
        skip_rude_surprise: take(&mut fields, "skip_rude_surprise"),
        buddy: fields.remove("buddy").map(lenient_buddy).unwrap_or_default(),
        account: take(&mut fields, "account"),
        buddy_of: take(&mut fields, "buddy_of"),
        buddy_wipe: take(&mut fields, "buddy_wipe"),
        sign_in_ready: take(&mut fields, "sign_in_ready"),
        sign_in_needed: take(&mut fields, "sign_in_needed"),
        door_later: take(&mut fields, "door_later"),
        wants_buddy: take(&mut fields, "wants_buddy"),
        just_useful: take(&mut fields, "just_useful"),
        offer_made: take(&mut fields, "offer_made"),
        offer_declined: take(&mut fields, "offer_declined"),
        press_pending: take(&mut fields, "press_pending"),
        reveal_due: take(&mut fields, "reveal_due"),
        other: fields,
    }
}

/// The same for the buddy: a hat from a newer version must not cost the
/// player a year of days.
fn lenient_buddy(value: serde_json::Value) -> BuddySave {
    let serde_json::Value::Object(mut fields) = value else { return BuddySave::default() };
    let mut take = |name: &str| fields.remove(name).unwrap_or_default();
    fn read<T: serde::de::DeserializeOwned + Default>(v: serde_json::Value) -> T {
        serde_json::from_value(v).unwrap_or_default()
    }
    fn known<T: serde::de::DeserializeOwned>(v: serde_json::Value) -> Vec<T> {
        read::<Vec<serde_json::Value>>(v).into_iter().filter_map(|h| serde_json::from_value(h).ok()).collect()
    }
    BuddySave {
        night: read(take("night")),
        skin: read(take("skin")),
        elder_since: read(take("elder_since")),
        skin_bought: read(take("skin_bought")),
        skin_guests: read(take("skin_guests")),
        night_played: read(take("night_played")),
        name: read(take("name")),
        days: read(take("days")),
        last_day: read(take("last_day")),
        hats: known(take("hats")),
        wearing: read(take("wearing")),
        wear: read(take("wear")),
        styled: read(take("styled")),
        best: read(take("best")),
        since: read(take("since")),
        extra: read(take("extra")),
        bonus_week: read(take("bonus_week")),
        bonus_days: read(take("bonus_days")),
        moments_told: read(take("moments_told")),
        moment_days: read(take("moment_days")),
        today: read(take("today")),
        today_extra: read(take("today_extra")),
        today_played: read(take("today_played")),
        feats: known(take("feats")),
        brought: read(take("brought")),
        played: read(take("played")),
        fish: read(take("fish")),
        slides: read(take("slides")),
        voice: read(take("voice")),
        seen_stage: read(take("seen_stage")),
        tools: read(take("tools")),
        pc_open: read(take("pc_open")),
        checked_months: read(take("checked_months")),
        clear_months: read(take("clear_months")),
        version: read(take("version")),
        pick: read(take("pick")),
        met: read(take("met")),
        memories: read(take("memories")),
        made: read(take("made")),
        hats_set: read(take("hats_set")),
        reroll: read(take("reroll")),
        hatched_at: read(take("hatched_at")),
        gradual: read(take("gradual")),
        chosen: read(take("chosen")),
        residents: known(take("residents")),
        told_open: read(take("told_open")),
        tour: read(take("tour")),
        toured: read(take("toured")),
        practised: read(take("practised")),
        tour_treat: read(take("tour_treat")),
    }
}

pub fn save(dir: &Path, settings: &Settings) -> std::io::Result<()> {
    use std::io::Write;
    fs::create_dir_all(dir)?;
    let json = serde_json::to_vec_pretty(settings).map_err(std::io::Error::other)?;
    let tmp = dir.join(format!("{FILE}.tmp"));
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&json)?;
    // On disk before the rename, so a power cut can't leave an empty file.
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, dir.join(FILE))
}

/// The settings in use, and a background thread that saves them.
pub struct SettingsStore {
    settings: Settings,
    saves: Option<(Sender<Settings>, JoinHandle<()>)>,
    failures: Receiver<()>,
    /// What happened, for the year's count, until `App::poll` takes it.
    year: Vec<year::Note>,
}

impl SettingsStore {
    /// Load from the app's data folder. Returns the store and whether the
    /// old file was damaged (so the caller can tell the player).
    pub fn open(dir: Option<PathBuf>) -> (Self, bool) {
        let loaded = dir.as_deref().map(load);
        let leave_alone = loaded == Some(Loaded::LeaveAlone);
        let (mut settings, damaged) = match loaded {
            Some(Loaded::Ok(s)) => (s, false),
            Some(Loaded::SetAside) => (Settings::default(), true),
            Some(Loaded::Defaults | Loaded::LeaveAlone) | None => (Settings::default(), false),
        };
        settings.carry_over();
        super::sound::set_volume(settings.loudness());
        super::sound::set_popups(!settings.mute_popups);
        let (fail_tx, failures) = mpsc::channel();
        // A file we couldn't read or move must not be saved over.
        let saves = dir
            .filter(|_| !leave_alone)
            .and_then(|dir| spawn_saver(dir, fail_tx));
        (
            SettingsStore {
                settings,
                saves,
                failures,
                year: Vec::new(),
            },
            damaged,
        )
    }

    pub fn get(&self) -> &Settings {
        &self.settings
    }

    /// Change the settings and save them (if anything changed).
    pub fn update(&mut self, change: impl FnOnce(&mut Settings)) {
        let before = self.settings.clone();
        change(&mut self.settings);
        if self.settings != before {
            super::sound::set_volume(self.settings.loudness());
            super::sound::set_popups(!self.settings.mute_popups);
            if let Some((tx, _)) = &self.saves {
                let _ = tx.send(self.settings.clone());
            }
        }
    }

    /// Something happened that counts towards the year (`services::year`).
    /// It isn't part of the settings, and nothing here saves it.
    pub fn note(&mut self, event: year::Event) {
        self.year.push(year::Note { day: super::local_date(), event });
    }

    pub fn take_notes(&mut self) -> Vec<year::Note> {
        std::mem::take(&mut self.year)
    }

    /// True if a save failed since the last call.
    pub fn save_failed(&self) -> bool {
        let mut failed = false;
        while self.failures.try_recv().is_ok() {
            failed = true;
        }
        failed
    }
}

impl Drop for SettingsStore {
    fn drop(&mut self) {
        self.flush();
    }
}

impl SettingsStore {
    /// Quitting waits for the last save: what a game had going is written as
    /// Banada closes.
    pub fn flush(&mut self) {
        if let Some((tx, thread)) = self.saves.take() {
            drop(tx);
            let _ = thread.join();
        }
    }
}

/// One thread writes every save in order; if several are queued only the
/// newest is written. It ends when the store is dropped.
fn spawn_saver(dir: PathBuf, failures: Sender<()>) -> Option<(Sender<Settings>, JoinHandle<()>)> {
    let (tx, rx) = mpsc::channel::<Settings>();
    let thread = thread::Builder::new()
        .name("settings".into())
        .spawn(move || {
            while let Ok(mut latest) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    latest = newer;
                }
                if save(&dir, &latest).is_err() {
                    let _ = failures.send(());
                }
            }
        })
        .ok()?;
    Some((tx, thread))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("banada-settings-test-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn banada_starts_about_half_as_loud_and_mute_keeps_the_level() {
        // Also for whoever comes from an older version, which had no volume.
        let mut s: Settings = lenient(serde_json::from_str(r#"{"skip_room_sound":true}"#).unwrap());
        let down = 20.0 * s.loudness().log10();
        assert!(!s.app_muted && (-10.5..-10.3).contains(&down) && s.volume_stop() == 11 && s.skip_room_sound, "{down} dB");
        s.set_volume_stop(10);
        assert!(s.app_volume == Some(50) && s.volume_stop() == 10 && (0.2..0.3).contains(&s.loudness()));
        s.app_muted = true;
        assert!(s.loudness() == 0.0 && s.volume_stop() == 10);
        let back = lenient(serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap());
        assert!(back.app_muted && back.app_volume == Some(50));
        // Moving it is meant to be heard.
        s.set_volume_stop(20);
        assert!(!s.app_muted && (20.0 * s.loudness().log10() + 1.5).abs() < 0.01);
        // Full is a choice too, and is kept.
        let back = lenient(serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap());
        assert_eq!(back.app_volume, Some(100));
        let mut previous = -1.0;
        for stop in 0..VOLUME_STOPS {
            s.set_volume_stop(stop);
            assert_eq!(s.volume_stop(), stop);
            assert!(s.loudness() > previous);
            previous = s.loudness();
        }
    }

    #[test]
    fn missing_file_gives_defaults() {
        let tmp = TempDir::new("missing");
        assert_eq!(load(&tmp.0), Loaded::Defaults);
    }

    #[test]
    fn round_trip_keeps_unknown_fields() {
        let tmp = TempDir::new("roundtrip");
        fs::write(
            tmp.0.join(FILE),
            r#"{"start_page": "last_used", "last_page": "mods", "from_the_future": {"x": 1}}"#,
        )
        .unwrap();
        let Loaded::Ok(mut s) = load(&tmp.0) else { panic!("should load") };
        assert_eq!(s.start_page, StartPage::LastUsed);
        assert_eq!(s.last_page, "mods");
        assert_eq!(s.downloads_folder, None);
        s.last_page = "activity".into();
        s.sidebar_folded = true;
        s.sign_in_ready = true;
        s.downloads_folder = Some(PathBuf::from(r"D:\Stuff"));
        s.skip_content_checks = true;
        s.announced_updates.insert("mods/example".into(), "1.2.0".into());
        save(&tmp.0, &s).unwrap();
        let text = fs::read_to_string(tmp.0.join(FILE)).unwrap();
        assert!(text.contains("from_the_future"), "{text}");
        assert!(!tmp.0.join(format!("{FILE}.tmp")).exists());
        let Loaded::Ok(again) = load(&tmp.0) else { panic!() };
        assert_eq!(again, s);
    }

    #[test]
    fn the_install_id_and_its_switch_survive_a_round_trip() {
        let tmp = TempDir::new("usage-id");
        let s = Settings { install_id: "0123456789abcdef0123456789abcdef".into(), skip_usage_id: true, hide_from_discord: true, ..Settings::default() };
        save(&tmp.0, &s).unwrap();
        assert_eq!(load(&tmp.0), Loaded::Ok(s));
    }

    #[test]
    fn the_theme_is_kept_and_anything_else_is_igloo() {
        let tmp = TempDir::new("theme");
        assert_eq!(Settings::default().theme, Theme::Igloo);
        let s = Settings { theme: Theme::Dark, ..Settings::default() };
        save(&tmp.0, &s).unwrap();
        assert!(fs::read_to_string(tmp.0.join(FILE)).unwrap().contains(r#""theme": "dark""#));
        assert_eq!(load(&tmp.0), Loaded::Ok(s));
        // One from a newer version, or not a theme at all: only the theme
        // falls back.
        for theme in [r#""plaid""#, "7", "null"] {
            fs::write(tmp.0.join(FILE), format!(r#"{{"theme": {theme}, "last_page": "mods"}}"#)).unwrap();
            assert_eq!(load(&tmp.0), Loaded::Ok(Settings { last_page: "mods".into(), ..Settings::default() }));
        }
    }

    #[test]
    fn presence_switches_are_off_until_chosen_and_are_kept() {
        let tmp = TempDir::new("presence");
        let s = Settings::default();
        assert!(!s.appear_offline && !s.do_not_disturb && s.may_disturb() && s.buddy_may_chat());
        let s = Settings { appear_offline: true, do_not_disturb: true, skip_table_news: true, ..s };
        assert!(!s.may_disturb() && !s.buddy_may_chat());
        save(&tmp.0, &s).unwrap();
        assert_eq!(load(&tmp.0), Loaded::Ok(s));
        // A value that isn't a switch counts as off.
        fs::write(tmp.0.join(FILE), r#"{"appear_offline": "yes", "last_page": "mods"}"#).unwrap();
        assert_eq!(load(&tmp.0), Loaded::Ok(Settings { last_page: "mods".into(), ..Settings::default() }));
        // "Shh" quiets the buddy, not the pop-ups.
        let mut s = Settings::default();
        s.buddy.memories.quiet = true;
        assert!(s.may_disturb() && !s.buddy_may_chat());
    }

    #[test]
    fn missing_fields_use_defaults() {
        let tmp = TempDir::new("partial");
        fs::write(tmp.0.join(FILE), "{}").unwrap();
        assert_eq!(load(&tmp.0), Loaded::Ok(Settings::default()));
    }

    #[test]
    fn damaged_file_is_set_aside_not_deleted() {
        let tmp = TempDir::new("damaged");
        fs::write(tmp.0.join(FILE), "{ not json").unwrap();
        assert_eq!(load(&tmp.0), Loaded::SetAside);
        assert!(!tmp.0.join(FILE).exists());
        assert_eq!(load(&tmp.0), Loaded::Defaults);
        // A second damaged file doesn't replace the first.
        std::thread::sleep(std::time::Duration::from_millis(5));
        fs::write(tmp.0.join(FILE), "[1, 2]").unwrap();
        assert_eq!(load(&tmp.0), Loaded::SetAside);
        let mut aside: Vec<String> = fs::read_dir(&tmp.0)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("settings.json.damaged-"))
            .map(|p| fs::read_to_string(p).unwrap())
            .collect();
        aside.sort();
        assert_eq!(aside, vec!["[1, 2]", "{ not json"]);
    }

    #[test]
    fn a_value_this_version_cannot_read_only_resets_that_field() {
        let tmp = TempDir::new("lenient");
        fs::write(
            tmp.0.join(FILE),
            r#"{"start_page": "favourites", "last_page": "mods", "new_thing": 3}"#,
        )
        .unwrap();
        let Loaded::Ok(s) = load(&tmp.0) else { panic!("should load") };
        assert_eq!(s.start_page, StartPage::Home);
        assert_eq!(s.last_page, "mods");
        assert_eq!(s.other.get("new_thing"), Some(&serde_json::json!(3)));
    }

    #[test]
    fn a_buddy_survives_a_hat_from_the_future() {
        let tmp = TempDir::new("buddy");
        fs::write(
            tmp.0.join(FILE),
            r#"{"buddy": {"name": "Biscuit", "days": 251, "hats": ["toque", "crown", "scarf"], "wearing": "crown", "best": 1412,
                "extra": 37, "feats": ["unpacked", "moonwalk"], "played": 610, "today": ["slide"]}}"#,
        )
        .unwrap();
        let Loaded::Ok(s) = load(&tmp.0) else { panic!("should load") };
        assert_eq!((s.buddy.name.as_str(), s.buddy.days, s.buddy.best), ("Biscuit", 251, 1412));
        assert_eq!(s.buddy.hats, [Hat::Toque, Hat::Scarf]);
        assert_eq!(s.buddy.wearing, None);
        assert_eq!((s.buddy.extra, s.buddy.played, s.buddy.today.len()), (37, 610, 1));
        assert_eq!(s.buddy.feats, [Feat::Unpacked]);
        // It hatched before there were questions.
        assert_eq!(s.buddy.met, None);
        save(&tmp.0, &s).unwrap();
        assert_eq!(load(&tmp.0), Loaded::Ok(s));
    }

    /// A file from before Igloo Hold'em loads, and takes its hat and feats.
    #[test]
    fn a_buddy_from_before_holdem_still_loads() {
        let tmp = TempDir::new("holdem");
        fs::write(tmp.0.join(FILE), r#"{"buddy": {"name": "Biscuit", "hats": ["toque"], "wearing": "toque", "feats": ["unpacked"]}}"#).unwrap();
        let Loaded::Ok(mut s) = load(&tmp.0) else { panic!("should load") };
        assert_eq!((s.buddy.hats.as_slice(), s.buddy.feats.as_slice()), (&[Hat::Toque][..], &[Feat::Unpacked][..]));
        s.buddy.hats.push(Hat::Visor);
        s.buddy.wearing = Some(Hat::Visor);
        s.buddy.feats.extend([Feat::DealtIn, Feat::CardShark, Feat::StoneFace, Feat::NorthernLights]);
        save(&tmp.0, &s).unwrap();
        assert_eq!(load(&tmp.0), Loaded::Ok(s));
    }

    #[test]
    fn how_they_met_is_kept() {
        let tmp = TempDir::new("met");
        let answers = Answers { pull: 2, banana: 2, hour: 5, grab: banada_core::quiz::Grab::Hand, grab_ms: 1800 };
        let mut s = Settings::default();
        for (answers, own) in [(Some(answers), Some(answers.buddy("x"))), (Some(answers), None), (None, None)] {
            let traits = answers.map_or(vec![], |a: Answers| a.traits().map(str::to_owned).to_vec());
            s.buddy.met = Some(Met { answers, traits, own, aura: Aura::of("x") });
            save(&tmp.0, &s).unwrap();
            assert_eq!(load(&tmp.0), Loaded::Ok(s.clone()));
        }
    }

    #[test]
    fn store_saves_in_the_background() {
        let tmp = TempDir::new("store");
        let (mut store, damaged) = SettingsStore::open(Some(tmp.0.clone()));
        assert!(!damaged);
        store.update(|s| s.last_page = "first".into());
        store.update(|s| s.last_page = "second".into());
        // Dropping the store ends the saver after it has written everything.
        drop(store);
        let start = std::time::Instant::now();
        loop {
            if let Loaded::Ok(s) = load(&tmp.0) {
                if s.last_page == "second" {
                    break;
                }
            }
            assert!(start.elapsed() < std::time::Duration::from_secs(5), "never saved");
            thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}
