//! UI-testing builds only: commands that jump straight to a state to look at.
//!
//! `scripts/ui_test.py` renames a file to `<scratch>\control\command.json`
//! (`{"id": "..", "command": "page home"}`). A thread here takes it and asks
//! for a repaint, the App runs it on the UI thread, and the answer is renamed
//! to `control\reply.json` with the same id. One command at a time.

use crate::features::Cx;
use banada_core::shells::{ShellChange, Shells};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

use banada_core::{
    buddy::{Feat, Gift, Species, Stage},
    village::Goal,
    visit::{Back, Kind, Left, Visit, Treat},
};
use banada_ui::buddy::Hat;
use eframe::egui;
use serde::Deserialize;
use serde_json::{json, Value};

use super::{buddy, App, Page};
use crate::{
    games::{
        bricks::Globe,
        finishes::{Finished, Thing},
        gift,
    },
    services::{cuts::{cut, Cut}, friends::Sent, local_date, optins, year},
};

/// What `visit-answer` can have the site say.
const ANSWERS: [(&str, Sent); 7] = [
    ("ok", Sent::Ok),
    ("already", Sent::Already),
    ("no", Sent::No),
    ("unsupported", Sent::Unsupported),
    ("failed", Sent::Failed),
    ("no-treat", Sent::NoTreat),
    ("enough", Sent::Enough),
];
/// The most days, friends or things one command may ask for.
const MOST_DAYS: u32 = 3_650;
const MOST_FRIENDS: usize = 60;
const MOST_THINGS: u32 = 1_000_000;

const PAGES: [Page; 18] = [
    Page::Home,
    Page::Activity,
    Page::CheckPc,
    Page::Space,
    Page::Hours,
    Page::Settings,
    Page::Buddy,
    Page::SnowRun,
    Page::PolarPulse,
    Page::Igloo21,
    Page::Holdem,
    Page::GameNight,
    Page::Fair,
    Page::Bricks,
    Page::Plinko,
    Page::Levels,
    Page::Pantry,
    Page::SnowMarket,
];

#[derive(Deserialize)]
pub struct Command {
    id: String,
    command: String,
}

pub struct Control {
    folder: PathBuf,
    commands: Receiver<Command>,
}

impl Control {
    pub fn start(ctx: &egui::Context) -> Control {
        let folder = crate::ui_testing::dir().map(|d| d.join("control")).unwrap_or_default();
        let (tx, commands) = mpsc::sync_channel(0);
        if folder.is_absolute() && fs::create_dir_all(&folder).is_ok() {
            let (file, ctx) = (folder.join("command.json"), ctx.clone());
            thread::spawn(move || loop {
                thread::sleep(Duration::from_millis(50));
                let Ok(bytes) = fs::read(&file) else { continue };
                let _ = fs::remove_file(&file);
                let Ok(command) = serde_json::from_slice::<Command>(&bytes) else { continue };
                ctx.request_repaint();
                // Waits until the app takes it, asking for a frame until then.
                if tx.send(command).is_err() {
                    break;
                }
            });
        }
        Control { folder, commands }
    }
}

impl Control {
    /// The command waiting, if one is: a playtest's window has its own.
    pub(super) fn next(&self) -> Option<(String, String)> {
        self.commands.try_recv().ok().map(|c| (c.id, c.command))
    }

    pub(super) fn answer(&self, id: &str, result: Result<Value, String>) {
        reply(&self.folder, id, result);
    }
}

fn reply(folder: &Path, id: &str, result: Result<Value, String>) {
    let body = match result {
        Ok(value) => json!({ "id": id, "ok": true, "result": value }),
        Err(why) => json!({ "id": id, "ok": false, "error": why }),
    };
    let tmp = folder.join("reply.tmp");
    let done = fs::write(&tmp, body.to_string()).and_then(|()| fs::rename(&tmp, folder.join("reply.json")));
    if let Err(e) = done {
        crate::services::log::error(format!("test control: couldn't answer: {e}"));
    }
}

fn number<T: std::str::FromStr + PartialOrd + std::fmt::Display>(word: Option<&str>, most: T) -> Result<T, String> {
    let word = word.ok_or("Which number?")?;
    word.parse().ok().filter(|n| *n <= most).ok_or_else(|| format!("Want a number from 0 to {most}, not {word}."))
}

