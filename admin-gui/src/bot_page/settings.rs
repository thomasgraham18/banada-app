//! The per-server feature settings, drawn (by `pages::bot`) from what the bot
//! says it has (`GET /api/panel/schema`, `web/panelSchema.js`), so a new
//! setting in the bot shows up here without a new Admin. Values are edited as
//! words; the bot checks and converts them, as it does for its web panel.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Map, Value};

use super::{text, BotUi, Tag};

/// Rows of a list shown at once.
pub const ROWS: usize = 40;

pub type Form = HashMap<String, String>;

#[derive(Default)]
pub struct State {
    pub schema: Option<Vec<Value>>,
    pub page: String,
    /// The server and page `sections` belong to.
    pub shown: Option<(String, String)>,
    pub sections: Vec<Value>,
    /// Ask again (something was changed).
    pub stale: bool,
    /// What is being typed, per section.
    pub forms: HashMap<usize, Form>,
    /// Sections edited since they were read.
    pub dirty: HashSet<usize>,
    /// Script previews, by section and field.
    pub previews: HashMap<String, Value>,
    /// The preview last asked for.
    pub previewed: Option<String>,
    /// Member search answers, by what was typed.
    pub members: HashMap<String, Vec<Value>>,
    pub oauth: HashMap<String, Value>,
    pub filter: String,
    /// The bot-wide settings being edited, and as saved.
    pub bot: Option<(Value, Value)>,
}

pub(super) fn answered(bot: &mut BotUi, tag: Tag, answer: Value) {
    let guild = bot.guild.clone();
    let s = &mut bot.settings;
    match tag {
        Tag::Schema => s.schema = answer.as_array().cloned(),
        Tag::Package(g, page) if g == guild && page == s.page => {
            let key = (g, page);
            if s.shown.as_ref() != Some(&key) {
                s.forms.clear();
                s.dirty.clear();
                s.previews.clear();
            }
            s.shown = Some(key);
            s.stale = false;
            s.sections = answer["sections"].as_array().cloned().unwrap_or_default();
            // Fresh values everywhere nothing is half typed.
            s.forms.retain(|i, _| s.dirty.contains(i));
        }
        Tag::Write(i) => {
            s.dirty.remove(&i);
            s.forms.remove(&i);
            s.stale = true;
            bot.said = Some(match answer["warning"].as_str() {
                Some(warning) => (false, warning.to_owned()),
                None => (true, "Saved.".into()),
            });
        }
        Tag::Level => {
            s.stale = true;
            bot.said = Some((true, "Saved.".into()));
        }
        Tag::OAuth(g) => {
            s.oauth.insert(g, answer);
        }
        Tag::ScriptPreview(key) => {
            s.previews.insert(key, answer);
        }
        Tag::Members(q) => {
            s.members.insert(q, answer.as_array().cloned().unwrap_or_default());
        }
        Tag::BotSettings | Tag::SaveBotSettings => {
            s.bot = Some((answer.clone(), answer));
            if tag == Tag::SaveBotSettings {
                bot.said = Some((true, "Saved and applied.".into()));
            }
        }
        Tag::CommandList => bot.said = Some((true, "Command list posted.".into())),
        _ => {}
    }
}

pub(crate) fn fields(section: &Value) -> Vec<Value> {
    section["fields"].as_array().cloned().unwrap_or_default()
}

/// A stored value as the words to edit.
pub(crate) fn words(field: &Value, value: &Value) -> String {
    if field["type"] == "bool" && field["optional"] != true {
        return (value == &Value::Bool(true) || value == &json!(1)).to_string();
    }
    text(value)
}

/// What is sent for a form: every field the owner can change; empty is "none".
pub(crate) fn to_send(fields: &[Value], form: &Form) -> Value {
    let values: Map<String, Value> = fields
        .iter()
        .filter(|f| f["type"] != "readonly")
        .map(|f| {
            let name = text(&f["name"]);
            let typed = form.get(&name).map_or("", |v| v.trim());
            let value = if typed.is_empty() { Value::Null } else { Value::String(typed.to_owned()) };
            (name, value)
        })
        .collect();
    Value::Object(values)
}

/// A setting that must have a value but was never set, and is still empty, is
/// left out: the bot then uses its default.
pub(crate) fn without_unset(fields: &[Value], mut send: Value, stored: &Value) -> Value {
    for field in fields.iter().filter(|f| f["optional"] != true) {
        let name = text(&field["name"]);
        if send[&name].is_null() && stored[&name].is_null() {
            if let Some(map) = send.as_object_mut() {
                map.remove(&name);
            }
        }
    }
    send
}

pub(crate) fn form_from(fields: &[Value], values: &Value) -> Form {
    fields.iter().map(|f| (text(&f["name"]), words(f, &values[text(&f["name"])]))).collect()
}

/// Epoch milliseconds as this PC's clock shows them.
pub(crate) fn when(ms: u64) -> String {
    if ms == 0 {
        "–".into()
    } else {
        mccp_core::time::local_words(ms / 1000)
    }
}

pub(crate) fn duration(ms: u64) -> String {
    let mut s = (ms + 500) / 1000;
    let mut out = Vec::new();
    for (unit, size) in [("d", 86_400), ("h", 3600), ("m", 60), ("s", 1)] {
        if s >= size {
            out.push(format!("{}{unit}", s / size));
            s %= size;
        }
    }
    out.truncate(2);
    out.join(" ")
}

/// One stored value, for a row.
pub(crate) fn cell(value: &Value, kind: &str, labels: &Value) -> String {
    let raw = text(value);
    if raw.is_empty() {
        return "–".into();
    }
    if let Some(known) = labels[&raw]["text"].as_str() {
        return known.to_owned();
    }
    match kind {
        "bool" => if value == &Value::Bool(true) || value == &json!(1) { "yes" } else { "no" }.into(),
        "time" => when(value.as_u64().unwrap_or(0)),
        "duration" => value.as_u64().map_or(raw, duration),
        _ if raw.chars().count() > 80 => format!("{}…", raw.chars().take(80).collect::<String>()),
        _ => raw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_is_sent_as_the_bot_expects() {
        let fields = vec![
            json!({ "name": "pingable", "type": "bool" }),
            json!({ "name": "enabled", "type": "bool", "optional": true }),
            json!({ "name": "threshold", "type": "int", "optional": true }),
            json!({ "name": "next", "type": "readonly" }),
        ];
        let form = form_from(&fields, &json!({ "pingable": 1, "enabled": null, "threshold": 3, "next": 5 }));
        assert_eq!(to_send(&fields, &form), json!({ "pingable": "true", "enabled": null, "threshold": "3" }));
        assert_eq!(form_from(&fields, &Value::Null)["pingable"], "false");
        let rate = vec![json!({ "name": "rate", "type": "number" })];
        assert_eq!(without_unset(&rate, json!({ "rate": null }), &json!({ "rate": null })), json!({}));
        assert_eq!(without_unset(&rate, json!({ "rate": null }), &json!({ "rate": 1.5 })), json!({ "rate": null }));
    }

    #[test]
    fn rows_read_as_words() {
        let labels = json!({ "12": { "text": "#updates" } });
        assert_eq!(cell(&json!("12"), "channel", &labels), "#updates");
        assert_eq!(cell(&Value::Null, "text", &labels), "–");
        assert_eq!(cell(&json!(0), "bool", &labels), "no");
        assert_eq!(cell(&json!(5_400_000), "duration", &labels), "1h 30m");
    }
}
