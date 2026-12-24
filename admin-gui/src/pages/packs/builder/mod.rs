//! One pack, open: its places and folders, its name and words, and sending it
//! to friends. A tab of Other games or Downloads shows the open pack; "Advanced"
//! opens its own screen (`screen`) with every setting.
//!
//! Every top-level folder of a pack is a *location*: a named place on the
//! player's PC (the game folder, Downloads, a folder they pick, ...). Its
//! settings live in pack.json `locations`; a folder without settings gets a
//! kind from its name (`default_kind`).
//!
//! Everything the owner does here is done to real folders inside the
//! workspace's `mock/` directory (copies of the files they add), so the
//! command-line tool and this editor always agree about what a pack contains.

use std::{collections::HashSet, path::PathBuf};

use banada_admin::{
    default_kind,
    workspace::{
        add_folder, add_location, add_paths, delete_folder, delete_location, load_games, remove_file,
        rename_folder, rename_location, save_pack, set_location, DirNode, PackTree, DOWNLOADS_FOLDER,
    },
    Bump, Experience, LocationConfig, LocationKind, PackState, PublishOptions,
};
use banada_core::manifest::is_location_key;
use banada_ui::plural;
use eframe::egui::{self, Key, Modifiers};

use crate::{
    app::{App, Screen},
    pages::packs::PacksTab,
    server_page::publish_line,
};

mod about;
mod model;
mod popups;
mod screen;
mod tree;

pub(crate) use about::{about, friends};
pub(crate) use popups::popups;
pub use screen::draw;
pub(crate) use tree::files;

use model::{disk_configs, find_node, join};

/// The pack's editable header fields. Saved automatically as they change.
/// (Location settings are edited separately, see `LocationEdit`.)
#[derive(Clone, PartialEq)]
pub struct PackForm {
    /// The name friends see. Empty = the pack's id.
    pub name: String,
    /// A pinned version. Empty = numbered automatically.
    pub version: String,
    /// Id of the pack this one needs, or empty.
    pub requires: String,
    pub description: String,
    /// What the app does with the pack: `mods` (installed into a game) or
    /// `files` (plain downloads).
    pub experience: String,
}

impl Default for PackForm {
    fn default() -> Self {
        PackForm {
            name: String::new(),
            version: String::new(),
            requires: String::new(),
            description: String::new(),
            experience: Experience::Mods.into(),
        }
    }
}

/// The settings of the selected location: as being edited, and as last
/// saved. When they differ, autosave writes `edit` with `set_location`.
struct LocationEdit {
    key: String,
    edit: LocationConfig,
    saved: LocationConfig,
}

impl LocationEdit {
    fn is_dirty(&self) -> bool {
        self.edit != self.saved
    }
}

/// The "add a place" pop-up.
struct NewLocation {
    name: String,
    kind: LocationKind,
    /// The owner picked a kind themselves, so stop guessing it from the name.
    kind_touched: bool,
}

#[derive(Clone, PartialEq)]
enum InlineKind {
    NewFolder,
    Rename,
}

/// The name being typed for a new folder or a rename.
struct Inline {
    kind: InlineKind,
    text: String,
}

#[derive(Default)]
pub struct BuilderState {
    pub game: String,
    pub pack: String,
    pub tree: Option<PackTree>,
    /// Key of the selected location ("" = none, e.g. a pack with no locations yet).
    selected_location: String,
    /// Folder inside the selected location ("" = the location itself).
    selected_path: String,
    /// (location, folder) pairs the owner has collapsed in the tree.
    collapsed: HashSet<(String, String)>,
    selected_file: Option<String>,
    form: PackForm,
    saved_form: PackForm,
    form_loaded: bool,
    inline: Option<Inline>,
    confirm_delete: bool,
    /// The file waiting for "Delete it".
    confirm_file: Option<String>,
    preview: Option<String>,
    location_edit: Option<LocationEdit>,
    new_location: Option<NewLocation>,
    /// "What's new", sent with the next version.
    notes: String,
    /// The version friends had when "Send" was pressed, to clear `notes` once
    /// another one is out.
    sent: Option<Option<String>>,
    /// The game's new name, while its pop-up is open.
    pub(crate) renaming_game: Option<String>,
    /// The pack last open on Other games, and on Downloads.
    last: [Option<(String, String)>; 2],
}

