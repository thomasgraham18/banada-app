//! Igloo 21's friends' table: five seats against Mr. Walrus, on the site's
//! clock (`services::table`). The shells are `games::economy`'s: what is put
//! down is held, and saved, before the site hears of it. `poll` runs on every
//! page; `show` lays the cards one by one, seat 4 first, the Walrus last.

use banada_core::shells::Shells;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use banada_core::{
    blackjack::{self as rules, Card, Round, Stake, MAX_HANDS},
    fair::{self, Promise},
    hands::{Play, Word},
    table::{Answer, Ask, Chair, Emote, Phase, ASK_SECS, BET_SECS, BONUS_A_DAY, BONUS_SHELLS, MAX_BET, MIN_BET, PICK_SECS, REACT_EVERY_MS, REACT_SHOW_MS, SEATS},
};
use banada_ui::igloo_art::Walrus;

use super::{
    cards::{self, BEAT, REST, SLIDE, WALRUS_BEAT},
    *,
};
mod pot;
pub(super) use pot::PotTable;

use crate::{
    games::{economy, save::{Held, Kept}, stats},
    services::table::{Problem, Service},
    shell::buddy::{lineup, tale},
};

/// Nothing from the site for this long, and what is held comes back.
const GIVE_UP: Duration = Duration::from_secs(10 * 60);
/// ...and it was asked this often in vain: a PC that slept tries first.
const TRIES: usize = 3;
const CHIPS: [u32; 3] = [5, 25, 100];
/// What "Play for fun" bets if nothing was picked.
const FUN_BET: u32 = 25;
/// A card narrower than this shows only its rank and suit.
const SMALL: f32 = 42.0;
/// What shows of a card with the next one over it: enough for "10".
const STRIP: f32 = 15.0;
/// The same of a large card, as a part of its width.
const LARGE_STRIP: f32 = 0.45;

// ------------------------------------------------------- What lies there ---

/// Where a card goes: a seat's hand, or the Walrus's (`None`), and which.
type Place = (Option<(usize, usize)>, usize);

/// The cards as they lie on the table so far.
#[derive(Default)]
struct Cloth {
    hands: [Vec<Vec<Card>>; SEATS],
    walrus: usize,
    /// The Walrus's second card lies open.
    open: bool,
    /// The round these are.
    round: u64,
    /// The card on its way, or the last one that was.
    newest: Option<Place>,
    /// When the last card was laid, and the last of the player's.
    at: f64,
    mine_at: f64,
    looked: bool,
}

/// How many of the Walrus's cards belong on the table: a back stands for the
/// one the site hasn't shown.
fn walrus_cards(answer: &Answer) -> usize {
    match answer.walrus.len() {
        0 => 0,
        n if answer.over => n,
        n => n.max(2),
    }
}

impl Cloth {
    /// Take away what no longer belongs there.
    fn reconcile(&mut self, answer: &Answer) {
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        if dealt && self.round != answer.round {
            (self.hands, self.walrus, self.open, self.newest, self.round) = (Default::default(), 0, false, None, answer.round);
        }
        for (laid, chair) in self.hands.iter_mut().zip(&answer.seats) {
            // A split: one card of the pair to each side.
            while laid.len() < chair.hands.len() {
                let pair = (0..laid.len()).find(|&i| laid[i].len() >= 2 && chair.hands.get(i + 1).and_then(|h| h.cards.first()) == laid[i].get(1));
                let Some(i) = pair else { break };
                let second = laid[i].split_off(1);
                laid.insert(i + 1, second);
            }
            laid.resize(chair.hands.len(), Vec::new());
            for (cards, hand) in laid.iter_mut().zip(&chair.hands) {
                let same = cards.iter().zip(&hand.cards).take_while(|(a, b)| a == b).count();
                cards.truncate(same);
            }
        }
        self.walrus = self.walrus.min(walrus_cards(answer));
        self.open &= answer.over;
    }

    /// The next card to lay, or `Some(None)` to turn the Walrus's over.
    fn next(&self, answer: &Answer) -> Option<Option<Place>> {
        let walrus = walrus_cards(answer);
        // The deal goes around, right to left, then the Walrus.
        for k in 0..2 {
            for (seat, chair) in answer.seats.iter().enumerate().rev() {
                if chair.hands.len() == 1 && self.hands[seat].first().is_some_and(|c| c.len() == k) && chair.hands[0].cards.len() > k {
                    return Some(Some((Some((seat, 0)), k)));
                }
            }
            if self.walrus == k && walrus > k {
                return Some(Some((None, k)));
            }
        }
        for (seat, chair) in answer.seats.iter().enumerate().rev() {
            for (h, hand) in chair.hands.iter().enumerate() {
                let n = self.hands[seat].get(h).map_or(0, Vec::len);
                if n < hand.cards.len() {
                    return Some(Some((Some((seat, h)), n)));
                }
            }
        }
        if answer.over && !self.open && walrus > 0 {
            return Some(None);
        }
        (self.walrus < walrus).then_some(Some((None, self.walrus)))
    }

    fn put(&mut self, answer: &Answer, next: Option<Place>) {
        match next {
            None => self.open = true,
            Some((None, _)) => self.walrus += 1,
            Some((Some((seat, hand)), i)) => {
                if let Some(card) = answer.seats.get(seat).and_then(|c| c.hands.get(hand)).and_then(|h| h.cards.get(i)) {
                    self.hands[seat][hand].push(*card);
                }
            }
        }
        self.newest = next;
    }

    fn all(&mut self, answer: &Answer) {
        while let Some(next) = self.next(answer) {
            self.put(answer, next);
        }
        self.newest = None;
    }

    /// Lay the next card when its time has come.
    fn lay(&mut self, ui: &egui::Ui, answer: &Answer, moves: bool, time: f64) {
        self.reconcile(answer);
        if !std::mem::replace(&mut self.looked, true) || !moves {
            // What was there before, or no movement wanted: all at once.
            self.all(answer);
            return;
        }
        if let Some(next) = self.next(answer) {
            let walrus = next.is_none_or(|(whose, i)| whose.is_none() && i >= 2);
            if time - self.at >= if walrus { WALRUS_BEAT } else { BEAT } {
                self.put(answer, next);
                self.at = time;
                if next.and_then(|p| p.0).is_some_and(|(seat, _)| answer.me == Some(seat)) {
                    self.mine_at = time;
                }
            }
            ui.ctx().request_repaint();
        } else if time - self.at < f64::from(SLIDE) {
            ui.ctx().request_repaint();
        }
    }

    fn busy(&self, answer: &Answer) -> bool {
        self.next(answer).is_some()
    }

    /// Does the whole of this seat lie there?
    fn lies(&self, answer: &Answer, seat: usize) -> bool {
        answer.seats.get(seat).is_some_and(|c| c.hands.len() == self.hands[seat].len() && c.hands.iter().zip(&self.hands[seat]).all(|(h, c)| h.cards.len() == c.len()))
    }
}

// --------------------------------------------------------------- The page ---

/// Somebody in a seat, as drawn.
struct Face {
    buddy: Option<Dressed>,
    pal: String,
    owner: String,
    /// A friend's level.
    standing: Option<banada_core::buddy::Standing>,
    /// `pal` is the buddy's own name, so its rank may stand before it.
    named: bool,
}

/// Something put down that waits for the save.
struct Pending {
    ask: Ask,
    /// Shells it moved to `held`.
    more: u32,
}

pub struct FriendsTable {
    service: Service,
    pending: Option<Pending>,
    /// Rounds to say `got` for, once the shells are on disk.
    tell: Vec<u64>,
    /// When the site last answered.
    heard: Instant,
    /// The page is on screen.
    open: bool,
    /// Left in the middle of a round, so the seat has to be taken back.
    left: bool,
    /// Say once that the seat plays itself.
    say: bool,
    said: bool,
    cloth: Cloth,
    bet: u32,
    /// Those not in the lineup that it was already asked about.
    met: BTreeSet<String>,
    /// The purse shown until the cards lie there: no peeking.
    purse: Option<Shells>,
    /// The newest reaction seen in each seat, and since when.
    reactions: [(u32, f64); SEATS],
    reacted: f64,
    /// What was promised before the bet now down, until its proof is checked.
    /// In memory only: after a restart nothing is claimed.
    promise: Option<Promise>,
    /// Whether the last round held (`None`: couldn't be checked), while this
    /// is the coming one.
    verdict: Option<(u64, Option<bool>)>,
    /// Mr. Walrus's one hint about a friend's buddy, this visit.
    aside: tale::Aside,
}

impl Default for FriendsTable {
    fn default() -> Self {
        FriendsTable {
            service: Service::default(),
            pending: None,
            tell: Vec::new(),
            heard: Instant::now(),
            open: false,
            left: false,
            say: false,
            said: false,
            cloth: Cloth::default(),
            bet: 25,
            met: BTreeSet::new(),
            purse: None,
            reactions: [(0, f64::MIN); SEATS],
            reacted: f64::MIN,
            promise: None,
            verdict: None,
            aside: Default::default(),
        }
    }
}

fn repaint(ctx: &egui::Context) -> impl Fn() + Clone + Send + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}

