use std::cell::Cell;

use banada_core::aura::{Aura, Shape};

use super::*;

thread_local! {
    /// Pictures the processor has drawn on this thread.
    pub(super) static PROCESSOR: Cell<u32> = const { Cell::new(0) };
}

/// Nothing a buddy can wear may send it to the processor while the card can
/// draw: every animal and the alien, at every stage and by night, plain and in
/// each of the three looks, with each shape of aura and none. Every screen of
/// the app and of Admin draws a buddy through these two.
#[test]
fn no_way_of_dressing_one_leaves_it_to_the_processor() {
    let ctx = eframe::egui::Context::default();
    let mut left = Vec::new();
    let mut drawn = 0;
    let mut shown = ctx.run_ui(Default::default(), |ui| {
        let painter = ui.ctx().layer_painter(eframe::egui::LayerId::background());
        let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(160.0, 160.0));
        let auras: Vec<Option<Shape>> = std::iter::once(None).chain(Shape::ALL.iter().copied().map(Some)).collect();
        for species in Species::ALL.iter().copied() {
            for alien in [false, true] {
                for (stage, night) in Stage::ALL.iter().map(|s| (*s, false)).chain([(Stage::Elder, true)]) {
                    for look in 0..=3u8 {
                        let mut d = Dressed::plain(banada_core::buddy::Buddy { species, ..banada_core::buddy::Buddy::of("test") });
                        (d.stage, d.night, d.alien, d.look) = (stage, night || look > 0, alien, look);
                        if figure(&d).is_none() {
                            continue;
                        }
                        for shape in &auras {
                            d.buddy.aura = shape.map(|shape| Aura { shape, ..Aura::of("test") }.tidy());
                            let before = PROCESSOR.with(Cell::get);
                            let pose = || Pose { play: Some((Play::Idle, 0.3)), ..Pose::default() };
                            let here = paint(&painter, &d, rect, pose(), shape.map(|_| Some(1.0)));
                            // As a chess king.
                            let fit = |size: [u32; 2]| Fit { size, foot: [size[0] as f32 / 2.0, size[1] as f32 * 0.8], tall: size[1] as f32 * 0.7, wide: size[0] as f32 * 0.8, rim: [0; 3], tint: ([0; 3], 0.0) };
                            let fitted = paint_fitted(&painter, "test", Some(&d), 8.0, rect, pose(), None, fit);
                            drawn += 1;
                            // Seeing how far one reaches from its foot is done
                            // once, small, on the processor.
                            let once = u32::from(PROCESSOR.with(Cell::get) - before <= 1 && shape.is_none());
                            if !here || !fitted || PROCESSOR.with(Cell::get) - before > once {
                                left.push(format!("{species:?} alien {alien} {stage:?} night {night} look {look} aura {shape:?}"));
                            }
                        }
                    }
                }
            }
        }
    });
    shown.textures_delta.clear();
    assert!(drawn > 1000, "only {drawn} tried");
    assert!(left.is_empty(), "drawn on the processor: {} of {drawn}, first {:?}", left.len(), &left[..left.len().min(5)]);
}

/// A sign's face shows all of the head: no wing or hat is cut off flat.
#[test]
fn a_head_on_a_sign_is_never_cut_off() {
    const SIDE: usize = 64;
    for &species in Species::ALL {
        for &stage in &Stage::ALL {
            let mut d = Dressed::plain(banada_core::buddy::Buddy { species, ..banada_core::buddy::Buddy::of("test") });
            d.stage = stage;
            let hats = if stage == Stage::Hatchling { &Hat::ALL[..0] } else { &Hat::ALL[..] };
            for hat in std::iter::once(None).chain(hats.iter().copied().map(Some)) {
                d.hat = hat;
                let Some(rgba) = head_whole(&d, SIDE as u32) else { continue };
                let [left, top, right, bottom] = solid(&rgba, SIDE).unwrap();
                assert!(left > 0 && top > 0 && right < SIDE && bottom < SIDE, "{species:?} {stage:?} {hat:?}: {left},{top} to {right},{bottom}");
                // And no far tip of a tail makes it small.
                assert!(right - left > SIDE / 2, "{species:?} {stage:?} {hat:?} is only {} wide", right - left);
            }
        }
    }
}

/// The end of a tail between the ears goes, and all of the head stays.
#[test]
fn nothing_stands_between_the_ears() {
    // Two ears, a head under them and a brim's tip beside; all of the rest solid.
    let drawn = ["..........", ".#......#.", ".#......#.", ".########.", ".########.", "..........", "..........", "..........", "..........", ".........."];
    let head: Vec<u8> = drawn.iter().flat_map(|row| row.bytes().flat_map(|b| if b == b'#' { [9, 9, 9, 255] } else { [0; 4] })).collect();
    let mut all = vec![255u8; head.len()];
    medallion(&mut all, &head, 10, 20.0, [1, 2, 3]);
    let at = |x: usize, y: usize| all[(y * 10 + x) * 4 + 3];
    assert_eq!([at(4, 1), at(5, 2)], [0, 0], "between the ears");
    assert_eq!([at(1, 1), at(8, 2), at(4, 3), at(4, 4)], [255; 4], "the head");
    assert_eq!([at(0, 0), at(4, 6)], [255; 2], "beside and under it");
}

/// Pages with words over Mr. Walrus leave `WALRUS_REACHES` for him.
#[test]
fn mr_walrus_reaches_no_higher_than_the_pages_leave_him() {
    let Some(f) = model_files::villager(Villager::Walrus) else { return };
    let mut highest = f32::MIN;
    // "special" is for a page of its own.
    for clip in f.moves.names().filter(|clip| *clip != "special") {
        for step in 0..=(f.moves.length(clip).unwrap_or(0.0) * 12.0) as u32 {
            let stance = Stance { clip: Some((&f.moves, clip, step as f32 / 12.0)), ..Stance::default() };
            let layers = f.model.layers(&paint_of(Glow::Violet, Glow::Amber), &stance, &f.model.hold(&stance), &[]);
            Model::each_point(&layers, |[_, y]| highest = highest.max(y));
        }
    }
    let reaches = crate::igloo_art::WALRUS_REACHES;
    assert!((reaches - 0.5..=reaches).contains(&(highest + BORDER)), "{highest}");
}
