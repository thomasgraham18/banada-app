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
