//! Igloo 21's hands of the day: the same ten hands for every friend, with play
//! chips. The site deals (`services::hands`); this lays what it sends on solo's
//! table and shows the board once the player's own run is finished.

use banada_core::shells::Shells;
use std::time::Duration;

mod table;

use table::Bet;

use banada_core::{
    account::Me,
    blackjack::{self as rules, Card, Round, Table},
    hands::{Answer, Play, Played, Row, BET_STEP, HANDS, MAX_BET, MIN_BET, REWARD_SHELLS},
};

use super::{
    cards::{
        self,
        solo::{
            fly,
            show::{self, Show, Stage as At, Step},
            words::{move_words, result_of},
        },
        Money, REST, SPLIT_STANDS, STANDS,
    },
    tabletop::{self, Stage, Type},
    *,
};
use crate::{
    games::{economy, stats},
    services::hands::{Hands, Problem},
    shell::buddy::lineup,
};

/// How often the site is asked while the finished board is open.
const AGAIN: Duration = Duration::from_secs(60);
pub(super) const CHIPS: [u32; 3] = [10, 50, 100];
/// The board and the hand's details side by side from this width.
const WIDE: f32 = 860.0;
const PANEL: f32 = 320.0;
/// The widest the board is drawn.
const BOARD: f32 = 600.0;
const ROW: f32 = 66.0;

pub struct Daily {
    hands: Hands,
    /// Whose run this is (`Me::key`).
    who: String,
    /// The site was asked since the mode was opened.
    opened: bool,
    /// The table (`table`).
    felt: table::Felt,
    /// At the table, not on the page before it or the board.
    playing: bool,
    /// The last hand "Next hand" was pressed for.
    moved: u32,
    bet: Bet,
    /// The chip of the rack that is picked.
    chip: usize,
    /// The hand picked on the board, from 0.
    picked: usize,
    yesterday: bool,
}

impl Default for Daily {
    fn default() -> Self {
        Daily {
            hands: Hands::default(),
            who: String::new(),
            opened: false,
            felt: Default::default(),
            playing: false,
            moved: 0,
            bet: Bet::of(50),
            chip: 1,
            picked: 0,
            yesterday: false,
        }
    }
}

/// Somebody on the board: the player, or a friend of the lineup.
struct Face {
    buddy: Dressed,
    pal: String,
    owner: String,
}

/// A key nobody knows is left out.
fn face(key: &str, me: &str, settings: &Settings, friends: &[Friend]) -> Option<Face> {
    if key == me {
        return Some(Face {
            buddy: buddy::of(settings),
            pal: settings.buddy.name.clone(),
            owner: "You".into(),
        });
    }
    let f = friends.iter().find(|f| f.key == key)?;
    Some(Face {
        buddy: Dressed::from_card(&f.card),
        pal: f.card.name.clone(),
        owner: lineup::owner(f).to_owned(),
    })
}

/// "Sam", "Sam and Jo", "Sam, Jo and Kim".
fn listed(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// "a 4", "an ace".
fn a_card(card: Card) -> String {
    match card.face() {
        "A" => "an ace".into(),
        "J" => "a jack".into(),
        "Q" => "a queen".into(),
        "K" => "a king".into(),
        n @ "8" => format!("an {n}"),
        n => format!("a {n}"),
    }
}

/// What somebody did with a hand: "Hit, got a 4 for 20".
fn did(played: &Played) -> String {
    let round = &played.round;
    let made = |play| played.moves.iter().any(|m| m.play == play);
    if made(Play::EvenMoney) {
        return "Took even money".into();
    }
    if made(Play::Surrender) {
        return "Surrendered".into();
    }
    let split = round.hands.len() > 1;
    let drew = |p: &Play| matches!(p, Play::Hit | Play::Double);
    // Nothing was theirs to decide.
    let decided = played
        .moves
        .iter()
        .any(|m| !matches!(m.play, Play::Insure | Play::Decline));
    let parts: Vec<String> = round
        .hands
        .iter()
        .enumerate()
        .map(|(i, hand)| {
            let total = hand.total();
            let moves = || {
                played
                    .moves
                    .iter()
                    .filter(move |m| m.hand == i && drew(&m.play))
            };
            let cards: Vec<String> = moves().flat_map(|m| &m.cards).map(|c| a_card(*c)).collect();
            if cards.is_empty() {
                return match () {
                    _ if !decided && rules::natural(&hand.cards) => "had blackjack".into(),
                    _ if !decided && rules::natural(&round.dealer) => "Walrus had blackjack".into(),
                    _ => format!("stood on {total}"),
                };
            }
            let how = if moves().any(|m| m.play == Play::Double) {
                "doubled"
            } else {
                "hit"
            };
            let cards = listed(&cards);
            if total > 21 {
                format!("{how}, got {cards} and went over ({total})")
            } else {
                format!("{how}, got {cards} for {total}")
            }
        })
        .collect();
    let mut words = parts.join("; ");
    if split {
        words = format!("split: {words}");
    }
    if made(Play::Insure) {
        words = format!("took insurance, {words}");
    }
    let mut letters = words.chars();
    letters
        .next()
        .map(|c| c.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// Why the site's table can't be heard, in words.
fn words_of(problem: Problem) -> &'static str {
    match problem {
        Problem::SignedOut => "Sign in with Discord to play the hands of the day. You can do that in Settings.",
        Problem::NotLetIn => "You're signed in, but not let in yet. This opens once you are.",
        Problem::NoCard => "Friends can't see your buddy, so there is no board to join. Turn \"Who uses Banada\" back on in Settings.",
        Problem::SiteOff => "The server is off right now. Your hands are kept there, so try again later.",
        Problem::TooOld => "The server needs an update before this works.",
        Problem::TooMany => "Too many tries just now. Give it a minute.",
        Problem::Trouble => "Something went wrong at the server.",
    }
}

/// Won, lost or even, as a square.
fn square(painter: &Painter, at: Pos2, size: f32, gain: i64) {
    let rect = Rect::from_center_size(at, Vec2::splat(size));
    match gain {
        1.. => {
            painter.rect_filled(rect, 0, kit::pal::mint());
        }
        0 => {
            painter.rect_stroke(
                rect,
                0,
                Stroke::new(1.5, kit::pal::warm_white()),
                egui::StrokeKind::Inside,
            );
        }
        _ => {
            painter.rect_stroke(
                rect,
                0,
                Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.6)),
                egui::StrokeKind::Inside,
            );
        }
    }
}

