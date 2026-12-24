//! The Snow Market: look at things, try them on, buy them with shells.
//!
//! Laid out on a `Fit` sheet: Pip and this month's thing over one lit line,
//! the owner's own things (`stall`), the tabs, the goods on their shelves
//! (`goods`) and the stage with the thing being looked at (`aside`, `scene`).
//! The Village tab is `village`.

use banada_core::shells::Shells;
use banada_core::{buddy::Glow, pc::days_since_1970};
use banada_ui::{
    fit::{self, Arrangement, Button, Part, Sheet, Tail},
    sprite::Pose,
};
use eframe::egui::{Align, UiBuilder};

use super::{village, *};
use crate::{
    games::{
        finishes::Thing,
        market::{self as rules, about, just_in, on_the_stall, price, Tab},
    },
    services::stall::Shelf,
    shell::buddy::{talk::Dice, tale},
};

pub(super) mod aside;
mod cards;
pub(super) mod goods;
mod month;
mod scene;
#[cfg(test)]
mod tests;

pub use scene::{name_frame, trail};

#[derive(Default)]
pub struct Market {
    tab: Tab,
    looking_at: Option<Item>,
    /// The Cards tab, and the deck looked at there.
    on_cards: bool,
    deck: Option<banada_ui::decks::Deck>,
    /// The Chips tab, and the set looked at there.
    on_chips: bool,
    chip_set: Option<banada_ui::chip_sets::ChipSet>,
    /// The last tab, which sells no `Item`s, and what is looked at there.
    on_village: bool,
    village: village::VillageTab,
    /// Pip's line, kept while the page is open.
    pip: Option<String>,
    /// A finish not bought yet that is shown on the thing looked at.
    trying: Option<u8>,
    /// Something was picked: the stage is to be brought into view.
    reveal: bool,
    /// How tall the page was last time, in units: the stage stays in sight
    /// while it scrolls.
    tall: f32,
    /// Where the stage ends when it hasn't come along.
    stage_end: f32,
    /// Debug builds: a month ("2027-03") the market takes it to be.
    #[cfg(debug_assertions)]
    month: Option<String>,
}

/// Where the columns stand, in units.
#[derive(Clone, Copy)]
pub(super) struct Columns {
    pub small: bool,
    /// The left column's width.
    pub left: f32,
    /// The stage's left edge and width, where it stands beside.
    pub aside: (f32, f32),
}

impl Columns {
    fn of(sheet: &Sheet, whole: bool) -> Columns {
        let (width, small) = (sheet.size.x, sheet.arrangement == Arrangement::Small);
        if small {
            return Columns { small, left: width, aside: (0.0, width) };
        }
        // Narrower sheets give the shelves more of it.
        let wide = if width > 2600.0 { 1000.0 } else { 720.0_f32.min(width * 0.36) };
        let left = if whole { width } else { width - wide - 60.0 };
        Columns { small, left, aside: (width - wide, wide) }
    }
}

impl Market {
    /// Open at the Village tab.
    pub fn show_village(&mut self) {
        (self.on_cards, self.on_chips, self.on_village, self.village) = (false, false, true, Default::default());
    }

    /// Open at the Cards tab, looking at `deck` (debug previews).
    #[cfg(debug_assertions)]
    pub fn show_cards(&mut self, deck: banada_ui::decks::Deck) {
        (self.on_cards, self.on_chips, self.on_village, self.deck) = (true, false, false, Some(deck));
    }

    /// Open at the Chips tab, looking at `set` (debug previews).
    #[cfg(debug_assertions)]
    pub fn show_chips(&mut self, set: banada_ui::chip_sets::ChipSet) {
        (self.on_cards, self.on_chips, self.on_village, self.chip_set) = (false, true, false, Some(set));
    }

    #[cfg(test)]
    pub(super) fn show_village_at(&mut self, sub: village::Sub) {
        self.show_village();
        self.village.open(sub);
    }

    pub fn left(&mut self) {
        (self.looking_at, self.pip, self.trying, self.reveal) = (None, None, None, false);
    }

    /// Today, for what has arrived and what rests.
    pub(super) fn today(&self) -> String {
        let today = crate::services::local_date();
        #[cfg(debug_assertions)]
        if let Some(month) = &self.month {
            return format!("{month}-{}", today.get(8..).unwrap_or("01").min("28"));
        }
        today
    }

    /// Debug builds: preview word `month-2027-03`, ui_test `do month 2027-03`.
    #[cfg(debug_assertions)]
    pub fn pretend(&mut self, month: &str) -> bool {
        let ok = month.len() == 7 && month.as_bytes()[4] == b'-' && month.bytes().filter(u8::is_ascii_digit).count() == 6;
        if ok {
            self.month = Some(month.to_owned());
        }
        ok
    }

