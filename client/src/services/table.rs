//! Igloo 21's friends' table, asked of the site (`POST /table` and the held
//! `GET /table`, `banada_core::table`). Never the UI's thread: at most one
//! `GET` and one post are out at a time. What the shells make of an answer is
//! `games::economy`'s; what is drawn is `shell::games::friends_table`'s.

use std::{
    collections::VecDeque,
    sync::{
        mpsc::{self, Receiver},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    hands::Word,
    table::{parse_answer, Answer, Ask},
};

use super::{account, hands, log};

pub use super::hands::Problem;

/// Between two held questions, at the least.
const PACE: Duration = Duration::from_millis(250);
/// The site holds too many questions already.
const LATER: Duration = Duration::from_secs(2);
/// While something is held and the table isn't on screen.
const KEEP: Duration = Duration::from_secs(60);
const BACK_OFF: [u64; 3] = [2, 5, 15];

pub fn read_answer(status: u16, body: &[u8]) -> Result<Answer, Problem> {
    match status {
        200 => match parse_answer(body) {
            Some(answer) if answer.word == Word::Ok => Ok(answer),
            Some(answer) if answer.word == Word::NoCard => Err(Problem::NoCard),
            _ => Err(Problem::Trouble),
        },
        _ => Err(hands::problem(status)),
    }
}

/// `Ok(had)`: the held question. `Err(ask)`: a post.
type Question = Result<Option<u64>, Ask>;
type Site = Arc<dyn Fn(Question) -> Result<Answer, Problem> + Send + Sync>;

fn site(question: Question) -> Result<Answer, Problem> {
    let (server, turn) = account::social_server().map_err(|_| Problem::SiteOff)?;
    let heard = match question {
        Ok(had) => server.wait_for_table(had),
        Err(ask) => server.post_answer("/table", &serde_json::to_value(ask).map_err(|_| Problem::Trouble)?),
    };
    match heard {
        Ok((status, answer)) => {
            account::heard(status, turn);
            read_answer(status, &answer)
        }
        Err(e) => {
            log::info(format!("friends' table: no answer: {e}"));
            Err(Problem::SiteOff)
        }
    }
}

struct Out {
    answer: Receiver<Result<Answer, Problem>>,
    /// Which question this was, counted from 1.
    number: u64,
}

pub struct Service {
    site: Site,
    getting: Option<Out>,
    posting: Option<(Out, Ask)>,
    queue: VecDeque<Ask>,
    /// The newest heard, which question brought it, and when.
    answer: Option<(Answer, u64, Instant)>,
    asked: u64,
    /// A bet may or may not have arrived: only a question after this one says.
    doubt: u64,
    /// An answer not yet taken, and whether it can say that a bet is missing.
    fresh: Option<bool>,
    problem: Option<Problem>,
    failures: usize,
    next: Instant,
    watching: bool,
}

impl Default for Service {
    fn default() -> Self {
        Self::with(Arc::new(site))
    }
}

impl Service {
    fn with(site: Site) -> Self {
        Service { site, getting: None, posting: None, queue: VecDeque::new(), answer: None, asked: 0, doubt: 0, fresh: None, problem: None, failures: 0, next: Instant::now(), watching: false }
    }

    /// Asking a made-up site instead.
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn fake(site: fake::Site) -> Self {
        Self::with(site)
    }

    pub fn answer(&self) -> Option<&Answer> {
        self.answer.as_ref().map(|a| &a.0)
    }

    /// Left on the clock now.
    pub fn left_ms(&self) -> u64 {
        self.answer.as_ref().map_or(0, |(a, _, at)| a.left_ms.saturating_sub(at.elapsed().as_millis() as u64))
    }

    pub fn problem(&self) -> Option<Problem> {
        self.problem
    }

    /// A post is waiting or on its way (`got` doesn't count).
    pub fn posting(&self) -> bool {
        let waits = |a: &Ask| !matches!(a, Ask::Got { .. } | Ask::React { .. });
        self.posting.as_ref().is_some_and(|(_, a)| waits(a)) || self.queue.iter().any(waits)
    }

    /// Send this, after what is waiting. The same thing twice goes once.
    pub fn send(&mut self, ask: Ask) {
        if !self.queue.contains(&ask) && self.posting.as_ref().is_none_or(|(_, a)| *a != ask) {
            self.queue.push_back(ask);
        }
    }

    /// Questions in a row that went unanswered.
    pub fn failures(&self) -> usize {
        self.failures
    }

    /// Try again now rather than after the pause.
    pub fn retry(&mut self) {
        self.next = Instant::now();
    }

    /// The answer just heard, once: `true` if a bet it doesn't show is surely
    /// not on the table.
    pub fn take_fresh(&mut self) -> Option<bool> {
        self.fresh.take()
    }

    fn accept(&mut self, answer: Answer, number: u64) {
        // The newest revision wins; a question asked after what is known
        // wins too (the site may have started over).
        if self.answer.as_ref().is_some_and(|(a, n, _)| answer.rev < a.rev && number < *n) {
            return;
        }
        self.fresh = Some(number > self.doubt);
        self.answer = Some((answer, number, Instant::now()));
        self.problem = None;
        self.failures = 0;
    }

    fn fail(&mut self, problem: Problem) {
        if problem.ends_it() {
            self.answer = None;
        }
        self.problem = Some(problem);
        let secs = BACK_OFF[self.failures.min(BACK_OFF.len() - 1)];
        self.failures += 1;
        self.next = Instant::now() + Duration::from_secs(secs);
    }

    fn ask(&mut self, question: Question, repaint: &(impl Fn() + Clone + Send + 'static)) -> Out {
        self.asked += 1;
        let (tx, rx) = mpsc::channel();
        let (site, repaint) = (self.site.clone(), repaint.clone());
        thread::spawn(move || {
            let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| site(question))).unwrap_or(Err(Problem::Trouble));
            let _ = tx.send(answer);
            repaint();
        });
        Out { answer: rx, number: self.asked }
    }

    /// Take what came back.
    pub fn hear(&mut self) {
        let done = |out: &Out| match out.answer.try_recv() {
            Ok(done) => Some(done),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(Problem::Trouble)),
        };
        if let Some(heard) = self.posting.as_ref().and_then(|(out, _)| done(out)) {
            let Some((out, ask)) = self.posting.take() else { return };
            match heard {
                Ok(answer) => self.accept(answer, out.number),
                Err(problem) => {
                    if matches!(ask, Ask::Bet { .. }) {
                        self.doubt = self.asked;
                    }
                    self.fail(problem);
                }
            }
        }
        if let Some(heard) = self.getting.as_ref().and_then(done) {
            let Some(out) = self.getting.take() else { return };
            match heard {
                Ok(answer) => {
                    if answer.later {
                        self.next = self.next.max(Instant::now() + LATER);
                    }
                    self.accept(answer, out.number);
                }
                Err(problem) => self.fail(problem),
            }
        }
    }

    /// Send what is waiting, and ask for the table: held while it is on screen
    /// (`watch`), once a minute while only `held` shells are about it. Returns
    /// when to be called again.
    pub fn go(&mut self, watch: bool, held: bool, repaint: impl Fn() + Clone + Send + 'static) -> Option<Duration> {
        let now = Instant::now();
        // Just opened: look at once.
        if std::mem::replace(&mut self.watching, watch) != watch && watch {
            self.next = now;
        }
        if self.posting.is_none() {
            if let Some(ask) = self.queue.pop_front() {
                let out = self.ask(Err(ask), &repaint);
                self.posting = Some((out, ask));
            }
        }
        if !watch && !held {
            return None;
        }
        if self.getting.is_none() && now >= self.next {
            // Without `had` the answer comes at once.
            let had = self.answer.as_ref().filter(|_| watch && self.problem.is_none()).map(|(a, ..)| a.rev);
            self.next = now + if watch { PACE } else { KEEP };
            let out = self.ask(Ok(had), &repaint);
            self.getting = Some(out);
        }
        Some(self.next.saturating_duration_since(now).max(PACE))
    }

    /// Nothing is out or waiting (for tests).
    #[cfg(test)]
    pub fn idle(&self) -> bool {
        self.posting.is_none() && self.queue.is_empty() && self.getting.is_none()
    }
}

