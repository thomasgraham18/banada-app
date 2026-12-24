//! The buddy's own page. A slim bar of places with the purse, and four tabs:
//! Today (`today`: its card between the ages behind it and the walk ahead),
//! Story (`story_tab`), Collection (`collection`) and About (`about`). Today and
//! Collection are laid out in the drawings' units (`kit::fit`).

mod about;
mod card;
mod collection;
mod doors;
mod nearly;
mod shelves;
mod story_tab;
mod tiles;
mod today;
mod walk;
mod won;

use banada_core::{buddy::Friend, village::Decor};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::{self, Arrangement, Fit, Sheet},
    mono_bold,
    sprite::Pose,
};
use eframe::egui::{self, Align, Color32, Sense};

use super::{lineup::You, *};
use crate::{
    services::{friends::Friends, settings::BuddySave},
    shell::wrapped::Shelf,
};

/// The parts of the page.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Today,
    Story,
    Collection,
    About,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Today, Tab::Story, Tab::Collection, Tab::About];

    fn label(self) -> &'static str {
        match self {
            Tab::Today => "Today",
            Tab::Story => "Story",
            Tab::Collection => "Collection",
            Tab::About => "About",
        }
    }
}

/// Where the tabs stand under the bar, and how tall they are, in units.
const TABS_Y: f32 = 104.0;
const TABS_Y_SMALL: f32 = 80.0;
const TABS_TALL: f32 = 48.0;

/// What the parts of the page are drawn from.
struct Me<'a> {
    save: BuddySave,
    dressed: Dressed,
    opened: Opened,
    igloo: &'a IglooSave,
    friends: &'a Friends,
}

impl Me<'_> {
    /// The friend's buddy called `name`, if one is in the lineup.
    fn pal(&self, name: &str) -> Option<&Friend> {
        self.friends.others().iter().find(|f| f.card.name == name)
    }
}

impl BuddyUi {
    /// The page was left: a name not yet chosen is forgotten.
    pub fn left_page(&mut self) {
        self.all_guests = false;
        self.tab = Tab::Today;
        self.rename = None;
        self.thaw = None;
        self.rerolling = false;
    }

    /// `you`: the player as friends get them (`lineup::you`).
    pub fn page(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut SettingsStore,
        friends: &Friends,
        igloo: &IglooSave,
        shelf: Shelf,
        you: Option<You>,
    ) -> Option<Nav> {
        let mut nav = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                fit::bar_in_margin(ui);
                kit::page_scroll(ui, |ui| {
                    let sheet = Fit::page(ui);
                    sheet.walls(ui);
                    // For the tabs that flow (Story and About): as large as the drawn ones.
                    let by = (sheet.fit.k / fit::USUAL).max(0.8);
                    let me = Me {
                        save: settings.get().buddy.clone(),
                        dressed: of(settings.get()),
                        opened: Opened::of(&settings.get().buddy),
                        igloo,
                        friends,
                    };
                    let width = sheet.size.x;
                    let who = games::Who::of(settings.get());
                    let purse = games::Purse {
                        save: igloo,
                        change: None,
                    };
                    nav = games::top_bar(ui, sheet.fit, width, Page::Buddy, &who, Some(&purse));
                    nav = self.tabs(ui, &sheet).or(nav.take());
                    // How far down the page reaches, in units.
                    let tall = match self.tab {
                        Tab::Today => {
                            let (chosen, tall) =
                                today::show(self, ui, &sheet, &me, settings, you.as_ref());
                            nav = chosen.or(nav.take());
                            Some(tall)
                        }
                        Tab::Collection => {
                            let (chosen, tall) =
                                collection::show(self, ui, &sheet, &me, settings, shelf);
                            nav = chosen.or(nav.take());
                            Some(tall)
                        }
                        Tab::Story | Tab::About => None,
                    };
                    match tall {
                        // From the page's top, wherever the parts left the cursor;
                        // the scroll area adds its own margin under the page.
                        Some(tall) => {
                            let reach = vec2(
                                ui.available_width(),
                                (sheet.fit.len(tall) - space::XL).max(0.0),
                            );
                            ui.allocate_rect(
                                Rect::from_min_size(sheet.fit.origin, reach),
                                Sense::hover(),
                            );
                        }
                        // These two flow under the tabs.
                        None => {
                            ui.allocate_exact_size(
                                vec2(
                                    ui.available_width(),
                                    sheet.fit.len(tabs_y(&sheet) + TABS_TALL) + space::L,
                                ),
                                Sense::hover(),
                            );
                            // As wide as the sheet, and where it stands.
                            let beside = sheet.fit.len(sheet.beside).round();
                            let column = ui.available_rect_before_wrap().shrink2(vec2(beside, 0.0));
                            ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                                if self.tab == Tab::Story {
                                    story_tab::show(ui, &me, by);
                                } else {
                                    about::show(
                                        self,
                                        ui,
                                        &me,
                                        settings,
                                        friends.taken_if_heard(),
                                        by,
                                    );
                                }
                            });
                        }
                    }
                });
            });
        nav
    }

    /// The tabs under the bar; the Collection says what it is beside them.
    fn tabs(&mut self, ui: &mut egui::Ui, sheet: &Sheet) -> Option<Nav> {
        let (fit, y) = (sheet.fit, tabs_y(sheet));
        let wide = match (sheet.arrangement, self.tab) {
            (Arrangement::Small, _) => 520.0,
            // A little of the gap before the card too, for small windows.
            (Arrangement::Full, Tab::Today) => today::left_width(sheet) + 20.0,
            (Arrangement::Full, _) => 580.0,
        };
        let names = Tab::ALL.map(Tab::label);
        if let Some(i) = fit.segmented(
            ui,
            fit.rect(0.0, y, wide, TABS_TALL),
            &names,
            self.tab as usize,
        ) {
            self.tab = Tab::ALL[i];
            ui.ctx().request_repaint();
        }
        None
    }
}

