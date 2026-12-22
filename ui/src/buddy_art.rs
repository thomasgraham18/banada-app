//! The buddies' drawings, copied path for path from the approved concept
//! boards (`generate-boards.py`): 120 x 120, line colour `currentColor`,
//! second colour `ACC`. Shapes are filled with the ground, so later ones
//! cover earlier ones. Don't redraw them here; change the boards first.

use banada_core::buddy::{Feat, Species};

pub fn species(s: Species) -> &'static str {
    match s {
        Species::Puffin => r##"<ellipse cx="56" cy="74" rx="24" ry="28"/><path d="M44 66 Q40 84 54 94" fill="none"/><circle cx="62" cy="40" r="16"/><path d="M76 33 L98 43 L76 51 Z" stroke="ACC"/><path d="M83 36.5 V48.5" stroke="ACC"/><circle cx="67" cy="38" r="2.3" fill="currentColor" stroke="none"/><path d="M46 103 h9 M60 103 h9" stroke="ACC"/>"##,
        Species::Fox => r##"<path d="M76 100 Q104 102 98 74 Q92 90 78 90 Z"/><path d="M46 74 Q36 104 48 104 H72 Q84 104 74 74 Z"/><path d="M38 46 L41 20 L57 36 Z"/><path d="M82 46 L79 20 L63 36 Z"/><path d="M36 44 Q60 30 84 44 Q84 62 60 80 Q36 62 36 44 Z"/><circle cx="50" cy="52" r="2.3" fill="currentColor" stroke="none"/><circle cx="70" cy="52" r="2.3" fill="currentColor" stroke="none"/><circle cx="60" cy="72" r="2.6" fill="ACC" stroke="ACC"/>"##,
        Species::Seal => r##"<path d="M18 96 L8 86 M18 96 L6 99" fill="none"/><path d="M58 56 Q28 62 18 96 H94 Q100 74 88 58 Z"/><path d="M52 96 Q56 84 66 88" fill="none"/><circle cx="74" cy="46" r="17"/><circle cx="68" cy="43" r="2.3" fill="currentColor" stroke="none"/><circle cx="80" cy="43" r="2.3" fill="currentColor" stroke="none"/><circle cx="74" cy="50" r="2.2" fill="ACC" stroke="ACC"/><path d="M68 54 L58 56 M68 57 L59 61 M80 54 L90 56 M80 57 L89 61" fill="none" stroke-width="1.4"/>"##,
        Species::Owl => r##"<ellipse cx="60" cy="64" rx="28" ry="36"/><circle cx="49" cy="50" r="9" stroke="ACC"/><circle cx="71" cy="50" r="9" stroke="ACC"/><circle cx="49" cy="50" r="2.3" fill="currentColor" stroke="none"/><circle cx="71" cy="50" r="2.3" fill="currentColor" stroke="none"/><path d="M56.5 60 L60 67 L63.5 60 Z" stroke="ACC"/><path d="M46 80 l4 4 4-4 M62 80 l4 4 4-4 M54 90 l4 4 4-4" fill="none" stroke-width="1.6"/><path d="M50 100 v5 M54 100 v5 M66 100 v5 M70 100 v5" stroke="ACC"/>"##,
        Species::Narwhal => r##"<path d="M22 70 L8 56 Q12 70 8 84 Z"/><path d="M22 70 Q30 46 62 46 Q92 48 98 68 Q86 88 56 88 Q34 86 22 70 Z"/><path d="M93 56 L116 30" stroke="ACC" stroke-width="2.8"/><circle cx="82" cy="64" r="2.3" fill="currentColor" stroke="none"/><path d="M54 88 Q60 100 70 86" fill="none"/><path d="M87 75 Q91 77 94 73" fill="none" stroke-width="1.6"/>"##,
        Species::Penguin => r##"<path d="M36 60 Q24 76 32 90" fill="none"/><path d="M84 60 Q96 76 88 90" fill="none"/><path d="M60 20 Q88 22 86 66 Q86 102 60 102 Q34 102 34 66 Q32 22 60 20 Z"/><path d="M46 56 Q60 40 74 56 V84 Q60 96 46 84 Z" stroke-width="1.6"/><circle cx="51" cy="40" r="2.3" fill="currentColor" stroke="none"/><circle cx="69" cy="40" r="2.3" fill="currentColor" stroke="none"/><path d="M55 47 L60 54 L65 47 Z" stroke="ACC"/><path d="M46 105 h10 M64 105 h10" stroke="ACC"/>"##,
        Species::Bear => r##"<path d="M40 66 Q28 104 44 104 H76 Q92 104 80 66 Z"/><circle cx="42" cy="30" r="7"/><circle cx="78" cy="30" r="7"/><circle cx="60" cy="48" r="23"/><ellipse cx="60" cy="57" rx="10" ry="7.5" stroke-width="1.6"/><ellipse cx="60" cy="54" rx="3" ry="2.2" fill="ACC" stroke="ACC"/><circle cx="50" cy="44" r="2.3" fill="currentColor" stroke="none"/><circle cx="70" cy="44" r="2.3" fill="currentColor" stroke="none"/>"##,
        Species::Hare => r##"<circle cx="84" cy="96" r="5"/><path d="M44 72 Q32 104 48 104 H72 Q88 104 76 72 Z"/><path d="M52 48 Q42 12 53 12 Q61 14 58 48 Z"/><path d="M68 48 Q78 12 67 12 Q59 14 62 48 Z"/><ellipse cx="60" cy="62" rx="19" ry="17"/><circle cx="52" cy="59" r="2.3" fill="currentColor" stroke="none"/><circle cx="68" cy="59" r="2.3" fill="currentColor" stroke="none"/><path d="M57.5 66 L60 69 L62.5 66 Z" stroke="ACC"/>"##,
        Species::Reindeer => r##"<path d="M45 76 Q35 104 48 104 H72 Q85 104 75 76 Z"/><path d="M49 46 Q42 34 44 18 M45 32 L35 26 M44 23 L52 15" fill="none" stroke="ACC"/><path d="M71 46 Q78 34 76 18 M75 32 L85 26 M76 23 L68 15" fill="none" stroke="ACC"/><path d="M43 52 L27 46 Q30 58 43 60 Z"/><path d="M77 52 L93 46 Q90 58 77 60 Z"/><path d="M60 40 Q80 40 79 58 Q78 80 60 82 Q42 80 41 58 Q40 40 60 40 Z"/><circle cx="51" cy="58" r="2.3" fill="currentColor" stroke="none"/><circle cx="69" cy="58" r="2.3" fill="currentColor" stroke="none"/><ellipse cx="60" cy="72" rx="4.2" ry="3" fill="ACC" stroke="ACC"/>"##,
        Species::Lynx => r##"<path d="M74 98 Q90 100 88 86 Z"/><path d="M46 74 Q36 104 48 104 H72 Q84 104 74 74 Z"/><path d="M39 46 L40 22 L56 36 Z"/><path d="M81 46 L80 22 L64 36 Z"/><path d="M40 22 L36 11 M80 22 L84 11" fill="none" stroke="ACC"/><path d="M38 44 Q60 32 82 44 L92 62 L81 61 L84 71 L72 69 Q66 80 60 80 Q54 80 48 69 L36 71 L39 61 L28 62 Z"/><circle cx="50" cy="52" r="2.3" fill="currentColor" stroke="none"/><circle cx="70" cy="52" r="2.3" fill="currentColor" stroke="none"/><path d="M57 62 L60 66 L63 62 Z" stroke="ACC" fill="ACC"/><path d="M60 66 V69 M54 69 Q57 73 60 69 Q63 73 66 69" fill="none" stroke-width="1.4"/><circle cx="54" cy="88" r="1.4" fill="currentColor" stroke="none"/><circle cx="66" cy="88" r="1.4" fill="currentColor" stroke="none"/><circle cx="60" cy="95" r="1.4" fill="currentColor" stroke="none"/>"##,
        Species::Otter => r##"<path d="M72 96 Q98 106 106 82 Q96 90 76 84 Z"/><path d="M46 62 Q36 104 50 104 H70 Q84 104 74 62 Z"/><circle cx="45" cy="32" r="4.5"/><circle cx="75" cy="32" r="4.5"/><circle cx="60" cy="44" r="18"/><circle cx="52" cy="41" r="2.3" fill="currentColor" stroke="none"/><circle cx="68" cy="41" r="2.3" fill="currentColor" stroke="none"/><ellipse cx="60" cy="48" rx="3.2" ry="2.3" fill="ACC" stroke="ACC"/><path d="M53 52 L43 51 M53 55 L44 58 M67 52 L77 51 M67 55 L76 58" fill="none" stroke-width="1.4"/><path d="M50 84 Q60 66 70 84 Q60 90 50 84 Z" stroke="ACC"/><path d="M60 87 V75 M55 85.5 L57 78 M65 85.5 L63 78" fill="none" stroke="ACC" stroke-width="1.4"/><path d="M44 76 Q46 86 52 85 M76 76 Q74 86 68 85" fill="none"/>"##,
        Species::Crab => r##"<path d="M40 86 L26 92 L22 106 M46 90 L36 98 L36 110 M80 86 L94 92 L98 106 M74 90 L84 98 L84 110" fill="none"/><path d="M38 68 Q24 62 24 48 M82 68 Q96 62 96 48" fill="none"/><path d="M24 48 Q10 42 14 26 L22 36 L28 24 Q36 38 24 48 Z" stroke="ACC"/><path d="M96 48 Q110 42 106 26 L98 36 L92 24 Q84 38 96 48 Z" stroke="ACC"/><path d="M52 58 V44 M68 58 V44" fill="none"/><path d="M34 74 Q36 56 60 56 Q84 56 86 74 Q82 94 60 94 Q38 94 34 74 Z"/><circle cx="52" cy="41" r="4.2"/><circle cx="68" cy="41" r="4.2"/><circle cx="52" cy="41" r="2.3" fill="currentColor" stroke="none"/><circle cx="68" cy="41" r="2.3" fill="currentColor" stroke="none"/><path d="M53 78 Q60 84 67 78" fill="none" stroke-width="1.6"/>"##,
        // Out of the Ice has no line drawings, only models: two eyes in a block of ice.
        _ => r##"<path d="M34 30 L60 20 L88 32 L94 70 L88 104 H32 L26 66 Z"/><path d="M34 30 L58 40 L88 32 M58 40 L56 104" fill="none" stroke-width="1.6"/><circle cx="46" cy="66" r="3.4" fill="currentColor"/><circle cx="74" cy="66" r="3.4" fill="currentColor"/><path d="M54 76 Q60 81 66 76" fill="none"/>"##,
    }
}

