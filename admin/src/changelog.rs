//! The repository's `CHANGELOG.md`, for the release history Admin shows.

use std::{fs, io::Read, path::Path};

/// Far more than the file will be for years.
const MAX_FILE: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub version: String,
    pub date: String,
    /// Everything under its heading, without the HTML comments.
    pub body: String,
}

impl Version {
    /// The first entry on one line, without the Markdown marks.
    pub fn first_line(&self) -> String {
        blocks(&self.body).into_iter().find(|b| !b.heading).map(|b| b.words).unwrap_or_default()
    }
}

/// A piece of a version's text: a heading ("Added"), a list entry or a
/// paragraph, its wrapped lines joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub heading: bool,
    pub bullet: bool,
    pub words: String,
}

pub fn blocks(body: &str) -> Vec<Block> {
    let mut all: Vec<Block> = Vec::new();
    let mut joins = false;
    for line in body.lines() {
        let line = line.trim();
        let plain = |words: &str| words.replace("**", "").replace('`', "");
        if line.is_empty() {
            joins = false;
        } else if line.starts_with('#') {
            all.push(Block { heading: true, bullet: false, words: plain(line.trim_start_matches('#').trim()) });
            joins = false;
        } else if let Some(entry) = line.strip_prefix("- ") {
            all.push(Block { heading: false, bullet: true, words: plain(entry) });
            joins = true;
        } else if let Some(last) = all.last_mut().filter(|_| joins) {
            last.words.push(' ');
            last.words.push_str(&plain(line));
        } else {
            all.push(Block { heading: false, bullet: false, words: plain(line) });
            joins = true;
        }
    }
    all
}

/// `## [x.y.z] - date`; anything else is not a release.
fn heading(line: &str) -> Option<(&str, &str)> {
    let (version, rest) = line.strip_prefix("## [")?.split_once(']')?;
    let numbers: Vec<&str> = version.split('.').collect();
    let number = |n: &&str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let date = rest.trim().strip_prefix('-')?.trim();
    (numbers.len() == 3 && numbers.iter().all(number) && !date.is_empty()).then_some((version, date))
}

/// The released versions, newest first. `[Unreleased]` and the introduction are
/// left out.
pub fn parse(text: &str) -> Vec<Version> {
    let mut all: Vec<Version> = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.starts_with("## ") {
            let found = heading(line.trim_end());
            inside = found.is_some();
            if let Some((version, date)) = found {
                all.push(Version { version: version.to_owned(), date: date.to_owned(), body: String::new() });
            }
        } else if let Some(last) = all.last_mut().filter(|_| inside && !line.starts_with("<!--")) {
            last.body.push_str(line);
            last.body.push('\n');
        }
    }
    for v in &mut all {
        v.body = v.body.trim().to_owned();
    }
    all.sort_by_cached_key(|v| std::cmp::Reverse(v.version.split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u64>>()));
    all
}

/// The history of the repository at `repo`.
pub fn read(repo: &Path) -> Result<Vec<Version>, String> {
    let mut text = String::new();
    fs::File::open(repo.join("CHANGELOG.md"))
        .and_then(|f| f.take(MAX_FILE).read_to_string(&mut text))
        .map_err(|e| format!("Can\u{2019}t read CHANGELOG.md: {e}"))?;
    Ok(parse(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releases_are_read_newest_first_from_their_headings() {
        let text = "# Changelog\r\n\r\n## [Unreleased]\r\n- Not out\r\n\r\n## [0.9.0] - 2026-01-02\r\n\r\n\
            <!-- release: big -->\r\n### Added\r\n- **A thing:** with `marks`,\r\n  over two lines.\r\n- Another\r\n\r\n\
            ## [0.10.0] - 2026-02-03\r\nWords.\r\n## [bad] - 2026-01-01\r\n- Lost\r\n## [0.8.0]\r\n- No date\r\n";
        let all = parse(text);
        let heads: Vec<_> = all.iter().map(|v| (v.version.as_str(), v.date.as_str())).collect();
        assert_eq!(heads, [("0.10.0", "2026-02-03"), ("0.9.0", "2026-01-02")]);
        assert_eq!(all[0].body, "Words.");
        assert_eq!(all[1].first_line(), "A thing: with marks, over two lines.");
        assert_eq!(blocks(&all[1].body).len(), 3);
        assert!(!all[1].body.contains("release: big"));
        assert_eq!(parse(""), []);
    }

    #[test]
    fn a_missing_changelog_is_said() {
        assert!(read(Path::new("/nowhere/at/all")).is_err());
    }
}
