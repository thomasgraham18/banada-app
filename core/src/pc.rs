//! A short description of a player's PC, and what in it may cause trouble.
//!
//! The app gathers one (`client/src/services/pc.rs`) for its "Check my PC"
//! page, and sends it to Banada's own site with a report, a failed install
//! or a help request, so the owner needn't ask "what graphics card do you
//! have?". The admin's Inbox shows it with the same findings (`check`).
//!
//! It holds facts about the machine and Windows only: no names of people,
//! serial numbers, paths or lists of programs (the antivirus is named, since
//! it is what blocks installs).

use serde::{Deserialize, Serialize};

/// Free space under this is a problem / worth a warning.
const DISK_LOW_MB: u64 = 5 * 1024;
const DISK_TIGHT_MB: u64 = 15 * 1024;
/// A PC sold with 8 GB reports a little less, so "under 8 GB" is under this.
const MEMORY_LOW_MB: u64 = 7 * 1024;
/// A graphics driver older than this is worth updating.
const DRIVER_OLD_DAYS: u64 = 365;
/// Windows installs something every month; longer than this and it is stuck or off.
const UPDATES_OLD_DAYS: u64 = 60;
/// Days without a restart worth mentioning. A shutdown with Windows' fast
/// startup doesn't count as one.
const UP_LONG_DAYS: u32 = 14;
const MEMORY_BUSY_PERCENT: u8 = 90;
/// Too hot, in °C. Graphics cards slow themselves down from about 85 to 90,
/// SSDs from about 75 to 80; hard disks wear out early above 55.
const CARD_HOT: u8 = 87;
const SSD_HOT: u8 = 75;
const HARD_DISK_HOT: u8 = 55;
/// Unplugging a USB drive logs an error or two, so a few mean nothing.
const DISK_ERRORS: u32 = 5;
/// `Trouble` and `Disk::errors` count this many days back.
pub const TROUBLE_DAYS: u32 = 30;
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
    // From here on: apps after 0.13.0. Empty, 0 or `None` = not known.
    /// "AMD Ryzen 7 7800X3D 8-Core Processor".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub processor: String,
    /// How much of the memory is in use right now.
    pub memory_used_percent: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updates: Option<Updates>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub antivirus: Option<Antivirus>,
    /// Whole days since Windows last really started.
    pub up_days: u32,
    /// A laptop running on its battery.
    pub on_battery: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<Screen>,
}

/// Windows Update, as Windows last saw it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// Names of updates waiting to be installed (the first few).
    pub waiting: Vec<String>,
    /// How many are waiting in all.
    pub count: u32,
    /// Installed, and waiting for a restart.
    pub restart: bool,
    /// "2026-12-20".
    pub last_installed: Option<String>,
}

/// What Windows' own log says went wrong lately.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trouble {
    /// How many days back the log goes, up to `TROUBLE_DAYS`.
    pub days: u32,
    pub blue_screens: u32,
    /// Went off without shutting down (a blue screen counts here too).
    pub sudden_stops: u32,
    /// The graphics driver stopped and was started again.
    pub driver_resets: u32,
    /// Errors the processor or memory reported itself.
    pub hardware_errors: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Antivirus {
    /// The ones that are on.
    pub on: Vec<String>,
    /// None of those is up to date.
    pub outdated: bool,
}

/// A screen's refresh rate, and the best it can do at the same size.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub hz: u32,
    pub best_hz: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Graphics {
    pub name: String,
    pub driver: String,
    /// "2026-09-17".
    pub driver_date: Option<String>,
    /// In °C, right now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Disk {
    /// "C:".
    pub name: String,
    pub free_mb: u64,
    pub total_mb: u64,
    /// In °C, right now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<u8>,
    /// A spinning disk rather than an SSD, if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hard_disk: Option<bool>,
    /// The drive itself says it is failing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub failing: bool,
    /// Read and write errors in the last `TROUBLE_DAYS` days.
    #[serde(skip_serializing_if = "is_zero")]
    pub errors: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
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
    Security,
    Display,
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

/// What one check says about the things a player can put right the same day,
/// whatever their hardware: all the tech achievements look at. Old or failing
/// parts (memory, the graphics card, crashes, a dying disk) are left out, so
/// nobody is locked out by what they own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checkup {
    /// Nothing of the sort needs attention.
    pub clear: bool,
    /// Worth sorting out, and counted as done once it is: by `Finding::what`.
    pub open: Vec<String>,
    /// Read this time and found in order. What couldn't be read is in neither.
    pub fine: Vec<String>,
}

