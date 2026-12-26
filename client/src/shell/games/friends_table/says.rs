//! What the friends' table says beside what lies on it: the words at the
//! seats and in Mr. Walrus's bubble, the result, the seal, and why there is no
//! table.

use super::*;
use crate::shell::games::cards::Money;
use crate::shell::games::full_table::{endcard, spot};
use crate::shell::games::full_table::labels::{Head, Tone};

impl FriendsTable {
    pub(super) fn trouble(&mut self, ui: &mut egui::Ui, page: &Stage, problem: Problem) -> Option<Nav> {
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

    /// Once a visit while the bets go down, Mr. Walrus speaks of a friend's
    /// buddy.
    pub(super) fn walrus_aside(&mut self, ui: &egui::Ui, desk: &mut Desk, answer: &Answer, friends: &[Friend], time: f64) -> Option<String> {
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
                Some(line.to_owned())
            }
            None => None,
        }
    }

    /// The seal's small word at the top left, and what became of the last
    /// round under it.
    pub(super) fn fair(&self, ui: &egui::Ui, felt: &Felt, answer: &Answer) {
        let p = &felt.places;
        let painter = ui.painter();
        let left = p.pick(24.0, 14.0);
        let style = felt::mono(p, p.pick(13.0, 11.5));
        // Under the top row, which lies over the table.
        let at = p.at(pos2(left, p.pick(152.0, 100.0)));
        // And under the result's sign, which stands up here too.
        let high = p.len(p.pick(18.0, 15.0));
        let at = labels::clear_of_headline(ui, p, egui::Rect::from_min_size(at - vec2(0.0, high / 2.0), vec2(p.len(160.0), high))).left_center();
        let fair = top::words(painter, at, Align2::LEFT_CENTER, p.len(160.0), "Fair deal", &style, kit::pal::cyan());
        painter.hline(fair.x_range(), fair.bottom(), Stroke::new(1.0, kit::pal::cyan().gamma_multiply(0.5)));
        ui.interact(fair.expand(4.0), ui.scope_id().with("fair"), Sense::hover())
            .tip(self.rules_words().join("\n"))
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Fair deal"));
        let (words, color, loud) = match self.verdict.filter(|v| v.0 == answer.round) {
            Some((_, Some(true))) => ("Checked: these cards match the seal", kit::pal::mint(), false),
            Some((_, Some(false))) => ("This round's cards don't match the seal", kit::pal::amber(), true),
            Some((_, None)) => ("This round couldn't be checked", kit::pal::muted(), false),
            None => return,
        };
        let style = felt::sans(p, p.pick(14.0, 12.0));
        // Short of the Walrus's doorway.
        let room = p.len((p.cx - p.arch - left - 16.0).max(150.0));
        let at = pos2(fair.left(), fair.bottom() + p.len(8.0));
        let r = top::paragraph(painter, at, Align2::LEFT_TOP, room, 2, words, &style, color);
        if loud {
            painter.rect_stroke(r.expand2(vec2(6.0, 2.0)), kit::radius::BUTTON, Stroke::new(1.5, color), egui::StrokeKind::Outside);
        }
        top::named(ui, r, words);
    }

    /// How it ended: your card in the middle, and what the whole table did.
    /// Says where the card takes the side win's plate, and how far it has come.
    pub(super) fn result(&mut self, ui: &egui::Ui, felt: &Felt, desk: &Desk, answer: &Answer) -> Option<(Pos2, f32)> {
        let p = &felt.places;
        let mine = answer.mine().filter(|c| !c.hands.is_empty());
        let reads = self.anim.scene.count_reads().filter(|_| self.anim.counted(answer.round).is_some());
        let mut head = mine.map(|chair| head_of(answer, chair));
        // A small win counts up in the headline itself.
        if let (Some(head), Some(chair), Some((n, 0))) = (&mut head, mine, reads) {
            // Landed, it says the half chip too.
            let unit = round_unit(answer, chair);
            let came = chair.came().unwrap_or_default();
            let exact = came.halves != 0 && n == super::super::cards::solo::show::whole_chips(came);
            head.title = format!("You win {}", if exact { came.at(unit).1 } else { rules::in_shells(n, unit) }.short());
        }
        let bonus = answer.bonus.then(|| {
            let had = desk.igloo.get().today.table_bonuses >= BONUS_A_DAY && mine.is_some();
            let extra = if had { " You've had today's three." } else { "" };
            // Each is paid what their own village makes it.
            let bonus = economy::worth(desk.igloo.get(), economy::TABLE_BONUS_MINUTES, BONUS_SHELLS);
            format!("The whole table beat the Walrus: +{} for you.{extra}", bonus.words())
        });
        // A bigger one has its number instead, where the keys are: what made it
        // up stands under it, and the bonus is told at the top, once it has
        // landed.
        let numbered = self.anim.counted(answer.round) == Some(true);
        let parts = mine.map_or_else(Vec::new, |chair| parts_of(answer, chair));
        let id = answer.round;
        let mut side_to = None;
        if numbered {
            if let Some(words) = bonus.as_ref().filter(|_| !self.anim.scene.counting()) {
                labels::headline(ui, p, &mut self.anim.scene, id, p.headline(), &Head::new("All ahead", words.clone(), Tone::Win), false);
            }
            // (One part alone would only say the number twice.)
            if parts.len() > 1 && self.anim.scene.number_up() && !self.anim.scene.counting() {
                let way = endcard::flight(ui, id, self.anim.scene.moves());
                let card = endcard::Card { head: &Head::default(), parts: &parts, neon: false, flight: way };
                side_to = endcard::card(ui, p, &mut self.anim.scene, id, p.end_parts(), &card).1.map(|to| (to, way));
            }
        } else if let (Some(head), Some(chair)) = (head, mine) {
            let shells = !chair.fun && chair.came().is_some_and(|g| g.shells != 0 || g.halves != 0);
            let mut head = endcard::carded(head, shells);
            // What the whole table did goes on your card.
            if let Some(words) = bonus.filter(|_| !self.anim.scene.calling()) {
                head.under = words;
            }
            let natural = head.tone == Some(Tone::Win) && chair.hands.iter().any(|h| h.outcome == Some(Outcome::Blackjack));
            let way = endcard::flight(ui, id, self.anim.scene.moves());
            let card = endcard::Card { head: &head, parts: &parts, neon: natural, flight: way };
            side_to = endcard::card(ui, p, &mut self.anim.scene, id, p.end_card(), &card).1.map(|to| (to, way));
        } else if let Some(words) = bonus {
            labels::headline(ui, p, &mut self.anim.scene, id, p.headline(), &Head::new("All ahead", "", Tone::Win), false);
            // (A rare hand's name stands where these words do, without a number.)
            if !self.anim.scene.calling() && !self.anim.scene.counting() {
                felt.waiting(ui, &words);
            }
        }
        side_to
    }

    /// Your side bet's win on its plate: by its spot while the hand goes on,
    /// then on its way into the card (`into`: where, and how far).
    pub(super) fn plate(&mut self, ui: &egui::Ui, felt: &Felt, answer: &Answer, into: Option<(Pos2, f32)>) {
        let Some(chair) = answer.mine().filter(|c| !c.hands.is_empty()) else { return };
        if !self.anim.sides_said(answer.round) || self.anim.counting_sides() || into.is_some_and(|i| i.1 >= 1.0) {
            return;
        }
        let amount = felt::amounts(chair, false);
        let chips = |n: u32| amount(n.into());
        let Some((slot, lines)) = words::side_plate(&chair.sides, answer.over, &chips) else { return };
        let p = &felt.places;
        let (of, at) = (chair.hands.len(), show::my_hand(0, chair.hands.len()));
        spot::won_glow(ui.painter(), p, at, slot);
        let (corner, along) = endcard::plate_place(p, at, slot, of);
        let plate = endcard::Plate { at: corner, along, lines: &lines, shell: !chair.fun };
        endcard::plate(ui, p, &mut self.anim.scene, answer.round, &plate, into);
    }
}

