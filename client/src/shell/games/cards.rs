//! Igloo 21: the table with Mr. Walrus. The rules and the money are in
//! `games::blackjack`, which decides a whole action at once; this page lays
//! the cards down one by one, and only once they are safely on disk, so
//! quitting never takes a card back.

use banada_core::shells::Shells;
use std::time::Duration;

use super::*;
use crate::{
    games::{
        blackjack::{self as rules, Gain, Outcome, Round, Stake, MAX_BET, MIN_BET},
        economy::{walrus, walrus_would_help, WALRUS_TO},
        stats,
    },
    shell::buddy::tale,
};
use igloo_art::Walrus;

/// Seconds between two cards.
pub(super) const BEAT: f64 = 0.32;
/// The same while the walrus turns its card over and draws: slow enough to
/// follow.
pub(super) const WALRUS_BEAT: f64 = 0.6;
/// How long a card slides.
pub(super) const SLIDE: f32 = 0.22;
/// How long the result takes to appear.
const RESULT: f32 = 0.25;
/// "Deal again" comes up where STAND was: a click too many must not bet.
pub(super) const REST: f64 = 0.7;
/// A card's width for its height.
pub(super) const CARD_SHAPE: f32 = igloo_art::CARD.x / igloo_art::CARD.y;
/// The table is drawn on this grid.
const TABLE: Vec2 = Vec2::new(900.0, 440.0);
/// The table's edge, which the walrus sits behind.
const EDGE: f32 = 164.0;
/// The strip between the walrus's cards and the player's: the house rules
/// while a hand is played, the result after it.
const STRIP: (f32, f32) = (262.0, 316.0);
/// The page's top margin, and the gap and the row of buttons under the table.
const UNDER: f32 = kit::PAGE_MARGIN_TOP + 132.0;

/// How many cards lie on the table so far.
#[derive(Clone, PartialEq, Debug, Default)]
struct Laid {
    hands: Vec<usize>,
    dealer: usize,
    /// The dealer's second card lies open.
    open: bool,
}

/// A card's place: whose (`None` = the dealer's) and which.
type Place = (Option<usize>, usize);

/// What `Laid::next` did.
#[derive(PartialEq, Debug)]
enum Step {
    Card(Place),
    /// The dealer's hidden card was turned over.
    Turn,
    /// Everything lies there already.
    Nothing,
}

impl Laid {
    fn all(round: &Round) -> Laid {
        Laid { hands: round.hands.iter().map(|h| h.cards.len()).collect(), dealer: if round.over() { round.dealer.len() } else { 2 }, open: round.over() }
    }

    /// Hand `i` was split: one card of the pair to each side.
    fn split(&mut self, i: usize) {
        if i < self.hands.len() {
            self.hands[i] = 1;
            self.hands.insert(i + 1, 1);
        }
    }

    /// Lay the next card, or open the dealer's.
    fn next(&mut self, round: &Round) -> Step {
        let goal = Laid::all(round);
        self.hands.resize(goal.hands.len(), 1);
        if goal == *self {
            return Step::Nothing;
        }
        // The deal goes around: player, dealer, player, dealer.
        let mine = self.hands[0];
        let whose = if round.hands.len() == 1 && mine < 2 && self.dealer >= mine {
            Some(0)
        } else if self.dealer < 2 {
            None
        } else if let Some(i) = (0..goal.hands.len()).find(|i| self.hands[*i] < goal.hands[*i]) {
            Some(i)
        } else if !self.open {
            self.open = true;
            return Step::Turn;
        } else {
            None
        };
        let lies = whose.map_or(&mut self.dealer, |i| &mut self.hands[i]);
        *lies += 1;
        Step::Card((whose, *lies - 1))
    }
}

/// The cards as they lie on the table: solo's and the hands of the day's.
#[derive(Default)]
pub(super) struct Felt {
    laid: Laid,
    /// The card on its way, or the last one that was.
    newest: Option<Place>,
    /// When the last card was laid.
    at: f64,
    /// The page knows what lies on the table (not right after it opens).
    looked: bool,
}

/// What the table shows.
pub(super) struct View<'a> {
    pub round: Option<&'a Round>,
    pub moves: bool,
    /// The aurora card backs.
    pub aurora: bool,
    pub buddy: Dressed,
    /// The walrus has just topped up an empty purse.
    pub helped: bool,
    /// Nothing was ever played: the table says what the game is.
    pub untouched: bool,
    /// The bet is play chips, not shells or a treat.
    pub chips: bool,
    /// Shells a chip of `round`.
    pub unit: Shells,
    /// What the walrus says while the table is empty, if not its greeting.
    pub greeting: Option<&'static str>,
    /// Something of the story, said in place of any of those.
    pub aside: Option<&'a str>,
}

/// Which Igloo 21 is on screen.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Solo,
    Friends,
    Today,
}

pub struct Cards {
    /// Shells to bet, or a treat.
    bet: u32,
    treat: Option<Treat>,
    felt: Felt,
    daily: daily::Daily,
    /// The friends' table; its shells are settled on every page (`poll_table`).
    pub(super) table: friends_table::FriendsTable,
    mode: Mode,
    /// When the player last answered about insurance.
    answered: f64,
    /// What the purse shows until the hand is over: no peeking at the result.
    purse: Option<IglooSave>,
    /// "On the house", just now.
    helped: bool,
    problem: Option<&'static str>,
    /// Something was played since the page opened.
    played: bool,
    /// What Mr. Walrus has for this visit of the story, once solo showed.
    story: Option<Story>,
}

/// His lines for one visit (none most of the time), and which is showing.
struct Story {
    lines: Vec<String>,
    at: usize,
    since: f64,
}

impl Default for Cards {
    fn default() -> Self {
        Cards { bet: 25, treat: None, felt: Felt::default(), daily: Default::default(), table: Default::default(), mode: Mode::Solo, answered: -REST, purse: None, helped: false, problem: None, played: false, story: None }
    }
}

/// How far a table grows over the size it was drawn at.
pub(super) const GROWS: f32 = 2.6;

/// A place for the table, in the middle: as wide as the page, but no taller
/// than leaves the buttons under it in sight. `more`: what they need beyond
/// one row.
pub(super) fn table_place(ui: &mut egui::Ui, more: f32) -> Rect {
    let used = ui.next_widget_position().y - ui.min_rect().top();
    let room = ui.clip_rect().height() - used - UNDER - more;
    let width = ui.available_width().min(room.max(200.0) * TABLE.x / TABLE.y).min(TABLE.x * GROWS);
    let size = vec2(width, width * TABLE.y / TABLE.x);
    // The whole row is taken, so the table stands in the middle of the page,
    // over its buttons.
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());
    Rect::from_min_size(pos2(row.center().x - size.x / 2.0, row.top()), size)
}

