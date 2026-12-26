//! The pages of the buddy's games: the Pantry, the Snow Market, Igloo 21 and
//! Polar Pulse. Their rules are in `crate::games`; here is what is on screen
//! and what they share: the purse at the top, and the menu under it that the
//! buddy's own page has too.

mod bricks;
mod cards;
pub use cards::practice::Practice;
pub(in crate::shell) mod chess_screen;
mod daily;
mod fair;
mod friends_table;
mod full_table;
pub(in crate::shell) use full_table::keys;
pub(in crate::shell) use full_table::keys::{Key, Lit};
#[cfg(all(debug_assertions, feature = "ui-testing"))]
pub(super) use full_table::AURA;
mod holdem;
pub(in crate::shell) mod levels;
mod market;
mod stall;
pub(in crate::shell) mod tabletop;
mod pantry;
mod plinko;
mod pictures;
mod pulse;
mod pulse_view;
mod purse;
pub mod room;
mod rules_sheet;
mod row;

use crate::shell::presence::Scene;
use banada_ui::tip::Tip as _;
use banada_core::shells::Shells;
use std::time::Duration;

use banada_ui::camos::Camo;
use banada_ui::decks::{Deck, Look};
use banada_ui::format::thousands;
use banada_core::buddy::{Card, Friend, NightBest, Stage};
use banada_ui::{
    self as kit,
    buddy::{self as art, same_spot, Dressed, Hat},
    igloo_art::{self, Food},
    fit::Fit,
    mono, mono_bold, space, sprite, sticker::Sticker, text, text_strong, Item,
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Painter, Pos2, Rect, Response, RichText, Sense, Stroke, Vec2};

use super::{buddy, buddy::{shelved_page, Opened}, page_frame, Nav, Page};
use crate::{
    games::{
        bricks::Landmark,
        camos,
        economy::{self, Treat},
        finishes::{self, Thing},
        save::{Igloo, IglooSave, Loaded},
    },
    services::{
        notify::{Level, Notifications},
        settings::{Settings, SettingsStore},
    },
};

/// A save that failed is tried again after this.
const SAVE_AGAIN: Duration = Duration::from_secs(5);

pub struct Games {
    pub igloo: Igloo,
    /// It was fed since Banada started.
    pub happy: bool,
    pantry: pantry::Pantry,
    market: market::Market,
    cards: cards::Cards,
    pulse: pulse::Pulse,
    bricks: bricks::Bricks,
    pub(super) plinko: plinko::Plinko,
    holdem: holdem::Holdem,
    levels: levels::Levels,
    fair: fair::Fair,
    /// The village's use-once things (`App::poll` moves it along).
    pub village: crate::services::village::Village,
    /// The owner's own Snow Market things (`App::poll` fetches them).
    pub stall: crate::services::stall::Stall,
    /// The player's crown, for the friends' table.
    crown: bool,
    /// The games at the shared table.
    pub room: room::GameRoom,
}

/// How a friend's cards look: their own deck, or the plain cards (`mine`
/// still says whether the bought backs are on them).
fn their_look(card: &Card, mine: Look) -> Look {
    let deck = card.deck.as_deref().and_then(Deck::from_word);
    let camo = card.camo.as_deref().and_then(Camo::from_word);
    let court = (deck == Some(Deck::BuddyCourt)).then(|| Dressed::from_card(card));
    match deck {
        Some(_) => Look { deck, camo, aurora: false, court, chips: mine.chips },
        None => Look { deck: None, camo, ..mine },
    }
}

/// What a page may use.
struct Desk<'a> {
    igloo: &'a mut Igloo,
    settings: &'a mut SettingsStore,
    notes: &'a mut Notifications,
    /// Windows wants things to move.
    moves: bool,
    village: &'a mut crate::services::village::Village,
}

impl Desk<'_> {
    fn dressed(&self) -> Dressed {
        buddy::of(self.settings.get())
    }

    fn name(&self) -> String {
        self.settings.get().buddy.name.clone()
    }

    /// How their playing cards look: the deck in use and the bought backs.
    fn card_look(&self) -> Look {
        let save = self.igloo.get();
        let court = (save.deck == Some(Deck::BuddyCourt)).then(|| self.dressed());
        Look { deck: save.deck, camo: camos::cards(save), aurora: save.uses(Item::CardBacks), court, chips: save.chip_set }
    }
}

impl Games {
    /// The frame around the buddy's name on its sign: the one looked at in the
    /// Snow Market (`here`: that page is open), or the one that is out.
    pub fn name_tag(&self, here: Page) -> Option<Item> {
        self.market.frame_looked_at().filter(|_| here == Page::SnowMarket).or_else(|| self.igloo.get().frame())
    }

    /// The Snow Market opens at its Village tab next.
    pub fn show_village(&mut self) {
        self.market.show_village();
    }

    pub fn new(data_dir: Option<std::path::PathBuf>, settings: &mut SettingsStore) -> Self {
        let pulse = pulse::Pulse::with_data(data_dir.as_deref());
        let room = room::GameRoom::new(data_dir.clone());
        let stall = crate::services::stall::Stall::with_data(data_dir.as_deref());
        let igloo = Igloo::open(data_dir, &settings.get().install_id);
        // The settings came from another PC, or the igloo's file is gone (not
        // one that just couldn't be read this time).
        if *igloo.loaded() != Loaded::CouldNotRead && settings.get().buddy.wear.is_some_and(|w| !igloo.get().owned.contains(&w)) {
            settings.update(|s| s.buddy.wear = None);
        }
        Games { igloo, happy: false, pantry: Default::default(), market: Default::default(), cards: Default::default(), pulse, bricks: Default::default(), plinko: Default::default(), holdem: Default::default(), levels: Default::default(), fair: Default::default(), village: Default::default(), stall, crown: false, room }
    }

    /// The owner's buddy wipe (`Igloo::wipe`): the pages start afresh too.
    pub fn wipe(&mut self, everything: bool) {
        self.igloo.wipe(everything);
        self.happy = false;
        self.pantry = Default::default();
        self.market = Default::default();
        self.cards = Default::default();
        self.pulse.fresh();
        self.bricks = Default::default();
        self.holdem = Default::default();
    }

    /// Banada went to the tray: Brick by Brick's crew is on its own, and
    /// the seat at the friends' table plays itself.
    pub fn hidden(&mut self) {
        self.bricks.hidden();
        self.cards.table.left();
        self.holdem.hidden();
    }

    /// The friends' table is on screen.
    pub fn at_friends_table(&self) -> bool {
        self.cards.table.on_screen()
    }

    /// Every frame, on any page and in the tray: what the friends' table has
    /// to say about the shells held there. `crown`: the player wears it. True:
    /// someone sits there whom `friends` doesn't have yet.
    pub fn poll_table(&mut self, ctx: &egui::Context, friends: &[Friend], crown: bool, notes: &mut Notifications) -> bool {
        self.crown = crown;
        self.cards.table.poll(ctx, &mut self.igloo, notes);
        self.cards.table.stranger(friends)
    }

    /// A hand is being played at Igloo 21 or Hold'em.
    pub fn hand_running(&self) -> bool {
        self.igloo.get().table.playing() || self.holdem.mid_hand(self.igloo.get())
    }

    /// Hold'em's friends' table is on screen.
    pub fn at_holdem_table(&self) -> bool {
        self.holdem.at_friends_table()
    }

    /// The same as `poll_table`, for Igloo Hold'em's table.
    pub fn poll_holdem(&mut self, ctx: &egui::Context, friends: &[Friend], notes: &mut Notifications) -> bool {
        self.holdem.poll(ctx, friends, &mut self.igloo, notes)
    }