/// What made up your total, as the card lists it.
pub(super) fn parts_of(answer: &Answer, chair: &Chair) -> Vec<endcard::Part> {
    if chair.fun {
        return Vec::new();
    }
    let mut round = words::round_of(chair, answer);
    // The side bets as they were paid.
    round.sides = chair.sides.clone();
    let money = Money { unit: round_unit(answer, chair), play: false };
    crate::shell::games::cards::parts_of(&[round], money)
}

/// Your headline: what you are up or down, and one short line only where the
/// cards don't say why.
pub(super) fn head_of(answer: &Answer, chair: &Chair) -> Head {
    let round = words::round_of(chair, answer);
    // Everything: hands, side bets and insurance.
    let unit = round_unit(answer, chair);
    let net = chair.way(unit).unwrap_or(0);
    let amount = chair.came().unwrap_or_default().at(unit).1.short();
    let hands = &round.hands;
    let all = |want: Outcome| !hands.is_empty() && hands.iter().all(|h| h.outcome == Some(want));
    let fun = if chair.fun { ", for fun" } else { "" };
    if net > 0 {
        let beside = hands.iter().all(|h| matches!(h.outcome, Some(Outcome::Lose | Outcome::Bust | Outcome::Surrender | Outcome::Push)));
        let title = if chair.fun { format!("You win{fun}") } else { format!("You win {amount}") };
        return Head::new(title, if beside { "Your side bet paid more" } else { "" }, Tone::Win);
    }
    if net == 0 {
        return Head::new(if all(Outcome::Push) { "Push" } else { "Even" }, "", Tone::Even);
    }
    let beaten = rules::natural(&round.dealer) && hands.iter().any(|h| h.total() == 21 && (hands.len() > 1 || h.cards.len() > 2));
    let title = match () {
        _ if all(Outcome::Bust) => "Bust".to_owned(),
        _ if all(Outcome::Surrender) => "Surrendered".to_owned(),
        _ => format!("You lose{fun}"),
    };
    let amount = if chair.fun { String::new() } else { amount };
    Head { amount, ..Head::new(title, if beaten { "His blackjack beats 21" } else { "" }, Tone::Lose) }
}

