//! The friends' table of Igloo Hold'em: hearing the site, the shells it
//! settles, and the table while a game is on (the lobby and the end of a game
//! are `lobby`'s). The rules and the clock are the site's; the shells are
//! `games::economy::holdem`'s: a seat's are held, and saved, before the site
//! hears of it. `poll` runs on every page and in the tray.

use banada_core::shells::Shells;
use std::{collections::BTreeSet, time::Duration};

use banada_core::{
    holdem::{
        Answer, Ask, Chair, Emote, Gesture, Kind, Mine, Phase, Regular, TableView, REGULARS, SEATS,
    },
    table::REACT_EVERY_MS,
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
    lobby,
};
use crate::{
    games::{
        blackjack::fresh_seed,
        economy::{
            holdem as money,
            pot::{self, Sum},
        },
        stats,
    },
    services::holdem::{Problem, Service},
    shell::{
        buddy::{self, lineup, tale},
        sign_in,
    },
};

/// A site that sleeps on it: what is held comes back only after this many
/// tries in vain (and a day of silence).
pub(super) const TRIES: usize = 3;
/// A turn, and the winner's choice to show, as the clock bar counts them.
const TURN_MS: f32 = 20_000.0;
const CHOOSE_MS: f32 = 5_000.0;
const EMOTES: [(&str, Emote); 6] = [
    ("Cheer", Emote::Cheer),
    ("Gasp", Emote::Gasp),
    ("Laugh", Emote::Laugh),
    ("Facepalm", Emote::Facepalm),
    ("Slow clap", Emote::SlowClap),
    ("Nervous sweat", Emote::Sweat),
];

/// Seconds since 1970, by this PC.
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn said_of(what: Emote) -> &'static str {
    match what {
        Emote::Cheer => "Hooray!",
        Emote::Gasp => "Oh!",
        Emote::Laugh => "Ha ha",
        Emote::Facepalm => "Oh no",
        Emote::SlowClap => "Clap. Clap.",
        Emote::Sweat => "Phew...",
    }
}

/// Somebody in a chair, as drawn.
#[derive(Clone, Default)]
pub(super) struct Face {
    pub name: String,
    pub look: Option<Dressed>,
    /// A buddy playing while its owner isn't here.
    pub stands_in: bool,
}

/// What a seat is up to beyond the answer: since when.
#[derive(Clone, Copy, Default)]
struct Since {
    tell: Option<(Gesture, f64)>,
    reaction: u32,
    said: Option<(Emote, f64)>,
}

pub struct FriendsSide {
    pub(super) service: Service,
    /// A seat that waits for the save before the site hears of it.
    pending: Option<Ask>,
    /// The last shell game counted here, and what it came to.
    pub(super) paid: Option<(u64, Sum)>,
    /// Tickets to say `got` for, once the shells are on disk.
    tell: Vec<u64>,
    /// The page is on screen.
    open: bool,
    /// Left in the middle of a game, so the seat has to be taken back.
    left: bool,
    /// The ticket of the seat this PC bought, as `poll` last saw it held.
    ticket: Option<u64>,
    /// Where betting stopped in the hand being watched, for the counters.
    runout: stats::Runout,
    /// Say once that the seat plays itself.
    say: bool,
    said: bool,
    felt: Felt,
    controls: Controls,
    /// The reactions are out.
    reacting: bool,
    /// What this player would sit down to.
    pub(super) choice: Kind,
    seats: [Since; SEATS],
    /// The move the seats' tells are of.
    step: (u32, u32),
    /// The game seen on the table.
    watched: Option<u64>,
    /// The game whose end was put away with "Next game".
    pub(super) seen: u64,
    /// The end being shown, and since when.
    pub(super) ending: Option<(u64, f64)>,
    reacted: f64,
    /// When the buttons last changed, so a click too many does nothing.
    since: f64,
    /// Those not in the lineup that it was already asked about.
    met: BTreeSet<String>,
    /// Mr. Walrus's one hint about a friend's buddy, this visit.
    aside: tale::Aside,
}

impl Default for FriendsSide {
    fn default() -> Self {
        FriendsSide {
            service: Service::default(),
            pending: None,
            paid: None,
            tell: Vec::new(),
            open: false,
            left: false,
            ticket: None,
            runout: stats::Runout::default(),
            say: false,
            said: false,
            felt: Felt::default(),
            controls: Controls::default(),
            reacting: false,
            choice: Kind::Chips,
            seats: Default::default(),
            step: (0, 0),
            watched: None,
            seen: 0,
            ending: None,
            reacted: f64::MIN,
            since: -REST,
            met: BTreeSet::new(),
            aside: Default::default(),
        }
    }
}