    #[cfg(feature = "ui-testing")]
    pub fn test_haul(&mut self, made: u64) {
        self.bricks.test_haul(made.into());
    }

    #[cfg(feature = "ui-testing")]
    pub fn test_night(&mut self, state: &str, friends: &[Friend]) {
        self.room.test_night(state, friends);
    }

    #[cfg(feature = "ui-testing")]
    pub fn test_waiting(&mut self, friends: &[Friend]) -> bool {
        self.room.test_waiting(&mut self.igloo, friends)
    }

    #[cfg(feature = "ui-testing")]
    pub fn test_board(&mut self, game: banada_core::gamenight_result::NightGame, settings: &SettingsStore, friends: &[Friend]) -> bool {
        self.room.test_board(game, settings, friends)
    }

    /// The game room and Game Night, on every page. Returns what to pop up.
    pub fn poll_room(&mut self, ctx: &egui::Context, signed_in: bool, friends: &[Friend], notes: &mut Notifications) -> Vec<room::News> {
        self.igloo.save_again(SAVE_AGAIN);
        if let Some(left) = self.igloo.write_due() {
            ctx.request_repaint_after(left);
        }
        self.room.poll(ctx, signed_in, &mut self.igloo, friends, notes)
    }

    /// Every frame: the day's shells, what growing up brings, and Brick by
    /// Brick's crew. `counting`: the purse is on show. Only once the player has met the buddy. Returns when the
    /// crew wants to be looked at again.
    pub fn poll(&mut self, settings: &Settings, friends: &[Friend], counting: bool, notes: &mut Notifications) -> Option<Duration> {
        let save = &settings.buddy;
        if save.name.is_empty() {
            return None;
        }
        let mut sardine = false;
        // Not before today was counted.
        if save.days > 0 && (self.igloo.get().day != save.days || !self.igloo.get().today.opened) {
            sardine = self.igloo.update(|i| {
                economy::opened(i, save.days);
                let hut = i.bricks.has(Landmark::Hut);
                economy::hut_sardine(i, hut)
            });
        }
        let again = (save.days > 0).then(|| self.bricks.poll(&mut self.igloo, friends, sardine, counting, notes));
        let stage = buddy::of(settings).stage;
        if stage > Stage::Hatchling && self.igloo.get().stages_paid < stage as u32 {
            let shells = self.igloo.update(|i| economy::grew_up(i, stage));
            notes.push(
                Level::Success,
                format!("{} has a present for growing up", save.name),
                format!("{} shells and an aurora jelly, for the Pantry and the Snow Market.", shells.words()),
            );
        }
        if self.igloo.save_failed() {
            notes.push(
                Level::Error,
                "Couldn't save the igloo",
                "Shells and treats from now on will be gone when Banada closes. Is the disk full?",
            );
        }
        again
    }

    /// Where the player is on `page`, for Discord. A game that is held back
    /// is never named.
    pub(super) fn discord_scene(&self, page: Page) -> Scene {
        match page {
            Page::Igloo21 => self.cards.scene(),
            Page::Holdem => self.holdem.scene(),
            Page::Bricks => {
                let bricks = &self.igloo.get().bricks;
                Scene::Bricks { winter: bricks.night.max(1), laid: bricks.laid }
            }
            Page::GameNight => self.room.pot_round().map_or(Scene::App, |(round, rounds)| Scene::Pot { round, rounds }),
            _ => Scene::App,
        }
    }

    /// Brick by Brick's haul that hasn't been looked at.
    pub fn haul(&self) -> Option<crate::games::bricks::Haul> {
        self.bricks.haul(self.igloo.get())
    }

    pub fn collect_haul(&mut self) {
        self.bricks.collect();
    }

    /// Igloo 21 as it is played alone with the Walrus, for his tour.
    pub fn solo_table(&mut self) {
        self.cards.solo();
    }

    /// The tour's rigged practice hand (`cards::practice`): laid out, where
    /// it stands, and cleared away.
    pub fn practise(&mut self) {
        self.cards.practise();
    }

    pub fn practising(&self) -> Option<Practice> {
        self.cards.practising()
    }

    pub fn practised(&mut self) {
        self.cards.practised();
    }

    /// Home's line about the hands of the day.
    pub fn hands_line(&mut self, ctx: &egui::Context, settings: &Settings, friends: &[Friend]) -> Option<(String, &'static str)> {
        self.cards.hands_line(ctx, settings, friends)
    }

    /// Home's way in: Igloo 21 opens at the hands of the day.
    pub fn open_hands(&mut self) {
        self.cards.hands_of_the_day();
    }

    /// The player went to another page.
    pub fn left(&mut self, page: Page) {
        match page {
            Page::PolarPulse => self.pulse.left(&mut self.igloo),
            Page::Pantry => self.pantry = Default::default(),
            Page::SnowMarket => {
                self.market.left();
                self.village.read();
            }
            Page::Igloo21 => self.cards.left(),
            Page::Bricks => self.bricks.left(),
            Page::Plinko => self.plinko.left(&mut self.igloo),
            Page::Holdem => self.holdem.left(),
            Page::Levels => self.levels.left(),
            // A running simulation stops with it.
            Page::Fair => self.fair = Default::default(),
            Page::GameNight => {
                self.room.left();
                self.room.side.close();
            }
            _ => {}
        }
    }

