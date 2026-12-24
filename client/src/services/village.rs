//! The village's use-once things and pots, on this PC: hold the shells, ask the
//! site, settle with what it says (`POST /village`). The rules of the hold are
//! in `games::village`; the drawing is the shell's. What the site says is built
//! is also kept here (`add_built`).
//!
//! 1. A click sets the price aside in the igloo's file.
//! 2. It is sent only once that save is on disk (else the shells come back).
//! 3. A thread posts it, once. Exactly one result comes back.
//! 4. The first answer settles it, or returns everything if the site can't
//!    have seen it (no connection, a 4xx, 530).
//! 5. Otherwise, and for anything still set aside when Banada starts, the same
//!    id is sent as a **void**: the site says what it took for it, or takes
//!    nothing ever after. Only a readable 200 settles it. Nothing is ever sent
//!    again as a new purchase.
//!
//! One asking at a time. The UI never waits.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    identity::new_install_id,
    net::Posted,
    shells::Shells,
    village::{Act, Ask, Goal, GoalNews, News, Once, Out, Pot, Project, Reply, Word, SHARES_EACH},
};

use super::{account, log};
use crate::games::{
    save::{Igloo, IglooSave},
    village as rules,
};

/// Between voids: these, then the last one for good.
const AGAIN: [u64; 4] = [5, 30, 60, 300];
/// A firework plays if it came in less than this long ago, for this long.
const FRESH: Duration = Duration::from_secs(60);
pub const BURST_SECS: f32 = 6.0;

pub const OLD_SITE: &str = "The server needs an update first. Nothing was spent.";
const SITE_OFF: &str = "The site isn't answering. Nothing was spent.";
const APPEARING_OFFLINE: &str = "Not while you appear offline.";
const ONE_AT_A_TIME: &str = "Still waiting on your last one. Try again in a moment.";

/// What is known of the village's site.
// One of these is kept, so the room the news takes is no matter.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Site {
    /// No answer yet (or not let in).
    #[default]
    Unknown,
    /// The last post got no answer.
    Off,
    /// From before the village.
    Old,
    /// It can't read its village file.
    Closed,
    /// The village as of `at`.
    Open { news: News, at: Instant },
}

impl Site {
    /// What an answer's village block says.
    pub fn of(news: Option<News>) -> Site {
        match news {
            None => Site::Old,
            Some(news) if news.closed => Site::Closed,
            Some(news) => Site::Open {
                news,
                at: Instant::now(),
            },
        }
    }

    /// The use-once things still out, as of now.
    pub fn out(&self) -> impl Iterator<Item = &Out> {
        let (out, gone) = match self {
            Site::Open { news, at } => (news.out.as_slice(), at.elapsed().as_secs()),
            _ => (&[][..], 0),
        };
        out.iter().filter(move |o| u64::from(o.left) > gone)
    }

    /// The goal being raised, if this Banada knows it.
    pub fn goal(&self) -> Option<(Goal, &GoalNews)> {
        match self {
            Site::Open { news, .. } => news
                .goal
                .as_ref()
                .and_then(|g| Some((banada_core::village::goal(&g.goal)?, g))),
            _ => None,
        }
    }

    /// The pot of `project`; `None`: nothing is known of the pots.
    pub fn pot(&self, project: Project) -> Option<Pot> {
        match self {
            Site::Open { news, .. } => {
                Some(news.pots.get(project.word()).cloned().unwrap_or_default())
            }
            _ => None,
        }
    }

    fn left(&self, once: Once) -> Option<u8> {
        match self {
            Site::Open { news, .. } => news.left.get(once.word()).copied(),
            _ => None,
        }
    }
}

/// How the last asking ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Note {
    Done,
    Already,
    No,
    /// The site can't have seen it.
    Off,
    /// A void found it had never arrived.
    Back,
    /// It couldn't be saved, so it was never sent.
    CantSave,
    /// A chip went in whole.
    Chipped,
    /// The pot needed less than that: the rest came back.
    Topped,
    /// The pot needed nothing more.
    Full,
    /// A share counted.
    Shared,
    /// All ten shares are given.
    AllGiven,
    /// The goal stands already.
    Stands,
}

impl Note {
    pub fn words(self) -> &'static str {
        match self {
            Note::Done => "Done. It's out in the village.",
            Note::Already => "No more today. Nothing was spent.",
            Note::No => "Not possible right now. Nothing was spent.",
            Note::Off => SITE_OFF,
            Note::Back => "It never arrived. Your shells are back.",
            Note::CantSave => "Couldn't save, so nothing was spent. Is the disk full?",
            Note::Chipped => "Your shells are in the pot.",
            Note::Topped => "The pot needed less. The rest is back in your purse.",
            Note::Full => "That pot is full. Nothing was spent.",
            Note::Shared => "Your share is in.",
            Note::AllGiven => "You've given all ten. Nothing was spent.",
            Note::Stands => "It's finished already. Nothing was spent.",
        }
    }
}