fn one_of<T: Copy>(word: Option<&str>, all: &[T], name: impl Fn(T) -> String, what: &str) -> Result<T, String> {
    let names = || all.iter().map(|x| name(*x)).collect::<Vec<_>>().join(", ");
    all.iter()
        .copied()
        .find(|x| word.is_some_and(|w| name(*x).eq_ignore_ascii_case(w)))
        .ok_or_else(|| format!("Which {what}? One of: {}.", names()))
}

impl App {
    pub(super) fn run_test_command(&mut self, ctx: &egui::Context) {
        let Ok(Command { id, command }) = self.control.commands.try_recv() else { return };
        let result = self.test_command(ctx, &command);
        ctx.request_repaint();
        reply(&self.control.folder, &id, result);
    }

    fn test_pages(&self) -> Vec<(&'static str, Page)> {
        PAGES.into_iter().chain((0..self.features.len()).map(Page::Feature)).map(|p| (self.page_id(p), p)).collect()
    }

    /// Is the first meeting over every page?
    fn covered(&self) -> bool {
        if super::simple::simple(self.settings.get()) {
            return false;
        }
        self.buddy.door(self.settings.get()) == super::sign_in::Door::SignIn || self.buddy.has_the_window(&self.settings)
    }

    fn need_buddy(&self) -> Result<(), String> {
        if buddy::has_buddy(self.settings.get()) {
            Ok(())
        } else {
            Err("There is no buddy yet. Make one first: buddy <species> <stage> [hat].".into())
        }
    }

