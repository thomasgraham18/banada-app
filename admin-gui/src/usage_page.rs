//! What Friends reads about who uses Banada, and what it changes: who may get
//! packs, who is blocked, which PCs are named or hidden, the visits log. Read
//! from the usage log the server writes (`usage\` beside `site\`), so it also
//! shows what a separately running server logged. `pages::friends` draws it.

use std::{collections::BTreeMap, path::Path};

use banada_admin::{
    access::Access,
    accounts,
    block::{address_key, Blocked, Who},
    buddies, hidden, open_games, private,
    usage::{self, Friend},
};
use banada_core::identity::{public_code, read_code};
use std::collections::BTreeSet;

use crate::app::App;

/// Each friend's buddy card as their app last sent it, by account or PC.
fn looks(dir: &Path) -> BTreeMap<String, banada_core::buddy::Card> {
    buddies::rows(dir).into_iter().filter_map(|r| Some((r.key, r.card?))).collect()
}

/// Read who uses Banada and who may: the log, access, blocks, buddies and
/// people. A handful of small files.
pub fn load(app: &mut App) {
    let (friends, access, blocked) = match &app.ws {
        Some(ws) => {
            let dir = usage::dir_for_site(&ws.site());
            (usage::summarize(&dir), Access::read(&dir), Blocked::read(&dir))
        }
        None => (Vec::new(), Ok(Access::default()), Ok(Blocked::default())),
    };
    app.usage = Some(friends);
    app.buddies = app.ws.as_ref().map(|ws| buddies::kept(&usage::dir_for_site(&ws.site()))).unwrap_or_default();
    app.access = access;
    app.blocked = blocked;
    crate::accounts_card::load(app);
    app.friends.looks = app.ws.as_ref().map(|ws| looks(&usage::dir_for_site(&ws.site()))).unwrap_or_default();
    let dir = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site()));
    app.open_games = dir.as_ref().map_or_else(|| Ok(Default::default()), |dir| open_games::Choice::read(dir));
    app.own_pcs = dir.and_then(|dir| private::Owner::read(&dir).ok()).is_some_and(|o| !o.pcs.is_empty());
    sort_out(app);
}

/// Which PCs are somebody the owner knows, and leave out the ones he hid.
/// One he has since named or let in shows again.
fn sort_out(app: &mut App) {
    let Some(dir) = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site())) else { return };
    let owners = private::Owner::read(&dir).map(|o| o.pcs).unwrap_or_default();
    let access = app.access.as_ref().ok();
    let blocked = app.blocked.as_ref().ok();
    let friends = app.usage.take().unwrap_or_default();
    app.known_pcs = friends
        .iter()
        .filter_map(|f| {
            let id = f.id.as_ref()?;
            let known = f.name.is_some()
                || owners.contains(id)
                || access.is_some_and(|a| a.is_approved(id))
                || blocked.is_some_and(|b| b.ids.contains(id))
                || app.accounts.owner_of(id).is_some();
            known.then(|| id.clone())
        })
        .collect();
    app.hidden_pcs = hidden::load(&dir);
    app.hidden_pcs.retain(|id| !app.known_pcs.contains(id));
    let mut friends = friends;
    friends.retain(|f| f.id.as_ref().is_none_or(|id| !app.hidden_pcs.contains(id)));
    app.usage = Some(friends);
}

/// Change who is hidden and read the lists again.
pub fn set_hidden(app: &mut App, change: impl FnOnce(&mut BTreeSet<String>)) {
    let Some(dir) = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site())) else { return };
    let mut ids = hidden::load(&dir);
    change(&mut ids);
    match hidden::save(&dir, &ids) {
        Ok(()) => load(app),
        Err(e) => app.status = Some((format!("Couldn't save that: {e}"), true)),
    }
}

/// PCs that were refused and are neither approved nor blocked, while access
/// control is on: somebody waiting to be let in.
pub fn waiting_pcs(app: &App) -> usize {
    let (Ok(access), Ok(blocked)) = (&app.access, &app.blocked) else { return 0 };
    if !access.on {
        return 0;
    }
    app.usage
        .iter()
        .flatten()
        .filter(|f| f.refused.is_some() && f.id.as_deref().is_some_and(|id| !access.is_approved(id) && !blocked.ids.contains(id)))
        .count()
}