/// A firework being shown: who sent it (lineup key) and how long ago it began.
#[derive(Clone, PartialEq, Debug)]
pub struct Burst {
    pub by: String,
    pub since: f32,
}

/// What `poll` leaves for the shell.
#[derive(Default)]
pub struct Polled {
    /// When to look again.
    pub wait: Option<Duration>,
    /// An asking was settled by the site: the lineup is out of date.
    pub settled: bool,
    /// The village as that answer had it.
    pub news: Option<News>,
}

type Post = Arc<dyn Fn(&Ask) -> Posted + std::marker::Send + Sync>;

fn post(ask: &Ask) -> Posted {
    let Ok(body) = serde_json::to_value(ask) else {
        return Posted::NotSent;
    };
    let Ok((server, turn)) = account::social_server() else {
        return Posted::NotSent;
    };
    let posted = server.post_once("/village", &body);
    if let Posted::Answer(status, _) = &posted {
        account::heard(*status, turn);
    }
    posted
}

pub struct Village {
    post: Post,
    tx: Sender<(String, bool, Posted)>,
    rx: Receiver<(String, bool, Posted)>,
    /// The id set aside by a click of this run and not sent yet.
    fresh: Option<String>,
    /// A post is out: the id, and whether it is the asking itself.
    flying: Option<(String, bool)>,
    /// When the next void goes, and how many went unanswered.
    next: Option<Instant>,
    tries: usize,
    /// The last void was turned away (401, 403): only signing in helps.
    shut_out: bool,
    /// How the last one ended, and what it was for.
    note: Option<(Act, String, Note)>,
    site: Site,
    /// When each firework was first heard of, those played, and the one on.
    heard: BTreeMap<String, Instant>,
    played: BTreeSet<String>,
    burst: Option<(String, Instant)>,
}

impl Default for Village {
    fn default() -> Self {
        Self::with(Arc::new(post))
    }
}

impl Village {
    fn with(post: Post) -> Self {
        let (tx, rx) = mpsc::channel();
        Village {
            post,
            tx,
            rx,
            fresh: None,
            flying: None,
            next: None,
            tries: 0,
            shut_out: false,
            note: None,
            site: Site::Unknown,
            heard: BTreeMap::new(),
            played: BTreeSet::new(),
            burst: None,
        }
    }

    pub fn left_today(&self, save: &IglooSave, once: Once) -> u8 {
        rules::left_today(save, once, self.site.left(once))
    }

    /// May `once` be used? `offline`: the player appears offline.
    pub fn can_use(&self, save: &IglooSave, once: Once, offline: bool) -> bool {
        matches!(self.site, Site::Open { .. })
            && !offline
            && save.village.pending.is_none()
            && save.shells >= once.price()
            && self.left_today(save, once) > 0
    }

    /// The click: set the price aside. It goes out from `poll`.
    pub fn use_it(&mut self, igloo: &mut Igloo, once: Once, offline: bool) -> bool {
        self.can_use(igloo.get(), once, offline)
            && self.begin(igloo, |s, id| rules::hold(s, id, once))
    }

    /// The pot of `project` as the site has it (`None`: not known).
    pub fn pot(&self, project: Project) -> Option<Pot> {
        self.site.pot(project)
    }

    /// May `shells` go into `project`'s pot? Also while appearing offline.
    pub fn can_chip(&self, save: &IglooSave, project: Project, shells: u32) -> bool {
        self.pot(project).is_some_and(|pot| pot.put < project.pot())
            && !save.village.built(project)
            && save.village.pending.is_none()
            && shells > 0
            && save.shells >= shells
    }

    /// The goal being raised, as the site has it.
    pub fn goal(&self) -> Option<(Goal, &GoalNews)> {
        self.site.goal()
    }

    /// May a share be given? Also while appearing offline.
    pub fn can_share(&self, save: &IglooSave, price: Shells) -> bool {
        self.goal().is_some_and(|(goal, news)| {
            news.mine < SHARES_EACH && !save.village.raised.contains(&goal)
        }) && save.village.pending.is_none()
            && save.shells >= price
    }

    /// The click: set the price of a share aside. It goes out from `poll`.
    pub fn share(&mut self, igloo: &mut Igloo) -> bool {
        let Some((goal, _)) = self.goal() else {
            return false;
        };
        self.can_share(igloo.get(), rules::share_price(igloo.get()))
            && self.begin(igloo, |s, id| rules::hold_share(s, id, goal))
    }