    /// "That's me for tonight", over whatever page you went to from Igloo 21.
    pub fn night_slip(&mut self, ctx: &egui::Context, page: Page) {
        if page != Page::Igloo21 && self.cards.slip.as_mut().is_some_and(|slip| !slip.show(ctx)) {
            self.cards.slip = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, page: Page, ui: &mut egui::Ui, settings: &mut SettingsStore, friends: &[Friend], rides: &[NightBest], notes: &mut Notifications, moves: bool) -> Option<Nav> {
        let stall = self.stall.shelf();
        let plinko = self.room.plinko_open();
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(PLINKO_OPEN), plinko));
        banada_ui::camos::set_chips(ui.ctx(), camos::chips(self.igloo.get()));
        self.fair.plinko = plinko;
        let mut desk = Desk { igloo: &mut self.igloo, settings, notes, moves, village: &mut self.village };
        // Whether he asks about insurance, for whichever table is on the page.
        let kept = desk.settings.get();
        full_table::insure::set(ui.ctx(), full_table::insure::Insure { skip: kept.skip_insurance, noes: kept.insurance_noes });
        let nav = match page {
            Page::Pantry => {
                let (nav, fed) = self.pantry.show(ui, &mut desk);
                self.happy |= fed;
                nav
            }
            Page::SnowMarket => self.market.show(ui, &mut desk, &stall),
            Page::Igloo21 => self.cards.show(ui, &mut desk, friends, self.crown),
            Page::Bricks => self.bricks.show(ui, &mut desk, friends),
            Page::Plinko => self.plinko.show(ui, &mut desk),
            Page::Holdem => {
                let nav = self.holdem.show(ui, &mut desk, friends);
                if matches!(nav, Some(Nav::Go(Page::Fair))) {
                    self.fair.about_holdem();
                }
                nav
            }
            Page::Levels => self.levels.show(ui, &mut desk),
            Page::GameNight => {
                // Igloo 21's row says the same of the hands of the day as Home does.
                let today = self.cards.hands_line(ui.ctx(), desk.settings.get(), friends).map(|line| line.0);
                let today = today.filter(|_| !crate::shell::playtest::guest(ui.ctx()));
                self.room.today(today);
                self.room.show(ui, &mut desk, friends)
            }
            // The counters and the proofs to read, and nothing else of the igloo.
            Page::Fair => self.fair.show(ui, desk.settings.get(), desk.igloo.get(), desk.moves),
            _ => self.pulse.show(ui, &mut desk, friends, rides),
        };
        let now = full_table::insure::get(ui.ctx());
        let kept = desk.settings.get();
        if (now.skip, now.noes) != (kept.skip_insurance, kept.insurance_noes) {
            desk.settings.update(|s| (s.skip_insurance, s.insurance_noes) = (now.skip, now.noes));
        }
        nav
    }

    /// The game on `page` has the whole window: no signpost beside it.
    pub fn whole_window(&self, page: Page) -> bool {
        matches!(page, Page::Igloo21 | Page::Holdem | Page::Bricks | Page::Plinko) || page == Page::GameNight && self.room.whole_table().is_some()
    }

    /// A pretend friend's rank, as the owner picked it.
    pub fn pretend_rank(&mut self, rank: crate::games::levels::Rank, envelope: Option<banada_core::ranks::Envelope>) {
        self.igloo.update(|s| (s.rank, s.envelope) = (rank, envelope));
    }

    /// Something a pretend friend was given to wear.
    pub fn pretend_owns(&mut self, item: banada_ui::Item) {
        self.igloo.update(|s| {
            if !s.owned.contains(&item) {
                s.owned.push(item);
            }
        });
    }

    /// UI testing: the month the Snow Market takes it to be.
    #[cfg(feature = "ui-testing")]
    pub fn pretend_month(&mut self, month: &str) -> bool {
        self.market.pretend(month)
    }

    /// Debug builds: words in `BANADA_BUDDY_PREVIEW` that set up a page for a
    /// picture. They change the data of the copy they run in. Returns the page
    /// to open, if a word asks for one.
    #[cfg(debug_assertions)]
    pub fn preview_from_env(&mut self, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) -> Option<Page> {
        let Ok(words) = std::env::var("BANADA_BUDDY_PREVIEW") else { return None };
        let words: Vec<&str> = words.split_whitespace().collect();
        // First, so that `everything` goes by the month asked for.
        for month in words.iter().filter_map(|w| w.strip_prefix("month-")) {
            self.market.pretend(month);
        }
        let slug = |i: &Item| i.label().to_lowercase().replace(' ', "-");
        for word in &words {
            match *word {
                // A visitor by the igloo, and a few lines in the guestbook.
                "guest" => self.igloo.update(|s| {
                    use banada_core::{buddy::Buddy, visit::{Left, Visit}};
                    (s.guests, s.guestbook, s.visits) = Default::default();
                    let card = Card { name: "Pixel".into(), buddy: Buddy::of("pixel"), days: 104, hat: Some("toque".into()), best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                    for (i, shells) in [0, 5].into_iter().enumerate() {
                        let visit = Visit { id: format!("v{i}"), from: format!("sam{i}"), left: Left { shells, sardines: 0 }, made: now - 90_000 * (1 - i as u64), ..Visit::default() };
                        crate::games::visits::apply(s, &visit, Some(("Sam", &card)));
                    }
                }),
                "rich" => self.igloo.update(|s| {
                    (s.shells, s.sardines, s.salmon, s.jellies, s.jar, s.fed) = (Shells::from(1285u32), 6, 2, 1, 27, 3);
                    s.week = settings.get().buddy.days.saturating_sub(1) / 7 + 1;
                    s.nights.clear();
                    for (i, best) in [100, 100, 61].into_iter().enumerate() {
                        let n = s.night_mut(i);
                        (n.best, n.attempts, n.cleared, n.aurora) = (best, 9 + 7 * i as u32, best == 100, i == 0);
                        n.pearls = [i == 0, i < 2, false];
                    }
                }),
                // With item words: bought and set out, to see them at Home.
                "lit" => {
                    for item in words.iter().filter_map(|w| Item::ALL.iter().find(|i| slug(i) == *w)) {
                        self.igloo.update(|s| {
                            if !s.owned.contains(item) {
                                s.owned.push(*item);
                            }
                            if !s.uses(*item) {
                                crate::games::market::toggle(s, *item);
                            }
                        });
                    }
                }
                "poor" => self.igloo.update(|s| (s.shells, s.sardines, s.salmon) = (Shells::from(10u32), 0, 0)),
                "everything" => {
                    let today = self.market.today();
                    self.igloo.update(|s| {
                        s.owned = Item::ALL.iter().copied().filter(|i| crate::games::market::released(*i, &today)).collect();
                        s.out.clear();
                        for item in s.owned.clone().into_iter().filter(|i| !i.is_worn()) {
                            crate::games::market::toggle(s, item);
                        }
                        s.floe = Some(banada_core::buddy::Glow::Mint);
                    });
                }
                _ => {
                    if let Some(item) = Item::ALL.iter().find(|i| slug(i) == *word) {
                        self.market.look_at(*item);
                        if item.is_worn() && words.contains(&"everything") {
                            put_on(settings, *item);
                        }
                    }
                }
            }
        }
        if words.iter().any(|w| crate::games::village::preview_word(w)) {
            self.igloo.update(|s| crate::games::village::preview(&words, &mut s.village));
        }
        if words.contains(&"crown") {
            friends.test_crown(true);
        }
        self.happy = words.contains(&"happy");
        // `deck-campfire` (a deck's word): had and in use, the market open at
        // Cards, and made-up friends with decks of their own.
        for deck in words.iter().filter_map(|w| w.strip_prefix("deck-").and_then(Deck::from_word)) {
            self.igloo.update(|s| {
                s.decks.push(deck);
                s.deck = Some(deck);
            });
            self.market.show_cards(deck);
            friends.make_up(5);
            friends.test_decks();
        }
        // `chips-campfire` (a set's word): had and in use, the market open at Chips.
        for set in words.iter().filter_map(|w| w.strip_prefix("chips-").and_then(banada_ui::chip_sets::ChipSet::from_word)) {
            self.igloo.update(|s| {
                s.chip_sets.push(set);
                s.chip_set = Some(set);
            });
            self.market.show_chips(set);
        }
        self.cards.preview(&words, &mut self.igloo, settings, friends);
        // `night`, `night-loose`: tonight's card from Igloo 21, over the page.
        if let Some(word) = words.iter().find(|w| matches!(**w, "night" | "night-loose")) {
            self.cards.slip = Some(cards::tonight::Slip::made_up(*word == "night-loose"));
        }
        self.pulse.preview(&words);
        let days = settings.get().buddy.days;
        let bricks = self.bricks.preview(&words, &mut self.igloo, days).then_some(Page::Bricks);
        // `solo`: the page of your own table, for `hand`, `bets` and the rest.
        let hands = words.iter().any(|w| *w == "solo" || w.starts_with("hands-") || w.starts_with("table-")).then_some(Page::Igloo21);
        let mut poker = None;
        for state in words.iter().filter_map(|w| w.strip_prefix("poker-")) {
            self.holdem.preview(state, &mut self.igloo, settings, friends);
            poker = Some(Page::Holdem);
        }
        for state in words.iter().filter_map(|w| w.strip_prefix("holdem-")) {
            self.holdem.preview_friends(state, &mut self.igloo, settings, friends);
            poker = Some(Page::Holdem);
        }
        let levels = self.levels.preview(&words, &mut self.igloo).then_some(Page::Levels);
        bricks.or(levels).or(hands).or(poker).or_else(|| words.contains(&"market").then_some(Page::SnowMarket))
    }

    /// UI testing: `do poker <state>` (`Holdem::preview`).
    #[cfg(feature = "ui-testing")]
    pub fn test_holdem(&mut self, state: &str, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.holdem.preview(state, &mut self.igloo, settings, friends);
    }

    /// The states `do poker` knows.
    #[cfg(feature = "ui-testing")]
    pub const HOLDEM_STATES: [&'static str; 12] = holdem::STATES;

    /// UI testing: `do holdem <state>` (`Holdem::preview_friends`).
    #[cfg(feature = "ui-testing")]
    pub fn test_holdem_friends(&mut self, state: &str, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.holdem.preview_friends(state, &mut self.igloo, settings, friends);
    }

    /// UI testing: `do table <state>` (`Cards::show_table`).
    #[cfg(feature = "ui-testing")]
    pub fn test_table(&mut self, state: &str, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.cards.show_table(state, &mut self.igloo, settings, friends);
    }

    /// UI testing: `do solo <word>`, a hand on Igloo 21's own table
    /// (`Cards::preview`).
    #[cfg(feature = "ui-testing")]
    pub fn test_solo(&mut self, word: &str, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.cards.test_solo();
        self.cards.preview(&[word], &mut self.igloo, settings, friends);
    }

    /// UI testing: `do rare <none|some|all>`, the little book filled so far
    /// (`some` as on the approved page).
    #[cfg(feature = "ui-testing")]
    pub fn test_rare(&mut self, how: &str) {
        use banada_core::rare::Rare;
        self.igloo.update(|s| {
            s.rare_hands.clear();
            let times: &[u32] = match how {
                "some" => &[4, 3, 2, 1],
                "all" => &[41, 30, 19, 14, 9, 7, 5, 4, 3, 2, 1, 1],
                _ => &[],
            };
            for (rare, times) in Rare::ALL.iter().zip(times) {
                s.rare_hands.insert(rare.word().to_owned(), *times);
            }
        });
    }

    /// UI testing: `do book` opens it over Igloo 21.
    #[cfg(feature = "ui-testing")]
    pub fn test_book(&mut self) {
        self.cards.test_book();
    }

    /// UI testing: `do hands <state>` (`Cards::show_hands`).
    #[cfg(feature = "ui-testing")]
    pub fn test_hands(&mut self, state: &str, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.cards.show_hands(state, settings, friends);
    }
}

// ----------------------------------------------------------- Getting dressed ---

/// Put a hat on, or take it off if it is on. What sits in the same place
/// comes off.
pub fn swap_hat(settings: &mut SettingsStore, hat: Hat) {
    settings.update(|s| {
        s.buddy.style(|b| {
            b.wearing = (b.wearing != Some(hat)).then_some(hat);
            if b.wearing.zip(b.wear).is_some_and(|(hat, item)| same_spot(hat, item)) {
                b.wear = None;
            }
        });
    });
}

/// Put on something bought. A hat in the same place comes off.
fn put_on(settings: &mut SettingsStore, item: Item) {
    settings.update(|s| {
        let b = &mut s.buddy;
        b.wear = Some(item);
        if b.wearing.is_some_and(|hat| same_spot(hat, item)) {
            b.style(|b| b.wearing = None);
        }
    });
}

// ------------------------------------------------------ What the pages share ---

/// What this buddy likes best: the same on every PC it is on.
fn favourite(settings: &Settings) -> Treat {
    let b = buddy::of(settings).buddy;
    economy::favourite(&[&b.species.taste(), b.glow.label(), b.accent.label(), b.temper.label()].join(" "))
}

fn food(treat: Treat) -> Food {
    match treat {
        Treat::Sardine => Food::Sardine,
        Treat::Salmon => Food::Salmon,
        Treat::Jelly => Food::Jelly,
    }
}

pub use market::trail;
pub use stall::{draw as draw_stall, fitted as fit_stall, on_hand as stall_on_hand, out_at_home as stall_at_home};

/// The pages the buddy's things are on. The menu has a tile for each after
/// the buddy itself, in this order, but for those in Mr. Walrus's game room
/// (`IN_THE_ROOM`) and Levels, which is on the buddy's own page. A game at the shared table is not a place: it
/// is a `Look` line with a picture in `room/screens.rs`, and nothing else.
pub const PLACES: [(Page, &str, &str); 10] = [
    (Page::GameNight, "Mr. Walrus's game room", "Games with the boys"),
    (Page::PolarPulse, "Polar Pulse", "A music run over the ice"),
    (Page::SnowRun, "Snow Run", "A slide for fish"),
    (Page::Bricks, "Brick by Brick", "A village that earns shells"),
    (Page::Levels, "Levels", "Show how far you've come"),
    (Page::Igloo21, "Igloo 21", "Cards with Mr. Walrus"),
    (Page::Holdem, "Igloo Hold'em", "Poker with your buddies"),
    (Page::Plinko, "Plinko", "Chips down the ice"),
    (Page::Pantry, "Pantry", "Treats and tricks"),
    (Page::SnowMarket, "Snow Market", "Things for shells"),
];

/// How tall every title row is, so that the menu under it stays where it is
/// from one place to the next.
const TITLE_HEIGHT: f32 = 72.0;
/// The same in a low window, where a table's buttons need the room.
const TITLE_HEIGHT_LOW: f32 = 60.0;

/// A place's small line and its name, with `right` at the far end.
pub fn title_row(ui: &mut egui::Ui, eyebrow: &str, title: &str, right: impl FnOnce(&mut egui::Ui)) {
    let top = ui.cursor().top();
    let (tall, lettering) = if ui.clip_rect().height() < 700.0 { (TITLE_HEIGHT_LOW, 30.0) } else { (TITLE_HEIGHT, 36.0) };
    kit::split_row(
        ui,
        |ui| {
            kit::eyebrow(ui, eyebrow);
            // A long name is written smaller, to stay clear of the purse.
            let wide = ui.painter().layout_no_wrap(title.to_owned(), kit::script(lettering), kit::pal::warm_white()).size().x + lettering * 0.2;
            kit::script_title(ui, title, (lettering * ui.available_width() / wide).min(lettering));
        },
        |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Max), right);
        },
    );
    let used = ui.cursor().top() - top;
    ui.add_space((tall - used).max(0.0));
}