impl Felt {
    /// Lay the next card when its time has come and everything is saved.
    pub(super) fn lay(&mut self, ui: &egui::Ui, round: Option<&Round>, settled: bool, moves: bool, time: f64) {
        let Some(round) = round else { return };
        if !std::mem::replace(&mut self.looked, true) || !moves && settled {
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
                self.newest = match self.laid.next(round) {
                    Step::Card(place) => Some(place),
                    // Turning a card over moves nothing.
                    Step::Turn | Step::Nothing => None,
                };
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

    pub(super) fn busy(&self, round: Option<&Round>, settled: bool) -> bool {
        !settled || round.is_some_and(|r| self.looked && self.laid != Laid::all(r))
    }

    /// An empty table, ready for the first card of a new hand.
    fn clear(&mut self, time: f64) {
        (self.laid, self.newest, self.at) = (Laid { hands: vec![0], ..Laid::default() }, None, time - BEAT);
    }

    /// A hand of the day was just dealt: lay it card by card.
    pub(super) fn dealt(&mut self, time: f64) {
        self.clear(time);
        self.looked = true;
    }

    /// Long enough since the last card for a new button to take a press.
    pub(super) fn rested(&self, ui: &egui::Ui, time: f64) -> bool {
        let left = REST - (time - self.at);
        if left > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
        }
        left <= 0.0
    }

    /// Hand `i` was split.
    pub(super) fn split(&mut self, i: usize) {
        self.laid.split(i);
    }

    pub(super) fn table(&self, ui: &egui::Ui, rect: Rect, view: &View, time: f64, busy: bool) {
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        kit::paint::neon_rect(ui.painter(), rect, 1.0, kit::accent().gamma_multiply(0.4), 0.3);
        let k = rect.width() / TABLE.x;
        // Words grow with a big table; in a small one they stay readable.
        let big = k.max(1.0);
        let at = |x: f32, y: f32| rect.min + vec2(x, y) * k;
        let round = view.round;
        // How it ended, once everybody can see it.
        let ended = round.filter(|r| r.over() && !busy);
        let outcomes: Vec<Outcome> = ended.iter().flat_map(|r| &r.hands).filter_map(|h| h.outcome).collect();
        let won = ended.is_some_and(|r| came_out_ahead(r.gain()));

        // The walrus and the edge it leans on.
        let face = if won && outcomes.contains(&Outcome::Blackjack) {
            Walrus::Surprised
        } else if won {
            Walrus::Groaning
        } else if view.helped {
            Walrus::Pleased
        } else if outcomes.iter().any(|o| matches!(o, Outcome::Lose | Outcome::Bust)) {
            Walrus::Winking
        } else if busy && self.laid.open {
            Walrus::Thinking
        } else if busy {
            Walrus::Dealing
        } else {
            Walrus::Calm
        };
        // Stretching, he is taller than the table's picture.
        igloo_art::paint_walrus(ui.painter(), at(450.0, EDGE), 196.0 * k, face, super::at_the_table(ui, view.moves));
        painter.rect_filled(Rect::from_min_max(at(0.0, EDGE), rect.max).shrink2(vec2(2.0, 0.0)).with_max_y(rect.bottom() - 2.0), 0, kit::look().ground);
        kit::paint::neon_line(&painter, vec![at(24.0, EDGE), at(876.0, EDGE)], 3.0, kit::pal::violet());
        let line = view.aside.or(view.greeting.filter(|_| round.is_none())).map_or_else(|| self.walrus_says(round, &outcomes, view.helped, busy), str::to_owned);
        let galley = painter.layout(line, text(14.0 * big), kit::pal::text(), 320.0 * k);
        let bubble = Rect::from_min_size(at(540.0, 40.0), galley.size() + vec2(24.0, 18.0) * big);
        painter.rect_stroke(bubble, 0, Stroke::new(1.0, kit::pal::violet().gamma_multiply(0.7)), egui::StrokeKind::Inside);
        // The tail ends just off the walrus's cheek.
        let tip = [bubble.left_center() + vec2(0.0, -7.0), at(508.0, 80.0), bubble.left_center() + vec2(0.0, 7.0)];
        painter.add(egui::Shape::line(tip.to_vec(), Stroke::new(1.0, kit::pal::violet().gamma_multiply(0.7))));
        painter.galley(bubble.min + vec2(12.0, 9.0) * big, galley, kit::pal::text());

        let aurora = view.aurora;
        // The shoe the cards come from.
        for i in 0..3 {
            let card = Rect::from_min_size(at(804.0 + 4.0 * i as f32, 184.0 + 3.0 * i as f32), igloo_art::CARD * 0.66 * k);
            igloo_art::paint_card_back(&painter, card, aurora, Default::default());
        }

        let mut mine = 0;
        if let Some(round) = round {
            let slid = (((time - self.at) as f32) / SLIDE).clamp(0.0, 1.0);
            let slid = if view.moves { 1.0 - (1.0 - slid).powi(3) } else { 1.0 };
            let goal = Laid::all(round);
            // Which card is the one on its way (the last one laid).
            let newest = self.newest;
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
            // While a hand of the day is played only the open card is known: a
            // back lies where the other one is.
            let cards_there = if round.over() { round.dealer.len() } else { round.dealer.len().max(2) };
            let shown = self.laid.dealer.min(cards_there);
            let step = if shown > 5 { 46.0 } else { 66.0 };
            let x = 450.0 - (step * shown.saturating_sub(1) as f32 + 60.0) / 2.0;
            // The hidden card turns over: narrow to its edge, then wide again.
            let turning = self.laid.open && shown == 2 && slid < 1.0;
            for i in 0..shown {
                let x = x + step * i as f32;
                let c = round.dealer.get(i).copied();
                if i == 1 && turning {
                    let full = Rect::from_min_size(at(x, 172.0), igloo_art::CARD * 0.7 * k);
                    let width = full.width() * (1.0 - 2.0 * slid).abs().max(0.04);
                    let thin = Rect::from_center_size(full.center(), vec2(width, full.height()));
                    match c.filter(|_| slid > 0.5) {
                        Some(c) => face_up(&painter, thin, c, false),
                        None => igloo_art::paint_card_back(&painter, thin, aurora, Default::default()),
                    }
                    continue;
                }
                let seen = i != 1 || self.laid.open;
                card(x, 172.0, 0.7, c.filter(|_| seen), newest == Some((None, i)), false);
            }
            if shown >= 2 {
                let sees: Vec<_> = if self.laid.open { round.dealer.iter().take(shown).copied().collect() } else { round.dealer.iter().take(1).copied().collect() };
                count(&painter, at(x - 34.0, 213.0), &sees, kit::pal::violet(), big);
            }

            let hands = round.hands.len();
            for (h, hand) in round.hands.iter().enumerate() {
                let laid = self.laid.hands.get(h).copied().unwrap_or(0).min(hand.cards.len());
                // The room each hand has, and where its middle is.
                let room = [560.0, 260.0, 205.0, 155.0][hands.clamp(1, 4) - 1];
                let middle = if hands == 1 { 450.0 } else { 462.0 + room * (h as f32 - (hands - 1) as f32 / 2.0) };
                let crowded = hands > 2;
                let step = match (hands, laid) {
                    // Side by side while there is room.
                    (1, ..=3) => 74.0,
                    (1, ..=5) => 58.0,
                    _ => 34.0,
                };
                // Closer together before they reach the next hand (or the
                // total beside this one).
                let free: f32 = room - if crowded { 20.0 } else { 60.0 } - 64.0;
                let step = f32::min(step, free / laid.saturating_sub(1).max(1) as f32);
                let x = middle - (step * laid.saturating_sub(1) as f32 + 64.0) / 2.0;
                let active = !busy && round.active() == Some(h);
                let dim = hands > 1 && !active && !round.over();
                for (i, c) in hand.cards.iter().take(laid).enumerate() {
                    card(x + step * i as f32, 324.0, 0.76, Some(*c), newest == Some((Some(h), i)), dim);
                }
                if laid == 0 {
                    continue;
                }
                let cards = &hand.cards[..laid];
                if !crowded {
                    count(&painter, at(x - 34.0, 369.0), cards, if active { kit::accent() } else { kit::pal::muted() }, big);
                }
                if hands == 1 || active {
                    mine = rules::total(cards).0;
                }
                let y = 427.0;
                // One hand's result is the round's: the banner says it.
                // A won hand isn't lit up in a round that lost.
                let mint = if came_out_ahead(round.gain()) { kit::pal::mint() } else { kit::pal::text_body() };
                let ending = hand.outcome.filter(|_| !busy).map(|outcome| match outcome {
                    // Split hands know no blackjack, even money or surrender.
                    Outcome::Win | Outcome::Blackjack | Outcome::EvenMoney => ("You win", mint),
                    Outcome::Push => ("Push", kit::pal::text_body()),
                    Outcome::Lose | Outcome::Surrender => (if crowded { "Lost" } else { "Walrus wins" }, kit::pal::muted()),
                    Outcome::Bust => (if crowded { "Over" } else { "Over 21" }, kit::pal::muted()),
                });
                let label = ending.or(active.then_some(("This hand", kit::accent())));
                if crowded {
                    // No room beside the cards: the total goes underneath.
                    let (words, color) = label.unwrap_or(("", kit::pal::text_body()));
                    let dot = if words.is_empty() { "" } else { " · " };
                    let size = if k < 0.85 { 9.0 } else { 11.0 * big };
                    centred(&painter, at(middle, y), &format!("{}{dot}{words}", total_words(cards)), size, color, 0.06);
                } else if let Some((words, color)) = label.filter(|_| hands == 2) {
                    centred(&painter, at(middle, y), words, 12.0 * big, color, 0.16);
                }
            }
            // The stake, beside the cards.
            let stakes: u32 = round.hands.iter().map(|h| 1 + u32::from(h.doubled)).sum();
            if goal.hands.len() == self.laid.hands.len() {
                stake(&painter, at(792.0, 340.0), k, round.stake, stakes, view.chips, view.unit);
            }
        }
        let strip = Rect::from_min_max(at(220.0, STRIP.0), at(680.0, STRIP.1));
        if let Some(round) = ended {
            let ending = if view.chips { result_in_chips(round) } else { result(round, view.unit) };
            banner(&painter, strip, k, &ending, self.result_shown(time, view.moves));
        } else {
            let size = (10.0 * k).max(8.5);
            let rules = [(-9.0, TABLE_RULES[0], kit::pal::muted()), (9.0, TABLE_RULES[1], kit::pal::muted())];
            // What the game is, until the first hand.
            let first = [(-17.0, FIRST_HAND, kit::pal::warm_white()), (1.0, TABLE_RULES[0], kit::pal::muted()), (17.0, TABLE_RULES[1], kit::pal::muted())];
            let lines: &[_] = if view.untouched { &first } else { &rules };
            for &(y, line, color) in lines {
                centred(&painter, strip.center() + vec2(0.0, y * k.max(0.68)), line, size, color, 0.08);
            }
        }
        self.player(ui, &painter, at(92.0, 412.0), k, view, time, mine, &outcomes, busy);
    }

    /// The buddy sits on the player's side and feels every card.
    #[allow(clippy::too_many_arguments)]
    fn player(&self, ui: &egui::Ui, painter: &Painter, foot: Pos2, k: f32, view: &View, time: f64, mine: u32, outcomes: &[Outcome], busy: bool) {
        let d = view.buddy;
        let size = 118.0 * k * (0.5 + 0.5 * d.relative_size().min(1.0));
        let t = time as f32;
        let mut foot = foot;
        let mut pose = kit::sprite::Pose::default();
        // Only for going home with more: a split can win a hand and lose shells.
        let cheers = !busy && view.round.is_some_and(|r| r.over() && came_out_ahead(r.gain()));
        let bust = !busy && !outcomes.is_empty() && outcomes.iter().all(|o| *o == Outcome::Bust) || busy && mine > 21;
        let playing = view.round.is_some_and(|r| !r.over());
        let lost = !cheers && !bust && outcomes.iter().any(|o| matches!(o, Outcome::Lose | Outcome::Bust));
        let nervous = !cheers && !bust && playing && (12..=16).contains(&mine);
        if view.moves {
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
            _ if outcomes.contains(&Outcome::Surrender) => "Fair enough",
            _ if nervous => "Hmm...",
            _ => return,
        };
        centred(painter, pos2(foot.x, foot.y - size * 0.86 - 12.0 * k), word, 11.0, kit::pal::text_body(), 0.12);
    }

    fn walrus_says(&self, round: Option<&Round>, outcomes: &[Outcome], helped: bool, busy: bool) -> String {
        if helped {
            return format!("Topped up to {WALRUS_TO}, on the house. Everybody has nights like that.");
        }
        let Some(round) = round else { return "Evening. Take a seat, the ice is dry.".into() };
        if busy {
            return if self.laid.open && self.laid.hands == Laid::all(round).hands { "Let me see...".into() } else { "Mind the cold ones.".into() };
        }
        if round.asks {
            return if round.even_money() { "A blackjack! But I have an ace. Even money?".into() } else { "An ace. Would you like insurance?".into() };
        }
        if !round.over() && round.insured > 0 && round.hands.len() == 1 && round.hands[0].cards.len() == 2 {
            return "No blackjack here. I keep the insurance, we play on.".into();
        }
        if !round.over() {
            return match rules::total(&round.hands[round.active().unwrap_or(0)].cards).0 {
                0..=11 => "One more can't hurt you.".into(),
                12..=16 => "A tricky one. No hurry.".into(),
                _ => "Looks fine from here.".into(),
            };
        }
        let dealer = rules::total(&round.dealer).0;
        if outcomes.len() > 1 && !came_out_ahead(round.gain()) {
            return format!("{dealer} for me. Another one?");
        }
        match outcomes.first() {
            Some(Outcome::Lose) if rules::natural(&round.dealer) => "An ace and a ten. Sorry about that.".into(),
            Some(Outcome::Blackjack) => "Well, I'll be. A blackjack!".into(),
            Some(Outcome::EvenMoney) => "A sure thing. Can't blame you.".into(),
            Some(Outcome::Surrender) => "Wise. Half of it goes home with you.".into(),
            Some(Outcome::Win) if dealer > 21 => format!("{dealer}. My flippers slipped."),
            Some(Outcome::Win) => "Well played. That's yours.".into(),
            Some(Outcome::Push) => format!("{dealer} each. Nobody wins, nobody loses."),
            Some(Outcome::Bust) => "One too many. Happens to me all the time.".into(),
            _ => format!("{dealer} for me. Another one?"),
        }
    }
}

impl Cards {
    pub fn left(&mut self) {
        // The bet stays for the next visit, and the way it was played.
        let mut daily = std::mem::take(&mut self.daily);
        daily.left();
        let mut table = std::mem::take(&mut self.table);
        table.left();
        *self = Cards { bet: self.bet, treat: self.treat, daily, table, mode: self.mode, ..Cards::default() };
    }

