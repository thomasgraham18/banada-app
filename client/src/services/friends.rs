//! The friends' lineup: while Banada runs, also in the tray, it sends its
//! buddy's card to the site about once a minute (`POST /buddies`) and gets back
//! the buddies of every approved friend, with who is here right now and what
//! their PC is busy with. The answer isn't signed: it is only ever shown.
//!
//! "Appear Offline" and a new status go out at once.
//!
//! Three things go along only if the player opted in (all off until then,
//! `share`): the PC's card (processor, graphics, memory, SSD or hard disk),
//! the newest pack installed or updated, and the song playing right now. A post
//! without them takes them off the site. Switching the first two on or off, and
//! a song stopping, go out at once; a new song goes like any change of the card.
//!
//! A player who is signed in also gets `me`: their account, and their buddy as
//! all their PCs together know it.
//!
//! The answer may also bring the owner's gifts (`games::gift`): the shell
//! puts them in and says so with `got`, and the next post tells the site,
//! which then stops sending them.
//!
//! Buddy visits come the same way (`games::visits`). Sending the player's
//! buddy over is a post of its own (`send_visit`): the site decides, and only
//! says ok, not again today, or not possible. A treat can go with it, and a
//! visitor can be waved at (`wave`); the news of both comes back with the
//! lineup (`backs`).
//!
//! With usage turned off in Settings no card goes out, and the player isn't
//! in anyone's lineup. The site is often off: a failure is only logged.

use std::{
    collections::HashMap,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    account::{parse_me, Me},
    buddy::{
        parse_gifts, parse_lineup, parse_lineup_keys, parse_taken, parse_wipe, CardPost, Friend,
        Gift, NightBest, Species, Wipe, MAX_GOT,
    },
    pc_card::{PackNews, PcCard},
    shells::Shells,
    song::Song,
    village::{parse_village, News},
    visit::{parse_backs, parse_reply, parse_visits, Ask, Back, Treat, Visit, Word},
};

use super::{
    account,
    cuts::{cut, Cut},
    log,
    settings::Settings,
    talk,
    village::Site,
};

const EVERY: Duration = Duration::from_secs(60);
/// After no answer (or a site that doesn't know lineups yet).
const AFTER_FAILURE: Duration = Duration::from_secs(5 * 60);
/// A changed card (a hat, a better score) goes out sooner, but not on every
/// letter of a new name.
const AFTER_CHANGE: Duration = Duration::from_secs(10);
/// How long someone counts as just come in.
const JUST_CAME: Duration = Duration::from_secs(2 * 60);
/// After a longer gap (the PC slept) nobody "just came in".
const GAP: Duration = Duration::from_secs(3 * 60);

/// "Not possible" and the like can be tried again after this long.
const TRY_AGAIN: Duration = Duration::from_secs(10 * 60);

/// How sending the buddy to a friend went.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sent {
    Sending,
    Ok,
    /// Been there today, or enough for one day.
    Already,
    /// The site says it can't be right now.
    No,
    /// The site is from before visits.
    Unsupported,
    /// Their Banada can't take treats yet.
    NoTreat,
    /// This week's treats are used up.
    Enough,
    /// No answer.
    Failed,
}

/// What the site answered.
#[derive(Default)]
struct Answer {
    friends: Vec<Friend>,
    /// Everyone's key, also of friends this version can't show.
    keys: Option<Vec<String>>,
    me: Option<Me>,
    gifts: Vec<Gift>,
    visits: Vec<Visit>,
    backs: Vec<Back>,
    /// The species other friends have claimed (one per person).
    taken: Vec<Species>,
    /// Signed in, but not let in yet.
    waiting: bool,
    /// The owner's newest buddy wipe.
    wipe: Option<Wipe>,
    /// The village block (`None`: a site from before the village).
    village: Option<News>,
    /// The player wears the crown of the hands of the day.
    crown: bool,
    /// The player holds Hold'em's Lucky Tusk.
    tusk: bool,
    night_crown: bool,
    /// Table talk and "while you were away".
    talk: talk::News,
    /// Which session it was for (`account::is_current`).
    turn: u64,
}

/// News about the player's own account, for the shell.
pub enum Mine {
    Known(Box<Me>),
    Waiting,
}

/// How a `/visit` went, and whether a treat went along.
type Visiting = Arc<dyn Fn(&Ask) -> (Sent, bool) + std::marker::Send + Sync>;

/// An answer to a `/visit` of ours.
enum Went {
    Visit(String, Sent, Option<Treat>),
    Wave(String, Sent),
}

/// The UTC day, as the site counts them.
fn today() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400)
}

fn post_visit(ask: &Ask) -> (Sent, bool) {
    let Ok(body) = serde_json::to_value(ask) else {
        return (Sent::Failed, false);
    };
    let Ok((server, turn)) = account::social_server() else {
        return (Sent::Failed, false);
    };
    match server.post_answer("/visit", &body) {
        Ok((status, answer)) => {
            account::heard(status, turn);
            read_visit(status, &answer)
        }
        Err(e) => {
            log::info(format!("visit: no answer: {e}"));
            (Sent::Failed, false)
        }
    }
}

fn read_visit(status: u16, answer: &[u8]) -> (Sent, bool) {
    let sent = match status {
        200 => match parse_reply(answer) {
            Some(reply) => {
                let sent = match reply.visit {
                    Word::Ok => Sent::Ok,
                    Word::Already => Sent::Already,
                    Word::No => Sent::No,
                    Word::NoTreat => Sent::NoTreat,
                    Word::Enough => Sent::Enough,
                };
                return (sent, reply.treat && sent == Sent::Ok);
            }
            None => Sent::No,
        },
        // A site from before visits.
        404 | 405 => Sent::Unsupported,
        401 | 403 => Sent::No,
        _ => Sent::Failed,
    };
    (sent, false)
}

/// The two tables a friend can be at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CardTable {
    Igloo21,
    Holdem,
}

impl CardTable {
    fn seats(self, friend: &Friend) -> bool {
        match self {
            CardTable::Igloo21 => friend.at_table,
            CardTable::Holdem => friend.at_holdem,
        }
    }
}

/// The player's own `"tusk": true` in the lineup's answer.
fn parse_tusk(answer: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(answer)
        .ok()
        .and_then(|a| a.get("tusk")?.as_bool())
        .unwrap_or(false)
}

/// The player's own `"night_crown": true` in the lineup's answer.
fn parse_night_crown(answer: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(answer)
        .ok()
        .and_then(|a| a.get("night_crown")?.as_bool())
        .unwrap_or(false)
}

