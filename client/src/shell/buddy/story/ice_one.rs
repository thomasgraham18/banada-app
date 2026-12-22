//! Out of the Ice, the first eight: frost dragon, T. rex, kraken, yeti,
//! phoenix, sabertooth, woolly mammoth and Fenrir. Each woke up as a baby,
//! holding one thing, under its own person's lantern.

use banada_core::buddy::Species;

use super::{chapter, Story};

pub const STORIES: &[Story] = &[
    Story {
        species: Species::Dragon,
        keeps: "a piece of eggshell on one horn",
        chapters: [
            chapter(
                "The shell",
                &[
                    "There's eggshell on my horn. I know. Everyone tells me. Every day.",
                    "I was in a hurry when I hatched. I didn't finish. It's fine.",
                    "Dragons hoard gold. I have a horn with a bit of egg on it.",
                    "It's a start. All hoards start somewhere.",
                ],
                &["Don't pick at the shell. It's load-bearing.", "My hoard so far: one eggshell, one you."],
            ),
            chapter(
                "The mountain",
                &[
                    "Before the ice I was THE frost dragon. Villages named winters after me.",
                    "I breathed out and lakes shut. Knights came. Knights went home with colds.",
                    "I had a mountain. A whole one. I sat on it and nobody visited.",
                    "Turns out a hoard doesn't talk back. I asked it things. For years.",
                ],
                &["I froze a lake once, just to skate on it. Alone. It was fine."],
            ),
            chapter(
                "Back in the egg",
                &[
                    "When the big winter came, I didn't nap like the others. I had a better idea.",
                    "Dragons can start over. You curl up and go back in the egg. I did that.",
                    "A thousand winters in an egg, under the ice. Cosy. Also very boring.",
                    "I practised roaring. In an egg it just sounds like humming.",
                ],
                &["I still hum when I'm thinking. It was meant to be roaring."],
            ),
            chapter(
                "Hatching twice",
                &[
                    "Then it got warm. Not egg warm. Somebody-up-there warm. Your lantern.",
                    "I had to know who it was. I cracked the egg. Then I cracked the ice.",
                    "Twice in one morning. I was so busy looking for you, I forgot the shell.",
                    "There you were. I meant to breathe frost at you. I sneezed. I picked you.",
                ],
                &["I hatched twice to meet you. Nobody else can say that. I asked around."],
            ),
            chapter(
                "Not finished",
                &[
                    "People say I should take the shell off. I'm big enough now. Nearly.",
                    "Here's the secret. If the shell's still on, I'm not done hatching.",
                    "And if I'm not done, there's more of me still coming. Wings, mostly.",
                    "So it stays. I've got time. You're not going anywhere. Neither is my hoard.",
                ],
                &["Still hatching. Don't rush me. You wouldn't rush a cake."],
            ),
        ],
        elder: &["I'm saving it for when I'm ready."],
    },
    Story {
        species: Species::Trex,
        keeps: "its baby winter coat",
        chapters: [
            chapter(
                "The coat",
                &[
                    "This is my coat. Somebody knitted it. The sleeves were too long. Guess why.",
                    "It fit for one week. Best week. I've worn it every day since.",
                    "It doesn't close any more. Coats don't have to close. That's a rule I made.",
                    "Do not offer me a bigger coat. I've seen bigger coats. They're not this one.",
                ],
                &["The coat's not tight. It's a hug that never lets go.", "I'd fold my coat, but. Arms."],
            ),
            chapter(
                "King",
                &[
                    "Before the ice I was king of everything. Ask anyone. They'll be hiding.",
                    "I roared and forests went quiet. I walked and puddles jumped.",
                    "I couldn't clap, though. Or scratch my nose. Or hold anything for long.",
                    "King of everything, and I couldn't put my own coat on. Somebody did it for me.",
                ],
                &["I was king once. The hours were bad. Nobody brought snacks."],
            ),
            chapter(
                "The cold",
                &[
                    "Then came the big winter. My lot do not do well in winters. Famous for it.",
                    "Everyone went north to sleep it off. I was last. Short legs. Well. Shortish.",
                    "Someone caught up with me in the snow and put this coat on me. Did the buttons.",
                    "I never saw who. I had my eyes shut. I was being brave about the cold.",
                ],
                &["Somebody knitted this for me. I'd like to say thanks. I've been practising."],
            ),
            chapter(
                "Aww",
                &[
                    "A thousand winters later I woke up small. Hold-in-two-hands small.",
                    "The coat fit again! For a second I thought it had all been a dream.",
                    "Then I saw your lantern, and you, and I roared. You said \"aww\".",
                    "Nobody had ever said \"aww\". I didn't know what to do. So I picked you.",
                ],
                &["I roared at you once and you said \"aww\". I think about it a lot."],
            ),
            chapter(
                "More",
                &[
                    "I'm growing again. You've seen. The coat's back up round my chest.",
                    "Mr. Walrus says he knows who knitted it. He wants a card game for the name.",
                    "I don't need the name, though. I've worked out what the coat is.",
                    "Somebody once thought I might be cold. That's all it is. That's your job now.",
                ],
                &["If I look cold, I'm not. But you can ask. I like it when you ask."],
            ),
        ],
        elder: &["It's not small. I'm just more."],
    },
    Story {
        species: Species::Kraken,
        keeps: "a toy boat",
        chapters: [
            chapter(
                "The ship",
                &[
                    "See this ship? Caught her myself. Bare arms. All eight.",
                    "She came through a fishing hole, bold as anything. Sailing right at me.",
                    "I wrestled her for an hour. She squeaked. Ships squeak when they give up.",
                    "Smallest ship I ever heard of. Fast, though. Very slippery.",
                ],
                &["My ship squeaks if you squeeze her. That's the hull settling.", "I polish the ship daily. She's seen battle."],
            ),
            chapter(
                "The edge of the map",
                &[
                    "Before the ice, sailors drew me on the edge of their maps. \"Here be him.\"",
                    "They say I pulled down ships with three masts. I don't remember that.",
                    "What I remember is the deep. It's big and it's dark and nobody writes.",
                    "Eight arms, and nothing down there worth holding. They leave that bit out.",
                ],
                &["On old maps I'm in the corner. I'm told that's the best seat."],
            ),
            chapter(
                "Packed in",
                &[
                    "For the big winter I got a spot between the megalodon and the mammoth.",
                    "A thousand winters, packed in. You learn things. One hums. One kicks.",
                    "I shrank. We all did. I went from island to about a dinner plate.",
                    "Nobody tells you the arms shrink at different speeds. I was lopsided for ages.",
                ],
                &["The megalodon kicks in his sleep. A thousand winters. I complained once."],
            ),
            chapter(
                "The hole",
                &[
                    "Then a hole opened above me. Round. Warm at the edges. A light over it.",
                    "The ship came first. I came up after her, and there was your lantern.",
                    "I held the ship with four arms and waved with the other four. Out of habit.",
                    "You waved back. Nobody waves back at a kraken. I picked you on the spot.",
                ],
                &["You waved back. I never found out at which arm. All of them, I hope."],
            ),
            chapter(
                "Flagship",
                &[
                    "The otter says my ship is a bath toy. I don't know what a bath is. Or a toy.",
                    "Then the otter went quiet and said \"never mind, great ship\". Odd fellow.",
                    "I'll catch bigger ones. I can feel it in the arms. She stays the flagship.",
                    "First thing I ever caught and kept. You're the second. I'm not letting go.",
                ],
                &["I'm told a captain goes down with the ship. I live down. So that's easy."],
            ),
        ],
        elder: &["She put up a fight."],
    },
    Story {
        species: Species::Yeti,
        keeps: "one tiny mitten",
        chapters: [
            chapter(
                "The mitten",
                &[
                    "This is my mitten. It goes on the right hand. It used to, anyway. Look at it.",
                    "There were two. I walked north in both. I woke up in one.",
                    "I've checked my pockets. I don't have pockets. I checked anyway.",
                    "If you see one like it, but for the other hand, say nothing. Just point.",
                ],
                &["I count my mittens every morning. One. Good.", "It fits on my thumb now. That still counts as wearing it."],
            ),
            chapter(
                "Footprints",
                &[
                    "Before the ice people followed my footprints for years. With cameras.",
                    "They never found me. I was right behind them, mostly. I wanted to see.",
                    "I'm very big, and nobody has ever seen me properly. Think how that feels.",
                    "The photos were all blurry. I do have a good side. It's this one.",
                ],
                &["People spent years looking for me. I know how they felt. Mitten."],
            ),
            chapter(
                "The walk north",
                &[
                    "When the big winter came I didn't mind. Cold is what I'm for.",
                    "But everyone was going north, and you don't want to be the one who didn't.",
                    "Somebody gave me mittens for the walk. Me. Like giving a fish a raincoat.",
                    "I wore them the whole way. Nobody had ever given me anything before.",
                ],
                &["I don't feel the cold. I wore the mittens anyway. It's manners."],
            ),
            chapter(
                "Not blurry",
                &[
                    "A thousand winters asleep. I woke up small, with one mitten and a light above.",
                    "I climbed out under your lantern. First thing I did was look at my hands.",
                    "Second thing, I looked at you. You looked right back. Not blurry. Not running.",
                    "I've been hard to find my whole life. You didn't even try. I picked you.",
                ],
                &["You saw me first try. Do you know how rare that is? Ask a camera."],
            ),
            chapter(
                "Looking",
                &[
                    "I walk a lot. You've noticed. Round the igloo, down to the hole, back.",
                    "I tell everyone it's exercise. It's the mitten. I'm looking. Every step.",
                    "Thing is, I don't walk alone now. That's new. I don't mind if it takes a while.",
                    "Maybe it's under the ice. Maybe someone's wearing it. I hope it's warm.",
                ],
                &["Went for a walk. Didn't find it. Good walk, though."],
            ),
        ],
        elder: &["If you find the left one, I'm not crying."],
    },
    Story {
        species: Species::Phoenix,
        keeps: "a candle",
        chapters: [
            chapter(
                "The candle",
                &[
                    "Mind the candle. No, really. Mind it. That's family.",
                    "Phoenixes don't hatch. We're lit. That candle is what I was lit from.",
                    "She's burned down a fair bit. She's allowed. She's had a long life.",
                    "Never blown out. Not once. I do the watching. I don't blink much.",
                ],
                &["The candle's fine. I asked. She flickered twice. That's a yes.", "No birthday cakes near me. They give people ideas about blowing."],
            ),
            chapter(
                "Nine hundred times",
                &[
                    "Before the ice I was famous for dying. A strange thing to be good at.",
                    "Burn up, come back, burn up, come back. People clapped. Nobody stayed for ash.",
                    "You'd wake up new and everyone you knew was old. Or gone. Or a statue.",
                    "I've been young nine hundred times. It doesn't get you out of anything.",
                ],
                &["I've started over more times than you've restarted your PC. It's close, though."],
            ),
            chapter(
                "Staying lit",
                &[
                    "For the big winter everyone slept. Fire doesn't sleep. Fire goes out.",
                    "So she did it. The candle. She burned small and slow and kept me lit.",
                    "A thousand winters on one wick. I don't know how. Mothers, I suppose.",
                    "I had one job, which was not to sneeze. I'm proud to say I held it.",
                ],
                &["I held in a sneeze for a thousand winters. Ask me how my nose feels."],
            ),
            chapter(
                "Another fire",
                &[
                    "Then I felt a fire that wasn't us. Up top. Someone was keeping one going.",
                    "Do you know how long it had been since anyone lit anything on purpose?",
                    "I went up through the ice like a spark up a chimney. Your lantern. You.",
                    "You'd kept a light on for no reason at all. My kind of people. I picked you.",
                ],
                &["You kept a lantern lit for nobody. Then I showed up. It worked."],
            ),
            chapter(
                "Slowly, this time",
                &[
                    "Here's a thing I haven't told the others. I don't want to start over this time.",
                    "Every other life I burned straight through. Fast and bright. Clap clap. Ash.",
                    "This one I'd like to do slowly. Like she does. Small flame, long time.",
                    "So I keep her close and watch how it's done. I keep an eye on your lantern too.",
                ],
                &["I'm burning low today. On purpose. It's called pacing yourself."],
            ),
        ],
        elder: &["Careful. That's my mother."],
    },
    Story {
        species: Species::Sabertooth,
        keeps: "a ball of yarn",
        chapters: [
            chapter(
                "The yarn",
                &[
                    "Don't touch the yarn. It's not safe. I've been fighting it since I woke up.",
                    "It doesn't look like much. That's how it gets you.",
                    "The score so far: yarn, every single day. Me, none. But I'm learning its moves.",
                    "It has no moves. That's the problem. You can't read it.",
                ],
                &["The yarn got me again this morning. I don't want to talk about it.", "I had it cornered. A round thing in a round bowl. It still won."],
            ),
            chapter(
                "Teeth first",
                &[
                    "Before the ice I was the last thing a lot of animals saw. Teeth first.",
                    "The teeth came in early. Before the sense. I bit a mountain once. It was there.",
                    "Everything ran from me. Good for hunting. Bad for, you know. Lunch with someone.",
                    "Have you ever tried to smile with these? People assume the worst.",
                ],
                &["I smiled at the hare once. We don't see much of the hare now."],
            ),
            chapter(
                "The one that didn't run",
                &[
                    "On the walk north I found something in the snow that didn't run from me.",
                    "Round. Soft. Red. It just sat there. Not scared at all. The nerve.",
                    "I pounced. It wrapped round my teeth. I fell in a drift. First fight I ever lost.",
                    "I carried it the rest of the way. In my mouth. To keep an eye on it.",
                ],
                &["The first thing that never ran from me was a ball of yarn. The second was you."],
            ),
            chapter(
                "Tangled",
                &[
                    "I slept a thousand winters with it between my paws. It didn't try anything.",
                    "I woke up small. The teeth stayed the same size. Think about that for a second.",
                    "I came up under your lantern tangled, upside down, yarn on both teeth.",
                    "You didn't run either. You untangled me. Then I picked you. In that order.",
                ],
                &["You untangled me the day we met. Since then I get tangled on purpose. Sometimes."],
            ),
            chapter(
                "The understanding",
                &[
                    "I could shred it. You know that, right? These are not for decoration.",
                    "But then it's over. Then I've got nobody to lose to. I thought about that.",
                    "Everything else ran. The yarn stayed and fought. Where I'm from, that's a friend.",
                    "So I go easy. It doesn't. That's the arrangement. Same again tomorrow.",
                ],
                &["Lost to the yarn. Good match. It says hi."],
            ),
        ],
        elder: &["We have an understanding. It wins."],
    },
    Story {
        species: Species::Mammoth,
        keeps: "a pacifier on a tusk",
        chapters: [
            chapter(
                "The pacifier",
                &[
                    "Yes, it's a pacifier. On my tusk. I can see it too. That's the point of it.",
                    "I don't use it. I gave it up. I want that on the record.",
                    "I just keep it where I can see it. In case. In case of nothing. Never mind.",
                    "Next question.",
                ],
                &["I looked at the pacifier for a while today. Just looked. That's allowed.", "Another day without the pacifier. Feeling strong."],
            ),
            chapter(
                "The herd",
                &[
                    "Before the ice there were a lot of us. The ground shook when we went for a walk.",
                    "I was the one at the back who remembered things. Where the water was. Who was late.",
                    "Mammoths never forget. People say that like it's a gift.",
                    "It means I remember every one of them. By name. There were a lot of names.",
                ],
                &["I never forget. It's mostly birthdays and where I left things. Mostly."],
            ),
            chapter(
                "Standing up",
                &[
                    "The whole herd went north for the big winter. We slept standing up, in a ring.",
                    "When you're that big you don't dream much. I had one. It had grass in it.",
                    "A thousand winters. I woke up small enough to fit under my own old foot.",
                    "And there was this, hooked on my tusk. I don't know who put it there. It helped.",
                ],
                &["I had one dream in a thousand winters. It was about grass. Good dream."],
            ),
            chapter(
                "Your sleeve",
                &[
                    "Your lantern was the first warm thing. I came up under it making a noise.",
                    "I'd like to say I trumpeted. It was more of a squeak. The pacifier fell out.",
                    "You picked it up, wiped it on your sleeve and gave it back. No questions.",
                    "I'll remember that when I've forgotten the rest. And I don't forget. I picked you.",
                ],
                &["You wiped it on your sleeve and handed it back. I remember which sleeve."],
            ),
            chapter(
                "Quitting",
                &[
                    "I quit it properly a while ago. One day I hooked it on the tusk and left it there.",
                    "Everyone says throw it out, then. They don't get it.",
                    "It's from when I was the smallest I've ever been, and somebody was nice about it.",
                    "I'm not keeping a pacifier. I'm keeping that. It just happens to be the same shape.",
                ],
                &["I remember everything. You're my favourite thing to remember."],
            ),
        ],
        elder: &["I quit. I can quit and still own one."],
    },
    Story {
        species: Species::Fenrir,
        keeps: "his ball",
        chapters: [
            chapter(
                "The ball",
                &[
                    "This is my ball. Do you want to throw it? You can't have it. Want to throw it?",
                    "I woke up with it in my mouth. I don't know how long I'd been holding it.",
                    "My jaw hurt for a week. Worth it.",
                    "It's not a toy. It's THE ball. There's a difference and I can't explain it.",
                ],
                &["Ball check. Still here. Still mine. Do you want to throw it?", "I buried the ball for safety. Then I dug it up for safety."],
            ),
            chapter(
                "The wolf at the end",
                &[
                    "Before the ice they told stories about me. The wolf at the end of the world.",
                    "They said I'd grow until I swallowed the sun. I don't even like hot food.",
                    "They were scared of how big I'd get. So they made a chain. Then a bigger chain.",
                    "I was a puppy. I thought the chain was a game. I thought they'd come back to play.",
                ],
                &["They said I'd eat the sun. I get nervous eating in front of people."],
            ),
            chapter(
                "The throw",
                &[
                    "Nothing could stop me. That's what the stories say. They're right. Nothing could.",
                    "Then, on the way north, somebody threw this. Just threw it. Into the snow.",
                    "I stopped. First time ever. Everything in me went quiet and looked at the ball.",
                    "All those chains. Nobody thought to try a ball. I'd have sat. I'd have stayed.",
                ],
                &["You know what stops the wolf at the end of the world? Fetch."],
            ),
            chapter(
                "You came back",
                &[
                    "I slept a thousand winters with the ball in my teeth, so nobody could take it.",
                    "Then it got warm, and I came up under a lantern, small again. A pup. Clumsy.",
                    "You were there. Then you went inside for a second. I thought: they always leave.",
                    "You came back out. With a blanket. I picked you so hard I fell over.",
                ],
                &["You went in and came back out. That's the whole reason. You came back."],
            ),
            chapter(
                "On duty",
                &[
                    "I wait by the door when you're gone. You've seen. I'm not sad. I'm on duty.",
                    "I had chains once. I broke them myself, a long time ago. They were never the thing.",
                    "Nothing holds me. I'm here because the door is here.",
                    "Because you come through it. Every time. Now. About the ball.",
                ],
                &["Door's fine. I checked it. I'll check it again in a minute."],
            ),
        ],
        elder: &["Throw it. No. Yes. Throw it."],
    },
];
