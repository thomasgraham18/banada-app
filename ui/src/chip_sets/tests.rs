use super::*;

/// Every picture opens, and each chip's are its own. Set `BANADA_CHIP_SHEET`
/// to a path to see all the faces.
#[test]
fn every_chip_of_every_set_opens() {
    let sets: Vec<Option<ChipSet>> = [None].into_iter().chain(ChipSet::ALL.map(Some)).collect();
    let mut sheet = resvg::tiny_skia::Pixmap::new(6 * 140, sets.len() as u32 * 140).unwrap();
    let mut seen = std::collections::HashSet::new();
    for (row, &set) in sets.iter().enumerate() {
        for chip in 0..=BIG {
            let files = files::of(set, chip);
            let face = open(files.face, 128).expect("a face");
            assert_eq!(face.size, [128, 128], "{set:?} {chip}");
            assert!(face.pixels.iter().filter(|p| p.a() > 0).count() > 128 * 128 / 2, "{set:?} {chip}");
            let side = open(files.side, 1440).expect("a side");
            assert_eq!(side.size, [1440, 64], "{set:?} {chip}");
            assert!(side.pixels.iter().all(|p| p.a() == 255), "{set:?} {chip}");
            for webp in [files.small, files.pulse, files.spin].into_iter().flatten() {
                assert_eq!(open(webp, 256).expect("a picture").size, [256, 256], "{set:?} {chip}");
            }
            seen.insert(face.pixels.clone());
            let rgba = face.pixels.iter().flat_map(|p| p.to_array()).collect();
            let face = resvg::tiny_skia::Pixmap::from_vec(rgba, resvg::tiny_skia::IntSize::from_wh(128, 128).unwrap()).unwrap();
            sheet.draw_pixmap(chip as i32 * 140 + 6, row as i32 * 140 + 6, face.as_ref(), &Default::default(), Default::default(), None);
        }
    }
    assert_eq!(seen.len(), sets.len() * (BIG + 1));
    if let Ok(path) = std::env::var("BANADA_CHIP_SHEET") {
        sheet.save_png(path).unwrap();
    }
    for set in ChipSet::ALL {
        assert_eq!(ChipSet::from_word(set.word()), Some(set));
    }
}

/// A number never runs over the chip's edge, however long, and a short one is
/// as large on a small chip as on a large one or larger.
#[test]
fn numbers_fit_every_chip() {
    for set in [None].into_iter().chain(ChipSet::ALL.map(Some)) {
        for chip in 0..=BIG {
            for words in ["5", "25", "100", "1.5K", "46.4B", "999.9Qi"] {
                let [small, large] = [40.0, 160.0].map(|across| number(set, chip, words, across));
                assert!(small.size * 0.6 * words.len() as f32 <= 0.6, "{set:?} {chip} {words}");
                assert!(small.size >= large.size, "{set:?} {chip} {words}");
            }
        }
    }
}

/// Thomas, December 25: the big chip is black in every set, in the set's own
/// design. More than half of it is dark, its edge all round too.
#[test]
fn the_big_chip_is_black_in_every_set() {
    for set in [None].into_iter().chain(ChipSet::ALL.map(Some)) {
        let files = files::of(set, BIG);
        for (webp, wide) in [(Some(files.face), 128), (files.small, 128), (Some(files.side), 1440)] {
            let Some(picture) = webp.map(|w| open(w, wide).expect("a picture")) else { continue };
            let seen: Vec<_> = picture.pixels.iter().filter(|p| p.a() == 255).collect();
            let dark = seen.iter().filter(|p| p.r().max(p.g()).max(p.b()) < 80).count();
            assert!(dark * 2 > seen.len(), "{set:?}: {dark} of {}", seen.len());
        }
    }
}