    /// What to say under the goal's button.
    pub fn share_status(&self, save: &IglooSave) -> Option<String> {
        if let Some(pending) = &save.village.pending {
            return Some(match pending.act {
                Act::Share => self.waiting(pending),
                Act::Use | Act::Chip => ONE_AT_A_TIME.to_owned(),
            });
        }
        self.note
            .as_ref()
            .filter(|(act, ..)| *act == Act::Share)
            .map(|(.., note)| note.words().to_owned())
    }

    /// The click: set the shells aside. They go out from `poll`.
    pub fn chip(&mut self, igloo: &mut Igloo, project: Project, shells: u32) -> bool {
        self.can_chip(igloo.get(), project, shells)
            && self.begin(igloo, |s, id| rules::hold_chip(s, id, project, shells))
    }

    fn begin(
        &mut self,
        igloo: &mut Igloo,
        hold: impl FnOnce(&mut IglooSave, String) -> bool,
    ) -> bool {
        let id = format!("p{}", new_install_id());
        if !igloo.update(|s| hold(s, id.clone())) {
            return false;
        }
        (self.fresh, self.next, self.tries, self.note) = (Some(id), None, 0, None);
        self.shut_out = false;
        true
    }

    /// Where the shells set aside are.
    fn waiting(&self, pending: &rules::Pending) -> String {
        let first = self.fresh.as_ref() == Some(&pending.id)
            || self
                .flying
                .as_ref()
                .is_some_and(|(id, first)| *first && *id == pending.id);
        if first {
            "On the way…".to_owned()
        } else {
            let shells = pending.held.count();
            let (are, they) = if pending.held == 1 {
                ("is", "it")
            } else {
                ("are", "they")
            };
            if self.shut_out {
                return format!("Sign in again to settle this. Your {shells} {are} set aside.");
            }
            format!("No answer yet. Your {shells} {are} set aside until the site says whether {they} arrived.")
        }
    }

