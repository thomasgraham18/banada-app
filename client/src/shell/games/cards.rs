//! Igloo 21: the table with the Old Walrus. The rules and the money are in
//! `games::blackjack`, which decides a whole action at once; this page lays
//! the cards down one by one, and only once they are safely on disk, so
//! quitting never takes a card back.

use std::time::Duration;

use super::*;
use crate::games::{
    blackjack::{self as rules, Gain, Outcome, Round, Stake, MAX_BET, MIN_BET},
    economy::{walrus, walrus_would_help, WALRUS},
};
use igloo_art::Walrus;

/// Seconds between two cards.
const BEAT: f64 = 0.32;
/// The same while the walrus turns its card over and draws: slow enough to
/// follow.
const WALRUS_BEAT: f64 = 0.6;
/// How long a card slides.
const SLIDE: f32 = 0.22;
/// How long the result takes to appear.
const RESULT: f32 = 0.25;
/// "Deal again" comes up where STAND was: a click too many must not bet.
const REST: f64 = 0.7;
/// The table is drawn on this grid.
const TABLE: Vec2 = Vec2::new(900.0, 440.0);
/// The table's edge, which the walrus sits behind.
const EDGE: f32 = 164.0;
/// The strip between the walrus's cards and the player's: the house rules
/// while a hand is played, the result after it.
const STRIP: (f32, f32) = (262.0, 316.0);

/// How many cards lie on the table so far.
#[derive(Clone, PartialEq, Debug, Default)]
struct Laid {
    hands: Vec<usize>,
    dealer: usize,
    /// The dealer's second card lies open.
    open: bool,
}

impl Laid {
    fn all(round: &Round) -> Laid {
        Laid { hands: round.hands.iter().map(|h| h.cards.len()).collect(), dealer: if round.over() { round.dealer.len() } else { 2 }, open: round.over() }
    }

    /// Lay the next card (or open the dealer's). False when nothing is left to do.
    fn next(&mut self, round: &Round) -> bool {
        let goal = Laid::all(round);
        self.hands.resize(goal.hands.len(), 1);
        if goal == *self {
            return false;
        }
        // The deal goes around: player, dealer, player, dealer.
        let mine = self.hands[0];
        if round.hands.len() == 1 && mine < 2 && self.dealer >= mine {
            self.hands[0] += 1;
        } else if self.dealer < 2 {
            self.dealer += 1;
        } else if let Some(i) = (0..goal.hands.len()).find(|i| self.hands[*i] < goal.hands[*i]) {
            self.hands[i] += 1;
        } else if !self.open {
            self.open = true;
        } else {
            self.dealer += 1;
        }
        true
    }
}

pub struct Cards {
    /// Shells to bet, or a treat.
    bet: u32,
    treat: Option<Treat>,
    laid: Laid,
    /// When the last card was laid.
    at: f64,
    /// The page knows what lies on the table (not right after it opens).
    looked: bool,
    /// What the purse shows until the hand is over: no peeking at the result.
    purse: Option<IglooSave>,
    /// "On the house", just now.
    helped: bool,
    problem: Option<&'static str>,
    /// Something was played since the page opened.
    played: bool,
}

impl Default for Cards {
    fn default() -> Self {
        Cards { bet: 25, treat: None, laid: Laid::default(), at: 0.0, looked: false, purse: None, helped: false, problem: None, played: false }
    }
}

impl Cards {
    pub fn left(&mut self) {
        // The bet stays for the next visit.
        *self = Cards { bet: self.bet, treat: self.treat, ..Cards::default() };
    }

