//! "Copy diagnostics" (Settings): a short text a friend can paste to the
//! person who runs the server when something goes wrong. It holds the app
//! version, Windows version, how Banada is installed, its own folders, how
//! the last server check went, and the last few errors. Paths outside
//! Banada's own folders are replaced by `<path>`, so it never shows where
//! someone keeps their games or documents.

use std::path::Path;

/// Everything the text is made from (kept separate so it can be tested).
pub struct Facts<'a> {
    pub version: &'a str,
    pub windows: String,
    pub copy: &'a str,
    pub data_dir: Option<&'a Path>,
    pub server: &'a str,
    pub content: String,
    pub updates: String,
    pub errors: Vec<String>,
}

pub fn report(f: &Facts) -> String {
    let data = f
        .data_dir
        .map_or_else(|| "not available".to_owned(), |d| d.display().to_string());
    let mut out = format!(
        "Banada diagnostics\r\n\
         Version: {}\r\n\
         Windows: {}\r\n\
         Copy: {}\r\n\
         Data folder: {data}\r\n\
         Server: {}\r\n\
         Content: {}\r\n\
         App updates: {}\r\n\
         Recent errors:",
        f.version, f.windows, f.copy, f.server, f.content, f.updates
    );
    if f.errors.is_empty() {
        out.push_str(" none\r\n");
    } else {
        out.push_str("\r\n");
        for e in &f.errors {
            out.push_str(&format!("  {}\r\n", redact(e, f.data_dir)));
        }
    }
    out
}

/// Replace every Windows path (`C:\...`, `\\server\...`) that isn't inside
/// `keep` with `<path>`. A path ends at a quote, a backtick or the end of the
/// text; a space ends it too unless what follows still looks like a folder.
pub fn redact(text: &str, keep: Option<&Path>) -> String {
    let keep = keep.map(|k| k.display().to_string().to_lowercase());
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let drive = i + 2 < chars.len()
            && chars[i].is_ascii_alphabetic()
            && chars[i + 1] == ':'
            && (chars[i + 2] == '\\' || chars[i + 2] == '/')
            && (i == 0 || !chars[i - 1].is_ascii_alphanumeric());
        let unc = i + 1 < chars.len() && chars[i] == '\\' && chars[i + 1] == '\\';
        if !(drive || unc) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let start = i;
        let stop = |c: char| {
            matches!(
                c,
                '"' | '\'' | '`' | '\r' | '\n' | ')' | ']' | '>' | ',' | ';'
            )
        };
        while i < chars.len() && !stop(chars[i]) {
            if chars[i] == ' ' {
                // "My Games\Skyrim": the next word still has a folder in it.
                let next: String = chars[i + 1..]
                    .iter()
                    .take_while(|c| **c != ' ' && !stop(**c))
                    .collect();
                if !next.contains(['\\', '/']) {
                    break;
                }
            }
            i += 1;
        }
        let path: String = chars[start..i].iter().collect();
        let path = path.trim_end_matches(['.', ':', ' ']);
        let rest_start = start + path.chars().count();
        i = rest_start;
        // Inside: the folder itself, or below it (not "BanadaMods2").
        let inside = keep.as_ref().is_some_and(|k| {
            let p = path.to_lowercase();
            p == *k
                || p.strip_prefix(k.as_str())
                    .is_some_and(|rest| rest.starts_with(['\\', '/']))
        });
        out.push_str(if inside { path } else { "<path>" });
    }
    out
}

/// `redact`, strict, for the log that is sent by itself: a name may hold
/// spaces, commas or brackets, so everything from a path's start goes, up to
/// the first character no Windows name can have (`:` before the reason, a
/// quote) or the end of the line.
pub fn redact_all(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let letter_colon =
        |i: usize| i + 1 < chars.len() && chars[i].is_ascii_alphabetic() && chars[i + 1] == ':';
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let drive = letter_colon(i)
            && matches!(chars.get(i + 2), Some('\\' | '/'))
            && (i == 0 || !chars[i - 1].is_ascii_alphanumeric());
        let unc = chars[i] == '\\' && chars.get(i + 1) == Some(&'\\');
        if !(drive || unc) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        // The drive's own colon, also in `\\?\C:\`, doesn't end it.
        let mut at = i;
        while at < chars.len() && matches!(chars[at], '\\' | '?' | '.') {
            at += 1;
        }
        i = if letter_colon(at) { at + 2 } else { at };
        while i < chars.len()
            && !matches!(
                chars[i],
                ':' | '"' | '|' | '<' | '>' | '*' | '?' | '\r' | '\n'
            )
        {
            i += 1;
        }
        out.push_str("<path>");
    }
    out
}

