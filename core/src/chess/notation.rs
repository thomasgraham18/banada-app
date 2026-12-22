//! Standard algebraic notation out and in, and PGN out.

use super::{
    board::{castling_rook, Kind, Move, Position, Side},
    game::{End, Game},
};

/// "Nbd7", "exd6", "O-O-O+", "e8=Q#". `m` must be legal here.
pub fn san(position: &Position, m: Move) -> String {
    let Some(piece) = position.at(m.from) else { return m.to_string() };
    let mut s = String::new();
    if castling_rook(piece, m).is_some() {
        s.push_str(if m.to.file() == 6 { "O-O" } else { "O-O-O" });
    } else {
        let takes = position.at(m.to).is_some() || (piece.kind == Kind::Pawn && m.from.file() != m.to.file());
        let from = m.from.to_string();
        if piece.kind == Kind::Pawn {
            if takes {
                s.push_str(&from[..1]);
            }
        } else {
            s.push(piece.kind.letter().to_ascii_uppercase());
            let mut legal = Vec::new();
            position.legal(&mut legal);
            let others: Vec<Move> =
                legal.into_iter().filter(|o| o.to == m.to && o.from != m.from && position.at(o.from) == Some(piece)).collect();
            if !others.is_empty() {
                if others.iter().all(|o| o.from.file() != m.from.file()) {
                    s.push_str(&from[..1]);
                } else if others.iter().all(|o| o.from.rank() != m.from.rank()) {
                    s.push_str(&from[1..]);
                } else {
                    s.push_str(&from);
                }
            }
        }
        if takes {
            s.push('x');
        }
        s.push_str(&m.to.to_string());
        if let Some(k) = m.promo {
            s.push('=');
            s.push(k.letter().to_ascii_uppercase());
        }
    }
    let after = position.after(m);
    if after.in_check(after.turn()) {
        s.push(if after.has_legal() { '+' } else { '#' });
    }
    s
}

/// The legal move the text names, if any. Check marks and "!?" are ignored.
pub fn read_san(position: &Position, text: &str) -> Option<Move> {
    let bare = |s: &str| s.trim().trim_end_matches(['+', '#', '!', '?']).replace('0', "O").replace('=', "");
    let want = bare(text);
    let mut legal = Vec::new();
    position.legal(&mut legal);
    legal.into_iter().find(|&m| bare(&san(position, m)) == want)
}

/// The game as PGN. `tags` are written in order; names may be anything.
pub fn pgn(game: &Game, tags: &[(&str, &str)]) -> String {
    let result = match game.end() {
        Some(End::Won { by: Side::White, .. }) => "1-0",
        Some(End::Won { by: Side::Black, .. }) => "0-1",
        Some(End::Drawn(_)) => "1/2-1/2",
        None => "*",
    };
    let mut out = String::new();
    let mut tag = |name: &str, value: &str| {
        let value: String = value.chars().filter(|c| !c.is_control()).collect();
        let value = value.replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&format!("[{name} \"{value}\"]\n"));
    };
    for (name, value) in tags {
        if !matches!(*name, "Result" | "SetUp" | "FEN") {
            tag(name, value);
        }
    }
    tag("Result", result);
    let start = game.start_position();
    if *start != Position::start() {
        tag("SetUp", "1");
        tag("FEN", &start.fen());
    }
    out.push('\n');
    let mut words = Vec::new();
    let mut position = *start;
    for (i, &m) in game.moves().iter().enumerate() {
        if position.turn() == Side::White {
            words.push(format!("{}.", position.fullmove()));
        } else if i == 0 {
            words.push(format!("{}...", position.fullmove()));
        }
        words.push(san(&position, m));
        position = position.after(m);
    }
    words.push(result.to_owned());
    let mut width = 0;
    for word in words {
        if width > 0 && width + 1 + word.len() > 79 {
            out.push('\n');
            width = 0;
        } else if width > 0 {
            out.push(' ');
            width += 1;
        }
        width += word.len();
        out.push_str(&word);
    }
    out.push('\n');
    out
}
