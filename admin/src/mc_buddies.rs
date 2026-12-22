//! Friends' buddies for the Minecraft server: which one stands beside whom.
//! Banada only writes `banada-buddies.json` into the server folder; a mod
//! there (not part of Banada) draws them. Decoration only, and nothing about a
//! friend goes in but their Minecraft account and how the buddy looks.
//!
//! Who: every approved, unblocked account with a Minecraft name whose buddy is
//! in the friends' lineup. So turning usage off takes it away here too, and
//! "Appear Offline" leaves it, as in the lineup.
//!
//! The switch and the server folder are the whitelist's (`mc_friends`), which
//! calls in here.

use std::{collections::BTreeMap, fs, path::Path};

use banada_core::buddy::{Card, Glow, Species, Stage};
use mccp_core::{mcfriends::dashed_uuid, mcprocess::write_replacing};
use serde::Serialize;

use crate::{accounts::Accounts, buddies};

/// The file in the server folder.
pub const FILE: &str = "banada-buddies.json";

/// The hats there are, by their words (`banada_ui::buddy::Hat`).
const HATS: [&str; 6] = ["toque", "scarf", "goggles", "lantern", "chef_hat", "explorer_cap"];

#[derive(Serialize)]
struct List {
    version: u32,
    /// By Minecraft UUID, dashed.
    friends: BTreeMap<String, Look>,
}

#[derive(Serialize)]
struct Look {
    species: Species,
    glow: Glow,
    accent: Glow,
    hat: Option<String>,
    stage: Stage,
}

impl Look {
    fn of(card: &Card, stage: Stage) -> Look {
        // As the app draws it: no hat on a hatchling, and none it doesn't know.
        let hat = card.hat.clone().filter(|h| card.stage() > Stage::Hatchling && HATS.contains(&h.as_str()));
        Look { species: card.buddy.species, glow: card.buddy.glow, accent: card.buddy.accent, hat, stage }
    }
}

/// Bring the file up to date; it is only written when something changed.
/// Before any buddy was kept, and when the lineup can't be read, the file
/// stays as it is.
pub(crate) fn export(site_data: &Path, accounts: &Accounts, server: &Path) -> Result<(), String> {
    let Some(looks) = buddies::looks(site_data)? else { return Ok(()) };
    let friends = accounts
        .accounts
        .iter()
        .filter(|(_, a)| a.approved && !a.blocked)
        .filter_map(|(id, a)| {
            let uuid = dashed_uuid(a.minecraft.as_ref()?.uuid.as_deref()?)?;
            let (card, stage) = looks.get(id)?;
            Some((uuid, Look::of(card, *stage)))
        })
        .collect();
    let bytes = serde_json::to_vec_pretty(&List { version: 1, friends }).map_err(|e| e.to_string())?;
    let file = server.join(FILE);
    if fs::read(&file).ok().as_deref() != Some(&bytes[..]) {
        write_replacing(&file, &bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        access::Access,
        accounts::{self, People, Profile},
        buddies::Lineup,
        mc_friends::{change_settings, export, McSettings},
        usage,
    };
    use serde_json::{json, Value};

    #[test]
    fn a_buddy_is_listed_only_while_its_friend_may_be_seen() {
        let workspace = std::env::temp_dir().join(format!("banada-mc-buddies-{}", std::process::id()));
        let _ = fs::remove_dir_all(&workspace);
        let server = workspace.join("mc");
        fs::create_dir_all(&server).unwrap();
        fs::write(server.join("server.properties"), "").unwrap();
        let dir = usage::dir_for_site(&workspace.join("site"));
        let file = server.join(FILE);
        let listed = || fs::read(&file).ok().map(|b| serde_json::from_slice::<Value>(&b).unwrap());
        McSettings { on: true, server: Some(server.clone()) }.save(&workspace).unwrap();

        let (id, pc, now) = ("1000001", "a".repeat(32), 1_815_000_000);
        let profile = Profile { id: id.into(), username: "friend".into(), ..Default::default() };
        accounts::sign_in(&dir, &pc, &profile, None, None, 1).unwrap();
        accounts::approve(&dir, id).unwrap();
        accounts::set_minecraft(&dir, id, "0123456789abcdef0123456789abcdef", "Steve", 10).unwrap().unwrap();
        export(&workspace).unwrap();
        assert_eq!(listed(), None, "no buddy has been kept yet");

        let lineup = Lineup::open(&dir);
        let post = |usage: bool, days: u32, offline: bool| {
            let card = json!({ "name": "Pixel", "species": "bear", "glow": "cyan", "accent": "amber",
                "temper": "nosy", "days": days, "hat": "scarf" });
            let body = json!({ "card": card, "appear_offline": offline }).to_string();
            let people = People::load(&dir, Access::default());
            lineup.post(id, &pc, usage, body.as_bytes(), &people, now).unwrap();
            export(&workspace).unwrap();
        };
        let one = |hat: Value, stage: &str| {
            Some(json!({ "version": 1, "friends": { "01234567-89ab-cdef-0123-456789abcdef":
                { "species": "bear", "glow": "cyan", "accent": "amber", "hat": hat, "stage": stage } } }))
        };
        let nobody = Some(json!({ "version": 1, "friends": {} }));

        post(true, 1, false);
        assert_eq!(listed(), one(Value::Null, "hatchling"), "a hatchling wears no hat");
        post(true, 100, true);
        let grown = listed();
        assert_eq!(grown, one(json!("scarf"), "grown"), "appearing offline changes nothing");

        // Damaged lineup: the list stays.
        let kept = fs::read(dir.join("buddies.json")).unwrap();
        fs::write(dir.join("buddies.json"), "{").unwrap();
        assert!(export(&workspace).is_err());
        assert_eq!(listed(), grown);
        fs::write(dir.join("buddies.json"), kept).unwrap();

        accounts::set_blocked(&dir, id, true).unwrap();
        export(&workspace).unwrap();
        assert_eq!(listed(), nobody);
        accounts::set_blocked(&dir, id, false).unwrap();
        accounts::approve(&dir, id).unwrap();
        export(&workspace).unwrap();
        assert_eq!(listed(), grown);

        accounts::clear_minecraft(&dir, id).unwrap();
        export(&workspace).unwrap();
        assert_eq!(listed(), nobody);
        accounts::set_minecraft(&dir, id, "0123456789abcdef0123456789abcdef", "Steve", 11).unwrap().unwrap();

        post(false, 100, false);
        assert_eq!(listed(), nobody, "usage off");
        post(true, 100, false);
        assert_eq!(listed(), grown);

        change_settings(&workspace, &McSettings { on: false, server: Some(server.clone()) }).unwrap();
        assert_eq!(listed(), None);
        // Left behind by a delete that failed: the next pass takes it.
        fs::write(&file, "{}").unwrap();
        export(&workspace).unwrap();
        assert_eq!(listed(), None);
        let _ = fs::remove_dir_all(&workspace);
    }
}
