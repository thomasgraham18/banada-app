//! When the desktop buddy must not be there. Everything here is read from the
//! outside: program names, Steam's and Windows' own notes in the registry,
//! and the shape of visible windows. No other program is opened.

use std::collections::HashSet;

/// Why it is staying in.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    Starting,
    Battery,
    Game,
    Fullscreen,
    /// Windows wouldn't answer, so it can't be sure.
    Unsure,
}

impl Reason {
    /// After "Staying in for now: ".
    pub fn words(self) -> &'static str {
        match self {
            Reason::Starting => "it is just getting ready",
            Reason::Battery => "this PC is running on battery",
            Reason::Game => "a game, game launcher or anti-cheat is running",
            Reason::Fullscreen => "something is filling the screen",
            Reason::Unsure => "Banada can't tell whether a game is running",
        }
    }
}

/// Programs that are a game, come with one, or are an anti-cheat that only
/// runs with one. Lower case. (Vanguard's vgc.exe runs all day, so it isn't
/// here: Riot's client and games are.)
const GAMES: &[&str] = &[
    // Anti-cheats and what starts them.
    "easyanticheat.exe",
    "easyanticheat_eos.exe",
    "start_protected_game.exe",
    "beservice.exe",
    "beservice_x64.exe",
    "eaanticheat.gameservice.exe",
    "eaanticheat.gameservicelauncher.exe",
    "gamemon.des",
    "gamemon64.des",
    // Steam's in-game overlay: only there while a Steam game is.
    "gameoverlayui.exe",
    "gameoverlayui64.exe",
    // Riot.
    "riotclientservices.exe",
    "valorant.exe",
    "league of legends.exe",
    "leagueclient.exe",
    // The Minecraft game, modded too. `java.exe` is left out: that is how a
    // server or a tool runs, often all day.
    "javaw.exe",
    "minecraft.windows.exe",
    // Outside Steam and Epic, and big ones by name.
    "robloxplayerbeta.exe",
    "overwatch.exe",
    "cod.exe",
    "modernwarfare.exe",
    "cs2.exe",
    "r5apex.exe",
    "r5apex_dx12.exe",
    "rustclient.exe",
    "rainbowsix.exe",
    "escapefromtarkov.exe",
    "destiny2.exe",
    "gta5.exe",
    "gta5_enhanced.exe",
    "rocketleague.exe",
    "genshinimpact.exe",
    "starrail.exe",
    "zenlesszonezero.exe",
    "wow.exe",
    "diablo iv.exe",
    "faceitclient.exe",
    "bf6.exe",
    "yuanshen.exe",
    "hearthstone.exe",
    "sc2_x64.exe",
    "wowclassic.exe",
    "rainbowsix_be.exe",
    "rainbowsix_vulkan.exe",
    "escapefromtarkov_be.exe",
    "sguard64.exe",
    "sguardsvc64.exe",
];

/// Never a game, whatever a list says: things that run all day, which would
/// otherwise keep it in for good.
const NOT_GAMES: &[&str] = &[
    "explorer.exe",
    "banada.exe",
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "opera.exe",
    "brave.exe",
    "discord.exe",
    "spotify.exe",
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "obs64.exe",
    "wallpaper32.exe",
    "wallpaper64.exe",
    "java.exe",
    "python.exe",
    "pythonw.exe",
    "node.exe",
    "code.exe",
    "rtss.exe",
    "nvidia app.exe",
    "nvidia overlay.exe",
];

/// Helpers found in game folders that don't mean the game is being played.
const HELPERS: &[&str] = &[
    "unins",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "crashpad",
    "crashhandler",
    "crashreport",
    "crashsender",
    "crs-handler",
    "webhelper",
];

/// Window classes that game engines give their windows: these catch a windowed
/// game that no list knows (Minecraft started by `java.exe` among them).
const GAME_WINDOWS: &[&str] = &[
    "unitywndclass",
    "unrealwindow",
    "glfw30",
    "lwjgl",
    "sdl_app",
    "valve001",
    "gxwindowclass",
    "riotwindowclass",
];

/// Is a window of this class, belonging to this program, a game's? Steam and
/// the Epic launcher use the same engines' classes, and are not.
pub fn is_game_window(class: &str, program: &str) -> bool {
    let program = program.to_lowercase();
    // `java.exe` is no game by its name, but with a game's window it is one.
    GAME_WINDOWS.contains(&class.to_lowercase().as_str())
        && (program == "java.exe" || !NOT_GAMES.contains(&program.as_str()))
}

/// Steam's "running game" numbers that are tools people leave running: Wallpaper
/// Engine, Soundpad, Lossless Scaling, OBS, Borderless Gaming, SteamVR.
#[cfg_attr(not(windows), allow(dead_code))]
pub const STEAM_TOOLS: &[u32] = &[431_960, 629_520, 993_090, 1_905_180, 388_080, 250_820];

/// Should an exe found in a game's folder, or named by Windows as a game,
/// count as one?
pub fn counts(exe: &str) -> bool {
    let exe = exe.to_lowercase();
    exe.ends_with(".exe")
        && !NOT_GAMES.contains(&exe.as_str())
        && !HELPERS.iter().any(|h| exe.contains(h))
}

/// Is this running program a reason to stay away? `known`: exe names (lower
/// case) from the Steam and Epic game folders and Windows' own list of games.
pub fn is_game(name: &str, known: &HashSet<String>) -> bool {
    let name = name.to_lowercase();
    // Unreal games' real exe.
    name.ends_with("-win64-shipping.exe")
        || name.ends_with("-wingdk-shipping.exe")
        || GAMES.contains(&name.as_str())
        || known.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_and_anti_cheats_are_seen() {
        let known = HashSet::from(["hades.exe".to_owned()]);
        for name in [
            "VALORANT-Win64-Shipping.exe",
            "javaw.exe",
            "EasyAntiCheat_EOS.exe",
            "cs2.exe",
            "BEService.exe",
            "Hades.exe",
        ] {
            assert!(is_game(name, &known), "{name}");
        }
        for name in [
            "explorer.exe",
            "java.exe",
            "chrome.exe",
            "Discord.exe",
            "banada.exe",
            "vgc.exe",
        ] {
            assert!(!is_game(name, &known), "{name}");
        }
    }

    #[test]
    fn all_day_programs_and_helpers_are_never_learned() {
        for name in [
            "chrome.exe",
            "Discord.exe",
            "UnityCrashHandler64.exe",
            "unins000.exe",
            "readme.txt",
        ] {
            assert!(!counts(name), "{name}");
        }
        assert!(counts("Hades.exe"));
        assert!(counts("CrashBandicootNSaneTrilogy.exe"));
    }

    #[test]
    fn a_game_window_is_known_by_its_engine() {
        assert!(is_game_window("GLFW30", "java.exe"));
        assert!(is_game_window("UnityWndClass", "SomeIndie.exe"));
        assert!(!is_game_window("SDL_app", "steam.exe"));
        assert!(!is_game_window("UnrealWindow", "EpicGamesLauncher.exe"));
        assert!(!is_game_window("Chrome_WidgetWin_1", "chrome.exe"));
    }
}
