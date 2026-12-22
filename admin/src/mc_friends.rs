//! Friends on the owner's Minecraft whitelist. Banada only says who should be
//! on it, in a file in the server folder (`mccp_core::mcfriends`); whichever
//! app runs the server does the rest. Their buddies are listed next to it
//! (`mc_buddies`), under the same switch.
//!
//! Who: every account that `may_play` and has a Minecraft name. The owner's
//! switch and server folder are `<workspace>\minecraft-friends.json`.

use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};

use banada_core::account::{public_key, Me, MinecraftMe};
use mccp_core::{
    mcfriends::{Friend, Wanted, WANTED},
    mchelper,
    mcplayers::valid_name,
    mcprocess::write_replacing,
};
use serde::{Deserialize, Serialize};

use crate::{
    accounts::{self, Accounts, NotLinked},
    mc_buddies,
    mojang::{self, LookupError},
    usage,
};

const FILE: &str = "minecraft-friends.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct McSettings {
    #[serde(default)]
    pub on: bool,
    /// The Minecraft server's folder.
    #[serde(default)]
    pub server: Option<PathBuf>,
}

impl McSettings {
    pub fn load(workspace: &Path) -> McSettings {
        fs::read(workspace.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, workspace: &Path) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        write_replacing(&workspace.join(FILE), &bytes).map_err(std::io::Error::other)
    }
}

fn wanted(all: &Accounts) -> Vec<Friend> {
    all.accounts
        .iter()
        .filter(|(_, a)| a.may_play())
        .filter_map(|(id, a)| {
            let link = a.minecraft.as_ref()?;
            Some(Friend { key: public_key(id), who: a.name().to_owned(), uuid: link.uuid.clone()?, name: link.name.clone()? })
        })
        .collect()
}

/// Held while the switch or the list changes, so an export going on can't
/// write the file again after it was taken away. Its own lock, not the
/// accounts': a slow drive mustn't hold up sign-ins.
fn lock(workspace: &Path) -> std::io::Result<File> {
    let file = File::options().create(true).truncate(false).write(true).open(workspace.join("minecraft-friends.lock"))?;
    file.lock()?;
    Ok(file)
}

/// The owner flips the switch or picks another folder. The setting is saved
/// first, then the folder that is left behind stops being asked for anything.
pub fn change_settings(workspace: &Path, settings: &McSettings) -> std::io::Result<()> {
    let _lock = lock(workspace)?;
    let before = McSettings::load(workspace).server;
    settings.save(workspace)?;
    match before.filter(|old| !settings.on || Some(old) != settings.server.as_ref()) {
        Some(old) => withdraw(&old),
        None => Ok(()),
    }
}

/// Put a restart asked for from Discord into the server folder, unless it is
/// there already or was answered. `None`: the switch is off, there is no
/// server folder, or it can't be written. `Some`: the folder to look for the
/// answer in.
pub(crate) fn ask_restart(workspace: &Path, id: &str, at: u64) -> Option<PathBuf> {
    // Under the lock, so a switch going off can't be followed by a new file.
    let _lock = lock(workspace).ok()?;
    let settings = McSettings::load(workspace);
    let server = settings.server.filter(|s| settings.on && s.join("server.properties").is_file())?;
    let there = mchelper::read_ask(&server).is_some_and(|a| a.id == id) || mchelper::read_answer(&server).is_some_and(|a| a.id == id);
    if !there {
        mchelper::write_ask(&server, id, at).ok()?;
    }
    Some(server)
}

/// Bring the files in the server folder up to date. Nothing happens while the
/// switch is off (`withdraw` takes the file away), before anyone has signed
/// in, or when the accounts can't be read: a list is never emptied by trouble.
pub fn export(workspace: &Path) -> Result<(), String> {
    let settings = McSettings::load(workspace);
    if !settings.on && settings.server.is_none() {
        return Ok(());
    }
    let _lock = lock(workspace).map_err(|e| e.to_string())?;
    // Read again, now that nobody can change it under us.
    let settings = McSettings::load(workspace);
    let Some(server) = settings.server else { return Ok(()) };
    // A file that couldn't be deleted when the switch went off goes now.
    if !settings.on {
        return withdraw(&server).map_err(|e| e.to_string());
    }
    if !server.join("server.properties").is_file() {
        return Err(format!("{} doesn't look like a Minecraft server folder.", server.display()));
    }
    let dir = usage::dir_for_site(&workspace.join("site"));
    if !dir.join("accounts.json").is_file() {
        return Ok(());
    }
    let accounts = Accounts::read(&dir)?;
    let friends = wanted(&accounts);
    let bytes = serde_json::to_vec_pretty(&Wanted::new(friends)).map_err(|e| e.to_string())?;
    let file = server.join(WANTED);
    if fs::read(&file).ok().as_deref() != Some(&bytes[..]) {
        write_replacing(&file, &bytes).map_err(|e| e.to_string())?;
    }
    mc_buddies::export(&dir, &accounts, &server)
}

