//! Asking Discord who signed in: the site server hands over the one-time
//! code a friend's app got (`banada_core::account`), with the application's
//! secret, and reads their public profile. Discord's token is used for that
//! one question and dropped.

use std::time::Duration;

use banada_core::account::{is_code, SignIn, APPLICATION, REDIRECT};

use crate::accounts::Profile;

pub const API: &str = "https://discord.com/api/v10";
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq, Eq)]
pub enum LoginError {
    /// The code is old, used or not ours.
    Code,
    /// Discord doesn't take our secret.
    Secret,
    /// Discord can't be reached, or makes no sense.
    Discord(String),
}

fn trouble(e: reqwest::Error) -> LoginError {
    LoginError::Discord(e.without_url().to_string())
}

fn client() -> Result<reqwest::blocking::Client, LoginError> {
    reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(trouble)
}

/// One form to Discord's token address. Errors never carry the form.
fn token(api: &str, secret: &str, form: &[(&str, &str)]) -> Result<String, LoginError> {
    let request = client()?.post(format!("{api}/oauth2/token")).basic_auth(APPLICATION, Some(secret.trim())).form(form);
    let response = request.send().map_err(trouble)?;
    let status = response.status().as_u16();
    let answer: serde_json::Value = response.text().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    match (status, answer["access_token"].as_str(), answer["error"].as_str()) {
        (200, Some(token), _) => Ok(token.to_owned()),
        (401, ..) | (_, _, Some("invalid_client")) => Err(LoginError::Secret),
        (400, ..) => Err(LoginError::Code),
        _ => Err(LoginError::Discord(format!("it answered {status}"))),
    }
}

/// Who is it? `api` is `API`, but for tests.
pub fn profile(api: &str, secret: &str, ask: &SignIn) -> Result<Profile, LoginError> {
    if !is_code(&ask.code) || !is_code(&ask.code_verifier) || ask.redirect_uri != REDIRECT {
        return Err(LoginError::Code);
    }
    let form = [
        ("grant_type", "authorization_code"),
        ("code", ask.code.as_str()),
        ("redirect_uri", REDIRECT),
        ("code_verifier", ask.code_verifier.as_str()),
    ];
    let token = token(api, secret, &form)?;
    let response = client()?.get(format!("{api}/users/@me")).bearer_auth(token).send().map_err(trouble)?;
    let status = response.status();
    if !status.is_success() {
        return Err(LoginError::Discord(format!("it answered {status}")));
    }
    let text = response.text().map_err(trouble)?;
    let profile = serde_json::from_str::<Profile>(&text).ok().and_then(Profile::checked);
    profile.ok_or_else(|| LoginError::Discord("an odd profile".into()))
}

/// Does Discord take this secret? In plain words, for Banada Admin. (It asks
/// for a token for the application itself, and drops it.)
pub fn check_secret(api: &str, secret: &str) -> Result<String, String> {
    match token(api, secret, &[("grant_type", "client_credentials"), ("scope", "identify")]) {
        // `Code`: it knew the secret, and only didn't like the question.
        Ok(_) | Err(LoginError::Code) => Ok("Discord accepts the client secret.".into()),
        Err(LoginError::Secret) => Err("Discord doesn't accept that client secret. Copy it again from the OAuth2 page of your Banada \
                                        application (Reset Secret makes a new one)."
            .into()),
        Err(LoginError::Discord(why)) => Err(format!("Couldn't ask Discord: {why}")),
    }
}
