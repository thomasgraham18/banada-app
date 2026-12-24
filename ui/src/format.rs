//! Small text helpers every screen shares, so sizes and counts read the
//! same everywhere.

/// "1 pack", "3 packs".
pub fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("{n} {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// "1,285", "1,285,000".
pub fn thousands(n: u32) -> String {
    if n < 1000 { n.to_string() } else { format!("{},{:03}", thousands(n / 1000), n % 1000) }
}

/// A byte count for people: "512 B", "1.5 KB", "20.3 MB", "1.25 GB".
pub fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} B")
    } else if b < KB * KB {
        format!("{:.1} KB", b / KB)
    } else if b < KB * KB * KB {
        format!("{:.1} MB", b / (KB * KB))
    } else {
        format!("{:.2} GB", b / (KB * KB * KB))
    }
}

/// A size where the decimals say nothing: "61 GB", "1.1 TB", "1.2 GB".
/// Smaller than a gigabyte it reads like `human_size`.
pub fn round_size(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let gb = bytes as f64 / GB;
    if gb < 1.0 {
        human_size(bytes)
    } else if gb < 999.5 {
        let digits = usize::from(gb < 9.95 && gb.fract() > 0.05 && gb.fract() < 0.95);
        format!("{gb:.digits$} GB")
    } else {
        format!("{:.1} TB", gb / 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_counts() {
        assert_eq!(plural(1, "file"), "1 file");
        assert_eq!(plural(2, "file"), "2 files");
        assert_eq!([0, 999, 1_000, 1_285, 1_285_000].map(thousands), ["0", "999", "1,000", "1,285", "1,285,000"]);
        assert_eq!(thousands(u32::MAX), "4,294,967,295");
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(3 * 1024 * 1024), "3.0 MB");
        let gb = |n: f64| round_size((n * 1024.0 * 1024.0 * 1024.0) as u64);
        assert_eq!([0.5, 1.19, 4.0, 9.98, 61.0, 1102.0].map(gb), ["512.0 MB", "1.2 GB", "4 GB", "10 GB", "61 GB", "1.1 TB"]);
    }
}