    /// Debug builds: `hand`, `lost`, `pushed`, `bust`, `blackjack`, `split` or
    /// `both` (split, and over), `four` (hands), `insurance`, `even` or
    /// `surrendered` on the table.
    #[cfg(debug_assertions)]
    pub fn preview(&mut self, words: &[&str], igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        for word in words {
            if let Some(state) = word.strip_prefix("hands-") {
                self.show_hands(state, settings, friends);
            }
            if let Some(state) = word.strip_prefix("table-") {
                self.show_table(state, igloo, settings, friends);
            }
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
                "four" => rules::set_up(s, Stake::Shells(25), &[5, 24], &[&[7, 28, 14, 16], &[20, 2, 40], &[33, 0], &[7, 17]]),
                "insurance" | "even" => {
                    let mine: &[u8] = if *word == "even" { &[13, 11] } else { &[9, 33] };
                    rules::set_up(s, Stake::Shells(25), &[0, 24], &[mine]);
                    if let Some(round) = &mut s.table.round {
                        round.asks = true;
                    }
                }
                "surrendered" => {
                    rules::set_up(s, Stake::Shells(25), &[8, 25], &[&[9, 31]]);
                    rules::surrender(s);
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

    /// UI testing and debug pictures: the hands of the day in one of the fake
    /// site's states (`services::hands::fake`), or `picked` (the board with
    /// another hand chosen), `signed-out` or `live` (the real site again).
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn show_hands(&mut self, state: &str, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.mode = Mode::Today;
        self.daily.preview(state, settings, friends);
    }

    /// UI testing and debug pictures: the friends' table in one of the fake
    /// site's states (`services::table::fake`), or `live`.
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn show_table(&mut self, state: &str, igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.mode = Mode::Friends;
        self.table.preview(state, igloo, settings, friends);
    }

    pub(super) fn solo(&mut self) {
        if self.mode != Mode::Solo {
            self.mode = Mode::Solo;
            self.daily.left();
            self.table.left();
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], crown: bool) -> Option<Nav> {
        // Until signing in is set up, only solo shows.
        let offered = crate::shell::sign_in::offered(desk.settings.get());
        let mode = if offered { self.mode } else { Mode::Solo };
        let today = mode == Mode::Today;
        let time = ui.input(|i| i.time);
        self.lay(ui, desk, time);
        let busy = self.busy(desk);
        if !busy {
            self.purse = None;
        }
        // Its shells are paid and its answers taken on the solo side too.
        self.daily.poll(ui, desk, time);
        if mode == Mode::Friends {
            self.table.lay(ui, desk, time);
        }
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                let mut shown = self.purse.as_ref().unwrap_or(desk.igloo.get()).clone();
                if let Some(shells) = self.table.purse().filter(|_| mode == Mode::Friends) {
                    shown.shells = shells;
                }
                let over = shown.table.round.as_ref().filter(|r| r.over() && !busy && mode == Mode::Solo);
                let change = over.map(|r| result(r, shown.table_unit)).filter(|r| !r.change.is_empty()).map(|r| (r.change, r.color));
                nav = header_with(ui, Page::Igloo21, "Mr. Walrus's game room", "Igloo 21", &shown, &Who::of(desk.settings.get()), change.as_ref());
                if offered {
                    let modes = [Mode::Solo, Mode::Friends, Mode::Today];
                    let chosen = modes.iter().position(|m| *m == mode).unwrap_or(0);
                    if let Some(side) = kit::segmented(ui, ["Solo", "Friends' table", "Hands of the day"], chosen, [kit::accent(); 3], true) {
                        self.mode = modes[side];
                        // Ask again when it is opened.
                        self.daily.left();
                        self.table.left();
                        ui.ctx().request_repaint();
                    }
                    ui.add_space(space::M);
                }
                if mode == Mode::Friends {
                    if let Some(go) = self.table.show(ui, desk, friends, crown, time) {
                        nav = Some(go);
                    }
                    tonight_line(ui, desk.igloo.get());
                    return;
                }
                if today {
                    if let Some(go) = self.daily.show(ui, desk, friends, time) {
                        nav = Some(go);
                    }
                    return;
                }
                // Before the very first hand Deal is under the chips.
                let more = if desk.igloo.get().table.round.is_none() { 56.0 } else { 0.0 };
                let rect = table_place(ui, more);
                let aside = self.aside(ui, desk, busy, time);
                let save = desk.igloo.get();
                let view = View {
                    round: save.table.round.as_ref(),
                    moves: desk.moves,
                    aurora: save.uses(Item::CardBacks),
                    buddy: desk.dressed(),
                    helped: self.helped,
                    untouched: save.table.untouched(),
                    chips: false,
                    unit: save.table_unit,
                    greeting: None,
                    aside: aside.as_deref(),
                };
                self.felt.table(ui, rect, &view, time, busy);
                ui.add_space(space::M);
                self.controls(ui, desk, busy, time);
                if !busy {
                    tonight_line(ui, desk.igloo.get());
                }
                ui.add_space(space::L);
                house_rules(ui);
            });
        });
        nav
    }

