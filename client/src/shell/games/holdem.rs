//! Igloo Hold'em: the page, with its two sides. Solo against buddies is in
//! `solo`; the friends' table on the site is in `friends` (the table) and
//! `lobby` (between games); `felt` and `controls` draw any Hold'em table, from
//! a `TableView` and the player's `Mine`, and `words` says what it says. While
//! a game is on, the page is a stage (`tabletop`): no scrolling and no menu.

mod controls;
mod felt;
mod friends;
mod guide;
mod lesson;
mod lines;
mod lobby;
mod solo;
mod words;

use crate::shell::presence::Scene;
use super::{
    tabletop::{self as tt, Top, TopRow},
    *,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Solo,
    Friends,
}

#[derive(Default)]
pub struct Holdem {
    /// The side picked; until then solo, if it is open.
    side: Option<Side>,
    /// The list of hands is open: as it was left while the page is open.
    list: bool,
    solo: solo::SoloTable,
    /// Its shells are settled on every page (`poll`).
    friends: friends::FriendsSide,
}

impl Holdem {
    /// Where the page is, for Discord.
    pub(super) fn scene(&self) -> Scene {
        if !self.friends.on_screen() {
            return Scene::Holdem;
        }
        let (friends, taken) = self.friends.company();
        Scene::HoldemFriends { friends, taken, seats: banada_core::holdem::SEATS }
    }

    pub fn left(&mut self) {
        self.list = false;
        self.solo = Default::default();
        self.friends.left();
    }

    /// The window went to the tray: the seat at the friends' table plays itself.
    pub fn hidden(&mut self) {
        self.friends.left();
    }

    /// The friends' table is on screen.
    pub fn at_friends_table(&self) -> bool {
        self.friends.on_screen()
    }

    /// Every frame, on any page and in the tray. True: someone sits at the
    /// table whom `friends` doesn't have yet.
    pub fn poll(&mut self, ctx: &egui::Context, friends: &[Friend], igloo: &mut Igloo, notes: &mut Notifications) -> bool {
        self.friends.poll(ctx, igloo, notes);
        self.friends.stranger(friends)
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<Nav> {
        let opened = Opened::of(&desk.settings.get().buddy);
        // Until signing in is set up, only solo shows (once it is open).
        let offered = crate::shell::sign_in::offered(desk.settings.get()) || !opened.solo_holdem();
        let side = self.side.filter(|_| offered).unwrap_or(if opened.solo_holdem() { Side::Solo } else { Side::Friends });
        // The table moves on only while it is on screen.
        let time = ui.input(|i| i.time);
        if side == Side::Solo && opened.solo_holdem() {
            self.solo.advance(ui.ctx(), desk, friends);
        }
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            let stage = tt::Stage::new(ui.ctx(), ui.max_rect());
            let playing = side == Side::Solo && opened.solo_holdem() && self.solo.playing(desk);
            let learning = side == Side::Solo && opened.solo_holdem() && solo::SoloTable::learning(desk);
            // What the purse has to do with this table.
            let note = match side {
                Side::Solo if playing => Some("not used here, this table has its own chips".to_owned()),
                Side::Solo => None,
                Side::Friends => self.friends.purse_note(desk.igloo.get(), stage.small),
            };
            let note = note.as_deref().map(|n| if n.starts_with(super::purse::UNUSED) { super::purse::UNUSED } else { n });
            let row = TopRow {
                title: "Igloo Hold'em",
                modes: if offered { &[("Solo", "Solo"), ("Friends' table", "Friends")] } else { &[] },
                chosen: usize::from(side == Side::Friends),
                right: if learning { Some("Skip") } else { (playing && !self.solo.leaving()).then_some("Leave game") },
                also: tt::room_sound(desk.settings),
                save: desk.igloo.get(),
                note: note.map(|n| (n, kit::pal::muted())),
                book: None,
            };
            match tt::top_row(ui, &stage, &row, desk.moves) {
                Some(Top::AllGames) => nav = Some(Nav::Go(Page::GameNight)),
                Some(Top::Mode(picked)) => {
                    self.side = Some([Side::Solo, Side::Friends][picked]);
                    if picked == 0 {
                        self.friends.left();
                    }
                    ui.ctx().request_repaint();
                }
                Some(Top::Right) if learning => solo::SoloTable::learned(ui, desk),
                Some(Top::Right) => {
                    self.solo.ask_to_leave();
                    ui.ctx().request_repaint();
                }
                Some(Top::Also(_)) => {
                    tt::turn_room_sound(desk.settings);
                    ui.ctx().request_repaint();
                }
                Some(Top::Book) | None => {}
            }
            match side {
                Side::Friends => {
                    if let Some(go) = self.friends.show(ui, desk, friends, &mut self.list, time) {
                        nav = Some(go);
                    }
                }
                Side::Solo if !opened.solo_holdem() => below(ui, &stage, |ui, page| locked(ui, page, &desk.name())),
                Side::Solo => {
                    if let Some(go) = self.solo.show(ui, desk, friends, &mut self.list, time) {
                        nav = Some(go);
                    }
                }
            }
        });
        nav
    }

    /// Debug builds and UI testing: a solo state (`new`, `turn`, `showdown`,
    /// `won`, `lost`, `locked`, `lesson` or `lesson1` to `lesson5`).
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn preview(&mut self, state: &str, igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.side = Some(Side::Solo);
        self.solo = Default::default();
        if let Some(step) = state.strip_prefix("lesson") {
            self.solo.lesson_at(step.parse::<usize>().unwrap_or(1).saturating_sub(1));
        }
        solo::set_up(state, igloo, settings, friends);
    }

    /// Debug builds and UI testing: the friends' table in one of the fake
    /// site's states (`services::holdem::fake`), or `live`.
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn preview_friends(&mut self, state: &str, igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.side = Some(Side::Friends);
        self.friends = Default::default();
        self.friends.preview(state, igloo, settings, friends);
    }
}

/// The states `do poker` knows.
#[cfg(feature = "ui-testing")]
pub const STATES: [&str; 7] = ["new", "turn", "showdown", "won", "lost", "locked", "lesson"];

/// The page under the top row, where no table is being played on: it grows
/// with the window, and scrolls.
fn below<R>(ui: &mut egui::Ui, stage: &tt::Stage, add: impl FnOnce(&mut egui::Ui, &tt::Stage) -> R) -> R {
    let all = ui.max_rect();
    let top = stage.raised(all.top()).at(0.0, stage.pick(130.0, 56.0)).y.max(all.top());
    let rect = Rect::from_min_max(pos2(all.left(), top), all.max);
    tt::on_page(ui, rect, vec2(760.0, 660.0), "holdem-below", add)
}

/// Solo, before the day it opens.
fn locked(ui: &mut egui::Ui, page: &tt::Stage, buddy: &str) {
    notice(ui, page, "In a few days", &format!("{buddy} is still learning the rules. Solo opens in a few days."));
}

fn notice(ui: &mut egui::Ui, page: &tt::Stage, label: &str, words: &str) {
    tt::column(ui, page, 640.0, |ui| {
        tt::heading(ui, page, label, kit::accent());
        tt::gap(ui, page, 8.0);
        tt::say(ui, page, words, 20.0, kit::pal::text());
    });
}

#[cfg(test)]
mod tests;
