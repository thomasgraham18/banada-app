//! Friends another program wants on the whitelist. That program writes
//! [`WANTED`] into the server folder; whoever runs the server applies it to
//! `whitelist.json` here and remembers what it added in [`ADDED`].
//!
//! The one rule: **an entry somebody added by hand is never removed.** Only
//! entries listed in [`ADDED`] are ever taken off, and where there is doubt
//! an entry counts as the owner's.

use std::{fs, io::ErrorKind, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    mcplayers::{system, valid_name, WHITELIST},
    mcprocess::write_replacing,
};

/// Who should be on the whitelist, written by another program.
pub const WANTED: &str = "banada-friends.json";
/// What was added from [`WANTED`], and who the owner took off again.
pub const ADDED: &str = "banada-friends-added.json";

const SCHEMA: u32 = 1;
const MAX_BYTES: u64 = 256 * 1024;
const MAX_FRIENDS: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Friend {
    /// Stays the same for one person, whatever their Minecraft account.
    pub key: String,
    /// What to call them on screen.
    #[serde(default)]
    pub who: String,
    /// Their Minecraft account.
    pub uuid: String,
    /// Their Minecraft name.
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Wanted {
    pub schema: u32,
    pub friends: Vec<Friend>,
}

impl Wanted {
    pub fn new(friends: Vec<Friend>) -> Wanted {
        Wanted { schema: SCHEMA, friends }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub schema: u32,
    /// On the whitelist because of us: the only entries we may remove.
    #[serde(default)]
    pub ours: Vec<Friend>,
    /// Taken off by the owner: not added again until the owner says so.
    #[serde(default)]
    pub kept_out: Vec<Friend>,
    /// Wanted, but on the list by the owner's hand. Never removed by us; if
    /// the owner removes one, they stay out.
    #[serde(default)]
    pub hand: Vec<Friend>,
}

impl Default for Record {
    fn default() -> Self {
        Record { schema: SCHEMA, ours: Vec::new(), kept_out: Vec::new(), hand: Vec::new() }
    }
}

/// A whitelist change somebody typed, as the console reported it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandEvent {
    Added(String),
    Removed(String),
}

/// Read a console line. The log prefix is cut at its **first** `]: `, so chat
/// that contains one can't pretend to be the server.
pub fn parse_event(line: &str) -> Option<HandEvent> {
    let mut msg = system(line.split_once("]: ").map_or(line, |(_, msg)| msg).trim());
    // Done by an operator in game: "[Alex: Added Steve to the whitelist]".
    if let Some(inner) = msg.strip_prefix('[').and_then(|m| m.strip_suffix(']')) {
        let (by, rest) = inner.split_once(": ")?;
        if !valid_name(by) {
            return None;
        }
        msg = rest;
    }
    let named = |start: &str, end: &str| msg.strip_prefix(start)?.strip_suffix(end).filter(|n| valid_name(n)).map(str::to_owned);
    named("Added ", " to the whitelist")
        .map(HandEvent::Added)
        .or_else(|| named("Removed ", " from the whitelist").map(HandEvent::Removed))
}

/// A UUID as 32 lowercase hex digits, whatever dashes it came with.
fn plain(uuid: &str) -> Option<String> {
    let plain: String = uuid.chars().filter(|c| *c != '-').map(|c| c.to_ascii_lowercase()).collect();
    (plain.len() == 32 && plain.chars().all(|c| c.is_ascii_hexdigit())).then_some(plain)
}

fn dashed(plain: &str) -> String {
    format!("{}-{}-{}-{}-{}", &plain[..8], &plain[8..12], &plain[12..16], &plain[16..20], &plain[20..])
}

/// A UUID the way Minecraft writes it, from any spelling of it.
pub fn dashed_uuid(uuid: &str) -> Option<String> {
    plain(uuid).map(|u| dashed(&u))
}

fn same_uuid(a: &str, b: &str) -> bool {
    plain(a).is_some_and(|a| plain(b) == Some(a))
}

fn listed(entry: &Value, uuid: &str) -> bool {
    entry.get("uuid").and_then(Value::as_str).is_some_and(|u| same_uuid(u, uuid))
}

fn named(entry: &Value, name: &str) -> bool {
    entry.get("name").and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(name))
}

/// What a pass changed, by Minecraft name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

