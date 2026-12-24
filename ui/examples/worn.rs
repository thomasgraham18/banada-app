//! One species at its four ages in everything it can wear, and in the three
//! other looks, on one picture, by the app's own code:
//! `cargo run --release -p banada-ui --example worn -- out.png fox`.

use banada_core::buddy::{Buddy, Species, Stage};
use banada_ui::{
    buddy::{Dressed, Hat},
    buddy3d, Item,
};
use resvg::tiny_skia::{IntSize, Pixmap, PixmapPaint, Transform};

const SIDE: u32 = 240;

fn main() {
    let mut args = std::env::args().skip(1);
    let (out, word) = (
        args.next().expect("a file for the picture"),
        args.next().expect("a species"),
    );
    let species = Species::ALL
        .iter()
        .copied()
        .find(|s| s.word() == word)
        .expect("a species there is");
    let mut kinds: Vec<fn(&mut Dressed)> = vec![|_| {}];
    kinds.extend([
        (|d| d.hat = Some(Hat::Toque)) as fn(&mut Dressed),
        |d| d.hat = Some(Hat::ChefHat),
        |d| d.hat = Some(Hat::ExplorerCap),
        |d| d.hat = Some(Hat::Visor),
        |d| d.hat = Some(Hat::Goggles),
        |d| d.hat = Some(Hat::Lantern),
        |d| d.hat = Some(Hat::Scarf),
        |d| d.wear = Some(Item::BowTie),
        |d| d.wear = Some(Item::SnowShades),
        |d| d.wear = Some(Item::Earmuffs),
        |d| d.wear = Some(Item::AuroraScarf),
        |d| d.crown = true,
        |d| d.look = 1,
        |d| d.look = 2,
        |d| d.look = 3,
    ]);
    let mut sheet = Pixmap::new(SIDE * kinds.len() as u32, SIDE * 4).unwrap();
    sheet.fill(resvg::tiny_skia::Color::from_rgba8(0x14, 0x1c, 0x3a, 255));
    for (row, stage) in Stage::ALL.iter().copied().enumerate() {
        for (column, dress) in kinds.iter().enumerate() {
            let mut d = Dressed::plain(Buddy {
                species,
                ..Buddy::of("someone")
            });
            d.stage = stage;
            dress(&mut d);
            if d.look > 0 && stage != Stage::Elder {
                continue;
            }
            let Some((rgba, _)) = buddy3d::picture(&d, SIDE, false, None) else {
                continue;
            };
            let one = Pixmap::from_vec(rgba, IntSize::from_wh(SIDE, SIDE).unwrap()).unwrap();
            sheet.draw_pixmap(
                column as i32 * SIDE as i32,
                row as i32 * SIDE as i32,
                one.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }
    sheet.save_png(out).unwrap();
}