    /// Solo's line of the story: a hint instead of the greeting until the
    /// first move, or his name, three lines one after another.
    fn aside(&mut self, ui: &egui::Ui, desk: &mut Desk, busy: bool, time: f64) -> Option<String> {
        if !buddy::has_buddy(desk.settings.get()) {
            return None;
        }
        let story = self.story.get_or_insert_with(|| {
            let dressed = desk.dressed();
            let name = desk.name();
            let mut memories = desk.settings.get().buddy.memories.clone();
            let save = desk.igloo.get();
            let enveloped = save.rank.is_master() && save.envelope.is_some();
            let lines = tale::sits_down(&mut memories, dressed.buddy.species, dressed.stage, &name, enveloped, &crate::services::local_date());
            desk.settings.update(|s| s.buddy.memories = memories);
            Story { lines, at: 0, since: time }
        });
        let asked = desk.igloo.get().table.round.as_ref().is_some_and(|r| r.asks);
        let line = story.lines.get(story.at)?;
        if story.lines.len() == 1 {
            let greeting = !self.played && !self.helped && !busy && desk.igloo.get().table.round.as_ref().is_none_or(Round::over);
            return greeting.then(|| line.clone());
        }
        // His name: it goes on by itself, also over a hand being played.
        let left = tale::reading(line) - (time - story.since);
        if left <= 0.0 {
            story.at += 1;
            story.since = time;
            ui.ctx().request_repaint();
        } else {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
        }
        let line = story.lines.get(story.at)?.clone();
        if story.at + 1 == story.lines.len() && !desk.settings.get().buddy.memories.walrus.named {
            desk.settings.update(|s| s.buddy.memories.walrus.named = true);
        }
        (!asked && !self.helped).then_some(line)
    }