/// Work out the new whitelist and record. `wanted` is `None` when nobody is
/// asking for anything: then only the record is kept up to date.
/// `have_list` is false when there is no `whitelist.json` at all.
fn plan(
    list: &mut Vec<Value>,
    record: &mut Record,
    wanted: Option<&[Friend]>,
    events: &[HandEvent],
    online_mode: bool,
    have_list: bool,
) -> Changes {
    let mut changes = Changes::default();
    // 1. What was typed. It is checked against the list, which is the truth.
    for event in events {
        match event {
            HandEvent::Added(name) if list.iter().any(|e| named(e, name)) => {
                record.ours.retain(|f| !f.name.eq_ignore_ascii_case(name));
                record.kept_out.retain(|f| !f.name.eq_ignore_ascii_case(name));
            }
            HandEvent::Removed(name) if !list.iter().any(|e| named(e, name)) => {
                while let Some(i) = record.ours.iter().position(|f| f.name.eq_ignore_ascii_case(name)) {
                    let friend = record.ours.remove(i);
                    record.kept_out.push(friend);
                }
                while let Some(i) = record.hand.iter().position(|f| f.name.eq_ignore_ascii_case(name)) {
                    let friend = record.hand.remove(i);
                    record.kept_out.push(friend);
                }
            }
            _ => {}
        }
    }
    // Back on the list without us: the owner let them in again.
    record.kept_out.retain(|f| !list.iter().any(|e| listed(e, &f.uuid)));
    let wants = |f: &Friend| wanted.is_some_and(|w| w.iter().any(|w| w.key == f.key && same_uuid(&w.uuid, &f.uuid)));
    // 2. Ours, but gone from the list: somebody removed them.
    let mut gone = Vec::new();
    record.ours.retain(|f| {
        let there = list.iter().any(|e| listed(e, &f.uuid));
        if !there && have_list && wants(f) {
            gone.push(f.clone());
        }
        there
    });
    // The same for the owner's own entries of people who are wanted: else
    // taking one off would only have us add it back.
    record.hand.retain(|f| {
        let there = list.iter().any(|e| listed(e, &f.uuid));
        if !there && have_list && wants(f) {
            gone.push(f.clone());
        }
        there && wants(f)
    });
    record.kept_out.extend(gone);
    let Some(wanted) = wanted else { return changes };
    // 3. Ours, and no longer wanted.
    record.ours.retain(|f| {
        if wants(f) {
            return true;
        }
        list.retain(|e| !listed(e, &f.uuid));
        changes.removed.push(f.name.clone());
        false
    });
    for friend in wanted {
        let noted = record.ours.iter().chain(&record.hand).any(|f| same_uuid(&f.uuid, &friend.uuid));
        if !noted && list.iter().any(|e| listed(e, &friend.uuid)) {
            record.hand.push(friend.clone());
        }
    }
    // 4. Wanted, not there yet. With online mode off a name proves nothing.
    for friend in wanted.iter().filter(|_| online_mode) {
        let Some(uuid) = plain(&friend.uuid) else { continue };
        let kept = record.kept_out.iter().any(|f| f.key == friend.key || same_uuid(&f.uuid, &friend.uuid));
        if kept || !valid_name(&friend.name) || list.iter().any(|e| listed(e, &friend.uuid)) {
            continue;
        }
        list.push(json!({ "uuid": dashed(&uuid), "name": friend.name }));
        record.ours.push(friend.clone());
        changes.added.push(friend.name.clone());
    }
    changes
}

/// The bytes of a file in the server folder; `None` when there is none.
fn read(server: &Path, file: &str) -> Result<Option<Vec<u8>>, String> {
    let path = server.join(file);
    match fs::metadata(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Couldn't read {file}: {e}")),
        Ok(meta) if meta.len() > MAX_BYTES => return Err(format!("{file} is far bigger than it should be.")),
        Ok(_) => {}
    }
    fs::read(path).map(Some).map_err(|e| format!("Couldn't read {file}: {e}"))
}