    /// Debug builds: `hand`, `lost`, `pushed`, `bust`, `blackjack`, `split` or
    /// `both` (split, and over) on the table.
    #[cfg(debug_assertions)]
    pub fn preview(&mut self, words: &[&str], igloo: &mut Igloo) {
        for word in words {
            igloo.update(|s| match *word {
                // A ten and a four against a nine.
                "hand" => rules::set_up(s, Stake::Shells(50), &[8, 24], &[&[9, 29]]),
                // Eighteen against nineteen.
                "lost" => {
                    rules::set_up(s, Stake::Shells(25), &[8, 25], &[&[9, 33]]);
                    rules::stand(s);
                }
                "pushed" => {
                    rules::set_up(s, Stake::Sardine, &[7, 25], &[&[9, 33]]);
                    rules::stand(s);
                }
                "both" => {
                    rules::set_up(s, Stake::Shells(100), &[8, 25], &[&[7, 28, 50], &[20, 2, 48]]);
                    rules::stand(s);
                    rules::stand(s);
                }
                "bust" => {
                    rules::set_up(s, Stake::Shells(50), &[8, 24], &[&[9, 29, 50]]);
                    rules::stand(s);
                }
                "blackjack" => {
                    rules::set_up(s, Stake::Shells(100), &[8, 24], &[&[13, 11]]);
                    rules::stand(s);
                }
                "split" => rules::set_up(s, Stake::Salmon, &[5, 24], &[&[7, 28], &[20, 2, 40]]),
                _ => {}
            });
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk) -> Option<Nav> {
        let time = ui.input(|i| i.time);
        self.lay(ui, desk, time);
        let busy = self.busy(desk);
        if !busy {
            self.purse = None;
        }
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                let shown = self.purse.as_ref().unwrap_or(desk.igloo.get()).clone();
                let over = shown.table.round.as_ref().filter(|r| r.over() && !busy);
                let change = over.map(result).filter(|r| !r.change.is_empty()).map(|r| (r.change, r.color));
                nav = header_with(ui, Page::Igloo21, "Cards with the Old Walrus", "Igloo 21", &shown, change.as_ref());
                let width = ui.available_width().min(1100.0);
                let (rect, _) = ui.allocate_exact_size(vec2(width, width * TABLE.y / TABLE.x), Sense::hover());
                self.table(ui, rect, desk, time, busy);
                ui.add_space(space::M);
                self.controls(ui, desk, busy, time);
                ui.add_space(space::L);
                kit::dashed_note(
                    ui,
                    "House rules",
                    "Get closer to 21 than the walrus without going over. Six decks. The walrus draws to 16 and stands on every 17. A blackjack (an ace and a \
                     ten with your first two cards) pays 3 to 2, in whole shells. Double on your first two cards for one more card. Split two cards of the \
                     same rank once; split aces get one card each. A won treat brings another one; a blackjack turns a sardine into a salmon. Play shells only: they can't be \
                     bought or cashed in.",
                );
            });
        });
        nav
    }

    /// Lay the next card when its time has come and everything is saved.
    fn lay(&mut self, ui: &egui::Ui, desk: &mut Desk, time: f64) {
        let settled = desk.igloo.settled();
        let Some(round) = &desk.igloo.get().table.round else { return };
        if !std::mem::replace(&mut self.looked, true) || !desk.moves && settled {
            // What was there before, or no movement wanted: all at once.
            self.laid = Laid::all(round);
            return;
        }
        if !settled {
            ui.ctx().request_repaint_after(Duration::from_millis(10));
            return;
        }
        if self.laid != Laid::all(round) {
            let walrus = self.laid.hands == Laid::all(round).hands && self.laid.dealer >= 2;
            if time - self.at >= if walrus { WALRUS_BEAT } else { BEAT } {
                self.laid.next(round);
                self.at = time;
            }
            ui.ctx().request_repaint();
        } else if time - self.at < f64::from(SLIDE + RESULT) {
            ui.ctx().request_repaint();
        }
    }

    /// How far the result has come up, 0 to 1.
    fn result_shown(&self, time: f64, moves: bool) -> f32 {
        if moves { (((time - self.at) as f32 - SLIDE) / RESULT).clamp(0.0, 1.0) } else { 1.0 }
    }

    /// Cards are still on their way.
    fn busy(&self, desk: &mut Desk) -> bool {
        let settled = desk.igloo.settled();
        !settled || desk.igloo.get().table.round.as_ref().is_some_and(|r| self.looked && self.laid != Laid::all(r))
    }

    /// Do something at the table, and keep the purse as it was before what
    /// comes of it. `stake`: this costs another stake.
    fn act(&mut self, desk: &mut Desk, stake: Option<Stake>, change: impl FnOnce(&mut IglooSave)) {
        let mut before = desk.igloo.get().clone();
        if let Some(stake) = stake.filter(|s| s.affordable(&before)) {
            stake.take(&mut before);
        }
        desk.igloo.update(change);
        self.purse = Some(before);
        (self.helped, self.played) = (false, true);
    }

    // ------------------------------------------------------------ Table ---

    fn table(&self, ui: &egui::Ui, rect: Rect, desk: &Desk, time: f64, busy: bool) {
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        kit::paint::neon_rect(ui.painter(), rect, 1.0, kit::accent().gamma_multiply(0.4), 0.3);
        let k = rect.width() / TABLE.x;
        let at = |x: f32, y: f32| rect.min + vec2(x, y) * k;
        let round = desk.igloo.get().table.round.as_ref();
        // How it ended, once everybody can see it.
        let ended = round.filter(|r| r.over() && !busy);
        let outcomes: Vec<Outcome> = ended.iter().flat_map(|r| &r.hands).filter_map(|h| h.outcome).collect();
        let won = outcomes.iter().any(|o| matches!(o, Outcome::Win | Outcome::Blackjack));

        // The walrus and the edge it leans on.
        let face = if outcomes.contains(&Outcome::Blackjack) {
            Walrus::Surprised
        } else if won || self.helped {
            Walrus::Pleased
        } else if outcomes.iter().any(|o| matches!(o, Outcome::Lose | Outcome::Bust)) {
            Walrus::Winking
        } else if busy && self.laid.open {
            Walrus::Thinking
        } else {
            Walrus::Calm
        };
        igloo_art::paint_walrus(&painter, at(450.0, EDGE), 196.0 * k, face, Default::default());
        painter.rect_filled(Rect::from_min_max(at(0.0, EDGE), rect.max).shrink2(vec2(2.0, 0.0)).with_max_y(rect.bottom() - 2.0), 0, kit::look().ground);
        kit::paint::neon_line(&painter, vec![at(24.0, EDGE), at(876.0, EDGE)], 3.0, kit::VIOLET);
        let line = self.walrus_says(round, &outcomes, busy);
        let galley = painter.layout(line, text(14.0), kit::TEXT, 230.0 * k);
        let bubble = Rect::from_min_size(at(604.0, 40.0), galley.size() + vec2(24.0, 18.0));
        painter.rect_stroke(bubble, 0, Stroke::new(1.0, kit::VIOLET.gamma_multiply(0.7)), egui::StrokeKind::Inside);
        let tip = [bubble.left_center() + vec2(0.0, -7.0), at(568.0, 78.0), bubble.left_center() + vec2(0.0, 7.0)];
        painter.add(egui::Shape::line(tip.to_vec(), Stroke::new(1.0, kit::VIOLET.gamma_multiply(0.7))));
        painter.galley(bubble.min + vec2(12.0, 9.0), galley, kit::TEXT);

        let aurora = desk.igloo.get().uses(Item::CardBacks);
        // The shoe the cards come from.
        for i in 0..3 {
            let card = Rect::from_min_size(at(804.0 + 4.0 * i as f32, 184.0 + 3.0 * i as f32), igloo_art::CARD * 0.66 * k);
            igloo_art::paint_card_back(&painter, card, aurora, Default::default());
        }

        let mut mine = 0;
        if let Some(round) = round {
            let slid = (((time - self.at) as f32) / SLIDE).clamp(0.0, 1.0);
            let slid = if desk.moves { 1.0 - (1.0 - slid).powi(3) } else { 1.0 };
            let goal = Laid::all(round);
            // Which card is the one on its way (the last one laid).
            let newest = newest(&self.laid, round);
            let from = at(808.0, 187.0);
            let card = |x: f32, y: f32, size: f32, card: Option<rules::Card>, flying: bool, dim: bool| {
                let to = at(x, y);
                let min = if flying { from.lerp(to, slid) } else { to };
                let rect = Rect::from_min_size(min, igloo_art::CARD * size * k);
                match card {
                    Some(c) => face_up(&painter, rect, c, dim),
                    None => igloo_art::paint_card_back(&painter, rect, aurora, Default::default()),
                }
            };
            let shown = self.laid.dealer.min(round.dealer.len());
            let step = if shown > 5 { 46.0 } else { 66.0 };
            let x = 450.0 - (step * shown.saturating_sub(1) as f32 + 60.0) / 2.0;
            // The hidden card turns over: narrow to its edge, then wide again.
            let turning = self.laid.open && shown == 2 && slid < 1.0;
            for (i, c) in round.dealer.iter().take(shown).enumerate() {
                let x = x + step * i as f32;
                if i == 1 && turning {
                    let full = Rect::from_min_size(at(x, 172.0), igloo_art::CARD * 0.7 * k);
                    let width = full.width() * (1.0 - 2.0 * slid).abs().max(0.04);
                    let thin = Rect::from_center_size(full.center(), vec2(width, full.height()));
                    if slid > 0.5 {
                        face_up(&painter, thin, *c, false);
                    } else {
                        igloo_art::paint_card_back(&painter, thin, aurora, Default::default());
                    }
                    continue;
                }
                let seen = i != 1 || self.laid.open;
                card(x, 172.0, 0.7, seen.then_some(*c), newest == Some((None, i)), false);
            }
            if shown >= 2 {
                let sees: Vec<_> = if self.laid.open { round.dealer[..shown].to_vec() } else { vec![round.dealer[0]] };
                count(&painter, at(x - 34.0, 213.0), &sees, kit::VIOLET);
            }

            let hands = round.hands.len();
            for (h, hand) in round.hands.iter().enumerate() {
                let laid = self.laid.hands.get(h).copied().unwrap_or(0).min(hand.cards.len());
                let middle = if hands == 1 { 450.0 } else { 330.0 + 260.0 * h as f32 };
                let step = match (hands, laid) {
                    // Side by side while there is room.
                    (1, ..=3) => 74.0,
                    (1, ..=5) => 58.0,
                    _ => 34.0,
                };
                let x = middle - (step * laid.saturating_sub(1) as f32 + 64.0) / 2.0;
                let active = !busy && round.active() == Some(h);
                let dim = hands == 2 && !active && !round.over();
                for (i, c) in hand.cards.iter().take(laid).enumerate() {
                    card(x + step * i as f32, 324.0, 0.76, Some(*c), newest == Some((Some(h), i)), dim);
                }
                if laid == 0 {
                    continue;
                }
                let cards = &hand.cards[..laid];
                count(&painter, at(x - 34.0, 369.0), cards, if active { kit::accent() } else { kit::MUTED });
                if hands == 1 || active {
                    mine = rules::total(cards).0;
                }
                let y = 427.0;
                // One hand's result is the round's: the banner says it.
                if let Some(outcome) = hand.outcome.filter(|_| !busy && hands == 2) {
                    let (words, color) = match outcome {
                        Outcome::Blackjack => ("Blackjack!", kit::MINT),
                        Outcome::Win => ("You win", kit::MINT),
                        Outcome::Push => ("Push", kit::TEXT_BODY),
                        Outcome::Lose => ("Walrus wins", kit::MUTED),
                        Outcome::Bust => ("Over 21", kit::MUTED),
                    };
                    centred(&painter, at(middle, y), words, 13.0, color, 0.16);
                } else if active && hands == 2 {
                    centred(&painter, at(middle, y), "This hand", 11.0, kit::accent(), 0.16);
                }
            }
            // The stake, beside the cards.
            let stakes: u32 = round.hands.iter().map(|h| 1 + u32::from(h.doubled)).sum();
            if goal.hands.len() == self.laid.hands.len() {
                stake(&painter, at(792.0, 340.0), k, round.stake, stakes);
            }
        }
        let strip = Rect::from_min_max(at(220.0, STRIP.0), at(680.0, STRIP.1));
        if let Some(round) = ended {
            banner(&painter, strip, k, &result(round), self.result_shown(time, desk.moves));
        } else {
            centred(&painter, strip.center(), "Blackjack pays 3 to 2 · the walrus stands on 17", 10.0, kit::MUTED, 0.14);
        }
        self.player(ui, &painter, at(92.0, 412.0), k, desk, time, mine, &outcomes, busy);
    }

    /// The buddy sits on the player's side and feels every card.
    #[allow(clippy::too_many_arguments)]
    fn player(&self, ui: &egui::Ui, painter: &Painter, foot: Pos2, k: f32, desk: &Desk, time: f64, mine: u32, outcomes: &[Outcome], busy: bool) {
        let d = desk.dressed();
        let size = 118.0 * k * (0.5 + 0.5 * d.relative_size().min(1.0));
        let t = time as f32;
        let mut foot = foot;
        let mut pose = kit::sprite::Pose::default();
        let cheers = outcomes.iter().any(|o| matches!(o, Outcome::Win | Outcome::Blackjack));
        let bust = !busy && !outcomes.is_empty() && outcomes.iter().all(|o| *o == Outcome::Bust) || busy && mine > 21;
        let playing = desk.igloo.get().table.playing();
        let lost = !cheers && !bust && outcomes.iter().any(|o| matches!(o, Outcome::Lose | Outcome::Bust));
        let nervous = !cheers && !bust && playing && (12..=16).contains(&mine);
        if desk.moves {
            let since = (time - self.at) as f32;
            if cheers && since < 3.0 {
                foot.y -= 20.0 * k * (since * 7.0).sin().abs() * (1.0 - since / 3.0);
                ui.ctx().request_repaint();
            } else if nervous {
                foot.x += (t * 26.0).sin() * 1.1 * k;
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
        }
        if nervous {
            // Drawn in a little.
            pose.scale = vec2(1.03, 0.95);
        } else if lost {
            // A sigh, no more: it is only a game.
            pose.scale = vec2(1.04, 0.92);
        }
        let stands = buddy::standing(&d, foot, size);
        art::paint_buddy(painter, &d, stands, size, pose);
        if bust {
            let (eyes, reach) = art::eyes(&d);
            let at = pos2(stands.x + (eyes.x - 0.5) * size, stands.y - (1.0 - eyes.y) * size);
            igloo_art::paint_paws(painter, at, reach * size * 1.15, art::glow_color(d.buddy.glow));
        }
        let word = match () {
            _ if cheers => "Hooray!",
            _ if bust => "Can't look",
            _ if lost => "Next time",
            _ if outcomes.contains(&Outcome::Push) => "Phew",
            _ if nervous => "Hmm...",
            _ => return,
        };
        centred(painter, pos2(foot.x, foot.y - size * 0.86 - 12.0 * k), word, 11.0, kit::TEXT_BODY, 0.12);
    }

    fn walrus_says(&self, round: Option<&Round>, outcomes: &[Outcome], busy: bool) -> String {
        if self.helped {
            return format!("{WALRUS} shells, on the house. Everybody has nights like that.");
        }
        let Some(round) = round else { return "Evening. Take a seat, the ice is dry.".into() };
        if busy {
            return if self.laid.open && self.laid.hands == Laid::all(round).hands { "Let me see...".into() } else { "Mind the cold ones.".into() };
        }
        if !round.over() {
            return match rules::total(&round.hands[round.active().unwrap_or(0)].cards).0 {
                0..=11 => "One more can't hurt you.".into(),
                12..=16 => "A tricky one. No hurry.".into(),
                _ => "Looks fine from here.".into(),
            };
        }
        let dealer = rules::total(&round.dealer).0;
        match outcomes.first() {
            Some(Outcome::Lose) if rules::natural(&round.dealer) => "An ace and a ten. Sorry about that.".into(),
            Some(Outcome::Blackjack) => "Well, I'll be. A blackjack!".into(),
            Some(Outcome::Win) if dealer > 21 => format!("{dealer}. My flippers slipped."),
            Some(Outcome::Win) => "Well played. That's yours.".into(),
            Some(Outcome::Push) => format!("{dealer} each. Nobody wins, nobody loses."),
            Some(Outcome::Bust) => "One too many. Happens to me all the time.".into(),
            _ => format!("{dealer} for me. Another one?"),
        }
    }

    // --------------------------------------------------------- Controls ---

    fn controls(&mut self, ui: &mut egui::Ui, desk: &mut Desk, busy: bool, time: f64) {
        let save = desk.igloo.get();
        if let Some(round) = save.table.round.as_ref().filter(|r| !r.over() || busy) {
            let over = round.over();
            let stake = round.stake;
            let ready = !busy && !over;
            let (double, split) = (ready && rules::can_double(save), ready && rules::can_split(save));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::M;
                let before = self.laid.clone();
                if kit::primary_button(ui, "Stand", ready) {
                    self.act(desk, None, rules::stand);
                }
                if kit::secondary_button(ui, "Hit", ready) {
                    self.act(desk, None, rules::hit);
                }
                if kit::secondary_button(ui, "Double", double) {
                    self.act(desk, Some(stake), rules::double);
                }
                if kit::secondary_button(ui, "Split", split) {
                    self.act(desk, Some(stake), rules::split);
                    // One card of the pair to each side.
                    self.laid = Laid { hands: vec![1, 1], ..before };
                }
                if self.purse.is_some() && ready {
                    ui.ctx().request_repaint();
                }
            });
            return;
        }

        if walrus_would_help(save) {
            ui.horizontal(|ui| {
                ui.label(RichText::new("The Old Walrus noticed your empty purse.").font(text(14.0)).color(kit::TEXT));
                if kit::small_button(ui, &format!("Take {WALRUS} shells"), true) {
                    self.helped = desk.igloo.update(walrus);
                }
            });
            ui.add_space(space::S);
        }
        self.bets(ui, desk, time);
    }

    fn bets(&mut self, ui: &mut egui::Ui, desk: &mut Desk, time: f64) {
        let save = desk.igloo.get();
        // A bet from last time may be more than there is now.
        self.bet = self.bet.min(save.shells).min(MAX_BET);
        self.treat = self.treat.filter(|t| t.count(save) > 0);
        // After a hand the next one is one click away; the chips are below.
        let again = save.table.round.is_some();
        if again {
            self.deal_row(ui, desk, time, "Deal again");
            ui.add_space(space::S);
        }
        self.chips(ui, desk);
        if !again {
            ui.add_space(space::S);
            self.deal_row(ui, desk, time, "Deal");
        }
    }

    fn chips(&mut self, ui: &mut egui::Ui, desk: &Desk) {
        let save = desk.igloo.get();
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(space::S, space::S);
            for chip in [5u32, 25, 100] {
                let enabled = self.treat.is_some() || self.bet + chip <= MAX_BET.min(save.shells);
                if chip_button(ui, chip, enabled) {
                    self.bet = if self.treat.take().is_some() { chip } else { self.bet + chip };
                    changed = true;
                }
            }
            if kit::small_button(ui, "Clear", self.bet > 0 || self.treat.is_some()) {
                (self.bet, self.treat, changed) = (0, None, true);
            }
            ui.add_space(space::M);
            for treat in [Treat::Sardine, Treat::Salmon] {
                let have = treat.count(save) > 0;
                if treat_button(ui, treat, self.treat == Some(treat), have) {
                    self.treat = if self.treat == Some(treat) { None } else { Some(treat) };
                    changed = true;
                }
            }
        });
        if changed {
            self.problem = None;
            // The words beside "Deal again" are above this.
            ui.ctx().request_repaint();
        }
    }

    fn deal_row(&mut self, ui: &mut egui::Ui, desk: &mut Desk, time: f64, label: &str) {
        let stake = match self.treat {
            Some(Treat::Salmon) => Stake::Salmon,
            Some(_) => Stake::Sardine,
            None => Stake::Shells(self.bet),
        };
        let fine = self.treat.is_some() || (MIN_BET..=MAX_BET).contains(&self.bet);
        let rested = !self.played || time - self.at >= REST;
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_secs_f64((REST - (time - self.at)).max(0.0)));
        }
        ui.horizontal(|ui| {
            // Coral: STAND is gone, so this is the one thing to do now.
            if kit::primary_button(ui, label, fine && rested) {
                self.deal(desk, stake, rules::fresh_seed, time);
                ui.ctx().request_repaint();
            }
            ui.add_space(space::S);
            let words = match (self.treat, self.bet) {
                (Some(t), _) => format!("Betting one {}. A win brings another.", t.label().to_lowercase()),
                (None, 0) => format!("Put {MIN_BET} to {MAX_BET} shells on the table, or a treat."),
                (None, n) => format!("Betting {n} shells."),
            };
            let words = self.problem.unwrap_or(&words);
            ui.label(RichText::new(words).font(text(14.0)).color(kit::TEXT));
        });
    }

    fn deal(&mut self, desk: &mut Desk, stake: Stake, seed: impl FnOnce() -> u64, time: f64) {
        let mut problem = None;
        self.act(desk, Some(stake), |s| problem = rules::deal(s, stake, seed).err());
        self.problem = problem;
        if problem.is_none() {
            (self.laid, self.at) = (Laid { hands: vec![0], ..Laid::default() }, time - BEAT);
        } else {
            self.purse = None;
        }
    }
}