/// Approve or un-approve the PC that `text` means (a code or an id). A PC
/// somebody signed in on stands for their whole account. True when saved.
pub fn approve(app: &mut App, text: &str, yes: bool) -> bool {
    let Some(ws) = &app.ws else { return false };
    let dir = usage::dir_for_site(&ws.site());
    let mut known: Vec<String> = app.usage.iter().flatten().filter_map(|f| f.id.clone()).collect();
    known.extend(app.access.iter().flat_map(|a| a.ids.iter().cloned()));
    known.extend(app.blocked.iter().flat_map(|b| b.ids.iter().cloned()));
    known.extend(accounts::Accounts::read(&dir).into_iter().flat_map(|a| a.accounts.into_values()).flat_map(|a| a.devices));
    let id = match resolve_pc(text, &known) {
        Ok(id) => id,
        Err(why) => {
            app.status = Some((why, true));
            return false;
        }
    };
    match apply_access(&dir, None, Some(&(id.clone(), yes))) {
        Ok(whole_account) => {
            let blocked = app.blocked.as_ref().is_ok_and(|b| b.ids.contains(&id));
            let words = match (yes, whole_account) {
                (true, _) if blocked => "Approved, but that PC is still blocked: unblock it to let it in.",
                (true, true) => "Approved, with all their PCs.",
                (true, false) => "Approved. That PC gets packs from its next check.",
                (false, true) => "Removed their approval, on all their PCs.",
                (false, false) => "Approval removed.",
            };
            app.status = Some((words.to_owned(), false));
            app.usage = None;
            true
        }
        Err(e) => {
            app.status = Some((format!("Couldn't save who may get packs: {e}"), true));
            false
        }
    }
}

/// Turn access control on or off. True when saved.
pub fn set_access(app: &mut App, on: bool) -> bool {
    let Some(ws) = &app.ws else { return false };
    match apply_access(&usage::dir_for_site(&ws.site()), Some(on), None) {
        Ok(_) => {
            let words = if on { "Access control is on: only approved PCs get packs now." } else { "Access control is off: anyone with the address can get packs." };
            app.status = Some((words.to_owned(), false));
            app.usage = None;
            true
        }
        Err(e) => {
            app.status = Some((format!("Couldn't save who may get packs: {e}"), true));
            false
        }
    }
}

/// Block or unblock one PC or address.
pub fn block(app: &mut App, who: &Who, yes: bool) {
    let Some(ws) = &app.ws else { return };
    app.status = Some(match set_blocked(&usage::dir_for_site(&ws.site()), who, yes) {
        Ok(()) => (blocked_status(who, yes).to_owned(), false),
        Err(e) => (format!("Couldn't save who is blocked: {e}"), true),
    });
    app.usage = None;
}

pub fn name_pc(app: &mut App, id: &str, name: &str) {
    let Some(ws) = &app.ws else { return };
    match set_name(&usage::dir_for_site(&ws.site()), id, name) {
        Ok(()) => {
            app.status = Some(("Saved the name.".to_owned(), false));
            app.usage = None;
        }
        Err(e) => app.status = Some((format!("Couldn't save that name: {e}"), true)),
    }
}

/// Start the visits log again, keeping a copy.
pub fn clear_log(app: &mut App) {
    let Some(ws) = &app.ws else { return };
    match usage::clear(&usage::dir_for_site(&ws.site()), usage::now_secs()) {
        Ok((_, 0)) => app.status = Some(("The usage log was already empty.".to_owned(), false)),
        Ok((backup, _)) => {
            let name = backup.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            app.status = Some((format!("Cleared the usage log. A copy is in usage\\{name}."), false));
            app.usage = None;
        }
        Err(e) => app.status = Some((format!("Couldn't clear the usage log: {e}"), true)),
    }
}

/// The PC that `text` means: a whole install id (an app up to 0.21.0 shows
/// it), or the short code of one of the PCs in `known`. `Err`: what to tell
/// the owner.
fn resolve_pc(text: &str, known: &[String]) -> Result<String, String> {
    let text = text.trim().to_ascii_lowercase();
    if banada_core::identity::is_valid_install_id(&text) {
        return Ok(text);
    }
    let Some(code) = read_code(&text) else { return Err("That isn't a PC's code.".to_owned()) };
    let mut found: Vec<&String> = known.iter().filter(|id| public_code(id) == code).collect();
    found.sort();
    found.dedup();
    match found.as_slice() {
        [one] => Ok((*one).clone()),
        [] => Err(format!(
            "No PC the site has seen has the code {code}. Ask them to open Banada with \"Let the site log what I \
             download\" switched on in Settings, then try again."
        )),
        _ => Err(format!("More than one PC has the code {code}, so nothing was approved. Use the button on the right one's card below.")),
    }
}

