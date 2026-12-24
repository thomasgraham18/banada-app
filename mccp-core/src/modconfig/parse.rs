//! Reading a mod's config file as a list of settings, and changing one
//! setting without touching anything else in the file.
//!
//! Each parser here is a small scanner, not a full parser: it finds every
//! `key = value` it understands and remembers where the value's text sits in
//! the file (`Setting::span`). Changing a setting replaces exactly those
//! bytes ([`set`]), so comments, blank lines, key order and spacing all stay
//! as the mod (or the owner) wrote them. Anything a scanner doesn't
//! understand is simply left out of the form; the text view still shows it.
//!
//! Comments just above a setting become its help text. Forge and NeoForge
//! write `Range:`, `Allowed Values:` and `Default:` lines into those
//! comments; they become a range, a dropdown and a default.

use std::ops::Range;

/// The kinds of config file the panel can show as a form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Toml,
    /// JSON, with JSON5's comments, trailing commas, bare keys and single quotes allowed.
    Json,
    /// Java `.properties`.
    Properties,
    Yaml,
    /// Shown as text only (`.cfg`, `.snbt`, `.txt`, `.ini`…).
    Text,
}

impl Format {
    /// The format of a file, from its name (`None`: not a config file).
    pub fn from_name(name: &str) -> Option<Format> {
        let lower = name.to_ascii_lowercase();
        let ext = lower.rsplit_once('.').map(|(_, e)| e)?;
        Some(match ext {
            "toml" => Format::Toml,
            "json" | "jsonc" | "json5" | "mcmeta" => Format::Json,
            "properties" => Format::Properties,
            "yml" | "yaml" => Format::Yaml,
            "cfg" | "conf" | "ini" | "snbt" | "txt" | "hocon" => Format::Text,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Toml => "TOML",
            Format::Json => "JSON",
            Format::Properties => "Properties",
            Format::Yaml => "YAML",
            Format::Text => "Text",
        }
    }

    /// The panel can show this format as a form.
    pub fn has_form(self) -> bool {
        self != Format::Text
    }
}

/// A setting's value.
#[derive(Debug, Clone)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    /// A list of plain values: (items, items are strings).
    List(Vec<String>, bool),
    /// Anything else, edited as its literal text (dates, `null`, nested lists).
    Raw(String),
}

impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        use Value::*;
        match (self, other) {
            (Bool(a), Bool(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Float(a), Float(b)) => a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0),
            (Int(a), Float(b)) | (Float(b), Int(a)) => (*a as f64 - b).abs() < 1e-9,
            (Str(a), Str(b)) | (Raw(a), Raw(b)) | (Str(a), Raw(b)) | (Raw(a), Str(b)) => a == b,
            (List(a, _), List(b, _)) => a == b,
            _ => false,
        }
    }
}

impl Value {
    /// This value as the same kind as `like`, if it can be (so a default
    /// never changes a setting's type).
    pub fn fitted(&self, like: &Value) -> Option<Value> {
        use Value::*;
        Some(match (self, like) {
            (Int(i), Float(_)) => Float(*i as f64),
            (Raw(s), Str(_)) => Str(s.clone()),
            (Bool(_), Bool(_)) | (Int(_), Int(_)) | (Float(_), Float(_)) | (Str(_), Str(_)) | (Raw(_), Raw(_)) => self.clone(),
            (List(a, _), List(b, _)) if a.is_empty() || b.is_empty() => self.clone(),
            (List(_, a), List(_, b)) if a == b => self.clone(),
            _ => return None,
        })
    }

    /// One line for lists and the changes view.
    pub fn display(&self) -> String {
        match self {
            Value::Bool(b) => if *b { "On" } else { "Off" }.to_owned(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => float_text(*f),
            Value::Str(s) => format!("\"{s}\""),
            Value::List(items, _) if items.is_empty() => "(empty list)".to_owned(),
            Value::List(items, _) => items.join(", "),
            Value::Raw(s) => s.clone(),
        }
    }

    /// The value as text, for search.
    pub fn plain(&self) -> String {
        match self {
            Value::Bool(b) => b.to_string(),
            Value::Str(s) | Value::Raw(s) => s.clone(),
            _ => self.display(),
        }
    }
}

/// One setting found in a file.
#[derive(Debug, Clone)]
pub struct Setting {
    /// Section names, then the key (`["general", "spawnRate"]`).
    pub path: Vec<String>,
    /// The comment above it (Forge's `Range:`/`Allowed Values:`/`Default:` lines taken out).
    pub help: String,
    pub value: Value,
    /// Where the value's text is in the file.
    pub span: Range<usize>,
    /// The form can change it (else: only the text view can).
    pub editable: bool,
    /// The default the file's own comment states.
    pub default: Option<Value>,
    /// The allowed values, from an `Allowed Values:` comment.
    pub choices: Vec<String>,
    /// The allowed range (min, max), from a `Range:` comment.
    pub range: Option<(Option<f64>, Option<f64>)>,
}

impl Setting {
    /// The whole path, joined with dots: the setting's id in its file.
    pub fn key(&self) -> String {
        self.path.join(".")
    }

    /// The last part of the path.
    pub fn name(&self) -> &str {
        self.path.last().map(String::as_str).unwrap_or("")
    }

    /// The section it is in ("" at the top of the file).
    pub fn section(&self) -> String {
        self.path[..self.path.len().saturating_sub(1)].join(".")
    }

    fn new(path: Vec<String>, help: &[String], value: Value, span: Range<usize>, editable: bool) -> Setting {
        let mut s = Setting { path, help: String::new(), value, span, editable, default: None, choices: Vec::new(), range: None };
        s.read_help(help);
        s
    }

    /// Take Forge's meta lines out of the comment.
    fn read_help(&mut self, lines: &[String]) {
        let mut help = Vec::new();
        for line in lines {
            let t = line.trim();
            if let Some(rest) = strip_prefix_ci(t, "range:") {
                if let Some((min, max)) = parse_range(rest.trim()) {
                    let (min, max) = (min.filter(|n| n.is_finite()), max.filter(|n| n.is_finite()));
                    self.range = (min.is_some() || max.is_some()).then_some((min, max));
                    continue;
                }
            } else if let Some(rest) = strip_prefix_ci(t, "allowed values:").or_else(|| strip_prefix_ci(t, "valid values:")) {
                self.choices = rest.trim().trim_matches(['[', ']']).split(',').map(|c| c.trim().to_owned()).filter(|c| !c.is_empty()).collect();
                continue;
            } else if let Some(rest) = strip_prefix_ci(t, "default:").or_else(|| strip_prefix_ci(t, "default value:")) {
                let rest = rest.trim();
                let read = match toml_value(rest, 0) {
                    Ok((v, end, _)) if rest[end..].trim().is_empty() => v,
                    _ => Value::Raw(rest.to_owned()),
                };
                self.default = read.fitted(&self.value);
                if self.default.is_some() {
                    continue;
                }
            }
            help.push(t.to_owned());
        }
        while help.last().is_some_and(|l| l.is_empty()) {
            help.pop();
        }
        self.help = help.join("\n");
    }
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    (s.len() >= prefix.len() && s.is_char_boundary(prefix.len()) && s[..prefix.len()].eq_ignore_ascii_case(prefix))
        .then(|| &s[prefix.len()..])
}

/// "0 ~ 100", "> 0", "< 10", "0.0 ~ 1.0".
fn parse_range(s: &str) -> Option<(Option<f64>, Option<f64>)> {
    if let Some((a, b)) = s.split_once('~') {
        let a = a.trim().parse::<f64>().ok()?;
        let b = b.trim().parse::<f64>().ok()?;
        return Some((Some(a), Some(b)));
    }
    if let Some(rest) = s.strip_prefix('>') {
        return Some((Some(rest.trim_start_matches('=').trim().parse().ok()?), None));
    }
    if let Some(rest) = s.strip_prefix('<') {
        return Some((None, Some(rest.trim_start_matches('=').trim().parse().ok()?)));
    }
    None
}

/// What a file holds.
#[derive(Debug, Clone, Default)]
pub struct Parsed {
    pub settings: Vec<Setting>,
    /// Comments above section headers: (section, help).
    pub sections: Vec<(String, String)>,
    /// The JSON had comments or trailing commas (so a strict check can't be used).
    pub loose: bool,
}

/// How deep lists and tables may sit inside each other. A mod pack can put any
/// file in the config folder, and one nested without end would overflow the
/// stack, which ends the whole program.
const MAX_DEPTH: usize = 128;
const TOO_DEEP: &str = "nested too deeply to read";

/// Read a file's settings.
pub fn parse(format: Format, text: &str) -> Result<Parsed, String> {
    // A byte-order mark: parse after it, spans still count from the file's start.
    let bom = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let body = &text[bom..];
    let mut parsed = match format {
        Format::Toml => parse_toml(body)?,
        Format::Json => parse_json(body)?,
        Format::Properties => parse_properties(body),
        Format::Yaml => parse_yaml(body),
        Format::Text => Parsed::default(),
    };
    if bom > 0 {
        for s in &mut parsed.settings {
            s.span = s.span.start + bom..s.span.end + bom;
        }
    }
    Ok(parsed)
}

/// `text` with `setting` changed to `value`: only the value's own text is replaced.
pub fn set(format: Format, text: &str, setting: &Setting, value: &Value) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    out.push_str(&text[..setting.span.start]);
    out.push_str(&render(format, value));
    out.push_str(&text[setting.span.end..]);
    out
}

