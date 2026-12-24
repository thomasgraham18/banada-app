//! The page with made-up mods: that it fits at every size, that a crate dropped
//! in the toolbox does what the button does, and where an install ends up.

use std::sync::mpsc::{self, Sender};

use banada_core::{catalog::CatalogEntry, install::Progress};
use eframe::egui::{self, pos2, vec2, Event as Input, Pos2, Rect};

use super::{
    job::{Job, Outcome},
    worker::{Changes, DirSource, Event, FolderAsk, FoundFolder, Installed, PackInfo, PickProblem},
    *,
};
use crate::services::{notify::Notifications, settings::SettingsStore, tasks::Tasks};

/// A pack of `game`, `had` being the installed version ("" none).
fn pack(id: &str, game: &str, name: &str, had: &str, latest: &str) -> GameView {
    GameView {
        entry: CatalogEntry {
            id: id.into(),
            name: name.into(),
            version: latest.into(),
            description: String::new(),
            experience: Experience::Mods,
            manifest_url: String::new(),
            game_id: Some(game.into()),
            game_name: Some(format!("{game} of the Frozen North")),
            notes: None,
        },
        latest: Some(latest.into()),
        installed: (!had.is_empty()).then(|| Installed { version: had.into(), complete: true, damaged: false }),
        info: Some(PackInfo {
            description: "Campfires that keep eight people warm instead of two, and stay lit all night.".into(),
            file_count: 12,
            size: 38_000_000,
            needs_game: true,
            game_locations: vec!["GAME".into()],
            installs_to: "game folder + documents\\My Games\\Frostfall".into(),
            steam_app_id: Some(480),
        }),
        folders: vec![FoundFolder { key: "GAME".into(), is_game: true, path: r"D:\Steam\steamapps\common\A Game With A Very Long Folder Name".into(), source: DirSource::Auto }],
        changes: (!had.is_empty() && had != latest).then_some(Changes { added: 1, changed: 3, removed: 0, bytes: 2_000_000 }),
    }
}

fn some_packs() -> Vec<GameView> {
    let mut horn = pack("horn", "Deep", "Louder Horn", "1.0.0", "1.0.0");
    horn.installed = Some(Installed { version: String::new(), complete: false, damaged: true });
    vec![
        pack("camp", "Frost", "Bigger Campfires", "1.4.0", "1.4.0"),
        pack("maps", "Frost", "Shared Map", "2.0.3", "2.1.0"),
        pack("packs", "Frost", "Deep Pockets", "", "1.0.2"),
        pack("beard", "Frost", "Better Beards With An Unreasonably Long Name", "", "3.2.0"),
        pack("sled", "Frost", "Sled Dogs", "0.9.1", "0.9.1"),
        horn,
        pack("jet", "Rocket", "Eight Player Yard", "", "4.0.1"),
    ]
}

/// The page with a worker that only listens.
fn mods(views: Vec<GameView>) -> (Mods, Sender<Event>) {
    let (commands, _) = mpsc::channel();
    let (send, events) = mpsc::channel();
    let mut mods = Mods::with(Handle { commands, events, cancel: Default::default() });
    mods.busy = None;
    mods.merge_views(views);
    mods.fix_selection();
    (mods, send)
}

fn picked(id: &str) -> Mods {
    let mut mods = mods(some_packs()).0;
    let GameList::Loaded(rows) = &mods.games else { unreachable!() };
    mods.selected_game = rows.iter().find(|r| r.view.entry.id == id).unwrap().view.entry.game_id().to_owned();
    mods.selected_pack = id.into();
    mods
}

fn fits(what: &str, mut mods: Mods) {
    crate::shell::sizes::fits(what, |ui| {
        page::show(&mut mods, ui);
    });
}

#[test]
fn the_shelves_fit() {
    for id in ["maps", "packs", "horn", "jet"] {
        fits(id, picked(id));
    }
}

#[test]
fn an_install_under_way_and_a_failed_one_fit() {
    let mut running = picked("packs");
    let mut job = Job::new(&some_packs()[2]);
    job.on_progress(Progress::Downloading { done: 40, total: 100, file: "mods/a/very/long/path/to/a/file/that/goes/on.pak".into(), reusing: false });
    running.job = Some(job);
    running.busy = Some(Busy { game_id: "packs".into(), what: "Installing", cancelling: false, task: None });
    running.log_open = true;
    fits("installing", running);

    let mut failed = picked("packs");
    let mut job = Job::new(&some_packs()[2]);
    job.outcome = Some(Outcome::Failed);
    failed.job = Some(job);
    failed.log_open = true;
    failed.row_mut("packs").unwrap().note = Some(("The disk is full. Free some space, then press Install again.".into(), NoteKind::Error));
    fits("failed", failed);
}

#[test]
fn every_other_state_fits() {
    fits("no mods", mods(Vec::new()).0);
    let mut loading = mods(Vec::new()).0;
    loading.games = GameList::Loading;
    fits("loading", loading);
    let mut failed = mods(Vec::new()).0;
    failed.games = GameList::Failed(banada_core::error::CONTENT_REJECTED.into());
    fits("list failed", failed);
    let mut nothing = picked("jet");
    nothing.tab = Tab::Updates;
    fits("empty tab", nothing);
    let mut lost = picked("jet");
    if let Some(row) = lost.row_mut("jet") {
        row.view.folders.clear();
    }
    fits("game not found", lost);
}

/// One mod only: a question holds the page still, so nothing may be below it.
fn alone(id: &str) -> Mods {
    mods(some_packs().into_iter().filter(|v| v.entry.id == id).map(|mut v| {
        v.info = None;
        v
    }).collect()).0
}

