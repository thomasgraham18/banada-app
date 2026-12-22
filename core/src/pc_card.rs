//! What a friend chooses to show the others about their PC and their packs:
//! both **opt-in and off until the player turns them on** (Settings), and
//! sent only with the buddy's card (`POST /buddies`), so a card without them
//! takes them off the site again.
//!
//! `PcCard` is four facts and nothing else: the processor, the graphics card,
//! the memory and whether Windows sits on an SSD. Never the drives, their
//! sizes, temperatures, errors, the antivirus, Windows or its updates (those
//! stay in `pc::PcInfo`, which friends never see).
//!
//! The score is worked out from the card by whoever *shows* it, so nobody can
//! send a made-up one. Unlike buddies it isn't meant to be fair: a stronger
//! PC scores higher.
//!
//! `PackNews` is the newest pack installed or updated: its name on screen and
//! its version, shown for a week.

use serde::{Deserialize, Deserializer, Serialize};

use crate::pc::PcInfo;

/// Longest processor or graphics name.
const NAME_CHARS: usize = 80;
/// Longest pack version.
const VERSION_CHARS: usize = 24;
/// More than any home PC has.
const MOST_MEMORY_GB: u32 = 4096;
/// News older than this isn't shown.
pub const NEWS_SECONDS: u64 = 7 * 24 * 60 * 60;

/// What Windows is installed on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Storage {
    Ssd,
    HardDisk,
    #[default]
    Unknown,
}

impl<'de> Deserialize<'de> for Storage {
    /// A word from a newer version is `Unknown`.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match String::deserialize(d)?.as_str() {
            "ssd" => Storage::Ssd,
            "hard_disk" => Storage::HardDisk,
            _ => Storage::Unknown,
        })
    }
}