/// [`set`], then read the result again and make sure that setting, and no
/// other, changed. Guards the formats no strict parser checks here.
pub fn set_checked(format: Format, text: &str, setting: &Setting, value: &Value) -> Result<(String, Parsed), String> {
    let before = parse(format, text)?;
    let new_text = set(format, text, setting, value);
    let after = parse(format, &new_text)?;
    let same_shape = before.settings.len() == after.settings.len();
    let others_kept = before.settings.iter().zip(&after.settings).all(|(a, b)| {
        a.path == b.path && (if a.span == setting.span { matches!(value, Value::Raw(_)) || b.value == *value } else { a.value == b.value })
    });
    if !(same_shape && others_kept) {
        return Err(format!("{} can't be set to that here. Use the text view.", setting.name()));
    }
    Ok((new_text, after))
}

/// A value as the file's format writes it.
pub fn render(format: Format, value: &Value) -> String {
    match (format, value) {
        (_, Value::Bool(b)) => b.to_string(),
        (_, Value::Int(i)) => i.to_string(),
        (Format::Properties | Format::Yaml, Value::Float(f)) => f.to_string(),
        (_, Value::Float(f)) => float_text(*f),
        (_, Value::Raw(s)) => s.clone(),
        (Format::Properties, Value::Str(s)) => properties_escape(s),
        (Format::Properties, Value::List(items, _)) => properties_escape(&items.join(",")),
        (Format::Yaml, Value::Str(s)) => yaml_scalar(s),
        (Format::Toml, Value::Str(s)) => toml_string(s),
        (_, Value::Str(s)) => json_string(s),
        (format, Value::List(items, quoted)) => {
            let parts: Vec<String> = items
                .iter()
                .map(|item| match format {
                    // Plain items keep their type: only text that needs quotes gets them.
                    Format::Yaml if !*quoted && yaml_special(item) => item.trim().to_owned(),
                    Format::Yaml if *quoted => json_string(item),
                    Format::Yaml => yaml_scalar(item),
                    Format::Toml if *quoted => toml_string(item),
                    _ if *quoted => json_string(item),
                    _ => item.trim().to_owned(),
                })
                .collect();
            format!("[{}]", parts.join(", "))
        }
    }
}

/// Check a changed file before it is saved: TOML and plain JSON go through a
/// real parser; every format must still scan.
pub fn validate(format: Format, text: &str) -> Result<(), String> {
    let parsed = parse(format, text)?;
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    match format {
        Format::Toml => toml::from_str::<toml::Table>(body).map(|_| ()).map_err(|e| e.to_string()),
        Format::Json if !parsed.loose => serde_json::from_str::<serde_json::Value>(body).map(|_| ()).map_err(|e| e.to_string()),
        _ => Ok(()),
    }
}

fn float_text(f: f64) -> String {
    if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 {
        format!("{f:.1}")
    } else {
        f.to_string()
    }
}

fn toml_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_owned())
}

/// Written plain, YAML reads it as something other than text.
fn yaml_special(s: &str) -> bool {
    let word = s.trim().to_ascii_lowercase();
    !matches!(typed(&word), Value::Str(_)) || matches!(word.as_str(), "yes" | "no" | "on" | "off" | "null" | "~")
}

/// A one-line `[…]` in YAML. Quoted and plain text may be mixed, as long as
/// writing the items back plain keeps what each one is.
fn yaml_list(literal: &str) -> Value {
    let value = list_value(literal, '#');
    if !matches!(value, Value::Raw(_)) {
        return value;
    }
    let Some(items) = split_items(&literal[1..literal.len() - 1], '#') else { return value };
    let mut out = Vec::new();
    for item in items {
        if item.starts_with(['[', '{', '&', '*', '!']) {
            return value;
        }
        if item.starts_with(['"', '\'']) {
            match quoted(&item, 0) {
                Some((s, end)) if end == item.len() && !yaml_special(&s) => out.push(s),
                _ => return value,
            }
        } else {
            out.push(item);
        }
    }
    Value::List(out, false)
}

/// A YAML scalar: plain when that reads back as the same string, else double-quoted.
fn yaml_scalar(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let reads_as_other = matches!(lower.as_str(), "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "~" | "y" | "n")
        || s.parse::<f64>().is_ok()
        || s.parse::<i64>().is_ok();
    let first_ok = s.chars().next().is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '/' | '('));
    let safe = !s.is_empty()
        && first_ok
        && s.trim() == s
        && !reads_as_other
        && !s.contains(": ")
        && !s.contains(" #")
        && !s.ends_with(':')
        && !s.chars().any(|c| matches!(c, '{' | '}' | '[' | ']' | ',' | '"' | '\'' | '\n' | '\t' | '`' | '|' | '>' | '\\'));
    if safe {
        s.to_owned()
    } else {
        json_string(s)
    }
}

/// Like Java's `Properties.store`.
fn properties_escape(value: &str) -> String {
    let mut out = String::new();
    for (i, c) in value.chars().enumerate() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ' ' if i == 0 => out.push_str("\\ "),
            // Java reads these files as Latin-1: anything past ASCII is written as \uXXXX.
            c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                for unit in c.encode_utf16(&mut [0u16; 2]) {
                    out.push_str(&format!("\\u{unit:04X}"));
                }
            }
            c => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------- lines ---

/// The end of the line starting at `pos` (the index of its `\n`, or the text's end).
fn line_end(text: &str, pos: usize) -> usize {
    text[pos..].find('\n').map_or(text.len(), |i| pos + i)
}

/// After the line's `\n`.
fn next_line(text: &str, pos: usize) -> usize {
    (line_end(text, pos) + 1).min(text.len())
}

/// A line without its `\r`.
fn line_at(text: &str, pos: usize) -> &str {
    let end = line_end(text, pos);
    text[pos..end].strip_suffix('\r').unwrap_or(&text[pos..end])
}

// ----------------------------------------------------------------- TOML ---

