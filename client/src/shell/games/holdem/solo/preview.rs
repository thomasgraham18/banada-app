//! Solo's states for `do poker`, and what the tests press.

use super::*;

/// Debug builds and UI testing: put the save in one of the states of
/// `STATES`. The games are played here by the rules, never made up.
#[cfg(any(debug_assertions, feature = "ui-testing"))]
pub fn set_up(state: &str, igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
    if friends.others().len() < 5 {
        friends.make_up(5);
    }
    let locked = state == "locked";
    let lesson = state.starts_with("lesson");
    settings.update(|s| {
        s.buddy.gradual = Some(locked);
        if locked {
            // A new buddy on its first day, whatever it was made before.
            (s.buddy.days, s.buddy.extra, s.buddy.made.stage) = (1, 0, None);
        }
    });
    let pals = pals_of(friends.others());
    let solo = (1u64..3000).find_map(|seed| preview_game(state, seed, seated(myself(settings.get()), cast(&pals, &settings.get().buddy.name, seed, 5))));
    igloo.update(|s| {
        s.today.poker_solo = false;
        s.poker.explained = !lesson;
        s.poker.pals = pals;
        s.poker.solo = solo;
        // A finished one is paid and counted like any other.
        let over = state == "won" || state == "lost";
        let game = over.then(|| s.poker.solo.as_mut().and_then(Solo::resume)).flatten();
        if let Some(mut game) = game {
            while rules::street(&mut game) {}
            rules::record(s, &game);
        }
    });
}

/// The solo game for `state` from `seed`, if it plays out as wanted.
#[cfg(any(debug_assertions, feature = "ui-testing"))]
fn preview_game(state: &str, seed: u64, mut seats: Vec<Option<Pal>>) -> Option<Solo> {
    let duel = state == "won" || state == "lost";
    if !matches!(state, "turn" | "showdown" | "folded" | "allin" | "rich" | "winning" | "bluff" | "jackpot") && !duel {
        return None;
    }
    let mut solo = Solo::start(seed, std::mem::take(&mut seats));
    if duel {
        // Down to two, late in the game.
        let other = 3;
        for (i, stack) in solo.stacks.iter_mut().enumerate() {
            *stack = match i {
                ME => if state == "won" { 4000 } else { 1000 },
                _ if i == other => if state == "won" { 2000 } else { 5000 },
                _ => 0,
            };
        }
        solo.out = (0..SEATS).filter(|&i| solo.pal(i).is_some() && solo.stacks[i] == 0).collect();
        (solo.hand_no, solo.button) = (23, ME);
    }
    if state == "rich" {
        // Most of the chips are yours, well into the game.
        for (i, stack) in solo.stacks.iter_mut().enumerate() {
            *stack = if i == ME { 4000 } else { 400 };
        }
        (solo.hand_no, solo.button) = (13, ME);
    }
    let mut game = solo.resume()?;
    let mut raised = false;
    loop {
        if rules::street(&mut game) {
            continue;
        }
        let hand = game.hand()?;
        let Some(seat) = hand.turn() else { break };
        let legal = hand.legal(seat);
        // All in before the flop, and one of them calls: the rest of the board
        // is still to come.
        if matches!(state, "allin" | "jackpot") && seat == ME {
            solo.play(&mut game, seat, Move::Raise { to: legal.raise?.1 });
            let mut called = false;
            while let Some(other) = game.hand().and_then(|h| h.turn()) {
                let mv = if called { Move::Fold } else { Move::Call };
                called = true;
                if !solo.play(&mut game, other, mv) {
                    return None;
                }
            }
            if !game.hand()?.waiting_for_street() {
                return None;
            }
            // And here it is yours.
            return (state == "allin" || wins(&solo)? >= 1000).then_some(solo);
        }
        // Your call ends the hand, and wins it.
        if state == "winning" && seat == ME && game.hand()?.board().len() == 5 && legal.call.is_some() {
            let mut after = solo.clone();
            let played = after.play(&mut after.clone().resume()?, seat, Move::Call);
            return (played && (200..1000).contains(&wins(&after)?)).then_some(solo);
        }
        // All in, and everybody folds.
        if state == "bluff" && seat == ME && !game.hand()?.board().is_empty() {
            let mut after = solo.clone();
            let mut then = after.resume()?;
            if !after.play(&mut then, seat, Move::Raise { to: legal.raise?.1 }) {
                return None;
            }
            while let Some(other) = then.hand().and_then(|h| h.turn()) {
                let play = thinks(&then, seed, other)?.play;
                if play != Move::Fold || !after.play(&mut then, other, play) {
                    return None;
                }
            }
            return Some(solo);
        }
        if state == "folded" && seat == ME && !hand.board().is_empty() {
            return (solo.play(&mut game, seat, Move::Fold) && game.hand()?.turn().is_some()).then_some(solo);
        }
        if state == "winning" && hand.board().len() == 5 && seat != ME && !raised && legal.raise.is_some() {
            raised = true;
            solo.play(&mut game, seat, Move::Raise { to: (legal.raise?.0 * 12).min(legal.raise?.1) });
            continue;
        }
        if matches!(state, "turn" | "folded" | "rich") && !hand.board().is_empty() {
            if seat == ME {
                return (hand.bet() > 0 && legal.raise.is_some()).then_some(solo);
            }
            if !raised && legal.raise.is_some() {
                raised = true;
                let to = legal.raise?.0 * 3;
                solo.play(&mut game, seat, Move::Raise { to: to.min(legal.raise?.1) });
                continue;
            }
        }
        let mv = match legal.raise {
            Some((_, all)) if duel => Move::Raise { to: all },
            _ if legal.check => Move::Check,
            _ => Move::Call,
        };
        if !solo.play(&mut game, seat, mv) {
            return None;
        }
    }
    let end = game.hand()?.outcome()?;
    match state {
        "showdown" => (end.showdown && end.won[ME] > 0).then_some(solo),
        "won" => (game.over() && end.won[ME] > 0).then_some(solo),
        "lost" => (game.over() && end.won[ME] == 0).then_some(solo),
        _ => None,
    }
}