/// Save access control and one approval. A PC somebody signed in on stands for
/// the person: their whole account is approved, or not (true then).
fn apply_access(dir: &std::path::Path, turn_on: Option<bool>, approve: Option<&(String, bool)>) -> std::io::Result<bool> {
    let owner = match approve {
        Some((id, _)) => accounts::Accounts::read(dir).map_err(std::io::Error::other)?.of_device(id).cloned(),
        None => None,
    };
    {
        // Start from the file, so a change made elsewhere isn't lost, and never
        // write over a file that couldn't be read: that would lose the
        // approved list.
        let _lock = accounts::lock(dir)?;
        let mut access = Access::read(dir).map_err(std::io::Error::other)?;
        if let Some(on) = turn_on {
            access.on = on;
        }
        if let (None, Some((id, yes))) = (&owner, approve) {
            access.set_approved(id, *yes)?;
        }
        access.save(dir)?;
    }
    match (&owner, approve) {
        (Some(who), Some((_, true))) => accounts::approve(dir, who)?,
        (Some(who), Some((_, false))) => accounts::unapprove(dir, who)?,
        _ => {}
    }
    Ok(owner.is_some())
}

/// Name a PC, or whoever is signed in on it.
fn set_name(dir: &std::path::Path, id: &str, name: &str) -> std::io::Result<()> {
    let all = accounts::Accounts::read(dir).map_err(std::io::Error::other)?;
    match all.of_device(id) {
        Some(who) => accounts::rename(dir, who, name),
        None => {
            let _lock = accounts::lock(dir)?;
            usage::set_label(dir, id, name)
        }
    }
}

/// What tells one visitor from another: the id, else where they came from.
pub fn card_key(f: &Friend) -> String {
    f.id.clone().unwrap_or_else(|| f.places.first().map(|p| p.ip.clone()).unwrap_or_default())
}

/// Save one block or unblock, starting from the file, so a change made
/// elsewhere isn't lost, and never writing over a file that couldn't be read.
fn set_blocked(dir: &std::path::Path, who: &Who, yes: bool) -> std::io::Result<()> {
    let _lock = accounts::lock(dir)?;
    let mut list = Blocked::read(dir).map_err(std::io::Error::other)?;
    list.set(who, yes)?;
    list.save(dir)
}

fn blocked_status(who: &Who, yes: bool) -> &'static str {
    match (who, yes) {
        (Who::Id(_), true) => "Blocked. The site refuses that PC from now on.",
        (Who::Ip(_), true) => "Blocked. The site refuses that address from now on.",
        (_, false) => "Unblocked.",
    }
}

/// Everyone else seen at `ip`: a block on it shuts them out too.
fn others_at(friends: &[Friend], ip: &str, except: &Friend) -> Vec<String> {
    let key = address_key(ip);
    friends
        .iter()
        .filter(|f| card_key(f) != card_key(except) && key.is_some())
        .filter(|f| f.places.iter().any(|p| address_key(&p.ip) == key))
        .map(Friend::label)
        .collect()
}

/// What blocking `who` means, for the question on `f`'s card.
pub fn block_question(who: &Who, f: &Friend, friends: &[Friend]) -> (String, String) {
    match who {
        Who::Id(_) => (
            format!("Block {}?", f.label()),
            "The site refuses this PC everything: packs, updates, reports and help. If they delete Banada's data \
             and install it again they get a new ID; block their address too to stop that."
                .to_owned(),
        ),
        Who::Ip(ip) => {
            let ip = address_key(ip).unwrap_or_else(|| ip.clone());
            let others = others_at(friends, &ip, f);
            let mut text = "The site refuses everyone on this internet connection, approved or not.".to_owned();
            if !others.is_empty() {
                text.push_str(&format!(" That also shuts out: {}.", others.join(", ")));
            }
            text.push_str(
                " Make sure it isn't your own home address: that would stop your own Banada and turn the tunnel light red.",
            );
            (format!("Block {ip}?"), text)
        }
    }
}