fn parse_toml(text: &str) -> Result<Parsed, String> {
    let mut parsed = Parsed::default();
    let mut table: Vec<String> = Vec::new();
    let mut comments: Vec<String> = Vec::new();
    let mut array_tables: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut pos = 0;
    let mut line_no = 0;
    while pos < text.len() {
        line_no += 1;
        let line = line_at(text, pos);
        let indent = line.len() - line.trim_start().len();
        let t = line.trim();
        if t.is_empty() {
            comments.clear();
        } else if let Some(c) = t.strip_prefix('#') {
            comments.push(c.strip_prefix(' ').unwrap_or(c).to_owned());
        } else if t.starts_with('[') {
            let double = t.starts_with("[[");
            let inner_start = if double { 2 } else { 1 };
            let close = find_outside_quotes(t, if double { "]]" } else { "]" }, inner_start)
                .ok_or_else(|| format!("line {line_no}: a section header without its closing ]"))?;
            let mut keys = parse_dotted_key(&t[inner_start..close]).ok_or_else(|| format!("line {line_no}: a section name it can't read"))?;
            if double {
                let joined = keys.join(".");
                let n = array_tables.entry(joined).or_insert(0);
                *n += 1;
                if let Some(last) = keys.last_mut() {
                    last.push_str(&format!("[{}]", *n));
                }
            }
            table = keys;
            if !comments.is_empty() {
                parsed.sections.push((table.join("."), comments.join("\n")));
            }
            comments.clear();
        } else {
            let eq = find_outside_quotes(t, "=", 0).ok_or_else(|| format!("line {line_no}: no = in \"{}\"", short(t)))?;
            let keys = parse_dotted_key(&t[..eq]).ok_or_else(|| format!("line {line_no}: a key it can't read"))?;
            let after = pos + indent + eq + 1;
            let vstart = after + text[after..].len() - text[after..].trim_start_matches([' ', '\t']).len();
            let (value, end, editable) = toml_value(text, vstart).map_err(|e| format!("line {line_no}: {e}"))?;
            let mut help = std::mem::take(&mut comments);
            // A comment after the value on its own line.
            let rest_end = line_end(text, end);
            let rest = text[end..rest_end].trim();
            if let Some(c) = rest.strip_prefix('#') {
                help.push(c.trim().to_owned());
            } else if !rest.is_empty() {
                return Err(format!("line {line_no}: something after the value: \"{}\"", short(rest)));
            }
            let mut path = table.clone();
            path.extend(keys);
            parsed.settings.push(Setting::new(path, &help, value, vstart..end, editable));
            // Multi-line values: carry on after them.
            line_no += text[pos..end].matches('\n').count();
            pos = next_line(text, end);
            if rest_end == text.len() {
                break;
            }
            continue;
        }
        pos = next_line(text, pos);
        if line_end(text, pos) == text.len() && pos == text.len() {
            break;
        }
    }
    Ok(parsed)
}

fn short(s: &str) -> String {
    let s: String = s.chars().take(40).collect();
    s
}

/// The first `pat` in `s` at or after `from` that isn't inside quotes.
fn find_outside_quotes(s: &str, pat: &str, from: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = from;
    let mut quote: Option<u8> = None;
    while i < b.len() {
        let c = b[i];
        match quote {
            Some(q) => {
                if c == b'\\' && q == b'"' {
                    i += 1;
                } else if c == q {
                    quote = None;
                }
            }
            None => {
                if c == b'"' || c == b'\'' {
                    quote = Some(c);
                } else if b[i..].starts_with(pat.as_bytes()) {
                    return Some(i);
                } else if c == b'#' {
                    return None;
                }
            }
        }
        i += 1;
    }
    None
}

/// `a.b."c d"` → ["a", "b", "c d"].
fn parse_dotted_key(s: &str) -> Option<Vec<String>> {
    let mut keys = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    loop {
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
            i += 1;
        }
        if i >= b.len() {
            return None;
        }
        if b[i] == b'"' || b[i] == b'\'' {
            let (key, end) = quoted(s, i)?;
            keys.push(key);
            i = end;
        } else {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'-') {
                i += 1;
            }
            if i == start {
                return None;
            }
            keys.push(s[start..i].to_owned());
        }
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
            i += 1;
        }
        if i >= b.len() {
            return Some(keys);
        }
        if b[i] != b'.' {
            return None;
        }
        i += 1;
    }
}

/// A one-line quoted string at `i` ("…" with escapes, or '…'): (text, index after it).
fn quoted(s: &str, i: usize) -> Option<(String, usize)> {
    let b = s.as_bytes();
    let q = b[i];
    let mut j = i + 1;
    while j < b.len() {
        if b[j] == b'\n' {
            return None;
        }
        if q == b'"' && b[j] == b'\\' {
            j += 2;
            continue;
        }
        if b[j] == q {
            let inner = &s[i + 1..j];
            let text = if q == b'"' { unescape_basic(inner)? } else { inner.to_owned() };
            return Some((text, j + 1));
        }
        j += 1;
    }
    None
}

/// TOML and JSON backslash escapes.
fn unescape_basic(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            '/' => out.push('/'),
            'e' => out.push('\u{1b}'),
            'u' => {
                let hex: String = chars.by_ref().take(4).collect();
                let mut code = u32::from_str_radix(&hex, 16).ok()?;
                // A JSON surrogate pair.
                if (0xD800..0xDC00).contains(&code) {
                    let rest = chars.as_str();
                    if let Some(low) = rest.strip_prefix("\\u").and_then(|r| r.get(..4)).and_then(|h| u32::from_str_radix(h, 16).ok()).filter(|l| (0xDC00..0xE000).contains(l)) {
                        code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                        for _ in 0..6 {
                            chars.next();
                        }
                    }
                }
                out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
            }
            'U' => {
                let hex: String = chars.by_ref().take(8).collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?).unwrap_or('\u{fffd}'));
            }
            '\n' | '\r' | ' ' => {
                // A line-ending backslash (TOML multi-line strings): drop the whitespace.
                while chars.clone().next().is_some_and(|c| c.is_whitespace()) {
                    chars.next();
                }
            }
            other => {
                out.push('\\');
                out.push(other);
            }
        }
    }
    Some(out)
}

/// A TOML value starting at `i`: (value, index after it, the form can edit it).
fn toml_value(text: &str, i: usize) -> Result<(Value, usize, bool), String> {
    let rest = &text[i..];
    let b = rest.as_bytes();
    if b.is_empty() || b[0] == b'\n' || b[0] == b'\r' {
        return Err("a key without a value".into());
    }
    if rest.starts_with("\"\"\"") || rest.starts_with("'''") {
        let delim = &rest[..3];
        let close = rest[3..].find(delim).ok_or("a multi-line string that never ends")? + 3;
        let mut end = close + 3;
        // Up to two more quotes may belong to the string.
        while end < rest.len() && rest.as_bytes()[end] == delim.as_bytes()[0] && end < close + 5 {
            end += 1;
        }
        let inner = &rest[3..end - 3];
        let inner = inner.strip_prefix("\r\n").or_else(|| inner.strip_prefix('\n')).unwrap_or(inner);
        let value = if delim == "\"\"\"" { unescape_basic(inner).ok_or("a string with a bad escape")? } else { inner.to_owned() };
        return Ok((Value::Str(value), i + end, true));
    }
    match b[0] {
        b'"' | b'\'' => {
            let (s, end) = quoted(rest, 0).ok_or("a string that never ends")?;
            Ok((Value::Str(s), i + end, true))
        }
        b'[' => {
            let end = scan_brackets(rest, 0)?.ok_or("a list that never ends")?;
            let literal = &rest[..end];
            Ok((list_value(literal, '#'), i + end, true))
        }
        b'{' => {
            let end = scan_brackets(rest, 0)?.ok_or("a table that never ends")?;
            let literal = &rest[..end];
            Ok((Value::Raw(literal.to_owned()), i + end, !literal.contains('\n')))
        }
        _ => {
            let stop = rest.find(['#', '\n', '\r', ',', ']', '}']).unwrap_or(rest.len());
            let token = rest[..stop].trim_end();
            if token.is_empty() {
                return Err("a key without a value".into());
            }
            Ok((bare_value(token), i + token.len(), true))
        }
    }
}

/// true/false, a number, or the token itself.
fn bare_value(token: &str) -> Value {
    match token {
        "true" => return Value::Bool(true),
        "false" => return Value::Bool(false),
        _ => {}
    }
    let clean = token.replace('_', "");
    if let Ok(i) = clean.parse::<i64>() {
        return Value::Int(i);
    }
    let looks_numeric = clean.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '-' || c == '+' || c == '.');
    if looks_numeric && !clean.contains(':') && clean.matches('-').count() <= 2 {
        if let Ok(f) = clean.parse::<f64>() {
            if !(clean.len() >= 10 && clean.as_bytes().get(4) == Some(&b'-')) {
                return Value::Float(f);
            }
        }
    }
    Value::Raw(token.to_owned())
}

