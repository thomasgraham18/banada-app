use super::*;

/// Every face and side draws, and each set's are its own. Set
/// `BANADA_CHIP_SHEET` to a path to see them all.
#[test]
fn every_chip_of_every_set_draws() {
    let sets: Vec<Option<ChipSet>> = [None].into_iter().chain(ChipSet::ALL.map(Some)).collect();
    let mut sheet = Pixmap::new(6 * 140, sets.len() as u32 * 140).unwrap();
    let mut seen = std::collections::HashSet::new();
    for (row, &set) in sets.iter().enumerate() {
        for chip in 0..=BIG {
            if set.is_none() && chip < BIG {
                continue;
            }
            let face = face_pixels(set, chip, 128).expect("a face");
            assert!(face.chunks(4).filter(|p| p[3] > 0).count() > 128 * 128 / 2, "{set:?} {chip}");
            let side = sprite::render([0.0, 0.0, 1440.0, 64.0], &art::side(set, chip), [720, 32]).expect("a side");
            assert!(side.chunks(4).all(|p| p[3] == 255), "{set:?} {chip}");
            seen.insert((face.clone(), side));
            let face = Pixmap::from_vec(face, resvg::tiny_skia::IntSize::from_wh(128, 128).unwrap()).unwrap();
            sheet.draw_pixmap(chip as i32 * 140 + 6, row as i32 * 140 + 6, face.as_ref(), &Default::default(), Default::default(), None);
        }
    }
    // Tactical's big chip is the plain one: it carries no patch.
    assert_eq!(seen.len(), ChipSet::ALL.len() * (BIG + 1));
    if let Ok(path) = std::env::var("BANADA_CHIP_SHEET") {
        sheet.save_png(path).unwrap();
    }
    for set in ChipSet::ALL {
        assert_eq!(ChipSet::from_word(set.word()), Some(set));
    }
}
