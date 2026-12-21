//! A short description of a player's PC, and what in it may cause trouble.
//!
//! The app gathers one (`client/src/services/pc.rs`) for its "Check my PC"
//! page, and sends it to Banada's own site with a report, a failed install
//! or a help request, so the owner needn't ask "what graphics card do you
//! have?". The admin's Inbox shows it with the same findings (`check`).
//!
//! It holds hardware and version facts only: no names, serial numbers,
//! paths or lists of programs.

use serde::{Deserialize, Serialize};

/// Free space under this is a problem / worth a warning.
const DISK_LOW_MB: u64 = 5 * 1024;
const DISK_TIGHT_MB: u64 = 15 * 1024;
/// A PC sold with 8 GB reports a little less, so "under 8 GB" is under this.
const MEMORY_LOW_MB: u64 = 7 * 1024;
/// A graphics driver older than this is worth updating.
const DRIVER_OLD_DAYS: u64 = 365;
/// Windows' stand-in when a card has no driver of its own.
const BASIC_DRIVER: &str = "Microsoft Basic Display";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PcInfo {
    /// "Windows 11 24H2 (build 26200)".
    pub windows: String,
    /// Installed memory; 0 = unknown.
    pub memory_mb: u64,
    pub graphics: Vec<Graphics>,
    /// The PC's drives: Windows' own first, then the ones Banada and its packs use.
    pub disks: Vec<Disk>,
    /// Versions of the Javas found, newest first ("25.0.5").
    pub java: Vec<String>,
    /// Prism Launcher is here, and gets the right Java by itself.
    pub prism_gets_java: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Graphics {
    pub name: String,
    pub driver: String,
    /// "2026-09-17".
    pub driver_date: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Disk {
    /// "C:".
    pub name: String,
    pub free_mb: u64,
    pub total_mb: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Fine,
    /// Worth doing something about.
    Warning,
    /// Likely the reason something doesn't work.
    Problem,
}

/// What the player can do about a finding (the app turns it into a button).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    NvidiaDriver,
    AmdDriver,
    IntelDriver,
    WindowsUpdate,
    FreeSpace,
}

/// One checked thing, in plain words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub level: Level,
    /// "Graphics", "Disk C:", ...
    pub what: String,
    /// "NVIDIA GeForce RTX 4070, driver from 2026-09-17".
    pub have: String,
    /// What it means, when it isn't fine.
    pub advice: String,
    pub fix: Option<Fix>,
}

impl PcInfo {
    /// Safe to store and show, whatever was sent: short plain text, short lists.
    pub fn cleaned(mut self) -> Self {
        fn text(s: &mut String) {
            *s = s.chars().filter(|c| !c.is_control()).take(80).collect::<String>().trim().to_owned();
        }
        text(&mut self.windows);
        self.graphics.truncate(4);
        for g in &mut self.graphics {
            text(&mut g.name);
            text(&mut g.driver);
            g.driver_date = g.driver_date.take().filter(|d| parse_date(d).is_some());
        }
        self.disks.truncate(8);
        self.disks.iter_mut().for_each(|d| text(&mut d.name));
        self.java.truncate(8);
        self.java.iter_mut().for_each(text);
        self
    }

