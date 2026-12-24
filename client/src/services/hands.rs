//! Igloo 21's hands of the day, asked of the site (`POST /hands`,
//! `banada_core::hands`). The site deals: this only sends what the player
//! wants and keeps the last answer. One thread at a time, never the UI's.

use std::{
    sync::{
        mpsc::{self, Receiver},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::hands::{parse_answer, Answer, Ask, Play, Word};

use super::{account, log};

/// Why there is no answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    SignedOut,
    NotLetIn,
    /// Friends can't see the buddy (usage is off).
    NoCard,
    SiteOff,
    /// The site is from before the hands of the day.
    TooOld,
    TooMany,
    Trouble,
}

impl Problem {
    /// Nothing heard before still holds for this player.
    pub(super) fn ends_it(self) -> bool {
        matches!(
            self,
            Problem::SignedOut | Problem::NotLetIn | Problem::NoCard
        )
    }
}

/// What a status other than 200 means, at the friends' table too.
pub(super) fn problem(status: u16) -> Problem {
    match status {
        401 => Problem::SignedOut,
        403 => Problem::NotLetIn,
        404 | 405 => Problem::TooOld,
        429 => Problem::TooMany,
        // What Cloudflare says while the owner's PC is off.
        502..=504 | 520..=530 => Problem::SiteOff,
        _ => Problem::Trouble,
    }
}

pub fn read_answer(status: u16, body: &[u8]) -> Result<Answer, Problem> {
    match status {
        200 => match parse_answer(body) {
            Some(answer) if answer.word == Word::Ok => Ok(answer),
            Some(answer) if answer.word == Word::NoCard => Err(Problem::NoCard),
            _ => Err(Problem::Trouble),
        },
        _ => Err(problem(status)),
    }
}

fn post(ask: &Ask) -> Result<Answer, Problem> {
    let body = serde_json::to_value(ask).map_err(|_| Problem::Trouble)?;
    let (server, turn) = account::social_server().map_err(|_| Problem::SiteOff)?;
    match server.post_answer("/hands", &body) {
        Ok((status, answer)) => {
            account::heard(status, turn);
            read_answer(status, &answer)
        }
        Err(e) => {
            log::info(format!("hands of the day: no answer: {e}"));
            Err(Problem::SiteOff)
        }
    }
}

type Post = Arc<dyn Fn(&Ask) -> Result<Answer, Problem> + Send + Sync>;

pub struct Hands {
    post: Post,
    /// The ask that is out, and whether its failure goes unsaid.
    out: Option<(Receiver<Result<Answer, Problem>>, bool)>,
    answer: Option<Answer>,
    problem: Option<Problem>,
    asked: Option<Instant>,
    /// The day whose shells the site was last told about.
    told: u32,
}

impl Default for Hands {
    fn default() -> Self {
        Self::with(Arc::new(post))
    }
}

impl Hands {
    /// Asking the fake site instead.
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn fake(site: fake::Site) -> Self {
        Self::with(site)
    }

    fn with(post: Post) -> Self {
        Hands {
            post,
            out: None,
            answer: None,
            problem: None,
            asked: None,
            told: 0,
        }
    }

    pub fn answer(&self) -> Option<&Answer> {
        self.answer.as_ref()
    }

    pub fn problem(&self) -> Option<Problem> {
        self.problem
    }

    /// An ask is on its way.
    pub fn busy(&self) -> bool {
        self.out.is_some()
    }

    /// Since the last ask went out.
    pub fn age(&self) -> Option<Duration> {
        self.asked.map(|at| at.elapsed())
    }

    /// Make `play`, or with `None` just look. Not while another ask is out.
    pub fn ask(&mut self, play: Option<Play>, repaint: impl Fn() + Send + 'static) {
        if self.busy() {
            return;
        }
        // A look behind the player's back says nothing when it fails.
        let quiet = play.is_none() && self.answer.is_some() && self.problem.is_none();
        let (day, step) = self.answer.as_ref().map_or((0, 0), |a| (a.day, a.step));
        self.send(
            Ask {
                day,
                step,
                play,
                got: false,
            },
            quiet,
            repaint,
        );
    }

    /// Tell the site, once, that `day`'s shells are in the igloo.
    pub fn got(&mut self, day: u32, repaint: impl Fn() + Send + 'static) {
        if self.busy() || self.told == day {
            return;
        }
        self.told = day;
        let step = self.answer.as_ref().map_or(0, |a| a.step);
        self.send(
            Ask {
                day,
                step,
                play: None,
                got: true,
            },
            true,
            repaint,
        );
    }

    fn send(&mut self, ask: Ask, quiet: bool, repaint: impl Fn() + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        let post = self.post.clone();
        thread::spawn(move || {
            let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| post(&ask)))
                .unwrap_or(Err(Problem::Trouble));
            let _ = tx.send(answer);
            repaint();
        });
        self.out = Some((rx, quiet));
        self.asked = Some(Instant::now());
    }

    /// Take what came back. For a new answer: the one it replaces.
    pub fn poll(&mut self) -> Option<Option<Answer>> {
        let (rx, quiet) = self.out.as_ref()?;
        let done = match rx.try_recv() {
            Ok(done) => done,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => Err(Problem::Trouble),
        };
        let quiet = *quiet;
        self.out = None;
        match done {
            Ok(answer) => {
                self.problem = None;
                Some(self.answer.replace(answer))
            }
            Err(problem) => {
                if problem.ends_it() {
                    self.answer = None;
                }
                if !quiet || problem.ends_it() {
                    self.problem = Some(problem);
                }
                None
            }
        }
    }
}