    /// Why nothing at all can be bought from the site.
    pub fn closed_words(&self) -> Option<&'static str> {
        match self.site {
            Site::Old => Some(OLD_SITE),
            Site::Off | Site::Closed => Some(SITE_OFF),
            Site::Unknown => Some("Waiting for the site."),
            Site::Open { .. } => None,
        }
    }

    /// What to say under the use-once things.
    pub fn status(&self, save: &IglooSave, offline: bool) -> Option<String> {
        if let Some(pending) = &save.village.pending {
            return Some(self.waiting(pending));
        }
        if let Some(words) = self.closed_words() {
            return Some(words.to_owned());
        }
        if offline {
            return Some(APPEARING_OFFLINE.to_owned());
        }
        self.note
            .as_ref()
            .filter(|(act, ..)| *act == Act::Use)
            .map(|(.., note)| note.words().to_owned())
    }

    /// What to say on `project`'s card, under its buttons.
    pub fn chip_status(&self, save: &IglooSave, project: Project) -> Option<String> {
        let word = project.word();
        if let Some(pending) = &save.village.pending {
            let mine = pending.act == Act::Chip && pending.thing == word;
            // A built one has no buttons to explain.
            return match mine {
                true => Some(self.waiting(pending)),
                false => (!save.village.built(project)).then(|| ONE_AT_A_TIME.to_owned()),
            };
        }
        self.note
            .as_ref()
            .filter(|(act, thing, _)| *act == Act::Chip && thing == word)
            .map(|(.., note)| note.words().to_owned())
    }

    /// The player left the market: the last result has been read.
    pub fn read(&mut self) {
        self.note = None;
    }

    /// Every frame, also in the tray.
    pub fn poll(
        &mut self,
        igloo: &mut Igloo,
        site: &Site,
        repaint: impl Fn() + std::marker::Send + 'static,
    ) -> Polled {
        self.poll_at(Instant::now(), igloo, site, repaint)
    }

    fn poll_at(
        &mut self,
        now: Instant,
        igloo: &mut Igloo,
        site: &Site,
        repaint: impl Fn() + std::marker::Send + 'static,
    ) -> Polled {
        self.hear(site, now);
        self.keep_built(igloo);
        let mut polled = Polled::default();
        while let Ok((id, first, posted)) = self.rx.try_recv() {
            self.flying = None;
            self.answered(now, igloo, &id, first, posted, &mut polled);
        }
        let Some(pending) = igloo.get().village.pending.clone() else {
            (self.fresh, self.next, self.tries, self.shut_out) = (None, None, 0, false);
            return polled;
        };
        if self.flying.is_some() {
            return polled;
        }
        let first = self.fresh.as_ref() == Some(&pending.id);
        if first {
            // Asked first: a save that finishes between the two isn't a failed one.
            let settled = igloo.settled();
            if !igloo.on_disk() {
                if settled {
                    // The save failed: nothing is asked that could be forgotten.
                    igloo.update(|s| rules::settle(s, &pending.id, 0));
                    (self.fresh, self.note) = (
                        None,
                        Some((pending.act, pending.thing.clone(), Note::CantSave)),
                    );
                } else {
                    polled.wait = Some(Duration::from_millis(50));
                }
                return polled;
            }
            igloo.update(|s| s.village.pending.iter_mut().for_each(|p| p.asked = true));
            self.fresh = None;
        } else {
            let next = *self.next.get_or_insert(now + Duration::from_secs(AGAIN[0]));
            if now < next {
                polled.wait = Some(next - now);
                return polled;
            }
        }
        let ask = Ask {
            id: pending.id.clone(),
            act: pending.act,
            thing: pending.thing,
            shells: pending.held,
            ends_in: super::secs_to_midnight(),
            void: !first,
        };
        self.flying = Some((pending.id.clone(), first));
        let (post, tx) = (self.post.clone(), self.tx.clone());
        thread::spawn(move || {
            let posted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| post(&ask)))
                .unwrap_or(Posted::Unsure);
            let _ = tx.send((ask.id, first, posted));
            repaint();
        });
        polled
    }

    fn answered(
        &mut self,
        now: Instant,
        igloo: &mut Igloo,
        id: &str,
        first: bool,
        posted: Posted,
        polled: &mut Polled,
    ) {
        // Gone (a wipe of everything): a late answer changes nothing.
        let Some(pending) = igloo.get().village.pending.clone().filter(|p| p.id == id) else {
            return;
        };
        let ended = |note| Some((pending.act, pending.thing.clone(), note));
        let reply = match &posted {
            Posted::Answer(200, bytes) => serde_json::from_slice::<Reply>(bytes).ok(),
            _ => None,
        };
        if let Some(reply) = reply {
            igloo.update(|s| rules::settle(s, id, reply.taken));
            self.note = ended(match reply.word {
                _ if reply.taken > 0 && pending.act == Act::Use => Note::Done,
                _ if reply.taken > 0 && pending.act == Act::Share => Note::Shared,
                Word::Already if pending.act == Act::Share => Note::AllGiven,
                Word::Full if pending.act == Act::Share => Note::Stands,
                _ if pending.held <= reply.taken && reply.taken > 0 => Note::Chipped,
                _ if reply.taken > 0 => Note::Topped,
                Word::Void => Note::Back,
                Word::Already => Note::Already,
                Word::Full => Note::Full,
                Word::Ok | Word::No | Word::Unknown => Note::No,
            });
            (self.next, self.tries, self.shut_out) = (None, 0, false);
            (polled.settled, polled.news) = (true, reply.village);
            return;
        }
        let never_seen = matches!(posted, Posted::NotSent | Posted::Answer(400..=499 | 530, _));
        if first && never_seen {
            igloo.update(|s| rules::settle(s, id, 0));
            self.note = ended(Note::Off);
            return;
        }
        match posted {
            Posted::Answer(401 | 403, _) => self.shut_out = !first,
            Posted::Answer(..) => self.shut_out = false,
            Posted::NotSent | Posted::Unsure => {}
        }
        if first {
            log::info("village: no clear answer; asking what became of it");
            self.tries = 0;
        } else {
            self.tries += 1;
        }
        self.next = Some(now + Duration::from_secs(AGAIN[self.tries.min(AGAIN.len() - 1)]));
    }

    /// What the site says is built stays known here, also without it.
    fn keep_built(&self, igloo: &mut Igloo) {
        let Site::Open { news, .. } = &self.site else {
            return;
        };
        if news.built.iter().any(|p| !igloo.get().village.built(*p)) {
            igloo.update(|s| rules::add_built(&mut s.village, &news.built));
        }
        let village = &igloo.get().village;
        let missing = |done: &banada_core::village::Raised| {
            banada_core::village::goal(&done.goal).is_some_and(|g| {
                !village.raised.contains(&g) || (done.mine && !village.keepsakes.contains(&g))
            })
        };
        if news.raised.iter().any(missing) {
            igloo.update(|s| rules::add_raised(&mut s.village, &news.raised));
        }
    }

    fn hear(&mut self, site: &Site, now: Instant) {
        if self.site != *site {
            self.site = site.clone();
        }
        for o in self.site.out().filter(|o| o.thing == Once::Firework) {
            if !self.heard.contains_key(&o.id) {
                self.heard.insert(o.id.clone(), now);
            }
        }
    }

    /// The firework to draw on Home now. `may`: Home may be disturbed (it is
    /// on screen and Do Not Disturb is off). Each one plays once.
    pub fn burst(&mut self, may: bool) -> Option<Burst> {
        self.burst_at(Instant::now(), may)
    }

    fn burst_at(&mut self, now: Instant, may: bool) -> Option<Burst> {
        if !may {
            self.burst = None;
            return None;
        }
        let on = |(by, since): &(String, Instant)| {
            let since = now.saturating_duration_since(*since).as_secs_f32();
            (since < BURST_SECS).then(|| Burst {
                by: by.clone(),
                since,
            })
        };
        if let Some(burst) = self.burst.as_ref().and_then(on) {
            return Some(burst);
        }
        let next = self.site.out().find(|o| {
            o.thing == Once::Firework
                && !self.played.contains(&o.id)
                && self
                    .heard
                    .get(&o.id)
                    .is_some_and(|at| now.saturating_duration_since(*at) < FRESH)
        });
        let next = next.map(|o| (o.id.clone(), o.by.clone()));
        self.burst = next.map(|(id, by)| {
            self.played.insert(id);
            (by, now)
        });
        self.burst.as_ref().and_then(on)
    }
}