fn repaint(ctx: &egui::Context) -> impl Fn() + Clone + Send + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}

/// The asker's chair.
pub(super) fn mine_of(answer: &Answer) -> Option<(usize, &Chair)> {
    answer
        .chairs
        .iter()
        .enumerate()
        .find(|(_, c)| c.you && !c.reserved)
}

fn regular(key: &str) -> Option<&'static Regular> {
    REGULARS.iter().find(|r| r.key == key)
}

/// Who is in a chair.
pub(super) fn face(chair: &Chair, desk: &Desk, friends: &[Friend]) -> Face {
    if chair.you {
        return Face {
            name: desk.name(),
            look: Some(desk.dressed()),
            stands_in: false,
        };
    }
    if let Some(f) = friends.iter().find(|f| f.key == chair.key) {
        let look = Some(Dressed {
            crown: f.crown || f.night_crown,
            star: f.night_crown,
            ..Dressed::from_card(&f.card)
        });
        // A friend goes by their own name; their buddy alone by its own.
        let name = if chair.real {
            lineup::owner(f).to_owned()
        } else {
            f.card.name.clone()
        };
        return Face {
            name,
            look,
            stands_in: !chair.real,
        };
    }
    if let Some(r) = regular(&chair.key) {
        let stage = Stage::ALL[usize::from(r.skill.min(3))];
        return Face {
            name: r.name.to_owned(),
            look: Some(Dressed {
                stage,
                ..Dressed::plain(r.buddy())
            }),
            stands_in: false,
        };
    }
    Face {
        name: "A friend".to_owned(),
        look: None,
        stands_in: false,
    }
}

/// A key's name, for the board and the places.
pub(super) fn name_of(key: &str, desk: &Desk, friends: &[Friend]) -> Face {
    let you = key == buddy::key(desk.settings.get());
    let chair = Chair {
        key: key.to_owned(),
        you,
        real: true,
        ..Chair::default()
    };
    let mut face = face(&chair, desk, friends);
    if chair.you {
        "You".clone_into(&mut face.name);
    }
    face
}

impl FriendsSide {
    /// Is the table on screen?
    pub fn on_screen(&self) -> bool {
        self.open
    }

    /// Someone at the table whom the lineup doesn't have yet: said once each.
    pub fn stranger(&mut self, friends: &[Friend]) -> bool {
        let Some(answer) = self.service.answer().filter(|_| self.open) else {
            return false;
        };
        let new: Vec<String> = answer
            .chairs
            .iter()
            .filter(|c| !c.key.is_empty() && !c.you && regular(&c.key).is_none())
            .map(|c| c.key.clone())
            .filter(|key| !self.met.contains(key) && friends.iter().all(|f| f.key != *key))
            .collect();
        self.met.extend(new.iter().cloned());
        !new.is_empty()
    }

