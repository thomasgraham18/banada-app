//! The pages of the buddy's games: the Pantry, the Snow Market, Igloo 21 and
//! Polar Pulse. Their rules are in `crate::games`; here is what is on screen
//! and what they share: the purse at the top, and the menu under it that the
//! buddy's own page has too.

mod bricks;
mod cards;
pub(in crate::shell) mod chess_screen;
mod daily;
mod fair;
mod friends_table;
mod holdem;
pub(in crate::shell) mod levels;
mod market;
mod stall;
pub(in crate::shell) mod tabletop;
mod pantry;
mod pictures;
mod pulse;
mod pulse_view;
pub mod room;
mod row;
mod village;

use banada_core::shells::Shells;
use std::time::Duration;

use banada_ui::format::thousands;
use banada_core::buddy::{Friend, NightBest, Stage};
use banada_ui::{
    self as kit,
    buddy::{self as art, same_spot, Dressed, Hat},
    igloo_art::{self, Food},
    mono, space, sprite, text, text_strong, Item,
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Painter, Pos2, Rect, Response, RichText, Sense, Stroke, Vec2};

use super::{buddy, buddy::Opened, page_frame, Nav, Page};
use crate::{
    games::{
        bricks::Landmark,
        economy::{self, Treat},
        finishes::{self, Thing},
        save::{Igloo, IglooSave},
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
}

impl Games {
    /// The Snow Market opens at its Village tab next.
    pub fn show_village(&mut self) {
        self.market.show_village();
    }

    pub fn new(data_dir: Option<std::path::PathBuf>, settings: &mut SettingsStore) -> Self {
        let pulse = pulse::Pulse::with_data(data_dir.as_deref());
        let room = room::GameRoom::new(data_dir.clone());
        let stall = crate::services::stall::Stall::with_data(data_dir.as_deref());
        let igloo = Igloo::open(data_dir, &settings.get().install_id);
        // The settings came from another PC, or the igloo's file is gone.
        if settings.get().buddy.wear.is_some_and(|w| !igloo.get().owned.contains(&w)) {
            settings.update(|s| s.buddy.wear = None);
        }
        Games { igloo, happy: false, pantry: Default::default(), market: Default::default(), cards: Default::default(), pulse, bricks: Default::default(), holdem: Default::default(), levels: Default::default(), fair: Default::default(), village: Default::default(), stall, crown: false, room }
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

    /// Hold'em's friends' table is on screen.
    pub fn at_holdem_table(&self) -> bool {
        self.holdem.at_friends_table()
    }

    /// The same as `poll_table`, for Igloo Hold'em's table.
    pub fn poll_holdem(&mut self, ctx: &egui::Context, friends: &[Friend], notes: &mut Notifications) -> bool {
        self.holdem.poll(ctx, friends, &mut self.igloo, notes)
    }

    #[cfg(feature = "ui-testing")]
    pub fn test_night(&mut self, state: &str, friends: &[Friend]) {
        self.room.test_night(state, friends);
    }

    #[cfg(feature = "ui-testing")]
    pub fn test_board(&mut self, game: banada_core::gamenight_result::NightGame, settings: &SettingsStore, friends: &[Friend]) -> bool {
        self.room.test_board(game, settings, friends)
    }

    /// The game room and Game Night, on every page. Returns what to pop up.
    pub fn poll_room(&mut self, ctx: &egui::Context, signed_in: bool, friends: &[Friend], notes: &mut Notifications) -> Vec<room::News> {
        self.igloo.save_again(SAVE_AGAIN);
        self.room.poll(ctx, signed_in, &mut self.igloo, friends, notes)
    }

    /// Every frame: the day's shells, what growing up brings, and Brick by
    /// Brick's crew. Only once the player has met the buddy. Returns when the
    /// crew wants to be looked at again.
    pub fn poll(&mut self, settings: &Settings, friends: &[Friend], notes: &mut Notifications) -> Option<Duration> {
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
        let again = (save.days > 0).then(|| self.bricks.poll(&mut self.igloo, friends, sardine, notes));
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

    /// Brick by Brick's haul that hasn't been looked at.
    pub fn haul(&self) -> Option<Shells> {
        self.bricks.haul()
    }

    pub fn collect_haul(&mut self) {
        self.bricks.collect();
    }

    /// Igloo 21 as it is played alone with the Walrus, for his tour.
    pub fn solo_table(&mut self) {
        self.cards.solo();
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

    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, page: Page, ui: &mut egui::Ui, settings: &mut SettingsStore, friends: &[Friend], rides: &[NightBest], notes: &mut Notifications, moves: bool) -> Option<Nav> {
        let stall = self.stall.shelf();
        let mut desk = Desk { igloo: &mut self.igloo, settings, notes, moves, village: &mut self.village };
        match page {
            Page::Pantry => {
                let (nav, fed) = self.pantry.show(ui, &mut desk);
                self.happy |= fed;
                nav
            }
            Page::SnowMarket => self.market.show(ui, &mut desk, &stall),
            Page::Igloo21 => self.cards.show(ui, &mut desk, friends, self.crown),
            Page::Bricks => self.bricks.show(ui, &mut desk, friends),
            Page::Holdem => self.holdem.show(ui, &mut desk, friends),
            Page::Levels => self.levels.show(ui, &mut desk),
            Page::GameNight => self.room.show(ui, &mut desk, friends),
            // The counters and the proofs to read, and nothing else of the igloo.
            Page::Fair => self.fair.show(ui, desk.settings.get(), &desk.igloo.get().stats, &desk.igloo.get().proofs),
            _ => self.pulse.show(ui, &mut desk, friends, rides),
        }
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
                    use banada_core::{buddy::{Buddy, Card}, visit::{Left, Visit}};
                    (s.guests, s.guestbook, s.visits) = Default::default();
                    let card = Card { name: "Pixel".into(), buddy: Buddy::of("pixel"), days: 104, hat: Some("toque".into()), best: 0, extra: 0, feats: vec![], grown: None, night: None, pulse: vec![] };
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
        self.cards.preview(&words, &mut self.igloo, settings, friends);
        self.pulse.preview(&words);
        let days = settings.get().buddy.days;
        let bricks = self.bricks.preview(&words, &mut self.igloo, days).then_some(Page::Bricks);
        let hands = words.iter().any(|w| w.starts_with("hands-") || w.starts_with("table-")).then_some(Page::Igloo21);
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
    pub const HOLDEM_STATES: [&'static str; 6] = holdem::STATES;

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
    economy::favourite(&[b.species.label(), b.glow.label(), b.accent.label(), b.temper.label()].join(" "))
}

fn food(treat: Treat) -> Food {
    match treat {
        Treat::Sardine => Food::Sardine,
        Treat::Salmon => Food::Salmon,
        Treat::Jelly => Food::Jelly,
    }
}

/// The one behind a counter and what they say, under the page's header.
fn villager_says(ui: &mut egui::Ui, face: fn(&Painter, Rect), who: &str, words: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
        face(ui.painter(), rect);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            kit::mono_label(ui, who, 11.0, kit::accent(), 0.2);
            ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::text()));
        });
    });
    ui.add_space(space::M);
}

