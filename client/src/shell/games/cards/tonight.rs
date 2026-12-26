//! "That's me for tonight": what the evening at Igloo 21 came to, shown once as
//! a small slip in the corner after you get up. It is about how the hands were
//! played (by the book or not), never about shells won or lost. Solo and the
//! friends' table count; the pot game and the hands of the day don't, since
//! friends compete there. Kept in memory only, for one sitting.

use crate::games::save::IglooSave;
use banada_core::shells::Shells;
use banada_core::{
    blackjack::{total, Card, Hand, Outcome},
    odds::{by_the_book, Move},
};
use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Rect, Sense};

use crate::shell::games::tabletop;

/// Fewer hands than this and there is nothing worth saying: you just leave.
pub(super) const LEAST_HANDS: u32 = 10;

/// What you chose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Did {
    Move(Move),
    Insurance,
    EvenMoney,
    /// "No thanks" to either, as the book says.
    Refused,
}

/// One choice, held against the book.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) struct Judged {
    did: Did,
    /// The book's move on the hand; unused for the Walrus's ace.
    book: Move,
    total: u32,
    soft: bool,
    /// The value of a pair that splitting was about.
    pair: Option<u32>,
    /// His open card, 1 (ace) to 10.
    up: u32,
}

impl Judged {
    /// A move on `cards` against `open`, with what the table allowed then.
    pub fn turn(cards: &[Card], open: Card, can_double: bool, can_split: bool, can_surrender: bool, did: Move) -> Judged {
        let book = by_the_book(cards, open, can_double, can_split, can_surrender);
        let (sum, soft) = total(cards);
        let pair = match cards {
            [a, b] if a.value() == b.value() && (did == Move::Split || book == Move::Split) => Some(a.value()),
            _ => None,
        };
        Judged { did: Did::Move(did), book, total: sum, soft, pair, up: open.value() }
    }

    /// The answer to insurance or even money. The book says no to both.
    pub fn ace(did: Did) -> Judged {
        Judged { did, book: Move::Stand, total: 0, soft: false, pair: None, up: 1 }
    }

    /// A move on the cards, not an answer to his ace.
    pub fn moved(self) -> bool {
        matches!(self.did, Did::Move(_))
    }

    pub fn right(self) -> bool {
        match self.did {
            Did::Move(m) => m == self.book,
            Did::Refused => true,
            Did::Insurance | Did::EvenMoney => false,
        }
    }

    /// One choice on its own, for the round's review: was it by the book, and
    /// "You stood on 12 against a 10. The book hits."
    pub(in crate::shell::games) fn line(self) -> (bool, String) {
        let words = match self.did {
            Did::Refused => "You said no to his ace.".to_owned(),
            _ if self.right() => {
                let said = self.sentence(1);
                said.strip_prefix("Once you").and_then(|s| s.split_once(". The book")).map_or_else(|| said.clone(), |(what, _)| format!("You{what}."))
            }
            _ => self.sentence(1).replacen("Once you", "You", 1),
        };
        (self.right(), words)
    }

    /// "Twice you stood on 12 against a 10. The book hits."
    fn sentence(self, times: u32) -> String {
        let times = match times {
            1 => "Once".to_owned(),
            2 => "Twice".to_owned(),
            n => format!("{n} times"),
        };
        let did = match self.did {
            Did::Insurance => return format!("{times} you took insurance. The book says no."),
            Did::EvenMoney => return format!("{times} you took even money. The book says no."),
            Did::Refused => return String::new(),
            Did::Move(m) => m,
        };
        let soft = if self.soft { "soft " } else { "" };
        let hand = match self.pair {
            Some(1) => "a pair of aces".to_owned(),
            Some(v) => format!("a pair of {v}s"),
            None => format!("{soft}{}", self.total),
        };
        let did = match did {
            Move::Stand => "stood on",
            Move::Hit => "hit",
            Move::Double => "doubled",
            Move::Split => "split",
            Move::Surrender => "gave up",
        };
        let up = match self.up {
            1 => "an ace",
            8 => "an 8",
            n => return format!("{times} you {did} {hand} against a {n}. The book {}.", says(self.book)),
        };
        format!("{times} you {did} {hand} against {up}. The book {}.", says(self.book))
    }
}