    /// Every frame, whatever page is open: hear the site, settle what it says,
    /// and send what waits for the save.
    pub fn poll(&mut self, ctx: &egui::Context, igloo: &mut Igloo, notes: &mut Notifications) {
        if std::mem::take(&mut self.say) {
            notes.push(Level::Info, "Your seat at Hold'em plays itself", "You left in the middle of a game. It checks when it can, else folds, until you're back.");
        }
        self.service.hear();
        let fresh = self.service.take_fresh();
        if let Some(sure) = fresh {
            let sure = sure && self.pending.is_none() && !self.service.posting();
            if let Some(answer) = self.service.answer() {
                // Only a seat this PC bought is counted here.
                let held = money::held(igloo.get())
                    .filter(|h| answer.ticket.is_none_or(|t| t == h.ticket));
                let heard = igloo.update(|i| money::heard(i, answer, sure, now_secs()));
                for sum in &heard.sums {
                    if let Some(due) = answer
                        .owed
                        .iter()
                        .find(|d| d.ticket == sum.ticket && d.kind != Kind::Chips)
                    {
                        self.paid = Some((due.game, *sum));
                    }
                }
                self.tell.extend(heard.got);
                if let (Some(_), Some(view), Some(mine)) = (held, &answer.table, &answer.mine) {
                    let closed = self.runout.see(answer.game, view);
                    if stats::holdem_friends_due(igloo.get(), answer.game, view) {
                        igloo.update(|i| stats::holdem_friends(i, answer.game, view, mine, closed));
                    }
                }
            }
        }
        if self.service.failures() >= TRIES
            && self.pending.is_none()
            && !self.service.posting()
            && money::held(igloo.get()).is_some()
        {
            let back = igloo.update(|i| money::give_up(i, now_secs()));
            if !back.is_zero() {
                notes.push(
                    Level::Info,
                    "Your buy-in at Hold'em is back",
                    format!(
                        "The server didn't answer for a day, so your {} shells came back.",
                        back.words()
                    ),
                );
            }
        }
        if let Some(ask) = self.pending {
            if !igloo.settled() {
                ctx.request_repaint_after(Duration::from_millis(10));
            } else {
                if igloo.on_disk() {
                    self.service.send(ask);
                } else if let Ask::Sit { ticket, .. } = ask {
                    // Not on disk, so not at the table either.
                    igloo.update(|i| money::undo(i, ticket));
                    notes.push(
                        Level::Error,
                        "Couldn't take the seat",
                        "Banada couldn't save first, so nothing was paid. Is the disk full?",
                    );
                }
                self.pending = None;
            }
        }
        if !self.tell.is_empty() && igloo.kept() {
            for ticket in self.tell.drain(..) {
                self.service.send(Ask::Got { ticket });
            }
        }
        self.ticket = money::held(igloo.get()).map(|h| h.ticket);
        // A newer answer, and the seat still doesn't know: tell it again.
        if fresh.is_some()
            && self.left
            && !self.open
            && !self.service.posting()
            && self.playing_seat()
        {
            self.service.send(Ask::Leave);
        }
        // Seated, and the game started while the player was elsewhere.
        if !self.open && self.leave_game() {
            self.say = !std::mem::replace(&mut self.said, true);
            ctx.request_repaint();
        }
        let hold = money::held(igloo.get());
        // A seat in the lobby is kept by asking; else once a minute while
        // shells are about it.
        let waiting = hold.is_some()
            && self
                .service
                .answer()
                .is_some_and(|a| a.table.is_none() && mine_of(a).is_some());
        // Shells given back may still be owed on: asked at start, then hourly.
        if igloo.get().poker.returned.iter().any(|r| r.at == 0) {
            igloo.update(|i| money::date_returned(i, now_secs()));
        }
        let owing = money::owing(igloo.get(), now_secs());
        self.service.seldom(hold.is_none() && owing);
        let keep = hold.is_some() || owing;
        if let Some(wait) = self.service.go(self.open || waiting, keep, repaint(ctx)) {
            if self.open || keep {
                ctx.request_repaint_after(wait);
            }
        }
    }

    /// A game is on, and the seat this PC bought is still being played for.
    fn playing_seat(&self) -> bool {
        self.service.answer().is_some_and(|a| {
            let chips = |i: usize| {
                a.table
                    .as_ref()
                    .and_then(|t| t.seats.get(i))
                    .is_some_and(|s| s.stack > 0 || s.all_in)
            };
            a.ticket.is_some()
                && a.ticket == self.ticket
                && mine_of(a).is_some_and(|(i, c)| !c.away && chips(i))
        })
    }

    /// Tell the site the seat plays itself, if this PC's game is on.
    fn leave_game(&mut self) -> bool {
        let leaving = !self.left && self.playing_seat();
        if leaving {
            self.service.send(Ask::Leave);
            self.left = true;
        }
        leaving
    }

    /// The page or the side was left, or the window went to the tray.
    pub fn left(&mut self) {
        self.aside = Default::default();
        if std::mem::take(&mut self.open) {
            if self.leave_game() {
                self.say = !std::mem::replace(&mut self.said, true);
            }
            (self.felt, self.seats, self.ending) = (Felt::default(), Default::default(), None);
        }
    }

    /// A seat: held and saved first, sent by `poll`.
    pub(super) fn sit(&mut self, desk: &mut Desk, game: u64, kind: Kind) {
        let ticket = fresh_seed().max(1);
        if self.pending.is_none()
            && desk
                .igloo
                .update(|i| money::buy(i, ticket, game, kind, now_secs()))
        {
            self.pending = Some(Ask::Sit {
                game,
                ticket,
                kind,
                seat: None,
            });
        }
    }

