//! The game room's side pages: the boards, and Thaw & Order's list.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::mpsc::Receiver,
};

use banada_core::{
    buddy::{Friend, Standing},
    gamenight_result::NightGame,
    talk::{night_game, TalkAnswer, Tally},
};
use banada_ui::{self as kit, fit, space, text, text_strong};
use eframe::egui::{self, pos2, vec2, Align2, RichText, Sense};

use super::{
    super::{levels, pick_box, Desk},
    lines, talk,
};
use crate::{
    games::levels::standing,
    services::talk::fetch_board,
    shell::buddy::{self, lineup},
};

/// The picker: a game's id, and `""` for all of them together.
const PICKS: [&str; 9] = [
    "",
    "chess",
    "board",
    "fourinarow",
    "fleet",
    "dice",
    "cards",
    "draw",
    "holdem",
];

/// At the usual size, the widest the two lists of a game's board are side by
/// side (further apart, a name and its number are hard to read across), and
/// the width of a village board.
const BOTH_LISTS: f32 = 1100.0;
const VILLAGE_WIDE: f32 = 520.0;

/// The village's boards: from the lineup in hand, nothing asked of the site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Village {
    Richest,
    Level,
    Collector,
}

impl Village {
    // Richest last: a newcomer can catch the others at the first two.
    pub(crate) const ALL: [Village; 3] = [Village::Level, Village::Collector, Village::Richest];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Village::Richest => "Richest igloo",
            Village::Level => "Highest level",
            Village::Collector => "Collector",
        }
    }

    /// Whoever has the most is first.
    pub(crate) fn score(self, s: &Standing) -> (banada_core::shells::Shells, [u32; 3]) {
        match self {
            Village::Richest => (s.purse, [0; 3]),
            // `master` only counts after the last prestige, where the level
            // starts over at 1.
            Village::Level => (Default::default(), [s.prestige, s.master, s.level]),
            Village::Collector => (Default::default(), [s.things, 0, 0]),
        }
    }

    fn value(self, s: &Standing) -> String {
        match self {
            Village::Richest => s.purse.short(),
            Village::Level => levels::words(s),
            Village::Collector => banada_ui::format::plural(s.things as usize, "thing"),
        }
    }
}