fn listed(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

fn words(ui: &mut egui::Ui, words: &str, color: Color32) {
    ui.label(RichText::new(words).font(text(14.0)).color(color));
}

/// The promised round once it is behind us: its proof checked, or `Err` if it
/// was played and there is nothing to check it with. The promise is used up.
/// `held`: the bet this PC had down.
fn checked(promise: &mut Option<Promise>, answer: &Answer, held: Option<Held>) -> Option<Result<Kept, u64>> {
    let mine = promise.filter(|p| answer.word == Word::Ok && p.round != answer.round)?;
    *promise = None;
    held.filter(|h| h.round == mine.round)?;
    let there = answer.over && fair::dealt_in(&mine, answer);
    if let Some(proof) = answer.proof.as_ref().filter(|p| there && p.round == mine.round) {
        let broken = fair::check(&mine, proof, answer).err();
        if broken.is_some_and(|b| !b.accuses()) {
            return Some(Err(mine.round));
        }
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        return Some(Ok(Kept { proof: proof.clone(), promise: mine, broken, at }));
    }
    // A bet that never got there comes back: nothing was played.
    answer.owed.iter().any(|s| s.round == mine.round).then_some(Err(mine.round))
}

/// A chair's cards as a round of the rules, for its words and sums.
fn round_of(chair: &Chair, answer: &Answer) -> Round {
    let bet = if chair.bet > 0 { chair.bet } else { chair.past_bet };
    Round { stake: Stake::Shells(bet), dealer: answer.walrus.clone(), hands: chair.hands.clone(), asks: chair.asks, insured: chair.insured }
}

impl FriendsTable {
    /// Is the table on screen?
    pub fn on_screen(&self) -> bool {
        self.open
    }

    /// Someone at the table whom the lineup doesn't have yet: said once each.
    pub fn stranger(&mut self, friends: &[Friend]) -> bool {
        let Some(answer) = self.service.answer().filter(|_| self.open) else { return false };
        let new: Vec<String> = answer
            .seats
            .iter()
            .enumerate()
            .filter(|(i, c)| !c.key.is_empty() && !c.you && answer.me != Some(*i))
            .map(|(_, c)| c.key.clone())
            .filter(|key| !self.met.contains(key) && friends.iter().all(|f| f.key != *key))
            .collect();
        self.met.extend(new.iter().cloned());
        !new.is_empty()
    }

    /// Every frame, whatever page is open: hear the site, settle what it says,
    /// and send what waits for the save.
    pub fn poll(&mut self, ctx: &egui::Context, igloo: &mut Igloo, notes: &mut Notifications) {
        if std::mem::take(&mut self.say) {
            notes.push(Level::Info, "Your seat at Igloo 21 plays itself", "You left in the middle of a round. It stands on 12 or more.");
        }
        self.service.hear();
        if let Some(sure) = self.service.take_fresh() {
            self.heard = Instant::now();
            let sure = sure && self.pending.is_none() && !self.service.posting();
            if let Some(answer) = self.service.answer() {
                let (promise, verdict) = (&mut self.promise, &mut self.verdict);
                self.tell.extend(igloo.update(|i| {
                    let held = i.held;
                    let got = economy::table_heard(i, answer, sure);
                    stats::friends21(i, answer, held);
                    if let Some(found) = checked(promise, answer, held) {
                        *verdict = Some((answer.round, found.as_ref().ok().map(|k| k.broken.is_none())));
                        match found {
                            Ok(kept) => stats::proven(i, kept),
                            Err(round) => stats::unchecked(i, round),
                        }
                    }
                    got
                }));
            }
        }
        let lost = self.service.failures() >= TRIES && self.heard.elapsed() >= GIVE_UP;
        if lost && self.pending.is_none() && !self.service.posting() && igloo.get().held.is_some() {
            let back = igloo.update(economy::table_give_up);
            if back > 0 {
                notes.push(Level::Info, "Your bet at Igloo 21 is back", format!("The server didn't answer for ten minutes, so your {} shells came back.", back.words()));
            }
        }
        if let Some(waiting) = &self.pending {
            if !igloo.settled() {
                ctx.request_repaint_after(Duration::from_millis(10));
            } else {
                if igloo.kept() {
                    self.service.send(waiting.ask);
                } else {
                    // Not on disk, so not on the table either.
                    let (more, bet) = (waiting.more, matches!(waiting.ask, Ask::Bet { .. }));
                    igloo.update(|i| economy::table_undo(i, more, bet));
                    if bet {
                        self.promise = None;
                    }
                }
                self.pending = None;
            }
        }
        if !self.tell.is_empty() && igloo.kept() {
            for round in self.tell.drain(..) {
                self.service.send(Ask::Got { round });
            }
        }
        let held = igloo.get().held.is_some();
        if let Some(wait) = self.service.go(self.open, held, repaint(ctx)) {
            if self.open || held {
                ctx.request_repaint_after(wait);
            }
        }
    }

    /// The page or the mode was left.
    pub fn left(&mut self) {
        self.aside = Default::default();
        if std::mem::take(&mut self.open) {
            // In the middle of a round nobody should wait.
            let playing = self.service.answer().is_some_and(|a| {
                matches!(a.phase, Phase::Asking | Phase::Picking) && a.mine().is_some_and(|c| !c.away && c.active().is_some())
            });
            if playing {
                self.service.send(Ask::Leave);
                self.left = true;
                self.say = !std::mem::replace(&mut self.said, true);
            }
        }
        (self.cloth, self.purse) = (Cloth::default(), None);
    }

    /// What the purse should show while cards are on their way.
    pub fn purse(&self) -> Option<Shells> {
        self.purse
    }

    /// Lay the cards; before the header, which shows the purse.
    pub fn lay(&mut self, ui: &egui::Ui, desk: &Desk, time: f64) {
        if !std::mem::replace(&mut self.open, true) {
            self.service.retry();
            ui.ctx().request_repaint();
        }
        let Some(answer) = self.service.answer() else { return };
        self.cloth.lay(ui, answer, desk.moves, time);
        if !self.cloth.busy(answer) || self.purse.is_none() {
            self.purse = Some(desk.igloo.get().shells);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], crown: bool, time: f64) -> Option<Nav> {
        let Some(answer) = self.service.answer().cloned() else {
            return match self.service.problem() {
                Some(problem) => self.trouble(ui, problem),
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        words(ui, "Looking for the table.", kit::pal::text_body());
                    });
                    None
                }
            };
        };
        let mut nav = None;
        if let Some(problem) = self.service.problem() {
            nav = self.trouble(ui, problem);
            ui.add_space(space::S);
        }
        if self.left && !self.service.posting() {
            self.left = false;
            if answer.mine().is_some_and(|c| c.away) {
                self.service.send(Ask::Sit { seat: None });
                ui.ctx().request_repaint();
            }
        }
        let faces: Vec<Option<Face>> = answer.seats.iter().enumerate().map(|(i, chair)| self.face(i, chair, &answer, desk, friends, crown)).collect();
        for (i, chair) in answer.seats.iter().enumerate() {
            if let Some(r) = chair.reaction.filter(|r| r.n != self.reactions[i].0) {
                self.reactions[i] = (r.n, time);
            }
        }
        // As wide as the page, and as tall as leaves the buttons in sight.
        let used = ui.next_widget_position().y - ui.min_rect().top();
        let page = ui.available_width();
        // The page's top margin, the buttons and the reactions under them.
        // Looking on, there is the way to the pot under the buttons.
        let under = kit::PAGE_MARGIN_TOP + 124.0 + if answer.me.is_none() { 40.0 } else { 0.0 };
        let row = place(ui, page, ui.clip_rect().height() - used - under);
        let walrus = self.walrus(ui, desk, &answer, friends, time);
        self.table(ui, row, desk, &answer, &faces, walrus, time);
        ui.add_space(space::S);
        nav = self.controls(ui, desk, &answer, &faces, time).or(nav);
        if answer.left_ms > 0 {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        nav
    }

    fn trouble(&mut self, ui: &mut egui::Ui, problem: Problem) -> Option<Nav> {
        let line = match problem {
            Problem::SignedOut => "Sign in with Discord to sit at the friends' table. You can do that in Settings.",
            Problem::NotLetIn => "You're signed in, but not let in yet. This opens once you are.",
            Problem::NoCard => "Friends can't see your buddy, so it has no seat. Turn \"Who uses Banada\" back on in Settings.",
            Problem::SiteOff => "The server is off right now. A bet of yours comes back.",
            Problem::TooOld => "The server needs an update before this works.",
            Problem::TooMany => "Too many tries just now. Give it a minute.",
            Problem::Trouble => "Something went wrong at the server.",
        };
        ui.horizontal_wrapped(|ui| {
            words(ui, line, kit::pal::text());
            words(ui, "Solo works as always.", kit::pal::muted());
        });
        ui.add_space(space::XS);
        let mut nav = None;
        ui.horizontal(|ui| {
            if matches!(problem, Problem::SignedOut | Problem::NoCard) && kit::small_button(ui, "Open Settings", true) {
                nav = Some(Nav::Go(Page::Settings));
            }
            if problem != Problem::SignedOut && kit::small_button(ui, "Try again", true) {
                self.service.retry();
                ui.ctx().request_repaint();
            }
        });
        nav
    }

    fn face(&self, seat: usize, chair: &Chair, answer: &Answer, desk: &Desk, friends: &[Friend], crown: bool) -> Option<Face> {
        if answer.me == Some(seat) || chair.you {
            return Some(Face { buddy: Some(Dressed { crown, ..desk.dressed() }), pal: desk.name(), owner: "You".into(), standing: None, named: true });
        }
        if chair.key.is_empty() {
            return None;
        }
        Some(match friends.iter().find(|f| f.key == chair.key) {
            Some(f) => Face { buddy: Some(Dressed { crown: f.crown || f.night_crown, star: f.night_crown, ..Dressed::from_card(&f.card) }), pal: f.card.name.clone(), owner: lineup::owner(f).to_owned(), standing: f.standing, named: true },
            None => Face { buddy: None, pal: "A buddy".into(), owner: "A friend".into(), standing: None, named: false },
        })
    }

    // ------------------------------------------------------------ Table ---

    /// What Mr. Walrus says: how the round stands, or, once a visit while the
    /// bets go down, something about a friend's buddy.
    fn walrus(&mut self, ui: &egui::Ui, desk: &mut Desk, answer: &Answer, friends: &[Friend], time: f64) -> String {
        let busy = self.cloth.busy(answer);
        let quiet = !busy && !answer.over && !matches!(answer.phase, Phase::Asking | Phase::Picking);
        let aside = self.aside.line(quiet, time, || {
            let seated: Vec<_> = answer
                .seats
                .iter()
                .enumerate()
                .filter(|(i, c)| answer.me != Some(*i) && !c.you && !c.show && !c.gone)
                .filter_map(|(_, c)| friends.iter().find(|f| f.key == c.key))
                .map(|f| (f.card.buddy.species, f.card.name.clone()))
                .collect();
            let mut memories = desk.settings.get().buddy.memories.clone();
            let line = tale::about_friends(&mut memories, &seated, desk.igloo.get().rank.is_master() && desk.igloo.get().envelope.is_some())?;
            desk.settings.update(|s| s.buddy.memories = memories);
            Some(line)
        });
        match aside {
            Some((line, left)) => {
                ui.ctx().request_repaint_after(left);
                line.to_owned()
            }
            None => walrus_says(answer, busy),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn table(&self, ui: &egui::Ui, rect: Rect, desk: &Desk, answer: &Answer, faces: &[Option<Face>], walrus: String, time: f64) {
        let busy = self.cloth.busy(answer);
        let ended = answer.over && !busy;
        let my_gain = answer.mine().filter(|_| ended).and_then(|c| c.gain);
        let face = if ended && answer.bonus {
            Walrus::Surprised
        } else if my_gain.is_some_and(|g| g > 0) {
            Walrus::Groaning
        } else if my_gain.is_some_and(|g| g < 0) {
            Walrus::Winking
        } else if busy && self.cloth.open {
            Walrus::Thinking
        } else if busy {
            Walrus::Dealing
        } else {
            Walrus::Calm
        };
        let baize = Baize { cloth: &self.cloth, reactions: &self.reactions, moves: desk.moves, aurora: desk.igloo.get().uses(Item::CardBacks), time };
        let clock = |painter: &Painter, at: Pos2, width: f32| self.clock(painter, at, width, answer);
        let corner = baize.felt(ui, rect, answer, faces, face, walrus, clock, &|chair, gain| stakes(answer, chair, gain));
        if ended {
            self.result(&ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())), corner, desk, answer);
        }
        self.seal_lines(ui, rect, answer);
    }

    /// The seal of the coming round, and what became of the last one, small
    /// at the right under the way the cards come out.
    fn seal_lines(&self, ui: &egui::Ui, rect: Rect, answer: &Answer) {
        if self.cloth.busy(answer) {
            return;
        }
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let right = rect.right() - 20.0;
        let k = felt_scale(rect.height());
        // Clear of the Walrus's cards in the middle.
        let wide = (rect.width() / 2.0 - 20.0 - rect.height() * 0.25).clamp(120.0, 320.0 * k);
        let mut top = rect.top() + rect.height() * (0.23 + 0.045) + 24.0;
        let mut line = |words: String, color: Color32| {
            let galley = painter.layout(words, text(11.0 * k), color, wide);
            let at = Rect::from_min_size(pos2(right - galley.size().x, top), galley.size());
            painter.galley(at.min, galley, color);
            top = at.bottom() + 2.0;
            at
        };
        match self.verdict.filter(|v| v.0 == answer.round) {
            Some((_, Some(true))) => { line("Checked: these cards match the seal".into(), kit::pal::mint()); }
            Some((_, Some(false))) => { line("This round's cards don't match the seal".into(), kit::pal::amber()); }
            Some((_, None)) => { line("This round couldn't be checked".into(), kit::pal::muted()); }
            None => {}
        }
        if let Some(seal) = answer.seal.filter(|_| answer.phase == Phase::Betting) {
            let seal = seal.to_string();
            let at = line(format!("Cards sealed {}…", &seal[..4]), kit::pal::muted());
            ui.interact(at, ui.scope_id().with("sealed"), Sense::hover()).on_hover_text("Mr. Walrus's part of the shuffle is locked in before anyone bets, and every player's PC adds its own. Afterwards your PC checks the cards.");
        }
    }

    fn clock(&self, painter: &Painter, at: Pos2, width: f32, answer: &Answer) {
        let left = self.service.left_ms();
        if left == 0 {
            return;
        }
        let (title, all) = match answer.phase {
            Phase::Betting => ("Bets are open", BET_SECS),
            Phase::Asking => ("Insurance?", ASK_SECS),
            _ => ("Everyone picks now", PICK_SECS),
        };
        let label = |at: Pos2, words: &str, size: f32, color: Color32| {
            let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), mono(size), color, 0.12));
            painter.galley(at, galley, color);
        };
        label(at - vec2(0.0, 6.0), title, 11.0, kit::accent());
        let y = at.y + 17.0;
        painter.hline(at.x..=at.x + width, y, Stroke::new(3.0, kit::look().track));
        // Cards still being laid have their own time, on top of the clock's.
        let part = (left as f32 / (all * 1000) as f32).min(1.0);
        kit::paint::neon_line(painter, vec![pos2(at.x, y), pos2(at.x + width * part, y)], 3.0, kit::accent());
        let secs = left.div_ceil(1000).min(all);
        label(pos2(at.x, y + 8.0), &format!("{secs} {} left", if secs == 1 { "second" } else { "seconds" }), 10.0, kit::pal::muted());
    }

    /// How it ended for the player, in the corner beside the Walrus.
    fn result(&self, painter: &Painter, room: Rect, desk: &Desk, answer: &Answer) {
        let mine = answer.mine().filter(|c| !c.hands.is_empty());
        let (title, color) = match mine {
            Some(chair) => {
                let round = round_of(chair, answer);
                let gain = chair.gain.unwrap_or(0);
                let color = if gain > 0 { kit::pal::mint() } else if gain < 0 { kit::pal::amber() } else { kit::pal::warm_white() };
                let how = if gain > 0 { "You win" } else if gain < 0 { "Walrus wins" } else { "Even" };
                let what = match gain {
                    _ if chair.fun => "for fun".to_owned(),
                    0 => "bet returned".to_owned(),
                    n => cards::signed_shells(n, round_unit(answer, chair)),
                };
                let how = if round.hands.len() == 1 && rules::natural(&round.hands[0].cards) && gain > 0 { "Blackjack!" } else { how };
                (format!("{how} · {what}"), color)
            }
            None if answer.bonus => ("All ahead".to_owned(), kit::pal::mint()),
            None => return,
        };
        let line = if answer.bonus {
            let had = desk.igloo.get().today.table_bonuses >= BONUS_A_DAY && mine.is_some();
            let extra = if had { " You've had today's three." } else { "" };
            // Each is paid what their own village makes it.
            let bonus = economy::worth(desk.igloo.get(), economy::TABLE_BONUS_MINUTES, BONUS_SHELLS);
            format!("The whole table beat the Walrus: +{} for you.{extra}", bonus.words())
        } else {
            format!("Walrus had {}.", rules::total(&answer.walrus).0)
        };
        result_box(painter, room, &title, color, line);
    }

    // --------------------------------------------------------- Controls ---

    fn controls(&mut self, ui: &mut egui::Ui, desk: &mut Desk, answer: &Answer, faces: &[Option<Face>], time: f64) -> Option<Nav> {
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else {
            return self.watching(ui, answer, faces);
        };
        let waiting = self.pending.is_some() || self.service.posting();
        let rested = time - self.cloth.mine_at >= REST;
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_secs_f64((REST - (time - self.cloth.mine_at)).max(0.0)));
        }
        // What the others are still to do.
        let slow: Vec<String> = answer
            .seats
            .iter()
            .zip(faces)
            .enumerate()
            .filter(|(i, (c, _))| *i != seat && !c.show && !c.away && !c.ready && (c.asks || answer.phase == Phase::Picking && c.active().is_some()))
            .filter_map(|(_, (_, f))| Some(f.as_ref()?.owner.clone()))
            .collect();
        let slow = if slow.is_empty() { String::new() } else { format!(" Waiting for {}.", listed(&slow)) };
        match answer.phase {
            Phase::Betting if chair.bet > 0 => {
                let bet = if chair.fun { "You're in, for fun.".to_owned() } else { format!("You're in for {} shells.", rules::in_shells(chair.bet.into(), chair.unit).words()) };
                self.line(ui, &bet);
            }
            // The next bets come up once the last round has been seen.
            Phase::Betting if self.cloth.busy(answer) => self.line(ui, ""),
            Phase::Betting => self.bets(ui, desk, answer, time),
            Phase::Asking | Phase::Picking if chair.hands.is_empty() => self.line(ui, "You sit this one out. Bets open when the round ends."),
            Phase::Asking | Phase::Picking if chair.ready => self.line(ui, &format!("Ready.{slow}")),
            Phase::Asking if !chair.asks => self.line(ui, &format!("Waiting for the others.{slow}")),
            Phase::Picking if chair.active().is_none() => self.line(ui, &format!("Your hand is done.{slow}")),
            Phase::Asking | Phase::Picking if self.cloth.lies(answer, seat) => self.picks(ui, desk, answer, chair, !waiting && rested),
            _ => self.line(ui, ""),
        }
        self.reactions(ui, desk, time);
        None
    }

    /// Words where the buttons are, as tall as they are.
    fn line(&self, ui: &mut egui::Ui, line: &str) {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 36.0), egui::Layout::top_down(egui::Align::Center), |ui| {
            words(ui, line, kit::pal::text());
        });
    }

    fn watching(&mut self, ui: &mut egui::Ui, answer: &Answer, faces: &[Option<Face>]) -> Option<Nav> {
        let there: Vec<String> = answer.seats.iter().zip(faces).filter(|(c, _)| !c.show && !c.gone).filter_map(|(_, f)| Some(f.as_ref()?.owner.clone())).collect();
        let who = match there.len() {
            0 => "Nobody is at the table yet.".to_owned(),
            1 => format!("{} is at the table.", there[0]),
            _ => format!("{} are at the table.", listed(&there)),
        };
        let free = answer.seats.iter().any(|c| c.key.is_empty() || c.show || c.gone);
        if free {
            kit::centred_row(ui, "seat", |ui| {
                if kit::primary_button(ui, "Take a seat", !self.service.posting()) {
                    self.service.send(Ask::Sit { seat: None });
                    ui.ctx().request_repaint();
                }
            });
        }
        let line = if free { who } else { format!("All five seats are taken. You can watch. {who}") };
        ui.vertical_centered(|ui| words(ui, &line, kit::pal::text()));
        ui.add_space(space::S);
        let mut nav = None;
        kit::centred_row(ui, "pot", |ui| {
            if kit::secondary_button(ui, "Play for the pot", true) {
                nav = Some(Nav::Go(Page::GameNight));
            }
        });
        ui.vertical_centered(|ui| words(ui, "Ten rounds against each other, for shells.", kit::pal::muted()));
        nav
    }

    fn bets(&mut self, ui: &mut egui::Ui, desk: &mut Desk, answer: &Answer, time: f64) {
        let shells = desk.igloo.get().shells;
        let unit = economy::bet_unit(desk.igloo.get());
        let most = rules::chips_in(shells, unit);
        // Something still held is about to be settled or given back.
        let free = desk.igloo.get().held.is_none() && self.pending.is_none() && !self.service.posting() && time - self.cloth.at >= REST;
        if !free {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        kit::centred_row(ui, "chips", |ui| {
            ui.spacing_mut().item_spacing = vec2(space::S, space::S);
            for chip in CHIPS {
                if cards::chip_button(ui, chip, rules::in_shells(chip.into(), unit), "shells", self.bet + chip <= MAX_BET) {
                    self.bet += chip;
                    ui.ctx().request_repaint();
                }
            }
            if kit::small_button(ui, "Clear", self.bet > 0) {
                self.bet = 0;
                ui.ctx().request_repaint();
            }
            ui.add_space(space::S);
            let fun = if self.bet < MIN_BET { FUN_BET } else { self.bet };
            if kit::primary_button(ui, &format!("Bet {}", rules::in_shells(self.bet.max(MIN_BET).into(), unit).short()), free && self.bet >= MIN_BET && most >= self.bet) {
                self.place(ui, desk, answer, self.bet, false);
            }
            if kit::secondary_button(ui, "Play for fun", free) {
                self.place(ui, desk, answer, fun, true);
            }
            // The button says how much: words only when it can't be pressed.
            match self.bet {
                n if n < MIN_BET => words(ui, &format!("Bet {} to {}.", rules::in_shells(MIN_BET.into(), unit).short(), rules::in_shells(MAX_BET.into(), unit).short()), kit::pal::text()),
                n if most < n => words(ui, "Not enough shells.", kit::pal::text()),
                _ => {}
            }
        });
    }

    /// Put a bet down: held and saved first, sent by `poll`.
    fn place(&mut self, ui: &egui::Ui, desk: &mut Desk, answer: &Answer, amount: u32, fun: bool) {
        let round = answer.round;
        if desk.igloo.update(|i| economy::table_bet(i, round, amount, fun)) {
            // This PC's share of the shuffle, picked after seeing the seal.
            let mut bytes = [0; 8];
            let salt = getrandom::fill(&mut bytes).map_or(0, |()| u64::from_le_bytes(bytes));
            // Without a seal or a salt of our own, nothing is claimed.
            self.promise = answer.seal.zip(answer.me).filter(|_| salt != 0).map(|(seal, seat)| Promise { round, seal, seat: seat as u8, bet: amount, salt });
            let unit = desk.igloo.get().held.map_or(Shells::ZERO, |h| h.unit);
            let ask = Ask::Bet { round, amount, fun, salt, unit };
            self.pending = Some(Pending { ask, more: if fun { 0 } else { amount } });
            ui.ctx().request_repaint();
        }
    }

    fn picks(&mut self, ui: &mut egui::Ui, desk: &mut Desk, answer: &Answer, chair: &Chair, ready: bool) {
        // Only the PC that holds the bet puts more on it.
        let save = desk.igloo.get();
        let mine = save.held.filter(|h| h.round == answer.round && h.shells > 0);
        let shells = mine.map_or(0, |h| rules::chips_in(save.shells, h.unit));
        let unit = mine.map_or(chair.unit, |h| h.unit);
        let can = |play| ready && answer.can(play, shells);
        let round = round_of(chair, answer);
        let cost = round.insurance().unwrap_or(0);
        let insurance = (format!("Insurance · {}", rules::in_shells(cost.into(), unit).short()), format!("Pays {} if the Walrus has a blackjack.", rules::in_shells((2 * cost).into(), unit).short()));
        let play = move_row(ui, &round, answer.phase == Phase::Asking, insurance, can);
        let Some(play) = play else { return };
        let ask = Ask::Pick { round: answer.round, beat: answer.beat, play };
        let more = match play {
            Play::Double | Play::Split => chair.bet,
            Play::Insure => round.insurance().unwrap_or(0),
            _ => 0,
        };
        if more == 0 || chair.fun {
            self.service.send(ask);
        } else if desk.igloo.update(|i| economy::table_more(i, answer.round, more)) {
            self.pending = Some(Pending { ask, more });
        }
        ui.ctx().request_repaint();
    }

    fn reactions(&mut self, ui: &mut egui::Ui, desk: &Desk, time: f64) {
        let wait = self.reacted + REACT_EVERY_MS as f64 / 1000.0 - time;
        if wait > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(wait));
        }
        // As tall as the buttons from the start, so the words sit level.
        ui.spacing_mut().interact_size.y = 30.0;
        kit::centred_row(ui, "reactions", |ui| {
            ui.spacing_mut().item_spacing = vec2(space::S, space::S);
            kit::mono_label(ui, &format!("{} can", desk.name()), 11.0, kit::pal::muted(), 0.14);
            for (label, what) in [("Cheer", Emote::Cheer), ("Gasp", Emote::Gasp), ("Laugh", Emote::Laugh), ("Facepalm", Emote::Facepalm)] {
                if kit::small_button(ui, label, wait <= 0.0) {
                    self.service.send(Ask::React { what });
                    self.reacted = time;
                    ui.ctx().request_repaint();
                }
            }
        });
    }
}

