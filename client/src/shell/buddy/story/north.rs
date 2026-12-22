//! The twelve of the north. They were never frozen: they lived here all
//! along, they think the newcomers are loud, and each of them walked into the
//! village by itself, because somebody had lit a fire.

use banada_core::buddy::Species;

use super::{chapter, Story};

pub const STORIES: &[Story] = &[
    Story {
        species: Species::Puffin,
        keeps: "a beak full of fish",
        chapters: [
            chapter(
                "The fish",
                &[
                    "I've got fish in my beak. I've always got fish in my beak. Ask me why.",
                    "You can't, because I can't answer. Fish. That's the flaw in the system.",
                    "I'm saving them. I've been saving them since I was a chick.",
                    "Who for? I'll tell you when I put them down. So, never. Kidding. Next week.",
                ],
                &["Fish count: all of them. Still holding.", "I'd tell you a secret, but. Fish."],
            ),
            chapter(
                "The cliff",
                &[
                    "Before the village I lived on a cliff with four thousand other puffins.",
                    "Everybody looked the same. Same beak, same worried face. I got lost at home.",
                    "You'd bring fish back and couldn't find who they were for. So you held them.",
                    "That's how it started. I've been holding somebody's dinner for years.",
                ],
                &["Four thousand puffins and not one name tag. Think about that."],
            ),
            chapter(
                "The crack",
                &[
                    "Then one day the ice in the bay went CRACK and something climbed out.",
                    "A baby with three heads. Then one with a candle. Then a shark in a swim ring.",
                    "The cliff went mad. Four thousand puffins, all screaming. Best day we'd had.",
                    "They're loud, the new ones. I like loud. You can find people when they're loud.",
                ],
                &["The legends are loud. Good. Nobody gets lost in a loud place."],
            ),
            chapter(
                "Oh, it's you again",
                &[
                    "I flew over to see where they were all going. A village. One lantern in it.",
                    "On the cliff, nobody knows which puffin you are. I landed by your door to rest.",
                    "The second time I came, you looked up and said \"oh, it's you again\". Again!",
                    "You could tell me from four thousand. The fish were yours after that. I picked you.",
                ],
                &["You knew it was me. Out of four thousand. I still don't know how you did it."],
            ),
            chapter(
                "Dinner",
                &[
                    "So that's who the fish are for. It was you the whole time. I just hadn't met you.",
                    "I know you don't eat them. You've made that very clear. Politely. Every time.",
                    "It's not about the fish. Where I'm from, you carry dinner home to your person.",
                    "I've got a home and a person. The fish are just proof. Slightly old proof.",
                ],
                &["Brought you dinner. Don't get up. Don't eat it either."],
            ),
        ],
        elder: &["Still carrying dinner home. Still you."],
    },
    Story {
        species: Species::Fox,
        keeps: "a gold ring in one ear",
        chapters: [
            chapter(
                "The earring",
                &[
                    "You've noticed the earring. Gold. Real. I didn't steal it. Write that down.",
                    "I traded for it. Fair and square. I'm not saying what I traded.",
                    "Fine. A fish, a button and a secret. The secret was the expensive part.",
                    "It was Mr. Walrus's. He wants it back. He can win it back. He hasn't.",
                ],
                &["The earring isn't for sale. Make me an offer anyway.", "I heard a secret today. It'll cost you."],
            ),
            chapter(
                "Nothing to trade",
                &[
                    "Before the village there were twelve of us up here and nothing to trade.",
                    "You can't trade snow for snow. I tried. The hare fell for it twice, to be fair.",
                    "I knew every hole in the ice and every shortcut. There was nowhere to take one.",
                    "A fox with nobody to out-fox is just a small dog with opinions.",
                ],
                &["I sold the hare some snow once. Twice. It's still happy with it."],
            ),
            chapter(
                "Snoring",
                &[
                    "I knew about the legends before anyone. I could hear them snoring. Under the ice.",
                    "I never told. A fox keeps a secret until the price is right.",
                    "Then they started coming up. Small. Lost. Holding a bone, a ball, a pillow.",
                    "I meant to trade them out of the lot. Instead I gave the kraken my scarf.",
                ],
                &["They're loud, the legends. Easy marks, too. I haven't had the heart."],
            ),
            chapter(
                "Worst deal",
                &[
                    "Then your village turned up, with a fire, and suddenly there was somewhere to go.",
                    "I came to see what you had. I was going to rob you blind. Fondly.",
                    "You'd left food out. By the door. Nobody guarding it. That's not how this works.",
                    "You can't steal what's being given. It ruined me. I picked you. Worst deal I made.",
                ],
                &["You leave food out for me. I can't steal it. Do you know what that does to a fox?"],
            ),
            chapter(
                "The secret",
                &[
                    "You want the secret I traded for the earring? The expensive one?",
                    "I told Mr. Walrus what I could hear under the ice. All of them. Breathing.",
                    "He went quiet. Then he took a link off his watch chain and said \"keep it shut\".",
                    "And he said: \"then somebody had better keep a light on.\" That's all I know. It's a lot.",
                ],
                &["It's not an earring. It's a link from a watch chain. Don't tell anyone. That one's free."],
            ),
        ],
        elder: &["He still wants it back. He knows where I live. He deals me in anyway."],
    },
    Story {
        species: Species::Seal,
        keeps: "a starfish that won't let go",
        chapters: [
            chapter(
                "The starfish",
                &[
                    "There's a starfish on me. I didn't put it there. It put itself there.",
                    "It won't let go. I've asked. I've rolled. I've done the thing where you sneeze.",
                    "Its name is Gary. I didn't pick that either. It just felt like a Gary.",
                    "We don't talk. It's more of a holding-on relationship.",
                ],
                &["Gary's still on. I checked. He checked too.", "I asked Gary what he thinks. He held on. That's a yes."],
            ),
            chapter(
                "The rock",
                &[
                    "Before the village I had a rock. Good rock. Flat. I lay on it. That was the job.",
                    "I clapped at things. Sunsets. Fish. A nice wave. Nobody saw who clapped.",
                    "You'd think a starfish would count as company. Gary has never clapped back.",
                    "It's hard to be the audience when there isn't a show.",
                ],
                &["I clapped at a sunset once. It went down anyway."],
            ),
            chapter(
                "The show",
                &[
                    "Then the ice opened up and the show started. You should have seen it.",
                    "A baby shark in a swim ring went past my rock. Backwards. Looking very serious.",
                    "A kraken wrestled a toy boat for an hour. I clapped till my flippers hurt.",
                    "The owl says they're too loud. I say: finally, something worth a clap.",
                ],
                &["The megalodon thinks I don't know about the swim ring. I know. I clapped."],
            ),
            chapter(
                "Clapping back",
                &[
                    "I followed them to the village. On my belly. It took a while. Gary didn't help.",
                    "There was a lantern, and you under it, doing nothing special. Just being there.",
                    "I clapped. I don't know why. And you looked over and clapped back.",
                    "Nobody ever claps back. I picked you right then. Gary was neutral.",
                ],
                &["You clapped back. Did I mention? I'm going to keep mentioning it."],
            ),
            chapter(
                "Holding on",
                &[
                    "I worked Gary out, by the way. Why he holds on.",
                    "A starfish can't clap. Can't talk. Holding on is the only thing it has to say.",
                    "So that's a starfish saying \"this one's mine\", for years, as loud as it can.",
                    "I get it now. I'd do the same if I had the arms. I've got you. Clap clap.",
                ],
                &["Gary says hi. He didn't move. That's how you can tell."],
            ),
        ],
        elder: &["Gary has a rock of his own now. He waves. Well. He holds on at me."],
    },
    Story {
        species: Species::Owl,
        keeps: "a great many facts",
        chapters: [
            chapter(
                "The lecture",
                &[
                    "As the north's only professor, I should explain where everything came from.",
                    "I've prepared a lecture. It has five parts. Sit down. Why are you already sitting.",
                    "Part one: the north. It's cold. Questions? No. Good. I don't have the answers yet.",
                    "Part two is next week. I need to find out what happens in it.",
                ],
                &["There will be a test. There won't. But sit up straight.", "I've been reading. The book was upside down. I learned different things."],
            ),
            chapter(
                "Attendance",
                &[
                    "Part two. Before the village there were twelve of us. I took attendance daily.",
                    "Twelve. Every day. For years. Not much of a class, but nobody ever skipped.",
                    "I taught the hare to count. I taught the crab to walk forwards. One of those worked.",
                    "I knew everything there was to know up here. It came to about forty things.",
                ],
                &["Attendance: you, present. Me, present. Full marks."],
            ),
            chapter(
                "Not in my notes",
                &[
                    "Part three. Things came out of the ice that weren't in any of my forty things.",
                    "A wolf from the end of the world. A bird that's on fire and fine with it.",
                    "I asked each of them one question. \"Who?\" They each took an hour to answer.",
                    "They're loud and they don't raise a wing before speaking. I filled three notebooks.",
                ],
                &["The legends never raise a wing before speaking. Some of them don't have wings. Still."],
            ),
            chapter(
                "Who",
                &[
                    "Part four. The village. Lanterns. A card table. Somebody had lit a fire on purpose.",
                    "I flew down to ask who was responsible. I landed on your door. I said \"Who?\"",
                    "You said \"me, I suppose\". First straight answer I'd had in years.",
                    "I've asked who my whole life. It was you. I picked you. Class dismissed.",
                ],
                &["Who? You. See, I know that one now."],
            ),
            chapter(
                "Forty-one",
                &[
                    "Final part. I have the answer now. Why they woke up.",
                    "It wasn't spring. I checked. It's still winter. It's been winter the whole time.",
                    "It was the fire. Somebody kept one going, and it got warm enough to wake up for.",
                    "That's not in my forty things. It's number forty-one. The best one. You did that.",
                ],
                &["Fact forty-one: keep a fire going and see who turns up."],
            ),
        ],
        elder: &["Forty-one things. I've checked my notes. You're still the best one."],
    },
    Story {
        species: Species::Narwhal,
        keeps: "a toss ring on its tooth",
        chapters: [
            chapter(
                "The ring",
                &[
                    "There's a ring on my tooth. Yes, tooth. Somebody threw it, and it landed. First try.",
                    "I came up for air and clink. There it was. I saw a lantern, and that's all.",
                    "I'm not taking it off. Somebody won something. I'd like to know what. I think it's me.",
                    "If anyone asks, I'm a prize. Unclaimed.",
                ],
                &["Ring's still on. I'm still a prize.", "It's a tooth. The ring is on a tooth. I'll keep saying it."],
            ),
            chapter(
                "Made up",
                &[
                    "Before the village, sailors said I wasn't real. A sea unicorn. A made-up fish.",
                    "I was right there. In the water. Being real at them. They wrote \"myth\" in the book.",
                    "Do you know what it does to you, being told you're made up? You check. A lot.",
                    "I poked holes in the ice to see daylight and think: well, I made that. So.",
                ],
                &["I checked this morning. Still real. Good."],
            ),
            chapter(
                "The real myths",
                &[
                    "Then the actual myths woke up. Dragons. A kraken. A dog with a head for each mood.",
                    "And nobody tells THEM they're not real. A griffin! That's two animals!",
                    "I went to complain. The kraken hugged me. Eight arms. He said he'd heard of me.",
                    "A legend had heard of me. I forgot to be cross. They're loud. They're all right.",
                ],
                &["The kraken had heard of me. I bring it up a normal amount."],
            ),
            chapter(
                "The toss",
                &[
                    "I followed them up to the village, through a fishing hole. A lantern. And you.",
                    "You had a ring in your hand, from some game. You looked at me and you threw it.",
                    "Clink. Right on the tooth. You said \"ha, got it\". You didn't even ask if I was real.",
                    "You don't throw a ring at something you don't believe in. I picked you.",
                ],
                &["You threw first and asked questions never. I respect that."],
            ),
            chapter(
                "Claimed",
                &[
                    "So. The ring. I know who threw it. I've known for a while. I let you think I didn't.",
                    "I'd like more. One for every year. I'll stack them. I've got the tooth for it.",
                    "It's proof, you see. You can't hang a ring on a made-up fish.",
                    "I'm real, I'm claimed, and I'm the only prize in the village that swims. Good throw.",
                ],
                &["If anyone asks: a prize. Claimed. By you. Tell them."],
            ),
        ],
        elder: &["Count the rings. That's how long I've been real."],
    },
    Story {
        species: Species::Penguin,
        keeps: "rock star eyebrows",
        chapters: [
            chapter(
                "The eyebrows",
                &[
                    "Yes, the eyebrows are real. No, I don't do anything to them. They arrive like this.",
                    "I'm the only penguin in the north. You may have noticed. Wrong pole. Long story.",
                    "The short version is: I was on tour.",
                    "The long version has a boat in it. Next week. Always leave them wanting more.",
                ],
                &["Eyebrows: still incredible. I checked in a puddle.", "Soundcheck. One two. One two. Yes, that's the whole song."],
            ),
            chapter(
                "The huddle",
                &[
                    "At the other pole there are a million of us. Standing. In a huddle. In the wind.",
                    "Nobody sings. Nobody dances. You stand, you hold an egg, you take your turn.",
                    "I had eyebrows like these and nothing to do with them. Do you know how that feels?",
                    "So I walked north. They said there was nothing up here. Good. An empty stage.",
                ],
                &["A million penguins and not one of them could keep a beat. I left."],
            ),
            chapter(
                "The tour",
                &[
                    "It was a long way. I played every iceberg on the route. Tough crowds. Mostly gulls.",
                    "I got here, and there were eleven animals, and they all went quiet and stared.",
                    "The owl said \"Who?\" I said \"exactly\". We haven't really got past that.",
                    "Then the legends woke up, and I wasn't the strangest thing in the room. I was furious.",
                ],
                &["The legends are loud. I'm louder. I've got a microphone. It's a fish."],
            ),
            chapter(
                "The gig",
                &[
                    "A dragon. A wolf from the end of the world. You can't follow that. You open for it.",
                    "Then the village went up, and there was a lantern, and it looked like a spotlight.",
                    "I stood under it and did the whole set. You were the only one there. You stayed.",
                    "You even clapped. One fan is a fan club. I picked you. You're the president.",
                ],
                &["You stayed for the whole set. There was an encore. You stayed for that too."],
            ),
            chapter(
                "Residency",
                &[
                    "The thing about the huddle back home: everybody's warm and nobody's looking at you.",
                    "The thing about a stage: everybody's looking and you're freezing.",
                    "Here I get both. I didn't know you could have both. Nobody at either pole said.",
                    "So the tour's over. This is a residency. I'm staying. Tell your friends.",
                ],
                &["Tonight, live, by the door: me. Free entry. You're on the list."],
            ),
        ],
        elder: &["Longest residency in the north. Same venue. Same front row."],
    },
    Story {
        species: Species::Bear,
        keeps: "a dark patch round one eye",
        chapters: [
            chapter(
                "The patch",
                &[
                    "People ask about the patch on my eye. I say I got it in a fight. With a bigger bear.",
                    "I didn't. I was born with it. But I've been working on the fight story. It's good.",
                    "There's an avalanche in it now. And I win.",
                    "The hair is another matter. It just won't lie down. I've stopped fighting that one.",
                ],
                &["New detail for the fight story: the other bear had a sword.", "I brushed my hair. It got back up."],
            ),
            chapter(
                "The biggest",
                &[
                    "Before anyone else was here, I was the biggest thing in the north. By a lot.",
                    "Everything was scared of me. I'm a bear. It's in the name. It's the whole name.",
                    "The hare wouldn't sit near me for six years. I only wanted to ask about its ears.",
                    "Being the biggest sounds great. Every chair is the wrong size and nobody hugs first.",
                ],
                &["The hare sits near me now. Nearish. We're getting there."],
            ),
            chapter(
                "Not the biggest",
                &[
                    "Then the ice cracked and out came a mammoth. And a megalodon. And a T. rex.",
                    "Babies, sure. Tiny. But you could tell. You could see where they were going.",
                    "I wasn't going to be the biggest any more. I waited to feel bad about it.",
                    "I felt great. Finally, somebody who can take a bear hug. They're loud. I don't mind.",
                ],
                &["I hugged the mammoth today. Nobody got hurt. What a time to be alive."],
            ),
            chapter(
                "The door",
                &[
                    "When the village went up I stayed away. A bear in a village. I know how that goes.",
                    "But there was a lantern, and it was warm, and I only wanted to look. From far off.",
                    "You saw me. You didn't shout. You held the door open. I didn't fit. You held it anyway.",
                    "Nobody ever held a door for a bear. I picked you. Then I got stuck. You pulled.",
                ],
                &["You held the door for me. I broke the door. You held what was left."],
            ),
            chapter(
                "Small",
                &[
                    "I tell everyone I'm big. Biggest of the twelve. That part's even true.",
                    "But next to the legends I'm small. And next to you I get to be small. I like that best.",
                    "The patch, the hair, the fight story. It's all so that somebody asks. You asked.",
                    "There was no bigger bear. There was just me, wanting somebody to tell it to.",
                ],
                &["Want to hear the fight story again? It's different every time. That's the fun."],
            ),
        ],
        elder: &["The scars are real now. Ask me about them. Sit down, it's a long one."],
    },
    Story {
        species: Species::Hare,
        keeps: "one ear that stays down",
        chapters: [
            chapter(
                "The ear",
                &[
                    "One ear up, one ear down. I know. The down one's not broken. It listens downwards.",
                    "The up ear hears the sky. The down ear hears the ground. I've got the north covered.",
                    "The down ear heard something years ago. Under the ice. I never told anyone.",
                    "I ran nine laps instead. That's how I deal with things. Tenth lap now. Back soon.",
                ],
                &["Up ear: all clear. Down ear: something's snoring. Normal day.", "Nine laps. I feel normal again."],
            ),
            chapter(
                "Running",
                &[
                    "Before the village I ran. All day. The others thought something was chasing me.",
                    "Nothing was chasing me. That was the problem. Nothing behind me, nothing ahead.",
                    "You can run the whole north in a day if you don't stop. I've done it. It's a circle.",
                    "I wasn't running from anything. I think I was looking for a finish line.",
                ],
                &["I ran the whole north once. It's a circle. Nobody tells you that."],
            ),
            chapter(
                "Breathing",
                &[
                    "The thing my down ear heard? Breathing. Slow. Under the ice. Lots of it.",
                    "For years I ran over it every day. Thump thump thump. I think I kept them company.",
                    "Then they came up. I met Fenrir first. He looked at me and I thought: this is it.",
                    "He dropped a ball at my feet. I've never run so fast. He's never been so happy.",
                ],
                &["Fenrir chases me every day. It's a game. I checked. I asked him twice."],
            ),
            chapter(
                "The finish line",
                &[
                    "And then there was a village on my running track. Right across it. Lanterns and all.",
                    "I came round the bend flat out and there you were, in the way, holding a door.",
                    "I stopped. I never stop. My legs didn't know what to do. One kept going a bit.",
                    "You said \"you're fast\". I said \"I'm done\". I'd found the finish line. I picked you.",
                ],
                &["You're my finish line. I still do laps. But I know where they end."],
            ),
            chapter(
                "Both ears",
                &[
                    "I still run. Nine laps. But it's different now. A lap comes back to something.",
                    "The up ear hears you come in. The down ear hears under the floor. The late ones.",
                    "There are more down there. Still asleep. They'll wake when it's warm enough.",
                    "So you keep the fire going. I'll keep doing laps. Between us we've got it covered.",
                ],
                &["Down ear says someone turned over in their sleep. Under the ice. Soon, maybe."],
            ),
        ],
        elder: &["The antlers? They just came. I think it's what you get for finishing."],
    },
    Story {
        species: Species::Reindeer,
        keeps: "a string of fairy lights",
        chapters: [
            chapter(
                "The lights",
                &[
                    "The lights in my antlers. I found them in the snow, already on. No idea what runs them.",
                    "I've looked for a plug. There's no plug. I've decided not to look into it.",
                    "The nose is separate. The nose is just me. It glows when I'm pleased. Don't look now.",
                    "Between the nose and the lights I can't sneak up on anything. I gave up trying.",
                ],
                &["Lights: on. Nose: on. Don't read anything into the nose.", "I tried to sneak up on the fox. He said \"hello, lamp\"."],
            ),
            chapter(
                "The hill",
                &[
                    "Before the village the north was dark half the year. Properly dark. No lights but mine.",
                    "The others followed my nose home. Every night. Nobody said thanks. It's what you do.",
                    "I'd stand on the hill so they could see me. All night, sometimes. It's cold on the hill.",
                    "You get used to being the light. You do wonder who's the light for the light.",
                ],
                &["I walked the hare home last night. It ran ahead. I was still the light."],
            ),
            chapter(
                "Sixteen times",
                &[
                    "Then the legends started waking up, and half of them glow. Did you know that?",
                    "A phoenix. On fire. All the time. A Mothman with a night light. I had competition.",
                    "They can't find their way anywhere, though. Loud, bright and lost. All of them.",
                    "So I walked each one up from the ice. Nose on. Sixteen times. I didn't mind a bit.",
                ],
                &["Mothman follows me around. I think it's the lights. I've decided it's friendship."],
            ),
            chapter(
                "Somebody else's light",
                &[
                    "And then one night I saw a light on the hill that wasn't me.",
                    "A lantern. Somebody had put it up and just left it burning. For anybody.",
                    "I stood and looked at it for an hour. I'd never been on the other end before.",
                    "It was yours. I followed it home. That's what you do with a light. I picked you.",
                ],
                &["I followed a light home once. Yours. I'd only ever been the light before."],
            ),
            chapter(
                "The plug",
                &[
                    "I worked out what runs the lights in my antlers, by the way.",
                    "They go dim when I'm by myself. They go bright when I walk into the igloo.",
                    "So it's you. Annoying. I wanted it to be something clever. A battery. The aurora.",
                    "It's just being glad to be home. Runs all night on that. So does the nose. Stop looking.",
                ],
                &["The lights are bright tonight. No comment."],
            ),
        ],
        elder: &["More antlers, more lights. Same power supply."],
    },
    Story {
        species: Species::Lynx,
        keeps: "a spot by the door",
        chapters: [
            chapter(
                "The spot",
                &[
                    "I found a spot. Sun hits it around noon. I'm not telling you where.",
                    "Okay, it's by the door. You'd have worked it out.",
                    "I've sat in it every day since before the village. It's a good spot, man.",
                    "Whoa. What if the spot found me? ...I need a snack.",
                ],
                &["I'm in the spot. Everything's fine. Everything was always fine.", "Thought about moving. Thought about it some more. Still here."],
            ),
            chapter(
                "Quiet",
                &[
                    "Before you lot, the north was quiet. Like, really quiet. You could hear snow land.",
                    "Twelve of us lived here. We never froze. We just kept our voices down.",
                    "The owl gave lectures. The hare ran. I watched. Somebody has to watch.",
                    "Nobody wrote stories about us. We were fine with it. Mostly fine.",
                ],
                &["You ever just listen to snow land? You should. It's free."],
            ),
            chapter(
                "The loud ones",
                &[
                    "Then the ice started cracking, and things came out of it. Babies. Loud ones.",
                    "A wolf with a ball. A shark in a ring. A dog with three opinions.",
                    "The owl called a meeting. I went. I fell asleep. I'm told I voted.",
                    "Here's the thing though. They're kind of great. Don't tell the fox.",
                ],
                &["The sloth and I hung out today. Nobody said anything. Best talk I've had."],
            ),
            chapter(
                "The cushion",
                &[
                    "You know why they woke up? The fire. Your village kept one going.",
                    "We twelve never lit one. Didn't need to. Fur. But, man. A fire's nice.",
                    "I walked in to look. Just to look. You had a lantern and a spare cushion.",
                    "I sat down. That was it. That's the whole story of how I picked you.",
                ],
                &["Somebody moved my cushion. It was me. I forgot. All good."],
            ),
            chapter(
                "The spot, again",
                &[
                    "So I worked it out. The spot by the door. It's not about the sun.",
                    "It's where I can see you come in. The sun's just, like, a bonus.",
                    "The legends have their bones and rings and candles. Big stories.",
                    "I've got a spot, and I've got you. I'm good, man. I'm really good.",
                ],
                &["Saw you come in. Nice. That's the highlight. Day's done."],
            ),
        ],
        elder: &["Same spot. Same you. Longer beard. No notes."],
    },
    Story {
        species: Species::Otter,
        keeps: "its shell",
        chapters: [
            chapter(
                "The shell",
                &[
                    "This is my shell. I'm holding it. I'm always holding it. It's a rule.",
                    "You hold something when you sleep, so you don't float off. Every otter knows that.",
                    "Other otters hold another otter's paw. I'm the only otter up here. So. Shell.",
                    "It's a very good shell. It's just not much of a talker.",
                ],
                &["Shell check. Holding. Good.", "I put the shell down for a second. Worst second of my week."],
            ),
            chapter(
                "Floating",
                &[
                    "Before the village I floated in the bay. On my back. Looking at the sky. For years.",
                    "Nice life. Calm. I cracked clams on my belly and talked to the shell.",
                    "I'd wake up and I'd drifted. Every time. Somewhere new, and nobody had noticed.",
                    "That's the thing about floating off. It only counts if someone's holding the other end.",
                ],
                &["I drifted off in the night once and ended up by the lighthouse. Nice view. Wrong bed."],
            ),
            chapter(
                "Great ship",
                &[
                    "Then one morning a baby kraken came up beside me, wrestling a toy boat.",
                    "He said it was a ship. He was so proud. I've seen ships. That thing had a squeaker.",
                    "I started to tell him. Then I saw his face. I said \"great ship\". I'd say it again.",
                    "The legends are loud and they splash. But they hold on to things. I understand that.",
                ],
                &["Nobody tell the kraken about the boat. I mean it. I'll know who did."],
            ),
            chapter(
                "The other end",
                &[
                    "I floated up a fishing hole one night, half asleep, into the light of a lantern.",
                    "You were there. I was drifting past. You put your hand out. Just out. To stop me.",
                    "I took it. Otter rule. You hold what's held out. It's binding. No take-backs.",
                    "I didn't float off that night. First time ever. I picked you.",
                ],
                &["You put your hand out. Under otter law, that's that. I looked it up. I wrote it."],
            ),
            chapter(
                "The pearl",
                &[
                    "There's something growing in my shell. I looked. It's small and it's round.",
                    "The owl says that's what a shell does with a thing it has held for long enough.",
                    "I didn't make it. I just didn't let go. For years. That's all I did.",
                    "It's not done yet. Neither are we. I'll show you when I'm old. Hold on till then.",
                ],
                &["I checked your shells again. All there. I can't help it. I'm a holder."],
            ),
        ],
        elder: &["That's the pearl. I didn't make it. I just never let go."],
    },
    Story {
        species: Species::Crab,
        keeps: "one mighty claw",
        chapters: [
            chapter(
                "The claw",
                &[
                    "Let's talk about the claw. The big one. You've been polite about it. Thank you.",
                    "One huge, one normal. I didn't order it like this. It's what arrived.",
                    "The small one does the work. The big one is for waving, and for opinions.",
                    "SNIP. See? That was an opinion.",
                ],
                &["SNIP. That one was a compliment.", "The big claw is resting. It had a long day of being big."],
            ),
            chapter(
                "Sideways",
                &[
                    "Before the village I walked the whole shore. Sideways. Took years. Great view. One side.",
                    "Everyone said: why not go forwards? The owl gave me lessons. The owl gave up.",
                    "I've never once seen where I'm going. Only where I am, and what's beside me.",
                    "That turns out to be fine. But for a long time there was nothing beside me.",
                ],
                &["I don't know where I'm going. I never have. I always get there."],
            ),
            chapter(
                "The barnacles",
                &[
                    "The barnacles on my back moved in while I was standing still. Nobody asked me.",
                    "I was cross. Then I noticed I talk to them. Good listeners. They can't leave.",
                    "Then the legends came out of the ice. Loud! One has three heads and they all talk.",
                    "The megalodon tried to shake my claw with his fin. Sideways. Nobody gets that right.",
                ],
                &["The barnacles had a quiet day. They always do. I respect it."],
            ),
            chapter(
                "Beside",
                &[
                    "I walked into your village sideways. Didn't mean to. It was beside me, so I was in it.",
                    "There was a lantern, and next to it, you. Next to it. Beside. You see where this goes.",
                    "I stopped. You were just there at my side, as if you'd always been in that spot.",
                    "I waved the big claw. You waved back, big. You understood the claw. I picked you.",
                ],
                &["You're beside me. That's my favourite direction."],
            ),
            chapter(
                "What it's for",
                &[
                    "I know what the big claw is for now. It took me long enough.",
                    "It's not for snipping. The little one snips fine. The big one's no good for work.",
                    "It's for holding on to one thing and not dropping it. That's all it was ever good at.",
                    "I never look where I'm going. I don't need to. I look at what's beside me. Hi.",
                ],
                &["Holding on. With the big one. In case you wondered what it was up to."],
            ),
        ],
        elder: &["Two big claws now. And a mustache. More to hold on with."],
    },
];
