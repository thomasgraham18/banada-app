//! Solo: the player against buddies. What happens is in `games::holdem`; this
//! paces it and draws it. The order is always: change, save, and only once
//! that is on disk (`Igloo::settled`), draw.

use std::time::Duration;

use eframe::egui::UiBuilder;

use banada_core::holdem::{
    advice, decide, mine, table, Emote, Game, Gesture, Mine, Move, Rng, Shown, Style, TableView,
    REGULARS, SEATS,
};

use super::{
    super::{
        cards::REST,
        tabletop::{self as tt, Action},
        *,
    },
    below,
    controls::{self, Controls},
    felt::{Felt, Scene, Seat},
    guide,
    lines::{self, Event},
    words,
};
use crate::games::{
    blackjack::fresh_seed,
    economy,
    holdem::{self as rules, Pal, Solo, ME, PALS},
};

/// The seats the buddies take, by how many there are (3 to 5).
const CHAIRS: [&[usize]; 3] = [&[2, 3, 5], &[1, 2, 3, 4], &[1, 2, 3, 4, 5]];

/// The game in memory, and what of the save it was made from.
struct Live {
    game: Game,
    seed: u64,
    hand: u32,
    moves: usize,
}

impl Live {
    fn is_of(&self, solo: &Solo) -> bool {
        (self.seed, self.hand, self.moves) == (solo.seed, solo.hand_no, solo.moves.len())
    }
}

pub struct SoloTable {
    live: Option<Live>,
    /// What is on screen: the table as it was when last saved.
    drawn: Option<(TableView, Mine)>,
    felt: Felt,
    controls: Controls,
    /// Cards are still being laid.
    busy: bool,
    /// When a buddy moves, or the next street comes.
    due: Option<f64>,
    /// When the hand ended, or the last button was pressed.
    since: f64,
    seats: [Seat; SEATS],
    /// The hand whose end was remarked on.
    remarked: u32,
    /// For pauses and chatter. Never for cards.
    dice: Rng,
    /// For the next new game.
    seed: u64,
    opponents: usize,
    /// The last hand stays on screen until this is pressed.
    ending: bool,
    /// The list of hands between games.
    hands: bool,
    leaving: bool,
    /// Choosing who to play, though a game is over.
    choosing: bool,
}

impl Default for SoloTable {
    fn default() -> Self {
        let seed = fresh_seed();
        SoloTable {
            live: None,
            drawn: None,
            felt: Felt::default(),
            controls: Controls::default(),
            busy: false,
            due: None,
            since: -REST,
            seats: Default::default(),
            remarked: 0,
            dice: Rng::new(seed.rotate_left(17)),
            seed,
            opponents: 4,
            ending: false,
            hands: false,
            leaving: false,
            choosing: false,
        }
    }
}

/// The friends' buddies of the lineup, as buddies to play.
fn pals_of(friends: &[Friend]) -> Vec<Pal> {
    friends
        .iter()
        .take(PALS)
        .map(|f| {
            let looks = Dressed::from_card(&f.card);
            Pal {
                key: f.key.clone(),
                name: f.card.name.clone(),
                buddy: f.card.buddy,
                stage: f.card.stage(),
                hat: looks.hat,
                skill: rules::skill(f.card.stage()),
                worn: f.card.worn,
            }
        })
        .collect()
}

fn regulars() -> Vec<Pal> {
    REGULARS
        .iter()
        .map(|r| Pal {
            key: r.key.to_owned(),
            name: r.name.to_owned(),
            buddy: r.buddy(),
            stage: Stage::ALL[usize::from(r.skill.min(3))],
            hat: None,
            skill: r.skill,
            worn: None,
        })
        .collect()
}

fn shuffle<T>(list: &mut [T], dice: &mut Rng) {
    for i in (1..list.len()).rev() {
        list.swap(i, dice.below(i as u32 + 1) as usize);
    }
}

/// Who sits down against the player: friends' buddies first, then regulars
/// (none by the player's buddy's own name).
fn cast(pals: &[Pal], mine: &str, seed: u64, n: usize) -> Vec<Pal> {
    let mut dice = Rng::new(seed);
    let (mut all, mut fill) = (pals.to_vec(), regulars());
    shuffle(&mut all, &mut dice);
    shuffle(&mut fill, &mut dice);
    all.extend(fill.into_iter().filter(|p| p.name != mine));
    all.truncate(n);
    all
}

/// Every seat: the player in `ME`, the others spread around.
fn seated(me: Pal, others: Vec<Pal>) -> Vec<Option<Pal>> {
    let mut seats = vec![None; SEATS];
    let chairs = CHAIRS[others.len().clamp(3, 5) - 3];
    for (pal, &chair) in others.into_iter().zip(chairs) {
        seats[chair] = Some(pal);
    }
    seats[ME] = Some(me);
    seats
}