    #[cfg(debug_assertions)]
    pub fn look_at(&mut self, item: Item) {
        (self.tab, self.looking_at) = (rules::tab(item), Some(item));
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, shelf: &Shelf) -> Option<Nav> {
        let mut nav = None;
        let today = self.today();
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            fit::bar_in_margin(ui);
            kit::page_scroll(ui, |ui| {
                let sheet = Fit::page(ui);
                sheet.walls(ui);
                let who = Who::of(desk.settings.get());
                let purse = Purse { save: desk.igloo.get(), change: None };
                nav = top_bar(ui, sheet.fit, sheet.size.x, Page::SnowMarket, &who, Some(&purse));
                self.tall = self.page(ui, &sheet, desk, shelf, &today);
                let reach = vec2(ui.available_width(), (sheet.fit.len(self.tall) - space::XL).max(0.0));
                ui.allocate_rect(Rect::from_min_size(sheet.fit.origin, reach), Sense::hover());
            });
        });
        nav
    }

    /// The page under the bar. Returns how far down it reaches, in units.
    fn page(&mut self, ui: &mut egui::Ui, sheet: &Sheet, desk: &mut Desk, shelf: &Shelf, today: &str) -> f32 {
        let fit = sheet.fit;
        let week = rules::week_of(today);
        let at = Columns::of(sheet, self.on_village && self.village.wants_the_whole_page(desk));
        let line = self.front(ui, fit, at, desk, week, today);
        let mut y = line + 18.0;
        y = super::stall::section(ui, fit, desk, shelf, today, y, at.left);
        y = self.tabs(ui, fit, at, desk, y + 8.0);

        // The words under the shelves.
        let footer = self.footer(desk, today);
        let painter = ui.painter().clone();
        let footer_tall = fit.second_line(&painter, text, 20.0, at.left, &footer) + 28.0;
        let lowest = if at.small { 0.0 } else { sheet.size.y - footer_tall - 6.0 };

        let end = if self.on_village {
            self.village.body(ui, fit, at, desk, week, y, lowest)
        } else if self.on_cards {
            self.deck_shelves(ui, sheet, at, desk, y, lowest)
        } else if self.on_chips {
            self.chip_shelves(ui, sheet, at, desk, y, lowest)
        } else {
            let save = desk.igloo.get();
            let items = self.tab.listed(save, today);
            let item = self.looking_at.filter(|i| items.contains(i)).or_else(|| items.first().copied());
            let goods: Vec<goods::Good> = items.iter().map(|&i| item_good(i, week, today, desk)).collect();
            let chosen = item.and_then(|item| items.iter().position(|&i| i == item));
            let (columns, height) = goods::shape(sheet, at, items.len(), self.tab != Tab::Corner);
            let tall = goods::tall(items.len(), columns, height);
            // In the middle of the room there is.
            let top = y + ((lowest - y - tall) / 2.0).max(0.0);
            if let Some(i) = goods::shelves(ui, fit, 0.0, top, at.left, columns, height, &goods, chosen) {
                (self.looking_at, self.trying, self.reveal) = (Some(items[i]), None, true);
            }
            top + tall
        };

        let foot = (end + 24.0).max(lowest);
        fit.two_lines(&painter, 0.0, foot, Align::Min, text, 20.0, kit::pal::muted(), at.left, &footer);
        named(ui, fit.rect(0.0, foot - 14.0, at.left, footer_tall), "market-footer", &footer);
        let mut end = foot + footer_tall;

        // The stage.
        if !self.on_village || !self.village.wants_the_whole_page(desk) {
            let (x, wide) = at.aside;
            let top = if at.small { end + 20.0 } else { 102.0 };
            // It comes along while a long list scrolls under it.
            let along = if at.small { 0.0 } else { ((ui.clip_rect().top() - fit.pos(0.0, 0.0).y) / fit.k).clamp(0.0, (self.tall - 10.0 - self.stage_end).max(0.0)) };
            // Small: all of it in one look, once scrolled to.
            let high = if at.small { (ui.clip_rect().height() / fit.k - 16.0).clamp(620.0, 1040.0) } else { sheet.size.y - top - 8.0 };
            let place = (x, top + along, wide, high);
            let bottom = if self.on_village {
                self.village.stage(ui, fit, place, desk, week)
            } else if self.on_cards {
                self.deck_stage(ui, fit, place, desk)
            } else if self.on_chips {
                self.chip_stage(ui, fit, place, desk)
            } else {
                self.item_stage(ui, fit, place, desk, week, today)
            };
            if self.reveal && at.small {
                ui.scroll_to_rect(fit.rect(x, top, wide, bottom - top), None);
            }
            self.reveal = false;
            self.stage_end = bottom - along;
            end = end.max(self.stage_end);
        }
        end + 10.0
    }

    /// Pip and this month's thing over the line. Returns where the line runs.
    #[allow(clippy::too_many_arguments)]
    fn front(&mut self, ui: &mut egui::Ui, fit: Fit, at: Columns, desk: &mut Desk, week: u64, today: &str) -> f32 {
        let painter = ui.painter().clone();
        let pip = if at.small { 180.0 } else { 230.0_f32.min(at.left * 0.17) };
        let line = self.pip.get_or_insert_with(|| tale::pip(&desk.name(), &mut Dice::default())).clone();
        let month = month::Month::of(desk, today);
        let month_wide = if at.small { at.left } else { (at.left * 0.33).clamp(400.0, 480.0) };
        let month_tall = month.as_ref().map_or(0.0, |m| m.tall(ui, fit, month_wide));

        // The title and what Pip says.
        let x = pip + 24.0;
        let beside = if at.small || month.is_none() { at.left - x } else { at.left - x - month_wide - 24.0 };
        let wide = beside.min(620.0);
        let title = if at.small { 62.0 } else { 76.0 };
        let y = 142.0;
        let rect = fit.title(&painter, x, y, Align::Min, title, wide, "Open all night");
        named(ui, rect, "title", "Open all night");
        let bubble_y = y + 54.0;
        let bubble = fit.bubble(&painter, x, bubble_y, wide, 24.0, kit::pal::mint(), Tail::Left, "Pip", &line);
        named(ui, bubble, "pip-says", &format!("Pip: {line}"));
        let under_words = (bubble.bottom() - fit.origin.y) / fit.k + 34.0;

        let line_y = if at.small { under_words + month_tall + if month.is_some() { 24.0 } else { 0.0 } } else { under_words.max(month_tall + 130.0).max(364.0) };
        fit.ledge(&painter, 0.0, at.left, line_y, kit::pal::mint());
        let moves = desk.moves && kit::smooth::watched(ui.ctx());
        if moves {
            kit::smooth::next(ui.ctx());
        }
        let time = ui.input(|i| i.time);
        let foot = if at.small { under_words - 6.0 } else { line_y + 6.0 };
        igloo_art::paint_pip(&painter, "idle", time, moves, fit.pos(pip * 0.5, foot), fit.len(if at.small { 9.0 } else { 10.0 }));

        if let Some(month) = month {
            let (mx, my) = if at.small { (0.0, under_words) } else { (at.left - month_wide, line_y - month_tall - 10.0) };
            month.show(ui, fit, desk, week, today, Rect::from_min_size(pos2(mx, my), vec2(month_wide, month_tall)));
        }
        line_y
    }

    /// The tabs, and the village's own beside them. Returns where the
    /// page goes on.
    fn tabs(&mut self, ui: &mut egui::Ui, fit: Fit, at: Columns, desk: &Desk, y: f32) -> f32 {
        let labels: Vec<&str> = Tab::ALL.iter().map(|t| t.label()).chain(["Cards", "Chips", "Village"]).collect();
        let chosen = match (self.on_cards, self.on_village) {
            (true, _) => Tab::ALL.len(),
            (_, true) => Tab::ALL.len() + 2,
            _ if self.on_chips => Tab::ALL.len() + 1,
            _ => Tab::ALL.iter().position(|&t| t == self.tab).unwrap_or(0),
        };
        let wide = 860.0_f32.min(at.left);
        if let Some(i) = fit.segmented(ui, fit.rect(0.0, y, wide, 54.0), &labels, chosen) {
            match Tab::ALL.get(i) {
                Some(&tab) => (self.tab, self.looking_at, self.on_cards, self.on_chips, self.on_village) = (tab, None, false, false, false),
                None if i == Tab::ALL.len() => (self.on_cards, self.on_chips, self.on_village, self.deck) = (true, false, false, desk.igloo.get().deck),
                None if i == Tab::ALL.len() + 1 => (self.on_cards, self.on_chips, self.on_village, self.chip_set) = (false, true, false, desk.igloo.get().chip_set),
                None => (self.on_cards, self.on_chips, self.on_village, self.village) = (false, false, true, Default::default()),
            }
            self.trying = None;
            ui.ctx().request_repaint();
        }
        if !self.on_village {
            return y + 70.0;
        }
        let beside = (wide + 26.0, y + 27.0);
        self.village.subs(ui, fit, desk, at.left, beside) + 16.0
    }

    /// What is said under the shelves.
    fn footer(&self, desk: &Desk, today: &str) -> String {
        let mut words = String::new();
        if self.on_village && self.village.on_the_spot() {
            words.push_str("Friends see the two you put out last. ");
        }
        if self.on_cards {
            words.push_str("Your deck is used in Igloo 21, Igloo Hold'em and the hands of the day. ");
        }
        if self.on_chips {
            words.push_str("Your chips are used in Igloo 21. ");
        }
        if !self.on_village && !self.on_cards && !self.on_chips && self.tab == Tab::Corner {
            words.push_str("Everything you put out stands in your yard. Arrange, on Home, moves it around. ");
        }
        // Weeks turn on Mondays; 1970 began on a Thursday.
        let left = days_since_1970(today).map_or(7, |d| 7 - (d + 3) % 7);
        let when = if left == 1 { "tomorrow".to_owned() } else { format!("in {left} days") };
        words.push_str(&format!("Some items for sale change every Monday ({when}). Nothing is ever gone for good, and shells can't be bought with real money."));
        if Opened::of(&desk.settings.get().buddy).has(Page::SnowMarket) && rules::next_month(today) {
            words.push_str(" Next month: Mr. Walrus is carving something.");
        }
        words
    }

    /// The thing looked at on the Wear, corner or games tab.
    #[allow(clippy::too_many_arguments)]
    fn item_stage(&mut self, ui: &mut egui::Ui, fit: Fit, place: (f32, f32, f32, f32), desk: &mut Desk, week: u64, today: &str) -> f32 {
        let items = self.tab.listed(desk.igloo.get(), today);
        let Some(item) = self.looking_at.filter(|i| items.contains(i)).or_else(|| items.first().copied()) else { return place.1 };
        let save = desk.igloo.get();
        let on = in_use(item, desk);
        let subject = aside::Subject {
            name: item.label(),
            words: about(item),
            thing: Some(Thing::Item(item)),
            owned: save.owned.contains(&item),
            on_stall: on_the_stall(item, week, today),
            price: price(item).into(),
            toggle: match (item.is_worn(), on) {
                (true, true) => "Take it off",
                (true, false) => "Put it on",
                (false, true) => "Put it away",
                (false, false) => "Put it out",
            },
            floe: item == Item::FloeColours && on,
        };
        let finish = self.trying;
        let (bottom, act) = aside::show(ui, fit, place, desk, &subject, finish, |ui, painter, rect, desk| scene::item(ui, painter, rect, item, desk, finish));
        match act {
            Some(aside::Act::Buy) => {
                if desk.igloo.update(|s| rules::buy(s, item, week, today)) && item.is_worn() {
                    put_on(desk.settings, item);
                }
            }
            Some(aside::Act::Toggle) => {
                if !item.is_worn() {
                    desk.igloo.update(|s| rules::toggle(s, item));
                } else if on {
                    desk.settings.update(|s| s.buddy.wear = None);
                } else {
                    put_on(desk.settings, item);
                }
            }
            Some(aside::Act::Try(n)) => self.trying = n,
            Some(aside::Act::Floe(glow)) => desk.igloo.update(|s| s.floe = Some(glow)),
            None => {}
        }
        bottom
    }
}