    fn test_command(&mut self, ctx: &egui::Context, command: &str) -> Result<Value, String> {
        let mut words = command.split_whitespace();
        let what = words.next().unwrap_or_default();
        let first = words.next();
        match what {
            "pages" => Ok(json!(self.test_pages().into_iter().map(|(id, _)| id).collect::<Vec<_>>())),
            "page" => {
                let pages = self.test_pages();
                let (_, page) = one_of(first, &pages.iter().map(|(id, p)| (*id, *p)).collect::<Vec<_>>(), |(id, _)| id.to_owned(), "page")?;
                if self.covered() {
                    return Err("The first meeting covers every page. Make a buddy first: buddy <species> <stage> [hat].".into());
                }
                if matches!(page, Page::GameNight | Page::Fair | Page::Buddy | Page::SnowRun | Page::PolarPulse | Page::Igloo21 | Page::Holdem | Page::Bricks | Page::Plinko | Page::Levels | Page::Pantry | Page::SnowMarket) {
                    self.need_buddy()?;
                }
                if page == Page::Plinko {
                    self.games.room.open_plinko();
                }
                self.go(page);
                Ok(json!(self.page_id(page)))
            }
            "plinko" => {
                let n = number(words.next(), 100_000)?;
                self.games.plinko.test(first.unwrap_or_default(), n, &mut self.games.igloo).map(|()| json!(n))
            }
            "buddy" => {
                let species = one_of(first, Species::ALL, |s| s.word().to_owned(), "species")?;
                let stage = one_of(words.next(), &Stage::ALL, |s| s.label().to_lowercase(), "stage")?;
                let hat = words.next().map(|w| one_of(Some(w), &Hat::ALL, |h| h.word().to_owned(), "hat")).transpose()?;
                if hat.is_some() && stage == Stage::Hatchling {
                    return Err("A hatchling is too small for hats.".into());
                }
                self.buddy.test_make(&mut self.settings, species, stage, hat);
                // The sharing choices would cover every page (`sharing` asks again).
                self.settings.update(|s| {
                    optins::mark_seen(s, &optins::ALL.iter().collect::<Vec<_>>());
                    s.just_useful = false;
                });
                self.test_state()
            }
            // What the buddy says on Home, whatever its news.
            "say" => {
                let words = std::iter::once(first.unwrap_or_default()).chain(words).collect::<Vec<_>>().join(" ");
                self.buddy.test_words = (!words.is_empty()).then_some(words);
                Ok(json!(true))
            }
            // Holding a block of ice takes a real hand: this is one.
            "thaw" => {
                self.buddy.test_thaw();
                Ok(json!(true))
            }
            // The simple Banada's sign, made up (`Feature::sign`).
            "sign" => {
                use crate::features::SignState;
                let state = match first.unwrap_or_default() {
                    "none" => None,
                    "loading" => Some(SignState::Loading),
                    "install" => Some(SignState::Install),
                    "working" => {
                        let percent: f32 = words.next().map_or(Ok(38.0), str::parse).map_err(|_| "sign working <percent> [seconds left]")?;
                        let left = words.next().map_or(Some(230), |w| w.parse().ok()).map(Duration::from_secs);
                        Some(SignState::Working { share: Some(percent / 100.0), left, words: "Getting Minecraft ready".into() })
                    }
                    "ready" => Some(SignState::Ready),
                    "update" => Some(SignState::Update),
                    "failed" => Some(SignState::Failed("The download stopped. Nothing is broken.".into())),
                    // Not signed in yet, or signed in and waiting.
                    "waiting" => {
                        self.pretend_account(false);
                        Some(SignState::Install)
                    }
                    "asks" => Some(SignState::Asks),
                    other => return Err(format!("sign <install|working 38|ready|update|failed|waiting|asks|loading|none>, not {other}.")),
                };
                self.simple.fake = state;
                Ok(json!(true))
            }
            // Signing in as the site would set it up.
            "account" => {
                match first.unwrap_or_default() {
                    "off" => self.settings.update(|s| (s.sign_in_ready, s.account) = (false, None)),
                    "needed" => self.settings.update(|s| (s.sign_in_ready, s.account) = (true, None)),
                    "waiting" => self.pretend_account(false),
                    "in" => self.pretend_account(true),
                    other => return Err(format!("account <off|needed|waiting|in>, not {other}.")),
                }
                Ok(json!(true))
            }
            // A newer Banada, made up: the site here has no signed feed.
            "newer" => {
                let file = banada_core::update::ReleaseFile { file: "banada.exe".into(), sha256: banada_core::manifest::Sha256::of_bytes(b"made up"), size: 1 };
                self.updates.pretend(crate::services::updates::Status::Available(banada_core::update::Release {
                    schema_version: 1,
                    version: "0.71.0".into(),
                    notes: "A signpost to find your way around\nNew looks for Settings, Movies and Files\nThe big Igloo 21 table".into(),
                    installer: file.clone(),
                    portable: file,
                }));
                Ok(json!(true))
            }
            "reveal" => {
                self.need_buddy()?;
                let new = first != Some("back");
                self.settings.update(|s| (s.reveal_due, s.wants_buddy) = (true, new));
                self.simple.reveal = Default::default();
                self.test_state()
            }
            "useful" => {
                let on = first != Some("off");
                self.settings.update(|s| (s.just_useful, s.offer_declined) = (on, on));
                self.go(Page::Home);
                self.test_state()
            }
            "shells" | "treats" => {
                // Shells may be as large as a purse gets.
                let shells = if what == "shells" { number(first, Shells::PURSE)? } else { Shells::ZERO };
                let n: u32 = if what == "shells" { 0 } else { number(first, MOST_THINGS)? };
                self.need_buddy()?;
                let save = self.games.igloo.get();
                let to = |now: u32| i64::from(n) - i64::from(now);
                // A gift from the owner of exactly the difference.
                let mut change = Gift { id: format!("ui-test-{}", banada_core::identity::new_install_id()), ..Gift::default() };
                if what == "shells" {
                    let now = save.shells;
                    change.shells = ShellChange { less: shells < now, by: shells.saturating_sub(now) + now.saturating_sub(shells) };
                } else {
                    (change.sardines, change.salmon, change.jellies) = (to(save.sardines), to(save.salmon), to(save.jellies));
                }
                self.games.igloo.update(|i| gift::apply(i, &change));
                self.test_state()
            }
            "finish" => {
                let n = number(first, u32::from(banada_ui::finish::MOST))? as u8;
                self.need_buddy()?;
                self.games.igloo.update(|i| {
                    let owned: Vec<Thing> = Thing::all().filter(|t| t.owned(i)).collect();
                    for thing in owned {
                        i.finishes.insert(thing.key(), Finished { best: n, shown: n });
                    }
                });
                self.test_state()
            }
            "talk" => {
                self.need_buddy()?;
                self.test_talk(&["fourinarow", "night_crown", "fourinarow_silver", "fourinarow_bronze", "chess_bronze", "every_friend"]);
                self.test_state()
            }
            // Filled shelves and all four numbers on the card.
            "trophies" => {
                self.need_buddy()?;
                self.test_trophies();
                self.test_state()
            }
            // The Mods page in a drawn state, with made-up mods.
            "mods" => {
                let i = self.features.iter().position(|f| f.id() == "mods").ok_or("No Mods feature.")?;
                let mut cx = Cx { tasks: &mut self.tasks, notes: &mut self.notes, settings: &mut self.settings, egui: ctx, friends: &[] };
                self.features[i].test_show(first.unwrap_or_default(), &mut cx)?;
                self.go(Page::Feature(i));
                self.test_state()
            }
            // The Minecraft page in a drawn state, with made-up packs and friends.
            "minecraft" => {
                let i = self.features.iter().position(|f| f.id() == "minecraft").ok_or("No Minecraft feature.")?;
                let mut cx = Cx { tasks: &mut self.tasks, notes: &mut self.notes, settings: &mut self.settings, egui: ctx, friends: &[] };
                self.features[i].test_show(first.unwrap_or_default(), &mut cx)?;
                self.friends.make_up(6);
                self.friends.test_playing(&["Jo", "Kim"]);
                self.go(Page::Feature(i));
                self.test_state()
            }
            "friends" => {
                let n: usize = number(first, MOST_FRIENDS)?;
                self.need_buddy()?;
                self.friends.make_up(n);
                self.test_village_answer("ok")?;
                self.test_state()
            }
            "skip-days" => {
                let n: u32 = number(first, MOST_DAYS)?;
                self.need_buddy()?;
                buddy::BuddyUi::test_skip_days(&mut self.settings, &mut self.notes, n);
                self.test_state()
            }
            // Its story, told as far as that many chapters.
            "story" => {
                let n: u32 = number(first, MOST_THINGS)?;
                self.need_buddy()?;
                self.buddy.test_tell(&mut self.settings, n as usize);
                self.test_state()
            }
            // Growth points, by the days' extra: no stage set by hand stays.
            "points" => {
                let n: u32 = number(first, MOST_THINGS)?;
                self.need_buddy()?;
                self.settings.update(|s| {
                    let save = &mut s.buddy;
                    save.made.stage = None;
                    save.days = save.days.min(n / banada_core::buddy::DAY_POINTS);
                    save.extra = n - save.days * banada_core::buddy::DAY_POINTS;
                });
                self.test_state()
            }
            // The Snow Market only: what has arrived and what rests.
            "month" => {
                let month = first.ok_or("Which month? As 2027-03.")?;
                if !self.games.pretend_month(month) {
                    return Err(format!("Want a month as 2027-03, not {month}."));
                }
                Ok(json!(month))
            }
            "theme" => {
                let theme = one_of(first, &banada_ui::Theme::ALL, |t| t.label().to_lowercase(), "theme")?;
                self.settings.update(|s| s.theme = theme);
                banada_ui::switch_theme(ctx, theme);
                self.test_state()
            }
            "sharing" => {
                self.need_buddy()?;
                self.settings.update(|s| s.optins_seen.clear());
                self.test_state()
            }
            "as-new" => {
                // As a buddy hatched today: games and shop open as it grows.
                self.need_buddy()?;
                self.settings.update(|s| (s.buddy.gradual, s.buddy.told_open) = (Some(true), 0));
                self.test_state()
            }
            "visit" => {
                self.need_buddy()?;
                let friends: Vec<(String, String)> = self.friends.others().iter().map(|f| (f.card.name.clone(), f.key.clone())).collect();
                if friends.is_empty() {
                    return Err("Nobody to come over. Make some first: friends <n>.".into());
                }
                let all: Vec<&(String, String)> = friends.iter().collect();
                let (_, from) = one_of(first, &all, |(name, _)| name.clone(), "friend")?;
                let mut left = Left { shells: 5, sardines: 0 };
                let (mut kind, mut days, mut treat) = (Kind::Sent, 0, None);
                for word in words {
                    match word {
                        "shells" => {}
                        "sardine" => left = Left { shells: 0, sardines: 1 },
                        "footprints" => left = Left::default(),
                        "wander" => kind = Kind::Wander,
                        "with-sardine" => treat = Some(Treat::Sardine),
                        "with-salmon" => treat = Some(Treat::Salmon),
                        n => days = u64::from(number(Some(n), MOST_DAYS)?),
                    }
                }
                let id = format!("v{}", banada_core::identity::new_install_id());
                let made = super::now_secs().saturating_sub(days * 86_400);
                self.friends.test_visit(Visit { id: id.chars().take(40).collect(), from: from.clone(), kind, left, treat, made });
                self.test_state()
            }
            // The player's buddy is back from a friend's, or the friend waved.
            "back" => {
                self.need_buddy()?;
                let friends: Vec<(String, String)> = self.friends.others().iter().map(|f| (f.card.name.clone(), f.key.clone())).collect();
                if friends.is_empty() {
                    return Err("Nobody to come back from. Make some first: friends <n>.".into());
                }
                let all: Vec<&(String, String)> = friends.iter().collect();
                let (_, host) = one_of(first, &all, |(name, _)| name.clone(), "friend")?;
                let waved = words.next() == Some("waved");
                let id: String = format!("h{}", banada_core::identity::new_install_id()).chars().take(40).collect();
                self.friends.test_back(Back { id, host: host.clone(), kind: Kind::Sent, waved, made: super::now_secs() });
                self.test_state()
            }
            // The owner's buddy wipe, as the lineup would bring it.
            "wipe" => {
                self.need_buddy()?;
                let number = self.settings.get().buddy_wipe + 1;
                let everything = if first == Some("everything") { number } else { 0 };
                let wipe = banada_core::buddy::Wipe { number, at: u64::MAX, everything };
                self.wipe_buddy(&wipe, &egui::Context::default());
                self.test_state()
            }
            "visit-answer" => {
                let (_, sent) = one_of(first, &ANSWERS, |(word, _)| word.to_owned(), "answer")?;
                self.friends.test_answer(sent);
                self.test_state()
            }
            // A first winter with something on every card: put into the buddy's
            // and the igloo's saves, from where the year's count copies it as
            // usual. The friends of the lineup were in today.
            "hands" => {
                self.need_buddy()?;
                let states = crate::services::hands::fake::STATES.iter().copied().chain(["picked", "signed-out", "live"]).collect::<Vec<_>>();
                let state = one_of(first, &states, str::to_owned, "state")?;
                self.games.test_hands(state, &mut self.settings, &mut self.friends);
                self.go(Page::Igloo21);
                self.test_state()
            }
            "table" => {
                self.need_buddy()?;
                let states = crate::services::table::fake::STATES.iter().copied().chain(["live"]).collect::<Vec<_>>();
                let state = one_of(first, &states, str::to_owned, "state")?;
                self.games.test_table(state, &mut self.settings, &mut self.friends);
                // So that Home says who sits there.
                self.friends.test_at_table(!matches!(state, "empty" | "off" | "live"));
                self.go(Page::Igloo21);
                self.test_state()
            }
            "night" => {
                self.need_buddy()?;
                let states = ["none", "planned", "doors", "playing", "off"];
                let state = one_of(first, &states, str::to_owned, "state")?;
                self.games.test_night(state, self.friends.others());
                self.go(Page::GameNight);
                self.test_state()
            }
            // Friends waiting at open tables, and a site that takes buy-ins.
            "waiting" => {
                self.need_buddy()?;
                if !self.games.test_waiting(self.friends.others()) {
                    return Err("Nobody to wait. Make some first: friends <n>.".into());
                }
                self.go(Page::GameNight);
                self.test_state()
            }
            "board" => {
                use banada_core::gamenight_result::NightGame as G;
                self.need_buddy()?;
                let games = ["walrus", "icefall", "under-the-ice", "whiteout", "cold-bluff", "snow-doodle"];
                let name = one_of(first, &games, str::to_owned, "game")?;
                let game = [G::Board, G::FourInARow, G::Fleet, G::Cards, G::Dice, G::Draw][games.iter().position(|g| *g == name).unwrap_or(0)];
                // "board whiteout storm": a fixed position of it.
                if let Some(state) = words.next().filter(|_| game == G::Cards) {
                    use crate::shell::games::room::screens::{open_whiteout, WHITEOUT_STATES};
                    let state = one_of(Some(state), &WHITEOUT_STATES, |s| s.to_string(), "state")?;
                    if !open_whiteout(&mut self.games.room, state, self.friends.others()) {
                        return Err(format!("Couldn't set up {name} {state}."));
                    }
                } else if !self.games.test_board(game, &self.settings, self.friends.others()) {
                    return Err(format!("Couldn't set up {name}."));
                }
                self.go(Page::GameNight);
                self.test_state()
            }
            "chess" => {
                self.need_buddy()?;
                let state = one_of(first, &crate::shell::games::chess_screen::TEST_STATES, |s| s.to_string(), "state")?;
                if !crate::shell::games::chess_screen::test_open(&mut self.games.room, state, self.friends.others()) {
                    return Err(format!("Couldn't set up chess {state}."));
                }
                self.go(Page::GameNight);
                self.test_state()
            }
            "holdem" => {
                self.need_buddy()?;
                let states = crate::services::holdem::fake::STATES.iter().copied().chain(["live"]).collect::<Vec<_>>();
                let state = one_of(first, &states, str::to_owned, "state")?;
                self.games.test_holdem_friends(state, &mut self.settings, &mut self.friends);
                // So that Home says who sits there, and shows the tusk.
                self.friends.test_at_holdem(!matches!(state, "empty" | "off" | "live"));
                self.go(Page::Holdem);
                self.test_state()
            }
            "poker" => {
                self.need_buddy()?;
                let state = one_of(first, &crate::shell::games::Games::HOLDEM_STATES, |s| s.to_string(), "state")?;
                // "lesson 3": its third step.
                let step = words.next().filter(|_| state == "lesson");
                let step = step.map(|w| number(Some(w), 5u8)).transpose()?;
                let state = step.map_or_else(|| state.to_owned(), |n| format!("{state}{n}"));
                self.games.test_holdem(&state, &mut self.settings, &mut self.friends);
                self.go(Page::Holdem);
                self.test_state()
            }
            // The crown of the hands of the day on the player and a friend.
            "solo" => {
                self.need_buddy()?;
                let words = ["hand", "lost", "pushed", "bust", "blackjack", "split", "both", "four", "six", "crowd", "insurance", "even", "surrendered", "sides", "beside", "pair", "places", "places-over", "bets", "reshuffle", "win-good", "win-big", "win-huge", "win-flip", "win-blackjack", "win-side", "win-rare", "win-cold"];
                let word = one_of(first, &words, str::to_owned, "state")?;
                self.games.test_solo(word, &mut self.settings, &mut self.friends);
                self.go(Page::Igloo21);
                self.test_state()
            }
            "rare" => {
                self.need_buddy()?;
                let how = one_of(first, &["none", "some", "all"], str::to_owned, "book")?;
                self.games.test_rare(how);
                self.test_state()
            }
            "book" => {
                self.need_buddy()?;
                self.games.test_book();
                self.go(Page::Igloo21);
                self.test_state()
            }
            // A chip set, had and in use; `plain` for the ordinary one.
            "chips" => {
                self.need_buddy()?;
                let set = first.and_then(banada_ui::chip_sets::ChipSet::from_word);
                self.games.igloo.update(|s| {
                    s.chip_sets.extend(set);
                    s.chip_set = set;
                });
                self.test_state()
            }
            // A card deck in use; `plain` for the ordinary one.
            "deck" => {
                self.need_buddy()?;
                let deck = first.and_then(banada_ui::decks::Deck::from_word);
                self.games.igloo.update(|s| s.deck = deck);
                self.test_state()
            }
            // A prestige camo on the `cards`, the `chips`, or both; a word
            // that is none takes it off. One `level` hasn't opened stays off.
            "camo" => {
                self.need_buddy()?;
                let camo = first.and_then(banada_ui::camos::Camo::from_word);
                let on = words.next();
                self.games.igloo.update(|s| {
                    if on != Some("chips") {
                        crate::games::camos::wear_cards(s, camo);
                    }
                    if on != Some("cards") {
                        crate::games::camos::wear_chips(s, camo);
                    }
                });
                self.test_state()
            }
            // What rides (0 to 3 top bets), the run (0 to 3), and `beat`; no
            // numbers: as the table says.
            "aura" => {
                let level = first.map(|w| number(Some(w), 3usize)).transpose()?;
                let run = words.next().map(|w| number(Some(w), 3usize)).transpose()?;
                let beat = words.next() == Some("beat");
                *crate::shell::games::AURA.lock().unwrap_or_else(|e| e.into_inner()) = level.map(|m| (m.min(3), run.unwrap_or(0).min(3), beat));
                self.test_state()
            }
            "unit" => {
                let unit = number(first, Shells::PURSE)?;
                self.need_buddy()?;
                *crate::games::economy::TEST_UNIT.lock().unwrap_or_else(|e| e.into_inner()) = Some(unit);
                self.games.igloo.update(|i| i.table_unit = unit);
                self.test_state()
            }
            // The player card, over Home: your own (`names` or `met` for its
            // other sides) or the nth friend's.
            "card" => {
                self.need_buddy()?;
                self.go(Page::Home);
                let key = match first {
                    None | Some("own" | "names" | "met") => String::new(),
                    n => {
                        let n = number(n, MOST_FRIENDS)?;
                        self.friends.others().get(n.saturating_sub(1)).ok_or("No such friend. `friends <n>` makes some up.")?.key.clone()
                    }
                };
                buddy::test_card(ctx, &key, first.unwrap_or_default(), &self.settings.get().buddy.name);
                self.test_state()
            }
            // `level <n> [prestige]`: how far you are.
            "level" => {
                let level = number(first, 50u32)?;
                let prestige = words.next().map(|w| number(Some(w), crate::games::levels::PRESTIGES)).transpose()?.unwrap_or(0);
                self.need_buddy()?;
                self.games.igloo.update(|i| (i.rank.level, i.rank.prestige) = (level.max(1), prestige));
                self.test_state()
            }
            // So many of each helper in the village: shells that come in.
            "crew" => {
                let n = number(first, 500u32)?;
                self.need_buddy()?;
                self.games.igloo.update(|i| i.bricks.crew = [n; 6]);
                self.test_state()
            }
            "crown" => {
                self.need_buddy()?;
                self.friends.test_crown(first != Some("off"));
                self.test_state()
            }
            "jam" => {
                self.need_buddy()?;
                let link = "https://open.spotify.com/socialsession/uiTest";
                match first {
                    // Pasted as if the Share Jam button had been pressed.
                    Some("host") => {
                        self.jam.ask(std::time::Instant::now());
                        self.jam.pasted(link, std::time::Instant::now());
                    }
                    Some("friend") => self.friends.test_jam(banada_core::jam::JamLink::parse(link))?,
                    Some("off") => {
                        self.jam.stop();
                        self.friends.test_jam(None)?;
                    }
                    _ => return Err("jam <host|friend|off>, after friends <n>".into()),
                }
                self.test_state()
            }
            "winter" => {
                self.need_buddy()?;
                self.wrapped.shown = true;
                self.settings.update(|s| {
                    let save = &mut s.buddy;
                    (save.days, save.since, save.played, save.best) = (3, "2026-12-19".to_owned(), 860, 620);
                    save.memories.pets = 37;
                    save.memories.packs = [("Banada SMP".to_owned(), 600), ("Sky Camp".to_owned(), 260)].into();
                });
                self.games.igloo.update(|i| {
                    for night in 0..2 {
                        i.night_mut(night).cleared = true;
                    }
                });
                let day = local_date();
                let notes: Vec<year::Note> = self
                    .friends
                    .others()
                    .iter()
                    .filter(|f| !f.owner.is_empty())
                    .map(|f| year::Note { day: day.clone(), event: year::Event::Together { key: f.key.clone(), name: f.owner.clone() } })
                    .collect();
                self.year.set_who(&year::who(self.settings.get()));
                self.year.record(&notes);
                self.test_state()
            }
            "decor" | "village" => {
                self.need_buddy()?;
                self.test_village(what, first, &mut words)?;
                self.test_state()
            }
            "scenery" => {
                let scenery = first.and_then(banada_core::village::Scenery::of_word).ok_or("Want: scenery sunset|mountains|waterfall.")?;
                self.games.igloo.update(|s| s.village.scenery = scenery);
                self.test_state()
            }
            // Snow Market things, owned and set out: `all`, `none`, or by name.
            "items" => {
                self.need_buddy()?;
                let items = match first {
                    Some("all") => banada_ui::Item::ALL.to_vec(),
                    Some("none") => Vec::new(),
                    _ => first
                        .into_iter()
                        .chain(words)
                        .map(|w| serde_json::from_value(json!(w)).map_err(|_| format!("Want: items <all|none|names as snow_drops>, not {w}.")))
                        .collect::<Result<_, _>>()?,
                };
                self.games.igloo.update(|i| (i.owned, i.out) = (items.clone(), items));
                self.test_state()
            }
            // What the crew made while the player was away, for Home's line.
            "haul" => {
                self.need_buddy()?;
                let made = first.and_then(|n| n.parse().ok()).ok_or("Want: haul <shells>.")?;
                self.games.test_haul(made);
                self.test_state()
            }
            "village-answer" => {
                self.need_buddy()?;
                self.test_village_answer(first.unwrap_or_default())?;
                self.test_state()
            }
            "village-use" => {
                self.need_buddy()?;
                self.test_village_use(first, words.next())?;
                self.test_state()
            }
            "state" => self.test_state(),
            _ => Err("Commands: pages, page <id>, buddy <species> <stage> [hat], shells <n>, treats <n>, friends <n>, skip-days <n>, points <n>, story <chapters>, month <yyyy-mm>, sharing, as-new, visit <friend> [shells|sardine|footprints] [wander] [with-sardine|with-salmon] [days ago], back <friend> [waved], visit-answer <word>, hands <state>, table <state>, rare <none|some|all>, chips <plain|a set>, book, chess <state>, crown [off], trophies, winter, decor <key|all|none>, items <all|none|names>, haul <shells>, village built|empty|pot <project> <n>, village-use <once> [friend], village-answer <ok|already|no|full|old|off|unsure>, sign <state>, account <off|needed|waiting|in>, reveal [back], useful [off], state.".into()),
        }
    }

