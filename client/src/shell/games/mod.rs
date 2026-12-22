//! The pages of the buddy's games: the Pantry, the Snow Market, Igloo 21 and
//! Polar Pulse. Their rules are in `crate::games`; here is what is on screen
//! and what they share: the purse at the top, and the menu under it that the
//! buddy's own page has too.

mod bricks;
mod cards;
pub(in crate::shell) mod chess_screen;
mod daily;
mod friends_table;
mod holdem;
mod market;
mod pantry;
mod pulse;
mod pulse_view;
pub mod room;
mod village;

use banada_core::shells::Shells;
use std::time::Duration;

use banada_ui::format::thousands;
use banada_core::buddy::{Friend, NightBest, Stage};
use banada_ui::{
    self as kit,
    buddy::{self as art, same_spot, Dressed, Hat},
    buddy3d,
    igloo_art::{self, Food},
    mono, space, sprite, text, text_strong, Item,
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Painter, Pos2, Rect, Response, RichText, Sense, Stroke, Vec2};

use super::{buddy, buddy::Opened, page_frame, Nav, Page};
use crate::{
    games::{
        bricks::Landmark,
        economy::{self, Treat},
        save::{Igloo, IglooSave},
    },
    services::{
        notify::{Level, Notifications},
        settings::{Settings, SettingsStore},
    },
};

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
    /// The village's use-once things (`App::poll` moves it along).
    pub village: crate::services::village::Village,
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
    pub fn new(data_dir: Option<std::path::PathBuf>, settings: &mut SettingsStore) -> Self {
        let pulse = pulse::Pulse::with_data(data_dir.as_deref());
        let room = room::GameRoom::new(data_dir.clone());
        let igloo = Igloo::open(data_dir, &settings.get().install_id);
        // The settings came from another PC, or the igloo's file is gone.
        if settings.get().buddy.wear.is_some_and(|w| !igloo.get().owned.contains(&w)) {
            settings.update(|s| s.buddy.wear = None);
        }
        Games { igloo, happy: false, pantry: Default::default(), market: Default::default(), cards: Default::default(), pulse, bricks: Default::default(), holdem: Default::default(), village: Default::default(), crown: false, room }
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

    /// The game room and Game Night, on every page. Returns what to pop up.
    pub fn poll_room(&mut self, ctx: &egui::Context, signed_in: bool, friends: &[Friend], notes: &mut Notifications) -> Vec<room::News> {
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
                format!("{} shells and an aurora jelly, for the Pantry and the Snow Market.", Shells::from(shells).words()),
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
            Page::GameNight => {
                self.room.left();
                self.room.side.close();
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, page: Page, ui: &mut egui::Ui, settings: &mut SettingsStore, friends: &[Friend], rides: &[NightBest], notes: &mut Notifications, moves: bool) -> Option<Nav> {
        let mut desk = Desk { igloo: &mut self.igloo, settings, notes, moves, village: &mut self.village };
        match page {
            Page::Pantry => {
                let (nav, fed) = self.pantry.show(ui, &mut desk);
                self.happy |= fed;
                nav
            }
            Page::SnowMarket => self.market.show(ui, &mut desk),
            Page::Igloo21 => self.cards.show(ui, &mut desk, friends, self.crown),
            Page::Bricks => self.bricks.show(ui, &mut desk, friends),
            Page::Holdem => self.holdem.show(ui, &mut desk, friends),
            Page::GameNight => self.room.show(ui, &mut desk, friends),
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
        bricks.or(hands).or(poker).or_else(|| words.contains(&"market").then_some(Page::SnowMarket))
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

/// "Twelve shells" as a drawing and a number, left to right. Returns its width.
fn amount(painter: &Painter, left_middle: Pos2, height: f32, picture: impl FnOnce(&Painter, Rect), n: &str, color: Color32) -> f32 {
    let galley = painter.layout_job(kit::spaced_job(n, mono(height * 0.62), color, 0.06));
    let icon = Rect::from_min_size(left_middle - vec2(0.0, height / 2.0), Vec2::splat(height));
    picture(painter, icon);
    let width = height + 6.0 + galley.size().x;
    painter.galley(pos2(icon.right() + 6.0, left_middle.y - galley.size().y / 2.0), galley, color);
    width
}

/// Shells and treats at the top right of every page. Right-aligned.
/// `change`: what has just been won or lost, in front of them.
fn purse(ui: &mut egui::Ui, save: &IglooSave, change: Option<&(String, Color32)>) {
    let counts = Treat::ALL.map(|t| (t, t.count(save)));
    let shells = save.shown().short();
    // As wide as what is in it (`amount`'s measures), so it ends at the edge.
    let wide = |n: &str, height: f32| height + 6.0 + ui.painter().layout_job(kit::spaced_job(n, mono(height * 0.62), kit::pal::text(), 0.06)).size().x;
    let width = wide(&shells, 24.0) + 18.0 + counts.iter().map(|(_, n)| wide(&n.to_string(), 22.0) + 12.0).sum::<f32>() - 12.0;
    let change = change.map(|(words, color)| (ui.painter().layout_no_wrap(words.clone(), mono(15.0), *color), *color));
    let before = change.as_ref().map_or(0.0, |(g, _)| g.size().x + 18.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width + before, 30.0), Sense::hover());
    let painter = ui.painter();
    if let Some((galley, color)) = change {
        painter.galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, color);
    }
    let mut x = rect.left() + before;
    let y = rect.center().y;
    x += amount(painter, pos2(x, y), 24.0, igloo_art::paint_shell, &shells, kit::pal::warm_white()) + 18.0;
    for (treat, n) in counts {
        let color = if n > 0 { kit::pal::text() } else { kit::pal::muted() };
        x += amount(painter, pos2(x, y), 22.0, |p, r| igloo_art::paint_food(p, r, food(treat), n > 0), &n.to_string(), color) + 12.0;
    }
    response.on_hover_text("Shells are play money: found and won here, never bought with real money.");
}

/// The shells alone, for the buddy's menu.
pub fn shells(ui: &mut egui::Ui, save: &IglooSave) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    amount(ui.painter(), rect.left_center(), 22.0, igloo_art::paint_shell, &save.shown().count(), kit::pal::warm_white());
}

pub use market::{name_frame, trail};

/// The pages the buddy's things are on, in the order the menu lists them
/// after the buddy itself.
pub const PLACES: [(Page, &str, &str); 8] = [
    (Page::GameNight, "Game Night", "Games with the boys"),
    (Page::PolarPulse, "Polar Pulse", "A music run over the ice"),
    (Page::Igloo21, "Igloo 21", "Cards with Mr. Walrus"),
    (Page::Holdem, "Igloo Hold'em", "Poker with your buddies"),
    (Page::SnowRun, "Snow Run", "A slide for fish"),
    (Page::Bricks, "Brick by Brick", "Bricks and a village"),
    (Page::Pantry, "Pantry", "Treats and tricks"),
    (Page::SnowMarket, "Snow Market", "Things for shells"),
];

/// How tall every title row is, so that the menu under it stays where it is
/// from one place to the next.
const TITLE_HEIGHT: f32 = 96.0;

/// A place's small line and its name, with `right` at the far end.
pub fn title_row(ui: &mut egui::Ui, eyebrow: &str, title: &str, right: impl FnOnce(&mut egui::Ui)) {
    let top = ui.cursor().top();
    kit::split_row(
        ui,
        |ui| {
            kit::eyebrow(ui, eyebrow);
            kit::script_title(ui, title, 46.0);
        },
        |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Max), right);
        },
    );
    let used = ui.cursor().top() - top;
    ui.add_space((TITLE_HEIGHT - used).max(0.0));
}