/// How a round ended, in words.
struct Ending {
    title: &'static str,
    /// "+25 shells"; empty if nothing changed.
    change: String,
    totals: String,
    color: Color32,
}

fn result(round: &Round) -> Ending {
    let gain = round.gain();
    let total = gain.shells + gain.sardines + gain.salmon;
    let dealer = rules::total(&round.dealer).0;
    let only = if round.hands.len() == 1 { round.hands[0].outcome } else { None };
    let (title, color) = match only {
        Some(Outcome::Blackjack) => ("Blackjack!", kit::MINT),
        Some(Outcome::Bust) => ("Over 21, walrus wins", kit::AMBER),
        Some(Outcome::Lose) if rules::natural(&round.dealer) => ("Walrus has blackjack", kit::AMBER),
        Some(Outcome::Win) if dealer > 21 => ("Walrus is over, you win", kit::MINT),
        Some(Outcome::Push) => ("Push", kit::WARM_WHITE),
        _ if total > 0 => ("You win", kit::MINT),
        _ if total < 0 => ("Walrus wins", kit::AMBER),
        _ => ("Even", kit::WARM_WHITE),
    };
    let mine: Vec<String> = round.hands.iter().map(|h| h.total().to_string()).collect();
    Ending { title, change: change(gain), totals: format!("You {} · walrus {dealer}", mine.join(" and ")), color }
}