fn myself(settings: &Settings) -> Pal {
    let d = buddy::of(settings);
    Pal {
        key: "me".into(),
        name: settings.buddy.name.clone(),
        buddy: d.buddy,
        stage: d.stage,
        hat: d.hat,
        skill: rules::skill(d.stage),
        worn: None,
    }
}

fn ordinal(n: usize) -> &'static str {
    ["1st", "2nd", "3rd", "4th", "5th", "6th"]
        .get(n.wrapping_sub(1))
        .copied()
        .unwrap_or("last")
}

impl SoloTable {
    /// Bring the game in step with the save, let the buddies and the dealer
    /// take their turn, and take what is saved to the screen.
    pub fn advance(&mut self, ctx: &egui::Context, desk: &mut Desk, friends: &[Friend]) {
        // Kept for when the site is away.
        let pals = pals_of(friends);
        if !pals.is_empty() && pals != desk.igloo.get().poker.pals {
            desk.igloo.update(|s| s.poker.pals = pals);
        }
        // Nothing moves and nothing new is drawn until the save is on disk.
        if !desk.igloo.settled() {
            ctx.request_repaint_after(Duration::from_millis(10));
            return;
        }
        let Some(solo) = desk.igloo.get().poker.solo.clone() else {
            (self.live, self.drawn) = (None, None);
            return;
        };
        if !self.live.as_ref().is_some_and(|l| l.is_of(&solo)) {
            let mut again = solo.clone();
            let Some(game) = again.resume() else {
                desk.igloo.update(|s| s.poker.solo = None);
                (self.live, self.drawn) = (None, None);
                return;
            };
            self.live = Some(Live {
                game,
                seed: again.seed,
                hand: again.hand_no,
                moves: again.moves.len(),
            });
            // A new game is dealt card by card.
            self.felt = if again.hand_no == 1 && again.moves.is_empty() {
                Felt::unlaid()
            } else {
                Felt::default()
            };
            (self.due, self.remarked, self.seats) = (None, 0, Default::default());
            // What a restart or a quit left out.
            let game = &self.live.as_ref().expect("just made").game;
            desk.igloo.update(|s| {
                s.poker.solo = Some(again);
                rules::record(s, game);
            });
            ctx.request_repaint();
            return;
        }
        self.drawn = self.snapshot(&solo);
    }

    fn snapshot(&self, solo: &Solo) -> Option<(TableView, Mine)> {
        let game = &self.live.as_ref()?.game;
        let hand = game.hand()?;
        let mut chose = [0; SEATS];
        chose[ME] = solo.show;
        Some((
            table(hand, game.hand_no(), &Shown::of(hand, chose)),
            mine(hand, ME),
        ))
    }

