//! Solo's table as it is now (`draw` in the drawing): the betting screen, or
//! the hands with their cards and chips, the headline and the moves. It draws
//! and says what was pressed; it changes nothing but the scene.

use crate::services::voices;
use super::super::*;
use super::show::Stage as At;
use super::{kind_at, place_at, press_at, side_pile, side_spot, words, worth, Press, Show, Solo, CHIPS, MIDDLE};
use crate::shell::games::full_table::{
    self as ft, ice, spot::At as Part,
    labels::{self, Head, Tone},
    endcard, rack, sign, spot, Cover, Draggable, Dropped, HandAt, Move, Pile, Places, Spot, Width,
};
use banada_core::blackjack::Table;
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
    /// "Ask Mr. Walrus".
    Ask,
    /// The key to Brick by Brick of somebody cleaned out.
    Bricks,
    /// A tip of this many chips, from the button or from where a chip was let
    /// go.
    Tip(u32, Option<Spot>),
}

/// What the frame is drawn from.
struct Frame<'a> {
    places: &'a Places,
    save: &'a IglooSave,
    desk: &'a Desk<'a>,
    money: Money,
    time: f64,
    /// The tour's practice hand: Stand is the one move.
    practice: bool,
}

pub(super) fn table(ui: &mut egui::Ui, places: &Places, solo: &mut Solo, desk: &Desk, aside: Option<&str>, time: f64) -> Option<Pressed> {
    let save = desk.igloo.get();
    let betting = solo.betting();
    // A playtest's "Sent" stands between the cards' place and the bet.
    if crate::shell::playtest::guest(ui.ctx()) {
        let sides = betting || solo.show.as_ref().is_some_and(|s| !s.sides.is_empty());
        let part = if sides { Part::Tab(1) } else { Part::Ring };
        let shape = egui::Rect::from_points(&spot::shape_of(places, ft::Place::Middle, part));
        crate::shell::playtest::clear_spot(ui.ctx(), pos2(shape.center().x, shape.top() - 3.0));
    }
    if betting && !solo.dealing() {
        solo.mind_the_bets(save);
    }
    let money = Money { unit: solo.unit(save), play: false };
    let frame = Frame { places, save, desk, money, time, practice: solo.practice };
    ice::wall(ui.painter(), places);
    solo.scene.walrus(ui.painter(), places);
    ice::table(ui.painter(), places);
    // The stack stands up the whole left side until a hand or a bet comes there.
    solo.scene.roomy = {
        let left = &solo.bets.on[0];
        let empty = left.main == 0 && left.sides.iter().all(|&n| n == 0);
        solo.show.as_ref().map_or(empty, |s| {
            // A split row from another place can reach over there too.
            let at: Vec<_> = (0..s.hands.len()).map(|h| s.at(h)).collect();
            // (A bet put there for the next round counts while the last one is
            // still being cleared away.)
            let waits = betting && !solo.dealing() || s.stage >= At::Cleared;
            s.hands.iter().all(|h| h.spot != 0) && (empty || !waits) && places.leaves_the_column(&at)
        })
    };
    solo.scene.row = solo.show.as_ref().filter(|s| s.stage < At::Cleared).and_then(|s| {
        let at: Vec<_> = (0..s.hands.len()).map(|h| s.at(h)).collect();
        places.row_by_the_column(&at)
    });
    full_table::felt_toys(ui, places, &mut solo.scene, false);
    solo.scene.box_look = solo.swap.look(&save.table, betting, time);
    solo.scene.shoe(ui.painter(), places);
    // What has left the shoe and isn't in front of anyone. A new box, and the
    // pile starts again.
    let on = solo.show.as_ref().filter(|s| !betting && s.stage < At::Home).map_or(0, |s| s.dealer + s.hands.iter().map(|h| h.cards.len()).sum::<usize>());
    let fresh = solo.scene.box_look.swap.is_some() || save.table.due() && solo.scene.box_look.fill >= 1.0;
    solo.scene.discards(ui.painter(), places, if fresh { 0 } else { save.table.dealt().saturating_sub(on) });
    solo.scene.dusk(ui.painter(), places);
    let owns = u64::from(rules::chips_in(solo.purse(save).shells, solo.unit(save)));
    full_table::play_stack(ui, places, &mut solo.scene, owns, false);
    // The printed rules fold away while a headline is up, or a hand needs
    // their room.
    let show = solo.show.as_ref().filter(|_| !betting);
    let head = show.is_some_and(|s| solo.side_up(s, time) || s.stage >= At::Result && s.stage < At::Cleared) && !solo.numbered && !solo.scene.number_up() && !solo.owned_up;
    let dealt: Vec<Rect> = show.map_or_else(Vec::new, |s| {
        let dealt = (0..s.hands.len()).filter(|&h| !s.hands[h].cards.is_empty());
        dealt.flat_map(|h| {
            let fan = places.hand_fan(s.at(h), s.hands[h].cards.len());
            let cards: Vec<_> = s.hands[h].cards.iter().map(|c| c.1).collect();
            [fan.rect_all(), labels::badge_room(places, &fan, &cards)]
        }).collect()
    });
    if let Some(stands) = places.board_clear(&dealt).filter(|_| !head) {
        ice::board_in(ui, places, stands, 1.0);
    }
    let down = solo.bets.mains() > 0 || solo.dealing() || solo.practice;
    // (A playtest's guest is given their shells again instead.)
    solo.cleaned = ft::cleaned::look(ui.ctx(), betting, save.total(), MIN_BET, down).filter(|_| !crate::shell::playtest::guest(ui.ctx()));
    let says = solo.scene.poked().map_or_else(|| ft::insure::said(ui.ctx(), walrus_says(&frame, solo, aside)), str::to_owned);
    // The penguin walks where he speaks.
    if !says.is_empty() && solo.scene.box_look.swap.is_none() {
        labels::bubble(ui, places, &mut solo.scene, &says);
    }
    me(ui, &frame, solo);
    rack::watch_space(ui);
    let pressed = if betting { bet_screen(ui, &frame, solo) } else { hands(ui, &frame, solo) };
    // The tip: between hands.
    let mut tipped = None;
    if !solo.practice && ((betting && !solo.dealing()) || solo.resulting() && !solo.scene.number_up()) {
        let chips = CHIPS[if solo.bets.up { solo.bets.picked } else { 0 }];
        if rack::tip_button(ui, places, &money.short(chips)).clicked() {
            tipped = Some(Pressed::Tip(chips, None));
        }
    }
    tipped.or(pressed)
}