/// A made-up site for pictures and for trying the page out: the same rules,
/// fixed shoes, and friends who have their own ways of playing.
#[cfg(any(debug_assertions, feature = "ui-testing"))]
pub mod fake {
    use std::sync::Mutex;

    use banada_core::{
        blackjack::{self as rules, Card, Round, Stake, Table},
        hands::{allowed, Move, Played, Row, Seat, HANDS, MIN_BET, START_CHIPS},
    };

    use super::*;

    /// The states there is a picture of.
    #[cfg(feature = "ui-testing")]
    pub const STATES: [&str; 8] = [
        "intro",
        "playing",
        "insurance",
        "over",
        "last",
        "board",
        "yesterday",
        "off",
    ];

    /// What `Hands::fake` asks.
    pub type Site = Post;

    #[derive(Default)]
    struct Book {
        seat: Seat,
        moves: Vec<Move>,
        past: Vec<Played>,
        hand: u32,
        step: u32,
        got: bool,
        /// The friends' runs, today and the day before.
        others: Vec<Row>,
        yesterday: Vec<Row>,
        crowned: Vec<String>,
        me: String,
    }

    fn shoes(day: u64, hand: u32) -> (Table, Table) {
        // The added number only makes for a board worth looking at.
        let n = day * 100 + u64::from(hand) + 1_279_000;
        (
            Table::shuffled(n.wrapping_mul(0x9e37_79b9) | 1),
            Table::shuffled(n.wrapping_mul(0x7f4a_7c15) | 1),
        )
    }

    impl Book {
        fn finished(&self) -> bool {
            !self.seat.table.playing() && (self.past.len() >= HANDS || self.seat.chips < MIN_BET)
        }

        /// One play, by the rules.
        fn play(&mut self, day: u64, play: Play) {
            if self.finished() || !allowed(&self.seat, play) {
                return;
            }
            if let Play::Deal(_) = play {
                (self.seat.table, self.seat.walrus) = shoes(day, self.hand);
                self.hand += 1;
                self.moves.clear();
            }
            let at = self
                .seat
                .table
                .round
                .as_ref()
                .and_then(Round::active)
                .unwrap_or(0);
            let had: Vec<usize> = self
                .seat
                .table
                .round
                .iter()
                .flat_map(|r| &r.hands)
                .map(|h| h.cards.len())
                .collect();
            match play {
                Play::Deal(bet) => drop(rules::deal(&mut self.seat, Stake::Shells(bet), || 1)),
                Play::Hit => rules::hit(&mut self.seat),
                Play::Stand => rules::stand(&mut self.seat),
                Play::Double => rules::double(&mut self.seat),
                Play::Split => rules::split(&mut self.seat),
                Play::Insure => rules::insure(&mut self.seat),
                Play::Decline => rules::decline(&mut self.seat),
                Play::EvenMoney => rules::even_money(&mut self.seat),
                Play::Surrender => rules::surrender(&mut self.seat),
            }
            self.step += 1;
            let Some(round) = &self.seat.table.round else {
                return;
            };
            if !matches!(play, Play::Deal(_)) {
                let drawn = match play {
                    Play::Hit | Play::Double => round
                        .hands
                        .get(at)
                        .and_then(|h| h.cards.get(had.get(at).copied().unwrap_or(0)..))
                        .map(<[Card]>::to_vec)
                        .unwrap_or_default(),
                    _ => Vec::new(),
                };
                self.moves.push(Move {
                    play,
                    hand: at,
                    cards: drawn,
                    total: round.hands.get(at).map_or(0, rules::Hand::total),
                });
            }
            if round.over() {
                self.past.push(Played {
                    round: round.clone(),
                    moves: self.moves.clone(),
                    gain: round.gain().shells,
                });
            }
        }

