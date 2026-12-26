use super::*;

const RANKS: [&str; 13] = ["2", "3", "4", "5", "6", "7", "8", "9", "T", "J", "Q", "K", "A"];

fn look(deck: Deck) -> Look {
    Look { deck: Some(deck), aurora: false, chips: None, court: Some(Dressed::plain(of(Species::Fox, Glow::Amber, Glow::Mint))), camo: None }
}

/// `BANADA_DECK_SHEET=<file.png> cargo test -p banada-ui decks` also writes
/// every deck's back and a row of faces, to look at.
#[test]
fn every_card_of_every_deck_is_drawn() {
    let size = [168, 236];
    let shown: [(&str, usize); 7] = [("A", 0), ("J", 1), ("Q", 2), ("K", 3), ("T", 0), ("7", 1), ("8", 2)];
    let mut sheet = Pixmap::new(8 * size[0] + 70, Deck::ALL.len() as u32 * (size[1] + 10)).unwrap();
    for (row, deck) in Deck::ALL.into_iter().enumerate() {
        for rank in RANKS {
            for s in 0..4 {
                // Small, as on a friend's hand: quick to draw.
                assert!(face_pixels(&look(deck), rank, s, false, [42, 59]).is_some_and(|p| p.iter().any(|&b| b > 0)), "{deck:?} {rank} {s}");
            }
        }
        let back = back_pixels(deck, size).unwrap();
        let faces = shown.map(|(rank, s)| face_pixels(&look(deck), rank, s, false, size).unwrap());
        for (i, picture) in std::iter::once(back).chain(faces).enumerate() {
            let x = i as u32 * (size[0] + 10);
            let picture = pixmap(picture, size).unwrap();
            sheet.draw_pixmap(x as i32, (row as u32 * (size[1] + 10)) as i32, picture.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
    }
    if let Ok(path) = std::env::var("BANADA_DECK_SHEET") {
        sheet.save_png(path).unwrap();
    }
}

/// The figures are really on the cards that show one.
#[test]
fn figures_stand_on_their_cards() {
    let size = [168, 236];
    let court = look(Deck::BuddyCourt);
    for rank in ["A", "J", "Q", "K"] {
        let (under, over) = face_svg(Deck::BuddyCourt, rank, 0, true, false);
        let bare = composed(&under, None, &(over + &edge(ink(Deck::BuddyCourt).edge)), size).unwrap();
        assert_ne!(face_pixels(&court, rank, 0, false, size).unwrap(), bare, "nobody on the {rank}");
    }
    for deck in [Deck::Kraken, Deck::DragonKeep, Deck::BuddyCourt] {
        let (under, who, over) = back_svg(deck);
        assert!(who.is_some());
        assert_ne!(back_pixels(deck, size), composed(&under, None, &(over + &edge(ink(deck).edge)), size), "nobody on {deck:?}");
    }
}

#[test]
fn a_word_reads_back_as_its_deck() {
    for deck in Deck::ALL {
        assert_eq!(Deck::from_word(deck.word()), Some(deck));
    }
    assert_eq!(Deck::from_word("marbles"), None);
}

/// #17: a covered card's suit leaves the corner the next card lies over.
#[test]
fn a_covered_cards_suit_moves_under_its_rank() {
    for deck in [Deck::Campfire, Deck::EightBit, Deck::NightDrive, Deck::DragonKeep, Deck::HighRoller, Deck::Tactical] {
        for s in 0..4 {
            let (bare, covered) = (face_svg(deck, "K", s, false, false), face_svg(deck, "K", s, false, true));
            assert_ne!(bare.1, covered.1, "{deck:?} {s}");
        }
    }
}