fn won_word(gain: i64) -> &'static str {
    match gain {
        1.. => "won",
        0 => "even",
        _ => "lost",
    }
}

fn repaint(ctx: &egui::Context) -> impl Fn() + Send + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}

impl Daily {
    /// The page or the mode was left: ask again next time.
    pub fn left(&mut self) {
        (self.opened, self.playing, self.yesterday, self.felt) =
            (false, false, false, Default::default());
    }

    /// The hand on the table. None once "Next hand" cleared it.
    fn round(&self) -> Option<&Round> {
        let answer = self.hands.answer()?;
        answer
            .round
            .as_ref()
            .filter(|r| !(r.over() && self.moved == answer.hand))
    }

    /// Every frame of Igloo 21: take the site's answer, lay its cards, and pay
    /// the shells for a finished run.
    pub fn poll(&mut self, ui: &egui::Ui, desk: &mut Desk) {
        if let Some(before) = self.hands.poll() {
            self.heard(before);
        }
        if let Some(answer) = self
            .hands
            .answer()
            .filter(|a| stats::daily_due(desk.igloo.get(), a))
        {
            desk.igloo.update(|i| stats::daily(i, answer));
        }
        // Nothing is paid before the cards lie there.
        if self.hands.answer().is_some_and(|a| self.felt.busy(a)) {
            return;
        }
        if let Some(day) = self.hands.answer().filter(|a| a.reward).map(|a| a.day) {
            desk.igloo.update(|i| economy::hands(i, day));
            // The site is told once it is on disk: a save that failed doesn't
            // count, or the site would close a day this PC forgot.
            if desk.igloo.kept() {
                self.hands.got(day, repaint(ui.ctx()));
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(20));
            }
        }
    }

    /// A new answer: a new day starts over, a new hand is laid step by step.
    fn heard(&mut self, before: Option<Answer>) {
        let (Some(before), Some(now)) = (before, self.hands.answer()) else {
            return;
        };
        if before.day != now.day {
            (
                self.felt,
                self.moved,
                self.picked,
                self.playing,
                self.yesterday,
            ) = (Default::default(), 0, 0, false, false);
        } else if now.hand > before.hand && self.opened {
            self.felt.dealt(now.hand);
        }
    }

    /// At the table, not on the page before it or the board.
    pub fn at_table(&self) -> bool {
        // The last hand stays on the table until "See the board".
        self.hands.answer().is_some_and(|a| {
            (self.playing || !a.finished && a.hand > 0) && !(a.finished && self.moved == a.hand)
        })
    }

    /// Draws all of `ui` but the top row: the table as a stage, everything
    /// else as a page under the row.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        desk: &mut Desk,
        friends: &[Friend],
        time: f64,
    ) -> Option<Nav> {
        let stage = Stage::new(ui.ctx(), ui.max_rect());
        let under = cards::under_row(ui.max_rect(), &stage);
        let under_page =
            |ui: &mut egui::Ui, least: Vec2, add: &mut dyn FnMut(&mut egui::Ui, &Stage)| {
                tabletop::on_page(ui, under, least, "daily", |ui, page| add(ui, page));
            };
        let Some(me) = desk
            .settings
            .get()
            .account
            .as_ref()
            .map(|a: &Me| a.key.clone())
        else {
            let mut nav = None;
            under_page(ui, tabletop::PAGE, &mut |ui, page| {
                nav = self.trouble(ui, page, Problem::SignedOut)
            });
            return nav;
        };
        if self.who != me {
            // Somebody else's run says nothing about this one.
            if !self.who.is_empty() {
                *self = Daily::default();
            }
            self.who = me;
        }
        if !std::mem::replace(&mut self.opened, true) {
            self.hands.ask(None, repaint(ui.ctx()));
        }
        let mut nav = None;
        let Some(answer) = self.hands.answer().cloned() else {
            match self.hands.problem().filter(|_| !self.hands.busy()) {
                Some(problem) => under_page(ui, tabletop::PAGE, &mut |ui, page| {
                    nav = self.trouble(ui, page, problem)
                }),
                None => under_page(ui, tabletop::PAGE, &mut |ui, page| {
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        tabletop::say(
                            ui,
                            page,
                            "Asking the server for today's hands.",
                            18.0,
                            kit::pal::text_body(),
                        );
                    });
                }),
            }
            return nav;
        };
        self.playing |= !answer.finished && answer.hand > 0;
        if self.at_table() {
            self.table_page(ui, desk, &answer, time);
            return None;
        }
        // The board is wider than the other pages.
        let board = answer.finished || self.yesterday && !answer.yesterday.is_empty();
        under_page(
            ui,
            if board {
                vec2(1000.0, 560.0)
            } else {
                tabletop::PAGE
            },
            &mut |ui, page| {
                if let Some(problem) = self.hands.problem() {
                    nav = self.trouble(ui, page, problem);
                    tabletop::gap(ui, page, 16.0);
                }
                if self.yesterday && !answer.yesterday.is_empty() {
                    tabletop::column(ui, page, BOARD + PANEL + 24.0, |ui| {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            self.board(ui, page, desk, friends, &answer, true)
                        })
                    });
                } else if answer.finished {
                    tabletop::column(ui, page, BOARD + PANEL + 24.0, |ui| {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            self.board(ui, page, desk, friends, &answer, false)
                        })
                    });
                    if self.hands.age().is_none_or(|age| age >= AGAIN) {
                        self.hands.ask(None, repaint(ui.ctx()));
                    }
                    ui.ctx().request_repaint_after(AGAIN);
                } else {
                    tabletop::column(ui, page, 760.0, |ui| {
                        self.intro(ui, page, desk, friends, &answer)
                    });
                }
            },
        );
        nav
    }

    fn trouble(&mut self, ui: &mut egui::Ui, page: &Stage, problem: Problem) -> Option<Nav> {
        let line = words_of(problem);
        let mut nav = None;
        tabletop::column(ui, page, 640.0, |ui| {
            tabletop::say(ui, page, line, 19.0, kit::pal::text());
            tabletop::say(ui, page, "Solo works as always.", 17.0, kit::pal::muted());
            tabletop::gap(ui, page, 8.0);
            if matches!(problem, Problem::SignedOut | Problem::NoCard)
                && tabletop::button(
                    ui,
                    page,
                    "Open Settings",
                    "",
                    tabletop::Weight::Other,
                    true,
                    200.0,
                    false,
                )
            {
                nav = Some(Nav::Go(Page::Settings));
            }
            if problem != Problem::SignedOut
                && tabletop::button(
                    ui,
                    page,
                    "Try again",
                    "",
                    tabletop::Weight::Other,
                    !self.hands.busy(),
                    200.0,
                    false,
                )
            {
                self.hands.ask(None, repaint(ui.ctx()));
            }
        });
        nav
    }

    // ------------------------------------------------------ Before a run ---

    fn intro(
        &mut self,
        ui: &mut egui::Ui,
        page: &Stage,
        desk: &mut Desk,
        friends: &[Friend],
        answer: &Answer,
    ) {
        let k = page.u;
        tabletop::title(ui, page, "Hands of the day");
        tabletop::gap(ui, page, 8.0);
        tabletop::say(
            ui,
            page,
            "Ten hands against Mr. Walrus, the same ones for every friend, with 1,000 play chips.",
            18.0,
            kit::pal::text(),
        );
        tabletop::say(
            ui,
            page,
            &format!(
                "One try a day. Most chips wins. Finish all ten to get {} shells.",
                economy::worth(desk.igloo.get(), economy::HANDS_MINUTES, REWARD_SHELLS).words()
            ),
            18.0,
            kit::pal::text(),
        );
        tabletop::gap(ui, page, 24.0);
        let faces: Vec<(Face, bool)> = answer
            .played
            .iter()
            .filter_map(|key| {
                Some((
                    face(key, &self.who, desk.settings.get(), friends)?,
                    answer.crowned.contains(key),
                ))
            })
            .collect();
        let names: Vec<String> = faces.iter().map(|(f, _)| f.owner.clone()).collect();
        let who = match names.len() {
            0 => "Nobody has played today yet. You're first.".to_owned(),
            1 => format!("{} has played today.", names[0]),
            _ => format!("{} have played today.", listed(&names)),
        };
        tabletop::heading(ui, page, &who, kit::accent());
        if !faces.is_empty() {
            tabletop::gap(ui, page, 8.0);
            kit::centred_row(ui, "daily-faces", |ui| {
                for (face, crown) in &faces {
                    let (rect, _) = ui.allocate_exact_size(vec2(96.0, 96.0) * k, Sense::hover());
                    let d = Dressed {
                        crown: *crown,
                        ..face.buddy
                    };
                    let size = 64.0 * k * d.relative_size().min(1.0);
                    let foot =
                        buddy::standing(&d, pos2(rect.center().x, rect.bottom() - 20.0 * k), size);
                    art::paint_buddy(ui.painter(), &d, foot, size, Default::default());
                    ui.painter().text(
                        pos2(rect.center().x, rect.bottom() - 9.0 * k),
                        Align2::CENTER_CENTER,
                        &face.pal,
                        text(14.0 * k),
                        kit::pal::text_body(),
                    );
                }
            });
        }
        tabletop::gap(ui, page, 24.0);
        if tabletop::button(
            ui,
            page,
            "Play today's hands",
            "",
            tabletop::Weight::Main,
            true,
            320.0,
            desk.moves,
        ) {
            self.playing = true;
            ui.ctx().request_repaint();
        }
        if !answer.yesterday.is_empty() {
            tabletop::gap(ui, page, 16.0);
            if tabletop::button(
                ui,
                page,
                "Yesterday's board",
                "",
                tabletop::Weight::Other,
                true,
                240.0,
                desk.moves,
            ) {
                self.yesterday = true;
                ui.ctx().request_repaint();
            }
        }
    }

    fn play(&mut self, ui: &egui::Ui, play: Play) {
        self.felt.played = true;
        self.hands.ask(Some(play), repaint(ui.ctx()));
    }

    // ------------------------------------------------------------- Board ---

    fn board(
        &mut self,
        ui: &mut egui::Ui,
        page: &Stage,
        desk: &mut Desk,
        friends: &[Friend],
        answer: &Answer,
        old: bool,
    ) {
        let settings = desk.settings.get();
        let rows = if old {
            &answer.yesterday
        } else {
            &answer.board
        };
        let rows: Vec<(&Row, Face)> = rows
            .iter()
            .filter_map(|r| Some((r, face(&r.key, &self.who, settings, friends)?)))
            .collect();
        kit::split_row(
            ui,
            |ui| {
                tabletop::title(
                    ui,
                    page,
                    if old {
                        "How yesterday went"
                    } else {
                        "Same cards, who did best?"
                    },
                );
            },
            |ui| {
                ui.add_space(page.len(16.0));
                if !old {
                    kit::mono_label(
                        ui,
                        "New hands at midnight",
                        page.len(12.0),
                        kit::pal::muted(),
                        0.14,
                    );
                }
            },
        );
        ui.add_space(page.len(8.0));
        let width = ui.available_width();
        // Who played neither shows here nor counts as "not yet".
        let waiting: Vec<String> = friends
            .iter()
            .filter(|f| !answer.played.contains(&f.key))
            .map(|f| lineup::owner(f).to_owned())
            .collect();
        let waiting = match waiting.len() {
            0 => None,
            1 => Some(format!("{} hasn't played yet", waiting[0])),
            2 | 3 => Some(format!("{} haven't played yet", listed(&waiting))),
            n => Some(format!("{n} friends haven't played yet")),
        };
        let waiting = waiting.filter(|_| !old);
        let k = page.u;
        if width >= WIDE * k {
            let left = (width - (PANEL + 24.0) * k).min(BOARD * k);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0 * k;
                ui.vertical(|ui| {
                    ui.set_width(left);
                    self.rows(ui, page, &rows, answer);
                    legend(ui, page, waiting.as_deref());
                });
                ui.vertical(|ui| {
                    ui.set_width(PANEL * k);
                    self.details(ui, page, &rows);
                });
            });
        } else {
            ui.scope(|ui| {
                ui.set_max_width(BOARD * k);
                self.rows(ui, page, &rows, answer);
                legend(ui, page, waiting.as_deref());
                ui.add_space(24.0 * k);
                self.details(ui, page, &rows);
            });
        }
        ui.add_space(16.0 * k);
        if !old {
            let crowned: Vec<String> = answer
                .crowned
                .iter()
                .filter_map(|k| Some(face(k, &self.who, desk.settings.get(), friends)?.pal))
                .collect();
            let line = match crowned.len() {
                0 => "Today's winner gets the crown at midnight.".to_owned(),
                1 => format!(
                    "{} wears the crown. The next one is handed out at midnight.",
                    crowned[0]
                ),
                _ => format!(
                    "{} wear the crown. The next one is handed out at midnight.",
                    listed(&crowned)
                ),
            };
            reward(
                ui,
                page,
                &economy::worth(desk.igloo.get(), economy::HANDS_MINUTES, REWARD_SHELLS),
                &line,
            );
            ui.add_space(16.0 * k);
        }
        if old {
            if tabletop::button(
                ui,
                page,
                "Back to today",
                "",
                tabletop::Weight::Other,
                true,
                220.0,
                desk.moves,
            ) {
                self.yesterday = false;
                ui.ctx().request_repaint();
            }
        } else if !answer.yesterday.is_empty()
            && tabletop::button(
                ui,
                page,
                "Yesterday's board",
                "",
                tabletop::Weight::Other,
                true,
                240.0,
                desk.moves,
            )
        {
            self.yesterday = true;
            ui.ctx().request_repaint();
        }
    }

    /// Place, buddy, name, the ten squares and the chips.
    fn rows(&mut self, ui: &mut egui::Ui, page: &Stage, rows: &[(&Row, Face)], answer: &Answer) {
        let width = ui.available_width();
        let k = page.u;
        let cell = if width < 540.0 * k {
            22.0 * k
        } else {
            25.0 * k
        };
        let names = (width - (96.0 + 80.0) * k - cell * HANDS as f32).clamp(80.0 * k, 150.0 * k);
        let x = |left: f32, i: usize| left + 96.0 * k + names + cell * (i as f32 + 0.5);
        let picked = self.picked.min(HANDS - 1);
        let mut pick = None;

        let (head, _) = ui.allocate_exact_size(vec2(width, 22.0 * k), Sense::hover());
        for i in 0..HANDS {
            let rect = Rect::from_center_size(
                pos2(x(head.left(), i), head.center().y),
                vec2(cell, 22.0 * k),
            );
            let response = ui
                .interact(rect, ui.scope_id().with(("hand", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::Button,
                    true,
                    i == picked,
                    format!("Hand {}", i + 1),
                )
            });
            let color = if i == picked {
                kit::accent()
            } else if response.hovered() {
                kit::pal::text()
            } else {
                kit::pal::muted()
            };
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                i + 1,
                mono(11.0 * k),
                color,
            );
            if response.clicked() {
                pick = Some(i);
            }
        }
        ui.painter().text(
            head.right_center() - vec2(4.0 * k, 0.0),
            Align2::RIGHT_CENTER,
            "CHIPS",
            mono(11.0 * k),
            kit::pal::muted(),
        );

        for (n, (row, face)) in rows.iter().enumerate() {
            let (rect, _) = ui.allocate_exact_size(vec2(width, ROW * k), Sense::hover());
            let painter = ui.painter().clone();
            let middle = rect.center().y + 4.0 * k;
            // The same chips, the same place.
            let place = rows.iter().take_while(|r| r.0.chips > row.chips).count() + 1;
            let first = if place == 1 {
                kit::pal::amber()
            } else {
                kit::pal::muted()
            };
            painter.text(
                pos2(rect.left() + 4.0 * k, middle),
                Align2::LEFT_CENTER,
                place,
                mono(15.0 * k),
                first,
            );
            let d = Dressed {
                crown: answer.crowned.contains(&row.key),
                ..face.buddy
            };
            let size = 46.0 * k * d.relative_size().min(1.0);
            art::paint_buddy(
                &painter,
                &d,
                buddy::standing(
                    &d,
                    pos2(rect.left() + 52.0 * k, rect.bottom() - 8.0 * k),
                    size,
                ),
                size,
                Default::default(),
            );
            let left = rect.left() + 90.0 * k;
            kit::paint::text_elided(
                &painter,
                pos2(left, middle - 9.0 * k),
                &face.pal,
                text_strong(15.0 * k),
                kit::pal::warm_white(),
                names - 4.0,
            );
            let mine = row.key == self.who;
            let owner: String = face.owner.chars().take(12).collect();
            let color = if mine {
                kit::accent()
            } else {
                kit::pal::muted()
            };
            let galley = painter.layout_job(kit::spaced_job(
                &owner.to_uppercase(),
                mono(10.0 * k),
                color,
                0.14,
            ));
            painter.galley(pos2(left, middle + 5.0 * k), galley, color);
            for i in 0..HANDS {
                let at = pos2(x(rect.left(), i), middle);
                if i == picked {
                    let line = if mine {
                        kit::accent()
                    } else {
                        kit::accent().gamma_multiply(0.55)
                    };
                    painter.rect_stroke(
                        Rect::from_center_size(at, Vec2::splat(cell - 2.0 * k)),
                        0,
                        Stroke::new(1.0, line),
                        egui::StrokeKind::Inside,
                    );
                }
                let Some(played) = row.hands.get(i) else {
                    painter.circle_filled(at, 1.5 * k, kit::pal::muted().gamma_multiply(0.6));
                    continue;
                };
                square(&painter, at, cell - 9.0 * k, played.gain);
                let response = ui.interact(
                    Rect::from_center_size(at, Vec2::splat(cell)),
                    ui.scope_id().with(("square", n, i)),
                    Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        format!("{}, hand {}: {}", face.pal, i + 1, won_word(played.gain)),
                    )
                });
                if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    pick = Some(i);
                }
            }
            painter.text(
                pos2(rect.right() - 4.0 * k, middle),
                Align2::RIGHT_CENTER,
                thousands(row.chips),
                kit::mono_bold(16.0 * k),
                kit::pal::warm_white(),
            );
            painter.hline(
                rect.x_range(),
                rect.bottom(),
                Stroke::new(1.0, kit::look().line_soft),
            );
        }
        if let Some(i) = pick {
            self.picked = i;
            ui.ctx().request_repaint();
        }
    }

    /// The picked hand: the cards everyone got, and what each did with them.
    fn details(&mut self, ui: &mut egui::Ui, page: &Stage, rows: &[(&Row, Face)]) {
        let i = self.picked.min(HANDS - 1);
        let played = || rows.iter().filter_map(|(row, _)| row.hands.get(i));
        let frame = egui::Frame::new()
            .stroke(Stroke::new(1.0, kit::accent().gamma_multiply(0.45)))
            .inner_margin(page.len(16.0).min(48.0));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            tabletop::heading(
                ui,
                page,
                &format!("Hand {} · what everyone did", i + 1),
                kit::accent(),
            );
            ui.add_space(page.len(16.0));
            // The first two are the same for all; a split moved the second to
            // the last hand. The walrus drew furthest where anyone stayed in.
            let start = played().next().map(|p| {
                let hands = &p.round.hands;
                let second = if hands.len() > 1 {
                    hands.last().and_then(|h| h.cards.first())
                } else {
                    hands.first().and_then(|h| h.cards.get(1))
                };
                hands
                    .first()
                    .and_then(|h| h.cards.first())
                    .into_iter()
                    .chain(second)
                    .copied()
                    .collect::<Vec<_>>()
            });
            let walrus = played().map(|p| &p.round.dealer).max_by_key(|d| d.len());
            if let (Some(start), Some(walrus)) = (start, walrus) {
                both_hands(ui, page, &start, walrus);
                ui.add_space(page.len(16.0));
            }
            // The player first.
            let mut order: Vec<&(&Row, Face)> = rows.iter().collect();
            order.sort_by_key(|(row, _)| row.key != self.who);
            for (row, face) in order {
                kit::divider(ui);
                let (line, gain) = row
                    .hands
                    .get(i)
                    .map_or(("Out of chips".to_owned(), None), |p| {
                        (did(p), Some(p.gain))
                    });
                entry(ui, page, &face.owner, &line, gain);
            }
        });
    }
}

