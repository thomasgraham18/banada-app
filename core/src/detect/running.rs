//! Which installed Steam or Epic game is running: the running programs' paths
//! against the folders the two stores installed their games into. What is found
//! only goes to the player's own Discord profile
//! (`Settings::discord_show_game`) and into the game hours kept on this PC
//! (`playtime`): never to Banada's site, reports or the log.

use std::path::Path;

use serde_json::Value;

use super::steam;

/// A game one of the stores installed.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub name: String,
    /// The folder it is installed in.
    pub folder: String,
}

/// A running game, and when it was first seen (Unix seconds).
#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub name: String,
    pub since: u64,
}

/// What the stores list that isn't a game: the stores, tools that run all
/// day, and what games bring along.
const NOT_GAMES: &[&str] = &[
    "steam",
    "steamvr",
    "steamworks common redistributables",
    "epic games launcher",
    "epic online services",
    "banada",
    "wallpaper engine",
    "lossless scaling",
    "soundpad",
    "borderless gaming",
    "rtss",
    "obs studio",
];

/// Programs in a game's folder that don't mean the game is being played.
const HELPERS: &[&str] = &[
    "launcher",
    "crashpad",
    "crashhandler",
    "crashreport",
    "crashsender",
    "crs-handler",
    "easyanticheat",
    "start_protected_game",
    "battleye",
    "beservice",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "unins",
    "updater",
    "webhelper",
    "banada",
];

/// Folders inside a game's folder that hold only such programs.
const HELPER_FOLDERS: &[&str] = &["easyanticheat", "battleye", "_commonredist", "redist", "directx", "__installer"];

/// Every Steam and Epic game installed on this PC. Reads small files; not for
/// the UI thread. `epic`: the Epic Games Launcher's manifest folder.
pub fn installed(steam_root: Option<&Path>, epic: &Path) -> Vec<Installed> {
    let mut games: Vec<Installed> = steam_root
        .map(steam::installed_games_in)
        .unwrap_or_default()
        .into_iter()
        .map(|(folder, name)| Installed { name, folder: folder.to_string_lossy().into_owned() })
        .collect();
    games.extend(
        std::fs::read_dir(epic)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("item")))
            .filter_map(|f| epic_game(&std::fs::read_to_string(f.path()).ok()?)),
    );
    games
}

/// One `*.item` file of the Epic Games Launcher. `None` for what isn't a game
/// (the Unreal Engine and its add-ons are listed there too).
fn epic_game(text: &str) -> Option<Installed> {
    let item: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    if let Some(categories) = item["AppCategories"].as_array() {
        if !categories.iter().any(|c| c == "games") {
            return None;
        }
    }
    let words = |key: &str| item[key].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    Some(Installed { name: words("DisplayName")?, folder: words("InstallLocation")? })
}

/// Windows paths don't care about upper and lower case, or which slash.
fn plain(path: &str) -> String {
    path.trim_start_matches(r"\\?\").replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// Is this program, at `inside` its game's folder, the game itself?
fn is_the_game(inside: &str) -> bool {
    let mut parts: Vec<&str> = inside.split('/').collect();
    let exe = parts.pop().unwrap_or_default();
    !HELPERS.iter().any(|h| exe.contains(h)) && !parts.iter().any(|p| HELPER_FOLDERS.contains(p))
}

/// The names of the games that have a program running, given the running
/// programs' full paths.
pub fn running<'a>(programs: &[String], installed: &'a [Installed]) -> Vec<&'a str> {
    let folders: Vec<(String, &str)> = installed
        .iter()
        .filter(|g| !NOT_GAMES.iter().any(|n| g.name.eq_ignore_ascii_case(n)))
        // Never a whole drive: everything on it would count.
        .map(|g| (plain(&g.folder), g.name.as_str()))
        .filter(|(folder, _)| folder.contains('/'))
        .collect();
    let mut found: Vec<&str> = Vec::new();
    for program in programs {
        let program = plain(program);
        // The deepest folder it is in, if one game sits inside another's.
        let game = folders
            .iter()
            .filter_map(|(folder, name)| {
                let inside = program.strip_prefix(folder.as_str())?.strip_prefix('/')?;
                is_the_game(inside).then_some((folder.len(), *name))
            })
            .max_by_key(|(deep, _)| *deep);
        if let Some((_, name)) = game {
            if !found.contains(&name) {
                found.push(name);
            }
        }
    }
    found
}

/// A mod pack Banada installed, as far as telling its game apart goes.
pub struct Modded {
    pub pack: String,
    /// The game's name as the list has it.
    pub game: String,
    /// The folders its files went into.
    pub folders: Vec<String>,
}

/// The installed games that have one of these packs: by the game's name, or
/// because the pack's files sit inside its folder. Each carries the pack's
/// name, so `running` says which pack is being played.
pub fn modded(installed: &[Installed], packs: &[Modded]) -> Vec<Installed> {
    installed
        .iter()
        .filter(|g| !NOT_GAMES.iter().any(|n| g.name.eq_ignore_ascii_case(n)))
        .filter_map(|game| {
            let home = format!("{}/", plain(&game.folder));
            let pack = packs.iter().find(|p| {
                p.game.eq_ignore_ascii_case(&game.name) || p.folders.iter().any(|f| format!("{}/", plain(f)).starts_with(&home))
            })?;
            Some(Installed { name: pack.pack.clone(), folder: game.folder.clone() })
        })
        .collect()
}

