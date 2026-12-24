//! What the page says: the cards' names, the line over your hand, how it ended,
//! and what the buddies say and give away.

use banada_core::{
    buddy::Temper,
    games_cards::{Card, Face, View, COLOURS},
};
use banada_ui::{sprite::Pose, whiteout_art};

use super::super::{chatter::pick, Seated};

pub fn colour_name(colour: u8) -> &'static str {
    whiteout_art::NAMES[usize::from(colour % COLOURS)]
}

/// Where a card sorts within its colour.
pub fn rank(face: Face) -> u8 {
    match face {
        Face::Number(n) => n,
        Face::Slip => 10,
        Face::Windshift => 11,
        Face::Snowball => 12,
        Face::Sky => 13,
        Face::Blizzard => 14,
        Face::SledSwap => 15,
        Face::WalrusSays => 16,
    }
}

/// "Lantern 4", "Glacier Slip", "Blizzard".
pub fn name(card: Card) -> String {
    let what = match card.face {
        Face::Number(n) => n.to_string(),
        face => whiteout_art::words(face).0.to_owned(),
    };
    match card.colour {
        Some(c) => format!("{} {what}", colour_name(c)),
        None => what,
    }
}

/// What a picked card does.
pub fn does(card: Card) -> String {
    match card.face {
        Face::Number(_) => format!("{} fits.", name(card)),
        Face::Slip => "Slip: the next one misses a turn.".into(),
        Face::Windshift => "Windshift: play turns the other way round.".into(),
        Face::Snowball => "Snowball: the next one draws 2 and misses a turn.".into(),
        Face::Sky => "Aurora Sky: you pick the colour.".into(),
        Face::Blizzard => "Blizzard: pick a colour. The next one draws 4 and misses a turn.".into(),
        Face::SledSwap => "Sled Swap: swap your whole hand with a buddy.".into(),
        Face::WalrusSays => "Walrus Says: everyone else draws 1.".into(),
    }
}

fn name_of<'a>(table: &Seated<'a>, seat: usize) -> &'a str {
    table.seats.get(seat).map_or("Someone", |f| f.name.as_str())
}

/// What happened last.
pub fn told(table: &Seated, view: &View) -> String {
    let Some(last) = view.last else {
        return "Match the colour or the number.".into();
    };
    let who = name_of(table, last.seat);
    match last.card {
        None => format!("{who} drew a card."),
        Some(card) => match (card.face, last.with) {
            (Face::SledSwap, Some(w)) => format!("{who} swapped hands with {}.", name_of(table, w)),
            // A colour was picked.
            _ if card.colour.is_none() => format!("{who} played {}: now {}.", name(card), colour_name(view.colour)),
            _ => format!("{who} played {}.", name(card)),
        },
    }
}

/// How it ended: the large words, whether you won, and the sentence under them.
pub fn ending(table: &Seated, view: &View) -> (String, bool, String) {
    let won = table.your.is_some_and(|y| table.winners.contains(&y));
    let title = match table.winners {
        [] => "A draw".to_owned(),
        _ if won => "You win!".to_owned(),
        [one] => format!("{} wins", name_of(table, *one)),
        many => format!("{} win", many.iter().map(|&s| name_of(table, s)).collect::<Vec<_>>().join(" and ")),
    };
    let mut why = if !view.counts.contains(&0) {
        "The storm is here. Fewest points wins.".to_owned()
    } else if won {
        "Not a card left.".to_owned()
    } else {
        "Out of cards first.".to_owned()
    };
    if let Some(&points) = table.your.filter(|_| !view.hand.is_empty()).and_then(|s| view.points.get(s)) {
        why = format!("{why} You held {points}.");
    }
    (title, won, why)
}

/// Something that changes when the moment does, and not between frames.
fn moment(view: &View, seat: usize) -> u64 {
    let last = view.last.map_or(0, |l| l.seat + 1 + 7 * usize::from(l.card.is_some()));
    let held = view.counts.iter().fold(0, |a, &n| a * 31 + n);
    let top = view.top.map_or(0, |c| usize::from(rank(c.face)));
    [view.pile, last, held, top, seat].iter().fold(0u64, |a, &n| a.wrapping_mul(131).wrapping_add(n as u64))
}

/// What the buddy in `seat` has to say just now; often nothing.
pub fn chat(table: &Seated, view: &View, seat: usize, temper: Temper) -> &'static str {
    let seed = moment(view, seat);
    // Its own dice for "whether", apart from the one for "which line".
    let often = |one_in: u64| (seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40).is_multiple_of(one_in);
    let held = view.counts.get(seat).copied().unwrap_or(0);
    if table.over {
        return if table.winners.contains(&seat) {
            pick(&["Empty paws! Out of the storm.", "Not a card on me. Search me.", "Hot cocoa is on the Walrus."], seed)
        } else {
            ""
        };
    }
    if held == 1 {
        return pick(&["BRRR!", "Brrr. Quietly. Brrr."], seat as u64);
    }
    match view.last {
        None => {
            // One of them opens.
            let first = (0..table.seats.len()).find(|&s| table.seats[s].buddy && Some(s) != table.your);
            if first == Some(seat) {
                return pick(&["Seven cards. Storm's coming.", "I shuffled. Don't check.", "Whoever throws the first Snowball is not my friend."], seed);
            }
        }
        Some(last) => {
            let n = table.seats.len().max(1);
            // Who the last card landed on: they were passed over.
            let back = if view.backwards { 1 } else { n - 1 };
            let hit = (view.turn + back) % n == seat && last.seat != seat;
            let face = last.card.map(|c| c.face);
            if hit && face == Some(Face::Blizzard) {
                return "Four more? In THIS weather?";
            }
            if last.seat == seat && !often(3) {
                match face {
                    Some(Face::Snowball) => return "Snowball! Right in the hat.",
                    Some(Face::Windshift) => return "Windshift. Back you go.",
                    Some(Face::SledSwap) => return "Sled Swap. Thanks for the good cards.",
                    _ => {}
                }
            }
        }
    }
    if held >= 10 && often(3) {
        return if held == 11 { "Why do we have eleven cards." } else { "I can't see over this hand." };
    }
    // The tells that are spoken (solo games only).
    let Some(tell) = view.tells.get(seat) else {
        return "";
    };
    match temper {
        Temper::Chatty if often(3) => match tell.wants {
            Some(0) => "Come on, Glacier.",
            Some(1) => "Come on, Aurora.",
            Some(2) => "Come on, Lantern.",
            Some(3) => "Come on, Dusk.",
            _ => "",
        },
        Temper::Gremlin if tell.grin => "Heh heh.",
        _ => "",
    }
}

/// How a buddy's body gives it away (solo games only), laid over how it stands.
pub fn lean(mut pose: Pose, view: &View, seat: usize, temper: Temper, seats: usize) -> Pose {
    let Some(tell) = view.tells.get(seat) else {
        return pose;
    };
    let n = seats.max(1);
    let way = if view.backwards { -1.0 } else { 1.0 };
    let after = (view.turn + if view.backwards { n - 1 } else { 1 }) % n;
    match temper {
        Temper::Sleepy if tell.bare => pose.angle = 0.3,
        // Already leaning while the player before it is still choosing.
        Temper::Nosy if tell.aim && (seat == view.turn || seat == after) => pose.angle = 0.25 * way,
        Temper::Brave if tell.ready => pose.scale = eframe::egui::vec2(1.18, 1.12),
        _ => {}
    }
    pose
}
