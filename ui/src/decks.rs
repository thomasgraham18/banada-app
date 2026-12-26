//! Card decks sold at the Snow Market: a back and a face of their own for the
//! playing cards of Igloo 21, Hold'em and the hands of the day. The suits stay
//! the four of the plain deck (snowflake, fish, moon, star), each in its own
//! colour, and the rank is always large in the top left corner, so a card
//! reads the same however small. A deck's colours are its own and stay in
//! every theme. Who is pictured is the game's own 3D figures, so they follow
//! their models.

use banada_core::buddy::{Buddy, Glow, Species, Stage, Temper};
use eframe::egui::{epaint::Vertex, pos2, Color32, Context, Mesh, Painter, Pos2, Rect, Shape};
use resvg::tiny_skia::{IntSize, Pixmap, PixmapPaint, Transform};

use crate::{
    buddy::Dressed,
    buddy3d,
    camos::{self, Camo},
    sprite::{self, Pose},
};

/// The decks, in the order they are sold: cheapest first.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Deck {
    Campfire,
    EightBit,
    Kraken,
    NightDrive,
    DragonKeep,
    HighRoller,
    BuddyCourt,
    Tactical,
}

impl Deck {
    pub const ALL: [Deck; 8] = [Deck::Campfire, Deck::EightBit, Deck::Kraken, Deck::NightDrive, Deck::DragonKeep, Deck::HighRoller, Deck::BuddyCourt, Deck::Tactical];

    /// Its word in saved files. Never change one.
    pub fn word(self) -> &'static str {
        match self {
            Deck::Campfire => "campfire",
            Deck::EightBit => "eight_bit",
            Deck::Kraken => "kraken",
            Deck::NightDrive => "night_drive",
            Deck::DragonKeep => "dragon_keep",
            Deck::HighRoller => "high_roller",
            Deck::BuddyCourt => "buddy_court",
            Deck::Tactical => "tactical",
        }
    }

    pub fn from_word(word: &str) -> Option<Deck> {
        Deck::ALL.into_iter().find(|d| d.word() == word)
    }

    pub fn label(self) -> &'static str {
        match self {
            Deck::Campfire => "Campfire Nights",
            Deck::EightBit => "8-Bit",
            Deck::Kraken => "Under the Kraken",
            Deck::NightDrive => "Night Drive",
            Deck::DragonKeep => "Dragon Keep",
            Deck::HighRoller => "High Roller",
            Deck::BuddyCourt => "Buddy Court",
            Deck::Tactical => "Tactical",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Deck::Campfire => "Warm embers for late nights.",
            Deck::EightBit => "Pixel suits and pixel numbers on a black screen.",
            Deck::Kraken => "Deep water, glowing suits, and the Kraken on the back.",
            Deck::NightDrive => "Sunset stripes and a neon grid.",
            Deck::DragonKeep => "Carved stone, with the elder dragon guarding the back.",
            Deck::HighRoller => "Ivory and gold.",
            Deck::BuddyCourt => "Your buddy is the Jack, Queen and King, growing as it goes. Mr. Walrus takes the Ace.",
            Deck::Tactical => "Matte black kit with chevrons.",
        }
    }
}

/// How a player's cards look. `court`: who is on the face cards of
/// `Deck::BuddyCourt`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Look {
    pub deck: Option<Deck>,
    /// The Aurora backs, bought on their own: a deck's back goes before them.
    pub aurora: bool,
    pub court: Option<Dressed>,
    /// The chip set their table is laid with.
    pub chips: Option<crate::chip_sets::ChipSet>,
    /// The prestige camo on their cards: the back is all its own, a face only
    /// gets its band.
    pub camo: Option<Camo>,
}

/// The card in its own units, the plain deck's `igloo_art::CARD`.
const VIEW: [f32; 4] = [0.0, 0.0, 84.0, 118.0];
/// The corners, in those units.
const CORNER: f32 = 7.6;
/// The four suits as paths in a box of 24: snowflake, fish, moon, star.
const SUITS: [&str; 4] = [
    "M12 2V22M3.3 7L20.7 17M3.3 17L20.7 7M9 3.5L12 6.5L15 3.5M9 20.5L12 17.5L15 20.5",
    "M2 12Q9 4 16 12L22 7V17L16 12Q9 20 2 12Z",
    "M15 3Q5 5 5 13Q6 21 14 21.5Q19 21 20.5 17Q12 18 11.5 11Q11.5 6 15 3Z",
    "M12 2.5L14.8 9L21.8 9.6L16.5 14.2L18.1 21L12 17.4L5.9 21L7.5 14.2L2.2 9.6L9.2 9Z",
];