fn walrus_says(answer: &Answer, busy: bool) -> String {
    match answer.phase {
        _ if busy => "Mind the cold ones.".into(),
        Phase::Asking => "An ace. Insurance, anyone?".into(),
        Phase::Picking => "Good to have company. Take your time.".into(),
        _ if answer.over && answer.bonus => "All of you? Well, I never.".into(),
        _ if answer.over => match rules::total(&answer.walrus).0 {
            n if n > 21 => format!("{n}. My flippers slipped."),
            n => format!("{n} for me. Another round?"),
        },
        _ if answer.me.is_none() && answer.seats.iter().all(|c| !c.key.is_empty() && !c.show) => "A full house tonight.".into(),
        _ if answer.me.is_none() => "Pull up a chair. There's room.".into(),
        _ => "Evening, all. Place your bets.".into(),
    }
}

// ---------------------------------------------------------------- The felt ---

/// A thing written under a seat's cards: words, their colour, and whether a
/// shell stands before them.
type Part = (String, Color32, bool);
/// What stands under a seat's cards, told what the round brought it once
/// its cards lie there.
type OnIt<'a> = dyn Fn(&Chair, Option<i64>) -> Vec<Part> + 'a;

/// What the felt is drawn with, here and at the pot's table (`pot`).
struct Baize<'a> {
    cloth: &'a Cloth,
    reactions: &'a [(u32, f64); SEATS],
    moves: bool,
    /// The aurora card backs.
    aurora: bool,
    time: f64,
}

