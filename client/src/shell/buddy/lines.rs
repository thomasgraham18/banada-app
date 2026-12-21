//! What the buddy says. Its temper picks the words, its mood what they are
//! about. Short and plain: the player must be able to act on them.
//!
//! In the texts: `{Packs}` "Two packs" or "A pack", `{them}` "them" or "it",
//! `{owner}` who runs the server, `{who}` and `{pal}` a friend and their buddy.

use banada_core::buddy::{Buddy, Species, Stage, Temper};
use banada_ui::buddy::Dressed;

use super::Mood;

/// Its words right now. `day` picks among several, so they stay the same
/// all day instead of changing while being read.
///
/// `visitor`: who came in, and their buddy's name (for `Mood::FriendIn`).
pub fn say(mood: Mood, d: &Dressed, owner: &str, day: u32, visitor: (&str, &str)) -> String {
    use Temper::*;
    let temper = d.buddy.temper;
    let line = match mood {
        Mood::Update(_) => match temper {
            Sleepy => "{Packs} came in while I napped. Want me to carry {them} inside?",
            Nosy => "{Packs} came in. Want me to carry {them} inside?",
            Brave => "{Packs} came in. I can carry {them} inside all by myself. Shall I?",
            Chatty => "{Packs} came in! I've been waiting to tell you. Shall I carry {them} inside?",
            Gremlin => "{Packs} came in. I only chewed one corner. Want me to carry {them} inside?",
        },
        Mood::Installing(_) => match temper {
            Sleepy => "Working on it. I'll nap when it's done.",
            Nosy => "I'm watching every file go in.",
            Brave => "Stand back. I've got this.",
            Chatty => "Nearly there! Well, nearly nearly.",
            Gremlin => "Installing. I'm hardly touching it.",
        },
        Mood::FriendIn => match temper {
            Sleepy => "{who} just came in. {pal} woke me up to say hi.",
            Nosy => "{who} just came in. {pal} is already telling me everything.",
            Brave => "{who} just came in. I let {pal} past. This time.",
            Chatty => "{who} just came in! {pal} and I have so much to talk about!",
            Gremlin => "{who} just came in. {pal} and I are up to nothing.",
        },
        Mood::ServerAsleep => match temper {
            Sleepy => "The server's asleep. Good idea. Your packs still work.",
            Nosy => "I checked: the server's asleep. Your packs still work.",
            Brave => "The server's asleep. I'll keep watch. Your packs still work.",
            Chatty => "Shh, the server's asleep. Your packs still work, though!",
            Gremlin => "The server's asleep. Wasn't me. Your packs still work.",
        },
        Mood::Broke => match temper {
            Sleepy => "Something broke. It woke me up. Shall we tell {owner}?",
            Nosy => "Something broke. I looked, and I think {owner} should too.",
            Brave => "Something broke. I'm not scared. Shall we tell {owner}?",
            Chatty => "Oh no, something broke. Let's tell {owner}!",
            Gremlin => "Something broke. This time it really wasn't me. Tell {owner}?",
        },
        Mood::UpToDate => {
            let lines = idle(temper, d.stage);
            lines[day as usize % lines.len()]
        }
    };
    let n = if let Mood::Update(n) = mood { n } else { 0 };
    line.replace("{Packs}", &packs(n)).replace("{them}", if n == 1 { "it" } else { "them" }).replace("{owner}", owner).replace("{who}", visitor.0).replace("{pal}", visitor.1)
}

fn packs(n: usize) -> String {
    const WORDS: [&str; 9] = ["Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten"];
    match n {
        1 => "A pack".to_owned(),
        2..=10 => format!("{} packs", WORDS[n - 2]),
        _ => format!("{n} packs"),
    }
}

