//! Mr. Walrus's side of the story. He was there the day the ice closed, he
//! knows every legend from before, and he isn't telling: he hints, one line
//! now and then, at his own tables.
//!
//! `{name}` is the buddy the hint is about: the player's own, or a friend's
//! at the table. He is dry and short, fond of them all, and never says who
//! lit the first lantern.
//!
//! His name is a surprise: keep it out of the changelog and release notes.

use banada_core::{buddy::Species, ranks::Branch};

/// What he lets slip about a buddy of this kind.
pub fn hints(species: Species) -> &'static [&'static str] {
    use Species::*;
    match species {
        Dragon => &[
            "{name} had a mountain once. Charged me rent to look at it. I looked anyway.",
            "The eggshell? Leave it on. Last time it came off, we lost a lake.",
            "{name} used to freeze my tea from a mile off. On purpose. I miss it a little.",
        ],
        Trex => &[
            "I know who knitted {name}'s coat. Win three hands and I'll think about saying.",
            "{name} was king once. Couldn't shuffle. Still can't. I checked.",
            "The sleeves were always too long. The knitter knew. The knitter thought it was funny.",
        ],
        Kraken => &[
            "{name} sank a fleet once. Don't mention the boat. Nobody mention the boat.",
            "I owe {name} for a ship. Long story. I'm paying it off in silence.",
            "Eight arms, and {name} never once held a card the right way up.",
        ],
        Yeti => &[
            "{name}'s other mitten? I have a theory. It costs a hand of cards.",
            "{name} carried my table north. On one shoulder. Never asked for a thing.",
            "People looked for {name} for years. I always knew where. Right behind them.",
        ],
        Phoenix => &[
            "I've met {name} nine hundred times. It never remembers me. I've stopped minding.",
            "Mind {name}'s candle. I held it once, in a storm. Longest night of my life.",
            "{name} used to set fire to the deck. Every hand. I deal faster now.",
        ],
        Sabertooth => &[
            "{name} bit a mountain once. I watched. The mountain still has the marks.",
            "I've seen the yarn win. I had shells on it. I always do.",
            "Before the ice, nobody sat next to {name}. I did. I'm hard to bite.",
        ],
        Mammoth => &[
            "{name} remembers what I owe. Every pebble. It's the only reason I pay.",
            "Who hooked that pacifier on the tusk? Not me. It was me.",
            "{name}'s herd shook my table from a valley away. Ruined many a deal.",
        ],
        Fenrir => &[
            "I know who threw {name}'s ball. Good arm. That's all you get.",
            "They made a chain for {name}. I said: try a ball. Nobody listens to a walrus.",
            "{name} waited by a door before the ice, too. There wasn't a door. He waited.",
        ],
        Cerberus => &[
            "{name} guarded a gate once. I got past. I brought three biscuits. Simple.",
            "Never play cards with {name}. Three heads. They look at each other's hands.",
            "One bone, a thousand winters. I offered to hold it. All three growled.",
        ],
        Megalodon => &[
            "{name}? Before the ice he made whole fleets turn round. Now look. A duck.",
            "I taught {name} to swim. The second time. Tell no one. He'd never forgive me.",
            "{name} still owes me for the ring. I'm not collecting.",
        ],
        Minotaur => &[
            "{name} knew the way out of that maze all along. So did I. Neither of us said.",
            "It's not a medal. You know it. I know it. {name} must never know it.",
            "{name} ran at me once, to say hello. I've had this dent ever since.",
        ],
        Griffin => &[
            "{name} guarded gold. I counted it once. He let me. Lonely job, guarding.",
            "I've seen {name} fly. Properly. It'll come back. Don't say I said so.",
            "That paper was a map. It's a plane now. Just as well. The map was wrong.",
        ],
        Mothman => &[
            "{name} was never an omen. Things just happen near lamps.",
            "Before the ice, {name} asked me to leave a light on. I said no. I think about it.",
            "The night light? Mine, once. I don't want it back.",
        ],
        Gremlin => &[
            "My watch stopped the day the winter began. I'm not saying {name} was near it.",
            "{name} took my card shoe apart once. Put it back with a part left over. Runs better.",
            "Keep {name} away from the table lamp. I say it with love.",
        ],
        Nessie => &[
            "{name} came to my table once, before. Stayed under it all night. Won, too.",
            "I have the only good photo of {name}. No, you can't. I promised.",
            "The duck's the brave one. Always was. I'd deal the duck in.",
        ],
        Sloth => &[
            "{name} was the only one who thanked me for the wake-up. Then went back to sleep.",
            "I held {name}'s coat for a thousand winters. It was a pillowcase. I held it anyway.",
            "I started a hand with {name} before the ice. It's still {name}'s turn.",
        ],
        Puffin => &[
            "{name} offers me a fish every time. I say no every time. It's a nice routine.",
            "I could always tell {name} from the other four thousand. I just never said.",
            "Don't bet against {name}. You can't read a face that worried.",
        ],
        Fox => &[
            "That's a link off my watch chain in {name}'s ear. I'll win it back. Any day now.",
            "{name} knows too much. So do I. We nod at each other.",
            "{name} tried to sell me my own table. I nearly bought it.",
        ],
        Seal => &[
            "{name} claps when I deal. The only one who does. Don't tell the others I like it.",
            "I asked the starfish to cut the deck. No reply. Very professional.",
            "{name} had the best rock in the bay. I'd know. It was mine first.",
        ],
        Owl => &[
            "{name} asked me \"Who?\" every day for forty years. I never told. Still haven't.",
            "{name} knows forty things. I know one more. It's a good one.",
            "Never play {name} at night. Never play {name} at all. The lectures.",
        ],
        Narwhal => &[
            "I always knew {name} was real. I had a bet on it. I collected, too.",
            "That ring on the tooth is off my ring toss. You owe me a ring. Good throw, though.",
            "{name} poked a hole in my floor once. I fish through it now.",
        ],
        Penguin => &[
            "{name} walked here from the other pole. I asked why. I got a song. Forty minutes.",
            "I gave {name} Tuesdays, on the little stage. Nobody came. {name} played the whole set.",
            "Those eyebrows are a tell. Every single hand.",
        ],
        Bear => &[
            "There was no bigger bear. I was there. Don't spoil the story for {name}.",
            "{name} has broken three of my chairs. I keep a fourth for the purpose.",
            "{name} hugs when it wins. I let it win less. My ribs.",
        ],
        Hare => &[
            "{name} ran past my table every day for years. Never once stopped. Until you.",
            "{name}'s down ear heard them first, under the ice. I asked it to keep quiet.",
            "I'd deal {name} in, but it's gone before the second card.",
        ],
        Reindeer => &[
            "{name} stood on that hill every night, before the lanterns. I saw. I said nothing.",
            "I never need a lamp at my table when {name} is in. Saves on oil.",
            "That nose is a tell. It glows on a good hand. Don't tell {name}.",
        ],
        Lynx => &[
            "{name} voted at the meeting. Asleep. It was the deciding vote, as it happens.",
            "{name} has watched every hand I ever dealt and never played one. Knows all my tricks.",
            "I offered {name} a seat. It said it had a spot. Fair enough.",
        ],
        Otter => &[
            "{name} counts my shells when I'm not looking. They're all there. Mostly.",
            "{name} knows about the kraken's boat and said nothing. That's class.",
            "{name} held my flipper once, in a storm. Otter rules. We don't discuss it.",
        ],
        Crab => &[
            "{name} deals sideways. It's legal. I looked it up. I wrote the rules.",
            "{name} shook my flipper with the big claw once. I still feel it when it snows.",
            "Never let {name} cut the deck. It cuts the deck.",
        ],
    }
}