impl Baize<'_> {
    /// The Walrus, its cards and every seat. `clock` draws at the left under
    /// the edge. Returns the free corner beside the Walrus.
    #[allow(clippy::too_many_arguments)]
    fn felt(&self, ui: &egui::Ui, rect: Rect, answer: &Answer, faces: &[Option<Face>], face: Walrus, says: String, clock: impl FnOnce(&Painter, Pos2, f32), on_it: &OnIt) -> Rect {
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        kit::paint::neon_rect(ui.painter(), rect, 1.0, kit::accent().gamma_multiply(0.4), 0.3);
        let (w, h) = (rect.width(), rect.height());
        let k = felt_scale(h);
        let y = |f: f32| rect.top() + h * f;
        let middle = rect.center().x;
        let aurora = self.aurora;

        // The Walrus and the edge it leans on.
        let edge = y(0.23);
        let walrus_wide = h * 0.23 * 1.15;
        igloo_art::paint_walrus(&painter, pos2(middle, edge), walrus_wide, face, super::at_the_table(ui, self.moves));
        kit::paint::neon_line(&painter, vec![pos2(rect.left() + 20.0, edge), pos2(rect.right() - 20.0, edge)], 3.0, kit::pal::violet());
        let left = middle + walrus_wide / 2.0 + 24.0;
        let galley = painter.layout(says, text(13.0 * k), kit::pal::text(), (rect.right() - left - 36.0).min(260.0 * k));
        let bubble = Rect::from_min_size(pos2(left, edge / 2.0 + rect.top() / 2.0 - galley.size().y / 2.0 - 7.0), galley.size() + vec2(20.0, 14.0));
        painter.rect_stroke(bubble, 0, Stroke::new(1.0, kit::pal::violet().gamma_multiply(0.7)), egui::StrokeKind::Inside);
        painter.galley(bubble.min + vec2(10.0, 7.0), galley, kit::pal::text());

        // Its cards, a back where one is hidden. In a small table they shrink,
        // to stay clear of the tags over the seats.
        let wc = card_size((h * 0.17).min(h * 0.455 - 9.5 - 3.0 - (h * 0.23 + 7.0)));
        let shown = self.cloth.walrus;
        let step = (wc.x + 6.0).min(200.0 * k / shown.max(1) as f32);
        let from = middle - (step * shown.saturating_sub(1) as f32 + wc.x) / 2.0;
        let slid = self.slid();
        let shoe = pos2(rect.right() - 60.0, edge + 8.0);
        let top = edge + 7.0;
        for i in 0..shown {
            let to = pos2(from + step * i as f32, top);
            let at = if self.cloth.newest == Some((None, i)) { shoe.lerp(to, slid) } else { to };
            let known = answer.walrus.get(i).filter(|_| i != 1 || self.cloth.open);
            paint_card(&painter, Rect::from_min_size(at, wc), known.copied(), aurora, false);
        }
        let seen: Vec<Card> = answer.walrus.iter().copied().take(if self.cloth.open { shown } else { shown.min(1) }).collect();
        if !seen.is_empty() {
            total_box(&painter, pos2(from - 22.0 * k, top + wc.y / 2.0), &cards::total_words(&seen), kit::pal::violet(), k);
        }

        // The clock on the left, the way the cards come on the right.
        clock(&painter, pos2(rect.left() + 20.0, edge + h * 0.045), (w * 0.22).min(210.0 * k));
        let right = rect.right() - 20.0;
        let label = painter.layout_job(kit::spaced_job("CARDS COME OUT RIGHT TO LEFT", mono(10.0 * k), kit::pal::muted(), 0.1));
        let line_y = edge + h * 0.045 + 18.0;
        painter.galley(pos2(right - label.size().x, edge + h * 0.045 - 6.0), label.clone(), kit::pal::muted());
        let tip = pos2(right - label.size().x * 0.7, line_y);
        let stroke = Stroke::new(1.5, kit::pal::muted());
        painter.line_segment([pos2(right, line_y), tip], stroke);
        painter.line_segment([tip, tip + vec2(7.0, -5.0)], stroke);
        painter.line_segment([tip, tip + vec2(7.0, 5.0)], stroke);

        // The seats: a split one gets more room.
        let weights: Vec<f32> = answer.seats.iter().map(|c| 1.0 + 0.7 * c.hands.len().saturating_sub(1) as f32).collect();
        let unit = (w - 16.0) / weights.iter().sum::<f32>();
        let mut x = rect.left() + 8.0;
        for (i, chair) in answer.seats.iter().enumerate() {
            let column = Rect::from_min_max(pos2(x, rect.top()), pos2(x + unit * weights[i], rect.bottom()));
            x = column.right();
            match &faces[i] {
                Some(face) => self.seat(&painter, column, i, chair, face, answer, shoe, ui, on_it),
                None => {
                    let place = Rect::from_center_size(pos2(column.center().x, y(0.60)), card_size(h * 0.19));
                    let points = [place.left_top(), place.right_top(), place.right_bottom(), place.left_bottom(), place.left_top()];
                    painter.extend(egui::Shape::dashed_line(&points, Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.45)), 4.0, 4.0));
                    centred(&painter, pos2(column.center().x, y(0.82)), "Free seat", 10.0 * k, kit::pal::muted(), 0.14);
                }
            }
        }

        Rect::from_min_max(rect.min + vec2(12.0, 6.0), pos2(middle - walrus_wide / 2.0 - 10.0, edge - 5.0))
    }

    /// How far the newest card has slid in, 0 to 1.
    fn slid(&self) -> f32 {
        if !self.moves {
            return 1.0;
        }
        1.0 - (1.0 - (((self.time - self.cloth.at) as f32) / SLIDE).clamp(0.0, 1.0)).powi(3)
    }

    #[allow(clippy::too_many_arguments)]
    fn seat(&self, painter: &Painter, column: Rect, i: usize, chair: &Chair, face: &Face, answer: &Answer, shoe: Pos2, ui: &egui::Ui, on_it: &OnIt) {
        let h = column.height();
        let k = felt_scale(h);
        let y = |f: f32| column.top() + h * f;
        let middle = column.center().x;
        let mine = answer.me == Some(i);
        let (aurora, time) = (self.aurora, self.time);
        let dim = chair.show || chair.gone;
        let fade = |c: Color32| if dim { c.gamma_multiply(0.55) } else { c };
        let lies = self.cloth.lies(answer, i);
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);

        // Ready or still picking.
        let tag = match () {
            _ if chair.gone => None,
            _ if chair.away => Some(("Away", kit::pal::muted())),
            _ if dealt && chair.ready => Some(("Ready", kit::pal::mint())),
            _ if dealt && lies && (chair.asks || answer.phase == Phase::Picking && chair.active().is_some()) => {
                Some(("Picking", if mine { kit::accent() } else { kit::pal::muted() }))
            }
            _ if answer.phase == Phase::Betting && chair.bet > 0 => Some(("Ready", kit::pal::mint())),
            _ => None,
        };
        if let Some((words, color)) = tag {
            let at = pos2(middle, y(0.455));
            let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), mono(10.0 * k), fade(color), 0.14));
            let frame = Rect::from_center_size(at, galley.size() + vec2(14.0, 6.0) * k);
            painter.rect_stroke(frame, 0, Stroke::new(1.0, fade(color).gamma_multiply(0.8)), egui::StrokeKind::Inside);
            painter.galley(at - galley.size() / 2.0 + vec2(0.7, 0.0), galley, fade(color));
        }

        // The cards, hand by hand. Split ones are narrow enough that every
        // card's rank still shows.
        let hands = chair.hands.len().clamp(1, MAX_HANDS);
        let room = (column.width() - 6.0) / hands as f32;
        let tall = card_size(h * 0.205);
        let most = chair.hands.iter().map(|hand| hand.cards.len()).max().unwrap_or(2);
        let wide = card_width(room - 4.0, most, if hands == 1 { tall.x.min(room / 1.8) } else { tall.x });
        let card = vec2(wide, (wide / cards::CARD_SHAPE).max(tall.y.min(wide * 1.7)));
        let top = y(0.50);
        let slid = self.slid();
        for (n, hand) in chair.hands.iter().enumerate() {
            let laid = self.cloth.hands[i].get(n).map_or(&[][..], Vec::as_slice);
            let centre = column.left() + 3.0 + room * (n as f32 + 0.5);
            let free = room - 4.0 - card.x;
            let step = (card.x + 4.0).min(free / laid.len().saturating_sub(1).max(1) as f32);
            let from = centre - (step * laid.len().saturating_sub(1) as f32 + card.x) / 2.0;
            let active = dealt && lies && chair.active() == Some(n);
            let faded = dim || hands > 1 && !active && !answer.over;
            for (nth, c) in laid.iter().enumerate() {
                let to = pos2(from + step * nth as f32, top);
                let at = if self.cloth.newest == Some((Some((i, n)), nth)) { shoe.lerp(to, slid) } else { to };
                paint_card(painter, Rect::from_min_size(at, card), Some(*c), aurora, faded);
            }
            if hands > 1 && !laid.is_empty() {
                let color = if active { kit::accent() } else { kit::pal::muted() };
                let done = hand.outcome.filter(|_| lies && rules::total(laid).0 > 21);
                let words = if done.is_some() { format!("{} over", cards::total_words(laid)) } else { cards::total_words(laid) };
                total_box(painter, pos2(centre, top + card.y + 12.0 * k), &words, color, k);
            }
        }

        // What is on it, under the cards.
        let line = y(if hands > 1 { 0.775 } else { 0.755 });
        let laid = self.cloth.hands[i].first().filter(|c| hands == 1 && !c.is_empty());
        let total = laid.map(|c| cards::total_words(c));
        let gain = chair.gain.filter(|_| answer.over && lies && !self.cloth.busy(answer));
        let parts = on_it(chair, gain);
        let lay = |words: &str, color: Color32| painter.layout_no_wrap(words.to_owned(), mono(12.0 * k), fade(color));
        let boxed = total.as_ref().map(|t| painter.layout_no_wrap(t.clone(), mono(13.0 * k), kit::pal::warm_white()).size().x + 10.0 * k);
        let mut wide = boxed.map_or(0.0, |b| b + 8.0);
        for (words, color, shell) in &parts {
            wide += lay(words, *color).size().x + if *shell { 16.0 * k } else { 0.0 } + 8.0;
        }
        let mut x = middle - (wide - 8.0) / 2.0;
        if let (Some(total), Some(width)) = (&total, boxed) {
            let color = if mine && !dim { kit::accent() } else { fade(kit::pal::muted()) };
            total_box(painter, pos2(x + width / 2.0, line), total, color, k);
            x += width + 8.0;
        }
        for (words, color, shell) in parts {
            if shell {
                igloo_art::paint_shell(painter, Rect::from_center_size(pos2(x + 6.0 * k, line), Vec2::splat(13.0 * k)));
                x += 16.0 * k;
            }
            let galley = lay(&words, color);
            painter.galley(pos2(x, line - galley.size().y / 2.0), galley.clone(), fade(color));
            x += galley.size().x + 8.0;
        }

        // The buddy, and what it is up to. In a small table the lines under it
        // move up, to stay off the frame.
        let owner_line = y(0.978).min(column.bottom() - 9.0 * k);
        let name_line = y(0.933).min(owner_line - 13.0 * k);
        let foot = pos2(middle, y(0.908).min(name_line - 8.0 * k));
        if let Some(d) = &face.buddy {
            // No taller than the room under what is bet.
            let size = (h * 0.125).min(column.width() * 0.5).min(foot.y - line - 6.0) * (0.6 + 0.4 * d.relative_size().min(1.0));
            let reaction = chair.reaction.filter(|_| time - self.reactions[i].1 < REACT_SHOW_MS as f64 / 1000.0);
            let won = gain.is_some_and(|g| g > 0);
            let since = (time - self.reactions[i].1) as f32;
            let mut stands = buddy::standing(d, foot, size);
            let mut pose = kit::sprite::Pose { alpha: if dim { 0.45 } else { 1.0 }, ..Default::default() };
            if self.moves && (reaction.is_some() || won) {
                match reaction.map(|r| r.what) {
                    Some(Emote::Gasp) => pose.scale = vec2(0.94, 1.1),
                    Some(Emote::Facepalm) => pose.scale = vec2(1.05, 0.9),
                    Some(Emote::Laugh) => stands.x += (since * 30.0).sin() * 2.0,
                    _ if time - self.cloth.at < 3.0 || reaction.is_some() => stands.y -= size * 0.2 * (time as f32 * 7.0).sin().abs(),
                    _ => {}
                }
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
            art::paint_buddy(painter, d, stands, size, pose);
            if let Some(what) = reaction.map(|r| r.what) {
                if what == Emote::Facepalm {
                    let (eyes, reach) = art::eyes(d);
                    let at = pos2(stands.x + (eyes.x - 0.5) * size, stands.y - (1.0 - eyes.y) * size);
                    igloo_art::paint_paws(painter, at, reach * size * 1.15, art::glow_color(d.buddy.glow));
                }
                let words = match what {
                    Emote::Cheer => "Hooray!",
                    Emote::Gasp => "Oh!",
                    Emote::Laugh => "Ha ha",
                    Emote::Facepalm => "Oh no",
                };
                let galley = painter.layout_no_wrap(words.to_owned(), text(12.0 * k), kit::pal::warm_white());
                let size_of = galley.size() + vec2(10.0, 4.0) * k;
                let at = pos2((foot.x + size * 0.45).min(column.right() - size_of.x), foot.y - size * 0.95);
                let bubble = Rect::from_min_size(at, size_of);
                painter.rect_filled(bubble, 0, kit::look().ground);
                painter.rect_stroke(bubble, 0, Stroke::new(1.0, kit::accent()), egui::StrokeKind::Inside);
                painter.galley(bubble.min + vec2(5.0, 2.0) * k, galley, kit::pal::warm_white());
            }
        }
        let name = painter.layout_job(egui::text::LayoutJob::simple_singleline(face.pal.clone(), text_strong(13.0 * k), fade(kit::pal::warm_white())));
        let tag = face.standing.as_ref().map_or(0.0, |s| levels::rank_tag_width(painter, 16.0 * k, s) + 3.0);
        // The rank only where the whole name still fits after it.
        let mark = face.standing.as_ref().zip(face.buddy.as_ref().filter(|_| face.named)).map(|(s, d)| levels::rank_mark(painter, d.buddy.species, s, text_strong(13.0 * k), fade(kit::pal::warm_white())));
        let mark = mark.filter(|m| tag + m.width() + name.size().x <= column.width() - 6.0);
        let before = mark.as_ref().map_or(0.0, levels::RankMark::width);
        let room = column.width() - 6.0 - tag - before;
        let left = middle - (tag + before + room.min(name.size().x)) / 2.0;
        if let Some(standing) = &face.standing {
            levels::rank_tag(painter, pos2(left, name_line), 16.0 * k, standing);
        }
        let bar = mark.and_then(|m| m.paint(painter, pos2(left + tag, name_line)));
        levels::classified_hover(ui, bar);
        kit::paint::text_elided(painter, pos2(left + tag + before, name_line), &face.pal, text_strong(13.0 * k), fade(kit::pal::warm_white()), room);
        let (under, color) = if chair.show {
            (if column.width() < 140.0 { "For show".to_owned() } else { "Plays for show".to_owned() }, kit::pal::muted())
        } else {
            (face.owner.chars().take(12).collect(), if mine { kit::accent() } else { kit::pal::muted() })
        };
        centred(painter, pos2(middle, owner_line), &under, 10.0 * k, color, 0.14);
    }
}