/// Words that screen readers and tests can find.
pub(super) fn named(ui: &mut egui::Ui, rect: Rect, salt: &str, words: &str) {
    let response = ui.interact(rect, ui.scope_id().with(("named", salt)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

/// A place of its own for buttons whose names are used elsewhere too.
pub(super) fn own(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug) -> egui::Ui {
    ui.new_child(UiBuilder::new().id_salt(salt).max_rect(ui.max_rect()))
}

/// Is it in use (worn, standing outside, or switched on)?
fn in_use(item: Item, desk: &Desk) -> bool {
    if item.is_worn() { desk.settings.get().buddy.wear == Some(item) } else { desk.igloo.get().uses(item) }
}

/// One thing on the stall's shelves.
fn item_good<'a>(item: Item, week: u64, today: &str, desk: &Desk) -> goods::Good<'a> {
    let save = desk.igloo.get();
    let owned = save.owned.contains(&item);
    let state = if in_use(item, desk) {
        if item.is_worn() { goods::State::Wearing } else { goods::State::InUse }
    } else if owned {
        goods::State::Yours
    } else if !on_the_stall(item, week, today) {
        goods::State::Resting
    } else {
        goods::State::Price { words: Shells::from(price(item)).short(), can: save.shells >= price(item), back: just_in(item, week, today) }
    };
    let finish = finishes::shown(&save.finishes, Thing::Item(item));
    let art = Box::new(move |painter: &Painter, rect: Rect| {
        kit::finish::paint(painter, finish, None, |p| igloo_art::paint_item(p, rect, item));
    });
    goods::Good { name: item.label(), state, art }
}
