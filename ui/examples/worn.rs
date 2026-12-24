//! Does everything that can be worn fit a kind? Its four ages in all of it, by
//! the app's own code, as one picture an age: from the front, the side, the back
//! and as the app shows it (rows), in the order of `KINDS` (columns).
//! `cargo run --release -p banada-ui --example worn -- <folder> fox [folder of .glb]`.
//! Without the last, it takes the models that are in the app.

use banada_core::buddy::{Buddy, Species, Stage};
use banada_ui::{
    buddy::{Dressed, Hat},
    buddy3d, model_files, Item,
};
use resvg::tiny_skia::{IntSize, Pixmap, PixmapPaint, Transform};

const SIDE: u32 = 260;
/// What it puts on, and whether all of the buddy is shown.
type Kind = (fn(&mut Dressed), bool);
const KINDS: [Kind; 13] = [
    (|_| {}, false),
    (|d| d.hat = Some(Hat::Toque), false),
    (|d| d.hat = Some(Hat::ChefHat), false),
    (|d| d.hat = Some(Hat::ExplorerCap), false),
    (|d| d.hat = Some(Hat::Visor), false),
    (|d| d.crown = true, false),
    (|d| d.wear = Some(Item::Earmuffs), false),
    (|d| d.hat = Some(Hat::Goggles), false),
    (|d| d.wear = Some(Item::SnowShades), false),
    (|d| d.hat = Some(Hat::Scarf), true),
    (|d| d.wear = Some(Item::BowTie), true),
    (|d| d.hat = Some(Hat::Lantern), true),
    (|d| (d.hat, d.crown) = (Some(Hat::Toque), true), true),
];

fn main() {
    let mut args = std::env::args().skip(1);
    let (out, word, files) = (std::path::PathBuf::from(args.next().expect("a folder")), args.next().expect("a species"), args.next());
    let species = Species::ALL.iter().copied().find(|s| s.word() == word).expect("a species there is");
    std::fs::create_dir_all(&out).unwrap();
    for (stage, age) in Stage::ALL.iter().copied().zip(["hatchling", "fledgling", "grown", "elder"]) {
        let own = files.as_ref().map(|folder| {
            let name = if stage == Stage::Hatchling { format!("{word}.glb") } else { format!("{word}-{age}.glb") };
            std::sync::Arc::new(model_files::Figure::read(&std::fs::read(std::path::Path::new(folder).join(name)).unwrap()).expect("a buddy"))
        });
        let f = own.or_else(|| model_files::of(species, false, stage)).expect("a model");
        let mut sheet = Pixmap::new(SIDE * KINDS.len() as u32, SIDE * 4).unwrap();
        sheet.fill(resvg::tiny_skia::Color::from_rgba8(0x8f, 0xa4, 0xc8, 255));
        for (column, (dress, whole)) in KINDS.iter().enumerate() {
            let mut d = Dressed::plain(Buddy { species, ..Buddy::of("someone") });
            d.stage = stage;
            dress(&mut d);
            for (row, yaw) in [0.0, 1.5, std::f32::consts::PI, f.model.turn].into_iter().enumerate() {
                let rgba = buddy3d::try_on(&f, &d, SIDE, yaw, *whole, row == 3).unwrap();
                let one = Pixmap::from_vec(rgba, IntSize::from_wh(SIDE, SIDE).unwrap()).unwrap();
                sheet.draw_pixmap((column as u32 * SIDE) as i32, (row as u32 * SIDE) as i32, one.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            }
        }
        sheet.save_png(out.join(format!("{word}-{age}.png"))).unwrap();
    }
}