/// The bet, and what the round brought, at the ordinary table.
fn stakes(answer: &Answer, chair: &Chair, gain: Option<i64>) -> Vec<Part> {
    let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
    let (bet, unit) = if chair.bet > 0 { (chair.bet, chair.unit) } else { (chair.past_bet, chair.past_unit) };
    let doubles: u32 = chair.hands.iter().map(|hand| 1 + u32::from(hand.doubled)).sum::<u32>().max(1);
    let staked = bet * doubles + chair.insured;
    let mut parts = Vec::new();
    if bet > 0 && !chair.show {
        let (words, shell) = if chair.fun { (format!("{staked} for fun"), false) } else { (rules::in_shells(staked.into(), unit).short(), true) };
        parts.push((words, kit::pal::amber(), shell));
    } else if dealt && !chair.show && chair.hands.is_empty() {
        parts.push(("NO BET".into(), kit::pal::muted(), false));
    }
    if let Some(gain) = gain.filter(|_| !chair.fun) {
        let sign = if gain > 0 { "+" } else if gain < 0 { "-" } else { "" };
        parts.push((format!("{sign}{}", if gain == 0 { "0".to_owned() } else { rules::in_shells(gain.unsigned_abs(), round_unit(answer, chair)).short() }), gain_color(gain), false));
    }
    parts
}

