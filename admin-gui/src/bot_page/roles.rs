//! Role menus, what they are and what is done with them: the reaction-role board (`utils/reactionRoles.js` in the
//! bot). One board per server; the bot renders the preview and does the
//! posting; `pages::bot` only edits.

use std::time::{Duration, Instant};

use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::{text, BotUi, Tag};

/// The bot's limits.
pub const MAX_OPTIONS: usize = 20;
pub const MAX_MENUS: usize = 15;
pub const MAX_GROUPS: usize = 10;
const JOB_EVERY: Duration = Duration::from_secs(1);
const ACTIVITY_EVERY: Duration = Duration::from_secs(5);
/// How long typing rests before the preview is drawn again.
const PREVIEW_AFTER: Duration = Duration::from_millis(400);

/// Fields this Admin doesn't know are kept (`rest`), so saving can't lose them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Board {
    pub guild_id: String,
    pub channel_id: String,
    pub remove_unknown: bool,
    pub raise_new_roles: bool,
    pub intro: Intro,
    pub groups: Vec<Group>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Intro {
    pub content: String,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub role_prefix: String,
    pub exclusive: bool,
    pub required_role_ids: Vec<String>,
    pub header: String,
    pub menus: Vec<Menu>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Menu {
    pub id: String,
    pub title: String,
    pub description: String,
    pub note: String,
    pub options: Vec<Choice>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Choice {
    pub id: String,
    pub code: String,
    pub label: String,
    pub emoji: String,
    pub role_id: String,
    pub colour: String,
    pub colour2: String,
    pub holo: bool,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Default)]
pub struct State {
    /// The server whose board `board` is.
    pub server: String,
    pub board: Option<Board>,
    pub saved: Option<Board>,
    pub group: usize,
    /// The board last sent to be saved.
    pub sent: Option<Board>,
    /// What to run once the save is through.
    pub then: Option<&'static str>,
    pub preview: Vec<Value>,
    pub previewed: Option<Board>,
    pub changed_at: Option<Instant>,
    pub job: Value,
    pub asked_job: Option<Instant>,
    pub activity: Vec<Value>,
    pub asked_activity: Option<Instant>,
}

impl State {
    pub(crate) fn dirty(&self) -> bool {
        self.board != self.saved
    }

    pub(crate) fn running(&self) -> bool {
        self.job["running"] == true
    }
}

pub(super) fn answered(bot: &mut BotUi, egui: &egui::Context, tag: Tag, answer: Value) {
    let r = &mut bot.roles;
    match tag {
        Tag::Board(server) if server == bot.guild => {
            let board: Board = serde_json::from_value(answer).unwrap_or_default();
            r.server = server;
            r.saved = Some(board.clone());
            r.board = Some(board);
            r.group = r.group.min(r.board.as_ref().map_or(0, |b| b.groups.len().saturating_sub(1)));
            r.previewed = None;
        }
        Tag::BoardSave => {
            let board: Board = serde_json::from_value(answer).unwrap_or_default();
            if board.guild_id != r.server {
                return;
            }
            // What was typed while it saved stays, and is still unsaved.
            if r.sent == r.board {
                r.board = Some(board.clone());
            }
            r.saved = Some(board);
            if let Some(action) = r.then.take() {
                run(bot, egui, action);
            } else {
                bot.said = Some((true, "Saved.".into()));
            }
        }
        Tag::BoardRun | Tag::Job => {
            let was = r.running();
            r.job = answer;
            if was && !r.running() {
                // The bot filled in role and message ids: read it again.
                if !r.dirty() {
                    r.server.clear();
                }
                bot.refs.remove(&bot.guild);
            }
        }
        Tag::Preview => r.preview = answer.as_array().cloned().unwrap_or_default(),
        Tag::Template => {
            if let (Some(board), Ok(groups)) = (&mut r.board, serde_json::from_value(answer["groups"].clone())) {
                board.groups = groups;
                r.group = 0;
            }
        }
        Tag::Activity => r.activity = answer.as_array().cloned().unwrap_or_default(),
        _ => {}
    }
}

pub(crate) fn save(bot: &mut BotUi, egui: &egui::Context) {
    let Some(board) = bot.roles.board.clone() else { return };
    let body = serde_json::to_value(&board).unwrap_or_default();
    bot.roles.sent = Some(board);
    bot.ask(egui, Tag::BoardSave, "PUT", "/api/reaction-roles".into(), Some(body));
}

fn run(bot: &mut BotUi, egui: &egui::Context, action: &str) {
    let body = json!({ "guildId": bot.roles.server });
    bot.ask(egui, Tag::BoardRun, "POST", format!("/api/reaction-roles/{action}"), Some(body));
}

/// Save first if anything changed, then do `action`.
pub(crate) fn save_and_run(bot: &mut BotUi, egui: &egui::Context, action: &'static str) {
    if bot.roles.dirty() {
        bot.roles.then = Some(action);
        save(bot, egui);
    } else {
        run(bot, egui, action);
    }
}

/// An id for a new group, menu or option (the bot keeps what it is given).
pub(crate) fn new_id() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    format!("a{:x}", t.as_nanos() as u64 % 0xfff_ffff_ffff)
}

