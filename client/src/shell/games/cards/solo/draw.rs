//! Solo's table as it is now (`draw` in the drawing): the betting screen, or
//! the hands with their cards and chips, the headline and the moves. It draws
//! and says what was pressed; it changes nothing but the scene.

use crate::services::voices;
use super::super::*;
use super::show::Stage as At;
use super::{kind_at, move_words, place_at, press_at, result_of, side_pile, side_spot, worth, Press, Show, Solo, CHIPS, MIDDLE};
use crate::shell::games::full_table::{
    self as ft,
    book_words, ice, spot::At as Part,
    labels::{self, Tone},
    rack, spot, Draggable, Dropped, Move, Pile, Places, Spot, Width,
};
use banada_core::odds::by_the_book as by_the_book_move;
use eframe::egui::{pos2, vec2};

/// What was pressed on the table.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Pressed {
    Bet(Press),
    /// Chips dragged and let go.
    Drop(Dropped),
    Deal,
    /// Mr. Walrus's gift to an empty purse.
    Gift,
    Move(Turn),
    Reply(Reply),
}

const TREAT_BETS: [Treat; 2] = [Treat::Sardine, Treat::Salmon];

/// What the frame is drawn from.
struct Frame<'a> {
    places: &'a Places,
    save: &'a IglooSave,
    desk: &'a Desk<'a>,
    money: Money,
    time: f64,
}

pub(super) fn table(ui: &mut egui::Ui, places: &Places, solo: &mut Solo, desk: &Desk, aside: Option<&str>, time: f64) -> Option<Pressed> {
    let save = desk.igloo.get();
    let betting = solo.betting();
    if betting {
        solo.mind_the_bets(save);
    }
    let money = Money { unit: if betting { economy::bet_unit(save) } else { save.table_unit }, play: false };
    let frame = Frame { places, save, desk, money, time };
    ice::wall(ui.painter(), places);
    solo.scene.walrus(ui.painter(), places);
    ice::table(ui.painter(), places, betting && !solo.bets.outer());
    solo.scene.box_look = solo.swap.look(&save.table, betting, time);
    solo.scene.shoe(ui.painter(), places);
    let says = walrus_says(&frame, solo, aside);
    // The penguin walks where he speaks.
    if solo.scene.box_look.swap.is_none() {
        labels::bubble(ui, places, &mut solo.scene, &says);
    }
    me(ui, &frame, solo);
    if betting {
        bet_screen(ui, &frame, solo)
    } else {
        hands(ui, &frame, solo)
    }
}

/// What Mr. Walrus says just now.
fn walrus_says(frame: &Frame, solo: &Solo, aside: Option<&str>) -> String {
    if solo.helped {
        return format!("Topped up to {WALRUS_TO}, on the house. Everybody has nights like that.");
    }
    if let Some(aside) = aside {
        return aside.to_owned();
    }
    let table = &frame.save.table;
    let Some(show) = solo.show.as_ref().filter(|_| !solo.betting()) else {
        return if table.untouched() { "Evening. How much are you in for?".into() } else { "Mind the cold ones.".into() };
    };
    let dealing = show.side_head || show.dealer < 2 || show.hands.iter().any(|h| h.cards.len() < 2);
    if show.stage >= At::Result {
        // The hands, as the headline says: lost side bets don't make a win his.
        let gain = table.hand_gain();
        let net = gain.shells + gain.sardines + gain.salmon;
        let hands: Vec<_> = table.rounds().flat_map(|r| &r.hands).collect();
        let one = |o: Outcome| hands.len() == 1 && hands[0].outcome == Some(o);
        return match () {
            _ if net > 0 => "Well played. That's yours.",
            _ if one(Outcome::Surrender) => "Wise. Half of it goes home with you.",
            _ if net < 0 && one(Outcome::Bust) => "One too many. Happens to me all the time.",
            _ if net < 0 => "Mine, this time.",
            _ => "Nobody's. Keep it.",
        }
        .into();
    }
    if show.stage > At::Play || dealing {
        return "Let me see...".into();
    }
    if let Some(round) = table.current().filter(|r| r.asks) {
        return if round.even_money() { "A blackjack! But I have an ace. Even money?".into() } else { "An ace. Would you like insurance?".into() };
    }
    let Some(hand) = current(show, table).and_then(|h| show.hands.get(h)) else { return "Let me see...".into() };
    if show.hands.len() == 1 && hand.cards.len() == 2 && table.round.as_ref().is_some_and(|r| r.insured > 0) && !table.over() {
        return "No blackjack here. I keep the insurance, we play on.".into();
    }
    let cards: Vec<_> = hand.cards.iter().map(|c| c.1).collect();
    match rules::total(&cards).0 {
        0..=11 => "One more can't hurt you.",
        12..=16 => "A tricky one. No hurry.",
        _ => "Looks fine from here.",
    }
    .into()
}