/// Is the pack being edited a download (files) pack? Those have no locations
/// to set up: everything goes into the folder the player picks.
pub fn is_download(app: &App) -> bool {
    app.builder.game.eq_ignore_ascii_case(DOWNLOADS_FOLDER)
        || Experience::from(app.builder.form.experience.clone()) == Experience::Files
}

/// The Packs tab a pack belongs to: Downloads or Other games.
pub fn area(app: &App) -> PacksTab {
    if is_download(app) { PacksTab::Downloads } else { PacksTab::Games }
}

/// Read one pack in, saving what the one before still held. The screen doesn't
/// change, and neither does what the message line says.
pub fn open(app: &mut App, game: String, pack: String) {
    save(app);
    forget(app);
    let download = game.eq_ignore_ascii_case(DOWNLOADS_FOLDER);
    app.builder.last[usize::from(download)] = Some((game.clone(), pack.clone()));
    app.builder.game = game.clone();
    app.builder.pack = pack.clone();
    let status = app.status.take();
    app.job("opening", move |ctx| {
        ctx.send_tree(&game, &pack)?;
        Ok(String::new())
    });
    app.status = status;
}

/// Keep one of `candidates` (the packs of the shown tab) open: the one already
/// open, else the one last open there, else the first. A pack that was just
/// made isn't among them until it is loaded.
pub(crate) fn keep_open(app: &mut App, download: bool, candidates: &[(String, String)]) -> bool {
    let current = (app.builder.game.clone(), app.builder.pack.clone());
    if candidates.contains(&current) {
        app.builder.last[usize::from(download)] = Some(current);
        return true;
    }
    let being_made = app.busy.is_some()
        && !current.1.is_empty()
        && !app.games.iter().any(|g| g.packs.iter().any(|p| p.id == current.1))
        && current.0.eq_ignore_ascii_case(DOWNLOADS_FOLDER) == download;
    if being_made {
        return false;
    }
    let last = app.builder.last[usize::from(download)].clone().filter(|l| candidates.contains(l));
    if let Some((game, pack)) = last.or_else(|| candidates.first().cloned()) {
        open(app, game, pack);
        return true;
    }
    false
}

/// Write what is typed but not yet autosaved: the location's settings and the
/// header fields.
pub fn save(app: &mut App) {
    if app.builder.pack.is_empty() {
        return;
    }
    save_location_edit(app);
    let b = &app.builder;
    if b.form_loaded && b.form != b.saved_form {
        let (form, game, pack) = (b.form.clone(), b.game.clone(), b.pack.clone());
        app.builder.saved_form = form.clone();
        app.job("saving", move |ctx| {
            apply_form(ctx, &game, &pack, &form, None)?;
            ctx.reload()?;
            Ok(String::new())
        });
    }
}

/// Let go of the open pack, keeping which one each tab showed.
pub(crate) fn forget(app: &mut App) {
    let last = std::mem::take(&mut app.builder.last);
    app.builder = BuilderState { last, ..BuilderState::default() };
}

/// Leaving the pack's own screen: save, and re-read everything for the tabs.
pub fn leave(app: &mut App) {
    if app.builder.pack.is_empty() {
        return;
    }
    save(app);
    forget(app);
    app.reload();
}