    /// Lay the cards, then whoever is next: a buddy, or the dealer. Only when
    /// what is on screen is what is saved.
    fn pace(&mut self, ui: &egui::Ui, desk: &mut Desk, time: f64) {
        let Some((view, _)) = &self.drawn else { return };
        self.busy = self.felt.lay(ui, view, desk.moves, time);
        if self.busy || !desk.igloo.settled() || self.snapshot_is_old(desk) {
            return;
        }
        let Some(mut solo) = desk.igloo.get().poker.solo.clone() else {
            return;
        };
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let Some(hand) = live.game.hand() else { return };
        let (street, turn) = (hand.waiting_for_street(), hand.turn().filter(|&s| s != ME));
        if solo.over() || !(street || turn.is_some()) {
            self.due = None;
            return;
        }
        let due = *self.due.get_or_insert_with(|| {
            let wait = if !street {
                0.55 + f64::from(self.dice.below(800)) / 1000.0
            } else if hand.no_more_betting() {
                1.3
            } else {
                0.6
            };
            time + wait
        });
        if time < due {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(due - time));
            return;
        }
        self.due = None;
        let was_over = solo.over();
        if street {
            rules::street(&mut live.game);
        } else if let Some(seat) = turn {
            let view = table(hand, live.game.hand_no(), &Shown::default());
            let Some(who) = live.game.who(seat) else {
                return;
            };
            let temper = who.temper;
            let mut dice = Rng::new(
                solo.seed ^ u64::from(view.hand) << 32 ^ u64::from(view.step) << 8 ^ seat as u64,
            );
            let thought = decide(&view, &mine(hand, seat), &Style::of(who), &mut dice);
            if !solo.play(&mut live.game, seat, thought.play) {
                return;
            }
            live.moves = solo.moves.len();
            self.seats[seat].gesture = thought.tell.map(|g: Gesture| (g, time));
            let all_in = live
                .game
                .hand()
                .and_then(|h| h.seat(seat))
                .is_some_and(|s| s.all_in && !s.folded);
            let event = match thought.play {
                _ if all_in => Event::AllIn,
                Move::Fold => Event::Fold,
                Move::Check => Event::Check,
                Move::Call => Event::Call,
                Move::Raise { .. } => Event::Raise,
            };
            // Not every time: a table that never stops talking is tiring.
            if all_in || self.dice.below(5) == 0 {
                self.seats[seat].said =
                    Some((lines::said(temper, event, &mut self.dice).to_owned(), time));
            }
        }
        let game = &live.game;
        desk.igloo.update(|s| {
            s.poker.solo = Some(solo);
            rules::record(s, game);
        });
        if !was_over && desk.igloo.get().poker.solo.as_ref().is_some_and(Solo::over) {
            self.ending = true;
        }
        ui.ctx().request_repaint();
    }

    /// The save has moved on since the screen's copy was taken.
    fn snapshot_is_old(&self, desk: &Desk) -> bool {
        let solo = desk.igloo.get().poker.solo.as_ref();
        let now = solo.and_then(|s| self.snapshot(s));
        now != self.drawn
            || !self
                .live
                .as_ref()
                .zip(solo)
                .is_some_and(|(l, s)| l.is_of(s))
    }

    /// A game is on the table: it can be left.
    pub fn playing(&self, desk: &Desk) -> bool {
        let save = desk.igloo.get();
        save.poker.explained && save.poker.solo.as_ref().is_some_and(|s| !s.over())
    }

    /// "Leave game" was pressed: are you sure?
    pub fn leaving(&self) -> bool {
        self.leaving
    }

    pub fn ask_to_leave(&mut self) {
        self.leaving = true;
    }

    /// `ui` is the whole page, under which the top row is drawn already.
    /// `list`: the table's list of hands is open.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        desk: &mut Desk,
        friends: &[Friend],
        list: &mut bool,
        time: f64,
    ) -> Option<Nav> {
        let stage = tt::Stage::new(ui.ctx(), ui.max_rect());
        let save = desk.igloo.get();
        let at_table = save.poker.explained
            && save
                .poker
                .solo
                .as_ref()
                .is_some_and(|s| !s.over() || self.ending);
        if at_table {
            self.table(ui, &stage, desk, list, time);
            return None;
        }
        let mut odds = false;
        below(ui, &stage, |ui, page| {
            if !desk.igloo.get().poker.explained {
                if guide::explain(ui, page, &desk.dressed(), &desk.name(), desk.moves) {
                    desk.igloo.update(|s| s.poker.explained = true);
                    ui.ctx().request_repaint();
                }
                tt::column(ui, page, 640.0, |ui| {
                    odds = odds_link(ui, desk.settings.get())
                });
                return;
            }
            tt::column(ui, page, 760.0, |ui| {
                let label = if self.hands {
                    "Back to the table"
                } else {
                    "Hands, best to worst"
                };
                if tt::button(
                    ui,
                    page,
                    label,
                    "",
                    tt::Weight::Other,
                    true,
                    250.0,
                    desk.moves,
                ) {
                    self.hands = !self.hands;
                    ui.ctx().request_repaint();
                }
                tt::gap(ui, page, 8.0);
                if self.hands {
                    guide::hands(ui, page);
                    tt::gap(ui, page, 8.0);
                    odds = odds_link(ui, desk.settings.get());
                    return;
                }
                match &desk.igloo.get().poker.solo {
                    Some(s) if s.over() && !self.choosing => self.result(ui, page, desk, time),
                    _ => self.setup(ui, page, desk, friends, time),
                }
            });
        });
        odds.then_some(Nav::Go(Page::Fair))
    }

    fn start(&mut self, desk: &mut Desk, others: Vec<Pal>, time: f64) {
        let solo = Solo::start(self.seed, seated(myself(desk.settings.get()), others));
        desk.igloo.update(|s| s.poker.solo = Some(solo));
        self.seed = fresh_seed();
        (
            self.live,
            self.drawn,
            self.ending,
            self.choosing,
            self.leaving,
            self.hands,
        ) = (None, None, false, false, false, false);
        self.since = time;
    }

    fn setup(
        &mut self,
        ui: &mut egui::Ui,
        page: &tt::Stage,
        desk: &mut Desk,
        friends: &[Friend],
        time: f64,
    ) {
        let mut pals = pals_of(friends);
        if pals.is_empty() {
            pals = desk.igloo.get().poker.pals.clone();
        }
        let others = cast(&pals, &desk.name(), self.seed, self.opponents);
        let k = page.u;
        tt::heading(ui, page, "Who's playing?", kit::accent());
        tt::gap(ui, page, 8.0);
        if let Some(n) = tt::choice_row(
            ui,
            page,
            &["3 buddies", "4 buddies", "5 buddies"],
            self.opponents - 3,
        ) {
            self.opponents = n + 3;
            ui.ctx().request_repaint();
        }
        tt::gap(ui, page, 16.0);
        let (row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 130.0 * k), Sense::hover());
        let each = (row.width() / others.len() as f32).min(140.0 * k);
        let from = row.center().x - each * others.len() as f32 / 2.0;
        let style = tt::Type::strong(page, 16.0);
        for (i, pal) in others.iter().enumerate() {
            let middle = from + each * (i as f32 + 0.5);
            let d = pal.dressed();
            let size = 86.0 * k * (0.65 + 0.35 * d.relative_size().min(1.0));
            let foot = crate::shell::buddy::standing(&d, pos2(middle, row.top() + 98.0 * k), size);
            art::paint_buddy(ui.painter(), &d, foot, size, Default::default());
            let name = tt::words(
                ui.painter(),
                pos2(middle, row.top() + 106.0 * k),
                Align2::CENTER_TOP,
                each - 6.0,
                &pal.name,
                &style,
                kit::pal::warm_white(),
            );
            tt::named(ui, name, &pal.name);
        }
        tt::gap(ui, page, 16.0);
        if tt::button(
            ui,
            page,
            "Deal",
            "",
            tt::Weight::Main,
            time - self.since >= REST,
            260.0,
            desk.moves,
        ) {
            self.start(desk, others, time);
            ui.ctx().request_repaint();
        }
        tt::gap(ui, page, 8.0);
        let prize = if desk.igloo.get().today.poker_solo {
            "Today's prize has been played for. This one is just for fun.".to_owned()
        } else {
            let [first, second] =
                [1, 2].map(|place| economy::holdem::solo_worth(desk.igloo.get(), place).words());
            format!("In today's first game the Walrus pays {first} shells for first place and {second} for second.")
        };
        tt::say(ui, page, &prize, 16.0, kit::pal::text());
        tt::say(
            ui,
            page,
            "Everyone starts with 1,000 chips. Chips are never shells.",
            16.0,
            kit::pal::muted(),
        );
    }

    fn result(&mut self, ui: &mut egui::Ui, page: &tt::Stage, desk: &mut Desk, time: f64) {
        let Some(solo) = desk.igloo.get().poker.solo.clone() else {
            return;
        };
        let place = solo.place().unwrap_or(solo.places.len());
        let title = if place == 1 {
            "You win!".to_owned()
        } else {
            format!("You came {}", ordinal(place))
        };
        let k = page.u;
        tt::title(ui, page, &title);
        let color = if solo.paid.is_some_and(|n| !n.is_zero()) {
            kit::pal::mint()
        } else {
            kit::pal::text()
        };
        let prize = match solo.paid {
            Some(n) if n.is_zero() => format!(
                "The Walrus pays first and second. {} place gets a friendly nod.",
                ordinal(place)
            ),
            Some(n) => format!("The Walrus slides you {} shells.", n.words()),
            None => "Today's prize was already played for. Good game all the same.".to_owned(),
        };
        tt::say(ui, page, &prize, 18.0, color);
        tt::gap(ui, page, 8.0);
        let width = ui.available_width().min(420.0 * k);
        let each = 40.0 * k;
        let (all, _) =
            ui.allocate_exact_size(vec2(width, each * solo.places.len() as f32), Sense::hover());
        for (i, &seat) in solo.places.iter().enumerate() {
            let row = Rect::from_min_size(
                pos2(all.left(), all.top() + each * i as f32),
                vec2(width, each - 3.0 * k),
            );
            let mine = seat == ME;
            let line = if mine {
                kit::accent()
            } else {
                kit::look().line
            };
            ui.painter().rect_stroke(
                row,
                kit::radius::BUTTON,
                Stroke::new(1.0, line),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                pos2(row.left() + 14.0 * k, row.center().y),
                Align2::LEFT_CENTER,
                ordinal(i + 1),
                mono(15.0 * k),
                if i < 2 {
                    kit::pal::amber()
                } else {
                    kit::pal::muted()
                },
            );
            let look = if mine {
                Some(desk.dressed())
            } else {
                solo.pal(seat).map(Pal::dressed)
            };
            if let Some(d) = look {
                let size = 34.0 * k;
                let foot = crate::shell::buddy::standing(
                    &d,
                    pos2(row.left() + 80.0 * k, row.bottom() - 2.0 * k),
                    size,
                );
                art::paint_buddy(ui.painter(), &d, foot, size, Default::default());
            }
            let name = match solo.pal(seat) {
                Some(p) if mine => format!("{} (you)", p.name),
                Some(p) => p.name.clone(),
                None => String::new(),
            };
            let style = tt::Type::strong(page, 16.0);
            let at = tt::words(
                ui.painter(),
                pos2(row.left() + 108.0 * k, row.center().y),
                Align2::LEFT_CENTER,
                row.width() - 116.0 * k,
                &name,
                &style,
                kit::pal::warm_white(),
            );
            tt::named(ui, at, &name);
        }
        tt::gap(ui, page, 16.0);
        let rested = time - self.since >= REST;
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        kit::centred_row(ui, "holdem-again", |ui| {
            ui.spacing_mut().item_spacing.x = 16.0 * k;
            if tt::button(
                ui,
                page,
                "Play again",
                "",
                tt::Weight::Main,
                rested,
                220.0,
                desk.moves,
            ) {
                let others = cast(
                    &desk.igloo.get().poker.pals,
                    &desk.name(),
                    self.seed,
                    solo.opponents().clamp(3, 5),
                );
                self.start(desk, others, time);
                ui.ctx().request_repaint();
            }
            if tt::button(
                ui,
                page,
                "Choose the table",
                "",
                tt::Weight::Other,
                true,
                220.0,
                desk.moves,
            ) {
                (self.choosing, self.opponents) = (true, solo.opponents().clamp(3, 5));
                ui.ctx().request_repaint();
            }
        });
    }

    /// Words when a hand ends: the winners cheer, the player's buddy minds.
    fn remark(&mut self, view: &TableView, time: f64) {
        let Some(end) = view
            .end
            .as_ref()
            .filter(|_| !self.busy && self.remarked != view.hand)
        else {
            return;
        };
        self.remarked = view.hand;
        self.since = time;
        let Some(live) = &self.live else { return };
        for seat in 0..SEATS {
            let Some(who) = live.game.who(seat) else {
                continue;
            };
            let won = end.won.get(seat).is_some_and(|&n| n > 0);
            let out = view.seats.get(seat).is_some_and(|s| !s.out && s.stack == 0);
            if seat == ME {
                let played = view.seats.get(seat).is_some_and(|s| !s.folded && !s.out);
                let words = match () {
                    _ if won => "Hooray!",
                    _ if played => "Next time",
                    _ => continue,
                };
                self.seats[seat].said = Some((words.to_owned(), time));
                self.seats[seat].reaction =
                    Some((if won { Emote::Cheer } else { Emote::Facepalm }, time));
            } else if out || won && self.dice.below(2) == 0 {
                let event = if out { Event::Out } else { Event::Win };
                self.seats[seat].said = Some((
                    lines::said(who.temper, event, &mut self.dice).to_owned(),
                    time,
                ));
                self.seats[seat].reaction =
                    Some((if out { Emote::Facepalm } else { Emote::Cheer }, time));
            }
        }
    }

    fn table(
        &mut self,
        ui: &mut egui::Ui,
        stage: &tt::Stage,
        desk: &mut Desk,
        list: &mut bool,
        time: f64,
    ) {
        // The cards are laid and the others move before anything is drawn.
        // Nobody moves while the player is asking themselves something.
        if !self.leaving {
            self.pace(ui, desk, time);
        }
        let Some((view, own)) = self.drawn.clone() else {
            ui.ctx().request_repaint_after(Duration::from_millis(10));
            return;
        };
        let Some(solo) = desk.igloo.get().poker.solo.clone() else {
            return;
        };
        self.remark(&view, time);
        let seats: [Option<Seat>; SEATS] = std::array::from_fn(|i| {
            let pal = solo.pal(i)?;
            let look = if i == ME {
                desk.dressed()
            } else {
                pal.dressed()
            };
            let name = if i == ME {
                desk.name()
            } else {
                pal.name.clone()
            };
            Some(Seat {
                name,
                look: Some(look),
                ..self.seats[i].clone()
            })
        });
        let name = |i: usize| {
            if i == ME {
                "you".to_owned()
            } else {
                solo.pal(i).map_or_else(String::new, |p| p.name.clone())
            }
        };
        let alone = view.end.is_some()
            && view.seats.iter().filter(|s| !s.out && !s.folded).count() == 1
            && view
                .end
                .as_ref()
                .is_some_and(|e| e.won.get(ME).is_some_and(|&n| n > 0));
        let call = own.legal.and_then(|l| l.call);
        let walrus = match () {
            _ if self.leaving => "Leave this game? It counts as finishing last.".to_owned(),
            _ if self.busy && view.board.is_empty() => "Mind the cold ones.".to_owned(),
            _ if view.end.is_some() && solo.over() => {
                "That's the game. Well played, all.".to_owned()
            }
            _ if alone && solo.show == 0 => {
                "All folded. Show your cards, or keep them to yourself.".to_owned()
            }
            _ if alone => "There, now they've seen.".to_owned(),
            _ if view.end.is_some() => "Chips to the winner.".to_owned(),
            _ if view.turn == Some(ME)
                && own.cards.len() == 2
                && view.hand == 1
                && view.board.is_empty() =>
            {
                "Your turn. Fold, call or raise.".to_owned()
            }
            _ => match view.turn {
                Some(ME) => call.map_or_else(
                    || "Your turn. No hurry.".to_owned(),
                    |n| format!("{} to stay in. No hurry.", thousands(n)),
                ),
                Some(i) => format!("{} is thinking.", name(i)),
                None => "Here comes the next one.".to_owned(),
            },
        };
        let save = desk.igloo.get();
        let scene = Scene {
            view: &view,
            mine: Some(&own),
            seats: &seats,
            walrus: &walrus,
            aurora: save.uses(Item::CardBacks),
            moves: desk.moves,
            time,
            clock: None,
            trouble: None,
        };
        self.felt.draw(ui, stage, &scene, list);
        if self.leaving {
            self.leave(ui, stage, desk);
        } else if view.end.is_some() && !self.busy {
            self.after_hand(ui, stage, desk, &view, &solo, time);
        } else if view.turn == Some(ME) && own.legal.is_some() {
            self.moves(ui, stage, desk, &view, &own, &solo, time);
        } else {
            let spot = view.seats.get(ME);
            let line = match () {
                _ if self.busy => String::new(),
                _ if spot.is_some_and(|s| s.folded) => {
                    "You folded. Watch the rest of the hand.".to_owned()
                }
                _ if spot.is_some_and(|s| s.all_in) => "You're all in. Here they come.".to_owned(),
                _ if view.turn.is_none()
                    && self
                        .live
                        .as_ref()
                        .and_then(|l| l.game.hand())
                        .is_some_and(|h| h.no_more_betting()) =>
                {
                    "No more betting. Here they come.".to_owned()
                }
                _ => view
                    .turn
                    .map_or_else(String::new, |i| format!("Waiting for {}.", name(i))),
            };
            controls::line(ui, stage, (770.0, 512.0), &line, kit::pal::muted());
        }
    }

    fn leave(&mut self, ui: &mut egui::Ui, stage: &tt::Stage, desk: &mut Desk) {
        if controls::call_to_action(
            ui,
            stage,
            [(-300.0, 320.0), (-250.0, 260.0)],
            "Keep playing",
            "stay at the table",
            true,
            desk.moves,
        ) {
            self.leaving = false;
            ui.ctx().request_repaint();
        }
        let rect = if stage.small {
            [stage.cx() + 30.0, 494.0, 220.0, 62.0]
        } else {
            [stage.cx() + 44.0, 746.0, 256.0, 84.0]
        };
        let action = Action::new("Leave game", "counts as finishing last", kit::pal::coral());
        // Its own scope: the top row's "Leave game" was pressed a moment ago,
        // and one id for both would answer to that press too.
        let mut scope = ui.new_child(
            UiBuilder::new()
                .id_salt("leave-confirm")
                .max_rect(ui.max_rect()),
        );
        if controls::press(
            &mut scope,
            stage,
            rect,
            action,
            (24.0, 15.0),
            (18.0, 13.0),
            desk.moves,
        ) {
            desk.igloo.update(rules::give_up);
            self.leaving = false;
            ui.ctx().request_repaint();
        }
    }

    /// The moves, and asking the buddy.
    #[allow(clippy::too_many_arguments)]
    fn moves(
        &mut self,
        ui: &mut egui::Ui,
        stage: &tt::Stage,
        desk: &mut Desk,
        view: &TableView,
        own: &Mine,
        solo: &Solo,
        time: f64,
    ) {
        let rested = time - self.since >= REST;
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        let ready = own.legal.is_some() && !self.busy && rested && !solo.over();
        let chosen = self.controls.moves(ui, stage, view, own, ready, desk.moves);
        let x0 = stage.cx() - stage.span() / 2.0;
        let at = stage.at(x0, stage.pick(508.0, 350.0));
        let ask = link(ui, stage, at, "What would you do?", ready && !solo.asked);
        if ask {
            let me = myself(desk.settings.get());
            let style = Style::new(me.buddy.temper, me.skill, &me.key);
            let mut dice = Rng::new(solo.seed ^ u64::from(view.hand) << 16 ^ u64::from(view.step));
            let said = advice(view, own, &style, &mut dice);
            self.seats[ME].said = Some((said.line.to_owned(), time));
            desk.igloo.update(|s| {
                if let Some(solo) = &mut s.poker.solo {
                    solo.asked = true;
                }
            });
            ui.ctx().request_repaint();
        }
        if let Some(mv) = chosen {
            self.play(desk, mv, time);
            ui.ctx().request_repaint();
        }
    }

    /// The player's move: into the save before anything of it is drawn.
    fn play(&mut self, desk: &mut Desk, mv: Move, time: f64) {
        let Some(mut solo) = desk.igloo.get().poker.solo.clone() else {
            return;
        };
        let Some(live) = self.live.as_mut().filter(|l| l.is_of(&solo)) else {
            return;
        };
        let was_over = solo.over();
        if !solo.play(&mut live.game, ME, mv) {
            return;
        }
        live.moves = solo.moves.len();
        let game = &live.game;
        desk.igloo.update(|s| {
            s.poker.solo = Some(solo);
            rules::record(s, game);
        });
        if !was_over && desk.igloo.get().poker.solo.as_ref().is_some_and(Solo::over) {
            self.ending = true;
        }
        self.since = time - REST / 2.0;
    }

    fn after_hand(
        &mut self,
        ui: &mut egui::Ui,
        stage: &tt::Stage,
        desk: &mut Desk,
        view: &TableView,
        solo: &Solo,
        time: f64,
    ) {
        let rested = time - self.since >= REST;
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        // Everyone else folded: the winner may show.
        let mine = view
            .end
            .as_ref()
            .is_some_and(|e| e.won.get(ME).is_some_and(|&n| n > 0));
        let alone = mine && view.seats.iter().filter(|s| !s.out && !s.folded).count() == 1;
        let mut show = 0;
        if alone && !solo.over() {
            show = controls::shows(ui, stage, solo.show, true, desk.moves).unwrap_or(0);
        }
        let (label, under) = if solo.over() {
            ("See the result", "the game is over".to_owned())
        } else {
            ("Next hand", words::next_blinds(view))
        };
        let next = controls::call_to_action(
            ui,
            stage,
            controls::MIDDLE,
            label,
            &under,
            rested,
            desk.moves,
        );
        if show != 0 {
            desk.igloo.update(|s| {
                if let Some(solo) = &mut s.poker.solo {
                    solo.show |= show;
                }
            });
            ui.ctx().request_repaint();
        }
        if next {
            if solo.over() {
                self.ending = false;
            } else if let Some(live) = self.live.as_mut().filter(|l| l.is_of(solo)) {
                let mut solo = solo.clone();
                if solo.next_hand(&mut live.game) {
                    (live.hand, live.moves) = (solo.hand_no, 0);
                    let game = &live.game;
                    desk.igloo.update(|s| {
                        s.poker.solo = Some(solo);
                        rules::record(s, game);
                    });
                    (self.due, self.seats) = (None, Default::default());
                }
            }
            self.since = time - REST / 2.0;
            ui.ctx().request_repaint();
        }
    }
}