/// What he says of himself, the watch and the winter, to anybody.
pub const LORE: &[&str] = &[
    "The watch doesn't tell the time. It tells me who's next.",
    "It stopped the day the winter began. I wind it every morning. Habit.",
    "The hand moved this morning. Somebody's turning over, down there.",
    "One link on the chain for each one who woke. I'm running out of waistcoat.",
    "I was there the day the ice closed. Somebody had to hold the coats.",
    "A thousand winters of holding coats. Not one tip.",
    "I ran this room alone for a long time. Played myself. I won. Mostly.",
    "They all came north for a nap. I said: one winter. I was off by a few.",
    "They think the cold ended. Look outside. Somebody lit a fire, that's all.",
    "Who lit the first lantern? Couldn't tell you. Cut the deck.",
    "I never said I lit it. I never said I didn't. Your bet.",
    "I know them all from before. Every one. It's a lot to not say.",
    "A hint costs a hand of cards. It has always been the price.",
    "They wake up small. A thousand winters does that. I stayed awake. Look at me.",
    "Nobody in this village picked their legend. It's the other way round. Always was.",
    "The twelve were here all along. Good neighbours. They think I'm loud. Me.",
    "I slip a pebble now and then. I have never slipped a prize. There's a difference.",
    "Nana Moss calls me something I won't repeat. It's a name. It isn't mine. It is.",
    "There are more under the ice. The watch twitches. Keep your lantern lit.",
    "You lot kept a fire going up here for no reason. Best reason there is.",
    "Pip tells people my watch is worth a walrusillion. I let him.",
    "Isla saw the first shape under the ice, from the lighthouse. She rang me. I knew.",
    "I held sixteen coats. Some don't fit their owners any more. I kept them anyway.",
    "Don't ask me how it ends. I'm the dealer. I only know what's next.",
    "That winter was a draught. Somebody left a door open on Glacio. I'd swear to it.",
    "A door open for a thousand winters. Nobody checks doors. I check doors now.",
];