/// The hats, 44 x 44.
pub const TOQUE: &str = r##"<path d="M8 30 Q8 10 22 10 Q36 10 36 30 Z"/><path d="M6 30 H38 V36 H6 Z"/><circle cx="22" cy="6" r="4"/>"##;
pub const SCARF: &str = r##"<path d="M6 14 Q22 22 38 14 V22 Q22 30 6 22 Z"/><path d="M28 24 V40 H36 V22"/>"##;
pub const GOGGLES: &str = r##"<circle cx="13" cy="22" r="8"/><circle cx="31" cy="22" r="8"/><path d="M21 22 H23 M5 22 H2 M39 22 H42"/>"##;
pub const LAMP: &str = r##"<path d="M14 12 Q22 0 30 12"/><rect x="12" y="12" width="20" height="24"/><path d="M22 18 Q17 26 22 30 Q27 26 22 18"/>"##;

/// The two hats for visits (not on the boards), drawn like the others.
pub const CHEF_HAT: &str = r##"<path d="M12 30 Q3 28 6 19 Q9 13 15 16 Q16 7 22 7 Q28 7 29 16 Q35 13 38 19 Q41 28 32 30 Z"/><path d="M12 30 H32 V36 H12 Z"/>"##;
pub const EXPLORER_CAP: &str = r##"<path d="M9 30 Q9 15 22 15 Q35 15 35 30 Z"/><path d="M5 30 H39 Q37 35 29 34"/><path d="M22 15 V5 L32 8.5 L22 12"/>"##;

/// Card shark's hat, a dealer's eyeshade: a thin strap and, open above it,
/// the wide brim (`VISOR_BRIM`, which the buddy's own drawing tints).
pub const VISOR: &str = r##"<path d="M8 24 V20 Q22 11 36 20 V24"/><path d="M8 24 Q22 16 36 24 L43 29 Q39 37 22 37 Q5 37 1 29 Z"/><path d="M7 30 Q22 34 37 30" fill="none"/>"##;
pub const VISOR_BRIM: &str = "M8 24 Q22 16 36 24 L43 29 Q39 37 22 37 Q5 37 1 29 Z";

/// The achievements' own drawings, 44 x 44 like the hats (not on the boards).
pub fn feat(f: Feat) -> &'static str {
    match f {
        Feat::Unpacked => TOQUE,
        Feat::FullIgloo => SCARF,
        Feat::IceLegs => GOGGLES,
        Feat::NightWatch => LAMP,
        Feat::OpenDoor => CHEF_HAT,
        Feat::OutVisiting => EXPLORER_CAP,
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
        Feat::CardShark => VISOR,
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
    }
}
