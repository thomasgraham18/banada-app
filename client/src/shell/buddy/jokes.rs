//! Running jokes: little stories the buddy tells a step at a time, days
//! apart, so they pay off after some weeks. Each temper has one of its own;
//! the others are for everybody, in an order that differs per buddy. Once
//! told, they come back now and then (`When::Heard` in `smalltalk`).
//!
//! The number is how many days after the step before it comes at the
//! earliest. Steps can be added at the end, but not taken out or moved:
//! friends are halfway through them.

use banada_core::buddy::Temper;

pub struct Joke {
    pub id: &'static str,
    pub whose: Option<Temper>,
    pub steps: &'static [(u64, &'static str)],
}

pub const JOKES: &[Joke] = &[
    Joke {
        id: "fish",
        whose: Some(Temper::Gremlin),
        steps: &[
            (0, "I hid a fish somewhere in here."),
            (3, "Have you found the fish yet? No? Good."),
            (
                4,
                "Small update on the fish: it's warmer in there than I thought.",
            ),
            (4, "Do you smell something? No reason."),
            (5, "I went to check on the fish. I can't find the fish."),
            (4, "Okay, new plan. If you see a fish, we both saw nothing."),
            (
                5,
                "FOUND IT. It was under me. It was under me the whole time.",
            ),
            (3, "I ate the fish. It was weeks old. Best one yet."),
        ],
    },
    Joke {
        id: "brick",
        whose: Some(Temper::Nosy),
        steps: &[
            (0, "I counted the bricks in the igloo. There's one missing."),
            (3, "Counted again. Now there's one too many."),
            (4, "I numbered them all. Two of them are number seven."),
            (4, "It's brick forty-two. It moves when I'm not looking."),
            (5, "I stared at forty-two all night. It stared back."),
            (
                4,
                "Mystery solved! Brick forty-two is a snail. A square one.",
            ),
            (
                4,
                "Forty-two is very nice, by the way. Hates being counted.",
            ),
        ],
    },
    Joke {
        id: "noise",
        whose: Some(Temper::Brave),
        steps: &[
            (
                0,
                "There's a Noise outside at night. I'm not worried. I named it.",
            ),
            (
                3,
                "The Noise came back. I puffed up. It's still out there, but it knows.",
            ),
            (
                4,
                "I went out to face the Noise. It was dark, so I faced it from the door.",
            ),
            (
                4,
                "I left a note for the Noise. It said \"Boo\". The note is gone.",
            ),
            (5, "The Noise wrote back! It says \"Boo?\""),
            (
                4,
                "I met the Noise. It's a tiny snow mouse. It was scared of MY noise.",
            ),
            (
                4,
                "The Noise guards the back door now. I trained it. It's terrifying.",
            ),
        ],
    },
    Joke {
        id: "story",
        whose: Some(Temper::Chatty),
        steps: &[
            (
                0,
                "Did I ever tell you about the walrus and the ladder? Oh, I will!",
            ),
            (
                3,
                "So! The walrus! There was this ladder, right? Wait, I need a snack first.",
            ),
            (
                4,
                "Where was I? The ladder! So the walrus says... no, I need to start earlier.",
            ),
            (
                4,
                "To understand the walrus you have to know his cousin. Next time!",
            ),
            (
                5,
                "The cousin isn't important, actually. Forget the cousin.",
            ),
            (
                4,
                "The end! The walrus says: \"That's not MY ladder!\" Haha! You had to be there.",
            ),
            (
                4,
                "I told the walrus story to the igloo. It didn't laugh. It's an igloo.",
            ),
        ],
    },
    Joke {
        id: "dream",
        whose: Some(Temper::Sleepy),
        steps: &[
            (
                0,
                "I had a dream with a big blue door in it. Woke up before I opened it.",
            ),
            (3, "The door again. I had my foot in it. Then I sneezed."),
            (
                4,
                "I went to bed early on purpose. For the door. I dreamt about soup.",
            ),
            (
                4,
                "Last night I got it open a bit. There was light. And a smell of toast.",
            ),
            (5, "I've been practising. Seven naps a day. I'm so close."),
            (
                4,
                "I opened it! Know what's behind the big blue door? This igloo. And you.",
            ),
            (
                4,
                "I don't need the blue door any more. I'm already inside.",
            ),
        ],
    },
    Joke {
        id: "gerald",
        whose: None,
        steps: &[
            (0, "See that icicle over the door? His name is Gerald."),
            (3, "Gerald has grown. I think he's eating well."),
            (
                4,
                "I asked Gerald for advice. He said \"drip\". I'm still thinking about it.",
            ),
            (
                4,
                "It got warm, so I held a parasol over Gerald for four hours.",
            ),
            (
                5,
                "Gerald fell. Don't panic. He's standing in the snow now. He looks taller.",
            ),
            (
                4,
                "Gerald likes the new spot. He can see the door from there. And you.",
            ),
        ],
    },
    Joke {
        id: "snowman",
        whose: None,
        steps: &[
            (
                0,
                "Somebody built a snowman outside. He looks a bit like {owner}.",
            ),
            (
                3,
                "The snowman is a little closer today. Probably the wind.",
            ),
            (
                4,
                "He's at the window now. I closed the curtain. We don't have a curtain.",
            ),
            (
                4,
                "I asked the snowman what he wants. He just smiled. It's his only face.",
            ),
            (
                4,
                "He was cold, so I lent him my blanket. He's a snowman. Oh no.",
            ),
            (
                4,
                "He's fine! He gave me his carrot. We're friends. It all went very fast.",
            ),
        ],
    },
    Joke {
        id: "whistle",
        whose: None,
        steps: &[
            (0, "I'm learning to whistle. Ready? Ffffff."),
            (3, "Whistle update: ffffff. But with feeling."),
            (4, "Fffff-spit. Sorry. Did that get on you?"),
            (
                4,
                "Fffwee... did you hear that? There was a \"wee\" in there!",
            ),
            (5, "I lost the \"wee\". I've looked everywhere."),
            (
                4,
                "PHWEEEEE! I DID IT! Did you hear? Was anybody recording?",
            ),
            (3, "I only know one note. It's the best one, though."),
        ],
    },
    Joke {
        id: "letter",
        whose: None,
        steps: &[
            (0, "I'm writing you a letter. Don't look."),
            (3, "How do you spell \"igloo\"? Two o's? One and a half?"),
            (4, "The letter is going well. I've finished \"Dear\"."),
            (4, "I ate the pencil. The letter is on hold."),
            (
                5,
                "New pencil! Okay. \"Dear you.\" This is good. This is really good.",
            ),
            (
                4,
                "It's done! \"Dear you, thanks for coming by. Love, {name}.\" That's all of it.",
            ),
        ],
    },
    Joke {
        id: "gym",
        whose: None,
        steps: &[
            (0, "I've started working out. I lifted a snowflake today."),
            (3, "Two snowflakes. One on each side. My form is excellent."),
            (
                4,
                "Rest day. Those are important. Yesterday was one as well.",
            ),
            (
                4,
                "I tried to lift the igloo. The igloo doesn't want to talk about it.",
            ),
            (
                5,
                "Feel how strong I am. No? Nothing? It's been a long month.",
            ),
            (
                4,
                "I'm retiring from sport. I'd like to thank you, my coach.",
            ),
        ],
    },
];