    fn lay(&mut self, ui: &egui::Ui, desk: &mut Desk, time: f64) {
        let settled = desk.igloo.settled();
        self.felt.lay(ui, desk.igloo.get().table.round.as_ref(), settled, desk.moves, time);
    }

    /// Cards are still on their way.
    fn busy(&self, desk: &mut Desk) -> bool {
        let settled = desk.igloo.settled();
        self.felt.busy(desk.igloo.get().table.round.as_ref(), settled)
    }

    /// Do something at the table, and keep the purse as it was before what
    /// comes of it. `stake`: this costs another stake.
    fn act(&mut self, desk: &mut Desk, stake: Option<Stake>, change: impl FnOnce(&mut IglooSave)) {
        let mut before = desk.igloo.get().clone();
        if !before.table.playing() {
            before.table_unit = economy::bet_unit(&before);
        }
        if let Some(stake) = stake.filter(|s| s.affordable(&before)) {
            stake.take(&mut before);
        }
        desk.igloo.update(|s| {
            let table = s.table.clone();
            change(s);
            stats::solo21(s, &table);
        });
        self.purse = Some(before);
        (self.helped, self.played) = (false, true);
    }

    // --------------------------------------------------------- Controls ---

    fn controls(&mut self, ui: &mut egui::Ui, desk: &mut Desk, busy: bool, time: f64) {
        let save = desk.igloo.get();
        if let Some(round) = save.table.round.as_ref().filter(|r| !r.over() || busy) {
            let over = round.over();
            let stake = round.stake;
            // After an answer the other buttons come up in the same place.
            let rested = time - self.answered >= REST;
            if !rested {
                ui.ctx().request_repaint_after(Duration::from_secs_f64((REST - (time - self.answered)).max(0.0)));
            }
            let ready = !busy && !over && rested;
            if round.asks && !busy {
                let (even, cost) = (round.even_money(), round.insurance().unwrap_or(0));
                self.question(ui, desk, even, cost, time);
                return;
            }
            let active = round.active().unwrap_or(0);
            let give_up = ready && rules::can_surrender(save);
            let (double, split) = (ready && rules::can_double(save), ready && rules::can_split(save));
            let wide = kit::move_width(ui, 5);
            kit::centred_row(ui, "moves", |ui| {
                ui.spacing_mut().item_spacing.x = space::S;
                // Stand in the middle, where the eye already is.
                if kit::move_button(ui, "Double", double, false, wide) {
                    self.act(desk, Some(stake), rules::double);
                }
                if kit::move_button(ui, "Hit", ready, false, wide) {
                    self.act(desk, None, rules::hit);
                }
                if kit::move_button(ui, "Stand", ready, true, wide) {
                    self.act(desk, None, rules::stand);
                }
                if kit::move_button(ui, "Split", split, false, wide) {
                    self.act(desk, Some(stake), rules::split);
                    self.felt.split(active);
                }
                if kit::move_button(ui, "Surrender", give_up, false, wide) {
                    self.act(desk, None, rules::surrender);
                }
                if self.purse.is_some() && ready {
                    ui.ctx().request_repaint();
                }
            });
            return;
        }

        if walrus_would_help(save) {
            let gift = Shells::from(WALRUS_TO).saturating_sub(save.total());
            kit::centred_row(ui, "gift", |ui| {
                ui.label(RichText::new("Mr. Walrus noticed your empty purse.").font(text(14.0)).color(kit::pal::text()));
                if kit::small_button(ui, &format!("Take {} shells", gift.short()), true) {
                    self.helped = desk.igloo.update(walrus);
                }
            });
            ui.add_space(space::S);
        }
        self.bets(ui, desk, time);
    }

    /// The walrus shows an ace: insurance, or even money for a blackjack.
    fn question(&mut self, ui: &mut egui::Ui, desk: &mut Desk, even: bool, cost: u32, time: f64) {
        let unit = desk.igloo.get().table_unit;
        kit::centred_row(ui, "question", |ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            let mut answered = true;
            if kit::primary_button(ui, "No thanks", true) {
                self.act(desk, None, rules::decline);
            } else if even && kit::secondary_button(ui, "Even money", true) {
                self.act(desk, None, rules::even_money);
            } else if !even && kit::secondary_button(ui, &format!("Insurance · {}", rules::in_shells(cost.into(), unit).short()), rules::can_insure(desk.igloo.get())) {
                self.act(desk, Some(Stake::Shells(cost)), rules::insure);
            } else {
                answered = false;
            }
            if answered {
                self.answered = time;
                ui.ctx().request_repaint();
            }
        });
        let words = if even {
            "Win your bet now, even if the Walrus has blackjack.".to_owned()
        } else {
            format!("Pays {} if the Walrus has a blackjack.", rules::in_shells((2 * cost).into(), unit).short())
        };
        ui.vertical_centered(|ui| ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::text())));
    }

    fn bets(&mut self, ui: &mut egui::Ui, desk: &mut Desk, time: f64) {
        let save = desk.igloo.get();
        // A bet from last time may be more than there is now.
        self.bet = self.bet.min(rules::chips_in(save.shells, economy::bet_unit(save))).min(MAX_BET);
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
        let unit = economy::bet_unit(save);
        let most = MAX_BET.min(rules::chips_in(save.shells, unit));
        kit::centred_row(ui, "chips", |ui| {
            ui.spacing_mut().item_spacing = vec2(space::S, space::S);
            for chip in [5u32, 25, 100] {
                let enabled = self.treat.is_some() || self.bet + chip <= most;
                if chip_button(ui, chip, rules::in_shells(chip.into(), unit), "shells", enabled) {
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
        let rested = !self.played || time - self.felt.at >= REST;
        let unit = economy::bet_unit(desk.igloo.get());
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_secs_f64((REST - (time - self.felt.at)).max(0.0)));
        }
        ui.vertical_centered(|ui| {
            // Coral: STAND is gone, so this is the one thing to do now.
            if kit::primary_button(ui, label, fine && rested) {
                self.deal(desk, stake, rules::fresh_seed, time);
                ui.ctx().request_repaint();
            }
            let words = match (self.treat, self.bet) {
                (Some(t), _) => format!("Betting one {}. Win and you get another.", t.label().to_lowercase()),
                (None, 0) => format!("Put {} to {} shells on the table, or a treat.", rules::in_shells(MIN_BET.into(), unit).words(), rules::in_shells(MAX_BET.into(), unit).words()),
                (None, n) => format!("Betting {} shells.", rules::in_shells(n.into(), unit).words()),
            };
            let words = self.problem.unwrap_or(&words);
            ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::text()));
        });
    }

    fn deal(&mut self, desk: &mut Desk, stake: Stake, seed: impl FnOnce() -> u64, time: f64) {
        let mut problem = None;
        self.act(desk, Some(stake), |s| problem = rules::deal_at_home(s, stake, seed).err());
        self.problem = problem;
        if problem.is_none() {
            self.felt.clear(time);
        } else {
            self.purse = None;
        }
    }
}