    /// Made-up wins and crowns, keepsakes, and a while of playing, fishing
    /// and sliding behind it.
    fn test_trophies(&mut self) {
        self.test_talk(&["night_crown", "tusk", "fourinarow", "fourinarow_gold", "board", "fourinarow_silver", "chess_bronze", "dice_bronze", "every_friend"]);
        self.settings.update(|s| {
            let save = &mut s.buddy;
            (save.days, save.played, save.best, save.fish, save.brought) = (41, 15_600, 1_840, 212, 9);
            save.feats = vec![Feat::Unpacked, Feat::IceLegs, Feat::Marathon, Feat::GoneFishing, Feat::Regular];
            save.hats = vec![Hat::Toque, Hat::Goggles];
        });
        let friends: Vec<String> = self.friends.others().iter().map(|f| f.owner.clone()).take(4).collect();
        self.games.igloo.update(|i| {
            (i.hosted, i.visited) = (friends.clone(), friends.iter().take(1).cloned().collect());
            let globe = |night, landmarks, friends| Globe { night, day: 20, landmarks, friends };
            i.bricks.globes = vec![globe(1, 14, Vec::new()), globe(2, 9, friends.iter().take(2).cloned().collect())];
            i.bricks.book_closed = Some("2026-12-01".into());
            i.village.keepsakes = Goal::ALL.iter().copied().take(2).collect();
        });
    }

