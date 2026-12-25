//! The names a buddy is suggested, for whoever has no idea of their own: when
//! it is first met and on its card. Any other can be typed (`core::naming`
//! says which).

/// In the order of the alphabet, at most `NAME_CHARS` long. Every name the
/// first meeting suggests (`Buddy::suggested_name`) is among them.
pub const NAMES: [&str; 196] = [
    "Acorn", "Alfie", "Almond", "Apricot", "Archie", "Aspen", "Aurora", "Avocado", "Bagel", "Bandit", "Banjo",
    "Basil", "Bean", "Bear", "Bella", "Benji", "Berry", "Birch", "Biscotti", "Biscuit", "Blizzard", "Blossom",
    "Blueberry", "Bolt", "Boo", "Boots", "Bramble", "Brioche", "Brownie", "Bubbles", "Buddy", "Bumble",
    "Button", "Caramel", "Cashew", "Charlie", "Checkers", "Chestnut", "Chip", "Churro", "Cinnamon", "Clover",
    "Cobbler", "Coco", "Comet", "Cookie", "Copper", "Cosmo", "Cricket", "Crinkle", "Crouton", "Crumpet",
    "Cupcake", "Custard", "Daisy", "Dash", "Domino", "Doodle", "Dumpling", "Dusty", "Echo", "Eclair", "Ember",
    "Espresso", "Fern", "Fidget", "Fig", "Finn", "Flapjack", "Flurry", "Freckles", "Frosty", "Fudge", "Fuzzy",
    "Ginger", "Gizmo", "Glacier", "Gnocchi", "Goose", "Gumdrop", "Hazel", "Hiccup", "Honey", "Hopper", "Icicle",
    "Iggy", "Jasper", "Jellybean", "Jiggles", "Juniper", "Kiki", "Kiwi", "Latte", "Lemon", "Loki", "Lucky",
    "Lulu", "Luna", "Macaroni", "Maisie", "Mango", "Maple", "Marble", "Marshmallow", "Max", "Midnight", "Milo",
    "Minnow", "Misty", "Mittens", "Mocha", "Mochi", "Moose", "Mopsy", "Muffin", "Nacho", "Nibbles", "Noodle",
    "Nova", "Nugget", "Nutmeg", "Olive", "Oscar", "Otis", "Pancake", "Panda", "Patches", "Peaches", "Peanut",
    "Pebble", "Penny", "Pepper", "Pesto", "Pickle", "Pierogi", "Pip", "Pippin", "Pistachio", "Pixel", "Pogo",
    "Polo", "Popcorn", "Poppy", "Pretzel", "Pudding", "Pumpkin", "Quill", "Radish", "Ravioli", "Rocket",
    "Rosie", "Ruby", "Rusty", "Saffron", "Scone", "Scooter", "Scout", "Sesame", "Shadow", "Skipper", "Smudge",
    "Snickerdoodle", "Snowball", "Socks", "Sorbet", "Sparky", "Speckles", "Sprinkles", "Sprout", "Spud",
    "Squeak", "Stardust", "Strudel", "Sundae", "Sunny", "Taco", "Teddy", "Tiramisu", "Toast", "Toffee", "Tofu",
    "Truffle", "Tumble", "Turnip", "Twinkle", "Waffles", "Walnut", "Whiskers", "Widget", "Wiggles", "Willow",
    "Winnie", "Wonton", "Yeti", "Ziggy", "Zigzag",
];

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::{Buddy, NAME_CHARS};

    #[test]
    fn the_names_are_in_order_and_fit() {
        for pair in NAMES.windows(2) {
            assert!(pair[0].to_lowercase() < pair[1].to_lowercase(), "{} before {}", pair[0], pair[1]);
        }
        assert!(NAMES.iter().all(|n| n.chars().count() <= NAME_CHARS));
    }

    #[test]
    fn the_first_suggestion_is_one_of_them() {
        for id in 0..500 {
            let name = Buddy::suggested_name(&format!("{id:032x}"));
            assert!(NAMES.contains(&name), "{name}");
        }
    }
}