/// Once a frame while a pack shows: take in its header once it is loaded, and
/// keep the selection and the location editor on things that exist.
pub(crate) fn sync(app: &mut App) {
    let busy = app.busy.is_some();
    if !app.builder.form_loaded {
        let found = app
            .games
            .iter()
            .filter(|g| g.slug == app.builder.game)
            .find_map(|g| g.packs.iter().find(|p| p.id == app.builder.pack));
        if let Some(pack) = found {
            let c = pack.config.clone();
            app.builder.form = PackForm {
                name: c.name.unwrap_or_default(),
                version: c.version.unwrap_or_default(),
                requires: c.requires.unwrap_or_default(),
                description: c.description,
                experience: c.experience.into(),
            };
            app.builder.saved_form = app.builder.form.clone();
            app.builder.form_loaded = true;
        }
    }
    keep_selection_valid(app, busy);
    sync_location_edit(app, busy);
    // Sent and out: the next version starts with an empty note.
    if let Some(had) = &app.builder.sent {
        let out = |p: &banada_admin::PackPlan| matches!(&p.state, PackState::Live { version } if had.as_ref() != Some(version));
        if app.plan_for(&app.builder.pack).is_some_and(out) {
            app.builder.notes.clear();
            app.builder.sent = None;
        }
    }
}

/// Keep the selection on a location and folder that exist. Skipped while a
/// job runs: a new or renamed folder is selected before the tree shows it.
fn keep_selection_valid(app: &mut App, busy: bool) {
    let b = &mut app.builder;
    let Some(tree) = &b.tree else { return };
    if busy {
        return;
    }
    if !tree.locations.iter().any(|n| n.name == b.selected_location) {
        b.selected_location = tree.locations.first().map(|n| n.name.clone()).unwrap_or_default();
        b.selected_path.clear();
        b.selected_file = None;
    }
    while !b.selected_path.is_empty() && find_node(tree, &b.selected_location, &b.selected_path).is_none() {
        match b.selected_path.rsplit_once('/') {
            Some((parent, _)) => b.selected_path = parent.to_owned(),
            None => b.selected_path.clear(),
        }
    }
}

/// Point the location editor at the selected location. Unsaved edits of
/// the one it showed before are saved first; settings that changed on disk
/// (after a save or a rename) are picked up when nothing is being edited.
fn sync_location_edit(app: &mut App, busy: bool) {
    let key = app.builder.selected_location.clone();
    let on_disk = (!key.is_empty()).then(|| {
        let (pack, game) = disk_configs(app);
        pack.effective_location(&key, &game)
    });
    match (&mut app.builder.location_edit, on_disk) {
        (Some(e), Some(disk)) if e.key == key => {
            // Only trust the loaded data while no job is about to change it.
            if !busy && !e.is_dirty() && disk != e.saved {
                e.edit = disk.clone();
                e.saved = disk;
            }
        }
        (_, on_disk) => {
            save_location_edit(app);
            app.builder.location_edit = on_disk.map(|disk| LocationEdit {
                key,
                edit: disk.clone(),
                saved: disk,
            });
        }
    }
}

/// Unsaved location edits, marked as saved: the caller writes them.
fn take_location_edit(app: &mut App) -> Option<(String, LocationConfig)> {
    let e = app.builder.location_edit.as_mut().filter(|e| e.is_dirty())?;
    e.saved = e.edit.clone();
    Some((e.key.clone(), e.edit.clone()))
}

/// Save the location editor's changes now, if it has any.
fn save_location_edit(app: &mut App) {
    if let Some((key, config)) = take_location_edit(app) {
        let dir = pack_dir(app);
        app.job("saving", move |ctx| {
            set_location(&dir, &key, Some(config))?;
            ctx.reload()?;
            Ok(String::new())
        });
    }
}

/// What the owner did this frame.
pub(crate) enum Act {
    SelectNode(String, String),
    ToggleNode(String, String),
    PickFiles,
    AddPaths(Vec<PathBuf>),
    StartNewFolder,
    StartRename,
    ConfirmInline,
    AskDelete,
    DeleteFolder,
    AskRemoveFile(String),
    RemoveFile(String),
    SelectFile(String),
    Preview,
    StartAddLocation,
    ConfirmAddLocation,
    BuildUpload,
    /// Open the pack's own screen.
    Advanced,
}

