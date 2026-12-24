//! `POST /hatch`: the three shapes in the ice. Who is in the friends' series
//! is asked of the bot right then, by the role the owner chose: it changes
//! nobody's approval and nothing is written down. A child of `server`, for its
//! helpers.

use banada_core::hatch::{self as wire, Answer, Ask};

use super::*;

/// Is `account` in the friends' series? A PC nobody signed in on isn't, and
/// neither is anyone while no role is chosen. `Err`: the bot can't say, and a
/// guess would give them the wrong animals for good.
fn of_the_ice(dir: &Path, account: Option<&str>) -> std::result::Result<bool, ()> {
    let workspace = dir.parent().unwrap_or(dir);
    let Some(role) = accounts::SignInSettings::load(workspace).friends_role else { return Ok(false) };
    let Some(account) = account else { return Ok(false) };
    let link = crate::discord::load(workspace);
    if !link.is_set_up() {
        return Err(());
    }
    let answer = link.member(account).map_err(|_| ())?;
    if !answer.member {
        return Ok(false);
    }
    // An older bot doesn't say which roles.
    let Some(theirs) = answer.roles else { return Err(()) };
    if theirs.contains(&role.id) {
        return Ok(true);
    }
    // A role that is gone from the server would be missing for everyone.
    link.roles().ok().filter(|all| all.iter().any(|r| r.id == role.id)).map(|_| false).ok_or(())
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
    let (Some(dir), Some(lineup), Some(access)) = (&shared.inbox, &shared.lineup, &shared.access) else {
        return reply(request, 404, "not found\n");
    };
    // Which animals are taken isn't known.
    if !lineup.readable() {
        return reply(request, 503, "try again later\n");
    }
    let now = now_secs();
    let ip = origin(&request).ip.unwrap_or_default();
    if !within_limits(&shared.hatch_posts, HATCH_PER_HOUR, HATCH_PER_IP_PER_HOUR, ip, now) {
        return reply(request, 429, "too many, try again later\n");
    }
    let Some(body) = read_body(&mut request, len, BODY_WITHIN) else { return give_up(request, shared) };
    let Ok(ask) = serde_json::from_slice::<Ask>(&body) else { return reply(request, 400, "refused\n") };
    // The bot is asked before the lineup's lock is taken.
    let Ok(ice) = of_the_ice(dir, friend.account.as_deref()) else { return reply(request, 503, "try again later\n") };
    let shapes = lineup.offer(friend.key(), &ask.species(), ice, &people(shared, dir, access), now);
    let answer = Answer { shapes: shapes.iter().map(|s| s.word().to_owned()).collect() };
    let answer = serde_json::to_string(&answer).unwrap_or_default();
    let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
    let bytes = send(request, 200, false, &headers, Body::Text(&answer), shared);
    (200, bytes)
}