/// What you have won once `solo`'s hand, in which nobody bets any more, is
/// played out.
#[cfg(any(debug_assertions, feature = "ui-testing"))]
fn wins(solo: &Solo) -> Option<u32> {
    let mut game = solo.clone().resume()?;
    while rules::street(&mut game) {}
    let had = solo.stacks[ME];
    game.stacks()[ME].checked_sub(had)
}

/// What the tests press.
#[cfg(test)]
impl SoloTable {
    /// The table on screen: hand and step.
    pub fn drawn_step(&self) -> Option<(u32, u32)> {
        self.drawn.as_ref().map(|(v, _)| (v.hand, v.step))
    }

    /// Check or call, if it is the player's turn on screen.
    pub fn act(&mut self, igloo: &mut Igloo, time: f64) {
        let Some(legal) = self.drawn.as_ref().and_then(|(_, m)| m.legal) else { return };
        let mv = if legal.check { Move::Check } else { Move::Call };
        with_desk(igloo, |desk| self.play(desk, mv, time));
    }

    /// Go on to the next hand.
    pub fn deal_on(&mut self, igloo: &mut Igloo) {
        with_desk(igloo, |desk| self.next(desk));
    }

    /// The cards of a chair that the view on screen has open.
    pub fn open_cards(&self, chair: usize) -> Vec<banada_core::holdem::Card> {
        self.drawn.as_ref().map_or_else(Vec::new, |(v, _)| v.seats[chair].cards.clone())
    }

    /// The faces painted in the last frame, by chair.
    pub fn faces(&self) -> Vec<(usize, banada_core::holdem::Card)> {
        self.table.faces.clone()
    }
}

#[cfg(test)]
fn with_desk(igloo: &mut Igloo, f: impl FnOnce(&mut Desk)) {
    let mut settings = super::super::super::tests::settings();
    let (mut notes, mut village) = (Default::default(), Default::default());
    f(&mut Desk { igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut village });
}

#[cfg(test)]
pub fn test_seats(pals: &[Pal]) -> Vec<Option<Pal>> {
    let settings = super::super::super::tests::settings();
    seated(myself(settings.get()), cast(pals, "Biscuit", 8, 4))
}