/// The index after the bracket that closes the one at `i` (strings and `#` comments skipped),
/// `None` if nothing does. `Err`: deeper than [`MAX_DEPTH`].
fn scan_brackets(s: &str, i: usize) -> Result<Option<usize>, &'static str> {
    let b = s.as_bytes();
    let mut depth = 0usize;
    let mut j = i;
    while j < b.len() {
        match b[j] {
            b'[' | b'{' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(TOO_DEEP);
                }
            }
            b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(Some(j + 1));
                }
            }
            b'"' | b'\'' => {
                let q = b[j];
                j += 1;
                while j < b.len() && b[j] != q {
                    if q == b'"' && b[j] == b'\\' {
                        j += 1;
                    }
                    j += 1;
                }
            }
            b'#' => {
                while j < b.len() && b[j] != b'\n' {
                    j += 1;
                }
            }
            _ => {}
        }
        j += 1;
    }
    Ok(None)
}

/// A `[…]` literal: a list of strings, a list of other plain values, or raw text.
fn list_value(literal: &str, comment: char) -> Value {
    let raw = || Value::Raw(literal.to_owned());
    let inner = &literal[1..literal.len() - 1];
    let Some(items) = split_items(inner, comment) else { return raw() };
    if items.is_empty() {
        return Value::List(Vec::new(), true);
    }
    let mut strings = Vec::new();
    let mut plain = Vec::new();
    for item in &items {
        let b = item.as_bytes();
        match b[0] {
            b'"' | b'\'' => match quoted(item, 0) {
                Some((s, end)) if end == item.len() => strings.push(s),
                _ => return raw(),
            },
            b'[' | b'{' => return raw(),
            _ => plain.push(item.clone()),
        }
    }
    match (strings.is_empty(), plain.is_empty()) {
        (false, true) => Value::List(strings, true),
        (true, false) => Value::List(plain, false),
        _ => raw(),
    }
}

/// The comma-separated items of a list's inside, trimmed, comments dropped.
fn split_items(inner: &str, comment: char) -> Option<Vec<String>> {
    let mut items = Vec::new();
    let mut current = String::new();
    let mut chars = inner.chars().peekable();
    let mut depth = 0;
    while let Some(c) = chars.next() {
        match c {
            '"' | '\'' => {
                current.push(c);
                let mut closed = false;
                while let Some(d) = chars.next() {
                    current.push(d);
                    if d == '\\' && c == '"' {
                        current.push(chars.next()?);
                        continue;
                    }
                    if d == c {
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return None;
                }
            }
            '[' | '{' => {
                depth += 1;
                current.push(c);
            }
            ']' | '}' => {
                depth -= 1;
                current.push(c);
            }
            ',' if depth == 0 => {
                let item = current.trim().to_owned();
                if item.is_empty() {
                    return None;
                }
                items.push(item);
                current.clear();
            }
            '/' if comment == '/' && chars.peek() == Some(&'/') => {
                for d in chars.by_ref() {
                    if d == '\n' {
                        break;
                    }
                }
            }
            '/' if comment == '/' && chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for d in chars.by_ref() {
                    if prev == '*' && d == '/' {
                        break;
                    }
                    prev = d;
                }
            }
            c if c == comment && comment == '#' => {
                for d in chars.by_ref() {
                    if d == '\n' {
                        break;
                    }
                }
            }
            c => current.push(c),
        }
    }
    let last = current.trim();
    if !last.is_empty() {
        items.push(last.to_owned());
    }
    Some(items)
}

// ----------------------------------------------------------------- JSON ---

struct Json<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
    comments: Vec<String>,
    out: Parsed,
    /// Lists and objects open around `i`.
    depth: usize,
}

fn parse_json(text: &str) -> Result<Parsed, String> {
    let mut j = Json { s: text, b: text.as_bytes(), i: 0, comments: Vec::new(), out: Parsed::default(), depth: 0 };
    j.ws();
    if j.i >= j.b.len() {
        return Ok(j.out);
    }
    j.value(Vec::new(), true)?;
    j.ws();
    if j.i < j.b.len() {
        return Err(j.err("something after the end"));
    }
    Ok(j.out)
}

