//! The achievements' drawings, for their list: 44 x 44, from the approved
//! boards. The ones that come with a hat show the hat's sticker instead, and
//! the buddies themselves are models (`buddy3d.rs`).

use banada_core::buddy::Feat;

/// An achievement's own drawing, 44 x 44 (not on the boards). `None`: it
/// comes with a hat.
pub fn feat(f: Feat) -> Option<&'static str> {
    Some(match f {
        // A flag in the wind over a mound of snow.
        Feat::WeatherReport => r##"<path d="M15 34 V7 L31 12 L15 18 M33 21 H39 M27 26 H36 M5 38 Q15 29 27 38 Z"/>"##,
        // The sun over an igloo.
        Feat::ClearSkies => r##"<circle cx="22" cy="14" r="6"/><path d="M22 3 V5 M11 14 H8 M33 14 H36 M14 6 L16 8 M30 6 L28 8 M5 38 H39 M11 38 A11 11 0 0 1 33 38"/>"##,
        // A snow shovel beside the drift.
        Feat::DugOut => r##"<path d="M31 6 L18 25 M27 4 L35 9 M12 21 L24 29 L17 39 L5 31 Z M25 39 Q30 27 40 39 Z"/>"##,
        // A spyglass on its tripod.
        Feat::Lookout => r##"<path d="M8 21 L32 9 L36 17 L12 29 Z M17 17 L21 25 M22 24 L14 39 M22 24 L30 39 M22 24 V37"/>"##,
        // A net with one patched mesh.
        Feat::MendedNet => r##"<path d="M6 8 H38 M8 8 Q8 32 22 39 Q36 32 36 8 M12 8 L32 30 M22 8 L35 21 M32 8 L12 30 M22 8 L9 21"/><path d="M22 18 L28 24 L22 30 L16 24 Z M20 22 L24 26 M24 22 L20 26"/>"##,
        // Three flakes under a crescent moon.
        Feat::CalmWinter => r##"<path d="M27 6 A10 10 0 1 0 33 20 A8 8 0 0 1 27 6 Z M9 29 V37 M5 33 H13 M22 29 V37 M18 33 H26 M35 29 V37 M31 33 H39"/>"##,
        // Two cards, one behind the other.
        Feat::DealtIn => r##"<path d="M6 14 L21 10 L27 34 L12 38 Z M22 10 L23 6 L38 10 L32 34 L27 33 M16.5 19 L19 24 L16.5 29 L14 24 Z"/>"##,
        // A face of stone that gives nothing away.
        Feat::StoneFace => r##"<path d="M12 38 L10 16 Q11 6 22 6 Q33 6 34 16 L32 38 Z M14 18 H20 M24 18 H30 M22 18 V27 H19 M16 32 H28"/>"##,
        // Three curtains of light over the snow.
        Feat::NorthernLights => r##"<path d="M4 15 Q13 5 22 11 Q31 17 40 7 M8 16 V26 M15 13 V30 M22 15 V23 M29 17 V29 M36 15 V22 M4 39 Q13 33 22 38 Q31 33 40 39"/>"##,
        Feat::ParcelService => r##"<rect x="7" y="15" width="30" height="22"/><path d="M7 23 H37 M22 15 V37 M22 15 Q12 14 13 8 Q19 5 22 15 Q25 5 31 8 Q32 14 22 15"/>"##,
        Feat::Handy => r##"<path d="M34 9 L28 15 L29 19 L33 20 L38 14 Q40 24 31 26 Q28 26 26 25 L13 38 Q9 40 6 36 Q4 33 7 30 L20 18 Q18 7 28 6 Q32 6 34 9 Z"/>"##,
        Feat::Marathon => r##"<circle cx="22" cy="24" r="14"/><path d="M22 16 V24 L28 28 M18 5 H26 M22 5 V10"/>"##,
        Feat::GoneFishing => r##"<path d="M4 23 Q17 9 30 23 Q17 37 4 23 Z M30 23 L40 14 V32 Z"/><path d="M12 21 H12.1 M19 18 Q22 23 19 28"/>"##,
        Feat::Avalanche => r##"<path d="M3 36 L17 9 L26 26 L31 18 L41 36 Z"/><path d="M12 19 L16 23 L19 19 L22 19"/>"##,
        Feat::Regular => r##"<rect x="7" y="10" width="30" height="27"/><path d="M7 18 H37 M15 6 V13 M29 6 V13 M16 27 L20 31 L28 23"/>"##,
        Feat::Furniture => r##"<path d="M5 36 A17 17 0 0 1 39 36 Z"/><path d="M17 36 V32 A5 5 0 0 1 27 32 V36 M22 19 V26 M9 29 H15 M29 29 H35"/>"##,
        Feat::Wardrobe => r##"<path d="M22 6 L27 17 L38 18 L30 26 L32 37 L22 31 L12 37 L14 26 L6 18 L17 17 Z"/>"##,
        Feat::Unpacked | Feat::FullIgloo | Feat::IceLegs | Feat::NightWatch | Feat::OpenDoor | Feat::OutVisiting | Feat::CardShark => return None,
    })
}
