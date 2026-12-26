//! The Snow Market: a village at night with seven tabs standing on it, two rows
//! of slots under it, and beside the thing looked at one panel with its words
//! and its button. The empty slots are meant to be seen: more is coming.
//!
//! `pick` is what can stand in a slot, `told` what is said about it and what
//! its button does, `slots` the tabs and the rows, `panel` the words and the
//! button, `stage` the village.

use banada_core::{pc::days_since_1970, shells::Shells};
use banada_ui::{
    fit,
    pieces::{Shape, Size},
};
use eframe::egui::UiBuilder;

use super::*;
use crate::{
    games::market as rules,
    services::stall::Shelf,
    shell::buddy::{talk::Dice, tale},
};

mod cards;
mod panel;
mod pick;
mod pots;
mod slots;
mod stage;
#[cfg(test)]
mod tests;
mod told;

use pick::Pick;
pub use stage::trail;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Tab {
    #[default]
    New,
    Wear,
    Corner,
    Games,
    /// The prestige camos, earned and never sold.
    Camos,
    Village,
    Together,
}

impl Tab {
    const ALL: [Tab; 7] = [Tab::New, Tab::Wear, Tab::Corner, Tab::Games, Tab::Camos, Tab::Village, Tab::Together];

    fn label(self) -> &'static str {
        match self {
            Tab::New => "New",
            Tab::Wear => "Wear",
            Tab::Corner => "Buddy corner",
            Tab::Games => "Games",
            Tab::Camos => "Camos",
            Tab::Village => "Village",
            Tab::Together => "Together",
        }
    }
}

pub struct Market {
    tab: Tab,
    /// What is on the stage; `None`: the tab's first thing.
    pick: Option<Pick>,
    /// A finish not bought yet that is shown on it.
    trying: Option<u8>,
    /// Which of the amounts to chip in is chosen.
    amount: usize,
    /// Pip's line, kept until another tab is opened.
    pip: Option<String>,
    /// The frame looked at, for the buddy's sign on the post.
    frame: Option<Item>,
    /// Debug builds: a month ("2027-03") the market takes it to be.
    #[cfg(debug_assertions)]
    month: Option<String>,
}

impl Default for Market {
    fn default() -> Self {
        Market {
            tab: Tab::New,
            pick: None,
            trying: None,
            amount: 1,
            pip: None,
            frame: None,
            #[cfg(debug_assertions)]
            month: None,
        }
    }
}

/// The days that things go by.
#[derive(Clone, Copy)]
struct Now<'a> {
    today: &'a str,
    week: u64,
}

impl Market {
    fn open(&mut self, tab: Tab, pick: Option<Pick>) {
        (self.tab, self.pick, self.trying, self.pip) = (tab, pick, None, None);
    }

    /// Open at the village's things.
    pub fn show_village(&mut self) {
        self.open(Tab::Village, None);
    }

    /// Open at the cards, looking at `deck` (debug previews).
    #[cfg(debug_assertions)]
    pub fn show_cards(&mut self, deck: banada_ui::decks::Deck) {
        self.open(Tab::Games, Some(Pick::Deck(Some(deck))));
    }

    /// Open at the chips, looking at `set` (debug previews).
    #[cfg(debug_assertions)]
    pub fn show_chips(&mut self, set: banada_ui::chip_sets::ChipSet) {
        self.open(Tab::Games, Some(Pick::Chips(Some(set))));
    }

    /// Open at `item` (debug previews).
    #[cfg(debug_assertions)]
    pub fn look_at(&mut self, item: Item) {
        let tab = match rules::tab(item) {
            rules::Tab::Wear | rules::Tab::Tags => Tab::Wear,
            rules::Tab::Corner => Tab::Corner,
            rules::Tab::Games => Tab::Games,
        };
        self.open(tab, Some(Pick::Item(item)));
    }

    pub fn left(&mut self) {
        (self.pick, self.trying, self.pip, self.frame) = (None, None, None, None);
    }