/// The player's own `"crown": true` in the lineup's answer.
fn parse_crown(answer: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(answer)
        .ok()
        .and_then(|a| a.get("crown")?.as_bool())
        .unwrap_or(false)
}

/// The post with its purses as only how long they are: shells tick up all the
/// time, and that alone mustn't send the card sooner.
fn at_a_glance(post: &CardPost) -> CardPost {
    let long = |n: Shells| Shells::from(n.to_string().len() as u32);
    let mut post = post.clone();
    if let Some(purse) = &mut post.purse {
        purse.shells = long(purse.shells);
    }
    if let Some(standing) = &mut post.standing {
        standing.purse = long(standing.purse);
    }
    post
}

type Send = Arc<dyn Fn(&CardPost) -> Result<Answer, String> + std::marker::Send + Sync>;

/// Add what the player chose to share to a post with a card. `pc` is only
/// asked when its switch is on. News and the song are kept back while
/// appearing offline.
pub fn share(
    post: &mut CardPost,
    settings: &Settings,
    pc: impl FnOnce() -> Option<PcCard>,
    song: Option<Song>,
    now: u64,
) {
    if post.card.is_none() {
        return;
    }
    post.quiet_games = settings.skip_games_talk;
    if settings.share_pc_card && !cut(Cut::PcCard) {
        post.pc = pc();
    }
    if settings.share_song && !post.appear_offline {
        post.song = song.and_then(|s| s.cleaned());
    }
    if settings.share_pack_activity && !cut(Cut::PackActivity) && !post.appear_offline {
        // With its own time, which the site cuts back to now if this PC's clock
        // was ahead: cut back here, it would be new (and sent) every second.
        post.news = settings.pack_news.clone().and_then(|n| {
            Some(PackNews {
                t: n.t,
                ..n.cleaned(now)?
            })
        });
    }
}

pub struct Friends {
    send: Send,
    tx: Sender<Result<Answer, String>>,
    rx: Receiver<Result<Answer, String>>,
    asking: bool,
    asked: Option<Instant>,
    answered: Option<Instant>,
    failed: bool,
    sent: CardPost,
    list: Vec<Friend>,
    keys: Option<Vec<String>>,
    came: Option<(Friend, Instant)>,
    mine: Option<Mine>,
    /// The player's own crown, as the last answer had it.
    crown: bool,
    /// And whether the Lucky Tusk is theirs.
    tusk: bool,
    night_crown: bool,
    /// The owner's gifts from the last answer, for the shell.
    gifts: Vec<Gift>,
    /// Gift ids put in, for the next post.
    got: Vec<String>,
    /// What the site last said other friends hold; empty until it did.
    taken: Vec<Species>,
    /// The wipe from the last answer, for the shell.
    wipe: Option<Wipe>,
    /// The doorbell rang for a gift while a post was out: post again after.
    again: bool,
    /// Buddy visits from the last answer, for the shell.
    visits: Vec<Visit>,
    /// News of the player's own outings, for the shell.
    backs: Vec<Back>,
    /// Since when the player's own buddy is Starborn, if the site said so.
    night: Option<u64>,
    /// The player's own Polar Pulse rides as the site has them, all their
    /// PCs together.
    rides: Vec<NightBest>,
    /// Who just sat down at Igloo 21's friends' table, for the shell.
    sat: Vec<(Friend, CardTable)>,
    /// The one limit on "a friend opened a table", for every game.
    pub tables: talk::TableLimit,
    /// The table talk of the last answer.
    talk: talk::News,
    /// The player's own trophies, as the last answer had them.
    holds: Vec<String>,
    visiting: Visiting,
    went_tx: Sender<Went>,
    went_rx: Receiver<Went>,
    /// Per friend: how sending went, when, and on which day.
    outings: HashMap<String, (Sent, Instant, u64)>,
    /// Friends the buddy just reached, and the treat that went along, for
    /// the shell.
    reached: Vec<(String, Option<Treat>)>,
    /// Per visit: how waving at it went, and when.
    waves: HashMap<String, (Sent, Instant)>,
    /// Visits whose wave the site just took, for the shell.
    waved: Vec<String>,
    /// The village as the site last had it.
    site: Site,
    /// The village a made-up lineup answers with.
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    fake: Arc<std::sync::Mutex<Option<News>>>,
}

impl Default for Friends {
    fn default() -> Self {
        Self::with(Arc::new(|post| {
            let body = serde_json::to_value(post).map_err(|e| e.to_string())?;
            let (server, turn) = account::social_server().map_err(|e| e.to_string())?;
            let (status, answer) = server
                .post_answer("/buddies", &body)
                .map_err(|e| e.to_string())?;
            account::heard(status, turn);
            match status {
                200 => {
                    let friends = parse_lineup(&answer)
                        .ok_or_else(|| "the answer isn't a lineup".to_owned())?;
                    Ok(Answer {
                        friends,
                        keys: parse_lineup_keys(&answer),
                        me: parse_me(&answer),
                        gifts: parse_gifts(&answer),
                        visits: parse_visits(&answer),
                        backs: parse_backs(&answer),
                        taken: parse_taken(&answer),
                        wipe: parse_wipe(&answer),
                        crown: parse_crown(&answer),
                        tusk: parse_tusk(&answer),
                        night_crown: parse_night_crown(&answer),
                        village: parse_village(&answer),
                        talk: talk::News::parse(&answer),
                        waiting: false,
                        turn,
                    })
                }
                403 => Ok(Answer {
                    waiting: true,
                    turn,
                    ..Answer::default()
                }),
                _ => Err(format!("the site answered {status}")),
            }
        }))
    }
}

/// The crown the owner gave a pretend friend: see `Chosen::crown`.
fn pretend_crown() -> u8 {
    crate::services::pretend::get()
        .and_then(|p| p.chosen)
        .map_or(0, |c| c.crown)
}