/// The bar of places with the purse, and the page's title under it.
fn header(ui: &mut egui::Ui, here: Page, eyebrow: &str, title: &str, save: &IglooSave, who: &Who) -> Option<Nav> {
    header_with(ui, here, eyebrow, title, save, who, None)
}

/// The same, with what the purse just gained or lost beside it.
pub(in crate::shell) fn header_with(ui: &mut egui::Ui, here: Page, eyebrow: &str, title: &str, save: &IglooSave, who: &Who, change: Option<&(String, Color32)>) -> Option<Nav> {
    let nav = menu(ui, here, who, Some(&Purse { save, change }));
    // The game room's pages have the strip too, and their tables need the room.
    ui.add_space(space::S);
    if !IN_THE_ROOM.contains(&here) {
        ui.add_space(space::S);
    }
    title_row(ui, eyebrow, title, |_| {});
    nav
}

/// Who the menu is for.
pub(in crate::shell) struct Who {
    pub opened: Opened,
    pub name: String,
    pub dressed: Dressed,
}

impl Who {
    pub fn of(settings: &Settings) -> Who {
        Who { opened: Opened::of(&settings.buddy), name: settings.buddy.name.clone(), dressed: buddy::of(settings) }
    }
}

/// The colour a place has in the menu: each game its own, and the shops theirs.
fn place_color(page: Page) -> Color32 {
    match page {
        // The line colour, as it has always been lit; Plinko's ice blue too.
        Page::PolarPulse | Page::Plinko => kit::accent(),
        Page::Igloo21 => kit::pal::cards(),
        Page::SnowRun => kit::pal::run(),
        Page::Bricks => kit::pal::bricks(),
        Page::Holdem => kit::pal::holdem(),
        Page::Levels => kit::pal::violet(),
        Page::GameNight => kit::pal::cards(),
        Page::Pantry => kit::pal::amber(),
        Page::SnowMarket => kit::pal::mint(),
        _ => kit::accent(),
    }
}