impl Storage {
    /// What people read.
    pub fn label(self) -> &'static str {
        match self {
            Storage::Ssd => "SSD",
            Storage::HardDisk => "Hard disk",
            Storage::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PcCard {
    pub processor: String,
    pub graphics: String,
    /// 0 = unknown.
    pub memory_gb: u32,
    pub storage: Storage,
}

/// Plain printable text, no longer than `most`. Also drops the invisible
/// characters that turn text around.
pub(crate) fn plain(text: &str, most: usize) -> String {
    let hidden = |c: char| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    let kept: String = text.chars().filter(|c| !c.is_control() && !hidden(*c)).collect();
    kept.trim().chars().take(most).collect::<String>().trim_end().to_owned()
}

impl PcCard {
    /// The four facts, out of all Banada knows about a PC. With several
    /// graphics cards it is the best one that isn't built into the processor.
    pub fn from_pc(pc: &PcInfo) -> PcCard {
        let graphics = pc
            .graphics
            .iter()
            .map(|g| g.name.as_str())
            .max_by_key(|name| (!built_in(&words(name)), graphics_score(name)))
            .unwrap_or_default();
        // `disks` starts with the one Windows is on.
        let storage = match pc.disks.first().and_then(|d| d.hard_disk) {
            Some(true) => Storage::HardDisk,
            Some(false) => Storage::Ssd,
            None => Storage::Unknown,
        };
        PcCard {
            processor: pc.processor.clone(),
            graphics: graphics.to_owned(),
            // A PC sold with 16 GB reports a little less.
            memory_gb: u32::try_from((pc.memory_mb + 512) / 1024).unwrap_or(MOST_MEMORY_GB),
            storage,
        }
        .cleaned()
    }

    /// Safe to store and show, whatever was sent.
    pub fn cleaned(mut self) -> PcCard {
        self.processor = plain(&self.processor, NAME_CHARS);
        self.graphics = plain(&self.graphics, NAME_CHARS);
        self.memory_gb = self.memory_gb.min(MOST_MEMORY_GB);
        self
    }

    /// 0 to 1000: graphics 40 %, processor 30 %, memory 20 %, storage 10 %.
    /// A name nobody knows counts a little under the middle.
    pub fn score(&self) -> u32 {
        let memory = match self.memory_gb {
            0 => 35,
            1..=6 => 15,
            7..=11 => 40,
            12..=23 => 70,
            24..=47 => 90,
            _ => 100,
        };
        let storage = match self.storage {
            Storage::Ssd => 100,
            Storage::Unknown => 50,
            Storage::HardDisk => 15,
        };
        graphics_score(&self.graphics) * 4 + processor_score(&self.processor) * 3 + memory * 2 + storage
    }

    /// A word for the score.
    pub fn tier(&self) -> &'static str {
        match self.score() {
            0..350 => "Starter",
            350..550 => "Solid",
            550..700 => "Strong",
            700..850 => "Beast",
            _ => "Monster",
        }
    }
}

/// A name in lowercase words, without the trademark signs: "Intel(R)
/// Core(TM) i7-13700K" is `intel core i7 13700k`.
fn words(name: &str) -> Vec<String> {
    let name = name.to_ascii_lowercase().replace("(r)", " ").replace("(tm)", " ");
    name.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// The number a word starts with, and what follows: `4070ti` is (4070, "ti").
fn number(word: &str) -> Option<(u32, &str)> {
    let end = word.find(|c: char| !c.is_ascii_digit()).unwrap_or(word.len());
    Some((word[..end].parse().ok()?, &word[end..]))
}

fn has(words: &[String], word: &str) -> bool {
    words.iter().any(|w| w == word)
}

/// Graphics built into the processor.
fn built_in(w: &[String]) -> bool {
    if has(w, "rtx") || has(w, "gtx") || has(w, "rx") {
        return false;
    }
    let arc_card = w.iter().any(|w| w.len() == 4 && w.starts_with(['a', 'b']) && w[1..].parse::<u32>().is_ok());
    ["uhd", "hd", "iris", "vega", "graphics"].iter().any(|k| has(w, k)) && !(has(w, "arc") && arc_card)
}

/// 0 to 100.
fn graphics_score(name: &str) -> u32 {
    const UNKNOWN: u32 = 25;
    let w = words(name);
    if has(&w, "microsoft") {
        return 0;
    }
    // The number after `key` (the model), and the words after it.
    let after = |key: &str| {
        let at = w.iter().position(|x| x == key)?;
        let (i, (model, suffix)) = w.iter().enumerate().skip(at + 1).find_map(|(i, x)| Some((i, number(x)?)))?;
        let mut rest: Vec<&str> = w[i + 1..].iter().map(String::as_str).collect();
        rest.push(suffix);
        Some((model, rest))
    };
    let adjust = |score: i32, rest: &[&str]| {
        let extra: i32 = rest
            .iter()
            .map(|r| match *r {
                "ti" => 4,
                "super" => 3,
                "xt" => 4,
                "xtx" => 10,
                "laptop" | "mobile" => -10,
                _ => 0,
            })
            .sum();
        (score + extra).clamp(1, 100) as u32
    };
    if has(&w, "rtx") {
        // 3060: series 30, class 60.
        let Some((model @ 2000..=9999, rest)) = after("rtx") else { return 45 };
        let base = match model % 100 {
            0..50 => return 45,
            50..60 => 30,
            60..70 => 42,
            70..80 => 56,
            80..90 => 70,
            _ => 82,
        };
        let series = match model / 1000 {
            2 => -10,
            3 => 0,
            4 => 10,
            5 => 15,
            _ => 20,
        };
        return adjust(base + series, &rest);
    }
    if has(&w, "gtx") {
        let Some((model, rest)) = after("gtx") else { return 15 };
        let base = match model {
            1660..=1699 => 27,
            1600..=1659 => 22,
            1080..=1099 => 38,
            1070..=1079 => 32,
            1060..=1069 => 24,
            1000..=1059 => 15,
            980..=999 => 22,
            970..=979 => 19,
            _ => 9,
        };
        return adjust(base, &rest);
    }
    if has(&w, "gt") {
        return 6;
    }
    if has(&w, "rx") {
        if has(&w, "vega") {
            return 27;
        }
        let Some((model, rest)) = after("rx") else { return UNKNOWN };
        let base = match model {
            // RX 470 to 590.
            400..=599 => match model / 10 % 10 {
                9 => 23,
                8 => 22,
                7 => 19,
                _ => 11,
            },
            // RX 5700, 6600, 7900: the second digit is the class.
            5000..=7999 => {
                let class = match model / 100 % 10 {
                    0..=4 => 20,
                    5 => 28,
                    6 => 36,
                    7 => 50,
                    8 => 62,
                    _ => 70,
                };
                let series = match model / 1000 {
                    5 => -8,
                    6 => 0,
                    _ => 8,
                };
                class + series
            }
            // RX 9060, 9070: the third digit is.
            9000..=9999 => match model / 10 % 10 {
                0..=5 => 40,
                6 => 56,
                7 => 72,
                _ => 84,
            },
            _ => return UNKNOWN,
        };
        return adjust(base, &rest);
    }
    if has(&w, "arc") {
        let card = w.iter().find_map(|x| Some((x.chars().next()?, x.get(1..)?.parse::<u32>().ok()?)));
        return match card {
            Some(('a', 770..=799)) => 45,
            Some(('a', 750..=769)) => 41,
            Some(('a', 500..=749)) => 34,
            Some(('a', _)) => 18,
            Some(('b', 580..=999)) => 52,
            Some(('b', _)) => 46,
            // "Intel Arc Graphics" and "Arc 140V" are built in.
            _ => 18,
        };
    }
    if built_in(&w) {
        // AMD's newer built-in ones are named "Radeon 780M" and the like.
        let strong = w.iter().any(|x| matches!(x.as_str(), "680m" | "780m" | "880m" | "890m"));
        return match () {
            () if strong => 20,
            () if has(&w, "iris") => 13,
            () if has(&w, "uhd") => 8,
            () if has(&w, "hd") => 5,
            () => 11,
        };
    }
    if w.iter().any(|x| matches!(x.as_str(), "680m" | "780m" | "880m" | "890m")) {
        return 20;
    }
    UNKNOWN
}

/// 0 to 100.
fn processor_score(name: &str) -> u32 {
    const UNKNOWN: u32 = 35;
    let w = words(name);
    let at = |word: &str| w.iter().position(|x| x == word);
    let clamp = |n: i32| n.clamp(5, 100) as u32;
    // The tier after "Ryzen" or "Ultra": 3, 5, 7 or 9.
    let tier_after = |i: usize| w[i + 1..].iter().find_map(|x| x.parse::<u32>().ok().filter(|n| matches!(n, 3 | 5 | 7 | 9)));
    if let Some(ryzen) = at("ryzen") {
        if has(&w, "threadripper") {
            return 90;
        }
        let Some(tier) = tier_after(ryzen) else { return UNKNOWN };
        let base: i32 = match tier {
            3 => 35,
            5 => 50,
            7 => 62,
            _ => 74,
        };
        // "7800X3D": series 7. "AI 9 HX 370" has no four digits.
        let model = w[ryzen + 1..].iter().filter_map(|x| number(x)).find(|(n, _)| *n >= 1000);
        let Some((model, suffix)) = model else { return clamp(base + if has(&w, "ai") { 10 } else { 0 }) };
        let series = match model / 1000 {
            1 => -22,
            2 => -18,
            3 => -10,
            4 => -8,
            5 => 0,
            6 => 2,
            7 => 10,
            8 => 8,
            _ => 15,
        };
        let kind = match suffix {
            "x3d" => 8,
            "x" | "xt" => 2,
            "u" => -12,
            "h" | "hs" => -3,
            "g" | "ge" => -4,
            _ => 0,
        };
        return clamp(base + series + kind);
    }
    if let Some(ultra) = at("ultra") {
        let Some(tier) = tier_after(ultra) else { return UNKNOWN };
        let base: i32 = match tier {
            3 => 45,
            5 => 62,
            7 => 74,
            _ => 86,
        };
        let model = w[ultra + 1..].iter().filter_map(|x| number(x)).find(|(n, _)| *n >= 100);
        let (series, suffix) = model.map_or((1, ""), |(n, s)| (n / 100, s));
        let kind = match suffix {
            "k" | "kf" => 3,
            "u" => -14,
            "v" => -10,
            "h" => -4,
            _ => 0,
        };
        return clamp(base + if series >= 2 { 5 } else { 0 } + kind);
    }
    // Intel Core: "i7 13700K".
    let core = w.iter().position(|x| matches!(x.as_str(), "i3" | "i5" | "i7" | "i9"));
    if let Some(i) = core {
        let base: i32 = match w[i].as_str() {
            "i3" => 35,
            "i5" => 50,
            "i7" => 62,
            _ => 74,
        };
        let Some((model, suffix)) = w[i + 1..].iter().find_map(|x| number(x)) else { return clamp(base - 12) };
        // 13700 and 1235U: generation 13 and 12. 8700 and 9750H: 8 and 9.
        let generation = match model {
            10_000.. => model / 1000,
            1_000..=1_999 => model / 100,
            _ => model / 1000,
        };
        let kind = match suffix {
            "k" | "kf" | "ks" => 3,
            "u" | "y" | "p" => -14,
            s if s.starts_with('g') => -14,
            "h" => -3,
            _ => 0,
        };
        return clamp(base + (generation.min(20) as i32 - 10) * 4 + kind);
    }
    if ["pentium", "celeron", "athlon", "atom", "fx"].iter().any(|k| has(&w, k)) {
        return 15;
    }
    if has(&w, "duo") || has(&w, "quad") {
        return 8;
    }
    UNKNOWN
}

/// What happened to a pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verb {
    Installed,
    Updated,
}

/// The newest pack installed or updated on a PC.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackNews {
    /// The pack's name on screen.
    pub pack: String,
    #[serde(default)]
    pub version: String,
    pub verb: Verb,
    /// When (seconds since 1970).
    pub t: u64,
}