/// Words underlined, to be pressed: quieter than any button.
fn link(ui: &mut egui::Ui, stage: &tt::Stage, at: Pos2, name: &str, enabled: bool) -> bool {
    let style = tt::Type::body(stage, stage.pick(15.0, 12.0));
    let size = ui
        .painter()
        .layout_no_wrap(name.to_owned(), style.font.clone(), kit::pal::muted())
        .size();
    let rect = Rect::from_min_size(at, size);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.scope_id().with("ask-buddy"), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    let color = match () {
        _ if !enabled => kit::pal::muted().gamma_multiply(0.5),
        _ if response.hovered() || response.has_focus() => kit::pal::text(),
        _ => kit::pal::muted(),
    };
    let drawn = tt::words(
        ui.painter(),
        at,
        Align2::LEFT_TOP,
        size.x + 2.0,
        name,
        &style,
        color,
    );
    ui.painter().line_segment(
        [drawn.left_bottom(), drawn.right_bottom()],
        Stroke::new(1.0, color),
    );
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

// ------------------------------------------------------------- Previews ---

/// Debug builds and UI testing: put the save in one of the states of
/// `STATES`. The games are played here by the rules, never made up.
#[cfg(any(debug_assertions, feature = "ui-testing"))]
pub fn set_up(
    state: &str,
    igloo: &mut Igloo,
    settings: &mut SettingsStore,
    friends: &mut crate::services::friends::Friends,
) {
    if friends.others().len() < 5 {
        friends.make_up(5);
    }
    let locked = state == "locked";
    settings.update(|s| {
        s.buddy.gradual = Some(locked);
        if locked {
            // A new buddy on its first day, whatever it was made before.
            (s.buddy.days, s.buddy.extra, s.buddy.made.stage) = (1, 0, None);
        }
    });
    let pals = pals_of(friends.others());
    let solo = (1u64..3000).find_map(|seed| {
        preview_game(
            state,
            seed,
            seated(
                myself(settings.get()),
                cast(&pals, &settings.get().buddy.name, seed, 5),
            ),
        )
    });
    igloo.update(|s| {
        s.today.poker_solo = false;
        s.poker.explained = true;
        s.poker.pals = pals;
        s.poker.solo = solo;
        // A finished one is paid and counted like any other.
        let over = state == "won" || state == "lost";
        let game = over
            .then(|| s.poker.solo.as_mut().and_then(Solo::resume))
            .flatten();
        if let Some(mut game) = game {
            while rules::street(&mut game) {}
            rules::record(s, &game);
        }
    });
}

/// The solo game for `state` from `seed`, if it plays out as wanted.
#[cfg(any(debug_assertions, feature = "ui-testing"))]
fn preview_game(state: &str, seed: u64, mut seats: Vec<Option<Pal>>) -> Option<Solo> {
    let duel = state == "won" || state == "lost";
    if !matches!(state, "turn" | "showdown") && !duel {
        return None;
    }
    let mut solo = Solo::start(seed, std::mem::take(&mut seats));
    if duel {
        // Down to two, late in the game.
        let other = 3;
        for (i, stack) in solo.stacks.iter_mut().enumerate() {
            *stack = match i {
                ME => {
                    if state == "won" {
                        4000
                    } else {
                        1000
                    }
                }
                _ if i == other => {
                    if state == "won" {
                        2000
                    } else {
                        5000
                    }
                }
                _ => 0,
            };
        }
        solo.out = (0..SEATS)
            .filter(|&i| solo.pal(i).is_some() && solo.stacks[i] == 0)
            .collect();
        (solo.hand_no, solo.button) = (23, ME);
    }
    let mut game = solo.resume()?;
    let mut raised = false;
    loop {
        if rules::street(&mut game) {
            continue;
        }
        let hand = game.hand()?;
        let Some(seat) = hand.turn() else { break };
        let legal = hand.legal(seat);
        if state == "turn" && !hand.board().is_empty() {
            if seat == ME {
                return (hand.bet() > 0 && legal.raise.is_some()).then_some(solo);
            }
            if !raised && legal.raise.is_some() {
                raised = true;
                let to = legal.raise?.0 * 3;
                solo.play(
                    &mut game,
                    seat,
                    Move::Raise {
                        to: to.min(legal.raise?.1),
                    },
                );
                continue;
            }
        }
        let mv = match legal.raise {
            Some((_, all)) if duel => Move::Raise { to: all },
            _ if legal.check => Move::Check,
            _ => Move::Call,
        };
        if !solo.play(&mut game, seat, mv) {
            return None;
        }
    }
    let end = game.hand()?.outcome()?;
    match state {
        "showdown" => (end.showdown && end.won[ME] > 0).then_some(solo),
        "won" => (game.over() && end.won[ME] > 0).then_some(solo),
        "lost" => (game.over() && end.won[ME] == 0).then_some(solo),
        _ => None,
    }
}

/// What the tests press.
#[cfg(test)]
impl SoloTable {
    /// The table on screen: hand and step.
    pub fn drawn_step(&self) -> Option<(u32, u32)> {
        self.drawn.as_ref().map(|(v, _)| (v.hand, v.step))
    }

    /// Check or call, if it is the player's turn on screen.
    pub fn act(&mut self, igloo: &mut Igloo, time: f64) {
        let Some(legal) = self.drawn.as_ref().and_then(|(_, m)| m.legal) else {
            return;
        };
        let mv = if legal.check { Move::Check } else { Move::Call };
        with_desk(igloo, |desk| self.play(desk, mv, time));
    }

    /// Press "Next hand".
    pub fn deal_on(&mut self, igloo: &mut Igloo) {
        let Some(mut solo) = igloo.get().poker.solo.clone() else {
            return;
        };
        let Some(live) = self.live.as_mut().filter(|l| l.is_of(&solo)) else {
            return;
        };
        if solo.over()
            || !live.game.hand().is_some_and(|h| h.outcome().is_some())
            || !solo.next_hand(&mut live.game)
        {
            return;
        }
        (live.hand, live.moves) = (solo.hand_no, 0);
        let game = &live.game;
        igloo.update(|s| {
            s.poker.solo = Some(solo);
            rules::record(s, game);
        });
    }
}

#[cfg(test)]
fn with_desk(igloo: &mut Igloo, f: impl FnOnce(&mut Desk)) {
    let mut settings = super::super::tests::settings();
    let (mut notes, mut village) = (Default::default(), Default::default());
    f(&mut Desk {
        igloo,
        settings: &mut settings,
        notes: &mut notes,
        moves: true,
        village: &mut village,
    });
}

#[cfg(test)]
pub fn test_seats(pals: &[Pal]) -> Vec<Option<Pal>> {
    let settings = super::super::tests::settings();
    seated(myself(settings.get()), cast(pals, "Biscuit", 8, 4))
}