fn change(gain: Gain) -> String {
    let part = |n: i64, one: &str, many: &str| (n != 0).then(|| format!("{n:+} {}", if n.abs() == 1 { one } else { many }));
    let parts = [part(gain.shells, "shell", "shells"), part(gain.sardines, "sardine", "sardines"), part(gain.salmon, "salmon", "salmon")];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// The result, in the middle of the table until the next deal.
fn banner(painter: &Painter, rect: Rect, k: f32, ending: &Ending, shown: f32) {
    if shown <= 0.0 {
        return;
    }
    let ease = 1.0 - (1.0 - shown).powi(3);
    let rect = Rect::from_center_size(rect.center(), rect.size() * vec2(0.8 + 0.2 * ease, 1.0));
    let color = ending.color.gamma_multiply(ease);
    painter.rect_filled(rect, 0, kit::look().ground);
    painter.rect_filled(rect, 0, ending.color.gamma_multiply(0.1 * ease));
    kit::paint::neon_rect(painter, rect, 2.0, color, 0.8 * ease);
    let back = if ending.change.is_empty() { "bet returned" } else { &ending.change };
    let words = format!("{} · {back}", ending.title).to_uppercase();
    // As large as fits.
    let lay = |size: f32| painter.layout_job(kit::spaced_job(&words, kit::mono_bold(size), color, 0.06));
    let size = 21.0 * k;
    let wide = lay(size).size().x;
    let title = lay(size * ((rect.width() - 24.0 * k) / wide).min(1.0));
    painter.galley(rect.center() - vec2(0.0, 9.0 * k) - title.size() / 2.0, title, color);
    centred(painter, rect.center() + vec2(0.0, 15.0 * k), &ending.totals, (12.0 * k).max(10.0), kit::TEXT.gamma_multiply(ease), 0.12);
}

/// The card laid last: whose (`None` = the dealer's) and which.
fn newest(laid: &Laid, round: &Round) -> Option<(Option<usize>, usize)> {
    if laid.dealer > 2 {
        return Some((None, laid.dealer - 1));
    }
    if laid.open {
        // Turning a card over moves nothing.
        return None;
    }
    let extra = laid.hands.iter().enumerate().rev().find(|(_, n)| **n > 2 || laid.hands.len() == 2 && **n == 2);
    if let Some((h, n)) = extra {
        return Some((Some(h), n - 1));
    }
    if laid.hands.len() == 2 || round.hands.len() == 2 {
        return None;
    }
    let mine = laid.hands.first().copied().unwrap_or(0);
    match (mine, laid.dealer) {
        (0, _) => None,
        (m, d) if m > d => Some((Some(0), m - 1)),
        (_, d) => Some((None, d - 1)),
    }
}

/// A card's front: its rank and suit in the corner, the suit large.
fn face_up(painter: &Painter, rect: Rect, card: rules::Card, dim: bool) {
    let color = igloo_art::suit_color(card.suit());
    let line = if dim { color.gamma_multiply(0.45) } else { color };
    painter.rect_filled(rect, 0, kit::look().ground);
    kit::paint::neon_rect(painter, rect, 1.5, line, if dim { 0.0 } else { 0.35 });
    let k = rect.width() / igloo_art::CARD.x;
    let rank = painter.layout_no_wrap(card.face().to_owned(), text_strong(24.0 * k), if dim { kit::MUTED } else { kit::WARM_WHITE });
    painter.galley(rect.min + vec2(9.0, 5.0) * k, rank, kit::WARM_WHITE);
    let small = Rect::from_min_size(rect.min + vec2(9.0, 36.0) * k, Vec2::splat(15.0 * k));
    igloo_art::paint_suit(painter, small, card.suit());
    let large = Rect::from_center_size(rect.center() + vec2(9.0, 16.0) * k, Vec2::splat(42.0 * k));
    igloo_art::paint_suit(painter, large, card.suit());
}

/// A total in a small box; "4/14" while an ace can be both.
fn count(painter: &Painter, at: Pos2, cards: &[rules::Card], color: Color32) {
    let (total, soft) = rules::total(cards);
    let words = if soft && total != 21 { format!("{}/{total}", total - 10) } else { total.to_string() };
    let galley = painter.layout_no_wrap(words, mono(14.0), kit::WARM_WHITE);
    let rect = Rect::from_center_size(at, galley.size() + vec2(12.0, 8.0));
    let rect = rect.translate(vec2(-(rect.width() - 30.0).max(0.0) / 2.0, 0.0));
    painter.rect_filled(rect, 0, kit::look().ground);
    painter.rect_stroke(rect, 0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() / 2.0, galley, kit::WARM_WHITE);
}

fn chip_color(chip: u32) -> Color32 {
    match chip {
        5 => kit::MINT,
        25 => kit::AMBER,
        _ => kit::VIOLET,
    }
}

/// What is on the table: chips, or the treat itself.
fn stake(painter: &Painter, at: Pos2, k: f32, stake: Stake, stakes: u32) {
    let words = match stake {
        Stake::Shells(n) => {
            let mut left = n * stakes;
            let mut y = 0.0;
            for chip in [100, 25, 5] {
                while left >= chip && y < 60.0 {
                    left -= chip;
                    let c = at + vec2(28.0 * k, 28.0 * k - y * k);
                    let oval = egui::epaint::EllipseShape { center: c, radius: vec2(20.0, 7.0) * k, fill: kit::look().ground, stroke: Stroke::new(1.6, chip_color(chip)), angle: 0.0 };
                    painter.add(oval);
                    y += 7.0;
                }
            }
            format!("{} shells", n * stakes)
        }
        _ => {
            for i in 0..stakes {
                let rect = Rect::from_min_size(at + vec2(4.0 + 14.0 * i as f32, -6.0 * i as f32) * k, Vec2::splat(46.0 * k));
                igloo_art::paint_food(painter, rect, stake.treat().map_or(Food::Sardine, food), true);
            }
            kit::plural(stakes as usize, if stake == Stake::Salmon { "salmon bet" } else { "sardine bet" })
        }
    };
    centred(painter, at + vec2(28.0, 58.0) * k, &words, 11.0, kit::TEXT_BODY, 0.1);
}

fn chip_button(ui: &mut egui::Ui, chip: u32, enabled: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(48.0), if enabled { Sense::click() } else { Sense::hover() });
    let color = if enabled { chip_color(chip) } else { kit::MUTED.gamma_multiply(0.5) };
    let painter = ui.painter();
    let c = rect.center();
    if enabled && response.hovered() {
        painter.circle_filled(c, 21.0, color.gamma_multiply(0.12));
    }
    kit::paint::neon_circle(painter, c, 21.0, 1.6, color);
    for i in 0..8 {
        let dir = Vec2::angled(i as f32 * std::f32::consts::TAU / 8.0);
        painter.line_segment([c + dir * 16.5, c + dir * 20.0], Stroke::new(1.6, color));
    }
    painter.text(c, Align2::CENTER_CENTER, chip, mono(13.0), if enabled { kit::WARM_WHITE } else { kit::MUTED });
    response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("Add {chip} shells to the bet")).clicked() && enabled
}