impl PackNews {
    /// Safe to store and show at `now`, or `None`: no name, or a week old. A
    /// PC whose clock runs ahead counts as `now`.
    pub fn cleaned(mut self, now: u64) -> Option<PackNews> {
        self.pack = plain(&self.pack, NAME_CHARS);
        self.version = plain(&self.version, VERSION_CHARS);
        self.t = self.t.min(now);
        (!self.pack.is_empty() && self.fresh(now)).then_some(self)
    }

    /// Still worth showing?
    pub fn fresh(&self, now: u64) -> bool {
        now.saturating_sub(self.t) < NEWS_SECONDS
    }

    /// "Updated Banada SMP to 2.0.3".
    pub fn words(&self) -> String {
        let (verb, to) = match self.verb {
            Verb::Installed => ("Installed", ""),
            Verb::Updated => ("Updated", "to "),
        };
        if self.version.is_empty() {
            format!("{verb} {}", self.pack)
        } else {
            format!("{verb} {} {to}{}", self.pack, self.version)
        }
    }

    /// "Sam updated Banada SMP to 2.0.3".
    pub fn line(&self, owner: &str) -> String {
        let words = self.words();
        let mut rest = words.chars();
        let first = rest.next().map(|c| c.to_ascii_lowercase()).unwrap_or_default();
        format!("{owner} {first}{}", rest.as_str())
    }
}