/// The owner types someone's Minecraft name in Banada Admin. Asks Mojang, so
/// call it off the UI thread. `Ok`: the name as Mojang spells it. `Err`: words
/// for the owner.
pub fn link_by_owner(workspace: &Path, mojang_api: &str, id: &str, name: &str) -> Result<String, String> {
    let name = name.trim();
    if !valid_name(name) {
        return Err("That isn't a Minecraft name. They are up to 16 letters, numbers or _.".to_owned());
    }
    let player = mojang::player(mojang_api, name).map_err(|e| match e {
        LookupError::Nobody => format!("No Minecraft account is called {name}. Check the spelling."),
        LookupError::Trouble => "Mojang didn't answer. Try again in a minute.".to_owned(),
    })?;
    let dir = usage::dir_for_site(&workspace.join("site"));
    match accounts::set_minecraft_by_owner(&dir, id, &player.uuid, &player.name).map_err(|e| e.to_string())? {
        Ok(_) => {}
        Err(NotLinked::Taken) => {
            let all = Accounts::read(&dir)?;
            let theirs = all.accounts.values().find(|a| a.minecraft.as_ref().and_then(|m| m.uuid.as_deref()) == Some(player.uuid.as_str()));
            let who = theirs.map_or("somebody else", |a| a.name());
            return Err(format!("{} is already linked to {who}. Clear it there first.", player.name));
        }
        // The owner has no limit.
        Err(NotLinked::TooOften) => return Err("Changed too often.".to_owned()),
    }
    // A list that can't be written is said on the People card, which tries again.
    let _ = export(workspace);
    Ok(player.name)
}

/// Stop asking for anything in a server folder. Whoever is on its whitelist
/// stays on it.
fn withdraw(server: &Path) -> std::io::Result<()> {
    let gone = [WANTED, mc_buddies::FILE, mchelper::ASK, mchelper::ANSWER].map(|file| match fs::remove_file(server.join(file)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    });
    gone.into_iter().collect()
}