/// Which one to show: the one shown before while it still runs, so the time
/// played keeps counting.
pub fn pick(before: Option<&Game>, running: &[&str], now: u64) -> Option<Game> {
    if let Some(same) = before.filter(|g| running.contains(&g.name.as_str())) {
        return Some(same.clone());
    }
    running.first().map(|name| Game { name: (*name).to_owned(), since: now })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(name: &str, folder: &str) -> Installed {
        Installed { name: name.into(), folder: folder.into() }
    }

    #[test]
    fn a_pack_counts_for_its_game_by_name_or_by_where_it_went() {
        let installed = [
            game("Stardew Valley", r"C:\Steam\common\Stardew Valley"),
            game("Euro Truck Simulator 2", r"C:\Steam\common\ETS2"),
            game("Portal", r"C:\Steam\common\Portal"),
        ];
        let pack = |pack: &str, game: &str, folder: &str| Modded { pack: pack.into(), game: game.into(), folders: vec![folder.into()] };
        let packs = [
            pack("Farm pack", "Stardew", r"c:\steam\common\stardew valley\Mods"),
            pack("Truck pack", "euro truck simulator 2", r"C:\Users\a\Documents\ETS2\mod"),
        ];
        let games = modded(&installed, &packs);
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Farm pack", "Truck pack"]);
        let programs = paths(&[r"C:\Steam\common\ETS2\bin\eurotrucks2.exe", r"C:\Steam\common\Portal\hl2.exe"]);
        assert_eq!(running(&programs, &games), ["Truck pack"]);
    }

    fn paths(all: &[&str]) -> Vec<String> {
        all.iter().map(|p| (*p).to_owned()).collect()
    }

    #[test]
    fn knows_a_game_by_the_folder_its_program_is_in() {
        let installed = [
            game("Valheim", r"D:\SteamLibrary\steamapps\common\Valheim"),
            game("Fortnite", "C:/Program Files/Epic Games/Fortnite/"),
        ];
        let found = |p: &[&str]| running(&paths(p), &installed);
        assert_eq!(found(&[r"d:\steamlibrary\STEAMAPPS\common\valheim\valheim.exe"]), ["Valheim"]);
        let deep = r"C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe";
        assert_eq!(found(&[deep, deep]), ["Fortnite"]);
        // A folder that only starts the same is another one.
        assert!(found(&[r"D:\SteamLibrary\steamapps\common\Valheim dedicated server\server.exe"]).is_empty());
        assert!(found(&[r"C:\Windows\explorer.exe"]).is_empty());
        assert!(running(&paths(&[]), &installed).is_empty());
    }

    #[test]
    fn helpers_tools_and_whole_drives_do_not_count() {
        let installed = [
            game("Valheim", r"D:\common\Valheim"),
            game("Wallpaper Engine", r"D:\common\wallpaper_engine"),
            game("Everything", r"E:\"),
        ];
        let found = |p: &str| running(&paths(&[p]), &installed);
        for helper in [
            r"D:\common\Valheim\UnityCrashHandler64.exe",
            r"D:\common\Valheim\EasyAntiCheat\EasyAntiCheat_EOS_Setup.exe",
            r"D:\common\Valheim\start_protected_game.exe",
            r"D:\common\Valheim\_CommonRedist\vcredist\2022\setup.exe",
            r"D:\common\Valheim\GameLauncher.exe",
            r"D:\common\wallpaper_engine\wallpaper64.exe",
            r"E:\anything.exe",
        ] {
            assert!(found(helper).is_empty(), "{helper}");
        }
        // A game with "crash" in its own name is still a game.
        let crash = [game("Crash Bandicoot", r"D:\common\Crash")];
        assert_eq!(running(&paths(&[r"D:\common\Crash\CrashBandicoot.exe"]), &crash), ["Crash Bandicoot"]);
    }

    #[test]
    fn reads_epics_manifests() {
        let item = r#"{ "DisplayName": "Rocket League", "InstallLocation": "D:\\Epic\\rocketleague", "AppCategories": ["public", "games"] }"#;
        assert_eq!(epic_game(item), Some(game("Rocket League", r"D:\Epic\rocketleague")));
        assert_eq!(epic_game(&item.replace("\"games\"", "\"engines\"")), None);
        assert_eq!(epic_game(r#"{ "DisplayName": "X" }"#), None);
        assert_eq!(epic_game("not json"), None);
    }

    #[test]
    fn the_same_game_keeps_its_time() {
        let first = pick(None, &["A", "B"], 10).unwrap();
        assert_eq!(first, Game { name: "A".into(), since: 10 });
        assert_eq!(pick(Some(&first), &["B", "A"], 25), Some(first.clone()));
        assert_eq!(pick(Some(&first), &["B"], 40), Some(Game { name: "B".into(), since: 40 }));
        assert_eq!(pick(Some(&first), &[], 40), None);
    }
}