    /// The frame being looked at: the buddy's sign wears it meanwhile.
    pub fn frame_looked_at(&self) -> Option<Item> {
        self.frame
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

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, shelf: &Shelf) -> Option<Nav> {
        let mut nav = None;
        let today = self.today();
        let now = Now { today: &today, week: rules::week_of(&today) };
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            let size = Size::at(ui);
            fit::bar_in_margin(ui);
            kit::page_scroll(ui, |ui| {
                let sheet = Fit::page(ui);
                let who = Who::of(desk.settings.get());
                let purse = Purse { save: desk.igloo.get(), change: None };
                nav = top_bar(ui, sheet.fit, sheet.size.x, Page::SnowMarket, &who, Some(&purse));
                let bar = sheet.fit.len(bar_height(sheet.size.x));
                let start = ui.cursor().min;
                let room = Rect::from_min_max(start + vec2(0.0, bar + size.px(18.0)), pos2(ui.max_rect().right(), ui.clip_rect().bottom()));
                let end = self.page(ui, size, room, desk, shelf, now);
                ui.allocate_rect(Rect::from_min_max(start, pos2(room.right(), end - space::XL)), Sense::hover());
            });
        });
        nav
    }

    /// Everything under the bar: at least as tall as `room`, or taller where
    /// that is too low for it. Returns how far down it reaches, in points.
    fn page(&mut self, ui: &mut egui::Ui, size: Size, room: Rect, desk: &mut Desk, shelf: &Shelf, now: Now) -> f32 {
        let (narrow, tiny) = (size.narrow(), size.shape == Shape::Tiny);
        let px = |units: f32| size.px(units);
        let rows = pick::rows(self.tab, desk, shelf, now);
        let picked = self.pick.clone().filter(|p| rows.iter().any(|r| r.picks.contains(p))).or_else(|| rows.iter().flat_map(|r| &r.picks).next().cloned());
        self.frame = match picked {
            Some(Pick::Item(item)) if item.is_frame() => Some(item),
            _ => None,
        };

        let grid = slots::Grid::of(size, room.width(), &rows);
        let tabs = px(if narrow { 54.0 } else { 66.0 });
        let (gap, foot) = if narrow { (px(14.0), px(14.0)) } else { (px(22.0), px(22.0)) };
        let below = gap + grid.tall() + foot;

        let panel = picked.as_ref().map(|pick| {
            let told = told::of(pick, desk, shelf, now, self.trying, self.amount);
            let wide = if tiny { room.width() } else { px(if narrow { 330.0 } else if size.shape == Shape::Vast { 520.0 } else { 430.0 }) };
            panel::Panel::lay(ui, size, wide, pick, told)
        });
        let needs = panel.as_ref().map_or(0.0, |p| p.height());
        let margin = px(if narrow { 20.0 } else { 32.0 });
        let (least, under) = if tiny { (px(330.0), needs + px(14.0)) } else { ((needs + margin).max(px(360.0)), 0.0) };
        let top = room.top() + tabs;
        let height = (room.bottom() - top - below - under).max(least);
        let scene = Rect::from_min_size(pos2(room.left(), top), vec2(room.width(), height));

        // The panel's place decides where the thing stands.
        let place = panel.as_ref().map(|p| {
            let wide = p.width();
            if tiny {
                Rect::from_min_size(pos2(scene.left(), scene.bottom() + px(14.0)), vec2(wide, needs))
            } else {
                let right = scene.right() - px(if narrow { 14.0 } else { 28.0 });
                Rect::from_min_size(pos2(right - wide, scene.center().y - needs / 2.0), vec2(wide, needs))
            }
        });
        let pip = self.pip.get_or_insert_with(|| tale::pip(&desk.name(), &mut Dice::default())).clone();
        stage::show(ui, size, scene, place.filter(|_| !tiny), picked.as_ref(), self.trying, desk, shelf, &pip);
        if let Some(tab) = slots::tabs(ui, size, Rect::from_min_size(room.min, vec2(room.width(), tabs)), self.tab, desk) {
            self.open(tab, None);
            desk.village.read();
            ui.ctx().request_repaint();
        }
        if let (Some(panel), Some(place), Some(pick)) = (panel, place, &picked) {
            match panel.show(ui, place, desk) {
                Some(panel::Pressed::Try(n)) => self.trying = n,
                Some(panel::Pressed::Amount(n)) => {
                    self.amount = n;
                    desk.village.read();
                }
                Some(panel::Pressed::Do(act)) => {
                    act.go(pick, desk, shelf, now);
                    // What was bought elsewhere stays on the stage.
                    self.pick = picked.clone();
                    self.trying = None;
                    ui.ctx().request_repaint();
                }
                None => {}
            }
        }
        let y = scene.bottom() + under + gap;
        if let Some(pick) = grid.show(ui, size, pos2(room.left(), y), &rows, picked.as_ref(), desk, shelf, now) {
            (self.pick, self.trying) = (Some(pick), None);
            desk.village.read();
            ui.ctx().request_repaint();
        }
        y + grid.tall() + foot
    }
}

/// Words that screen readers and tests can find.
fn named(ui: &mut egui::Ui, rect: Rect, salt: &str, words: &str) {
    let response = ui.interact(rect, ui.scope_id().with(("named", salt)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

/// A place of its own for buttons whose names are used elsewhere too.
fn own(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, rect: Rect) -> egui::Ui {
    ui.new_child(UiBuilder::new().id_salt(salt).max_rect(rect))
}