/// A made-up site for pictures and for trying the page out. The table is set
/// up as wanted and takes what the player says; no rules are played.
#[cfg(any(debug_assertions, feature = "ui-testing"))]
pub mod fake {
    use std::sync::Mutex;

    use banada_core::{
        blackjack::{Card, Hand, Outcome},
        table::{Chair, Emote, Phase, Reaction, Settled, ASK_SECS, BET_SECS, PICK_SECS, SEATS},
    };

    use super::*;

    /// The states there is a picture of.
    #[cfg(feature = "ui-testing")]
    pub const STATES: [&str; 11] = ["empty", "seated", "betting", "asking", "picking", "ready", "split", "over", "bonus", "full", "off"];

    /// What `Service::fake` asks.
    pub type Site = super::Site;

    /// The round on the table, or about to be.
    pub const ROUND: u64 = 100;
    /// The one that is over, in `over` and `bonus`.
    pub const DONE: u64 = 99;
    /// What the player has bet where a state has a bet.
    pub const BET: u32 = 50;

    fn hand(cards: &[u8], outcome: Option<Outcome>) -> Hand {
        Hand { cards: cards.iter().copied().map(Card).collect(), doubled: false, done: outcome.is_some(), outcome }
    }

    fn table(state: &str, friends: &[String]) -> Answer {
        let key = |i: usize| friends.get(i).cloned().unwrap_or_default();
        let friend = |i: usize| Chair { key: key(i), ..Chair::default() };
        let show = |i: usize| Chair { show: true, ..friend(i) };
        let mut me = friend(9);
        me.key = "me".into();
        // Seat 0 on the left, as the player sees it.
        let mut seats = vec![show(3), friend(0), me, friend(1), show(2)];
        let mut answer = Answer { word: Word::Ok, rev: 1, round: ROUND, me: Some(2), ..Answer::default() };
        let cards = |seats: &mut Vec<Chair>, all: [&[u8]; 5]| {
            for (chair, cards) in seats.iter_mut().zip(all) {
                if !cards.is_empty() {
                    chair.hands = vec![hand(cards, None)];
                }
            }
        };
        let bets = |seats: &mut Vec<Chair>, all: [u32; 5]| seats.iter_mut().zip(all).for_each(|(c, b)| c.bet = b);
        match state {
            "empty" => {
                seats[1] = Chair::default();
                seats[2] = show(1);
                seats[3] = Chair::default();
                answer.me = None;
            }
            "betting" => {
                bets(&mut seats, [0, 0, 0, 100, 0]);
                answer.left_ms = (BET_SECS - 6) * 1000;
            }
            "asking" => {
                answer.phase = Phase::Asking;
                answer.left_ms = (ASK_SECS - 3) * 1000;
                answer.walrus = vec![Card(0)];
                bets(&mut seats, [0, 25, BET, 100, 0]);
                cards(&mut seats, [&[12, 5], &[6, 19], &[8, 14], &[9, 34], &[0, 30]]);
                seats.iter_mut().filter(|c| c.bet > 0).for_each(|c| c.asks = true);
                seats[3].ready = true;
            }
            "picking" | "ready" => {
                answer.phase = Phase::Picking;
                (answer.left_ms, answer.beat) = ((PICK_SECS - 8) * 1000, 1);
                answer.walrus = vec![Card(8)];
                bets(&mut seats, [0, 25, BET, 100, 0]);
                cards(&mut seats, [&[12, 18], &[6, 19], &[8, 14], &[35, 8], &[13, 43]]);
                (seats[0].ready, seats[3].ready, seats[4].ready) = (true, true, true);
                if state == "ready" {
                    seats[2].ready = true;
                }
                seats[3].reaction = Some(Reaction { what: Emote::Laugh, n: 1 });
            }
            "split" => {
                answer.phase = Phase::Picking;
                (answer.left_ms, answer.beat) = ((PICK_SECS - 5) * 1000, 4);
                answer.walrus = vec![Card(5)];
                bets(&mut seats, [0, 25, BET, 100, 0]);
                cards(&mut seats, [&[12, 5], &[], &[], &[], &[9, 30]]);
                seats[1].hands = vec![hand(&[7, 22, 4], None), hand(&[20, 41], None)];
                seats[2].hands = vec![hand(&[6, 2, 1, 16], Some(Outcome::Push)), hand(&[19, 29], None), hand(&[32, 1, 3], None), hand(&[45, 38], None)];
                seats[2].hands[0].outcome = None;
                seats[2].hands[1].doubled = true;
                seats[3].hands = vec![hand(&[9, 34, 50], Some(Outcome::Bust))];
            }
            "over" | "bonus" => {
                let bonus = state == "bonus";
                answer.over = true;
                answer.bonus = bonus;
                answer.left_ms = if bonus { 0 } else { (BET_SECS - 3) * 1000 };
                // A nine and an eight; or a six that went over.
                answer.walrus = if bonus { vec![Card(5), Card(22), Card(48)] } else { vec![Card(8), Card(20)] };
                use Outcome::{Lose, Win};
                let mine = |cards: &[u8], o| vec![hand(cards, Some(o))];
                seats[0].hands = mine(&[12, 18], if bonus { Win } else { Lose });
                seats[1].hands = mine(&[6, 19, 16], if bonus { Win } else { Lose });
                seats[2].hands = mine(&[9, 8], Win);
                seats[3].hands = mine(&[35, 8], Win);
                seats[4].hands = mine(&[13, 43, 3], Win);
                for (i, bet) in [(1, 25), (2, BET), (3, 100)] {
                    let won = bonus || i != 1;
                    seats[i].past_bet = bet;
                    seats[i].gain = Some(if won { i64::from(bet) } else { -i64::from(bet) });
                }
                answer.owed = vec![Settled { round: DONE, staked: BET, back: 2 * BET, bonus, at: 0 }];
            }
            "full" => {
                seats = (0..SEATS).map(friend).collect();
                answer.me = None;
                answer.phase = Phase::Picking;
                (answer.left_ms, answer.beat) = ((PICK_SECS - 2) * 1000, 1);
                answer.walrus = vec![Card(9)];
                bets(&mut seats, [5, 25, 200, 100, 50]);
                cards(&mut seats, [&[12, 18], &[6, 19], &[8, 14], &[35, 8], &[13, 43]]);
                seats[1].fun = true;
                seats[4].away = true;
            }
            _ => {}
        }
        answer.seats = seats;
        answer
    }