    /// Nothing is on its way, so a button may be pressed.
    pub(super) fn free(&self) -> bool {
        self.pending.is_none() && !self.service.posting()
    }

    pub(super) fn send(&mut self, ui: &egui::Ui, ask: Ask) {
        self.service.send(ask);
        ui.ctx().request_repaint();
    }

    /// What the purse has to do with a game that is on.
    pub fn purse_note(&self, save: &IglooSave, narrow: bool) -> Option<String> {
        let answer = self.service.answer().filter(|a| a.table.is_some())?;
        Some(match answer.kind {
            Some(Kind::Shells(n)) => match money::held(save).filter(|h| h.chips == n) {
                Some(h) if h.free => "your buy-in: nothing, it's for the trophy".to_owned(),
                // Little room beside a narrow table's purse.
                Some(h) if narrow => format!(
                    "you bet {}",
                    pot::bet_words(n, h.unit, false)
                        .split(", ")
                        .next()
                        .unwrap_or_default()
                ),
                Some(h) => format!("your buy-in: {}", pot::bet_words(n, h.unit, false)),
                None => "a shell game, and you aren't in it".to_owned(),
            },
            _ => "not used here, this table has its own chips".to_owned(),
        })
    }

    /// `ui` is the whole page, under which the top row is drawn already.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        desk: &mut Desk,
        friends: &[Friend],
        list: &mut bool,
        time: f64,
    ) -> Option<Nav> {
        let stage = tt::Stage::new(ui.ctx(), ui.max_rect());
        if desk.settings.get().account.is_none() && sign_in::offered(desk.settings.get()) {
            return below(ui, &stage, |ui, page| {
                trouble(ui, page, &mut self.service, Problem::SignedOut, desk.moves)
            });
        }
        if !std::mem::replace(&mut self.open, true) {
            self.service.retry();
            ui.ctx().request_repaint();
        }
        let Some(answer) = self.service.answer().cloned() else {
            return below(ui, &stage, |ui, page| match self.service.problem() {
                Some(problem) => trouble(ui, page, &mut self.service, problem, desk.moves),
                None => {
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        tt::say(
                            ui,
                            page,
                            "Looking for the table.",
                            18.0,
                            kit::pal::text_body(),
                        );
                    });
                    None
                }
            });
        };
        // Back again: the seat is the player's.
        if self.left && self.free() {
            self.left = false;
            if mine_of(&answer).is_some_and(|(_, c)| c.away) {
                self.send(ui, Ask::Back);
            }
        }
        self.notice_seats(&answer, time);
        if answer.left_ms > 0 {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        let problem = self.service.problem();
        if answer.table.is_some() {
            self.watched = Some(answer.game);
            self.ending = None;
            return self.table(ui, &stage, desk, friends, &answer, problem, list, time);
        }
        below(ui, &stage, |ui, page| {
            let mut nav = None;
            if let Some(problem) = problem {
                nav = trouble(ui, page, &mut self.service, problem, desk.moves);
                tt::gap(ui, page, 8.0);
            }
            let ended = answer
                .last
                .as_ref()
                .filter(|l| Some(l.game) == self.watched && l.game != self.seen);
            match ended {
                Some(end) => {
                    let since = match self.ending {
                        Some((game, since)) if game == end.game => since,
                        _ => time,
                    };
                    self.ending = Some((end.game, since));
                    tt::column(ui, page, 760.0, |ui| {
                        lobby::result(self, ui, page, desk, friends, &answer, end, since, time)
                    });
                }
                None => tt::column(ui, page, 800.0, |ui| {
                    lobby::show(self, ui, page, desk, friends, &answer)
                }),
            }
            nav
        })
    }

    /// Reactions and tells are told from ones already seen.
    fn notice_seats(&mut self, answer: &Answer, time: f64) {
        for (since, chair) in self.seats.iter_mut().zip(&answer.chairs) {
            if let Some(r) = chair.reaction.filter(|r| r.n != since.reaction) {
                (since.reaction, since.said) = (r.n, Some((r.what, time)));
            }
        }
        let Some(view) = &answer.table else {
            self.step = (0, 0);
            return;
        };
        if self.step != (view.hand, view.step) {
            self.step = (view.hand, view.step);
            for (since, chair) in self.seats.iter_mut().zip(&answer.chairs) {
                since.tell = chair.tell.map(|g| (g, time));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn table(
        &mut self,
        ui: &mut egui::Ui,
        stage: &tt::Stage,
        desk: &mut Desk,
        friends: &[Friend],
        answer: &Answer,
        problem: Option<Problem>,
        list: &mut bool,
        time: f64,
    ) -> Option<Nav> {
        let view = answer.table.as_ref()?;
        let busy = self.felt.lay(ui, view, desk.moves, time);
        let me = mine_of(answer);
        let faces: Vec<Option<Face>> = answer
            .chairs
            .iter()
            .map(|c| (!c.key.is_empty()).then(|| face(c, desk, friends)))
            .collect();
        let tusk = answer.tusk.as_deref();
        let left = self.service.left_ms();
        let seats: [Option<Seat>; SEATS] = std::array::from_fn(|i| {
            let face = faces.get(i)?.as_ref()?;
            let chair = &answer.chairs[i];
            let since = self.seats[i];
            let note = match () {
                _ if chair.away => Some("Away"),
                _ if face.stands_in => Some("Plays for its owner"),
                _ => None,
            };
            let mut look = face.look;
            if face.stands_in {
                if let Some(look) = &mut look {
                    look.hat = None;
                }
            }
            Some(Seat {
                name: face.name.clone(),
                look,
                gesture: since.tell,
                reaction: since.said,
                said: since.said.map(|(what, at)| (said_of(what).to_owned(), at)),
                note,
                tusk: tusk == Some(chair.key.as_str()),
                standing: friends
                    .iter()
                    .find(|f| f.key == chair.key && !chair.you)
                    .and_then(|f| f.card.shown(f.standing)),
                named: face.stands_in,
            })
        });
        let name = |i: usize| {
            faces
                .get(i)
                .and_then(Option::as_ref)
                .map_or_else(|| "somebody".to_owned(), |f| f.name.clone())
        };
        let mut walrus = walrus_says(answer, view, me.map(|m| m.0), busy, &name);
        // Once a visit, while somebody else thinks, something about a friend's buddy.
        let quiet = !busy
            && !answer.settling
            && answer.phase == Phase::Acting
            && view.turn.is_some()
            && view.turn != me.map(|m| m.0);
        let aside = self.aside.line(quiet, time, || {
            let seated: Vec<_> = answer
                .chairs
                .iter()
                .filter(|c| !c.you)
                .filter_map(|c| friends.iter().find(|f| f.key == c.key))
                .map(|f| (f.card.buddy.species, f.card.name.clone()))
                .collect();
            let mut memories = desk.settings.get().buddy.memories.clone();
            let line = tale::about_friends(
                &mut memories,
                &seated,
                desk.igloo.get().rank.is_master() && desk.igloo.get().envelope.is_some(),
            )?;
            desk.settings.update(|s| s.buddy.memories = memories);
            Some(line)
        });
        if let Some((line, left)) = aside {
            ui.ctx().request_repaint_after(left);
            line.clone_into(&mut walrus);
        }
        // The clock of a turn, or of the winner's choice.
        let acting = answer.phase == Phase::Acting && view.turn.is_some();
        let whole = match answer.phase {
            _ if busy || answer.settling => None,
            Phase::Choosing => Some(CHOOSE_MS),
            _ => acting.then_some(TURN_MS),
        };
        let own = me.is_some_and(|m| view.turn == Some(m.0)) || answer.phase == Phase::Choosing;
        let clock = whole.map(|whole| (left as f32 / whole, left.div_ceil(1000), own));
        let settings = matches!(problem, Some(Problem::SignedOut | Problem::NoCard));
        let trouble_line = problem.map(|p| {
            (
                trouble_words(p),
                if settings {
                    "Open Settings"
                } else {
                    "Try again"
                },
            )
        });
        let scene = Scene {
            view,
            mine: answer.mine.as_ref(),
            seats: &seats,
            walrus: &walrus,
            aurora: desk.igloo.get().uses(Item::CardBacks),
            moves: desk.moves,
            time,
            clock,
            trouble: trouble_line,
        };
        let mut nav = None;
        if self.felt.draw(ui, stage, &scene, list).trouble {
            if settings {
                nav = Some(Nav::Go(Page::Settings));
            } else {
                self.service.retry();
                ui.ctx().request_repaint();
            }
        }
        match me {
            Some((seat, chair)) => self.playing(
                ui,
                stage,
                desk.moves,
                answer,
                view,
                (seat, chair),
                busy,
                &name,
                time,
            ),
            None => self.watching(ui, stage, desk, answer),
        }
        nav
    }

    #[allow(clippy::too_many_arguments)]
    fn playing(
        &mut self,
        ui: &mut egui::Ui,
        stage: &tt::Stage,
        moves: bool,
        answer: &Answer,
        view: &TableView,
        (seat, chair): (usize, &Chair),
        busy: bool,
        name: &dyn Fn(usize) -> String,
        time: f64,
    ) {
        let spot = view.seats.get(seat);
        let mine: Option<&Mine> = answer.mine.as_ref();
        let out = spot.is_some_and(|s| s.stack == 0 && !s.all_in);
        let my_turn = view.turn == Some(seat) && answer.phase == Phase::Acting;
        let won_alone = spot.is_some_and(|s| !s.folded && !s.out)
            && view.seats.iter().filter(|s| !s.out && !s.folded).count() == 1
            && view
                .end
                .as_ref()
                .is_some_and(|e| e.won.get(seat).is_some_and(|&n| n > 0));
        if chair.away && !self.left {
            controls::line(
                ui,
                stage,
                (840.0, 566.0),
                "You're away, so your seat plays by itself.",
                kit::pal::text(),
            );
            if controls::call_to_action(
                ui,
                stage,
                controls::MIDDLE,
                "I'm back",
                "play your own cards again",
                self.free(),
                moves,
            ) {
                self.send(ui, Ask::Back);
            }
        } else if my_turn && !busy {
            if let Some(mine) = mine {
                let ready = mine.legal.is_some() && self.free() && time - self.since >= REST / 2.0;
                if !ready {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
                if let Some(mv) = self.controls.moves(ui, stage, view, mine, ready, moves) {
                    self.send(
                        ui,
                        Ask::Move {
                            game: answer.game,
                            hand: view.hand,
                            step: view.step,
                            play: mv,
                        },
                    );
                }
            }
        } else if answer.phase == Phase::Choosing && won_alone && !busy {
            let mut show = controls::shows(ui, stage, 0, self.free(), moves);
            if controls::call_to_action(
                ui,
                stage,
                controls::MIDDLE,
                "Keep them",
                "nobody sees your cards",
                self.free(),
                moves,
            ) {
                show = Some(0);
            }
            if let Some(cards) = show {
                self.send(
                    ui,
                    Ask::Show {
                        game: answer.game,
                        hand: view.hand,
                        cards,
                    },
                );
            }
        } else {
            let line = match () {
                _ if answer.settling => "Game over. Saving the result.".to_owned(),
                _ if out => "You're out. Watch on: the places come at the end.".to_owned(),
                _ if mine.is_none() => "You're in from the next hand.".to_owned(),
                _ if busy => String::new(),
                _ if answer.phase == Phase::Choosing => {
                    "Waiting to see whether the winner shows.".to_owned()
                }
                _ if view.end.is_some() => "The next hand is on its way.".to_owned(),
                _ if answer.phase == Phase::Dealing => {
                    "No more betting. Here they come.".to_owned()
                }
                _ => view
                    .turn
                    .map_or_else(String::new, |i| format!("Waiting for {}.", name(i))),
            };
            controls::line(ui, stage, (770.0, 512.0), &line, kit::pal::muted());
            self.since = time;
        }
        let wait = self.reacted + REACT_EVERY_MS as f64 / 1000.0 - time;
        if wait > 0.0 {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(wait));
        }
        self.reactions(ui, stage, moves, wait <= 0.0, time);
    }

    /// "React" near the player's buddy, clear of the moves, and the six it opens.
    fn reactions(
        &mut self,
        ui: &mut egui::Ui,
        stage: &tt::Stage,
        moves: bool,
        ready: bool,
        time: f64,
    ) {
        let x0 = stage.cx() - stage.span() / 2.0;
        let [x, y, w, h] = if stage.small {
            [x0 + 176.0, 450.0, 70.0, 24.0]
        } else {
            [x0 + 2.0, 765.0, 86.0, 34.0]
        };
        let place = stage.area(x, y, w, h);
        let panel = if stage.small {
            stage.area(x0, 328.0, 290.0, 62.0)
        } else {
            stage.area(x0, 530.0, 346.0, 76.0)
        };
        if self.reacting {
            let away = ui.input(|i| {
                i.pointer.primary_clicked()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !panel.contains(p) && !place.contains(p))
            });
            if away || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.reacting = false;
                ui.ctx().request_repaint();
            }
        }
        if controls::press(
            ui,
            stage,
            [x, y, w, h],
            Action::new("React", "", kit::pal::cyan()),
            (13.0, 12.0),
            (11.0, 10.0),
            moves,
        ) {
            self.reacting = !self.reacting;
            ui.ctx().request_repaint();
        }
        if !self.reacting {
            return;
        }
        ui.painter()
            .rect_filled(panel, kit::radius::CARD, kit::look().ground);
        ui.interact(panel, ui.scope_id().with("reactions"), Sense::click());
        for (i, (label, what)) in EMOTES.into_iter().enumerate() {
            let (col, row) = ((i % 3) as f32, (i / 3) as f32);
            let rect = if stage.small {
                [x0 + 2.0 + col * 96.0, 332.0 + row * 29.0, 92.0, 26.0]
            } else {
                [x0 + 4.0 + col * 114.0, 534.0 + row * 36.0, 110.0, 32.0]
            };
            ui.add_enabled_ui(ready, |ui| {
                if controls::press(
                    ui,
                    stage,
                    rect,
                    Action::new(label, "", kit::pal::cyan()),
                    (12.0, 12.0),
                    (10.0, 10.0),
                    moves,
                ) {
                    self.send(ui, Ask::React { what });
                    (self.reacted, self.reacting) = (time, false);
                }
            });
        }
    }

    fn watching(&mut self, ui: &mut egui::Ui, stage: &tt::Stage, desk: &mut Desk, answer: &Answer) {
        let kind = answer.kind.unwrap_or(Kind::Chips);
        let can = answer.late && money::can_buy(desk.igloo.get(), kind) && self.free();
        let (top, tall, each, gap) =
            stage.pick((746.0, 72.0, 272.0, 16.0), (494.0, 62.0, 212.0, 16.0));
        let pair = stage.cx() - each - gap / 2.0;
        if answer.late {
            let mut action = Action::new("Take a seat", "1,000 chips", kit::pal::coral()).lit();
            if !can {
                (action.state, action.color) = (tt::State::Outline, kit::pal::muted());
            }
            ui.add_enabled_ui(can, |ui| {
                if controls::press(
                    ui,
                    stage,
                    [pair, top, each, tall],
                    action,
                    (26.0, 15.0),
                    (20.0, 13.0),
                    desk.moves,
                ) {
                    self.sit(desk, answer.game, kind);
                    ui.ctx().request_repaint();
                }
            });
        }
        let label = if answer.queued {
            "Don't keep me a seat"
        } else {
            "Next game"
        };
        let line = if answer.queued {
            "watch the next one instead"
        } else {
            "keep me a seat"
        };
        let left = if answer.late {
            stage.cx() + gap / 2.0
        } else {
            stage.cx() - each / 2.0
        };
        ui.add_enabled_ui(self.free(), |ui| {
            if controls::press(
                ui,
                stage,
                [left, top, each, tall],
                Action::new(label, line, kit::pal::cyan()),
                (18.0, 14.0),
                (15.0, 12.0),
                desk.moves,
            ) {
                self.send(ui, Ask::Queue { on: !answer.queued });
            }
        });
        let line = match () {
            _ if answer.queued => {
                "You're watching. A seat is kept for you in the next game.".to_owned()
            }
            _ if answer.late
                && !can
                && desk.igloo.get().shells < pot::price(desk.igloo.get(), money::stake(kind)) =>
            {
                format!(
                    "It's early enough to join, but a seat is {} shells.",
                    pot::price(desk.igloo.get(), money::stake(kind)).words()
                )
            }
            _ if answer.late => match money::stake(kind) {
                0 => "It's early enough to join: a free seat with 1,000 chips.".to_owned(),
                n => {
                    let (unit, free) = pot::terms(desk.igloo.get(), n);
                    if free {
                        format!("It's early enough to join. {}", pot::TROPHY)
                    } else {
                        format!(
                            "It's early enough to join: {} for 1,000 chips. {}",
                            pot::bet_words(n, unit, free),
                            pot::win_words(
                                desk.igloo.get(),
                                n,
                                unit,
                                free,
                                answer
                                    .chairs
                                    .iter()
                                    .filter(|c| !c.key.is_empty() && c.real)
                                    .count()
                                    + 1,
                                false
                            )
                        )
                    }
                }
            },
            _ if answer.chairs.iter().all(|c| !c.key.is_empty() && c.real) => {
                "All six seats are taken. You can watch.".to_owned()
            }
            _ => "A game is on. You can watch.".to_owned(),
        };
        controls::line(
            ui,
            stage,
            (top + tall + 8.0, top + tall + 6.0),
            &line,
            kit::pal::muted(),
        );
    }
}