/// Title, purse, and the menu of the buddy's places.
fn header(ui: &mut egui::Ui, here: Page, eyebrow: &str, title: &str, save: &IglooSave, who: &Who) -> Option<Nav> {
    header_with(ui, here, eyebrow, title, save, who, None)
}

/// The same, with what the purse just gained or lost beside it.
pub(in crate::shell) fn header_with(ui: &mut egui::Ui, here: Page, eyebrow: &str, title: &str, save: &IglooSave, who: &Who, change: Option<&(String, Color32)>) -> Option<Nav> {
    title_row(ui, eyebrow, title, |ui| {
        ui.add_space(space::M);
        purse(ui, save, change);
    });
    let nav = menu(ui, here, who);
    ui.add_space(space::L);
    nav
}

/// Who the menu is for.
pub(in crate::shell) struct Who {
    pub opened: Opened,
    pub name: String,
    /// The buddy's own glow.
    pub color: Color32,
}

impl Who {
    pub fn of(settings: &Settings) -> Who {
        Who { opened: Opened::of(&settings.buddy), name: settings.buddy.name.clone(), color: art::glow_color(buddy::of(settings).buddy.glow) }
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
        Page::GameNight => kit::pal::violet(),
        Page::Pantry => kit::pal::amber(),
        Page::SnowMarket => kit::pal::mint(),
        _ => kit::accent(),
    }
}

/// The buddy and its places in one menu, the same on each of them: a click
/// swaps what is under it. The buddy goes by its name, in its own colour; the
/// shops are a group apart on the right, and the Snow Market is only listed
/// once it is open.
pub(in crate::shell) fn menu(ui: &mut egui::Ui, here: Page, who: &Who) -> Option<Nav> {
    let places: Vec<(Page, &str)> = std::iter::once((Page::Buddy, who.name.as_str()))
        .chain(PLACES.iter().map(|(page, name, _)| (*page, *name)))
        .filter(|(page, _)| *page != Page::SnowMarket || who.opened.has(*page))
        .collect();
    let items: Vec<kit::MenuItem> = places
        .iter()
        .map(|&(page, label)| {
            let color = if page == Page::Buddy { who.color } else { place_color(page) };
            let enabled = who.opened.has(page);
            // What each one is, or when it will open.
            let about = PLACES.iter().find(|(p, ..)| *p == page).map(|(_, _, about)| (*about).to_owned());
            let hint = if enabled { about } else { Some(Opened::when(page, &who.name)) };
            kit::MenuItem { label, color, enabled, hint }
        })
        .collect();
    let chosen = places.iter().position(|(page, _)| *page == here).unwrap_or(0);
    let shops = places.iter().filter(|(page, _)| matches!(page, Page::Pantry | Page::SnowMarket)).count();
    kit::menu(ui, &items, chosen, shops).map(|i| Nav::Go(places[i].0))
}

/// Small mono capitals around a point.
fn centred(painter: &Painter, at: Pos2, words: &str, size: f32, color: Color32, spacing: f32) {
    let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), mono(size), color, spacing));
    painter.galley(at - galley.size() / 2.0, galley, color);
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
            painter.rect_filled(rect, 0, kit::accent().gamma_multiply(0.05));
        }
        let line = if hot { kit::accent().gamma_multiply(0.6) } else { kit::look().line };
        painter.rect_stroke(rect, 0, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    }
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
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
    let moves = moves && ui.input(|i| i.focused);
    if moves {
        ui.ctx().request_repaint_after(Duration::from_secs_f64(1.0 / buddy3d::FRAMES));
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
                for page in [Page::Pantry, Page::SnowMarket, Page::Igloo21, Page::Holdem, Page::PolarPulse, Page::Bricks] {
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