/// Once, quietly, the first time the player sits down with an Elder: one
/// line after another.
pub const NAME: &[&str] = &[
    "An Elder. I watched that one come up out of the ice, you know. This big.",
    "You raised that one well.",
    "Reginald. Sir Reginald Tuskington. Don't spread it around.",
];

// --------------------------------------------------------- The envelopes ---
//
// The Master's scene on the Levels page, one line after another. Approved by
// the owner word for word.

/// Before the two envelopes.
pub const ENVELOPES: &[&str] = &[
    "Sit down. Not for cards. Put the chips away.",
    "Ten prestiges. I've been counting. I count everything. It's the job. One of the jobs.",
    "You thought I only dealt cards? For a thousand winters? With this watch? Come on.",
    "Two envelopes. A maple leaf on one. An eagle on the other. {name} opens one.",
];

/// Once the maple leaf is open.
pub const MAPLE: &[&str] = &[
    "JTF2. You don't apply. They ask. I'm asking.",
    "They say: we will find a way. {name} already did. Up through the ice.",
    "The beret's in the envelope. Tan. Don't wear it to the Pantry. Nana Moss will ask.",
];

/// Once the eagle is open: the unit goes by the branch.
pub fn eagle(branch: Branch) -> &'static [&'static str] {
    match branch {
        Branch::Navy => &["The SEALs. You don't apply. They ask. I'm asking."],
        Branch::Army => &["Delta Force. Officially there is no envelope. Take it."],
        Branch::Marines => &["Force Recon. First in. {name} always was."],
        Branch::AirForce => &[
            "The 160th. Night Stalkers. That's Army. {name} leaves the Air Force tonight.",
            "Night Stalkers don't quit. Neither did {name}. Ten prestiges.",
        ],
    }
}

/// And after either.
pub const CLOSE: &[&str] = &[
    "From tonight {name} has no rank. Not one you can say out loud.",
    "Missions are classified. Yours too. Especially the ones you lost at my table.",
    "Welcome to the unit. This conversation was about the weather. Deal.",
];

/// At his tables, now and then, once an envelope is open.
pub const ENVELOPE_AFTER: &[&str] = &["What envelope? Cut the deck."];

/// After that, now and then.
pub const NAMED: &[&str] = &[
    "It's still Mr. Walrus at the table. The other name is for friends. Deal.",
    "Archibald, since you'll hear it from Nana Moss anyway. No. Not Archie.",
    "You know my name now. I know your tells. We're even.",
];