    /// The table in `state` (one of `STATES`), with these friends' keys.
    pub fn new(state: &str, friends: &[String]) -> Site {
        let off = state == "off";
        let site = Mutex::new(table(state, friends));
        Arc::new(move |question| {
            if off {
                return Err(Problem::SiteOff);
            }
            let mut table = site.lock().unwrap_or_else(|e| e.into_inner());
            match question {
                Ok(had) => {
                    if had == Some(table.rev) {
                        drop(table);
                        thread::sleep(Duration::from_millis(500));
                        table = site.lock().unwrap_or_else(|e| e.into_inner());
                    }
                }
                Err(ask) => {
                    say(&mut table, ask);
                    table.rev += 1;
                }
            }
            Ok(table.clone())
        })
    }

    fn say(table: &mut Answer, ask: Ask) {
        if let Ask::Sit { seat } = ask {
            let free = |c: &Chair| c.key.is_empty() || c.show;
            if let Some(i) = table.me {
                table.seats[i].away = false;
            } else if let Some(i) = seat.or_else(|| table.seats.iter().position(free)) {
                table.seats[i] = Chair { key: "me".into(), ..Chair::default() };
                table.me = Some(i);
            }
            return;
        }
        if let Ask::Got { round } = ask {
            table.owed.retain(|s| s.round != round);
        }
        let betting = table.phase == Phase::Betting;
        let now = table.round;
        let Some(chair) = table.me.and_then(|i| table.seats.get_mut(i)) else { return };
        match ask {
            Ask::Bet { round, amount, fun } if betting && round == now && chair.bet == 0 => {
                (chair.bet, chair.fun) = (amount, fun);
                if table.left_ms == 0 {
                    table.left_ms = BET_SECS * 1000;
                }
            }
            Ask::Pick { round, .. } if !betting && round == now => chair.ready = true,
            Ask::Leave => chair.away = true,
            Ask::React { what } => chair.reaction = Some(Reaction { what, n: chair.reaction.map_or(1, |r| r.n + 1) }),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn rev(rev: u64) -> Answer {
        Answer { word: Word::Ok, rev, ..Answer::default() }
    }

    fn settle(service: &mut Service) {
        for _ in 0..1000 {
            service.hear();
            if service.idle() {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("no answer");
    }

    #[test]
    fn the_sites_answers_are_read() {
        assert_eq!(read_answer(200, br#"{"word":"ok","rev":4}"#).map(|a| a.rev), Ok(4));
        assert_eq!(read_answer(200, br#"{"word":"no_card"}"#), Err(Problem::NoCard));
        assert_eq!(read_answer(200, b"nonsense"), Err(Problem::Trouble));
        assert_eq!(read_answer(404, b""), Err(Problem::TooOld));
        assert_eq!(read_answer(530, b""), Err(Problem::SiteOff));
    }

    #[test]
    fn the_newest_revision_wins() {
        let mut service = Service::with(Arc::new(|_| Err(Problem::Trouble)));
        service.accept(rev(5), 2);
        // An older question's older answer changes nothing.
        service.fresh = None;
        service.accept(rev(3), 1);
        assert_eq!((service.answer().map(|a| a.rev), service.take_fresh()), (Some(5), None));
        // A later question's does: the site started over.
        service.accept(rev(3), 3);
        assert_eq!(service.answer().map(|a| a.rev), Some(3));
    }

    #[test]
    fn a_lost_bet_is_only_missed_by_a_later_question() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = asked.clone();
        let mut service = Service::with(Arc::new(move |question| {
            heard.lock().unwrap().push(question);
            match question {
                Err(_) => Err(Problem::SiteOff),
                Ok(_) => Ok(rev(1)),
            }
        }));
        let bet = Ask::Bet { round: 1, amount: 5, fun: false };
        // A question out before the bet failed says nothing about it.
        service.asked = 1;
        service.send(bet);
        service.send(bet);
        assert!(service.posting());
        service.go(false, false, || {});
        settle(&mut service);
        assert_eq!(*asked.lock().unwrap(), [Err(bet)], "sent once");
        assert_eq!((service.problem(), service.posting()), (Some(Problem::SiteOff), false));
        service.accept(rev(1), 2);
        assert_eq!(service.take_fresh(), Some(false));
        service.accept(rev(1), 3);
        assert_eq!(service.take_fresh(), Some(true));
    }

    #[test]
    fn failures_back_off_and_a_held_table_is_looked_at_now_and_then() {
        let mut service = Service::with(Arc::new(|_| Err(Problem::SiteOff)));
        for wait in [2, 5, 15, 15] {
            service.next = Instant::now();
            service.go(false, true, || {});
            settle(&mut service);
            let pause = service.next.saturating_duration_since(Instant::now());
            assert!(pause > Duration::from_secs(wait - 1) && pause <= Duration::from_secs(wait), "{wait}: {pause:?}");
        }
        assert_eq!(service.go(false, false, || {}), None, "nothing held, nothing asked");
    }
}