pub(crate) fn colour_of(hex: &str) -> Option<[u8; 3]> {
    let n = u32::from_str_radix(hex.strip_prefix('#').filter(|h| h.len() == 6)?, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// The preview, the publish log and the picks, asked for as they go stale.
pub(crate) fn poll(bot: &mut BotUi, egui: &egui::Context) {
    if bot.roles.asked_job.is_none() || (bot.roles.running() && bot.roles.asked_job.is_some_and(|t| t.elapsed() >= JOB_EVERY)) {
        bot.roles.asked_job = Some(Instant::now());
        bot.ask(egui, Tag::Job, "GET", "/api/reaction-roles/job".into(), None);
    }
    if bot.roles.running() {
        egui.request_repaint_after(JOB_EVERY);
    }
    if bot.roles.asked_activity.is_none_or(|t| t.elapsed() >= ACTIVITY_EVERY) {
        bot.roles.asked_activity = Some(Instant::now());
        bot.ask(egui, Tag::Activity, "GET", "/api/reaction-roles/activity".into(), None);
    }
    if bot.roles.board != bot.roles.previewed {
        let wait = bot.roles.changed_at.map_or(Duration::ZERO, |t| PREVIEW_AFTER.saturating_sub(t.elapsed()));
        if wait.is_zero() && !bot.busy(&Tag::Preview) {
            if let Some(board) = bot.roles.board.clone() {
                let body = serde_json::to_value(&board).unwrap_or_default();
                bot.roles.previewed = Some(board);
                bot.ask(egui, Tag::Preview, "POST", "/api/reaction-roles/preview".into(), Some(body));
            }
        } else {
            egui.request_repaint_after(wait.max(Duration::from_millis(100)));
        }
    }
}

/// Emoji newer than the app's emoji font (orange heart and later) would be
/// empty boxes: a dot stands in.
pub(crate) fn drawable(content: &str) -> String {
    content
        .chars()
        // Joiners and "draw as emoji" marks have no look of their own.
        .filter(|c| !matches!(c, '\u{200D}' | '\u{FE0F}'))
        .map(|c| if matches!(c, '\u{1F900}'..='\u{1FAFF}') { '●' } else { c })
        .collect()
}

/// Discord's markup as plain words: role mentions by name, quote and
/// emphasis marks dropped, a server emoji as `:name:`.
pub(crate) fn readable(content: &str, roles: &[Value]) -> String {
    let mut out = String::new();
    let mut rest = content;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[1..end];
        if let Some(id) = tag.strip_prefix("@&") {
            let name = roles.iter().find(|r| r["id"] == id).map(|r| text(&r["name"]));
            out.push('@');
            out.push_str(name.as_deref().unwrap_or("unknown role"));
        } else if let Some(name) = tag.strip_prefix(':').or_else(|| tag.strip_prefix("a:")).and_then(|t| t.split(':').next()) {
            out.push(':');
            out.push_str(name);
            out.push(':');
        } else {
            out.push_str(&rest[..=end]);
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out.lines()
        .map(|line| {
            let line = line.strip_prefix('>').map_or(line, str::trim_start);
            let line = line.strip_prefix("-# ").or_else(|| line.strip_prefix("# ")).unwrap_or(line);
            line.replace("**", "").replace("__", "").replace('*', "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_keeps_what_this_admin_does_not_know() {
        let from_bot = json!({
            "guildId": "1", "channelId": "2", "staleMessageIds": ["3"], "removeUnknown": true, "raiseNewRoles": false,
            "intro": { "content": "hi", "messageId": "4" },
            "groups": [{ "id": "g", "name": "Colours", "kind": "colour", "rolePrefix": "Colour", "exclusive": true,
                "requiredRoleIds": [], "header": "", "new": 1,
                "menus": [{ "id": "m", "title": "One", "description": "", "note": "", "messageId": null,
                    "options": [{ "id": "o", "code": "1", "label": "Red", "emoji": "x", "roleId": "", "colour": "#E74C3C",
                        "colour2": "", "holo": false }] }] }],
        });
        let board: Board = serde_json::from_value(from_bot.clone()).unwrap();
        assert_eq!(serde_json::to_value(&board).unwrap(), from_bot);
    }

    #[test]
    fn discord_markup_reads_as_words() {
        let roles = vec![json!({ "id": "7", "name": "Colour: Red" })];
        assert_eq!(
            readable("> __Basic__\n> x - *<@&7>, Red*\n> <:bear:12> <a:hi:3> <@&9>\n> -# note", &roles),
            "Basic\nx - @Colour: Red, Red\n:bear: :hi: @unknown role\nnote"
        );
        assert_eq!(colour_of("#E74C3C"), Some([0xE7, 0x4C, 0x3C]));
        assert_eq!(colour_of(""), None);
    }
}
