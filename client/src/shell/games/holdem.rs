//! Igloo Hold'em: the page, with its two sides. Solo against buddies is in
//! `solo`; the friends' table on the site is in `friends` (the table) and
//! `lobby` (between games); `felt` and `controls` draw any Hold'em table, from
//! a `TableView` and the player's `Mine`.

mod controls;
mod felt;
mod friends;
mod guide;
mod lines;
mod lobby;
mod solo;

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Solo,
    Friends,
}

#[derive(Default)]
pub struct Holdem {
    /// The side picked; until then solo, if it is open.
    side: Option<Side>,
    solo: solo::SoloTable,
    /// Its shells are settled on every page (`poll`).
    friends: friends::FriendsSide,
}

impl Holdem {
    pub fn left(&mut self) {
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
            kit::page_scroll(ui, |ui| {
                nav = header(ui, Page::Holdem, "Poker with your buddies", "Igloo Hold'em", desk.igloo.get(), &Who::of(desk.settings.get()));
                // Closer to the menu than the other pages: the table needs the room.
                ui.add_space(-space::S);
                ui.horizontal(|ui| {
                    let chosen = usize::from(side == Side::Friends);
                    if offered {
                        if let Some(picked) = kit::segmented(ui, ["Solo", "Friends' table"], chosen, [kit::accent(); 2], true) {
                            self.side = Some([Side::Solo, Side::Friends][picked]);
                            if picked == 0 {
                                self.friends.left();
                            }
                            ui.ctx().request_repaint();
                        }
                    }
                    if side == Side::Solo && opened.solo_holdem() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.solo.tools(ui, desk));
                    }
                });
                ui.add_space(space::S);
                match side {
                    Side::Friends => {
                        if let Some(go) = self.friends.show(ui, desk, friends, time) {
                            nav = Some(go);
                        }
                    }
                    Side::Solo if !opened.solo_holdem() => locked(ui, &desk.name()),
                    Side::Solo => self.solo.show(ui, desk, friends, time),
                }
            });
        });
        nav
    }

    /// Debug builds and UI testing: a solo state (`new`, `turn`, `showdown`,
    /// `won`, `lost`, `locked`).
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn preview(&mut self, state: &str, igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.side = Some(Side::Solo);
        self.solo = Default::default();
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
pub const STATES: [&str; 6] = ["new", "turn", "showdown", "won", "lost", "locked"];

/// Solo, before the day it opens.
fn locked(ui: &mut egui::Ui, buddy: &str) {
    notice(ui, "In a few days", &format!("{buddy} is still learning the rules. Solo opens in a few days."));
}

fn notice(ui: &mut egui::Ui, label: &str, words: &str) {
    ui.add_space(space::XL);
    ui.vertical_centered(|ui| {
        kit::mono_label(ui, label, 12.0, kit::accent(), 0.2);
        ui.add_space(space::S);
        ui.label(RichText::new(words).font(text(16.0)).color(kit::pal::text()));
    });
}

#[cfg(test)]
mod tests;
