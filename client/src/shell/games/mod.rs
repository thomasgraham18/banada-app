//! The pages of the buddy's games: the Pantry, the Snow Market, Igloo 21 and
//! Polar Pulse. Their rules are in `crate::games`; here is what is on screen
//! and what they share: the purse at the top, and the way from one to the
//! other.

mod bricks;
mod cards;
mod daily;
mod friends_table;
mod market;
mod pantry;
mod pulse;
mod pulse_view;
mod village;

use std::time::Duration;

use banada_ui::format::thousands;
use banada_core::buddy::{Friend, NightBest, Stage};
use banada_ui::{
    self as kit,
    brick_art,
    buddy::{self as art, same_spot, Dressed, Hat},
    igloo_art::{self, Food},
    mono, space, text, text_strong, Item,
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
    /// The village's use-once things (`App::poll` moves it along).
    pub village: crate::services::village::Village,
    /// The player's crown, for the friends' table.
    crown: bool,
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
        let igloo = Igloo::open(data_dir, &settings.get().install_id);
        // The settings came from another PC, or the igloo's file is gone.
        if settings.get().buddy.wear.is_some_and(|w| !igloo.get().owned.contains(&w)) {
            settings.update(|s| s.buddy.wear = None);
        }
        Games { igloo, happy: false, pantry: Default::default(), market: Default::default(), cards: Default::default(), pulse: Default::default(), bricks: Default::default(), village: Default::default(), crown: false }
    }

    /// The owner's buddy wipe (`Igloo::wipe`): the pages start afresh too.
    pub fn wipe(&mut self, everything: bool) {
        self.igloo.wipe(everything);
        self.happy = false;
        self.pantry = Default::default();
        self.market = Default::default();
        self.cards = Default::default();
        self.pulse = Default::default();
        self.bricks = Default::default();
    }

    /// Banada went to the tray: Brick by Brick's crew is on its own, and
    /// the seat at the friends' table plays itself.
    pub fn hidden(&mut self) {
        self.bricks.hidden();
        self.cards.table.left();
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
                format!("{shells} shells and an aurora jelly, for the Pantry and the Snow Market."),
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
                    (s.shells, s.sardines, s.salmon, s.jellies, s.jar, s.fed) = (1285, 6, 2, 1, 27, 3);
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
                "poor" => self.igloo.update(|s| (s.shells, s.sardines, s.salmon) = (10, 0, 0)),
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
        bricks.or(hands).or_else(|| words.contains(&"market").then_some(Page::SnowMarket))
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
    let shells = thousands(save.shown());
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
    amount(ui.painter(), rect.left_center(), 22.0, igloo_art::paint_shell, &format!("{} shells", thousands(save.shown())), kit::pal::warm_white());
}

pub use market::{name_frame, trail};

/// The pages the buddy's things are on, in the order they are listed.
pub const PLACES: [(Page, &str, &str); 6] = [
    (Page::PolarPulse, "Polar Pulse", "A music run over the ice"),
    (Page::Igloo21, "Igloo 21", "Cards with the Old Walrus"),
    (Page::SnowRun, "Snow Run", "A slide for fish"),
    (Page::Bricks, "Brick by Brick", "Bricks and a village"),
    (Page::Pantry, "Pantry", "Treats and tricks"),
    (Page::SnowMarket, "Snow Market", "Things for shells"),
];

/// The first of `PLACES` are the games; the rest are the shops.
const GAMES: usize = 4;

/// Where `page` is in the games' switch, if it is a game.
pub fn game_index(page: Page) -> Option<usize> {
    PLACES[..GAMES].iter().position(|(p, ..)| *p == page)
}

/// The four games as one switch, like the parts of the buddy's page. `chosen`
/// is lit (none when it is no game's index). Returns the one clicked.
fn game_switch(ui: &mut egui::Ui, chosen: usize) -> Option<usize> {
    let names: [&str; GAMES] = std::array::from_fn(|i| PLACES[i].1);
    kit::segmented(ui, names, chosen, [kit::accent(); GAMES], true)
}

/// Title, purse, and links to the other pages.
fn header(ui: &mut egui::Ui, here: Page, eyebrow: &str, title: &str, save: &IglooSave, who: (Opened, &str)) -> Option<Nav> {
    header_with(ui, here, eyebrow, title, save, who, None)
}

/// The same, with what the purse just gained or lost beside it.
fn header_with(ui: &mut egui::Ui, here: Page, eyebrow: &str, title: &str, save: &IglooSave, (opened, buddy): (Opened, &str), change: Option<&(String, Color32)>) -> Option<Nav> {
    let mut nav = None;
    kit::split_row(
        ui,
        |ui| {
            kit::eyebrow(ui, eyebrow);
            kit::script_title(ui, title, 46.0);
        },
        |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                ui.add_space(space::M);
                purse(ui, save, change);
            });
        },
    );
    if let Some(go) = games_row(ui, here, opened, buddy) {
        nav = Some(go);
    }
    ui.add_space(space::M);
    nav
}

/// A colour of the running theme, asked for when drawn.
type Colour = fn() -> Color32;

/// The two shops, kept apart from the games on the right, each in its own colour.
const SHOPS: [(Page, &str, Colour); 2] = [(Page::Pantry, "Pantry", kit::pal::amber), (Page::SnowMarket, "Snow Market", kit::pal::mint)];

