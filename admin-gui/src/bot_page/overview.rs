//! What Music and Posts keep between frames.

use serde_json::Value;

use super::{text, BotUi, Tag};

#[derive(Default)]
pub struct State {
    /// The updates channel and ping role, as the bot has them.
    pub saved: Option<(String, String)>,
    pub channel: String,
    pub role: String,
    /// The volume being dragged, per server.
    pub volume: Option<(String, f64)>,
    /// The server whose music shows, when several play.
    pub music: String,
}

pub(super) fn answered(bot: &mut BotUi, tag: Tag, answer: Value) {
    let saved = (text(&answer["channelId"]), text(&answer["roleId"]));
    let o = &mut bot.overview;
    o.channel = saved.0.clone();
    o.role = saved.1.clone();
    o.saved = Some(saved);
    if tag == Tag::SetUpdates {
        bot.said = Some((true, "Saved. Banada posts there from now on.".into()));
    }
}
