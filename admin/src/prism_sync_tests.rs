//! Tests for the three-way link: a made-up Prism instance, server and
//! workspace in a temporary folder.

use super::*;
use crate::{
    mcserver::{Eula, Loader},
    minecraft::tests::make_zip,
    publish, PublishOptions,
};

struct World {
    root: PathBuf,
    ws: Workspace,
    cache: HashCache,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

const PACK: &str = "pack";

fn write(path: &Path, body: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn jar(path: &Path, id: &str, version: &str, env: &str, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let meta = format!(r#"{{"id":"{id}","name":"{id}","version":"{version}","environment":"{env}"}}"#);
    make_zip(path, &[("fabric.mod.json", meta.as_bytes()), ("body", body.as_bytes())]);
}

impl World {
    /// Prism and the server both have `shared`; `hud` is client-only and in
    /// both; `menu` is only in Prism; `perms` is only on the server;
    /// `secret` is in Prism and on `.packignore`.
    fn new(name: &str) -> World {
        let root = std::env::temp_dir().join(format!("banada-prismsync-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let w = World { ws: Workspace::new(root.join("ws")), root, cache: HashCache::new() };
        w.ws.init().unwrap();
        let i = w.instance();
        write(
            &i.join("mmc-pack.json"),
            r#"{"components":[{"uid":"net.minecraft","version":"26.4"},{"uid":"net.fabricmc.fabric-loader","version":"0.20.1"}]}"#,
        );
        write(&i.join("instance.cfg"), "[General]\nname=Mine\nJavaPath=C:/me/java.exe\nMaxMemAlloc=12288\n\n[UI]\ncolumns=1\n");
        // Windows line endings, as a text editor leaves them.
        write(&i.join(".packignore"), "minecraft/options.txt\r\nminecraft/config/private\r\nminecraft/mods/secret.jar\r\n");
        for (file, body) in [
            ("options.txt", "keys"),
            ("config/a.toml", "a = 1\n"),
            ("config/private/notes.md", "mine"),
            ("saves/World/level.dat", "world"),
            ("assets/skins/ab/abcd", "face"),
            (".fabric/processedMods/x.jar", "cache"),
            ("mods-backup/old/shared-0.jar", "old"),
            ("Distant_Horizons_server_data/x/data.sqlite", "lod"),
        ] {
            write(&w.game().join(file), body);
        }
        jar(&w.game().join("mods/shared-1.jar"), "shared", "1", "*", "one");
        jar(&w.game().join("mods/hud-1.jar"), "hud", "1", "client", "one");
        jar(&w.game().join("mods/menu-1.jar"), "menu", "1", "*", "one");
        jar(&w.game().join("mods/secret.jar"), "secret", "1", "*", "one");
        write(&w.game().join("mods/.index/menu.pw.toml"), "name = 'menu'\nfilename = 'menu-1.jar'\n");
        for file in ["shared-1.jar", "hud-1.jar"] {
            fs::create_dir_all(w.server().join("mods")).unwrap();
            fs::copy(w.game().join("mods").join(file), w.server().join("mods").join(file)).unwrap();
        }
        jar(&w.server().join("mods/perms-1.jar"), "perms", "1", "*", "one");
        create_pack(&w.ws, PACK, "Friends' pack").unwrap();
        w
    }

    fn instance(&self) -> PathBuf {
        self.root.join("prism/instances/Mine")
    }
    fn game(&self) -> PathBuf {
        self.instance().join("minecraft")
    }
    fn server(&self) -> PathBuf {
        self.root.join("server")
    }
    fn in_pack(&self, rel: &str) -> PathBuf {
        pack_dir(&self.ws, PACK).join(INSTANCE_LOCATION).join(rel)
    }

    fn info(&self) -> ServerInfo {
        ServerInfo {
            folder: self.server(),
            loader: Loader::Fabric,
            loader_version: Some("0.20.1".into()),
            minecraft_version: Some("26.4".into()),
            launch: None,
            jars: Vec::new(),
            scripts: Vec::new(),
            eula: Eula::Accepted,
            properties: None,
            has_mods_folder: true,
            notes: Vec::new(),
        }
    }

    fn link(&self) -> Link {
        link(&self.ws, PACK, &self.instance(), Some(&self.server()), &self.cache).unwrap()
    }
    fn look(&self) -> Look {
        look(&self.ws, PACK, Some(&self.info()), &self.cache).unwrap()
    }
    fn publish(&self) {
        publish(
            &PublishOptions {
                notes: None,
                mock: self.ws.mock(),
                site: self.ws.site(),
                base_url: "http://localhost".into(),
                bump: crate::Bump::Patch,
                only: None,
            },
            &|_| {},
        )
        .unwrap();
    }
    /// The whole thing, as the admin tool does it when all goes well.
    fn sync(&self, stamp: &str) {
        let look = self.look();
        let staged = stage(&self.ws, PACK, &look, &|_, _| {}).unwrap();
        swap_server_mods(&look, &staged, stamp).unwrap();
        server_done(&self.ws, PACK, &look).unwrap();
        commit_pack(&self.ws, &look, &staged, &look.details.offered().unwrap()).unwrap();
        self.publish();
    }
    fn linked_and_synced(name: &str) -> World {
        let w = World::new(name);
        w.link();
        w.sync("t0");
        assert!(w.look().in_step(), "{}", w.look().summary());
        w
    }
    fn server_mods(&self) -> Vec<String> {
        let mut v: Vec<String> = mcserver::list_mods(&self.server()).unwrap().into_iter().map(|m| m.file).collect();
        v.sort();
        v
    }
}

fn change<'a>(look: &'a Look, name: &str) -> &'a ModChange {
    look.mods.iter().find(|m| m.name == name).unwrap_or_else(|| panic!("{name} isn't in {:?}", look.mods))
}

#[test]
fn linking_records_what_is_there_and_copies_nothing() {
    let w = World::new("link");
    let l = w.link();
    assert_eq!(l.mods["id:shared"], Dest::Both);
    assert_eq!(l.mods["id:hud"], Dest::Friends, "a mod for players' games only never goes to the server");
    assert!(!l.synced.contains_key("id:hud"), "the server's copy is its own");
    assert_eq!(l.mods["id:menu"], Dest::Friends);
    assert_eq!(l.mods["id:secret"], Dest::Nowhere);
    assert!(!l.mods.contains_key("id:perms"));
    let look = w.look();
    assert!(!look.for_server(), "the server needs nothing right after linking");
    assert!(!w.in_pack("instance.cfg").exists());
}

#[test]
fn ships_only_what_should_ship() {
    let w = World::linked_and_synced("ships");
    for rel in ["mmc-pack.json", "instance.cfg", "minecraft/config/a.toml", "minecraft/mods/shared-1.jar", "minecraft/mods/menu-1.jar", "minecraft/mods/.index/menu.pw.toml"] {
        assert!(w.in_pack(rel).is_file(), "{rel} should ship");
    }
    for rel in [
        ".packignore",
        "minecraft/options.txt",
        "minecraft/config/private/notes.md",
        "minecraft/saves",
        "minecraft/assets",
        "minecraft/.fabric",
        "minecraft/mods-backup",
        "minecraft/Distant_Horizons_server_data",
        "minecraft/mods/secret.jar",
    ] {
        assert!(!w.in_pack(rel).exists(), "{rel} must not ship");
    }
    let cfg = fs::read_to_string(w.in_pack("instance.cfg")).unwrap();
    assert!(cfg.contains("name=Friends' pack"), "{cfg}");
    for secret in ["JavaPath", "MaxMemAlloc", "[UI]"] {
        assert!(!cfg.contains(secret), "{secret} is still in {cfg}");
    }
    assert_eq!(w.server_mods(), ["hud-1.jar", "perms-1.jar", "shared-1.jar"]);
    // Prism remembering a column width isn't a change.
    let text = fs::read_to_string(w.instance().join("instance.cfg")).unwrap();
    write(&w.instance().join("instance.cfg"), text.replace("columns=1", "columns=222"));
    assert!(w.look().in_step());
}

#[test]
fn an_update_reaches_friends_and_the_server() {
    let w = World::linked_and_synced("update");
    fs::remove_file(w.game().join("mods/shared-1.jar")).unwrap();
    jar(&w.game().join("mods/shared-2.jar"), "shared", "2", "*", "two");
    let look = w.look();
    let m = change(&look, "shared");
    assert_eq!((m.change, m.friends, m.server), (Change::Updated, true, true));
    assert_eq!((m.old.as_deref(), m.new.as_deref()), (Some("1"), Some("2")));
    assert_eq!(look.mods.len(), 1);
    assert_eq!(look.summary(), "Prism is 1 mod ahead of friends and the server.");
    w.sync("t1");
    assert_eq!(w.server_mods(), ["hud-1.jar", "perms-1.jar", "shared-2.jar"]);
    assert!(w.server().join("mods/.removed/t1/shared-1.jar").is_file());
    assert!(w.in_pack("minecraft/mods/shared-2.jar").is_file());
    assert!(!w.in_pack("minecraft/mods/shared-1.jar").exists());
    assert!(w.look().in_step());
}

#[test]
fn a_rebuilt_jar_with_the_same_version_counts() {
    let w = World::linked_and_synced("rebuilt");
    jar(&w.game().join("mods/shared-1.jar"), "shared", "1", "*", "rebuilt, longer");
    let look = w.look();
    let m = change(&look, "shared");
    assert_eq!((m.change, m.friends, m.server), (Change::Updated, true, true));
    w.sync("t1");
    assert_eq!(fs::read(w.server().join("mods/shared-1.jar")).unwrap(), fs::read(w.game().join("mods/shared-1.jar")).unwrap());
}

#[test]
fn removals_leave_the_servers_own_mods() {
    let w = World::linked_and_synced("removal");
    fs::remove_file(w.game().join("mods/shared-1.jar")).unwrap();
    let look = w.look();
    assert_eq!(change(&look, "shared").change, Change::Removed);
    assert_eq!(look.leaves_server().count(), 1);
    w.sync("t1");
    assert_eq!(w.server_mods(), ["hud-1.jar", "perms-1.jar"]);
    assert!(w.look().in_step());
}

#[test]
fn new_mods_go_where_they_usually_belong() {
    let w = World::linked_and_synced("new");
    jar(&w.game().join("mods/content-1.jar"), "content", "1", "*", "x");
    jar(&w.game().join("mods/zoom-1.jar"), "zoom", "1", "client", "x");
    let look = w.look();
    assert_eq!(change(&look, "content").dest, Dest::Both);
    assert_eq!(change(&look, "zoom").dest, Dest::Friends);
    assert!(!change(&look, "zoom").server);
    // The owner decides otherwise, and it is remembered.
    set_dest(&w.ws, PACK, "id:content", Dest::Friends).unwrap();
    assert!(!w.look().for_server());
    set_dest(&w.ws, PACK, "id:content", Dest::Server).unwrap();
    let look = w.look();
    let m = change(&look, "content");
    assert_eq!((m.friends, m.server), (false, true));
    w.sync("t1");
    assert!(w.server().join("mods/content-1.jar").is_file());
    assert!(!w.in_pack("minecraft/mods/content-1.jar").exists());
    // Off the server's list: its copy stays, even when Prism's goes.
    set_dest(&w.ws, PACK, "id:content", Dest::Nowhere).unwrap();
    fs::remove_file(w.game().join("mods/content-1.jar")).unwrap();
    w.sync("t2");
    assert!(w.server().join("mods/content-1.jar").is_file());
}

#[test]
fn a_mod_changed_on_the_server_is_left_alone_until_asked() {
    let w = World::linked_and_synced("drift");
    fs::remove_file(w.server().join("mods/shared-1.jar")).unwrap();
    jar(&w.server().join("mods/shared-9.jar"), "shared", "9", "*", "nine");
    let look = w.look();
    assert!(look.in_step());
    assert_eq!(look.drift.len(), 1);
    assert_eq!(look.drift[0].server.as_deref(), Some("9"));
    use_prisms(&w.ws, PACK, "id:shared").unwrap();
    let look = w.look();
    assert!(look.drift.is_empty() && look.for_server() && !look.for_friends());
    w.sync("t1");
    assert!(w.server_mods().contains(&"shared-1.jar".to_owned()));
}

#[test]
fn turning_a_mod_off_in_prism_turns_it_off_everywhere() {
    let w = World::linked_and_synced("off");
    fs::rename(w.game().join("mods/shared-1.jar"), w.game().join("mods/shared-1.jar.disabled")).unwrap();
    assert_eq!(change(&w.look(), "shared").change, Change::TurnedOff);
    w.sync("t1");
    assert_eq!(w.server_mods(), ["hud-1.jar", "perms-1.jar", "shared-1.jar.disabled"]);
    assert!(w.look().in_step());
}

#[test]
fn a_failed_start_puts_everything_back() {
    let w = World::linked_and_synced("undo");
    fs::remove_file(w.game().join("mods/shared-1.jar")).unwrap();
    jar(&w.game().join("mods/shared-2.jar"), "shared", "2", "*", "two");
    jar(&w.game().join("mods/content-1.jar"), "content", "1", "*", "x");
    let look = w.look();
    let staged = stage(&w.ws, PACK, &look, &|_, _| {}).unwrap();
    let swapped = swap_server_mods(&look, &staged, "t1").unwrap();
    assert_eq!(w.server_mods(), ["content-1.jar", "hud-1.jar", "perms-1.jar", "shared-2.jar"]);
    swapped.undo().unwrap();
    assert!(!w.server().join("mods/.removed/t1").exists(), "no empty folder left behind");
    staged.discard();
    assert_eq!(w.server_mods(), ["hud-1.jar", "perms-1.jar", "shared-1.jar"]);
    assert!(w.in_pack("minecraft/mods/shared-1.jar").is_file(), "the pack wasn't touched");
    let look = w.look();
    assert!(look.for_server() && look.for_friends(), "still waiting to sync");
}

#[test]
fn a_swap_that_fails_midway_puts_everything_back() {
    let w = World::linked_and_synced("midway");
    fs::remove_file(w.game().join("mods/shared-1.jar")).unwrap();
    jar(&w.game().join("mods/shared-2.jar"), "shared", "2", "*", "two");
    let look = w.look();
    let staged = stage(&w.ws, PACK, &look, &|_, _| {}).unwrap();
    // Something else put a file of that name there meanwhile.
    write(&w.server().join("mods/shared-2.jar"), "not ours");
    assert!(swap_server_mods(&look, &staged, "t1").is_err());
    assert!(w.server().join("mods/shared-1.jar").is_file());
    assert_eq!(fs::read(w.server().join("mods/shared-2.jar")).unwrap(), b"not ours");
}

#[test]
fn a_file_that_changes_midway_stops_the_sync() {
    let w = World::linked_and_synced("race");
    write(&w.game().join("config/a.toml"), "a = 2\n");
    let look = w.look();
    assert_eq!(look.changed, ["minecraft/config/a.toml"]);
    write(&w.game().join("config/a.toml"), "a = 3\n");
    let e = stage(&w.ws, PACK, &look, &|_, _| {}).unwrap_err().to_string();
    assert!(e.contains("a.toml changed in Prism"), "{e}");
    assert!(!w.ws.root.join("import-staging").exists());
    assert_eq!(fs::read_to_string(w.in_pack("minecraft/config/a.toml")).unwrap(), "a = 1\n");
}

#[test]
fn a_failed_publish_still_shows_as_waiting() {
    let w = World::linked_and_synced("unpublished");
    write(&w.game().join("config/a.toml"), "a = 2\n");
    let look = w.look();
    let staged = stage(&w.ws, PACK, &look, &|_, _| {}).unwrap();
    commit_pack(&w.ws, &look, &staged, &look.details.offered().unwrap()).unwrap();
    assert!(w.look().for_friends());
    w.publish();
    assert!(w.look().in_step());
}

#[test]
fn files_added_to_packignore_stop_shipping_unless_kept() {
    let w = World::linked_and_synced("stops");
    write(&w.instance().join(".packignore"), "minecraft/options.txt\nminecraft/config\nminecraft/mods/secret.jar");
    let look = w.look();
    assert_eq!(look.stops, ["minecraft/config/a.toml"]);
    keep_shipping(&w.ws, PACK, &look.stops).unwrap();
    assert!(w.look().in_step());
    // A blocked mod only ships when he says so.
    set_dest(&w.ws, PACK, "id:secret", Dest::Friends).unwrap();
    assert!(change(&w.look(), "secret").friends);
}

#[test]
fn another_minecraft_version_leaves_the_server_alone() {
    let w = World::linked_and_synced("versions");
    jar(&w.game().join("mods/shared-1.jar"), "shared", "1", "*", "rebuilt, longer");
    let info = ServerInfo { minecraft_version: Some("26.3".into()), ..w.info() };
    let look = look(&w.ws, PACK, Some(&info), &w.cache).unwrap();
    assert!(look.server_blocked.as_deref().is_some_and(|t| t.contains("26.3")), "{:?}", look.server_blocked);
    assert!(look.for_friends() && !look.for_server());
    // Another server folder than the one it was linked with.
    let info = ServerInfo { folder: w.root.join("elsewhere"), ..w.info() };
    let look = super::look(&w.ws, PACK, Some(&info), &w.cache).unwrap();
    assert!(look.server_blocked.is_some() && !look.for_server());
}

#[test]
fn finds_instances_but_not_banadas_own() {
    let w = World::new("instances");
    let dir = w.root.join("prism/instances");
    for name in ["Banada-pack", "Other"] {
        fs::create_dir_all(dir.join(name)).unwrap();
        fs::copy(w.instance().join("mmc-pack.json"), dir.join(name).join("mmc-pack.json")).unwrap();
    }
    fs::create_dir_all(dir.join(".tmp")).unwrap();
    let names: Vec<String> = instances_in(&dir).into_iter().map(|i| i.name).collect();
    assert_eq!(names, ["Mine", "Other"]);
}

#[test]
fn a_copied_config_goes_into_prism_only() {
    let w = World::linked_and_synced("copy");
    write(&w.server().join("config/a.toml"), "a = 9\n");
    let copy = |rel: &str, replace| copy_config(&w.ws, PACK, &w.server(), rel, replace, "t1");
    assert_eq!(copy("config/a.toml", false).unwrap(), Copied::WouldReplace);
    assert_eq!(fs::read_to_string(w.game().join("config/a.toml")).unwrap(), "a = 1\n");
    assert_eq!(copy("config/a.toml", true).unwrap(), Copied::Copied);
    assert_eq!(copy("config/a.toml", false).unwrap(), Copied::Same);
    assert_eq!(fs::read_to_string(w.game().join("config/a.toml")).unwrap(), "a = 9\n");
    assert_eq!(fs::read_to_string(w.ws.root.join("prism-backups/t1/config/a.toml")).unwrap(), "a = 1\n");
    // The pack is as it was: it shows as a change, for the next update.
    assert_eq!(fs::read_to_string(w.in_pack("minecraft/config/a.toml")).unwrap(), "a = 1\n");
    assert_eq!(w.look().changed, ["minecraft/config/a.toml"]);
    // Something that never ships, and something of the world's.
    write(&w.server().join("config/private/notes.md"), "server's");
    assert!(copy("config/private/notes.md", true).is_err());
    assert_eq!(fs::read_to_string(w.game().join("config/private/notes.md")).unwrap(), "mine");
    write(&w.server().join("world/serverconfig/b.toml"), "b = 1\n");
    assert!(copy("world/serverconfig/b.toml", true).is_err());
    // A new file.
    write(&w.server().join("config/new.toml"), "n = 1\n");
    assert_eq!(copy("config/new.toml", false).unwrap(), Copied::Copied);
    assert!(w.game().join("config/new.toml").is_file());
    unlink(&w.ws, PACK).unwrap();
    assert!(copy("config/new.toml", false).is_err());
}

#[cfg(windows)]
#[test]
fn an_open_game_blocks_a_copy() {
    let w = World::linked_and_synced("open");
    write(&w.server().join("config/a.toml"), "a = 9\n");
    let open: Vec<File> = fs::read_dir(w.game().join("mods"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| File::open(e.path()).unwrap())
        .collect();
    assert!(w.look().game_open);
    assert!(copy_config(&w.ws, PACK, &w.server(), "config/a.toml", true, "t1").unwrap_err().to_string().contains("Minecraft is open"));
    drop(open);
    assert!(!w.look().game_open);
}

// -------------------------------------------------------- The server's pack ---

#[test]
fn the_servers_pack_is_the_one_linked_with_it() {
    let w = World::new("serverpack");
    assert_eq!(server_pack(&w.ws, &w.server()), None);
    assert!(link_takes_server(&w.ws, PACK, &w.server()));
    w.link();
    assert_eq!(server_pack(&w.ws, &w.server()).as_deref(), Some(PACK));
    assert_eq!(server_pack(&w.ws, &w.server().join("")).as_deref(), Some(PACK));
    assert_eq!(server_pack(&w.ws, &w.root.join("another")), None);
    let capitals = PathBuf::from(w.server().to_string_lossy().to_uppercase());
    assert_eq!(same_server(&capitals, &w.server()), cfg!(windows));
    // Its own again when linked once more; no other pack gets it.
    create_pack(&w.ws, "other", "Other").unwrap();
    assert!(link_takes_server(&w.ws, PACK, &w.server()));
    assert!(!link_takes_server(&w.ws, "other", &w.server()));
    link(&w.ws, "other", &w.instance(), None, &w.cache).unwrap();
    assert_eq!(server_pack(&w.ws, &w.server()).as_deref(), Some(PACK));
    // A pack that was deleted doesn't keep the server.
    fs::remove_dir_all(pack_dir(&w.ws, PACK)).unwrap();
    assert_eq!(server_pack(&w.ws, &w.server()), None);
    assert!(link_takes_server(&w.ws, "other", &w.server()));
}

// ------------------------------------------------------------- Client mods ---

#[test]
fn mods_for_one_side_offer_only_that_side() {
    let w = World::linked_and_synced("choices");
    jar(&w.game().join("mods/admin-1.jar"), "admin", "1", "server", "x");
    let look = w.look();
    let options = |name: &str| look.choices.iter().find(|c| c.name == name).unwrap().options.to_vec();
    assert_eq!(options("hud"), [Dest::Friends, Dest::Nowhere]);
    assert_eq!(options("admin"), [Dest::Server, Dest::Nowhere]);
    assert_eq!(options("shared"), Dest::ALL);
}

#[test]
fn an_old_link_stops_sending_client_mods_to_the_server() {
    let w = World::linked_and_synced("clientlink");
    let hud = w.server().join("mods/hud-1.jar");
    let was = fs::read(&hud).unwrap();
    // As links made before had it.
    for old in [Dest::Both, Dest::Server] {
        let mut l = load_link(&w.ws, PACK).unwrap().unwrap();
        l.mods.insert("id:hud".into(), old);
        let version = Version { sha256: Sha256::of_bytes(&was), enabled: true };
        l.synced.insert("id:hud".into(), version);
        save_link(&w.ws, PACK, &l).unwrap();
        let look = w.look();
        assert!(!look.for_server(), "{}", look.summary());
        let l = load_link(&w.ws, PACK).unwrap().unwrap();
        // Friends have it, so they keep it.
        assert_eq!(l.mods["id:hud"], Dest::Friends);
        assert!(!l.synced.contains_key("id:hud"));
        assert!(!look.mods.iter().any(|m| m.name == "hud"));
    }
    // One friends never had stays with the owner.
    let zoom = w.game().join("mods/zoom-1.jar");
    jar(&zoom, "zoom", "1", "client", "x");
    let mut l = load_link(&w.ws, PACK).unwrap().unwrap();
    l.mods.insert("id:zoom".into(), Dest::Server);
    save_link(&w.ws, PACK, &l).unwrap();
    w.look();
    assert_eq!(load_link(&w.ws, PACK).unwrap().unwrap().mods["id:zoom"], Dest::Nowhere);
    fs::remove_file(zoom).unwrap();
    // A new one in Prism, and then none: the server's copy is never touched.
    fs::remove_file(w.game().join("mods/hud-1.jar")).unwrap();
    jar(&w.game().join("mods/hud-2.jar"), "hud", "2", "client", "two");
    w.sync("t1");
    fs::remove_file(w.game().join("mods/hud-2.jar")).unwrap();
    w.sync("t2");
    assert_eq!(fs::read(&hud).unwrap(), was);
    assert_eq!(w.server_mods(), ["hud-1.jar", "perms-1.jar", "shared-1.jar"]);
}

// ------------------------------------------------------------ Friends behind ---

#[test]
fn friends_behind_the_server_are_named() {
    let w = World::linked_and_synced("behind");
    assert!(w.look().behind.is_empty());
    // The server got an update and a new mod that friends never did.
    fs::remove_file(w.game().join("mods/shared-1.jar")).unwrap();
    jar(&w.game().join("mods/shared-2.jar"), "shared", "2", "*", "two");
    jar(&w.game().join("mods/content-1.jar"), "content", "1", "*", "x");
    jar(&w.game().join("mods/zoom-1.jar"), "zoom", "1", "client", "x");
    let look = w.look();
    assert!(look.behind.is_empty(), "the server doesn't have them yet: {:?}", look.behind);
    let staged = stage(&w.ws, PACK, &look, &|_, _| {}).unwrap();
    swap_server_mods(&look, &staged, "t1").unwrap();
    server_done(&w.ws, PACK, &look).unwrap();
    assert_eq!(w.look().behind, ["content", "shared"]);
    // Also while the server's mods can't be changed.
    let info = ServerInfo { minecraft_version: Some("26.3".into()), ..w.info() };
    assert_eq!(super::look(&w.ws, PACK, Some(&info), &w.cache).unwrap().behind, ["content", "shared"]);
    commit_pack(&w.ws, &look, &staged, &look.details.offered().unwrap()).unwrap();
    w.publish();
    assert!(w.look().behind.is_empty());
}

#[test]
fn a_rebuilt_mod_that_is_turned_off_leaves_the_server() {
    let w = World::linked_and_synced("offrebuilt");
    fs::remove_file(w.game().join("mods/shared-1.jar")).unwrap();
    jar(&w.game().join("mods/shared-1.jar.disabled"), "shared", "2", "*", "two, turned off");
    let look = w.look();
    assert_eq!(change(&look, "shared").change, Change::Updated);
    assert_eq!(look.leaves_server().count(), 1);
}

// ------------------------------------------------------- Settings that differ ---

#[test]
fn settings_that_differ_on_the_server_are_listed() {
    let w = World::linked_and_synced("settings");
    let both = |rel: &str, prism: &str, server: &str| {
        write(&w.game().join(rel), prism);
        write(&w.server().join(rel), server);
    };
    both("config/a.toml", "a = 1\n", "# written by the server\r\n\r\n  // too\r\na = 1\r\n");
    assert!(w.look().settings_differ.is_empty());
    both("config/a.toml", "a = 1\n", "a = 2\n");
    both("config/deep/b.json", "{\"b\": 1}", "{\"b\": 2}");
    both("defaultconfigs/c.toml", "c = 1\n", "c = 2\n");
    // Left out of the pack, but still in both.
    both("config/private/notes.md", "mine", "theirs");
    // In one place only, and too big to compare.
    write(&w.server().join("config/servers-own.toml"), "x = 1\n");
    both("config/big.txt", &"a".repeat(1024 * 1024 + 1), "b");
    let look = w.look();
    assert_eq!(look.settings_differ, ["config/a.toml", "config/deep/b.json", "config/private/notes.md", "defaultconfigs/c.toml"]);
    assert!(!look.for_server(), "nothing is copied");
}

// ------------------------------------------------------------- World backup ---

#[test]
fn the_world_is_backed_up_before_mods_leave() {
    let w = World::new("world");
    let back_up = |free| back_up_world(&w.server(), "2026-12-22_10-00-00", free, &mut |_| {});
    let backups = || mcbackup::list_backups(&w.server()).len();
    // No world yet: nothing to lose.
    assert_eq!(back_up(None).unwrap(), None);
    write(&w.server().join("server.properties"), "level-name=igloo\n");
    write(&w.server().join("igloo/level.dat"), "L");
    // No room: it says so, and nothing is written.
    assert!(back_up(Some(10)).unwrap_err().to_string().contains("disk space"));
    assert_eq!(backups(), 0);
    let zip = back_up(Some(u64::MAX)).unwrap().unwrap();
    assert!(zip.is_file() && backups() == 1);
    assert!(!mcbackup::is_auto(&zip.file_name().unwrap().to_string_lossy(), "igloo"), "never pruned");
    // A backup that can't be made is an error, not a skip.
    fs::remove_dir_all(w.server().join("igloo")).unwrap();
    write(&w.server().join("igloo"), "not a folder");
    assert!(back_up(None).is_err());
    fs::remove_file(w.server().join("igloo")).unwrap();
    fs::remove_dir_all(w.server().join(mcbackup::BACKUPS_FOLDER)).unwrap();
    write(&w.server().join(mcbackup::BACKUPS_FOLDER), "in the way");
    write(&w.server().join("igloo/level.dat"), "L");
    assert!(back_up(None).is_err());
}

// ------------------------------------------------------ Version and author ---

impl World {
    fn prism_says(&self, version: &str, author: &str) {
        write(&self.instance().join("instance.cfg"), format!("[General]\nname=Mine\nExportVersion={version}\nExportAuthor={author}\n"));
    }
    fn cfg(&self) -> String {
        fs::read_to_string(self.instance().join("instance.cfg")).unwrap()
    }
    fn live(&self) -> (String, Option<String>) {
        let m = load_existing(&self.ws.site(), PACK).unwrap().unwrap();
        (m.version, m.minecraft.unwrap().author)
    }
    /// Edited in Banada and published.
    fn banada_says(&self, version: &str, author: &str) {
        let folder = pack_dir(&self.ws, PACK);
        let mut config = read_pack_config(&folder).unwrap();
        Chosen { version: version.into(), author: author.into() }.put_into(&mut config);
        write(&folder.join("pack.json"), to_json(&config));
        self.publish();
    }
    fn fill(&self) -> bool {
        crate::pack_details::fill_prism(&self.ws, PACK).unwrap()
    }
}

#[test]
fn a_version_set_in_prism_goes_to_friends_and_counts_on_from_there() {
    let w = World::linked_and_synced("version-prism");
    assert_eq!(w.live(), ("1.0.0".into(), None));
    assert!(w.fill() && !w.fill());
    assert!(w.cfg().contains("ExportVersion=1.0.0"));
    assert!(w.look().in_step());

    w.prism_says("2.0", "Tom");
    let look = w.look();
    assert!(look.for_friends() && !look.for_server() && look.other_files() == 0);
    assert_eq!(look.details.offered().unwrap(), Chosen { version: "2.0.0".into(), author: "Tom".into() });
    assert!(!w.fill(), "an edit in Prism waits for the sync");
    w.sync("t1");
    assert_eq!(w.live(), ("2.0.0".into(), Some("Tom".into())));
    assert!(w.look().in_step() && !w.fill());

    // The next update counts up, and Prism hears about it.
    write(&w.game().join("config/a.toml"), "a = 2\n");
    w.sync("t2");
    assert_eq!(w.live().0, "2.0.1");
    assert!(w.look().details.prism_behind() && w.look().in_step());
    assert!(w.fill());
    assert!(w.cfg().contains("ExportVersion=2.0.1\nExportAuthor=Tom\n"));
    assert!(w.look().in_step() && !w.look().details.prism_behind());
    // None of that ships.
    assert!(!fs::read_to_string(w.in_pack("instance.cfg")).unwrap().contains("Export"));
}

#[test]
fn a_version_set_in_banada_reaches_prism() {
    let w = World::linked_and_synced("version-banada");
    w.prism_says("1.0.0", "");
    w.fill();
    w.banada_says("2.0.0", "Tom, and Josh");
    assert_eq!(w.live(), ("2.0.0".into(), Some("Tom, and Josh".into())));
    assert!(w.look().in_step());
    assert!(w.fill());
    assert_eq!(cfg_value(&w.cfg(), "ExportVersion").unwrap(), "2.0.0");
    assert_eq!(cfg_value(&w.cfg(), "ExportAuthor").unwrap(), "Tom, and Josh");
    assert!(w.look().in_step());
}

#[test]
fn edits_on_both_sides_are_the_owners_choice() {
    let w = World::linked_and_synced("version-both");
    w.fill();
    // An old number in Prism is explained, not used and not overwritten.
    w.banada_says("3.0.0", "Josh");
    w.prism_says("2.0.0", "Tom");
    let look = w.look();
    assert!(look.details.note.as_ref().unwrap().contains("3.0.0"));
    assert_eq!(look.details.author_clash, Some(("Tom".into(), "Josh".into())));
    assert!(look.for_friends() && look.details.offered().is_none());
    assert!(!w.fill());

    let staged = stage(&w.ws, PACK, &look, &|_, _| {}).unwrap();
    commit_pack(&w.ws, &look, &staged, &Chosen { version: "4.0.0".into(), author: "Josh".into() }).unwrap();
    // Not published yet: Prism is told the version that is coming.
    assert!(w.look().for_friends());
    w.publish();
    assert!(w.look().in_step());
    assert!(w.fill());
    assert!(w.cfg().contains("ExportVersion=4.0.0\nExportAuthor=Josh\n"));
}
