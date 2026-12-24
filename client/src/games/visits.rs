//! Buddy visits in the igloo: each visit the site hands over counts once, by
//! its id (like the owner's gifts, `gift`). What it left is clamped again
//! here, it goes in the guestbook, and the visitor stands by the igloo for a
//! while of open-window time. Also the two counts behind the visiting hats,
//! the news that comes back to the sender (`heard`), and the treats the player
//! sends along (`paid`; the site counts them too and has the last word).

use banada_core::{
    buddy::{Card, Feat},
    shells::Shells,
    visit::{Kind, Left, Treat, Visit, TREATS_A_WEEK, WEEK_SECS},
};
use serde::{Deserialize, Serialize};

use super::{economy, save::IglooSave};

/// Visit ids remembered as put in.
const REMEMBERED: usize = 200;
/// Lines in the guestbook; the oldest goes.
pub const GUESTBOOK: usize = 50;
/// How long a visitor stays, in minutes with the window open.
pub const STAY_MINUTES: u32 = 60;
/// Visitors waiting their turn, the one standing there included.
const GUESTS: usize = 3;
/// Different friends for a visiting hat.
pub const FRIENDS_FOR_A_HAT: usize = 5;
/// No more friends than this are counted.
const COUNTED: usize = 50;
/// A visit can be waved at this long (the site's limit too).
pub const WAVE_SECS: u64 = 7 * 24 * 60 * 60;
/// Longest name kept of a friend: room for "Name (@username)".
const NAME: usize = 68;

/// A visitor by the igloo.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Guest {
    /// Its visit's id.
    pub id: String,
    /// The friend's key in the lineup.
    pub from: String,
    /// The friend's first name.
    pub who: String,
    pub card: Card,
    pub minutes_left: u32,
}

/// One line of the guestbook.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub who: String,
    /// The buddy's name.
    pub pal: String,
    pub made: u64,
    pub wander: bool,
    pub shells: Shells,
    pub sardines: u32,
    /// The visit's id, for waving back; empty on lines from before that.
    pub id: String,
    /// What the friend sent along.
    pub treat: Option<Treat>,
    pub waved: bool,
}

/// Put a visit in, unless it already was. `friend`: the visitor's owner and
/// card, from the lineup that came with it. Returns the guestbook's new line.
pub fn apply(save: &mut IglooSave, visit: &Visit, friend: Option<(&str, &Card)>) -> Option<Entry> {
    if save.visits.contains(&visit.id) {
        return None;
    }
    save.visits.push(visit.id.clone());
    trim(&mut save.visits, REMEMBERED);
    let left = visit.left.clamped();
    // Nothing left is nothing paid: footprints stay footprints.
    let shells = if left.shells == 0 {
        Shells::ZERO
    } else {
        economy::worth(save, economy::VISIT_MINUTES, left.shells)
    };
    let shells = economy::earn(save, shells);
    save.sardines = save.sardines.saturating_add(left.sardines);
    if let Some(treat) = visit.treat {
        let n = of(treat).count_mut(save);
        *n = n.saturating_add(1);
    }
    let (who, pal) = friend.map_or(("A friend", "Their buddy"), |(who, card)| {
        (who, card.name.as_str())
    });
    let short = |s: &str| s.chars().take(NAME).collect::<String>();
    let entry = Entry {
        who: short(who),
        pal: short(pal),
        made: visit.made,
        wander: visit.kind == Kind::Wander,
        shells,
        sardines: left.sardines,
        id: visit.id.clone(),
        treat: visit.treat,
        waved: false,
    };
    save.guestbook.push(entry.clone());
    trim(&mut save.guestbook, GUESTBOOK);
    if let Some((_, card)) = friend {
        count(&mut save.hosted, &visit.from);
        let guest = Guest {
            id: visit.id.clone(),
            from: visit.from.clone(),
            who: short(who),
            card: card.clone(),
            minutes_left: STAY_MINUTES,
        };
        match save.guests.iter_mut().find(|g| g.from == visit.from) {
            // Here already: it stays a while longer.
            Some(here) => *here = guest,
            None => save.guests.push(guest),
        }
        // Whoever stands there stays; the longest waiting makes room.
        while save.guests.len() > GUESTS {
            save.guests.remove(1);
        }
    }
    Some(entry)
}