/// Shells a chip of the round on the felt: while betting, that is the last one.
fn round_unit(answer: &Answer, chair: &Chair) -> Shells {
    if answer.phase == Phase::Betting { chair.past_unit } else { chair.unit }
}

fn gain_color(gain: i64) -> Color32 {
    if gain > 0 { kit::pal::mint() } else if gain < 0 { kit::pal::muted() } else { kit::pal::text_body() }
}

/// How a round ended, framed in the felt's corner: a headline over a line.
fn result_box(painter: &Painter, room: Rect, title: &str, color: Color32, line: String) {
    // `room` is the felt over the Walrus's edge, so it says how big the felt is.
    let k = felt_scale((room.height() + 11.0) / 0.23);
    let wide = (room.width() - 16.0).min(300.0 * k);
    let lay = |size: f32| painter.layout_job(kit::spaced_job(&title.to_uppercase(), kit::mono_bold(size * k), color, 0.04));
    let title = lay(15.0 * (wide / lay(15.0).size().x).min(1.0));
    let line = painter.layout(line, text(11.0 * k), kit::pal::text(), wide);
    let size = vec2(title.size().x.max(line.size().x) + 16.0, title.size().y + line.size().y + 8.0);
    let frame = Rect::from_min_size(room.min, size);
    painter.rect_filled(frame, 0, kit::look().ground);
    painter.rect_filled(frame, 0, color.gamma_multiply(0.1));
    kit::paint::neon_rect(painter, frame, 1.5, color, 0.6);
    let at = frame.min + vec2(8.0, 4.0);
    let under = at + vec2(0.0, title.size().y);
    painter.galley(at, title, color);
    painter.galley(under, line, kit::pal::text());
}

/// The row of moves (insurance or even money first), the same at both
/// tables. `insurance`: its button and the line under it.
fn move_row(ui: &mut egui::Ui, round: &Round, asking: bool, insurance: (String, String), can: impl Fn(Play) -> bool) -> Option<Play> {
    let mut play = None;
    let wide = kit::move_width(ui, 5);
    kit::centred_row(ui, "moves", |ui| {
        ui.spacing_mut().item_spacing = vec2(space::S, space::S);
        if asking {
            let even = round.even_money();
            if kit::primary_button(ui, "No thanks", can(Play::Decline)) {
                play = Some(Play::Decline);
            }
            if even && kit::secondary_button(ui, "Even money", can(Play::EvenMoney)) {
                play = Some(Play::EvenMoney);
            }
            if !even && kit::secondary_button(ui, &insurance.0, can(Play::Insure)) {
                play = Some(Play::Insure);
            }
            return;
        }
        // The same order as at the solo table.
        for (label, p) in [("Double", Play::Double), ("Hit", Play::Hit), ("Stand", Play::Stand), ("Split", Play::Split), ("Surrender", Play::Surrender)] {
            if kit::move_button(ui, label, can(p), p == Play::Stand, wide) {
                play = Some(p);
            }
        }
    });
    if asking {
        let line = if round.even_money() { "Win your bet now, even if the Walrus has blackjack.".to_owned() } else { insurance.1 };
        ui.vertical_centered(|ui| words(ui, &line, kit::pal::text()));
    }
    play
}

