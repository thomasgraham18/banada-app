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
    blackjack::{self as rules, Card, Hand, Outcome, Round, Stake},
    fair::{self, Promise},
    hands::{Play, Word},
    table::{Answer, Ask, Chair, Emote, Phase, ASK_SECS, BET_SECS, BONUS_A_DAY, BONUS_SHELLS, MAX_BET, MIN_BET, PICK_SECS, REACT_EVERY_MS, REACT_SHOW_MS, SEATS},
};
use banada_ui::igloo_art::Walrus;

use super::{
    cards::{self, board, Bet, Money, Press, BEAT, REST, SKIP_AFTER, SLIDE, SPLIT_STANDS, STANDS, WALRUS_BEAT},
    *,
};
mod felt;
mod pot;
pub(super) use pot::PotTable;
use felt::{gain_color, Felt, MoveWords, Part};

use crate::{
    games::{economy, save::{Held, Kept}, stats},
    services::table::{Problem, Service},
    shell::{
        buddy::{lineup, tale},
        games::tabletop::{self as top, Action, Stage, Type},
    },
};

/// Nothing from the site for this long, and what is held comes back.
const GIVE_UP: Duration = Duration::from_secs(10 * 60);
/// ...and it was asked this often in vain: a PC that slept tries first.
const TRIES: usize = 3;
const CHIPS: [u32; 3] = [5, 25, 100];
/// What "Play for fun" bets if nothing was picked.
const FUN_BET: u32 = 25;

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
    bet: Bet,
    sides: cards::SideBets,
    /// The finished round whose result stands, and since when.
    stood: Option<(u64, f64)>,
    /// The finished round that has had its moment (or was over before the
    /// page saw it): its cards are off the table.
    cleared: Option<u64>,
    /// The four reactions are out.
    reacting: bool,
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
            bet: Bet::of(25),
            sides: Default::default(),
            stood: None,
            cleared: None,
            reacting: false,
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
    Round { stake: Stake::Shells(bet), dealer: answer.walrus.clone(), hands: chair.hands.clone(), asks: chair.asks, insured: chair.insured, sides: Vec::new() }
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
        (self.cloth, self.purse, self.stood, self.reacting) = (Cloth::default(), None, None, false);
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
        // Over before the page saw it: the table is ready for bets.
        if !self.cloth.looked && answer.over {
            self.cleared = Some(answer.round);
        }
        self.cloth.lay(ui, answer, desk.moves, time);
        if !self.cloth.busy(answer) || self.purse.is_none() {
            self.purse = Some(desk.igloo.get().shells);
        }
    }

    /// The finished round's result stands for its moment. True once it has had
    /// it, or there is none.
    fn result_stands(&mut self, ui: &egui::Ui, answer: &Answer, busy: bool, time: f64) -> bool {
        if !answer.over || busy {
            self.stood = None;
            return !answer.over;
        }
        if self.cleared == Some(answer.round) {
            return true;
        }
        let since = self.stood.filter(|s| s.0 == answer.round).map_or(time, |s| s.1);
        self.stood = Some((answer.round, since));
        let split = answer.mine().is_some_and(|c| c.hands.len() > 1);
        let left = if split { SPLIT_STANDS } else { STANDS } - (time - since);
        if left <= 0.0 {
            self.cleared = Some(answer.round);
            ui.ctx().request_repaint();
        } else {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
        }
        left <= 0.0
    }

    /// The table takes all of `ui`: the page's top row is over it.
    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], crown: bool, time: f64) -> Option<Nav> {
        let Some(answer) = self.service.answer().cloned() else {
            let rect = ui.available_rect_before_wrap();
            return top::on_page(ui, rect, top::PAGE, "friends-away", |ui, page| match self.service.problem() {
                Some(problem) => self.trouble(ui, page, problem),
                None => {
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        top::say(ui, page, "Looking for the table.", 18.0, kit::pal::text_body());
                    });
                    None
                }
            });
        };
        let mut rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        let mut nav = None;
        if let Some(problem) = self.service.problem() {
            let page = Stage::page(ui.ctx(), rect, top::PAGE);
            let high = page.len(96.0);
            let strip = Rect::from_min_size(rect.min, vec2(rect.width(), high)).shrink2(vec2(kit::PAGE_MARGIN_X, 0.0));
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt("trouble").max_rect(strip));
            nav = self.trouble(&mut child, &page, problem);
            rect.min.y += high + 4.0;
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
        let says = self.walrus(ui, desk, &answer, friends, time);
        let busy = self.cloth.busy(&answer);
        let had = self.result_stands(ui, &answer, busy, time);
        // Between rounds, with nothing left to show: the bets.
        let bare = answer.phase == Phase::Betting && !busy && had;
        let (cloth, reactions) = (std::mem::take(&mut self.cloth), self.reactions);
        let stage = felt::stage_in(ui.ctx(), rect);
        let felt = Felt { stage, cloth: &cloth, reactions: &reactions, moves: desk.moves, aurora: desk.igloo.get().uses(Item::CardBacks), time, bare };
        let face = if bare { Walrus::Calm } else { walrus_face(&cloth, &answer, busy) };
        felt.walrus(ui, face, &says);
        felt.walrus_cards(ui, &answer);
        felt.seats(ui, &answer, &faces, &|chair, gain| stakes(&answer, chair, gain, bare));
        if answer.me.is_some() {
            self.mine(ui, &felt, desk, &answer, &faces, time);
        } else {
            nav = self.watching(ui, &felt, &answer, &faces).or(nav);
        }
        if answer.over && !busy && !bare {
            self.result(ui, &felt, desk, &answer);
            // A press hurries it away.
            if self.stood.is_some_and(|s| time - s.1 >= SKIP_AFTER) && cards::hurried(ui, rect) {
                self.cleared = Some(answer.round);
                ui.ctx().request_repaint();
            }
        }
        if !busy {
            self.fair(ui, &felt, &answer);
        }
        self.cloth = cloth;
        if answer.left_ms > 0 {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        nav
    }

    /// What the Rules panel says about the deal: the way the cards come, and
    /// the seal on the coming round.
    pub(super) fn rules_words(&self) -> Vec<String> {
        let mut words = vec!["Cards come out right to left, Mr. Walrus last.".to_owned()];
        if let Some(seal) = self.service.answer().filter(|a| a.phase == Phase::Betting).and_then(|a| a.seal) {
            let seal = seal.to_string();
            words.push(format!("Cards sealed {}…", &seal[..4]));
        }
        words.push("Mr. Walrus's part of the shuffle is locked in before anyone bets, and every player's PC adds its own. Afterwards your PC checks the cards.".to_owned());
        words
    }

    fn trouble(&mut self, ui: &mut egui::Ui, page: &Stage, problem: Problem) -> Option<Nav> {
        let line = match problem {
            Problem::SignedOut => "Sign in with Discord to sit at the friends' table. You can do that in Settings.",
            Problem::NotLetIn => "You're signed in, but not let in yet. This opens once you are.",
            Problem::NoCard => "Friends can't see your buddy, so it has no seat. Turn \"Who uses Banada\" back on in Settings.",
            Problem::SiteOff => "The server is off right now. A bet of yours comes back.",
            Problem::TooOld => "The server needs an update before this works.",
            Problem::TooMany => "Too many tries just now. Give it a minute.",
            Problem::Trouble => "Something went wrong at the server.",
        };
        let mut nav = None;
        top::column(ui, page, 720.0, |ui| {
            top::say(ui, page, line, 17.0, kit::pal::text());
            top::say(ui, page, "Solo works as always.", 15.0, kit::pal::muted());
            kit::centred_row(ui, "friends-trouble", |ui| {
                if matches!(problem, Problem::SignedOut | Problem::NoCard) && top::button(ui, page, "Open Settings", "", top::Weight::Other, true, 190.0, false) {
                    nav = Some(Nav::Go(Page::Settings));
                }
                if problem != Problem::SignedOut && top::button(ui, page, "Try again", "", top::Weight::Other, true, 190.0, false) {
                    self.service.retry();
                    ui.ctx().request_repaint();
                }
            });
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
            Some(f) => Face { buddy: Some(Dressed { crown: f.crown || f.night_crown, star: f.night_crown, ..Dressed::from_card(&f.card) }), pal: f.card.name.clone(), owner: lineup::owner(f).to_owned(), standing: f.card.shown(f.standing), named: true },
            None => Face { buddy: None, pal: "A buddy".into(), owner: "A friend".into(), standing: None, named: false },
        })
    }

    // ------------------------------------------------------------ Table ---

    /// Mr. Walrus keeps quiet here but, once a visit while the bets go down,
    /// about a friend's buddy.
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
            None => String::new(),
        }
    }

    /// The seal's small word at the foot of the table, and what became of the
    /// last round beside it.
    fn fair(&self, ui: &egui::Ui, felt: &Felt, answer: &Answer) {
        let s = &felt.stage;
        let painter = ui.painter();
        let y = s.pick(882.0, 615.0);
        let right = s.at(s.cx() + s.span() / 2.0, y);
        let fair = top::words(painter, right, Align2::RIGHT_CENTER, s.len(160.0), "Fair deal", &Type::label(s, 14.0), kit::pal::cyan());
        painter.hline(fair.x_range(), fair.bottom(), Stroke::new(1.0, kit::pal::cyan().gamma_multiply(0.5)));
        ui.interact(fair.expand(4.0), ui.scope_id().with("fair"), Sense::hover())
            .on_hover_text(self.rules_words().join("\n"))
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Fair deal"));
        let (words, color, loud) = match self.verdict.filter(|v| v.0 == answer.round) {
            Some((_, Some(true))) => ("Checked: these cards match the seal", kit::pal::mint(), false),
            Some((_, Some(false))) => ("This round's cards don't match the seal", kit::pal::amber(), true),
            Some((_, None)) => ("This round couldn't be checked", kit::pal::muted(), false),
            None => return,
        };
        let style = if loud { Type::strong(s, 17.0) } else { Type::body(s, 15.0) };
        let at = pos2(fair.left() - s.len(20.0).max(14.0), right.y);
        let r = top::words(painter, at, Align2::RIGHT_CENTER, s.len(560.0), words, &style, color);
        if loud {
            painter.rect_stroke(r.expand2(vec2(6.0, 1.0)), kit::radius::BUTTON, Stroke::new(1.5, color), egui::StrokeKind::Outside);
        }
        top::named(ui, r, words);
    }

    /// How it ended: your headline, and what the whole table did.
    fn result(&self, ui: &egui::Ui, felt: &Felt, desk: &Desk, answer: &Answer) {
        let s = &felt.low();
        let mine = answer.mine().filter(|c| !c.hands.is_empty());
        let mut words = match mine {
            Some(chair) => {
                let round = round_of(chair, answer);
                // The hand's own: the side bets have their lines.
                let gain = chair.gain.unwrap_or(0) - chair.sides.iter().map(|s| s.gain()).sum::<i64>();
                let natural = round.hands.len() == 1 && rules::natural(&round.hands[0].cards) && gain > 0;
                let unit = round_unit(answer, chair);
                let amount = rules::in_shells(gain.unsigned_abs(), unit).short();
                let title = match gain {
                    1.. if chair.fun => "You win, for fun".to_owned(),
                    1.. if natural => format!("Blackjack! You win {amount}"),
                    1.. => format!("You win {amount}"),
                    0 => "Push".to_owned(),
                    _ if chair.fun => "Walrus wins, for fun".to_owned(),
                    _ => "Walrus wins".to_owned(),
                };
                let sentence = cards::result_lines(&round, Money { unit, play: false }).join(" ");
                Some((title, sentence, gain_color(gain)))
            }
            None => answer.bonus.then(|| ("All ahead".to_owned(), String::new(), kit::pal::mint())),
        };
        if let Some((_, sentence, _)) = words.as_mut().filter(|_| answer.bonus) {
            let had = desk.igloo.get().today.table_bonuses >= BONUS_A_DAY && mine.is_some();
            let extra = if had { " You've had today's three." } else { "" };
            // Each is paid what their own village makes it.
            let bonus = economy::worth(desk.igloo.get(), economy::TABLE_BONUS_MINUTES, BONUS_SHELLS);
            let said = format!("The whole table beat the Walrus: +{} for you.{extra}", bonus.words());
            *sentence = format!("{sentence} {said}").trim().to_owned();
        }
        if let Some((title, sentence, color)) = words {
            board::result_words(ui, s, &title, &sentence, color, 1.0);
        }
    }

    // ------------------------------------------------------------- You ---

    /// Your part of the table: buddy, cards, bet, and what you can do.
    fn mine(&mut self, ui: &mut egui::Ui, felt: &Felt, desk: &mut Desk, answer: &Answer, faces: &[Option<Face>], time: f64) {
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else { return };
        let s = felt.low();
        let cloth = felt.cloth;
        let busy = cloth.busy(answer);
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        felt.my_buddy(ui, answer, faces[seat].as_ref(), !felt.bare && answer.over && !busy && chair.gain.is_some_and(|g| g > 0));
        self.reactions(ui, &s, felt.bare, time);
        if felt.bare {
            if chair.bet == 0 {
                self.bets(ui, felt, desk, answer, time);
            } else {
                self.in_for(ui, felt, answer, chair);
            }
            return;
        }
        let unit = if chair.bet > 0 { chair.unit } else { chair.past_unit };
        let amount = |chips: u32| if chair.fun { chips.to_string() } else { rules::in_shells(chips.into(), unit).short() };
        let bet = if chair.bet > 0 { chair.bet } else { chair.past_bet };
        let split = cloth.hands[seat].len() > 1;
        felt.my_hands(ui, answer, &|hand| (bet > 0).then(|| format!("bet {}", amount(bet * if hand.doubled { 2 } else { 1 }))));

        let over = answer.over && !busy;
        let laid = cloth.hands[seat].first().map_or(0, Vec::len);
        if cloth.hands[seat].len() == 1 && laid >= 2 {
            if let Some(words) = cards::side_won(&chair.sides, over, &amount) {
                board::side_badge(ui, &s, &words);
            }
        }
        // What is on the line, at the right.
        if bet > 0 && !chair.hands.is_empty() && !(s.small && cloth.hands[seat].len() > 2) {
            let doubles: u32 = chair.hands.iter().map(|h| 1 + u32::from(h.doubled)).sum();
            let staked = bet * doubles + chair.insured;
            let mut under = Vec::new();
            // The hand's own result: the side bets have their lines.
            let beside: i64 = chair.sides.iter().map(|s| s.gain()).sum();
            match chair.gain.filter(|_| over).map(|g| g - beside) {
                Some(1..) => under.push(("won".to_owned(), kit::pal::mint())),
                Some(0) => under.push(("bet back".to_owned(), kit::pal::muted())),
                Some(_) => under.push(("lost".to_owned(), kit::pal::coral())),
                None if split => under.push((format!("on all {} hands", chair.hands.len()), kit::pal::muted())),
                None => {
                    let win = gain_if(bet, chair.hands.first().is_some_and(|h| h.doubled), Outcome::Win);
                    under.push((format!("win +{}", amount(win.unsigned_abs() as u32)), kit::pal::mint()));
                }
            }
            if chair.insured > 0 && !answer.over {
                under.push((format!("insurance {}", amount(chair.insured)), kit::pal::muted()));
            }
            if laid >= 2 {
                under.extend(cards::side_lines(&chair.sides, over, &amount));
            }
            board::bet_column(ui, &s, &amount(staked), &under, (cloth.hands[seat].len() == 1).then_some(laid));
        }

        if dealt && !answer.over {
            if let Some((said, part, secs)) = self.clock(answer) {
                board::clock(ui, &s, board::hand_clock_y(&s, chair.hands.len() > 1), part, secs, &said);
            }
        }

        let waiting = self.pending.is_some() || self.service.posting();
        let rested = time - cloth.mine_at >= REST;
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_secs_f64((REST - (time - cloth.mine_at)).max(0.0)));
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
        let say = |words: &str| board::waiting(ui, &s, words);
        match answer.phase {
            Phase::Betting => {}
            Phase::Asking | Phase::Picking if chair.hands.is_empty() => say("You sit this one out. Bets open when the round ends."),
            Phase::Asking | Phase::Picking if chair.ready => say(&format!("Ready.{slow}")),
            Phase::Asking if !chair.asks => say(&format!("Waiting for the others.{slow}")),
            Phase::Picking if chair.active().is_none() => say(&format!("Your hand is done.{slow}")),
            Phase::Asking | Phase::Picking if cloth.lies(answer, seat) => self.picks(ui, felt, desk, answer, chair, !waiting && rested),
            _ => {}
        }
    }

    /// The bet is in: what it is, and when the cards come.
    fn in_for(&self, ui: &mut egui::Ui, felt: &Felt, answer: &Answer, chair: &Chair) {
        let s = felt.low();
        let amount = if chair.fun { chair.bet.to_string() } else { rules::in_shells(chair.bet.into(), chair.unit).short() };
        let win = gain_if(chair.bet, false, Outcome::Win).unsigned_abs();
        let line = if chair.fun { "for fun, no shells move".to_owned() } else { format!("win +{}", rules::in_shells(win, chair.unit).short()) };
        let table = board::Board { several: true, title: "You're in", amount: &amount, line: &line, chips: None, sides: None };
        board::board(ui, &s, &table, felt.moves);
        self.betting_clock(ui, &s, board::bet_clock_y(&s), answer);
        let beside: u32 = chair.sides.iter().map(|s| s.chips).sum();
        let bet = match beside {
            _ if chair.fun => "You're in for fun.".to_owned(),
            0 => format!("You're in for {} shells.", rules::in_shells(chair.bet.into(), chair.unit).words()),
            n => format!("You're in for {} shells, and {} on the side.", rules::in_shells(chair.bet.into(), chair.unit).words(), rules::in_shells(n.into(), chair.unit).words()),
        };
        let when = if others_to_bet(answer) { "Cards come when everybody has bet, or when the time is up." } else { "The cards are on their way." };
        board::waiting(ui, &s, &format!("{bet} {when}"));
    }

    fn betting_clock(&self, ui: &egui::Ui, s: &Stage, y: f32, answer: &Answer) {
        if let Some((said, part, secs)) = self.clock(answer) {
            board::clock(ui, s, y, part, secs, &said);
        }
    }

    /// The clock's words and how much of it is left.
    fn clock(&self, answer: &Answer) -> Option<(String, f32, u64)> {
        let left = self.service.left_ms();
        if left == 0 {
            return None;
        }
        let (title, all) = match answer.phase {
            Phase::Betting => ("Bets are open", BET_SECS),
            Phase::Asking => ("Insurance", ASK_SECS),
            _ => ("Everyone picks now", PICK_SECS),
        };
        // Cards still being laid have their own time, on top of the clock's.
        let part = (left as f32 / (all * 1000) as f32).min(1.0);
        let secs = left.div_ceil(1000).min(all);
        Some((format!("{title} · {secs} {}", if secs == 1 { "second" } else { "seconds" }), part, secs))
    }

    fn watching(&mut self, ui: &mut egui::Ui, felt: &Felt, answer: &Answer, faces: &[Option<Face>]) -> Option<Nav> {
        let s = felt.low();
        let there: Vec<String> = answer.seats.iter().zip(faces).filter(|(c, _)| !c.show && !c.gone).filter_map(|(_, f)| Some(f.as_ref()?.owner.clone())).collect();
        let who = match there.len() {
            0 => "Nobody is at the table yet.".to_owned(),
            1 => format!("{} is at the table.", there[0]),
            _ => format!("{} are at the table.", listed(&there)),
        };
        if felt.bare {
            self.betting_clock(ui, &s, board::watch_clock_y(&s), answer);
        } else if !answer.over {
            if let Some((said, part, secs)) = self.clock(answer) {
                board::clock(ui, &s, board::hand_clock_y(&s, false), part, secs, &said);
            }
        }
        let free = answer.seats.iter().any(|c| c.key.is_empty() || c.show || c.gone);
        let line = if free { who } else { format!("All five seats are taken. You can watch. {who}") };
        if felt.bare || !free {
            let r = top::paragraph(ui.painter(), s.mid(0.0, s.pick(500.0, 330.0)), Align2::CENTER_TOP, s.len(s.pick(760.0, 620.0)), 2, &line, &Type::body(&s, s.pick(20.0, 14.0)), kit::pal::text());
            top::named(ui, r, &line);
        }
        if free {
            let seat = ui.add_enabled_ui(!self.service.posting(), |ui| board::coral(ui, &s, "Take a seat", "and bet on the next round", None, felt.moves)).inner;
            if seat {
                self.service.send(Ask::Sit { seat: None });
                ui.ctx().request_repaint();
            }
        }
        let rect = s.centred(0.0, s.pick(770.0, 530.0), s.pick(360.0, 320.0), s.pick(60.0, 52.0));
        let pot = Action::new("Play for the pot", "ten rounds against each other, for shells", kit::pal::cyan());
        top::action_button(ui, &s, rect, &pot, felt.moves).then_some(Nav::Go(Page::GameNight))
    }

    /// The betting screen: chips, Max, Undo, Clear, the coral Bet and "Play
    /// for fun".
    fn bets(&mut self, ui: &mut egui::Ui, felt: &Felt, desk: &mut Desk, answer: &Answer, time: f64) {
        let s = felt.low();
        let shells = desk.igloo.get().shells;
        let unit = economy::bet_unit(desk.igloo.get());
        let most = rules::chips_in(shells, unit).min(MAX_BET);
        // Something still held is about to be settled or given back.
        let free = desk.igloo.get().held.is_none() && self.pending.is_none() && !self.service.posting() && time - felt.cloth.at >= REST;
        if !free {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        let last = answer.mine().filter(|c| c.past_bet > 0 && !c.fun).map(|c| (c.past_bet, c.past_unit));
        if let Some((n, then)) = last {
            self.bet.remember(n, then);
        }
        self.bet.at(unit, most);
        let takes = answer.side_bets;
        if let Some(chair) = answer.mine().filter(|c| c.past_bet > 0 && !c.fun) {
            self.sides.remember(cards::side_chips(&chair.sides), chair.past_unit);
        }
        self.sides.at(unit);
        let affords = rules::chips_in(shells, unit);
        self.sides.keep_within(affords.saturating_sub(self.bet.n));
        let beside = if takes { self.sides.total() } else { 0 };
        let n = self.bet.n;
        let worth = |chips: u32| rules::in_shells(chips.into(), unit).short();
        // Only if the shells are really the same.
        let same = last.is_some_and(|(was, then)| rules::in_shells(was.into(), then) == rules::in_shells(n.into(), unit));
        let win = format!("win +{}", worth(gain_if(n, false, Outcome::Win).unsigned_abs() as u32));
        let line = match n {
            0 => "click a chip to add it to your bet".to_owned(),
            _ if same => format!("same as last time · {win}"),
            _ => win,
        };
        let chips = CHIPS.map(|chip| board::Chip { value: chip, face: worth(chip), name: format!("Add {} shells to the bet", worth(chip)), fits: n + chip <= most.min(affords.saturating_sub(beside)) });
        let max = most.min(affords.saturating_sub(beside));
        let chips = board::Chips { list: chips, max: worth(max), max_on: max >= MIN_BET && n != max, undo: self.bet.can_undo(), clear: n > 0 || beside > 0 };
        let amount = worth(n);
        let sides = takes.then(|| self.sides.pills(Some(affords.saturating_sub(n)), &worth));
        let table = board::Board { several: true, title: "Place your bet", amount: &amount, line: &line, chips: Some(chips), sides };
        let press = board::board(ui, &s, &table, felt.moves);
        self.betting_clock(ui, &s, board::bet_clock_y(&s), answer);

        let fun = if n < MIN_BET { FUN_BET } else { n };
        let button = board::low_place(ui, &s, true);
        let (gap, wide) = s.pick((14.0, 130.0), (10.0, 112.0));
        let rect = Rect::from_min_size(pos2(button.right() + s.len(gap), button.top() + s.len(4.0)), vec2(s.len(wide), button.height() - s.len(8.0)));
        let a = Action::new("Play for fun", "no shells", kit::pal::cyan());
        if ui.add_enabled_ui(free, |ui| top::action_button(ui, &s, rect, &a, felt.moves)).inner {
            self.place(ui, desk, answer, fun, [0; 3], true);
            return;
        }
        let name = match beside {
            0 => format!("Bet {}", worth(n.max(MIN_BET))),
            side => format!("Bet {} + {}", worth(n.max(MIN_BET)), worth(side)),
        };
        let line = if others_to_bet(answer) { "cards come when all bet, or time is up" } else { "cards come right away" };
        let limits = format!("bet {} to {}", worth(MIN_BET), worth(MAX_BET));
        let cant = match n {
            n if n < MIN_BET => Some(limits.as_str()),
            n if affords < n + beside => Some("not enough shells"),
            _ => None,
        };
        if ui.add_enabled_ui(free, |ui| board::low_coral(ui, &s, true, &name, line, cant, felt.moves)).inner {
            self.bet.chose();
            let sides = if takes { self.sides.chips() } else { [0; 3] };
            self.place(ui, desk, answer, n, sides, false);
            return;
        }
        match press {
            Some(Press::Chip(chip)) => self.bet.set(n + chip),
            Some(Press::Max) => self.bet.set(most),
            Some(Press::Undo) => self.bet.undo(CHIPS),
            Some(Press::Clear) => {
                self.bet.set(0);
                self.sides.clear();
            }
            Some(Press::Side(i)) => {
                self.sides.press(i, affords.saturating_sub(n));
                ui.ctx().request_repaint();
                return;
            }
            None => return,
        }
        self.bet.chose();
        ui.ctx().request_repaint();
    }

    /// Put a bet down: held and saved first, sent by `poll`.
    fn place(&mut self, ui: &egui::Ui, desk: &mut Desk, answer: &Answer, amount: u32, sides: [u32; 3], fun: bool) {
        let round = answer.round;
        let all = amount + sides.iter().sum::<u32>();
        if desk.igloo.update(|i| economy::table_bet(i, round, all, fun)) {
            // This PC's share of the shuffle, picked after seeing the seal.
            let mut bytes = [0; 8];
            let salt = getrandom::fill(&mut bytes).map_or(0, |()| u64::from_le_bytes(bytes));
            // Without a seal or a salt of our own, nothing is claimed.
            self.promise = answer.seal.zip(answer.me).filter(|_| salt != 0).map(|(seal, seat)| Promise { round, seal, seat: seat as u8, bet: amount, salt });
            let unit = desk.igloo.get().held.map_or(Shells::ZERO, |h| h.unit);
            let ask = Ask::Bet { round, amount, fun, salt, unit, sides };
            self.pending = Some(Pending { ask, more: if fun { 0 } else { all } });
            ui.ctx().request_repaint();
        }
    }

    fn picks(&mut self, ui: &mut egui::Ui, felt: &Felt, desk: &mut Desk, answer: &Answer, chair: &Chair, ready: bool) {
        // Only the PC that holds the bet puts more on it.
        let save = desk.igloo.get();
        let mine = save.held.filter(|h| h.round == answer.round && h.shells > 0);
        let shells = mine.map_or(0, |h| rules::chips_in(save.shells, h.unit));
        let unit = mine.map_or(chair.unit, |h| h.unit);
        let can = |play| answer.can(play, shells);
        let round = round_of(chair, answer);
        let words = move_words(chair, &round, unit);
        let play = felt.move_row(ui, &round, answer.phase == Phase::Asking, &words, ready, can);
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

    /// "React" under your buddy, and the four it opens.
    fn reactions(&mut self, ui: &mut egui::Ui, s: &Stage, bare: bool, time: f64) {
        let wait = self.reacted + REACT_EVERY_MS as f64 / 1000.0 - time;
        if wait > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(wait));
        }
        // Under your buddy, which stands higher while a hand is on.
        let rect = match bare {
            true => s.pick(s.mid_area(-466.0, 676.0, 92.0, 36.0), s.mid_area(-334.0, 428.0, 76.0, 28.0)),
            false => s.pick(s.mid_area(-449.0, 634.0, 90.0, 38.0), s.mid_area(-312.0, 424.0, 76.0, 28.0)),
        };
        if ui.add_enabled_ui(wait <= 0.0, |ui| top::action_button(ui, s, rect, &Action::new("React", "", kit::pal::cyan()).quiet(), false)).inner {
            self.reacting = !self.reacting;
            ui.ctx().request_repaint();
        }
        if !self.reacting {
            return;
        }
        let whats = [("Cheer", "Cheer", Emote::Cheer), ("Gasp", "Gasp", Emote::Gasp), ("Laugh", "Laugh", Emote::Laugh), ("Facepalm", "Oh no", Emote::Facepalm)];
        for (i, (name, face, what)) in whats.into_iter().enumerate() {
            let down = if bare { s.pick(40.0, 4.0) } else { 0.0 };
            let rect = if s.small { s.mid_area(-334.0 + 66.0 * (i % 2) as f32, 456.0 + down + 32.0 * (i / 2) as f32, 62.0, 28.0) } else { s.mid_area(-520.0 + 88.0 * i as f32, 682.0 + down, 82.0, 34.0) };
            let a = Action::new(name, "", kit::pal::cyan()).quiet().shows(face);
            if ui.add_enabled_ui(wait <= 0.0, |ui| top::action_button(ui, s, rect, &a, false)).inner {
                self.service.send(Ask::React { what });
                (self.reacted, self.reacting) = (time, false);
                ui.ctx().request_repaint();
            }
        }
    }
}