/// "Everyone got" at the left, "Walrus had" at the right.
fn both_hands(ui: &mut egui::Ui, page: &Stage, start: &[Card], walrus: &[Card]) {
    let k = page.u;
    let card = igloo_art::CARD * (62.0 * k / igloo_art::CARD.y);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, card.y + 22.0 * k), Sense::hover());
    let (mine, theirs) = (cards::total_words(start), cards::total_words(walrus));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Label,
            true,
            format!("Everyone got {mine}, the Walrus had {theirs}"),
        )
    });
    let painter = ui.painter();
    let label = |at: Pos2, align: Align2, line: String| {
        painter.text(at, align, line, mono(11.0 * k), kit::pal::muted());
    };
    label(
        rect.left_top(),
        Align2::LEFT_TOP,
        format!("EVERYONE GOT {mine}"),
    );
    label(
        rect.right_top(),
        Align2::RIGHT_TOP,
        format!("WALRUS HAD {theirs}"),
    );
    let top = rect.top() + 22.0 * k;
    for (i, c) in start.iter().enumerate() {
        cards::face_up(
            painter,
            Rect::from_min_size(pos2(rect.left() + i as f32 * (card.x + 6.0 * k), top), card),
            *c,
            false,
        );
    }
    // Over each other if it drew many.
    let room = width - 2.0 * card.x - 20.0 * k;
    let step =
        (card.x + 6.0 * k).min((room - card.x) / walrus.len().saturating_sub(1).max(1) as f32);
    let from = rect.right() - card.x - step * walrus.len().saturating_sub(1) as f32;
    for (i, c) in walrus.iter().enumerate() {
        cards::face_up(
            painter,
            Rect::from_min_size(pos2(from + step * i as f32, top), card),
            *c,
            false,
        );
    }
}