/// The row under a game page's title: the way back to the buddy and the games'
/// switch on the left, the shops as boxes on the right. Snow Run shows it too.
pub fn games_row(ui: &mut egui::Ui, here: Page, opened: Opened, buddy: &str) -> Option<Nav> {
    let (games, shop) = kit::split_row(
        ui,
        |ui| {
            let mut nav = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(space::L, space::S);
                ui.set_row_height(30.0);
                if kit::link(ui, buddy, kit::accent(), true) {
                    nav = Some(Nav::Go(Page::Buddy));
                }
                // A game not open yet leads to the buddy's page, which says when.
                if let Some(i) = game_switch(ui, game_index(here).unwrap_or(GAMES)) {
                    nav = Some(Nav::Go(PLACES[i].0));
                }
            });
            nav
        },
        |ui| shops(ui, here, opened),
    );
    games.or(shop)
}

/// The shops' boxes, for the right end of a row.
pub fn shops(ui: &mut egui::Ui, here: Page, opened: Opened) -> Option<Nav> {
    // A right-to-left row: the last shop goes on first.
    ui.spacing_mut().item_spacing.x = space::S;
    let mut nav = None;
    for (page, name, color) in SHOPS.iter().rev().filter(|(p, ..)| opened.has(*p)) {
        if shop_box(ui, name, color(), *page == here) {
            nav = Some(Nav::Go(*page));
        }
    }
    nav
}

/// A square outlined box in the shop's colour, lit while you are in it.
fn shop_box(ui: &mut egui::Ui, label: &str, color: Color32, here: bool) -> bool {
    let galley = ui.painter().layout_job(kit::spaced_job(&label.to_uppercase(), kit::mono_bold(12.0), color, 0.12));
    let text_width = galley.size().x - galley.job.sections[0].format.extra_letter_spacing;
    let (rect, response) = ui.allocate_exact_size(vec2(text_width + 28.0, 32.0), if here { Sense::hover() } else { Sense::click() });
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, here, label));
    let hover = ui.ctx().animate_bool_with_time(response.id, !here && response.hovered(), 0.12);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if here { 0.12 } else { 0.05 + 0.07 * hover };
        painter.rect_filled(rect, 0, color.gamma_multiply(fill));
        let (line, glow) = if here { (color, 0.8) } else { (color.gamma_multiply(0.7 + 0.3 * hover), 0.25 + 0.6 * hover) };
        kit::paint::neon_rect(painter, rect, 1.5, line, glow);
        painter.galley(rect.center() - vec2(text_width, galley.size().y) / 2.0, galley, color);
    }
    if here {
        false
    } else {
        response.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }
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

/// The Games part of the buddy's page: a switch between the games, and the
/// chosen one with its Play button.
pub fn games_tab(ui: &mut egui::Ui, save: &IglooSave, dressed: &Dressed, opened: Opened, buddy: &str, chosen: &mut usize) -> Option<Nav> {
    if let Some(i) = game_switch(ui, *chosen) {
        *chosen = i;
        ui.ctx().request_repaint();
    }
    ui.add_space(space::M);
    let (page, name, about) = PLACES[(*chosen).min(GAMES - 1)];
    let open = opened.has(page);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 168.0), Sense::hover());
    kit::paint::neon_rect(ui.painter(), rect, 1.0, kit::accent().gamma_multiply(0.5), 0.2);
    // Not open yet: faded, with when it will be.
    let mut painter = ui.painter().clone();
    if !open {
        painter.set_opacity(0.4);
    }
    let painter = &painter;
    let icon = Rect::from_center_size(pos2(rect.left() + 84.0, rect.center().y), Vec2::splat(104.0));
    match page {
        Page::PolarPulse => {
            let color = floe_color(save, dressed);
            igloo_art::paint_floe(painter, icon.center() + vec2(0.0, 6.0), 120.0, color, Default::default());
        }
        Page::Igloo21 => igloo_art::paint_item(painter, icon, Item::CardBacks),
        Page::SnowRun => igloo_art::paint_item(painter, icon, Item::RunTrail),
        _ => brick_art::paint_icon(painter, icon.shrink(10.0), brick_art::Icon::Brick, kit::accent()),
    }
    let left = rect.left() + 168.0;
    painter.text(pos2(left, rect.top() + 38.0), Align2::LEFT_CENTER, name, text_strong(22.0), kit::pal::warm_white());
    let about = if open { about.to_owned() } else { Opened::when(page, buddy) };
    kit::paint::text_elided(painter, pos2(left, rect.top() + 68.0), &about, text(15.0), kit::pal::muted(), rect.right() - left - space::M);
    let mut nav = None;
    let button = Rect::from_min_max(pos2(left, rect.top() + 100.0), rect.max - Vec2::splat(space::M));
    ui.scope_builder(egui::UiBuilder::new().max_rect(button), |ui| {
        if kit::primary_button(ui, &format!("Play {name}"), open) {
            nav = Some(Nav::Go(page));
        }
    });
    nav
}

/// The floe has the buddy's own glow until other colours are bought.
fn floe_color(save: &IglooSave, dressed: &Dressed) -> Color32 {
    let picked = save.floe.filter(|_| save.uses(Item::FloeColours));
    art::glow_color(picked.unwrap_or(dressed.buddy.glow))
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
        assert_eq!((games.igloo.get().shells, games.igloo.get().jellies), (100, 0));
        settings.update(|s| s.buddy.days = 21);
        for _ in 0..3 {
            games.poll(settings.get(), &[], &mut notes);
        }
        assert_eq!((games.igloo.get().shells, games.igloo.get().jellies), (100 + 20 + 250, 1));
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
        for rich in [false, true] {
            let mut games = Games::new(None, &mut settings);
            if rich {
                games.igloo.update(|s| {
                    s.shells = 9000;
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
            for size in [vec2(700.0, 600.0), vec2(1300.0, 900.0)] {
                for page in [Page::Pantry, Page::SnowMarket, Page::Igloo21, Page::PolarPulse, Page::Bricks] {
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
