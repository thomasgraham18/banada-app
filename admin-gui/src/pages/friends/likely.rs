//! "Likely why", under a report or a failed install: only from facts that came
//! with it (the error, the PC's free space, lines in the diagnostics), and
//! nothing at all when they don't say.

use banada_core::pc::{Level, PcInfo};

/// Where the answer comes from, for the line beside the heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Error,
    Pc,
    Log,
}

impl From {
    pub fn words(self) -> &'static str {
        match self {
            From::Error => "From the error",
            From::Pc => "From their PC",
            From::Log => "From their log",
        }
    }
}

/// `failed`: the error of a failed install, update, repair or download.
/// `log`: the diagnostics sent with a report (empty without one). `t`: when.
pub fn why(failed: Option<&str>, pc: Option<&PcInfo>, log: &str, t: u64) -> Option<(From, String)> {
    let error = failed.unwrap_or_default().to_lowercase();
    let log = log.to_lowercase();
    let either = |words: &str| error.contains(words) || log.contains(words);
    let from = |words: &str| if error.contains(words) { From::Error } else { From::Log };

    // A nearly full disk explains a failed write, and only that: the PC check
    // calls it a problem under 5 GB. "While copying files" is what Banada says
    // of any write that failed.
    let writing = ["disk is full", "disk space", "not enough space", "os error 112"].iter().any(|w| either(w));
    if writing {
        let full = pc.and_then(|pc| {
            let found = pc.check(t, None);
            found.into_iter().find(|f| f.level == Level::Problem && f.what.starts_with("Disk ") && f.have.contains(" free of "))
        });
        if let Some(disk) = full {
            return Some((From::Pc, format!("{} {}.", disk.what, disk.have)));
        }
    }
    for words in ["there is not enough space on the disk", "os error 112", "the disk is full"] {
        if either(words) {
            return Some((from(words), "Their disk was full.".to_owned()));
        }
    }
    let known = [
        ("being used by another", "A file was in use: the game or another program was still open."),
        ("os error 32", "A file was in use: the game or another program was still open."),
        ("wouldn't let banada change", "Windows refused to let Banada change the files: a protected folder, or the game still open."),
        ("unsupportedclassversionerror", "The game needs a newer Java than the one it ran with."),
        ("outofmemoryerror", "The game ran out of memory."),
    ];
    if let Some((words, why)) = known.iter().find(|(w, _)| either(w)) {
        return Some((from(words), (*why).to_owned()));
    }
    // These are only true of the failure itself: an old line in a log would
    // mislead.
    let of_the_error = [
        ("couldn't reach the server", "Their PC couldn\u{2019}t reach your site."),
        ("arrived damaged", "A download arrived damaged."),
        ("isn't approved", "Their PC isn\u{2019}t let in yet."),
        ("needs a newer version of banada", "Their Banada is too old for this pack."),
    ];
    of_the_error.iter().find(|(w, _)| error.contains(w)).map(|(_, why)| (From::Error, (*why).to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::pc::Disk;

    fn pc(free_mb: u64) -> PcInfo {
        PcInfo { disks: vec![Disk { name: "C:".into(), free_mb, total_mb: 500_000, ..Disk::default() }], ..PcInfo::default() }
    }

    #[test]
    fn only_what_the_report_shows_is_said() {
        let copying = "Something went wrong while copying files. Make sure you have enough free disk space, then try again.";
        let (from, words) = why(Some(copying), Some(&pc(2000)), "", 0).unwrap();
        assert!(from == From::Pc && words.starts_with("Disk C: ") && words.contains("free of"), "{words}");
        // The same error with room to spare: not clear, so nothing.
        assert_eq!(why(Some(copying), Some(&pc(200_000)), "", 0), None);
        assert_eq!(why(Some(copying), None, "", 0), None);
        // A full disk that nothing failed over isn't why.
        assert_eq!(why(None, Some(&pc(100)), "all fine", 0), None);
        assert_eq!(why(Some("The disk is full."), None, "", 0), Some((From::Error, "Their disk was full.".to_owned())));
        let busy = "A file is being used by another program. Close the game (and anything else using it) and try again.";
        assert_eq!(why(Some(busy), None, "", 0).unwrap().0, From::Error);
        let java = why(None, None, "12:00 ERROR java.lang.UnsupportedClassVersionError: x", 0).unwrap();
        assert_eq!(java.0, From::Log);
        assert_eq!(why(None, None, "12:00 INFO Banada couldn't reach the server", 0), None);
        assert!(why(Some("Banada couldn't reach the server."), None, "", 0).is_some());
        assert_eq!(why(Some("Cancelled. Nothing was changed."), Some(&pc(100)), "", 0), None);
    }
}