/// "Twelve shells" as a drawing and a number, left to right. Returns its width.
fn amount(painter: &Painter, left_middle: Pos2, height: f32, picture: impl FnOnce(&Painter, Rect), n: &str, color: Color32) -> f32 {
    let galley = painter.layout_job(kit::spaced_job(n, mono(height * 0.62), color, 0.06));
    let icon = Rect::from_min_size(left_middle - vec2(0.0, height / 2.0), Vec2::splat(height));
    picture(painter, icon);
    let width = height + 6.0 + galley.size().x;
    painter.galley(pos2(icon.right() + 6.0, left_middle.y - galley.size().y / 2.0), galley, color);
    width
}

/// What the title beside the purse keeps for itself.
const TITLE_ROOM: f32 = 280.0;

/// Every digit of the shells, against the right edge, with the name of the
/// number small under it. For a title row's right side.
fn total(ui: &mut egui::Ui, id: egui::Id, save: &IglooSave, size: f32) {
    let shells = kit::roll::roll(ui.ctx(), id, save.shown());
    let icon = size * 0.95;
    // `available_width` is the whole row here: the title has not been laid out.
    let room = (ui.available_width() - TITLE_ROOM).max(240.0) - icon - 8.0;
    let laid = shells.lay(ui.painter(), room, &mono(size), 14.0, 0.04);
    let (rect, _) = ui.allocate_exact_size(vec2(laid.size.x + icon + 8.0, laid.size.y), Sense::hover());
    let at = pos2(rect.left() + icon / 2.0, rect.center().y);
    igloo_art::paint_shell(ui.painter(), Rect::from_center_size(at, Vec2::splat(icon)));
    shells.paint(ui.painter(), &laid, rect, true, kit::pal::warm_white());
    if let Some(name) = &shells.name {
        kit::mono_label(ui, name, 11.0, kit::pal::muted(), 0.1);
    }
}

