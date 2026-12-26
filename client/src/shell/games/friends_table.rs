//! Igloo 21's friends' table: five seats against Mr. Walrus, on the site's
//! clock (`services::table`), drawn on the full table (`full_table`). The
//! shells are `games::economy`'s: what is put down is held, and saved, before
//! the site hears of it. `poll` runs on every page; `show` draws the table,
//! the cards laid one by one, seat 4 first, the Walrus last.

use banada_ui::decks::Look;
use crate::services::voices;
use banada_core::shells::Shells;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use banada_core::{
    blackjack::{self as rules, Card, Hand, Outcome, Round, Side, SideKind, Stake},
    fair::{self, Promise},
    hands::{Play, Word},
    table::{Answer, Ask, Chair, Emote, Phase, ASK_SECS, BET_SECS, BONUS_A_DAY, BONUS_SHELLS, MAX_BET, MIN_BET, PICK_SECS, REACT_EVERY_MS, REACT_SHOW_MS, SEATS},
};

use super::{cards::{rare, tonight::{self, Did, Judged}}, full_table::Clip, *};
mod bets;
mod big;
mod cloth;
mod felt;
mod pot;
mod says;
mod show;
mod words;
mod yours;
pub(super) use pot::PotTable;
use bets::{Bets, CHIPS};
use cloth::Cloth;
use felt::{Felt, MoveWords, Part};
use says::{stakes, walrus_says};

use crate::{
    games::{economy, save::{Held, Kept, Late}, stats},
    services::table::{Problem, Service},
    shell::{
        buddy::{lineup, tale},
        games::{
            full_table::{labels, Places},
            tabletop::{self as top, Stage},
        },
    },
};

/// Nothing from the site for this long, and what is held comes back.
const GIVE_UP: Duration = Duration::from_secs(10 * 60);
/// ...and it was asked this often in vain: a PC that slept tries first.
const TRIES: usize = 3;
/// What "Play for fun" bets if nothing was picked.
const FUN_BET: u32 = 25;
/// A bet put down or taken back rests before the next.
const REST: f64 = 0.7;
/// The finished round's result, while he pays and it all goes home; then a
/// press hurries it.
const STANDS: f64 = 7.5;
/// With less than this left to bet in, the result gives way sooner.
const BETS_NEED_MS: u64 = 9000;
const SKIP_AFTER: f64 = 0.35;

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
    /// How their cards look; `None`: as the player's own.
    cards: Option<Look>,
}

/// What tonight's card is told of this table, while it is on screen.
pub(super) enum Seen {
    /// A choice, and its round and beat.
    Pick((u64, u32), Judged),
    /// Your hands at the end of a round.
    Hands(Vec<Hand>),
    /// A round's shells were counted: the save's money before and after.
    Money((Shells, Shells), (Shells, Shells)),
}

/// Something put down that waits for the save.
struct Pending {
    ask: Ask,
    /// Shells it moved to `held`.
    more: u32,
    /// Half chips with them.
    halves: u32,
}