/// A place on a village board: the number, whose (an index into the friends,
/// `None`: the player) and where they stand. Equals share a number, the
/// player first; friends without a standing are left out.
fn ranked(
    board: Village,
    mine: Standing,
    friends: &[Friend],
) -> Vec<(usize, Option<usize>, Standing)> {
    let mut rows: Vec<(Option<usize>, Standing)> = std::iter::once((None, mine))
        .chain(
            friends
                .iter()
                .enumerate()
                .filter_map(|(i, f)| Some((Some(i), f.standing?))),
        )
        .collect();
    rows.sort_by_key(|(_, s)| std::cmp::Reverse(board.score(s)));
    let mut place = 0;
    let mut before = None;
    rows.into_iter()
        .enumerate()
        .map(|(i, (who, s))| {
            if before.replace(board.score(&s)) != Some(board.score(&s)) {
                place = i + 1;
            }
            (place, who, s)
        })
        .collect()
}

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
    /// Games held back from this player: they have no board to pick.
    pub held: BTreeSet<NightGame>,
    pub(super) pick: &'static str,
    /// A village board is shown instead of a game's.
    pub(super) village: Option<Village>,
    /// The boards asked for since the page was opened (`None`: no answer).
    pub(super) got: BTreeMap<&'static str, Option<TalkAnswer>>,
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

    pub(super) fn open_boards(&mut self) {
        self.got.clear();
        self.open = Open::Boards;
    }

    /// Is one of these pages what the room shows?
    pub(super) fn open(&self) -> bool {
        self.open != Open::Tables
    }

    /// The month's board of all games for the room's card. `None`: still
    /// asking; `Some(None)`: no answer.
    pub(super) fn month(
        &mut self,
        ctx: &egui::Context,
        desk: &Desk,
        friends: &[Friend],
    ) -> Option<Option<&TalkAnswer>> {
        self.hear(ctx, desk, friends, "");
        self.got.get("").map(Option::as_ref)
    }

    /// The open page.
    /// `by`: how much bigger than usual, for this window (`fit::comfort`).
    pub(super) fn show(&mut self, ui: &mut egui::Ui, desk: &Desk, friends: &[Friend], by: f32) {
        // A column of its own: the bar above keeps its size.
        ui.vertical(|ui| {
            fit::flow(ui, by);
            if kit::secondary_button_scaled(ui, "All tables", true, by) {
                self.close();
            }
            ui.add_space(space::M * by);
            match self.open {
                Open::Rulings => {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs());
                    talk::list(ui, &self.rulings, now, by);
                }
                Open::Boards => self.boards(ui, desk, friends, by),
                Open::Tables => {}
            }
        });
    }

    fn boards(&mut self, ui: &mut egui::Ui, desk: &Desk, friends: &[Friend], by: f32) {
        kit::section_label_scaled(ui, "Boards", by);
        ui.add_space(space::S * by);
        ui.horizontal_wrapped(|ui| {
            let held: Vec<&str> = PICKS
                .into_iter()
                .filter(|id| night_game(id).is_some_and(|g| self.held.contains(&g)))
                .collect();
            if held.contains(&self.pick) {
                self.pick = "";
            }
            for id in PICKS.into_iter().filter(|id| !held.contains(id)) {
                let name = if id.is_empty() {
                    "All games"
                } else {
                    lines::title(id).unwrap_or(id)
                };
                if pick(ui, id, name, self.village.is_none() && self.pick == id, by) {
                    (self.pick, self.village) = (id, None);
                }
            }
        });
        ui.add_space(space::S * by);
        kit::mono_label(ui, "Village", 11.0 * by, kit::pal::muted(), 0.16);
        ui.horizontal_wrapped(|ui| {
            for board in Village::ALL {
                if pick(
                    ui,
                    board.name(),
                    board.name(),
                    self.village == Some(board),
                    by,
                ) {
                    self.village = Some(board);
                }
            }
        });
        ui.add_space(space::M * by);
        if let Some(board) = self.village {
            village_board(ui, board, desk, friends, by);
            return;
        }
        self.hear(ui.ctx(), desk, friends, self.pick);
        let muted = |ui: &mut egui::Ui, words: &str| {
            ui.label(
                RichText::new(words)
                    .font(text(14.0 * by))
                    .color(kit::pal::muted()),
            );
        };
        let answer = match self.got.get(self.pick) {
            None => return muted(ui, "Asking the Walrus..."),
            Some(None) => {
                muted(ui, "The server didn't answer. The boards are kept there.");
                if kit::secondary_button_scaled(ui, "Try again", true, by) {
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
                    friends
                        .iter()
                        .find(|f| f.key == row.key)
                        .map(|f| (lineup::owner(f).to_owned(), row.wins))
                })
                .collect()
        };
        let (holder, columns) = match (&answer.board, &answer.all) {
            (Some(board), _) => {
                let holder = board
                    .holder
                    .as_ref()
                    .and_then(|key| {
                        named(&[Tally {
                            key: key.clone(),
                            wins: 0,
                        }])
                        .pop()
                    })
                    .map(|h| h.0);
                (
                    holder,
                    [
                        ("Wins this month", named(&board.month)),
                        ("Wins all time", named(&board.all)),
                    ],
                )
            }
            (None, Some(all)) => (
                None,
                [
                    ("Wins this month", named(&all.month)),
                    ("Game Nights won", named(&all.nights)),
                ],
            ),
            (None, None) => return muted(ui, "No board for this one yet."),
        };
        if columns.iter().all(|c| c.1.is_empty()) {
            return muted(
                ui,
                "Nobody has won here yet. The first name on the board is up for grabs.",
            );
        }
        if let Some(holder) = holder {
            let words = if holder == "You" {
                "You hold the trophy.".to_owned()
            } else {
                format!("{holder} holds the trophy.")
            };
            ui.label(
                RichText::new(words)
                    .font(text_strong(15.0 * by))
                    .color(kit::pal::amber()),
            );
            ui.add_space(space::S * by);
        }
        // Even, so that both columns land on egui's grid.
        let gap = ui.spacing().item_spacing.x;
        let wide = ((ui.available_width() - gap).min(BOTH_LISTS * by) / 2.0).floor() * 2.0 + gap;
        ui.allocate_ui(vec2(wide, 0.0), |ui| {
            ui.columns(2, |both| {
                for (ui, (title, rows)) in both.iter_mut().zip(&columns) {
                    kit::card_scaled(ui, by, |ui| {
                        kit::mono_label(ui, title, 11.0 * by, kit::accent(), 0.16);
                        ui.add_space(space::XS * by);
                        if rows.is_empty() {
                            muted(ui, "Nobody yet.");
                        }
                        for (i, (name, wins)) in rows.iter().enumerate() {
                            let color = if i == 0 {
                                kit::pal::warm_white()
                            } else {
                                kit::pal::text()
                            };
                            let (rect, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 24.0 * by),
                                Sense::hover(),
                            );
                            row(
                                ui.painter(),
                                rect,
                                &format!("{}.  {name}", i + 1),
                                &wins.to_string(),
                                color,
                                by,
                            );
                        }
                    });
                }
            });
        });
    }

    /// Ask for `pick`'s board, once, and take what has come.
    fn hear(&mut self, ctx: &egui::Context, desk: &Desk, friends: &[Friend], pick: &'static str) {
        #[cfg(feature = "ui-testing")]
        if self.fake {
            self.got.insert(
                pick,
                Some(made_up(pick, &buddy::key(desk.settings.get()), friends)),
            );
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
        if self.asking.is_none() && !self.got.contains_key(pick) {
            let game = (!pick.is_empty()).then(|| pick.to_owned());
            let wake = ctx.clone();
            self.asking = Some((pick, fetch_board(game, move || wake.request_repaint())));
        }
    }
}