/// One friend's line in the details: who, what they did, what it came to.
fn entry(ui: &mut egui::Ui, page: &Stage, owner: &str, line: &str, gain: Option<i64>) {
    let k = page.u;
    let width = ui.available_width();
    let (name, number) = (74.0 * k, 46.0 * k);
    let galley = ui.painter().layout(
        line.to_owned(),
        text(13.0 * k),
        kit::pal::text(),
        width - name - number - 8.0 * k,
    );
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, galley.size().y + 8.0 * k), Sense::hover());
    let gain = gain.map(|g| {
        (
            if g > 0 {
                format!("+{g}")
            } else {
                g.to_string()
            },
            if g > 0 {
                kit::pal::mint()
            } else if g < 0 {
                kit::pal::amber()
            } else {
                kit::pal::text()
            },
        )
    });
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Label,
            true,
            format!("{owner}: {line} {}", gain.as_ref().map_or("", |g| &g.0)),
        )
    });
    let painter = ui.painter();
    let top = rect.top() + 4.0 * k;
    kit::paint::text_elided(
        painter,
        pos2(rect.left(), top + 8.0 * k),
        owner,
        text_strong(13.0 * k),
        kit::pal::warm_white(),
        name - 8.0 * k,
    );
    painter.galley(pos2(rect.left() + name, top), galley, kit::pal::text());
    if let Some((number, color)) = gain {
        painter.text(
            pos2(rect.right(), top + k),
            Align2::RIGHT_TOP,
            number,
            mono(13.0 * k),
            color,
        );
    }
}

