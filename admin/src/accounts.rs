//! Who a friend really is: their Discord account (`banada_core::account`).
//!
//! An account is approved once, by the owner or by having the role he chose in
//! his Discord server, and every PC they sign in from follows. An approval that
//! came from the role ends when they lose it or leave (the site server looks
//! about daily); one the owner removes stays removed until he approves again.
//! Only the bot's definite answer changes anything. Only what friends share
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
    collections::{BTreeMap, BTreeSet},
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
    site_settings::SiteSettings,
    usage,
};

const FILE: &str = "accounts.json";
const SETTINGS: &str = "discord-signin.json";
const DAY: u64 = 86_400;
/// A session ends this long after it was last used.
pub const SESSION_FOR: u64 = 90 * DAY;
/// How long an automatic approval goes on before the bot is asked again.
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
    /// Who has this role in the owner's Discord server is approved without
    /// asking him. `None`: he approves everyone himself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<ChosenRole>,
    /// Who has this role hatches from the friends' series (`server::hatch_route`
    /// asks at that moment). It approves nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friends_role: Option<ChosenRole>,
}

/// A role of the owner's Discord server, as he picked it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenRole {
    /// What it is matched by, always.
    pub id: String,
    /// What it was called when picked: only ever shown.
    pub name: String,
}

/// What the bot said about someone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    /// In the owner's Discord server.
    pub member: bool,
    /// The chosen role it was asked about.
    pub role: Option<ChosenRole>,
    /// Whether they have it. `None`: the bot can't tell (an older bot, or the
    /// role is gone from the server), or no role is chosen.
    pub has_role: Option<bool>,
}

impl Heard {
    /// Enough to go by? A member whose role can't be told is not.
    pub fn is_definite(&self) -> bool {
        !self.member || self.role.is_none() || self.has_role.is_some()
    }

    /// Definitely nothing that approves anyone by itself any more.
    fn refuses(&self) -> bool {
        !self.member || self.has_role == Some(false)
    }
}

/// Never the secret, wherever this gets printed.
impl std::fmt::Debug for SignInSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (set_up, required) = (self.is_set_up(), self.required);
        write!(f, "SignInSettings {{ set_up: {set_up}, required: {required}, role: {:?}, friends_role: {:?} }}", self.role, self.friends_role)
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
    /// Has the chosen role: it ends when they lose it or leave the server.
    Role,
    /// Approved under the earlier rule, for being in the server. Never given
    /// any more; it ends when they leave, or lack a role chosen since.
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
    /// When the bot last gave a definite answer about them (0: never).
    #[serde(default)]
    pub checked: u64,
    /// The id of the role chosen then: another one now means they are due again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_role: Option<String>,
    /// The name of the role that approved them (`ApprovedBy::Role`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_role: Option<String>,
    /// Their Minecraft account, once they link one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minecraft: Option<MinecraftLink>,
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

    /// May they play on the owner's Minecraft server? Only with his own
    /// approval or the chosen role.
    pub fn may_play(&self) -> bool {
        self.approved && !self.blocked && matches!(self.approved_by, Some(ApprovedBy::Role | ApprovedBy::Owner))
    }

    /// Was the approval (held or ended) given without the owner saying so?
    fn automatic(&self) -> bool {
        matches!(self.approved_by, Some(ApprovedBy::Role | ApprovedBy::Membership))
    }

    /// The bot said something about them. An answer that isn't definite
    /// changes no approval. True if the approval was just given or taken.
    fn heard_from_bot(&mut self, heard: &Heard, now: u64) -> bool {
        self.member = Some(heard.member);
        if !heard.is_definite() {
            return false;
        }
        self.checked = now;
        self.checked_role = heard.role.as_ref().map(|r| r.id.clone());
        let was = self.approved;
        if heard.refuses() {
            if self.automatic() {
                self.approved = false;
            }
        } else if let (Some(true), Some(role)) = (heard.has_role, &heard.role) {
            // The owner's own approval stays his.
            if !self.denied && !(self.approved && self.approved_by == Some(ApprovedBy::Owner)) {
                (self.approved, self.approved_by) = (true, Some(ApprovedBy::Role));
                self.approved_role = Some(role.name.clone());
            }
        }
        was != self.approved
    }
}

