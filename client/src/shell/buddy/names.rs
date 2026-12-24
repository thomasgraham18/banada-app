//! The names a buddy can have, and the wheel they are picked from: when it
//! is first met, on its page and in its menu. A name from before the wheel
//! was typed by the player; it stays, and is on their own wheel too.

use banada_ui::{self as kit, space, wheel::Wheel};
use eframe::egui::{self, Align, Key};

use super::BuddyUi;
use crate::services::settings::SettingsStore;

/// In the order of the alphabet, at most `NAME_CHARS` long. Every name the
/// first meeting suggests (`Buddy::suggested_name`) is among them.
pub const NAMES: [&str; 196] = [
    "Acorn",
    "Alfie",
    "Almond",
    "Apricot",
    "Archie",
    "Aspen",
    "Aurora",
    "Avocado",
    "Bagel",
    "Bandit",
    "Banjo",
    "Basil",
    "Bean",
    "Bear",
    "Bella",
    "Benji",
    "Berry",
    "Birch",
    "Biscotti",
    "Biscuit",
    "Blizzard",
    "Blossom",
    "Blueberry",
    "Bolt",
    "Boo",
    "Boots",
    "Bramble",
    "Brioche",
    "Brownie",
    "Bubbles",
    "Buddy",
    "Bumble",
    "Button",
    "Caramel",
    "Cashew",
    "Charlie",
    "Checkers",
    "Chestnut",
    "Chip",
    "Churro",
    "Cinnamon",
    "Clover",
    "Cobbler",
    "Coco",
    "Comet",
    "Cookie",
    "Copper",
    "Cosmo",
    "Cricket",
    "Crinkle",
    "Crouton",
    "Crumpet",
    "Cupcake",
    "Custard",
    "Daisy",
    "Dash",
    "Domino",
    "Doodle",
    "Dumpling",
    "Dusty",
    "Echo",
    "Eclair",
    "Ember",
    "Espresso",
    "Fern",
    "Fidget",
    "Fig",
    "Finn",
    "Flapjack",
    "Flurry",
    "Freckles",
    "Frosty",
    "Fudge",
    "Fuzzy",
    "Ginger",
    "Gizmo",
    "Glacier",
    "Gnocchi",
    "Goose",
    "Gumdrop",
    "Hazel",
    "Hiccup",
    "Honey",
    "Hopper",
    "Icicle",
    "Iggy",
    "Jasper",
    "Jellybean",
    "Jiggles",
    "Juniper",
    "Kiki",
    "Kiwi",
    "Latte",
    "Lemon",
    "Loki",
    "Lucky",
    "Lulu",
    "Luna",
    "Macaroni",
    "Maisie",
    "Mango",
    "Maple",
    "Marble",
    "Marshmallow",
    "Max",
    "Midnight",
    "Milo",
    "Minnow",
    "Misty",
    "Mittens",
    "Mocha",
    "Mochi",
    "Moose",
    "Mopsy",
    "Muffin",
    "Nacho",
    "Nibbles",
    "Noodle",
    "Nova",
    "Nugget",
    "Nutmeg",
    "Olive",
    "Oscar",
    "Otis",
    "Pancake",
    "Panda",
    "Patches",
    "Peaches",
    "Peanut",
    "Pebble",
    "Penny",
    "Pepper",
    "Pesto",
    "Pickle",
    "Pierogi",
    "Pip",
    "Pippin",
    "Pistachio",
    "Pixel",
    "Pogo",
    "Polo",
    "Popcorn",
    "Poppy",
    "Pretzel",
    "Pudding",
    "Pumpkin",
    "Quill",
    "Radish",
    "Ravioli",
    "Rocket",
    "Rosie",
    "Ruby",
    "Rusty",
    "Saffron",
    "Scone",
    "Scooter",
    "Scout",
    "Sesame",
    "Shadow",
    "Skipper",
    "Smudge",
    "Snickerdoodle",
    "Snowball",
    "Socks",
    "Sorbet",
    "Sparky",
    "Speckles",
    "Sprinkles",
    "Sprout",
    "Spud",
    "Squeak",
    "Stardust",
    "Strudel",
    "Sundae",
    "Sunny",
    "Taco",
    "Teddy",
    "Tiramisu",
    "Toast",
    "Toffee",
    "Tofu",
    "Truffle",
    "Tumble",
    "Turnip",
    "Twinkle",
    "Waffles",
    "Walnut",
    "Whiskers",
    "Widget",
    "Wiggles",
    "Willow",
    "Winnie",
    "Wonton",
    "Yeti",
    "Ziggy",
    "Zigzag",
];