fn legend(ui: &mut egui::Ui, page: &Stage, waiting: Option<&str>) {
    let k = page.u;
    // Whole points, or a scaled row lands between two of them.
    let side = (14.0 * k).round();
    ui.add_space((8.0 * k).round());
    ui.horizontal_wrapped(|ui| {
        for (gain, label) in [(1, "Won"), (-1, "Lost"), (0, "Even")] {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            square(ui.painter(), rect.center(), side, gain);
            kit::mono_label(ui, label, 11.0 * k, kit::pal::muted(), 0.14);
            ui.add_space((16.0 * k).round());
        }
    });
    if let Some(waiting) = waiting {
        ui.add_space((4.0 * k).round());
        kit::mono_label(ui, waiting, 11.0 * k, kit::pal::muted(), 0.14);
    }
}

/// The shells for playing, and who wears the crown.
fn reward(ui: &mut egui::Ui, page: &Stage, shells: &Shells, crown: &str) {
    let k = page.u;
    let response = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(78.0, 20.0) * k, Sense::hover());
                amount(
                    ui.painter(),
                    rect.left_center(),
                    18.0 * k,
                    igloo_art::paint_shell,
                    &format!("+{}", shells.short()),
                    kit::pal::amber(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("For playing today, the same for everyone. {crown}"))
                            .font(text(14.0 * k))
                            .color(kit::pal::text()),
                    )
                    .wrap(),
                );
            });
        })
        .response;
    let r = response.rect;
    let points = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    ui.painter().extend(egui::Shape::dashed_line(
        &points,
        Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.5)),
        4.0,
        4.0,
    ));
}