fn treat_button(ui: &mut egui::Ui, treat: Treat, on: bool, have: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(56.0, 48.0), Sense::hover());
    let response = pick_box(ui, rect, treat.label(), on, have);
    igloo_art::paint_food(ui.painter(), rect.shrink(8.0), food(treat), have);
    let hint = if have { format!("Bet one {}", treat.label().to_lowercase()) } else { format!("No {} in the Pantry", treat.label().to_lowercase()) };
    response.on_hover_text(hint).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deal(seed: u64) -> IglooSave {
        let mut save = IglooSave { shells: 5000, ..Default::default() };
        rules::deal(&mut save, Stake::Shells(5), || seed).unwrap();
        save
    }

    #[test]
    fn cards_are_laid_one_by_one_until_all_lie_there() {
        for seed in 1..300 {
            let mut save = deal(seed);
            let mut laid = Laid { hands: vec![0], ..Laid::default() };
            let lay = |save: &IglooSave, laid: &mut Laid| {
                let round = save.table.round.as_ref().unwrap();
                let mut steps = 0;
                while laid.next(round) {
                    // Whatever is on its way is a card that exists.
                    if let Some((whose, i)) = newest(laid, round) {
                        assert!(i < whose.map_or(round.dealer.len(), |h| round.hands[h].cards.len()));
                    }
                    steps += 1;
                    assert!(steps < 30, "seed {seed}");
                }
                assert_eq!(*laid, Laid::all(round));
                steps
            };
            let over = !save.table.playing();
            let steps = lay(&save, &mut laid);
            // Two each, and the dealer's opened if that was all.
            assert_eq!(steps, 4 + usize::from(over), "seed {seed}");
            if rules::can_split(&save) {
                rules::split(&mut save);
                laid.hands = vec![1, 1];
                lay(&save, &mut laid);
            }
            while save.table.playing() {
                let hole_hidden = !laid.open;
                assert!(hole_hidden, "the walrus shows its card too early");
                if save.table.round.as_ref().unwrap().hands.iter().any(|h| !h.done && h.total() < 15) {
                    rules::hit(&mut save);
                } else {
                    rules::stand(&mut save);
                }
                lay(&save, &mut laid);
            }
            assert!(laid.open);
        }
    }

    /// The page itself, frame by frame, without a window.
    struct Rig {
        ctx: egui::Context,
        cards: Cards,
        igloo: Igloo,
        settings: SettingsStore,
        notes: Notifications,
        time: f64,
    }

    impl Rig {
        /// Draw frames for `seconds`; what the last one says.
        fn frames(&mut self, seconds: f64, moves: bool) -> String {
            let mut words = String::new();
            let until = self.time + seconds;
            while self.time < until {
                self.time += 0.05;
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 900.0))),
                    time: Some(self.time),
                    ..Default::default()
                };
                let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves };
                let cards = &mut self.cards;
                let mut out = self.ctx.run_ui(input, |ui| {
                    cards.show(ui, &mut desk);
                });
                out.textures_delta.clear();
                words.clear();
                out.shapes.iter().for_each(|s| read(&s.shape, &mut words));
            }
            words
        }

        fn with(&mut self, f: impl FnOnce(&mut Cards, &mut Desk, f64)) {
            let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true };
            f(&mut self.cards, &mut desk, self.time);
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
    fn a_lost_round_says_so_and_the_next_can_be_dealt() {
        // A hand that the walrus wins if the player just stands.
        let lost = |seed: &u64| {
            let mut s = IglooSave { shells: 1000, ..Default::default() };
            rules::deal(&mut s, Stake::Shells(25), || *seed).unwrap();
            let open = s.table.playing();
            rules::stand(&mut s);
            open && s.shells == 975
        };
        let seed = (1..).find(lost).unwrap();
        for moves in [true, false] {
            let ctx = egui::Context::default();
            kit::setup(&ctx);
            let mut igloo = Igloo::open(None, "x");
            igloo.update(|s| s.shells = 1000);
            let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
            assert!(rig.frames(0.1, moves).contains("DEAL\n"));
            rig.with(|cards, desk, time| cards.deal(desk, Stake::Shells(25), || seed, time));
            let words = rig.frames(3.0, moves);
            assert!(words.contains("STAND\n") && !words.contains("WALRUS WINS") && !words.contains("DEAL AGAIN"), "{words}");
            rig.with(|cards, desk, _| cards.act(desk, None, rules::stand));
            if moves {
                // Not a word before the walrus has turned its card over.
                assert!(!rig.frames(0.1, moves).contains("WALRUS WINS"));
            }
            let words = rig.frames(8.0, moves);
            for want in ["WALRUS WINS · -25 SHELLS", "YOU ", "-25 shells", "975", "DEAL AGAIN"] {
                assert!(words.contains(want), "{want}: {words}");
            }
            assert!(!words.contains("STAND\n"), "only one coral button");
            // It stays until the next deal, which starts a new hand.
            assert!(rig.frames(5.0, moves).contains("WALRUS WINS"));
            rig.with(|cards, desk, time| cards.deal(desk, Stake::Shells(25), || 1, time));
            assert_eq!(rig.cards.problem, None);
            assert!(!rig.frames(0.1, true).contains("WALRUS WINS"));
        }
    }

    #[test]
    fn every_result_has_its_words() {
        let shells = Stake::Shells(25);
        for (stake, dealer, hands, title, change) in [
            (shells, vec![8, 25], vec![vec![9, 33]], "Walrus wins", "-25 shells"),
            (shells, vec![8, 24], vec![vec![9, 33, 50]], "Over 21, walrus wins", "-25 shells"),
            (shells, vec![0, 25], vec![vec![9, 33]], "Walrus has blackjack", "-25 shells"),
            (shells, vec![8, 3, 25], vec![vec![9, 33]], "Walrus is over, you win", "+25 shells"),
            (shells, vec![7, 25], vec![vec![9, 34]], "You win", "+25 shells"),
            (shells, vec![7, 25], vec![vec![9, 33]], "Push", ""),
            (shells, vec![7, 25], vec![vec![13, 11]], "Blackjack!", "+37 shells"),
            (Stake::Sardine, vec![7, 25], vec![vec![13, 11]], "Blackjack!", "-1 sardine, +1 salmon"),
            (Stake::Salmon, vec![7, 25], vec![vec![9, 34], vec![9, 34]], "You win", "+2 salmon"),
            (shells, vec![7, 25], vec![vec![9, 34], vec![9, 32]], "Even", ""),
        ] {
            let mut s = IglooSave { shells: 100, sardines: 5, salmon: 5, ..Default::default() };
            let hands: Vec<&[u8]> = hands.iter().map(Vec::as_slice).collect();
            rules::set_up(&mut s, stake, &dealer, &hands);
            hands.iter().for_each(|_| rules::stand(&mut s));
            let ending = result(s.table.round.as_ref().unwrap());
            assert_eq!((ending.title, ending.change.as_str()), (title, change));
        }
    }

    #[test]
    fn the_deal_goes_around() {
        let save = (1..).map(deal).find(|s| s.table.playing()).unwrap();
        let round = save.table.round.as_ref().unwrap();
        let mut laid = Laid { hands: vec![0], ..Laid::default() };
        let mut order = vec![];
        while laid.next(round) {
            order.push(newest(&laid, round).unwrap());
        }
        assert_eq!(order, [(Some(0), 0), (None, 0), (Some(0), 1), (None, 1)]);
    }
}