    fn pretend_account(&mut self, approved: bool) {
        let me = banada_core::account::Me {
            key: "preview".into(),
            name: "Sammy".into(),
            avatar: None,
            approved,
            buddy: banada_core::buddy::Buddy::of("preview"),
            pick_key: banada_core::buddy::pick_key("preview"),
            suggested_name: String::new(),
            keep: None,
            minecraft: None,
        };
        self.settings.update(|s| (s.sign_in_ready, s.account, s.buddy_of) = (true, Some(me), "preview".into()));
    }

    fn test_state(&self) -> Result<Value, String> {
        let settings = self.settings.get();
        let igloo = self.games.igloo.get();
        let buddy = buddy::has_buddy(settings).then(|| {
            let dressed = buddy::of(settings);
            json!({
                "name": settings.buddy.name,
                "species": dressed.buddy.species.word(),
                "stage": dressed.stage.label().to_lowercase(),
                "hat": dressed.hat.map(Hat::word),
            })
        });
        let notes: Vec<Value> = self
            .notes
            .newest_first()
            .map(|n| json!({ "title": n.title, "body": n.body, "level": format!("{:?}", n.level), "read": n.read }))
            .collect();
        Ok(json!({
            "page": self.page_id(self.page),
            "first_meeting": self.covered(),
            "sharing_choices": !cut(Cut::SharingPage) && !optins::unseen(settings).is_empty(),
            "simple": super::simple::simple(settings),
            "buddy": buddy,
            "shells": igloo.shells,
            "treats": { "sardine": igloo.sardines, "salmon": igloo.salmon, "jelly": igloo.jellies },
            "days": settings.buddy.days,
            "friends": self.friends.others().len(),
            "guestbook": igloo.guestbook.len(),
            "visitor": igloo.guests.first().map(|g| g.card.name.clone()),
            "notifications": notes,
        }))
    }
}