/// Shells and treats at the top right of every page. Right-aligned.
/// `change`: what has just been won or lost, in front of them.
fn purse(ui: &mut egui::Ui, save: &IglooSave, change: Option<&(String, Color32)>) {
    let counts = Treat::ALL.map(|t| (t, t.count(save)));
    ui.spacing_mut().item_spacing.y = 4.0;
    total(ui, egui::Id::unique("purse shells"), save, 20.0);
    // As wide as what is in it (`amount`'s measures), so it ends at the edge.
    let wide = |n: &str, height: f32| height + 6.0 + ui.painter().layout_job(kit::spaced_job(n, mono(height * 0.62), kit::pal::text(), 0.06)).size().x;
    let width = counts.iter().map(|(_, n)| wide(&n.to_string(), 22.0) + 12.0).sum::<f32>() - 12.0;
    let change = change.map(|(words, color)| (ui.painter().layout_no_wrap(words.clone(), mono(15.0), *color), *color));
    let before = change.as_ref().map_or(0.0, |(g, _)| g.size().x + 18.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width + before, 24.0), Sense::hover());
    let painter = ui.painter();
    if let Some((galley, color)) = change {
        painter.galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, color);
    }
    let mut x = rect.left() + before;
    let y = rect.center().y;
    for (treat, n) in counts {
        let color = if n > 0 { kit::pal::text() } else { kit::pal::muted() };
        x += amount(painter, pos2(x, y), 22.0, |p, r| igloo_art::paint_food(p, r, food(treat), n > 0), &n.to_string(), color) + 12.0;
    }
    response.on_hover_text("Shells are play money: found and won here, never bought with real money.");
}

/// The shells alone, for the buddy's menu.
pub fn shells(ui: &mut egui::Ui, save: &IglooSave) {
    let total = kit::roll::roll(ui.ctx(), egui::Id::unique("menu shells"), save.shown());
    let room = ui.available_width() - 28.0;
    let laid = total.lay(ui.painter(), room, &mono(22.0 * 0.62), 11.0, 0.06);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), laid.size.y.max(24.0)), Sense::hover());
    let at = pos2(rect.left() + 11.0, rect.center().y);
    igloo_art::paint_shell(ui.painter(), Rect::from_center_size(at, Vec2::splat(22.0)));
    let words = Rect::from_min_size(pos2(rect.left() + 28.0, rect.center().y - laid.size.y / 2.0), laid.size);
    total.paint(ui.painter(), &laid, words, false, kit::pal::warm_white());
    let under = total.name.clone().map_or_else(|| "shells".to_owned(), |name| format!("{name} shells"));
    kit::mono_label(ui, &under, 11.0, kit::pal::muted(), 0.1);
}

