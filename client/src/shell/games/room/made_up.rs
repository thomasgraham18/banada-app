//! Tiny games that stand in for three real ones in the tests: one that may be
//! played for a pot, one that only is, and one that never is.

use banada_core::{
    gamenight_result::NightGame,
    pot::Pot,
    rooms::{BotStyle, Dice, GameKind, Rules},
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::screens::{Look, Screen, Seated};

#[derive(Serialize, Deserialize)]
pub struct Made<const G: u8>;

macro_rules! made {
    ($n:literal, $game:ident, $name:literal, $pot:ident) => {
        impl Rules for Made<$n> {
            const GAME: NightGame = NightGame::$game;
            const NAME: &'static str = $name;
            const MIN_SEATS: usize = 2;
            const MAX_SEATS: usize = 6;
            const TURN_SECS: Option<u32> = None;
            const POT: Pot = Pot::$pot;
            type Move = ();
            type View = ();
            fn new(_: usize, _: &Value, _: u64, _: &mut Dice) -> Self {
                Made
            }
            fn turn(&self) -> Vec<usize> {
                Vec::new()
            }
            fn play(&mut self, _: usize, _: (), _: u64, _: &mut Dice) -> bool {
                false
            }
            fn view(&self, _: Option<usize>) {}
            fn winners(&self) -> Option<Vec<usize>> {
                None
            }
            fn bot(&self, _: usize, _: BotStyle, _: &mut Dice) {}
        }
    };
}

made!(0, Dice, "Snowballs", May);
made!(1, Cards, "Icicles", Only);
made!(2, Draw, "Doodles", Never);

pub static KINDS: [GameKind; 3] = [
    GameKind::of::<Made<0>>(),
    GameKind::of::<Made<1>>(),
    GameKind::of::<Made<2>>(),
];

struct Board;

impl Screen for Board {
    fn show(&mut self, ui: &mut egui::Ui, _: &Seated) -> Option<Value> {
        ui.label("A made-up board");
        None
    }
}

pub fn screen(game: NightGame) -> Option<(Look, Box<dyn Screen>)> {
    KINDS.iter().any(|k| k.game == game).then(|| {
        (
            Look {
                about: "Made up.",
                short: "Made up",
                color: banada_ui::accent,
                picture: super::super::pictures::igloo21,
            },
            Box::new(Board) as Box<dyn Screen>,
        )
    })
}