        fn answer(&self) -> Answer {
            let finished = self.finished();
            let mut played: Vec<String> = self.others.iter().map(|r| r.key.clone()).collect();
            let mut board = Vec::new();
            if finished {
                played.push(self.me.clone());
                board = self.others.clone();
                board.push(Row {
                    key: self.me.clone(),
                    chips: self.seat.chips,
                    hands: self.past.clone(),
                });
                board.sort_by_key(|b| std::cmp::Reverse(b.chips));
            }
            Answer {
                word: Word::Ok,
                day: 20_000,
                left: 3600,
                step: self.step,
                chips: self.seat.chips,
                hand: self.hand,
                round: self.seat.table.round.clone().map(|mut round| {
                    if !round.over() {
                        round.dealer.truncate(1);
                    }
                    round
                }),
                past: self.past.clone(),
                finished,
                reward: finished && !self.got,
                played,
                board,
                yesterday: self.yesterday.clone(),
                crowned: self.crowned.clone(),
            }
        }
    }

    /// A whole run by a player who hits below `under` and always bets `bet`.
    fn bot(key: &str, day: u64, under: u32, bet: u32, hands: usize) -> Book {
        let mut site = Book {
            seat: Seat {
                chips: START_CHIPS,
                ..Seat::default()
            },
            me: key.to_owned(),
            ..Book::default()
        };
        while site.past.len() < hands && !site.finished() {
            let first = shoes(day, site.hand).0.draw().0;
            // Some hands get a bigger bet, so the boards differ.
            let bet = (bet * (1 + u32::from(first) % 3)).min(site.seat.chips / 10 * 10);
            site.play(day, Play::Deal(bet));
            while site.seat.table.playing() {
                let Some(round) = &site.seat.table.round else {
                    break;
                };
                let total = round
                    .active()
                    .and_then(|i| round.hands.get(i))
                    .map_or(21, rules::Hand::total);
                let play = if round.asks {
                    Play::Decline
                } else if under > 16 && total == 16 && allowed(&site.seat, Play::Surrender) {
                    Play::Surrender
                } else if (10..=11).contains(&total) && allowed(&site.seat, Play::Double) {
                    Play::Double
                } else if total < under {
                    Play::Hit
                } else {
                    Play::Stand
                };
                site.play(day, play);
            }
        }
        site
    }

    fn row(site: Book) -> Row {
        Row {
            key: site.me,
            chips: site.seat.chips,
            hands: site.past,
        }
    }