/// The hand in play on the screen, left to right.
fn current(show: &Show, table: &banada_core::blackjack::Table) -> Option<usize> {
    let at = table.at();
    let round = table.current()?;
    let hands = show.hands_at(table.spot(at));
    let h = hands.start + round.active().unwrap_or(0);
    (!hands.is_empty()).then(|| h.min(hands.end - 1))
}

/// Your buddy, at your side of the table.
fn me(ui: &egui::Ui, frame: &Frame, solo: &mut Solo) {
    let places = frame.places;
    let show = solo.show.as_ref().filter(|_| !solo.betting());
    let hands = show.map_or(1, |s| s.hands.len().max(1));
    let Some((foot, size)) = places.me(hands) else { return };
    let d = frame.desk.dressed();
    let size = places.len(size) * (0.5 + 0.5 * d.relative_size().min(1.0));
    let mut foot = places.at(foot);
    let mut pose = kit::sprite::Pose::default();
    let table = &frame.save.table;
    let result = solo.resulting();
    let gain = if result { table.gain() } else { Gain::default() };
    let cheers = came_out_ahead(gain) || show.is_some_and(|s| s.side_head);
    let bust = result && table.rounds().flat_map(|r| &r.hands).all(|h| h.outcome == Some(Outcome::Bust));
    let lost = result && !cheers && !bust && table.rounds().flat_map(|r| &r.hands).any(|h| matches!(h.outcome, Some(Outcome::Lose | Outcome::Bust)));
    // What Mr. Walrus may make a noise about.
    let hands: Vec<_> = table.rounds().flat_map(|r| &r.hands).collect();
    // Much: a doubled hand, two hands, or a quarter of their shells.
    let quarter = gain.shells != 0 && banada_core::shells::Shells::from(gain.shells.unsigned_abs()).times(4) >= frame.save.total();
    let big = result && (hands.len() > 1 || hands.iter().any(|h| h.doubled) || quarter);
    let blackjack = result && hands.iter().any(|h| matches!(h.outcome, Some(Outcome::Blackjack | Outcome::EvenMoney)));
    voices::round(result, (cheers || bust || lost).then_some(cheers), voices::Ended { blackjack, bust, big }, frame.time);
    let turn = show.filter(|s| !result && s.stage == At::Play).and_then(|s| {
        let h = current(s, table)?;
        let cards: Vec<_> = s.hands.get(h)?.cards.iter().map(|c| c.1).collect();
        Some((h, cards.len(), rules::total(&cards).0))
    });
    voices::hand(turn, frame.time);
    if turn.is_some() && voices::HAVE {
        ui.ctx().request_repaint_after(Duration::from_secs(5));
    }
    let mine = show.filter(|_| !result).and_then(|s| {
        let cards: Vec<_> = s.hands.get(current(s, table)?)?.cards.iter().map(|c| c.1).collect();
        Some(rules::total(&cards).0)
    });
    let nervous = mine.is_some_and(|t| (12..=16).contains(&t));
    if frame.desk.moves {
        let since = solo.result_at.map_or(3.0, |at| (frame.time - at) as f32);
        if cheers && since < 3.0 {
            foot.y -= places.len(20.0) * (since * 7.0).sin().abs() * (1.0 - since / 3.0);
            ui.ctx().request_repaint();
        } else if nervous {
            foot.x += (frame.time as f32 * 26.0).sin() * places.len(1.1);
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
    art::paint_buddy(ui.painter(), &d, stands, size, pose);
    if bust || mine.is_some_and(|t| t > 21) {
        let (eyes, reach) = art::eyes(&d);
        let at = pos2(stands.x + (eyes.x - 0.5) * size, stands.y - (1.0 - eyes.y) * size);
        igloo_art::paint_paws(ui.painter(), at, reach * size * 1.15, art::glow_color(d.buddy.glow));
    }
}

/// A sentence in the strip under the title.
fn hint(ui: &egui::Ui, places: &Places, words: &str) {
    let size = places.font(places.pick(15.0, 12.5));
    let style = tabletop::Type { font: text(size), spacing: 0.0, floor: tabletop::LEAST_WORDS, glow: false, caps: false };
    let at = places.at(pos2(places.cx, places.title + places.pick(26.0, 18.0)));
    let r = tabletop::words(ui.painter(), at, Align2::CENTER_CENTER, places.len(560.0), words, &style, kit::pal::muted());
    tabletop::named(ui, r, words);
}

/// No hand is on: the chips, the places and Deal.
fn bet_screen(ui: &mut egui::Ui, frame: &Frame, solo: &mut Solo) -> Option<Pressed> {
    let Frame { places, save, money, time, .. } = *frame;
    let short = |n: u32| money.short(n);
    let unit = money.unit;
    let purse = rules::chips_in(save.shells, unit);
    // A deal that is being saved takes no more presses.
    let open = !solo.unsaved;
    let bets = solo.bets.clone();
    let outer = bets.outer();
    let treat = bets.treat;
    let gift = walrus_would_help(save).then(|| Shells::from(WALRUS_TO).saturating_sub(save.total()).short());
    let empty = save.total() == 0;
    let mut pressed = None;

    labels::title(ui, places, "Place your bet");
    let has = treat.is_some() || bets.mains() > 0;
    if save.table.untouched() {
        hint(ui, places, FIRST_HAND);
    } else if gift.is_some() && !has {
        hint(ui, places, GIFT);
    }

    let faces = CHIPS.map(|v| (short(v), format!("{} chip", short(v))));
    let chips: [rack::RackChip; CHIPS.len()] = std::array::from_fn(|i| rack::RackChip { label: &faces[i].0, name: &faces[i].1 });
    if let Some(i) = rack::rack(ui, places, &mut solo.scene, &chips, bets.lit(), open) {
        pressed = Some(Press::Chip(i));
    }
    // The tour: a chip first, then Deal.
    if bets.mains() == 0 && treat.is_none() && !empty {
        let chip = Rect::from_center_size(places.at(places.rack_chip(bets.picked)), Vec2::splat(places.len(places.rack_d)));
        kit::guide::mark(ui, crate::shell::tour::CARDS, chip, kit::guide::Side::Above);
    }
    let max_name = format!("The most: {}", short(bets.most(purse)));
    let look = rack::RackButtons {
        enabled: [bets.can_undo(), bets.can_clear(), bets.can_double(purse), bets.can_max(purse)].map(|on| on && open),
        double_name: "Double your bet",
        max_name: &max_name,
    };
    if let Some(i) = rack::rack_buttons(ui, places, &look) {
        pressed = Some([Press::Undo, Press::Clear, Press::Double, Press::Max][i]);
    }

    // Why ×2 or Max is greyed.
    if treat.is_none() && bets.mains() > 0 && !bets.can_double(purse) {
        let why = match () {
            _ if bets.can_max(purse) => "too big for ×2".to_owned(),
            _ if purse > bets.total() => format!("{} max", short(rules::MAX_BET)),
            _ => "no shells".to_owned(),
        };
        rack::greyed_why(ui, places, &why);
    }

    for at in [MIDDLE, 0, 2] {
        let place = place_at(at);
        let on = if treat.is_some() { Default::default() } else { bets.on[at] };
        let hand = ["left hand", "middle hand", "right hand"][at];
        if at != MIDDLE && on.main == 0 {
            let closed = (bets.mains() > 0 && purse <= bets.total()).then_some("no shells");
            if treat.is_none() && spot::add_hand(ui, places, place, &format!("Add a hand: {hand}"), open, closed) {
                pressed = Some(Press::Ring(at));
            }
            continue;
        }
        let says: [String; 3] = std::array::from_fn(|i| {
            let kind = SideKind::ALL[i];
            let amount = if on.sides[i] > 0 { short(on.sides[i]) } else { "off".to_owned() };
            let extra = if at == MIDDLE { String::new() } else { format!(", {hand}") };
            format!("{} side bet{extra}, {amount}. {}", kind.name(), rule_of(kind))
        });
        let tabs: [spot::TabLook; 3] = std::array::from_fn(|i| spot::TabLook { name: SideKind::ALL[i].name(), says: &says[i], on: on.sides[i] > 0 });
        let name = match () {
            _ if at != MIDDLE => format!("Your bet, {hand} {}", short(on.main)),
            _ if on.main > 0 => format!("Your bet {}", short(on.main)),
            _ => "Your bet".to_owned(),
        };
        let look = spot::PlaceLook { name: &name, empty: on.main == 0 && treat.is_none(), tabs: Some(tabs), names_inside: outer, enabled: open };
        match spot::place(ui, places, &mut solo.scene, place, &look) {
            Some(spot::At::Ring) => pressed = Some(Press::Ring(at)),
            Some(spot::At::Tab(i)) => pressed = Some(Press::Tab(at, usize::from(i))),
            None => {}
        }
    }
    if !outer {
        let on = if treat.is_some() { [0; 3] } else { bets.on[MIDDLE].sides };
        let most = format!("{} is the most", short(SIDE_MAX));
        let labels: [spot::SideLabel; 3] = std::array::from_fn(|i| {
            let pays = ["8 or 25 to 1", "up to 100 to 1", "up to 500 to 1"][i];
            spot::SideLabel { name: SideKind::ALL[i].name(), pays, on: on[i] > 0, most: (on[i] >= SIDE_MAX).then_some(most.as_str()) }
        });
        spot::tab_labels(ui, places, &mut solo.scene, &labels);
    }

    // Dragging: a chip from the rack to a spot, or a bet off the table.
    let (mut lies, mut spots) = (Vec::new(), Vec::new());
    for at in [MIDDLE, 0, 2] {
        let (place, on) = (place_at(at), if treat.is_some() { Default::default() } else { bets.on[at] });
        spots.push((place, Part::Ring));
        lies.push((place, Part::Ring, u64::from(on.main)));
        if at == MIDDLE || on.main > 0 {
            for i in 0..3u8 {
                spots.push((place, Part::Tab(i)));
                lies.push((place, Part::Tab(i), u64::from(on.sides[usize::from(i)])));
            }
        }
    }
    let takes = |chip: usize| -> Vec<(ft::Place, Part)> {
        let takes = |&(place, part): &(ft::Place, Part)| {
            let mut tried = bets.clone();
            tried.picked = chip;
            tried.press(press_at(place, part), purse).is_none()
        };
        spots.iter().copied().filter(takes).collect()
    };
    let labels: Vec<&str> = faces.iter().map(|f| f.0.as_str()).collect();
    let look = Draggable { open, labels: &labels, bets: &lies, takes: &takes, spots: &spots };
    let dropped = solo.scene.drag(ui, places, &look);
    if solo.scene.clicked_away(ui, places, CHIPS.len(), &spots) {
        solo.bets.up = false;
    }

    // The chips lying there.
    let say = |n: u64| worth(money, n);
    for (at, &bet) in bets.on.iter().enumerate() {
        let place = place_at(at);
        let on = if treat.is_some() { Default::default() } else { bet };
        solo.scene.pile(ui.painter(), places, Pile::Bet(place), on.main.into(), Spot::Bet(place), Width::BET, &say, false);
        for (i, kind) in SideKind::ALL.into_iter().enumerate() {
            let pile = side_pile(at, kind);
            solo.scene.pile(ui.painter(), places, pile, on.sides[i].into(), Spot::Tab(place, kind_at(kind)), Width::SIDE, &say, false);
        }
    }
    if let Some(treat) = treat {
        let middle = places.at(places.spot_at(Spot::Bet(place_at(MIDDLE))));
        igloo_art::paint_food(ui.painter(), Rect::from_center_size(middle, Vec2::splat(places.len(places.r * 1.2))), food(treat), true);
    }
    if !outer {
        if let Some(t) = treats(ui, places, save, treat, open) {
            pressed = Some(Press::Treat(t));
        }
    }

    // The one button.
    let stake = match treat {
        Some(Treat::Salmon) => Some(Stake::Salmon),
        Some(_) => Some(Stake::Sardine),
        None => (bets.mains() > 0).then_some(Stake::Shells(bets.mains())),
    };
    let beside = if treat.is_some() { 0 } else { bets.side_total() };
    // "Deal" and the amount, side bets and all.
    let words = match stake {
        None => "Deal".to_owned(),
        Some(Stake::Shells(n)) => format!("Deal {}", stake_short(Stake::Shells(n + beside), 1, money)),
        Some(s) => format!("Deal {}", stake_short(s, 1, money)),
    };
    let cant = match stake {
        None if empty => Some("your purse is empty".to_owned()),
        None => Some("put a chip on your bet".to_owned()),
        _ if treat.is_none() && bets.places().is_err() => Some(format!("bet {} or more", money.named(MIN_BET))),
        _ => None,
    };
    // A second line only when there is something to say.
    let under = solo.problem.map(str::to_owned).or_else(|| cant.clone()).unwrap_or_default();
    // A click too many on the result, or on Stand, must not deal.
    let wait = SKIP_AFTER - (time - solo.cleared_at);
    let rested = !solo.played || wait <= 0.0;
    if !rested {
        ui.ctx().request_repaint_after(Duration::from_secs_f64(wait));
    }
    match &gift {
        // Nothing to deal with: the gift is what there is to press.
        Some(gift) if stake.is_none() => {
            if rack::coral(ui, places, &format!("Take {gift} shells"), "on the house", open) {
                return Some(Pressed::Gift);
            }
        }
        _ => {
            let again = (stake.is_none() && beside == 0).then(|| bets.again(&Solo::last_round(&save.table), save.table_unit)).flatten();
            if let Some(again) = again {
                let need: u32 = again.iter().map(super::PlaceBet::total).sum();
                let enough = need <= purse;
                let under = if enough { "" } else { "not enough shells" };
                if rack::coral(ui, places, &format!("Repeat {}", short(need)), under, open && rested && enough) {
                    return Some(Pressed::Bet(Press::Repeat(again)));
                }
                return dropped.map(Pressed::Drop).or(pressed.map(Pressed::Bet));
            }
            if open && rested && cant.is_none() && solo.scene.box_look.swap.is_none() {
                kit::guide::mark(ui, crate::shell::tour::CARDS, places.area(places.coral()), kit::guide::Side::Above);
            }
            if let Some((t, _)) = solo.scene.box_look.swap {
                // The chips can go down meanwhile; only the cards wait.
                rack::coral(ui, places, "Reshuffling", "", false);
                ft::shoe::progress(ui, places, places.area(places.coral()), t);
            } else if rack::coral(ui, places, &words, &under, open && rested && cant.is_none()) {
                return Some(Pressed::Deal);
            }
            if let Some(gift) = &gift {
                let coral = places.coral();
                let rect = Rect::from_min_size(pos2(coral.right() + 14.0, coral.center().y - 24.0), vec2(places.pick(200.0, 120.0), 48.0));
                if rack::out_button(ui, places, rect, &format!("Take {gift}"), &format!("Take {gift} shells"), open) {
                    return Some(Pressed::Gift);
                }
            }
        }
    }
    dropped.map(Pressed::Drop).or(pressed.map(Pressed::Bet))
}

/// What a side bet is for, and what it pays.
fn rule_of(kind: SideKind) -> String {
    let how = match kind {
        SideKind::Pairs => "Your first two cards are a pair.",
        SideKind::Poker => "Your two cards and the Walrus's open one, as a poker hand.",
        SideKind::Bounty => "Your first two cards make 20.",
    };
    let pays: Vec<String> = kind.table().iter().map(|(what, times)| format!("{what}: {times} to 1")).collect();
    format!("{how} {}.", pays.join(", "))
}

/// The treats that can be bet instead: two small ones under Undo and Clear.
fn treats(ui: &mut egui::Ui, places: &Places, save: &IglooSave, chosen: Option<Treat>, open: bool) -> Option<Treat> {
    let [_, clear, ..] = places.rack_buttons();
    let (high, gap) = (places.pick(44.0, 30.0), places.pick(10.0, 5.0));
    // Wider than Clear over them, out to the left: the count stands clear of
    // the frame.
    let (each, between) = (places.pick(52.0, 40.0), places.pick(4.0, 2.0));
    let left = clear.right() - 2.0 * each - between;
    let mut pressed = None;
    for (i, treat) in TREAT_BETS.into_iter().enumerate() {
        let rect = Rect::from_min_size(pos2(left + i as f32 * (each + between), clear.bottom() + gap), vec2(each, high));
        let area = places.area(rect);
        let have = treat.count(save);
        // None: nothing there.
        if have == 0 {
            continue;
        }
        let on = chosen == Some(treat);
        let enabled = open && ui.is_enabled();
        let name = treat.label();
        let response = ui.interact(area, ui.scope_id().with(("treat", name)), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
        let painter = ui.painter();
        let edge = if on || enabled && response.hovered() { kit::pal::cyan() } else { kit::look().line };
        painter.rect_stroke(area, places.len(10.0), Stroke::new(places.len(if on { 2.0 } else { 1.0 }), edge), egui::StrokeKind::Inside);
        let side = area.height() * 0.62;
        let icon = Rect::from_center_size(pos2(area.left() + places.len(3.0) + side / 2.0, area.center().y), Vec2::splat(side));
        igloo_art::paint_food(painter, icon, food(treat), true);
        let color = if on { kit::pal::cyan() } else { kit::pal::muted() };
        let style = tabletop::Type { font: kit::mono_bold(places.label(places.pick(12.0, 11.0))), spacing: 0.0, floor: tabletop::LEAST_LABEL, glow: false, caps: false };
        let end = area.right() - places.len(3.0);
        let at = pos2((icon.right() + end) / 2.0, area.center().y);
        tabletop::words(painter, at, Align2::CENTER_CENTER, end - icon.right(), &have.to_string(), &style, color);
        if response.has_focus() {
            painter.rect_stroke(area.expand(3.0), places.len(10.0), Stroke::new(1.5, kit::look().accent_hover), egui::StrokeKind::Outside);
        }
        let tip = format!("Bet one {} ({have} in the Pantry)", name.to_lowercase());
        let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
        if response.on_hover_text(tip).clicked() && enabled {
            pressed = Some(treat);
        }
    }
    pressed
}

/// A hand is on the table.
fn hands(ui: &mut egui::Ui, frame: &Frame, solo: &mut Solo) -> Option<Pressed> {
    let Frame { places, save, money, .. } = *frame;
    let show = solo.show.clone()?;
    let table = &save.table;
    let first = table.round.as_ref()?;
    let say = |n: u64| worth(money, n);
    let of = show.hands.len();
    let id = solo.hand;

    // Mr. Walrus's cards.
    let n = show.dealer.max(2);
    for (i, &card) in first.dealer.iter().enumerate().take(show.dealer) {
        let face = (i != 1 || show.open()).then_some(card);
        solo.scene.card(ui.painter(), places, (id, 0u32, i), places.dealer_card(n, i), face, false);
    }
    if show.dealer > 0 {
        let seen = if show.open() { show.dealer } else { 1 };
        let sees: Vec<_> = first.dealer.iter().take(seen).copied().collect();
        labels::dealer_total(ui, places, n, if show.open() { "Walrus has" } else { "Walrus shows" }, &total_words(&sees));
    }

    // Yours, the largest thing on the table.
    let playing = show.stage == At::Play && !show.side_head && show.next(table).is_none() && table.playing();
    let in_turn = current(&show, table);
    let treat = match first.stake {
        Stake::Sardine => Some(Treat::Sardine),
        Stake::Salmon => Some(Treat::Salmon),
        Stake::Shells(_) => None,
    };
    for (h, hand) in show.hands.iter().enumerate() {
        let dim = of > 1 && show.stage == At::Play && table.playing() && show.dealer >= 2 && show.hands.iter().all(|h| h.cards.len() >= 2) && in_turn != Some(h);
        let count = hand.cards.len();
        for (i, (serial, card)) in hand.cards.iter().enumerate() {
            solo.scene.card(ui.painter(), places, (id, *serial, 9usize), places.card(h, of, count, i), Some(*card), dim);
        }
        if count > 0 {
            let cards: Vec<_> = hand.cards.iter().map(|c| c.1).collect();
            let total = total_words(&cards);
            let color = labels::total_color(rules::total(&cards).0);
            if of == 1 {
                labels::my_total(ui, places, count, "You have", &total, color);
            } else {
                labels::hand_total(ui, places, h, of, &total, color, dim);
                // For a screen reader: which hand, and where it is.
                let state = if in_turn == Some(h) && table.playing() { "in play" } else { "waiting" };
                let rect = places.area(places.card(h, of, count, 0));
                tabletop::named(ui, rect, &format!("Hand {}: {total}, {state}", h + 1));
            }
        }
        let spot = Spot::Hand { hand: h as u8, of: of as u8 };
        solo.scene.pile(ui.painter(), places, Pile::Hand(hand.key), hand.bet.into(), spot, Width::hand(of), &say, false);
        if let Some(treat) = treat.filter(|_| show.stage < At::Home) {
            let d = places.len(places.width(Width::hand(of))) * 0.8;
            igloo_art::paint_food(ui.painter(), Rect::from_center_size(places.at(places.spot_at(spot)), Vec2::splat(d)), food(treat), true);
        }
    }

    // The side bets.
    for (i, side) in show.sides.iter().enumerate() {
        let (spot, width) = side_spot(&show, i);
        solo.scene.pile(ui.painter(), places, side_pile(side.spot, side.kind), side.pile.into(), spot, width, &say, false);
        if show.stage >= At::Home {
            continue;
        }
        let won = if side.settled { u64::from(side.bet) * u64::from(super::show::side_pays(table, side.spot, side.kind, show.open())) } else { 0 };
        let words = if won > 0 { format!("+{}", say(won)) } else { side.kind.name().to_owned() };
        labels::side_tag(ui, places, places.spot_at(spot), width, &words, won > 0);
    }

    // What he holds as insurance.
    let insured: u32 = show.insured.iter().sum();
    if insured > 0 && show.stage < At::Result {
        let words = format!("insurance {}", money.short(insured));
        let at = places.at(pos2(places.dealer_card(n, 0).left() - 14.0, places.dealer_y + places.dealer_w * 1.4 - 6.0));
        let style = tabletop::Type { font: kit::mono_bold(places.label(places.pick(13.0, 11.0))), spacing: 0.0, floor: tabletop::LEAST_LABEL, glow: false, caps: false };
        let r = tabletop::words(ui.painter(), at, Align2::RIGHT_CENTER, places.len(200.0), &words, &style, kit::pal::muted());
        tabletop::named(ui, r, &words);
    }

    // What is said where the headline goes.
    if show.side_head {
        if let Some((title, sentence)) = side_words(&show, table, money) {
            labels::headline(ui, places, &mut solo.scene, id * 2, &title, &sentence, Tone::Win);
        }
    } else if show.stage >= At::Result && show.stage < At::Cleared {
        let (title, sentence, tone) = result_of(table, money);
        labels::headline(ui, places, &mut solo.scene, id * 2 + 1, &title, &sentence, tone);
    }
    if !playing {
        return None;
    }
    let ready = !solo.unsaved && frame.time - solo.answered >= REST;
    if frame.time - solo.answered < REST {
        ui.ctx().request_repaint_after(Duration::from_secs_f64((REST - (frame.time - solo.answered)).max(0.0)));
    }
    let round = table.current()?;
    if round.asks {
        return question(ui, frame, solo, round, ready).map(Pressed::Reply);
    }
    let h = in_turn?;
    if ready && frame.desk.settings.get().book_shows(&frame.save.stats) {
        by_the_book(ui, frame, solo, &show, round, h);
    }
    moves(ui, frame, &show, round, h, ready).map(Pressed::Move)
}

/// The quiet line over hand `h`: the best move for its cards against his open
/// one.
fn by_the_book(ui: &egui::Ui, frame: &Frame, solo: &mut Solo, show: &Show, round: &Round, h: usize) {
    let (places, save) = (frame.places, frame.save);
    let Some(hand) = show.hands.get(h) else { return };
    let cards: Vec<_> = hand.cards.iter().map(|c| c.1).collect();
    let Some(&open) = round.dealer.first() else { return };
    let (like, says) = book_words(by_the_book_move(&cards, open, rules::can_double(save), rules::can_split(save), rules::can_surrender(save)));
    let x = places.hand_x(h, show.hands.len());
    labels::book(ui, places, &mut solo.scene, hand.key.into(), x, places.book, like, says);
}

/// "Pairs wins": the best side bet the first cards brought.
fn side_words(show: &Show, table: &banada_core::blackjack::Table, money: Money) -> Option<(String, String)> {
    let pays = |s: &super::show::SideChips| super::show::side_pays(table, s.spot, s.kind, false);
    let best = show.sides.iter().max_by_key(|s| u64::from(s.bet) * u64::from(pays(s)))?;
    let times = pays(best);
    let won = u64::from(best.bet) * u64::from(times);
    Some((format!("{} wins", best.kind.name()), format!("{}, {times} to 1: +{}", best.kind.called(times), worth(money, won))))
}

/// Insurance or even money: the question in the headline's place, the answers
/// where Hit and Stand are.
fn question(ui: &mut egui::Ui, frame: &Frame, solo: &mut Solo, round: &Round, ready: bool) -> Option<Reply> {
    let places = frame.places;
    let can_insure = rules::can_insure(frame.save);
    let q = question_words(round, frame.money, can_insure);
    // The book says no thanks to insurance and even money alike.
    let book = (ready && frame.desk.settings.get().book_shows(&frame.save.stats)).then_some(Move::Surrender);
    labels::question(ui, places, &mut solo.scene, solo.hand * 2 + u64::from(u32::MAX), q.title, &q.sentence, book);
    let rects = places.answers();
    kit::guide::mark(ui, crate::shell::tour::CARDS, places.area(rects[0]), kit::guide::Side::Above);
    rack::resting_keys(ui, places);
    let mut pressed = None;
    if rack::answer_button(ui, places, rects[0], Move::Surrender, "No thanks", q.no, ready, false) {
        pressed = Some(Reply::Decline);
    }
    if (round.even_money() || can_insure) && rack::answer_button(ui, places, rects[1], Move::Double, q.shows, &q.yes, ready, true) {
        pressed = Some(if round.even_money() { Reply::EvenMoney } else { Reply::Insure });
    }
    pressed
}

fn moves(ui: &mut egui::Ui, frame: &Frame, show: &Show, round: &Round, h: usize, ready: bool) -> Option<Turn> {
    let (places, save) = (frame.places, frame.save);
    let cards: Vec<_> = show.hands.get(h)?.cards.iter().map(|c| c.1).collect();
    let [double, split, give_up] = move_words(round.stake, frame.money);
    let stay = format!("stay on {}", total_words(&cards));
    let mut can: Vec<(Turn, Move, &str, &str)> = Vec::new();
    if rules::can_double(save) {
        can.push((Turn::Double, Move::Double, "Double", &double));
    }
    can.push((Turn::Hit, Move::Hit, "Hit", "take a card"));
    can.push((Turn::Stand, Move::Stand, "Stand", &stay));
    if rules::can_split(save) {
        can.push((Turn::Split, Move::Split, "Split", &split));
    }
    if rules::can_surrender(save) {
        can.push((Turn::Surrender, Move::Surrender, "Surrender", &give_up));
    }
    let kinds: Vec<Move> = can.iter().map(|c| c.1).collect();
    // One arrow over Hit and Stand together: either one plays the hand out.
    let rects = places.moves(&kinds);
    if ready {
        let pair = can.iter().zip(&rects).filter(|(c, _)| matches!(c.0, Turn::Hit | Turn::Stand)).map(|(_, r)| places.area(*r));
        if let Some(both) = pair.reduce(Rect::union) {
            kit::guide::mark(ui, crate::shell::tour::CARDS, both, kit::guide::Side::Above);
        }
    }
    let mut pressed = None;
    for ((turn, which, name, under), rect) in can.into_iter().zip(places.moves(&kinds)) {
        if rack::move_button(ui, places, rect, which, name, under, ready) {
            pressed = Some(turn);
        }
    }
    pressed
}