/// Ground, edge, rank and the four suits' colours.
struct Ink {
    ground: &'static str,
    edge: &'static str,
    rank: &'static str,
    suits: [&'static str; 4],
}

fn ink(deck: Deck) -> Ink {
    let (ground, edge, rank, suits) = match deck {
        Deck::Campfire => ("#1c1012", "#c76b35", "#fff1dc", ["#8fe3ff", "#8ef0b0", "#d3b0ff", "#ffc24d"]),
        Deck::EightBit => ("#05070d", "#3dff9a", "#ffffff", ["#3fe0ff", "#4dff8a", "#e07bff", "#ffd23f"]),
        Deck::Kraken => ("#05222e", "#35d6c8", "#eafcff", ["#9ae8ff", "#6dffc4", "#cdaaff", "#ffd76a"]),
        Deck::NightDrive => ("#160a2b", "#ff4fb0", "#ffffff", ["#4ff0ff", "#63ffa8", "#c58cff", "#ffcf3f"]),
        Deck::DragonKeep => ("#cfc6b4", "#6c6258", "#221c22", ["#1565a8", "#14704a", "#6a2fa8", "#a85d00"]),
        Deck::HighRoller => ("#f7efdd", "#c99a2e", "#171310", ["#0f4f9a", "#0c6b45", "#5a2390", "#a5650a"]),
        Deck::BuddyCourt => ("#fbf6ec", "#8d7bd6", "#1b1638", ["#0f6fae", "#127a52", "#6b3fc0", "#b06c05"]),
        Deck::Tactical => ("#17181b", "#8f9a6e", "#e8ead9", ["#82aed6", "#9dc48d", "#a797d0", "#d6ad6c"]),
    };
    Ink { ground, edge, rank, suits }
}

/// The same numbers every time: a scatter that stays put.
struct Scatter(u64);

impl Scatter {
    fn new(seed: u64) -> Scatter {
        Scatter(seed % 2_147_483_647 + 1)
    }

    fn next(&mut self) -> f32 {
        self.0 = self.0 * 48_271 % 2_147_483_647;
        self.0 as f32 / 2_147_483_647.0
    }