/// How big the felt's words and boxes are, for its height.
pub(super) fn felt_scale(height: f32) -> f32 {
    (height / 500.0).clamp(1.0, 2.2)
}

/// A place for the felt on a page this wide with this much room under it:
/// as large as both allow, in the middle.
pub(super) fn place(ui: &mut egui::Ui, page: f32, room: f32) -> Rect {
    let height = room.min(page * 0.56).clamp(270.0, 1100.0);
    let width = page.min((height * 2.2).max(1100.0));
    let (row, _) = ui.allocate_exact_size(vec2(page, height), Sense::hover());
    Rect::from_min_size(pos2(row.center().x - width / 2.0, row.top()), vec2(width, height))
}

/// The widest card, no wider than `most`, at which `n` in `room` still each
/// show their rank: a large card's takes more of it than a small one's.
fn card_width(room: f32, n: usize, most: f32) -> f32 {
    let more = n.saturating_sub(1) as f32;
    let large = room / (1.0 + LARGE_STRIP * more);
    let wide = if large >= SMALL { large } else { (room - STRIP * more).min(SMALL - 1.0) };
    wide.min(most).max(20.0)
}

/// A card this tall.
fn card_size(height: f32) -> Vec2 {
    vec2(height * cards::CARD_SHAPE, height)
}

/// A card, or its back. Small ones show only rank and suit, so both are read.
pub(super) fn paint_card(painter: &Painter, rect: Rect, card: Option<Card>, aurora: bool, dim: bool) {
    let Some(card) = card else {
        return igloo_art::paint_card_back(painter, rect, aurora, Default::default());
    };
    if rect.width() >= SMALL {
        return cards::face_up(painter, rect, card, dim);
    }
    let color = igloo_art::suit_color(card.suit());
    let line = if dim { color.gamma_multiply(0.45) } else { color };
    painter.rect_filled(rect, 0, kit::look().ground);
    painter.rect_stroke(rect, 0, Stroke::new(1.2, line), egui::StrokeKind::Inside);
    let size = (rect.width() * 0.45).clamp(11.0, 13.0);
    painter.text(rect.min + vec2(2.0, 1.0), Align2::LEFT_TOP, card.face(), text_strong(size), if dim { kit::pal::muted() } else { kit::pal::warm_white() });
    let side = (rect.width() * 0.45).min(14.0);
    igloo_art::paint_suit(painter, Rect::from_min_size(rect.min + vec2(2.0, size + 6.0), Vec2::splat(side)), card.suit());
}

/// A total in a small box around a point.
fn total_box(painter: &Painter, at: Pos2, words: &str, color: Color32, k: f32) {
    let galley = painter.layout_no_wrap(words.to_owned(), mono(13.0 * k), kit::pal::warm_white());
    let rect = Rect::from_center_size(at, galley.size() + vec2(10.0, 4.0) * k);
    painter.rect_filled(rect, 0, kit::look().ground);
    painter.rect_stroke(rect, 0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() / 2.0, galley, kit::pal::warm_white());
}

