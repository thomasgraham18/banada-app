//! A table the player is looking at: the seats before the start, or the game
//! on its own screen.

use banada_core::{
    buddy::Friend,
    pot::MOST_SEATS,
    rooms::{Ask, RoomView},
};
use banada_ui::{self as kit, buddy::Dressed, space, text, text_strong};
use eframe::egui::{self, RichText};
use serde_json::Value;

use super::{
    dice, kind_of, now_ms, pot, screens::screen, screens::SeatFace, screens::Seated, GameRoom, ME,
    SOLO,
};
use crate::shell::{
    buddy::{self, lineup},
    games::{levels, Desk},
};

impl GameRoom {
    /// One table: waiting for the start, or the game.
    pub(super) fn table(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        desk: &mut Desk,
        friends: &[Friend],
    ) {
        let Some(room) = self.room(id) else { return };
        let Some(kind) = kind_of(room.game) else {
            return;
        };
        let faces: Vec<SeatFace> = (0..room.seats.len())
            .map(|i| face(&room, i, desk, friends))
            .collect();
        let mut leave = false;
        ui.horizontal(|ui| {
            if kit::secondary_button(ui, "All tables", true) {
                (self.at, self.pots.leaving) = (None, None);
            }
            if room.your.is_some() && !room.over && !room.settling {
                leave = match room.stake {
                    Some(stake) if room.started => self.leave_pot(ui, desk.igloo.get(), id, stake),
                    _ => kit::secondary_button(
                        ui,
                        if room.started {
                            "Give up my seat"
                        } else {
                            "Leave"
                        },
                        true,
                    ),
                };
            }
        });
        ui.add_space(space::M);
        if leave {
            if id >= SOLO {
                self.solo.retain(|r| r.id != id);
                self.save_solo();
            } else {
                self.send(Ask::Leave { room: id });
            }
            self.at = None;
            return;
        }
        if room.settling {
            ui.label(
                RichText::new("Counting the pot.")
                    .font(text(14.0))
                    .color(kit::pal::text()),
            );
            return;
        }
        if let Some(stake) = room.stake {
            self.pot_header(ui, desk.igloo.get(), &room, kind, stake);
        }
        if !room.started {
            waiting(ui, &room, &faces);
            let host = room.your == Some(0);
            if host {
                // A pot is for friends only: no buddies make up the numbers.
                let pot = room.stake.is_some();
                let least = if pot {
                    kind.min.clamp(2, MOST_SEATS)
                } else {
                    kind.min
                };
                let free = kind.fill.saturating_sub(room.seats.len());
                let gone = room.seats.iter().position(|s| pot && s.away);
                ui.horizontal(|ui| {
                    if kit::primary_button(ui, "Start", room.seats.len() >= least && gone.is_none())
                    {
                        self.send(Ask::Start {
                            room: id,
                            buddies: 0,
                        });
                    }
                    if !pot && free > 0 && kit::secondary_button(ui, "Start with buddies", true) {
                        self.send(Ask::Start {
                            room: id,
                            buddies: free.min(u8::MAX as usize) as u8,
                        });
                    }
                });
                if let Some(i) = gone {
                    pot::note(
                        ui,
                        &format!(
                            "{} is away. A game for shells starts when everyone is here.",
                            faces[i].name
                        ),
                    );
                }
            } else if room.your.is_none() {
                let why = room.stake.and_then(|n| self.off(desk.igloo.get(), n));
                let label = room.stake.map_or("Join", |_| pot::SIT);
                if kit::primary_button(
                    ui,
                    label,
                    room.stake.is_none() || (why.is_none() && self.free()),
                ) {
                    self.sit(desk.igloo, &room);
                    ui.ctx().request_repaint();
                }
                if let Some(why) = why {
                    pot::note(ui, &why);
                }
            }
            return;
        }
        if room.over && kit::secondary_button(ui, "Copy result", true) {
            let me = desk
                .settings
                .get()
                .account
                .as_ref()
                .map_or("A friend", |a| a.name.as_str());
            let names: Vec<&str> = faces
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    if room.your == Some(i) {
                        me
                    } else {
                        f.name.as_str()
                    }
                })
                .collect();
            ui.ctx()
                .copy_text(result_words(kind.name, &names, &room.winners));
        }
        if room.over && id >= SOLO && kit::primary_button(ui, "Play again", true) {
            let options = self
                .solo
                .iter()
                .find(|r| r.id == id)
                .map_or(Value::Null, |r| r.save().options().clone());
            self.open_solo(room.game, options, desk, friends);
            return;
        }
        let Some(view) = &room.view else { return };
        let Some((_, held)) = &mut self.at else {
            return;
        };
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
        if let Some(m) = screen.show(ui, &table) {
            if id >= SOLO {
                if let Some(r) = self.solo.iter_mut().find(|r| r.id == id) {
                    r.play(ME, &m, now_ms(), &mut dice);
                    self.save_solo();
                    ui.ctx().request_repaint();
                }
            } else {
                self.send(Ask::Play { room: id, m });
            }
        }
    }
}