/// What Mr. Walrus says just now; nothing when you lost.
fn walrus_says(frame: &Frame, solo: &Solo, aside: Option<&str>) -> String {
    // While his card turns slowly the room is quiet.
    if !solo.betting() && solo.show.as_ref().is_some_and(|s| s.slow && s.stage >= At::Walrus && s.stage < At::Result) {
        return String::new();
    }
    if let Some((words, until)) = solo.thanks {
        if frame.time < until {
            return words.to_owned();
        }
    }
    if solo.helped {
        return format!("Topped up to {WALRUS_TO}, on the house. Everybody has nights like that.");
    }
    if let Some(aside) = aside {
        return aside.to_owned();
    }
    let table = &frame.save.table;
    let Some(show) = solo.show.as_ref().filter(|_| !solo.betting()) else {
        if let Some(cleaned) = solo.cleaned {
            let earns = !crate::games::bricks::base_rate(frame.save).is_zero();
            return ft::cleaned::line(cleaned, walrus_would_help(frame.save), earns).to_owned();
        }
        return if table.untouched() { "Evening. How much are you in for?".into() } else { "Mind the cold ones.".into() };
    };
    if show.stage >= At::Result {
        return if show.told && words::net_of(table, frame.save.table_unit) > 0 { "Well played. That’s yours.".into() } else { String::new() };
    }
    let dealing = show.side_head || show.dealer < 2 || show.hands.iter().any(|h| h.cards.len() < 2);
    if show.stage > At::Play || dealing {
        return "Let me see...".into();
    }
    if table.current().is_some_and(|r| r.asks) {
        // Asked for his view, he gives it.
        return solo.asked.unwrap_or("An ace. Care to insure?").to_owned();
    }
    if let Some(asked) = solo.asked {
        return asked.to_owned();
    }
    let Some(hand) = current(show, table).and_then(|h| show.hands.get(h)) else { return "Let me see...".into() };
    if show.hands.len() == 1 && hand.cards.len() == 2 && table.round.as_ref().is_some_and(|r| r.insured > 0) && !table.over() {
        return "No blackjack. Play on.".into();
    }
    let cards: Vec<_> = hand.cards.iter().map(|c| c.1).collect();
    match rules::total(&cards).0 {
        0..=11 => "One more can’t hurt you.",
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

/// Your buddy, at your side of the table. They are pleased when you are up,
/// and a loss is quiet.
fn me(ui: &egui::Ui, frame: &Frame, solo: &mut Solo) {
    let places = frame.places;
    let show = solo.show.as_ref().filter(|_| !solo.betting());
    let (foot, size) = places.me(false);
    let d = frame.desk.dressed();
    let size = places.len(size) * (0.5 + 0.5 * d.relative_size().min(1.0));
    let mut foot = places.at(foot);
    let mut pose = kit::sprite::Pose::default();
    let table = &frame.save.table;
    let result = solo.resulting() && show.is_some_and(|s| s.told);
    let net = if result { words::net_of(table, frame.save.table_unit) } else { 0 };
    let cheers = net > 0 || show.is_some_and(|s| s.side_head) && !solo.scene.counting();
    // What Mr. Walrus may make a noise about.
    let hands: Vec<_> = table.rounds().flat_map(|r| &r.hands).collect();
    let bust = result && net < 0 && hands.iter().all(|h| h.outcome == Some(Outcome::Bust));
    // Much: a doubled hand, two hands, or a quarter of their shells.
    let gain = if result { table.gain() } else { Gain::default() };
    let came = gain.at(frame.money.unit).1;
    let quarter = came != 0 && came.times(4) >= frame.save.total();
    let big = result && (hands.len() > 1 || hands.iter().any(|h| h.doubled) || quarter);
    let blackjack = net > 0 && hands.iter().any(|h| matches!(h.outcome, Some(Outcome::Blackjack | Outcome::EvenMoney)));
    if !solo.practice {
        voices::round(result, (net != 0).then_some(net > 0), voices::Ended { blackjack, bust, big }, frame.time);
    }
    let turn = show.filter(|s| !result && s.stage == At::Play).and_then(|s| {
        let h = current(s, table)?;
        let cards: Vec<_> = s.hands.get(h)?.cards.iter().map(|c| c.1).collect();
        Some((h, cards.len(), rules::total(&cards).0))
    });
    voices::hand(turn.filter(|_| !solo.practice), frame.time);
    if turn.is_some() && voices::HAVE {
        ui.ctx().request_repaint_after(Duration::from_secs(5));
    }
    let nervous = turn.is_some_and(|t| (12..=16).contains(&t.2));
    // Its own answer to how the round went, once the result is told.
    if result && frame.desk.moves {
        let ended = if blackjack || net > 0 && big { Some(full_table::emotes::Ended::Big) } else if net > 0 { Some(full_table::emotes::Ended::Won) } else if net < 0 { Some(full_table::emotes::Ended::Lost) } else { None };
        if let Some(ended) = ended {
            solo.emotes.react(&d, ended, solo.hand, frame.time);
        }
    }
    let stands = buddy::standing(&d, foot, size);
    // What it does when asked: the wheel opens with a right click on it.
    let square = Rect::from_min_size(pos2(stands.x - size / 2.0, stands.y - size), Vec2::splat(size));
    pose.emote = solo.emotes.hear(ui, square, &d, frame.desk.moves, frame.time);
    if frame.desk.moves && kit::smooth::watched(ui.ctx()) {
        // It breathes, blinks and looks about; while you decide, and in its
        // quiet spells, that is all.
        pose.play = Some((kit::sprite::Play::Idle, frame.time));
        pose.calm = turn.is_some() || !full_table::emotes::lively(d.buddy.temper, frame.time);
        kit::smooth::next(ui.ctx());
    }
    if frame.desk.moves && pose.emote.is_none() {
        let since = solo.result_at.map_or(3.0, |at| (frame.time - at) as f32);
        if cheers && since < 3.0 && !solo.emotes.moving() {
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
    }
    if let Some((up, since)) = solo.scene.hop() {
        foot.y -= places.len(up);
        if since > 0.0 || pose.play.is_none() {
            pose.play = Some((kit::sprite::Play::Happy, since));
        }
    }
    let mut stands = buddy::standing(&d, foot, size);
    // A click opens your card, and it can be picked up.
    let (by, lifted) = crate::shell::buddy::lineup::your_buddy(ui, Rect::from_min_size(pos2(stands.x - size / 2.0, stands.y - size), Vec2::splat(size)), frame.desk.moves);
    banada_ui::buddy3d::paint_contact(ui.painter(), pos2(foot.x + by.x, foot.y), size, -by.y);
    stands += by;
    (pose.lifted, pose.up) = (lifted, (-by.y).max(0.0));
    art::paint_buddy(&crate::shell::buddy::lineup::carried_over(ui, (by, lifted)), &d, stands, size, pose);
    solo.emotes.wheel(ui, &d, frame.time);
}

/// A sentence in the strip under the title.
fn hint(ui: &egui::Ui, places: &Places, words: &str) {
    let size = places.font(places.pick(15.0, 12.5));
    let style = tabletop::Type { font: text(size), spacing: 0.0, floor: tabletop::LEAST_WORDS, glow: false, caps: false };
    let at = places.at(pos2(places.cx, places.title + places.pick(38.0, 27.0)));
    let r = tabletop::words(ui.painter(), at, Align2::CENTER_CENTER, places.len(560.0), words, &style, kit::pal::muted());
    tabletop::named(ui, r, words);
}

/// How many of your smallest chips `chips` come to: what colours the sign.
fn riding(chips: u64) -> f32 {
    chips as f32 / CHIPS[0] as f32
}

/// The total as the sign writes it: to the shell while that stays short
/// ("277.5M"), else as the chips say it ("979B").
fn written(money: Money, chips: u32) -> String {
    let whole = money.whole(chips);
    if whole.chars().count() > 7 { money.short(chips) } else { whole }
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
    let third = super::third_of(&save.table);
    solo.third = third;
    let gift = walrus_would_help(save).then(|| Shells::from(WALRUS_TO).saturating_sub(save.total()).short());
    let empty = save.total() == 0;
    let mut pressed = None;

    labels::title(ui, places, "Place your bet");
    // What is riding, all hands and side bets together, in neon under it.
    let total = bets.total();
    sign::total(ui, places, frame.desk.moves, &written(money, total), riding(total.into()));
    solo.log(ui, places);
    solo.review.button(ui, places);
    if save.table.untouched() {
        hint(ui, places, FIRST_HAND);
    } else if gift.is_some() && bets.mains() == 0 {
        hint(ui, places, GIFT);
    } else if bets.mains() > 0 {
        // Short of a full bet on another hand: say what there is for it.
        let left = purse.saturating_sub(bets.total());
        if left < MAX_BET {
            hint(ui, places, &match left {
                0 => "Nothing left for another hand".to_owned(),
                n => format!("{} left for your other hands", money.named(n)),
            });
        }
    }

    let faces = CHIPS.map(|v| (short(v), format!("{} chip", short(v))));
    let chips: [rack::RackChip; CHIPS.len()] = std::array::from_fn(|i| rack::RackChip { label: &faces[i].0, name: &faces[i].1, near: rack::near(purse.saturating_sub(bets.total()).into(), CHIPS[i]) });
    solo.scene.timed = solo.cleaned.is_some() && !crate::games::bricks::base_rate(save).is_zero();
    match rack::rack(ui, places, &mut solo.scene, &chips, bets.lit(), open) {
        Some(rack::Racked::Pick(i)) => pressed = Some(Press::Chip(i)),
        Some(rack::Racked::Again(_)) => pressed = Some(Press::Ring(bets.cursor)),
        Some(rack::Racked::Side(chip, side)) => pressed = Some(Press::Quick(bets.cursor, side, chip)),
        None => {}
    }
    if solo.cleaned.is_some() {
        ft::cleaned::times(ui, places, &CHIPS, save.total(), crate::games::bricks::base_rate(save));
        if open && ft::cleaned::key(ui, places) {
            return Some(Pressed::Bricks);
        }
    }
    // The arrows move the glow from hand to hand.
    let arrow = [(egui::Key::ArrowLeft, false), (egui::Key::ArrowRight, true)].into_iter().find(|a| open && rack::typed(ui, a.0));
    // The tour: a chip, then the ring it goes in, then Deal. Never the picked
    // chip: the next click is the ring.
    if bets.mains() == 0 && !empty {
        if bets.up {
            let c = places.at(places.ring(ft::Place::ALL[bets.cursor.min(2)]));
            let r = places.len(places.r);
            // No frame: it would cross the side bets' names beside the ring.
            let ring = Rect::from_center_size(c, vec2(r * 2.0, r * 1.74));
            let fan = Rect::from_center_size(c, vec2(r * 4.8, r * 1.74));
            kit::guide::arrow_past(ui, crate::shell::tour::CARDS, ring, fan, kit::guide::Side::Left);
        } else {
            let chip = rack::chip_with_number(ui, places, bets.picked);
            kit::guide::mark(ui, crate::shell::tour::CARDS, chip, kit::guide::Side::Above);
        }
    }
    let max_name = format!("The most: {}", short(bets.most(purse)));
    let free = purse.saturating_sub(bets.total());
    let on_it = bets.on[bets.target()].main;
    let why_double = match () {
        _ if on_it == 0 => "",
        _ if on_it * 2 > MAX_BET => "at the top",
        _ if on_it > free => "too few",
        _ => "",
    };
    let why_max = match () {
        _ if free < MIN_BET => "too few",
        _ if bets.can_max(purse) => "",
        _ => "at the top",
    };
    let look = rack::RackButtons {
        enabled: [bets.can_undo(), bets.can_clear(), bets.can_double(purse), bets.can_max(purse)].map(|on| on && open),
        double_name: "Double your bet",
        max_name: &max_name,
        whys: [why_double, why_max],
    };
    if let Some(i) = rack::rack_buttons(ui, places, &look) {
        pressed = Some([Press::Undo, Press::Clear, Press::Double, Press::Max][i]);
    }

    for at in [MIDDLE, 0, 2] {
        let place = place_at(at);
        let on = bets.on[at];
        let hand = ["left hand", "middle hand", "right hand"][at];
        if at != MIDDLE && on.main == 0 {
            let closed = (bets.mains() > 0 && free == 0).then_some("no shells");
            if spot::add_hand(ui, places, &solo.scene, place, &format!("Add a hand: {hand}"), open, closed) {
                pressed = Some(Press::Ring(at));
            }
            continue;
        }
        let says: [String; 3] = std::array::from_fn(|i| {
            let kind = SideKind::slots(third)[i];
            let amount = if on.sides[i] > 0 { short(on.sides[i]) } else { "off".to_owned() };
            let extra = if at == MIDDLE { String::new() } else { format!(", {hand}") };
            format!("{} side bet{extra}, {amount}. {}", kind.name(), super::super::side_rule(kind))
        });
        let tabs: [spot::TabLook; 3] = std::array::from_fn(|i| {
            let kind = SideKind::slots(third)[i];
            spot::TabLook { kind, name: kind.name(), says: &says[i], chips: on.sides[i], won: None }
        });
        let name = match () {
            _ if at != MIDDLE => format!("Your bet, {hand} {}", short(on.main)),
            _ if on.main > 0 => format!("Your bet {}", short(on.main)),
            _ => "Your bet".to_owned(),
        };
        let look = spot::PlaceLook { name: &name, empty: on.main == 0, tabs: Some(tabs), enabled: open };
        match spot::place(ui, places, &mut solo.scene, place, &look) {
            Some(spot::At::Ring) => pressed = Some(Press::Ring(at)),
            Some(spot::At::Tab(i)) => pressed = Some(Press::Tab(at, usize::from(i))),
            None => {}
        }
    }

    // Dragging: a chip from the rack to a spot, or a bet off the table.
    let (mut lies, mut spots) = (Vec::new(), Vec::new());
    for at in [MIDDLE, 0, 2] {
        let (place, on) = (place_at(at), bets.on[at]);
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
            (tried.picked, tried.up) = (chip, true);
            tried.press(press_at(place, part), purse).is_none()
        };
        spots.iter().copied().filter(takes).collect()
    };
    let labels: Vec<&str> = faces.iter().map(|f| f.0.as_str()).collect();
    let look = Draggable { open, labels: &labels, bets: &lies, takes: &takes, spots: &spots, tips: true };
    let dropped = solo.scene.drag(ui, places, &look);
    if solo.scene.clicked_away(ui, places, CHIPS.len(), &spots) {
        solo.bets.up = false;
    }
    if let Some(Dropped::Tip { chip, from }) = dropped {
        return Some(Pressed::Tip(CHIPS[chip.min(CHIPS.len() - 1)], Some(from)));
    }

    // The chips lying there.
    let say = |n: u64| worth(money, n);
    for (at, &on) in bets.on.iter().enumerate() {
        let place = place_at(at);
        solo.scene.pile(ui.painter(), places, Pile::Bet(place), on.main.into(), Spot::Bet(place), Width::BET, &say, false);
        for (i, kind) in SideKind::slots(third).into_iter().enumerate() {
            let pile = side_pile(at, kind);
            solo.scene.pile(ui.painter(), places, pile, on.sides[i].into(), Spot::Tab(place, kind_at(kind)), Width::SIDE, &say, false);
        }
    }
    // The hand the keys feed, and the side bet whose key is held.
    let held = open.then(|| rack::held_side(ui)).flatten();
    if open && (bets.cursor != MIDDLE || bets.outer() || held.is_some()) {
        let place = place_at(bets.cursor);
        let at = held.map_or(spot::At::Ring, |side| spot::At::Tab(side as u8));
        spot::glow(ui.painter(), places, &spot::shape_of(places, place, at), 1.0);
    }
    if let Some((_, right)) = arrow {
        solo.bets.step(right);
        ui.ctx().request_repaint();
    }
    let read = solo.read(save);
    solo.scene.burn(ui, places, &read);
    for at in (0..3).filter(|&at| at == MIDDLE || bets.on[at].main > 0) {
        // Bets and your stack burn up to the names round them.
        for (i, &side) in bets.on[at].sides.iter().enumerate() {
            spot::name_over(ui.painter(), places, &solo.scene, places.ring(place_at(at)), i, SideKind::slots(third)[i].name(), side > 0);
        }
    }

    // The one button. What it would deal is in the sign.
    let cant = match () {
        _ if bets.mains() == 0 && empty => Some("your purse is empty".to_owned()),
        _ if bets.mains() == 0 => Some(String::new()),
        _ if bets.places().is_err() => Some(format!("bet {} or more", money.named(MIN_BET))),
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
        Some(gift) if bets.mains() == 0 => {
            if rack::coral(ui, places, &format!("Take {gift} shells"), "on the house", open) {
                return Some(Pressed::Gift);
            }
        }
        _ => {
            let again = (total == 0).then(|| bets.again(&Solo::last_round(&save.table), save.table_unit)).flatten();
            if let Some(again) = again {
                let need: u32 = again.iter().map(super::PlaceBet::total).sum();
                let enough = need <= purse;
                let under = if enough { "" } else { "not enough shells" };
                if open && !rested && rack::repeat_typed(ui) {
                    solo.bets.again = true;
                }
                // Asked for already: it comes back as soon as the table is clear.
                let queued = std::mem::take(&mut solo.bets.again) && open && enough;
                if rack::go(ui, places, "Repeat", under, solo.bets.up, open && rested && enough) || queued {
                    return Some(Pressed::Bet(Press::Repeat(again)));
                }
                return dropped.map(Pressed::Drop).or(pressed.map(Pressed::Bet));
            }
            solo.bets.again = false;
            if open && rested && cant.is_none() && solo.scene.box_look.swap.is_none() {
                kit::guide::mark(ui, crate::shell::tour::CARDS, rack::with_letters(ui, places, places.coral(), true), kit::guide::Side::Right);
            }
            if let Some((t, _)) = solo.scene.box_look.swap {
                // The chips can go down meanwhile; only the cards wait.
                rack::coral(ui, places, "Reshuffling", "", false);
                ft::shoe::progress(ui, places, places.area(places.coral()), t);
            } else {
                // Space never deals a bet that can't be seen in its ring: a
                // press while the chips still fly only lands them.
                if solo.scene.flights.betting(solo.scene.now()) && rack::space_typed(ui) {
                    solo.scene.compress(0.08);
                }
                if rack::go(ui, places, "Deal", &under, bets.up, open && rested && cant.is_none()) {
                    return Some(Pressed::Deal);
                }
            }
        }
    }
    dropped.map(Pressed::Drop).or(pressed.map(Pressed::Bet))
}

/// The tag under a hand that has ended.
fn tag_of(outcome: Outcome) -> (&'static str, Tone) {
    match outcome {
        Outcome::Win => ("Win", Tone::Win),
        Outcome::Blackjack => ("Blackjack", Tone::Win),
        Outcome::EvenMoney => ("Even money", Tone::Win),
        Outcome::Push => ("Push", Tone::Even),
        Outcome::Lose => ("Lose", Tone::Lose),
        Outcome::Bust => ("Bust", Tone::Lose),
        Outcome::Surrender => ("Surrendered", Tone::Lose),
    }
}

/// The side arcs that have bets, at every place.
fn side_arcs(ui: &egui::Ui, places: &Places, show: &Show, table: &Table, money: Money, scene: &mut full_table::Scene) {
    // Nothing is told of a win while it is counted up.
    let counting = show.side_head && scene.counting();
    let waits = |kind: SideKind| counting || kind == SideKind::Bust && show.stage >= At::Result && !show.told;
    for spot in 0..3 {
        let here: Vec<_> = show.sides.iter().filter(|s| s.spot == spot).collect();
        let first = show.hands_at(spot).start;
        let Some(of) = here.first().filter(|_| show.hands.get(first).is_some()) else { continue };
        let third = here.iter().find(|s| s.kind.slot() == 2).map_or_else(super::super::third_now, |s| s.kind);
        let slots = SideKind::slots(if of.kind.slot() == 2 { of.kind } else { third });
        let shown: [(u32, Option<String>, String); 3] = std::array::from_fn(|i| {
            let Some(side) = here.iter().find(|s| s.kind.slot() == i) else { return (0, None, String::new()) };
            let pays = if side.settled && !waits(side.kind) { super::show::side_pays(table, side.spot, side.kind, show.all_seen(table)) } else { 0 };
            let paid = worth(money, u64::from(side.bet) * u64::from(pays));
            let won = (pays > 0 && show.stage < At::Home).then(|| if show.stage >= At::Paid { format!("+{paid}") } else { format!("{pays} to 1") });
            let says = match &won {
                Some(won) => format!("{} side bet, {won}", side.kind.name()),
                None => format!("{} side bet, {}", side.kind.name(), worth(money, side.bet.into())),
            };
            (side.pile, won, says)
        });
        let tabs: [spot::TabLook; 3] = std::array::from_fn(|i| spot::TabLook { kind: slots[i], name: slots[i].name(), says: &shown[i].2, chips: shown[i].0, won: shown[i].1.as_deref() });
        spot::still_tabs(ui, places, show.at(first), &tabs);
        spot::keep_won(scene, places, show.at(first), &tabs);
    }
}

/// A hand is on the table.
fn hands(ui: &mut egui::Ui, frame: &Frame, solo: &mut Solo) -> Option<Pressed> {
    let Frame { places, save, money, time, .. } = *frame;
    let show = solo.show.clone()?;
    let table = &save.table;
    let first = table.round.as_ref()?;
    let say = |n: u64| worth(money, n);
    let of = show.hands.len();
    let id = solo.hand;
    let playing = show.stage == At::Play && !show.side_head && show.next(table).is_none() && table.playing();
    let in_turn = current(&show, table);

    // The rings and the side bets' arcs, under everything that lies on them.
    for (h, _) in show.hands.iter().enumerate() {
        let at = show.at(h);
        let turn = playing && in_turn == Some(h) && !first.asks;
        let name = format!("{} bet circle {}", ["Left", "Middle", "Right"][at.place as usize], say(show.hands[h].bet.into()));
        spot::hand_ring(ui, places, at, turn, &name);
    }
    side_arcs(ui, places, &show, table, money, &mut solo.scene);

    // The chips, and the fire on them, before the cards: no flame covers one.
    for (h, hand) in show.hands.iter().enumerate() {
        // A paid pile of an odd bet says the half chip too.
        let exact = show.of(table, h).and_then(|(r, i)| super::show::exact_pile(r, i, hand.bet, money.unit)).filter(|_| !money.play);
        let said = |n: u64| exact.map_or_else(|| say(n), |x| x.short());
        solo.scene.pile(ui.painter(), places, Pile::Hand(hand.key), hand.bet.into(), Spot::Hand(show.at(h)), Width::BET, &said, false);
    }
    for (i, side) in show.sides.iter().enumerate() {
        let (spot, width) = side_spot(&show, i);
        solo.scene.pile(ui.painter(), places, side_pile(side.spot, side.kind), side.pile.into(), spot, width, &say, false);
    }
    let read = solo.read(save);
    solo.scene.burn(ui, places, &read);
    for side in show.sides.iter().filter(|s| s.kind.slot() == 1 && s.pile > 0 && !s.settled) {
        let c = places.hand_ring(show.at(show.hands_at(side.spot).start));
        spot::name_over(ui.painter(), places, &solo.scene, c, 1, side.kind.name(), true);
    }

    // Once the chips leave for home, the cards are on their way to the pile.
    let swept = show.stage >= At::Home && !solo.practice;
    // The total powers down into a small line while the hand is played; what
    // the hand says when it ends takes its place.
    if show.stage < At::Result && !show.side_head && !first.asks {
        let cards = places.dealer_fan(show.dealer.max(2)).rect_all();
        sign::dealt(ui, places, pos2(cards.left() - places.pick(16.0, 10.0), cards.center().y), frame.desk.moves, &written(money, show.taken as u32), riding(show.taken));
    }

    // Mr. Walrus's cards.
    let n = show.dealer.max(2);
    let fan = places.dealer_fan(n);
    let lift = solo.peek_since.filter(|_| !show.open()).map_or(0.0, |(since, long)| crate::shell::games::full_table::lifted(time - since, long));
    let mut here = Vec::new();
    for (i, &card) in first.dealer.iter().enumerate().take(if swept { 0 } else { show.dealer }) {
        let face = show.face_up(i).then_some(card);
        if i == 1 && lift > 0.0 {
            solo.scene.peeked(ui.painter(), places, (id, 0u32, i), places.dealer_card(n, i), lift);
            ui.ctx().request_repaint();
        } else if solo.scene.card_covered(ui.painter(), places, (id, 0u32, i), places.dealer_card(n, i), face, false, Cover::of(&fan, i)) && face.is_some() {
            here.push(card);
        }
    }
    if show.dealer > 0 && !swept {
        let live = !show.open() || rules::total(&here).0 < 17 && show.stage < At::Result;
        labels::total_badge(ui, places, &fan, &here, live, false, if show.open() { "Walrus has" } else { "Walrus shows" });
    }

    // Yours, the largest thing on the table.
    let treat = match first.stake {
        Stake::Sardine => Some(Treat::Sardine),
        Stake::Salmon => Some(Treat::Salmon),
        Stake::Shells(_) => None,
    };
    let dealt = show.dealer >= 2 && show.hands.iter().all(|h| h.cards.len() >= 2);
    // The hands' own tags are up while a win is still being counted, as on the
    // approved page.
    let tagged = show.stage >= At::Result && show.stage < At::Cleared;
    let labelled = tagged && !swept;
    let resulted = show.told && tagged;
    for (h, hand) in show.hands.iter().enumerate() {
        let at = show.at(h);
        let dim = of > 1 && show.stage == At::Play && table.playing() && dealt && in_turn != Some(h);
        let count = hand.cards.len();
        let fan = places.hand_fan(at, count);
        let mut here = Vec::new();
        for (i, (serial, card)) in hand.cards.iter().enumerate().filter(|_| !swept) {
            if solo.scene.hand_card(ui.painter(), places, Spot::Hand(at), i, (id, *serial, 9usize), places.card(at, count, i), Some(*card), dim, Cover::of(&fan, i)) {
                here.push(*card);
            }
        }
        let ends = show.of(table, h).and_then(|(r, i)| r.hands.get(i));
        if count > 0 && !swept {
            let live = show.stage == At::Play && ends.is_some_and(|h| !h.done);
            let name = if of == 1 { "You have".to_owned() } else { format!("Hand {}", h + 1) };
            labels::total_badge(ui, places, &solo.scene.leaning(Spot::Hand(at), &fan), &here, live, dim, &name);
        }
        if let Some(treat) = treat.filter(|_| show.stage < At::Home) {
            let d = places.len(places.width(Width::BET)) * 0.8;
            igloo_art::paint_food(ui.painter(), Rect::from_center_size(places.at(places.hand_ring(at)), Vec2::splat(d)), food(treat), true);
        }
        // What it came to, and what he holds as insurance on it.
        let x = places.hand_x(at);
        let low = places.mine_y - places.lift(at.place) + places.mine_w * 1.4;
        if let Some(outcome) = ends.and_then(|h| h.outcome).filter(|_| labelled) {
            let (words, tone) = tag_of(outcome);
            // One hand that did not win needs no tag: the few words say it.
            if of > 1 || tone == Tone::Win {
                labels::tag(ui, places, pos2(x, low), words, tone);
            }
        }
        let held = show.insured[hand.spot];
        if held > 0 && at.h == 0 && (!show.peeked || rules::natural(&first.dealer)) && !swept {
            labels::tag(ui, places, pos2(x, low - places.pick(13.0, 10.0)), &format!("insured {}", money.change(Gain { shells: held.into(), halves: super::show::round_at(table, hand.spot).map_or(0, |r| r.insurance_halves().into()), ..Gain::default() })), Tone::Even);
        }
    }

    // What is said of the money.
    // A small win counts up in the headline itself; a bigger one has its number.
    let reads = solo.scene.count_reads();
    let small = reads.filter(|r| r.1 == 0).map(|r| r.0);
    let big = reads.is_some_and(|r| r.1 > 0);
    // The side wins' plates lie beside their spots until the card takes them.
    let mut plates = Vec::new();
    if !swept && !(show.side_head && solo.scene.counting()) && (solo.sides_shown > 0 || show.stage >= At::Result) {
        plates = side_plates(&show, table, money);
        for (at, slot, _) in &plates {
            spot::won_glow(ui.painter(), places, *at, *slot);
        }
    }
    let counted = solo.numbered && show.told && tagged && show.stage < At::Home;
    let ended = !solo.numbered && (resulted || show.stage == At::Paid && small.is_some());
    let mut side_to = None;
    let mut way = 0.0;
    if solo.owned_up {
        // The practice hand's loss was taken back.
    } else if solo.side_up(&show, time) {
        if time < solo.side_stays {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(solo.side_stays - time));
        }
        if let Some(mut head) = side_head(&show, table, money, small).filter(|_| !big) {
            head.beside_keys = true;
            labels::headline(ui, places, &mut solo.scene, id * 2, places.headline(), &head, true);
        }
    } else if counted || ended {
        // Counted from the left, as the hands are called.
        let mut rounds: Vec<(usize, &Round)> = table.rounds().enumerate().map(|(i, r)| (table.spot(i), r)).collect();
        rounds.sort_by_key(|r| r.0);
        let rounds: Vec<Round> = rounds.into_iter().map(|r| r.1.clone()).collect();
        let parts = parts_of(&rounds, money);
        let mut head = words::head_of(table, money);
        if let Some(n) = small {
            let won = table.gain();
            let said = if won.halves != 0 && n == super::show::whole_chips(won) { money.change(won) } else { worth(money, n) };
            head.title = format!("You win {said}");
        }
        let mut head = endcard::carded(head, table.gain().shells != 0 || table.gain().halves != 0);
        let at = if counted {
            head = Head::default();
            places.end_parts()
        } else {
            places.end_card()
        };
        // (Under the number, one part alone would only say it twice.)
        if !counted || parts.len() > 1 {
            way = endcard::flight(ui, id, solo.scene.moves());
            let neon = hands_natural(table) && head.tone == Some(Tone::Win);
            let shown = endcard::Card { head: &head, parts: &parts, neon, flight: way };
            side_to = endcard::card(ui, places, &mut solo.scene, id * 2 + 1, at, &shown).1;
        }
    }
    // A plate stands at its place, or is on its way into the card.
    for (n, (at, slot, lines)) in plates.iter().enumerate() {
        let fly = side_to.map(|to| (to, way));
        if side_to.is_some() && way >= 1.0 {
            continue;
        }
        let (corner, along) = endcard::plate_place(places, *at, *slot, of);
        endcard::plate(ui, places, &mut solo.scene, id * 8 + n as u64, &endcard::Plate { at: corner, along, lines, shell: true }, fly);
    }
    // His recent results stand where "Ask" does while nothing is to be chosen.
    let choosing = playing && !solo.unsaved;
    if !choosing {
        solo.log(ui, places);
    }
    if !playing {
        return None;
    }
    let ready = !solo.unsaved && time - solo.answered >= REST;
    if time - solo.answered < REST {
        ui.ctx().request_repaint_after(Duration::from_secs_f64((REST - (time - solo.answered)).max(0.0)));
    }
    let round = table.current()?;
    // While he asks, E is the answer to him and not "Ask Mr. Walrus".
    let asked = choosing && rack::ask_button(ui, places, !round.asks);
    let pressed = if round.asks {
        question(ui, frame, round, ready).map(Pressed::Reply)
    } else {
        moves(ui, frame, round, ready, solo.scene.moves()).map(Pressed::Move)
    };
    pressed.or(asked.then_some(Pressed::Ask))
}

/// "Pairs +200": the side bet the first cards brought, or all of them
/// together, and what they won or what of it is counted so far.
fn side_head(show: &Show, table: &Table, money: Money, counted: Option<u64>) -> Option<Head> {
    let pays = |s: &super::show::SideChips| super::show::side_pays(table, s.spot, s.kind, false);
    let won: Vec<_> = show.sides.iter().filter(|s| pays(s) > 0).collect();
    let name = match &won[..] {
        [] => return None,
        [one, rest @ ..] if rest.iter().all(|s| s.kind == one.kind) => one.kind.name(),
        _ => "Side bets",
    };
    let all: u64 = won.iter().map(|s| u64::from(s.bet) * u64::from(pays(s))).sum();
    Some(Head { shell: true, ..Head::new(format!("{name} +{}", worth(money, counted.unwrap_or(all))), "", Tone::Win) })
}

/// A side win's plate: the hand it lies by, the spot, and a line for each win
/// there ("Any other pair", "+200").
type SidePlate = (HandAt, usize, Vec<(String, String)>);

/// The plate of each hand's place with a side bet that has won.
fn side_plates(show: &Show, table: &Table, money: Money) -> Vec<SidePlate> {
    let mut plates = Vec::new();
    for spot in 0..3 {
        let first = show.hands_at(spot).start;
        if show.hands.get(first).is_none() {
            continue;
        }
        let mut slot = None;
        let mut lines = Vec::new();
        for side in show.sides.iter().filter(|s| s.spot == spot && s.settled) {
            let waits = side.kind == SideKind::Bust && show.stage >= At::Result && !show.told;
            let pays = super::show::side_pays(table, side.spot, side.kind, show.all_seen(table));
            if pays == 0 || waits {
                continue;
            }
            slot.get_or_insert(side.kind.slot());
            lines.push((side.kind.called(pays).to_owned(), format!("+{}", worth(money, u64::from(side.bet) * u64::from(pays)))));
        }
        if let Some(slot) = slot {
            plates.push((show.at(first), slot, lines));
        }
    }
    plates
}

/// Did a hand of this round come in as a blackjack?
fn hands_natural(table: &Table) -> bool {
    table.rounds().flat_map(|r| &r.hands).any(|h| h.outcome == Some(Outcome::Blackjack))
}

/// Insurance or even money: the two answers, where the upper keys are. He
/// asks in his own words.
fn question(ui: &mut egui::Ui, frame: &Frame, round: &Round, ready: bool) -> Option<Reply> {
    let places = frame.places;
    let can_insure = rules::can_insure(frame.save);
    let even = round.even_money();
    let q = question_words(round, frame.money);
    let [no, offer] = places.answers();
    kit::guide::mark(ui, crate::shell::tour::CARDS, rack::with_letters(ui, places, no, false), kit::guide::Side::Above);
    rack::resting_keys(ui, places);
    // Turned off: it answers itself, once the cards are down.
    if ft::insure::get(ui.ctx()).skip && !frame.practice {
        return ready.then_some(Reply::Decline);
    }
    let mut pressed = None;
    let spaced = rack::space_declines(ui, ready && ui.is_enabled());
    if rack::answer_button(ui, places, no, "No thanks", "", ready, false) || spaced {
        pressed = Some(Reply::Decline);
    }
    if rack::answer_button(ui, places, offer, q.shows, &q.yes, ready && (even || can_insure), true) {
        pressed = Some(if even { Reply::EvenMoney } else { Reply::Insure });
    }
    if !frame.practice {
        if let Some(reply) = pressed {
            ft::insure::answered(ui.ctx(), reply != Reply::Decline);
        }
        if ft::insure::offers(ui.ctx()) && rack::stop_button(ui, places, ready) {
            ft::insure::switch(ui.ctx(), true);
            pressed = Some(Reply::Decline);
        }
    }
    pressed
}

/// Hit and Stand where they always are, and what else can be used above them.
fn moves(ui: &mut egui::Ui, frame: &Frame, round: &Round, ready: bool, motion: bool) -> Option<Turn> {
    let (places, save) = (frame.places, frame.save);
    round.active()?;
    let mut can: Vec<(Turn, Move, &str)> = Vec::new();
    if rules::can_double(save) {
        can.push((Turn::Double, Move::Double, "Double"));
    }
    can.push((Turn::Hit, Move::Hit, "Hit"));
    can.push((Turn::Stand, Move::Stand, "Stand"));
    if rules::can_split(save) {
        can.push((Turn::Split, Move::Split, "Split"));
    }
    if rules::can_surrender(save) {
        can.push((Turn::Surrender, Move::Surrender, "Surrender"));
    }
    if frame.practice {
        can.retain(|c| c.0 == Turn::Stand);
    }
    let kinds: Vec<Move> = can.iter().map(|c| c.1).collect();
    // One arrow over Hit and Stand together: either one plays the hand out.
    let rects = places.moves(&kinds);
    if ready {
        let pair = can.iter().zip(&rects).filter(|(c, _)| matches!(c.0, Turn::Hit | Turn::Stand)).map(|(_, r)| rack::with_letters(ui, places, *r, true));
        if let Some(both) = pair.reduce(Rect::union) {
            // With other keys right over them there is only room for an arrow
            // beside Hit, which would read as advice: then none.
            if kinds.len() <= 2 {
                kit::guide::mark(ui, crate::shell::tour::CARDS, both, kit::guide::Side::Above);
            }
        }
    }
    let mut pressed = None;
    let slid = rack::slid_moves(ui, places, &kinds, motion);
    for ((turn, which, name), rect) in can.into_iter().zip(slid) {
        if rack::move_button(ui, places, rect, which, name, kinds.contains(&Move::Split), ready) && !rack::slid_under(ui, places, which) {
            pressed = Some(turn);
        }
    }
    pressed
}