pub struct FriendsTable {
    service: Service,
    pending: Option<Pending>,
    /// The insurance question last answered by itself (round and beat), and when.
    unasked: Option<((u64, u32), f64)>,
    /// The last round's choices against the book.
    pub(in crate::shell::games) review: super::cards::review::Review,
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
    big: big::Big,
    bet: Bets,
    /// What moves on the table.
    anim: show::Show,
    /// What your own buddy does by itself when a round ends.
    emotes: crate::shell::games::full_table::emotes::Emotes,
    /// What Mr. Walrus answered when asked, for that round and beat.
    asked: Option<(u64, u64, &'static str)>,
    /// His thanks for a tip, and until when he says them.
    thanks: Option<(&'static str, f64)>,
    /// Chips lying in your ring that are not paid for yet: the purse shows
    /// what would be left.
    on_ring: u32,
    /// The last round Mr. Walrus made a face at.
    cheered: u64,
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
    /// Your choices and hands, for the card at the end of the evening.
    pub(super) seen: Vec<Seen>,
}

impl Default for FriendsTable {
    fn default() -> Self {
        FriendsTable {
            asked: None,
            thanks: None,
            service: Service::default(),
            pending: None,
            unasked: None,
            review: Default::default(),
            tell: Vec::new(),
            heard: Instant::now(),
            open: false,
            left: false,
            say: false,
            said: false,
            cloth: Cloth::default(),
            big: Default::default(),
            bet: Bets::new(),
            anim: Default::default(),
            emotes: Default::default(),
            on_ring: 0,
            cheered: 0,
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
            seen: Vec::new(),
        }
    }
}

fn repaint(ctx: &egui::Context) -> impl Fn() + Clone + Send + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}

/// The noises Mr. Walrus makes over your own round, as when you play alone
/// (#138). `told`: its end has been said.
fn walrus_noises(answer: &Answer, told: bool, time: f64) {
    let chair = answer.mine();
    let hands = chair.map_or(&[][..], |c| c.hands.as_slice());
    let came = chair.and_then(Chair::came).filter(|_| told).map(|g| 2 * g.shells + g.halves);
    let won = came.filter(|&n| n != 0).map(|n| n > 0);
    let blackjack = won == Some(true) && hands.iter().any(|h| h.outcome == Some(Outcome::Blackjack));
    let bust = won == Some(false) && hands.iter().all(|h| h.outcome == Some(Outcome::Bust));
    let big = hands.len() > 1 || hands.iter().any(|h| h.doubled);
    voices::round(came.is_some(), won, voices::Ended { blackjack, bust, big }, time);
    let turn = chair.filter(|_| !answer.over && answer.phase == Phase::Picking).and_then(|c| {
        let h = c.active()?;
        Some((h, c.hands[h].cards.len(), rules::total(&c.hands[h].cards).0))
    });
    voices::hand(turn, time);
}

/// What a round given up on did to the player's shells, once the site told it.
fn said_late(late: Late) -> String {
    match (late.won > Shells::ZERO, late.lost > Shells::ZERO) {
        (true, false) => format!("The server told how your earlier bet ended: {} shells were paid to you.", late.won.words()),
        (false, true) => format!("The server told how your earlier bet ended: {} shells were taken.", late.lost.words()),
        (true, true) => format!("The server told how your earlier bet ended: {} shells were paid and {} taken.", late.won.words(), late.lost.words()),
        (false, false) => "The server told how your earlier bet ended. Nothing more was paid or taken.".into(),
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
    if let Some(proof) = answer.opened().filter(|p| there && p.round == mine.round) {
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

impl FriendsTable {
    /// Is the table on screen?
    pub fn on_screen(&self) -> bool {
        self.open
    }

    /// The other people at the table, and the seats people are in.
    pub(super) fn company(&self) -> (usize, usize) {
        let Some(answer) = self.service.answer() else { return (0, 0) };
        let there = |(i, c): &(usize, &Chair)| !c.gone && !c.show && (!c.key.is_empty() || c.you || answer.me == Some(*i));
        let taken = answer.seats.iter().enumerate().filter(there).count();
        let others = answer.seats.iter().enumerate().filter(there).filter(|(i, c)| !c.you && answer.me != Some(*i)).count();
        (others, taken)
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
                let round = igloo.get().counted.table;
                let mut found = Vec::new();
                let money = tonight::money_of(igloo.get());
                self.tell.extend(igloo.update(|i| {
                    let held = i.held;
                    let got = economy::table_heard(i, answer, sure);
                    stats::friends21(i, answer, held);
                    // Once a round, in the save that marks it counted.
                    if i.counted.table != round {
                        found = big::rare_of(answer);
                        rare::note(i, &found);
                    }
                    if let Some(found) = checked(promise, answer, held) {
                        *verdict = Some((answer.round, found.as_ref().ok().map(|k| k.broken.is_none())));
                        match found {
                            Ok(kept) => stats::proven(i, kept),
                            Err(round) => stats::unchecked(i, round),
                        }
                    }
                    got
                }));
                if self.open && !found.is_empty() {
                    self.big.unsaid = found;
                }
                let now = tonight::money_of(igloo.get());
                if self.open && now != money {
                    self.seen.push(Seen::Money(money, now));
                }
                // A round just counted, with you at the table: its hands.
                if self.open && igloo.get().counted.table != round {
                    if let Some(chair) = answer.mine().or_else(|| answer.seats.iter().find(|c| c.you)) {
                        self.seen.push(Seen::Hands(chair.hands.clone()));
                    }
                }
                if !igloo.get().late.is_empty() {
                    for late in igloo.update(|i| std::mem::take(&mut i.late)) {
                        notes.push(Level::Info, "A round at Igloo 21 has finished", said_late(late));
                    }
                }
            }
        }
        let lost = self.service.failures() >= TRIES && self.heard.elapsed() >= GIVE_UP;
        if lost && self.pending.is_none() && !self.service.posting() && igloo.get().held.is_some() {
            let back = igloo.update(economy::table_give_up);
            if back > 0 {
                notes.push(Level::Info, "Your bet at Igloo 21 is back", format!("The server didn't answer for ten minutes, so your {} shells came back. If the round did finish, open this table within a week and it is settled.", back.words()));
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
                    let (more, halves, bet) = (waiting.more, waiting.halves, matches!(waiting.ask, Ask::Bet { .. }));
                    igloo.update(|i| economy::table_undo(i, more, halves, bet));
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
        self.hush_all();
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
        (self.cloth, self.anim, self.purse, self.stood, self.reacting, self.on_ring) = (Cloth::default(), Default::default(), None, None, false, 0);
    }

    /// The save as the top row and the book are to show it.
    pub fn shown(&self, save: &IglooSave) -> IglooSave {
        let mut shown = save.clone();
        if let Some(shells) = self.purse {
            shown.shells = shells;
        }
        rare::take_out(&mut shown, &self.big.unsaid);
        shown
    }

    /// Is what this round gave still on its way to the purse?
    fn winnings_fly(&self, answer: &Answer, time: f64) -> bool {
        answer.over && self.cleared != Some(answer.round) && answer.mine().is_some_and(|c| !c.hands.is_empty()) && !self.anim.home(answer.round, time)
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
        let answer = answer.clone();
        self.lay_cards(ui, &answer, desk.moves, time);
        // Winnings count once they have flown home.
        let flying = desk.moves && self.winnings_fly(&answer, time);
        if !(self.cloth.busy(&answer) || flying) || self.purse.is_none() {
            let save = desk.igloo.get();
            let mut shells = save.shells;
            if self.on_ring > 0 {
                shells = shells.saturating_sub(rules::in_shells(self.on_ring.into(), economy::bet_unit(save)));
            }
            self.purse = Some(shells);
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
        let late = answer.phase == Phase::Betting && (1..BETS_NEED_MS).contains(&self.service.left_ms());
        let left = if late { 0.0 } else { STANDS - (time - since) };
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
            // Under the top row, which lies over the table.
            let under = super::cards::under_row(rect, &Stage::new(ui.ctx(), rect)).min.y;
            let strip = Rect::from_min_size(pos2(rect.min.x, under), vec2(rect.width(), high)).shrink2(vec2(kit::PAGE_MARGIN_X, 0.0));
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt("trouble").max_rect(strip));
            nav = self.trouble(&mut child, &page, problem);
            rect.min.y = under + high + 4.0;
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
        let aside = self.walrus_aside(ui, desk, &answer, friends, time);
        let busy = self.cloth.busy(&answer);
        let had = self.result_stands(ui, &answer, busy, time);
        // Between rounds, with nothing left to show: the bets.
        let bare = answer.phase == Phase::Betting && !busy && had;
        let turning = self.cloth.turning.take();
        let (cloth, reactions) = (std::mem::take(&mut self.cloth), self.reactions);
        let mut places = Places::friends(rect);
        // Chips to and from the purse go where the top row drew it.
        if let Some(purse) = top::purse_place(ui) {
            places.purse = ((purse.center() - rect.min) / places.s).to_pos2();
        }
        // The book's little pay for this round, as it comes in.
        let (round, paid) = desk.igloo.get().by_book.seat;
        if round == answer.round {
            full_table::labels::by_book(ui, &places, paid);
        }
        self.anim.begin(time, desk.moves);
        self.anim.clearing(bare);
        self.anim.scene.look = desk.card_look();
        // Once the bets show, or he deals again, a count has had its time.
        if bare || !answer.over {
            self.anim.finish_count();
        }
        if let Some(turning) = turning {
            self.turn_his_card(turning, cloth.round, time);
        }
        let clock = self.clock(&answer).filter(|_| !bare).map(|c| c.1);
        let felt = Felt { places, cloth: &cloth, reactions: &reactions, moves: desk.moves, chips: true, time, bare, clock };
        self.anim.walrus_deals(&cloth, &answer);
        // The printed rules stand until a headline is up.
        let headed = !bare && answer.over && !cloth.busy(&answer) && self.anim.counted(answer.round) != Some(true);
        full_table::rack::watch_space(ui);
        felt::room(ui, &places, &mut self.anim, !headed);
        // Between rounds the last one's cards lie in the discard pile; the next
        // is dealt from a fresh shuffle.
        if bare {
            self.anim.scene.discards(ui.painter(), &places, self.anim.scene.swept());
        }
        full_table::felt_toys(ui, &places, &mut self.anim.scene, true);
        {
            let save = desk.igloo.get();
            let owns = rules::chips_in(self.purse.unwrap_or(save.shells), economy::bet_unit(save));
            full_table::play_stack(ui, &places, &mut self.anim.scene, owns.into(), true);
        }
        felt.walrus_cards(ui, &mut self.anim, &answer);
        let thanks = self.thanks.filter(|t| time < t.1).map(|t| t.0.to_owned());
        let asked = self.asked.filter(|a| (a.0, a.1) == (answer.round, answer.beat.into())).map(|a| a.2.to_owned());
        let told = self.anim.told(answer.round);
        let poked = self.anim.scene.poked().map(str::to_owned);
        let says = poked.or(thanks).or(asked).or(aside).unwrap_or_else(|| super::full_table::insure::said(ui.ctx(), walrus_says(&cloth, &answer, bare, told).to_owned()));
        // While his card turns slowly the room is quiet.
        let says = if cloth.hushed() { String::new() } else { says };
        if !says.is_empty() {
            labels::bubble(ui, &places, &mut self.anim.scene, &says);
        }
        felt.seats(ui, &mut self.anim, &answer, &faces, &|chair, gain, has| stakes(&answer, chair, gain, has, bare));
        self.on_ring = 0;
        if answer.me.is_some() {
            self.mine(ui, &felt, desk, &answer, &faces, time);
        } else {
            nav = self.watching(ui, &felt, &answer, &faces).or(nav);
        }
        let ended = answer.over && !busy && !bare;
        let into = if ended { self.result(ui, &felt, desk, &answer) } else { None };
        if !busy && !bare {
            self.plate(ui, &felt, &answer, into);
        }
        if !busy {
            self.fair(ui, &felt, &answer);
        }
        // All keys are gone while the big number or the hush is on.
        if !cloth.hushed() && !self.anim.scene.number_up() {
            self.tips(ui, &felt, desk, &answer, time);
        }
        let mine = answer.mine().map(felt::amounts_of);
        self.anim.scene.finish(ui, &places, &|n| mine.as_ref().map_or_else(|| n.to_string(), |say| say(n)));
        let chairs: Vec<_> = answer.seats.iter().map(|c| felt::amounts(c, bare)).collect();
        self.anim.paint_theirs(ui, &places, &|seat, n| chairs.get(seat).map_or_else(|| n.to_string(), |say| say(n)));
        self.anim.done(bare);
        // How it ended is told: the top row may count it.
        if bare || !answer.over || ended && !self.anim.scene.counting() {
            self.big.unsaid.clear();
        }
        self.cloth = cloth;
        self.after_hush(ended || bare || !answer.over);
        walrus_noises(&answer, ended && told, time);
        self.presses(ui, &places, rect, &answer, ended, time);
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

    fn face(&self, seat: usize, chair: &Chair, answer: &Answer, desk: &Desk, friends: &[Friend], crown: bool) -> Option<Face> {
        if answer.me == Some(seat) || chair.you {
            return Some(Face { buddy: Some(Dressed { crown, ..desk.dressed() }), pal: desk.name(), owner: "You".into(), standing: None, named: true, cards: None });
        }
        if chair.key.is_empty() {
            return None;
        }
        Some(match friends.iter().find(|f| f.key == chair.key) {
            Some(f) => Face { buddy: Some(Dressed { crown: f.crown || f.night_crown, star: f.night_crown, ..Dressed::from_card(&f.card) }), pal: f.card.name.clone(), owner: lineup::owner(f).to_owned(), standing: f.card.shown(f.standing), named: true, cards: Some(their_look(&f.card, desk.card_look())) },
            None => Face { buddy: None, pal: "A buddy".into(), owner: "A friend".into(), standing: None, named: false, cards: None },
        })
    }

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
            "over" | "bonus" | "win-huge" | "win-flip" | "win-rare" | "win-blackjack" => Some(fake::DONE),
            _ => None,
        };
        igloo.update(|i| {
            i.shells = i.shells.max(Shells::from(if state == "split" { 940u32 } else { 1140 }));
            (i.held, i.last_paid, i.today.table_bonuses) = (held.map(|round| Held { round, shells: fake::BET, unit: Shells::from(1u32), halves: 0 }), 0, 0);
            // A big win is counted into the book each time it is shown.
            if state.starts_with("win-") {
                i.counted.table = 0;
            }
            if state.starts_with("rich") {
                // A village that makes a chip worth millions. The purse first:
                // a small one holds the chip down, and the loop would not end.
                i.shells = Shells::from(46_400_000_000u64);
                while economy::bet_unit(i) < Shells::from(fake::RICH_UNIT) {
                    i.bricks.crew.iter_mut().for_each(|n| *n += 1);
                }
                i.held = i.held.map(|h| Held { shells: 150, unit: fake::RICH_UNIT.into(), ..h });
            }
        });
        let (bet, unit) = match state {
            "betting" => (30, 1),
            "rich-betting" => (150, fake::RICH_UNIT),
            _ => (25, 1),
        };
        if state.ends_with("betting") {
            self.bet.set(fake::ROUND, unit.into(), bet, [5, 10, 0]);
        } else {
            self.bet.remember(bet, unit.into());
        }
        // A finished round is laid out, as if the page had watched it; a big
        // win lies there just before his turn.
        self.cloth.looked = matches!(state, "over" | "bonus") || state.starts_with("win-");
        if state.starts_with("win-") {
            let keys: Vec<String> = friends.others().iter().map(|f| f.key.clone()).collect();
            if let Ok(answer) = fake::new(state, &keys)(Ok(None)) {
                self.cloth.reconcile(&answer);
                while let Some(next @ Some(_)) = self.cloth.next(&answer) {
                    self.cloth.put(&answer, next);
                }
                // His second card is still to come, so that the page has
                // looked before he turns it.
                self.cloth.walrus = 1;
            }
        }
    }
}

/// A press or a key that hurries a result away.
fn hurried(ui: &egui::Ui, table: Rect) -> bool {
    // Keys and clicks on the player card aren't for the table.
    if crate::shell::buddy::lineup::asked_card(ui.ctx()).is_some() {
        return false;
    }
    let key = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
    let click = ui.input(|i| i.pointer.primary_clicked()).then(|| ui.input(|i| i.pointer.interact_pos())).flatten();
    // Not a click on the book that lies over the table.
    let click = click.is_some_and(|p| table.contains(p) && ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id()));
    click || key(egui::Key::Space) || key(egui::Key::Enter)
}

/// Somebody else in a seat could still bet, and the cards wait for them.
fn others_to_bet(answer: &Answer) -> bool {
    answer.seats.iter().enumerate().any(|(i, c)| answer.me != Some(i) && !c.key.is_empty() && !c.show && !c.gone && !c.away && c.bet == 0)
}

#[cfg(test)]
mod tests;
