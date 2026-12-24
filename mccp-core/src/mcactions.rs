//! The one-press player buttons as console commands. Every name is checked
//! (`valid_name`) and text is cleaned before it goes into a command. Only
//! vanilla commands, and nothing that takes items or changes the world.
//! Tried on a 26.4 server.

use std::{fs, io::Read, path::Path};

use crate::mcplayers::{system, valid_name};

/// Who must be picked for "me": somebody to bring them to, or go from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    /// Bring them to me.
    ToMe,
    /// Take me to them.
    GoTo,
    Save,
    Unstick,
    /// Ask where they last died; the answer is read by `parse_death`.
    AskDeath,
    Food,
    /// Fill their health bar, and nothing else.
    Heal,
    ToSpawn([i32; 3]),
    Freeze,
    Unfreeze,
    Launch,
    Tiny,
    Giant,
    MoonJump,
    Normal,
    Glow,
    CreeperHiss,
    Fireworks,
}

impl Do {
    pub fn needs_me(self) -> bool {
        matches!(self, Do::ToMe | Do::GoTo)
    }
}

const FROZEN: [&str; 4] = ["movement_speed", "jump_strength", "block_interaction_range", "entity_interaction_range"];
const FREEZE_ID: &str = "banada:freeze";
const SIZE_ID: &str = "banada:size";
const MOON_ID: &str = "banada:moon";

fn effect(name: &str, effect: &str, seconds: &str, level: u8) -> String {
    format!("effect give {name} minecraft:{effect} {seconds} {level} true")
}

fn modifier(name: &str, attribute: &str, id: &str, amount: &str, how: &str) -> String {
    format!("attribute {name} minecraft:{attribute} modifier add {id} {amount} {how}")
}

fn remove(name: &str, attribute: &str, id: &str) -> String {
    format!("attribute {name} minecraft:{attribute} modifier remove {id}")
}

/// The commands for a button pressed on `name`. `me` is the owner's own
/// player. `None`: a name isn't a real account name, or "me" is missing.
pub fn commands(what: Do, name: &str, me: Option<&str>) -> Option<Vec<String>> {
    let me = me.filter(|m| valid_name(m));
    if !valid_name(name) || (what.needs_me() && me.is_none()) {
        return None;
    }
    let n = name;
    Some(match what {
        Do::ToMe => vec![format!("tp {n} {}", me?)],
        Do::GoTo => vec![format!("tp {} {n}", me?)],
        Do::Save => vec![
            effect(n, "instant_health", "1", 4),
            effect(n, "saturation", "5", 4),
            effect(n, "resistance", "30", 4),
            effect(n, "fire_resistance", "30", 0),
            effect(n, "water_breathing", "30", 0),
            effect(n, "slow_falling", "30", 0),
        ],
        // Up to open ground. The Nether has a roof to stay under.
        Do::Unstick => vec![
            format!("execute at {n} unless dimension minecraft:the_nether run spreadplayers ~ ~ 0 8 false {n}"),
            format!("execute at {n} if dimension minecraft:the_nether run spreadplayers ~ ~ 0 16 under 122 false {n}"),
        ],
        Do::AskDeath => vec![format!("data get entity {n} LastDeathLocation")],
        Do::Food => vec![format!("give {n} minecraft:cooked_beef 16")],
        Do::Heal => vec![effect(n, "instant_health", "1", 4)],
        Do::ToSpawn([x, y, z]) => {
            vec![effect(n, "slow_falling", "10", 0), format!("execute in minecraft:overworld run tp {n} {x} {y} {z}")]
        }
        Do::Freeze => {
            let mut all: Vec<String> =
                FROZEN.iter().map(|a| modifier(n, a, FREEZE_ID, "-1", "add_multiplied_total")).collect();
            // Off a boat or horse, and nothing can hurt them while they stand there.
            all.push(format!("ride {n} dismount"));
            all.push(effect(n, "resistance", "infinite", 4));
            all
        }
        Do::Unfreeze => {
            let mut all: Vec<String> = FROZEN.iter().map(|a| remove(n, a, FREEZE_ID)).collect();
            all.push(format!("effect clear {n} minecraft:resistance"));
            all
        }
        Do::Launch => vec![effect(n, "slow_falling", "20", 0), effect(n, "levitation", "2", 9)],
        Do::Tiny => vec![remove(n, "scale", SIZE_ID), modifier(n, "scale", SIZE_ID, "-0.6", "add_multiplied_total")],
        // Resistance: a giant in a small room would otherwise suffocate.
        Do::Giant => vec![
            effect(n, "resistance", "120", 4),
            remove(n, "scale", SIZE_ID),
            modifier(n, "scale", SIZE_ID, "1", "add_multiplied_total"),
        ],
        Do::MoonJump => vec![
            modifier(n, "gravity", MOON_ID, "-0.8", "add_multiplied_total"),
            modifier(n, "safe_fall_distance", MOON_ID, "20", "add_value"),
        ],
        Do::Normal => vec![
            remove(n, "scale", SIZE_ID),
            remove(n, "gravity", MOON_ID),
            remove(n, "safe_fall_distance", MOON_ID),
            format!("effect clear {n} minecraft:glowing"),
        ],
        Do::Glow => vec![effect(n, "glowing", "120", 0)],
        Do::CreeperHiss => vec![format!("execute at {n} run playsound minecraft:entity.creeper.primed hostile {n} ^ ^ ^-2")],
        // Resistance first, in case a ceiling stops the rocket close by.
        Do::Fireworks => vec![
            effect(n, "resistance", "5", 4),
            format!(
                "execute at {n} run summon minecraft:firework_rocket ~ ~3 ~ {{LifeTime:30,FireworksItem:{{id:\"minecraft:firework_rocket\",count:1,components:{{\"minecraft:fireworks\":{{explosions:[{{shape:\"large_ball\",colors:[I;16711680,65535]}}]}}}}}}}}"
            ),
        ],
    })
}

