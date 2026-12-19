//! A tiny parser for Valve's text KeyValues format (VDF / ACF files).
//!
//! The format is just nested `"key" "value"` pairs and `"key" { ... }` blocks:
//!
//! ```text
//! "libraryfolders" { "0" { "path" "C:\\Steam" } }
//! ```
//!
//! That's all Steam detection needs, so we skip pulling in a crate.

#[derive(Debug, PartialEq)]
pub enum Vdf {
    Str(String),
    /// Ordered list rather than a map: VDF allows repeated keys.
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    /// Case-insensitive lookup (Steam isn't consistent about key casing).
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(items) => items
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Vdf::Str(_) => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            Vdf::Map(_) => None,
        }
    }

    /// All child values (used to walk the numbered library entries).
    pub fn children(&self) -> impl Iterator<Item = &Vdf> {
        let items: &[(String, Vdf)] = match self {
            Vdf::Map(items) => items,
            Vdf::Str(_) => &[],
        };
        items.iter().map(|(_, v)| v)
    }
}

#[derive(Debug, PartialEq)]
enum Token {
    Str(String),
    Open,
    Close,
}

fn tokenize(text: &str) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() || c == '\u{feff}' => {}
            '{' => tokens.push(Token::Open),
            '}' => tokens.push(Token::Close),
            // `// comment` runs to the end of the line.
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '"' => {
                let mut s = String::new();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            // `\\` and `\"` (and anything else) become the character itself.
                            other => s.push(other),
                        },
                        other => s.push(other),
                    }
                }
                tokens.push(Token::Str(s));
            }
            _ => return None, // unquoted text isn't used in Steam's files
        }
    }
    Some(tokens)
}

/// Parse a whole file. Returns the top-level entries as a `Vdf::Map`.
pub fn parse(text: &str) -> Option<Vdf> {
    let tokens = tokenize(text)?;
    let mut pos = 0;
    let map = parse_entries(&tokens, &mut pos, 0)?;
    // Everything should have been consumed.
    (pos == tokens.len()).then_some(map)
}

/// Parse `key value` / `key { ... }` entries until a `}` or the end.
fn parse_entries(tokens: &[Token], pos: &mut usize, depth: usize) -> Option<Vdf> {
    // Guard against absurdly nested input.
    if depth > 32 {
        return None;
    }
    let mut items = Vec::new();
    while let Some(tok) = tokens.get(*pos) {
        match tok {
            Token::Close => break,
            Token::Str(key) => {
                *pos += 1;
                let value = match tokens.get(*pos)? {
                    Token::Str(v) => {
                        *pos += 1;
                        Vdf::Str(v.clone())
                    }
                    Token::Open => {
                        *pos += 1;
                        let inner = parse_entries(tokens, pos, depth + 1)?;
                        // Consume the matching `}`.
                        if tokens.get(*pos) != Some(&Token::Close) {
                            return None;
                        }
                        *pos += 1;
                        inner
                    }
                    Token::Close => return None,
                };
                items.push((key.clone(), value));
            }
            Token::Open => return None,
        }
    }
    Some(Vdf::Map(items))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_blocks_and_escapes() {
        let text = r#"
            // a comment
            "libraryfolders"
            {
                "0" { "path" "C:\\Program Files (x86)\\Steam" "apps" { "480" "1" } }
                "1" { "path" "D:\\Games" }
            }
        "#;
        let v = parse(text).unwrap();
        let lf = v.get("libraryfolders").unwrap();
        let paths: Vec<_> = lf
            .children()
            .filter_map(|f| f.get("path")?.as_str())
            .collect();
        assert_eq!(paths, ["C:\\Program Files (x86)\\Steam", "D:\\Games"]);
    }

    #[test]
    fn rejects_malformed_input() {
        assert!(parse(r#""a" { "b" "c""#).is_none()); // missing }
        assert!(parse(r#""a" "#).is_none()); // key without value
        assert!(parse(r#""unterminated"#).is_none());
        assert!(parse("}").is_none());
    }
}