impl Json<'_> {
    fn err(&self, what: &str) -> String {
        let line = self.s[..self.i.min(self.s.len())].matches('\n').count() + 1;
        format!("line {line}: {what}")
    }

    /// Skip whitespace and comments (keeping the comments' text).
    fn ws(&mut self) {
        loop {
            while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
                if self.b[self.i] == b'\n' && self.b.get(self.i + 1..).is_some_and(|r| {
                    let r = r.iter().position(|c| !matches!(c, b' ' | b'\t' | b'\r')).map(|p| r[p]);
                    r == Some(b'\n')
                }) {
                    // A blank line: earlier comments belong to nothing.
                    self.comments.clear();
                }
                self.i += 1;
            }
            if self.s[self.i..].starts_with("//") {
                let end = line_end(self.s, self.i);
                self.comments.push(self.s[self.i + 2..end].trim().to_owned());
                self.out.loose = true;
                self.i = end;
            } else if self.s[self.i..].starts_with("/*") {
                // Without a closing */ the comment runs to the end: nothing to cut off there.
                let (close, end) = self.s[self.i + 2..].find("*/").map_or((self.s.len(), self.s.len()), |e| (self.i + 2 + e, self.i + 2 + e + 2));
                let body = self.s[self.i + 2..close].trim();
                for line in body.lines() {
                    self.comments.push(line.trim().trim_start_matches('*').trim().to_owned());
                }
                self.out.loose = true;
                self.i = end;
            } else {
                return;
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        let start = self.i;
        let quote = self.b[start];
        self.out.loose |= quote != b'"';
        self.i += 1;
        while self.i < self.b.len() && self.b[self.i] != quote {
            if self.b[self.i] == b'\\' {
                self.i += 1;
            }
            if self.b[self.i.min(self.b.len() - 1)] == b'\n' {
                return Err(self.err("a string that never ends"));
            }
            self.i += 1;
        }
        if self.i >= self.b.len() {
            return Err(self.err("a string that never ends"));
        }
        self.i += 1;
        unescape_basic(&self.s[start + 1..self.i - 1]).ok_or_else(|| self.err("a string with a bad escape"))
    }

    /// A value at `self.i`. `emit`: record plain values as settings.
    fn value(&mut self, path: Vec<String>, emit: bool) -> Result<Option<Value>, String> {
        let help = std::mem::take(&mut self.comments);
        let start = self.i;
        let c = *self.b.get(self.i).ok_or_else(|| self.err("a value is missing"))?;
        if matches!(c, b'{' | b'[') {
            // `value` calls itself through these two, so this is where the depth is held.
            if self.depth == MAX_DEPTH {
                return Err(self.err(TOO_DEEP));
            }
            self.depth += 1;
            let inside = if c == b'{' { self.object(path).map(|()| None) } else { self.array(path, &help, emit) };
            self.depth -= 1;
            return inside;
        }
        let value = match c {
            b'"' | b'\'' => Value::Str(self.string()?),
            b't' if self.s[self.i..].starts_with("true") => {
                self.i += 4;
                Value::Bool(true)
            }
            b'f' if self.s[self.i..].starts_with("false") => {
                self.i += 5;
                Value::Bool(false)
            }
            b'n' if self.s[self.i..].starts_with("null") => {
                self.i += 4;
                Value::Raw("null".into())
            }
            b'-' | b'+' | b'0'..=b'9' | b'.' => {
                while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.i += 1;
                }
                let t = &self.s[start..self.i];
                if let (false, Ok(n)) = (t.contains(['.', 'e', 'E']), t.parse::<i64>()) {
                    Value::Int(n)
                } else {
                    Value::Float(t.parse::<f64>().map_err(|_| self.err("a number it can't read"))?)
                }
            }
            _ => return Err(self.err("a value it can't read")),
        };
        if emit && !path.is_empty() {
            self.out.settings.push(Setting::new(path, &help, value.clone(), start..self.i, true));
        }
        Ok(Some(value))
    }

    fn object(&mut self, path: Vec<String>) -> Result<(), String> {
        self.i += 1;
        loop {
            self.ws();
            match self.b.get(self.i) {
                Some(b'}') => {
                    self.i += 1;
                    return Ok(());
                }
                Some(b'"' | b'\'') => {}
                Some(c) if c.is_ascii_alphabetic() || matches!(c, b'_' | b'$') => {}
                _ => return Err(self.err("expected a key")),
            }
            let key = if matches!(self.b[self.i], b'"' | b'\'') {
                self.string()?
            } else {
                // JSON5: a key without quotes.
                let start = self.i;
                while self.i < self.b.len() && (self.b[self.i].is_ascii_alphanumeric() || matches!(self.b[self.i], b'_' | b'$')) {
                    self.i += 1;
                }
                self.out.loose = true;
                self.s[start..self.i].to_owned()
            };
            let comments = std::mem::take(&mut self.comments);
            self.ws();
            if self.b.get(self.i) != Some(&b':') {
                return Err(self.err("expected : after a key"));
            }
            self.i += 1;
            self.ws();
            let mut help = comments;
            help.append(&mut self.comments);
            self.comments = help;
            let mut p = path.clone();
            p.push(key);
            self.value(p, true)?;
            self.comments.clear();
            self.trailing_comment();
            self.ws();
            match self.b.get(self.i) {
                Some(b',') => {
                    self.i += 1;
                    self.trailing_comment();
                    self.ws();
                    if self.b.get(self.i) == Some(&b'}') {
                        self.out.loose = true;
                    }
                }
                Some(b'}') => {}
                _ => return Err(self.err("expected , or }")),
            }
        }
    }

    /// A `// comment` on the same line after a value: it belongs to that value.
    fn trailing_comment(&mut self) {
        let end = line_end(self.s, self.i);
        let rest = &self.s[self.i..end];
        let t = rest.trim_start();
        if let Some(c) = t.strip_prefix("//") {
            if let Some(last) = self.out.settings.last_mut() {
                let extra = c.trim();
                if !extra.is_empty() {
                    if !last.help.is_empty() {
                        last.help.push('\n');
                    }
                    last.help.push_str(extra);
                }
            }
            self.out.loose = true;
            self.i = end;
        }
    }

    fn array(&mut self, path: Vec<String>, help: &[String], emit: bool) -> Result<Option<Value>, String> {
        let start = self.i;
        self.i += 1;
        let mut strings = Vec::new();
        let mut plain = Vec::new();
        let mut nested = false;
        let mut n = 0;
        loop {
            self.ws();
            if self.b.get(self.i) == Some(&b']') {
                self.i += 1;
                break;
            }
            let item_start = self.i;
            let mut p = path.clone();
            if let Some(last) = p.last_mut() {
                last.push_str(&format!("[{n}]"));
            } else {
                p.push(format!("[{n}]"));
            }
            match self.value(p, false)? {
                None => nested = true,
                Some(Value::Str(s)) => strings.push(s),
                Some(Value::List(..)) | Some(Value::Raw(_)) if self.b[item_start] == b'[' => nested = true,
                Some(_) => plain.push(self.s[item_start..self.i].to_owned()),
            }
            n += 1;
            self.ws();
            match self.b.get(self.i) {
                Some(b',') => {
                    self.i += 1;
                    self.ws();
                    if self.b.get(self.i) == Some(&b']') {
                        self.out.loose = true;
                    }
                }
                Some(b']') => {}
                _ => return Err(self.err("expected , or ]")),
            }
        }
        let literal = &self.s[start..self.i];
        let value = if nested {
            Value::Raw(literal.to_owned())
        } else {
            match (strings.is_empty(), plain.is_empty()) {
                (_, true) => Value::List(strings, true),
                (true, false) => Value::List(plain, false),
                _ => Value::Raw(literal.to_owned()),
            }
        };
        if emit && !path.is_empty() {
            let editable = !matches!(value, Value::Raw(_)) || !literal.contains('\n');
            // Lists of objects are shown as their own settings (`list[0].key`), not as one.
            if !(nested && literal.contains('{')) {
                self.out.settings.push(Setting::new(path, help, value.clone(), start..self.i, editable));
            }
        }
        Ok(Some(value))
    }
}

// ----------------------------------------------------------- properties ---

fn parse_properties(text: &str) -> Parsed {
    let mut parsed = Parsed::default();
    let mut comments: Vec<String> = Vec::new();
    let mut pos = 0;
    while pos < text.len() {
        let line = line_at(text, pos);
        let indent = line.len() - line.trim_start().len();
        let t = line.trim_start();
        let continued = line.len() - line.trim_end_matches('\\').len();
        if t.trim().is_empty() {
            comments.clear();
        } else if t.starts_with('#') || t.starts_with('!') {
            let c = t[1..].strip_prefix(' ').unwrap_or(&t[1..]);
            comments.push(c.trim_end().to_owned());
        } else if continued % 2 == 1 {
            // A value carried on to the next line: left to the text view.
            comments.clear();
            while pos < text.len() && {
                let l = line_at(text, pos);
                (l.len() - l.trim_end_matches('\\').len()) % 2 == 1
            } {
                pos = next_line(text, pos);
            }
            pos = next_line(text, pos);
            continue;
        } else {
            let b = t.as_bytes();
            let mut k = 0;
            while k < b.len() && !matches!(b[k], b'=' | b':' | b' ' | b'\t') {
                if b[k] == b'\\' {
                    k += 1;
                }
                k += 1;
            }
            let mut k = k.min(b.len());
            while !t.is_char_boundary(k) {
                k += 1;
            }
            let key = properties_unescape(&t[..k]);
            let mut v = k;
            while v < b.len() && (b[v] == b' ' || b[v] == b'\t') {
                v += 1;
            }
            if v < b.len() && (b[v] == b'=' || b[v] == b':') {
                v += 1;
                while v < b.len() && (b[v] == b' ' || b[v] == b'\t') {
                    v += 1;
                }
            }
            let start = pos + indent + v;
            let end = pos + line.len();
            let raw = &text[start..end];
            let value = typed(&properties_unescape(raw));
            let help = std::mem::take(&mut comments);
            parsed.settings.push(Setting::new(vec![key], &help, value, start..end, true));
        }
        pos = next_line(text, pos);
    }
    parsed
}

fn put(out: &mut Vec<u16>, c: char) {
    out.extend_from_slice(c.encode_utf16(&mut [0u16; 2]));
}

fn properties_unescape(s: &str) -> String {
    let mut out: Vec<u16> = Vec::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            put(&mut out, c);
            continue;
        }
        match chars.next() {
            Some('n') => put(&mut out, '\n'),
            Some('t') => put(&mut out, '\t'),
            Some('r') => put(&mut out, '\r'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                // Characters past U+FFFF are two \u escapes, joined at the end.
                match u16::from_str_radix(&hex, 16) {
                    Ok(unit) => out.push(unit),
                    Err(_) => out.push(0xFFFD),
                }
            }
            Some(other) => put(&mut out, other),
            None => {}
        }
    }
    String::from_utf16_lossy(&out)
}

/// A properties or YAML plain value as true/false, a number, or text.
fn typed(s: &str) -> Value {
    match s {
        "true" => return Value::Bool(true),
        "false" => return Value::Bool(false),
        _ => {}
    }
    if let Ok(i) = s.parse::<i64>() {
        if !(s.len() > 1 && s.starts_with('0')) && !s.starts_with('+') {
            return Value::Int(i);
        }
    }
    if s.contains('.') && s.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | 'e' | 'E')) {
        if let Ok(f) = s.parse::<f64>() {
            if s.matches('.').count() == 1 {
                return Value::Float(f);
            }
        }
    }
    Value::Str(s.to_owned())
}

// ----------------------------------------------------------------- YAML ---