/// Mr. Walrus's game room and the games with pages of their own inside it.
const IN_THE_ROOM: [Page; 6] = [Page::GameNight, Page::Igloo21, Page::Holdem, Page::Plinko, Page::PolarPulse, Page::SnowRun];

/// Set on the context by `Games::show`, for the room's strip: a game held
/// back has no tab.
const PLINKO_OPEN: &str = "plinko-open";

/// Set on the context when "All games" was pressed, for the game room to show
/// its list rather than the table it was at.
const ALL_GAMES: &str = "all-games";

/// The room's list next, rather than the table it was at.
pub(in crate::shell) fn to_all_games(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(ALL_GAMES), true));
}

/// The game room's button was pressed since the last time this was asked.
fn all_games_pressed(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique(ALL_GAMES))).is_some()
}

/// Narrower than this, in drawing units, and the bar is the low one.
const NARROW_BAR: f32 = 1000.0;

/// What stands at the right end of the bar of places.
pub(in crate::shell) struct Purse<'a> {
    pub save: &'a IglooSave,
    /// What has just been won or lost, in front of the purse.
    pub change: Option<&'a (String, Color32)>,
}

/// How tall the bar of places is on a page `width` units wide.
pub(in crate::shell) fn bar_height(width: f32) -> f32 {
    if width < NARROW_BAR { 60.0 } else { 72.0 }
}

/// The bar, and under it on a game in the game room a slim strip that goes to
/// the room's other games; the room itself lists them all. For a page laid
/// out by `ui`; a page on a sheet uses `top_bar`.
pub(in crate::shell) fn menu(ui: &mut egui::Ui, here: Page, who: &Who, purse: Option<&Purse>) -> Option<Nav> {
    let sheet = Fit::page(ui);
    let (fit, width) = (sheet.fit, sheet.size.x);
    let tall = fit.len(bar_height(width));
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    let mut nav = top_bar(ui, Fit::new(all.min, fit.k), width, here, who, purse);

    if IN_THE_ROOM.contains(&here) && here != Page::GameNight {
        ui.add_space(space::S);
        let games = [("All games", Page::GameNight), ("Igloo 21", Page::Igloo21), ("Igloo Hold'em", Page::Holdem), ("Plinko", Page::Plinko), ("Polar Pulse", Page::PolarPulse), ("Snow Run", Page::SnowRun)];
        let plinko = ui.ctx().data(|d| d.get_temp(egui::Id::unique(PLINKO_OPEN))).unwrap_or(false);
        let games: Vec<_> = games.into_iter().filter(|g| !shelved_page(g.1) && (plinko || g.1 != Page::Plinko)).collect();
        let items: Vec<_> = games.iter().map(|&(label, page)| {
            let hint = PLACES.iter().find(|(p, ..)| *p == page && page != Page::GameNight).map(|(_, _, about)| (*about).to_owned());
            kit::MenuItem { label, color: place_color(page), enabled: who.opened.has(page), hint }
        }).collect();
        let chosen = games.iter().position(|(_, p)| *p == here).unwrap_or(0);
        if let Some(i) = kit::menu(ui, &items, chosen, 0) {
            if games[i].1 == Page::GameNight {
                to_all_games(ui.ctx());
            }
            if games[i].1 != here {
                nav = Some(Nav::Go(games[i].1));
            }
        }
    }
    nav
}

/// One place in the bar, measured.
struct Spot<'a> {
    page: Page,
    name: &'a str,
    /// What is written beside its picture: every place has its name.
    words: std::sync::Arc<egui::Galley>,
    picture: f32,
    pad: (f32, f32),
}

impl Spot<'_> {
    /// Its width in points.
    fn wide(&self, gap: f32) -> f32 {
        self.pad.0 + self.picture + gap + self.words.size().x + self.pad.1
    }
}

/// How roomy the places are written, in units. The bar takes the first that
/// leaves the purse its room: names never give way, spacing and pictures do.
#[derive(Clone, Copy)]
struct Roomy {
    text: f32,
    /// Between the letters of a name, as a share of their size.
    spacing: f32,
    /// Each side of a place, then of the chosen one.
    pad: [(f32, f32); 2],
    gap: f32,
    /// How tall the pictures are.
    picture: f32,
}

const ROOMS: [Roomy; 3] = [
    Roomy { text: 17.0, spacing: 0.12, pad: [(20.0, 28.0); 2], gap: 12.0, picture: 52.0 },
    Roomy { text: 16.0, spacing: 0.12, pad: [(11.0, 11.0), (16.0, 16.0)], gap: 9.0, picture: 42.0 },
    Roomy { text: 16.0, spacing: 0.06, pad: [(8.0, 13.0), (12.0, 12.0)], gap: 6.0, picture: 24.0 },
];

/// The height and width of a place's picture, in units.
fn picture_size(page: Page, tall: f32) -> (f32, f32) {
    let what = match page {
        Page::Bricks => Sticker::IconBricks,
        Page::Pantry => Sticker::IconPantry,
        Page::GameNight => Sticker::IconGames,
        _ => Sticker::IconMarket,
    };
    (tall, (what.size().x / what.size().y * tall).min(64.0))
}