impl PcInfo {
    /// `found`: what `check` made of these facts.
    pub fn checkup(&self, found: &[Finding]) -> Checkup {
        let mut out = Checkup::default();
        let mut blocked = false;
        for f in found {
            let disk = f.what.starts_with("Disk ");
            let sortable = matches!(f.what.as_str(), "Windows Update" | "Antivirus" | "Last restart" | "Power" | "Screen" | "Java")
                || f.fix == Some(Fix::FreeSpace);
            if f.level == Level::Fine {
                if matches!(f.what.as_str(), "Windows Update" | "Antivirus" | "Java") || disk {
                    out.fine.push(f.what.clone());
                }
            } else if sortable {
                blocked = true;
                // Not counted as sorted out: antivirus that is off altogether
                // (nobody should switch it off and on for a badge) and the
                // charger.
                let off = f.what == "Antivirus" && f.level == Level::Problem;
                if !off && f.what != "Power" {
                    out.open.push(f.what.clone());
                }
            }
        }
        // These two have no line when all is well.
        let listed = |what: &str| found.iter().any(|f| f.what == what);
        if !listed("Last restart") {
            out.fine.push("Last restart".into());
        }
        if !self.screens.is_empty() && !listed("Screen") {
            out.fine.push("Screen".into());
        }
        // A check that could read neither says too little to call it clear.
        out.clear = !blocked && (listed("Windows Update") || listed("Antivirus"));
        out
    }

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
            g.driver_date = g.driver_date.take().filter(|d| days_since_1970(d).is_some());
        }
        self.disks.truncate(8);
        self.disks.iter_mut().for_each(|d| text(&mut d.name));
        self.java.truncate(8);
        self.java.iter_mut().for_each(text);
        text(&mut self.processor);
        if let Some(u) = &mut self.updates {
            u.waiting.truncate(3);
            u.waiting.iter_mut().for_each(text);
            u.last_installed = u.last_installed.take().filter(|d| days_since_1970(d).is_some());
        }
        if let Some(a) = &mut self.antivirus {
            a.on.truncate(3);
            a.on.iter_mut().for_each(text);
        }
        self.screens.truncate(6);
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
        if let Some(u) = &self.updates {
            let old = u.last_installed.as_deref().and_then(days_since_1970).is_some_and(|d| (now / 86_400).saturating_sub(d) > UPDATES_OLD_DAYS);
            let have = |state: &str| match &u.last_installed {
                Some(date) => format!("{state}, last installed {date}"),
                None => state.to_owned(),
            };
            let fix = Some(Fix::WindowsUpdate);
            if u.restart {
                let advice = "Windows has to restart to finish installing updates. Do it before you play.";
                add(Level::Warning, "Windows Update", have("Waiting for a restart"), advice, fix);
            } else if u.count > 0 {
                let more = if u.count as usize > u.waiting.len() { ", and more" } else { "" };
                let advice = format!("Install them when you aren't playing: {}{more}.", u.waiting.join(", "));
                add(Level::Warning, "Windows Update", have(&format!("{} waiting", u.count)), &advice, fix);
            } else if old {
                let advice = "Windows hasn't installed an update for a long time. Open Windows Update and let it check.";
                add(Level::Warning, "Windows Update", have("None waiting"), advice, fix);
            } else {
                add(Level::Fine, "Windows Update", have("Up to date"), "", None);
            }
        }
        if let Some(a) = &self.antivirus {
            if a.on.is_empty() {
                let advice = "Nothing is protecting this PC. Open Windows Security and turn it on.";
                add(Level::Problem, "Antivirus", "None is on".into(), advice, Some(Fix::Security));
            } else if a.outdated {
                add(Level::Warning, "Antivirus", format!("{}, out of date", a.on.join(", ")), "It's out of date. Open it and let it update.", Some(Fix::Security));
            } else {
                add(Level::Fine, "Antivirus", a.on.join(", "), "", None);
            }
        }
        if let Some(t) = &self.trouble {
            let lately = if t.days > 1 { format!("in the last {} days", t.days) } else { "since yesterday".to_owned() };
            let times = |n: u32| if n == 1 { "Once".to_owned() } else { format!("{n} times") };
            // Each blue screen is a sudden stop as well: only the others count here.
            let stops = t.sudden_stops.saturating_sub(t.blue_screens);
            let driver = self.graphics.first().map(|g| driver_fix(&g.name));
            let kinds = [
                (t.blue_screens, Level::Problem, "Blue screens", "Windows itself crashed. The usual causes are a driver, bad memory or overclocking.", None),
                (stops, Level::Warning, "Sudden shutdowns", "The PC went off or froze without shutting down. If nobody held the power button, it may get too hot or have a weak power supply.", None),
                (t.driver_resets, Level::Warning, "Graphics driver crashes", "Windows had to restart the graphics driver. Update it, and undo any overclocking.", driver),
                (t.hardware_errors, Level::Warning, "Hardware errors", "The processor or memory reported errors. Overclocking, heat or a failing part can do that.", None),
            ];
            for (n, level, what, advice, fix) in kinds.into_iter().filter(|k| k.0 > 0) {
                add(level, what, format!("{} {lately}", times(n)), advice, fix);
            }
            if (t.blue_screens, stops, t.driver_resets, t.hardware_errors) == (0, 0, 0, 0) {
                add(Level::Fine, "Crashes", format!("None {lately}"), "", None);
            }
        }
        if self.up_days >= UP_LONG_DAYS {
            let advice = "Pick Restart in the Start menu: it fixes many odd problems. Shutting down doesn't do the same.";
            add(Level::Warning, "Last restart", format!("{} days ago", self.up_days), advice, None);
        }
        if self.on_battery {
            add(Level::Warning, "Power", "Running on the battery".into(), "Games run much slower on a battery. Plug the charger in.", None);
        }
        if !self.processor.is_empty() {
            add(Level::Fine, "Processor", self.processor.clone(), "", None);
        }
        if self.memory_mb > 0 {
            let mut have = format!("{} GB", (self.memory_mb as f64 / 1024.0).round());
            if self.memory_used_percent > 0 {
                have.push_str(&format!(", {}% in use", self.memory_used_percent));
            }
            if self.memory_mb < MEMORY_LOW_MB {
                add(Level::Warning, "Memory", have, "That's little for modded games. Close your browser and other programs before you play.", None);
            } else if self.memory_used_percent >= MEMORY_BUSY_PERCENT {
                add(Level::Warning, "Memory", have, "It's almost full, which makes games stutter or crash. Close programs you don't need.", None);
            } else {
                add(Level::Fine, "Memory", have, "", None);
            }
        }
        for g in &self.graphics {
            let mut have = match &g.driver_date {
                Some(date) => format!("{}, driver from {date}", g.name),
                None => g.name.clone(),
            };
            have.push_str(&degrees(g.temperature));
            let age = g.driver_date.as_deref().and_then(days_since_1970).map(|d| (now / 86_400).saturating_sub(d));
            if g.name.starts_with(BASIC_DRIVER) {
                let advice = "Your graphics card has no driver of its own, so games will be very slow or won't start. Windows Update usually finds it.";
                add(Level::Problem, "Graphics", have, advice, Some(Fix::WindowsUpdate));
            } else if g.temperature.is_some_and(|t| t >= CARD_HOT) {
                add(Level::Warning, "Graphics", have, "It's very hot, so it slows itself down. Clean the dust out of the fans and give the PC some air.", None);
            } else if age.is_some_and(|days| days > DRIVER_OLD_DAYS) {
                let advice = "This driver is over a year old. A newer one can fix crashes and flickering in games.";
                add(Level::Warning, "Graphics", have, advice, Some(driver_fix(&g.name)));
            } else {
                add(Level::Fine, "Graphics", have, "", None);
            }
        }
        for d in &self.disks {
            let kind = match d.hard_disk {
                Some(true) => ", hard disk",
                Some(false) => ", SSD",
                None => "",
            };
            let mut have = format!("{} free of {}{kind}{}", gigabytes(d.free_mb), gigabytes(d.total_mb), degrees(d.temperature));
            if d.failing {
                have.push_str(", failing");
            }
            // The count stops around a thousand.
            match d.errors {
                0..DISK_ERRORS => {}
                1_000.. => have.push_str(", over 1,000 errors"),
                n => have.push_str(&format!(", {n} errors")),
            }
            let what = format!("Disk {}", d.name);
            let hot = if d.hard_disk == Some(true) { HARD_DISK_HOT } else { SSD_HOT };
            if d.failing {
                add(Level::Problem, &what, have, "This drive says it is failing. Copy everything you care about off it now, then replace it.", None);
            } else if d.errors >= DISK_ERRORS {
                let advice = "Windows logged errors on this drive in the last 30 days. Copy what you care about off it, then check its cable or replace it.";
                add(Level::Problem, &what, have, advice, None);
            } else if d.free_mb < DISK_LOW_MB {
                add(Level::Problem, &what, have, "This disk is almost full. Installs can fail and games can lose their saves. Free up some space first.", Some(Fix::FreeSpace));
            } else if d.free_mb < DISK_TIGHT_MB {
                add(Level::Warning, &what, have, "It's getting full. Free up some space before you install something big.", Some(Fix::FreeSpace));
            } else if d.temperature.is_some_and(|t| t >= hot) {
                add(Level::Warning, &what, have, "It's very hot, which slows it down and wears it out. Clean out the dust and give the PC some air.", None);
            } else {
                add(Level::Fine, &what, have, "", None);
            }
        }
        for s in &self.screens {
            // 60 of 75 isn't worth a word; 60 of 144 is.
            if s.hz > 0 && s.best_hz >= 100 && s.hz * 10 < s.best_hz * 7 {
                let have = format!("{} Hz, but it can do {} Hz", s.hz, s.best_hz);
                add(Level::Warning, "Screen", have, "Pick the higher refresh rate under Advanced display: games look much smoother.", Some(Fix::Display));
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
        // The worst first; the rest keeps its order.
        out.sort_by_key(|f| std::cmp::Reverse(f.level));
        out
    }

    /// The facts as one short line, for the owner.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if !self.windows.is_empty() {
            parts.push(self.windows.clone());
        }
        if !self.processor.is_empty() {
            parts.push(self.processor.clone());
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
            s.push_str(&degrees(g.temperature));
            parts.push(s);
        }
        for d in &self.disks {
            parts.push(format!("{} {} free of {}{}", d.name, gigabytes(d.free_mb), gigabytes(d.total_mb), degrees(d.temperature)));
        }
        parts.push(match (self.java.is_empty(), self.prism_gets_java) {
            (false, _) => format!("Java {}", self.java.join(", ")),
            (true, true) => "no Java yet (Prism gets it)".to_owned(),
            (true, false) => "no Java".to_owned(),
        });
        if let Some(a) = self.antivirus.as_ref().filter(|a| !a.on.is_empty()) {
            parts.push(a.on.join(", "));
        }
        parts.join(" · ")
    }
}