fn tabs_y(sheet: &Sheet) -> f32 {
    if sheet.arrangement == Arrangement::Small {
        TABS_Y_SMALL
    } else {
        TABS_Y
    }
}

/// A small spaced label in capitals, its middle at `y`, that names itself to
/// scripts.
fn heading(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, color: Color32, words: &str) {
    let rect = fit.label(ui.painter(), x, y, Align::Min, 16.0, color, words);
    let response = ui.interact(rect, ui.scope_id().with(("heading", words)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

/// Words that can be clicked, ending at `x`. True when they were.
fn link(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, color: Color32, words: &str) -> bool {
    let rect = fit.label(ui.painter(), x, y, Align::Max, 16.0, color, words);
    let response = ui.interact(
        rect.expand(fit.len(8.0)),
        ui.scope_id().with(("link", words)),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    if response.hovered() {
        ui.painter()
            .hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, color));
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A buddy without its aura, `size` points square, standing on `foot`: how it
/// is drawn everywhere on the page but on its card.
fn alone(painter: &egui::Painter, d: &Dressed, foot: egui::Pos2, size: f32, pose: Pose) {
    art::paint_buddy(painter, d, standing(d, foot, size), size, pose);
}

/// "Three", "Ten"; above ten in figures.
fn in_words(n: u32) -> String {
    const WORDS: [&str; 11] = [
        "No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
    ];
    WORDS
        .get(n as usize)
        .map_or_else(|| n.to_string(), |w| (*w).to_owned())
}

/// What is out at the player's own spot.
fn own_spot(igloo: &IglooSave) -> Vec<Decor> {
    igloo.village.spot()
}

/// "22 Dec 2026", from "2026-12-22".
pub(in crate::shell) fn day_words(day: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut parts = day.split('-');
    let (year, month, day) = (
        parts.next()?,
        parts.next()?.parse::<usize>().ok()?,
        parts.next()?.parse::<u32>().ok()?,
    );
    Some(format!(
        "{day} {} {year}",
        MONTHS.get(month.checked_sub(1)?)?
    ))
}

/// Mono figures that keep their place, their middle at `y`.
#[allow(clippy::too_many_arguments)]
fn figures(
    fit: Fit,
    painter: &egui::Painter,
    x: f32,
    y: f32,
    align: Align,
    units: f32,
    color: Color32,
    words: &str,
) -> egui::Rect {
    fit.text(painter, x, y, align, mono_bold, units, color, words)
}

#[cfg(test)]
mod tests;