/// Brick by Brick, Games and the two shops in one slim bar at the sheet's unit (0, 0), the
/// same on each of them, with the purse against the right edge of `width`
/// units: a click swaps what is under it. The buddy has a sign of its own on the
/// post; Games goes where the post's Games sign does, and is lit all through the
/// game room. Every place has its name in every window: beside a long purse
/// the places close up, and in the smallest the whole bar is drawn smaller. A place that isn't open yet is dim and says when it
/// opens under the pointer. Takes no room: it is `bar_height(width)` tall.
pub(in crate::shell) fn top_bar(ui: &mut egui::Ui, fit: Fit, width: f32, here: Page, who: &Who, purse: Option<&Purse>) -> Option<Nav> {
    let mut places: Vec<(Page, &str)> = PLACES.iter().map(|(page, name, _)| (*page, *name)).filter(|(page, _)| *page != Page::Levels && !IN_THE_ROOM.contains(page)).collect();
    let after_bricks = places.iter().position(|(page, _)| *page == Page::Bricks).map_or(0, |i| i + 1);
    places.insert(after_bricks, (Page::GameNight, "Games"));
    // A playtest's guest has the purse, and no places to go to from it.
    if crate::shell::playtest::guest(ui.ctx()) {
        places.clear();
    }
    let lit = |page: Page| page == here || (page == Page::GameNight && IN_THE_ROOM.contains(&here));
    let small = width < NARROW_BAR;
    let height = bar_height(width);
    let measure = |fit: Fit, room: Roomy| -> (f32, Vec<Spot>) {
        let spots: Vec<Spot> = places
            .iter()
            .map(|&(page, name)| {
                let font = fit.font(mono_bold, room.text);
                let words = ui.painter().layout_job(kit::spaced_job(&name.to_uppercase(), font, kit::pal::muted(), room.spacing));
                let pad = room.pad[usize::from(lit(page))];
                Spot { page, name, words, picture: fit.len(picture_size(page, room.picture).1), pad: (fit.len(pad.0), fit.len(pad.1)) }
            })
            .collect();
        let wide = spots.iter().map(|s: &Spot| s.wide(fit.len(room.gap))).sum::<f32>();
        // And the two ends.
        (wide + 2.0 * fit.len(1.5), spots)
    };
    // What the purse takes with its treats, and at the least without them.
    let sizes = purse_sizes(fit, small);
    let [whole, least] = purse.map_or([0.0; 2], |p| [purse::whole(ui, &sizes, p.save), purse::wants(ui, &sizes, p.save)].map(|w| w + fit.len(PURSE_GAP)));
    let all = fit.len(width);
    let fits = |beside: f32| ROOMS.into_iter().find(|&room| measure(fit, room).0 + beside <= all);
    let room = fits(whole).or_else(|| fits(least)).unwrap_or(ROOMS[ROOMS.len() - 1]);
    // Still too wide (a tiny window, a huge purse): smaller, but whole. The
    // purse writes its number smaller too, so it is owed less here.
    let squeeze = ((all - least * 0.8) / measure(fit, room).0).clamp(0.5, 1.0);
    let at = Fit::new(fit.origin, fit.k * squeeze);
    let (bar_wide, spots) = measure(at, room);
    let gap = at.len(room.gap);
    let border = at.len(1.5);
    let bar = Rect::from_min_size(fit.origin, vec2(bar_wide, fit.len(height)));
    if !spots.is_empty() {
        ui.painter().rect_stroke(bar, fit.len(18.0), Stroke::new(border.max(1.0), kit::look().line), egui::StrokeKind::Inside);
    }

    let mut nav = None;
    let mut x = bar.left() + border;
    for (i, spot) in spots.iter().enumerate() {
        let (page, name) = (spot.page, spot.name);
        let rect = Rect::from_min_max(pos2(x, bar.top() + border), pos2(x + spot.wide(gap), bar.bottom() - border));
        x = rect.right();
        let open = who.opened.has(page);
        let enabled = open && ui.is_enabled();
        let chosen = lit(page);
        let response = ui.interact(rect, ui.scope_id().with(("place", i)), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, chosen, name));
        let color = place_color(page);
        let hot = enabled && response.hovered();
        let alpha = if enabled { 1.0 } else { 0.35 };
        let painter = ui.painter();
        if chosen {
            let lit = rect.expand(border);
            fit.card(painter, lit, 16.0, 2.0, color, 0.9);
        } else if hot {
            painter.rect_filled(rect, fit.len(16.0), color.gamma_multiply(0.09));
        }
        let (tall, wide) = picture_size(page, room.picture);
        let art = Rect::from_min_size(pos2(rect.left() + spot.pad.0, rect.center().y - at.len(tall) / 2.0), vec2(at.len(wide), at.len(tall)));
        let art = art.shrink(press_give(ui, &response, enabled && ui.style().animation_time > 0.0) * fit.k);
        let painter = ui.painter();
        let tint = Color32::WHITE.gamma_multiply(alpha);
        match page {
            Page::Bricks => kit::sticker::paint_in(painter, kit::sticker::fitted(art, Sticker::IconBricks, 0.5), Sticker::IconBricks, sprite::Pose { alpha, ..Default::default() }),
            Page::Pantry => pictures::pantry(painter, art, tint),
            Page::GameNight => kit::sticker::paint_in(painter, kit::sticker::fitted(art, Sticker::IconGames, 0.5), Sticker::IconGames, sprite::Pose { alpha, ..Default::default() }),
            _ => pictures::market(painter, art, tint),
        }
        let ink = match () {
            _ if chosen => color,
            _ if hot => kit::pal::text(),
            _ => kit::pal::muted(),
        };
        let beside = pos2(rect.left() + spot.pad.0 + spot.picture + gap, rect.center().y - spot.words.size().y / 2.0);
        painter.galley_with_override_text_color(beside, spot.words.clone(), ink.gamma_multiply(alpha));
        let hint = if open {
            PLACES.iter().find(|(p, ..)| *p == page).map(|(_, _, about)| (*about).to_owned())
        } else {
            Some(Opened::when(page, &who.name))
        };
        let pressed = enabled && response.clicked();
        if enabled {
            response.clone().on_hover_cursor(CursorIcon::PointingHand);
        }
        if let Some(hint) = hint {
            response.tip(hint);
        }
        // Games leads back to the list from a table too, as the post's sign does.
        if pressed && (page != here || page == Page::GameNight) {
            if page == Page::GameNight {
                to_all_games(ui.ctx());
            }
            nav = Some(Nav::Go(page));
        }
    }
    if let Some(purse) = purse {
        let rect = Rect::from_min_max(pos2(bar.right() + fit.len(PURSE_GAP), fit.origin.y), fit.pos(width, height));
        let note = purse.change.map(|(words, color)| (words.as_str(), *color));
        purse::paint(ui, purse::Room::Row(rect), &purse_sizes(fit, small), purse.save, note);
    }
    nav
}

/// Between the last place and the purse, in units.
const PURSE_GAP: f32 = 24.0;

/// How the purse is written at the end of the bar.
fn purse_sizes(fit: Fit, small: bool) -> purse::Sizes {
    let (shell, digits) = if small { (34.0, 29.0) } else { (42.0, 34.0) };
    purse::Sizes {
        digits: fit.font(mono_bold, digits),
        least: fit.size(17.0),
        label: fit.font(mono_bold, 14.0),
        spacing: 0.16,
        count: fit.font(mono, 22.0),
        shell: fit.len(shell),
        treat: fit.len(34.0),
        gap: fit.len(16.0),
    }
}

/// Small mono capitals around a point.
fn centred(painter: &Painter, at: Pos2, words: &str, size: f32, color: Color32, spacing: f32) {
    let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), mono(size), color, spacing));
    painter.galley(at - galley.size() / 2.0, galley, color);
}

/// How much a tile's picture draws in while it is held down, and how it
/// lifts under the pointer: below nothing is a lift. `moves`: things may move.
fn press_give(ui: &egui::Ui, response: &Response, moves: bool) -> f32 {
    if !moves {
        return 0.0;
    }
    let held = response.is_pointer_button_down_on();
    let lift = ui.ctx().animate_bool_with_time(response.id.with("lift"), response.hovered(), 0.12);
    let give = ui.ctx().animate_bool_with_time(response.id.with("give"), held, 0.08);
    5.0 * give - 2.0 * lift
}

/// An outlined box that can be picked: lit when `on`.
fn pick_box(ui: &mut egui::Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, name: &str, on: bool, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, ui.scope_id().with(id), sense);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    let painter = ui.painter();
    if on {
        kit::paint::neon_rect(painter, rect, 1.0, kit::accent(), 0.5);
    } else {
        let hot = enabled && response.hovered();
        if hot {
            painter.rect_filled(rect, kit::radius::BUTTON, kit::accent().gamma_multiply(0.05));
        }
        let line = if hot { kit::accent().gamma_multiply(0.6) } else { kit::look().line };
        painter.rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    }
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// The time for Banadium's shimmer on a page: `None` while it stands still.
fn shimmer(ui: &egui::Ui, desk: &Desk) -> Option<f64> {
    (desk.moves && kit::smooth::watched(ui.ctx())).then(|| ui.input(|i| i.time))
}