/// The pantry's treat behind a gifted one.
fn of(treat: Treat) -> economy::Treat {
    match treat {
        Treat::Sardine => economy::Treat::Sardine,
        Treat::Salmon => economy::Treat::Salmon,
    }
}

/// What sending one along costs, in shells: the pantry's price.
pub fn price(treat: Treat) -> u32 {
    of(treat).price().unwrap_or(0)
}

/// How many more treats can go this week, as far as this PC knows.
pub fn treats_left(save: &IglooSave, now: u64) -> usize {
    TREATS_A_WEEK.saturating_sub(
        save.treats_sent
            .iter()
            .filter(|at| now.saturating_sub(**at) < WEEK_SECS)
            .count(),
    )
}

/// The site took a treat along: it is paid for now.
pub fn paid(save: &mut IglooSave, treat: Treat, now: u64) {
    // The site has sent it: what is there pays, never below nothing.
    save.shells = save.shells.checked_sub(price(treat)).unwrap_or_default();
    save.treats_sent.push(now);
    save.treats_sent
        .retain(|at| now.saturating_sub(*at) < WEEK_SECS);
    trim(&mut save.treats_sent, TREATS_A_WEEK);
}

/// News that came back for the sender counts once, by its id. True the first
/// time.
pub fn heard(save: &mut IglooSave, id: &str) -> bool {
    if save.visits.iter().any(|v| v == id) {
        return false;
    }
    save.visits.push(id.to_owned());
    trim(&mut save.visits, REMEMBERED);
    true
}

/// Can this line of the guestbook still be waved at?
pub fn waveable(entry: &Entry, now: u64) -> bool {
    !entry.waved && !entry.id.is_empty() && now.saturating_sub(entry.made) < WAVE_SECS
}

/// The site took the wave.
pub fn waved(save: &mut IglooSave, id: &str) {
    save.guestbook
        .iter_mut()
        .filter(|e| e.id == id)
        .for_each(|e| e.waved = true);
}

/// The visitor was watched for this long; it goes home when its time is up.
pub fn stayed(save: &mut IglooSave, minutes: u32) {
    if let Some(guest) = save.guests.first_mut() {
        guest.minutes_left = guest.minutes_left.min(STAY_MINUTES).saturating_sub(minutes);
        if guest.minutes_left == 0 {
            save.guests.remove(0);
        }
    }
}

/// The player's buddy went to `key` (the site said ok).
pub fn went(save: &mut IglooSave, key: &str) {
    count(&mut save.visited, key);
}

/// The achievements the two counts bring.
pub fn feats(save: &IglooSave) -> Vec<Feat> {
    [
        (Feat::OpenDoor, save.hosted.len()),
        (Feat::OutVisiting, save.visited.len()),
    ]
    .into_iter()
    .filter_map(|(feat, n)| (n >= FRIENDS_FOR_A_HAT).then_some(feat))
    .collect()
}

/// What a line of the guestbook left, in words (`Left::words`, for any amount).
pub fn left_words(entry: &Entry) -> Option<String> {
    let treats = Left {
        shells: 0,
        sardines: entry.sardines,
    }
    .words();
    let shells = (!entry.shells.is_zero()).then(|| entry.shells.count());
    match (shells, treats) {
        (Some(shells), Some(treats)) => Some(format!("{shells} and {treats}")),
        (shells, treats) => shells.or(treats),
    }
}

