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
    blackjack::{self as rules, Card, Hand, Outcome, Round, Stake, MAX_HANDS},
    fair::{self, Promise},
    hands::{Play, Word},
    table::{Answer, Ask, Chair, Emote, Phase, ASK_SECS, BET_SECS, BONUS_A_DAY, BONUS_SHELLS, MAX_BET, MIN_BET, PICK_SECS, REACT_EVERY_MS, REACT_SHOW_MS, SEATS},
};
use banada_ui::igloo_art::Walrus;

use super::{
    cards::{self, BEAT, REST, SLIDE, WALRUS_BEAT},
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
        games::tabletop::{self as top, Action, Number, Ring, Stage, Type},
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
    bet: u32,
    /// The chips that made it, for Undo.
    stack: Vec<u32>,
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
            stack: Vec::new(),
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
        let (cloth, reactions) = (std::mem::take(&mut self.cloth), self.reactions);
        let stage = felt::stage_in(ui.ctx(), rect);
        let felt = Felt { stage, cloth: &cloth, reactions: &reactions, moves: desk.moves, aurora: desk.igloo.get().uses(Item::CardBacks), time };
        let busy = cloth.busy(&answer);
        felt.walrus(ui, walrus_face(&cloth, &answer, busy), &says, &answer);
        felt.walrus_cards(ui, &answer);
        felt.seats(ui, &answer, &faces, &|chair, gain| stakes(&answer, chair, gain));
        if answer.me.is_some() {
            self.mine(ui, &felt, desk, &answer, &faces, time);
        } else {
            nav = self.watching(ui, &felt, &answer, &faces).or(nav);
        }
        if answer.over && !busy {
            self.result(ui, &felt, desk, &answer);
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

    /// How it ended: your plate, and what the whole table did.
    fn result(&self, ui: &egui::Ui, felt: &Felt, desk: &Desk, answer: &Answer) {
        let s = &felt.stage;
        let mine = answer.mine().filter(|c| !c.hands.is_empty());
        let plate = match mine {
            Some(chair) => {
                let round = round_of(chair, answer);
                let gain = chair.gain.unwrap_or(0);
                let color = if gain > 0 { kit::pal::mint() } else if gain < 0 { kit::pal::coral() } else { kit::pal::warm_white() };
                let natural = round.hands.len() == 1 && rules::natural(&round.hands[0].cards) && gain > 0;
                let amount = shells_short(rules::in_shells(gain.unsigned_abs(), round_unit(answer, chair)));
                let words = match gain {
                    1.. if chair.fun => "You win, for fun".to_owned(),
                    1.. if natural => format!("Blackjack! You win {amount}"),
                    1.. => format!("You win {amount}"),
                    0 => "Even: your bet is back".to_owned(),
                    _ if chair.fun => "Walrus wins, for fun".to_owned(),
                    _ => format!("You lose {amount}"),
                };
                Some((words, color))
            }
            None if answer.bonus => Some(("All ahead".to_owned(), kit::pal::mint())),
            None => None,
        };
        let watching = answer.me.is_none();
        if let Some((words, color)) = plate {
            let rect = if watching {
                s.centred(0.0, s.pick(424.0, 246.0), s.pick(420.0, 250.0), s.pick(56.0, 34.0))
            } else {
                s.centred(0.0, s.pick(424.0, 242.0), s.pick(660.0, 380.0), s.pick(64.0, 40.0))
            };
            top::result_plate(ui, s, rect, &words, color, 1.0);
        }
        if answer.bonus {
            let had = desk.igloo.get().today.table_bonuses >= BONUS_A_DAY && mine.is_some();
            let extra = if had { " You've had today's three." } else { "" };
            // Each is paid what their own village makes it.
            let bonus = economy::worth(desk.igloo.get(), economy::TABLE_BONUS_MINUTES, BONUS_SHELLS);
            let words = format!("The whole table beat the Walrus: +{} for you.{extra}", bonus.words());
            let y = if watching { s.pick(490.0, 282.0) } else { s.pick(398.0, 284.0) };
            felt.line(ui, s.cx(), y, s.pick(600.0, 270.0), 1, &words, s.pick(18.0, 13.0), kit::pal::mint());
        }
    }

    // ------------------------------------------------------------- You ---

    /// Your part of the table: buddy, cards, bet, and what you can do.
    fn mine(&mut self, ui: &mut egui::Ui, felt: &Felt, desk: &mut Desk, answer: &Answer, faces: &[Option<Face>], time: f64) {
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else { return };
        let s = felt.stage;
        let cloth = felt.cloth;
        let busy = cloth.busy(answer);
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        let lying = cloth.walrus > 0 || cloth.hands.iter().any(|h| h.iter().any(|c| !c.is_empty()));
        let choosing = answer.phase == Phase::Betting && chair.bet == 0 && !busy;
        let split = cloth.hands[seat].len() > 1;
        felt.my_buddy(ui, answer, faces[seat].as_ref(), answer.over && !busy && chair.gain.is_some_and(|g| g > 0));
        let unit = if chair.bet > 0 { chair.unit } else { chair.past_unit };
        let amount = |chips: u32| if chair.fun { chips.to_string() } else { rules::in_shells(chips.into(), unit).short() };
        felt.my_hands(ui, answer, &|hand| {
            let bet = if chair.bet > 0 { chair.bet } else { chair.past_bet };
            (bet > 0).then(|| format!("bet {}", amount(bet * if hand.doubled { 2 } else { 1 })))
        });
        if dealt && !answer.over {
            match cloth.hands[seat].as_slice() {
                [cards] if !cards.is_empty() => top::ladder(ui, &s, s.pick(440.0, 262.0), rules::total(cards).0),
                _ if split && !s.small => {
                    let n = cloth.hands[seat].len();
                    let words = format!("You split: {n} hands, {} on each.", amount(chair.bet));
                    felt.line(ui, s.cx(), 436.0, s.span() / 2.0, 1, &words, 20.0, kit::pal::warm_white());
                }
                _ => {}
            }
        }
        // What is on the line, at the right or in the ring.
        let unit_now = economy::bet_unit(desk.igloo.get());
        if choosing || answer.phase == Phase::Betting && !busy && chair.bet > 0 {
            let (bet, unit, fun) = if chair.bet > 0 { (chair.bet, chair.unit, chair.fun) } else { (self.bet, unit_now, false) };
            if lying {
                let chips = if choosing && self.stack.iter().sum::<u32>() == bet { self.stack.clone() } else { chips_of(bet) };
                let under = if choosing { "for the next hand" } else { "for the next round" };
                side_bet(ui, felt, "Next bet", bet, unit, fun, &chips, &[(under.to_owned(), kit::pal::muted())]);
            } else {
                let chips = if choosing && self.stack.iter().sum::<u32>() == bet { self.stack.clone() } else { chips_of(bet) };
                let left = if choosing { desk.igloo.get().shells.saturating_sub(rules::in_shells(bet.into(), unit)) } else { desk.igloo.get().shells };
                ring(ui, felt, bet, unit, fun, &chips, left);
            }
        } else if !chair.hands.is_empty() {
            let bet = if chair.bet > 0 { chair.bet } else { chair.past_bet };
            let doubles: u32 = chair.hands.iter().map(|h| 1 + u32::from(h.doubled)).sum();
            let staked = bet * doubles + chair.insured;
            if bet > 0 {
                let mut under = Vec::new();
                if split {
                    under.push((format!("on all {} hands", chair.hands.len()), kit::pal::text()));
                } else if dealt && !answer.over {
                    let win = gain_if(bet, chair.hands.first().is_some_and(|h| h.doubled), Outcome::Win);
                    let win = if chair.fun { win.to_string() } else { rules::in_shells(win.unsigned_abs(), unit).short() };
                    under.push((format!("Win: +{win}"), kit::pal::mint()));
                }
                if chair.insured > 0 {
                    under.push((format!("insurance {}", amount(chair.insured)), kit::pal::amber()));
                }
                side_bet(ui, felt, "Your bet", staked, unit, chair.fun, &chips_of(staked), &under);
            }
        }

        // The line that is also the clock.
        match self.clock(answer) {
            Some((words, part)) => {
                let color = if answer.phase == Phase::Betting { kit::pal::amber() } else { kit::accent() };
                top::turn_bar(ui, &s, felt.bar_y(), &words, part, color);
            }
            None if choosing => top::turn_bar(ui, &s, felt.bar_y(), "Place your bet", 1.0, kit::pal::amber()),
            None => {
                let half = s.span() / 2.0;
                let y = felt.bar_y();
                ui.painter().line_segment([s.mid(-half, y), s.mid(half, y)], Stroke::new(2.0, kit::look().line));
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
        match answer.phase {
            Phase::Betting if chair.bet > 0 => {
                let bet = if chair.fun { "You're in, for fun.".to_owned() } else { format!("You're in for {} shells.", rules::in_shells(chair.bet.into(), chair.unit).words()) };
                felt.waiting(ui, &bet);
            }
            // The next bets come up once the last round has been seen.
            Phase::Betting if busy => {}
            Phase::Betting => self.bets(ui, felt, desk, answer, time),
            Phase::Asking | Phase::Picking if chair.hands.is_empty() => felt.waiting(ui, "You sit this one out. Bets open when the round ends."),
            Phase::Asking | Phase::Picking if chair.ready => felt.waiting(ui, &format!("Ready.{slow}")),
            Phase::Asking if !chair.asks => felt.waiting(ui, &format!("Waiting for the others.{slow}")),
            Phase::Picking if chair.active().is_none() => felt.waiting(ui, &format!("Your hand is done.{slow}")),
            Phase::Asking | Phase::Picking if cloth.lies(answer, seat) => self.picks(ui, felt, desk, answer, chair, !waiting && rested),
            _ => {}
        }
        self.reactions(ui, &s, time);
    }

    /// The clock's words and how much of it is left.
    fn clock(&self, answer: &Answer) -> Option<(String, f32)> {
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
        Some((format!("{title} · {secs} {}", if secs == 1 { "second" } else { "seconds" }), part))
    }

    fn watching(&mut self, ui: &mut egui::Ui, felt: &Felt, answer: &Answer, faces: &[Option<Face>]) -> Option<Nav> {
        let s = felt.stage;
        let there: Vec<String> = answer.seats.iter().zip(faces).filter(|(c, _)| !c.show && !c.gone).filter_map(|(_, f)| Some(f.as_ref()?.owner.clone())).collect();
        let who = match there.len() {
            0 => "Nobody is at the table yet.".to_owned(),
            1 => format!("{} is at the table.", there[0]),
            _ => format!("{} are at the table.", listed(&there)),
        };
        if let Some((words, part)) = self.clock(answer) {
            top::turn_bar(ui, &s, s.pick(538.0, 336.0), &words, part, kit::accent());
        }
        let free = answer.seats.iter().any(|c| c.key.is_empty() || c.show || c.gone);
        let line = if free { who } else { format!("All five seats are taken. You can watch. {who}") };
        felt.line(ui, s.cx(), s.pick(566.0, 356.0), s.span() - 40.0, 2, &line, s.pick(20.0, 14.0), kit::pal::text());
        let w = s.pick(440.0, 380.0);
        if free {
            let rect = s.centred(0.0, s.pick(610.0, 396.0), w, s.pick(112.0, 74.0));
            let seat = Action::new("Take a seat", "and bet on the next round", kit::pal::coral()).lit();
            let pressed = ui.add_enabled_ui(!self.service.posting(), |ui| top::action_button(ui, &s, rect, &seat, felt.moves)).inner;
            if pressed {
                self.service.send(Ask::Sit { seat: None });
                ui.ctx().request_repaint();
            }
        }
        let rect = s.centred(0.0, s.pick(744.0, 486.0), w, s.pick(92.0, 66.0));
        let pot = Action::new("Play for the pot", "ten rounds against each other, for shells", kit::pal::cyan());
        top::action_button(ui, &s, rect, &pot, felt.moves).then_some(Nav::Go(Page::GameNight))
    }

    /// Chips, Max, Undo, Clear, the lit Bet and "Play for fun".
    fn bets(&mut self, ui: &mut egui::Ui, felt: &Felt, desk: &mut Desk, answer: &Answer, time: f64) {
        let s = felt.stage;
        let shells = desk.igloo.get().shells;
        let unit = economy::bet_unit(desk.igloo.get());
        let most = rules::chips_in(shells, unit);
        // Something still held is about to be settled or given back.
        let free = desk.igloo.get().held.is_none() && self.pending.is_none() && !self.service.posting() && time - felt.cloth.at >= REST;
        if !free {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        let x0 = s.cx() - s.span() / 2.0;
        let worth = |chips: u32| rules::in_shells(chips.into(), unit).short();
        let label = s.at(x0, s.pick(724.0, 436.0));
        let words = s.pick("Click a chip to add it to your bet", "Click a chip to add it");
        top::words(ui.painter(), label, Align2::LEFT_TOP, s.len(s.pick(400.0, 230.0)), words, &Type::label(&s, s.pick(15.0, 11.0)), kit::pal::amber());
        let before = (self.bet, self.stack.len());
        for (i, chip) in CHIPS.into_iter().enumerate() {
            let (c, d) = if s.small { (s.at(x0 + 34.0 + 76.0 * i as f32, 484.0), 66.0) } else { (s.at(x0 + 58.0 + 130.0 * i as f32, 810.0), 112.0) };
            let color = [kit::pal::mint(), kit::pal::amber(), kit::pal::violet()][i];
            let name = format!("Add {} shells to the bet", worth(chip));
            if top::chip_choice(ui, c, s.len(d), color, &worth(chip), &name, self.bet + chip <= MAX_BET, felt.moves) {
                if self.stack.iter().sum::<u32>() != self.bet {
                    self.stack = chips_of(self.bet);
                }
                self.stack.push(chip);
                self.bet += chip;
            }
        }
        let [max, undo, clear, fun_at, bet_at] = if s.small {
            [s.area(x0 + 236.0, 452.0, 86.0, 66.0), s.area(x0 + 330.0, 452.0, 76.0, 30.0), s.area(x0 + 330.0, 488.0, 76.0, 30.0), s.area(x0 + 430.0, 452.0, 238.0, 66.0), s.area(x0 + 144.0, 530.0, 380.0, 74.0)]
        } else {
            let right = (s.span() - 430.0).max(960.0);
            [s.area(x0 + 410.0, 754.0, 130.0, 110.0), s.area(x0 + 554.0, 754.0, 124.0, 50.0), s.area(x0 + 554.0, 814.0, 124.0, 50.0), s.area(x0 + 704.0, 754.0, 230.0, 110.0), s.area(x0 + right, 744.0, s.span() - right, 122.0)]
        };
        let all = MAX_BET.min(most);
        let all_words = worth(all);
        let a = Action::new("Max", &all_words, kit::pal::cyan());
        let a = if all >= MIN_BET { a } else { a.cant("no shells") };
        if top::action_button(ui, &s, max, &a, felt.moves) {
            (self.bet, self.stack) = (all, chips_of(all));
        }
        let undoable = self.bet > 0;
        let a = Action::new("Undo", "", kit::pal::cyan()).quiet();
        if top::action_button(ui, &s, undo, &if undoable { a } else { a.cant("") }, felt.moves) {
            if self.stack.iter().sum::<u32>() != self.bet {
                self.stack = chips_of(self.bet);
            }
            self.bet -= self.stack.pop().unwrap_or(0).min(self.bet);
        }
        let a = Action::new("Clear", "", kit::pal::cyan()).quiet();
        if top::action_button(ui, &s, clear, &if undoable { a } else { a.cant("") }, felt.moves) {
            (self.bet, self.stack) = (0, Vec::new());
        }
        if before != (self.bet, self.stack.len()) {
            ui.ctx().request_repaint();
        }
        let fun = if self.bet < MIN_BET { FUN_BET } else { self.bet };
        let fun_line = format!("bet {fun}, no shells move");
        let a = Action::new("Play for fun", &fun_line, kit::pal::cyan());
        if ui.add_enabled_ui(free, |ui| top::action_button(ui, &s, fun_at, &a, felt.moves)).inner {
            self.place(ui, desk, answer, fun, true);
        }
        let name = format!("Bet {}", worth(self.bet.max(MIN_BET)));
        let line = format!("put down {}", shells_short(rules::in_shells(self.bet.into(), unit)));
        let limits = format!("bet {} to {}", worth(MIN_BET), worth(MAX_BET));
        let a = Action::new(&name, &line, kit::pal::coral()).lit();
        let a = match self.bet {
            n if n < MIN_BET => a.cant(&limits),
            n if most < n => a.cant("not enough shells"),
            _ => a,
        };
        if ui.add_enabled_ui(free, |ui| top::action_button(ui, &s, bet_at, &a, felt.moves)).inner {
            self.place(ui, desk, answer, self.bet, false);
        }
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

    /// Under your buddy.
    fn reactions(&mut self, ui: &mut egui::Ui, s: &Stage, time: f64) {
        let wait = self.reacted + REACT_EVERY_MS as f64 / 1000.0 - time;
        if wait > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(wait));
        }
        let x0 = s.cx() - s.span() / 2.0;
        let whats = [("Cheer", "Cheer", Emote::Cheer), ("Gasp", "Gasp", Emote::Gasp), ("Laugh", "Laugh", Emote::Laugh), ("Facepalm", "Oh no", Emote::Facepalm)];
        for (i, (name, face, what)) in whats.into_iter().enumerate() {
            let rect = if s.small { s.area(x0 + 49.0 * i as f32, 390.0, 47.0, 22.0) } else { s.area(x0 + 68.0 * i as f32, 664.0, 64.0, 32.0) };
            let a = Action::new(name, "", kit::pal::cyan()).quiet().shows(face);
            if ui.add_enabled_ui(wait <= 0.0, |ui| top::action_button(ui, s, rect, &a, false)).inner {
                self.service.send(Ask::React { what });
                self.reacted = time;
                ui.ctx().request_repaint();
            }
        }
    }
}

/// "1.8B shells", "1 shell".
fn shells_short(n: Shells) -> String {
    format!("{} shell{}", n.short(), if n == 1 { "" } else { "s" })
}

/// Every digit: "1,800,000,000".
fn digits(n: Shells) -> String {
    let all = n.to_string();
    let lead = (all.len() - 1) % 3 + 1;
    let mut out = all[..lead].to_owned();
    for three in all.as_bytes()[lead..].chunks(3) {
        out.push(',');
        out.extend(three.iter().map(|&b| char::from(b)));
    }
    out
}

/// What a bet would bring by the rules, if the hand ended so.
fn gain_if(bet: u32, doubled: bool, outcome: Outcome) -> i64 {
    let hand = Hand { cards: Vec::new(), doubled, done: true, outcome: Some(outcome) };
    Round { stake: Stake::Shells(bet), dealer: Vec::new(), hands: vec![hand], asks: false, insured: 0 }.gain().shells
}

/// The chips a bet is laid as, largest first; what is left over is one more.
fn chips_of(mut bet: u32) -> Vec<u32> {
    let mut chips = Vec::new();
    for chip in CHIPS.into_iter().rev() {
        while bet >= chip && chips.len() < 8 {
            bet -= chip;
            chips.push(chip);
        }
    }
    if bet > 0 {
        chips.push(bet);
    }
    chips
}

fn chip_tint(chip: u32) -> Color32 {
    match chip {
        0..25 => kit::pal::mint(),
        25..100 => kit::pal::amber(),
        _ => kit::pal::violet(),
    }
}

/// The ring in the middle, with what is left at one side and what can come
/// of the bet at the other.
fn ring(ui: &egui::Ui, felt: &Felt, bet: u32, unit: Shells, fun: bool, chips: &[u32], left: Shells) {
    let s = &felt.stage;
    let worth = rules::in_shells(bet.into(), unit);
    let show = |chips: u32| if fun { chips.to_string() } else { rules::in_shells(chips.into(), unit).short() };
    let values: Vec<String> = chips.iter().map(|&c| show(c)).collect();
    let laid: Vec<(Color32, &str)> = chips.iter().zip(&values).map(|(&c, v)| (chip_tint(c), v.as_str())).collect();
    let (all, name) = if fun { (format!("{bet}, for fun"), "for fun".to_owned()) } else { (format!("{} shell{}", digits(worth), if worth == 1 { "" } else { "s" }), worth.count()) };
    let rect = if s.small { s.centred(0.0, 202.0, 206.0, 206.0) } else { s.centred(0.0, 296.0, 376.0, 376.0) };
    let amount = show(bet);
    top::bet_ring(ui, s, rect, &Ring { label: "Your bet", amount: &amount, digits: &all, name: &name, chips: &laid, color: kit::pal::amber() });
    let mine = s.pick(s.cx() - s.side(), s.cx() - 266.0);
    let number = Number { label: "You have left", amount: &left.short(), label_color: kit::pal::muted(), color: kit::pal::warm_white(), size: s.pick(46.0, 28.0), glow: false };
    top::number(ui, s, s.at(mine, s.pick(398.0, 232.0)), egui::Align::Center, s.len(s.pick(300.0, 150.0)), &number);
    if fun || bet == 0 {
        return;
    }
    let other = s.pick(s.cx() + s.side() - 30.0, s.cx() + 244.0);
    let room = s.len(s.pick(300.0, 150.0));
    let pay = |outcome| rules::in_shells(gain_if(bet, false, outcome).unsigned_abs(), unit).short();
    for (y, label, sign, value, color, size) in [
        (s.pick(392.0, 232.0), "If you win", '+', pay(Outcome::Win), kit::pal::mint(), s.pick(44.0, 28.0)),
        (s.pick(482.0, 290.0), "With a blackjack", '+', pay(Outcome::Blackjack), kit::pal::mint(), s.pick(32.0, 22.0)),
        (s.pick(576.0, 344.0), "If you lose", '-', pay(Outcome::Lose), kit::pal::coral(), s.pick(32.0, 22.0)),
    ] {
        let value = format!("{sign}{value}");
        let n = Number { label, amount: &value, label_color: color, color, size, glow: size > s.pick(40.0, 25.0) };
        top::number(ui, s, s.at(other, y), egui::Align::Center, room, &n);
    }
}

/// The bet at the right of your cards: short, every digit, the chips.
#[allow(clippy::too_many_arguments)]
fn side_bet(ui: &egui::Ui, felt: &Felt, label: &str, bet: u32, unit: Shells, fun: bool, chips: &[u32], under: &[(String, Color32)]) {
    let s = &felt.stage;
    let x = s.pick(s.cx() + s.side() - 20.0, s.cx() + 240.0);
    let room = s.pick(300.0, 170.0);
    let worth = rules::in_shells(bet.into(), unit);
    let show = |chips: u32| if fun { chips.to_string() } else { rules::in_shells(chips.into(), unit).short() };
    let amount = show(bet);
    // In a small table each thing goes under the one before, to stay clear of
    // the line across the table.
    let top_y = s.pick(498.0, 294.0);
    let number = Number { label, amount: &amount, label_color: kit::pal::amber(), color: kit::pal::warm_white(), size: s.pick(51.0, 30.0), glow: true };
    let shown_at = top::number(ui, s, s.at(x, top_y), egui::Align::Center, s.len(room), &number);
    let under_of = |r: Rect, gap: f32| (r.bottom() - s.at(0.0, 0.0).y) / s.u + gap;
    // Under it, however large the number came out.
    let whole = if fun { "for fun".to_owned() } else { format!("{} shell{}", digits(worth), if worth == 1 { "" } else { "s" }) };
    let style = Type::body(s, s.pick(18.0, 11.5));
    let fits = ui.painter().layout_no_wrap(whole.clone(), style.font.clone(), kit::pal::muted()).size().x <= s.len(room);
    let whole = if fits { whole } else { worth.count() };
    let short = top::more_than(&whole, &amount);
    // A word that only finishes the number stands right under it.
    let whole_y = if short == whole { under_of(shown_at, s.pick(3.0, 0.0)).max(s.pick(576.0, 0.0)) } else { under_of(shown_at, s.pick(-4.0, 0.0)) };
    let drop = (whole_y - s.pick(576.0, 0.0)).max(0.0);
    let whole = short.to_owned();
    let r = felt.write(ui, x, whole_y, room, &whole, &style, kit::pal::muted());
    top::named(ui, r, &whole);
    let d = s.pick(64.0, 28.0f32);
    let chips_y = if s.small { under_of(r, 1.0) + d / 2.0 } else { 636.0 + drop };
    let shown = &chips[..chips.len().min(5)];
    // Closer together when there are many: split hands reach towards them.
    let step = (d * 0.9).min(150.0 / shown.len().saturating_sub(1).max(1) as f32);
    for (i, &chip) in shown.iter().enumerate() {
        let at = s.at(x + (i as f32 - (shown.len() - 1) as f32 / 2.0) * step, chips_y);
        top::chip(ui.painter(), at, s.len(d), chip_tint(chip), &show(chip), false);
    }
    let mut y = if s.small { chips_y + d / 2.0 } else { 674.0 + drop };
    for (words, color) in under {
        let r = felt.write(ui, x, y, room, words, &Type::body(s, s.pick(17.0, 11.0)), *color);
        top::named(ui, r, words);
        y += s.pick(20.0, 13.0);
        if s.small {
            break;
        }
    }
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
        insure: format!("Pays {} if the Walrus has a blackjack.", show(paid.max(0) as u32)),
        even: "Win your bet now, even if the Walrus has blackjack.".to_owned(),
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

/// The bet, and what the round brought, at the ordinary table.
fn stakes(answer: &Answer, chair: &Chair, gain: Option<i64>) -> Vec<Part> {
    let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
    let (bet, unit) = if chair.bet > 0 { (chair.bet, chair.unit) } else { (chair.past_bet, chair.past_unit) };
    let doubles: u32 = chair.hands.iter().map(|hand| 1 + u32::from(hand.doubled)).sum::<u32>().max(1);
    let staked = bet * doubles + chair.insured;
    let mut parts = Vec::new();
    if bet > 0 && !chair.show {
        let (words, shell) = if chair.fun { (format!("bet {staked} for fun"), false) } else { (format!("bet {}", rules::in_shells(staked.into(), unit).short()), true) };
        parts.push((words, kit::pal::amber(), shell));
    } else if chair.show && !chair.hands.is_empty() || dealt && chair.hands.is_empty() {
        parts.push(("no bet".into(), kit::pal::muted(), false));
    }
    if let Some(gain) = gain.filter(|_| !chair.fun && !chair.show && bet > 0) {
        let amount = rules::in_shells(gain.unsigned_abs(), round_unit(answer, chair)).short();
        let words = match gain {
            1.. => format!("won {amount}"),
            0 => "bet back".to_owned(),
            _ => format!("lost {amount}"),
        };
        parts.push((words, gain_color(gain), false));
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
        self.bet = match state {
            "betting" => 30,
            "rich-betting" => 150,
            _ => 25,
        };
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
            ("betting", "BETS ARE OPEN"),
            ("asking", "NO THANKS"),
            ("picking", "STAND\n"),
            ("ready", "Ready. Waiting for Sam."),
            ("split", "SURRENDER"),
            ("over", "YOU WIN 50 SHELLS"),
            ("rich", "1,800,000,000 shells"),
            ("rich", "Win: +1.8B"),
            ("rich-betting", "IF YOU LOSE"),
            ("rich-betting", "WITH A BLACKJACK"),
            ("bonus", "The whole table beat the Walrus: +5 for you."),
            ("full", "All five seats are taken. You can watch."),
            ("off", "The server is off right now."),
        ] {
            let said = Rig::new(state).settle();
            assert!(said.contains(want), "{state}: {want}: {said}");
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
            let stacked = me.is_none();
            let columns = felt::columns(&stage, me, SEATS);
            for (i, column) in columns.iter().enumerate() {
                assert!(column.x >= 0.0 && column.x + column.w <= stage.w);
                assert!(columns.iter().skip(i + 1).all(|c| column.x + column.w <= c.x + 0.01 || c.x + c.w <= column.x + 0.01));
                let plan = felt::seat_plan(&stage, *column, stacked, &counts);
                let all: Vec<Rect> = plan.hands.iter().flat_map(|(cards, _)| cards.clone()).collect();
                assert_eq!(all.len(), counts.iter().sum::<usize>());
                for card in &all {
                    assert!(card.left() >= column.x - 0.01 && card.right() <= column.x + column.w + 0.01, "{counts:?} {card:?} {column:?}");
                    // Above the line that is the clock.
                    assert!(card.bottom() < 428.0 - 13.0 && plan.under + 30.0 < 428.0 - 13.0, "{counts:?} {card:?}");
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

    /// The Rules panel has the seal of the coming round.
    fn sealed(rig: &Rig) -> bool {
        rig.table.rules_words().iter().any(|w| w.starts_with("Cards sealed "))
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