impl FriendsTable {
    /// UI testing and debug pictures (`Cards::show_table`).
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn preview(&mut self, state: &str, igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        use crate::services::table::fake;
        if friends.others().len() < 5 {
            friends.make_up(5);
        }
        *self = FriendsTable::default();
        let own = buddy::of(settings.get()).buddy;
        settings.update(|s| {
            s.sign_in_ready = true;
            if s.account.is_none() {
                s.account = Some(banada_core::account::Me { key: "preview".into(), name: "Sammy".into(), avatar: None, approved: true, buddy: own, pick_key: String::new(), suggested_name: String::new(), keep: None, minecraft: None });
            }
        });
        if state == "live" {
            return;
        }
        let keys: Vec<String> = friends.others().iter().map(|f| f.key.clone()).collect();
        self.service = Service::fake(fake::new(state, &keys));
        // What this PC would be holding there.
        let held = match state {
            "asking" | "picking" | "ready" => Some(fake::ROUND),
            "split" => Some(fake::ROUND),
            "over" | "bonus" => Some(fake::DONE),
            _ => None,
        };
        igloo.update(|i| {
            i.shells = i.shells.max(Shells::from(if state == "split" { 940u32 } else { 1140 }));
            (i.held, i.last_paid, i.today.table_bonuses) = (held.map(|round| Held { round, shells: fake::BET, unit: Shells::from(1u32) }), 0, 0);
        });
        self.bet = if state == "betting" { 30 } else { 25 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::blackjack::Hand;
    use crate::services::friends::Friends;

    /// The page against the fake site, frame by frame, without a window.
    struct Rig {
        ctx: egui::Context,
        table: FriendsTable,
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
            let (mut settings, mut friends, mut table) = (super::super::tests::settings(), Friends::default(), FriendsTable::default());
            let mut igloo = Igloo::open(None, "x");
            table.preview(state, &mut igloo, &mut settings, &mut friends);
            igloo.update(|s| s.shells = 100u32.into());
            Rig { ctx, table, igloo, settings, notes: Notifications::default(), friends, time: 5.0 }
        }

        /// Frames until the site has answered and the cards lie there; what
        /// the last one says.
        fn settle(&mut self) -> String {
            let mut said = String::new();
            for _ in 0..200 {
                self.time += 0.1;
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 900.0))), time: Some(self.time), ..Default::default() };
                let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut Default::default() };
                let (table, friends, time) = (&mut self.table, self.friends.others(), self.time);
                let mut out = self.ctx.run_ui(input, |ui| {
                    table.poll(ui.ctx(), desk.igloo, desk.notes);
                    table.lay(ui, &desk, time);
                    table.show(ui, &mut desk, friends, false, time);
                });
                out.textures_delta.clear();
                said.clear();
                out.shapes.iter().for_each(|s| read(&s.shape, &mut said));
                std::thread::sleep(Duration::from_millis(3));
            }
            said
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
    fn someone_new_at_the_table_is_asked_about_once() {
        let mut rig = Rig::new("picking");
        rig.settle();
        assert!(!rig.table.stranger(rig.friends.others()));
        assert!(rig.table.stranger(&[]));
        assert!(!rig.table.stranger(&[]));
    }

    #[test]
    fn every_state_says_what_it_should() {
        for (state, want) in [
            ("empty", "TAKE A SEAT"),
            ("empty", "PLAY FOR THE POT"),
            ("seated", "PLAY FOR FUN"),
            ("betting", "BETS ARE OPEN"),
            ("asking", "NO THANKS"),
            ("picking", "STAND\n"),
            ("ready", "Ready. Waiting for Sam."),
            ("split", "SURRENDER"),
            ("over", "YOU WIN · +50 SHELLS"),
            ("bonus", "The whole table beat the Walrus: +5 for you."),
            ("full", "All five seats are taken. You can watch."),
            ("off", "The server is off right now."),
        ] {
            let said = Rig::new(state).settle();
            assert!(said.contains(want), "{state}: {want}: {said}");
        }
    }

    #[test]
    fn a_bet_is_held_before_it_goes_and_comes_back_paid() {
        let mut rig = Rig::new("seated");
        rig.settle();
        let desk_round = rig.table.service.answer().map(|a| a.round).unwrap_or(0);
        assert!(rig.igloo.update(|i| economy::table_bet(i, desk_round, 30, false)));
        rig.table.pending = Some(Pending { ask: Ask::Bet { round: desk_round, amount: 30, fun: false, salt: 0, unit: Default::default() }, more: 30 });
        let said = rig.settle();
        assert!(said.contains("You're in for 30 shells."), "{said}");
        assert_eq!((rig.igloo.get().shells, rig.igloo.get().held.map(|h| h.shells)), (70u32.into(), Some(30)));
    }

    /// A site that deals the player in alone the moment they bet, plays the
    /// round out and opens it. `rigged`: one of their cards is not the shoe's.
    fn honest_site(rigged: bool) -> crate::services::table::fake::Site {
        use banada_core::fair::{Played, Proof, Seated, Secret, Spot};
        use banada_core::{blackjack::Table, table::Settled};
        let secret = |round: u64| Secret::new([round as u8; 32]);
        let mut seats = vec![Chair::default(); SEATS];
        seats[2] = Chair { key: "me".into(), you: true, ..Chair::default() };
        let now = Answer { word: banada_core::hands::Word::Ok, rev: 1, round: 7, me: Some(2), seats, seal: Some(secret(7).seal(7)), ..Answer::default() };
        let now = std::sync::Mutex::new(now);
        std::sync::Arc::new(move |question| {
            let mut now = now.lock().unwrap_or_else(|e| e.into_inner());
            if let Err(Ask::Bet { round, amount, salt, .. }) = question {
                let seated = vec![Seated { seat: 2, bet: amount, salt: Some(salt) }];
                let (a, b) = secret(round).seeds(round, &seated);
                let (mut shoe, walrus) = (Table::shuffled(a), Table::shuffled(b));
                let mut spot = Spot::deal(amount, &mut shoe, &walrus).expect("a bet within the limits");
                let mut plays = Vec::new();
                for beat in 0..3 {
                    if spot.playing() && spot.asks() == (beat == 0) {
                        let play = if beat == 0 { Play::Decline } else { Play::Stand };
                        plays.push(Played { beat, seat: 2, play });
                        spot.play(&mut shoe, play);
                    }
                }
                let dealt = spot.table.round.clone().expect("dealt");
                let chair = &mut now.seats[2];
                (chair.past_bet, chair.hands, chair.gain) = (amount, dealt.hands.clone(), Some(dealt.gain().shells));
                if rigged {
                    chair.hands[0].cards[0].0 = (chair.hands[0].cards[0].0 + 1) % 52;
                }
                now.walrus = dealt.dealer;
                now.owed = vec![Settled { round, staked: spot.staked, back: spot.back, bonus: false, at: 0 }];
                now.proof = Some(Proof { round, seal: secret(round).seal(round), secret: banada_core::update::to_hex(&secret(round).open()), seats: seated, plays });
                (now.over, now.round, now.seal) = (true, round + 1, Some(secret(round + 1).seal(round + 1)));
                now.rev += 1;
            }
            if let Err(Ask::Got { round }) = question {
                now.owed.retain(|s| s.round != round);
                now.rev += 1;
            }
            if question == Ok(Some(now.rev)) {
                drop(now);
                std::thread::sleep(Duration::from_millis(5));
                return Err(Problem::SiteOff);
            }
            Ok(now.clone())
        })
    }

    /// Press "Bet" for the answer on screen.
    fn press(rig: &mut Rig, amount: u32) {
        let answer = rig.table.service.answer().cloned().expect("a table");
        let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: true, village: &mut Default::default() };
        let table = &mut rig.table;
        let mut out = rig.ctx.run_ui(Default::default(), |ui| table.place(ui, &mut desk, &answer, amount, false));
        out.textures_delta.clear();
    }

    #[test]
    fn a_round_bet_on_is_checked_against_the_seal_once() {
        for rigged in [false, true] {
            let mut rig = Rig::new("seated");
            rig.table.service = Service::fake(honest_site(rigged));
            let said = rig.settle();
            assert!(said.contains("Cards sealed ") && !said.contains("Checked:"), "{said}");
            press(&mut rig, 30);
            let promise = rig.table.promise.expect("kept");
            assert_eq!((promise.round, promise.seat, promise.bet), (7, 2, 30));
            let said = rig.settle();
            let (yes, no) = ("Checked: these cards match the seal", "This round's cards don't match the seal");
            assert_eq!((said.contains(yes), said.contains(no)), (!rigged, rigged), "{said}");
            assert!(said.contains("Cards sealed "), "the next round's: {said}");
            rig.settle();
            let save = rig.igloo.get();
            assert_eq!((save.stats.proven.rounds, save.stats.proven.broken, save.proofs.len()), (1, u32::from(rigged), 1), "once");
            assert_eq!((save.proofs[0].promise, save.proofs[0].broken.is_some()), (promise, rigged));
            assert!(rig.table.promise.is_none() && save.held.is_none());
        }
    }

    #[test]
    fn without_a_promise_nothing_is_claimed() {
        // As after a restart in the middle of a round: the bet is held, and
        // what was promised about it is gone.
        let mut rig = Rig::new("seated");
        rig.table.service = Service::fake(honest_site(false));
        rig.settle();
        press(&mut rig, 30);
        rig.table.promise = None;
        let said = rig.settle();
        assert!(!said.contains("Checked:") && !said.contains("match the seal"), "{said}");
        let save = rig.igloo.get();
        assert_eq!((save.stats.proven.rounds, save.proofs.len(), save.held), (0, 0, None));
    }

    #[test]
    fn a_round_that_is_never_opened_couldnt_be_checked() {
        let mut rig = Rig::new("kept-back");
        let site = honest_site(false);
        rig.table.service = Service::fake(std::sync::Arc::new(move |question| site(question).map(|a| Answer { proof: None, ..a })));
        rig.settle();
        press(&mut rig, 30);
        let said = rig.settle();
        assert!(said.contains("This round couldn't be checked"), "{said}");
        let save = rig.igloo.get();
        assert_eq!((save.stats.proven.rounds, save.stats.proven.broken, save.stats.proven.unchecked, save.proofs.len()), (0, 0, 1, 0));
    }

    #[test]
    fn another_pc_that_bet_first_accuses_nobody() {
        let mut rig = Rig::new("two-pcs");
        let site = honest_site(false);
        // The site took the other PC's bet: another salt, the same shells.
        rig.table.service = Service::fake(std::sync::Arc::new(move |question| {
            site(match question {
                Err(Ask::Bet { round, amount, fun, salt, unit }) => Err(Ask::Bet { round, amount, fun, salt: salt ^ 1, unit }),
                other => other,
            })
        }));
        rig.settle();
        press(&mut rig, 30);
        let said = rig.settle();
        assert!(said.contains("couldn't be checked") && !said.contains("don't match"), "{said}");
        assert_eq!((rig.igloo.get().stats.proven.broken, rig.igloo.get().stats.proven.unchecked), (0, 1));
    }

    #[test]
    fn a_finished_round_is_paid_once_and_told() {
        let mut rig = Rig::new("bonus");
        rig.settle();
        // 100, plus 100 back and the bonus; 50 were already held.
        assert_eq!((rig.igloo.get().shells, rig.igloo.get().held, rig.igloo.get().last_paid), (205u32.into(), None, 99));
        assert!(rig.table.service.answer().is_some_and(|a| a.owed.is_empty()), "the site was told");
        let t = &rig.igloo.get().stats.twentyone.friends;
        assert_eq!((t.rounds, t.put.up_to_u32(), t.back.up_to_u32()), (1, 50, 100), "once, by the site's sums");
    }

    #[test]
    fn ten_minutes_without_the_site_gives_the_bet_back() {
        let mut rig = Rig::new("off");
        rig.igloo.update(|s| s.held = Some(crate::games::save::Held { round: 7, shells: 40, unit: Default::default() }));
        rig.table.heard = Instant::now().checked_sub(GIVE_UP).expect("a PC that has been on a while");
        // A PC just woken tries a few times before it gives up.
        rig.settle();
        assert_eq!(rig.igloo.get().shells, 100);
        for _ in 0..TRIES {
            rig.table.service.retry();
            rig.settle();
        }
        assert_eq!((rig.igloo.get().shells, rig.igloo.get().held, rig.igloo.get().last_paid), (140u32.into(), None, 7));
    }

    #[test]
    fn leaving_in_a_round_says_so_once() {
        let mut rig = Rig::new("picking");
        rig.settle();
        rig.table.left();
        rig.table.poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
        assert_eq!(rig.notes.newest_first().count(), 1);
        // Back again: the seat is taken back.
        let said = rig.settle();
        assert!(rig.table.service.answer().and_then(Answer::mine).is_some_and(|c| !c.away), "{said}");
        rig.table.left();
        rig.table.poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
        assert_eq!(rig.notes.newest_first().count(), 1);
    }

    #[test]
    fn cards_come_out_right_to_left_and_the_walrus_last() {
        let hand = |cards: &[u8]| Hand { cards: cards.iter().copied().map(Card).collect(), doubled: false, done: false, outcome: None };
        let chair = |cards: &[u8]| Chair { hands: if cards.is_empty() { vec![] } else { vec![hand(cards)] }, ..Chair::default() };
        let mut answer = Answer { phase: Phase::Picking, round: 1, seats: vec![chair(&[1, 2]), chair(&[]), chair(&[7, 20]), chair(&[]), chair(&[3, 4])], walrus: vec![Card(9)], ..Answer::default() };
        let mut cloth = Cloth::default();
        let order = |cloth: &mut Cloth, answer: &Answer| {
            cloth.reconcile(answer);
            std::iter::from_fn(|| {
                let next = cloth.next(answer)?;
                cloth.put(answer, next);
                Some(next.map(|(whose, i)| (whose.map(|w| w.0), i)))
            })
            .collect::<Vec<_>>()
        };
        let c = |seat, i| Some((Some(seat), i));
        let w = |i| Some((None, i));
        assert_eq!(order(&mut cloth, &answer), [c(4, 0), c(2, 0), c(0, 0), w(0), c(4, 1), c(2, 1), c(0, 1), w(1)]);
        // A split moves one card over; then a card each, right to left.
        answer.seats[2].hands = vec![hand(&[7, 30]), hand(&[20, 31])];
        answer.seats[0].hands = vec![hand(&[1, 2, 5])];
        assert_eq!(order(&mut cloth, &answer), [c(2, 1), c(2, 1), c(0, 2)]);
        // The end: the hidden card turns over, then it draws.
        (answer.phase, answer.over, answer.round) = (Phase::Betting, true, 2);
        answer.walrus = vec![Card(9), Card(1), Card(2)];
        assert_eq!(order(&mut cloth, &answer), [None, w(2)]);
        // The next deal starts on an empty table.
        (answer.phase, answer.over) = (Phase::Picking, false);
        answer.walrus.truncate(1);
        assert_eq!(order(&mut cloth, &answer).len(), 3 + 4 + 2 + 2);
    }
}