/// Text for inside a command: one line, no more than chat holds.
fn clean(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(200).collect::<String>().trim().to_owned()
}

/// A private message to one player.
pub fn message(name: &str, text: &str) -> Option<String> {
    let text = clean(text);
    (valid_name(name) && !text.is_empty()).then(|| format!("msg {name} {text}"))
}

/// Big words across one player's screen.
pub fn title(name: &str, text: &str) -> Option<String> {
    let text = clean(text);
    let quoted = text.replace('\\', "\\\\").replace('"', "\\\"");
    (valid_name(name) && !text.is_empty()).then(|| format!("title {name} title \"{quoted}\""))
}

/// Where somebody died.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Death {
    pub dimension: String,
    pub pos: [i32; 3],
}

/// The console's answer to `AskDeath` for `name`. `Some(None)`: they haven't
/// died. `None`: this line isn't the answer.
pub fn parse_death(line: &str, name: &str) -> Option<Option<Death>> {
    let msg = system(line.find("]: ").map_or(line, |i| &line[i + 3..])).trim();
    if msg.starts_with("Found no elements matching LastDeathLocation") {
        return Some(None);
    }
    let data = msg.strip_prefix(name)?.strip_prefix(" has the following entity data: ")?;
    let dimension = data.split("dimension: \"").nth(1)?.split('"').next()?;
    let numbers = data.split("[I;").nth(1)?.split(']').next()?;
    let pos: Vec<i32> = numbers.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    let real = !dimension.is_empty() && dimension.chars().all(|c| c.is_ascii_alphanumeric() || "_:./-".contains(c));
    Some(Some(Death { dimension: dimension.to_owned(), pos: pos.try_into().ok().filter(|_| real)? }))
}

/// Take `me` to where somebody died, safe from whatever got them.
pub fn go_to_death(me: &str, death: &Death) -> Option<Vec<String>> {
    let [x, y, z] = death.pos;
    valid_name(me).then(|| {
        vec![
            effect(me, "resistance", "30", 4),
            effect(me, "fire_resistance", "30", 0),
            effect(me, "slow_falling", "30", 0),
            format!("execute in {} run tp {me} {x} {y} {z}", death.dimension),
        ]
    })
}