impl Friends {
    fn with(send: Send) -> Self {
        let (tx, rx) = mpsc::channel();
        let (went_tx, went_rx) = mpsc::channel();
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
            keys: None,
            came: None,
            mine: None,
            crown: false,
            tusk: false,
            night_crown: false,
            gifts: Vec::new(),
            got: Vec::new(),
            taken: Vec::new(),
            wipe: None,
            again: false,
            visits: Vec::new(),
            backs: Vec::new(),
            waves: HashMap::new(),
            waved: Vec::new(),
            night: None,
            rides: Vec::new(),
            sat: Vec::new(),
            tables: Default::default(),
            talk: Default::default(),
            holds: Vec::new(),
            visiting: Arc::new(post_visit),
            went_tx,
            went_rx,
            outings: HashMap::new(),
            reached: Vec::new(),
            site: Site::Unknown,
            #[cfg(any(debug_assertions, feature = "ui-testing"))]
            fake: Arc::new(std::sync::Mutex::new(Some(News::default()))),
        }
    }

    /// What is known of the village.
    pub fn site(&self) -> &Site {
        &self.site
    }

    /// A newer village than the last lineup's (the answer to a use).
    pub fn heard_village(&mut self, news: News) {
        self.site = Site::of(Some(news));
    }

    /// Since when the own buddy is Starborn, as the last answer had it. Read
    /// it before the gifts of the same answer, which may switch it off.
    pub fn rides(&self) -> &[NightBest] {
        &self.rides
    }

    pub fn night(&mut self) -> Option<u64> {
        self.night.take()
    }

    /// Buddy visits that just came. Put them in, then call `got`.
    pub fn visits(&mut self) -> Vec<Visit> {
        std::mem::take(&mut self.visits)
    }

    /// News of the player's own outings that just came. Say it, then call
    /// `got`.
    pub fn backs(&mut self) -> Vec<Back> {
        std::mem::take(&mut self.backs)
    }

    /// Send the player's buddy to the friend with this lineup key, with a
    /// treat if given.
    pub fn send_visit(
        &mut self,
        key: &str,
        treat: Option<Treat>,
        repaint: impl Fn() + std::marker::Send + 'static,
    ) {
        if matches!(
            self.outing(key),
            Some(Sent::Sending | Sent::Ok | Sent::Already)
        ) {
            return;
        }
        self.outings
            .insert(key.to_owned(), (Sent::Sending, Instant::now(), today()));
        let ask = Ask {
            to: key.to_owned(),
            treat,
            ..Ask::default()
        };
        self.ask_visit(
            ask,
            move |ask, sent, carried| {
                Went::Visit(ask.to.clone(), sent, ask.treat.filter(|_| carried))
            },
            repaint,
        );
    }

    /// Wave back at the visitor of this visit.
    pub fn wave(&mut self, visit: &str, repaint: impl Fn() + std::marker::Send + 'static) {
        if matches!(self.waving(visit), Some(Sent::Sending | Sent::Ok)) {
            return;
        }
        self.waves
            .insert(visit.to_owned(), (Sent::Sending, Instant::now()));
        let ask = Ask {
            wave: visit.to_owned(),
            ..Ask::default()
        };
        self.ask_visit(
            ask,
            |ask, sent, _| Went::Wave(ask.wave.clone(), sent),
            repaint,
        );
    }

    fn ask_visit(
        &self,
        ask: Ask,
        went: impl FnOnce(&Ask, Sent, bool) -> Went + std::marker::Send + 'static,
        repaint: impl Fn() + std::marker::Send + 'static,
    ) {
        let (visiting, tx) = (self.visiting.clone(), self.went_tx.clone());
        thread::spawn(move || {
            let (sent, carried) =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| visiting(&ask)))
                    .unwrap_or((Sent::Failed, false));
            let _ = tx.send(went(&ask, sent, carried));
            repaint();
        });
    }

    /// How the wave at this visit stands; `None`: it can be tried.
    pub fn waving(&self, visit: &str) -> Option<Sent> {
        let (sent, at) = *self.waves.get(visit)?;
        (matches!(sent, Sent::Sending | Sent::Ok) || at.elapsed() < TRY_AGAIN).then_some(sent)
    }

    /// Visits waved at since the last call.
    pub fn waved(&mut self) -> Vec<String> {
        self.collect_outings();
        std::mem::take(&mut self.waved)
    }

    /// How sending to this friend stands; `None`: it can be tried.
    pub fn outing(&self, key: &str) -> Option<Sent> {
        let (sent, at, day) = *self.outings.get(key)?;
        let holds = match sent {
            Sent::Sending => true,
            Sent::Ok | Sent::Already => day == today(),
            Sent::No | Sent::Unsupported | Sent::Failed | Sent::NoTreat | Sent::Enough => {
                at.elapsed() < TRY_AGAIN
            }
        };
        holds.then_some(sent)
    }

    /// Friends the player's buddy reached since the last call.
    pub fn reached(&mut self) -> Vec<(String, Option<Treat>)> {
        self.collect_outings();
        std::mem::take(&mut self.reached)
    }

    fn collect_outings(&mut self) {
        while let Ok(went) = self.went_rx.try_recv() {
            match went {
                Went::Visit(key, sent, treat) => {
                    if sent == Sent::Ok {
                        self.reached.push((key.clone(), treat));
                    }
                    self.outings.insert(key, (sent, Instant::now(), today()));
                }
                Went::Wave(visit, sent) => {
                    if sent == Sent::Ok {
                        self.waved.push(visit.clone());
                    }
                    self.waves.insert(visit, (sent, Instant::now()));
                }
            }
        }
    }

    /// The doorbell rang for a gift: post now, not at the next minute.
    pub fn ask_now(&mut self) {
        if self.asking {
            self.again = true;
        } else {
            self.asked = None;
        }
    }

    /// The owner's newest buddy wipe, as the last answer had it.
    pub fn wipe(&mut self) -> Option<Wipe> {
        self.wipe.take()
    }

    /// The owner's gifts that just came. Put them in, then call `got`.
    pub fn gifts(&mut self) -> Vec<Gift> {
        std::mem::take(&mut self.gifts)
    }

    /// These gifts are in the igloo (or were already): tell the site.
    pub fn got(&mut self, ids: impl IntoIterator<Item = String>) {
        for id in ids {
            if !self.got.contains(&id) && self.got.len() < MAX_GOT {
                self.got.push(id);
            }
        }
    }

    /// Does the player wear the crown of the hands of the day?
    pub fn crown(&self) -> bool {
        self.crown || pretend_crown() == 1
    }

    /// Is the Lucky Tusk the player's?
    /// Does the player wear Game Night's crown?
    pub fn night_crown(&self) -> bool {
        self.night_crown || pretend_crown() == 2
    }

    pub fn tusk(&self) -> bool {
        self.tusk
    }

    /// Does this friend? (By lineup key; empty is the player.)
    pub fn crowned(&self, key: &str) -> bool {
        if key.is_empty() {
            self.crown() || self.night_crown()
        } else {
            self.list
                .iter()
                .any(|f| f.key == key && (f.crown || f.night_crown))
        }
    }

    /// The species other friends hold, as of the last answer: a new buddy
    /// rolls among the rest. Empty if the site hasn't said (then it is a
    /// plain roll; the site's own count still shows on the owner's page).
    pub fn taken(&self) -> &[Species] {
        &self.taken
    }

    /// The same, but `None` while the site hasn't answered: a reroll must not
    /// guess which animals are free.
    pub fn taken_if_heard(&self) -> Option<&[Species]> {
        self.answered.map(|_| self.taken.as_slice())
    }

    /// Thaw & Order and "while you were away", as the last answer had them.
    pub fn talk(&self) -> &talk::News {
        &self.talk
    }

    /// The player's own trophies.
    pub fn holds(&self) -> &[String] {
        &self.holds
    }

    /// Everyone but the player.
    pub fn others(&self) -> &[Friend] {
        &self.list
    }

    /// The keys of everyone in the lineup, also of a friend this version can't
    /// show, only if the site's last word was an answer with a lineup: who is
    /// missing from it is really gone.
    pub fn lineup(&self) -> Option<&[String]> {
        self.answered.and(self.keys.as_deref())
    }

    /// What the last answer said about the player themself.
    pub fn mine(&mut self) -> Option<Mine> {
        self.mine.take()
    }

    /// Somebody else is signed in now, or nobody: ask afresh.
    pub fn forget(&mut self) {
        let visiting = self.visiting.clone();
        *self = Friends::with(self.send.clone());
        self.visiting = visiting;
    }

    /// When somebody last went from away to here.
    pub fn came_at(&self) -> Option<Instant> {
        self.came.as_ref().map(|(_, at)| *at)
    }

    /// Who opened Banada a moment ago.
    pub fn just_came(&self) -> Option<&Friend> {
        self.came
            .as_ref()
            .filter(|(_, at)| at.elapsed() < JUST_CAME)
            .map(|(f, _)| f)
    }

    /// Who sat down at a card table since the last look: not who was there
    /// already when Banada started. Ask `tables` before telling of it.
    pub fn sat_down(&mut self) -> Vec<(Friend, CardTable)> {
        std::mem::take(&mut self.sat)
    }

    /// Every frame, also in the tray. `me` is the player's
    /// key in the lineup. Returns how long until there is something to do.
    pub fn poll(
        &mut self,
        me: &str,
        mut post: CardPost,
        repaint: impl Fn() + std::marker::Send + 'static,
    ) -> Duration {
        while let Ok(answer) = self.rx.try_recv() {
            self.asking = false;
            self.take(me, answer);
            if std::mem::take(&mut self.again) {
                self.asked = None;
            }
        }
        post.got = self.got.clone();
        // Friends shouldn't read "Playing" a minute after the game closed, and
        // hiding (or no longer sharing) must not wait. Also after a failure:
        // each change tries once.
        let urgent = (post.appear_offline, post.status, &post.pc, &post.news) != (self.sent.appear_offline, self.sent.status, &self.sent.pc, &self.sent.news)
            // A song that stopped, or was switched off, must not linger.
            || (post.song.is_none() && self.sent.song.is_some())
            // Sharing or stopping a Jam was a press: friends hear at once.
            || post.jam != self.sent.jam;
        let wait = if urgent {
            Duration::ZERO
        } else if self.failed {
            AFTER_FAILURE
        } else if at_a_glance(&post) != at_a_glance(&self.sent) {
            AFTER_CHANGE
        } else {
            EVERY
        };
        let left = self
            .asked
            .map_or(Duration::ZERO, |at| wait.saturating_sub(at.elapsed()));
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

    fn take(&mut self, me: &str, answer: Result<Answer, String>) {
        let mut mine = me.to_owned();
        let is_current;
        let mut list = match answer {
            Ok(answer) => {
                // An answer for an earlier session says nothing about this one.
                is_current = account::is_current(answer.turn);
                if let Some(me) = answer.me {
                    mine = me.key.clone();
                    self.mine = is_current.then(|| Mine::Known(Box::new(me)));
                } else if answer.waiting && is_current {
                    self.mine = Some(Mine::Waiting);
                }
                if !answer.waiting {
                    // The site has read the `got` that went with this post.
                    self.got.retain(|id| !self.sent.got.contains(id));
                    self.gifts = answer.gifts;
                    self.wipe = answer.wipe;
                    self.visits = answer.visits;
                    self.backs = answer.backs;
                    self.taken = answer.taken;
                }
                if answer.waiting {
                    // Nobody to show, and no hurry to ask again.
                    self.failed = true;
                    self.list.clear();
                    (self.talk, self.holds) = Default::default();
                    (self.crown, self.tusk, self.night_crown) = (false, false, false);
                    self.answered = None;
                    self.site = Site::Unknown;
                    return;
                }
                self.site = Site::of(answer.village);
                self.talk = if is_current {
                    answer.talk
                } else {
                    Default::default()
                };
                self.keys = answer.keys;
                self.crown = is_current && answer.crown;
                self.tusk = is_current && answer.tusk;
                self.night_crown = is_current && answer.night_crown;
                answer.friends
            }
            Err(why) => {
                if !self.failed {
                    log::info(format!(
                        "friends' buddies: no answer (the server may be off): {why}"
                    ));
                }
                self.failed = true;
                // Nobody can tell who is here now.
                self.list
                    .iter_mut()
                    .for_each(|f| (f.here, f.status) = (false, None));
                self.answered = None;
                self.site = Site::Off;
                return;
            }
        };
        self.failed = false;
        if is_current {
            let own = list.iter().find(|f| f.key == mine);
            self.night = own.and_then(|f| f.card.night);
            self.rides = own.map(|f| f.card.pulse.clone()).unwrap_or_default();
            self.holds = own.map(|f| f.holds.clone()).unwrap_or_default();
        }
        list.retain(|f| f.key != mine);
        // Those here first, each group by name, so nobody jumps around.
        list.sort_by_cached_key(|f| (!f.here, f.owner.to_lowercase(), f.key.clone()));
        if self.answered.is_some_and(|at| at.elapsed() < GAP) {
            let was_here = |key: &str| self.list.iter().any(|f| f.key == key && f.here);
            if let Some(new) = list.iter().find(|f| f.here && !was_here(&f.key)) {
                self.came = Some((new.clone(), Instant::now()));
            }
            for table in [CardTable::Igloo21, CardTable::Holdem] {
                let sat = |key: &str| self.list.iter().any(|f| f.key == key && table.seats(f));
                for new in list
                    .iter()
                    .filter(|f| f.here && table.seats(f) && !sat(&f.key))
                {
                    self.sat.push((new.clone(), table));
                }
            }
        }
        if self.answered.is_none() {
            log::info("friends' buddies: connected");
        }
        self.answered = Some(Instant::now());
        self.list = list;
    }

    /// Debug builds: `friends` in `BANADA_BUDDY_PREVIEW` shows the board's
    /// friends (`trio`: three of them, all here; `solo` and `duo`: one or
    /// two, here), and `friend` that one just came in. Nothing is sent then.
    #[cfg(debug_assertions)]
    pub fn preview_from_env(&mut self) {
        let words = std::env::var("BANADA_BUDDY_PREVIEW").unwrap_or_default();
        let has = |word: &str| words.split_whitespace().any(|w| w == word);
        // Brick by Brick's pictures have friends in them.
        // The village only shows with friends.
        let village = words
            .split_whitespace()
            .any(crate::games::village::preview_word);
        if !village
            && ![
                "friends",
                "trio",
                "duo",
                "solo",
                "friend",
                "bricks",
                "bricks-away",
                "thaw",
                "globes",
            ]
            .into_iter()
            .any(has)
        {
            return;
        }
        self.make_up(match () {
            _ if has("solo") => 1,
            _ if has("duo") => 2,
            _ if has("trio") => 3,
            _ => 5,
        });
        // A goal half raised, as a site would say it.
        if has("goal") {
            let goal = banada_core::village::GoalNews {
                goal: "lighthouse".into(),
                given: 12,
                needed: 30,
                names: vec!["Sam".into(), "Jo".into(), "Josh".into()],
                mine: 2,
            };
            let news = News {
                goal: Some(goal),
                ..News::default()
            };
            *self.fake.lock().unwrap_or_else(|e| e.into_inner()) = Some(news.clone());
            self.site = Site::of(Some(news));
        }
        if has("friend") {
            self.came = Some((self.list[0].clone(), Instant::now()));
        }
    }

    /// A made-up lineup of `count`, the board's friends first (and again,
    /// numbered, past five). Nothing is sent from then on.
    // The feature too, so that a release build with it stops at its own message alone.
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn make_up(&mut self, count: usize) {
        use banada_core::{
            buddy::{Buddy, Card, Doing, Glow, Species, Temper},
            pc_card::{Storage, Verb},
        };
        let friend = |owner: &str,
                      name: &str,
                      species,
                      glow,
                      accent,
                      days,
                      hat: Option<&str>,
                      best,
                      status: Option<Doing>| Friend {
            key: name.into(),
            owner: owner.into(),
            card: Card {
                name: name.into(),
                buddy: Buddy {
                    species,
                    glow,
                    accent,
                    temper: Temper::Nosy,
                    aura: Some(banada_core::aura::Aura::of(name)),
                },
                days,
                hat: hat.map(str::to_owned),
                best,
                extra: 0,
                feats: vec![],
                grown: None,
                night: None,
                worn: None,
                pulse: vec![],
            },
            here: status.is_some() || owner == "Kim",
            treats: true,
            status,
            pc: None,
            news: None,
            crown: false,
            at_table: false,
            at_holdem: false,
            tusk: false,
            holds: vec![],
            at: None,
            night_crown: false,
            standing: None,
            song: None,
            jam: None,
            spot: Vec::new(),
        };
        let mut list = [
            friend(
                "Sam",
                "Pixel",
                Species::Fox,
                Glow::Violet,
                Glow::Amber,
                104,
                Some("toque"),
                1980,
                Some(Doing::Updating),
            ),
            friend(
                "Alex",
                "Bolt",
                Species::Hare,
                Glow::Amber,
                Glow::Cyan,
                31,
                None,
                0,
                Some(Doing::GettingHelp),
            ),
            friend(
                "Jo",
                "Moose",
                Species::Bear,
                Glow::Cyan,
                Glow::Amber,
                260,
                None,
                866,
                Some(Doing::Playing),
            ),
            friend(
                "Kim",
                "Comet",
                Species::Owl,
                Glow::Violet,
                Glow::Mint,
                12,
                None,
                0,
                None,
            ),
            friend(
                "",
                "Waffle",
                Species::Seal,
                Glow::Mint,
                Glow::Violet,
                2,
                None,
                240,
                None,
            ),
        ];
        // How far some of them got on Polar Pulse.
        let ride = |aurora, percent, pearls| NightBest {
            aurora,
            percent,
            pearls,
        };
        list[0].card.pulse = vec![ride(true, 100, 3), ride(false, 100, 1), ride(false, 62, 0)];
        list[2].card.pulse = vec![ride(false, 100, 2), ride(false, 47, 0)];
        list[4].card.pulse = vec![ride(false, 81, 0)];
        // Sam has things to show; Jo a few.
        let words = |list: &[&str]| list.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        list[0].card.feats = words(&[
            "unpacked",
            "full_igloo",
            "ice_legs",
            "night_watch",
            "parcel_service",
            "handy",
            "marathon",
            "gone_fishing",
            "regular",
            "furniture",
            "wardrobe",
            "open_door",
            "dealt_in",
            "card_shark",
        ]);
        list[0].holds = words(&["chess", "night_crown", "chess_gold", "fleet_silver"]);
        list[2].card.feats = words(&["unpacked", "ice_legs", "weather_report"]);
        // Kim's Banada is from before standings.
        let standing = |level, prestige, master, shells: u64, things| {
            Some(banada_core::buddy::Standing {
                level,
                prestige,
                master,
                purse: Shells::from(shells),
                things,
                envelope: None,
                ..Default::default()
            })
        };
        list[0].standing = standing(23, 4, 0, 70_200_000_000, 31);
        list[1].standing = standing(7, 0, 0, 12_800, 6);
        list[2].standing = standing(1, 10, 187, 903_000_000_000_000, 31);
        list[4].standing = standing(50, 7, 0, 640, 2);
        // Jo, a Master, has opened an envelope.
        if let Some(jo) = &mut list[2].standing {
            jo.envelope = Some(banada_core::ranks::Envelope::Maple);
        }
        // Sam shares both, Jo only the PC.
        let pc = |processor: &str, graphics: &str, memory_gb, storage| {
            Some(PcCard {
                processor: processor.into(),
                graphics: graphics.into(),
                memory_gb,
                storage,
            })
        };
        list[0].pc = pc(
            "AMD Ryzen 7 7800X3D 8-Core Processor",
            "NVIDIA GeForce RTX 4070",
            32,
            Storage::Ssd,
        );
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        list[0].news = Some(PackNews {
            pack: "Banada SMP".into(),
            version: "2.0.3".into(),
            verb: Verb::Updated,
            t: now,
        });
        list[2].song = Some(Song {
            title: "One Dance".into(),
            artist: "Drake".into(),
        });
        // What is at their spots; Waffle is away, with something on its igloo.
        for (i, spot) in [
            ["chimney", "spruce"].as_slice(),
            &[],
            &["fishrack"],
            &["stones", "vane"],
            &["flag", "window"],
        ]
        .into_iter()
        .enumerate()
        {
            list[i].spot = spot.iter().map(|w| (*w).to_owned()).collect();
        }
        list[2].pc = pc(
            "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
            "Intel(R) UHD Graphics",
            8,
            Storage::HardDisk,
        );
        let list: Vec<Friend> = (0..count)
            .map(|i| {
                let mut f = list[i % list.len()].clone();
                if i >= list.len() {
                    f.key = format!("{}{i}", f.key);
                    f.card.name = format!("{} {}", f.card.name, i / list.len() + 1);
                }
                f
            })
            .collect();
        let shown = list.clone();
        let fake = self.fake.clone();
        let village = move || fake.lock().unwrap_or_else(|e| e.into_inner()).clone();
        self.site = Site::of(village());
        self.send = Arc::new(move |_| {
            Ok(Answer {
                friends: shown.clone(),
                village: village(),
                ..Answer::default()
            })
        });
        self.came = None;
        self.list = list;
    }

    /// The first two friends of a made-up lineup sit at Igloo 21, or nobody.
    #[cfg(feature = "ui-testing")]
    pub fn test_at_table(&mut self, on: bool) {
        for (i, friend) in self.list.iter_mut().enumerate().take(2) {
            (friend.at_table, friend.here) = (on, friend.here || on && i < 2);
        }
        let shown = self.list.clone();
        self.send = Arc::new(move |_| {
            Ok(Answer {
                friends: shown.clone(),
                ..Answer::default()
            })
        });
    }

    /// The first friend of a made-up lineup sits at Hold'em with the second,
    /// and holds the Lucky Tusk; or nobody does.
    #[cfg(feature = "ui-testing")]
    pub fn test_at_holdem(&mut self, on: bool) {
        for (i, friend) in self.list.iter_mut().enumerate().take(2) {
            (friend.at_holdem, friend.tusk, friend.here) = (on, on && i == 0, friend.here || on);
        }
        let shown = self.list.clone();
        self.send = Arc::new(move |_| {
            Ok(Answer {
                friends: shown.clone(),
                ..Answer::default()
            })
        });
    }

    /// The player and the first friend of a made-up lineup wear the crown,
    /// or nobody does.
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn test_crown(&mut self, on: bool) {
        if let Some(first) = self.list.first_mut() {
            first.crown = on;
        }
        self.crown = on;
        let shown = self.list.clone();
        self.send = Arc::new(move |_| {
            Ok(Answer {
                friends: shown.clone(),
                crown: on,
                turn: u64::MAX,
                ..Answer::default()
            })
        });
    }

    /// As if the lineup's answer brought this visit: the shell puts it in the
    /// way it does a real one.
    #[cfg(feature = "ui-testing")]
    pub fn test_visit(&mut self, visit: Visit) {
        self.visits.push(visit);
    }

    /// The made-up lineup's village, to change what its answers hold. Call
    /// `village_changed` after.
    #[cfg(feature = "ui-testing")]
    pub fn fake_village(&self) -> super::village::FakeSite {
        self.fake.clone()
    }

    #[cfg(feature = "ui-testing")]
    pub fn village_changed(&mut self) {
        self.site = Site::of(self.fake.lock().unwrap_or_else(|e| e.into_inner()).clone());
        self.ask_now();
    }

    /// A made-up lineup's table talk and trophies (the player's, then each
    /// friend's in order).
    #[cfg(feature = "ui-testing")]
    pub fn test_talk(
        &mut self,
        me: &str,
        talk: talk::News,
        own: Vec<String>,
        theirs: Vec<Vec<String>>,
    ) {
        for (friend, holds) in self.list.iter_mut().zip(theirs) {
            friend.tusk = holds.iter().any(|w| w == "tusk");
            friend.holds = holds;
        }
        if let Some(first) = self.list.first_mut() {
            (first.at, first.here) = (Some("chess".into()), true);
        }
        let mut shown = self.list.clone();
        // The player's own place, which is where their trophies come from.
        if let Some(first) = self.list.first() {
            shown.push(Friend {
                key: me.to_owned(),
                holds: own.clone(),
                ..first.clone()
            });
        }
        (self.talk, self.holds) = (talk.clone(), own);
        self.send = Arc::new(move |_| {
            Ok(Answer {
                friends: shown.clone(),
                talk: talk.clone(),
                turn: u64::MAX,
                ..Answer::default()
            })
        });
    }

    /// The first friend hosts a Spotify Jam, or none does.
    #[cfg(feature = "ui-testing")]
    pub fn test_jam(&mut self, link: Option<banada_core::jam::JamLink>) -> Result<(), String> {
        let friend = self
            .list
            .first_mut()
            .ok_or("Nobody to host. Make some first: friends <n>.")?;
        (friend.here, friend.jam) = (true, link);
        Ok(())
    }

    /// As if the lineup's answer brought this news of an outing.
    #[cfg(feature = "ui-testing")]
    pub fn test_back(&mut self, back: Back) {
        self.backs.push(back);
    }

    /// What the site says from now on when the buddy is sent over.
    #[cfg(feature = "ui-testing")]
    pub fn test_answer(&mut self, sent: Sent) {
        self.visiting = Arc::new(move |ask| (sent, sent == Sent::Ok && ask.treat.is_some()));
        self.outings.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::{Buddy, Card, Doing};

    fn list(friends: Vec<Friend>) -> Result<Answer, String> {
        Ok(Answer {
            friends,
            turn: u64::MAX,
            ..Answer::default()
        })
    }

    fn friend(name: &str, here: bool) -> Friend {
        let card = Card {
            name: name.into(),
            buddy: Buddy::of(name),
            days: 1,
            hat: None,
            best: 0,
            extra: 0,
            feats: vec![],
            grown: None,
            night: None,
            worn: None,
            pulse: vec![],
        };
        Friend {
            key: name.into(),
            owner: name.into(),
            card,
            here,
            treats: false,
            status: None,
            pc: None,
            news: None,
            song: None,
            jam: None,
            crown: false,
            spot: vec![],
            at_table: false,
            at_holdem: false,
            tusk: false,
            night_crown: false,
            standing: None,
            holds: vec![],
            at: None,
        }
    }

    #[test]
    fn someone_coming_in_is_noticed_once_and_never_oneself() {
        let mut friends = Friends::with(Arc::new(|_| Err("not used".into())));
        let came = |f: &Friends| f.just_came().map(|f| f.owner.clone());
        // Those already here when Banada opens didn't just come in.
        friends.take(
            "Me",
            list(vec![
                friend("Me", true),
                friend("Sam", true),
                friend("Jo", false),
            ]),
        );
        assert_eq!(friends.others().len(), 2);
        assert_eq!(came(&friends), None);
        friends.take(
            "Me",
            list(vec![
                friend("Me", true),
                friend("Sam", true),
                friend("Jo", true),
            ]),
        );
        assert_eq!(came(&friends).as_deref(), Some("Jo"));
        // The server went off and came back: nobody "came in" by that.
        friends.came = None;
        friends.take("Me", Err("off".into()));
        assert!(friends.others().iter().all(|f| !f.here));
        friends.take("Me", list(vec![friend("Sam", true), friend("Jo", true)]));
        assert_eq!(came(&friends), None);
    }

    #[test]
    fn the_own_place_in_the_lineup_says_whether_its_starborn() {
        let mut friends = Friends::with(Arc::new(|_| Err("not used".into())));
        let turn = (0..).find(|t| account::is_current(*t)).unwrap_or_default();
        let answer = |night| {
            let mut me = friend("Me", true);
            me.card.night = night;
            let mut sam = friend("Sam", true);
            sam.card.night = Some(7);
            Ok(Answer {
                friends: vec![me, sam],
                turn,
                ..Answer::default()
            })
        };
        friends.take("Me", answer(None));
        assert_eq!(friends.night(), None, "a friend's is not the player's");
        friends.take("Me", answer(Some(5)));
        assert_eq!((friends.night(), friends.night()), (Some(5), None));
        assert_eq!(friends.others()[0].card.night, Some(7));
    }

    #[test]
    fn sitting_down_at_the_table_is_told_once() {
        let mut friends = Friends::with(Arc::new(|_| Err("not used".into())));
        let at = |name: &str, here, at_table| Friend {
            at_table,
            ..friend(name, here)
        };
        let told = |f: &mut Friends| {
            f.sat_down()
                .into_iter()
                .map(|(f, _)| f.owner)
                .collect::<Vec<_>>()
        };
        friends.take(
            "Me",
            list(vec![at("Sam", true, true), at("Jo", true, false)]),
        );
        assert!(
            told(&mut friends).is_empty(),
            "sat there before Banada looked"
        );
        friends.take(
            "Me",
            list(vec![
                at("Me", true, true),
                at("Sam", true, true),
                at("Jo", true, true),
                at("Kim", false, true),
            ]),
        );
        assert_eq!(
            told(&mut friends),
            ["Jo"],
            "not the player, nor someone who isn't here"
        );
        assert!(told(&mut friends).is_empty());
        // Up and down again is told again; how often is `tables`' business.
        friends.take("Me", list(vec![at("Jo", true, false)]));
        friends.take("Me", list(vec![at("Jo", true, true)]));
        assert_eq!(told(&mut friends), ["Jo"]);
        // After the site was off nobody knows who is new.
        friends.take("Me", Err("off".into()));
        friends.take("Me", list(vec![at("Lee", true, true)]));
        assert!(told(&mut friends).is_empty());
        // Hold'em's table tells too.
        let holds = |name: &str| Friend {
            at_holdem: true,
            ..friend(name, true)
        };
        friends.take("Me", list(vec![at("Ann", true, false), friend("Bo", true)]));
        friends.take("Me", list(vec![at("Ann", true, true), holds("Bo")]));
        assert_eq!(
            friends
                .sat_down()
                .into_iter()
                .map(|(f, t)| (f.owner, t))
                .collect::<Vec<_>>(),
            [
                ("Ann".to_owned(), CardTable::Igloo21),
                ("Bo".to_owned(), CardTable::Holdem)
            ]
        );
    }

    #[test]
    fn sending_the_buddy_over_says_how_it_went() {
        for (status, body, sent) in [
            (200, r#"{"visit":"ok"}"#, Sent::Ok),
            (200, r#"{"visit":"already"}"#, Sent::Already),
            (200, r#"{"visit":"no"}"#, Sent::No),
            (200, r#"{"visit":"something newer"}"#, Sent::No),
            (404, "not found\n", Sent::Unsupported),
            (403, "", Sent::No),
            (429, "", Sent::Failed),
        ] {
            assert_eq!(
                read_visit(status, body.as_bytes()),
                (sent, false),
                "{status} {body}"
            );
        }
        assert_eq!(
            read_visit(200, br#"{"visit":"ok","treat":true}"#),
            (Sent::Ok, true)
        );
        assert_eq!(
            read_visit(200, br#"{"visit":"enough"}"#),
            (Sent::Enough, false)
        );
        assert_eq!(
            read_visit(200, br#"{"visit":"no_treat"}"#),
            (Sent::NoTreat, false)
        );
        let mut friends = Friends::with(Arc::new(|_| Err("not used".into())));
        friends.visiting = Arc::new(|ask| {
            (
                if ask.to == "sam" || !ask.wave.is_empty() {
                    Sent::Ok
                } else {
                    Sent::Unsupported
                },
                ask.to == "sam" && ask.treat.is_some(),
            )
        });
        let (tx, rx) = mpsc::channel();
        for key in ["sam", "jo"] {
            let tx = tx.clone();
            friends.send_visit(key, Some(Treat::Salmon), move || {
                let _ = tx.send(());
            });
            assert_eq!(friends.outing(key), Some(Sent::Sending));
            rx.recv_timeout(Duration::from_secs(10)).unwrap();
        }
        assert_eq!(friends.reached(), [("sam".to_owned(), Some(Treat::Salmon))]);
        assert!(friends.reached().is_empty());
        assert_eq!(
            (
                friends.outing("sam"),
                friends.outing("jo"),
                friends.outing("kim")
            ),
            (Some(Sent::Ok), Some(Sent::Unsupported), None)
        );
        // A wave is asked once, and says when the site took it.
        let tx2 = tx.clone();
        friends.wave("v1", move || {
            let _ = tx2.send(());
        });
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(friends.waved(), ["v1"]);
        assert_eq!(friends.waving("v1"), Some(Sent::Ok));
        friends.wave("v1", || panic!("asked twice"));
        assert!(friends.waved().is_empty());
    }

    #[test]
    fn only_an_answer_says_who_is_gone() {
        let mut friends = Friends::with(Arc::new(|_| Err("not used".into())));
        assert_eq!(friends.lineup(), None);
        // "new" is a friend this version can't show.
        let keys = vec!["Sam".to_owned(), "new".to_owned()];
        friends.take(
            "Me",
            list(vec![friend("Sam", true)]).map(|a| Answer {
                keys: Some(keys.clone()),
                ..a
            }),
        );
        assert_eq!(friends.lineup(), Some(&keys[..]));
        friends.take("Me", Err("off".into()));
        assert_eq!(friends.lineup(), None);
        friends.take("Me", list(vec![friend("Sam", true)]));
        assert_eq!(friends.lineup(), None, "it didn't say who is all there");
    }

    #[test]
    fn it_asks_once_and_waits_for_the_answer() {
        let mut friends = Friends::with(Arc::new(|_| list(vec![friend("Sam", true)])));
        let (tx, rx) = mpsc::channel();
        let done = move || {
            let _ = tx.send(());
        };
        friends.poll("Me", CardPost::default(), done.clone());
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(friends.poll("Me", CardPost::default(), done.clone()) > Duration::from_secs(50));
        assert_eq!(friends.others().len(), 1);
        // A new hat doesn't wait the whole minute.
        assert!(
            friends.poll(
                "Me",
                CardPost {
                    card: Some(friend("Me", true).card),
                    keep: None,
                    ..CardPost::default()
                },
                done
            ) <= AFTER_CHANGE
        );
    }

    #[test]
    fn only_what_was_switched_on_is_shared() {
        use banada_core::pc_card::{Verb, NEWS_SECONDS};
        let pc = || {
            Some(PcCard {
                processor: "p".into(),
                ..PcCard::default()
            })
        };
        let news = PackNews {
            pack: "Banada SMP".into(),
            version: "2".into(),
            verb: Verb::Updated,
            t: 100,
        };
        // A cut one never goes out, whatever an old save says.
        let card = || pc().filter(|_| !cut(Cut::PcCard));
        let told = (!cut(Cut::PackActivity)).then(|| news.clone());
        let mut settings = Settings {
            pack_news: Some(news.clone()),
            ..Settings::default()
        };
        let shared = |settings: &Settings, appear_offline, now| {
            let mut post = CardPost {
                card: Some(friend("Me", true).card),
                appear_offline,
                ..CardPost::default()
            };
            share(&mut post, settings, pc, None, now);
            (post.pc, post.news)
        };
        assert_eq!(
            shared(&settings, false, 200),
            (None, None),
            "both are off until switched on"
        );
        settings.share_pc_card = true;
        assert_eq!(shared(&settings, false, 200), (card(), None));
        settings.share_pack_activity = true;
        assert_eq!(shared(&settings, false, 200), (card(), told));
        assert_eq!(
            shared(&settings, true, 200),
            (card(), None),
            "news would give them away"
        );
        assert_eq!(
            shared(&settings, false, 100 + NEWS_SECONDS),
            (card(), None),
            "old news"
        );
        // This PC's clock was put back since: still the same news every second.
        assert_eq!(shared(&settings, false, 50), shared(&settings, false, 51));
        // No card (usage off, or no buddy): nothing at all.
        let mut post = CardPost::default();
        share(&mut post, &settings, pc, None, 200);
        assert_eq!(post, CardPost::default());
    }

    #[test]
    fn the_song_goes_out_only_when_switched_on_and_not_hiding() {
        let song = Song {
            title: "One Dance".into(),
            artist: "Drake".into(),
        };
        let mut settings = Settings::default();
        let shared = |settings: &Settings, appear_offline| {
            let mut post = CardPost {
                card: Some(friend("Me", true).card),
                appear_offline,
                ..CardPost::default()
            };
            share(&mut post, settings, || None, Some(song.clone()), 200);
            post.song
        };
        assert_eq!(shared(&settings, false), None, "off until switched on");
        settings.share_song = true;
        assert_eq!(shared(&settings, false), Some(song.clone()));
        assert_eq!(shared(&settings, true), None, "it would give them away");
        let mut post = CardPost::default();
        share(&mut post, &settings, || None, Some(song.clone()), 200);
        assert_eq!(post, CardPost::default(), "no card, no song");
    }

    #[test]
    fn a_new_status_or_hiding_goes_out_at_once() {
        // Also when the site didn't answer the last time.
        for fails in [false, true] {
            let mut friends = Friends::with(Arc::new(move |_| {
                if fails {
                    Err("off".into())
                } else {
                    list(vec![])
                }
            }));
            let (tx, rx) = mpsc::channel();
            let mut post = |status, appear_offline| {
                let tx = tx.clone();
                friends.poll(
                    "Me",
                    CardPost {
                        status,
                        appear_offline,
                        ..CardPost::default()
                    },
                    move || {
                        let _ = tx.send(());
                    },
                );
                rx.recv_timeout(Duration::from_millis(500)).is_ok()
            };
            assert!(post(None, false));
            assert!(!post(None, false), "nothing new");
            assert!(post(Some(Doing::Playing), false));
            assert!(!post(Some(Doing::Playing), false));
            assert!(post(None, false));
            assert!(post(None, true));
            assert!(!post(None, true));
        }
    }

    #[test]
    fn shells_ticking_up_dont_send_the_card_sooner() {
        use banada_core::buddy::{Purse, Standing};
        let with = |shells: u32, level: u32| {
            let standing = Standing {
                level,
                purse: shells.into(),
                ..Standing::default()
            };
            at_a_glance(&CardPost {
                purse: Some(Purse {
                    shells: shells.into(),
                    ..Purse::default()
                }),
                standing: Some(standing),
                ..CardPost::default()
            })
        };
        assert_eq!(with(1_000, 3), with(9_999, 3));
        assert_ne!(with(9_999, 3), with(10_000, 3), "another digit");
        assert_ne!(with(1_000, 3), with(1_000, 4), "another level");
    }
}
