//! Everything the buddy says when nothing needs doing: hellos, remarks,
//! news, memories, being petted and Snow Run. `talk` picks from it.
//!
//! How to write one: short (it must fit its tag), plain, true whatever else
//! is going on, and never about the player having been away too long, a lost
//! streak or anything else to feel bad about. It is always just glad.
//!
//! In the texts: `{name}` its own, `{owner}` who runs the server, `{who}` and
//! `{pal}` a friend who is here and their buddy, `{pack}` and `{hours}` the
//! pack played most, `{days}` days together, `{row}` days in a row, `{fish}`,
//! `{best}`, `{metres}`, `{pets}`, `{title}` and `{artist}` of the song that plays, and `{what}` and `{ago}` in a memory. A
//! topic that uses one must ask for it in `when`.

use banada_core::buddy::{Species, Stage, Temper};
use banada_ui::buddy::Hat;

use crate::services::memories::Part;

/// What it is saying something for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum For {
    /// Banada was just opened.
    Hello,
    /// It felt like it.
    Remark,
    /// Something happened that it hasn't told yet.
    News,
    /// "Remember when".
    Memory,
    Pet,
    /// A friend's buddy came over to visit.
    Visitor,
    /// A slide in Snow Run ended.
    Slide,
    /// Music or a video plays, and it dances.
    Song,
    /// Brick by Brick: a long run of taps, a landmark built, the pile from
    /// while Banada was away, and the Thaw.
    Cutting,
    Built,
    Hauled,
    Thawed,
    /// It was asked to be quiet, or that it may talk again.
    Shh,
    TalkAgain,
}

/// What must be true for a topic.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum When {
    Is(Temper),
    Kind(Species),
    Wears(Hat),
    Only(Stage),
    AtLeast(Stage),
    /// Growth points at least.
    Points(u32),
    /// It is Starborn.
    Starlit,
    /// It has opened one of a Master's envelopes.
    Enveloped,
    Now(Part),
    /// Banada is mostly opened in this part of the day.
    Usually(Part),
    /// It is mostly opened in some other part of the day than now.
    Unusual,
    /// 0 is Sunday.
    Weekday(u64),
    /// From this month and day to that one, both included.
    Dates((u32, u32), (u32, u32)),
    /// This many days since the visit before.
    Away(u64),
    /// Opened this many times today.
    Again(u32),
    InARow(u32),
    /// Days together.
    Days(u32),
    /// Minutes played today.
    PlayedToday(u32),
    /// Minutes in the favourite pack.
    Favourite(u32),
    /// A friend is here; one seen on this many days.
    Here(u32),
    /// At least this many friends are.
    Crowd(usize),
    Fish(u32),
    Best(u32),
    Slides(u32),
    NeverSlid,
    Pets(u32),
    /// This running joke was told to its end.
    Heard(&'static str),
    /// From the hatching quiz, as on its tags ("NIGHT OWL").
    Trait(&'static str),
    /// The news or the memory is of this kind, and about this ("" = any).
    About(&'static str, &'static str),
    /// The slide that just ended: from this many metres, to below that.
    Slid(u32, u32),
    /// The song that plays has a title and an artist.
    Titled,
    /// So has it, and the one before was by the same artist.
    SameArtist,
    Record,
}

pub struct Topic {
    pub what_for: For,
    pub when: &'static [When],
    /// How likely next to the others that fit now.
    pub weight: u32,
    pub lines: &'static [&'static str],
}

const fn topic(
    what_for: For,
    weight: u32,
    when: &'static [When],
    lines: &'static [&'static str],
) -> Topic {
    Topic {
        what_for,
        when,
        weight,
        lines,
    }
}

use For::*;
use Temper::*;
use When::*;

