//! A table whose game draws the whole window, top row and all: what the room
//! would have put round the board is handed to the game to draw, and done here
//! when it is asked for.

use banada_core::{
    buddy::Friend,
    gamenight_result::NightGame,
    rooms::{igloo21, RoomView},
};
use eframe::egui;

use super::{
    kind_of,
    pot::leave_words,
    screens::{screen, Asked, Host, Leave, SeatFace, Seated},
    seated::{copy_result, face},
    GameRoom, SOLO,
};
use crate::shell::games::{all_games_pressed, Desk};

impl GameRoom {
    /// The table on screen, if its game is on and has the whole window.
    pub(in crate::shell::games) fn whole_table(&self) -> Option<u64> {
        let room = self.room(self.at.as_ref()?.0)?;
        let whole = room.started && room.view.is_some() && screen(room.game).is_some_and(|s| s.1.whole_window());
        whole.then_some(room.id)
    }

    /// The round of Igloo 21 for the pot on screen, and of how many.
    pub(in crate::shell::games) fn pot_round(&self) -> Option<(u32, u32)> {
        let room = self.room(self.whole_table()?).filter(|r| r.game == NightGame::Igloo21 && !r.over)?;
        let view: igloo21::View = serde_json::from_value(room.view?).ok()?;
        Some((view.round.max(1), igloo21::ROUNDS))
    }

    /// Leaving, while a seat at `room` can be given up.
    fn leaving(&self, room: &RoomView, desk: &Desk) -> Option<Leave> {
        (room.your.is_some() && !room.over && !room.settling).then(|| Leave { words: "Give up my seat", sure: room.stake.map(|stake| leave_words(desk.igloo.get(), stake)) })
    }

    pub(super) fn whole(&mut self, ui: &mut egui::Ui, id: u64, desk: &mut Desk, friends: &[Friend]) {
        let Some(room) = self.room(id) else { return };
        let Some(kind) = kind_of(room.game) else { return };
        let faces: Vec<SeatFace> = (0..room.seats.len()).map(|i| face(&room, i, desk, friends)).collect();
        let mut pot = room.stake.map_or_else(Vec::new, |stake| self.pot_words(desk.igloo.get(), &room, kind, stake));
        if room.settling {
            pot.insert(0, "Counting the pot.".to_owned());
        }
        let leave = self.leaving(&room, desk);
        let Some(view) = &room.view else { return };
        let Some((_, held)) = &mut self.at else { return };
        if held.is_none() {
            *held = screen(room.game).map(|s| s.1);
        }
        let Some(screen) = held else { return };
        let table = Seated {
            view,
            your: room.your,
            turn: &room.turn,
            over: room.over,
            winners: &room.winners,
            seats: &faces,
            left_ms: room.left_ms,
            moves: desk.moves,
        };
        let host = Host { save: desk.igloo.get(), leave, again: room.over && id >= SOLO, copy: room.over, pot };
        let (m, asked) = screen.show_whole(ui, &table, &host);
        if let Some(m) = m {
            self.played(ui.ctx(), id, m);
        }
        match asked {
            Some(Asked::Leave) => self.leave(id),
            Some(Asked::Again) => self.again(id, desk, friends),
            Some(Asked::CopyResult) => copy_result(ui, desk, &room, kind, &faces),
            None => {}
        }
        // The top row's way back to the list.
        if all_games_pressed(ui.ctx()) {
            self.at = None;
        }
        if asked.is_some() || self.at.is_none() {
            ui.ctx().request_repaint();
        }
    }
}
