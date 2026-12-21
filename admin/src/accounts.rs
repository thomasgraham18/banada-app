//! Who a friend really is: their Discord account (`banada_core::account`).
//!
//! An account is approved once, by the owner or by being in his Discord
//! server, and every PC they sign in from follows. An approval that came from
//! being a member ends when they leave (the site server looks about daily);
//! one the owner removes stays removed until he approves again. Only what friends share
//! asks for it (the lineup, Request help, Send files); packs still go by
//! install id (`access`), so a PC that joins an approved account is added
//! there too.
//!
//! Kept as `accounts.json` in the usage folder (beside `site\`, never
//! served): what Discord says is public about them (id, names, picture),
//! their PCs' install ids, and their sessions. A session token is 256 random
//! bits that only the friend's PC has; here is only its SHA-256, so a stolen
//! file signs nobody in. Discord's own token is never kept.
//!
//! The site server and Banada Admin both write here, so every change goes
//! through `change`, one at a time (`lock`).

use std::{
    collections::BTreeMap,
    fs::{self, File},
    path::{Path, PathBuf},
};

use banada_core::{
    account::{public_key, random_secret, Keep, Me},
    buddy::{pick_key, Buddy},
    identity::{clean_name, is_valid_install_id, new_install_id},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    access::Access,
    block::{Blocked, Who as BlockWho},
    usage,
};

const FILE: &str = "accounts.json";
const SETTINGS: &str = "discord-signin.json";
const DAY: u64 = 86_400;
/// A session ends this long after it was last used.
pub const SESSION_FOR: u64 = 90 * DAY;
/// How long a member's approval goes on before the bot is asked again.
pub const CHECK_EVERY: u64 = DAY;

/// The owner's settings for signing in: `<workspace>\discord-signin.json`,
/// apart from the site and never served.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInSettings {
    /// The Discord application's client secret. Empty: signing in is off.
    #[serde(default)]
    pub client_secret: String,
    /// No more grace: what friends share needs an account.
    // TODO(the release after sign-in): make this the default, and drop the
    // grace in `authorize` once every friend has signed in.
    #[serde(default)]
    pub required: bool,
}

/// Never the secret, wherever this gets printed.
impl std::fmt::Debug for SignInSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SignInSettings {{ set_up: {}, required: {} }}", self.is_set_up(), self.required)
    }
}

impl SignInSettings {
    pub fn load(workspace: &Path) -> SignInSettings {
        fs::read(workspace.join(SETTINGS)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, workspace: &Path) -> std::io::Result<()> {
        write(&workspace.join(SETTINGS), self)
    }

    pub fn is_set_up(&self) -> bool {
        !self.client_secret.trim().is_empty()
    }

    /// Does an approved PC no longer count by itself? Never while nobody can
    /// sign in: that would shut everyone out.
    pub fn must_sign_in(&self) -> bool {
        self.required && self.is_set_up()
    }
}

/// What Discord says about someone who signed in. All of it is public there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Profile {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
}

impl Profile {
    /// Only what looks like Discord's: these end up in a file and an address.
    pub fn checked(self) -> Option<Profile> {
        let id_ok = (5..=25).contains(&self.id.len()) && self.id.bytes().all(|b| b.is_ascii_digit());
        let avatar = self.avatar.filter(|a| (1..=64).contains(&a.len()) && a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
        let username = clean_name(&self.username)?;
        id_ok.then_some(Profile { id: self.id, username, global_name: self.global_name.as_deref().and_then(clean_name), avatar })
    }
}

/// Why an account is approved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApprovedBy {
    /// In the owner's Discord server: it ends when they leave.
    Membership,
    /// The owner said so: it ends only when he says so.
    Owner,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// The name on Discord, and the unique one below it.
    pub discord_name: String,
    #[serde(default)]
    pub username: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    /// The name the owner gave them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub approved: bool,
    /// Set by `Accounts::read` for a file from before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_by: Option<ApprovedBy>,
    /// The owner removed their approval: only he can give it back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub denied: bool,
    /// When the bot last said whether they are a member (0: never).
    #[serde(default)]
    pub checked: u64,
    #[serde(default)]
    pub blocked: bool,
    /// In the owner's Discord server, as of the last time the bot could say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<bool>,
    /// The install ids of their PCs, oldest first.
    #[serde(default)]
    pub devices: Vec<String>,
    /// What `Buddy::of` makes their buddy from: the first PC's install id, so
    /// everyone keeps the buddy they had.
    pub buddy_seed: String,
    pub created: u64,
}