/// ", 43 °C".
fn degrees(temperature: Option<u8>) -> String {
    temperature.map_or_else(String::new, |t| format!(", {t} °C"))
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
pub fn days_since_1970(text: &str) -> Option<u64> {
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
            graphics: vec![Graphics { name: "NVIDIA GeForce RTX 4070".into(), driver: "32.0.16.1714".into(), driver_date: Some("2026-09-17".into()), temperature: Some(60) }],
            disks: vec![Disk { name: "C:".into(), free_mb: 200 * 1024, total_mb: 1_900 * 1024, temperature: Some(45), hard_disk: Some(false), ..Disk::default() }],
            java: vec!["25.0.5".into(), "1.8.0_402".into()],
            prism_gets_java: true,
            memory_used_percent: 40,
            updates: Some(Updates { last_installed: Some("2026-12-10".into()), ..Updates::default() }),
            trouble: Some(Trouble { days: 30, ..Trouble::default() }),
            antivirus: Some(Antivirus { on: vec!["Windows Defender".into()], outdated: false }),
            screens: vec![Screen { hz: 144, best_hz: 144 }, Screen { hz: 60, best_hz: 75 }],
            ..PcInfo::default()
        }
    }

    fn now() -> u64 {
        days_since_1970("2026-12-20").unwrap() * DAY
    }

    fn worst(pc: &PcInfo, needs: Option<u32>) -> (Level, String) {
        let f = pc.check(now(), needs).into_iter().max_by_key(|f| f.level).unwrap();
        (f.level, f.what)
    }

    #[test]
    fn a_checkup_leaves_out_what_only_new_hardware_would_fix() {
        let line = |level, what: &str, fix| Finding { level, what: what.into(), have: String::new(), advice: String::new(), fix };
        let info = PcInfo::default();
        // An old PC with a hot, failing disk and little memory can still be clear.
        let old = [
            line(Level::Fine, "Windows Update", None),
            line(Level::Problem, "Disk D:", None),
            line(Level::Warning, "Memory", None),
            line(Level::Warning, "Graphics", Some(Fix::NvidiaDriver)),
        ];
        assert!(info.checkup(&old).clear);
        let full = [
            line(Level::Problem, "Antivirus", Some(Fix::Security)),
            line(Level::Problem, "Disk C:", Some(Fix::FreeSpace)),
            line(Level::Warning, "Power", None),
        ];
        let c = info.checkup(&full);
        assert!(!c.clear);
        assert_eq!(c.open, ["Disk C:"], "not the antivirus that is off, nor the charger");
        assert!(!c.fine.iter().any(|w| w == "Screen"), "no screen was read");
        assert!(!info.checkup(&[]).clear, "nothing read is not clear");
    }

    #[test]
    fn dates_become_days() {
        assert_eq!(days_since_1970("1970-01-01"), Some(0));
        assert_eq!(days_since_1970("2000-03-01"), Some(11_017));
        assert_eq!(days_since_1970("2026-12-20"), Some(20_807));
        for bad in ["", "2026-13-01", "26-1-1", "2026-01-01-01", "+026-01-01", "2026-00-10"] {
            assert_eq!(days_since_1970(bad), None, "{bad}");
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
    fn health_troubles_are_found() {
        fn found(change: impl FnOnce(&mut PcInfo)) -> (Level, String) {
            let mut pc = good();
            change(&mut pc);
            worst(&pc, None)
        }
        let warning = |what: &str| (Level::Warning, what.to_owned());
        let problem = |what: &str| (Level::Problem, what.to_owned());
        assert_eq!(found(|pc| pc.updates.as_mut().unwrap().restart = true), warning("Windows Update"));
        assert_eq!(found(|pc| pc.updates.as_mut().unwrap().count = 2), warning("Windows Update"));
        assert_eq!(found(|pc| pc.updates.as_mut().unwrap().last_installed = Some("2026-08-01".into())), warning("Windows Update"));
        assert_eq!(found(|pc| pc.antivirus = Some(Antivirus::default())), problem("Antivirus"));
        assert_eq!(found(|pc| pc.antivirus.as_mut().unwrap().outdated = true), warning("Antivirus"));
        assert_eq!(found(|pc| pc.trouble.as_mut().unwrap().blue_screens = 1), problem("Blue screens"));
        assert_eq!(found(|pc| pc.trouble.as_mut().unwrap().sudden_stops = 2), warning("Sudden shutdowns"));
        assert_eq!(found(|pc| pc.trouble.as_mut().unwrap().driver_resets = 1), warning("Graphics driver crashes"));
        assert_eq!(found(|pc| pc.trouble.as_mut().unwrap().hardware_errors = 1), warning("Hardware errors"));
        assert_eq!(found(|pc| pc.up_days = 20), warning("Last restart"));
        assert_eq!(found(|pc| pc.on_battery = true), warning("Power"));
        assert_eq!(found(|pc| pc.memory_used_percent = 95), warning("Memory"));
        assert_eq!(found(|pc| pc.graphics[0].temperature = Some(95)), warning("Graphics"));
        assert_eq!(found(|pc| pc.disks[0].temperature = Some(80)), warning("Disk C:"));
        assert_eq!(found(|pc| (pc.disks[0].hard_disk, pc.disks[0].temperature) = (Some(true), Some(60))), warning("Disk C:"));
        assert_eq!(found(|pc| pc.disks[0].failing = true), problem("Disk C:"));
        assert_eq!(found(|pc| pc.disks[0].errors = 1_000), problem("Disk C:"));
        assert_eq!(found(|pc| pc.disks[0].errors = 2).0, Level::Fine);
        assert_eq!(found(|pc| pc.screens[0].hz = 60), warning("Screen"));
    }

    #[test]
    fn a_blue_screen_isnt_a_sudden_shutdown_too() {
        let mut pc = good();
        pc.trouble = Some(Trouble { days: 30, blue_screens: 2, sudden_stops: 2, ..Trouble::default() });
        let found = pc.check(now(), None);
        assert!(found.iter().any(|f| f.what == "Blue screens" && f.have == "2 times in the last 30 days"));
        assert!(!found.iter().any(|f| f.what == "Sudden shutdowns" || f.what == "Crashes"));
    }

    #[test]
    fn what_isnt_known_isnt_judged() {
        // Apps up to 0.13.0 don't send any of the health facts.
        let pc = PcInfo { windows: "Windows 11".into(), java: vec!["25".into()], ..PcInfo::default() };
        let what: Vec<String> = pc.check(now(), None).into_iter().map(|f| f.what).collect();
        assert_eq!(what, ["Windows", "Java"]);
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
