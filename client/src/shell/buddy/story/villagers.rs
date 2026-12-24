//! The villagers who keep a counter. Nana Moss keeps the Pantry and knows
//! what every buddy likes; she alone calls Mr. Walrus "Archie". Pip is the
//! kid who runs the Snow Market stall and exaggerates what everything is
//! worth. `{name}` is the player's buddy.

use banada_core::buddy::Species;

/// Nana Moss, to anybody who comes into the Pantry.
pub const NANA: &[&str] = &[
    "Sit. Eat. Then tell me what's wrong. In that order.",
    "I've fed every one of them since the day they came up. Some of them twice a day.",
    "They wake up hungry. A thousand winters without supper. Imagine.",
    "Archie was in earlier. Don't tell him I said Archie. Or do. He won't do a thing.",
    "Archie says he doesn't eat between hands. Archie's a liar. Bless him.",
    "I knew that walrus when he had one button on his vest. He's done well.",
    "The twelve eat sensibly. The legends eat like they've been asleep for an age. They have.",
    "Nobody leaves my pantry hungry. Some leave slower.",
    "A treat isn't spoiling them. A treat is saying you noticed. Take two.",
    "The salmon's fresh. The sardines are honest. Pick.",
    "Somebody has to remember what each of them likes. I never wrote any of it down.",
    "I keep a jar for the ones still under the ice. It'll keep. So will they.",
    "You look thin. You all look thin. It's the screens.",
    "{name} has grown since last week. You look the same, dear.",
    "The first thing any of them ate, after the thaw, came out of this pantry.",
    "You kept a fire going. I kept a pot on it. That's a village.",
];

/// What she knows about feeding a buddy of this kind.
pub fn nana_on(species: Species) -> &'static str {
    use Species::*;
    match species {
        Dragon => "{name} wants everything frozen first. I just leave it by the door a minute.",
        Trex => "I cut {name}'s up small. Those arms. We don't mention it.",
        Kraken => "{name} takes eight sardines. One per arm. Says it's only fair.",
        Yeti => "{name} eats with the mitten on. I wash it on Sundays. It lets me.",
        Phoenix => "{name} likes it well done. Everything is, by the time it gets there.",
        Sabertooth => {
            "Soft food for {name}. Those teeth get in the way. Pride gets in the way more."
        }
        Mammoth => "{name} remembers every meal I ever made. Rates them, too. I'm at four stars.",
        Fenrir => "{name} sits before I ask. Good boy. I say it every time. Somebody should have.",
        Cerberus => "Three bowls for {name}. Same size. I measure. I've seen what happens.",
        Megalodon => "{name} asked for a small portion, to look tough. Came back for four more.",
        Minotaur => "{name} says thank you so loud the jars rattle. I never mind.",
        Griffin => {
            "{name} can't choose between fish and meat. Half and half, that one. All the way down."
        }
        Mothman => "{name} only comes after dark. I leave the lamp on and a plate under it.",
        Gremlin => "I hide the tin opener from {name}. Not the tins. The opener.",
        Nessie => "I leave {name}'s by the back door and look away. The plate's always clean.",
        Sloth => "{name} started lunch on Tuesday. I'll clear the plate when it's done.",
        Puffin => "{name} brings its own fish and still asks what's cooking.",
        Fox => "{name} pays in buttons. I take them. I have a jar. It thinks it's robbing me.",
        Seal => "{name} claps when the bowl comes. I'd cook for that alone.",
        Owl => "{name} explains my own recipes to me. Eats every bite, mind.",
        Narwhal => "I thread {name}'s sardines on a ring. It likes a theme.",
        Penguin => "{name} wants its name on the bowl. In lights. It got chalk.",
        Bear => "{name} eats for three and says sorry for two. Sweet thing.",
        Hare => "{name} eats on the run. I just hold the bowl out as it passes.",
        Reindeer => "That nose lights up when the salmon's out. {name} thinks I can't tell.",
        Lynx => "{name} is always hungry and never in a hurry. My favourite kind.",
        Otter => "{name} cracks everything on its belly first. Even soup. I've stopped asking.",
        Crab => "{name} takes the plate out of the door sideways. Always brings it back.",
    }
}

/// Pip, to anybody who comes to the stall.
pub const PIP: &[&str] = &[
    "Welcome to the Snow Market! Everything's rare. Especially the common stuff.",
    "That one? Last one in the whole north. I've got six more out back.",
    "This is worth a banadillion. For you, the price on the tag.",
    "Mr. Walrus's watch is worth a walrusillion. I offered him nine shells. He's thinking.",
    "I'm not small. The stall's big.",
    "Every legend came up holding something. Not one of them will sell. I've asked them all.",
    "I offered the megalodon ten shells for his ring. He showed me his teeth. All of them.",
    "Cerberus wouldn't sell the bone. I asked each head. Separately.",
    "The fox owes me a button. The fox says I owe the fox a button. The owl is our lawyer.",
    "Nana Moss says I exaggerate. That's the biggest lie anyone has ever told.",
    "This hat was worn by a king. Or near a king. It has been in a room.",
    "I was first at the ice when they started coming up. I had a sign. \"Welcome. Hats.\"",
    "{name} looked at this for a whole minute yesterday. I'm only saying.",
    "Buy two and I'll throw in a look at the third.",
    "No refunds. It's not a rule. I've just already spent it.",
    "One day this stall will be a shop. With a door. Doors are worth a fortune.",
    "Isla says she can see my stall from the lighthouse. Free advertising. I owe her nothing.",
    "I'd sell you the northern lights, but somebody owns them. I'm finding out who.",
];