#[test]
fn questions_fit() {
    let mut remove = alone("camp");
    remove.row_mut("camp").unwrap().confirm_uninstall = true;
    fits("uninstall", remove);
    let mut repair = alone("camp");
    repair.row_mut("camp").unwrap().confirm_repair = true;
    fits("repair", repair);
    let mut folder = alone("jet");
    folder.row_mut("jet").unwrap().prompt = Some(FolderAsk {
        key: "GAME".into(),
        label: "game folder".into(),
        is_game: true,
        hint: "Pick the folder that contains ExampleGame.exe (usually inside steamapps/common).".into(),
        problem: Some(PickProblem::MissingFile { file: "ExampleGame.exe".into(), folder: r"C:\Games".into() }),
    });
    fits("wrong folder", folder);
}

/// Frames of the page in a full-size window; what the last one wanted done,
/// and where the button named `name` was.
struct Window(egui::Context, f64);

impl Window {
    fn new() -> Window {
        let ctx = egui::Context::default();
        banada_ui::setup(&ctx);
        #[cfg(debug_assertions)]
        ctx.all_styles_mut(|s| s.debug.show_interactive_widgets = true);
        Window(ctx, 0.0)
    }

    fn frame(&mut self, mods: &mut Mods, events: Vec<Input>, name: &str) -> (Option<Action>, Option<Rect>) {
        self.1 += 0.1;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0))), time: Some(self.1), events, ..Default::default() };
        let mut out = (None, None);
        let mut drawn = self.0.run_ui(input, |ui| {
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| out.0 = page::show(mods, ui));
            out.1 = ui.ctx().viewport(|v| {
                let layer = egui::LayerId::background();
                v.this_pass.widgets.get_layer(layer).find(|w| v.this_pass.widgets.info(w.id).and_then(|i| i.label.as_deref()) == Some(name)).map(|w| w.rect)
            });
        });
        drawn.textures_delta.clear();
        out
    }
}

fn press(at: Pos2, pressed: bool) -> Input {
    Input::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
}

#[test]
#[cfg(debug_assertions)]
fn a_crate_dropped_in_the_toolbox_is_the_same_as_the_button() {
    let mut mods = picked("camp");
    let mut window = Window::new();
    window.frame(&mut mods, Vec::new(), "");
    let crate_at = window.frame(&mut mods, Vec::new(), "Deep Pockets").1.unwrap().center();
    // The toolbox is at the top of the right column.
    let toolbox = pos2(1600.0 - 150.0, 200.0);
    window.frame(&mut mods, vec![Input::PointerMoved(crate_at), press(crate_at, true)], "");
    window.frame(&mut mods, vec![Input::PointerMoved(crate_at + vec2(30.0, 0.0))], "");
    window.frame(&mut mods, vec![Input::PointerMoved(toolbox)], "");
    let action = window.frame(&mut mods, vec![press(toolbox, false)], "").0;
    assert!(matches!(action, Some(Action::Install(view)) if view.entry.id == "packs"));
    // Let go anywhere else and nothing happens.
    window.frame(&mut mods, vec![Input::PointerMoved(crate_at), press(crate_at, true)], "");
    window.frame(&mut mods, vec![Input::PointerMoved(crate_at + vec2(0.0, 200.0))], "");
    let action = window.frame(&mut mods, vec![press(crate_at + vec2(0.0, 200.0), false)], "").0;
    assert!(action.is_none());
    assert!(mods.dragging.is_none());
}

fn drain(mods: &mut Mods) {
    let ctx = egui::Context::default();
    let mut tasks = Tasks::new(std::sync::Arc::new(|| {}));
    let mut notes = Notifications::default();
    let mut settings = SettingsStore::open(None).0;
    mods.drain_events(&mut Cx { tasks: &mut tasks, notes: &mut notes, settings: &mut settings, egui: &ctx, friends: &[] });
}

#[test]
fn an_install_ends_beside_its_mod() {
    let (mut mods, worker) = mods(some_packs());
    let installing = |mods: &mut Mods| {
        mods.job = Some(Job::new(&some_packs()[2]));
        mods.busy = Some(Busy { game_id: "packs".into(), what: "Installing", cancelling: false, task: None });
    };

    installing(&mut mods);
    worker.send(Event::Failed { game_id: "packs".into(), message: "The disk is full.".into(), installed_now: None, cancelled: false }).unwrap();
    drain(&mut mods);
    assert!(matches!(mods.job.as_ref().and_then(|j| j.outcome.as_ref()), Some(Outcome::Failed)));
    assert_eq!(mods.row_mut("packs").unwrap().note.as_ref().unwrap().0, "The disk is full.");

    installing(&mut mods);
    worker.send(Event::Finished { view: Box::new(pack("packs", "Frost", "Deep Pockets", "1.0.2", "1.0.2")), message: "Installed version 1.0.2.".into() }).unwrap();
    drain(&mut mods);
    assert!(mods.job.is_none() && mods.busy.is_none());

    // A folder is needed: the question opens about that mod, whatever was shown.
    installing(&mut mods);
    mods.filter = "rocket".into();
    let ask = FolderAsk { key: "GAME".into(), label: "game folder".into(), is_game: true, hint: String::new(), problem: None };
    worker.send(Event::NeedFolder { game_id: "packs".into(), ask }).unwrap();
    drain(&mut mods);
    assert_eq!((mods.selected_game.as_str(), mods.selected_pack.as_str(), mods.filter.as_str()), ("Frost", "packs", ""));
    assert!(question(match &mods.games {
        GameList::Loaded(rows) => rows,
        _ => unreachable!(),
    })
    .is_some());
}
