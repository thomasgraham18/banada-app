//! The game room's side pages: the boards, and Thaw & Order's list.

use std::{collections::BTreeMap, sync::mpsc::Receiver};

use banada_core::{
    buddy::Friend,
    talk::{Tally, TalkAnswer},
};
use banada_ui::{self as kit, space, text, text_strong};
use eframe::egui::{self, pos2, vec2, Align2, RichText, Sense};

use super::{super::{pick_box, Desk}, lines, talk};
use crate::{
    services::talk::fetch_board,
    shell::buddy::{self, lineup},
};

/// The picker: a game's id, and `""` for all of them together.
const PICKS: [&str; 9] = ["", "chess", "board", "fourinarow", "fleet", "dice", "cards", "draw", "holdem"];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Open {
    #[default]
    Tables,
    Boards,
    Rulings,
}

#[derive(Default)]
pub struct Side {
    open: Open,
    pick: &'static str,
    /// The boards asked for since the page was opened (`None`: no answer).
    got: BTreeMap<&'static str, Option<TalkAnswer>>,
    asking: Option<(&'static str, Receiver<Option<TalkAnswer>>)>,
    /// Thaw & Order, kept up to date by the shell (`App::talk_news`).
    pub rulings: Vec<talk::Ruling>,
    /// UI testing: made-up boards.
    #[cfg(feature = "ui-testing")]
    pub fake: bool,
}

impl Side {
    pub fn open_rulings(&mut self) {
        self.open = Open::Rulings;
    }

    /// Is Thaw & Order's list what the game room shows?
    pub fn reading(&self) -> bool {
        self.open == Open::Rulings
    }

    /// Back to the tables.
    pub fn close(&mut self) {
        self.open = Open::Tables;
        self.got.clear();
    }

    /// Over the tables: the two ways in. Or one of the pages, and true.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, desk: &Desk, friends: &[Friend]) -> bool {
        if self.open == Open::Tables {
            ui.horizontal(|ui| {
                if kit::secondary_button(ui, "Boards", true) {
                    self.got.clear();
                    self.open = Open::Boards;
                }
                if kit::secondary_button(ui, "Thaw & Order", true) {
                    self.open = Open::Rulings;
                }
            });
            ui.add_space(space::M);
            return false;
        }
        if kit::secondary_button(ui, "All tables", true) {
            self.close();
        }
        ui.add_space(space::M);
        match self.open {
            Open::Rulings => {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                talk::list(ui, &self.rulings, now);
            }
            Open::Boards => self.boards(ui, desk, friends),
            Open::Tables => {}
        }
        true
    }