    /// Everything checked, in the order shown. `now` is seconds since 1970
    /// (for a driver's age). `needs_java`: the major version the player's
    /// Minecraft pack needs, if known.
    pub fn check(&self, now: u64, needs_java: Option<u32>) -> Vec<Finding> {
        let mut out = Vec::new();
        let mut add = |level, what: &str, have: String, advice: &str, fix| {
            out.push(Finding { level, what: what.to_owned(), have, advice: advice.to_owned(), fix });
        };

        if !self.windows.is_empty() {
            let old = self.windows.starts_with("Windows 10");
            let advice = if old { "Microsoft no longer updates Windows 10. Games still run, but moving to Windows 11 is safer." } else { "" };
            // Nothing is broken by it, so it isn't counted as something to fix.
            add(Level::Fine, "Windows", self.windows.clone(), advice, None);
        }
        if self.memory_mb > 0 {
            let have = format!("{} GB", (self.memory_mb as f64 / 1024.0).round());
            if self.memory_mb < MEMORY_LOW_MB {
                add(Level::Warning, "Memory", have, "That's little for modded games. Close your browser and other programs before you play.", None);
            } else {
                add(Level::Fine, "Memory", have, "", None);
            }
        }
        for g in &self.graphics {
            let have = match &g.driver_date {
                Some(date) => format!("{}, driver from {date}", g.name),
                None => g.name.clone(),
            };
            let age = g.driver_date.as_deref().and_then(parse_date).map(|d| (now / 86_400).saturating_sub(d));
            if g.name.starts_with(BASIC_DRIVER) {
                let advice = "Your graphics card has no driver of its own, so games will be very slow or won't start. Windows Update usually finds it.";
                add(Level::Problem, "Graphics", have, advice, Some(Fix::WindowsUpdate));
            } else if age.is_some_and(|days| days > DRIVER_OLD_DAYS) {
                let advice = "This driver is over a year old. A newer one can fix crashes and flickering in games.";
                add(Level::Warning, "Graphics", have, advice, Some(driver_fix(&g.name)));
            } else {
                add(Level::Fine, "Graphics", have, "", None);
            }
        }
        for d in &self.disks {
            let have = format!("{} free of {}", gigabytes(d.free_mb), gigabytes(d.total_mb));
            let what = format!("Disk {}", d.name);
            if d.free_mb < DISK_LOW_MB {
                add(Level::Problem, &what, have, "This disk is almost full. Installs can fail and games can lose their saves. Free up some space first.", Some(Fix::FreeSpace));
            } else if d.free_mb < DISK_TIGHT_MB {
                add(Level::Warning, &what, have, "It's getting full. Free up some space before you install something big.", Some(Fix::FreeSpace));
            } else {
                add(Level::Fine, &what, have, "", None);
            }
        }
        let majors = || self.java.iter().filter_map(|v| java_major(v));
        let enough = match needs_java {
            Some(need) => majors().any(|m| m >= need),
            None => !self.java.is_empty(),
        };
        let have = if self.java.is_empty() { "None found".to_owned() } else { format!("Java {}", self.java.join(", ")) };
        if enough {
            add(Level::Fine, "Java", have, "", None);
        } else if self.prism_gets_java {
            add(Level::Fine, "Java", have, "Prism Launcher gets the right one by itself the first time you play.", None);
        } else if let Some(need) = needs_java {
            let advice = format!("Your Minecraft pack needs Java {need}. In Prism Launcher, open Settings, then Java, and turn on automatic Java downloads.");
            add(Level::Warning, "Java", have, &advice, None);
        } else {
            add(Level::Fine, "Java", have, "Only Minecraft needs it, and Prism Launcher can get it for you.", None);
        }
        out
    }

    /// The facts as one short line, for the owner.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if !self.windows.is_empty() {
            parts.push(self.windows.clone());
        }
        if self.memory_mb > 0 {
            parts.push(format!("{} GB memory", (self.memory_mb as f64 / 1024.0).round()));
        }
        for g in &self.graphics {
            let mut s = g.name.clone();
            if !g.driver.is_empty() {
                s.push_str(&format!(", driver {}", g.driver));
            }
            if let Some(date) = &g.driver_date {
                s.push_str(&format!(" ({date})"));
            }
            parts.push(s);
        }
        for d in &self.disks {
            parts.push(format!("{} {} free of {}", d.name, gigabytes(d.free_mb), gigabytes(d.total_mb)));
        }
        parts.push(match (self.java.is_empty(), self.prism_gets_java) {
            (false, _) => format!("Java {}", self.java.join(", ")),
            (true, true) => "no Java yet (Prism gets it)".to_owned(),
            (true, false) => "no Java".to_owned(),
        });
        parts.join(" · ")
    }
}

fn driver_fix(card: &str) -> Fix {
    let card = card.to_ascii_lowercase();
    if card.contains("nvidia") || card.contains("geforce") {
        Fix::NvidiaDriver
    } else if card.contains("amd") || card.contains("radeon") {
        Fix::AmdDriver
    } else if card.contains("intel") {
        Fix::IntelDriver
    } else {
        Fix::WindowsUpdate
    }
}

/// "199 GB", "0.8 GB", "1.8 TB".
fn gigabytes(mb: u64) -> String {
    let gb = mb as f64 / 1024.0;
    if gb >= 1000.0 {
        format!("{:.1} TB", gb / 1024.0)
    } else if gb >= 10.0 {
        format!("{gb:.0} GB")
    } else {
        format!("{gb:.1} GB")
    }
}

/// 25 from "25.0.5", 8 from "1.8.0_402".
pub fn java_major(version: &str) -> Option<u32> {
    let mut parts = version.split(['.', '_', '-', '+']);
    match parts.next()?.parse().ok()? {
        1 => parts.next()?.parse().ok(),
        major => Some(major),
    }
}

