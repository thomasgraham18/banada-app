//! The server-list message (`motd` in `server.properties`) as styled pieces.
//!
//! Minecraft styles the message with `§` codes: `§a` and friends pick one of
//! 16 colours, `§l` bold, `§o` italic, `§n` underline, `§m` strikethrough,
//! `§k` scrambled letters and `§r` resets. A colour code also turns every
//! format off, so the codes for a piece are always "colour (or reset), then
//! formats". A line break splits the message into its two lines.
//!
//! The admin's "server name maker" edits [`Motd`] and writes it back with
//! [`Motd::to_code`]; anything it doesn't understand stays as plain text.

/// The section sign that starts every code.
pub const SECTION: char = '§';

/// The 16 colours, in code order (`0`-`9`, `a`-`f`): code, name, RGB.
pub const COLORS: [(char, &str, [u8; 3]); 16] = [
    ('0', "Black", [0x00, 0x00, 0x00]),
    ('1', "Dark blue", [0x00, 0x00, 0xAA]),
    ('2', "Dark green", [0x00, 0xAA, 0x00]),
    ('3', "Dark aqua", [0x00, 0xAA, 0xAA]),
    ('4', "Dark red", [0xAA, 0x00, 0x00]),
    ('5', "Dark purple", [0xAA, 0x00, 0xAA]),
    ('6', "Gold", [0xFF, 0xAA, 0x00]),
    ('7', "Gray", [0xAA, 0xAA, 0xAA]),
    ('8', "Dark gray", [0x55, 0x55, 0x55]),
    ('9', "Blue", [0x55, 0x55, 0xFF]),
    ('a', "Green", [0x55, 0xFF, 0x55]),
    ('b', "Aqua", [0x55, 0xFF, 0xFF]),
    ('c', "Red", [0xFF, 0x55, 0x55]),
    ('d', "Light purple", [0xFF, 0x55, 0xFF]),
    ('e', "Yellow", [0xFF, 0xFF, 0x55]),
    ('f', "White", [0xFF, 0xFF, 0xFF]),
];

/// The colour Minecraft uses for text with no colour code (gray).
pub const DEFAULT_RGB: [u8; 3] = [0xAA, 0xAA, 0xAA];

/// The RGB of a colour code, if it is one.
pub fn rgb(code: char) -> Option<[u8; 3]> {
    COLORS.iter().find(|(c, _, _)| *c == code.to_ascii_lowercase()).map(|(_, _, rgb)| *rgb)
}

/// How a piece of text looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    /// A colour code from [`COLORS`], or `None` for the default gray.
    pub color: Option<char>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// `§k`: the letters keep changing in game.
    pub scrambled: bool,
}

impl Style {
    fn any_format(&self) -> bool {
        self.bold || self.italic || self.underline || self.strike || self.scrambled
    }

    /// The codes that switch to this style from the plain default.
    fn code(&self) -> String {
        let mut out = String::new();
        if let Some(c) = self.color {
            out.push(SECTION);
            out.push(c);
        }
        for (on, c) in [(self.scrambled, 'k'), (self.bold, 'l'), (self.strike, 'm'), (self.underline, 'n'), (self.italic, 'o')] {
            if on {
                out.push(SECTION);
                out.push(c);
            }
        }
        out
    }
}

/// Some text in one style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub style: Style,
}

/// The whole message: its lines (the server list shows two), each a row
/// of pieces.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Motd {
    pub lines: Vec<Vec<Piece>>,
}

impl Motd {
    /// Read a message as stored in `server.properties` (already unescaped).
    pub fn parse(code: &str) -> Motd {
        let lines = code.split('\n').map(parse_line).collect();
        Motd { lines }
    }

    /// The message with its `§` codes, ready for `server.properties`.
    /// Empty trailing lines are dropped.
    pub fn to_code(&self) -> String {
        let mut lines: Vec<String> = self.lines.iter().map(|l| line_code(l)).collect();
        while lines.len() > 1 && lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        lines.join("\n")
    }

    /// The text without any codes (for a quick look).
    pub fn plain(&self) -> String {
        self.lines
            .iter()
            .map(|l| l.iter().map(|p| p.text.as_str()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn parse_line(line: &str) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut style = Style::default();
    let mut text = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == SECTION {
            if let Some(&next) = chars.peek() {
                let code = next.to_ascii_lowercase();
                let known = rgb(code).is_some() || "klmnor".contains(code);
                if known {
                    chars.next();
                    if !text.is_empty() {
                        pieces.push(Piece { text: std::mem::take(&mut text), style });
                    }
                    match code {
                        'k' => style.scrambled = true,
                        'l' => style.bold = true,
                        'm' => style.strike = true,
                        'n' => style.underline = true,
                        'o' => style.italic = true,
                        'r' => style = Style::default(),
                        // A colour turns every format off.
                        colour => style = Style { color: Some(colour), ..Style::default() },
                    }
                    continue;
                }
            }
        }
        text.push(c);
    }
    if !text.is_empty() || pieces.is_empty() {
        pieces.push(Piece { text, style });
    }
    pieces
}

fn line_code(pieces: &[Piece]) -> String {
    let mut out = String::new();
    let mut current = Style::default();
    for piece in pieces.iter().filter(|p| !p.text.is_empty()) {
        if piece.style != current {
            // Formats can only be turned off by a colour code or a reset,
            // so start each new style from scratch.
            if piece.style.color.is_none() && (current.color.is_some() || current.any_format()) {
                out.push(SECTION);
                out.push('r');
            }
            out.push_str(&piece.style.code());
            current = piece.style;
        }
        out.push_str(&piece.text);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_colours_formats_and_lines() {
        let m = Motd::parse("§d§lBanada MC§r\n§7§oWhitelist Only");
        assert_eq!(m.lines.len(), 2);
        assert_eq!(m.lines[0], vec![Piece { text: "Banada MC".into(), style: Style { color: Some('d'), bold: true, ..Style::default() } }]);
        // Bold first, then a colour: the colour turns the bold off again.
        assert!(!Motd::parse("§l§dBanada").lines[0][0].style.bold);
        assert_eq!(m.lines[1][0].text, "Whitelist Only");
        assert_eq!(m.lines[1][0].style, Style { color: Some('7'), italic: true, ..Style::default() });
        assert_eq!(m.plain(), "Banada MC\nWhitelist Only");
    }

    #[test]
    fn a_colour_turns_formats_off() {
        let m = Motd::parse("§lBold§cRed");
        assert!(m.lines[0][0].style.bold);
        assert_eq!(m.lines[0][1].style, Style { color: Some('c'), ..Style::default() });
    }

    #[test]
    fn writes_codes_that_read_back_the_same() {
        for code in ["§dBanada §lMC\n§7§oWhitelist Only", "Plain text", "§nA§rB", "§6§lGold§r and plain", ""] {
            let m = Motd::parse(code);
            assert_eq!(Motd::parse(&m.to_code()), m, "{code}");
        }
        assert_eq!(Motd::parse("§nA§rB").to_code(), "§nA§rB");
        assert_eq!(Motd::parse("Plain\n").to_code(), "Plain");
    }

    #[test]
    fn unknown_codes_stay_as_text() {
        let m = Motd::parse("50§ off §z");
        assert_eq!(m.plain(), "50§ off §z");
        assert_eq!(m.to_code(), "50§ off §z");
    }
}