/// Equal boxes in rows; `draw` gets each one's place.
fn grid<T>(ui: &mut egui::Ui, items: &[T], min: f32, most: usize, height: f32, mut draw: impl FnMut(&mut egui::Ui, Rect, usize, &T)) {
    let width = ui.available_width();
    let per_row = (((width + space::M) / (min + space::M)) as usize).clamp(1, most.min(items.len()).max(1));
    let each = (width - space::M * (per_row - 1) as f32) / per_row as f32;
    let rows = items.len().div_ceil(per_row);
    let (all, _) = ui.allocate_exact_size(vec2(width, rows as f32 * (height + space::M) - space::M), Sense::hover());
    for (i, item) in items.iter().enumerate() {
        let at = all.min + vec2((i % per_row) as f32 * (each + space::M), (i / per_row) as f32 * (height + space::M));
        draw(ui, Rect::from_min_size(at, vec2(each, height)), i, item);
    }
}

/// The floe has the buddy's own glow until other colours are bought.
fn floe_color(save: &IglooSave, dressed: &Dressed) -> Color32 {
    let picked = save.floe.filter(|_| save.uses(Item::FloeColours));
    art::glow_color(picked.unwrap_or(dressed.buddy.glow))
}

/// How Mr. Walrus stands behind a table: moving, where things may move.
fn at_the_table(ui: &egui::Ui, moves: bool) -> sprite::Pose {
    let moves = moves && kit::smooth::watched(ui.ctx());
    if moves {
        kit::smooth::next(ui.ctx());
    }
    sprite::Pose { play: moves.then(|| (sprite::Play::Idle, ui.input(|i| i.time))), ..sprite::Pose::default() }
}

/// The way to the Fair games page, in the rules of the card games. True when
/// pressed; nothing while that page isn't open yet.
fn odds_link(ui: &mut egui::Ui, settings: &Settings) -> bool {
    !crate::shell::playtest::guest(ui.ctx()) && Opened::of(&settings.buddy).has(Page::Fair) && kit::link(ui, "Fair games: see the odds", kit::accent(), true)
}