fn parse_yaml(text: &str) -> Parsed {
    let mut parsed = Parsed::default();
    let mut comments: Vec<String> = Vec::new();
    let mut stack: Vec<(usize, String)> = Vec::new();
    // Lines deeper than this belong to a block scalar or a list being skipped.
    let mut skip_deeper: Option<usize> = None;
    let mut pos = 0;
    while pos < text.len() {
        let line = line_at(text, pos);
        let here = pos;
        pos = next_line(text, pos);
        let t = line.trim();
        let indent = line.len() - line.trim_start_matches(' ').len();
        if let Some(limit) = skip_deeper {
            if t.is_empty() || indent > limit {
                continue;
            }
            skip_deeper = None;
        }
        if t.is_empty() {
            comments.clear();
            continue;
        }
        if let Some(c) = t.strip_prefix('#') {
            comments.push(c.strip_prefix(' ').unwrap_or(c).to_owned());
            continue;
        }
        if t == "---" || t == "..." || t.starts_with('%') {
            stack.clear();
            comments.clear();
            continue;
        }
        while stack.last().is_some_and(|(i, _)| *i >= indent) {
            stack.pop();
        }
        if t.starts_with("- ") || t == "-" {
            // Lists are left to the text view.
            comments.clear();
            skip_deeper = Some(indent);
            continue;
        }
        let body = &line[indent..];
        let (key, after_key) = if body.starts_with('"') || body.starts_with('\'') {
            match quoted(body, 0) {
                Some((k, end)) => (k, end),
                None => continue,
            }
        } else {
            match body.find(": ").or_else(|| body.strip_suffix(':').map(|b| b.len())) {
                Some(colon) => (body[..colon].trim_end().to_owned(), colon),
                None => {
                    comments.clear();
                    // Text carried on from the line above: only the text view can change it.
                    if let Some(last) = parsed.settings.last_mut() {
                        last.editable = false;
                    }
                    continue;
                }
            }
        };
        let rest_from = after_key + body[after_key..].find(':').map_or(body.len() - after_key, |c| c + 1);
        let rest_from = rest_from.min(body.len());
        let rest = &body[rest_from..];
        let lead = rest.len() - rest.trim_start().len();
        let vstart = here + indent + rest_from + lead;
        let value_text = strip_yaml_comment(rest.trim_start());
        let mut help = std::mem::take(&mut comments);
        if let Some(c) = rest.trim_start()[value_text.len()..].trim().strip_prefix('#') {
            help.push(c.trim().to_owned());
        }
        let value_text = value_text.trim_end();
        let mut path: Vec<String> = stack.iter().map(|(_, k)| k.clone()).collect();
        path.push(key.clone());
        if value_text.is_empty() {
            if !help.is_empty() {
                parsed.sections.push((path.join("."), help.join("\n")));
            }
            stack.push((indent, key));
            continue;
        }
        let span = vstart..vstart + value_text.len();
        let first = value_text.as_bytes()[0];
        let (value, editable) = match first {
            b'|' | b'>' => {
                skip_deeper = Some(indent);
                (Value::Raw(value_text.to_owned()), false)
            }
            b'&' | b'*' | b'!' => (Value::Raw(value_text.to_owned()), false),
            b'[' if value_text.len() >= 2 && value_text.ends_with(']') => match yaml_list(value_text) {
                list @ Value::List(..) => (list, true),
                other => (other, true),
            },
            b'{' if value_text.ends_with('}') => (Value::Raw(value_text.to_owned()), true),
            b'{' | b'[' => {
                skip_deeper = Some(indent);
                (Value::Raw(value_text.to_owned()), false)
            }
            b'"' => match quoted(value_text, 0) {
                Some((s, end)) if end == value_text.len() => (Value::Str(s), true),
                _ => {
                    skip_deeper = Some(indent);
                    (Value::Raw(value_text.to_owned()), false)
                }
            },
            b'\'' if value_text.len() >= 2 && value_text.ends_with('\'') => {
                (Value::Str(value_text[1..value_text.len() - 1].replace("''", "'")), true)
            }
            b'\'' => {
                skip_deeper = Some(indent);
                (Value::Raw(value_text.to_owned()), false)
            }
            _ => {
                let lower = value_text.to_ascii_lowercase();
                match lower.as_str() {
                    "true" => (Value::Bool(true), true),
                    "false" => (Value::Bool(false), true),
                    // Many YAML readers take yes/no/on/off as true/false: keep them unquoted.
                    "null" | "~" | "yes" | "no" | "on" | "off" => (Value::Raw(value_text.to_owned()), true),
                    _ => match typed(value_text) {
                        Value::Str(s) => (Value::Str(s), true),
                        other => (other, true),
                    },
                }
            }
        };
        parsed.settings.push(Setting::new(path, &help, value, span, editable));
    }
    parsed
}

