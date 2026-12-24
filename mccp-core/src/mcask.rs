//! What the panel asks a running server by itself, and what it reads beside
//! the answers: a player's health and level (the console's own `data get`),
//! how fast the server ticks, deaths, hours played and last visit from the
//! world's own files, and the ready-made commands. Nothing here changes the world.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::{
    mcplayers::{system, valid_name},
    mcserver::Loader,
    mcstats,
};

/// The message of a server log line, without its time and thread.
fn message(line: &str) -> &str {
    system(line.find("]: ").map_or(line, |i| &line[i + 3..])).trim()
}

/// The two questions about a player. `None`: not an account name.
pub fn vital_questions(name: &str) -> Option<[String; 2]> {
    valid_name(name).then(|| [format!("data get entity {name} Health"), format!("data get entity {name} XpLevel")])
}

/// One answer to [`vital_questions`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Vital {
    /// In half hearts; 20 is a full bar.
    Health(f32),
    Level(u32),
}

/// Read an answer about `name`. The server writes a health as a number with an
/// `f` after it and a level as a whole number, which tells them apart. Chat
/// starts with `<name>`, so a player can't fake one.
pub fn parse_vital(line: &str, name: &str) -> Option<Vital> {
    let value = message(line).strip_prefix(name)?.strip_prefix(" has the following entity data: ")?;
    match value.strip_suffix('f') {
        Some(number) => number.parse().ok().filter(|h: &f32| h.is_finite() && *h >= 0.0).map(Vital::Health),
        None => value.parse().ok().map(Vital::Level),
    }
}

/// May this line be hidden as the answer to a question about `name`?
pub fn is_vital_answer(line: &str, name: &str) -> bool {
    parse_vital(line, name).is_some() || message(line) == "No entity was found"
}

/// The command that says how fast the server runs, for this kind of server.
pub fn speed_question(loader: Loader) -> &'static str {
    match loader {
        Loader::Fabric | Loader::Vanilla | Loader::Unknown => "tick query",
        _ => mcstats::tps_command(loader),
    }
}

/// Ticks a second (20 is full speed) from one line of the answer.
pub fn parse_speed(line: &str) -> Option<f32> {
    let msg = message(line);
    let number = |text: &str| text.split(|c: char| !(c.is_ascii_digit() || c == '.')).find(|s| !s.is_empty())?.parse::<f32>().ok();
    // Vanilla and Fabric: "Average time per tick: 3.1ms (Target: 50.0ms)".
    if let Some(rest) = msg.strip_prefix("Average time per tick:") {
        let ms = number(rest)?;
        return Some(if ms <= 50.0 { 20.0 } else { 1000.0 / ms });
    }
    // NeoForge: "Overall: 20.000 TPS (3.1 ms/tick)".
    if let Some(rest) = msg.strip_prefix("Overall:").filter(|r| r.contains("TPS")) {
        return number(rest).map(|t| t.min(20.0));
    }
    // Paper: "TPS from last 1m, 5m, 15m: 20.0, 20.0, 20.0".
    let rest = msg.strip_prefix("TPS from last")?.split_once(':')?.1;
    number(rest).map(|t| t.min(20.0))
}

/// May this line be hidden as part of the answer to [`speed_question`]?
pub fn is_speed_answer(line: &str) -> bool {
    let msg = message(line);
    parse_speed(line).is_some()
        || ["The game is running", "The game is sprinting", "The game is frozen", "Target tick rate:", "Percentiles:"]
            .iter()
            .any(|p| msg.starts_with(p))
        || (msg.contains(" TPS (") && msg.contains("ms/tick"))
}

/// The ready-made commands: (what it does, the command).
pub fn handy(loader: Loader, minecraft: Option<&str>) -> Vec<(&'static str, String)> {
    let mut all = vec![
        ("Make it day", "time set day".to_owned()),
        ("Stop the rain", "weather clear".to_owned()),
        ("Save the world now", "save-all".to_owned()),
        ("Who is on", "list".to_owned()),
    ];
    // Game rules were renamed in 1.21.11; without a version, neither is offered.
    if let Some(version) = minecraft {
        let rule = if renamed_rules(version) { "keep_inventory" } else { "keepInventory" };
        all.push(("Keep things when you die", format!("gamerule {rule} true")));
    }
    all.push(("How fast is it running", speed_question(loader).to_owned()));
    all
}

