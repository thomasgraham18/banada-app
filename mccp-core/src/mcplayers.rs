//! Players on the owner's Minecraft server: who is online (read from the
//! console as people join and leave, and from `list`), the whitelist,
//! operators and bans (read from the server's JSON files), and the console
//! commands that change them. Names are checked before they go into a
//! command, so nothing else can ride along.

use std::{collections::BTreeSet, fs, path::Path};

use serde::Deserialize;

/// Something the console said about players.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerEvent {
    Joined(String),
    Left(String),
    /// The answer to `list`: everyone online now.
    List(Vec<String>),
}

/// The message part of a server log line: after the first `]: `, which ends
/// the `[time] [thread/LEVEL] [logger]: ` prefix. Chat comes later.
fn message(line: &str) -> &str {
    let message = match line.find("]: ") {
        Some(i) => &line[i + 3..],
        None => line,
    };
    system(message)
}

/// Minecraft 26.4 puts this before the server's own announcements and
/// command answers. A player's chat starts with `<name>`, so it can't.
pub(crate) fn system(message: &str) -> &str {
    message.strip_prefix("System chat: ").unwrap_or(message)
}

/// A Minecraft account name: 1 to 16 letters, digits or underscores.
pub fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Read one console line.
pub fn parse_event(line: &str) -> Option<PlayerEvent> {
    let msg = message(line).trim();
    if let Some(name) = msg.strip_suffix(" joined the game") {
        return valid_name(name).then(|| PlayerEvent::Joined(name.to_owned()));
    }
    if let Some(name) = msg.strip_suffix(" left the game") {
        return valid_name(name).then(|| PlayerEvent::Left(name.to_owned()));
    }
    // "There are 2 of a max of 20 players online: Steve, Alex"
    if msg.starts_with("There are ") && msg.contains(" players online") {
        let names = msg.split_once(':').map(|(_, rest)| rest).unwrap_or("");
        let list = names.split(',').map(str::trim).filter(|n| valid_name(n)).map(str::to_owned).collect();
        return Some(PlayerEvent::List(list));
    }
    None
}

/// Who is online, kept up to date from console lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Online {
    pub names: BTreeSet<String>,
    /// The console line read up to.
    pub seq: u64,
}

impl Online {
    pub fn apply(&mut self, event: PlayerEvent) {
        match event {
            PlayerEvent::Joined(n) => {
                self.names.insert(n);
            }
            PlayerEvent::Left(n) => {
                self.names.remove(&n);
            }
            PlayerEvent::List(list) => self.names = list.into_iter().collect(),
        }
    }
}

#[derive(Deserialize)]
struct Entry {
    name: Option<String>,
}

/// Names in one of the server's player files (`whitelist.json`, `ops.json`,
/// `banned-players.json`), sorted. Missing or unreadable: empty.
pub fn read_names(server: &Path, file: &str) -> Vec<String> {
    let Ok(bytes) = fs::read(server.join(file)) else { return Vec::new() };
    let entries: Vec<Entry> = serde_json::from_slice(&bytes).unwrap_or_default();
    let mut names: Vec<String> = entries.into_iter().filter_map(|e| e.name).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

pub const WHITELIST: &str = "whitelist.json";
pub const OPS: &str = "ops.json";
pub const BANNED: &str = "banned-players.json";

/// What can be done to a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Kick,
    Op,
    Deop,
    WhitelistAdd,
    WhitelistRemove,
    Ban,
    Pardon,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Kick => "Kick",
            Action::Op => "Make operator",
            Action::Deop => "Remove operator",
            Action::WhitelistAdd => "Add to whitelist",
            Action::WhitelistRemove => "Remove from whitelist",
            Action::Ban => "Ban",
            Action::Pardon => "Unban",
        }
    }
}

