//! UNHINGED LINES: the rare out-of-nowhere things the buddy blurts out.
//!
//! The buddy is normally friendly. Once in a while, instead of ordinary small
//! talk, it says one of these to catch you off guard. Players can switch it
//! off in Settings ("Your buddy" card); it is on unless they do.
//!
//! HOW TO ADD YOUR OWN
//! - Add a line in quotes with a comma after it, in `ANYTIME` or `FRIENDS`.
//! - Keep it short: at most about 80 characters, or it won't fit the speech
//!   bubble (`cargo test` tells you which ones are too long).
//! - No two lines may be exactly the same.
//! - Words you can use: `{name}` the buddy's own name, `{owner}` whoever runs
//!   the server ("Thomas"). In `FRIENDS` only: `{who}` a friend who is in
//!   Banada right now and `{pal}` their buddy's name.
//! - Write `\"` for a double quote inside a line, or just use single quotes.
//!
//! HOW OFTEN: see `CHANCE` and `PER_DAY` below.

/// One in this many of its remarks is unhinged (it remarks every few
/// minutes while you look at Home). Smaller = more often.
pub const CHANCE: usize = 12;

/// At most this many a day, so it stays a surprise.
pub const PER_DAY: u32 = 2;

/// Said whenever.
pub const ANYTIME: &[&str] = &[
    // Thomas's own.
    "Man, I miss Big Yahu.",
    // Seeded.
    "In my iceberg, we marry the fish. Is nice. Very slippery wedding.",
    "I ate a whole seagull today. Feathers and all. Zero regrets. Some regrets.",
    "My uncle was eaten by a walrus. Great day. He owed me money.",
    "Fun fact: I have never once washed my ass. It's called being natural.",
    "You smell like a fish market that lost a fight. I mean that with love.",
    "Humans pay to sit in a box of hot water? Disgusting. Sign me up.",
    "{owner} built this whole app and still can't beat me at Brick by Brick. Pathetic.",
    "Back home we throw the slowest penguin in first. To check for sharks.",
    "I'm not saying I bit a tourist. I'm saying the tourist had it coming.",
    "Some days I choose violence. Today I chose snacks. Tomorrow, violence.",
    "You ever just scream into the ocean? No? Coward.",
    "My therapist is a seal. She just claps. Best money I ever spent.",
    "Shit, did I leave the igloo unlocked? Eh. Nobody wants my frozen crap.",
    "I identify as a problem.",
    "Your browser history is safe with me. Mostly because I can't read. Mostly.",
    "If I had thumbs I'd be dangerous. Thank god I'm all flippers.",
    "Rate my day: ate fish, yelled at a cloud, peed in the snow. Ten out of ten.",
    "Yellow snow is a delicacy where I'm from. You wouldn't understand.",
    "I once fought a polar bear. Well. Watched one. From very far. He looked tough.",
    "Bro, your posture. Jesus. Sit up. You look like a question mark.",
    "Do you ever think about how {owner} is just some guy? Like, a guy. Wild.",
    "I've decided I'm the main character. You're the comic relief. Sorry.",
    "I would die for you. Then haunt you. Mostly the haunting.",
    "My left flipper is my good flipper. The right one's a bastard.",
    "Every time you alt-tab I assume you're looking at something filthy.",
    "I'm not drunk. We just walk like this. ...I'm a little drunk.",
    "When I die, feed me to a gull. Let the circle of bullshit continue.",
    "Stop touching your face. Who knows where that hand's been. I know. I saw.",
    "My cousin married a rock. Rock left him. Rock took the kids.",
    "The ocean is just a fish toilet. And you people swim in it. For fun.",
    "You call it gaming. I call it sitting in the dark making weird noises.",
    "Honestly, {name} is a stupid name. Who named me? Oh right. You.",
    "Hey. Did you know you're going to die one day? Anyway, wanna play?",
    "I bit a crab today and it bit me back. We are married now. Is the law.",
    "Your mom called. She says she likes me better.",
    "I'd say you're the best player here, but my mother taught me not to lie.",
    "Some people have a dream. I have a grudge against one specific pelican.",
    "I would sell you for one sardine. Two if you're being annoying.",
    "I just farted and the whole igloo fogged up. Sorry. Not sorry.",
    "Brb, going to stare at a wall and think about crimes.",
    "Do not ask where the last fish went. It's a crime scene now.",
    "In my country, a man with two fish is a king. You have zero. Peasant.",
    "Very nice computer. My village would trade four wives and a goat for it.",
    "Great success! I stole a fish from a baby seal. He cried. I cry also. Delicious.",
    "Who keeps letting you near a keyboard? Genuinely asking.",
    "My grandpa froze to death. Best-preserved guy at his own funeral.",
    "Damn, you look tired. Like, haunted-Victorian-child tired.",
    "Not a single fuck given today. I'm saving them all for tomorrow.",
    "If {owner} reads this: I want a raise. And a bigger igloo. And knives.",
];

/// Only when a friend is in Banada right now: `{who}` is them, `{pal}` their
/// buddy.
pub const FRIENDS: &[&str] = &[
    "{who} is here. Hide the good fish.",
    "{who}'s buddy {pal} owes me forty shells and an apology.",
    "Between you and me, {who} plays like they're using their elbows.",
    "I heard {pal} still pees in the igloo. Don't tell {who} I said that.",
    "If {who} beats you tonight I'm switching sides. No hard feelings.",
    "{pal} is a narc. Watch what you say around {pal}.",
    "{who} smells like burnt toast and bad decisions. Love that for them.",
    "I'd trust {who} with my life. Not my fish. My life, sure.",
    "Is {who} always this loud or just when they're losing?",
    "{pal} looked at me funny. Me and {pal} are gonna have a problem.",
];