const FIRST_HAND: &str = "Get closer to 21 than the Walrus without going over";

/// What is printed on the table.
const TABLE_RULES: [&str; 2] = [
    "8 decks · Walrus stops at 17 · blackjack pays 3 to 2",
    "Insurance pays 2 to 1 · split up to 4 hands · surrender gets half back",
];

/// The round as a whole left the player with more than before it. A sardine
/// for a salmon is more.
fn came_out_ahead(gain: Gain) -> bool {
    gain.shells > 0 || gain.salmon > 0 || (gain.shells == 0 && gain.sardines > 0)
}

/// "Tonight: up 50 shells", for whoever has played for shells today.
fn tonight_line(ui: &mut egui::Ui, save: &IglooSave) {
    let today = &save.today;
    // `table_net`: an evening from before the update, with no hand since.
    let (won, lost) = match today.table_net {
        Some(n) if n < 0 => (Shells::ZERO, Shells::from(n.unsigned_abs())),
        Some(n) => (Shells::from(n.unsigned_abs()), Shells::ZERO),
        None if today.table_played => (today.table_won, today.table_lost),
        None => return,
    };
    let words = if won > lost {
        format!("Tonight: up {}", won.saturating_sub(lost).count())
    } else if lost > won {
        format!("Tonight: down {}", lost.saturating_sub(won).count())
    } else {
        "Tonight: even".to_owned()
    };
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::muted()));
    });
}

/// How a round ended, in words.
struct Ending {
    title: &'static str,
    /// Instead of the change, if there is none.
    even: &'static str,
    /// "+25 shells"; empty if nothing changed.
    change: String,
    totals: String,
    color: Color32,
}

fn result(round: &Round, unit: Shells) -> Ending {
    ending(round, change(round.gain(), unit), unit)
}

/// The same for a hand of the day, which is played for chips.
fn result_in_chips(round: &Round) -> Ending {
    let n = round.gain().shells;
    let words = if n == 0 { String::new() } else { format!("{n:+} {}", if n.abs() == 1 { "chip" } else { "chips" }) };
    ending(round, words, Shells::from(1u32))
}

fn ending(round: &Round, change: String, unit: Shells) -> Ending {
    let gain = round.gain();
    let total = gain.shells + gain.sardines + gain.salmon;
    let dealer = rules::total(&round.dealer).0;
    let only = if round.hands.len() == 1 { round.hands[0].outcome } else { None };
    let (title, color) = match only {
        Some(Outcome::Blackjack) => ("Blackjack!", kit::pal::mint()),
        Some(Outcome::Bust) => ("Over 21, the Walrus wins", kit::pal::amber()),
        Some(Outcome::Lose) if rules::natural(&round.dealer) => ("Walrus has blackjack", if round.insured > 0 { kit::pal::warm_white() } else { kit::pal::amber() }),
        Some(Outcome::EvenMoney) => ("Even money", kit::pal::mint()),
        Some(Outcome::Surrender) => ("Surrendered", kit::pal::warm_white()),
        Some(Outcome::Win) if dealer > 21 => ("Walrus is over, you win", kit::pal::mint()),
        Some(Outcome::Push) => ("Push", kit::pal::warm_white()),
        _ if total > 0 => ("You win", kit::pal::mint()),
        _ if total < 0 => ("Walrus wins", kit::pal::amber()),
        _ => ("Even", kit::pal::warm_white()),
    };
    let mine: Vec<String> = round.hands.iter().map(|h| h.total().to_string()).collect();
    let mine = match mine.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => mine.concat(),
    };
    let insurance = match round.insured {
        0 => String::new(),
        n if rules::natural(&round.dealer) => format!(" · insurance paid {}", rules::in_shells((2 * n).into(), unit).short()),
        n => format!(" · insurance lost {}", rules::in_shells(n.into(), unit).short()),
    };
    let even = if round.insured > 0 { "insurance covers it" } else { "bet returned" };
    Ending { title, even, change, totals: format!("You {mine} · Walrus {dealer}{insurance}"), color }
}