/// The console command for an action, if the name is a real account name.
pub fn command(action: Action, name: &str) -> Option<String> {
    if !valid_name(name) {
        return None;
    }
    Some(match action {
        Action::Kick => format!("kick {name}"),
        Action::Op => format!("op {name}"),
        Action::Deop => format!("deop {name}"),
        Action::WhitelistAdd => format!("whitelist add {name}"),
        Action::WhitelistRemove => format!("whitelist remove {name}"),
        Action::Ban => format!("ban {name}"),
        Action::Pardon => format!("pardon {name}"),
    })
}

/// A chat message from the server to everyone (`say`), on one line.
pub fn say(text: &str) -> String {
    let one_line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    format!("say {}", one_line.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_joins_leaves_and_lists() {
        assert_eq!(parse_event("[12:00:01] [Server thread/INFO]: Steve joined the game"), Some(PlayerEvent::Joined("Steve".into())));
        assert_eq!(
            parse_event("[12:00:01] [Server thread/INFO] [minecraft/MinecraftServer]: Alex_2 left the game"),
            Some(PlayerEvent::Left("Alex_2".into()))
        );
        assert_eq!(
            parse_event("[12:00:02] [Server thread/INFO]: There are 2 of a max of 20 players online: Steve, Alex"),
            Some(PlayerEvent::List(vec!["Steve".into(), "Alex".into()]))
        );
        assert_eq!(parse_event("[12:00:02] [Server thread/INFO]: There are 0 of a max of 20 players online: "), Some(PlayerEvent::List(vec![])));
        // Chat can't fake a join: "<Bob> Steve joined the game" isn't a name.
        assert_eq!(parse_event("[12:00:03] [Server thread/INFO]: <Bob> Steve joined the game"), None);
        assert_eq!(parse_event("[12:00:03] [Server thread/INFO]: Done (3.2s)!"), None);
        assert_eq!(parse_event("[12:00:03] [Server thread/INFO]: <Bob> x]: Steve left the game"), None);
        // As Minecraft 26.4 writes them.
        assert_eq!(parse_event("[12:00:04] [Server thread/INFO]: System chat: Steve joined the game"), Some(PlayerEvent::Joined("Steve".into())));
        assert_eq!(
            parse_event("[12:00:04] [Server thread/INFO]: System chat: There are 1 of a max of 20 players online: Steve"),
            Some(PlayerEvent::List(vec!["Steve".into()]))
        );

        let mut online = Online::default();
        online.apply(PlayerEvent::Joined("Steve".into()));
        online.apply(PlayerEvent::Joined("Alex".into()));
        online.apply(PlayerEvent::Left("Steve".into()));
        assert_eq!(online.names.iter().collect::<Vec<_>>(), ["Alex"]);
        online.apply(PlayerEvent::List(vec!["Zed".into()]));
        assert_eq!(online.names.iter().collect::<Vec<_>>(), ["Zed"]);
    }

    #[test]
    fn builds_only_safe_commands() {
        assert_eq!(command(Action::WhitelistAdd, "Steve").as_deref(), Some("whitelist add Steve"));
        assert_eq!(command(Action::Kick, "a_b"), Some("kick a_b".into()));
        for bad in ["", "Steve\nstop", "Steve op", "seventeen_letters", "a;b"] {
            assert!(command(Action::Op, bad).is_none(), "{bad:?}");
        }
        assert_eq!(say("Restart in 5\nminutes"), "say Restart in 5 minutes");
    }

    #[test]
    fn reads_player_files() {
        let dir = std::env::temp_dir().join(format!("banada-mcplayers-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(WHITELIST), r#"[{"uuid":"1","name":"zed"},{"uuid":"2","name":"Alex"}]"#).unwrap();
        fs::write(dir.join(OPS), "not json").unwrap();
        assert_eq!(read_names(&dir, WHITELIST), ["Alex", "zed"]);
        assert!(read_names(&dir, OPS).is_empty());
        assert!(read_names(&dir, BANNED).is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