/// What the player's own app is told. Nothing while the switch is off.
pub fn fill(workspace: &Path, all: &Accounts, id: &str, me: &mut Me) {
    let settings = McSettings::load(workspace);
    me.minecraft = all.accounts.get(id).filter(|_| settings.on && settings.server.is_some()).map(|a| MinecraftMe {
        name: a.minecraft.as_ref().and_then(|m| m.name.clone()),
        may_join: a.may_play(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{ApprovedBy, Profile};

    #[test]
    fn only_the_owners_or_the_roles_approval_gets_on() {
        let workspace = std::env::temp_dir().join(format!("banada-mc-friends-{}", std::process::id()));
        let _ = fs::remove_dir_all(&workspace);
        let server = workspace.join("mc");
        fs::create_dir_all(&server).unwrap();
        fs::write(server.join("server.properties"), "").unwrap();
        let dir = usage::dir_for_site(&workspace.join("site"));
        let listed = || mccp_core::mcfriends::wanted(&server).unwrap().map(|f| f.into_iter().map(|f| f.name).collect::<Vec<_>>());
        McSettings { on: true, server: Some(server.clone()) }.save(&workspace).unwrap();
        // Nobody has signed in: nothing is written.
        export(&workspace).unwrap();
        assert_eq!(listed(), None);

        for (n, id) in ["1000001", "1000002"].into_iter().enumerate() {
            let profile = Profile { id: id.into(), username: format!("friend{n}"), ..Default::default() };
            accounts::sign_in(&dir, &n.to_string().repeat(32), &profile, None, None, 1).unwrap();
        }
        let (uuid, other) = ("1".repeat(32), "2".repeat(32));
        assert_eq!(accounts::set_minecraft(&dir, "1000001", &uuid, "Steve", 10).unwrap(), Ok(true));
        export(&workspace).unwrap();
        assert_eq!(listed(), Some(vec![]), "not approved yet");
        accounts::approve(&dir, "1000001").unwrap();
        export(&workspace).unwrap();
        assert_eq!(listed(), Some(vec!["Steve".into()]));
        // An approval from the earlier rule isn't one for the server.
        accounts::change(&dir, |all| {
            all.accounts.get_mut("1000001").unwrap().approved_by = Some(ApprovedBy::Membership);
            Ok(())
        })
        .unwrap();
        export(&workspace).unwrap();
        assert_eq!(listed(), Some(vec![]));
        accounts::approve(&dir, "1000001").unwrap();

        // One Minecraft account per friend, also against a blocked one.
        accounts::set_blocked(&dir, "1000001", true).unwrap();
        assert_eq!(accounts::set_minecraft(&dir, "1000002", &uuid, "Steve", 11).unwrap(), Err(NotLinked::Taken));
        export(&workspace).unwrap();
        assert_eq!(listed(), Some(vec![]), "blocked");
        // Three changes a week; unlinking doesn't reset the count.
        for (at, uuid) in [(20, "3".repeat(32)), (21, "4".repeat(32)), (22, "5".repeat(32))] {
            assert_eq!(accounts::set_minecraft(&dir, "1000002", &uuid, "Alex", at).unwrap(), Ok(true));
            accounts::clear_minecraft(&dir, "1000002").unwrap();
        }
        assert_eq!(accounts::set_minecraft(&dir, "1000002", &other, "Alex", 23).unwrap(), Err(NotLinked::TooOften));
        assert_eq!(accounts::set_minecraft(&dir, "1000002", &other, "Alex", 23 + accounts::NAME_WINDOW).unwrap(), Ok(true));

        // Damaged accounts never empty the list.
        let before = fs::read(server.join(WANTED)).unwrap();
        fs::write(dir.join("accounts.json"), "{").unwrap();
        assert!(export(&workspace).is_err());
        assert_eq!(fs::read(server.join(WANTED)).unwrap(), before);
        let off = McSettings { on: false, server: Some(server.clone()) };
        change_settings(&workspace, &off).unwrap();
        change_settings(&workspace, &off).unwrap();
        assert_eq!(listed(), None);
        let _ = fs::remove_dir_all(&workspace);
    }

    /// A made-up Mojang that knows Steve, on this PC.
    fn fake_mojang(uuid: &str) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let found = format!(r#"{{"id":"{uuid}","name":"Steve"}}"#);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut ask = [0; 2048];
                let n = stream.read(&mut ask).unwrap_or(0);
                let known = String::from_utf8_lossy(&ask[..n]).to_ascii_lowercase().contains("/minecraft/steve ");
                let (status, body) = if known { ("200 OK", found.as_str()) } else { ("404 Not Found", "") };
                let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        address
    }

    #[test]
    fn the_owner_links_a_name_without_the_friends_limit() {
        let workspace = std::env::temp_dir().join(format!("banada-mc-owner-{}", std::process::id()));
        let _ = fs::remove_dir_all(&workspace);
        let dir = usage::dir_for_site(&workspace.join("site"));
        for (n, id) in ["1000001", "1000002"].into_iter().enumerate() {
            let profile = Profile { id: id.into(), username: format!("friend{n}"), ..Default::default() };
            accounts::sign_in(&dir, &n.to_string().repeat(32), &profile, None, None, 1).unwrap();
        }
        // Their three changes are used up.
        for at in [20, 21, 22] {
            accounts::set_minecraft(&dir, "1000001", &at.to_string().repeat(16), "Alex", at).unwrap().unwrap();
        }
        let uuid = "a".repeat(32);
        let mojang = fake_mojang(&uuid);
        assert_eq!(link_by_owner(&workspace, &mojang, "1000001", " steve "), Ok("Steve".into()));
        let link = Accounts::read(&dir).unwrap().accounts["1000001"].minecraft.clone().unwrap();
        assert_eq!((link.uuid.as_deref(), link.changes.len()), (Some(uuid.as_str()), 3), "not counted against them");

        let why = |id: &str, name: &str| link_by_owner(&workspace, &mojang, id, name).unwrap_err();
        assert!(why("1000002", "Steve").contains("already linked to friend0"));
        assert!(why("1000002", "Nobody_here").contains("No Minecraft account"));
        assert!(why("1000002", "not a name").contains("isn't a Minecraft name"));
        assert!(why("9999999", "Steve").contains("already linked"));
        assert!(link_by_owner(&workspace, "http://127.0.0.1:1", "1000002", "Steve").unwrap_err().contains("didn't answer"));
        let _ = fs::remove_dir_all(&workspace);
    }
}
