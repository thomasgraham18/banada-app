//! The friends' lineup: while the window is open, Banada sends its buddy's
//! card to the site about once a minute (`POST /buddies`) and gets back the
//! buddies of every approved friend, with who is here right now. The answer
//! isn't signed: it is only ever shown.
//!
//! With usage turned off in Settings no card goes out, and the player isn't
//! in anyone's lineup. The site is often off: a failure is only logged.

use std::{
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::buddy::{parse_lineup, Card, CardPost, Friend};

use super::log;

const EVERY: Duration = Duration::from_secs(60);
/// After no answer (or a site that doesn't know lineups yet).
const AFTER_FAILURE: Duration = Duration::from_secs(5 * 60);
/// A changed card (a hat, a better score) goes out sooner, but not on every
/// letter of a new name.
const AFTER_CHANGE: Duration = Duration::from_secs(10);
/// How long someone counts as just come in.
const JUST_CAME: Duration = Duration::from_secs(2 * 60);
/// After a longer gap (the window was hidden) nobody "just came in".
const GAP: Duration = Duration::from_secs(3 * 60);

type Send = Arc<dyn Fn(&CardPost) -> Result<Vec<Friend>, String> + std::marker::Send + Sync>;

pub struct Friends {
    send: Send,
    tx: Sender<Result<Vec<Friend>, String>>,
    rx: Receiver<Result<Vec<Friend>, String>>,
    asking: bool,
    asked: Option<Instant>,
    answered: Option<Instant>,
    failed: bool,
    sent: CardPost,
    list: Vec<Friend>,
    came: Option<(Friend, Instant)>,
}

impl Default for Friends {
    fn default() -> Self {
        Self::with(Arc::new(|post| {
            let body = serde_json::to_value(post).map_err(|e| e.to_string())?;
            let answer = super::server().and_then(|s| s.post_for_answer("/buddies", &body)).map_err(|e| e.to_string())?;
            parse_lineup(&answer).ok_or_else(|| "the answer isn't a lineup".to_owned())
        }))
    }
}

impl Friends {
    fn with(send: Send) -> Self {
        let (tx, rx) = mpsc::channel();
        Friends {
            send,
            tx,
            rx,
            asking: false,
            asked: None,
            answered: None,
            failed: false,
            sent: CardPost::default(),
            list: Vec::new(),
            came: None,
        }
    }

    /// Everyone but the player.
    pub fn others(&self) -> &[Friend] {
        &self.list
    }

    /// Who opened Banada a moment ago.
    pub fn just_came(&self) -> Option<&Friend> {
        self.came.as_ref().filter(|(_, at)| at.elapsed() < JUST_CAME).map(|(f, _)| f)
    }

    /// Every frame while the window is open. `me` is the player's
    /// `pick_key`. Returns how long until there is something to do.
    pub fn poll(&mut self, me: &str, card: Option<Card>, repaint: impl Fn() + std::marker::Send + 'static) -> Duration {
        while let Ok(answer) = self.rx.try_recv() {
            self.asking = false;
            self.take(me, answer);
        }
        let post = CardPost { card };
        let wait = if self.failed {
            AFTER_FAILURE
        } else if post != self.sent {
            AFTER_CHANGE
        } else {
            EVERY
        };
        let left = self.asked.map_or(Duration::ZERO, |at| wait.saturating_sub(at.elapsed()));
        if self.asking || !left.is_zero() {
            return left.max(Duration::from_secs(1));
        }
        self.asking = true;
        self.asked = Some(Instant::now());
        self.sent = post.clone();
        let (send, tx) = (self.send.clone(), self.tx.clone());
        thread::spawn(move || {
            let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| send(&post)))
                .unwrap_or_else(|_| Err("stopped unexpectedly".into()));
            let _ = tx.send(answer);
            repaint();
        });
        EVERY
    }

    fn take(&mut self, me: &str, answer: Result<Vec<Friend>, String>) {
        let mut list = match answer {
            Ok(list) => list,
            Err(why) => {
                if !self.failed {
                    log::info(format!("friends' buddies: no answer (the server may be off): {why}"));
                }
                self.failed = true;
                // Nobody can tell who is here now.
                self.list.iter_mut().for_each(|f| f.here = false);
                self.answered = None;
                return;
            }
        };
        self.failed = false;
        list.retain(|f| f.key != me);
        // Those here first, each group by name, so nobody jumps around.
        list.sort_by_cached_key(|f| (!f.here, f.owner.to_lowercase(), f.key.clone()));
        if self.answered.is_some_and(|at| at.elapsed() < GAP) {
            let was_here = |key: &str| self.list.iter().any(|f| f.key == key && f.here);
            if let Some(new) = list.iter().find(|f| f.here && !was_here(&f.key)) {
                self.came = Some((new.clone(), Instant::now()));
            }
        }
        self.answered = Some(Instant::now());
        self.list = list;
    }

    /// Debug builds: `friends` in `BANADA_BUDDY_PREVIEW` shows the board's
    /// friends, and `friend` that one just came in. Nothing is sent then.
    #[cfg(debug_assertions)]
    pub fn preview_from_env(&mut self) {
        use banada_core::buddy::{Buddy, Glow, Species, Temper};
        let words = std::env::var("BANADA_BUDDY_PREVIEW").unwrap_or_default();
        let has = |word: &str| words.split_whitespace().any(|w| w == word);
        if !has("friends") && !has("friend") {
            return;
        }
        let friend = |owner: &str, name: &str, species, glow, accent, days, hat: Option<&str>, best, here| Friend {
            key: name.into(),
            owner: owner.into(),
            card: Card {
                name: name.into(),
                buddy: Buddy { species, glow, accent, temper: Temper::Nosy, aura: Some(banada_core::aura::Aura::of(name)) },
                days,
                hat: hat.map(str::to_owned),
                best,
                extra: 0,
                feats: vec![],
            },
            here,
        };
        let list = vec![
            friend("Sam", "Pixel", Species::Fox, Glow::Violet, Glow::Amber, 104, Some("toque"), 1980, true),
            friend("Alex", "Bolt", Species::Hare, Glow::Amber, Glow::Cyan, 31, None, 0, false),
            friend("Jo", "Moose", Species::Bear, Glow::Cyan, Glow::Amber, 260, None, 866, false),
            friend("", "Waffle", Species::Seal, Glow::Mint, Glow::Violet, 2, None, 240, false),
        ];
        let shown = list.clone();
        self.send = Arc::new(move |_| Ok(shown.clone()));
        if has("friend") {
            self.came = Some((list[0].clone(), Instant::now()));
        }
        self.list = list;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::Buddy;

    fn friend(name: &str, here: bool) -> Friend {
        let card = Card { name: name.into(), buddy: Buddy::of(name), days: 1, hat: None, best: 0, extra: 0, feats: vec![] };
        Friend { key: name.into(), owner: name.into(), card, here }
    }

    #[test]
    fn someone_coming_in_is_noticed_once_and_never_oneself() {
        let mut friends = Friends::with(Arc::new(|_| Err("not used".into())));
        let came = |f: &Friends| f.just_came().map(|f| f.owner.clone());
        // Those already here when Banada opens didn't just come in.
        friends.take("Me", Ok(vec![friend("Me", true), friend("Sam", true), friend("Jo", false)]));
        assert_eq!(friends.others().len(), 2);
        assert_eq!(came(&friends), None);
        friends.take("Me", Ok(vec![friend("Me", true), friend("Sam", true), friend("Jo", true)]));
        assert_eq!(came(&friends).as_deref(), Some("Jo"));
        // The server went off and came back: nobody "came in" by that.
        friends.came = None;
        friends.take("Me", Err("off".into()));
        assert!(friends.others().iter().all(|f| !f.here));
        friends.take("Me", Ok(vec![friend("Sam", true), friend("Jo", true)]));
        assert_eq!(came(&friends), None);
    }

    #[test]
    fn it_asks_once_and_waits_for_the_answer() {
        let mut friends = Friends::with(Arc::new(|_| Ok(vec![friend("Sam", true)])));
        let (tx, rx) = mpsc::channel();
        let done = move || {
            let _ = tx.send(());
        };
        friends.poll("Me", None, done.clone());
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(friends.poll("Me", None, done.clone()) > Duration::from_secs(50));
        assert_eq!(friends.others().len(), 1);
        // A new hat doesn't wait the whole minute.
        assert!(friends.poll("Me", Some(friend("Me", true).card), done) <= AFTER_CHANGE);
    }
}