/// Dropped files and shortcuts, then the autosave: once a frame, after the
/// page has been drawn.
pub(crate) fn finish(app: &mut App, ctx: &egui::Context, mut acts: Vec<Act>) {
    let busy = app.busy.is_some();
    let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
    if !dropped.is_empty() && !busy && !app.builder.pack.is_empty() {
        acts.push(Act::AddPaths(dropped));
    }
    let typing = ctx.egui_wants_keyboard_input();
    let (new_folder, add_files, delete) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::N),
            i.consume_key(Modifiers::COMMAND, Key::O),
            !typing && i.consume_key(Modifiers::NONE, Key::Delete),
        )
    });
    if !busy && !app.builder.pack.is_empty() {
        if new_folder {
            acts.push(Act::StartNewFolder);
        }
        if add_files {
            acts.push(Act::PickFiles);
        }
        if delete {
            if let Some(name) = app.builder.selected_file.clone() {
                acts.push(Act::AskRemoveFile(name));
            }
        }
    }
    for act in acts {
        perform(app, act);
    }
    autosave(app, typing);
}

fn perform(app: &mut App, act: Act) {
    let game = app.builder.game.clone();
    let pack = app.builder.pack.clone();
    let location = app.builder.selected_location.clone();
    let path = app.builder.selected_path.clone();

    match act {
        Act::SelectNode(l, p) => {
            app.builder.selected_location = l;
            app.builder.selected_path = p;
            app.builder.selected_file = None;
        }
        Act::ToggleNode(l, p) => {
            let key = (l, p);
            if !app.builder.collapsed.remove(&key) {
                app.builder.collapsed.insert(key);
            }
        }
        Act::SelectFile(name) => app.builder.selected_file = Some(name),
        Act::PickFiles => {
            if location.is_empty() {
                return;
            }
            // Files and folders can't be picked in one dialog, so this picks files;
            // whole folders are added by dropping them.
            let picked = rfd::FileDialog::new().set_title("Add files to this folder").pick_files();
            if let Some(files) = picked {
                add_sources(app, files);
            }
        }
        Act::AddPaths(sources) => add_sources(app, sources),
        Act::StartNewFolder => {
            if location.is_empty() {
                // Nowhere to put a folder yet: make a location first.
                return perform(app, Act::StartAddLocation);
            }
            app.builder.inline = Some(Inline { kind: InlineKind::NewFolder, text: String::new() });
        }
        Act::StartRename => {
            let current = if path.is_empty() { location } else { path.rsplit('/').next().unwrap_or("").to_owned() };
            app.builder.inline = Some(Inline { kind: InlineKind::Rename, text: current });
        }
        Act::ConfirmInline => {
            let Some(inline) = app.builder.inline.take() else { return };
            let name = inline.text.trim().to_owned();
            if name.is_empty() {
                return;
            }
            let dir = pack_dir(app);
            match inline.kind {
                InlineKind::NewFolder => {
                    app.builder.selected_path = join(&path, &name);
                    run_tree_job(app, "creating folder", move |_| {
                        add_folder(&dir, &location, &path, &name)?;
                        Ok(String::new())
                    });
                }
                InlineKind::Rename if path.is_empty() => {
                    app.builder.selected_location = name.clone();
                    run_tree_job(app, "renaming", move |_| {
                        rename_location(&dir, &location, &name)?;
                        Ok(String::new())
                    });
                }
                InlineKind::Rename => {
                    let parent = path.rsplit_once('/').map_or("", |(p, _)| p).to_owned();
                    app.builder.selected_path = join(&parent, &name);
                    run_tree_job(app, "renaming", move |_| {
                        rename_folder(&dir, &location, &path, &name)?;
                        Ok(String::new())
                    });
                }
            }
        }
        Act::AskDelete => app.builder.confirm_delete = true,
        Act::DeleteFolder => {
            app.builder.confirm_delete = false;
            let dir = pack_dir(app);
            if path.is_empty() {
                // The selection moves to another location once the tree reloads.
                run_tree_job(app, "deleting", move |_| {
                    delete_location(&dir, &location)?;
                    Ok(String::new())
                });
            } else {
                app.builder.selected_path = path.rsplit_once('/').map_or("", |(p, _)| p).to_owned();
                run_tree_job(app, "deleting", move |_| {
                    delete_folder(&dir, &location, &path)?;
                    Ok(String::new())
                });
            }
        }
        Act::AskRemoveFile(name) => app.builder.confirm_file = Some(name),
        Act::RemoveFile(name) => {
            let dir = pack_dir(app);
            app.builder.selected_file = None;
            let file_path = join(&path, &name);
            run_tree_job(app, "removing", move |_| {
                remove_file(&dir, &location, &file_path)?;
                Ok(String::new())
            });
        }
        Act::Preview => {
            if let Some(plan) = app.plan_for(&pack) {
                app.builder.preview = serde_json::to_string_pretty(&plan.manifest).ok();
            }
        }
        Act::StartAddLocation => {
            app.builder.new_location = Some(NewLocation {
                name: String::new(),
                kind: LocationKind::Ask,
                kind_touched: false,
            });
        }
        Act::ConfirmAddLocation => confirm_add_location(app),
        Act::Advanced => {
            app.status = None;
            app.screen = Screen::Builder;
        }
        Act::BuildUpload => {
            save_form_now(app);
            let pending = take_location_edit(app);
            let notes = Some(app.builder.notes.trim().to_owned()).filter(|n| !n.is_empty());
            app.builder.sent = app.plan_for(&pack).map(|p| match &p.state {
                PackState::Live { version } => Some(version.clone()),
                PackState::Modified { published, .. } => Some(published.clone()),
                _ => None,
            });
            let (dir, form, game2, pack2) = (pack_dir(app), app.builder.form.clone(), game.clone(), pack.clone());
            app.job("publishing", move |ctx| {
                if let Some((key, config)) = pending {
                    set_location(&dir, &key, Some(config))?;
                }
                ctx.sign(&[])?;
                // Uploading is what takes a pack out of draft.
                apply_form(ctx, &game2, &pack2, &form, Some(false))?;
                ctx.progress("publishing…");
                let report = banada_admin::publish_with(
                    &PublishOptions {
                        notes,
                        mock: ctx.ws.mock(),
                        site: ctx.ws.site(),
                        base_url: ctx.base_url.clone(),
                        bump: Bump::Patch,
                        only: Some(vec![pack2.clone()]),
                    },
                    &ctx.cache,
                    &|_| {},
                )?;
                ctx.sign(&report.written)?;
                ctx.reload()?;
                ctx.recheck_tunnel();
                Ok(publish_line(ctx, &report))
            });
        }
    }
}