/// "Windows 11 24H2 (build 26200)", from the registry; "Windows" if it can't be read.
pub fn windows_version() -> String {
    let read = |name: &str| registry_string(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", name);
    let build = read("CurrentBuild").unwrap_or_default();
    // Windows 11 still says "Windows 10" in ProductName; the build tells them apart.
    let major = match build.parse::<u32>() {
        Ok(b) if b >= 22000 => "Windows 11",
        Ok(_) => "Windows 10",
        Err(_) => "Windows",
    };
    match (read("DisplayVersion"), build.is_empty()) {
        (Some(v), false) => format!("{major} {v} (build {build})"),
        (None, false) => format!("{major} (build {build})"),
        _ => major.to_owned(),
    }
}

/// A text value under HKEY_LOCAL_MACHINE.
#[cfg(windows)]
pub(super) fn registry_string(key: &str, name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (key, name) = (wide(key), wide(name));
    let mut buf = [0u16; 256];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: both names are NUL-terminated; `buf` is `size` bytes long.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let len = (size as usize / 2).saturating_sub(1).min(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]).trim().to_owned())
}

#[cfg(not(windows))]
pub(super) fn registry_string(_key: &str, _name: &str) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_outside_banadas_folders_are_hidden() {
        let data = Path::new(r"C:\Users\Sam\AppData\Local\BanadaMods");
        let text = r#"could not write "D:\Games\Skyrim\Data\mod.esp": access denied; see C:\Users\Sam\AppData\Local\BanadaMods\logs\banada.log."#;
        assert_eq!(
            redact(text, Some(data)),
            r#"could not write "<path>": access denied; see C:\Users\Sam\AppData\Local\BanadaMods\logs\banada.log."#
        );
        assert_eq!(
            redact(r"copy failed at \\nas\share\x.zip", Some(data)),
            "copy failed at <path>"
        );
        assert_eq!(
            redact(r"in C:\Users\Sam\My Games\Skyrim\a.ini now", None),
            "in <path> now"
        );
        assert_eq!(
            redact(r"C:\Users\Sam\AppData\Local\BanadaMods2\x", Some(data)),
            "<path>"
        );
        // Not paths: left alone.
        assert_eq!(
            redact("HTTP 404 at 10:30: nothing", Some(data)),
            "HTTP 404 at 10:30: nothing"
        );
    }

    #[test]
    fn what_is_sent_keeps_no_part_of_a_path() {
        for (line, sent) in [
            (
                r"C:\Users\Sam\My Secret Diary.txt: denied",
                "<path>: denied",
            ),
            (r"C:\Users\Sam O'Brien\Desktop\x.txt", "<path>"),
            (r"C:\Games (old)\Sam\x.txt, gone", "<path>"),
            (r"Saved to D:\My Stuff.", "Saved to <path>"),
            (
                r#"can't open "D:\a b\c.txt" now"#,
                r#"can't open "<path>" now"#,
            ),
            (r"\\?\C:\Users\Sam\a: busy", "<path>: busy"),
            (
                r#"Os { path: "C:\\Users\\Sam\\x" }"#,
                r#"Os { path: "<path>" }"#,
            ),
            ("HTTP 404 at 10:30: nothing", "HTTP 404 at 10:30: nothing"),
        ] {
            assert_eq!(redact_all(line), sent, "{line}");
        }
    }

    #[test]
    fn the_report_has_every_fact_and_no_foreign_paths() {
        let data = Path::new(r"C:\Users\Sam\AppData\Local\BanadaMods");
        let text = report(&Facts {
            version: "0.3.0",
            windows: "Windows 11 24H2 (build 26200)".into(),
            copy: "Installed",
            data_dir: Some(data),
            server: "https://banadaapp.thomasg.ca",
            content: "Checked for new content at 10:30.".into(),
            updates: "Up to date".into(),
            errors: vec![
                r"14:02:11 couldn't install: E:\Steam\steamapps\common\Civ\x.dll is in use".into(),
            ],
        });
        for part in [
            "Version: 0.3.0",
            "Windows 11",
            "Copy: Installed",
            r"BanadaMods",
            "Checked for new content",
            "<path> is in use",
        ] {
            assert!(text.contains(part), "missing {part}:\n{text}");
        }
        assert!(!text.contains(r"E:\Steam"));
        assert!(windows_version().starts_with("Windows"));
    }
}