pub use levels::{card as level_card, Press as LevelPress};
pub use bricks::paint_ledger;
pub use market::{name_frame, trail};
pub use stall::{paint_home as paint_stall, Scene as StallScene};

/// The pages the buddy's things are on. The menu has a tile for each after
/// the buddy itself, in this order, but for those in Mr. Walrus's game room
/// (`IN_THE_ROOM`) and Levels, which is on the buddy's own page. A game at the shared table is not a place: it
/// is a `Look` line with a picture in `room/screens.rs`, and nothing else.
pub const PLACES: [(Page, &str, &str); 9] = [
    (Page::GameNight, "Mr. Walrus's game room", "Games with the boys"),
    (Page::PolarPulse, "Polar Pulse", "A music run over the ice"),
    (Page::SnowRun, "Snow Run", "A slide for fish"),
    (Page::Bricks, "Brick by Brick", "A village that earns shells"),
    (Page::Levels, "Levels", "Show how far you've come"),
    (Page::Igloo21, "Igloo 21", "Cards with Mr. Walrus"),
    (Page::Holdem, "Igloo Hold'em", "Poker with your buddies"),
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

/// Title, purse, and the menu of the buddy's places.
fn header(ui: &mut egui::Ui, here: Page, eyebrow: &str, title: &str, save: &IglooSave, who: &Who) -> Option<Nav> {
    header_with(ui, here, eyebrow, title, save, who, None)
}

/// The same, with what the purse just gained or lost beside it.
pub(in crate::shell) fn header_with(ui: &mut egui::Ui, here: Page, eyebrow: &str, title: &str, save: &IglooSave, who: &Who, change: Option<&(String, Color32)>) -> Option<Nav> {
    title_row(ui, eyebrow, title, |ui| {
        ui.add_space(space::S);
        purse(ui, save, change);
    });
    let nav = menu(ui, here, who);
    // The game room's pages have the strip too, and their tables need the room.
    ui.add_space(space::S);
    nav
}

/// Who the menu is for.
pub(in crate::shell) struct Who {
    pub opened: Opened,
    pub name: String,
    /// The buddy's own glow.
    pub color: Color32,
    pub dressed: Dressed,
}

impl Who {
    pub fn of(settings: &Settings) -> Who {
        let dressed = buddy::of(settings);
        Who { opened: Opened::of(&settings.buddy), name: settings.buddy.name.clone(), color: art::glow_color(dressed.buddy.glow), dressed }
    }
}

/// The colour a place has in the menu: each game its own, and the shops theirs.
fn place_color(page: Page) -> Color32 {
    match page {
        // The line colour, as it has always been lit.
        Page::PolarPulse => kit::accent(),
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
const IN_THE_ROOM: [Page; 5] = [Page::GameNight, Page::Igloo21, Page::Holdem, Page::PolarPulse, Page::SnowRun];

/// Set on the context when "All games" was pressed, for the game room to show
/// its list rather than the table it was at.
const ALL_GAMES: &str = "all-games";

/// The game room's button was pressed since the last time this was asked.
fn all_games_pressed(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique(ALL_GAMES))).is_some()
}

/// Narrower than this and the tiles are low, so that little height is lost.
const WIDE_MENU: f32 = 760.0;

/// How tall the menu's tiles are.
fn tile_height(width: f32) -> f32 {
    if width < WIDE_MENU { 68.0 } else { 86.0 }
}

/// The buddy and its places in one menu, the same on each of them: a click
/// swaps what is under it. A row of picture tiles, the buddy's by its name
/// and in its own colour; the shops are a group apart on the right. A place
/// that isn't open yet is dim and says so under its name. On a game in the game room a
/// slim strip under the tiles goes to its other games; the room itself lists
/// them all.
pub(in crate::shell) fn menu(ui: &mut egui::Ui, here: Page, who: &Who) -> Option<Nav> {
    let places: Vec<(Page, &str)> = std::iter::once((Page::Buddy, who.name.as_str()))
        .chain(PLACES.iter().map(|(page, name, _)| (*page, *name)).filter(|(page, _)| *page != Page::Levels && (*page == Page::GameNight || !IN_THE_ROOM.contains(page))))
        .collect();
    let shops = places.iter().filter(|(page, _)| matches!(page, Page::Pantry | Page::SnowMarket)).count();
    let lit = match here {
        Page::Fair => Page::GameNight,
        // Levels is part of the buddy's own page.
        Page::Levels => Page::Buddy,
        _ if IN_THE_ROOM.contains(&here) => Page::GameNight,
        _ => here,
    };

    let width = ui.available_width();
    let height = tile_height(width);
    let low = width < WIDE_MENU;
    let (gap, apart) = if low { (6.0, 16.0) } else { (8.0, 40.0) };
    let n = places.len() as f32;
    let each = ((width - gap * (n - 2.0) - apart) / n).floor().min(176.0);
    let labels: Vec<&str> = places.iter().map(|&(page, name)| if low && page == Page::GameNight { "Game room" } else { name }).collect();
    let (size, names) = tile_names(ui, &labels, each - 6.0, if low { 10.0 } else { 10.5 });
    // Room for as many lines as the longest name takes.
    let lines = names.iter().map(|g| g.rows.len()).max().unwrap_or(1) as f32;
    let under = (size * lines * 1.3).ceil() + if low { 7.0 } else { 13.0 };

    let (all, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let mut nav = None;
    for (i, ((page, name), galley)) in places.iter().copied().zip(names).enumerate() {
        let first_shop = places.len() - shops;
        let x = if i < first_shop { all.left() + i as f32 * (each + gap) } else { all.right() - (places.len() - i) as f32 * (each + gap) + gap };
        let rect = Rect::from_min_size(pos2(x, all.top()), vec2(each, height));
        let enabled = who.opened.has(page) && ui.is_enabled();
        let chosen = page == lit;
        let response = ui.interact(rect, ui.scope_id().with(("tile", i)), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, chosen, name));
        let color = if page == Page::Buddy { who.color } else { place_color(page) };
        let hot = enabled && response.hovered();
        let alpha = match () {
            _ if !enabled => 0.35,
            _ if chosen || hot => 1.0,
            _ => 0.8,
        };
        let painter = ui.painter();
        if chosen {
            painter.rect_filled(rect, kit::radius::BUTTON, color.gamma_multiply(0.08));
            kit::paint::neon_rect(painter, rect, 1.5, color, 0.7);
        } else {
            if hot {
                painter.rect_filled(rect, kit::radius::BUTTON, color.gamma_multiply(0.07));
            }
            painter.rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.0, color.gamma_multiply(if hot { 0.8 } else { 0.45 * alpha })), egui::StrokeKind::Inside);
        }
        // Room under the name for when it opens.
        let note = (!who.opened.has(page)).then(|| {
            let mut job = kit::spaced_job(buddy::NOT_YET, mono(if low { 8.0 } else { 9.0 }), kit::pal::text(), 0.0);
            (job.wrap.max_width, job.wrap.max_rows, job.halign) = (each - 6.0, 2, egui::Align::Center);
            ui.painter().layout_job(job)
        });
        let below = note.as_ref().map_or(0.0, |g| g.size().y);
        let art = Rect::from_min_max(rect.min + vec2(6.0, if low { 4.0 } else { 8.0 }), pos2(rect.right() - 6.0, rect.bottom() - under - below));
        let art = art.shrink(press_give(ui, &response, enabled && ui.style().animation_time > 0.0));
        let painter = ui.painter();
        let line = color.gamma_multiply(alpha);
        // Line drawings are kept a little inside what a buddy fills.
        let small = art.shrink2(vec2(if low { 4.0 } else { 14.0 }, if low { 3.0 } else { 9.0 }));
        match page {
            Page::Buddy => pictures::buddy_tile(painter, art, &who.dressed, alpha),
            Page::GameNight => pictures::walrus(painter, art.shrink2(vec2(0.0, 3.0)), alpha),
            Page::Bricks => pictures::foreman(painter, art, alpha),
            Page::Pantry => pictures::pantry(painter, small, line),
            _ => pictures::market(painter, small, line),
        }
        let middle = rect.bottom() - below - under / 2.0 - 1.0;
        painter.galley_with_override_text_color(pos2(rect.center().x, middle - galley.size().y / 2.0), galley, line);
        if let Some(note) = note {
            painter.galley_with_override_text_color(pos2(rect.center().x, rect.bottom() - note.size().y - 3.0), note, color.gamma_multiply(0.75));
        }
        let hint = if who.opened.has(page) {
            PLACES.iter().find(|(p, ..)| *p == page).map(|(_, _, about)| (*about).to_owned())
        } else {
            Some(Opened::when(page, &who.name))
        };
        let pressed = enabled && response.clicked();
        if enabled {
            response.clone().on_hover_cursor(CursorIcon::PointingHand);
        }
        if let Some(hint) = hint {
            response.on_hover_text(hint);
        }
        // The game room's own tile goes back to its list, too.
        if pressed && (page != here || page == Page::GameNight) {
            if page == Page::GameNight {
                ui.data_mut(|d| d.insert_temp(egui::Id::unique(ALL_GAMES), true));
            }
            if page != here {
                nav = Some(Nav::Go(page));
            }
        }
    }

    if IN_THE_ROOM.contains(&here) && here != Page::GameNight {
        ui.add_space(space::S);
        let games = [("All games", Page::GameNight), ("Igloo 21", Page::Igloo21), ("Igloo Hold'em", Page::Holdem), ("Polar Pulse", Page::PolarPulse), ("Snow Run", Page::SnowRun)];
        let items = games.map(|(label, page)| {
            let hint = PLACES.iter().find(|(p, ..)| *p == page && page != Page::GameNight).map(|(_, _, about)| (*about).to_owned());
            kit::MenuItem { label, color: place_color(page), enabled: who.opened.has(page), hint }
        });
        let chosen = games.iter().position(|(_, p)| *p == here).unwrap_or(0);
        if let Some(i) = kit::menu(ui, &items, chosen, 0) {
            if games[i].1 == Page::GameNight {
                ui.data_mut(|d| d.insert_temp(egui::Id::unique(ALL_GAMES), true));
            }
            if games[i].1 != here {
                nav = Some(Nav::Go(games[i].1));
            }
        }
    }
    nav
}