impl Account {
    pub fn name(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.discord_name)
    }

    /// The bot said whether they're in the server (`None`: it can't tell,
    /// which changes nothing). True if the approval was just given or taken.
    fn heard_from_bot(&mut self, member: Option<bool>, now: u64) -> bool {
        let Some(member) = member else { return false };
        self.member = Some(member);
        self.checked = now;
        if member && !self.approved && !self.denied {
            (self.approved, self.approved_by) = (true, Some(ApprovedBy::Membership));
            true
        } else if !member && self.approved && self.approved_by == Some(ApprovedBy::Membership) {
            self.approved = false;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub account: String,
    /// The PC it was made on: it works from no other.
    pub device: String,
    pub created: u64,
    pub used: u64,
}

impl Session {
    fn over(&self, now: u64) -> bool {
        now.saturating_sub(self.used) > SESSION_FOR
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accounts {
    /// By Discord user id.
    #[serde(default)]
    pub accounts: BTreeMap<String, Account>,
    /// By the token's SHA-256.
    #[serde(default)]
    pub sessions: BTreeMap<String, Session>,
}

/// How a token is filed.
fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn write(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?)?;
    fs::rename(&tmp, path)
}

/// Held while something in the usage folder is read, changed and written
/// back, so the site server and Banada Admin can't undo each other's change.
/// Windows lets go of it when its holder is gone. Never take it twice.
pub fn lock(dir: &Path) -> std::io::Result<File> {
    fs::create_dir_all(dir)?;
    let file = File::options().create(true).truncate(false).write(true).open(dir.join("accounts.lock"))?;
    file.lock()?;
    Ok(file)
}

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

impl Accounts {
    /// Only a missing file means nobody has signed in; any other trouble is
    /// an error, so nothing is written over a file that couldn't be read.
    pub fn read(dir: &Path) -> Result<Accounts, String> {
        match fs::read(path(dir)) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(|mut all: Accounts| {
                    for a in all.accounts.values_mut() {
                        let by = if a.member == Some(true) { ApprovedBy::Membership } else { ApprovedBy::Owner };
                        a.approved_by.get_or_insert(by);
                    }
                    all
                })
                .map_err(|e| format!("accounts.json is damaged ({e})")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Accounts::default()),
            Err(e) => Err(format!("accounts.json couldn't be read ({e})")),
        }
    }

    /// Whose PC is this?
    pub fn of_device(&self, install_id: &str) -> Option<&String> {
        self.accounts.iter().find(|(_, a)| a.devices.iter().any(|d| d == install_id)).map(|(id, _)| id)
    }

    /// Is someone signed in on this PC?
    pub fn has_session(&self, install_id: &str, now: u64) -> bool {
        self.sessions.values().any(|s| s.device == install_id && !s.over(now))
    }

    /// The account as its own app sees it.
    pub fn me(&self, id: &str, keep: Option<Keep>) -> Option<Me> {
        let a = self.accounts.get(id)?;
        Some(Me {
            key: public_key(id),
            name: a.discord_name.clone(),
            avatar: a.avatar.as_ref().map(|hash| format!("https://cdn.discordapp.com/avatars/{id}/{hash}.png?size=64")),
            approved: a.approved,
            buddy: Buddy::of(&a.buddy_seed),
            pick_key: pick_key(&a.buddy_seed),
            suggested_name: Buddy::suggested_name(&a.buddy_seed).to_owned(),
            keep,
        })
    }
}

/// Change the accounts: read, `f`, write, with nobody in between.
pub fn change<T>(dir: &Path, f: impl FnOnce(&mut Accounts) -> std::io::Result<T>) -> std::io::Result<T> {
    let _lock = lock(dir)?;
    let mut all = Accounts::read(dir).map_err(std::io::Error::other)?;
    let before = all.clone();
    let out = f(&mut all)?;
    if all != before {
        write(&path(dir), &all)?;
    }
    Ok(out)
}

/// Let the PCs of an approved account get packs too. Needs the lock.
fn approve_devices(dir: &Path, devices: &[String]) -> std::io::Result<()> {
    let mut access = Access::read(dir).map_err(std::io::Error::other)?;
    if devices.iter().all(|d| access.is_approved(d)) {
        return Ok(());
    }
    for device in devices {
        access.set_approved(device, true)?;
    }
    access.save(dir)
}

/// The PCs of an account that lost its approval get no more packs. Needs the
/// lock.
fn revoke_devices(dir: &Path, devices: &[String]) -> std::io::Result<()> {
    let mut access = Access::read(dir).map_err(std::io::Error::other)?;
    if !devices.iter().any(|d| access.is_approved(d)) {
        return Ok(());
    }
    for device in devices {
        access.set_approved(device, false)?;
    }
    access.save(dir)
}

/// Somebody just let in gets the name the owner had given one of `devices`,
/// if he hasn't named the account itself. `old_name`: what they were called on
/// Discord, which is no name of his.
fn take_name(account: &mut Account, devices: &[String], old_name: &str, labels: &BTreeMap<String, String>) {
    if account.label.is_none() {
        let his = |l: &&String| **l != account.discord_name && **l != old_name;
        account.label = devices.iter().filter_map(|d| labels.get(d)).find(his).cloned();
    }
}

/// Everything else in Banada Admin names a PC by its label.
fn label_devices(dir: &Path, account: &Account) -> std::io::Result<()> {
    let labels = usage::load_labels(dir);
    for device in &account.devices {
        if labels.get(device).map(String::as_str) != Some(account.name()) {
            usage::set_label(dir, device, account.name())?;
        }
    }
    Ok(())
}

fn unknown() -> std::io::Error {
    std::io::Error::other("nobody with that Discord account has signed in")
}

/// Why a sign-in was turned away here (not by Discord).
#[derive(Debug)]
pub enum NoEntry {
    Blocked,
    /// Somebody else is signed in on this PC, and it didn't sign out.
    OtherAccount,
    File(std::io::Error),
}

/// `profile` signed in on the PC `install_id`. `member`: in the owner's
/// Discord server, if the bot could say. `holding`: the session the PC already
/// had, if it sent one. Returns the new session's token.
///
/// Knowing an install id is not enough to get anything: it moves no approval
/// to an account, and it can't push out somebody who is signed in there.
pub fn sign_in(
    dir: &Path,
    install_id: &str,
    profile: &Profile,
    member: Option<bool>,
    holding: Option<&str>,
    now: u64,
) -> Result<String, NoEntry> {
    let done = change(dir, |all| {
        if all.accounts.get(&profile.id).is_some_and(|a| a.blocked) {
            return Ok(Err(NoEntry::Blocked));
        }
        let before = all.of_device(install_id).cloned();
        let moved = before.as_ref().is_some_and(|b| *b != profile.id);
        if moved {
            let theirs: Vec<&String> = all
                .sessions
                .iter()
                .filter(|(_, s)| s.device == install_id && Some(&s.account) == before.as_ref() && !s.over(now))
                .map(|(key, _)| key)
                .collect();
            let held = holding.map(hash);
            if !theirs.is_empty() && !held.is_some_and(|h| theirs.contains(&&h)) {
                return Ok(Err(NoEntry::OtherAccount));
            }
            for a in all.accounts.values_mut() {
                a.devices.retain(|d| d != install_id);
            }
        }
        // One session per PC, and none that ran out.
        all.sessions.retain(|_, s| s.device != install_id && !s.over(now));

        let seed_taken = all.accounts.iter().any(|(id, a)| *id != profile.id && a.buddy_seed == install_id);
        let account = all.accounts.entry(profile.id.clone()).or_insert_with(|| Account {
            discord_name: String::new(),
            username: String::new(),
            avatar: None,
            label: None,
            approved: false,
            approved_by: Some(ApprovedBy::Owner),
            denied: false,
            checked: 0,
            blocked: false,
            member: None,
            devices: Vec::new(),
            buddy_seed: if seed_taken { new_install_id() } else { install_id.to_owned() },
            created: now,
        });
        let old_name = std::mem::replace(&mut account.discord_name, profile.global_name.clone().unwrap_or_else(|| profile.username.clone()));
        account.username = profile.username.clone();
        account.avatar = profile.avatar.clone();
        account.heard_from_bot(member, now);
        if !account.devices.iter().any(|d| d == install_id) {
            account.devices.push(install_id.to_owned());
        }
        let labels = usage::load_labels(dir);
        // A PC that was somebody else's has their name on it.
        if account.approved && !moved {
            take_name(account, &[install_id.to_owned()], &old_name, &labels);
        }
        // Somebody who isn't let in yet doesn't rename a PC the owner named.
        if account.approved || moved || !labels.contains_key(install_id) {
            usage::set_label(dir, install_id, account.name())?;
        }
        if account.approved {
            approve_devices(dir, &account.devices)?;
        } else if account.denied || (member == Some(false) && account.approved_by == Some(ApprovedBy::Membership)) {
            revoke_devices(dir, &account.devices)?;
        }
        let token = random_secret()?;
        let session = Session { account: profile.id.clone(), device: install_id.to_owned(), created: now, used: now };
        all.sessions.insert(hash(&token), session);
        Ok(Ok(token))
    });
    done.map_err(NoEntry::File)?
}

/// The app's "Sign out": its session ends. The PC stays theirs.
pub fn sign_out(dir: &Path, token: &str) -> std::io::Result<()> {
    change(dir, |all| {
        all.sessions.remove(&hash(token));
        Ok(())
    })
}

/// The owner signs a PC out.
pub fn sign_out_device(dir: &Path, install_id: &str) -> std::io::Result<()> {
    change(dir, |all| {
        all.sessions.retain(|_, s| s.device != install_id);
        Ok(())
    })
}

/// The owner lets someone in: the account and all its PCs, until he says
/// otherwise.
pub fn approve(dir: &Path, id: &str) -> std::io::Result<()> {
    change(dir, |all| {
        let a = all.accounts.get_mut(id).ok_or_else(unknown)?;
        (a.approved, a.approved_by, a.denied) = (true, Some(ApprovedBy::Owner), false);
        let name = a.discord_name.clone();
        take_name(a, &a.devices.clone(), &name, &usage::load_labels(dir));
        label_devices(dir, a)?;
        approve_devices(dir, &a.devices)
    })
}

/// The owner takes an approval back. It stays gone, also for a member of his
/// server, until he approves them again.
pub fn unapprove(dir: &Path, id: &str) -> std::io::Result<()> {
    change(dir, |all| {
        let a = all.accounts.get_mut(id).ok_or_else(unknown)?;
        (a.approved, a.denied) = (false, true);
        revoke_devices(dir, &a.devices)
    })
}

/// The bot answered about someone: a member is let in (unless the owner said
/// no), and whoever was let in as a member and isn't one is not any more.
pub fn membership(dir: &Path, id: &str, member: bool, now: u64) -> std::io::Result<()> {
    change(dir, |all| {
        let a = all.accounts.get_mut(id).ok_or_else(unknown)?;
        let changed = a.heard_from_bot(Some(member), now);
        if changed && a.approved {
            let name = a.discord_name.clone();
            take_name(a, &a.devices.clone(), &name, &usage::load_labels(dir));
            label_devices(dir, a)?;
            approve_devices(dir, &a.devices)
        } else if changed {
            revoke_devices(dir, &a.devices)
        } else {
            Ok(())
        }
    })
}

/// Those let in as members whom the bot hasn't been asked about for a day,
/// the longest ago first.
pub fn due_for_check(dir: &Path, now: u64) -> Vec<String> {
    let Ok(all) = Accounts::read(dir) else { return Vec::new() };
    let mut due: Vec<(u64, String)> = all
        .accounts
        .into_iter()
        .filter(|(_, a)| a.approved && !a.blocked && a.approved_by == Some(ApprovedBy::Membership))
        .filter(|(_, a)| now.saturating_sub(a.checked) >= CHECK_EVERY)
        .map(|(id, a)| (a.checked, id))
        .collect();
    due.sort();
    due.into_iter().map(|(_, id)| id).collect()
}

/// Block or unblock someone: the account and all its PCs (`block`).
pub fn set_blocked(dir: &Path, id: &str, blocked: bool) -> std::io::Result<()> {
    change(dir, |all| {
        let a = all.accounts.get_mut(id).ok_or_else(unknown)?;
        let mut list = Blocked::read(dir).map_err(std::io::Error::other)?;
        for device in &a.devices {
            list.set(&BlockWho::Id(device.clone()), blocked)?;
        }
        list.save(dir)?;
        a.blocked = blocked;
        if blocked {
            all.sessions.retain(|_, s| s.account != id);
        }
        Ok(())
    })
}

/// The owner's name for someone, on all their PCs (empty: their Discord name).
pub fn rename(dir: &Path, id: &str, name: &str) -> std::io::Result<()> {
    change(dir, |all| {
        let a = all.accounts.get_mut(id).ok_or_else(unknown)?;
        a.label = clean_name(name);
        a.devices.iter().try_for_each(|device| usage::set_label(dir, device, a.name()))
    })
}

/// Give the account the buddy of one of its PCs.
pub fn use_buddy_of(dir: &Path, id: &str, install_id: &str) -> std::io::Result<()> {
    change(dir, |all| {
        let taken = all.accounts.iter().any(|(other, a)| other != id && a.buddy_seed == install_id);
        let a = all.accounts.get_mut(id).ok_or_else(unknown)?;
        if taken || !a.devices.iter().any(|d| d == install_id) {
            return Err(std::io::Error::other("that buddy is somebody else's"));
        }
        a.buddy_seed = install_id.to_owned();
        Ok(())
    })
}

/// Who may use what friends share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friend {
    pub install_id: String,
    /// `None`: an approved PC nobody has signed in on yet (grace).
    pub account: Option<String>,
}