fn walrus_says(
    answer: &Answer,
    view: &TableView,
    me: Option<usize>,
    busy: bool,
    name: &dyn Fn(usize) -> String,
) -> String {
    match answer.phase {
        _ if busy && view.board.is_empty() => "Mind the cold ones.".to_owned(),
        _ if answer.settling => "That's the game. Well played, all.".to_owned(),
        Phase::Choosing => "All folded. To show, or not to show.".to_owned(),
        _ if view.end.is_some() => "Chips to the winner.".to_owned(),
        Phase::Dealing => "Nothing left to bet. Turn them over.".to_owned(),
        _ => match view.turn {
            Some(i) if Some(i) == me => "Your turn. No hurry, but the clock's on.".to_owned(),
            Some(i) => format!("{} is thinking.", name(i)),
            None => "Here comes the next one.".to_owned(),
        },
    }
}

fn trouble_words(problem: Problem) -> &'static str {
    match problem {
        Problem::SignedOut => "Sign in with Discord to sit at the friends' table. You can do that in Settings.",
        Problem::NotLetIn => "You're signed in, but not let in yet. This opens once you are.",
        Problem::NoCard => "Friends can't see your buddy, so it has no seat. Turn \"Who uses Banada\" back on in Settings.",
        Problem::SiteOff => "The server is off right now. A buy-in of yours comes back.",
        Problem::TooOld => "The server needs an update before this works.",
        Problem::TooMany => "Too many tries just now. Give it a minute.",
        Problem::Trouble => "Something went wrong at the server.",
    }
}