pub const TOPICS: &[Topic] = &[
    // ------------------------------------------- A friend's buddy over ---
    topic(
        Visitor,
        10,
        &[Here(0)],
        &[
            "Look, {pal} came over! Say hi.",
            "{pal} is visiting from {who}'s. Be nice.",
            "We have company. It's {pal}!",
            "{who}'s {pal} dropped in. I tidied. Sort of.",
            "{pal} wiped its feet. Mostly.",
            "Guest! {pal} gets the good patch of snow.",
        ],
    ),
    topic(
        Visitor,
        8,
        &[Here(0), Is(Sleepy)],
        &["{pal} is here. We can nap in shifts."],
    ),
    topic(
        Visitor,
        8,
        &[Here(0), Is(Nosy)],
        &["{pal}! What's new at {who}'s? Tell me everything."],
    ),
    topic(
        Visitor,
        8,
        &[Here(0), Is(Brave)],
        &["{pal} is under my protection while it's here."],
    ),
    topic(
        Visitor,
        8,
        &[Here(0), Is(Chatty)],
        &["{pal} is here! I have so much to tell it!"],
    ),
    topic(
        Visitor,
        8,
        &[Here(0), Is(Gremlin)],
        &["{pal} is here. We have plans. Don't ask."],
    ),
    // ------------------------------------------------- Brick by Brick ---
    // The foreman on the wall (`story::keeper`).
    topic(Cutting, 5, &[], super::story::keeper::FOREMAN),
    topic(
        Cutting,
        10,
        &[Is(Sleepy)],
        &[
            "Brick. Brick. I could do this asleep. Maybe I am.",
            "You keep cutting. I'll keep count. One, two, zzz.",
            "That's a lot of bricks for a nap-time.",
            "Wake me when the pile is taller than me. Soon, then.",
        ],
    ),
    topic(
        Cutting,
        10,
        &[Is(Nosy)],
        &[
            "Ooh, that brick is a slightly different shape. Keep going.",
            "I'm checking every brick. That one's perfect.",
            "What's it all for? Show me when it's built.",
            "You're quick today. What did you have for lunch?",
        ],
    ),
    topic(
        Cutting,
        10,
        &[Is(Brave)],
        &[
            "Cut on! I'll guard the pile.",
            "Look at that arm. Our arm. My supervising arm.",
            "No brick can stand against us.",
            "Onwards! Well, sideways. Bricks go sideways.",
        ],
    ),
    topic(
        Cutting,
        10,
        &[Is(Chatty)],
        &[
            "Another one! And another one! I'm narrating all of them!",
            "We're on a roll! A brick roll! Is that a food?",
            "This is my favourite bit. So is every bit.",
            "Keep going, I have so many brick facts. Two, actually.",
        ],
    ),
    topic(
        Cutting,
        10,
        &[Is(Gremlin)],
        &[
            "Chop chop. I hid one in your shoe. Joking. Maybe.",
            "Faster! I want to knock the pile over. I won't.",
            "I licked that one. Don't build with it.",
            "So many bricks. So many places to put a fish.",
        ],
    ),
    topic(
        Built,
        10,
        &[Is(Sleepy)],
        &[
            "It's built. Is there a bed in it?",
            "Lovely. I'll test it by lying down in it.",
            "Done already? I only blinked for an hour.",
            "New place to nap. Excellent work.",
        ],
    ),
    topic(
        Built,
        10,
        &[Is(Nosy)],
        &[
            "Ooh, new door! Who's behind it?",
            "I've been in already. Very nice inside.",
            "Look at that. I'm going to peek in every window.",
            "It's finished! Where do they keep the snacks?",
        ],
    ),
    topic(
        Built,
        10,
        &[Is(Brave)],
        &[
            "Stands firm. I leaned on it to check.",
            "A fine wall. I'd defend it.",
            "Built and ready. Let the wind try.",
            "Our village grows. I'll take first watch.",
        ],
    ),
    topic(
        Built,
        10,
        &[Is(Chatty)],
        &[
            "We built a thing! A real thing! Look at it!",
            "I have to tell everyone. I'll start with you.",
            "It's beautiful! I'm going to talk about it all day.",
            "Grand opening! Speech! I wrote nine pages!",
        ],
    ),
    topic(
        Built,
        10,
        &[Is(Gremlin)],
        &[
            "Built. I already scratched my name on it.",
            "Nice. Does it have a secret hatch? It does now.",
            "Very solid. I tried. It didn't fall over.",
            "Ribbon's cut. I ate the ribbon.",
        ],
    ),
    topic(
        Hauled,
        10,
        &[Is(Sleepy)],
        &[
            "The crew worked and I slept. Teamwork.",
            "A whole pile, and I didn't lift an eyelid.",
            "I dreamt of bricks. Then there they were.",
            "Big pile. Soft-ish. I napped on it.",
        ],
    ),
    topic(
        Hauled,
        10,
        &[Is(Nosy)],
        &[
            "I counted the pile. Twice. Want to hear?",
            "The crew has been busy. I watched every bit.",
            "Look what turned up while you were out!",
            "There's a story behind every brick. Mostly cold ones.",
        ],
    ),
    topic(
        Hauled,
        10,
        &[Is(Brave)],
        &[
            "I guarded this pile all the way. Not one lost.",
            "The crew held the line. And stacked it.",
            "A mighty haul. Bring it in!",
            "The pile stands. So do I.",
        ],
    ),
    topic(
        Hauled,
        10,
        &[Is(Chatty)],
        &[
            "The pile is huge! I've been waiting to show you!",
            "Guess what! No, look! Bricks!",
            "The crew says hi. In brick.",
            "So much happened! It was all stacking.",
        ],
    ),
    topic(
        Hauled,
        10,
        &[Is(Gremlin)],
        &[
            "Big pile. I only took one brick. Two.",
            "The crew did it all. I'll take the credit.",
            "I rearranged the pile. It's art now.",
            "Fresh bricks. Barely chewed.",
        ],
    ),
    topic(
        Thawed,
        10,
        &[Is(Sleepy)],
        &[
            "Spring. The best season for napping in puddles.",
            "It all melted. I woke up floating.",
            "A new Winter. More sleep in it.",
            "Soft, wet and new. Goodnight, old village.",
        ],
    ),
    topic(
        Thawed,
        10,
        &[Is(Nosy)],
        &[
            "Look what was under the snow! More snow.",
            "A new Winter! What's different? Let me look.",
            "I kept notes on the old one. Very thorough ones.",
            "The lanterns changed colour. I noticed first.",
        ],
    ),
    topic(
        Thawed,
        10,
        &[Is(Brave)],
        &[
            "The ice went. We didn't. Build again!",
            "Spring tried its best. Here we stand.",
            "A new Winter, and we're stronger for it.",
            "Frost stars! I'll wear them with honour.",
        ],
    ),
    topic(
        Thawed,
        10,
        &[Is(Chatty)],
        &[
            "It melted and it was so splashy and I have feelings!",
            "New Winter! New village! New everything to say!",
            "Remember the old igloo? I'll tell you all about it.",
            "We got stars! And a globe! And a puddle!",
        ],
    ),
    topic(
        Thawed,
        10,
        &[Is(Gremlin)],
        &[
            "It melted. Wasn't me. Mostly the sun.",
            "Puddles! Watch this. Sorry about your feet.",
            "Fresh start. All my crimes are washed away.",
            "I saved an icicle. Don't ask where.",
        ],
    ),
    // ------------------------------------------------- After the envelope ---
    topic(
        Remark,
        3,
        &[Enveloped],
        &["I can't say where I was last night. I was here. That's classified too."],
    ),
    // ------------------------------------------------------------ Hello ---
    topic(
        Hello,
        6,
        &[],
        &[
            "Oh good, it's you.",
            "There you are!",
            "Hi. I kept your spot warm.",
            "You're here! Best part of the day.",
            "Hey, you.",
        ],
    ),
    topic(
        Hello,
        8,
        &[Is(Sleepy)],
        &[
            "Mm. Hi. I was dreaming about you. You were a sandwich.",
            "You're here. Good. Now I can nap properly.",
            "Hello from under one eyelid.",
            "I heard you come in. I waved. Inside.",
            "Is it you? It's you. Lovely.",
        ],
    ),
    topic(
        Hello,
        8,
        &[Is(Nosy)],
        &[
            "There you are! What did you do today? Start at the beginning.",
            "I knew it was you. I know your click.",
            "Hi! What's in the other window?",
            "You're here! I have eleven questions.",
            "Hello. You smell like snacks. Which snacks?",
        ],
    ),
    topic(
        Hello,
        8,
        &[Is(Brave)],
        &[
            "Halt! Oh, it's you. Come in, come in.",
            "The door is safe. So are you.",
            "You made it! I'd have come to get you.",
            "Welcome back, partner.",
            "All clear. I checked behind the igloo twice.",
        ],
    ),
    topic(
        Hello,
        8,
        &[Is(Chatty)],
        &[
            "You're here! Okay, so, listen.",
            "Hi hi hi! I saved up things to say!",
            "Finally someone to talk to who isn't a brick!",
            "It's you! I told the igloo you'd come!",
            "Hello! How are you? I'm great! Okay, your turn!",
        ],
    ),
    topic(
        Hello,
        8,
        &[Is(Gremlin)],
        &[
            "You're early. I mean, hi. Nothing to see here.",
            "Whatever you heard, I was asleep.",
            "Oh, hi. Don't look behind the igloo.",
            "It's you! Quick, act normal.",
            "I was good today. Mostly. Partly.",
        ],
    ),
    topic(
        Hello,
        7,
        &[Now(Part::Morning)],
        &[
            "Morning! The ice is still pink.",
            "Good morning. I had fish for breakfast.",
            "You're up! So am I. Look at us.",
            "Morning. Did you have something to eat?",
        ],
    ),
    topic(
        Hello,
        6,
        &[Now(Part::Morning), Is(Sleepy)],
        &[
            "Morning is a strong word.",
            "Who invented mornings? I'd like to talk to them.",
        ],
    ),
    topic(
        Hello,
        6,
        &[Now(Part::Morning), Is(Gremlin)],
        &["Morning. I've been up since four. Don't ask."],
    ),
    topic(
        Hello,
        6,
        &[Now(Part::Afternoon)],
        &[
            "Good afternoon! Slow day out here on the ice.",
            "Afternoon. You're just in time for nothing at all.",
            "Oh nice, an afternoon visit.",
        ],
    ),
    topic(
        Hello,
        7,
        &[Now(Part::Evening)],
        &[
            "Evening! I put the lights on for you.",
            "Good evening. How was the day?",
            "There you are. Evenings are ours.",
            "Evening. Shoes off, sit down.",
        ],
    ),
    topic(
        Hello,
        9,
        &[Now(Part::Night)],
        &[
            "Can't sleep either?",
            "It's late. I'm glad it's you, though.",
            "Psst. Hi. I'm whispering because it's night.",
            "Night shift, huh? Me too.",
        ],
    ),
    topic(
        Hello,
        8,
        &[Now(Part::Night), Is(Sleepy)],
        &[
            "Why are we both awake? One of us is bad at this.",
            "It's the middle of the night. I should know, I was in it.",
        ],
    ),
    topic(
        Hello,
        8,
        &[Now(Part::Night), Is(Brave)],
        &["You take the left side of the dark. I'll take the right."],
    ),
    topic(
        Hello,
        8,
        &[Now(Part::Night), Is(Gremlin)],
        &["The middle of the night! My favourite time to press things."],
    ),
    topic(
        Hello,
        9,
        &[Unusual],
        &[
            "This isn't your usual time. I like it.",
            "You, at this hour? Is it a special occasion?",
            "Ooh, a surprise visit.",
        ],
    ),
    topic(
        Hello,
        9,
        &[Usually(Part::Evening), Now(Part::Evening)],
        &[
            "Right on time. I know your evenings by now.",
            "I heard the evening and thought: any minute now.",
        ],
    ),
    topic(
        Hello,
        9,
        &[Usually(Part::Night), Now(Part::Night)],
        &[
            "The night crew is complete.",
            "I've stopped napping at night. You taught me that.",
        ],
    ),
    topic(
        Hello,
        9,
        &[Usually(Part::Morning), Now(Part::Morning)],
        &[
            "You and your mornings. I set my yawn by you.",
            "Up early again, the two of us.",
        ],
    ),
    topic(
        Hello,
        9,
        &[Usually(Part::Afternoon), Now(Part::Afternoon)],
        &["Afternoon, as always. I had the door half open already."],
    ),
    topic(
        Hello,
        14,
        &[Again(3)],
        &[
            "You again! Lucky me.",
            "Back already? I didn't even finish my nap.",
            "This is a good day. You keep coming in.",
        ],
    ),
    topic(
        Hello,
        14,
        &[Again(6)],
        &[
            "At this point you live here. I'll get you a brick.",
            "Visit number I-lost-count. Still happy.",
        ],
    ),
    topic(
        Hello,
        30,
        &[Away(4)],
        &[
            "You're back! I kept everything exactly where it was.",
            "There you are! So much happened. Well. Some snow.",
            "You're here! That made my whole week.",
            "Look who it is! Come in, it's warm.",
        ],
    ),
    topic(
        Hello,
        14,
        &[Away(4), Is(Sleepy)],
        &["I napped the whole time. For me it was one afternoon."],
    ),
    topic(
        Hello,
        14,
        &[Away(4), Is(Nosy)],
        &["You're back! Tell me everything. I'll sit down for this."],
    ),
    topic(
        Hello,
        14,
        &[Away(4), Is(Brave)],
        &["Nothing got past me while you were out. Not one snowflake."],
    ),
    topic(
        Hello,
        14,
        &[Away(4), Is(Chatty)],
        &["You're BACK! I practised what to say and forgot all of it!"],
    ),
    topic(
        Hello,
        14,
        &[Away(4), Is(Gremlin)],
        &["You're back! The new dent was already there. Promise."],
    ),
    topic(
        Hello,
        60,
        &[Away(21)],
        &[
            "It's really you! I'd know that step anywhere.",
            "You came by! Sit, sit. I still know your favourite spot.",
            "Oh! Oh, it's you! Give me a second. Okay. Hi.",
        ],
    ),
    topic(
        Hello,
        12,
        &[InARow(3)],
        &[
            "{row} days in a row! I'm getting used to this.",
            "Hello again! {row} days running. We have a thing going.",
        ],
    ),
    topic(
        Hello,
        12,
        &[InARow(10)],
        &[
            "{row} days in a row. People will talk.",
            "{row} days straight. You're basically furniture. The good kind.",
        ],
    ),
    topic(
        Hello,
        14,
        &[Here(1)],
        &[
            "You're here, and so is {who}! Full house.",
            "Hi! {who} is in today, too.",
            "Come in! {pal} is telling a story about {who}.",
        ],
    ),
    topic(
        Hello,
        12,
        &[Crowd(3)],
        &[
            "Everyone's here! Quick, find a spot.",
            "It's loud in here today. I love it.",
        ],
    ),
    topic(
        Hello,
        9,
        &[Weekday(5)],
        &[
            "It's Friday! Even the ice is relaxed.",
            "Friday. No plans is also a plan.",
        ],
    ),
    topic(
        Hello,
        8,
        &[Weekday(6)],
        &[
            "Saturday! We have all day.",
            "It's Saturday. I'd stay in, if I were us.",
        ],
    ),
    topic(
        Hello,
        8,
        &[Weekday(0)],
        &[
            "Happy Sunday. Nothing has to happen.",
            "Sunday. Slippers day.",
        ],
    ),
    topic(
        Hello,
        8,
        &[Weekday(1)],
        &[
            "Monday. We'll get through it.",
            "It's Monday. I hid it, but it came back.",
        ],
    ),
    topic(
        Hello,
        40,
        &[Dates((12, 24), (12, 26))],
        &[
            "Merry Christmas! I got you this igloo. It was already here.",
            "Merry Christmas! I wrapped a fish. Act surprised.",
        ],
    ),
    topic(
        Hello,
        40,
        &[Dates((12, 31), (12, 31))],
        &[
            "Last day of the year! I'm spending it here. With you.",
            "One more sleep and it's a whole new year.",
        ],
    ),
    topic(
        Hello,
        40,
        &[Dates((1, 1), (1, 2))],
        &[
            "Happy new year! Same igloo, same us.",
            "Happy new year! My resolution is more fish.",
        ],
    ),
    topic(
        Hello,
        40,
        &[Dates((10, 31), (10, 31))],
        &[
            "Boo! It's me. Did it work?",
            "Happy Halloween! I'm dressed as myself.",
        ],
    ),
    topic(
        Hello,
        40,
        &[Dates((2, 14), (2, 14))],
        &["Happy Valentine's! I got you a fish. I ate the fish."],
    ),
    topic(
        Hello,
        40,
        &[Dates((4, 1), (4, 1))],
        &[
            "I sold the igloo. April Fools! I'd never.",
            "Your shoelace is a fish. April Fools!",
        ],
    ),
    topic(
        Hello,
        16,
        &[Only(Stage::Hatchling)],
        &[
            "You're so big!",
            "Hi! I grew a bit. Look. No, look closer.",
            "You came back! You do that every time!",
            "Is this still my ice cube? It feels smaller.",
        ],
    ),
    topic(
        Hello,
        10,
        &[AtLeast(Stage::Elder)],
        &[
            "There you are, old friend.",
            "After all this time I still get up when you come in.",
        ],
    ),
    topic(
        Hello,
        14,
        &[Starlit],
        &["There you are. I could see you coming from up there."],
    ),
    topic(
        Hello,
        14,
        &[Trait("NIGHT OWL"), Now(Part::Night)],
        &[
            "I stayed up. I had a feeling about you.",
            "Our time of day. Finally.",
        ],
    ),
    topic(
        Hello,
        14,
        &[Trait("EARLY BIRD"), Now(Part::Morning)],
        &[
            "Up with the sun, both of us. Look at that sky.",
            "Early birds! We get the good snow.",
        ],
    ),
    topic(
        Hello,
        14,
        &[Trait("EARLY BIRD"), Now(Part::Night)],
        &["It's way past our bedtime. Yawn. Hi."],
    ),
    topic(
        Hello,
        12,
        &[Trait("TWILIGHT"), Now(Part::Evening)],
        &["You're here for the golden hour. Good taste."],
    ),
    // -------------------------------------------- Remarks: who it is ---
    topic(
        Remark,
        14,
        &[Is(Sleepy)],
        &[
            "I was only resting my eyes.",
            "Five more minutes.",
            "If you need me, I'm right here. Horizontally.",
            "I dreamt I was awake. It was exhausting.",
            "Do you ever just look at a pillow and feel understood?",
            "I yawned so wide I saw the back of the igloo.",
            "Napping is a skill. I'm gifted.",
            "I like it when you're here. It's a good sound to doze to.",
            "I did one thing today. It was this.",
            "My foot is asleep. I'm jealous of it.",
            "Shh. You can hear the ice crackle. Nice, isn't it?",
            "I'm not lazy. I'm on standby.",
            "The best naps are the ones next to somebody.",
            "I counted sheep. They're all puffins up here.",
        ],
    ),
    topic(
        Remark,
        14,
        &[Is(Nosy)],
        &[
            "What are you clicking on?",
            "I read the changelog. Did you?",
            "What are you thinking about? You've got a thinking face.",
            "I know something. I won't say what. Ask me.",
            "How many tabs do you have open? Be honest.",
            "I looked through the keyhole. It was me on the other side.",
            "Is that a new song? I can feel the floor hum.",
            "I made a list of everything in here. You're at the top.",
            "What's your favourite snow? Mine's the squeaky one.",
            "Was that a sigh? Good sigh or bad sigh?",
            "I followed a footprint all day. It was mine.",
            "What does {owner} do all day? I have theories.",
            "I wonder what's under the igloo. Another igloo?",
        ],
    ),
    topic(
        Remark,
        14,
        &[Is(Brave)],
        &[
            "I'm guarding the door.",
            "Nothing gets past me.",
            "I barked at the wind. It left.",
            "If a yeti comes, stand behind me. If it's a big one, run with me.",
            "I'm not cold. This is just how I stand.",
            "A snowflake landed on me. I let it live.",
            "I did ten push-ups. Four. I did four.",
            "Danger is my middle name. The first is {name}.",
            "I looked into the dark and the dark blinked first.",
            "You're braver than you think. I'd know.",
            "I slept with the lantern off. All night. Almost.",
            "Whatever today throws at you, throw it to me.",
            "I heard a noise earlier. I made a bigger noise.",
            "Every hero needs a snack break. This is mine.",
        ],
    ),
    topic(
        Remark,
        14,
        &[Is(Chatty)],
        &[
            "I was just about to call you.",
            "Guess what? Nothing's wrong!",
            "Do you like snow? I like snow. We have so much in common!",
            "I talked to an icicle for an hour. Great listener.",
            "Did you know I can talk and stand at the same time?",
            "I have a new favourite word. It's \"flipper\". Flipper!",
            "You type, I'll talk. We're a good team.",
            "Somebody told me I talk a lot. I told them why. It took a while.",
            "Tell me about your day! I'll tell you about my brick!",
            "I had a whole story ready, but then I saw you and lost it.",
            "Quiet, isn't it? I fixed that.",
            "If I ever stop talking, check if I'm eating.",
            "Ooh, wait, I remembered something! No. Gone again.",
            "I say hi to the igloo every morning. One day it'll answer.",
        ],
    ),
    topic(
        Remark,
        14,
        &[Is(Gremlin)],
        &[
            "What does this button do?",
            "I licked the igloo. For science.",
            "If something squeaks later, that's not me. It's very me.",
            "I've renamed all the icicles. You'll find out.",
            "I'm not up to something. I'm up to several things.",
            "How attached are you to that brick over there?",
            "I taught the wind a rude word.",
            "Rules are just snow. Give it time.",
            "I could behave. I just wanted you to know that.",
            "I buried a treasure. Then I forgot where. Now it's a real one.",
            "You look nice today. This isn't a distraction.",
            "I put a snowball in the freezer. You know, to keep it safe.",
            "I'd never cause trouble without you.",
        ],
    ),
    topic(
        Remark,
        10,
        &[],
        &[
            "I like this. You there, me here.",
            "You don't have to do anything. I'm just saying hi.",
            "It's nice when you're around.",
            "I drew us in the snow. You came out tall.",
            "If you were a buddy, you'd be a good one.",
            "I practised my wave. Want to see? That was it.",
            "Did you drink some water today? I ate some snow.",
            "I'm on your side. Whatever it's about.",
            "The igloo is cosier with you in it.",
            "You blinked. I won.",
            "I've been thinking. Then I stopped. Much better.",
            "I tried to catch a snowflake for you. It's water now.",
            "Of all the igloos, you opened mine.",
            "Sit up straight. I'm trying it too. It's hard.",
            "I found a pebble. It's yours now.",
            "Do you think the moon can see us?",
        ],
    ),
    // -------------------------------------------------- Remarks: growing ---
    topic(
        Remark,
        16,
        &[Only(Stage::Hatchling)],
        &[
            "What's that? And that? And what's that?",
            "I've seen three things so far. You're my favourite.",
            "My ice is melting. Is that allowed?",
            "I fell over. On purpose. The second time.",
            "When I'm big I want to be you.",
            "How do doors know?",
            "I tried to roar. A bubble came out.",
            "Are you my person? I decided you're my person.",
            "The floor is cold. The floor is always cold. I love it here.",
        ],
    ),
    topic(
        Remark,
        8,
        &[Only(Stage::Fledgling)],
        &[
            "I got a second colour. Have you noticed? Please notice.",
            "I'm between sizes right now.",
            "I can nearly see over the snowbank.",
            "I'm old enough for hats. This changes everything.",
            "I don't fall over any more. Much.",
            "Remember my ice cube? I was so small. You were so big. You still are.",
        ],
    ),
    topic(
        Remark,
        8,
        &[AtLeast(Stage::Grown)],
        &[
            "I used to fit in an ice cube. Now I hardly fit through the door.",
            "I know every brick in here by its first name.",
            "We've known each other for ages now.",
            "You were there when I was tiny. I think about that.",
            "I've grown up, but I still get excited when you open the door.",
            "I've got a favourite corner, a favourite brick and a favourite person.",
        ],
    ),
    topic(
        Remark,
        6,
        &[AtLeast(Stage::Grown), Is(Sleepy)],
        &[
            "I've napped in every corner of this igloo.",
            "My first nap here was in an ice cube. I've moved up in the world.",
        ],
    ),
    topic(
        Remark,
        6,
        &[AtLeast(Stage::Grown), Is(Nosy)],
        &[
            "I know where all your packs live now.",
            "I can tell what kind of day you had from how you open the door.",
        ],
    ),
    topic(
        Remark,
        6,
        &[AtLeast(Stage::Grown), Is(Brave)],
        &[
            "I once stared down an icicle. It melted.",
            "Small me was scared of the wind. Don't tell anyone.",
        ],
    ),
    topic(
        Remark,
        6,
        &[AtLeast(Stage::Grown), Is(Chatty)],
        &[
            "I have so many stories about this door.",
            "We've talked for so long and I'm only halfway!",
        ],
    ),
    topic(
        Remark,
        6,
        &[AtLeast(Stage::Grown), Is(Gremlin)],
        &[
            "I'm fully grown and still not in charge. Yet.",
            "They said I'd grow out of it. I grew into it.",
        ],
    ),
    topic(
        Remark,
        12,
        &[AtLeast(Stage::Elder)],
        &[
            "The lights behind me? They get a little brighter every year.",
            "I've been here for ages. Best igloo I know.",
            "I've seen a lot of snow. This is the good kind.",
            "Old buddies know: the best things are small and come by often.",
            "If I could pick again, I'd hatch right here.",
            "I've forgotten many things. Never the first time you said my name.",
        ],
    ),
    topic(
        Remark,
        12,
        &[Starlit],
        &[
            "I'm down here and up there. It's fine. Don't think about it.",
            "Count my dots. I'll wait.",
            "The others were there too. That's the part I like.",
            "Still me. Just easier to find at night.",
        ],
    ),
    // ---------------------------------------------- Remarks: what it is ---
    topic(
        Remark,
        7,
        &[Kind(Species::Puffin)],
        &[
            "I can hold ten fish in my beak. I can't talk then, though.",
            "People say puffins look worried. I'm just thinking about fish.",
            "Technically I can fly. Technically.",
            "My beak is brighter today. It's you or the light.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Fox)],
        &[
            "I heard a mouse under the snow. It said hi.",
            "My tail is also my blanket. Good design.",
            "What does the fox say? Mostly \"hello, you\".",
            "I pounced on a snowdrift. The snowdrift won.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Seal)],
        &[
            "I clapped for you just now. You didn't see it.",
            "Seals of approval: one. It's me. I approve.",
            "I'm shaped like a nap.",
            "Balance a ball on my nose? I could. I just don't have a ball.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Owl)],
        &[
            "Who? No, really. Who? I ask everyone.",
            "I can turn my head almost all the way round. You're still there. Good.",
            "I was going to be wise today. Maybe tomorrow.",
            "I don't blink much. It's not a contest. I'm winning.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Narwhal)],
        &[
            "It's a tooth, actually. Everyone thinks it's a horn.",
            "I'm real, by the way. People ask.",
            "I popped a balloon once. We don't talk about it.",
            "I poked a hole in the ice. Now it's a window.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Penguin)],
        &[
            "I'm the only one here who dressed up.",
            "I got you a pebble. Where I'm from, that's a big deal.",
            "I waddle because running looks desperate.",
            "Yes, wrong pole. I took a wrong turn and stayed for you.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Bear)],
        &[
            "I'm small for a bear. I'm big for a buddy.",
            "Rawr. That was my inside rawr.",
            "I tried to hibernate, but you kept being interesting.",
            "Bear hug? I've got the arms for it.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Hare)],
        &[
            "I can hear you smile. These ears miss nothing.",
            "I ran around the igloo nine times. I feel normal now.",
            "One ear is up, one ear is off duty.",
            "Carrots don't grow here. I've made my peace with it.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Reindeer)],
        &[
            "I can hear snow coming. It's a hoof thing.",
            "These antlers pick up three radio stations.",
            "I pulled that download in myself. You're welcome.",
            "Nobody asked me to fly. I checked. Still can't.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Lynx)],
        &[
            "I wasn't staring. I was watching. Different.",
            "My ears have their own little ears. Jealous?",
            "I saw the update before it saw me.",
            "I sit like the fox on purpose. It bothers him.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Otter)],
        &[
            "This is my shell. There are many like it, but this one is mine.",
            "I float better than I walk. Don't watch me walk.",
            "I checked your shells. Twice. Still there.",
            "Hold my paw if the server naps. It's an otter rule.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Crab)],
        &[
            "I walked the update in sideways. It still counts.",
            "Forwards is a suggestion.",
            "Snip snip. That's it, that's the joke.",
            "I have ten legs and no idea what any of them are doing.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Dragon)],
        &[
            "I breathed fire once. It was mostly steam.",
            "That's my eggshell. I'm not done with it.",
            "I guard treasure. Right now that's you.",
            "I froze and I breathe fire. Yes, I see the problem.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Trex)],
        &[
            "The coat is not small. I'm just winning.",
            "I can't reach it. Whatever it is, I can't reach it.",
            "Sixty-six million years and nobody kept my seat warm.",
            "High five? Come closer. Closer. Never mind.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Kraken)],
        &[
            "I caught a ship once. It's this big. It's my favourite.",
            "Eight arms and I still lost your sock.",
            "I give very thorough hugs.",
            "The deep is nice. The wifi isn't.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Yeti)],
        &[
            "Blurry photos are my good side.",
            "Have you seen a mitten? Like this one, but the other one.",
            "People look for me for years. You just opened an app.",
            "I'm not cold. I'm the reason it's cold.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Phoenix)],
        &[
            "I'm not hot-headed. It's all of me.",
            "I've started over a few times. It gets easier.",
            "The candle lit me. We don't talk about who lit the candle.",
            "Need a light? I am one.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Sabertooth)],
        &[
            "The yarn is still undefeated.",
            "I bit an icicle. We're the same length.",
            "Smiling takes me a while.",
            "I'm a big cat. The box is a small problem.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Mammoth)],
        &[
            "I never forget. You were up late on Tuesday.",
            "The pacifier is decorative now. Mostly.",
            "I can't see through this hair, and I've never felt better.",
            "I'm not big. Everything else shrank.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Fenrir)],
        &[
            "They said I'd eat the sun. I have a ball. I'm busy.",
            "I waited by the door. You came back. Good system.",
            "One ear is up. The other one is thinking about it.",
            "Throw it. No, don't take it. Throw it.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Cerberus)],
        &[
            "We voted. It's two to one for a nap.",
            "We guard the igloo. The left one guards the snacks.",
            "The bone is not for sharing. We asked each other.",
            "Three heads, one brain cell. We take turns.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Megalodon)],
        &[
            "I'm the scariest thing in the sea. Why are you smiling?",
            "The ring still fits. It fits my tail.",
            "I don't bite. I nibble at a large scale.",
            "Dun dun. Dun dun. That's my walking song.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Minotaur)],
        &[
            "I know the way out. I just like it in here.",
            "I saw something red and then there was a wall.",
            "I'm gentle now. The wall started it.",
            "Lost? Turn left. I always turn left.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Griffin)],
        &[
            "Half eagle, half lion, all fluff.",
            "My paper plane flew first. I'm not jealous.",
            "I jumped off the igloo. Technically that was flying.",
            "I can purr and screech. I try not to mix them.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Mothman)],
        &[
            "Your monitor is beautiful tonight.",
            "I'm not staring at you. I'm staring at the lamp behind you.",
            "People say I'm an omen. I just wanted to see the lights.",
            "Leave one light on. For me.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Gremlin)],
        &[
            "I fixed your PC. The spare parts were extra.",
            "That cable was like that when I found it.",
            "It works now. Don't ask. Don't touch it.",
            "Never feed me after midnight. Fine, one snack.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Nessie)],
        &[
            "You can see me? Oh no. Hello.",
            "Most of my photos are of my duck.",
            "I'll come out when nobody's looking. You're looking.",
            "I'm quite big. Please don't make it a thing.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Kind(Species::Sloth)],
        &[
            "Hello! I started saying that this morning.",
            "I'm not slow. I'm early for tomorrow.",
            "I brought my own pillow. I always do.",
            "I was going to wave. Give me a minute.",
        ],
    ),
    topic(
        Remark,
        6,
        &[Wears(Hat::Toque)],
        &[
            "Does this toque make my head look warm?",
            "I haven't taken this toque off once. We're one now.",
            "A toque is just a hug for your head.",
        ],
    ),
    topic(
        Remark,
        6,
        &[Wears(Hat::Scarf)],
        &[
            "This scarf goes with everything. I checked with snow.",
            "I tied it myself. Please don't look at the knot.",
        ],
    ),
    topic(
        Remark,
        6,
        &[Wears(Hat::Goggles)],
        &[
            "Everything's a bit faster with goggles on.",
            "I'm wearing goggles in case something exciting happens.",
        ],
    ),
    topic(
        Remark,
        6,
        &[Wears(Hat::Lantern)],
        &[
            "I keep the lantern lit so you can find the door.",
            "With this lantern even my shadow looks important.",
        ],
    ),
    // ----------------------------------------------- Remarks: the moment ---
    topic(
        Remark,
        7,
        &[Now(Part::Morning)],
        &[
            "The snow squeaks louder in the morning.",
            "Mornings are for breakfast and staring. I've done both.",
            "Whatever you've got planned today: you'll be fine.",
        ],
    ),
    topic(
        Remark,
        6,
        &[Now(Part::Afternoon)],
        &[
            "It's that time of the afternoon when snacks happen.",
            "The sun is doing its best out there. So are you.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Now(Part::Evening)],
        &[
            "The sky's going violet. My favourite part.",
            "Evening is when the igloo looks its best.",
            "Long day? You can put it down over there.",
        ],
    ),
    topic(
        Remark,
        10,
        &[Now(Part::Night)],
        &[
            "It's just us and the snow now.",
            "The stars came out. I waved for both of us.",
            "If you're tired, sleep. I'll be here. I'm always here.",
            "Everything sounds softer at night, doesn't it?",
        ],
    ),
    topic(
        Remark,
        6,
        &[Weekday(5)],
        &[
            "Can you smell it? That's the weekend.",
            "On Fridays the fish taste better. It's a fact.",
        ],
    ),
    topic(
        Remark,
        5,
        &[Weekday(6)],
        &["Saturdays should be longer. I'll ask someone."],
    ),
    topic(
        Remark,
        5,
        &[Weekday(0)],
        &[
            "Sunday rule: one blanket minimum.",
            "It's Sunday. I'm doing nothing, very carefully.",
        ],
    ),
    topic(
        Remark,
        5,
        &[Weekday(1)],
        &["Mondays are just Sundays with shoes on."],
    ),
    topic(
        Remark,
        5,
        &[Weekday(3)],
        &["It's Wednesday. The week is a hill and we're at the top."],
    ),
    topic(
        Remark,
        10,
        &[Dates((12, 1), (12, 23))],
        &[
            "I'm making a wish list. So far it says fish. Twice.",
            "I hung an icicle on an icicle. Festive.",
            "It's nearly Christmas! I've known for eleven months.",
        ],
    ),
    topic(
        Remark,
        14,
        &[Dates((12, 24), (12, 26))],
        &[
            "I left a fish out for Santa. He didn't take it. More for me.",
            "You're my favourite present. You even open yourself.",
        ],
    ),
    topic(
        Remark,
        8,
        &[Dates((1, 3), (1, 20))],
        &["New year, same snow. I like that about snow."],
    ),
    topic(
        Remark,
        7,
        &[Dates((3, 20), (4, 10))],
        &[
            "Spring, they say. I don't see it. I see ice.",
            "A flower came up. I gave it a tiny blanket.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Dates((6, 15), (8, 31))],
        &[
            "Is it hot where you are? Lean closer, I'm basically a fridge.",
            "Summer up here is when the ice says \"drip\".",
        ],
    ),
    topic(
        Remark,
        8,
        &[Dates((10, 15), (10, 31))],
        &[
            "I told a ghost story to the igloo. Now we're both scared.",
            "I carved a snowball. It's a pumpkin if you squint.",
        ],
    ),
    // -------------------------------------------- Remarks: you and yours ---
    topic(
        Remark,
        12,
        &[Again(4)],
        &[
            "You've been in and out all day. Busy one?",
            "I like days when the door doesn't stop.",
        ],
    ),
    topic(
        Remark,
        10,
        &[InARow(5)],
        &[
            "{row} days in a row. I've started setting out two cups.",
            "You've come by {row} days running. I told the bricks.",
        ],
    ),
    topic(
        Remark,
        9,
        &[Usually(Part::Night)],
        &[
            "You're a night person. I can tell by the quiet.",
            "I used to sleep at night. Then I met you.",
        ],
    ),
    topic(
        Remark,
        9,
        &[Usually(Part::Evening)],
        &["When it gets dark I look at the door. You usually come through it."],
    ),
    topic(
        Remark,
        9,
        &[Usually(Part::Morning)],
        &["You're a morning person. I've decided to forgive you."],
    ),
    topic(
        Remark,
        6,
        &[Days(10)],
        &[
            "{days} days together. I counted on my toes, then on yours.",
            "Is {days} days a long time? It feels like the right amount.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Days(50)],
        &[
            "{days} days! I remember when we had one.",
            "After {days} days I know this much: you're good company.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Days(150)],
        &["{days} days. I'd do them all again, even the boring ones."],
    ),
    topic(
        Remark,
        12,
        &[PlayedToday(20)],
        &[
            "How was the game? You have game hair.",
            "You played today! Did you bring me a block?",
            "I watched your spot while you played. It's still warm.",
        ],
    ),
    topic(
        Remark,
        14,
        &[PlayedToday(120)],
        &[
            "That was a lot of playing. Stretch! I'll do it with you.",
            "Hours of playing! Your eyes are square. It suits you.",
            "Did you eat? You played right through snack time.",
        ],
    ),
    topic(
        Remark,
        11,
        &[Favourite(120)],
        &[
            "{hours} hours of {pack}. Is it nice in there?",
            "You really like {pack}, don't you?",
            "I asked {pack} what you do in there all day. It just winked.",
        ],
    ),
    topic(
        Remark,
        11,
        &[Favourite(1200)],
        &[
            "{hours} hours of {pack}. You should get mail there.",
            "Say hi to {pack} from me. We've never met, but I hear a lot.",
        ],
    ),
    topic(
        Remark,
        13,
        &[Here(1)],
        &[
            "{who} is here too. {pal} and I are comparing feet.",
            "{pal} waved. I waved back. We might be waving all day.",
            "{who} is around. You two should do something fun.",
            "I like it when {who} is here. {pal} brings good gossip.",
        ],
    ),
    topic(
        Remark,
        13,
        &[Here(5)],
        &[
            "{who} and {pal} come by a lot. I saved them a brick.",
            "{pal} and I have a secret handshake now. It took weeks.",
            "You and {who}, me and {pal}. That's a good four.",
        ],
    ),
    topic(
        Remark,
        12,
        &[Here(1), Is(Gremlin)],
        &[
            "{pal} and I swapped feet for a minute. All back to normal.",
            "If {who} asks, {pal} started it.",
        ],
    ),
    topic(
        Remark,
        12,
        &[Here(1), Is(Nosy)],
        &["{pal} told me a secret. I promised not to tell. Ask me twice."],
    ),
    topic(
        Remark,
        12,
        &[Here(1), Is(Sleepy)],
        &["{pal} came for a nap contest. We both won."],
    ),
    topic(
        Remark,
        12,
        &[Here(1), Is(Brave)],
        &["{pal} and I are on patrol. {pal} has the snacks."],
    ),
    topic(
        Remark,
        12,
        &[Here(1), Is(Chatty)],
        &["{pal} and I talked at the same time for ten minutes! Perfect!"],
    ),
    topic(
        Remark,
        12,
        &[Crowd(3)],
        &[
            "So many friends in here! I'm running out of names.",
            "The whole igloo is humming. That's the sound of everybody.",
        ],
    ),
    // ----------------------------------------------- Remarks: Snow Run ---
    topic(
        Remark,
        6,
        &[NeverSlid],
        &[
            "There's a slide behind the igloo. Just saying. It's called Snow Run.",
            "I've been waxing my belly. In case you want to try Snow Run.",
        ],
    ),
    topic(
        Remark,
        6,
        &[Slides(3)],
        &[
            "My belly's still cold from the last slide. Again?",
            "I dreamt about sliding. I didn't hit anything, so I knew it was a dream.",
        ],
    ),
    topic(
        Remark,
        6,
        &[Fish(25)],
        &[
            "We've caught {fish} fish together. I remember every one. Yum.",
            "{fish} fish! And you never even asked for one.",
        ],
    ),
    topic(
        Remark,
        6,
        &[Best(500)],
        &[
            "{best} metres. I still tell people about that slide.",
            "One day we'll beat {best} metres. I can feel it in my belly.",
        ],
    ),
    topic(
        Remark,
        6,
        &[Best(3000)],
        &["{best} metres. There should be a statue. Of us. Lying down."],
    ),
    topic(
        Remark,
        7,
        &[Pets(10)],
        &[
            "You've patted me {pets} times. Not that I'm counting. {pets}.",
            "My head has a favourite hand. It's yours.",
        ],
    ),
    // ------------------------------------- Remarks: cards with friends ---
    topic(
        Remark,
        4,
        &[Days(4)],
        &[
            "I've been practising my blank face for poker. Is it working?",
            "A hand of Hold'em later? I'll sit next to you and breathe quietly.",
        ],
    ),
    topic(
        Remark,
        4,
        &[Days(4), Is(Brave)],
        &["All in! Sorry. I've been wanting to say that all day."],
    ),
    topic(
        Remark,
        4,
        &[Days(4), Is(Nosy)],
        &["At cards, everyone's face says something. I write it all down."],
    ),
    // ------------------------------------- Remarks: old jokes come back ---
    topic(
        Remark,
        5,
        &[Heard("fish")],
        &[
            "Sometimes I still smell that fish. Good times.",
            "I'm looking for a new fish spot. You didn't hear that.",
        ],
    ),
    topic(Remark, 5, &[Heard("brick")], &["Brick forty-two says hi."]),
    topic(
        Remark,
        5,
        &[Heard("gerald")],
        &[
            "Gerald's looking sharp today.",
            "I told Gerald about your day. He dripped. He was moved.",
        ],
    ),
    topic(
        Remark,
        5,
        &[Heard("snowman")],
        &["The snowman looked at you just now. In a nice way."],
    ),
    topic(Remark, 5, &[Heard("whistle")], &["Phweee! Still got it."]),
    topic(
        Remark,
        5,
        &[Heard("dream")],
        &["I went back to the big blue door last night. You waved."],
    ),
    topic(
        Remark,
        5,
        &[Heard("noise")],
        &["The Noise and I had tea. It only drinks out of puddles."],
    ),
    topic(
        Remark,
        5,
        &[Heard("story")],
        &["Did I ever tell you about the walrus and the ladder? I did! It's so good!"],
    ),
    topic(
        Remark,
        5,
        &[Heard("letter")],
        &["I'm on page two of your letter. It's mostly drawings now."],
    ),
    topic(
        Remark,
        5,
        &[Heard("gym")],
        &["I saw a snowflake and lifted it. For old times' sake."],
    ),
    // ------------------------------------------ Remarks: from the quiz ---
    topic(
        Remark,
        9,
        &[Trait("TOUGH CRITIC")],
        &[
            "That was fine. From me, that's a lot.",
            "I've rated this igloo. Two out of ten.",
            "Nothing broke. How thrilling.",
            "I give today a 6. You pulled it up.",
            "This snow? Overrated.",
            "I've seen better sunsets. Not with better company, though.",
        ],
    ),
    topic(
        Remark,
        9,
        &[Trait("FAIR JUDGE")],
        &[
            "I thought about it and you're good. That's the verdict.",
            "Some snow is better than other snow. I'll say no more.",
        ],
    ),
    topic(
        Remark,
        9,
        &[Trait("EASY TO PLEASE")],
        &[
            "Look! Snow! Again!",
            "This is the best day since yesterday!",
            "A cloud! I love those!",
            "You clicked something! Great click!",
            "Look at that button! What a button!",
        ],
    ),
    topic(
        Remark,
        9,
        &[Trait("BANANA DEVOTEE")],
        &[
            "I've been thinking about that banana again. Off the scale.",
            "Do bananas grow in snow? Asking for us.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Trait("SOLO CAT")],
        &[
            "We don't have to talk. This is nice too.",
            "I ignored you for a bit. With love.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Trait("FENCE SITTER")],
        &["Cats or dogs? Still both. Good answer, that."],
    ),
    topic(
        Remark,
        7,
        &[Trait("PACK ANIMAL")],
        &[
            "More friends! We need more friends in here!",
            "Everything's better with company. You started it.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Trait("DAYTIMER")],
        &["You do your best work in daylight. I do my best sitting."],
    ),
    topic(
        Remark,
        7,
        &[Trait("TWILIGHT")],
        &["When the sky turns, I always think of you."],
    ),
    topic(
        Remark,
        7,
        &[Trait("NIGHT OWL")],
        &["The night is just the day with better lighting."],
    ),
    topic(
        Remark,
        14,
        &[Trait("NIGHT OWL"), Now(Part::Night)],
        &[
            "You're up too? Good. I like it quiet.",
            "Everyone's asleep. The igloo is ours.",
            "This is my best hour. Yours too, I noticed.",
        ],
    ),
    topic(
        Remark,
        14,
        &[Trait("EARLY BIRD"), Now(Part::Night)],
        &[
            "Yaaawn. Isn't it bedtime?",
            "Mm. Can this wait for the sunrise?",
        ],
    ),
    topic(
        Remark,
        7,
        &[Trait("EARLY BIRD")],
        &["Early bird gets the fish. Nobody ever says that. They should."],
    ),
    topic(
        Remark,
        7,
        &[Trait("LOYAL")],
        &["When the ice cracked, you grabbed a hand. I don't forget that."],
    ),
    topic(
        Remark,
        7,
        &[Trait("PRACTICAL")],
        &["You'd have dinner sorted on an ice floe. I feel safe."],
    ),
    topic(
        Remark,
        7,
        &[Trait("EXPLORER")],
        &[
            "Where to next? You've got the compass.",
            "There's a hill I haven't looked behind yet.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Trait("COSY")],
        &[
            "Cocoa? I'm thinking cocoa.",
            "You saved the cocoa first. We're the same.",
        ],
    ),
    topic(
        Remark,
        7,
        &[Trait("FROZE SOLID")],
        &["You grabbed nothing that day. I respect it. Hands free."],
    ),
    // --------------------------------------------- Remarks: its moments ---
    topic(
        Remark,
        9,
        &[Points(400)],
        &[
            "I made a snowball. Then a second one, to keep it company.",
            "Snowball count: several. I'm not ready to talk numbers.",
            "I'm saving the round ones.",
        ],
    ),
    topic(
        Remark,
        9,
        &[Points(650)],
        &[
            "I looked at a star for a while. It looked back. Polite.",
            "The spyglass works on snow too. It's snow.",
            "There's a star I check on. It's doing fine.",
        ],
    ),
    topic(
        Remark,
        9,
        &[Points(1400)],
        &[
            "I made a snow angel. It's the best one. I checked the others.",
            "Lying in the snow is a hobby if you wave your arms.",
            "The pennant's up. That means we live here.",
        ],
    ),
    topic(
        Remark,
        9,
        &[Points(1900)],
        &[
            "I carved you something. It's a cube. It's meant to be a cube.",
            "Ice carving is mostly waiting. I'm good at the waiting part.",
            "The statue looks like me. I was the only model who'd stay still.",
        ],
    ),
    // ------------------------------------------------------------- News ---
    topic(
        News,
        10,
        &[About("feat", "unpacked")],
        &[
            "Our first pack! I carried it. You clicked. Teamwork.",
            "First pack's in! And I got a hat out of it!",
        ],
    ),
    topic(
        News,
        10,
        &[About("feat", "full_igloo")],
        &[
            "You played with three friends! The igloo was so proud.",
            "Four of you at once! I got a scarf for that. Best day.",
        ],
    ),
    topic(
        News,
        10,
        &[About("feat", "ice_legs")],
        &["A thousand metres! I got goggles! We're professionals now!"],
    ),
    topic(
        News,
        10,
        &[About("feat", "night_watch")],
        &["The server slept and we stayed up. I got a lantern for it."],
    ),
    topic(
        News,
        10,
        &[About("feat", "parcel_service")],
        &["Ten parcels carried in. My back is fine, thanks for asking."],
    ),
    topic(
        News,
        10,
        &[About("feat", "handy")],
        &["Three different tools! You're handy. I'm mostly decoration."],
    ),
    topic(
        News,
        10,
        &[About("feat", "marathon")],
        &["Ten hours of playing! I cheered the entire time. Quietly."],
    ),
    topic(
        News,
        10,
        &[About("feat", "gone_fishing")],
        &["A hundred fish! I ate the evidence."],
    ),
    topic(
        News,
        10,
        &[About("feat", "avalanche")],
        &["FIVE THOUSAND metres! I can't feel my belly! Worth it!"],
    ),
    topic(
        News,
        10,
        &[About("feat", "regular")],
        &["Seven days together! That makes you a regular. The usual?"],
    ),
    topic(
        News,
        10,
        &[About("feat", "furniture")],
        &["A hundred days! We're part of the furniture now. I'm the lamp."],
    ),
    topic(
        News,
        10,
        &[About("feat", "wardrobe")],
        &["Four hats! I only have one head. This is a real problem."],
    ),
    topic(
        News,
        10,
        &[About("feat", "open_door")],
        &["Five different friends came over! I got a chef hat. I don't cook."],
    ),
    topic(
        News,
        10,
        &[About("feat", "out_visiting")],
        &["I've been to five friends' doors! Look, an explorer cap."],
    ),
    topic(
        News,
        10,
        &[About("feat", "weather_report")],
        &["You checked the PC! I watched very seriously."],
    ),
    topic(
        News,
        10,
        &[About("feat", "clear_skies")],
        &["Nothing to sort out! Clear skies. I'm taking the afternoon off."],
    ),
    topic(
        News,
        10,
        &[About("feat", "dug_out")],
        &["You sorted it! I'd have helped, but flippers. Or paws. You know."],
    ),
    topic(
        News,
        10,
        &[About("feat", "lookout")],
        &["Four months of looking out! Nothing gets past us."],
    ),
    topic(
        News,
        10,
        &[About("feat", "mended_net")],
        &["Pack repaired. Good as new. I held the thread."],
    ),
    topic(
        News,
        10,
        &[About("feat", "calm_winter")],
        &["Three months of clear skies. This is a very tidy igloo."],
    ),
    topic(
        News,
        10,
        &[About("feat", "dealt_in")],
        &["We're dealt in! I kept my face very still. Mostly."],
    ),
    topic(
        News,
        10,
        &[About("feat", "card_shark")],
        &["You beat the whole table! I got a visor out of it!"],
    ),
    topic(
        News,
        10,
        &[About("feat", "stone_face")],
        &["You had nothing and they all folded! I nearly sneezed."],
    ),
    topic(
        News,
        10,
        &[About("feat", "northern_lights")],
        &["A straight flush! The sky has lights and now so do you."],
    ),
    topic(
        News,
        10,
        &[About("stage", "Fledgling")],
        &[
            "Look at me! I have a second colour! And I can wear hats!",
            "I grew! Look, my feet are further away!",
        ],
    ),
    topic(
        News,
        10,
        &[About("stage", "Grown")],
        &[
            "I'm all grown up. Don't worry, I'm still me.",
            "I'm Grown now! I hit my head on the door. Totally worth it.",
        ],
    ),
    topic(
        News,
        10,
        &[About("stage", "Elder")],
        &["I'm an Elder now. Thank you for every single one of those days."],
    ),
    topic(
        News,
        10,
        &[About("days", "")],
        &[
            "Today is day {what} together! I made you a snowball. It's round!",
            "Day {what}! That's {what} days you came by. I'm lucky.",
        ],
    ),
    topic(
        News,
        10,
        &[About("year", "")],
        &[
            "I hatched on this day! Same date, more snow. Thanks for staying!",
            "It's my hatch day! No gifts. Okay, one fish.",
        ],
    ),
    // ----------------------------------------------------------- Memory ---
    topic(
        Memory,
        10,
        &[About("pack", "")],
        &[
            "Remember when you first played {what}? That was {ago}.",
            "{ago}, you opened {what} for the first time. Look at you now.",
        ],
    ),
    topic(
        Memory,
        10,
        &[About("long", "")],
        &["Remember that very long day in {what}? I kept your seat warm."],
    ),
    topic(
        Memory,
        10,
        &[About("late", "")],
        &["Remember when we were both up in the middle of the night? I liked that."],
    ),
    topic(
        Memory,
        10,
        &[About("friend", "")],
        &[
            "{ago}, {what} walked in for the first time. I was so shy.",
            "I still remember meeting {what}. Good day, that one.",
        ],
    ),
    topic(
        Memory,
        10,
        &[About("best", "")],
        &["Remember our {what} metre slide? My belly does."],
    ),
    topic(
        Memory,
        10,
        &[About("stage", "Fledgling")],
        &["{ago}, I got my second colour. You were there for that."],
    ),
    topic(
        Memory,
        10,
        &[About("stage", "Grown")],
        &["I grew up {ago}. You didn't make a fuss. I liked that."],
    ),
    topic(
        Memory,
        10,
        &[About("stage", "Elder")],
        &["I became an Elder {ago}. I still feel brand new on Fridays."],
    ),
    topic(
        Memory,
        10,
        &[About("days", "")],
        &["Day {what} was {ago}. We've added a few since."],
    ),
    topic(
        Memory,
        10,
        &[About("feat", "unpacked")],
        &["Our very first pack was {ago}. I still have the box."],
    ),
    topic(
        Memory,
        10,
        &[About("feat", "full_igloo")],
        &["Remember when four of you played at once? I still hear the laughing."],
    ),
    topic(
        Memory,
        10,
        &[About("feat", "ice_legs")],
        &["{ago}, we slid a thousand metres. I've been insufferable ever since."],
    ),
    topic(
        Memory,
        10,
        &[About("feat", "night_watch")],
        &["Remember when the server slept and it was just us and a lantern?"],
    ),
    topic(
        Memory,
        10,
        &[About("feat", "gone_fishing")],
        &["A hundred fish, {ago}. I had a stomach ache for a week."],
    ),
    topic(
        Memory,
        10,
        &[About("feat", "avalanche")],
        &["Five thousand metres, {ago}. My ears are still ringing."],
    ),
    topic(
        Memory,
        10,
        &[About("feat", "regular")],
        &["Our first seven days were {ago}. I knew by day two."],
    ),
    // -------------------------------------------------------------- Pet ---
    topic(
        Pet,
        8,
        &[],
        &[
            "Oh! That's nice.",
            "A bit to the left. There.",
            "Again. Please.",
            "I'm not saying I needed that. But.",
            "Your hand is so warm!",
        ],
    ),
    topic(
        Pet,
        10,
        &[Starlit],
        &["Careful, you'll smudge a star. Kidding. Do it again."],
    ),
    topic(
        Pet,
        10,
        &[Is(Sleepy)],
        &[
            "Mmm. Keep going. I'm nearly gone.",
            "This is the best nap I've had standing up.",
            "If I fall asleep, that's a compliment.",
            "Zzz. Still awake. Zzz.",
        ],
    ),
    topic(
        Pet,
        10,
        &[Is(Nosy)],
        &[
            "Ooh, what's that for? Not that I mind.",
            "Were you eating crisps? Your hand smells like crisps.",
            "Do you pet other buddies too? Asking for me.",
            "Is this a pat or a stroke? I'm taking notes.",
        ],
    ),
    topic(
        Pet,
        10,
        &[Is(Brave)],
        &[
            "Guards don't get petted. Okay. This one does.",
            "I allow it.",
            "Quick, before anybody sees.",
            "My courage is right behind the ears. Yes. There.",
        ],
    ),
    topic(
        Pet,
        10,
        &[Is(Chatty)],
        &[
            "Hehe! Hehehe! Stop! No, don't stop!",
            "I forgot what I was saying! That never happens!",
            "Best! Hand! Ever!",
            "You're so good at this! Have you done this before?!",
        ],
    ),
    topic(
        Pet,
        10,
        &[Is(Gremlin)],
        &[
            "I'll behave for up to one minute now.",
            "Is this a trap? I like this trap.",
            "Careful, I bite. I don't. I might.",
            "Keep going and I'll tell you where I hid it.",
        ],
    ),
    topic(
        Pet,
        16,
        &[Only(Stage::Hatchling)],
        &[
            "Your hand is bigger than me!",
            "Squeak!",
            "I'm wobbling! Good wobbling!",
        ],
    ),
    topic(
        Pet,
        8,
        &[AtLeast(Stage::Grown)],
        &[
            "You did this when I was tiny, too.",
            "I'm all grown up and I still love this.",
        ],
    ),
    topic(
        Pet,
        8,
        &[Wears(Hat::Toque)],
        &["Mind the toque. No, it's fine. Pat the toque."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Fox)],
        &["Behind the ears. You found the button."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Hare)],
        &["Ears! Careful! Okay, ears are good."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Bear)],
        &["Belly rub next? I'll just lie down here."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Narwhal)],
        &["Watch the tooth. It's pointy and I'm happy."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Reindeer)],
        &["Mind the antlers. They're new and I'm proud of them."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Lynx)],
        &["One more of those and I start purring. Tell no one."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Otter)],
        &["Careful, I'm holding something important."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Crab)],
        &["Gentle. I'm crunchy outside, soft inside."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Dragon)],
        &["Scales are ticklish. Nobody warns you."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Trex)],
        &["Finally. I can't reach there myself."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Kraken)],
        &["That's one arm. You have seven to go."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Yeti)],
        &["Careful, you could lose a hand in there. I lost a mitten."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Phoenix)],
        &["Warm, right? You're welcome."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Sabertooth)],
        &["Behind the teeth. No, further. There."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Mammoth)],
        &["You found an ear. There's a lot of me, so well done."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Fenrir)],
        &["Who's a good end of the world? Me."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Cerberus)],
        &["Now the other two. It's only fair."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Megalodon)],
        &["You petted a megalodon. Tell people."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Minotaur)],
        &["Mind the horns. I mind them too, afterwards."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Griffin)],
        &["Feathers up here, fur back there. Take your time."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Mothman)],
        &["Soft, yes. It's the dust. Don't sneeze."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Gremlin)],
        &["Hands where I can see them. I bite cables, not you."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Nessie)],
        &["Oh. That was nice. Don't tell the lake."],
    ),
    topic(
        Pet,
        8,
        &[Kind(Species::Sloth)],
        &["Mmm. Keep going. I'll thank you on Thursday."],
    ),
    topic(
        Pet,
        8,
        &[Now(Part::Night)],
        &["Night-time pats are the softest ones."],
    ),
    topic(
        Pet,
        9,
        &[Pets(25)],
        &[
            "That's {pets} pats now. My head is getting smoother.",
            "You always know when I need one.",
        ],
    ),
    topic(
        Pet,
        9,
        &[Pets(100)],
        &["{pets} pats. I've started dreaming in pats."],
    ),
    // ------------------------------------------------------------ Slide ---
    topic(
        Slide,
        10,
        &[Slid(0, 100)],
        &[
            "That was the warm-up. Right?",
            "The ice moved. I saw it.",
            "Ow. Again!",
            "Let's say that one didn't count.",
            "I closed my eyes. Did you as well?",
        ],
    ),
    topic(
        Slide,
        10,
        &[Slid(100, 500)],
        &[
            "We were getting good at that!",
            "I nearly had it. You nearly had it. We nearly had it.",
            "Snow in my ears. Worth it.",
            "Same again, a bit less spike.",
        ],
    ),
    topic(
        Slide,
        10,
        &[Slid(500, 1500)],
        &[
            "Now THAT was a slide!",
            "Did you see that one hop? Did you see it?!",
            "I'm warm now. On ice! That's how good we are.",
        ],
    ),
    topic(
        Slide,
        10,
        &[Slid(1500, u32::MAX)],
        &[
            "I've left my belly somewhere back there.",
            "{metres} metres! I'd frame that.",
            "The mountains waved at us. I'm sure of it.",
        ],
    ),
    topic(
        Slide,
        60,
        &[Record, Slid(100, u32::MAX)],
        &[
            "{metres} metres! That's our best ever!",
            "New record! Nobody has ever slid like us!",
            "Our furthest yet! Do my cheeks look red?",
        ],
    ),
    topic(
        Slide,
        6,
        &[Is(Sleepy), Slid(0, 500)],
        &["Lying down at high speed. My kind of sport."],
    ),
    topic(
        Slide,
        6,
        &[Is(Nosy), Slid(0, 500)],
        &["I had to know what the ice is made of. Ice."],
    ),
    topic(
        Slide,
        6,
        &[Is(Brave), Slid(0, 500)],
        &["I didn't crash. I attacked."],
    ),
    topic(
        Slide,
        6,
        &[Is(Chatty), Slid(0, 500)],
        &["Aaaaaah! That's all I had time to say! Again!"],
    ),
    topic(
        Slide,
        6,
        &[Is(Gremlin), Slid(0, 500)],
        &["I steered into it. I wanted to know."],
    ),
    topic(
        Slide,
        6,
        &[Is(Sleepy), Slid(500, u32::MAX)],
        &["I woke up halfway. We were doing great without me."],
    ),
    topic(
        Slide,
        6,
        &[Is(Nosy), Slid(500, u32::MAX)],
        &["I looked in at every door. Lovely curtains."],
    ),
    topic(
        Slide,
        6,
        &[Is(Brave), Slid(500, u32::MAX)],
        &["Fear? Never heard of it. What was that crunch?"],
    ),
    topic(
        Slide,
        6,
        &[Is(Chatty), Slid(500, u32::MAX)],
        &["I narrated the whole thing! Did you hear? Again from the top?"],
    ),
    topic(
        Slide,
        6,
        &[Is(Gremlin), Slid(500, u32::MAX)],
        &["I may have bitten an icicle on the way past."],
    ),
    // ------------------------------------------------------------- Song ---
    // Not everything is a song: the lines without a title may be about a video.
    topic(
        Song,
        6,
        &[],
        &[
            "Ooh, what's this? I like it.",
            "My feet started without me.",
            "Turn it up! Or don't. I'm dancing anyway.",
            "This is my jam. They're all my jam.",
            "Dance floor's open. It's ice. Careful.",
        ],
    ),
    topic(
        Song,
        10,
        &[Titled],
        &[
            "Ooh, {title}! Good pick.",
            "{title}! I know this one. I don't, but I will.",
            "{artist}! You have good ears.",
            "{title} goes straight to my feet.",
            "Is this {artist}? I'm a fan as of now.",
        ],
    ),
    topic(
        Song,
        24,
        &[SameArtist],
        &[
            "{artist} again? I'm not complaining.",
            "More {artist}! Yes please.",
            "Two in a row by {artist}. I see how it is.",
        ],
    ),
    topic(
        Song,
        7,
        &[Is(Sleepy)],
        &[
            "I'm dancing lying down. On the inside.",
            "Mm. Good one to nod off to. Nod. Nod.",
        ],
    ),
    topic(
        Song,
        7,
        &[Is(Sleepy), Titled],
        &["{title}. I'll dream along to this."],
    ),
    topic(
        Song,
        7,
        &[Is(Nosy)],
        &[
            "What are we listening to? Who picked it? Was it you?",
            "Where does the sound come from? I checked behind the igloo.",
        ],
    ),
    topic(
        Song,
        7,
        &[Is(Nosy), Titled],
        &["{artist}, hm? Tell me everything about {artist}."],
    ),
    topic(
        Song,
        7,
        &[Is(Brave)],
        &[
            "I dance like nobody's watching. Everybody may watch.",
            "Stand back. I'm about to do the big move.",
        ],
    ),
    topic(
        Song,
        7,
        &[Is(Brave), Titled],
        &["{title}! I'd march into a blizzard to this."],
    ),
    topic(
        Song,
        7,
        &[Is(Chatty)],
        &[
            "Music! Music! I love music! Do you love music?",
            "I'd sing along but I'd never stop!",
        ],
    ),
    topic(
        Song,
        7,
        &[Is(Chatty), Titled],
        &["{title}! {title}! Sorry. I just like saying it!"],
    ),
    topic(
        Song,
        7,
        &[Is(Gremlin)],
        &[
            "I'm going to dance on something I shouldn't.",
            "Louder. The neighbours are snow.",
        ],
    ),
    topic(
        Song,
        7,
        &[Is(Gremlin), Titled],
        &["I'm stealing {title}. It's mine now."],
    ),
    topic(
        Song,
        6,
        &[Now(Part::Night)],
        &["A midnight disco. Just us and the ice."],
    ),
    topic(
        Song,
        6,
        &[Now(Part::Morning)],
        &["Dancing before noon! Today's going to be good."],
    ),
    // -------------------------------------------------------------- Shh ---
    topic(
        Shh,
        10,
        &[],
        &[
            "Okay. I'll just sit here with you. Quietly.",
            "Shh it is. You can still pat me, though.",
        ],
    ),
    topic(Shh, 10, &[Is(Sleepy)], &["Oh, thank goodness. Good night."]),
    topic(
        Shh,
        10,
        &[Is(Nosy)],
        &["Fine. But I'll be thinking questions at you."],
    ),
    topic(Shh, 10, &[Is(Brave)], &["Silent guard duty. My best kind."]),
    topic(
        Shh,
        10,
        &[Is(Chatty)],
        &["Okay! Not a word! Starting now! Now! Okay, now!"],
    ),
    topic(
        Shh,
        10,
        &[Is(Gremlin)],
        &["Quiet mode. Nothing suspicious about that."],
    ),
    topic(
        TalkAgain,
        10,
        &[],
        &[
            "I have been holding SO much in.",
            "Oh good. I've got a list.",
        ],
    ),
    topic(
        TalkAgain,
        10,
        &[Is(Sleepy)],
        &["Mm? Oh. Hi. Was I being quiet? I was asleep."],
    ),
    topic(
        TalkAgain,
        10,
        &[Is(Chatty)],
        &["FINALLY! Okay! So! Where was I! Everything!"],
    ),
];