#[cfg(test)]
pub(in crate::shell) mod tests {
    #[test]
    fn a_friends_cards_are_their_deck_or_plain() {
        let mine = Look { deck: Some(Deck::Kraken), camo: None, aurora: true, court: None, chips: None };
        let mut card = Card { name: "Pixel".into(), buddy: banada_core::buddy::Buddy::of("pixel"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        assert_eq!(their_look(&card, mine), Look { deck: None, camo: None, aurora: true, court: None, chips: None });
        card.deck = Some("buddy_court".into());
        let theirs = their_look(&card, mine);
        assert_eq!((theirs.deck, theirs.court.map(|d| d.buddy)), (Some(Deck::BuddyCourt), Some(card.buddy)));
    }

    use super::*;
    use crate::games::market;

    /// The tour's pointed-at button is whole on the screen: not under Mr.
    /// Walrus's strip, in a window opened at that size or shrunk to it.
    #[test]
    fn what_the_tour_points_at_can_be_seen() {
        use crate::shell::{signpost, tour};
        use eframe::egui::{self, pos2, vec2, Rect, Vec2};
        let sizes = [vec2(960.0, 660.0), vec2(1280.0, 800.0), vec2(1366.0, 768.0), vec2(1720.0, 1300.0), vec2(1920.0, 1080.0), vec2(3440.0, 1440.0)];
        let mut wrong = Vec::new();
        for (step, page, key) in [(tour::Step::Treat, Page::Pantry, tour::FEED), (tour::Step::Bricks, Page::Bricks, tour::CARD), (tour::Step::Bricks, Page::Bricks, tour::CUBE), (tour::Step::Cards, Page::Igloo21, tour::CARDS)] {
            for size in sizes {
                for first in [size, vec2(1720.0, 1300.0)] {
                    let ctx = egui::Context::default();
                    banada_ui::setup(&ctx);
                    ctx.all_styles_mut(|s| s.animation_time = 0.0);
                    banada_ui::sprite::draw_no_pictures(&ctx);
                    let mut settings = settings();
                    let mut notes = Notifications::default();
                    let mut games = Games::new(None, &mut settings);
                    games.igloo.update(|s| s.sardines = 1);
                    if step == tour::Step::Cards {
                        games.practise();
                    }
                    let state = tour::begin(step, games.igloo.get());
                    let mut bar = tour::TourUi::default();
                    let mut time = 0.0;
                    let mut frame = |window: Vec2| {
                        time += 0.5;
                        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), window)), time: Some(time), predicted_dt: 0.5, ..Default::default() };
                        let mut out = ctx.run_ui(input, |ui| {
                            egui::Panel::top("title").exact_size(banada_ui::TITLE_BAR_HEIGHT).frame(egui::Frame::new()).show(ui, |_| {});
                            egui::Panel::left("nav").exact_size(signpost::width(window)).resizable(false).frame(egui::Frame::new()).show(ui, |_| {});
                            let practice = games.practising();
                            banada_ui::guide::want(ui.ctx(), tour::practice_targets(practice).unwrap_or_else(|| tour::targets(step, false)), false);
                            let scene = tour::Scene { tour: state, done: false, practice, page, name: "Biscuit", owner: "Sam", paid_before: false, laid: 0, moves: false };
                            bar.bar(ui, &scene);
                            games.show(page, ui, &mut settings, &[], &[], &mut notes, false);
                        });
                        out.textures_delta.clear();
                    };
                    for window in [first, size] {
                        for _ in 0..8 {
                            frame(window);
                        }
                    }
                    match banada_ui::guide::last(&ctx, key) {
                        Some((at, clip)) if clip.expand(1.0).contains_rect(at) => {}
                        found => wrong.push(format!("{key} at {size:?}, opened at {first:?}: {found:?}")),
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    pub(crate) fn settings() -> SettingsStore {
        let (mut store, _) = SettingsStore::open(None);
        store.update(|s| {
            s.install_id = "0123456789abcdef0123456789abcdef".into();
            s.buddy.name = "Biscuit".into();
            s.buddy.days = 12;
        });
        store
    }

    #[test]
    fn the_day_and_growing_up_pay_once() {
        let mut settings = settings();
        let mut notes = Notifications::default();
        let mut games = Games::new(None, &mut settings);
        settings.update(|s| s.buddy.days = 1);
        for _ in 0..3 {
            games.poll(settings.get(), &[], false, &mut notes);
        }
        assert_eq!((games.igloo.get().shells, games.igloo.get().jellies), (100u32.into(), 0));
        settings.update(|s| s.buddy.days = 21);
        for _ in 0..3 {
            games.poll(settings.get(), &[], false, &mut notes);
        }
        assert_eq!((games.igloo.get().shells, games.igloo.get().jellies), ((100u32 + 20 + 250).into(), 1));
        assert_eq!(notes.newest_first().count(), 1);
    }

    #[test]
    fn nothing_before_they_have_met() {
        let mut settings = settings();
        settings.update(|s| s.buddy.name.clear());
        let mut games = Games::new(None, &mut settings);
        games.poll(settings.get(), &[], false, &mut Notifications::default());
        assert_eq!(games.igloo.get().shells, 0);
    }

    #[test]
    fn the_places_are_one_slim_bar() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let settings = settings();
        // The page's width at the smallest window and on an ultrawide.
        for (width, height) in [(620.0, 660.0), (3100.0, 1440.0), (980.0, 800.0)] {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))), ..Default::default() };
            let (mut used, mut wanted) = (0.0, 0.0);
            ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                    let sheet = Fit::page(ui);
                    wanted = sheet.fit.len(bar_height(sheet.size.x));
                    let top = ui.cursor().top();
                    menu(ui, Page::Pantry, &Who::of(settings.get()), None);
                    used = ui.cursor().top() - top - ui.spacing().item_spacing.y;
                });
            })
            .textures_delta
            .clear();
            assert!((used - wanted).abs() < 1.0, "at {width}: {used} for {wanted}");
            assert!(used <= 73.0, "slim: {used}");
        }
    }

    #[test]
    fn every_place_in_the_bar_has_its_name() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let settings = settings();
        let save = IglooSave { shells: Shells::PURSE, sardines: 999, salmon: 999, jellies: 999, ..IglooSave::default() };
        for (wide, high) in [(960.0, 660.0), (1280.0, 800.0), (1366.0, 768.0), (1720.0, 1300.0), (1920.0, 1080.0), (3440.0, 1440.0)] {
            let size = vec2(wide - crate::shell::signpost::width(vec2(wide, high)), high);
            let mut written = Vec::new();
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| menu(ui, Page::Pantry, &Who::of(settings.get()), Some(&Purse { save: &save, change: None })));
                });
                written = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_owned()) } else { None }).collect();
                out.textures_delta.clear();
            }
            for name in ["BRICK BY BRICK", "GAMES", "PANTRY", "SNOW MARKET"] {
                assert!(written.iter().any(|w| w == name), "{name} at {wide}x{high}: {written:?}");
            }
        }
    }

    #[test]
    fn the_bar_fits_every_window() {
        let mut settings = settings();
        settings.update(|s| s.buddy.name = "Bartholomew Snowdrop".into());
        for shells in [Shells::from(9_223_372_036_854_775_807u64), Shells::PURSE] {
            let save = IglooSave { shells, sardines: 999, salmon: 999, jellies: 999, ..IglooSave::default() };
            let change = ("+1,000,000".to_owned(), kit::pal::mint());
            crate::shell::sizes::fits("The bar of places", |ui| {
                egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
                    kit::page_scroll(ui, |ui| menu(ui, Page::Pantry, &Who::of(settings.get()), Some(&Purse { save: &save, change: Some(&change) })));
                });
            });
        }
    }

    #[test]
    fn one_thing_in_each_place() {
        let mut settings = settings();
        settings.update(|s| (s.buddy.days, s.buddy.hats) = (30, vec![Hat::Scarf, Hat::Toque]));
        swap_hat(&mut settings, Hat::Scarf);
        put_on(&mut settings, Item::BowTie);
        assert_eq!((settings.get().buddy.wearing, settings.get().buddy.wear), (None, Some(Item::BowTie)));
        swap_hat(&mut settings, Hat::Toque);
        assert_eq!((settings.get().buddy.wearing, settings.get().buddy.wear), (Some(Hat::Toque), Some(Item::BowTie)));
        swap_hat(&mut settings, Hat::Scarf);
        assert_eq!((settings.get().buddy.wearing, settings.get().buddy.wear), (Some(Hat::Scarf), None));
        swap_hat(&mut settings, Hat::Scarf);
        assert_eq!(settings.get().buddy.wearing, None);
    }

    #[test]
    fn it_only_wears_what_is_in_the_igloo() {
        let mut settings = settings();
        put_on(&mut settings, Item::Earmuffs);
        Games::new(None, &mut settings);
        assert_eq!(settings.get().buddy.wear, None);
    }

    /// Every page, with nothing and with everything, at the smallest and a
    /// large size: they lay out and draw without a panic.
    #[test]
    fn every_page_draws() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut settings = settings();
        let mut notes = Notifications::default();
        for (rich, huge) in [(false, false), (true, false), (true, true)] {
            let mut games = Games::new(None, &mut settings);
            if rich {
                games.igloo.update(|s| {
                    s.shells = 9000u32.into();
                    (s.sardines, s.salmon, s.jellies, s.jar) = (3, 2, 1, 120);
                    for item in Item::ALL {
                        for week in 0..4 {
                            s.shells += 1000;
                            market::buy(s, *item, week, "2030-01-15");
                        }
                    }
                    // What left the shop is still there for whoever has it.
                    s.owned.extend(Item::ALL.iter().filter(|i| market::retired(**i)));
                });
                assert_eq!(games.igloo.get().owned.len(), Item::ALL.len());
            }
            // Far past what a u32 counts.
            if huge {
                games.igloo.update(|s| s.shells = Shells::pow10(40));
            }
            for size in [vec2(700.0, 600.0), vec2(1300.0, 900.0)] {
                for page in [Page::Pantry, Page::SnowMarket, Page::Igloo21, Page::Holdem, Page::PolarPulse, Page::Bricks, Page::Plinko, Page::Levels, Page::GameNight, Page::Fair] {
                    for _ in 0..3 {
                        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                        let mut out = ctx.run_ui(input, |ui| {
                            games.show(page, ui, &mut settings, &[], &[], &mut notes, true);
                        });
                        out.textures_delta.clear();
                        assert!(out.shapes.len() > 10, "{page:?}");
                    }
                    games.left(page);
                }
            }
        }
    }

    /// Leaving a game is not quitting: whatever is played after it is kept,
    /// also when Banada is not closed properly.
    #[test]
    fn what_is_played_after_leaving_a_game_is_kept() {
        use crate::games::blackjack::{self, SideKind};
        let dir = std::env::temp_dir().join(format!("banada-games-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (mut settings, mut notes, mut time) = (settings(), Notifications::default(), 0.0);
        let mut games = Games::new(Some(dir.clone()), &mut settings);
        games.igloo.update(|s| s.shells = 250_000u32.into());
        let mut drops = |games: &mut Games, settings: &mut SettingsStore| {
            for down in [None, Some(true), Some(false), None] {
                time += 0.05;
                let events = down.map(|pressed| egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed, repeat: false, modifiers: Default::default() });
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 810.0))), time: Some(time), focused: true, events: events.into_iter().collect(), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    let mut desk = Desk { igloo: &mut games.igloo, settings: &mut *settings, notes: &mut notes, moves: true, village: &mut games.village };
                    games.plinko.show(ui, &mut desk);
                });
                out.textures_delta.clear();
            }
        };
        let every = [Page::Plinko, Page::Igloo21, Page::Bricks, Page::Holdem, Page::PolarPulse, Page::Levels, Page::GameNight, Page::Fair, Page::Pantry, Page::SnowMarket, Page::Plinko];
        for (round, page) in every.into_iter().enumerate() {
            drops(&mut games, &mut settings);
            games.left(page);
            games.igloo.update(|s| {
                blackjack::deal_at_home_places(s, &[(10, [0; 3])], &[1], SideKind::Bounty, || round as u64).unwrap();
                while s.table.playing() {
                    blackjack::decline(s);
                    blackjack::stand(s);
                }
            });
            drops(&mut games, &mut settings);
            games.left(Page::Plinko);
            let since = std::time::Instant::now();
            while !games.igloo.on_disk() {
                assert!(since.elapsed().as_secs() < 5, "nothing is saved any more after leaving game page {round}");
                std::thread::yield_now();
            }
            // As another Banada would find it now, without this one closing.
            let (now, found) = (games.igloo.get().clone(), Igloo::open(Some(dir.clone()), &settings.get().install_id));
            assert_eq!((found.get().shells, &found.get().plinko, &found.get().table), (now.shells, &now.plinko, &now.table), "after leaving game page {round}");
        }
        assert_eq!(games.igloo.get().plinko.dropped, 2 * every.len() as u64);
        drops(&mut games, &mut settings);
        let now = games.igloo.get().clone();
        drop(games);
        let again = Igloo::open(Some(dir.clone()), &settings.get().install_id);
        assert_eq!((again.get().shells, &again.get().plinko), (now.shells, &now.plinko));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