fn renamed_rules(version: &str) -> bool {
    let mut parts = version.split(['.', '-', ' ']).map(|p| p.parse::<u32>().unwrap_or(0));
    let numbers = (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    numbers >= (1, 21, 11)
}

/// Far more than a server's player files ever are: a bigger one is not read.
const MAX_FILE: u64 = 4 * 1024 * 1024;

fn read_small(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path).ok()?.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_FILE).then_some(bytes)
}

/// A player's id from the server's `usercache.json`, else its whitelist (the
/// cache forgets people who have not been on for a month).
fn uuid_of(server: &Path, name: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Entry {
        name: String,
        uuid: String,
    }
    let found = ["usercache.json", crate::mcplayers::WHITELIST].iter().find_map(|file| {
        let all: Vec<Entry> = serde_json::from_slice(&read_small(&server.join(file))?).ok()?;
        all.into_iter().find(|e| e.name.eq_ignore_ascii_case(name))
    })?;
    // It goes into a path.
    let plain = found.uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    (plain && !found.uuid.is_empty()).then_some(found.uuid)
}

/// A player's file in the world: `new` since 26.1, `old` before.
fn player_file(server: &Path, level: &str, [new, old]: [&str; 2], file: &str) -> Option<PathBuf> {
    let world = server.join(level);
    [world.join(new), world.join(old)].into_iter().map(|d| d.join(file)).find(|p| p.is_file())
}

/// One of a player's own counts in the world's statistics. `None`: no readable
/// statistics for them. A count they never made is left out, so it is 0.
fn counted(server: &Path, level: &str, name: &str, count: &str) -> Option<u64> {
    let uuid = uuid_of(server, name)?;
    let path = player_file(server, level, ["players/stats", "stats"], &format!("{uuid}.json"))?;
    let stats: serde_json::Value = serde_json::from_slice(&read_small(&path)?).ok()?;
    let custom = stats.get("stats")?.get("minecraft:custom");
    Some(custom.and_then(|c| c.get(count)).and_then(serde_json::Value::as_u64).unwrap_or(0))
}

/// How often a player has died, as the world's statistics last saved it (the
/// server writes them when it saves, so it can be some minutes behind).
pub fn deaths(server: &Path, level: &str, name: &str) -> Option<u32> {
    counted(server, level, name, "minecraft:deaths").map(|n| u32::try_from(n).unwrap_or(u32::MAX))
}

/// How long a player has been on this server, in whole minutes (the game counts
/// 20 ticks a second). `None` when the world doesn't say.
pub fn minutes_played(server: &Path, level: &str, name: &str) -> Option<u64> {
    counted(server, level, name, "minecraft:play_time").map(|ticks| ticks / (20 * 60)).filter(|m| *m > 0)
}