/// A YAML value without its ` # comment` (quotes respected).
fn strip_yaml_comment(s: &str) -> &str {
    let b = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    for i in 0..b.len() {
        match quote {
            Some(q) => {
                if b[i] == b'\\' && q == b'"' {
                    escaped = !escaped;
                    continue;
                }
                if b[i] == q && !escaped {
                    quote = None;
                }
                escaped = false;
            }
            None => {
                if (b[i] == b'"' || b[i] == b'\'') && (i == 0) {
                    quote = Some(b[i]);
                } else if b[i] == b'#' && (i == 0 || b[i - 1] == b' ' || b[i - 1] == b'\t') {
                    return &s[..i];
                }
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(p: &'a Parsed, key: &str) -> &'a Setting {
        p.settings.iter().find(|s| s.key() == key).unwrap_or_else(|| panic!("no {key} in {:?}", p.settings.iter().map(|s| s.key()).collect::<Vec<_>>()))
    }

    const FORGE: &str = "#General settings\r\n[general]\r\n\t#How often mobs spawn.\r\n\t#Range: 0 ~ 100\r\n\t#Default: 10\r\n\tspawnRate = 25\r\n\t#Allowed Values: EASY, NORMAL, HARD\r\n\tmode = \"NORMAL\"\r\n\tenabled = true # turn it off to stop\r\n\tratio = 0.5\r\n\tblocked = [\"minecraft:dirt\", \"minecraft:stone\"]\r\n\tnumbers = [\r\n\t\t1,\r\n\t\t2,\r\n\t]\r\n\r\n[general.\"deep table\"]\r\n\tname = 'literal'\r\n";

    #[test]
    fn toml_forge_config() {
        let p = parse(Format::Toml, FORGE).unwrap();
        let rate = find(&p, "general.spawnRate");
        assert_eq!(rate.value, Value::Int(25));
        assert_eq!(rate.help, "How often mobs spawn.");
        assert_eq!(rate.range, Some((Some(0.0), Some(100.0))));
        assert_eq!(rate.default, Some(Value::Int(10)));
        let mode = find(&p, "general.mode");
        assert_eq!(mode.choices, ["EASY", "NORMAL", "HARD"]);
        assert_eq!(find(&p, "general.enabled").help, "turn it off to stop");
        assert_eq!(find(&p, "general.ratio").value, Value::Float(0.5));
        assert_eq!(find(&p, "general.blocked").value, Value::List(vec!["minecraft:dirt".into(), "minecraft:stone".into()], true));
        assert_eq!(find(&p, "general.numbers").value, Value::List(vec!["1".into(), "2".into()], false));
        assert_eq!(find(&p, "general.deep table.name").value, Value::Str("literal".into()));
        assert_eq!(p.sections, [("general".to_owned(), "General settings".to_owned())]);
    }

    #[test]
    fn toml_edits_keep_everything_else() {
        let p = parse(Format::Toml, FORGE).unwrap();
        let t = set(Format::Toml, FORGE, find(&p, "general.spawnRate"), &Value::Int(40));
        let t = {
            let p = parse(Format::Toml, &t).unwrap();
            set(Format::Toml, &t, find(&p, "general.mode"), &Value::Str("HARD \"x\"".into()))
        };
        let t = {
            let p = parse(Format::Toml, &t).unwrap();
            set(Format::Toml, &t, find(&p, "general.numbers"), &Value::List(vec!["3".into()], false))
        };
        assert_eq!(t, FORGE.replace("spawnRate = 25", "spawnRate = 40").replace("mode = \"NORMAL\"", "mode = \"HARD \\\"x\\\"\"").replace("numbers = [\r\n\t\t1,\r\n\t\t2,\r\n\t]", "numbers = [3]"));
        validate(Format::Toml, &t).unwrap();
        let p = parse(Format::Toml, &t).unwrap();
        assert_eq!(find(&p, "general.mode").value, Value::Str("HARD \"x\"".into()));
    }

    #[test]
    fn toml_floats_stay_floats() {
        let text = "speed = 1.5\n";
        let p = parse(Format::Toml, text).unwrap();
        let t = set(Format::Toml, text, &p.settings[0], &Value::Float(2.0));
        assert_eq!(t, "speed = 2.0\n");
        validate(Format::Toml, &t).unwrap();
    }

    #[test]
    fn toml_errors_are_reported() {
        assert!(parse(Format::Toml, "[broken\nx = 1\n").is_err());
        assert!(validate(Format::Toml, "x = 1\nx = 2\n").is_err());
        assert!(parse(Format::Toml, "x = \n").is_err());
    }

    #[test]
    fn toml_array_tables_and_dates() {
        let text = "[[mob]]\nname = \"zombie\"\n[[mob]]\nname = \"skeleton\"\nwhen = 1979-05-27T07:32:00Z\nhex = 0xFF\n";
        let p = parse(Format::Toml, text).unwrap();
        assert_eq!(find(&p, "mob[1].name").value, Value::Str("zombie".into()));
        assert_eq!(find(&p, "mob[2].name").value, Value::Str("skeleton".into()));
        assert_eq!(find(&p, "mob[2].when").value, Value::Raw("1979-05-27T07:32:00Z".into()));
        assert_eq!(find(&p, "mob[2].hex").value, Value::Raw("0xFF".into()));
    }

    const JSONC: &str = "{\n  // Show the overlay\n  \"overlay\": true,\n  \"size\": 12, // pixels\n  \"name\": \"A \\\"b\\\"\",\n  \"nested\": {\n    /* Ticks between checks */\n    \"ticks\": 20.5,\n    \"list\": [\"a\", \"b\"],\n  },\n  \"objs\": [{\"x\": 1}],\n  \"none\": null\n}\n";

    #[test]
    fn json_with_comments() {
        let p = parse(Format::Json, JSONC).unwrap();
        assert!(p.loose);
        assert_eq!(find(&p, "overlay").help, "Show the overlay");
        assert_eq!(find(&p, "size").value, Value::Int(12));
        assert_eq!(find(&p, "size").help, "pixels");
        assert_eq!(find(&p, "name").value, Value::Str("A \"b\"".into()));
        assert_eq!(find(&p, "nested.ticks").help, "Ticks between checks");
        assert_eq!(find(&p, "nested.list").value, Value::List(vec!["a".into(), "b".into()], true));
        assert_eq!(find(&p, "objs[0].x").value, Value::Int(1));
        assert_eq!(find(&p, "none").value, Value::Raw("null".into()));
        let t = set(Format::Json, JSONC, find(&p, "nested.list"), &Value::List(vec!["c\"".into()], true));
        assert!(t.contains("\"list\": [\"c\\\"\"],\n  },"));
        assert!(t.contains("// Show the overlay"));
        let p2 = parse(Format::Json, &t).unwrap();
        assert_eq!(find(&p2, "nested.list").value, Value::List(vec!["c\"".into()], true));
    }

    #[test]
    fn json5() {
        let text = "{\n  // Speed\n  speed: 2.0,\n  'name': 'it is \"x\"',\n  on: true,\n}\n";
        let p = parse(Format::Json, text).unwrap();
        assert!(p.loose);
        assert_eq!(find(&p, "speed").help, "Speed");
        assert_eq!(find(&p, "name").value, Value::Str("it is \"x\"".into()));
        let (t, _) = set_checked(Format::Json, text, find(&p, "name"), &Value::Str("a".into())).unwrap();
        assert_eq!(t, text.replace("'it is \"x\"'", "\"a\""));
        assert!(parse(Format::Json, "{speed 1}").is_err());
    }

    #[test]
    fn strict_json_is_checked() {
        let text = "{\"a\": 1, \"b\": [1, 2]}";
        let p = parse(Format::Json, text).unwrap();
        assert!(!p.loose);
        let t = set(Format::Json, text, find(&p, "a"), &Value::Float(2.25));
        assert_eq!(t, "{\"a\": 2.25, \"b\": [1, 2]}");
        validate(Format::Json, &t).unwrap();
        assert!(parse(Format::Json, "{\"a\": }").is_err());
    }

    const PROPS: &str = "# The port\r\nport=25565\r\nname = My\\ server\r\n\r\n! old style\r\nratio: 0.25\r\nmulti=a\\\r\n  b\r\nflag=true\r\n";

    #[test]
    fn properties() {
        let p = parse(Format::Properties, PROPS).unwrap();
        assert_eq!(find(&p, "port").value, Value::Int(25565));
        assert_eq!(find(&p, "port").help, "The port");
        assert_eq!(find(&p, "name").value, Value::Str("My server".into()));
        assert_eq!(find(&p, "ratio").value, Value::Float(0.25));
        assert_eq!(find(&p, "ratio").help, "old style");
        assert_eq!(find(&p, "flag").value, Value::Bool(true));
        assert!(p.settings.iter().all(|s| s.key() != "multi"));
        let t = set(Format::Properties, PROPS, find(&p, "name"), &Value::Str(" new\\name".into()));
        assert!(t.contains("name = \\ new\\\\name\r\n"));
        assert!(t.contains("multi=a\\\r\n  b\r\n"));
    }

    const YAML: &str = "# Server bits\nserver:\n  # How many\n  max: 10\n  name: \"Hello: world\"\n  plain: just text # note\n  ratio: 1.5\n  tags: [a, \"b c\"]\n  block: |\n    line one\n    key: not a setting\n  list:\n    - one\n    - two\nenabled: yes\nonoff: false\n";

    #[test]
    fn yaml() {
        let p = parse(Format::Yaml, YAML).unwrap();
        assert_eq!(find(&p, "server.max").value, Value::Int(10));
        assert_eq!(find(&p, "server.max").help, "How many");
        assert_eq!(find(&p, "server.name").value, Value::Str("Hello: world".into()));
        assert_eq!(find(&p, "server.plain").value, Value::Str("just text".into()));
        assert_eq!(find(&p, "server.plain").help, "note");
        assert_eq!(find(&p, "server.tags").value, Value::List(vec!["a".into(), "b c".into()], false));
        assert!(!find(&p, "server.block").editable);
        assert!(p.settings.iter().all(|s| s.key() != "server.block.key" && s.key() != "key"));
        assert_eq!(find(&p, "enabled").value, Value::Raw("yes".into()));
        assert_eq!(find(&p, "onoff").value, Value::Bool(false));
        assert_eq!(p.sections, [("server".to_owned(), "Server bits".to_owned())]);
        let t = set(Format::Yaml, YAML, find(&p, "server.plain"), &Value::Str("a: b".into()));
        assert!(t.contains("  plain: \"a: b\" # note\n"));
        let t = set(Format::Yaml, &t, find(&parse(Format::Yaml, &t).unwrap(), "server.max"), &Value::Int(12));
        assert!(t.contains("  max: 12\n"));
        assert_eq!(find(&parse(Format::Yaml, &t).unwrap(), "server.plain").value, Value::Str("a: b".into()));
    }

    #[test]
    fn yaml_lists_keep_their_types() {
        let text = "a: [1, 2]\nb: [\"1\", \"2\"]\nc: [x, y]\nd: 'it''s # fine'\ne: one\n  two\n";
        let p = parse(Format::Yaml, text).unwrap();
        let edit = |key: &str, items: &[&str]| {
            let s = find(&p, key);
            let Value::List(_, quoted) = &s.value else { panic!("{key} isn't a list") };
            set_checked(Format::Yaml, text, s, &Value::List(items.iter().map(|i| i.to_string()).collect(), *quoted)).unwrap().0
        };
        assert!(edit("a", &["3"]).starts_with("a: [3]\n"));
        assert!(edit("b", &["3"]).contains("b: [\"3\"]\n"));
        assert!(edit("c", &["x", "z: 1"]).contains("c: [x, \"z: 1\"]\n"));
        assert!(!find(&p, "e").editable);
    }

    #[test]
    fn defaults_keep_the_settings_type() {
        let text = "#Default: NORMAL\nmode = \"HARD\"\n#Default: 1\nspeed = 2.5\n#Default: 5 blocks\nreach = 7\n";
        let p = parse(Format::Toml, text).unwrap();
        assert!(matches!(&find(&p, "mode").default, Some(Value::Str(s)) if s == "NORMAL"));
        assert!(matches!(find(&p, "speed").default, Some(Value::Float(_))));
        assert_eq!(find(&p, "reach").default, None);
        assert_eq!(find(&p, "reach").help, "Default: 5 blocks");
    }

    #[test]
    fn other_wordings_of_the_comments() {
        let text = "#Default Value: true\non = false\n# Valid Values: [ENABLED, OFF]\nmode = \"OFF\"\n#Range: -Infinity ~ Infinity\nx = 1.0\n";
        let p = parse(Format::Toml, text).unwrap();
        assert_eq!(find(&p, "on").default, Some(Value::Bool(true)));
        assert_eq!(find(&p, "mode").choices, ["ENABLED", "OFF"]);
        assert_eq!((find(&p, "x").range, find(&p, "x").help.as_str()), (None, ""));
    }

    #[test]
    fn an_edit_that_would_spill_over_is_refused() {
        let text = "a = 1\nb = 2\n";
        let p = parse(Format::Toml, text).unwrap();
        assert!(set_checked(Format::Toml, text, &p.settings[0], &Value::Raw("1\nc = 3".into())).is_err());
        assert_eq!(set_checked(Format::Toml, text, &p.settings[0], &Value::Int(9)).unwrap().0, "a = 9\nb = 2\n");
    }

    #[test]
    fn odd_text_never_panics() {
        let samples = [
            "ключ = 1", "\"é", "é: ü", "a = \"\\", "a = [1, [", "a = \"\"\"x", "\\é=ü", "{\"a\": \"\\uD83D\\u0041\"}", "{\"é\": [", "{\"a\": \"\\", "- a: 1", "a: 'x", "a: [", "[", "[[", "=", ":", "\u{feff}",
            "a=\\", "/*", "{/*é", "a: |", "\r\n\r", "a = {b = 1", "a = 'é",
        ];
        for s in samples {
            for f in [Format::Toml, Format::Json, Format::Properties, Format::Yaml, Format::Text] {
                if let Ok(p) = parse(f, s) {
                    for setting in &p.settings {
                        assert!(s.get(setting.span.clone()).is_some(), "{f:?} {s:?}");
                    }
                }
                let _ = validate(f, s);
            }
        }
    }

    #[test]
    fn properties_past_ascii() {
        let text = "name=\\u00e9\n";
        let p = parse(Format::Properties, text).unwrap();
        assert_eq!(p.settings[0].value, Value::Str("é".into()));
        let (t, after) = set_checked(Format::Properties, text, &p.settings[0], &Value::Str("ü😀".into())).unwrap();
        assert!(t.is_ascii());
        assert_eq!(after.settings[0].value, Value::Str("ü😀".into()));
    }

    #[test]
    fn byte_order_mark() {
        let text = "\u{feff}a = 1\n";
        let p = parse(Format::Toml, text).unwrap();
        let t = set(Format::Toml, text, &p.settings[0], &Value::Int(2));
        assert_eq!(t, "\u{feff}a = 2\n");
        validate(Format::Toml, &t).unwrap();
    }

    #[test]
    fn formats_from_names() {
        assert_eq!(Format::from_name("create-server.toml"), Some(Format::Toml));
        assert_eq!(Format::from_name("x.JSON"), Some(Format::Json));
        assert_eq!(Format::from_name("a.json5"), Some(Format::Json));
        assert_eq!(Format::from_name("map.png"), None);
        assert_eq!(Format::from_name("noext"), None);
    }

    #[test]
    fn deep_nesting_is_refused() {
        const N: usize = 200_000;
        let json = ["[".repeat(N), "{\"a\":".repeat(N), "[{a:".repeat(N), format!("{}{}", "[".repeat(N), "]".repeat(N))];
        for text in &json {
            assert!(parse(Format::Json, text).unwrap_err().contains(TOO_DEEP));
            assert!(validate(Format::Json, text).is_err());
        }
        let toml = [
            format!("a = {}{}\n", "[".repeat(N), "]".repeat(N)),
            format!("a = {}1{}\n", "{b=".repeat(N), "}".repeat(N)),
            format!("a = {}", "[".repeat(N)),
        ];
        for text in &toml {
            assert!(parse(Format::Toml, text).unwrap_err().contains(TOO_DEEP));
            assert!(validate(Format::Toml, text).is_err());
        }
        // Nothing else recurses: these only have to come back.
        for text in ["[".repeat(N), "{\"a\":".repeat(N), format!("a: {}{}\n", "[".repeat(N), "]".repeat(N)), format!("#Default: {}\na = 1\n", "[".repeat(N))] {
            for f in [Format::Toml, Format::Properties, Format::Yaml, Format::Text] {
                let _ = parse(f, &text);
                let _ = validate(f, &text);
            }
        }
        // Dotted keys nest only inside the `toml` crate, which has its own limit.
        for text in [format!("{}a = 1\n", "a.".repeat(N)), format!("[{}a]\n", "a.".repeat(N))] {
            assert!(validate(Format::Toml, &text).is_err());
        }
    }

    #[test]
    fn nesting_under_the_limit_still_reads() {
        let n = MAX_DEPTH;
        let arrays = format!("{}{}", "[".repeat(n), "]".repeat(n));
        parse(Format::Json, &arrays).unwrap();
        let objects = format!("{}1{}", "{\"a\":".repeat(n), "}".repeat(n));
        assert_eq!(parse(Format::Json, &objects).unwrap().settings[0].path.len(), n);
        parse(Format::Toml, &format!("a = {arrays}\n")).unwrap();
        // One more is too many.
        assert!(parse(Format::Json, &format!("[{arrays}]")).is_err());
        assert!(parse(Format::Toml, &format!("a = [{arrays}]\n")).is_err());
        // The limit is on depth, not on how many there are.
        parse(Format::Json, &format!("[{}]", "[1],{},".repeat(n * 2))).unwrap();
    }

    /// Parsing may fail, but never panics, and every span can be cut out.
    fn survives(text: &str) {
        for f in [Format::Toml, Format::Json, Format::Properties, Format::Yaml, Format::Text] {
            if let Ok(p) = parse(f, text) {
                for setting in &p.settings {
                    assert!(text.get(setting.span.clone()).is_some(), "{f:?} {text:?}");
                }
            }
            let _ = validate(f, text);
        }
    }

    #[test]
    fn unfinished_and_multibyte_text_never_panics() {
        for text in ["/*a€", "/*", "/", "\"\\", "\"\\u12", "'€", "\u{feff}", "{\"a\": 1 /*é", "[/*😀"] {
            survives(text);
        }
        for c in ["é", "€", "😀"] {
            for before in ["/*", "// ", "# ", "\"", "'", "\"\\", "\"\\u", "{", "{a", "{\"", "a = ", "a = \"", "a = \"\"\"", "a: ", "a=\\", ""] {
                survives(&format!("{before}{c}"));
                survives(&format!("{before}a{c}"));
            }
        }
    }

    #[test]
    fn cut_and_spoiled_samples_never_panic() {
        let json5 = "{\n  // Speed €\n  speed: 2.0,\n  'name': 'é \\u00e9 \\\"x\\\"',\n  /* é */ on: true,\n}\n";
        for sample in [FORGE, JSONC, json5, PROPS, YAML, "\u{feff}a = \"\"\"é\n€\"\"\"\n"] {
            for cut in (0..=sample.len()).filter(|&i| sample.is_char_boundary(i)) {
                let head = &sample[..cut];
                survives(head);
                for tail in ["€", "\"", "/*", "["] {
                    survives(&format!("{head}{tail}"));
                }
            }
        }
    }
}