/// Check the "add a place" pop-up and create the location. Mistakes are
/// reported right away, keeping the pop-up open to fix them.
fn confirm_add_location(app: &mut App) {
    let Some(new) = &app.builder.new_location else { return };
    let name = new.name.trim().to_owned();
    let kind = new.kind;
    if name.is_empty() {
        return;
    }
    if !is_location_key(&name) {
        app.status = Some((
            format!("`{name}` can't be a location name: use a plain folder name (no slashes or characters Windows doesn't allow)"),
            true,
        ));
        return;
    }
    let taken = app
        .builder
        .tree
        .as_ref()
        .is_some_and(|t| t.locations.iter().any(|n| n.name.eq_ignore_ascii_case(&name)));
    if taken {
        app.status = Some((format!("there is already a location called {name}"), true));
        return;
    }
    app.builder.new_location = None;
    app.builder.selected_location = name.clone();
    app.builder.selected_path.clear();
    // When the name already implies the kind, store nothing: pack.json stays
    // small, and a GAME folder keeps using the game's older settings, if any.
    let settings = (kind != default_kind(&name)).then(|| LocationConfig::new(kind));
    let dir = pack_dir(app);
    run_tree_job(app, "adding location", move |_| {
        add_location(&dir, &name, settings)?;
        Ok(String::new())
    });
}