fn change(gain: Gain, unit: Shells) -> String {
    let part = |n: i64, one: &str, many: &str| (n != 0).then(|| format!("{n:+} {}", if n.abs() == 1 { one } else { many }));
    let shells = (gain.shells != 0).then(|| signed_shells(gain.shells, unit));
    let parts = [shells, part(gain.sardines, "sardine", "sardines"), part(gain.salmon, "salmon", "salmon")];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// "+25 shells", "-1 shell": `n` chips of `unit` shells.
pub(super) fn signed_shells(n: i64, unit: Shells) -> String {
    let sign = if n < 0 { "-" } else { "+" };
    format!("{sign}{}", rules::in_shells(n.unsigned_abs(), unit).count())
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
    let back = if ending.change.is_empty() { ending.even } else { &ending.change };
    let words = format!("{} · {back}", ending.title).to_uppercase();
    // As large as fits.
    let lay = |size: f32| painter.layout_job(kit::spaced_job(&words, kit::mono_bold(size), color, 0.06));
    let size = 21.0 * k;
    let wide = lay(size).size().x;
    let title = lay(size * ((rect.width() - 24.0 * k) / wide).min(1.0));
    painter.galley(rect.center() - vec2(0.0, 9.0 * k) - title.size() / 2.0, title, color);
    centred(painter, rect.center() + vec2(0.0, 15.0 * k), &ending.totals, (12.0 * k).max(10.0), kit::pal::text().gamma_multiply(ease), 0.12);
}

/// A card's front: its rank and suit in the corner, the suit large.
pub(super) fn face_up(painter: &Painter, rect: Rect, card: rules::Card, dim: bool) {
    let color = igloo_art::suit_color(card.suit());
    let line = if dim { color.gamma_multiply(0.45) } else { color };
    painter.rect_filled(rect, 0, kit::look().ground);
    kit::paint::neon_rect(painter, rect, 1.5, line, if dim { 0.0 } else { 0.35 });
    let k = rect.width() / igloo_art::CARD.x;
    let rank = painter.layout_no_wrap(card.face().to_owned(), text_strong(24.0 * k), if dim { kit::pal::muted() } else { kit::pal::warm_white() });
    painter.galley(rect.min + vec2(9.0, 5.0) * k, rank, kit::pal::warm_white());
    let small = Rect::from_min_size(rect.min + vec2(9.0, 36.0) * k, Vec2::splat(15.0 * k));
    igloo_art::paint_suit(painter, small, card.suit());
    let large = Rect::from_center_size(rect.center() + vec2(9.0, 16.0) * k, Vec2::splat(42.0 * k));
    igloo_art::paint_suit(painter, large, card.suit());
}

/// "4/14" while an ace can be both.
pub(super) fn total_words(cards: &[rules::Card]) -> String {
    let (total, soft) = rules::total(cards);
    if soft && total != 21 { format!("{}/{total}", total - 10) } else { total.to_string() }
}

/// A total in a small box.
fn count(painter: &Painter, at: Pos2, cards: &[rules::Card], color: Color32, big: f32) {
    let galley = painter.layout_no_wrap(total_words(cards), mono(14.0 * big), kit::pal::warm_white());
    let rect = Rect::from_center_size(at, galley.size() + vec2(12.0, 8.0) * big);
    let rect = rect.translate(vec2(-(rect.width() - 30.0 * big).max(0.0) / 2.0, 0.0));
    painter.rect_filled(rect, 0, kit::look().ground);
    painter.rect_stroke(rect, 0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() / 2.0, galley, kit::pal::warm_white());
}

fn chip_color(chip: u32) -> Color32 {
    match chip {
        5 | 10 => kit::pal::mint(),
        25 | 50 => kit::pal::amber(),
        _ => kit::pal::violet(),
    }
}

/// What is on the table: chips, or the treat itself.
fn stake(painter: &Painter, at: Pos2, k: f32, stake: Stake, stakes: u32, chips: bool, unit: Shells) {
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
            if chips { format!("{} chips", n * stakes) } else { format!("{} shells", rules::in_shells((n * stakes).into(), unit).words()) }
        }
        _ => {
            for i in 0..stakes {
                let rect = Rect::from_min_size(at + vec2(4.0 + 14.0 * i as f32, -6.0 * i as f32) * k, Vec2::splat(46.0 * k));
                let treat = if stake == Stake::Salmon { Food::Salmon } else { Food::Sardine };
                igloo_art::paint_food(painter, rect, treat, true);
            }
            kit::plural(stakes as usize, if stake == Stake::Salmon { "salmon bet" } else { "sardine bet" })
        }
    };
    centred(painter, at + vec2(28.0, 58.0) * k, &words, 11.0 * k.max(1.0), kit::pal::text_body(), 0.1);
}

/// `worth`: what the chip says. `unit`: "shells" or "chips".
pub(super) fn chip_button(ui: &mut egui::Ui, chip: u32, worth: Shells, unit: &str, enabled: bool) -> bool {
    let label = worth.short();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(48.0), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, format!("Add {label} {unit} to the bet")));
    let color = if enabled { chip_color(chip) } else { kit::pal::muted().gamma_multiply(0.5) };
    let painter = ui.painter();
    let c = rect.center();
    if enabled && response.hovered() {
        painter.circle_filled(c, 21.0, color.gamma_multiply(0.12));
    }
    kit::paint::neon_circle(painter, c, 21.0, 1.6, color);
    // A long amount takes the place of the two marks beside it.
    let long = label.len() > 4;
    for i in (0..8).filter(|i| !long || i % 4 != 0) {
        let dir = Vec2::angled(i as f32 * std::f32::consts::TAU / 8.0);
        painter.line_segment([c + dir * 16.5, c + dir * 20.0], Stroke::new(1.6, color));
    }
    painter.text(c, Align2::CENTER_CENTER, &label, mono(if label.len() > 4 { 10.0 } else { 13.0 }), if enabled { kit::pal::warm_white() } else { kit::pal::muted() });
    response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("Add {label} {unit} to the bet")).clicked() && enabled
}

/// Igloo 21's rules, one short line each.
fn house_rules(ui: &mut egui::Ui) {
    let words = |ui: &mut egui::Ui, words: &str, color: Color32| {
        ui.add(egui::Label::new(RichText::new(words).font(text(14.0)).color(color)).wrap());
    };
    kit::card(ui, |ui| {
        kit::mono_label(ui, "House rules", 12.0, kit::pal::coral(), 0.15);
        words(ui, "Get closer to 21 than the Walrus without going over.", kit::pal::warm_white());
        ui.horizontal_wrapped(|ui| {
            for tag in ["Blackjack pays 3 to 2", "Walrus stops at 17", "8 decks"] {
                kit::tag(ui, tag, kit::pal::mint());
            }
        });
        ui.add_space(space::XS);
        for (name, what) in [
            ("Blackjack", "An ace and a ten as your first two cards. Paid in whole shells."),
            ("Double", "On your first two cards: double your bet and get one more card."),
            ("Split", "Two cards of the same value make two hands, up to 4. Split aces get one card each."),
            ("Insurance", "Walrus shows an ace: costs half your bet, pays 2 to 1 if it has blackjack. Shells only."),
            ("Surrender", "Instead of your first move: give up and get half your bet back. Shells only."),
            ("Treats", "Win a treat bet and you get another. A blackjack turns a sardine into a salmon."),
        ] {
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(86.0, 18.0), Sense::hover());
                ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, name, text_strong(14.0), kit::pal::warm_white());
                words(ui, what, kit::pal::text());
            });
        }
        words(ui, "Shells here are play money: they can't be bought or cashed in.", kit::pal::muted());
    });
}