/// When the server last saved this player, which is about when they were last on.
pub fn last_seen(server: &Path, level: &str, name: &str) -> Option<SystemTime> {
    let uuid = uuid_of(server, name)?;
    let path = player_file(server, level, ["players/data", "playerdata"], &format!("{uuid}.dat"))?;
    fs::metadata(path).ok()?.modified().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: &str = "[12:00:00] [Server thread/INFO]: ";

    #[test]
    fn health_and_level_are_told_apart_and_chat_cannot_fake_them() {
        let line = |v: &str| format!("{AT}Steve has the following entity data: {v}");
        assert_eq!(parse_vital(&line("18.0f"), "Steve"), Some(Vital::Health(18.0)));
        assert_eq!(parse_vital(&line("31"), "Steve"), Some(Vital::Level(31)));
        assert_eq!(parse_vital(&line("18.0f"), "Alex"), None);
        assert_eq!(parse_vital(&format!("{AT}<Bob> Steve has the following entity data: 1f"), "Steve"), None);
        assert_eq!(parse_vital(&line("{a: 1}"), "Steve"), None);
        assert_eq!(vital_questions("@a"), None);
    }

    #[test]
    fn speed_is_read_from_each_kind_of_answer() {
        let at = |m: &str| parse_speed(&format!("{AT}{m}"));
        assert_eq!(at("Average time per tick: 3.1ms (Target: 50.0ms)"), Some(20.0));
        assert_eq!(at("Average time per tick: 100.0ms (Target: 50.0ms)"), Some(10.0));
        assert_eq!(at("Overall: 19.500 TPS (51.0 ms/tick)"), Some(19.5));
        assert_eq!(at("TPS from last 1m, 5m, 15m: 18.0, 20.0, 20.0"), Some(18.0));
        assert_eq!(at("<Bob> Average time per tick: 1ms"), None);
        assert!(is_speed_answer(&format!("{AT}Target tick rate: 20.0 per second.")));
    }

    #[test]
    fn game_rules_go_by_the_version() {
        let rule = |v| handy(Loader::Fabric, Some(v)).into_iter().find(|h| h.1.starts_with("gamerule")).unwrap().1;
        assert_eq!(rule("26.4"), "gamerule keep_inventory true");
        assert_eq!(rule("1.21.11"), "gamerule keep_inventory true");
        assert_eq!(rule("1.21.1"), "gamerule keepInventory true");
        assert!(handy(Loader::Fabric, None).iter().all(|h| !h.1.starts_with("gamerule")));
    }

    #[test]
    fn deaths_come_from_the_worlds_statistics() {
        let dir = std::env::temp_dir().join(format!("banada-mcask-{}", std::process::id()));
        let stats = dir.join("world/players/stats");
        fs::create_dir_all(&stats).unwrap();
        fs::write(dir.join("usercache.json"), r#"[{"name":"Steve","uuid":"ab-1"},{"name":"Bad","uuid":"../x"}]"#).unwrap();
        fs::write(stats.join("ab-1.json"), r#"{"stats":{"minecraft:custom":{"minecraft:deaths":14}}}"#).unwrap();
        assert_eq!(deaths(&dir, "world", "steve"), Some(14));
        assert_eq!(deaths(&dir, "world", "Alex"), None);
        assert_eq!(deaths(&dir, "world", "Bad"), None);
        assert_eq!(last_seen(&dir, "world", "Steve"), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn hours_played_survive_missing_damaged_and_huge_files() {
        let dir = std::env::temp_dir().join(format!("banada-mcask-time-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let old = dir.join("world/stats");
        fs::create_dir_all(&old).unwrap();
        let ticks = |n: u64| format!(r#"{{"stats":{{"minecraft:custom":{{"minecraft:play_time":{n}}}}}}}"#);
        let played = || minutes_played(&dir, "world", "Steve");
        // No list of players, then no statistics.
        assert_eq!(played(), None);
        fs::write(dir.join("usercache.json"), r#"[{"name":"Steve","uuid":"ab-1"}]"#).unwrap();
        assert_eq!(played(), None);
        fs::write(old.join("ab-1.json"), ticks(41 * 72_000)).unwrap();
        assert_eq!(played(), Some(41 * 60));
        // The newer folder wins.
        fs::create_dir_all(dir.join("world/players/stats")).unwrap();
        fs::write(dir.join("world/players/stats/ab-1.json"), ticks(2400)).unwrap();
        assert_eq!(played(), Some(2));
        fs::remove_dir_all(dir.join("world/players")).unwrap();
        // Damaged, and without the count.
        for bad in ["", "{\"stats\":", "[]", r#"{"stats":{}}"#] {
            fs::write(old.join("ab-1.json"), bad).unwrap();
            assert_eq!(played(), None, "{bad}");
        }
        // Huge: not read, though it would parse.
        let pad = " ".repeat(MAX_FILE as usize);
        fs::write(old.join("ab-1.json"), ticks(72_000) + &pad).unwrap();
        assert_eq!(played(), None);
        // A damaged or huge cache falls back to the whitelist.
        fs::write(old.join("ab-1.json"), ticks(72_000)).unwrap();
        fs::write(dir.join("usercache.json"), format!(r#"[{{"name":"Steve","uuid":"cd-2"}}]{pad}"#)).unwrap();
        assert_eq!(played(), None);
        fs::write(dir.join("whitelist.json"), r#"[{"name":"steve","uuid":"ab-1"}]"#).unwrap();
        assert_eq!(played(), Some(60));
        fs::write(dir.join("usercache.json"), "not json").unwrap();
        assert_eq!(played(), Some(60));
        let _ = fs::remove_dir_all(dir);
    }
}
