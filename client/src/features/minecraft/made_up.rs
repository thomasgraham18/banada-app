//! The page in one of its drawn states, with made-up packs, for the screen
//! tests (`do minecraft <state>`) and the page's own tests. Nothing is read,
//! asked or started from then on.

use super::*;

pub const STATES: [&str; 10] = ["ready", "update", "new", "busy", "playing", "offline", "failed", "two", "keep", "house"];

const SERVER: &str = "mc.example.net";

/// A made-up pack. `installed`: its version on this PC.
pub fn pack(id: &str, name: &str, version: &str, installed: Option<&str>, server: Option<&str>) -> Pack {
    let notes = if id == "banada" { "Farmer\u{2019}s Delight: cook proper meals\nFurniture for your base\nNew quests, and flux power fixed" } else { "First version for friends" };
    Pack {
        entry: CatalogEntry {
            id: id.into(),
            name: name.into(),
            version: version.into(),
            description: "The one everybody plays: farms, trains, big storage and quests.".into(),
            experience: Experience::Minecraft,
            manifest_url: String::new(),
            game_id: None,
            game_name: None,
            notes: Some(notes.into()),
        },
        version: version.into(),
        info: Ok(MinecraftInfo {
            minecraft_version: "26.4".into(),
            loader: Some("Fabric".into()),
            loader_version: None,
            server: server.map(str::to_owned),
            author: Some("Thomas".into()),
        }),
        installed: installed.map_or(Installed::No, |v| Installed::Yes { version: v.into(), complete: true }),
        changes: installed.filter(|v| *v != version).map(|_| Changes { added: 4, changed: 16, removed: 0, bytes: 88_000_000 }),
        bytes: 1_180_000_000,
    }
}

impl Minecraft {
    /// Show `state` (one of `STATES`) from now on. False: no such state.
    pub fn pretend(&mut self, state: &str, cx: &mut Cx) -> bool {
        if !STATES.contains(&state) {
            return false;
        }
        for r in self.running.drain(..) {
            cx.tasks.cancel(r.task);
        }
        self.pretending = true;
        (self.loader, self.checking, self.choice, self.ask_close, self.pressed, self.meter, self.picked) = Default::default();
        (self.confirm_remove, self.confirm_repair, self.message) = Default::default();
        self.failed.clear();
        self.done.clear();
        self.looked = true;
        let data_dir = PathBuf::from("Prism Launcher");
        self.prism = Some(Prism { exe: data_dir.join("prismlauncher.exe"), data_dir, version: Some("10.0".into()), portable: false });
        let installed = match state {
            "update" | "keep" => Some("2.0.11"),
            "new" | "busy" | "failed" => None,
            _ => Some("2.0.12"),
        };
        let mut packs = vec![pack("banada", "Banada Fabric", "2.0.12", installed, Some(SERVER))];
        if state == "two" {
            packs.push(pack("skyblock", "Skyblock Nights", "1.3.0", Some("1.3.0"), None));
        }
        let folder = packs[0].folder();
        self.list = List::Loaded(packs);
        let up = servers::State::Online(mccp_core::mcping::Online { players: if state == "playing" { 4 } else { 3 }, max: 20 });
        self.servers.pretend(SERVER, if state == "offline" { servers::State::Offline } else { up });
        self.games.pretend((state == "playing").then_some(folder.as_str()));
        if state == "failed" {
            let mut chain = sign::Chain::new(true);
            chain.failed = Some(sign::plain(sign::At::List, &Error::Network { url: String::new(), message: String::new() }.user_message()));
            self.pressed = Some(("banada".into(), chain));
        }
        if state == "busy" {
            let task = cx.tasks.spawn("Installing Banada Fabric", |r| {
                while !r.cancel_flag().load(std::sync::atomic::Ordering::Relaxed) {
                    r.progress(Some(0.62), "Downloading mods");
                    thread::sleep(Duration::from_millis(200));
                }
                Ended::Cancelled(Error::Cancelled.user_message())
            });
            self.running.push(Running { task, pack: "banada".into(), job: Job::Install });
            self.pressed = Some(("banada".into(), sign::Chain::new(true)));
        }
        // The example house stays on the island from here on, whatever state
        // comes next. It is never saved.
        if state == "house" {
            self.show.example();
        }
        if state == "keep" {
            let files = ["options.txt", "config/xaerominimap.txt", "config/iris.properties"];
            self.pressed = Some(("banada".into(), sign::Chain::new(true)));
            self.choice = Some(Choice { pack: "banada".into(), files: files.iter().map(|f| ((*f).to_owned(), *f == "config/iris.properties")).collect() });
        }
        true
    }
}