/// Small talk, when it is woken up and nothing needs doing. Older buddies
/// have more to say.
fn idle(temper: Temper, stage: Stage) -> Vec<&'static str> {
    use Temper::*;
    let mut lines: Vec<&str> = match temper {
        Sleepy => vec!["Mm? All up to date. Back to sleep.", "I was only resting my eyes.", "Five more minutes."],
        Nosy => vec!["All up to date. I looked twice.", "What are you clicking on?", "I read the changelog. Did you?"],
        Brave => vec!["All quiet. I scared the bugs off.", "I'm guarding the door.", "Nothing gets past me."],
        Chatty => vec!["Oh, hi! Everything's up to date!", "I was just about to call you.", "Guess what? Nothing's wrong!"],
        Gremlin => vec!["All up to date. I touched nothing.", "What does this button do?", "I hid a fish somewhere in here."],
    };
    if stage >= Stage::Grown {
        lines.extend(match temper {
            Sleepy => ["I've napped in every corner of this igloo.", "I dreamt we had no updates. We don't."],
            Nosy => ["I know where all your packs live now.", "I counted the bricks. There's one missing."],
            Brave => ["I once stared down an icicle. It melted.", "Remember when I fit in an ice cube?"],
            Chatty => ["We've known each other ages now!", "I have so many stories about this door."],
            Gremlin => ["I'm fully grown and still not in charge. Yet.", "The fish is still hidden. You'll smell it."],
        });
    }
    if stage == Stage::Elder {
        lines.push("The aurora? It just started following me around one day.");
        lines.push("I've been here for hundreds of days. Best igloo I know.");
    }
    lines
}

/// Who it is, in a sentence, for its page.
pub fn nature(b: &Buddy) -> &'static str {
    match b.temper {
        Temper::Sleepy => "Sleepy by nature: best left lying where it is.",
        Temper::Nosy => "Nosy by nature: it reads everything you do.",
        Temper::Brave => "Brave by nature: nothing gets past it.",
        Temper::Chatty => "Chatty by nature: it always has news.",
        Temper::Gremlin => "A gremlin by nature: whatever it was, it wasn't it.",
    }
}

/// The line under its tags when it steps out of the ice.
pub fn first_impression(b: &Buddy) -> String {
    let name = b.species.label().to_lowercase();
    let article = if matches!(b.species, Species::Fox) { "An" } else { "A" };
    let what = match b.temper {
        Temper::Sleepy => "It is already looking for somewhere to nap.",
        Temper::Nosy => "It has already looked in your Downloads folder.",
        Temper::Brave => "It walked in like it owns the place.",
        Temper::Chatty => "It has a lot to tell you, and it has already started.",
        Temper::Gremlin => "It has already pressed a button. Nobody knows which.",
    };
    format!("{article} {name}. {what}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buddy(temper: Temper) -> Dressed {
        Dressed::plain(Buddy { temper, species: Species::Puffin, ..Buddy::of("x") })
    }

    #[test]
    fn the_boards_words() {
        let nosy = buddy(Temper::Nosy);
        assert_eq!(say(Mood::Update(2), &nosy, "Thomas", 1, ("", "")), "Two packs came in. Want me to carry them inside?");
        assert_eq!(say(Mood::Update(1), &nosy, "Thomas", 1, ("", "")), "A pack came in. Want me to carry it inside?");
        assert_eq!(first_impression(&nosy.buddy), "A puffin. It has already looked in your Downloads folder.");
    }

    #[test]
    fn every_temper_has_words_for_everything_and_they_fit() {
        for temper in Temper::ALL {
            let d = Dressed { stage: Stage::Elder, ..buddy(*temper) };
            for mood in [Mood::UpToDate, Mood::Update(12), Mood::Installing(None), Mood::ServerAsleep, Mood::Broke, Mood::FriendIn] {
                for day in 0..8 {
                    let line = say(mood, &d, "Thomas", day, ("Thomas", "Biscuit"));
                    assert!(!line.contains('{'), "{line}");
                    assert!(line.len() <= 88, "too long for its tag: {line}");
                }
            }
        }
    }

    #[test]
    fn it_has_more_to_say_with_age() {
        let count = |s| idle(Temper::Brave, s).len();
        assert!(count(Stage::Hatchling) < count(Stage::Grown) && count(Stage::Grown) < count(Stage::Elder));
    }
}