/// "3 h ago for 40 min · 0.7.0 · 4 checks · 12.0 MB".
pub fn visit_line(v: &usage::Visit, now: u64) -> String {
    let mut parts = vec![usage::format_ago(v.start, now)];
    let minutes = v.end.saturating_sub(v.start) / 60;
    if minutes > 0 {
        parts[0].push_str(&format!(" for {minutes} min"));
    }
    if let Some(version) = &v.version {
        parts.push(version.clone());
    }
    if v.checks > 0 {
        parts.push(banada_ui::plural(v.checks as usize, "check"));
    }
    if v.bytes > 0 {
        parts.push(usage::human_bytes(v.bytes));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_admin::usage::Place;

    fn holder() -> banada_admin::accounts::Heard {
        let role = banada_admin::accounts::ChosenRole { id: "900".into(), name: "the boys".into() };
        banada_admin::accounts::Heard { member: true, role: Some(role), has_role: Some(true) }
    }

    fn friend(id: Option<&str>, name: Option<&str>, ip: &str) -> Friend {
        Friend {
            id: id.map(|c| c.repeat(32)),
            name: name.map(str::to_owned),
            places: vec![Place { ip: ip.into(), ..Place::default() }],
            ..Friend::default()
        }
    }

    #[test]
    fn blocking_an_address_names_who_else_is_there() {
        let friends = [
            friend(Some("a"), None, "203.0.113.7"),
            friend(Some("b"), Some("Alex"), "203.0.113.7"),
            friend(None, None, "203.0.113.7"),
            friend(Some("c"), Some("Sam"), "198.51.100.2"),
        ];
        let (title, text) = block_question(&Who::Ip("203.0.113.7".into()), &friends[0], &friends);
        assert_eq!(title, "Block 203.0.113.7?");
        assert!(text.contains("shuts out: Alex, someone unknown"), "{text}");
        assert!(!text.contains("Sam"));
        let (_, text) = block_question(&Who::Ip("198.51.100.2".into()), &friends[3], &friends);
        assert!(!text.contains("shuts out"), "{text}");
    }

    #[test]
    fn a_short_code_finds_the_one_pc_it_belongs_to() {
        let (a, b) = ("a".repeat(32), "b".repeat(32));
        let known = [a.clone(), b.clone(), a.clone()];
        assert_eq!(resolve_pc(&public_code(&b).to_uppercase(), &known), Ok(b.clone()));
        assert_eq!(resolve_pc(&public_code(&a).replace('-', ""), &known), Ok(a));
        assert_eq!(resolve_pc(&format!(" {b} "), &[]), Ok(b), "an older app's whole id");
        assert!(resolve_pc("0000-0000-0000", &known).unwrap_err().starts_with("No PC"));
        assert!(resolve_pc("hello", &known).is_err());
    }

    #[test]
    fn removing_a_signed_in_pcs_approval_removes_the_accounts() {
        let dir = std::env::temp_dir().join(format!("banada-usage-page-remove-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (desk, laptop) = ("a".repeat(32), "b".repeat(32));
        let sam = accounts::Profile { id: "1000001".into(), username: "sam".into(), ..Default::default() };
        for pc in [&desk, &laptop] {
            accounts::sign_in(&dir, pc, &sam, Some(&holder()), None, usage::now_secs()).unwrap();
        }
        assert!(apply_access(&dir, None, Some(&(desk.clone(), false))).unwrap());
        assert!(accounts::Accounts::read(&dir).unwrap().accounts["1000001"].denied);
        assert!(Access::read(&dir).unwrap().ids.is_empty());
        assert!(apply_access(&dir, None, Some(&(laptop, true))).unwrap());
        assert_eq!(Access::read(&dir).unwrap().ids.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_block_is_saved_and_a_damaged_list_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("banada-usage-page-block-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let who = Who::Id("a".repeat(32));
        set_blocked(&dir, &who, true).unwrap();
        assert!(Blocked::read(&dir).unwrap().has(&who));
        set_blocked(&dir, &who, false).unwrap();
        assert!(Blocked::read(&dir).unwrap().is_empty());
        std::fs::write(dir.join("blocked.json"), b"{ not json").unwrap();
        assert!(set_blocked(&dir, &who, true).is_err());
        assert_eq!(std::fs::read(dir.join("blocked.json")).unwrap(), b"{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