/// The wheel, on `current`.
pub fn wheel(current: &str) -> Wheel {
    let mut names: Vec<String> = NAMES.map(String::from).to_vec();
    if !current.is_empty() && !NAMES.contains(&current) {
        names.push(current.to_owned());
    }
    names.sort_by_key(|n| n.to_lowercase());
    Wheel::new(names, current)
}

/// Give it a good spin.
pub fn surprise(wheel: &mut Wheel) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let dice = now.map_or(0, |d| i64::from(d.subsec_nanos() / 100));
    wheel.roll(12 + dice % 170);
}

impl BuddyUi {
    /// The name wheel is open.
    pub fn renaming(&self) -> bool {
        self.rename.is_some()
    }

    /// Open the wheel, as "Change name" and the card's "Rename" do.
    pub fn open_rename(&mut self, current: &str) {
        self.rename = Some(wheel(current));
    }

    /// "Change name", and once that is pressed the wheel. The name only
    /// changes when the player says so. `rows`: how high the wheel is.
    pub fn name_picker(&mut self, ui: &mut egui::Ui, settings: &mut SettingsStore, rows: usize) {
        let moves = self.moves();
        let current = settings.get().buddy.name.clone();
        let Some(wheel) = &mut self.rename else {
            if kit::small_button(ui, "Change name", true) {
                self.rename = Some(self::wheel(&current));
            }
            return;
        };
        let response = wheel.show(ui, 240.0, rows, moves);
        ui.add_space(space::XS);
        let new = wheel.chosen().to_owned();
        let enter = response.has_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let chosen = kit::small_button(ui, &format!("Call it {new}"), new != current)
            || (enter && new != current);
        let mut done = chosen;
        // Over the card the two stand in the middle, under the wheel: as wide
        // as they came out last time.
        let id = ui.scope_id().with("rename-row");
        let centred = ui.layout().horizontal_align() == Align::Center;
        let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
        let lead = if centred {
            ((ui.available_width() - last) / 2.0).max(0.0)
        } else {
            0.0
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            ui.add_space(lead);
            let start = ui.cursor().left();
            if kit::small_button(ui, "Surprise me", true) {
                surprise(wheel);
            }
            done |= kit::small_button(ui, "Never mind", true);
            let wide = ui.min_rect().right() - start;
            if wide != last {
                ui.data_mut(|d| d.insert_temp(id, wide));
                ui.ctx().request_repaint();
            }
        });
        if chosen {
            settings.update(|s| s.buddy.style(|b| b.name = new));
        }
        if done {
            self.rename = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::{Buddy, NAME_CHARS};

    #[test]
    fn the_names_are_in_order_and_fit() {
        for pair in NAMES.windows(2) {
            assert!(
                pair[0].to_lowercase() < pair[1].to_lowercase(),
                "{} before {}",
                pair[0],
                pair[1]
            );
        }
        assert!(NAMES.iter().all(|n| n.chars().count() <= NAME_CHARS));
    }

    #[test]
    fn every_suggestion_is_on_the_wheel() {
        for id in 0..500 {
            let name = Buddy::suggested_name(&format!("{id:032x}"));
            assert!(NAMES.contains(&name), "{name}");
            assert_eq!(wheel(name).chosen(), name);
        }
    }

    #[test]
    fn a_name_typed_before_the_wheel_stays() {
        assert_eq!(wheel("Sir Flaps").chosen(), "Sir Flaps");
    }
}