/// Somebody else in a seat could still bet, and the cards wait for them.
fn others_to_bet(answer: &Answer) -> bool {
    answer.seats.iter().enumerate().any(|(i, c)| answer.me != Some(i) && !c.key.is_empty() && !c.show && !c.gone && !c.away && c.bet == 0)
}

/// What a bet would bring by the rules, if the hand ended so.
fn gain_if(bet: u32, doubled: bool, outcome: Outcome) -> i64 {
    let hand = Hand { cards: Vec::new(), doubled, done: true, outcome: Some(outcome) };
    Round { stake: Stake::Shells(bet), dealer: Vec::new(), hands: vec![hand], asks: false, insured: 0, sides: Vec::new() }.gain().shells
}

fn move_words(chair: &Chair, round: &Round, unit: Shells) -> MoveWords {
    let show = |chips: u32| if chair.fun { chips.to_string() } else { rules::in_shells(chips.into(), unit).short() };
    let hand = &round.hands[round.active().unwrap_or(0)];
    let value = rules::total(&hand.cards).0;
    let cost = round.insurance().unwrap_or(0);
    // What insurance pays, and what surrender leaves, by the rules' own sums.
    let paid = Round { dealer: vec![Card(0), Card(9)], hands: Vec::new(), insured: cost, ..round.clone() }.gain().shells;
    let kept = i64::from(chair.bet) + gain_if(chair.bet, false, Outcome::Surrender);
    let doubled = gain_if(chair.bet, true, Outcome::Lose).unsigned_abs() as u32;
    MoveWords {
        stand: format!("stay on {value}"),
        double: format!("bet {}, one last card", show(doubled)),
        split: format!("{} more, two hands", show(chair.bet)),
        surrender: format!("give up, get {} back", show(kept.max(0) as u32)),
        insure_name: format!("Insurance · {}", show(cost)),
        cost: format!("costs {}", show(cost)),
        insure: format!("It costs {} and pays {} if he has blackjack.", show(cost), show(paid.max(0) as u32)),
        even: "He shows an ace. Win your bet now, even if he has blackjack.".to_owned(),
    }
}