/// "Chess in Banada: Sam beat Jo.", to paste somewhere.
fn result_words(game: &str, names: &[&str], winners: &[usize]) -> String {
    let join = |list: &[&str]| match list.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => list.concat(),
    };
    let won: Vec<&str> = winners
        .iter()
        .filter_map(|&i| names.get(i).copied())
        .collect();
    let lost: Vec<&str> = (0..names.len())
        .filter(|i| !winners.contains(i))
        .map(|i| names[i])
        .collect();
    match () {
        _ if won.is_empty() => format!("{game} in Banada: {} drew.", join(names)),
        _ if lost.is_empty() => format!("{game} in Banada: {} won.", join(&won)),
        _ => format!("{game} in Banada: {} beat {}.", join(&won), join(&lost)),
    }
}

/// Who is in `room`'s seat `i`.
pub(super) fn face(room: &RoomView, i: usize, desk: &Desk, friends: &[Friend]) -> SeatFace {
    let seat = &room.seats[i];
    let you = room.your == Some(i);
    let friend = friends.iter().find(|f| f.key == seat.key);
    let (name, dressed) = match friend {
        _ if you => ("You".to_owned(), Some(desk.dressed())),
        Some(f) => {
            // A friend goes by their own name; their buddy alone by its own.
            let name = if seat.buddy {
                f.card.name.clone()
            } else {
                lineup::owner(f).to_owned()
            };
            (
                name,
                Some(Dressed {
                    crown: f.crown || f.night_crown,
                    star: f.night_crown,
                    ..Dressed::from_card(&f.card)
                }),
            )
        }
        None if seat.buddy => (
            "A buddy".to_owned(),
            Some(Dressed::plain(buddy::of(desk.settings.get()).buddy)),
        ),
        None => ("A friend".to_owned(), None),
    };
    SeatFace {
        name,
        dressed,
        buddy: seat.buddy,
        away: seat.away,
        standing: friend
            .filter(|_| !you)
            .and_then(|f| f.card.shown(f.standing)),
    }
}

/// The seats before the start.
fn waiting(ui: &mut egui::Ui, room: &RoomView, faces: &[SeatFace]) {
    ui.horizontal_wrapped(|ui| {
        for face in faces {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(110.0, 100.0), egui::Sense::hover());
            if let Some(d) = &face.dressed {
                let size = 66.0 * (0.65 + 0.35 * d.relative_size().min(1.0));
                let foot = buddy::standing(d, egui::pos2(rect.center().x, rect.top() + 72.0), size);
                kit::buddy::paint_buddy(ui.painter(), d, foot, size, Default::default());
            }
            let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            let at = egui::pos2(rect.center().x, rect.bottom() - 10.0);
            let Some(standing) = &face.standing else {
                painter.text(
                    at,
                    egui::Align2::CENTER_CENTER,
                    &face.name,
                    text_strong(13.0),
                    kit::pal::warm_white(),
                );
                continue;
            };
            let tag = levels::rank_tag_width(&painter, 18.0, standing);
            let whole = painter
                .layout_no_wrap(face.name.clone(), text_strong(13.0), kit::pal::warm_white())
                .size()
                .x;
            // The rank before a buddy's own name, where the whole name still fits.
            let mark = face.dressed.as_ref().filter(|_| face.buddy).map(|d| {
                levels::rank_mark(
                    &painter,
                    d.branch(),
                    standing,
                    text_strong(13.0),
                    kit::pal::warm_white(),
                )
            });
            let mark = mark.filter(|m| tag + 4.0 + m.width() + whole <= rect.width());
            let before = mark.as_ref().map_or(0.0, levels::RankMark::width);
            let room = rect.width() - tag - 4.0 - before;
            let left = at - egui::vec2((tag + 4.0 + before + whole.min(room)) / 2.0, 0.0);
            levels::rank_tag(&painter, left, 18.0, standing);
            let bar = mark.and_then(|m| m.paint(&painter, left + egui::vec2(tag + 4.0, 0.0)));
            levels::classified_hover(ui, bar);
            kit::paint::text_elided(
                &painter,
                left + egui::vec2(tag + 4.0 + before, 0.0),
                &face.name,
                text_strong(13.0),
                kit::pal::warm_white(),
                room,
            );
        }
    });
    ui.add_space(space::S);
    let line = if room.seats.len() < 2 {
        "Waiting for the others."
    } else {
        "Start when everyone's in."
    };
    ui.label(
        RichText::new(line)
            .font(text(13.0))
            .color(kit::pal::muted()),
    );
    ui.add_space(space::S);
}

#[cfg(test)]
mod result_tests {
    use super::result_words;

    #[test]
    fn a_result_reads_as_a_sentence() {
        let names = ["Sam", "Jo", "Ash"];
        assert_eq!(
            result_words("Chess", &names[..2], &[1]),
            "Chess in Banada: Jo beat Sam."
        );
        assert_eq!(
            result_words("Icefall", &names, &[0]),
            "Icefall in Banada: Sam beat Jo and Ash."
        );
        assert_eq!(
            result_words("Chess", &names[..2], &[]),
            "Chess in Banada: Sam and Jo drew."
        );
    }
}