/// A game or a village board's name, to pick it by. True when pressed.
fn pick(ui: &mut egui::Ui, id: &str, name: &str, on: bool, by: f32) -> bool {
    let galley =
        ui.painter()
            .layout_no_wrap(name.to_owned(), text_strong(13.0 * by), kit::pal::text());
    let (rect, _) =
        ui.allocate_exact_size(vec2(galley.size().x + 24.0 * by, 30.0 * by), Sense::hover());
    let pressed = pick_box(ui, rect, id, name, on, true).clicked();
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        kit::pal::text(),
    );
    pressed
}

/// A line of a board: the name, cut short where it has to be, and the figure
/// at the right.
fn row(
    painter: &egui::Painter,
    rect: egui::Rect,
    name: &str,
    value: &str,
    color: egui::Color32,
    by: f32,
) {
    let value = painter.layout_no_wrap(value.to_owned(), kit::mono(14.0 * by), color);
    let room = rect.width() - value.size().x - 12.0 * by;
    kit::paint::text_elided(
        painter,
        rect.left_center(),
        name,
        text(15.0 * by),
        color,
        room.max(0.0),
    );
    painter.galley(
        pos2(
            rect.right() - value.size().x,
            rect.center().y - value.size().y / 2.0,
        ),
        value,
        color,
    );
}