    /// `n` pieces, each made from the next numbers.
    fn many(&mut self, n: usize, mut piece: impl FnMut(&mut Scatter) -> String) -> String {
        (0..n).map(|_| piece(self)).collect()
    }
}

/// A suit filled, or with `line` drawn as a line that wide, `size` across.
fn suit(which: usize, [x, y, size]: [f32; 3], color: &str, eye: &str, line: Option<f32>) -> String {
    let k = size / 24.0;
    let d = SUITS[which];
    // The snowflake is lines however it is drawn.
    let (fill, width) = match (line, which) {
        (Some(w), _) => ("none", w),
        (None, 0) => ("none", 3.0),
        (None, _) => (color, 2.0),
    };
    let eye = match which {
        1 if line.is_none() => format!(r#"<circle cx="6.5" cy="11.3" r="1.3" fill="{eye}" stroke="none"/>"#),
        1 => format!(r#"<circle cx="6.5" cy="11.3" r="1.1" fill="{color}" stroke="none"/>"#),
        _ => String::new(),
    };
    format!(r#"<g transform="translate({x} {y}) scale({k})" stroke="{color}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round" fill="{fill}"><path d="{d}"/>{eye}</g>"#)
}

/// Pixel rows (`#` is lit) as squares `u` across.
fn pixels(rows: &[&str], x: f32, y: f32, u: f32, color: &str) -> String {
    let mut out = String::new();
    for (j, row) in rows.iter().enumerate() {
        for (i, c) in row.chars().enumerate() {
            if c == '#' {
                out += &format!(r#"<rect x="{}" y="{}" width="{w}" height="{w}" fill="{color}"/>"#, x + i as f32 * u, y + j as f32 * u, w = u * 1.03);
            }
        }
    }
    out
}

const PIXEL_SUITS: [[&str; 7]; 4] = [
    ["#..#..#", ".#.#.#.", "..###..", "#######", "..###..", ".#.#.#.", "#..#..#"],
    [".......", "..###..#", ".#####.#", "##.#####", ".#####.#", "..###..#", "......."],
    ["..####.", ".###...", "###....", "###....", "###....", ".###..#", "..####."],
    ["...#...", "...#...", "#######", ".#####.", "..###..", ".##.##.", ".#...#."],
];

fn pixel_rank(rank: &str) -> [&'static str; 7] {
    match rank {
        "A" => ["..#..", ".#.#.", "#...#", "#####", "#...#", "#...#", "#...#"],
        "K" => ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
        "Q" => [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
        "J" => ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
        "T" | "10" => ["#..###.", "#.#...#", "#.#...#", "#.#...#", "#.#...#", "#.#...#", "#..###."],
        "2" => [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
        "3" => ["####.", "....#", "....#", ".###.", "....#", "....#", "####."],
        "4" => ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
        "5" => ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."],
        "6" => [".###.", "#....", "#....", "####.", "#...#", "#...#", ".###."],
        "7" => ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."],
        "8" => [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
        _ => [".###.", "#...#", "#...#", ".####", "....#", "....#", ".###."],
    }
}

/// The rank in letters, the plain deck's ten written out.
fn written(rank: &str) -> &str {
    if rank == "T" {
        "10"
    } else {
        rank
    }
}

fn rank_text(rank: &str, x: f32, y: f32, size: f32, color: &str) -> String {
    let rank = written(rank);
    let (size, spacing) = if rank == "10" { (size - 3.0, -3.0) } else { (size, -1.0) };
    format!(r#"<text x="{x}" y="{y}" font-family="DM Sans" font-weight="700" font-size="{size}" letter-spacing="{spacing}" fill="{color}">{rank}</text>"#)
}

/// What lies under a face's rank and suit.
fn ground_of(deck: Deck, s: usize) -> String {
    let ink = ink(deck);
    let mut at = Scatter::new(11 + s as u64);
    let body = match deck {
        Deck::Campfire => {
            let sparks = at.many(9, |r| format!(r##"<circle cx="{}" cy="{}" r="{}" fill="#ffb25c" opacity="{}"/>"##, 6.0 + r.next() * 72.0, 48.0 + r.next() * 64.0, 0.5 + r.next(), 0.3 + r.next() * 0.6));
            format!(r##"<radialGradient id="g" cx=".5" cy="1.1" r=".9"><stop offset="0" stop-color="#ff7a2a" stop-opacity=".55"/><stop offset="1" stop-color="#ff7a2a" stop-opacity="0"/></radialGradient><rect width="84" height="118" fill="url(#g)"/>{sparks}"##)
        }
        Deck::EightBit => (0..30).map(|i| format!(r##"<rect y="{}" width="84" height="1.4" fill="#fff" opacity=".045"/>"##, i * 4)).collect(),
        Deck::Kraken => {
            let bubbles = at.many(8, |r| format!(r##"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="#bff4ff" stroke-width=".7" opacity=".45"/>"##, 42.0 + r.next() * 38.0, 8.0 + r.next() * 56.0, 1.0 + r.next() * 2.6));
            format!(r##"<linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0c4a5c"/><stop offset="1" stop-color="#03131d"/></linearGradient><rect width="84" height="118" fill="url(#g)"/><path d="M-4 118C10 96 2 84 14 70C10 90 24 96 18 118Z" fill="#0f6a68" opacity=".7"/>{bubbles}"##)
        }
        Deck::NightDrive => {
            let across: String = [86, 90, 96, 104, 114].map(|y| format!("M0 {y}H84")).concat();
            let away: String = [-60, -25, 5, 30, 54, 79, 110, 145].map(|x| format!("M42 84L{x} 122")).concat();
            format!(r##"<path d="{across}{away}" fill="none" stroke="#ff4fb0" stroke-width=".7" opacity=".55"/>"##)
        }
        Deck::DragonKeep => {
            let mut at = Scatter::new(13 + s as u64);
            let grit = at.many(60, |r| format!(r##"<circle cx="{}" cy="{}" r="{}" fill="#6c6258" opacity=".28"/>"##, r.next() * 84.0, r.next() * 118.0, 0.4 + r.next() * 1.2));
            format!(r##"{grit}<path d="M62 0L58 14L65 21L61 31M0 92L12 88L17 96" stroke="#6c6258" stroke-width=".9" fill="none" opacity=".6"/><rect x="4" y="4" width="76" height="110" rx="4" fill="none" stroke="#8d8272" stroke-width="1"/>"##)
        }
        Deck::HighRoller => r##"<g fill="none" stroke="#c99a2e"><path d="M5 5H79V113H5Z" stroke-width="1.6"/><path d="M8 8H76V110H8Z" stroke-width=".5"/><path d="M76 8H60M76 8V24M76 8L63 21M8 110H24M8 110V94M8 110L21 97" stroke-width=".8"/></g>"##.to_owned(),
        Deck::BuddyCourt => String::new(),
        Deck::Tactical => {
            let chevrons = ink.suits[s];
            format!(r##"{}<rect x="4" y="4" width="76" height="110" rx="3" fill="none" stroke="#3a3d44" stroke-width="1"/><path d="M58 11L66 17L74 11M58 18L66 24L74 18" fill="none" stroke="{chevrons}" stroke-width="1.8"/>"##, speckle(17 + s as u64, 150))
        }
    };
    format!(r#"<rect width="84" height="118" fill="{}"/>{body}"#, ink.ground)
}

/// The grain of matte black.
fn speckle(seed: u64, n: usize) -> String {
    Scatter::new(seed).many(n, |r| format!(r##"<rect x="{}" y="{}" width=".8" height=".8" fill="{}" opacity=".17"/>"##, r.next() * 84.0, r.next() * 118.0, if r.next() > 0.5 { "#fff" } else { "#000" }))
}

/// Who a court card shows.
#[derive(Clone, Copy)]
pub(crate) enum Who {
    Walrus,
    Buddy(Dressed),
}

fn court(look: &Look, rank: &str) -> Option<Who> {
    if look.deck != Some(Deck::BuddyCourt) {
        return None;
    }
    let grown = |stage| {
        let d = look.court.unwrap_or_else(|| Dressed::plain(of(Species::Fox, Glow::Amber, Glow::Mint)));
        Who::Buddy(Dressed { stage, hat: None, wear: None, crown: false, star: false, night: false, ..d })
    };
    match rank {
        "A" => Some(Who::Walrus),
        "J" => Some(grown(Stage::Hatchling)),
        "Q" => Some(grown(Stage::Grown)),
        "K" => Some(grown(Stage::Elder)),
        _ => None,
    }
}

fn of(species: Species, glow: Glow, accent: Glow) -> Buddy {
    Buddy { species, glow, accent, temper: Temper::Nosy, aura: None }
}

/// The face's two layers in card units, with the figure between them.
/// Where a covered card's suit goes, under its rank: the card after it lies
/// over the corner the deck's own suit is in.
const COVERED_SUIT: [f32; 3] = [8.0, 48.0, 25.0];

fn face_svg(deck: Deck, rank: &str, s: usize, figure: bool, covered: bool) -> (String, String) {
    let ink = ink(deck);
    let color = ink.suits[s];
    let mut under = ground_of(deck, s);
    let mut over = String::new();
    if figure {
        // An arch in the suit's colour for the figure, the rank and suit beside it.
        let tint = ["#d5eefb", "#d8f3e4", "#e8defa", "#fbeacb"][s];
        under += &format!(r#"<path d="M24 108V42C24 6 80 6 80 42V108Z" fill="{tint}" stroke="{color}" stroke-width="1.4"/>"#);
        over += &format!(r#"<rect x="0" y="0" width="28" height="62" rx="6" fill="{}"/>"#, ink.ground);
        over += &rank_text(rank, 5.0, 33.0, 34.0, ink.rank);
        over += &suit(s, [4.0, 37.0, 21.0], color, ink.ground, None);
        return (under, over);
    }
    let at = if covered { COVERED_SUIT } else { [38.0, 70.0, 38.0] };
    match deck {
        Deck::EightBit => {
            let ten = written(rank) == "10";
            over += &pixels(&pixel_rank(rank), 9.0, 10.0, if ten { 3.7 } else { 4.6 }, ink.rank);
            let (x, y, dot) = if covered { (9.0, 50.0, 3.0) } else { (40.0, 72.0, 5.0) };
            over += &pixels(&PIXEL_SUITS[s], x, y, dot, color);
        }
        Deck::NightDrive => {
            over += &rank_text(rank, 8.5, 38.5, 36.0, "#ff4fb0");
            over += &rank_text(rank, 7.0, 37.0, 36.0, ink.rank);
            // The glow: the same line wide and faint under it.
            let at = if covered { COVERED_SUIT } else { [38.0, 68.0, 38.0] };
            over += &format!(r#"<g opacity=".28">{}</g>"#, suit(s, at, color, ink.ground, Some(6.0)));
            over += &suit(s, at, color, ink.ground, Some(2.6));
        }
        Deck::Tactical => {
            over += &rank_text(rank, 8.0, 37.0, 36.0, ink.rank).replace("DM Sans", "DM Mono").replace(r#"font-weight="700""#, r#"font-weight="500""#);
            over += &suit(s, at, color, ink.ground, None);
        }
        Deck::HighRoller => {
            over += &rank_text(rank, 11.0, 41.0, 36.0, ink.rank);
            over += &suit(s, if covered { COVERED_SUIT } else { [36.0, 68.0, 38.0] }, color, ink.ground, None);
        }
        _ => {
            if deck == Deck::DragonKeep {
                over += &rank_text(rank, 8.0, 38.4, 36.0, "#ffffff");
            }
            over += &rank_text(rank, 7.0, 37.0, 36.0, ink.rank);
            over += &suit(s, at, color, ink.ground, None);
        }
    }
    (under, over)
}

/// A back: what lies under its figure, the figure and its box, what lies over.
fn back_svg(deck: Deck) -> (String, Option<(Who, [f32; 4])>, String) {
    let stars = |seed, n, tall: f32| Scatter::new(seed).many(n, |r| format!(r##"<circle cx="{}" cy="{}" r="{}" fill="#fff1dc" opacity="{}"/>"##, r.next() * 84.0, r.next() * tall, 0.3 + r.next() * 0.7, 0.4 + r.next() * 0.5));
    let frame = |color: &str| format!(r#"<rect x="5" y="5" width="74" height="108" rx="5" fill="none" stroke="{color}" stroke-width="1.3"/>"#);
    let ground = |fill: &str| format!(r#"<rect width="84" height="118" fill="{fill}"/>"#);
    match deck {
        Deck::Campfire => {
            let sparks = Scatter::new(99).many(14, |r| format!(r##"<circle cx="{}" cy="{}" r="{}" fill="#ffc060"/>"##, 24.0 + r.next() * 36.0, 10.0 + r.next() * 40.0, 0.6 + r.next()));
            let under = format!(
                r##"{}<radialGradient id="g" cx=".5" cy=".72" r=".65"><stop offset="0" stop-color="#ff8a2a" stop-opacity=".8"/><stop offset="1" stop-color="#ff8a2a" stop-opacity="0"/></radialGradient><rect width="84" height="118" fill="url(#g)"/>{}<path d="M-2 90L10 48L17 66L20 60L27 90ZM60 90L69 52L73 64L77 44L88 90Z" fill="#0d070a"/><path d="M42 34C50 52 63 58 60 76C58 90 26 90 24 76C22 62 32 60 33 48C38 54 39 58 40 60C45 52 42 42 42 34Z" fill="#ff6a2b"/><path d="M43 52C47 64 55 68 52 78C50 87 33 87 32 78C31 70 37 68 38 62C41 66 42 68 42 70C45 65 43 58 43 52Z" fill="#ffb23a"/><path d="M42 68C45 73 49 76 47 80C45 85 37 85 37 79C37 75 41 73 42 68Z" fill="#fff0b8"/><path d="M24 84L60 93M60 84L24 93" stroke="#6b3a24" stroke-width="7" stroke-linecap="round"/>{sparks}"##,
                ground("#1c1012"),
                stars(7, 26, 46.0),
            );
            (under, None, frame("#e8934a"))
        }
        Deck::EightBit => {
            let sky = Scatter::new(5).many(30, |r| format!(r##"<rect x="{}" y="{}" width="2" height="2" fill="#fff" opacity="{}"/>"##, 2.0 * (r.next() * 42.0).floor(), 2.0 * (r.next() * 30.0).floor(), 0.3 + r.next() * 0.7));
            let igloo = ["......####......", "....##....##....", "..##..#..#..##..", ".#...#....#...#.", "#....#....#....#", "################", "#....#....#....#", "#..#....####...#", "#..#...#....#..#", "################"];
            let snow: String = (0..11).map(|i| format!(r##"<rect x="{}" y="82" width="4" height="4" fill="#3dff9a"/>"##, i * 8)).collect();
            let under = format!(
                r##"{}{sky}{}<rect x="0" y="82" width="84" height="36" fill="#12432a"/>{snow}{}{}{}<rect x="5" y="5" width="74" height="108" fill="none" stroke="#e07bff" stroke-width="2" stroke-dasharray="6 3"/>"##,
                ground("#05070d"),
                pixels(&igloo, 10.0, 42.0, 4.0, "#3fe0ff"),
                pixels(&PIXEL_SUITS[0], 14.0, 14.0, 2.4, "#e07bff"),
                pixels(&PIXEL_SUITS[3], 54.0, 18.0, 2.6, "#ffd23f"),
                pixels(&PIXEL_SUITS[1], 30.0, 88.0, 3.4, "#4dff8a"),
            );
            (under, None, String::new())
        }
        Deck::Kraken => {
            let bubbles = Scatter::new(21).many(20, |r| format!(r##"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="#bff4ff" stroke-width=".6" opacity=".5"/>"##, r.next() * 84.0, r.next() * 118.0, 0.6 + r.next() * 2.0));
            let under = format!(r##"<linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#14708a"/><stop offset="1" stop-color="#020c16"/></linearGradient><rect width="84" height="118" fill="url(#g)"/><path d="M8 0L26 0L4 70ZM40 0L52 0L48 80Z" fill="#bff4ff" opacity=".12"/>{bubbles}"##);
            let who = Dressed::plain(of(Species::Kraken, Glow::Violet, Glow::Amber));
            (under, Some((Who::Buddy(who), [9.0, 24.0, 66.0, 76.0])), frame("#35d6c8"))
        }
        Deck::NightDrive => {
            let slats: String = [56.0, 62.0, 68.0, 73.0].iter().enumerate().map(|(i, y)| format!(r##"<rect x="10" y="{y}" width="64" height="{}" fill="#160a2b"/>"##, 1.4 + i as f32 * 0.6)).collect();
            let across: String = [79, 83, 89, 98, 110].map(|y| format!("M0 {y}H84")).concat();
            let away: String = [-80, -42, -10, 18, 42, 66, 94, 126, 164].map(|x| format!("M42 78L{x} 120")).concat();
            let under = format!(
                r##"{}{}<linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffd24a"/><stop offset="1" stop-color="#ff3d9a"/></linearGradient><circle cx="42" cy="55" r="27" fill="url(#g)"/>{slats}<path d="M-2 78L18 58L30 72L40 66L52 78ZM46 78L66 54L86 78Z" fill="#23104a" stroke="#4ff0ff" stroke-width="1"/><rect y="78" width="84" height="40" fill="#12082a"/><path d="{across}{away}" fill="none" stroke="#ff4fb0" stroke-width=".9"/>"##,
                ground("#160a2b"),
                stars(41, 18, 34.0),
            );
            (under, None, frame("#4ff0ff"))
        }
        Deck::DragonKeep => {
            let bricks: String = (0..9).flat_map(|j| (0..5).map(move |i| format!(r##"<rect x="{}" y="{}" width="21" height="13" rx="2" fill="#342e3b"/>"##, i * 22 - (j % 2) * 11, j * 14))).collect();
            let under = format!(r##"{}{bricks}<path d="M14 108V46C14 8 70 8 70 46V108Z" fill="#140f1a" stroke="#c9a15a" stroke-width="2"/><radialGradient id="g"><stop offset="0" stop-color="#4fd8d0" stop-opacity=".55"/><stop offset="1" stop-color="#4fd8d0" stop-opacity="0"/></radialGradient><circle cx="42" cy="62" r="28" fill="url(#g)"/>"##, ground("#242029"));
            let studs = r##"<g fill="#c9a15a"><circle cx="9" cy="9" r="2.6"/><circle cx="75" cy="9" r="2.6"/><circle cx="9" cy="109" r="2.6"/><circle cx="75" cy="109" r="2.6"/></g>"##;
            let who = Dressed { stage: Stage::Elder, ..Dressed::plain(of(Species::Dragon, Glow::Cyan, Glow::Amber)) };
            (under, Some((Who::Buddy(who), [12.0, 30.0, 60.0, 74.0])), studs.to_owned())
        }
        Deck::HighRoller => {
            let rays: String = (0..19)
                .map(|i| {
                    let a = std::f32::consts::PI * i as f32 / 18.0;
                    let (x, y) = (42.0 - 110.0 * a.cos(), 110.0 * a.sin());
                    format!("M42 118L{x} {}M42 0L{x} {y}", 118.0 - y)
                })
                .collect();
            let under = format!(
                r##"{}<path d="{rays}" fill="none" stroke="#d5a93c" stroke-width=".9" opacity=".45"/><g fill="none" stroke="#d5a93c"><rect x="5" y="5" width="74" height="108" stroke-width="1.8"/><rect x="9" y="9" width="66" height="100" stroke-width=".6"/></g><path d="M42 26L72 59L42 92L12 59Z" fill="#0d0b0c" stroke="#f0c65a" stroke-width="2"/><path d="M42 32L66 59L42 86L18 59Z" fill="none" stroke="#f0c65a" stroke-width=".8"/><text x="42" y="70" text-anchor="middle" font-family="Yellowtail" font-size="34" fill="#f0c65a">B</text>"##,
                ground("#0d0b0c"),
            );
            (under, None, String::new())
        }
        Deck::BuddyCourt => {
            let pattern: String = (0..7)
                .flat_map(|j: usize| (0..5usize).map(move |i| suit((i + j) % 4, [i as f32 * 18.0 + (j % 2) as f32 * 9.0 - 4.0, j as f32 * 18.0 + 2.0, 9.0], "#7c68d8", "#7c68d8", Some(1.6))))
                .collect();
            let under = format!(r##"{}{pattern}<circle cx="42" cy="59" r="33" fill="#171142" stroke="#f4a63c" stroke-width="2"/>"##, ground("#2a2160"));
            (under, Some((Who::Walrus, [13.0, 30.0, 58.0, 58.0])), frame("#b49cff"))
        }
        Deck::Tactical => {
            let stripes: String = (0..12).map(|i| format!("M{} 0L{} 118", i * 16 - 60, i * 16)).collect();
            let under = format!(
                r##"{}{}<path d="{stripes}" stroke="#2b2d31" stroke-width="3" fill="none"/><path d="M30 29H54L68 45V73L54 89H30L16 73V45Z" fill="#0b0c0e" stroke="#e0404f" stroke-width="1.8"/><path d="M35 34H49L63 48V70L49 84H35L21 70V48Z" fill="none" stroke="#e0404f" stroke-width=".7" opacity=".5"/><path d="M31 56L42 65L53 56M31 47L42 56L53 47" fill="none" stroke="#e0404f" stroke-width="3"/><path d="M33 17L42 11L51 17M33 101L42 107L51 101" fill="none" stroke="#e0404f" stroke-width="1.8"/><path d="M6 6H18V9H9V18H6ZM78 6V18H75V9H66V6ZM6 112V100H9V109H18V112ZM78 112H66V109H75V100H78Z" fill="#e0404f"/>"##,
                ground("#17181b"),
                speckle(27, 200),
            );
            (under, None, String::new())
        }
    }
}

/// A layer in card units, cut to the card's rounded shape, `size` pixels.
fn layer(body: &str, size: [u32; 2]) -> Option<Vec<u8>> {
    sprite::render(VIEW, &format!(r#"<clipPath id="card"><rect width="84" height="118" rx="{CORNER}"/></clipPath><g clip-path="url(#card)">{body}</g>"#), size)
}

fn pixmap(rgba: Vec<u8>, [w, h]: [u32; 2]) -> Option<Pixmap> {
    Pixmap::from_vec(rgba, IntSize::from_wh(w, h)?)
}

/// Half the size, each pixel the mean of four, so a figure comes down smoothly.
fn halve(from: &Pixmap) -> Option<Pixmap> {
    let (w, h) = ((from.width() / 2).max(1), (from.height() / 2).max(1));
    let mut to = Pixmap::new(w, h)?;
    let (wide, data) = (from.width() as usize, from.data());
    for y in 0..h as usize {
        for x in 0..w as usize {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| u16::from(data[((2 * y + dy) * wide + 2 * x + dx) * 4 + c]);
                to.data_mut()[(y * w as usize + x) * 4 + c] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4) as u8;
            }
        }
    }
    Some(to)
}

/// The box a picture's pixels fill: left, top, right, bottom.
fn filled(picture: &Pixmap) -> Option<[u32; 4]> {
    let wide = picture.width();
    picture.data().as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] > 24).fold(None, |found, (i, _)| {
        let (x, y) = (i as u32 % wide, i as u32 / wide);
        let [l, t, r, b] = found.unwrap_or([x, y, x + 1, y + 1]);
        Some([l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)])
    })
}

/// Who it is, drawn into the box `[x, y, width, height]` of card units, as
/// large as fits, standing on the box's bottom.
fn stand(card: &mut Pixmap, who: Who, spot: [f32; 4]) {
    let unit = card.width() as f32 / VIEW[2];
    stand_on(card, who, spot, unit);
}

/// The same on any picture, `unit` pixels to one of the box's.
pub(crate) fn stand_on(card: &mut Pixmap, who: Who, [x, y, w, h]: [f32; 4], unit: f32) {
    // Drawn at twice the size it is shown, to come down smoothly.
    let side = ((w.max(h) * unit * 2.0) as u32).clamp(32, 1024);
    let rgba = match who {
        Who::Walrus => buddy3d::walrus_picture(side),
        Who::Buddy(d) => buddy3d::picture(&d, side, false, None).map(|(rgba, _)| rgba),
    };
    let Some(mut picture) = rgba.and_then(|rgba| pixmap(rgba, [side; 2])) else { return };
    let Some(mut bounds) = filled(&picture) else { return };
    while (bounds[3] - bounds[1]) as f32 > 2.0 * h * unit {
        let Some(half) = halve(&picture) else { break };
        picture = half;
        let Some(again) = filled(&picture) else { return };
        bounds = again;
    }
    let [l, t, r, b] = bounds.map(|v| v as f32);
    let k = (w * unit / (r - l)).min(h * unit / (b - t));
    let left = (x + w / 2.0) * unit - (l + r) / 2.0 * k;
    let top = (y + h) * unit - b * k;
    let paint = PixmapPaint { quality: resvg::tiny_skia::FilterQuality::Bicubic, ..Default::default() };
    card.draw_pixmap(0, 0, picture.as_ref(), &paint, Transform::from_row(k, 0.0, 0.0, k, left, top), None);
}

fn composed(under: &str, who: Option<(Who, [f32; 4])>, over: &str, size: [u32; 2]) -> Option<Vec<u8>> {
    let mut card = pixmap(layer(under, size)?, size)?;
    if let Some((who, spot)) = who {
        stand(&mut card, who, spot);
    }
    if !over.is_empty() {
        let top = pixmap(layer(over, size)?, size)?;
        card.draw_pixmap(0, 0, top.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    Some(card.take())
}

/// The edge round a card, in `color`.
fn edge(color: &str) -> String {
    format!(r#"<rect x=".8" y=".8" width="82.4" height="116.4" rx="7" fill="none" stroke="{color}" stroke-width="1.6"/>"#)
}

fn face_pixels(look: &Look, rank: &str, s: usize, covered: bool, size: [u32; 2]) -> Option<Vec<u8>> {
    let deck = look.deck?;
    let who = court(look, rank);
    let (under, over) = face_svg(deck, rank, s, who.is_some(), covered);
    let spot = match who {
        // Mr. Walrus is as wide as he is tall.
        Some(Who::Walrus) => [19.0, 34.0, 66.0, 73.0],
        _ => [23.0, 30.0, 58.0, 77.0],
    };
    composed(&under, who.map(|w| (w, spot)), &(over + &edge(ink(deck).edge)), size)
}

fn back_pixels(deck: Deck, size: [u32; 2]) -> Option<Vec<u8>> {
    let (under, who, over) = back_svg(deck);
    composed(&under, who, &(over + &edge(ink(deck).edge)), size)
}

/// A card face up in `rect`: `rank` as the plain deck writes it ("T" is ten)
/// and suit (snowflake 0, fish 1, moon 2, star 3). `false` when the plain deck
/// is in use, which the caller then draws.
pub fn paint_face(painter: &Painter, rect: Rect, look: &Look, rank: &str, suit: u8, pose: Pose) -> bool {
    paint_face_covered(painter, rect, look, rank, suit, false, pose)
}

/// [`paint_face`] for a card another may lie over (`covered`), whose suit
/// then moves under its rank.
pub fn paint_face_covered(painter: &Painter, rect: Rect, look: &Look, rank: &str, suit: u8, covered: bool, pose: Pose) -> bool {
    // The plain face is the caller's, and so is the camo's band round it.
    let Some(deck) = look.deck else { return false };
    let s = usize::from(suit.min(3));
    let who = match court(look, rank) {
        Some(Who::Buddy(d)) => buddy3d::who(&d),
        _ => String::new(),
    };
    let under = if covered { "/covered" } else { "" };
    let key = format!("deck/{}/{rank}/{s}/{who}{under}", deck.word());
    sprite::paint_pixels(painter, &key, 0.0, rect, pose, |size| face_pixels(look, rank, s, covered, size));
    if let Some(camo) = look.camo {
        camos::paint_band(painter, rect, camo, pose);
    }
    true
}

/// The bought deck's back laid flat on a slant: the card's top left, top right
/// and bottom left corners as they are seen. `None` for the plain deck.
pub fn back_on(ctx: &Context, look: &Look, [tl, tr, bl]: [Pos2; 3]) -> Option<Shape> {
    if let Some(camo) = look.camo {
        return camos::on(ctx, camo, camos::Part::Back, [tl, tr, bl]);
    }
    let deck = look.deck?;
    // As many pixels as it covers, in steps: a large picture on a small card is all specks.
    let across = ((tr - tl).length() * (bl - tl).length() * VIEW[2] / VIEW[3]).sqrt() * ctx.pixels_per_point();
    let wide = ((across / 8.0).ceil() as u32 * 8).clamp(16, 336);
    let size = [wide, (wide as f32 * VIEW[3] / VIEW[2]).round() as u32];
    let texture = sprite::pixels_texture(ctx, &format!("deck/{}/back-on/{wide}", deck.word()), size, |size| back_pixels(deck, size))?;
    let mut mesh = Mesh::with_texture(texture.id());
    for (pos, uv) in [(tl, pos2(0.0, 0.0)), (tr, pos2(1.0, 0.0)), (tr + (bl - tl), pos2(1.0, 1.0)), (bl, pos2(0.0, 1.0))] {
        mesh.vertices.push(Vertex { pos, uv, color: Color32::WHITE });
    }
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    Some(Shape::mesh(mesh))
}

/// A card face down in `rect`. `false` when it is the plain back, which the
/// caller then draws.
pub fn paint_back(painter: &Painter, rect: Rect, look: &Look, pose: Pose) -> bool {
    if let Some(camo) = look.camo {
        camos::paint_back(painter, rect, camo, pose);
    } else if let Some(deck) = look.deck {
        sprite::paint_pixels(painter, &format!("deck/{}/back", deck.word()), 0.0, rect, pose, |size| back_pixels(deck, size));
    } else if look.aurora {
        crate::igloo_art::paint_card_back(painter, rect, true, pose);
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests;