fn says(book: Move) -> &'static str {
    match book {
        Move::Hit => "hits",
        Move::Stand => "stands",
        Move::Double => "doubles",
        Move::Split => "splits",
        Move::Surrender => "surrenders",
    }
}

/// The finest cards of the evening.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Best {
    /// Higher is better: a blackjack, then the total, then more cards.
    rank: (bool, u32, usize),
    cards: Vec<Card>,
}

impl Best {
    fn name(&self) -> String {
        match self.rank {
            (true, ..) => "Blackjack".to_owned(),
            (false, 21, n) if n > 2 => format!("{n}-card 21"),
            (false, sum, _) => sum.to_string(),
        }
    }
}

/// The evening so far.
#[derive(Default)]
pub(in crate::shell::games) struct Tonight {
    hands: u32,
    moves: u32,
    right: u32,
    best: Option<Best>,
    /// Each way you left the book, and how often.
    misses: Vec<(Judged, u32)>,
    /// The friends' table's last pick, which may still be changed: its round
    /// and beat, and the choice.
    picking: Option<((u64, u32), Judged)>,
    /// Shells put down and brought back this sitting, main and side bets,
    /// for the running total.
    put: Shells,
    back: Shells,
    /// That total as it was last shown.
    seen: Option<(Shells, Shells)>,
}

/// What the save has counted so far at both tables: put down, brought back.
pub(in crate::shell::games) fn money_of(save: &IglooSave) -> (Shells, Shells) {
    let t = &save.stats.twentyone;
    (t.solo.put + t.friends.put, t.solo.back + t.friends.back)
}

impl Tonight {
    /// Rounds were counted: `before` and `after` from [`money_of`].
    pub fn money(&mut self, before: (Shells, Shells), after: (Shells, Shells)) {
        self.put += after.0.saturating_sub(before.0);
        self.back += after.1.saturating_sub(before.1);
    }

    /// The running total to show: put down, brought back. None before the
    /// first hand. `settled`: the purse shows all there is, so this may too;
    /// while chips are still on their way the old total stands.
    pub fn running(&mut self, settled: bool) -> Option<(Shells, Shells)> {
        if settled && self.put > Shells::ZERO {
            self.seen = Some((self.put, self.back));
        }
        self.seen
    }

    pub fn choice(&mut self, judged: Judged) {
        self.moves += 1;
        if judged.right() {
            self.right += 1;
        } else if let Some(miss) = self.misses.iter_mut().find(|m| m.0 == judged) {
            miss.1 += 1;
        } else {
            self.misses.push((judged, 1));
        }
    }

    /// A pick at the friends' table: a second one for the same beat replaces
    /// the first.
    pub fn pick(&mut self, key: (u64, u32), judged: Judged) {
        if let Some((old, choice)) = self.picking.replace((key, judged)) {
            if old != key {
                self.choice(choice);
            }
        }
    }

    /// One place's hands, at the end of a round.
    pub fn hands(&mut self, hands: &[Hand]) {
        for hand in hands {
            self.hands += 1;
            let (sum, _) = total(&hand.cards);
            if sum > 21 || hand.cards.is_empty() {
                continue;
            }
            let blackjack = matches!(hand.outcome, Some(Outcome::Blackjack | Outcome::EvenMoney));
            let rank = (blackjack, sum, hand.cards.len());
            if self.best.as_ref().is_none_or(|b| rank > b.rank) {
                self.best = Some(Best { rank, cards: hand.cards.clone() });
            }
        }
    }

