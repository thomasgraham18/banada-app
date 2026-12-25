//! Written by scripts/pack_icons.py: the icons that come in pieces, so that they can play.

use super::Sticker;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Card,
    Stack,
    /// What falls through the icon.
    Drop,
}

/// One piece, drawn exactly over the whole icon. `at`: its middle, as parts of the picture.
pub struct Piece {
    pub picture: Sticker,
    pub kind: Kind,
    pub at: [f32; 2],
}

/// An icon as its block and the pieces on it, back to front.
pub struct Moving {
    pub base: Sticker,
    pub pieces: &'static [Piece],
}

pub fn moving(what: Sticker) -> Option<Moving> {
    Some(match what {
        Sticker::Holdem => Moving { base: Sticker::HoldemBase, pieces: &[
            Piece { picture: Sticker::HoldemPart0, kind: Kind::Stack, at: [0.473, 0.258] },
            Piece { picture: Sticker::HoldemPart1, kind: Kind::Stack, at: [0.633, 0.266] },
            Piece { picture: Sticker::HoldemPart2, kind: Kind::Stack, at: [0.312, 0.373] },
            Piece { picture: Sticker::HoldemPart3, kind: Kind::Card, at: [0.422, 0.418] },
            Piece { picture: Sticker::HoldemPart4, kind: Kind::Card, at: [0.555, 0.496] },
        ] },
        Sticker::Igloo21 => Moving { base: Sticker::Igloo21Base, pieces: &[
            Piece { picture: Sticker::Igloo21Part0, kind: Kind::Card, at: [0.355, 0.281] },
            Piece { picture: Sticker::Igloo21Part1, kind: Kind::Card, at: [0.682, 0.305] },
        ] },
        Sticker::Igloo21Pot => Moving { base: Sticker::Igloo21PotBase, pieces: &[
            Piece { picture: Sticker::Igloo21PotPart0, kind: Kind::Card, at: [0.451, 0.250] },
            Piece { picture: Sticker::Igloo21PotPart1, kind: Kind::Card, at: [0.717, 0.285] },
            Piece { picture: Sticker::Igloo21PotPart2, kind: Kind::Stack, at: [0.422, 0.436] },
            Piece { picture: Sticker::Igloo21PotPart3, kind: Kind::Stack, at: [0.680, 0.496] },
            Piece { picture: Sticker::Igloo21PotPart4, kind: Kind::Stack, at: [0.234, 0.486] },
            Piece { picture: Sticker::Igloo21PotPart5, kind: Kind::Stack, at: [0.367, 0.568] },
            Piece { picture: Sticker::Igloo21PotPart6, kind: Kind::Stack, at: [0.535, 0.631] },
        ] },
        Sticker::Plinko => Moving { base: Sticker::PlinkoBase, pieces: &[
            Piece { picture: Sticker::PlinkoPart0, kind: Kind::Drop, at: [0.592, 0.369] },
        ] },
        _ => return None,
    })
}