fn treat_button(ui: &mut egui::Ui, treat: Treat, on: bool, have: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(56.0, 48.0), Sense::hover());
    let hint = if have { format!("Bet one {}", treat.label().to_lowercase()) } else { format!("No {} in the Pantry", treat.label().to_lowercase()) };
    let response = pick_box(ui, rect, treat.label(), &hint, on, have);
    igloo_art::paint_food(ui.painter(), rect.shrink(8.0), food(treat), have);
    response.on_hover_text(hint).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deal(seed: u64) -> IglooSave {
        let mut save = IglooSave { shells: 5000u32.into(), ..Default::default() };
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
                loop {
                    match laid.next(round) {
                        Step::Nothing => break,
                        Step::Turn => assert!(laid.open),
                        // Whatever is on its way is a card that exists.
                        Step::Card((whose, i)) => assert!(i < whose.map_or(round.dealer.len(), |h| round.hands[h].cards.len())),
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
            if save.table.round.as_ref().unwrap().asks {
                rules::decline(&mut save);
                lay(&save, &mut laid);
            }
            while rules::can_split(&save) {
                laid.split(save.table.round.as_ref().unwrap().active().unwrap());
                rules::split(&mut save);
                // Two cards, one to each side (and the walrus's, after aces).
                assert!(lay(&save, &mut laid) >= 2);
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

    #[test]
    fn the_walrus_hidden_card_has_its_place_before_the_app_knows_it() {
        let save = (1..).map(deal).find(|s| s.table.playing() && !s.table.round.as_ref().unwrap().asks).unwrap();
        let mut round = save.table.round.clone().unwrap();
        // As the site sends a hand of the day: only the open card.
        round.dealer.truncate(1);
        assert_eq!(Laid::all(&round), Laid { hands: vec![2], dealer: 2, open: false });
        let mut laid = Laid { hands: vec![0], ..Laid::default() };
        let steps: Vec<Step> = std::iter::repeat_with(|| laid.next(&round)).take_while(|s| *s != Step::Nothing).collect();
        assert_eq!(steps, [Step::Card((Some(0), 0)), Step::Card((None, 0)), Step::Card((Some(0), 1)), Step::Card((None, 1))]);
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
                let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves, village: &mut Default::default() };
                let cards = &mut self.cards;
                let mut out = self.ctx.run_ui(input, |ui| {
                    cards.show(ui, &mut desk, &[], false);
                });
                out.textures_delta.clear();
                words.clear();
                out.shapes.iter().for_each(|s| read(&s.shape, &mut words));
            }
            words
        }

        fn with(&mut self, f: impl FnOnce(&mut Cards, &mut Desk, f64)) {
            let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut Default::default() };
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
            let mut s = IglooSave { shells: 1000u32.into(), ..Default::default() };
            rules::deal(&mut s, Stake::Shells(25), || *seed).unwrap();
            let open = s.table.playing();
            rules::stand(&mut s);
            open && !s.table.playing() && s.shells == 975
        };
        let seed = (1..).find(lost).unwrap();
        for moves in [true, false] {
            let ctx = egui::Context::default();
            kit::setup(&ctx);
            let mut igloo = Igloo::open(None, "x");
            igloo.update(|s| s.shells = 1000u32.into());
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
    fn insurance_is_asked_and_settled_on_the_page() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut igloo = Igloo::open(None, "x");
        igloo.update(|s| {
            s.shells = 975u32.into();
            rules::set_up(s, Stake::Shells(25), &[0, 24], &[&[9, 33]]);
            s.table.round.as_mut().unwrap().asks = true;
        });
        let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
        let words = rig.frames(1.0, true);
        assert!(words.contains("INSURANCE · 12") && words.contains("NO THANKS") && !words.contains("STAND\n"), "{words}");
        assert!(!words.contains("BLACKJACK · "), "no hint of what is under the ace");
        rig.with(|cards, desk, _| cards.act(desk, Some(Stake::Shells(12)), rules::insure));
        let words = rig.frames(4.0, true);
        for want in ["WALRUS HAS BLACKJACK · -1 SHELL", "INSURANCE PAID 24", "999", "DEAL AGAIN"] {
            assert!(words.contains(want), "{want}: {words}");
        }
    }

    #[test]
    fn a_split_moves_the_hands_after_it() {
        let mut laid = Laid { hands: vec![3, 2, 2], dealer: 2, open: false };
        laid.split(1);
        assert_eq!(laid.hands, [3, 1, 1, 2]);
    }

    #[test]
    fn insurance_and_surrender_have_their_words() {
        let ending = |dealer: &[u8], insured: u32, bet: u32, end: fn(&mut IglooSave)| {
            let mut s = IglooSave { shells: 500u32.into(), ..Default::default() };
            rules::set_up(&mut s, Stake::Shells(bet), dealer, &[&[9, 32]]);
            s.table.round.as_mut().unwrap().insured = insured;
            end(&mut s);
            let e = result(s.table.round.as_ref().unwrap(), Shells::ZERO);
            (e.title, e.change, e.even, e.totals)
        };
        let said = ending(&[0, 25], 50, 100, rules::stand);
        assert_eq!((said.0, said.1.as_str(), said.2), ("Walrus has blackjack", "", "insurance covers it"));
        assert_eq!(said.3, "You 17 · Walrus 21 · insurance paid 100");
        let said = ending(&[0, 7], 12, 25, rules::stand);
        assert_eq!((said.0, said.1.as_str(), said.3.as_str()), ("Walrus wins", "-37 shells", "You 17 · Walrus 19 · insurance lost 12"));
        let said = ending(&[9, 25], 0, 25, rules::surrender);
        assert_eq!((said.0, said.1.as_str()), ("Surrendered", "-12 shells"));
    }

    #[test]
    fn every_result_has_its_words() {
        let shells = Stake::Shells(25);
        for (stake, dealer, hands, title, change) in [
            (shells, vec![8, 25], vec![vec![9, 33]], "Walrus wins", "-25 shells"),
            (shells, vec![8, 24], vec![vec![9, 33, 50]], "Over 21, the Walrus wins", "-25 shells"),
            (shells, vec![0, 25], vec![vec![9, 33]], "Walrus has blackjack", "-25 shells"),
            (shells, vec![8, 3, 25], vec![vec![9, 33]], "Walrus is over, you win", "+25 shells"),
            (shells, vec![7, 25], vec![vec![9, 34]], "You win", "+25 shells"),
            (shells, vec![7, 25], vec![vec![9, 33]], "Push", ""),
            (shells, vec![7, 25], vec![vec![13, 11]], "Blackjack!", "+37 shells"),
            (Stake::Sardine, vec![7, 25], vec![vec![13, 11]], "Blackjack!", "-1 sardine, +1 salmon"),
            (Stake::Salmon, vec![7, 25], vec![vec![9, 34], vec![9, 34]], "You win", "+2 salmon"),
            (shells, vec![7, 25], vec![vec![9, 34], vec![9, 32]], "Even", ""),
        ] {
            let mut s = IglooSave { shells: 100u32.into(), sardines: 5, salmon: 5, ..Default::default() };
            let hands: Vec<&[u8]> = hands.iter().map(Vec::as_slice).collect();
            rules::set_up(&mut s, stake, &dealer, &hands);
            hands.iter().for_each(|_| rules::stand(&mut s));
            let ending = result(s.table.round.as_ref().unwrap(), Shells::ZERO);
            assert_eq!((ending.title, ending.change.as_str()), (title, change));
        }
    }

    #[test]
    fn the_deal_goes_around() {
        let save = (1..).map(deal).find(|s| s.table.playing()).unwrap();
        let round = save.table.round.as_ref().unwrap();
        let mut laid = Laid { hands: vec![0], ..Laid::default() };
        let mut order = vec![];
        while let Step::Card(place) = laid.next(round) {
            order.push(place);
        }
        assert_eq!(order, [(Some(0), 0), (None, 0), (Some(0), 1), (None, 1)]);
    }
}
