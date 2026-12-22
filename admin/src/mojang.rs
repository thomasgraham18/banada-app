//! "Whose account is this Minecraft name?", asked of Mojang once when a
//! friend saves their name. Everything after that goes by the UUID.

use std::time::Duration;

use mccp_core::mcplayers::valid_name;
use serde_json::Value;

/// Mojang's API (tests bring their own).
pub const API: &str = "https://api.mojang.com";

/// The account a name belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    /// 32 hex digits.
    pub uuid: String,
    /// As Mojang spells it.
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupError {
    /// Nobody has that name.
    Nobody,
    /// Mojang didn't answer sensibly.
    Trouble,
}

/// `name` must already be a valid name: it goes into the address.
pub fn player(api: &str, name: &str) -> Result<Player, LookupError> {
    if !valid_name(name) {
        return Err(LookupError::Nobody);
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| LookupError::Trouble)?;
    let response = client.get(format!("{api}/users/profiles/minecraft/{name}")).send().map_err(|_| LookupError::Trouble)?;
    match response.status().as_u16() {
        200 => {}
        204 | 404 => return Err(LookupError::Nobody),
        _ => return Err(LookupError::Trouble),
    }
    let answer: Value = response.text().ok().filter(|t| t.len() < 4096).and_then(|t| serde_json::from_str(&t).ok()).ok_or(LookupError::Trouble)?;
    let uuid = answer["id"].as_str().filter(|u| u.len() == 32 && u.bytes().all(|b| b.is_ascii_hexdigit()));
    let spelled = answer["name"].as_str().filter(|n| n.eq_ignore_ascii_case(name));
    match (uuid, spelled) {
        (Some(uuid), Some(name)) => Ok(Player { uuid: uuid.to_ascii_lowercase(), name: name.to_owned() }),
        _ => Err(LookupError::Trouble),
    }
}