/// For a `serde` field: one that can't be read counts as not there, so it
/// doesn't cost the whole post or card.
pub(crate) fn lenient_pc<'de, D: Deserializer<'de>>(d: D) -> Result<Option<PcCard>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value::<PcCard>(value).ok().map(PcCard::cleaned))
}

/// The same for the news. Who stores or shows it checks its age (`cleaned`).
pub(crate) fn lenient_news<'de, D: Deserializer<'de>>(d: D) -> Result<Option<PackNews>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pc::{Disk, Graphics};

    fn card(processor: &str, graphics: &str, memory_gb: u32, storage: Storage) -> PcCard {
        PcCard { processor: processor.into(), graphics: graphics.into(), memory_gb, storage }
    }

    fn gpu(name: &str) -> u32 {
        graphics_score(name)
    }

    fn cpu(name: &str) -> u32 {
        processor_score(name)
    }

    #[test]
    fn stronger_graphics_cards_score_higher() {
        let ladder = [
            "Microsoft Basic Display Adapter",
            "Intel(R) UHD Graphics 620",
            "Intel(R) Iris(R) Xe Graphics",
            "NVIDIA GeForce GTX 1050 Ti",
            "NVIDIA GeForce GTX 1060 6GB",
            "NVIDIA GeForce RTX 2060",
            "AMD Radeon RX 6600",
            "NVIDIA GeForce RTX 3060",
            "NVIDIA GeForce RTX 4070",
            "AMD Radeon RX 7800 XT",
            "AMD Radeon RX 7900 XTX",
            "NVIDIA GeForce RTX 4090",
            "NVIDIA GeForce RTX 5090",
        ];
        for pair in ladder.windows(2) {
            assert!(gpu(pair[0]) < gpu(pair[1]), "{} {} / {} {}", pair[0], gpu(pair[0]), pair[1], gpu(pair[1]));
        }
        assert!(gpu("NVIDIA GeForce RTX 4070 Ti SUPER") > gpu("NVIDIA GeForce RTX 4070"));
        assert!(gpu("NVIDIA GeForce RTX 4060 Laptop GPU") < gpu("NVIDIA GeForce RTX 4060"));
        assert!(gpu("Intel(R) Arc(TM) A770 Graphics") > gpu("Intel(R) Arc(TM) Graphics"));
        assert!(gpu("AMD Radeon(TM) Graphics") < gpu("AMD Radeon RX 580 Series"));
        assert!(gpu("AMD Radeon RX 9070 XT") > gpu("AMD Radeon RX 7800 XT"));
        assert_eq!(gpu("Some Future Card 9"), 25);
        assert_eq!(gpu(""), 25);
    }

    #[test]
    fn newer_and_bigger_processors_score_higher() {
        let ladder = [
            "Intel(R) Celeron(R) N4020 CPU @ 1.10GHz",
            "Intel(R) Core(TM) i5-4590 CPU @ 3.30GHz",
            "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
            "AMD Ryzen 5 5600X 6-Core Processor",
            "13th Gen Intel(R) Core(TM) i7-13700K",
            "AMD Ryzen 7 7800X3D 8-Core Processor",
            "AMD Ryzen 9 9950X3D 16-Core Processor",
        ];
        for pair in ladder.windows(2) {
            assert!(cpu(pair[0]) < cpu(pair[1]), "{} {} / {} {}", pair[0], cpu(pair[0]), pair[1], cpu(pair[1]));
        }
        assert!(cpu("AMD Ryzen 5 9600X") > cpu("AMD Ryzen 5 5600") && cpu("AMD Ryzen 5 5600") > cpu("AMD Ryzen 5 2600"));
        assert!(cpu("Intel(R) Core(TM) i7-8700 CPU @ 3.20GHz") < cpu("12th Gen Intel(R) Core(TM) i7-12700"));
        assert!(cpu("Intel(R) Core(TM) Ultra 9 285K") > cpu("Intel(R) Core(TM) Ultra 7 155H"));
        assert!(cpu("Intel(R) Core(TM) Ultra 7 155H") > cpu("Intel(R) Core(TM) Ultra 5 125U"));
        assert!(cpu("AMD Ryzen AI 9 HX 370 w/ Radeon 890M") > cpu("AMD Ryzen 5 7535HS"));
        assert_eq!(cpu("Something Else 3000"), 35);
    }

    #[test]
    fn the_score_puts_whole_pcs_in_order() {
        let monster = card("AMD Ryzen 7 7800X3D 8-Core Processor", "NVIDIA GeForce RTX 4090", 64, Storage::Ssd);
        let middle = card("12th Gen Intel(R) Core(TM) i5-12400F", "NVIDIA GeForce RTX 3060", 16, Storage::Ssd);
        let laptop = card("11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz", "Intel(R) UHD Graphics", 8, Storage::Ssd);
        assert_eq!([&monster, &middle, &laptop].map(|p| (p.score(), p.tier())), [(908, "Monster"), (582, "Strong"), (332, "Starter")]);
        // Each part counts, and more is never worse.
        let memory: Vec<u32> = [4, 8, 16, 32, 64].map(|gb| PcCard { memory_gb: gb, ..middle.clone() }.score()).to_vec();
        assert!(memory.is_sorted_by(|a, b| a < b), "{memory:?}");
        let disk = PcCard { storage: Storage::HardDisk, ..middle.clone() };
        assert!(disk.score() < PcCard { storage: Storage::Unknown, ..middle.clone() }.score());
        let empty = PcCard::default().score();
        assert!((250..400).contains(&empty), "{empty}");
        let most = card("AMD Ryzen 9 9950X3D", "NVIDIA GeForce RTX 9999 Ti", u32::MAX, Storage::Ssd).score();
        assert!(most <= 1000, "{most}");
    }

    #[test]
    fn a_card_takes_four_facts_and_the_real_graphics_card() {
        let graphics = |name: &str| Graphics { name: name.into(), ..Graphics::default() };
        let pc = PcInfo {
            windows: "Windows 11".into(),
            processor: "AMD Ryzen 7 7800X3D 8-Core Processor".into(),
            memory_mb: 32_600,
            graphics: vec![graphics("AMD Radeon(TM) Graphics"), graphics("NVIDIA GeForce RTX 4070")],
            disks: vec![Disk { name: "C:".into(), hard_disk: Some(false), ..Disk::default() }],
            ..PcInfo::default()
        };
        let got = PcCard::from_pc(&pc);
        assert_eq!(got, card("AMD Ryzen 7 7800X3D 8-Core Processor", "NVIDIA GeForce RTX 4070", 32, Storage::Ssd));
        let sent = serde_json::to_value(&got).unwrap();
        let keys: Vec<&str> = sent.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["graphics", "memory_gb", "processor", "storage"]);
        // A real card wins over a better-scoring built-in one.
        let old = PcInfo { graphics: vec![graphics("AMD Radeon 780M Graphics"), graphics("NVIDIA GeForce GT 710")], ..PcInfo::default() };
        assert_eq!(PcCard::from_pc(&old).graphics, "NVIDIA GeForce GT 710");
        assert_eq!(PcCard::from_pc(&PcInfo::default()), PcCard::default());
    }

    #[test]
    fn what_was_sent_is_cut_down() {
        let got = card(&format!(" a\u{7}b\u{202e}{}", "x".repeat(500)), "g\n", u32::MAX, Storage::Ssd).cleaned();
        assert!(got.processor.starts_with("abx") && got.processor.chars().count() == 80);
        assert_eq!((got.graphics.as_str(), got.memory_gb), ("g", 4096));
        let read: PcCard = serde_json::from_str(r#"{"processor":"p","storage":"holographic","more":1}"#).unwrap();
        assert_eq!((read.processor.as_str(), read.storage), ("p", Storage::Unknown));
    }

    #[test]
    fn news_reads_like_a_sentence_and_lasts_a_week() {
        let news = PackNews { pack: "Banada SMP".into(), version: "2.0.3".into(), verb: Verb::Updated, t: 1_000_000 };
        assert_eq!(news.words(), "Updated Banada SMP to 2.0.3");
        assert_eq!(news.line("Sam"), "Sam updated Banada SMP to 2.0.3");
        assert_eq!(PackNews { verb: Verb::Installed, ..news.clone() }.words(), "Installed Banada SMP 2.0.3");
        assert_eq!(PackNews { version: String::new(), ..news.clone() }.words(), "Updated Banada SMP");
        assert!(news.clone().cleaned(1_000_000 + NEWS_SECONDS - 1).is_some());
        assert_eq!(news.clone().cleaned(1_000_000 + NEWS_SECONDS), None);
        assert_eq!(news.clone().cleaned(5).unwrap().t, 5, "a clock that runs ahead");
        assert_eq!(PackNews { pack: " \u{7} ".into(), ..news }.cleaned(1_000_000), None);
    }
}