/// Mr. Walrus's face: for how you came out, and what he is doing.
fn walrus_face(cloth: &Cloth, answer: &Answer, busy: bool) -> Walrus {
    let ended = answer.over && !busy;
    let gain = answer.mine().filter(|_| ended).and_then(|c| c.gain);
    if ended && answer.bonus {
        Walrus::Surprised
    } else if gain.is_some_and(|g| g > 0) {
        Walrus::Groaning
    } else if gain.is_some_and(|g| g < 0) {
        Walrus::Winking
    } else if busy && cloth.open {
        Walrus::Thinking
    } else if busy {
        Walrus::Dealing
    } else {
        Walrus::Calm
    }
}

// ---------------------------------------------------------------- The felt ---

/// The bet, and what the round brought, at the ordinary table. `bare`: the
/// bets for the coming round.
fn stakes(answer: &Answer, chair: &Chair, gain: Option<i64>, bare: bool) -> Vec<Part> {
    let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
    let (bet, unit) = if bare || chair.bet > 0 { (chair.bet, chair.unit) } else { (chair.past_bet, chair.past_unit) };
    let doubles: u32 = if bare { 1 } else { chair.hands.iter().map(|hand| 1 + u32::from(hand.doubled)).sum::<u32>().max(1) };
    let staked = bet * doubles + if bare { 0 } else { chair.insured };
    let muted = kit::pal::muted();
    let first = match () {
        _ if chair.show => ("for show".to_owned(), muted),
        _ if bet > 0 && chair.fun => (if bare { "plays for fun".to_owned() } else { format!("bet {staked} for fun") }, muted),
        _ if bet > 0 => (format!("bet {}", rules::in_shells(staked.into(), unit).short()), kit::pal::amber()),
        _ if bare => ("no bet yet".to_owned(), muted),
        _ if dealt && chair.hands.is_empty() => ("no bet".to_owned(), muted),
        _ => (String::new(), muted),
    };
    let mut parts = vec![first];
    if let Some(gain) = gain.filter(|_| !chair.fun && !chair.show && bet > 0) {
        let amount = rules::in_shells(gain.unsigned_abs(), round_unit(answer, chair)).short();
        let words = match gain {
            1.. => format!("won {amount}"),
            0 => "bet back".to_owned(),
            _ => format!("lost {amount}"),
        };
        parts.push((words, gain_color(gain)));
    }
    parts
}

