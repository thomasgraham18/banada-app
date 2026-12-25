//! Made-up mods for looking at the page (`do "mods <state>"` of the screen
//! tests): the same games and mods as the approved drawing.

use banada_core::{catalog::CatalogEntry, install::Progress};

use super::{
    job::Job,
    worker::{Changes, DirSource, FoundFolder, GameView, Installed, PackInfo},
    Busy, Experience, GameList, Mods,
};

pub(super) const STATES: [&str; 6] = ["some", "job", "none", "lost", "broken", "empty"];

/// Id, game, name, words, latest, installed ("" none), size in KB.
type Made = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, u64);

const MODS: [Made; 9] = [
    ("maps", "frost", "Shared Map", "Everybody draws on the same map.", "1.0.1", "1.0.0", 4_000),
    ("camp", "frost", "Bigger Campfires", "Campfires that keep eight people warm instead of two.", "1.4.0", "1.4.0", 38_000),
    ("packs", "frost", "Deep Pockets", "Twice the room in your backpack.", "1.0.2", "1.0.2", 800),
    ("beard", "frost", "Better Beards", "Thirty beards. Some of them have snow in them.", "3.2.0", "", 112_000),
    ("sled", "frost", "Sled Dogs", "Dogs that pull your sled, and wait for you.", "0.9.1", "", 260_000),
    ("boat", "deep", "Six Seat Boat", "Nobody has to swim behind any more.", "1.1.0", "1.1.0", 9_000),
    ("horn", "deep", "Louder Horn", "You will regret this one.", "1.0.0", "", 300),
    ("jet", "rocket", "Eight Player Yard", "Build one rocket with eight people.", "4.0.1", "", 64_000),
    ("paint", "rocket", "Paint Shop", "Any colour, any part.", "1.6.0", "1.6.0", 27_000),
];

/// A game's name, folder, and Steam number (0: not started through Steam).
fn game(id: &str) -> (&'static str, &'static str, u32) {
    match id {
        "frost" => ("Frostfall", r"D:\Steam\steamapps\common\Frostfall", 480),
        "deep" => ("Deep Harbour", r"C:\Games\Deep Harbour", 0),
        _ => ("Rocket Yard", r"C:\Games\Rocket Yard", 480),
    }
}

fn view(&(id, in_game, name, about, latest, had, kb): &Made, state: &str) -> GameView {
    let (game_name, folder, steam) = game(in_game);
    let had = if state == "none" { "" } else { had };
    let found = !(state == "lost" && in_game == "rocket");
    GameView {
        entry: CatalogEntry {
            id: id.into(),
            name: name.into(),
            version: latest.into(),
            description: about.into(),
            experience: Experience::Mods,
            manifest_url: String::new(),
            game_id: Some(in_game.into()),
            game_name: Some(game_name.into()),
            notes: None,
        },
        latest: Some(latest.into()),
        installed: (!had.is_empty()).then(|| Installed { version: had.into(), complete: true, damaged: state == "broken" && id == "boat" }),
        info: Some(PackInfo {
            description: about.into(),
            file_count: 12,
            size: kb * 1000,
            needs_game: true,
            game_locations: vec!["GAME".into()],
            installs_to: "game folder".into(),
            steam_app_id: (steam > 0).then_some(steam),
        }),
        folders: if found { vec![FoundFolder { key: "GAME".into(), is_game: true, path: folder.into(), source: DirSource::Auto }] } else { Vec::new() },
        changes: (!had.is_empty() && had != latest).then_some(Changes { added: 1, changed: 3, removed: 0, bytes: 2_000_000 }),
    }
}

impl Mods {
    /// Shows one of `STATES`; false when there is no such state.
    pub(super) fn pretend(&mut self, state: &str) -> bool {
        if !STATES.contains(&state) {
            return false;
        }
        let views: Vec<GameView> = if state == "empty" { Vec::new() } else { MODS.iter().map(|m| view(m, state)).collect() };
        (self.games, self.job, self.busy) = (GameList::Loading, None, None);
        self.filter.clear();
        self.chosen_dirs.clear();
        self.log_open = false;
        self.selected_pack = match state {
            "job" => "beard",
            "lost" => "jet",
            "broken" => "boat",
            _ => "maps",
        }
        .into();
        if state == "job" {
            let mut job = Job::new(&view(&MODS[3], state));
            job.on_progress(Progress::Downloading { done: 46, total: 100, file: "beards/snow.pak".into(), reusing: false });
            self.job = Some(job);
            self.busy = Some(Busy { game_id: "beard".into(), what: "Installing", cancelling: false, task: None });
        }
        self.merge_views(views);
        self.fix_selection();
        true
    }
}
