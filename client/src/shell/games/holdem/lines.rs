//! What the buddies say at the Hold'em table, by temper. Short, friendly and
//! never about a card that isn't open.

use banada_core::{buddy::Temper, holdem::Rng};

/// Something a buddy may remark on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Fold,
    Check,
    Call,
    Raise,
    AllIn,
    Win,
    Out,
}

/// Sleepy, Nosy, Brave, Chatty, Gremlin (`Temper::ALL`'s order), each with a
/// pair for every event.
type Ways = [[&'static str; 2]; 5];

const FOLD: Ways = [
    ["I'll nap this one.", "Too much effort."],
    ["I'll just watch.", "Tell me after?"],
    ["Fine. Next one's mine.", "Not this time."],
    ["I'll sit this one out!", "Carry on without me!"],
    ["Nope. Or was it?", "You keep it."],
];
const CHECK: Ways = [
    ["Mm. Check.", "No rush."],
    ["What will you do?", "Go on, show me."],
    ["Your turn.", "I'm waiting."],
    ["Check, check, check!", "Lovely table today."],
    ["Nothing to see here.", "Tap tap."],
];
const CALL: Ways = [
    ["All right. Call.", "If I must."],
    ["I have to see this.", "What have you got?"],
    ["I'm in.", "Try me."],
    ["Ooh, I'm coming too!", "Me too, me too!"],
    ["Why not?", "Sure. Probably."],
];
const RAISE: Ways = [
    ["This one woke me up.", "I mean it."],
    ["Let's see who stays.", "A bit more, then."],
    ["Come on then!", "Up we go!"],
    ["Guess what I've got!", "I'm so excited!"],
    ["Boo!", "Surprise."],
];
const ALL_IN: Ways = [
    ["All of it. Then bed.", "All in. Yawn."],
    ["All in. Who's curious?", "Everything. Look!"],
    ["All in!", "Here goes everything!"],
    ["All in! Hold my flippers!", "Oh my, all in!"],
    ["All in. Trust me.", "Everything. Hehe."],
];
const WIN: Ways = [
    ["Worth staying up.", "Nice. Goodnight."],
    ["So that's what you had.", "I learned a lot."],
    ["Told you.", "That's how it's done!"],
    ["I won! Did you see?", "Best day ever!"],
    ["Mine now.", "Hehehe."],
];
const OUT: Ways = [
    ["Time for a nap anyway.", "Wake me next game."],
    ["I'll watch over you.", "Now I see it all."],
    ["Good game. Rematch!", "I went down swinging."],
    ["I'll cheer from here!", "That was fun!"],
    ["I meant to do that.", "Watch your chips."],
];

pub fn said(temper: Temper, event: Event, dice: &mut Rng) -> &'static str {
    let ways = match event {
        Event::Fold => &FOLD,
        Event::Check => &CHECK,
        Event::Call => &CALL,
        Event::Raise => &RAISE,
        Event::AllIn => &ALL_IN,
        Event::Win => &WIN,
        Event::Out => &OUT,
    };
    ways[temper as usize][dice.below(2) as usize]
}

/// Everything a buddy can say at solo's table.
#[cfg(test)]
pub fn all() -> impl Iterator<Item = &'static str> {
    [FOLD, CHECK, CALL, RAISE, ALL_IN, WIN, OUT].into_iter().flatten().flatten()
}