/// The words for Activity and the pop-up. `away`: it came while Banada was
/// closed.
pub fn news(entry: &Entry, away: bool) -> (String, String) {
    let Entry {
        who,
        pal,
        wander,
        treat,
        ..
    } = entry;
    let left = left_words(entry);
    if let Some(treat) = treat {
        let title = if away {
            format!("{who} left something at your door")
        } else {
            format!("{who} sent {pal} over")
        };
        let also = left.map_or_else(String::new, |left| format!(" It also brought {left}."));
        return (
            title,
            format!("{pal} brought you {} from {who}.{also}", treat.words()),
        );
    }
    let title = match (&left, away, wander) {
        (Some(_), true, _) => format!("{who} left something at your door"),
        (None, true, _) => format!("{who}'s buddy came by while you were out"),
        (_, false, false) => format!("{who} sent {pal} over"),
        (_, false, true) => format!("{pal} wandered over"),
    };
    let body = match left {
        Some(left) => format!("{pal} brought {left}, for your igloo."),
        None => format!("{pal} left footprints in the snow."),
    };
    (title, body)
}

fn count(list: &mut Vec<String>, key: &str) {
    if list.len() < COUNTED && !list.iter().any(|k| k == key) {
        list.push(key.to_owned());
    }
}

fn trim<T>(list: &mut Vec<T>, keep: usize) {
    let over = list.len().saturating_sub(keep);
    list.drain(..over);
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::Buddy;

    fn card(name: &str) -> Card {
        Card {
            name: name.into(),
            buddy: Buddy::of(name),
            days: 1,
            hat: None,
            best: 0,
            extra: 0,
            feats: vec![],
            grown: None,
            night: None,
            worn: None,
            pulse: vec![],
        }
    }

    fn visit(id: usize, from: &str, shells: u32) -> Visit {
        Visit {
            id: format!("v{id}"),
            from: from.into(),
            kind: Kind::Sent,
            left: Left {
                shells,
                sardines: 0,
            },
            treat: None,
            made: 100,
        }
    }

    #[test]
    fn a_visit_counts_once_and_is_clamped() {
        let mut save = IglooSave::default();
        let pixel = card("Pixel");
        let greedy = Visit {
            left: Left {
                shells: 5000,
                sardines: 70,
            },
            ..visit(1, "sam", 0)
        };
        let entry = apply(&mut save, &greedy, Some(("Sam", &pixel))).unwrap();
        assert_eq!((save.shells, save.sardines), (8u32.into(), 1));
        assert_eq!(
            (entry.who.as_str(), entry.pal.as_str(), entry.shells),
            ("Sam", "Pixel", 8u32.into())
        );
        assert_eq!(
            apply(&mut save, &greedy, Some(("Sam", &pixel))),
            None,
            "only once"
        );
        assert_eq!(
            (save.shells, save.guestbook.len(), save.guests.len()),
            (8u32.into(), 1, 1)
        );
        // Somebody the lineup doesn't show: in the book, but nobody to draw.
        apply(&mut save, &visit(2, "gone", 3), None).unwrap();
        assert_eq!(
            (
                save.shells,
                save.guestbook.len(),
                save.guests.len(),
                save.hosted.len()
            ),
            (11u32.into(), 2, 1, 1)
        );
    }

    #[test]
    fn the_guestbook_keeps_the_last_fifty() {
        let mut save = IglooSave::default();
        let pixel = card("Pixel");
        for i in 0..70 {
            apply(
                &mut save,
                &Visit {
                    made: i as u64,
                    ..visit(i, "sam", 0)
                },
                Some(("Sam", &pixel)),
            );
        }
        assert_eq!(save.guestbook.len(), GUESTBOOK);
        assert_eq!((save.guestbook[0].made, save.guestbook[49].made), (20, 69));
    }

    #[test]
    fn a_visitor_stays_an_hour_of_open_window_and_others_wait() {
        let mut save = IglooSave::default();
        for (i, who) in ["a", "b", "c", "d"].iter().enumerate() {
            apply(&mut save, &visit(i, who, 0), Some((who, &card(who))));
        }
        let waiting = |s: &IglooSave| s.guests.iter().map(|g| g.from.clone()).collect::<Vec<_>>();
        assert_eq!(
            waiting(&save),
            ["a", "c", "d"],
            "the one standing there stays"
        );
        stayed(&mut save, STAY_MINUTES - 1);
        assert_eq!(save.guests[0].minutes_left, 1);
        stayed(&mut save, 1);
        assert_eq!(waiting(&save), ["c", "d"]);
        assert_eq!(save.guests[0].minutes_left, STAY_MINUTES);
    }

    #[test]
    fn five_different_friends_bring_each_hat() {
        let mut save = IglooSave::default();
        let pixel = card("Pixel");
        for i in 0..4 {
            apply(
                &mut save,
                &visit(i, &format!("f{i}"), 0),
                Some(("F", &pixel)),
            );
            went(&mut save, &format!("f{i}"));
        }
        // The same ones again don't count.
        apply(&mut save, &visit(10, "f0", 0), Some(("F", &pixel)));
        went(&mut save, "f0");
        assert!(feats(&save).is_empty());
        went(&mut save, "f4");
        assert_eq!(feats(&save), [Feat::OutVisiting]);
        apply(&mut save, &visit(11, "f4", 0), Some(("F", &pixel)));
        assert_eq!(feats(&save), [Feat::OpenDoor, Feat::OutVisiting]);
    }

    #[test]
    fn a_treat_is_paid_in_shells_and_arrives_as_a_treat() {
        let mut save = IglooSave {
            shells: 100u32.into(),
            ..IglooSave::default()
        };
        assert_eq!((price(Treat::Sardine), price(Treat::Salmon)), (15, 60));
        assert_eq!(treats_left(&save, 1000), 3);
        for i in 0..3 {
            paid(&mut save, Treat::Sardine, 1000 + i);
        }
        assert_eq!(
            (save.shells, save.sardines, treats_left(&save, 1010)),
            (55u32.into(), 0, 0)
        );
        assert_eq!(treats_left(&save, 1000 + WEEK_SECS), 1);

        let pixel = card("Pixel");
        let gift = Visit {
            treat: Some(Treat::Salmon),
            ..visit(1, "sam", 0)
        };
        let entry = apply(&mut save, &gift, Some(("Sam", &pixel))).unwrap();
        assert_eq!(
            (save.shells, save.salmon),
            (55u32.into(), 1),
            "the treat comes, never shells for it"
        );
        assert_eq!(
            news(&entry, false),
            (
                "Sam sent Pixel over".into(),
                "Pixel brought you a salmon from Sam.".into()
            )
        );
        assert!(apply(&mut save, &gift, Some(("Sam", &pixel))).is_none());
        assert_eq!(save.salmon, 1);

        assert!(waveable(&entry, entry.made + 1));
        assert!(!waveable(&entry, entry.made + WAVE_SECS));
        waved(&mut save, "v1");
        assert!(!waveable(&save.guestbook[0], 101));
        assert!(heard(&mut save, "h1") && !heard(&mut save, "h1"));
    }

    #[test]
    fn the_words_say_what_happened() {
        let entry = Entry {
            who: "Sam".into(),
            pal: "Pixel".into(),
            shells: 5u32.into(),
            ..Entry::default()
        };
        assert_eq!(
            news(&entry, true),
            (
                "Sam left something at your door".into(),
                "Pixel brought 5 shells, for your igloo.".into()
            )
        );
        assert_eq!(news(&entry, false).0, "Sam sent Pixel over");
        let feet = Entry {
            shells: Shells::ZERO,
            wander: true,
            ..entry
        };
        assert_eq!(
            news(&feet, false),
            (
                "Pixel wandered over".into(),
                "Pixel left footprints in the snow.".into()
            )
        );
        assert_eq!(
            news(&feet, true).0,
            "Sam's buddy came by while you were out"
        );
    }
}