    /// `me` in `state` (one of `STATES`), with these friends' keys: the first
    /// few have played, and the first wears the crown.
    pub fn new(state: &str, me: &str, friends: &[String]) -> Site {
        let ways = [(17, 50), (15, 30), (12, 40), (16, 20)];
        let runs = |day| {
            friends
                .iter()
                .zip(ways)
                .take(3)
                .map(|(k, (under, bet))| row(bot(k, day, under, bet, HANDS)))
                .collect::<Vec<_>>()
        };
        let mine = match state {
            "intro" | "off" => 0,
            "playing" | "insurance" | "over" => 2,
            "last" => HANDS - 1,
            _ => HANDS,
        };
        let mut site = bot(me, 1, 16, 40, mine);
        site.others = runs(1);
        if state != "intro" || friends.len() > 1 {
            site.others.truncate(if state == "intro" { 2 } else { 3 });
        }
        let mut before = runs(2);
        before.push(row(bot(me, 2, 14, 30, HANDS)));
        before.sort_by_key(|b| std::cmp::Reverse(b.chips));
        (site.yesterday, site.crowned) = (before, friends.first().cloned().into_iter().collect());
        // A hand on the table as wanted: sixteen against a nine, or an ace.
        let table = |dealer: [u8; 2], mine: [u8; 2], asks| {
            let hand = rules::Hand {
                cards: mine.map(Card).to_vec(),
                doubled: false,
                done: false,
                outcome: None,
            };
            Round {
                stake: Stake::Shells(100),
                dealer: dealer.map(Card).to_vec(),
                hands: vec![hand],
                asks,
                insured: 0,
                sides: Vec::new(),
            }
        };
        if matches!(state, "playing" | "insurance" | "over") {
            (site.seat.table, site.seat.walrus) = shoes(1, site.hand);
            let round = if state == "insurance" {
                table([0, 24], [9, 33], true)
            } else {
                table([8, 24], [9, 31], false)
            };
            site.seat.table.round = Some(round);
            site.seat.chips -= 100;
            (site.hand, site.step) = (site.hand + 1, site.step + 1);
            site.moves.clear();
            if state == "over" {
                site.play(1, Play::Hit);
                if site.seat.table.playing() {
                    site.play(1, Play::Stand);
                }
            }
        }
        let off = state == "off";
        let site = Mutex::new(site);
        Arc::new(move |ask| {
            if off {
                return Err(Problem::SiteOff);
            }
            let mut site = site.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(play) = ask.play.filter(|_| ask.step == site.step) {
                site.play(1, play);
            }
            site.got |= ask.got;
            Ok(site.answer())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sites_answers_are_read() {
        let ok = br#"{"word":"ok","day":5,"chips":1000,"new":1}"#;
        assert_eq!(
            read_answer(200, ok).map(|a| (a.day, a.chips)),
            Ok((5, 1000))
        );
        for (status, body, problem) in [
            (200, r#"{"word":"no_card"}"#, Problem::NoCard),
            (200, r#"{"word":"closed"}"#, Problem::Trouble),
            (200, "nonsense", Problem::Trouble),
            (401, "", Problem::SignedOut),
            (403, "", Problem::NotLetIn),
            (404, "not found\n", Problem::TooOld),
            (405, "", Problem::TooOld),
            (429, "", Problem::TooMany),
            (500, "", Problem::Trouble),
            (530, "", Problem::SiteOff),
        ] {
            assert_eq!(
                read_answer(status, body.as_bytes()),
                Err(problem),
                "{status} {body}"
            );
        }
    }

    fn wait(hands: &mut Hands) -> Option<Option<Answer>> {
        for _ in 0..1000 {
            let new = hands.poll();
            if !hands.busy() {
                return new;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("no answer");
    }

    #[test]
    fn a_play_carries_the_day_and_step_last_heard() {
        let asks = Arc::new(std::sync::Mutex::new(Vec::new()));
        let heard = asks.clone();
        let mut hands = Hands::with(Arc::new(move |ask| {
            heard.lock().unwrap().push(ask.clone());
            match ask.play {
                Some(Play::Hit) => Err(Problem::SiteOff),
                Some(Play::Stand) => Err(Problem::SignedOut),
                _ => Ok(Answer {
                    day: 7,
                    step: 3,
                    ..Answer::default()
                }),
            }
        }));
        hands.ask(None, || {});
        assert_eq!(wait(&mut hands), Some(None));
        hands.ask(Some(Play::Deal(50)), || {});
        assert!(wait(&mut hands).is_some_and(|before| before.is_some()));
        // A failed play keeps what was there; a sign-out doesn't.
        hands.ask(Some(Play::Hit), || {});
        assert_eq!(
            (wait(&mut hands), hands.problem(), hands.answer().is_some()),
            (None, Some(Problem::SiteOff), true)
        );
        hands.ask(Some(Play::Stand), || {});
        assert_eq!(
            (wait(&mut hands), hands.problem(), hands.answer()),
            (None, Some(Problem::SignedOut), None)
        );
        let asks = asks.lock().unwrap();
        assert_eq!((asks[0].day, asks[0].step), (0, 0));
        assert_eq!(
            (asks[1].day, asks[1].step, asks[1].play),
            (7, 3, Some(Play::Deal(50)))
        );
    }

    #[test]
    fn the_shells_are_told_once() {
        let asks = Arc::new(std::sync::Mutex::new(Vec::new()));
        let heard = asks.clone();
        let mut hands = Hands::with(Arc::new(move |ask| {
            heard.lock().unwrap().push(ask.got);
            Ok(Answer::default())
        }));
        hands.got(5, || {});
        wait(&mut hands);
        hands.got(5, || {});
        assert!(!hands.busy());
        assert_eq!(*asks.lock().unwrap(), [true]);
    }
}