    fn boards(&mut self, ui: &mut egui::Ui, desk: &Desk, friends: &[Friend]) {
        kit::section_label(ui, "Boards");
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            for id in PICKS {
                let name = if id.is_empty() { "All games" } else { lines::title(id).unwrap_or(id) };
                let galley = ui.painter().layout_no_wrap(name.to_owned(), text_strong(13.0), kit::pal::text());
                let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 30.0), Sense::hover());
                if pick_box(ui, rect, id, name, self.pick == id, true).clicked() {
                    self.pick = id;
                }
                ui.painter().galley(rect.center() - galley.size() / 2.0, galley, kit::pal::text());
            }
        });
        ui.add_space(space::M);
        self.hear(ui.ctx(), desk, friends);
        let muted = |ui: &mut egui::Ui, words: &str| {
            ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::muted()));
        };
        let answer = match self.got.get(self.pick) {
            None => return muted(ui, "Asking the Walrus..."),
            Some(None) => {
                muted(ui, "The server didn't answer. The boards are kept there.");
                if kit::secondary_button(ui, "Try again", true) {
                    self.got.remove(self.pick);
                }
                return;
            }
            Some(Some(answer)) => answer,
        };
        let me = buddy::key(desk.settings.get());
        // A key that isn't in the lineup is left out.
        let named = |rows: &[Tally]| -> Vec<(String, u32)> {
            rows.iter()
                .filter_map(|row| {
                    if row.key == me {
                        return Some(("You".to_owned(), row.wins));
                    }
                    friends.iter().find(|f| f.key == row.key).map(|f| (lineup::owner(f).to_owned(), row.wins))
                })
                .collect()
        };
        let (holder, columns) = match (&answer.board, &answer.all) {
            (Some(board), _) => {
                let holder = board.holder.as_ref().and_then(|key| named(&[Tally { key: key.clone(), wins: 0 }]).pop()).map(|h| h.0);
                (holder, [("Wins this month", named(&board.month)), ("Wins all time", named(&board.all))])
            }
            (None, Some(all)) => (None, [("Wins this month", named(&all.month)), ("Game Nights won", named(&all.nights))]),
            (None, None) => return muted(ui, "No board for this one yet."),
        };
        if columns.iter().all(|c| c.1.is_empty()) {
            return muted(ui, "Nobody has won here yet. The first name on the board is up for grabs.");
        }
        if let Some(holder) = holder {
            let words = if holder == "You" { "You hold the trophy.".to_owned() } else { format!("{holder} holds the trophy.") };
            ui.label(RichText::new(words).font(text_strong(15.0)).color(kit::pal::amber()));
            ui.add_space(space::S);
        }
        ui.columns(2, |both| {
            for (ui, (title, rows)) in both.iter_mut().zip(&columns) {
                kit::card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    kit::mono_label(ui, title, 11.0, kit::accent(), 0.16);
                    ui.add_space(space::XS);
                    if rows.is_empty() {
                        muted(ui, "Nobody yet.");
                    }
                    for (i, (name, wins)) in rows.iter().enumerate() {
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
                        let painter = ui.painter();
                        let color = if i == 0 { kit::pal::warm_white() } else { kit::pal::text() };
                        painter.text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, format!("{}.  {name}", i + 1), text(15.0), color);
                        painter.text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, wins.to_string(), kit::mono(14.0), color);
                    }
                });
            }
        });
    }

    fn hear(&mut self, ctx: &egui::Context, desk: &Desk, friends: &[Friend]) {
        #[cfg(feature = "ui-testing")]
        if self.fake {
            self.got.insert(self.pick, Some(made_up(self.pick, &buddy::key(desk.settings.get()), friends)));
            return;
        }
        let _ = (desk, friends);
        if let Some((id, rx)) = &self.asking {
            match rx.try_recv() {
                Ok(answer) => {
                    self.got.insert(id, answer);
                    self.asking = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.got.insert(id, None);
                    self.asking = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.asking.is_none() && !self.got.contains_key(self.pick) {
            let game = (!self.pick.is_empty()).then(|| self.pick.to_owned());
            let wake = ctx.clone();
            self.asking = Some((self.pick, fetch_board(game, move || wake.request_repaint())));
        }
    }
}

/// UI testing: a board with the lineup on it; nobody has won at drawing.
#[cfg(feature = "ui-testing")]
fn made_up(game: &str, me: &str, friends: &[Friend]) -> TalkAnswer {
    use banada_core::talk::{AllBoard, GameBoard};
    let keys: Vec<&str> = friends.iter().map(|f| f.key.as_str()).chain([me]).collect();
    let rows = |wins: &[u32]| if game == "draw" { Vec::new() } else { keys.iter().zip(wins).map(|(k, &wins)| Tally { key: (*k).to_owned(), wins }).collect() };
    match game {
        "" => TalkAnswer { all: Some(AllBoard { month: rows(&[14, 11, 9, 4]), nights: rows(&[3, 2, 1]) }), ..TalkAnswer::default() },
        _ => {
            let holder = (game != "draw").then(|| keys[0].to_owned());
            TalkAnswer { board: Some(GameBoard { game: game.to_owned(), month: rows(&[6, 4, 3, 1]), all: rows(&[23, 19, 8, 2]), holder }), ..TalkAnswer::default() }
        }
    }
}