fn pack_dir(app: &App) -> PathBuf {
    app.ws
        .as_ref()
        .map(|ws| ws.mock().join(&app.builder.game).join(&app.builder.pack))
        .unwrap_or_default()
}

/// Run a job that changes the pack's folders, then refresh the tree and the
/// plan. Unsaved location settings are written first, so the change (a
/// rename, say) can't lose them.
fn run_tree_job(
    app: &mut App,
    label: &str,
    op: impl FnOnce(&crate::worker::Ctx) -> Result<String, banada_admin::AdminError> + Send + 'static,
) {
    let pending = take_location_edit(app);
    let dir = pack_dir(app);
    let (game, pack) = (app.builder.game.clone(), app.builder.pack.clone());
    app.job(label, move |ctx| {
        if let Some((key, config)) = pending {
            set_location(&dir, &key, Some(config))?;
        }
        let message = op(ctx);
        // Refresh even when the operation failed, so the screen shows what is really on disk.
        ctx.send_tree(&game, &pack)?;
        ctx.reload()?;
        message
    });
}

fn add_sources(app: &mut App, sources: Vec<PathBuf>) {
    if sources.is_empty() {
        return;
    }
    let location = app.builder.selected_location.clone();
    if location.is_empty() {
        app.status = Some(("add a location first, then drop the files into it".into(), true));
        return;
    }
    let dir = pack_dir(app);
    let parent = app.builder.selected_path.clone();
    run_tree_job(app, "adding files", move |ctx| {
        let added = add_paths(&dir, &location, &parent, &sources, &|p| {
            ctx.progress(format!("copying {} ({}/{})", p.file, p.copied_files, p.total_files));
        })?;
        Ok(format!("added {}", plural(added.len(), "file")))
    });
}

/// Write the header fields into pack.json, keeping everything else in it
/// (locations included). `draft` changes the draft flag when it is Some.
fn apply_form(
    ctx: &crate::worker::Ctx,
    game: &str,
    pack: &str,
    form: &PackForm,
    draft: Option<bool>,
) -> Result<(), banada_admin::AdminError> {
    let mock = ctx.ws.mock();
    // Read the current file from disk so nothing recorded since the screen
    // last refreshed (like where files came from) is lost.
    let mut config = load_games(&mock)?
        .into_iter()
        .filter(|g| g.slug == game)
        .flat_map(|g| g.packs)
        .find(|p| p.id == pack)
        .map(|p| p.config)
        .unwrap_or_default();
    let nonempty = |s: &str| {
        let s = s.trim();
        (!s.is_empty()).then(|| s.to_owned())
    };
    config.name = nonempty(&form.name);
    config.version = nonempty(&form.version);
    config.requires = nonempty(&form.requires);
    config.description = form.description.clone();
    config.experience = Experience::from(form.experience.clone());
    if let Some(draft) = draft {
        config.draft = draft;
    }
    save_pack(&mock, game, pack, &config)
}

fn save_form_now(app: &mut App) {
    app.builder.saved_form = app.builder.form.clone();
}

/// Save edits shortly after the owner stops typing (no save button here):
/// the location settings first, then the header fields.
fn autosave(app: &mut App, typing: bool) {
    if typing || app.busy.is_some() {
        return;
    }
    if app.builder.location_edit.as_ref().is_some_and(LocationEdit::is_dirty) {
        save_location_edit(app);
        return; // one job at a time; the header waits for the next frame
    }
    let b = &app.builder;
    if !b.form_loaded || b.form == b.saved_form {
        return;
    }
    let (form, game, pack) = (b.form.clone(), b.game.clone(), b.pack.clone());
    app.builder.saved_form = form.clone();
    app.job("saving", move |ctx| {
        apply_form(ctx, &game, &pack, &form, None)?;
        ctx.reload()?;
        Ok(String::new())
    });
}

/// The files of the selected folder or one under it.
fn node_count(app: &App) -> usize {
    app.builder
        .tree
        .as_ref()
        .and_then(|t| find_node(t, &app.builder.selected_location, &app.builder.selected_path))
        .map_or(0, DirNode::file_count)
}
