//! `POST /village` (what spends shells), and the village block of the
//! lineup's answer. A child of `server`, for its helpers.

use banada_core::village::{self as wire, Ask};

use super::*;
use crate::{inbox::Refused, village::Sender};

/// Who is approved, less anyone blocked by hand (as for the lineup).
fn people(shared: &Shared, dir: &Path) -> Option<People> {
    let mut access = shared.access.as_ref()?.get();
    access.ids.retain(|id| !shared.blocked.as_ref().is_some_and(|b| b.refuses(Some(id), None)));
    Some(People::load(dir, access))
}

/// The lineup's answer with the village in it, as friend `key` sees it.
pub(super) fn add(shared: &Shared, key: &str, people: &People, now: u64, answer: String) -> String {
    let (Some(village), Some(lineup)) = (&shared.village, &shared.lineup) else { return answer };
    let shown = lineup.shown_keys(people);
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&answer) else { return answer };
    let size = goal_size(lineup, people, now);
    village.settle_goal(size, now);
    let Ok(news) = serde_json::to_value(village.news(key, &shown, people, size, now)) else { return answer };
    let Some(map) = value.as_object_mut() else { return answer };
    // A village that can't be read says only that.
    let news = if news.get("closed").is_some() { serde_json::json!({ "closed": true }) } else { news };
    map.insert("village".to_owned(), news);
    value.to_string()
}

/// The shares a goal takes now: by who has opened Banada lately.
fn goal_size(lineup: &Lineup, people: &People, now: u64) -> u32 {
    wire::goal_size(lineup.active_keys(people, now.saturating_sub(wire::ACTIVE_SECS)).len())
}

/// Returns (status, body bytes).
pub(super) fn answer(mut request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    let reply = |request: tiny_http::Request, status: u16, text: &str| {
        let bytes = send(request, status, false, &error_headers(), Body::Text(text), shared);
        (status, bytes)
    };
    let len = match request.body_length() {
        Some(n) if n <= wire::MAX_BYTES => n,
        _ => return reply(request, 413, "too large\n"),
    };
    let friend = match friend(shared, &request) {
        Ok(friend) => friend,
        Err((status, text)) => {
            let status = unprompted(bearer(&request).is_some(), status);
            return reply(request, status, text);
        }
    };
    let (Some(dir), Some(village), Some(lineup)) = (&shared.inbox, &shared.village, &shared.lineup) else {
        return reply(request, 404, "not found\n");
    };
    let now = now_secs();
    let ip = origin(&request).ip.unwrap_or_default();
    if !within_limits(&shared.village_posts, VILLAGE_PER_HOUR, VILLAGE_PER_IP_PER_HOUR, ip, now) {
        return reply(request, 429, "too many, try again later\n");
    }
    let Some(body) = read_body(&mut request, len, BODY_WITHIN) else { return give_up(request, shared) };
    let Some(ask) = serde_json::from_slice::<Ask>(&body).ok().filter(|a| wire::is_ask_id(&a.id)) else {
        return reply(request, Refused::Bad.status(), "refused\n");
    };
    let Some(people) = people(shared, dir) else { return reply(request, 404, "not found\n") };
    // Everything the village wants of the lineup, before its own lock.
    let key = friend.key();
    let sender = Sender {
        who: key,
        pc: &friend.install_id,
        out_of_sight: lineup.is_out_of_sight(key, &people, now),
        here: lineup.here_keys(&people, now),
        goal_size: goal_size(lineup, &people, now),
    };
    match village.post(&ask, &sender, now) {
        Ok(mut got) => {
            got.village = Some(village.news(key, &lineup.shown_keys(&people), &people, sender.goal_size, now));
            let answer = serde_json::to_string(&got).unwrap_or_default();
            let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
            let bytes = send(request, 200, false, &headers, Body::Text(&answer), shared);
            (200, bytes)
        }
        Err(refused) => reply(request, refused.status(), "refused\n"),
    }
}