/// The world's spawn point, from `level.dat` (26.x: `spawn: {pos: [I; x, y, z]}`).
pub fn world_spawn(server: &Path, level_name: &str) -> Option<[i32; 3]> {
    let file = fs::File::open(server.join(level_name).join("level.dat")).ok()?;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(file).take(16 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
    spawn_in(&bytes)
}

fn spawn_in(nbt: &[u8]) -> Option<[i32; 3]> {
    fn after<'a>(bytes: &'a [u8], tag: &[u8]) -> Option<&'a [u8]> {
        let at = bytes.windows(tag.len()).position(|w| w == tag)?;
        Some(&bytes[at + tag.len()..])
    }
    // A compound named "spawn", then its int array "pos" of three.
    let spawn = after(nbt, b"\x0a\x00\x05spawn")?;
    let pos = after(spawn, b"\x0b\x00\x03pos\x00\x00\x00\x03")?;
    let int = |i: usize| Some(i32::from_be_bytes(pos.get(i * 4..i * 4 + 4)?.try_into().ok()?));
    Some([int(0)?, int(1)?, int(2)?])
}

/// A line of the server's `help` answer: "/ban <targets> [<reason>]".
pub fn parse_help(line: &str) -> Option<&str> {
    let msg = system(line.find("]: ").map_or(line, |i| &line[i + 3..])).trim();
    let usage = msg.strip_prefix('/')?;
    usage.starts_with(|c: char| c.is_ascii_alphabetic()).then_some(usage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_not_one_gets_no_command() {
        for bad in ["", "a b", "@a", "x\nstop", "seventeen_letters"] {
            assert_eq!(commands(Do::Save, bad, None), None);
            assert_eq!(commands(Do::ToMe, "Steve", Some(bad)), None);
            assert_eq!(message(bad, "hi"), None);
        }
        assert_eq!(commands(Do::ToMe, "Steve", None), None);
        assert_eq!(commands(Do::ToMe, "Steve", Some("Alex")).unwrap(), ["tp Steve Alex"]);
    }

    #[test]
    fn freezing_is_undone_piece_for_piece() {
        let on = commands(Do::Freeze, "Steve", None).unwrap();
        let off = commands(Do::Unfreeze, "Steve", None).unwrap();
        for attribute in FROZEN {
            assert!(on.iter().any(|c| c.contains(attribute) && c.contains("add banada:freeze")));
            assert!(off.iter().any(|c| c.contains(attribute) && c.ends_with("remove banada:freeze")));
        }
    }

    #[test]
    fn typed_words_stay_on_their_line() {
        assert_eq!(message("Steve", "hi\nstop").unwrap(), "msg Steve hi stop");
        assert_eq!(title("Steve", "say \"hi\" \\").unwrap(), "title Steve title \"say \\\"hi\\\" \\\\\"");
    }

    #[test]
    fn where_they_died() {
        let line = "[12:00:00] [Server thread/INFO]: System chat: Steve has the following entity data: {dimension: \"minecraft:the_nether\", pos: [I; 12, 64, -3]}";
        let death = parse_death(line, "Steve").unwrap().unwrap();
        assert_eq!(death, Death { dimension: "minecraft:the_nether".to_owned(), pos: [12, 64, -3] });
        assert_eq!(parse_death("[x]: Found no elements matching LastDeathLocation", "Steve"), Some(None));
        assert_eq!(parse_death("[x]: <Bob> Steve has the following entity data: {}", "Steve"), None);
    }

    #[test]
    fn spawn_and_help() {
        let mut nbt = b"\x0a\x00\x00\x0a\x00\x05spawn\x0b\x00\x03pos\x00\x00\x00\x03".to_vec();
        for n in [5i32, 70, -60] {
            nbt.extend(n.to_be_bytes());
        }
        assert_eq!(spawn_in(&nbt), Some([5, 70, -60]));
        assert_eq!(parse_help("[x]: System chat: /ban <targets> [<reason>]"), Some("ban <targets> [<reason>]"));
        assert_eq!(parse_help("[x]: <Bob> /op Bob"), None);
    }
}