impl Daily {
    /// UI testing and debug pictures (`Cards::show_hands`).
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn preview(
        &mut self,
        state: &str,
        settings: &mut SettingsStore,
        friends: &mut crate::services::friends::Friends,
    ) {
        use crate::services::hands::fake;
        if friends.others().is_empty() {
            friends.make_up(5);
        }
        *self = Daily::default();
        if state == "signed-out" {
            settings
                .update(|s| (s.account, s.sign_in_ready, s.sign_in_needed) = (None, true, false));
            return;
        }
        let own = buddy::of(settings.get()).buddy;
        settings.update(|s| {
            s.sign_in_ready = true;
            if s.account.is_none() {
                s.account = Some(Me {
                    key: "preview".into(),
                    name: "Sammy".into(),
                    avatar: None,
                    approved: true,
                    buddy: own,
                    pick_key: String::new(),
                    suggested_name: String::new(),
                    keep: None,
                    minecraft: None,
                });
            }
        });
        if state == "live" {
            return;
        }
        let me = settings
            .get()
            .account
            .as_ref()
            .map(|a| a.key.clone())
            .unwrap_or_default();
        let keys: Vec<String> = friends.others().iter().map(|f| f.key.clone()).collect();
        let site = if state == "picked" { "board" } else { state };
        self.hands = Hands::fake(fake::new(site, &me, &keys));
        self.picked = if state == "picked" { 6 } else { 0 };
        self.yesterday = state == "yesterday";
        self.playing = matches!(state, "playing" | "insurance" | "over" | "last");
        // Nine hands are behind them: the tenth is about to be bet.
        self.moved = if state == "last" { HANDS as u32 - 1 } else { 0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::friends::Friends;
    use banada_core::hands::Move;

    fn played(dealer: &[u8], hands: &[&[u8]], moves: &[(Play, usize, &[u8])]) -> Played {
        let hand = |cards: &&[u8]| rules::Hand {
            cards: cards.iter().copied().map(Card).collect(),
            doubled: false,
            done: true,
            outcome: None,
        };
        Played {
            round: Round {
                stake: rules::Stake::Shells(50),
                dealer: dealer.iter().copied().map(Card).collect(),
                hands: hands.iter().map(hand).collect(),
                asks: false,
                insured: 0,
                sides: Vec::new(),
            },
            moves: moves
                .iter()
                .map(|(play, hand, cards)| Move {
                    play: *play,
                    hand: *hand,
                    cards: cards.iter().copied().map(Card).collect(),
                    total: 0,
                })
                .collect(),
            gain: 0,
        }
    }

    #[test]
    fn what_they_did_in_words() {
        // 9 is a ten, 5 a six, 3 a four, 0 an ace, 7 an eight, 12 a king.
        let nine = [9, 8];
        for (dealer, hands, moves, words) in [
            (
                nine,
                vec![&[9u8, 5][..]],
                vec![(Play::Stand, 0, &[][..])],
                "Stood on 16",
            ),
            (
                nine,
                vec![&[9, 5, 3][..]],
                vec![(Play::Hit, 0, &[3][..])],
                "Hit, got a 4 for 20",
            ),
            (
                nine,
                vec![&[9, 5, 1, 0][..]],
                vec![(Play::Hit, 0, &[1][..]), (Play::Hit, 0, &[0][..])],
                "Hit, got a 2 and an ace for 19",
            ),
            (
                nine,
                vec![&[9, 5, 12][..]],
                vec![(Play::Hit, 0, &[12][..])],
                "Hit, got a king and went over (26)",
            ),
            (
                nine,
                vec![&[5, 3, 7][..]],
                vec![(Play::Double, 0, &[7][..])],
                "Doubled, got an 8 for 18",
            ),
            (
                nine,
                vec![&[9, 5][..]],
                vec![(Play::Surrender, 0, &[][..])],
                "Surrendered",
            ),
            (nine, vec![&[9, 0][..]], vec![], "Had blackjack"),
            (
                [0, 9],
                vec![&[9, 5][..]],
                vec![(Play::Decline, 0, &[][..])],
                "Walrus had blackjack",
            ),
            (
                [0, 5],
                vec![&[9, 7][..]],
                vec![(Play::Insure, 0, &[][..]), (Play::Stand, 0, &[][..])],
                "Took insurance, stood on 18",
            ),
            (
                nine,
                vec![&[7, 9][..], &[7, 1, 12][..]],
                vec![
                    (Play::Split, 0, &[9, 1][..]),
                    (Play::Stand, 0, &[][..]),
                    (Play::Hit, 1, &[12][..]),
                ],
                "Split: stood on 18; hit, got a king for 20",
            ),
        ] {
            assert_eq!(did(&played(&dealer, &hands, &moves)), words);
        }
        assert_eq!(
            listed(&["Sam".into(), "Jo".into(), "Kim".into()]),
            "Sam, Jo and Kim"
        );
    }

    /// The page against the fake site, frame by frame, without a window.
    struct Rig {
        ctx: egui::Context,
        daily: Daily,
        igloo: Igloo,
        settings: SettingsStore,
        notes: Notifications,
        friends: Friends,
        time: f64,
    }

    impl Rig {
        fn new(state: &str) -> Rig {
            let ctx = egui::Context::default();
            kit::setup(&ctx);
            let (mut settings, mut friends, mut daily) = (
                super::super::tests::settings(),
                Friends::default(),
                Daily::default(),
            );
            daily.preview(state, &mut settings, &mut friends);
            let mut igloo = Igloo::open(None, "x");
            igloo.update(|s| s.shells = 100u32.into());
            Rig {
                ctx,
                daily,
                igloo,
                settings,
                notes: Notifications::default(),
                friends,
                time: 5.0,
            }
        }

        /// Frames until the site has answered and the cards lie there; what
        /// the last one says.
        fn settle(&mut self) -> String {
            let mut said = String::new();
            for frame in 0..400 {
                self.time += 0.05;
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1400.0))),
                    time: Some(self.time),
                    ..Default::default()
                };
                let mut desk = Desk {
                    igloo: &mut self.igloo,
                    settings: &mut self.settings,
                    notes: &mut self.notes,
                    moves: true,
                    village: &mut Default::default(),
                };
                let (daily, friends, time) = (&mut self.daily, self.friends.others(), self.time);
                let mut out = self.ctx.run_ui(input, |ui| {
                    daily.poll(ui, &mut desk);
                    daily.show(ui, &mut desk, friends, time);
                });
                out.textures_delta.clear();
                said.clear();
                out.shapes.iter().for_each(|s| read(&s.shape, &mut said));
                if self.daily.hands.busy() {
                    std::thread::sleep(Duration::from_millis(5));
                } else if frame > 100 {
                    break;
                }
            }
            said
        }

        fn play(&mut self, play: Play) -> String {
            self.daily.hands.ask(Some(play), || {});
            self.settle()
        }
    }

    fn read(shape: &egui::Shape, words: &mut String) {
        match shape {
            egui::Shape::Text(t) => {
                words.push_str(t.galley.text());
                words.push('\n');
            }
            egui::Shape::Vec(all) => all.iter().for_each(|s| read(s, words)),
            _ => {}
        }
    }

    #[test]
    fn a_hand_on_the_table_hides_the_walrus_card_until_it_ends() {
        let mut rig = Rig::new("playing");
        let said = rig.settle();
        assert!(
            said.contains("HAND 3 OF 10") && said.contains("STAND\n"),
            "{said}"
        );
        assert_eq!(
            rig.daily
                .hands
                .answer()
                .and_then(|a| a.round.as_ref())
                .map(|r| r.dealer.len()),
            Some(1)
        );
        let said = rig.play(Play::Stand);
        assert!(
            said.contains("NEXT HAND") && said.contains("WALRUS "),
            "{said}"
        );
    }

    #[test]
    fn the_last_hand_pays_once_and_leads_to_the_board() {
        let mut rig = Rig::new("last");
        let said = rig.settle();
        assert!(
            said.contains("HAND 10 OF 10") && said.contains("DEAL 50\n"),
            "{said}"
        );
        assert_eq!(rig.igloo.get().shells, 100);
        let mut said = rig.play(Play::Deal(10));
        for play in [Play::Decline, Play::Stand] {
            if rig.daily.hands.answer().is_some_and(|a| a.can(play)) {
                said = rig.play(play);
            }
        }
        assert!(said.contains("SEE THE BOARD"), "{said}");
        assert_eq!(
            (rig.igloo.get().shells, rig.igloo.get().hands_paid),
            ((100u32 + REWARD_SHELLS).into(), 20_000)
        );
        assert!(
            rig.daily.hands.answer().is_some_and(|a| !a.reward),
            "the site was told"
        );
        rig.daily.moved = 10;
        let said = rig.settle();
        for want in [
            "Same cards, who did best?",
            "Pixel",
            "Biscuit",
            "HAND 1 · WHAT EVERYONE DID",
            "+15",
        ] {
            assert!(said.contains(want), "{want}: {said}");
        }
        assert_eq!(rig.igloo.get().shells, 100 + REWARD_SHELLS);
        // Every hand of the run once, however many frames.
        let hands = rig.daily.hands.answer().map_or(0, |a| a.past.len()) as u64;
        assert_eq!(
            (rig.igloo.get().stats.twentyone.daily.rounds, hands),
            (hands, 10)
        );
    }

    #[test]
    fn before_a_run_and_without_the_site() {
        let said = Rig::new("intro").settle();
        assert!(
            said.contains("PLAY TODAY'S HANDS")
                && said.contains("SAM AND ALEX HAVE PLAYED TODAY.")
                && !said.contains("CHIPS\n"),
            "{said}"
        );
        let said = Rig::new("off").settle();
        assert!(
            said.contains("The server is off") && said.contains("TRY AGAIN"),
            "{said}"
        );
        let said = Rig::new("signed-out").settle();
        assert!(said.contains("Sign in with Discord"), "{said}");
    }

    fn hand(cards: &[u8]) -> rules::Hand {
        rules::Hand {
            cards: cards.iter().copied().map(Card).collect(),
            doubled: false,
            done: false,
            outcome: None,
        }
    }

    /// The fake site of `state`, its answers changed by `with` before they
    /// reach the page.
    fn site(
        rig: &mut Rig,
        state: &str,
        with: impl Fn(&banada_core::hands::Ask, &mut Answer) -> Result<(), Problem>
            + Send
            + Sync
            + 'static,
    ) {
        use crate::services::hands::fake;
        let keys: Vec<String> = rig.friends.others().iter().map(|f| f.key.clone()).collect();
        let real = fake::new(
            state,
            &rig.settings
                .get()
                .account
                .as_ref()
                .map(|a| a.key.clone())
                .unwrap_or_default(),
            &keys,
        );
        rig.daily.hands = Hands::fake(std::sync::Arc::new(move |ask| {
            let mut answer = real(ask)?;
            with(ask, &mut answer)?;
            Ok(answer)
        }));
    }

    #[test]
    fn a_site_that_cant_be_heard_is_said_at_the_table() {
        let mut rig = Rig::new("playing");
        site(&mut rig, "playing", |ask, _| {
            if ask.play.is_some() {
                Err(Problem::SiteOff)
            } else {
                Ok(())
            }
        });
        rig.settle();
        let said = rig.play(Play::Hit);
        assert!(
            said.contains("The server is off")
                && said.contains("TRY AGAIN")
                && said.contains("STAND\n"),
            "{said}"
        );
    }

    #[test]
    fn the_score_counts_only_what_has_come_home() {
        let mut rig = Rig::new("last");
        rig.settle();
        let before = rig.daily.hands.answer().map_or(0, |a| a.chips);
        // A bet on the ring is taken off the score.
        let said = rig.settle();
        assert!(
            said.contains(&format!("{} chips", thousands(before - 50))),
            "{said}"
        );
    }

    #[test]
    fn the_bet_goes_back_click_by_click_and_stays_within_the_site() {
        let mut daily = Daily::default();
        assert_eq!((daily.bet.n, daily.chip), (50, 1));
        // Each click on a chip or the ring is one step back.
        for press in [
            table::Press::Chip(2),
            table::Press::Ring,
            table::Press::Double,
            table::Press::Max,
        ] {
            daily.press(press, MAX_BET);
        }
        assert_eq!(daily.bet.n, MAX_BET);
        for want in [300, 150, 50] {
            daily.press(table::Press::Undo, MAX_BET);
            assert_eq!(daily.bet.n, want);
        }
        // Nothing left to remember: the smallest chip goes.
        daily.press(table::Press::Undo, MAX_BET);
        assert_eq!(daily.bet.n, 0);
        // Clearing can be taken back, and a smaller purse isn't a step.
        daily.press(table::Press::Ring, MAX_BET);
        daily.press(table::Press::Clear, MAX_BET);
        daily.press(table::Press::Undo, 40);
        assert_eq!(daily.bet.n, 40);
        assert_eq!(
            (table::most_of(5000), table::most_of(47), table::most_of(9)),
            (MAX_BET, 40, 0)
        );
    }

    /// What is seen, whatever the piles and cards are called.
    type Picture = (Vec<(Vec<u8>, u32, bool)>, usize, [u32; 3], u64, At);

    fn picture(s: &Show) -> Picture {
        (
            s.hands
                .iter()
                .map(|h| (h.cards.iter().map(|c| c.1 .0).collect(), h.bet, h.doubled))
                .collect(),
            s.dealer,
            s.insured,
            s.taken,
            s.stage,
        )
    }

    #[test]
    fn random_play_ends_in_the_same_picture_as_fast_forward() {
        use banada_core::hands::Seat;
        let mut random = 11u64;
        let mut roll = move |n: u64| {
            random = random
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (random >> 33) % n
        };
        let (mut splits, mut insured) = (0, 0);
        for seed in 1..=800u64 {
            let mut seat = Seat {
                chips: 1000,
                table: Table::shuffled(seed),
                walrus: Table::shuffled(seed + 5000),
            };
            let bet = 10 * (1 + roll(20) as u32);
            rules::deal(&mut seat, rules::Stake::Shells(bet), || 1).unwrap();
            let mut show = Show::default();
            // As the site answers: one card of the Walrus's until the end.
            let sent = |seat: &Seat| {
                let mut round = seat.table.round.clone().unwrap();
                if !round.over() {
                    round.dealer.truncate(1);
                }
                Answer {
                    chips: seat.chips,
                    hand: 1,
                    round: Some(round),
                    ..Answer::default()
                }
            };
            let lay = |show: &mut Show, seat: &Seat| {
                let answer = sent(seat);
                let round = answer.round.clone().unwrap();
                let table = table::table_of(&round);
                let mut steps = 0;
                while let Some(step) = show.next(&table).filter(|s| *s != Step::Clear) {
                    show.apply(step, &table);
                    steps += 1;
                    assert!(
                        steps < 100,
                        "seed {seed}: it never stands still at {step:?}"
                    );
                    // Nothing lies there that the site hasn't sent.
                    let cards: Vec<Card> = round
                        .hands
                        .iter()
                        .flat_map(|h| h.cards.iter().copied())
                        .collect();
                    assert!(
                        show.hands
                            .iter()
                            .flat_map(|h| &h.cards)
                            .all(|c| cards.contains(&c.1)),
                        "seed {seed}"
                    );
                    assert!(show.dealer <= round.dealer.len().max(2), "seed {seed}");
                    assert!(
                        round.over() || !show.open() && show.stage < At::Result,
                        "seed {seed}"
                    );
                    // The score: never more than there was until it is home.
                    let chips = table::chips_shown(&answer, Some(&table), Some(show), 0);
                    if show.stage < At::Counted {
                        assert_eq!(u64::from(chips), 1000 - show.taken, "seed {seed} {step:?}");
                    } else {
                        assert_eq!(chips, seat.chips, "seed {seed}");
                    }
                }
                assert!(show.fits(&table), "seed {seed}");
                table
            };
            let mut table = lay(&mut show, &seat);
            while seat.table.playing() {
                let round = seat.table.round.as_ref().unwrap();
                if round.asks {
                    if roll(2) == 0 && rules::can_insure(&seat) {
                        insured += 1;
                        rules::insure(&mut seat);
                    } else if round.even_money() && roll(2) == 0 {
                        rules::even_money(&mut seat);
                    } else {
                        rules::decline(&mut seat);
                    }
                } else if rules::can_split(&seat) && roll(4) > 0 {
                    splits += 1;
                    rules::split(&mut seat);
                } else if rules::can_double(&seat) && roll(6) == 0 {
                    rules::double(&mut seat);
                } else if rules::can_surrender(&seat) && roll(10) == 0 {
                    rules::surrender(&mut seat);
                } else if roll(2) == 0 {
                    rules::hit(&mut seat);
                } else {
                    rules::stand(&mut seat);
                }
                table = lay(&mut show, &seat);
            }
            assert_eq!(show.stage, At::Counted, "seed {seed}");
            let mut at_once = Show::default();
            at_once.forward(&table, Some(Step::Clear));
            assert_eq!(picture(&show), picture(&at_once), "seed {seed}");
        }
        assert!(splits > 5 && insured > 5, "{splits} {insured}");
    }

    #[test]
    fn the_hands_of_the_day_fit_every_window() {
        let states = [
            ("intro", true),
            ("playing", false),
            ("insurance", false),
            ("over", false),
            ("last", false),
            ("board", true),
            ("yesterday", true),
            ("off", true),
            ("split", false),
            ("split over", false),
            ("trouble", false),
        ];
        for (turn, (state, scrolls)) in states.into_iter().enumerate() {
            let fake = match state {
                "split" | "split over" | "trouble" => "playing",
                word => word,
            };
            let mut rig = Rig::new(fake);
            if state.starts_with("split") {
                // Four hands, the most there can be.
                let over = state == "split over";
                site(&mut rig, fake, move |_, answer| {
                    if let Some(round) = &mut answer.round {
                        round.hands = [[7, 28], [20, 2], [33, 0], [7, 17]]
                            .iter()
                            .map(|c| hand(c))
                            .collect();
                        if over {
                            round.dealer = [8, 25, 3].map(Card).to_vec();
                            round.hands.iter_mut().for_each(|h| {
                                (h.done, h.outcome) = (true, Some(rules::Outcome::Lose))
                            });
                        }
                    }
                    Ok(())
                });
            }
            if state == "trouble" {
                site(&mut rig, fake, |ask, _| {
                    if ask.play.is_some() {
                        Err(Problem::SiteOff)
                    } else {
                        Ok(())
                    }
                });
            }
            rig.settle();
            if state == "trouble" {
                rig.play(Play::Hit);
            }
            let Rig {
                ctx,
                daily,
                igloo,
                settings,
                notes,
                friends,
                ..
            } = &mut rig;
            crate::shell::games::tabletop::sweep::sweep(ctx, state, turn, scrolls, |input| {
                let time = input.time.unwrap_or_default();
                let mut desk = Desk {
                    igloo,
                    settings,
                    notes,
                    moves: false,
                    village: &mut Default::default(),
                };
                ctx.run_ui(input, |ui| {
                    daily.show(ui, &mut desk, friends.others(), time);
                })
            });
        }
    }
}
