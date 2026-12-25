//! Who sits at solo's table, and what is said of how a game went.

use banada_core::{
    buddy::Stage,
    holdem::{Rng, TableView, REGULARS, SEATS},
};

use super::{super::super::*, says, CHAIRS};
use crate::games::holdem::{self as rules, Pal, Solo, ME, PALS};

/// The friends' buddies of the lineup, as buddies to play.
pub(super) fn pals_of(friends: &[Friend]) -> Vec<Pal> {
    friends
        .iter()
        .take(PALS)
        .map(|f| {
            let looks = Dressed::from_card(&f.card);
            Pal { key: f.key.clone(), name: f.card.name.clone(), buddy: f.card.buddy, stage: f.card.stage(), hat: looks.hat, skill: rules::skill(f.card.stage()), worn: f.card.worn }
        })
        .collect()
}

pub(super) fn regulars() -> Vec<Pal> {
    REGULARS
        .iter()
        .map(|r| Pal { key: r.key.to_owned(), name: r.name.to_owned(), buddy: r.buddy(), stage: Stage::ALL[usize::from(r.skill.min(3))], hat: None, skill: r.skill, worn: None })
        .collect()
}

pub(super) fn shuffle<T>(list: &mut [T], dice: &mut Rng) {
    for i in (1..list.len()).rev() {
        list.swap(i, dice.below(i as u32 + 1) as usize);
    }
}

/// Who sits down against the player: friends' buddies first, then regulars
/// (none by the player's buddy's own name).
pub(super) fn cast(pals: &[Pal], mine: &str, seed: u64, n: usize) -> Vec<Pal> {
    let mut dice = Rng::new(seed);
    let (mut all, mut fill) = (pals.to_vec(), regulars());
    shuffle(&mut all, &mut dice);
    shuffle(&mut fill, &mut dice);
    all.extend(fill.into_iter().filter(|p| p.name != mine));
    all.truncate(n);
    all
}

/// Every seat: the player in `ME`, the others spread around.
pub(super) fn seated(me: Pal, others: Vec<Pal>) -> Vec<Option<Pal>> {
    let mut seats = vec![None; SEATS];
    let chairs = CHAIRS[others.len().clamp(3, 5) - 3];
    for (pal, &chair) in others.into_iter().zip(chairs) {
        seats[chair] = Some(pal);
    }
    seats[ME] = Some(me);
    seats
}

pub(super) fn myself(settings: &Settings) -> Pal {
    let d = buddy::of(settings);
    Pal { key: "me".into(), name: settings.buddy.name.clone(), buddy: d.buddy, stage: d.stage, hat: d.hat, skill: rules::skill(d.stage), worn: None }
}

pub(super) fn pals(friends: &[Friend], save: &IglooSave) -> Vec<Pal> {
    let pals = pals_of(friends);
    if pals.is_empty() { save.poker.pals.clone() } else { pals }
}

/// You won the hand because everyone else folded.
pub(super) fn won_alone(view: &TableView) -> bool {
    let won = view.end.as_ref().is_some_and(|e| e.won.get(ME).is_some_and(|&n| n > 0));
    won && view.seats.iter().filter(|s| !s.out && !s.folded).count() == 1
}

/// How the game ended, on its last hand.
pub(super) fn game_head(solo: &Solo) -> says::Head {
    let place = solo.place().unwrap_or(solo.places.len()) as u32;
    let prize = solo.paid.filter(|n| !n.is_zero()).map(|n| n.words());
    let mut head = says::game_end(place, prize.as_deref());
    if head.sub.is_empty() {
        head.sub = match solo.paid {
            Some(_) => "The Walrus pays first and second".to_owned(),
            None => "Just for fun today".to_owned(),
        };
    }
    head
}