/// What Mr. Walrus says as the round goes: nothing the table doesn't show, and
/// nothing when you lose.
/// `told`: how your round ended may be said; a counted win waits for its last
/// hit.
pub(super) fn walrus_says(cloth: &Cloth, answer: &Answer, bare: bool, told: bool) -> &'static str {
    if bare {
        return "Mind the cold ones.";
    }
    let busy = cloth.busy(answer);
    let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
    if busy || dealt && !answer.over {
        let mine = answer.me.filter(|&seat| !busy && cloth.lies(answer, seat)).and_then(|seat| Some((seat, answer.mine()?)));
        let mine = mine.filter(|(_, c)| !c.ready);
        if mine.is_some_and(|(_, c)| answer.phase == Phase::Asking && c.asks) {
            return "An ace. Care to insure?";
        }
        let turn = mine.and_then(|(seat, c)| cloth.hands[seat].get(c.active()?));
        return match turn.map(|cards| rules::total(cards).0) {
            Some(0..=11) => "One more can’t hurt you.",
            Some(12..=16) => "A tricky one. No hurry.",
            Some(_) => "Looks fine from here.",
            None => "Let me see...",
        };
    }
    match answer.mine().and_then(|c| c.way(round_unit(answer, c))) {
        Some(1..) if told => "Well played. That’s yours.",
        _ => "",
    }
}

/// The words under a friend's name. `has`: what their laid cards come to.
pub(super) fn stakes(answer: &Answer, chair: &Chair, gain: Option<i64>, has: Option<String>, bare: bool) -> Vec<Part> {
    let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
    let bet = if bare || chair.bet > 0 { chair.bet } else { chair.past_bet };
    let muted = kit::pal::muted();
    let amount = felt::amounts(chair, bare);
    let unit = round_unit(answer, chair);
    let line = match gain.and_then(|_| chair.way(unit)).filter(|_| !chair.fun && !chair.show && bet > 0) {
        Some(1..) => (format!("won {}", chair.came().unwrap_or_default().at(unit).1.short()), kit::pal::mint()),
        Some(0) => ("even".to_owned(), kit::pal::cyan()),
        Some(_) => ("lost".to_owned(), muted),
        None => match has {
            Some(has) => (has, muted),
            None if chair.show => ("for show".to_owned(), muted),
            None if bet > 0 && chair.fun => (if bare { "plays for fun".to_owned() } else { format!("bet {bet} for fun") }, muted),
            None if bet > 0 => (format!("bet {}", amount(bet.into())), muted),
            None if bare => ("betting".to_owned(), muted),
            None if dealt && chair.hands.is_empty() => ("no bet".to_owned(), muted),
            None => (String::new(), muted),
        },
    };
    vec![line]
}

/// Shells a chip of the round on the felt: while betting, that is the last one.
pub(super) fn round_unit(answer: &Answer, chair: &Chair) -> Shells {
    if answer.phase == Phase::Betting { chair.past_unit } else { chair.unit }
}
