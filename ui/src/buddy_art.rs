//! The buddies' drawings, copied path for path from the approved concept
//! boards (`generate-boards.py`): 120 x 120, line colour `currentColor`,
//! second colour `ACC`. Shapes are filled with the ground, so later ones
//! cover earlier ones. Don't redraw them here; change the boards first.

use banada_core::buddy::Species;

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
    }
}

/// The hats, 44 x 44.
pub const TOQUE: &str = r##"<path d="M8 30 Q8 10 22 10 Q36 10 36 30 Z"/><path d="M6 30 H38 V36 H6 Z"/><circle cx="22" cy="6" r="4"/>"##;
pub const SCARF: &str = r##"<path d="M6 14 Q22 22 38 14 V22 Q22 30 6 22 Z"/><path d="M28 24 V40 H36 V22"/>"##;
pub const GOGGLES: &str = r##"<circle cx="13" cy="22" r="8"/><circle cx="31" cy="22" r="8"/><path d="M21 22 H23 M5 22 H2 M39 22 H42"/>"##;
pub const LAMP: &str = r##"<path d="M14 12 Q22 0 30 12"/><rect x="12" y="12" width="20" height="24"/><path d="M22 18 Q17 26 22 30 Q27 26 22 18"/>"##;