fn village_board(ui: &mut egui::Ui, board: Village, desk: &Desk, friends: &[Friend], by: f32) {
    let rows = ranked(board, standing(desk.igloo.get()), friends);
    let wide = ui.available_width().min(VILLAGE_WIDE * by);
    ui.allocate_ui(vec2(wide, 0.0), |ui| {
        kit::card_scaled(ui, by, |ui| {
            kit::mono_label(ui, board.name(), 11.0 * by, kit::accent(), 0.16);
            ui.add_space(space::XS * by);
            for (place, who, standing) in &rows {
                let friend = who.map(|i| &friends[i]);
                let name = friend.map_or("You", |f| lineup::owner(f));
                let (mut rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 30.0 * by), Sense::hover());
                let painter = ui.painter();
                let color = if friend.is_none() {
                    kit::accent()
                } else if *place == 1 {
                    kit::pal::warm_white()
                } else {
                    kit::pal::text()
                };
                painter.text(
                    rect.left_center(),
                    Align2::LEFT_CENTER,
                    format!("{place}."),
                    kit::mono(14.0 * by),
                    color,
                );
                rect.min.x += 32.0 * by;
                if board == Village::Level {
                    let size = egui::Vec2::splat(24.0 * by);
                    levels::emblem(
                        painter,
                        egui::Rect::from_min_size(
                            pos2(rect.left(), rect.center().y - size.y / 2.0),
                            size,
                        ),
                        &levels::rank_of(standing),
                    );
                    rect.min.x += 32.0 * by;
                }
                row(painter, rect, name, &board.value(standing), color, by);
            }
            ui.add_space(space::S * by);
            ui.label(
                RichText::new("As of each friend's last visit.")
                    .font(text(13.0 * by))
                    .color(kit::pal::muted()),
            );
        });
    });
}

/// UI testing: a board with the lineup on it; nobody has won at drawing.
#[cfg(feature = "ui-testing")]
fn made_up(game: &str, me: &str, friends: &[Friend]) -> TalkAnswer {
    use banada_core::talk::{AllBoard, GameBoard};
    let keys: Vec<&str> = friends.iter().map(|f| f.key.as_str()).chain([me]).collect();
    let rows = |wins: &[u32]| {
        if game == "draw" {
            Vec::new()
        } else {
            keys.iter()
                .zip(wins)
                .map(|(k, &wins)| Tally {
                    key: (*k).to_owned(),
                    wins,
                })
                .collect()
        }
    };
    match game {
        "" => TalkAnswer {
            all: Some(AllBoard {
                month: rows(&[14, 11, 9, 4]),
                nights: rows(&[3, 2, 1]),
            }),
            ..TalkAnswer::default()
        },
        _ => {
            let holder = (game != "draw").then(|| keys[0].to_owned());
            TalkAnswer {
                board: Some(GameBoard {
                    game: game.to_owned(),
                    month: rows(&[6, 4, 3, 1]),
                    all: rows(&[23, 19, 8, 2]),
                    holder,
                }),
                ..TalkAnswer::default()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_village_boards_order_and_share_places() {
        let friend = |key: &str, standing: Option<Standing>| {
            let text = format!(
                r#"{{"friends":[{{"key":"{key}","name":"Pixel","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":2}}]}}"#
            );
            Friend {
                standing,
                ..banada_core::buddy::parse_lineup(text.as_bytes())
                    .unwrap()
                    .remove(0)
            }
        };
        let of = |level, prestige, master, purse: u32, things| Standing {
            level,
            prestige,
            master,
            purse: purse.into(),
            things,
            envelope: None,
            ..Standing::default()
        };
        let friends = [
            friend("a", Some(of(50, 3, 0, 900, 4))),
            friend("b", None),
            friend("c", Some(of(1, 10, 2, 40, 9))),
            friend("d", Some(of(2, 4, 0, 40, 4))),
        ];
        let mine = of(1, 10, 0, 900, 4);
        // A rank worn for show moves nobody.
        let mut friends = friends;
        let rank = banada_core::buddy::WornRank {
            level: 50,
            prestige: 10,
            master: 99,
            envelope: None,
        };
        friends[3].card.worn = Some(banada_core::buddy::Worn {
            rank: Some(rank),
            ..Default::default()
        });
        let order = |board| {
            ranked(board, mine, &friends)
                .iter()
                .map(|(place, who, _)| (*place, *who))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            order(Village::Richest),
            [(1, None), (1, Some(0)), (3, Some(2)), (3, Some(3))]
        );
        assert_eq!(
            order(Village::Level),
            [(1, Some(2)), (2, None), (3, Some(3)), (4, Some(0))]
        );
        assert_eq!(
            order(Village::Collector),
            [(1, Some(2)), (2, None), (2, Some(0)), (2, Some(3))]
        );
    }
}