/// Shells a chip of the round on the felt: while betting, that is the last one.
fn round_unit(answer: &Answer, chair: &Chair) -> Shells {
    if answer.phase == Phase::Betting { chair.past_unit } else { chair.unit }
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
            "asking" | "picking" | "ready" | "rich" => Some(fake::ROUND),
            "split" => Some(fake::ROUND),
            "over" | "bonus" => Some(fake::DONE),
            _ => None,
        };
        igloo.update(|i| {
            i.shells = i.shells.max(Shells::from(if state == "split" { 940u32 } else { 1140 }));
            (i.held, i.last_paid, i.today.table_bonuses) = (held.map(|round| Held { round, shells: fake::BET, unit: Shells::from(1u32) }), 0, 0);
            if state.starts_with("rich") {
                // A village that makes a chip worth millions.
                while economy::bet_unit(i) < Shells::from(fake::RICH_UNIT) {
                    i.bricks.crew.iter_mut().for_each(|n| *n += 1);
                }
                i.shells = Shells::from(46_400_000_000u64);
                i.held = i.held.map(|h| Held { shells: 150, unit: fake::RICH_UNIT.into(), ..h });
            }
        });
        let (bet, unit) = match state {
            "betting" => (30, 1),
            "rich-betting" => (150, fake::RICH_UNIT),
            _ => (25, 1),
        };
        self.bet.remember(bet, unit.into());
        if state.ends_with("betting") {
            self.sides.press(0, 50);
            self.sides.press(1, 50);
        }
        // A finished round is laid out, as if the page had watched it.
        self.cloth.looked = matches!(state, "over" | "bonus");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            self.frames(200)
        }

        fn frames(&mut self, n: usize) -> String {
            let mut said = String::new();
            for _ in 0..n {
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
            ("betting", "PLACE YOUR BET"),
            ("betting", " s\n"),
            ("asking", "NO THANKS"),
            ("picking", "STAND\n"),
            ("ready", "Ready. Waiting for Sam."),
            ("split", "STAND\n"),
            ("over", "YOU WIN 50"),
            ("rich", "win +1.8B"),
            ("rich-betting", "PLAY FOR FUN"),
            ("bonus", "The whole table beat the Walrus: +5 for you."),
            ("full", "All five seats are taken. You can watch."),
            ("off", "The server is off right now."),
        ] {
            // A finished round is read before it has had its moment.
            let said = Rig::new(state).frames(if matches!(state, "over" | "bonus") { 70 } else { 200 });
            assert!(said.contains(want), "{state}: {want}: {said}");
        }
    }

    #[test]
    fn a_result_stands_for_its_moment_and_then_the_bets_show() {
        let mut rig = Rig::new("over");
        let said = rig.frames(70);
        assert!(said.contains("YOU WIN 50") && !said.contains("PLACE YOUR BET"), "{said}");
        let said = rig.frames(40);
        assert!(!said.contains("YOU WIN 50") && said.contains("PLACE YOUR BET") && said.contains("PLAY FOR FUN"), "{said}");
        // And they stay, whatever else is saved meanwhile.
        for _ in 0..60 {
            rig.igloo.update(|s| s.shells += Shells::from(1u32));
            let said = rig.frames(1);
            assert!(!said.contains("YOU WIN 50") && said.contains("PLACE YOUR BET"), "{said}");
        }
    }

    #[test]
    fn the_others_sit_in_seat_order_around_you() {
        assert_eq!(felt::sides(Some(2), SEATS), (vec![0, 1], vec![3, 4]));
        // Round the table from you: two before you at the left, two after.
        assert_eq!(felt::sides(Some(0), SEATS), (vec![3, 4], vec![1, 2]));
        assert_eq!(felt::sides(Some(4), SEATS), (vec![2, 3], vec![0, 1]));
        // Looking on: all five, three and two.
        assert_eq!(felt::sides(None, SEATS), (vec![0, 1, 2], vec![3, 4]));
        // A small game at the pot's table: one other, three others.
        assert_eq!(felt::sides(Some(1), 2), (vec![], vec![0]));
        assert_eq!(felt::sides(Some(0), 4), (vec![3], vec![1, 2]));
    }

    /// The smallest window leaves the table 700 wide, under the top row.
    fn smallest() -> Stage {
        felt::stage_in(&egui::Context::default(), Rect::from_min_size(Pos2::ZERO, vec2(700.0, 576.0)))
    }

    #[test]
    fn split_seats_fit_at_the_smallest_window() {
        let stage = smallest();
        assert!(stage.small);
        for (me, counts) in [(Some(2), vec![7]), (Some(2), vec![3, 2]), (Some(2), vec![5, 4, 3, 6]), (None, vec![6]), (None, vec![4, 3, 2, 5])] {
            let columns = felt::columns(&stage, me, SEATS);
            for (i, column) in columns.iter().enumerate() {
                assert!(column.x >= 0.0 && column.x + column.w <= stage.w);
                assert!(columns.iter().skip(i + 1).all(|c| column.x + column.w <= c.x + 0.01 || c.x + c.w <= column.x + 0.01));
                let plan = felt::seat_plan(&stage, *column, &counts);
                let all: Vec<Rect> = plan.hands.iter().flat_map(|(cards, _)| cards.clone()).collect();
                assert_eq!(all.len(), counts.iter().sum::<usize>());
                for card in &all {
                    assert!(card.left() >= column.x - 0.01 && card.right() <= column.x + column.w + 0.01, "{counts:?} {card:?} {column:?}");
                    // Over the clock, with the words under the cards.
                    assert!(card.bottom() < 284.0 && plan.under + 28.0 < 284.0, "{counts:?} {card:?}");
                }
                // One hand never lies over another.
                for (n, (cards, _)) in plan.hands.iter().enumerate() {
                    for (other, _) in plan.hands.iter().skip(n + 1) {
                        assert!(cards.iter().all(|a| other.iter().all(|b| !a.shrink(0.5).intersects(*b))), "{counts:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn long_names_are_cut_short_inside_their_seat() {
        let long = "Bartholomew Snowdrift the Very Long";
        for state in ["picking", "split", "full", "empty"] {
            let mut rig = Rig::new(state);
            rig.settle();
            let mut friends = rig.friends.others().to_vec();
            friends.iter_mut().for_each(|f| f.card.name = long.to_owned());
            let size = vec2(700.0, 576.0);
            let mut shapes = Vec::new();
            for _ in 0..3 {
                rig.time += 0.1;
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(rig.time), ..Default::default() };
                let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: false, village: &mut Default::default() };
                let (table, friends, time) = (&mut rig.table, &friends, rig.time);
                let mut out = rig.ctx.run_ui(input, |ui| {
                    egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| drop(table.show(ui, &mut desk, friends, false, time)));
                });
                out.textures_delta.clear();
                shapes = out.shapes;
            }
            let stage = felt::stage_in(&egui::Context::default(), Rect::from_min_size(Pos2::ZERO, size));
            let columns = felt::columns(&stage, rig.table.service.answer().and_then(|a| a.me), SEATS);
            let mut texts = Vec::new();
            shapes.iter().for_each(|s| laid(&s.shape, &mut texts));
            let mut names = 0;
            for (words, rect) in texts {
                assert!(rect.left() >= -1.0 && rect.right() <= size.x + 1.0, "{state}: {words}: {rect:?}");
                if words.starts_with("Bartholomew") && !words.contains(" at the table") {
                    names += 1;
                    let inside = columns.iter().any(|c| rect.left() >= stage.at(c.x, 0.0).x - 1.0 && rect.right() <= stage.at(c.x + c.w, 0.0).x + 1.0);
                    assert!(inside, "{state}: {rect:?}");
                }
            }
            assert!(names > 0, "{state}");
        }
    }

    /// Each text drawn, with where it lies.
    fn laid(shape: &egui::Shape, texts: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Text(t) => texts.push((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()))),
            egui::Shape::Vec(all) => all.iter().for_each(|s| laid(s, texts)),
            _ => {}
        }
    }

    #[test]
    fn a_bet_is_held_before_it_goes_and_comes_back_paid() {
        let mut rig = Rig::new("seated");
        rig.settle();
        let desk_round = rig.table.service.answer().map(|a| a.round).unwrap_or(0);
        assert!(rig.igloo.update(|i| economy::table_bet(i, desk_round, 30, false)));
        rig.table.pending = Some(Pending { ask: Ask::Bet { round: desk_round, amount: 30, fun: false, salt: 0, unit: Default::default(), sides: [0; 3] }, more: 30 });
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

    /// The Rules panel has the seal of the coming round.
    fn sealed(rig: &Rig) -> bool {
        rig.table.rules_words().iter().any(|w| w.starts_with("Cards sealed "))
    }

    /// Press "Bet" for the answer on screen.
    fn press(rig: &mut Rig, amount: u32) {
        let answer = rig.table.service.answer().cloned().expect("a table");
        let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: true, village: &mut Default::default() };
        let table = &mut rig.table;
        let mut out = rig.ctx.run_ui(Default::default(), |ui| table.place(ui, &mut desk, &answer, amount, [0; 3], false));
        out.textures_delta.clear();
    }

    #[test]
    fn a_round_bet_on_is_checked_against_the_seal_once() {
        for rigged in [false, true] {
            let mut rig = Rig::new("seated");
            rig.table.service = Service::fake(honest_site(rigged));
            let said = rig.settle();
            assert!(sealed(&rig) && !said.contains("Checked:"), "{said}");
            press(&mut rig, 30);
            let promise = rig.table.promise.expect("kept");
            assert_eq!((promise.round, promise.seat, promise.bet), (7, 2, 30));
            let said = rig.settle();
            let (yes, no) = ("Checked: these cards match the seal", "This round's cards don't match the seal");
            assert_eq!((said.contains(yes), said.contains(no)), (!rigged, rigged), "{said}");
            assert!(sealed(&rig), "the next round's: {said}");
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
                Err(Ask::Bet { round, amount, fun, salt, unit, sides }) => Err(Ask::Bet { round, amount, fun, salt: salt ^ 1, unit, sides }),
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

    #[test]
    fn the_friends_table_fits_every_window() {
        for (turn, state) in ["empty", "betting", "picking", "split", "over", "full", "off"].into_iter().enumerate() {
            let mut rig = Rig::new(state);
            rig.igloo.update(|s| s.shells = banada_core::shells::Shells::pow10(10));
            rig.frames(40);
            let Rig { ctx, table, igloo, settings, notes, friends, .. } = &mut rig;
            top::sweep::sweep(ctx, state, turn, state == "off", |input| {
                let time = input.time.unwrap_or_default();
                let mut desk = Desk { igloo, settings, notes, moves: false, village: &mut Default::default() };
                ctx.run_ui(input, |ui| {
                    table.lay(ui, &desk, time);
                    // As under the page's top row.
                    let page = ui.max_rect();
                    let stage = top::Stage::new(ui.ctx(), page);
                    let under = cards::under_row(page, &stage);
                    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("friends").max_rect(under));
                    table.show(&mut child, &mut desk, friends.others(), false, time);
                })
            });
        }
    }
}
