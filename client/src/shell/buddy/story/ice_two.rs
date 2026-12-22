//! Out of the Ice, the other eight: Cerberus, megalodon, minotaur, griffin,
//! Mothman, gremlin, the Loch Ness monster and the giant ground sloth.

use banada_core::buddy::Species;

use super::{chapter, Story};

pub const STORIES: &[Story] = &[
    Story {
        species: Species::Cerberus,
        keeps: "the bone",
        chapters: [
            chapter(
                "The bone",
                &[
                    "This is the bone. We woke up holding it. All three of us, at once.",
                    "Left thinks Middle wants it. Middle thinks Right wants it. Right does.",
                    "Nobody has eaten it. Nobody has put it down. A thousand winters.",
                    "It's not a snack. It's a situation.",
                ],
                &["The bone is fine. We checked. We check a lot.", "Left blinked. Middle saw. There will be a meeting."],
            ),
            chapter(
                "The gate",
                &[
                    "Before the ice we had a job. One gate. Nobody in, nobody out.",
                    "We were very good. With three heads, somebody is always awake.",
                    "Nobody ever came to see us, though. They came to get past us.",
                    "A whole career and not one \"good boys\". We counted. Three times.",
                ],
                &["We guarded a gate once. Now we guard a sofa. The sofa says thank you."],
            ),
            chapter(
                "Shifts",
                &[
                    "Then the big winter. Even the gate froze. So we walked north with the bone.",
                    "We agreed to sleep in shifts. Left first. Then Middle. Then everyone, by mistake.",
                    "A thousand winters. Each of us dreamt the other two took the bone.",
                    "We woke up small. Three heads, one tiny body. You try walking with that.",
                ],
                &["Middle talks in his sleep. He says \"mine\". We all do, actually."],
            ),
            chapter(
                "Hello, three times",
                &[
                    "Something warm came down through the ice. We voted on it. Three to nothing.",
                    "We came up under your lantern. You looked at us. All of us. One at a time.",
                    "You said hello three times. Nobody had ever done the maths before.",
                    "Left picked you. Middle picked you. Right pretended to think about it.",
                ],
                &["You said hello to each of us. Right still brings it up. He's the soft one."],
            ),
            chapter(
                "What we guard",
                &[
                    "We've talked about the bone. It took a week. Left cried.",
                    "It was never about eating it. It's the only thing we ever had that was ours.",
                    "A gate is somebody else's. A bone is ours. And now there's you.",
                    "So the list is: the bone, the igloo, you. Not in that order. Don't tell the bone.",
                ],
                &["Guard report: bone, fine. Igloo, fine. You, here. Good day."],
            ),
        ],
        elder: &["\"It's mine.\" \"Mine.\" \"...we're guarding it.\""],
    },
    Story {
        species: Species::Megalodon,
        keeps: "a swim ring",
        chapters: [
            chapter(
                "The ring",
                &[
                    "You keep looking at the ring. It's a swim ring. It has a duck on it.",
                    "I woke up holding it. Biggest shark that ever lived, and I had this.",
                    "It goes on my tail now. It used to go round all of me.",
                    "Don't tell the seal.",
                ],
                &["The duck on my ring has seen things.", "It's a safety ring. I'm very safe."],
            ),
            chapter(
                "The fin",
                &[
                    "Before the ice, ships turned round when they saw my fin.",
                    "Whales went the long way. Maps had a drawing of me on them. With teeth.",
                    "Nobody ever asked if I wanted company. They just left. Fast.",
                    "So I got very good at being scary. It was the only job going.",
                ],
                &["There's a drawing of me on an old map. They got the teeth wrong. Too few."],
            ),
            chapter(
                "Pocket-sized",
                &[
                    "We all swam north for one winter. I picked a deep spot and shut my eyes.",
                    "The ice closed. It's quiet under there. A thousand winters of quiet.",
                    "Here's the thing. You shrink. Nobody tells you. I woke up pocket-sized.",
                    "And I'd forgotten how to swim. Me. Go on, laugh. I'll wait.",
                ],
                &["A thousand winters asleep and I'm still tired on Mondays."],
            ),
            chapter(
                "First one ever",
                &[
                    "Then something warm came down through the ice. A lantern. Yours.",
                    "I went up to bite it. Old habit. I sank. The ring got me there.",
                    "I came up under your light, tiny, in a duck ring. You looked right at me.",
                    "You didn't swim off. First one ever. So that was that. I picked you.",
                ],
                &["Everyone used to swim away from me. You don't even swim. I like that."],
            ),
            chapter(
                "For emergencies",
                &[
                    "I can swim now. Properly. I checked twice, when you weren't looking.",
                    "I keep the ring anyway. Mr. Walrus calls me sentimental. He holds coats.",
                    "It's not for me any more. It's the only thing I own that floats.",
                    "If you ever go under, I'm coming, and I'm bringing the ring. That's the deal.",
                ],
                &["I'm on lifeguard duty. Nobody asked. I'm doing it anyway."],
            ),
        ],
        elder: &["It's for emergencies. Yours."],
    },
    Story {
        species: Species::Minotaur,
        keeps: "a red cloth on one horn",
        chapters: [
            chapter(
                "The medal",
                &[
                    "You've seen my medal. Red. On the horn. It's for charging.",
                    "I won it. I charged, and when I got up again, there it was. On me.",
                    "Nobody else was in the race. So: first place.",
                    "I don't take it off. Winners don't.",
                ],
                &["I polished the medal today. With my other horn. It took a while.", "First place. Still. Nobody has challenged it."],
            ),
            chapter(
                "The maze",
                &[
                    "Before the ice I lived in a maze. Big one. Walls everywhere. Built just for me.",
                    "They said it was to keep people safe. I thought it was a house with a lot of halls.",
                    "People came in sometimes. I'd run over to say hello. They'd scream and get lost.",
                    "I knew the way out the whole time. I just thought it was rude to leave a gift.",
                ],
                &["I know every turn of that maze. Left. It's all left. Mostly."],
            ),
            chapter(
                "Turning left",
                &[
                    "When the big winter came, the walls froze and cracked. So I walked out. Turned left.",
                    "Turn left for long enough and you end up north. I'm told that's wrong. It worked.",
                    "I walked with the others. Nobody screamed. Everyone was too cold.",
                    "First time I ever walked next to someone. I kept bumping them. Sorry, mammoth.",
                ],
                &["I walked north by turning left. Don't check the map. Let me have it."],
            ),
            chapter(
                "The charge",
                &[
                    "A thousand winters asleep. Then warm. Then light. Then something red, right above.",
                    "I don't know what it was. A scarf on a line, maybe. Yours, maybe. I saw red.",
                    "I charged. Straight up through the ice. Missed everything. Hit the snow face first.",
                    "When I sat up there was a medal on my horn, and you, laughing. I picked you.",
                ],
                &["You laughed when I fell over. Not at me. I checked. I asked the owl."],
            ),
            chapter(
                "Standing next to you",
                &[
                    "I don't charge much now. I'm big again, and walls are expensive. I've been told.",
                    "I worked out why I ran at people, back in the maze. I was saying hello wrong.",
                    "You can just walk up. Slowly. And stand next to someone. That's allowed.",
                    "So I stand next to you. The medal's for the last time I got it wrong. Best mistake.",
                ],
                &["I'm standing next to you. This is me saying hello. I've got better at it."],
            ),
        ],
        elder: &["First place."],
    },
    Story {
        species: Species::Griffin,
        keeps: "a paper plane",
        chapters: [
            chapter(
                "The plane",
                &[
                    "That's my paper plane. It flies. I'm told I also fly. One of us has proof.",
                    "It went across the whole igloo once. Wall to wall. I watched from the floor.",
                    "I've jumped off the bed, the table and the roof since. The plane's still ahead.",
                    "It's not a competition. I'm losing a thing that isn't a competition.",
                ],
                &["The plane flew again today. Show-off.", "I flapped for an hour. I'm warm now. That's something."],
            ),
            chapter(
                "Gold",
                &[
                    "Before the ice I guarded gold. Mountains of it. Kings sent armies. I sent them home.",
                    "Half eagle, half lion. Top of the sky and top of the ground. I had it covered.",
                    "I flew higher than the weather. I could see the edge of the map from up there.",
                    "It's quiet that high. I used to talk to the gold. Gold is a poor listener.",
                ],
                &["I used to guard gold. Now I guard a paper plane. I like the new job more."],
            ),
            chapter(
                "Fluff",
                &[
                    "For the big winter I flew north. Last one in. I was showing off. I had a map.",
                    "A thousand winters. You shrink, and the flying goes. Like a word you forget.",
                    "I woke up fluff. All fluff. A piece of paper under one wing and no idea.",
                    "Wings without flying are just big arms that knock things over.",
                ],
                &["I knocked something over with a wing. I'm not saying what. You'll find it."],
            ),
            chapter(
                "Like that",
                &[
                    "I came up under your lantern and tried to take off. To impress you. I fell over.",
                    "You took my paper and folded it. Corners, then the nose, then two wings.",
                    "You threw it and it flew. You said: see? Like that. That's all it is.",
                    "Nobody ever taught me anything before. I was born knowing. I picked you right then.",
                ],
                &["You showed me how flying works with a piece of paper. I've told everyone."],
            ),
            chapter(
                "Head start",
                &[
                    "I'm close now. I got both paws off the ground yesterday. On purpose. Briefly.",
                    "When I get it back, the real thing, I'm taking the plane up. Top of the weather.",
                    "Then I'll let it go from there, and we'll see who lands last.",
                    "You should watch from the door. I'd like that. The gold never watched.",
                ],
                &["Practice flight today. I went up. I came down. Both on purpose, nearly."],
            ),
        ],
        elder: &["It had a head start."],
    },
    Story {
        species: Species::Mothman,
        keeps: "a night light",
        chapters: [
            chapter(
                "The night light",
                &[
                    "This is my night light. It's a small moon. I woke up with it.",
                    "Yes, I know what I am. Red eyes, big wings, seen on bridges.",
                    "I'm also not great with the dark. Both things can be true.",
                    "It stays on. That's not up for discussion.",
                ],
                &["Night light check. On. Good. As you were.", "I changed nothing about the night light. I never will."],
            ),
            chapter(
                "Sightings",
                &[
                    "Before the ice, people saw me and ran. Then they told everyone.",
                    "They said I was a warning. That something bad always came after me.",
                    "I was only ever looking at their porch lights. They had nice ones.",
                    "You try making friends when you're an omen.",
                ],
                &["I was never an omen. I was a guy who likes lamps."],
            ),
            chapter(
                "All the way down",
                &[
                    "Under the ice it's dark all the way down. A thousand winters of it.",
                    "I had the night light. I held it the whole time. I didn't sleep much.",
                    "The others snored. The sloth snores in a language I don't know.",
                    "I counted the flickers. Then I lost count and started again. Twice.",
                ],
                &["I know how many times my night light has flickered. Roughly. I lost count twice."],
            ),
            chapter(
                "Oh, hello",
                &[
                    "Then there was a second light. Above me. Warm. It didn't flicker.",
                    "I went up to it. I always go to the light. It's a whole thing with me.",
                    "It was your lantern. And under it, you. And you didn't run.",
                    "Everyone runs. You said \"oh, hello\". So I picked you. It took no time at all.",
                ],
                &["You said \"oh, hello\". Nobody had tried that. It worked right away."],
            ),
            chapter(
                "What it's for",
                &[
                    "I'm less scared of the dark now. Don't make it a thing.",
                    "Your screen helps. It's on late. I noticed. I'm not judging. I'm grateful.",
                    "I keep the night light anyway. I've worked out what it's really for.",
                    "It was never so I could see. Ask me again when I'm older.",
                ],
                &["You're up late. Good. I mean, go to bed. But good."],
            ),
        ],
        elder: &["It's so I can find you."],
    },
    Story {
        species: Species::Gremlin,
        keeps: "a chewed cable",
        chapters: [
            chapter(
                "The cable",
                &[
                    "See this cable? First one I ever chewed. Don't plug it in. It's not for plugging.",
                    "It tasted like lightning. A bit like blue. You'd need fangs to understand.",
                    "Every cable since, I compare. Yours are fine. A bit plasticky. No offence.",
                    "I haven't chewed any of yours. Today.",
                ],
                &["Your charger smells incredible. I'm only saying.", "I licked a battery. For science. Science was spicy."],
            ),
            chapter(
                "No reason",
                &[
                    "Before the ice, when a thing broke for no reason, that was me. I was the no reason.",
                    "Mills, clocks, a whole flying machine once. One loose screw and I had my evening.",
                    "They blamed me for everything. Fair. But they never asked why.",
                    "I wanted to see inside. That's all. Things are so interesting right before they stop.",
                ],
                &["If something breaks for no reason today, I'd like it known I was over here."],
            ),
            chapter(
                "Nothing to take apart",
                &[
                    "Under the ice there's nothing to take apart. A thousand winters. No screws.",
                    "I took apart a snowflake. They're all different. It doesn't go back together.",
                    "I had the cable with me. One chew a century. I rationed. That's discipline.",
                    "I got so bored I started wondering how you'd put a thing back. Scary thought.",
                ],
                &["I rationed one cable for a thousand winters. Don't talk to me about willpower."],
            ),
            chapter(
                "The hum",
                &[
                    "Then I heard it. Through the ice. A hum. Fans. A hard drive. A PC, up in the warm.",
                    "I came up so fast I left a hole. Right under the lantern. Right by the desk.",
                    "So many cables. You looked at me, and at them, and you didn't move them.",
                    "You trusted me with your cables. That's brave or stupid. Either way, I picked you.",
                ],
                &["You never hid the cables from me. I think about that when I'm hungry."],
            ),
            chapter(
                "Mostly fixed",
                &[
                    "I fix things now. You've noticed. Mostly fixed. Sometimes there are parts left.",
                    "It turns out the inside is still interesting if the thing keeps going after.",
                    "And when your PC works, you stay. You sit right there. For hours. Next to me.",
                    "So I keep it running. The old cable is to remember what I was. Tasty. But lonely.",
                ],
                &["PC's running fine. I checked inside. With my eyes this time."],
            ),
        ],
        elder: &["Vintage. You can't get these any more."],
    },
    Story {
        species: Species::Nessie,
        keeps: "a rubber duck",
        chapters: [
            chapter(
                "The duck",
                &[
                    "Oh. You're looking at the duck. That's okay. He likes being looked at. I don't.",
                    "He goes first. Into rooms, up to the top, anywhere. Then he tells me.",
                    "If he's floating, it's safe. If he's on his side, it's still safe. He does that.",
                    "Please don't squeeze him. He squeaks, and then everyone looks over here.",
                ],
                &["The duck says it's fine today. So. Hello.", "He's braver than me. He's also hollow. That's probably linked."],
            ),
            chapter(
                "The loch",
                &[
                    "Before the ice I had a loch. Deep, dark, cold. Perfect. Nobody could see in.",
                    "People sat on the shore for years with cameras. Years. Waiting for me.",
                    "I wanted to come up. I did. I practised what I'd say. \"Hello\" was most of it.",
                    "Then I'd see all the faces and go back down. Once I got my head out. Front page.",
                ],
                &["There's one photo of me. I'm blinking. Of course I'm blinking."],
            ),
            chapter(
                "A few people",
                &[
                    "The big winter was the best news I'd ever had. Everyone asleep. Nobody looking.",
                    "I swam north at the very back. I slept at the very bottom. Under the megalodon.",
                    "A thousand winters without a single camera. I thought I'd love it.",
                    "I didn't. I never wanted to be alone. I just wanted it to be a few people. Nice ones.",
                ],
                &["I don't mind being seen. I mind being seen by more than four people."],
            ),
            chapter(
                "Oh, a duck",
                &[
                    "When the warm came I knew it was a lantern, with somebody under it. That was the snag.",
                    "The duck was with me. I let him go. He went up through the hole like a cork.",
                    "I waited. I listened. And up there someone said \"oh, a duck\" in a kind voice.",
                    "Not \"get the camera\". Just that. I came up. I picked you. Then I hid behind you.",
                ],
                &["You said \"oh, a duck\". You have no idea how much was riding on that."],
            ),
            chapter(
                "Senior staff",
                &[
                    "I'm quite big now. I know. I still stand behind you. It's a good place to stand.",
                    "People think I keep the duck because I'm scared. I'm less scared. Please note it.",
                    "I keep him because he went up first when I couldn't. You don't retire someone for that.",
                    "And he found you. I couldn't have. So he's staff. He's senior staff.",
                ],
                &["I said hello to somebody new today. Out loud. The duck was very proud."],
            ),
        ],
        elder: &["He checks if it's safe. He's very brave."],
    },
    Story {
        species: Species::Sloth,
        keeps: "a pillow",
        chapters: [
            chapter(
                "The pillow",
                &[
                    "This is my pillow. I'm going to tell you about it. Give me a second.",
                    "...",
                    "Sorry. Where was I. Pillow. I brought it north. For the nap.",
                    "More tomorrow. It's a short story. I'm just a long teller.",
                ],
                &["I fluffed the pillow. That's my day done.", "The pillow and I are on the same side. Both sides. I flip it."],
            ),
            chapter(
                "Lunch",
                &[
                    "Before the ice I was big. House big. I pulled down trees to get at the top leaves.",
                    "Nothing hunted me. Nothing could be bothered. I was a lot of work.",
                    "So I never ran. Not once. I never did one fast thing in my whole life.",
                    "The others had enemies and gold and gates. I had lunch. It took most of the day.",
                ],
                &["I've never run. I'm saving it. I may never use it. That's the dream."],
            ),
            chapter(
                "The plan",
                &[
                    "They said: big winter, everyone north, long sleep. Everybody groaned. Not me.",
                    "A long sleep. Somebody had finally planned something for me.",
                    "I was the only one who packed. The dragon packed nothing. The wolf packed a ball.",
                    "I was last to arrive and first asleep. I'd never been first at anything. Felt good.",
                ],
                &["Everyone else got frozen. I'd say I was put to bed."],
            ),
            chapter(
                "Rested",
                &[
                    "A thousand winters. The others woke up stiff and cross. I woke up rested.",
                    "I felt your lantern from below. Warm. Like the cool side of the pillow, backwards.",
                    "I came up. It took a while. You waited. You didn't tap on the ice or anything.",
                    "I said \"hel\" and fell asleep. You were still there after. So I picked you.",
                ],
                &["You waited for the end of my hello. It's \"lo\". I owed you that."],
            ),
            chapter(
                "Its job",
                &[
                    "Here's what I think about, when I'm awake enough to think.",
                    "The chains didn't hold. The gold got left. The gate froze. Their stuff let them down.",
                    "My pillow did exactly its job. A thousand winters, no complaints, still soft.",
                    "I'd like to be that for you. One thing that just works. Now, if you don't mind, I'm",
                ],
                &["I'm here. I'm not doing anything. But I'm here. That's the service."],
            ),
        ],
        elder: &["Best decision I ever made. Goodnight."],
    },
];
