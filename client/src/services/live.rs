//! A table on the site, asked with one held `GET` and posts, never on the
//! UI's thread: at most one `GET` and one post are out at a time, the newest
//! revision wins, and a site that doesn't answer is asked less often. Igloo
//! 21's friends' table (`table`) and Igloo Hold'em's (`holdem`) are two of
//! these.

use std::{
    collections::VecDeque,
    sync::{
        mpsc::{self, Receiver},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use super::hands::Problem;

/// What differs between the tables: the answer and what can be asked.
pub trait Table: Clone + Send + 'static {
    type Ask: Clone + PartialEq + Send + 'static;
    /// Goes up with every change.
    fn rev(&self) -> u64;
    /// The site holds too many questions already.
    fn later(&self) -> bool;
    fn left_ms(&self) -> u64;
    /// Shells wait on this one: if it goes unanswered, only a later question
    /// can say it isn't there.
    fn holds(ask: &Self::Ask) -> bool;
    /// Nothing on screen waits for it.
    fn quiet(ask: &Self::Ask) -> bool;
    /// The real site.
    fn site() -> Site<Self>;
}

/// `Ok(had)`: the held question. `Err(ask)`: a post.
pub type Question<Ask> = Result<Option<u64>, Ask>;
pub type Site<A> = Arc<dyn Fn(Question<<A as Table>::Ask>) -> Result<A, Problem> + Send + Sync>;

/// Between two held questions, at the least.
const PACE: Duration = Duration::from_millis(250);
/// The site holds too many questions already.
const LATER: Duration = Duration::from_secs(2);
/// While something is held and the table isn't on screen.
const KEEP: Duration = Duration::from_secs(60);
/// While nothing is held and only dues may still come.
const SELDOM: Duration = Duration::from_secs(3600);
const BACK_OFF: [u64; 3] = [2, 5, 15];

struct Out<A> {
    answer: Receiver<Result<A, Problem>>,
    /// Which question this was, counted from 1.
    number: u64,
}

pub struct Service<A: Table> {
    site: Site<A>,
    getting: Option<Out<A>>,
    posting: Option<(Out<A>, A::Ask)>,
    queue: VecDeque<A::Ask>,
    /// The newest heard, which question brought it, and when.
    answer: Option<(A, u64, Instant)>,
    pub(super) asked: u64,
    /// A bet may or may not have arrived: only a question after this one says.
    doubt: u64,
    /// An answer not yet taken, and whether it can say that a bet is missing.
    pub(super) fresh: Option<bool>,
    problem: Option<Problem>,
    failures: usize,
    pub(super) next: Instant,
    watching: bool,
    /// Off screen, ask hourly rather than by the minute.
    seldom: bool,
}

impl<A: Table> Default for Service<A> {
    fn default() -> Self {
        Self::with(A::site())
    }
}

impl<A: Table> Service<A> {
    pub(super) fn with(site: Site<A>) -> Self {
        Service {
            site,
            getting: None,
            posting: None,
            queue: VecDeque::new(),
            answer: None,
            asked: 0,
            doubt: 0,
            fresh: None,
            problem: None,
            failures: 0,
            next: Instant::now(),
            watching: false,
            seldom: false,
        }
    }

    /// Asking a made-up site instead.
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn fake(site: Site<A>) -> Self {
        Self::with(site)
    }

    pub fn answer(&self) -> Option<&A> {
        self.answer.as_ref().map(|a| &a.0)
    }

    /// Left on the clock now.
    pub fn left_ms(&self) -> u64 {
        self.answer.as_ref().map_or(0, |(a, _, at)| {
            a.left_ms().saturating_sub(at.elapsed().as_millis() as u64)
        })
    }

    pub fn problem(&self) -> Option<Problem> {
        self.problem
    }

    /// A post is waiting or on its way (`got` doesn't count).
    pub fn posting(&self) -> bool {
        let waits = |a: &A::Ask| !A::quiet(a);
        self.posting.as_ref().is_some_and(|(_, a)| waits(a)) || self.queue.iter().any(waits)
    }

    /// Send this, after what is waiting. The same thing twice goes once.
    pub fn send(&mut self, ask: A::Ask) {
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

    /// Off screen, ask hourly (also after a question in vain) rather than by
    /// the minute.
    pub fn seldom(&mut self, yes: bool) {
        self.seldom = yes;
    }

    /// The answer just heard, once: `true` if a bet it doesn't show is surely
    /// not on the table.
    pub fn take_fresh(&mut self) -> Option<bool> {
        self.fresh.take()
    }

    pub(super) fn accept(&mut self, answer: A, number: u64) {
        // The newest revision wins; a question asked after what is known
        // wins too (the site may have started over).
        if self
            .answer
            .as_ref()
            .is_some_and(|(a, n, _)| answer.rev() < a.rev() && number < *n)
        {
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
        let pause = if self.seldom && !self.watching {
            SELDOM
        } else {
            Duration::from_secs(secs)
        };
        self.next = Instant::now() + pause;
    }

    fn ask(
        &mut self,
        question: Question<A::Ask>,
        repaint: &(impl Fn() + Clone + Send + 'static),
    ) -> Out<A> {
        self.asked += 1;
        let (tx, rx) = mpsc::channel();
        let (site, repaint) = (self.site.clone(), repaint.clone());
        thread::spawn(move || {
            let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| site(question)))
                .unwrap_or(Err(Problem::Trouble));
            let _ = tx.send(answer);
            repaint();
        });
        Out {
            answer: rx,
            number: self.asked,
        }
    }

    /// Take what came back.
    pub fn hear(&mut self) {
        let done = |out: &Out<A>| match out.answer.try_recv() {
            Ok(done) => Some(done),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(Problem::Trouble)),
        };
        if let Some(heard) = self.posting.as_ref().and_then(|(out, _)| done(out)) {
            let Some((out, ask)) = self.posting.take() else {
                return;
            };
            match heard {
                Ok(answer) => {
                    self.accept(answer, out.number);
                    // A question sent beside this one may have been answered
                    // before it arrived: only a later one says it isn't there.
                    if A::holds(&ask) {
                        self.doubt = self.asked;
                    }
                }
                Err(problem) => {
                    if A::holds(&ask) {
                        self.doubt = self.asked;
                    }
                    self.fail(problem);
                }
            }
        }
        if let Some(heard) = self.getting.as_ref().and_then(done) {
            let Some(out) = self.getting.take() else {
                return;
            };
            match heard {
                Ok(answer) => {
                    if answer.later() {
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
    pub fn go(
        &mut self,
        watch: bool,
        held: bool,
        repaint: impl Fn() + Clone + Send + 'static,
    ) -> Option<Duration> {
        let now = Instant::now();
        // Just opened: look at once.
        if std::mem::replace(&mut self.watching, watch) != watch && watch {
            self.next = now;
        }
        if self.posting.is_none() {
            if let Some(ask) = self.queue.pop_front() {
                let out = self.ask(Err(ask.clone()), &repaint);
                self.posting = Some((out, ask));
            }
        }
        if !watch && !held {
            return None;
        }
        if self.getting.is_none() && now >= self.next {
            // Without `had` the answer comes at once.
            let had = self
                .answer
                .as_ref()
                .filter(|_| watch && self.problem.is_none())
                .map(|(a, ..)| a.rev());
            self.next = now
                + match () {
                    _ if watch => PACE,
                    _ if self.seldom => SELDOM,
                    _ => KEEP,
                };
            let out = self.ask(Ok(had), &repaint);
            self.getting = Some(out);
        }
        Some(self.next.saturating_duration_since(now).max(PACE))
    }

    /// How many questions have been sent (for tests).
    #[cfg(test)]
    pub fn sent(&self) -> u64 {
        self.asked
    }

    /// Is question `number` (from 1) still out? (For tests.)
    #[cfg(test)]
    pub fn waiting_on(&self, number: u64) -> bool {
        self.posting
            .as_ref()
            .is_some_and(|(out, _)| out.number == number)
            || self
                .getting
                .as_ref()
                .is_some_and(|out| out.number == number)
    }

    /// How long until the next question (for tests).
    #[cfg(test)]
    pub fn due_in(&self) -> Duration {
        self.next.saturating_duration_since(Instant::now())
    }

    /// Nothing is out or waiting (for tests).
    #[cfg(test)]
    pub fn idle(&self) -> bool {
        self.posting.is_none() && self.queue.is_empty() && self.getting.is_none()
    }
}

#[cfg(test)]
mod order_tests {
    use std::sync::Mutex;

    use banada_core::holdem::{Answer, Ask, Kind};

    use super::*;

    #[test]
    fn an_answer_from_before_a_seat_arrived_cannot_say_it_is_missing() {
        let (go, wait) = mpsc::channel::<()>();
        let wait = Mutex::new(wait);
        let site: Site<Answer> = Arc::new(move |question| match question {
            Err(_) => Ok(Answer {
                rev: 100,
                ticket: Some(7),
                ..Answer::default()
            }),
            Ok(_) => {
                let _ = wait.lock().unwrap().recv();
                Ok(Answer {
                    rev: 99,
                    ..Answer::default()
                })
            }
        });
        let mut service = Service::with(site);
        service.send(Ask::Sit {
            game: 1,
            ticket: 7,
            kind: Kind::Chips,
            seat: None,
        });
        // The post and the question leave in one frame.
        service.go(true, true, || {});
        let heard = |service: &mut Service<Answer>| loop {
            service.hear();
            if let Some(sure) = service.take_fresh() {
                break (service.answer().map(|a| a.rev), sure);
            }
            thread::sleep(Duration::from_millis(1));
        };
        assert_eq!(heard(&mut service), (Some(100), true));
        go.send(()).unwrap();
        assert_eq!(heard(&mut service), (Some(99), false));
    }
}