impl Friend {
    /// How they are filed in the lineup.
    pub fn key(&self) -> &str {
        self.account.as_deref().unwrap_or(&self.install_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// 401: no session, or one that ended. The app signs itself out.
    SignIn,
    /// 403: signed in, but nobody let this account in yet.
    Waiting(String),
    /// 403: blocked, or an unapproved PC that isn't signed in.
    No,
    /// 503: our own file is in trouble. Nobody gets signed out over that.
    Trouble,
}

/// Is this request from a friend? `token` is what it brought along.
pub fn authorize(
    dir: &Path,
    install_id: Option<&str>,
    token: Option<&str>,
    access: &Access,
    required: bool,
    now: u64,
) -> Result<Friend, Refusal> {
    let id = install_id.filter(|id| is_valid_install_id(id));
    let all = Accounts::read(dir).map_err(|_| Refusal::Trouble)?;
    let Some(token) = token else {
        // A PC somebody signed in on is theirs: from then on only their
        // session counts, not the install id.
        if let Some(account) = id.and_then(|id| all.of_device(id)) {
            return Err(if all.accounts[account].blocked { Refusal::No } else { Refusal::SignIn });
        }
        // The grace of this first release: an approved PC is a friend too.
        return match id {
            _ if required => Err(Refusal::SignIn),
            Some(id) if access.is_approved(id) => Ok(Friend { install_id: id.to_owned(), account: None }),
            _ => Err(Refusal::No),
        };
    };
    let key = hash(token);
    let session = all.sessions.get(&key).filter(|s| !s.over(now) && id == Some(s.device.as_str())).ok_or(Refusal::SignIn)?;
    let account = all.accounts.get(&session.account).ok_or(Refusal::SignIn)?;
    if account.blocked {
        return Err(Refusal::No);
    }
    // Once a day is enough to keep it going.
    if now.saturating_sub(session.used) > DAY {
        let _ = change(dir, |all| {
            if let Some(s) = all.sessions.get_mut(&key) {
                s.used = now;
            }
            Ok(())
        });
    }
    if !account.approved {
        return Err(Refusal::Waiting(session.account.clone()));
    }
    Ok(Friend { install_id: session.device.clone(), account: Some(session.account.clone()) })
}

/// Everyone the lineup may show, and what they are called there.
#[derive(Debug, Clone, Default)]
pub struct People {
    pub access: Access,
    pub accounts: Accounts,
    pub labels: BTreeMap<String, String>,
}

impl People {
    pub fn load(dir: &Path, access: Access) -> People {
        People { access, accounts: Accounts::read(dir).unwrap_or_default(), labels: usage::load_labels(dir) }
    }

    /// `key` is a Discord id, or the install id of a PC nobody signed in on.
    pub fn is_friend(&self, key: &str) -> bool {
        match self.accounts.accounts.get(key) {
            Some(a) => a.approved && !a.blocked,
            None => self.access.is_approved(key) && self.accounts.of_device(key).is_none(),
        }
    }

    pub fn name(&self, key: &str) -> String {
        match self.accounts.accounts.get(key) {
            Some(a) => a.name().to_owned(),
            None => self.labels.get(key).cloned().unwrap_or_default(),
        }
    }

    pub fn public_key(&self, key: &str) -> String {
        if self.accounts.accounts.contains_key(key) { public_key(key) } else { pick_key(key) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const LAPTOP: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const NOW: u64 = 1_800_000_000;

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-accounts-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sam() -> Profile {
        Profile { id: "1000001".into(), username: "sam".into(), global_name: Some("Sammy".into()), avatar: None }
    }

    fn jo() -> Profile {
        Profile { id: "1000002".into(), username: "jo".into(), ..Profile::default() }
    }

    fn approve_pc(dir: &Path, id: &str) {
        let mut access = Access::read(dir).unwrap();
        access.set_approved(id, true).unwrap();
        access.save(dir).unwrap();
    }

    fn asks(dir: &Path, id: &str, token: Option<&str>, now: u64) -> Result<Friend, Refusal> {
        authorize(dir, Some(id), token, &Access::read(dir).unwrap(), false, now)
    }

    #[test]
    fn a_session_is_one_pcs_and_only_its_hash_is_kept() {
        let dir = tmp("session");
        let token = sign_in(&dir, DESK, &sam(), Some(true), None, NOW).unwrap();
        let file = fs::read_to_string(path(&dir)).unwrap();
        assert!(!file.contains(&token) && file.contains(&hash(&token)));
        let friend = asks(&dir, DESK, Some(&token), NOW).unwrap();
        assert_eq!((friend.key(), friend.install_id.as_str()), ("1000001", DESK));
        assert_eq!(asks(&dir, LAPTOP, Some(&token), NOW), Err(Refusal::SignIn), "stolen by another PC");
        assert_eq!(asks(&dir, DESK, Some("nonsense"), NOW), Err(Refusal::SignIn), "a bad token gets no grace");
        // Used now and then it goes on; left alone it ends.
        let later = NOW + SESSION_FOR - DAY;
        assert!(asks(&dir, DESK, Some(&token), later).is_ok());
        assert!(asks(&dir, DESK, Some(&token), later + SESSION_FOR).is_ok());
        assert_eq!(asks(&dir, DESK, Some(&token), later + 3 * SESSION_FOR), Err(Refusal::SignIn));
        // Signing in again replaces it, signing out ends it.
        let second = sign_in(&dir, DESK, &sam(), None, None, NOW).unwrap();
        assert_eq!(asks(&dir, DESK, Some(&token), NOW), Err(Refusal::SignIn));
        sign_out(&dir, &second).unwrap();
        assert_eq!(asks(&dir, DESK, Some(&second), NOW), Err(Refusal::SignIn));
        let third = sign_in(&dir, DESK, &sam(), None, None, NOW).unwrap();
        sign_out_device(&dir, DESK).unwrap();
        assert_eq!(asks(&dir, DESK, Some(&third), NOW), Err(Refusal::SignIn));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_members_pc_brings_its_name_and_buddy() {
        let dir = tmp("link");
        approve_pc(&dir, DESK);
        usage::set_label(&dir, DESK, "Sam").unwrap();
        sign_in(&dir, DESK, &sam(), Some(true), None, NOW).unwrap();
        let token = sign_in(&dir, LAPTOP, &sam(), None, None, NOW + 5).unwrap();
        assert!(asks(&dir, LAPTOP, Some(&token), NOW).is_ok(), "approved once, every PC follows");
        assert!(Access::read(&dir).unwrap().is_approved(LAPTOP), "for packs too");
        assert_eq!(usage::load_labels(&dir).get(LAPTOP).map(String::as_str), Some("Sam"));
        let all = Accounts::read(&dir).unwrap();
        let me = all.me("1000001", None).unwrap();
        assert_eq!((me.buddy, me.pick_key), (Buddy::of(DESK), pick_key(DESK)), "the same buddy, hand-picks too");
        assert_eq!((me.name.as_str(), all.accounts["1000001"].name()), ("Sammy", "Sam"));
        assert_eq!(all.accounts["1000001"].devices, [DESK, LAPTOP]);
        use_buddy_of(&dir, "1000001", LAPTOP).unwrap();
        assert_eq!(Accounts::read(&dir).unwrap().me("1000001", None).unwrap().buddy, Buddy::of(LAPTOP));
        rename(&dir, "1000001", "Samuel").unwrap();
        assert_eq!(usage::load_labels(&dir).values().collect::<Vec<_>>(), ["Samuel", "Samuel"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn somebody_else_on_the_same_pc_starts_from_nothing() {
        let dir = tmp("other");
        approve_pc(&dir, DESK);
        usage::set_label(&dir, DESK, "Sam").unwrap();
        let sams = sign_in(&dir, DESK, &sam(), Some(true), None, NOW).unwrap();
        // While Sam is signed in there, only with Sam's session.
        assert!(matches!(sign_in(&dir, DESK, &jo(), Some(true), None, NOW), Err(NoEntry::OtherAccount)));
        assert!(matches!(sign_in(&dir, DESK, &jo(), Some(true), Some("made-up"), NOW), Err(NoEntry::OtherAccount)));
        assert!(asks(&dir, DESK, Some(&sams), NOW).is_ok(), "Sam's session goes on");
        assert!(!Accounts::read(&dir).unwrap().accounts.contains_key("1000002"));
        let jos = sign_in(&dir, DESK, &jo(), None, Some(&sams), NOW).unwrap();
        assert_eq!(asks(&dir, DESK, Some(&sams), NOW), Err(Refusal::SignIn));
        assert_eq!(asks(&dir, DESK, Some(&jos), NOW), Err(Refusal::Waiting("1000002".into())), "Sam's approval isn't Jo's");
        let all = Accounts::read(&dir).unwrap();
        assert_eq!(all.accounts["1000002"].name(), "jo");
        assert_ne!(all.accounts["1000002"].buddy_seed, DESK, "nor is Sam's buddy");
        assert_eq!(all.of_device(DESK).map(String::as_str), Some("1000002"));
        approve(&dir, "1000002").unwrap();
        assert!(asks(&dir, DESK, Some(&jos), NOW).is_ok());
        // Signed out (or run out), the PC can move on.
        sign_out(&dir, &jos).unwrap();
        assert!(sign_in(&dir, DESK, &sam(), None, None, NOW).is_ok());
        assert!(sign_in(&dir, DESK, &jo(), None, None, NOW + SESSION_FOR + DAY).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_approved_pc_does_not_let_its_first_account_in() {
        let dir = tmp("claim");
        approve_pc(&dir, DESK);
        usage::set_label(&dir, DESK, "Sam").unwrap();
        for member in [None, Some(false)] {
            let token = sign_in(&dir, DESK, &jo(), member, None, NOW).unwrap();
            assert_eq!(asks(&dir, DESK, Some(&token), NOW), Err(Refusal::Waiting("1000002".into())));
            assert_eq!(usage::load_labels(&dir)[DESK], "Sam", "the owner's name stays");
            assert_eq!(Accounts::read(&dir).unwrap().accounts["1000002"].label, None);
        }
        // Once the owner says yes, the name goes with the account.
        approve(&dir, "1000002").unwrap();
        assert_eq!(Accounts::read(&dir).unwrap().accounts["1000002"].name(), "Sam");
        assert_eq!(usage::load_labels(&dir)[DESK], "Sam");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_members_approval_ends_with_the_membership_and_comes_back_with_it() {
        let dir = tmp("member");
        let token = sign_in(&dir, DESK, &sam(), Some(true), None, NOW).unwrap();
        let friend = |dir: &Path| asks(dir, DESK, Some(&token), NOW);
        assert_eq!(due_for_check(&dir, NOW + CHECK_EVERY - 1), Vec::<String>::new());
        assert_eq!(due_for_check(&dir, NOW + CHECK_EVERY), ["1000001"]);
        membership(&dir, "1000001", true, NOW + CHECK_EVERY).unwrap();
        assert!(friend(&dir).is_ok() && due_for_check(&dir, NOW + CHECK_EVERY + 1).is_empty());
        membership(&dir, "1000001", false, NOW + 2 * CHECK_EVERY).unwrap();
        assert_eq!(friend(&dir), Err(Refusal::Waiting("1000001".into())));
        assert!(!Access::read(&dir).unwrap().is_approved(DESK), "no packs either");
        let a = Accounts::read(&dir).unwrap().accounts["1000001"].clone();
        assert_eq!((a.denied, a.member, a.checked), (false, Some(false), NOW + 2 * CHECK_EVERY));
        // Back in the server: in again.
        sign_in(&dir, DESK, &sam(), Some(true), None, NOW).unwrap();
        assert!(Access::read(&dir).unwrap().is_approved(DESK));
        // Signing in after leaving ends it too.
        let token = sign_in(&dir, DESK, &sam(), Some(false), None, NOW).unwrap();
        assert_eq!(asks(&dir, DESK, Some(&token), NOW), Err(Refusal::Waiting("1000001".into())));
        assert!(!Access::read(&dir).unwrap().is_approved(DESK));
        // The owner's own yes doesn't depend on the server.
        approve(&dir, "1000001").unwrap();
        membership(&dir, "1000001", false, NOW + 3 * CHECK_EVERY).unwrap();
        assert!(asks(&dir, DESK, Some(&token), NOW).is_ok());
        assert!(due_for_check(&dir, NOW + 9 * CHECK_EVERY).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_removed_approval_stays_removed() {
        let dir = tmp("removed");
        let token = sign_in(&dir, DESK, &sam(), Some(true), None, NOW).unwrap();
        sign_in(&dir, LAPTOP, &sam(), Some(true), None, NOW).unwrap();
        unapprove(&dir, "1000001").unwrap();
        assert!(!Access::read(&dir).unwrap().is_approved(DESK) && !Access::read(&dir).unwrap().is_approved(LAPTOP));
        assert_eq!(asks(&dir, DESK, Some(&token), NOW), Err(Refusal::Waiting("1000001".into())));
        // Neither membership nor signing in again brings it back.
        membership(&dir, "1000001", true, NOW + CHECK_EVERY).unwrap();
        // A PC approved by itself follows the account it joins.
        let third = "c".repeat(32);
        approve_pc(&dir, &third);
        let again = sign_in(&dir, &third, &sam(), Some(true), None, NOW).unwrap();
        assert_eq!(asks(&dir, &third, Some(&again), NOW), Err(Refusal::Waiting("1000001".into())));
        assert!(Access::read(&dir).unwrap().ids.is_empty());
        approve(&dir, "1000001").unwrap();
        let a = Accounts::read(&dir).unwrap().accounts["1000001"].clone();
        assert_eq!((a.approved, a.denied, a.approved_by), (true, false, Some(ApprovedBy::Owner)));
        assert!(asks(&dir, &third, Some(&again), NOW).is_ok());
        assert_eq!(Access::read(&dir).unwrap().ids.len(), 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_accounts_file_from_before_still_opens() {
        let dir = tmp("old");
        let account = |member: &str| {
            format!(r#"{{"discord_name":"S","approved":true,{member}"devices":["{DESK}"],"buddy_seed":"{DESK}","created":1}}"#)
        };
        let file = format!(r#"{{"accounts":{{"1000001":{},"1000002":{}}}}}"#, account(r#""member":true,"#), account(""));
        fs::write(path(&dir), file).unwrap();
        let all = Accounts::read(&dir).unwrap();
        let of = |id: &str| (all.accounts[id].approved, all.accounts[id].approved_by, all.accounts[id].denied, all.accounts[id].checked);
        assert_eq!(of("1000001"), (true, Some(ApprovedBy::Membership), false, 0));
        assert_eq!(of("1000002"), (true, Some(ApprovedBy::Owner), false, 0));
        unapprove(&dir, "1000002").unwrap();
        let all = Accounts::read(&dir).unwrap();
        assert!(all.accounts["1000002"].denied && !all.accounts["1000002"].approved);
        assert_eq!(all.accounts["1000001"].approved_by, Some(ApprovedBy::Membership), "written down now");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_an_account_only_an_approved_pc_gets_the_grace() {
        let dir = tmp("grace");
        approve_pc(&dir, DESK);
        assert_eq!(asks(&dir, DESK, None, NOW), Ok(Friend { install_id: DESK.into(), account: None }));
        assert_eq!(asks(&dir, LAPTOP, None, NOW), Err(Refusal::No));
        // Somebody's PC has no grace: only their session counts.
        approve_pc(&dir, LAPTOP);
        sign_in(&dir, LAPTOP, &sam(), Some(true), None, NOW).unwrap();
        assert_eq!(asks(&dir, LAPTOP, None, NOW), Err(Refusal::SignIn));
        set_blocked(&dir, "1000001", true).unwrap();
        assert_eq!(asks(&dir, LAPTOP, None, NOW), Err(Refusal::No));
        let access = Access::read(&dir).unwrap();
        assert_eq!(authorize(&dir, Some(DESK), None, &access, true, NOW), Err(Refusal::SignIn), "after the grace");
        assert_eq!(authorize(&dir, None, None, &access, false, NOW), Err(Refusal::No));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_blocked_account_is_out_on_every_pc() {
        let dir = tmp("blocked");
        let a = sign_in(&dir, DESK, &sam(), Some(true), None, NOW).unwrap();
        sign_in(&dir, LAPTOP, &sam(), Some(true), None, NOW).unwrap();
        set_blocked(&dir, "1000001", true).unwrap();
        let list = Blocked::read(&dir).unwrap();
        assert!(list.refuses(Some(DESK), None) && list.refuses(Some(LAPTOP), None));
        assert!(asks(&dir, DESK, Some(&a), NOW).is_err() && asks(&dir, DESK, None, NOW).is_err());
        let third = "c".repeat(32);
        assert!(matches!(sign_in(&dir, &third, &sam(), Some(true), None, NOW), Err(NoEntry::Blocked)), "nor on a new one");
        set_blocked(&dir, "1000001", false).unwrap();
        assert!(Blocked::read(&dir).unwrap().is_empty());
        assert!(sign_in(&dir, DESK, &sam(), None, None, NOW).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_file_signs_nobody_out_and_is_left_alone() {
        let dir = tmp("damaged");
        fs::write(path(&dir), b"{ not json").unwrap();
        assert_eq!(asks(&dir, DESK, Some("x"), NOW), Err(Refusal::Trouble));
        assert!(matches!(sign_in(&dir, DESK, &sam(), None, None, NOW), Err(NoEntry::File(_))));
        assert_eq!(fs::read(path(&dir)).unwrap(), b"{ not json");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn changes_from_two_sides_all_arrive() {
        let dir = tmp("race");
        std::thread::scope(|s| {
            for n in 0..8 {
                let dir = &dir;
                s.spawn(move || {
                    let who = Profile { id: format!("200000{n}"), username: format!("p{n}"), ..Profile::default() };
                    sign_in(dir, &n.to_string().repeat(32), &who, Some(true), None, NOW).unwrap();
                });
            }
        });
        assert_eq!(Accounts::read(&dir).unwrap().accounts.len(), 8);
        assert_eq!(Access::read(&dir).unwrap().ids.len(), 8);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_secret_is_never_printed_and_odd_profiles_are_refused() {
        let s = SignInSettings { client_secret: "hush".into(), required: false };
        assert!(!format!("{s:?}").contains("hush"));
        let odd = |id: &str| Profile { id: id.into(), ..sam() }.checked();
        assert!(odd("../../x").is_none() && odd("").is_none() && odd("1000001").is_some());
        assert_eq!(Profile { avatar: Some("../x".into()), ..sam() }.checked().unwrap().avatar, None);
    }
}