    /// Get up: the slip, if the sitting was long enough. The count starts again.
    pub fn get_up(&mut self) -> Option<Slip> {
        let mut night = std::mem::take(self);
        if let Some((_, choice)) = night.picking.take() {
            night.choice(choice);
        }
        if night.hands < LEAST_HANDS || night.moves == 0 {
            return None;
        }
        // The first of the most frequent.
        let worst = night.misses.iter().rev().max_by_key(|m| m.1);
        Some(Slip {
            hands: night.hands,
            moves: night.moves,
            right: night.right,
            best: night.best,
            remember: worst.map(|(judged, times)| judged.sentence(*times)),
            seen: false,
        })
    }
}

pub(in crate::shell::games) struct Slip {
    hands: u32,
    moves: u32,
    right: u32,
    best: Option<Best>,
    remember: Option<String>,
    /// It has been on screen: the click that got you up doesn't close it.
    seen: bool,
}

impl Slip {
    /// To the nearest whole, but only a spotless night reads 100.
    fn percent(&self) -> u32 {
        let of = self.moves.max(1);
        let near = (self.right * 200 + of) / (of * 2);
        if self.right < self.moves { near.min(99) } else { near }
    }

    /// Draws the slip over whatever page is open. It takes no click away from
    /// the page: any click, or Esc, puts it away. False once it is gone.
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        let screen = ctx.content_rect();
        let k = kit::fit::comfort(ctx).min((screen.width() - 24.0) / WIDE).min((screen.height() - 60.0) / self.high());
        let size = vec2(WIDE, self.high()) * k;
        let at = screen.max - size - vec2(20.0, 20.0) * k.min(1.0);
        let mut close = false;
        egui::Area::new(egui::Id::unique("tonight-slip")).order(egui::Order::Foreground).fixed_pos(at).constrain(false).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            close = self.draw(ui, kit::fit::Fit::new(rect.min, k), rect);
        });
        if self.seen {
            close |= ctx.input(|i| i.pointer.any_click() || i.key_pressed(egui::Key::Escape));
        }
        self.seen = true;
        !close
    }

    /// Its height in the drawing's units.
    fn high(&self) -> f32 {
        186.0 + if self.best.is_some() { 68.0 } else { 0.0 } + if self.remember.is_some() { 78.0 } else { 0.0 }
    }

    /// True when the cross was pressed.
    fn draw(&self, ui: &mut egui::Ui, fit: kit::fit::Fit, rect: Rect) -> bool {
        use kit::fonts::{mono, mono_bold, text};
        let painter = ui.painter().clone();
        let (warm, muted, body) = (kit::pal::warm_white(), kit::pal::muted(), kit::pal::text());
        let percent = self.percent();
        let tone: Color32 = if percent >= 80 { kit::pal::mint() } else { kit::pal::amber() };
        painter.rect_filled(rect, fit.len(20.0), kit::look().ground);
        fit.card(&painter, rect, 20.0, 2.0, kit::pal::cyan(), 0.8);
        let mid = WIDE / 2.0;
        fit.title(&painter, mid, 34.0, Align::Center, 34.0, WIDE - 80.0, "That's me for tonight");
        for (x, label, value) in [(95.0, "Hands played", self.hands.to_string()), (255.0, "By the book", format!("{percent}%"))] {
            fit.label(&painter, x, 73.0, Align::Center, 12.0, muted, label);
            fit.text(&painter, x, 105.0, Align::Center, mono, 40.0, warm, &value);
        }
        fit.progress(&painter, fit.rect(20.0, 134.0, WIDE - 40.0, 7.0), percent as f32 / 100.0, tone);
        fit.text(&painter, mid, 158.0, Align::Center, text, 13.0, muted, &format!("{} of {} moves", self.right, self.moves));
        let mut y = 178.0;
        if let Some(best) = &self.best {
            fit.label(&painter, 20.0, y + 20.0, Align::Min, 12.0, muted, "Best hand");
            fit.text(&painter, 20.0, y + 41.0, Align::Min, mono_bold, 15.0, warm, &best.name());
            // Right-aligned, and closer together when there are many.
            let step = (43.0_f32).min(186.0 / best.cards.len() as f32);
            let from = WIDE - 20.0 - 38.0 - step * (best.cards.len() - 1) as f32;
            for (i, card) in best.cards.iter().enumerate() {
                let at = fit.rect(from + step * i as f32, y + 6.0, 38.0, 54.0);
                tabletop::card(&painter, at, Some((card.face(), card.suit())), Default::default(), &Default::default());
            }
            y += 68.0;
        }
        if let Some(words) = &self.remember {
            painter.hline(fit.pos(20.0, 0.0).x..=fit.pos(WIDE - 20.0, 0.0).x, fit.pos(0.0, y + 4.0).y, (1.0, kit::look().line));
            fit.label(&painter, mid, y + 20.0, Align::Center, 12.0, kit::pal::amber(), "To remember");
            // What the book says has a line of its own, where that leaves two.
            let room = WIDE - 44.0;
            let words = match words.split_once(". ") {
                Some((did, book)) if fit.second_line(&painter, text, 14.0, room, did) == 0.0 => format!("{did}.\n{book}"),
                _ => words.clone(),
            };
            fit.two_lines(&painter, mid, y + 42.0, Align::Center, text, 14.0, body, room, &words);
        }
        let cross = fit.rect(WIDE - 46.0, 6.0, 40.0, 40.0);
        let response = ui.interact(cross, ui.scope_id().with("close"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close tonight's card"));
        let colour = if response.hovered() { warm } else { muted };
        let c = cross.center();
        let arm = fit.len(6.0);
        painter.line_segment([c - vec2(arm, arm), c + vec2(arm, arm)], (fit.len(1.6).max(1.0), colour));
        painter.line_segment([pos2(c.x - arm, c.y + arm), pos2(c.x + arm, c.y - arm)], (fit.len(1.6).max(1.0), colour));
        response.clicked()
    }
}

/// The slip's width in the drawing's units.
const WIDE: f32 = 350.0;

#[cfg(any(debug_assertions, feature = "ui-testing"))]
impl Slip {
    /// UI testing and pictures: a good night, or (`loose`) a loose one.
    pub fn made_up(loose: bool) -> Slip {
        let cards: &[u8] = if loose { &[9, 8] } else { &[1, 16, 2, 43, 6] };
        let miss = Judged { did: Did::Move(Move::Stand), book: Move::Hit, total: 12, soft: false, pair: None, up: 10 };
        let cards: Vec<Card> = cards.iter().map(|c| Card(*c)).collect();
        let (sum, _) = total(&cards);
        Slip {
            hands: if loose { 31 } else { 47 },
            moves: if loose { 39 } else { 54 },
            right: if loose { 25 } else { 52 },
            best: Some(Best { rank: (false, sum, cards.len()), cards }),
            remember: Some(miss.sentence(if loose { 6 } else { 2 })),
            seen: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(of: &[u8]) -> Vec<Card> {
        of.iter().map(|c| Card(*c)).collect()
    }

    fn hand(of: &[u8]) -> Hand {
        Hand { cards: cards(of), doubled: false, done: true, outcome: Some(Outcome::Push) }
    }

    // `Card(n)`: rank `n % 13 + 1`.
    fn stand_on_twelve() -> Judged {
        Judged::turn(&cards(&[9, 1]), Card(9), true, false, true, Move::Stand)
    }

    #[test]
    fn a_short_sitting_says_nothing_and_starts_again() {
        let mut night = Tonight::default();
        night.choice(stand_on_twelve());
        (1..LEAST_HANDS).for_each(|_| night.hands(&[hand(&[9, 6])]));
        assert!(night.get_up().is_none());
        assert_eq!((night.hands, night.moves), (0, 0));
    }

    #[test]
    fn the_slip_scores_the_moves_and_names_the_commonest_miss() {
        let mut night = Tonight::default();
        (0..LEAST_HANDS).for_each(|_| night.hands(&[hand(&[9, 6])]));
        night.hands(&[hand(&[1, 2, 3, 4, 5]), hand(&[9, 9, 9])]);
        night.choice(stand_on_twelve());
        night.choice(stand_on_twelve());
        night.choice(Judged::ace(Did::Insurance));
        night.choice(Judged::ace(Did::Refused));
        night.choice(Judged::turn(&cards(&[9, 1]), Card(9), true, false, true, Move::Hit));
        let slip = night.get_up().expect("long enough");
        assert_eq!((slip.hands, slip.right, slip.moves, slip.percent()), (12, 2, 5, 40));
        // 11 of 16 is 68.75; one miss in 400 isn't a spotless night.
        let percent = |right, moves| Slip { right, moves, ..Slip::made_up(false) }.percent();
        assert_eq!([percent(11, 16), percent(399, 400), percent(16, 16), percent(0, 0)], [69, 99, 100, 0]);
        assert_eq!(slip.remember.as_deref(), Some("Twice you stood on 12 against a 10. The book hits."));
        // 2+3+4+5+6 = 20 in five cards beats a two-card 17; a bust never counts.
        assert_eq!(slip.best.map(|b| b.name()), Some("20".to_owned()));
    }

    #[test]
    fn a_changed_pick_counts_once() {
        let mut night = Tonight::default();
        (0..LEAST_HANDS).for_each(|_| night.hands(&[hand(&[9, 6])]));
        night.pick((1, 1), stand_on_twelve());
        night.pick((1, 1), Judged::ace(Did::Refused));
        night.pick((1, 2), stand_on_twelve());
        let slip = night.get_up().expect("long enough");
        assert_eq!((slip.right, slip.moves), (1, 2));
    }

    #[test]
    fn the_running_total_waits_for_the_first_hand_and_for_the_chips() {
        let at = |put: u32, back: u32| (Shells::from(put), Shells::from(back));
        let mut night = Tonight::default();
        assert!(night.running(true).is_none(), "nothing before the first hand");
        night.money(at(500, 400), at(525, 450));
        assert!(night.running(false).is_none(), "the chips are still on their way");
        assert_eq!(night.running(true), Some(at(25, 50)), "this sitting's alone");
        night.money(at(525, 450), at(625, 450));
        assert_eq!(night.running(false), Some(at(25, 50)), "the old one stands");
        assert_eq!(night.running(true), Some(at(125, 50)));
        night.get_up();
        assert!(night.running(true).is_none(), "a new sitting starts again");
    }

    #[test]
    fn pairs_and_aces_read_well() {
        let split = Judged::turn(&cards(&[7, 7]), Card(0), true, true, false, Move::Hit);
        assert_eq!(split.sentence(1), "Once you hit a pair of 8s against an ace. The book splits.");
        assert_eq!(Judged::ace(Did::EvenMoney).sentence(3), "3 times you took even money. The book says no.");
    }
}

#[cfg(test)]
mod line_tests {
    use super::*;

    #[test]
    fn a_review_line_says_what_the_book_does_only_when_you_left_it() {
        let turn = |did, book| Judged { did: Did::Move(did), book, total: 12, soft: false, pair: None, up: 10 };
        assert_eq!(turn(Move::Stand, Move::Hit).line(), (false, "You stood on 12 against a 10. The book hits.".to_owned()));
        assert_eq!(turn(Move::Hit, Move::Hit).line(), (true, "You hit 12 against a 10.".to_owned()));
        assert_eq!(Judged::ace(Did::Refused).line(), (true, "You said no to his ace.".to_owned()));
        assert_eq!(Judged::ace(Did::Insurance).line(), (false, "You took insurance. The book says no.".to_owned()));
    }
}