/// The days from 1970-01-01 to a real "YYYY-MM-DD".
fn parse_date(text: &str) -> Option<u64> {
    let mut parts = text.split('-');
    let mut next = |len: usize| parts.next().filter(|p| p.len() == len && p.bytes().all(|b| b.is_ascii_digit()))?.parse::<u64>().ok();
    let (y, m, d) = (next(4)?, next(2)?, next(2)?);
    if parts.next().is_some() || !(1970..=2200).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's days_from_civil: years start in March, so a leap day comes last.
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y / 400, y % 400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe).checked_sub(719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86_400;

    fn good() -> PcInfo {
        PcInfo {
            windows: "Windows 11 24H2 (build 26200)".into(),
            memory_mb: 32_600,
            graphics: vec![Graphics { name: "NVIDIA GeForce RTX 4070".into(), driver: "32.0.16.1714".into(), driver_date: Some("2026-09-17".into()) }],
            disks: vec![Disk { name: "C:".into(), free_mb: 200 * 1024, total_mb: 1_900 * 1024 }],
            java: vec!["25.0.5".into(), "1.8.0_402".into()],
            prism_gets_java: true,
        }
    }

    fn now() -> u64 {
        parse_date("2026-12-20").unwrap() * DAY
    }

    fn worst(pc: &PcInfo, needs: Option<u32>) -> (Level, String) {
        let f = pc.check(now(), needs).into_iter().max_by_key(|f| f.level).unwrap();
        (f.level, f.what)
    }

    #[test]
    fn dates_become_days() {
        assert_eq!(parse_date("1970-01-01"), Some(0));
        assert_eq!(parse_date("2000-03-01"), Some(11_017));
        assert_eq!(parse_date("2026-12-20"), Some(20_807));
        for bad in ["", "2026-13-01", "26-1-1", "2026-01-01-01", "+026-01-01", "2026-00-10"] {
            assert_eq!(parse_date(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_good_pc_has_nothing_to_fix() {
        assert!(good().check(now(), Some(25)).iter().all(|f| f.level == Level::Fine));
    }

    #[test]
    fn each_trouble_is_found() {
        let mut pc = good();
        pc.disks[0].free_mb = 900;
        assert_eq!(worst(&pc, None), (Level::Problem, "Disk C:".into()));
        pc.disks[0].free_mb = 9_000;
        assert_eq!(worst(&pc, None), (Level::Warning, "Disk C:".into()));

        let mut pc = good();
        pc.graphics[0].driver_date = Some("2025-12-01".into());
        assert_eq!(worst(&pc, None), (Level::Warning, "Graphics".into()));
        assert!(pc.check(now(), None).iter().any(|f| f.fix == Some(Fix::NvidiaDriver)));
        pc.graphics[0].name = "Microsoft Basic Display Adapter".into();
        assert_eq!(worst(&pc, None).0, Level::Problem);

        let mut pc = good();
        pc.memory_mb = 4_000;
        assert_eq!(worst(&pc, None), (Level::Warning, "Memory".into()));
        pc.memory_mb = 8_050; // sold as 8 GB
        assert_eq!(worst(&pc, None).0, Level::Fine);
    }

    #[test]
    fn java_only_matters_when_prism_wont_get_it() {
        let mut pc = good();
        pc.java = vec!["17.0.2".into()];
        assert_eq!(worst(&pc, Some(25)).0, Level::Fine);
        pc.prism_gets_java = false;
        assert_eq!(worst(&pc, Some(25)), (Level::Warning, "Java".into()));
        assert_eq!(worst(&pc, Some(17)).0, Level::Fine);
        pc.java.clear();
        assert_eq!(worst(&pc, None).0, Level::Fine);
    }

    #[test]
    fn what_was_sent_is_cut_down_to_plain_text() {
        let mut pc = good();
        pc.windows = format!("Win\u{7}dows{}", "x".repeat(500));
        pc.graphics = vec![pc.graphics[0].clone(); 50];
        pc.graphics[0].driver_date = Some("<script>".into());
        pc.java = vec!["9".into(); 100];
        let pc = pc.cleaned();
        assert!(pc.windows.starts_with("Windowsx") && pc.windows.len() <= 80);
        assert_eq!((pc.graphics.len(), pc.java.len()), (4, 8));
        assert_eq!(pc.graphics[0].driver_date, None);
        assert!(pc.summary().contains("32 GB memory"));
        // Missing and unknown fields are fine: old and new apps can differ.
        let old: PcInfo = serde_json::from_str(r#"{"windows":"Windows 11","new":1}"#).unwrap();
        assert_eq!(old.memory_mb, 0);
    }
}