/// The names under the tiles, centred, at the largest size at which no word
/// is wider than `width`, so that none is broken or cut short.
fn tile_names(ui: &egui::Ui, names: &[&str], width: f32, largest: f32) -> (f32, Vec<std::sync::Arc<egui::Galley>>) {
    let job = |words: &str, size: f32| kit::spaced_job(&words.to_uppercase(), mono(size), kit::pal::text(), 0.02);
    let mut size = largest;
    while size > 7.0 && names.iter().flat_map(|n| n.split_whitespace()).any(|w| ui.painter().layout_job(job(w, size)).size().x > width) {
        size -= 0.5;
    }
    let galleys = names
        .iter()
        .map(|name| {
            let mut job = job(name, size);
            (job.wrap.max_width, job.wrap.max_rows) = (width, 2);
            job.halign = egui::Align::Center;
            ui.painter().layout_job(job)
        })
        .collect();
    (size, galleys)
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

/// Draw `thing` as it is in the player's igloo: in the finish that is on it.
fn finished<R>(painter: &Painter, desk: &Desk, thing: Thing, time: Option<f64>, draw: impl FnOnce(&Painter) -> R) -> R {
    kit::finish::paint(painter, finishes::shown(&desk.igloo.get().finishes, thing), time, draw)
}

/// Under an owned thing's words: the finish on it, those bought to pick from,
/// and the next one for sale.
fn finish_row(ui: &mut egui::Ui, desk: &mut Desk, thing: Thing) {
    let save = desk.igloo.get();
    if !thing.can() || !thing.owned(save) {
        return;
    }
    let (best, shown, next, shells) = (finishes::best(&save.finishes, thing), finishes::shown(&save.finishes, thing), finishes::next(save, thing), save.shells);
    ui.add_space(space::M);
    ui.label(RichText::new(format!("Finish: {}", kit::finish::name(shown))).font(text_strong(14.0)).color(kit::pal::warm_white()));
    if best > 0 {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            for n in 0..=best {
                let name = kit::finish::name(n);
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, n == shown, name));
                kit::finish::swatch(ui.painter(), rect.shrink(7.0), n);
                if n == shown || response.hovered() {
                    kit::paint::neon_rect(ui.painter(), rect.shrink(2.0), 1.0, kit::accent(), 0.4);
                }
                if response.on_hover_text(name).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    desk.igloo.update(|s| finishes::show(s, thing, n));
                }
            }
        });
    }
    let Some((n, price)) = next else {
        ui.label(RichText::new("Every finish is yours.").color(kit::pal::mint()));
        return;
    };
    let short = price.saturating_sub(shells);
    let words = format!("Buy {} · {}", kit::finish::name(n), price.short());
    if kit::secondary_button(ui, &words, short == 0) {
        desk.igloo.update(|s| finishes::buy_finish(s, thing));
    }
    if short > 0 {
        ui.label(RichText::new(format!("{} more to go.", short.short())).color(kit::pal::muted()));
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::market;

    pub(super) fn settings() -> SettingsStore {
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
            games.poll(settings.get(), &[], &mut notes);
        }
        assert_eq!((games.igloo.get().shells, games.igloo.get().jellies), (100u32.into(), 0));
        settings.update(|s| s.buddy.days = 21);
        for _ in 0..3 {
            games.poll(settings.get(), &[], &mut notes);
        }
        assert_eq!((games.igloo.get().shells, games.igloo.get().jellies), ((100u32 + 20 + 250).into(), 1));
        assert_eq!(notes.newest_first().count(), 1);
    }

    #[test]
    fn nothing_before_they_have_met() {
        let mut settings = settings();
        settings.update(|s| s.buddy.name.clear());
        let mut games = Games::new(None, &mut settings);
        games.poll(settings.get(), &[], &mut Notifications::default());
        assert_eq!(games.igloo.get().shells, 0);
    }

    #[test]
    fn the_menu_is_one_row_of_tiles() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let settings = settings();
        // The page's width at the smallest window and the usual one.
        for (width, height) in [(620.0, 68.0), (940.0, 86.0)] {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.0))), ..Default::default() };
            let mut used = 0.0;
            ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                    let top = ui.cursor().top();
                    menu(ui, Page::Pantry, &Who::of(settings.get()));
                    used = ui.cursor().top() - top - ui.spacing().item_spacing.y;
                });
            })
            .textures_delta
            .clear();
            assert_eq!(used, height, "at {width}");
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
                });
                assert_eq!(games.igloo.get().owned.len(), Item::ALL.len());
            }
            // Far past what a u32 counts.
            if huge {
                games.igloo.update(|s| s.shells = Shells::pow10(40));
            }
            for size in [vec2(700.0, 600.0), vec2(1300.0, 900.0)] {
                for page in [Page::Pantry, Page::SnowMarket, Page::Igloo21, Page::Holdem, Page::PolarPulse, Page::Bricks, Page::Levels, Page::GameNight, Page::Fair] {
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
}