fn trouble(
    ui: &mut egui::Ui,
    page: &tt::Stage,
    service: &mut Service,
    problem: Problem,
    moves: bool,
) -> Option<Nav> {
    let mut nav = None;
    tt::column(ui, page, 640.0, |ui| {
        tt::say(ui, page, trouble_words(problem), 19.0, kit::pal::text());
        tt::say(ui, page, "Solo works as always.", 17.0, kit::pal::muted());
        tt::gap(ui, page, 8.0);
        kit::centred_row(ui, "holdem-trouble", |ui| {
            if matches!(problem, Problem::SignedOut | Problem::NoCard)
                && tt::button(
                    ui,
                    page,
                    "Open Settings",
                    "",
                    tt::Weight::Other,
                    true,
                    200.0,
                    moves,
                )
            {
                nav = Some(Nav::Go(Page::Settings));
            }
            if problem != Problem::SignedOut
                && tt::button(
                    ui,
                    page,
                    "Try again",
                    "",
                    tt::Weight::Other,
                    true,
                    200.0,
                    moves,
                )
            {
                service.retry();
                ui.ctx().request_repaint();
            }
        });
    });
    nav
}

impl FriendsSide {
    /// UI testing and debug pictures (`Holdem::preview_friends`).
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn preview(
        &mut self,
        state: &str,
        igloo: &mut Igloo,
        settings: &mut SettingsStore,
        friends: &mut crate::services::friends::Friends,
    ) {
        use crate::{games::holdem::Hold, services::holdem::fake};
        if friends.others().len() < 5 {
            friends.make_up(5);
        }
        let own = buddy::of(settings.get()).buddy;
        settings.update(|s| {
            s.sign_in_ready = true;
            if s.account.is_none() {
                s.account = Some(banada_core::account::Me {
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
        let keys: Vec<String> = friends.others().iter().map(|f| f.key.clone()).collect();
        let me = buddy::key(settings.get());
        self.service = Service::fake(fake::new(state, &keys, &me));
        // A finished game is one that was watched.
        if state == "over" {
            self.watched = Some(fake::GAME - 1);
        }
        let held = fake::holding(state);
        igloo.update(|i| {
            i.shells = i.shells.max(Shells::from(1140u32));
            i.poker.hold = held.map(|chips| Hold {
                ticket: fake::TICKET,
                game: fake::GAME,
                chips,
                since: now_secs(),
                ..Hold::default()
            });
            (i.poker.done, i.poker.returned) = Default::default();
        });
    }
}

#[cfg(test)]
mod random;
#[cfg(test)]
mod tests;