/// Who is asked for; `None` when there is no [`WANTED`] file. A file that
/// can't be read is an error, never an empty list.
pub fn wanted(server: &Path) -> Result<Option<Vec<Friend>>, String> {
    let Some(bytes) = read(server, WANTED)? else { return Ok(None) };
    let file: Wanted = serde_json::from_slice(&bytes).map_err(|_| format!("{WANTED} is damaged."))?;
    if file.schema != SCHEMA {
        return Err(format!("{WANTED} is from a newer version of Banada. Update this app."));
    }
    if file.friends.len() > MAX_FRIENDS {
        return Err(format!("{WANTED} lists too many people."));
    }
    Ok(Some(file.friends))
}

pub fn record(server: &Path) -> Result<Record, String> {
    let Some(bytes) = read(server, ADDED)? else { return Ok(Record::default()) };
    let record: Record = serde_json::from_slice(&bytes).map_err(|_| format!("{ADDED} is damaged."))?;
    if record.schema != SCHEMA {
        return Err(format!("{ADDED} is from a newer version of Banada. Update this app."));
    }
    Ok(record)
}

fn write_json(server: &Path, file: &str, value: &impl Serialize) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    write_replacing(&server.join(file), &bytes).map_err(|e| e.to_string())
}

/// One pass over the server folder. Only call it for a server this process
/// runs, or is about to start: `whitelist.json` is the server's own file.
pub fn apply(server: &Path, events: &[HandEvent], online_mode: bool) -> Result<Changes, String> {
    let wanted = wanted(server)?;
    let mut record = record(server)?;
    if wanted.is_none() && record.ours.is_empty() && record.kept_out.is_empty() && record.hand.is_empty() {
        return Ok(Changes::default());
    }
    let before = read(server, WHITELIST)?;
    let mut list: Vec<Value> = match &before {
        Some(bytes) => serde_json::from_slice(bytes).map_err(|_| format!("{WHITELIST} is damaged."))?,
        None => Vec::new(),
    };
    let old_list = list.clone();
    let old_record = record.clone();
    let changes = plan(&mut list, &mut record, wanted.as_deref(), events, online_mode, before.is_some());
    if list != old_list {
        // Changed while we were working: leave it, and do this next time.
        if read(server, WHITELIST)? != before {
            return Err(format!("{WHITELIST} changed just now; trying again."));
        }
        write_json(server, WHITELIST, &list)?;
    }
    if record != old_record {
        if let Err(e) = write_json(server, ADDED, &record) {
            // Never leave an entry we added without a note that it is ours.
            if list != old_list {
                let _ = write_json(server, WHITELIST, &old_list);
            }
            return Err(e);
        }
    }
    Ok(changes)
}

/// The owner removes somebody we added: they stay out. `false` if the name
/// isn't one of ours. The caller applies the whitelist change with [`apply`].
pub fn keep_out(server: &Path, name: &str) -> Result<bool, String> {
    let mut record = record(server)?;
    let Some(i) = record.ours.iter().position(|f| f.name.eq_ignore_ascii_case(name)) else { return Ok(false) };
    let old = record.clone();
    let friend = record.ours.remove(i);
    let before = read(server, WHITELIST)?;
    let mut list: Vec<Value> = match &before {
        Some(bytes) => serde_json::from_slice(bytes).map_err(|_| format!("{WHITELIST} is damaged."))?,
        None => Vec::new(),
    };
    list.retain(|e| !listed(e, &friend.uuid));
    record.kept_out.push(friend);
    write_json(server, ADDED, &record)?;
    // Were the note kept while they are still listed, the next pass would
    // take the entry for one the owner put back, and never remove it.
    if let Err(e) = write_json(server, WHITELIST, &list) {
        let _ = write_json(server, ADDED, &old);
        return Err(e);
    }
    Ok(true)
}

/// The owner adds one of ours by hand: it is the owner's entry from now on.
pub fn make_owners(server: &Path, name: &str) -> Result<bool, String> {
    let mut record = record(server)?;
    let count = record.ours.len();
    record.ours.retain(|f| !f.name.eq_ignore_ascii_case(name));
    if record.ours.len() == count {
        return Ok(false);
    }
    write_json(server, ADDED, &record)?;
    Ok(true)
}

/// Undo [`keep_out`].
pub fn let_in(server: &Path, key: &str) -> Result<(), String> {
    let mut record = record(server)?;
    record.kept_out.retain(|f| f.key != key);
    write_json(server, ADDED, &record)
}

#[cfg(test)]
mod tests;