// ------------------------------------------------- Pictures and testing ---

/// The village a made-up lineup answers with (`Friends::fake_village`).
#[cfg(feature = "ui-testing")]
pub type FakeSite = Arc<std::sync::Mutex<Option<News>>>;

/// Put a use of `once` by `by` into a made-up village, as the site would.
#[cfg(feature = "ui-testing")]
pub fn fake_use(news: &mut News, once: Once, by: &str) {
    let left = if once == Once::Firework { 120 } else { 3600 };
    news.out.push(Out {
        id: format!("p{}", new_install_id()),
        thing: once,
        by: by.to_owned(),
        left,
    });
}

/// Put `shells` into a made-up pot under `name`, as the site would. Returns
/// what it took.
#[cfg(feature = "ui-testing")]
pub fn fake_chip(news: &mut News, project: Project, shells: u32, name: &str) -> u32 {
    let pot = news.pots.entry(project.word().to_owned()).or_default();
    let taken = shells.min(project.pot().saturating_sub(pot.put));
    pot.put += taken;
    if taken > 0 && !pot.names.iter().any(|n| n == name) {
        pot.names.push(name.to_owned());
    }
    if pot.put >= project.pot() && !news.built.contains(&project) {
        news.built.push(project);
    }
    taken
}

#[cfg(feature = "ui-testing")]
impl Village {
    /// What the made-up site says from now on. `me`: the player's lineup key.
    pub fn test_answer(&mut self, word: &str, me: String, site: FakeSite) {
        let word = word.to_owned();
        self.post = Arc::new(move |ask| {
            let mut site = site.lock().unwrap_or_else(|e| e.into_inner());
            let reply = |word, taken, village| {
                Posted::Answer(
                    200,
                    serde_json::to_vec(&Reply {
                        word,
                        taken,
                        village,
                    })
                    .unwrap_or_default(),
                )
            };
            match word.as_str() {
                "old" => Posted::Answer(404, Vec::new()),
                "off" => Posted::NotSent,
                "unsure" => Posted::Unsure,
                "already" => reply(Word::Already, 0, site.clone()),
                "no" => reply(Word::No, 0, site.clone()),
                "full" => reply(Word::Full, 0, site.clone()),
                _ if ask.void => reply(Word::Void, 0, site.clone()),
                _ if ask.act == Act::Chip => {
                    let taken = match (site.as_mut(), banada_core::village::project(&ask.thing)) {
                        (Some(news), Some(project)) => {
                            fake_chip(news, project, ask.shells.up_to_u32(), "You")
                        }
                        _ => 0,
                    };
                    reply(
                        if taken > 0 { Word::Ok } else { Word::Full },
                        taken,
                        site.clone(),
                    )
                }
                _ => {
                    if let (Some(news), Some(once)) =
                        (site.as_mut(), banada_core::village::once(&ask.thing))
                    {
                        fake_use(news, once, &me);
                        let left = news
                            .left
                            .entry(ask.thing.clone())
                            .or_insert_with(|| once.a_day());
                        *left = left.saturating_sub(1);
                    }
                    reply(Word::Ok, ask.shells.up_to_u32(), site.clone())
                }
            }
        });
        self.note = None;
    }
}

#[cfg(test)]
mod tests;