/// A friend's Minecraft account, kept with theirs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinecraftLink {
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub changes: Vec<u64>,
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
                        a.discord_name = banada_core::identity::plain_direction(&a.discord_name);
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
            // Filled by `mc_friends::fill`, which knows the owner's switch.
            minecraft: None,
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

/// `profile` signed in on the PC `install_id`. `heard`: what the bot said
/// about them, if it could. `holding`: the session the PC already
/// had, if it sent one. Returns the new session's token.
///
/// Knowing an install id is not enough to get anything: it moves no approval
/// to an account, and it can't push out somebody who is signed in there.
pub fn sign_in(
    dir: &Path,
    install_id: &str,
    profile: &Profile,
    heard: Option<&Heard>,
    holding: Option<&str>,
    now: u64,
) -> Result<String, NoEntry> {
    let done = change(dir, |all| {
        if all.accounts.get(&profile.id).is_some_and(|a| a.blocked) {
            return Ok(Err(NoEntry::Blocked));
        }
        let before = all.of_device(install_id).cloned();
        let moved = before.as_ref().is_some_and(|b| *b != profile.id);
        // Was the PC let in along with the account it was signed in to?
        let came_along = moved && before.as_ref().and_then(|b| all.accounts.get(b)).is_some_and(|b| b.approved);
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
            checked_role: None,
            approved_role: None,
            minecraft: None,
            blocked: false,
            member: None,
            devices: Vec::new(),
            buddy_seed: if seed_taken { new_install_id() } else { install_id.to_owned() },
            created: now,
        });
        let old_name = std::mem::replace(
            &mut account.discord_name,
            banada_core::identity::plain_direction(profile.global_name.as_deref().unwrap_or(&profile.username)),
        );
        account.username = profile.username.clone();
        account.avatar = profile.avatar.clone();
        if let Some(heard) = heard {
            account.heard_from_bot(heard, now);
        }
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
        } else if account.denied || (account.automatic() && heard.is_some_and(Heard::refuses)) {
            revoke_devices(dir, &account.devices)?;
        } else if came_along {
            // That stays with the other account. A PC the owner let in by
            // itself keeps its own.
            revoke_devices(dir, &[install_id.to_owned()])?;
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

/// The owner takes an approval back. It stays gone, also for someone with the
/// chosen role, until he approves them again.
pub fn unapprove(dir: &Path, id: &str) -> std::io::Result<()> {
    change(dir, |all| {
        let a = all.accounts.get_mut(id).ok_or_else(unknown)?;
        (a.approved, a.denied) = (false, true);
        revoke_devices(dir, &a.devices)
    })
}

/// The bot answered about someone: with the chosen role they are let in
/// (unless the owner said no), and whoever was let in without him and
/// definitely lacks it, or left the server, is not any more.
pub fn heard(dir: &Path, id: &str, heard: &Heard, now: u64) -> std::io::Result<()> {
    change(dir, |all| {
        let a = all.accounts.get_mut(id).ok_or_else(unknown)?;
        let changed = a.heard_from_bot(heard, now);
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

/// Those approved without the owner whom to ask the bot about: not for a day,
/// or not since another role was chosen (`role`, its id). The latter come
/// first and are marked `true`; then the longest ago first.
pub fn due_for_check(dir: &Path, now: u64, role: Option<&str>) -> Vec<(String, bool)> {
    let Ok(all) = Accounts::read(dir) else { return Vec::new() };
    let mut due: Vec<(bool, u64, String)> = all
        .accounts
        .into_iter()
        .filter(|(_, a)| a.approved && !a.blocked && a.automatic())
        .map(|(id, a)| (role.is_some() && a.checked_role.as_deref() != role, a.checked, id))
        .filter(|(changed, checked, _)| *changed || now.saturating_sub(*checked) >= CHECK_EVERY)
        .collect();
    due.sort_by(|a, b| (!a.0, a.1, &a.2).cmp(&(!b.0, b.1, &b.2)));
    due.into_iter().map(|(changed, _, id)| (id, changed)).collect()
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

/// A friend may change their Minecraft name this often in `NAME_WINDOW`.
pub const NAME_CHANGES: usize = 3;
pub const NAME_WINDOW: u64 = 7 * DAY;

/// Why a Minecraft name wasn't linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotLinked {
    /// Linked to somebody else, also if they are blocked.
    Taken,
    TooOften,
}

/// Link a Minecraft account (already looked up) to theirs. `Ok(true)`: it is
/// new. One Minecraft account goes with one friend.
pub fn set_minecraft(dir: &Path, id: &str, uuid: &str, name: &str, now: u64) -> std::io::Result<Result<bool, NotLinked>> {
    link_minecraft(dir, id, uuid, name, Some(now))
}

/// The same from Banada Admin: the owner isn't held to the friend's limit, and
/// it doesn't use up any of the friend's changes.
pub fn set_minecraft_by_owner(dir: &Path, id: &str, uuid: &str, name: &str) -> std::io::Result<Result<bool, NotLinked>> {
    link_minecraft(dir, id, uuid, name, None)
}

/// `counted`: when the friend changed it (`None`: the owner did).
fn link_minecraft(dir: &Path, id: &str, uuid: &str, name: &str, counted: Option<u64>) -> std::io::Result<Result<bool, NotLinked>> {
    change(dir, |all| {
        let theirs = |a: &Account| a.minecraft.as_ref().and_then(|m| m.uuid.as_deref()) == Some(uuid);
        if all.accounts.iter().any(|(other, a)| other != id && theirs(a)) {
            return Ok(Err(NotLinked::Taken));
        }
        let a = all.accounts.get_mut(id).ok_or_else(unknown)?;
        let same = theirs(a);
        let link = a.minecraft.get_or_insert_default();
        if let Some(now) = counted {
            link.changes.retain(|at| now.saturating_sub(*at) < NAME_WINDOW);
            if !same {
                if link.changes.len() >= NAME_CHANGES {
                    return Ok(Err(NotLinked::TooOften));
                }
                link.changes.push(now);
            }
        }
        (link.uuid, link.name) = (Some(uuid.to_owned()), Some(name.to_owned()));
        Ok(Ok(!same))
    })
}

/// Unlink: by the friend or the owner. The count of changes stays.
pub fn clear_minecraft(dir: &Path, id: &str) -> std::io::Result<()> {
    change(dir, |all| {
        let a = all.accounts.get_mut(id).ok_or_else(unknown)?;
        if let Some(link) = &mut a.minecraft {
            (link.uuid, link.name) = (None, None);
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

/// A name as the eye takes it: small letters and digits only, with the usual
/// look-alikes made one, so "Sam", "sam " and "S.a.m" are the same.
pub fn plain(name: &str) -> String {
    let look = |c: char| {
        // Capitals that look Latin while their small letters don't.
        let c = match c {
            'В' => 'b',
            'Н' => 'h',
            'К' => 'k',
            'М' => 'm',
            'Т' => 't',
            c => c,
        };
        let c = c.to_lowercase().next()?;
        c.is_alphanumeric().then_some(match c {
            '1' | 'i' | 'і' | 'ι' => 'l',
            '0' | 'о' | 'ο' => 'o',
            'а' | 'α' => 'a',
            'с' => 'c',
            'е' | 'ε' => 'e',
            'ј' => 'j',
            'κ' => 'k',
            'р' | 'ρ' => 'p',
            'ѕ' => 's',
            'τ' => 't',
            'υ' => 'u',
            'ν' => 'v',
            'х' | 'χ' => 'x',
            'у' => 'y',
            c => c,
        })
    };
    name.chars().filter_map(look).collect()
}

/// The accounts (by id) that go by their own choice of name (the owner gave
/// them none) and look like someone else: another account, a PC that isn't
/// theirs as the owner named it, or the owner (`dir`: the usage folder).
pub fn same_names(dir: &Path, all: &Accounts, labels: &BTreeMap<String, String>) -> BTreeSet<String> {
    let owner = dir.parent().and_then(|ws| SiteSettings::load(&ws.join("mock")).ok()).and_then(|s| s.owner);
    let owner = owner.as_deref().map(plain);
    let accounts: Vec<(&String, [String; 2])> =
        all.accounts.iter().map(|(id, a)| (id, [plain(&a.discord_name), a.label.as_deref().map(plain).unwrap_or_default()])).collect();
    let pcs: Vec<(&String, String)> = labels.iter().map(|(pc, name)| (pc, plain(name))).collect();
    let alike = |(id, a): &(&String, &Account)| {
        let mine = plain(&a.discord_name);
        a.label.is_none()
            && !mine.is_empty()
            && (owner.as_ref() == Some(&mine)
                || accounts.iter().any(|(other, names)| other != id && names.contains(&mine))
                || pcs.iter().any(|(pc, name)| *name == mine && !a.devices.contains(pc)))
    };
    all.accounts.iter().filter(alike).map(|(id, _)| id.clone()).collect()
}

/// Everyone the lineup may show, and what they are called there.
#[derive(Debug, Clone, Default)]
pub struct People {
    pub access: Access,
    pub accounts: Accounts,
    pub labels: BTreeMap<String, String>,
    /// Who needs their username beside their name (`same_names`).
    pub same_name: BTreeSet<String>,
}

impl People {
    pub fn load(dir: &Path, access: Access) -> People {
        People::of(dir, access, Accounts::read(dir).unwrap_or_default())
    }

    /// `load`, but accounts that can't be read are an error, not "none".
    pub fn try_load(dir: &Path, access: Access) -> Result<People, String> {
        Ok(People::of(dir, access, Accounts::read(dir)?))
    }

    fn of(dir: &Path, access: Access, accounts: Accounts) -> People {
        let labels = usage::load_labels(dir);
        let same_name = same_names(dir, &accounts, &labels);
        People { access, accounts, labels, same_name }
    }

    /// `key` is a Discord id, or the install id of a PC nobody signed in on.
    pub fn is_friend(&self, key: &str) -> bool {
        match self.accounts.accounts.get(key) {
            Some(a) => a.approved && !a.blocked,
            None => self.access.is_approved(key) && self.accounts.of_device(key).is_none(),
        }
    }

    /// What other friends see. A name its holder chose that looks like
    /// someone else's (or like it has a username already) gets theirs.
    pub fn name(&self, key: &str) -> String {
        match self.accounts.accounts.get(key) {
            Some(a) if !a.username.is_empty() && (self.same_name.contains(key) || (a.label.is_none() && a.discord_name.contains("(@"))) => {
                format!("{} (@{})", a.name(), a.username)
            }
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

    #[test]
    fn names_that_look_the_same() {
        for same in ["Sam", "sam ", "S.a.m", "SAM!", "\u{0405}\u{0430}m", "S\u{200b}am"] {
            assert_eq!(plain(same), plain("sam"), "{same:?}");
        }
        assert_eq!(plain("Bill 01"), plain("BiII Ol"));
        assert_ne!(plain("Sam"), plain("Pam"));
        assert_eq!(plain(" .-_ "), "");
    }

    #[test]
    fn a_friend_who_takes_anothers_name_is_shown_with_their_username() {
        let ws = tmp("same-name");
        let dir = ws.join("usage");
        let account = |name: &str, username: &str, label: Option<&str>, pc: &str| Account {
            discord_name: name.into(),
            username: username.into(),
            avatar: None,
            label: label.map(str::to_owned),
            approved: true,
            approved_by: Some(ApprovedBy::Owner),
            denied: false,
            checked: 0,
            checked_role: None,
            approved_role: None,
            minecraft: None,
            blocked: false,
            member: None,
            devices: vec![pc.repeat(32)],
            buddy_seed: pc.repeat(32),
            created: NOW,
        };
        let mut all = Accounts::default();
        for (id, a) in [
            ("1", account("Sammy", "sam", Some("Sam"), "1")),
            ("2", account("s.a.m", "mallory", None, "2")),
            ("3", account("Thomas", "not.thomas", None, "3")),
            ("4", account("Kim", "kim", None, "4")),
            ("5", account("Jo", "jojo", None, "5")),
            ("6", account("Sam (@sam)", "eve", None, "6")),
            ("7", account("...", "dots", None, "7")),
            ("8", account("!!", "bangs", None, "8")),
        ] {
            all.accounts.insert(id.into(), a);
        }
        write(&path(&dir), &all).unwrap();
        // A PC nobody signed in on, and Kim's own.
        usage::set_label(&dir, &"9".repeat(32), "Jo").unwrap();
        usage::set_label(&dir, &"4".repeat(32), "Kim").unwrap();
        SiteSettings { owner: Some("Thomas".into()), ..SiteSettings::default() }.save(&ws.join("mock")).unwrap();
        let people = People::load(&dir, Access::default());
        let names: Vec<String> = ["1", "2", "3", "4", "5", "6", "7", "8"].iter().map(|id| people.name(id)).collect();
        assert_eq!(
            names,
            ["Sam", "s.a.m (@mallory)", "Thomas (@not.thomas)", "Kim", "Jo (@jojo)", "Sam (@sam) (@eve)", "...", "!!"]
        );
        assert_eq!(people.name(&"9".repeat(32)), "Jo");
        let _ = fs::remove_dir_all(&ws);
    }

    fn role(id: &str) -> ChosenRole {
        ChosenRole { id: id.into(), name: "the boys".into() }
    }

    /// A member, asked about the role "900": has it, hasn't, or can't tell.
    fn member(has_role: Option<bool>) -> Heard {
        Heard { member: true, role: Some(role("900")), has_role }
    }

    fn holder() -> Heard {
        member(Some(true))
    }

    fn gone() -> Heard {
        Heard { member: false, role: Some(role("900")), has_role: None }
    }

    /// No role is chosen.
    fn no_role(member: bool) -> Heard {
        Heard { member, role: None, has_role: None }
    }

    fn get(dir: &Path) -> Account {
        Accounts::read(dir).unwrap().accounts["1000001"].clone()
    }

    /// As the earlier rule left it: approved for being in the server.
    fn approved_as_member(dir: &Path) {
        change(dir, |all| {
            let a = all.accounts.get_mut("1000001").unwrap();
            (a.approved, a.approved_by, a.member) = (true, Some(ApprovedBy::Membership), Some(true));
            approve_devices(dir, &a.devices)
        })
        .unwrap();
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
        let token = sign_in(&dir, DESK, &sam(), Some(&holder()), None, NOW).unwrap();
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
        sign_in(&dir, DESK, &sam(), Some(&holder()), None, NOW).unwrap();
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
        let sams = sign_in(&dir, DESK, &sam(), Some(&holder()), None, NOW).unwrap();
        // While Sam is signed in there, only with Sam's session.
        assert!(matches!(sign_in(&dir, DESK, &jo(), Some(&holder()), None, NOW), Err(NoEntry::OtherAccount)));
        assert!(matches!(sign_in(&dir, DESK, &jo(), Some(&holder()), Some("made-up"), NOW), Err(NoEntry::OtherAccount)));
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
    fn a_pc_let_in_with_an_account_moves_on_without_that() {
        let dir = tmp("moves-on");
        let packs = |pc: &str| Access::read(&dir).unwrap().is_approved(pc);
        // Jo waits, on a laptop the owner let in by itself.
        approve_pc(&dir, LAPTOP);
        sign_in(&dir, LAPTOP, &jo(), None, None, NOW).unwrap();
        let sams = sign_in(&dir, DESK, &sam(), Some(&holder()), None, NOW).unwrap();
        assert!(packs(DESK));
        // Whatever the bot can say about Jo, short of the role.
        let mut last = sams;
        for said in [None, Some(member(None)), Some(no_role(true)), Some(member(Some(false))), Some(gone())] {
            last = sign_in(&dir, DESK, &jo(), said.as_ref(), Some(&last), NOW).unwrap();
            assert_eq!(asks(&dir, DESK, Some(&last), NOW), Err(Refusal::Waiting("1000002".into())));
            assert!(!packs(DESK), "{said:?}");
            assert!(packs(LAPTOP), "the owner's own yes to a PC stays");
            // Back in their own account Sam has everything again, bot or no bot.
            last = sign_in(&dir, DESK, &sam(), None, Some(&last), NOW).unwrap();
            assert!(asks(&dir, DESK, Some(&last), NOW).is_ok() && packs(DESK));
        }
        // Really switching: the bot couldn't be asked at first, then it says yes.
        last = sign_in(&dir, DESK, &jo(), None, Some(&last), NOW).unwrap();
        heard(&dir, "1000002", &holder(), NOW).unwrap();
        assert!(asks(&dir, DESK, Some(&last), NOW).is_ok() && packs(DESK));
        // Between two approved accounts nothing is lost on the way.
        last = sign_in(&dir, DESK, &sam(), None, Some(&last), NOW).unwrap();
        assert!(packs(DESK));
        sign_in(&dir, DESK, &jo(), None, Some(&last), NOW).unwrap();
        assert!(packs(DESK) && packs(LAPTOP));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pc_the_owner_let_in_keeps_that_between_accounts_still_waiting() {
        let dir = tmp("own-yes");
        approve_pc(&dir, DESK);
        let sams = sign_in(&dir, DESK, &sam(), None, None, NOW).unwrap();
        sign_in(&dir, DESK, &jo(), None, Some(&sams), NOW).unwrap();
        assert!(Access::read(&dir).unwrap().is_approved(DESK));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_approved_pc_does_not_let_its_first_account_in() {
        let dir = tmp("claim");
        approve_pc(&dir, DESK);
        usage::set_label(&dir, DESK, "Sam").unwrap();
        for said in [None, Some(gone()), Some(member(Some(false))), Some(member(None)), Some(no_role(true))] {
            let token = sign_in(&dir, DESK, &jo(), said.as_ref(), None, NOW).unwrap();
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
    fn the_roles_approval_ends_with_the_role_and_comes_back_with_it() {
        let dir = tmp("role");
        let token = sign_in(&dir, DESK, &sam(), Some(&holder()), None, NOW).unwrap();
        let friend = |dir: &Path| asks(dir, DESK, Some(&token), NOW);
        let a = get(&dir);
        assert_eq!((a.approved_by, a.approved_role.as_deref(), a.checked_role.as_deref()), (Some(ApprovedBy::Role), Some("the boys"), Some("900")));
        assert!(a.may_play() && friend(&dir).is_ok() && Access::read(&dir).unwrap().is_approved(DESK));
        let due = |now| due_for_check(&dir, now, Some("900"));
        assert_eq!(due(NOW + CHECK_EVERY - 1), []);
        assert_eq!(due(NOW + CHECK_EVERY), [("1000001".to_owned(), false)]);
        heard(&dir, "1000001", &holder(), NOW + CHECK_EVERY).unwrap();
        assert!(friend(&dir).is_ok() && due(NOW + CHECK_EVERY + 1).is_empty());

        // Can't tell changes nothing, and they stay due.
        heard(&dir, "1000001", &member(None), NOW + 2 * CHECK_EVERY).unwrap();
        assert!(friend(&dir).is_ok() && get(&dir).checked == NOW + CHECK_EVERY);
        // Without the role, or out of the server: out, and no packs either.
        for (n, said) in [member(Some(false)), gone()].iter().enumerate() {
            let now = NOW + (3 + n as u64) * CHECK_EVERY;
            heard(&dir, "1000001", said, now).unwrap();
            assert_eq!(friend(&dir), Err(Refusal::Waiting("1000001".into())));
            assert!(!Access::read(&dir).unwrap().is_approved(DESK));
            let a = get(&dir);
            assert_eq!((a.denied, a.member, a.checked, a.may_play()), (false, Some(said.member), now, false));
            // Waiting ones aren't looked up by themselves.
            assert!(due(now + 9 * CHECK_EVERY).is_empty());
            heard(&dir, "1000001", &holder(), now).unwrap();
            assert!(friend(&dir).is_ok() && Access::read(&dir).unwrap().is_approved(DESK));
        }
        // Signing in without the role ends it too.
        let token = sign_in(&dir, DESK, &sam(), Some(&member(Some(false))), None, NOW).unwrap();
        assert_eq!(asks(&dir, DESK, Some(&token), NOW), Err(Refusal::Waiting("1000001".into())));
        assert!(!Access::read(&dir).unwrap().is_approved(DESK));
        // The owner's own yes doesn't depend on the server, and is never turned back.
        approve(&dir, "1000001").unwrap();
        for said in [holder(), member(Some(false)), gone()] {
            heard(&dir, "1000001", &said, NOW + 9 * CHECK_EVERY).unwrap();
            let a = get(&dir);
            assert_eq!((a.approved, a.approved_by, a.may_play()), (true, Some(ApprovedBy::Owner), true));
        }
        assert!(asks(&dir, DESK, Some(&token), NOW).is_ok());
        assert!(due(NOW + 20 * CHECK_EVERY).is_empty() && due_for_check(&dir, NOW, Some("901")).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn another_role_makes_everyone_due_at_once() {
        let dir = tmp("changed");
        sign_in(&dir, DESK, &sam(), Some(&holder()), None, NOW).unwrap();
        sign_in(&dir, LAPTOP, &jo(), Some(&holder()), None, NOW + 1).unwrap();
        let other = |has_role| Heard { member: true, role: Some(role("901")), has_role };
        assert_eq!(due_for_check(&dir, NOW + 2, Some("901")), [("1000001".to_owned(), true), ("1000002".to_owned(), true)]);
        heard(&dir, "1000001", &other(Some(false)), NOW + 3).unwrap();
        heard(&dir, "1000002", &other(Some(true)), NOW + 3).unwrap();
        assert!(!get(&dir).approved && Accounts::read(&dir).unwrap().accounts["1000002"].approved);
        assert!(due_for_check(&dir, NOW + 4, Some("901")).is_empty());
        // With no role chosen, nothing is due early.
        assert!(due_for_check(&dir, NOW + 4, None).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_server_member_from_the_earlier_rule_stays_until_a_role_says_otherwise() {
        let dir = tmp("earlier");
        sign_in(&dir, DESK, &sam(), Some(&no_role(true)), None, NOW).unwrap();
        assert!(!get(&dir).approved, "being a member lets nobody in any more");
        approved_as_member(&dir);
        assert!(!get(&dir).may_play());
        assert_eq!(due_for_check(&dir, NOW + CHECK_EVERY, None), [("1000001".to_owned(), false)]);
        heard(&dir, "1000001", &no_role(true), NOW + 1).unwrap();
        sign_in(&dir, DESK, &sam(), Some(&no_role(true)), None, NOW + 2).unwrap();
        assert_eq!((get(&dir).approved, get(&dir).approved_by), (true, Some(ApprovedBy::Membership)));
        // Can't tell: still in.
        heard(&dir, "1000001", &member(None), NOW + 3).unwrap();
        assert!(get(&dir).approved);
        // With the role it becomes the role's.
        heard(&dir, "1000001", &holder(), NOW + 4).unwrap();
        assert_eq!((get(&dir).approved_by, get(&dir).may_play()), (Some(ApprovedBy::Role), true));
        // Without it, or gone, it ends.
        for said in [member(Some(false)), gone(), no_role(false)] {
            approved_as_member(&dir);
            heard(&dir, "1000001", &said, NOW + 5).unwrap();
            assert_eq!((get(&dir).approved, get(&dir).denied), (false, false), "{said:?}");
            assert!(!Access::read(&dir).unwrap().is_approved(DESK));
        }
        // The owner keeps one for good.
        approved_as_member(&dir);
        approve(&dir, "1000001").unwrap();
        heard(&dir, "1000001", &gone(), NOW + 6).unwrap();
        assert_eq!((get(&dir).approved, get(&dir).approved_by), (true, Some(ApprovedBy::Owner)));
        set_blocked(&dir, "1000001", true).unwrap();
        assert!(!get(&dir).may_play());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_removed_approval_stays_removed() {
        let dir = tmp("removed");
        let token = sign_in(&dir, DESK, &sam(), Some(&holder()), None, NOW).unwrap();
        sign_in(&dir, LAPTOP, &sam(), Some(&holder()), None, NOW).unwrap();
        unapprove(&dir, "1000001").unwrap();
        assert!(!Access::read(&dir).unwrap().is_approved(DESK) && !Access::read(&dir).unwrap().is_approved(LAPTOP));
        assert_eq!(asks(&dir, DESK, Some(&token), NOW), Err(Refusal::Waiting("1000001".into())));
        // Neither the role nor signing in again brings it back.
        heard(&dir, "1000001", &holder(), NOW + CHECK_EVERY).unwrap();
        // A PC approved by itself follows the account it joins.
        let third = "c".repeat(32);
        approve_pc(&dir, &third);
        let again = sign_in(&dir, &third, &sam(), Some(&holder()), None, NOW).unwrap();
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
        let one = &all.accounts["1000001"];
        assert_eq!((&one.minecraft, &one.checked_role, &one.approved_role), (&None, &None, &None));
        assert!(!fs::read_to_string(path(&dir)).unwrap().contains("minecraft"));
        // A link with nothing in it yet reads too.
        let link: MinecraftLink = serde_json::from_str("{}").unwrap();
        assert_eq!(link, MinecraftLink::default());
        // So does the sign-in settings file from before roles.
        fs::write(dir.join(SETTINGS), r#"{"client_secret":"hush","required":true}"#).unwrap();
        let old = SignInSettings::load(&dir);
        assert!(old.must_sign_in() && old.role.is_none());
        SignInSettings { role: Some(role("900")), ..old }.save(&dir).unwrap();
        assert_eq!(SignInSettings::load(&dir).role, Some(role("900")));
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
        sign_in(&dir, LAPTOP, &sam(), Some(&holder()), None, NOW).unwrap();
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
        let a = sign_in(&dir, DESK, &sam(), Some(&holder()), None, NOW).unwrap();
        sign_in(&dir, LAPTOP, &sam(), Some(&holder()), None, NOW).unwrap();
        set_blocked(&dir, "1000001", true).unwrap();
        let list = Blocked::read(&dir).unwrap();
        assert!(list.refuses(Some(DESK), None) && list.refuses(Some(LAPTOP), None));
        assert!(asks(&dir, DESK, Some(&a), NOW).is_err() && asks(&dir, DESK, None, NOW).is_err());
        let third = "c".repeat(32);
        assert!(matches!(sign_in(&dir, &third, &sam(), Some(&holder()), None, NOW), Err(NoEntry::Blocked)), "nor on a new one");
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
                    sign_in(dir, &n.to_string().repeat(32), &who, Some(&holder()), None, NOW).unwrap();
                });
            }
        });
        assert_eq!(Accounts::read(&dir).unwrap().accounts.len(), 8);
        assert_eq!(Access::read(&dir).unwrap().ids.len(), 8);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_secret_is_never_printed_and_odd_profiles_are_refused() {
        let s = SignInSettings { client_secret: "hush".into(), ..SignInSettings::default() };
        assert!(!format!("{s:?}").contains("hush"));
        let odd = |id: &str| Profile { id: id.into(), ..sam() }.checked();
        assert!(odd("../../x").is_none() && odd("").is_none() && odd("1000001").is_some());
        assert_eq!(Profile { avatar: Some("../x".into()), ..sam() }.checked().unwrap().avatar, None);
    }
}
