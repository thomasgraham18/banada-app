//! The pack builder: the pack's locations and their folders on the left, the
//! selected location's settings and the files in the selected folder on the
//! right, and the build buttons along the bottom.
//!
//! Every top-level folder of a pack is a *location*: a named place on the
//! player's PC (the game folder, Downloads, a folder they pick, ...). Its
//! settings live in pack.json `locations`; a folder without settings gets a
//! kind from its name (`default_kind`).
//!
//! Everything the owner does here is done to real folders inside the
//! workspace's `mock/` directory (copies of the files they add), so the
//! command-line tool and this editor always agree about what a pack contains.

use banada_ui as kit;
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
};

use banada_admin::{
    check_experience, check_locations, default_kind,
    workspace::{
        add_folder, add_location, add_paths, delete_folder, delete_location, load_games, remove_file,
        rename_folder, rename_location, save_pack, set_location, DirNode, PackTree,
    },
    Bump, Experience, GameConfig, LocationConfig, LocationKind, PackConfig, Problem, PublishOptions,
};
use banada_core::manifest::is_location_key;
use eframe::egui::{
    self, text::LayoutJob, Align, Align2, Id, Key, Layout, Margin, Modifiers, RichText, Sense, Stroke,
    TextFormat, Vec2,
};

use crate::{
    app::{chrome, App, Screen},
    server_page::publish_line,
    theme::*,
};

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
    /// `files` (plain downloads). Kept as text for the dropdown.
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

/// The "+ add location" form in the tree panel.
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
    preview: Option<String>,
    location_edit: Option<LocationEdit>,
    new_location: Option<NewLocation>,
    /// The location settings section is folded away.
    settings_hidden: bool,
    /// "Advanced options" are open (mod packs: locations and their settings, requires).
    advanced: bool,
}

/// Is the pack being edited a download (files) pack? Those have no locations
/// to set up: everything goes into the folder the player picks.
pub fn is_download(app: &App) -> bool {
    app.builder.game.eq_ignore_ascii_case(banada_admin::workspace::DOWNLOADS_FOLDER)
        || Experience::from(app.builder.form.experience.clone()) == Experience::Files
}

/// The page a pack belongs to: Downloads or Mods.
pub fn area(app: &App) -> Screen {
    if is_download(app) { Screen::Downloads } else { Screen::Mods }
}

/// Open the builder for one pack.
pub fn open(app: &mut App, game: String, pack: String) {
    app.builder = BuilderState {
        game: game.clone(),
        pack: pack.clone(),
        ..Default::default()
    };
    app.screen = Screen::Builder;
    app.status = None;
    app.job("opening", move |ctx| {
        ctx.send_tree(&game, &pack)?;
        Ok(String::new())
    });
}

/// Leaving the builder: save location edits that were still waiting, and
/// re-read everything for the list pages.
pub fn leave(app: &mut App) {
    save_location_edit(app);
    // Name, version or description typed but not yet autosaved.
    let b = &app.builder;
    if b.form_loaded && b.form != b.saved_form {
        let (form, game, pack) = (b.form.clone(), b.game.clone(), b.pack.clone());
        app.job("saving", move |ctx| {
            apply_form(ctx, &game, &pack, &form, None)?;
            ctx.reload()?;
            Ok(String::new())
        });
    }
    app.builder = BuilderState::default();
    app.reload();
}

// ------------------------------------------------------------- Helpers ---

/// "game folder" -> "Game folder", for labels and dropdowns.
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// How a kind is named in the tree and the kind dropdown.
fn kind_name(kind: LocationKind) -> String {
    match kind {
        LocationKind::Game => "game folder".into(),
        LocationKind::SteamWorkshop => "steam workshop".into(),
        LocationKind::Ask => "picked by player".into(),
        LocationKind::Custom => "custom path".into(),
        LocationKind::Home => "user folder".into(),
        // Documents, Downloads, AppData, ...
        other => other.label().to_lowercase(),
    }
}

/// One line explaining where a kind of location ends up on the player's PC.
fn kind_help(kind: LocationKind) -> String {
    match kind {
        LocationKind::Game => "the game's install folder: found through steam (app id, or the folder name \
                               inside steamapps\\common), otherwise the player picks it"
            .into(),
        LocationKind::SteamWorkshop => "<steam library>\\steamapps\\workshop\\content\\<app id>\\<folder>".into(),
        LocationKind::Ask => "the player picks this folder when installing (it is remembered afterwards)".into(),
        LocationKind::Custom => "a fixed path: C:/Games/Foo, or one starting with a variable like %USERPROFILE%/Foo".into(),
        LocationKind::PrismInstance => "Banada's own Prism Launcher instance (Minecraft packs only)".into(),
        LocationKind::Unknown => "a kind this version of the editor doesn't know".into(),
        other => format!("the player's {} folder (plus the subfolder, if set)", other.label()),
    }
}

/// The value the kind dropdown uses for each kind.
fn kind_key(kind: LocationKind) -> String {
    format!("{kind:?}")
}

/// Label and placeholder of the `folder` field, which means something a
/// little different for each kind.
fn folder_field(kind: LocationKind) -> (&'static str, &'static str) {
    match kind {
        LocationKind::Game => ("Install folder name", "e.g. Skyrim Special Edition"),
        LocationKind::SteamWorkshop => ("Item folder (optional)", "e.g. 2934567891"),
        _ => ("Subfolder (optional)", "e.g. My Games/Skyrim"),
    }
}

/// Store typed text in an optional field: empty means "not set".
fn set_opt(value: &mut Option<String>, text: String) {
    *value = (!text.is_empty()).then_some(text);
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}/{name}")
    }
}

fn find_node<'a>(tree: &'a PackTree, location: &str, path: &str) -> Option<&'a DirNode> {
    let mut node = tree.locations.iter().find(|n| n.name == location)?;
    if !path.is_empty() {
        for part in path.split('/') {
            node = node.dirs.iter().find(|d| d.name == part)?;
        }
    }
    Some(node)
}

/// This pack's pack.json and its game's game.json, as last loaded.
fn disk_configs(app: &App) -> (PackConfig, GameConfig) {
    app.games
        .iter()
        .find(|g| g.slug == app.builder.game)
        .map(|g| {
            let pack = g.packs.iter().find(|p| p.id == app.builder.pack).map(|p| p.config.clone());
            (pack.unwrap_or_default(), g.config.clone())
        })
        .unwrap_or_default()
}

/// The settings every location in the tree really gets, with the unsaved
/// edits of the selected one, so problems show up while typing.
fn effective_locations(app: &App) -> BTreeMap<String, LocationConfig> {
    let Some(tree) = &app.builder.tree else { return BTreeMap::new() };
    let (pack, game) = disk_configs(app);
    tree.locations
        .iter()
        .map(|node| {
            let config = match &app.builder.location_edit {
                Some(e) if e.key == node.name => e.edit.clone(),
                _ => pack.effective_location(&node.name, &game),
            };
            (node.name.clone(), config)
        })
        .collect()
}

/// Everything worth saying about the pack's locations, errors first. Same
/// checks as publishing (`ScannedPack::problems`), run on what is on screen.
fn pack_problems(
    tree: &PackTree,
    locations: &BTreeMap<String, LocationConfig>,
    experience: &Experience,
) -> Vec<Problem> {
    let used: Vec<String> =
        tree.locations.iter().filter(|n| n.file_count() > 0).map(|n| n.name.clone()).collect();
    let mut problems = check_locations(locations, &used);
    problems.extend(check_experience(experience, locations, &used));
    if used.is_empty() {
        problems.push(Problem {
            severity: banada_admin::Severity::Warning,
            text: "the pack has no files yet, so installing it does nothing".into(),
        });
    }
    problems.sort_by_key(|p| std::cmp::Reverse(p.severity));
    problems
}

struct TreeRow {
    location: String,
    path: String,
    text: String,
    /// The kind, shown after the name on location rows only.
    kind: Option<String>,
    count: usize,
    has_children: bool,
}

/// The tree as a flat list of rows (what is currently visible): each
/// location, then its folders unless it is collapsed.
fn flatten(
    tree: &PackTree,
    locations: &BTreeMap<String, LocationConfig>,
    collapsed: &HashSet<(String, String)>,
) -> Vec<TreeRow> {
    fn children(
        node: &DirNode,
        location: &str,
        path: &str,
        ancestors: &mut Vec<bool>,
        collapsed: &HashSet<(String, String)>,
        rows: &mut Vec<TreeRow>,
    ) {
        let n = node.dirs.len();
        for (i, child) in node.dirs.iter().enumerate() {
            let last = i + 1 == n;
            let child_path = join(path, &child.name);
            // "│ " for an ancestor that has more siblings below, blanks otherwise.
            let mut prefix: String = ancestors.iter().map(|l| if *l { "  " } else { "│ " }).collect();
            prefix.push_str(if last { "└─ " } else { "├─ " });
            rows.push(TreeRow {
                location: location.to_owned(),
                path: child_path.clone(),
                text: format!("{prefix}{}/", child.name),
                kind: None,
                count: child.file_count(),
                has_children: !child.dirs.is_empty(),
            });
            if !collapsed.contains(&(location.to_owned(), child_path.clone())) {
                ancestors.push(last);
                children(child, location, &child_path, ancestors, collapsed, rows);
                ancestors.pop();
            }
        }
    }

    let mut rows = Vec::new();
    for node in &tree.locations {
        let is_collapsed = collapsed.contains(&(node.name.clone(), String::new()));
        let arrow = if node.dirs.is_empty() {
            " "
        } else if is_collapsed {
            "▸"
        } else {
            "▾"
        };
        let kind = locations.get(&node.name).map_or_else(|| default_kind(&node.name), |l| l.kind);
        rows.push(TreeRow {
            location: node.name.clone(),
            path: String::new(),
            text: format!("{arrow} {}", node.name),
            kind: Some(kind_name(kind)),
            count: node.file_count(),
            has_children: !node.dirs.is_empty(),
        });
        if !is_collapsed {
            children(node, &node.name, "", &mut Vec::new(), collapsed, &mut rows);
        }
    }
    rows
}

/// What the owner did this frame.
enum Act {
    Back,
    SelectNode(String, String),
    ToggleNode(String, String),
    PickFiles,
    AddPaths(Vec<PathBuf>),
    StartNewFolder,
    StartRename,
    CancelInline,
    ConfirmInline,
    AskDelete,
    CancelDelete,
    DeleteFolder,
    RemoveFile(String),
    SelectFile(String),
    Preview,
    StartAddLocation,
    CancelAddLocation,
    ConfirmAddLocation,
    BuildUpload,
    ToggleAdvanced,
}

// ---------------------------------------------------------------- Draw ---

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let mut act: Option<Act> = None;
    let busy = app.busy.is_some();
    let ctx = ui.ctx().clone();

    // Load the header fields once the pack shows up in the loaded data.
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

    let locations = effective_locations(app);
    let experience = Experience::from(app.builder.form.experience.clone());
    let problems =
        app.builder.tree.as_ref().map(|t| pack_problems(t, &locations, &experience)).unwrap_or_default();
    let first_error = problems.iter().find(|p| p.is_error()).map(|p| p.text.clone());
    let selected_kind = locations.get(&app.builder.selected_location).map(|l| l.kind);

    // ---- navigation and status bar, like every page
    let download = is_download(app);
    let advanced = app.builder.advanced && !download;
    chrome(ui, app, area(app));

    // ---- build bar (sits just above the status bar)
    let plan = app.plan_for(&app.builder.pack).cloned();
    let (folders, items) = app.builder.tree.as_ref().map_or((0, 0), |t| {
        (
            t.locations.iter().map(|n| 1 + n.dir_count()).sum::<usize>(),
            t.locations.iter().map(DirNode::file_count).sum::<usize>(),
        )
    });
    // Only errors stop a build; warnings are just shown.
    let can_build = !busy && first_error.is_none();
    egui::Panel::bottom("build")
        .exact_size(62.0)
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin::symmetric(24, 0)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                // The buttons get a fixed share on the right; the summary and
                // message on the left use the rest and are cut off if too long.
                let left_width = (ui.available_width() - 480.0).max(120.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(left_width, ui.available_height()),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(left_width);
                        let _ = folders;
                        ui.label(RichText::new(plural(items, "file")).font(bold(13.0)));
                        let target = match &plan {
                            Some(p) => format!("version {} · {}", p.manifest.version, human_size(p.bytes)),
                            None => String::new(),
                        };
                        ui.label(RichText::new(target).color(kit::pal::muted()));
                        if let Some(text) = &app.progress {
                            ui.add(egui::Label::new(RichText::new(text).color(kit::pal::text_body())).truncate());
                        } else if let Some((text, is_error)) = &app.status {
                            let color = if *is_error { kit::pal::error() } else { kit::pal::mint() };
                            ui.add(egui::Label::new(RichText::new(text).color(color)).truncate())
                                .on_hover_text(text);
                        } else if let Some(error) = &first_error {
                            // Say up front why the build buttons are off.
                            let text = format!("Can't publish yet: {error}");
                            ui.add(egui::Label::new(RichText::new(&text).color(kit::pal::error())).truncate())
                                .on_hover_text(text);
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, "Publish", can_build) {
                        act = Some(Act::BuildUpload);
                    }
                    if link(ui, "View manifest", kit::pal::muted(), plan.is_some()) {
                        act = Some(Act::Preview);
                    }
                    if busy {
                        ui.spinner();
                    }
                });
            });
        });

    // ---- header fields
    let others: Vec<String> = app
        .games
        .iter()
        .filter(|g| g.slug == app.builder.game)
        .flat_map(|g| g.packs.iter().map(|p| p.id.clone()))
        .filter(|id| *id != app.builder.pack)
        .collect();
    let version_hint = plan.as_ref().map(|p| p.manifest.version.clone()).unwrap_or_default();
    let pack_id = app.builder.pack.clone();
    let back_label = if download { "← Downloads" } else { "← Mods & files" };
    egui::Panel::top("fields")
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 25, right: 25, top: 18, bottom: 14 }))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if link(ui, back_label, kit::pal::muted(), true) {
                    act = Some(Act::Back);
                }
            });
            ui.add_space(6.0);
            let total = ui.available_width();
            let gap = 16.0;
            let cols = if advanced { 4.0 } else { 3.0 };
            let widths = [total * 0.24, total * 0.14, total * 0.16];
            let last = total - widths[0] - widths[1] - if advanced { widths[2] } else { 0.0 } - gap * cols;
            let form = &mut app.builder.form;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                column(ui, widths[0], |ui| {
                    field_label(ui, "Name");
                    text_field_hint(ui, &mut form.name, true, &pack_id);
                });
                column(ui, widths[1], |ui| {
                    field_label(ui, "Version");
                    ui.add(
                        egui::TextEdit::singleline(&mut form.version)
                            .desired_width(ui.available_width())
                            .hint_text(RichText::new(format!("auto ({version_hint})")).color(kit::pal::muted()))
                            .margin(Margin::symmetric(14, 11)),
                    );
                });
                if advanced {
                    column(ui, widths[2], |ui| {
                        field_label(ui, "Needs pack");
                        let mut choices = vec![(String::new(), "Nothing".to_owned())];
                        choices.extend(others.iter().map(|id| (id.clone(), id.clone())));
                        let label = if form.requires.is_empty() { "Nothing".to_owned() } else { form.requires.clone() };
                        dropdown(ui, "requires", &label, &choices, &mut form.requires);
                    });
                }
                column(ui, last, |ui| {
                    field_label(ui, "Description");
                    text_field(ui, &mut form.description, true);
                });
            });
        });

    // ---- location tree (left)
    let rows = app
        .builder
        .tree
        .as_ref()
        .map(|t| flatten(t, &locations, &app.builder.collapsed))
        .unwrap_or_default()
        .into_iter()
        // Download packs have one place for files; its kind says nothing new.
        .map(|mut row| {
            if download {
                row.kind = None;
            }
            row
        })
        .collect::<Vec<_>>();
    let has_location = !app.builder.selected_location.is_empty();
    egui::Panel::left("tree")
        .exact_size(320.0)
        .resizable(false)
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 0, right: 0, top: 16, bottom: 12 }))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(RichText::new("Files").font(bold(14.0)).color(kit::pal::text()));
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ui.add_space(8.0);
                    if link(ui, "+ New folder", ACCENT, !busy && has_location) {
                        act = Some(Act::StartNewFolder);
                    }
                });
            });
            ui.add_space(14.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            // Leave room below the list for "+ add location" (or its form) and the note.
            let reserve = if app.builder.new_location.is_some() { 300.0 } else { 130.0 };
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height((ui.available_height() - reserve).max(80.0))
                .show(ui, |ui| {
                    for row in &rows {
                        let selected =
                            row.location == app.builder.selected_location && row.path == app.builder.selected_path;
                        if draw_tree_row(ui, row, selected) {
                            // A second click on the selected folder folds or unfolds it.
                            act = Some(if selected && row.has_children {
                                Act::ToggleNode(row.location.clone(), row.path.clone())
                            } else {
                                Act::SelectNode(row.location.clone(), row.path.clone())
                            });
                        }
                    }
                });
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.set_width(288.0);
                    match &mut app.builder.new_location {
                        Some(new) if advanced => draw_new_location(ui, new, &mut act),
                        _ if advanced && link(ui, "+ Add a place to install to", ACCENT, !busy) => {
                            act = Some(Act::StartAddLocation);
                        }
                        _ => {}
                    }
                    ui.add_space(14.0);
                    let note = if download {
                        "Everything here is saved into the folder your friend picks, keeping these folders."
                    } else {
                        "Each top-level folder is a place on your friend's PC (the game folder, Documents, …). \
                         Folders inside it are copied there as they are."
                    };
                    ui.label(RichText::new(note).color(kit::pal::muted()));
                    if !download {
                        ui.add_space(10.0);
                        let label = if advanced { "Hide advanced options" } else { "Advanced options" };
                        if link(ui, label, ACCENT, true) {
                            act = Some(Act::ToggleAdvanced);
                        }
                    }
                });
            });
        });

    // ---- settings and files of the selection (right)
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 44, right: 44, top: 24, bottom: 16 }))
        .show(ui, |ui| {
            draw_files(ui, app, selected_kind, &problems, busy, advanced, &mut act);
        });

    // ---- preview window
    if app.builder.preview.is_some() {
        let mut open = true;
        let mut text = app.builder.preview.clone().unwrap_or_default();
        egui::Window::new("manifest preview")
            .open(&mut open)
            .default_size([640.0, 480.0])
            .collapsible(false)
            .show(&ctx, |ui| {
                egui::ScrollArea::both().show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut text).font(regular(12.0)).desired_width(f32::INFINITY).interactive(false));
                });
            });
        if !open {
            app.builder.preview = None;
        }
    }

    // ---- dropped files and shortcuts
    let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
    if !dropped.is_empty() && !busy {
        act = Some(Act::AddPaths(dropped));
    }
    let typing = ctx.egui_wants_keyboard_input();
    let (new_folder, add_files, delete) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::N),
            i.consume_key(Modifiers::COMMAND, Key::O),
            !typing && i.consume_key(Modifiers::NONE, Key::Delete),
        )
    });
    if !busy {
        if new_folder {
            act = Some(Act::StartNewFolder);
        }
        if add_files {
            act = Some(Act::PickFiles);
        }
        if delete {
            if let Some(name) = app.builder.selected_file.clone() {
                act = Some(Act::RemoveFile(name));
            }
        }
    }

    if let Some(act) = act {
        perform(app, act);
    }
    autosave(app, typing);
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

/// One clickable row of the tree. Returns true when clicked.
fn draw_tree_row(ui: &mut egui::Ui, row: &TreeRow, selected: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &row.text));
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 0.0, SEL_BG);
    } else if response.hovered() {
        p.rect_filled(rect, 0.0, HOVER_BG);
    }
    let y = rect.center().y;
    // Keep the name and kind clear of the file count on the right.
    let clipped = p.with_clip_rect(egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - 44.0, rect.bottom())));
    let name = clipped.text(
        egui::pos2(rect.left() + 16.0, y),
        Align2::LEFT_CENTER,
        &row.text,
        if selected { mono_bold(13.0) } else { mono(13.0) },
        if selected { ACCENT } else { kit::pal::text() },
    );
    if let Some(kind) = &row.kind {
        paint_text(&clipped, egui::pos2(name.right(), y), Align2::LEFT_CENTER, format!(" · {kind}"), regular(12.0), kit::pal::muted());
    }
    paint_text(p, egui::pos2(rect.right() - 16.0, y), Align2::RIGHT_CENTER, row.count, regular(13.0), kit::pal::muted());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}

/// The "+ add location" form: a name, and a kind guessed from the name
/// until the owner picks one.
fn draw_new_location(ui: &mut egui::Ui, new: &mut NewLocation, act: &mut Option<Act>) {
    field_label(ui, "Name");
    let response = ui.add(
        egui::TextEdit::singleline(&mut new.name)
            .id(Id::unique("new-location-name"))
            .desired_width(ui.available_width())
            .hint_text(RichText::new("e.g. Downloads, Tool").color(kit::pal::muted()))
            .margin(Margin::symmetric(14, 11)),
    );
    if response.changed() && !new.kind_touched {
        new.kind = default_kind(new.name.trim());
    }
    let enter = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    field_label(ui, "Type of place");
    let mut key = kind_key(new.kind);
    if dropdown(ui, "new-location-kind", &capital(&kind_name(new.kind)), &kind_choices(), &mut key) {
        if let Some(kind) = LocationKind::ALL.iter().find(|k| kind_key(**k) == key) {
            new.kind = *kind;
            new.kind_touched = true;
        }
    }
    ui.horizontal(|ui| {
        if link(ui, "Add", ACCENT, !new.name.trim().is_empty()) || enter {
            *act = Some(Act::ConfirmAddLocation);
        }
        if link(ui, "Cancel", kit::pal::muted(), true) || ui.input(|i| i.key_pressed(Key::Escape)) {
            *act = Some(Act::CancelAddLocation);
        }
    });
}

/// (value, label) for every kind, in menu order.
fn kind_choices() -> Vec<(String, String)> {
    LocationKind::ALL.iter().map(|k| (kind_key(*k), capital(&kind_name(*k)))).collect()
}

/// A fixed-width column holding one labelled field.
fn column(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 6.0;
        add(ui);
    });
}

/// A text field for an optional setting (left empty = not set).
fn opt_field(ui: &mut egui::Ui, value: &mut Option<String>, hint: &str) {
    let mut text = value.clone().unwrap_or_default();
    if text_field_hint(ui, &mut text, true, hint).changed() {
        set_opt(value, text);
    }
}

/// The selected location's settings: a kind, then only the fields that kind
/// uses. Changes are saved by `autosave`.
fn draw_location_settings(ui: &mut egui::Ui, edit: &mut LocationEdit, hidden: &mut bool) {
    banada_ui::card(ui, |ui| location_settings_body(ui, edit, hidden));
    ui.add_space(12.0);
}

fn location_settings_body(ui: &mut egui::Ui, edit: &mut LocationEdit, hidden: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Where {} goes", edit.key)).font(bold(14.0)).color(kit::pal::text()));
        banada_ui::badge(ui, &capital(&kind_name(edit.edit.kind)), banada_ui::Tone::Accent);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if link(ui, if *hidden { "Show" } else { "Hide" }, kit::pal::muted(), true) {
                *hidden = !*hidden;
            }
        });
    });
    if *hidden {
        return;
    }
    ui.add_space(10.0);
    let l = &mut edit.edit;
    // Up to four fields share one row (wrapping on narrow windows);
    // the picker hint, being a sentence, gets a row of its own.
    let fields = 2 + usize::from(l.uses_app_id()) + usize::from(l.uses_folder()) + usize::from(l.uses_path());
    let gap = 12.0;
    let total = ui.available_width();
    let per_row = (((total + gap) / (170.0 + gap)).floor() as usize).clamp(1, fields);
    let width = (total - gap * (per_row - 1) as f32) / per_row as f32;
    // Top-aligned, so the fields line up even when a label wraps.
    ui.with_layout(Layout::left_to_right(Align::Min).with_main_wrap(true), |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, 10.0);
        column(ui, width, |ui| {
            field_label(ui, "Type of place");
            let mut key = kind_key(l.kind);
            if dropdown(ui, "location-kind", &capital(&kind_name(l.kind)), &kind_choices(), &mut key) {
                if let Some(kind) = LocationKind::ALL.iter().find(|k| kind_key(**k) == key) {
                    l.kind = *kind;
                }
            }
        });
        if l.uses_app_id() {
            column(ui, width, |ui| {
                let label = if l.kind == LocationKind::SteamWorkshop { "Steam app id" } else { "Steam app id (optional)" };
                field_label(ui, label);
                opt_field(ui, &mut l.steam_app_id, "e.g. 489830");
            });
        }
        if l.uses_folder() {
            let (label, hint) = folder_field(l.kind);
            column(ui, width, |ui| {
                field_label(ui, label);
                opt_field(ui, &mut l.folder, hint);
            });
        }
        if l.uses_path() {
            column(ui, width, |ui| {
                field_label(ui, "Path");
                opt_field(ui, &mut l.path, "e.g. %USERPROFILE%/Foo");
            });
        }
        column(ui, width, |ui| {
            field_label(ui, "File that proves it's the right folder (optional)");
            opt_field(ui, &mut l.verify_file, "e.g. SkyrimSE.exe");
        });
    });
    if l.uses_hint() {
        ui.add_space(8.0);
        field_label(ui, "Hint when your friend picks the folder (optional)");
        opt_field(ui, &mut l.hint, "e.g. Pick the folder MO2 is in");
    }
    ui.add_space(6.0);
    ui.label(RichText::new(capital(&kind_help(l.kind))).font(regular(12.0)).color(kit::pal::muted()));
}

fn draw_files(
    ui: &mut egui::Ui,
    app: &mut App,
    kind: Option<LocationKind>,
    problems: &[Problem],
    busy: bool,
    advanced: bool,
    act: &mut Option<Act>,
) {
    let location = app.builder.selected_location.clone();
    let path = app.builder.selected_path.clone();
    let selected_file = app.builder.selected_file.clone();
    let is_location = path.is_empty();

    if location.is_empty() {
        // A new pack: nothing to show until it has somewhere to put files.
        ui.label(RichText::new("This pack has nowhere to put files yet").font(bold(20.0)).color(kit::pal::text()));
        ui.add_space(10.0);
        ui.label(
            RichText::new("Add a place on your friend's PC: the game folder, Documents, a folder they pick, …")
                .color(kit::pal::muted()),
        );
        ui.add_space(10.0);
        if link(ui, "+ Add a place to install to", ACCENT, !busy) {
            *act = Some(Act::StartAddLocation);
        }
        return;
    }

    // Heading: <GAME>\Data\SKSE\Plugins\
    let mut job = LayoutJob::default();
    let heading = |color, bold_font: bool| TextFormat {
        font_id: if bold_font { bold(20.0) } else { regular(20.0) },
        color,
        ..Default::default()
    };
    let place = if is_download(app) { "Your friend's folder".to_owned() } else { format!("<{location}>") };
    job.append(&place, 0.0, heading(kit::pal::muted(), false));
    let rest = if is_location { "\\".to_owned() } else { format!("\\{}\\", path.replace('/', "\\")) };
    job.append(&rest, 0.0, heading(kit::pal::text(), true));
    ui.horizontal(|ui| {
        ui.label(job);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // On a location row these rename or delete the whole location.
            // Renaming or deleting a whole location is an advanced change.
            if !is_location || advanced {
                if link(ui, "Delete", kit::pal::muted(), !busy) {
                    *act = Some(Act::AskDelete);
                }
                if link(ui, "Rename", kit::pal::muted(), !busy) {
                    *act = Some(Act::StartRename);
                }
            }
            if link(ui, "+ Add files", ACCENT, !busy) {
                *act = Some(Act::PickFiles);
            }
        });
    });
    ui.add_space(12.0);

    // Inline editors: new folder / rename / delete confirmation.
    if let Some(inline) = &mut app.builder.inline {
        ui.horizontal(|ui| {
            let label = match inline.kind {
                InlineKind::NewFolder => "new folder name",
                InlineKind::Rename if is_location => "new location name",
                InlineKind::Rename => "new name",
            };
            ui.label(RichText::new(label).color(kit::pal::muted()));
            let response = ui.add(
                egui::TextEdit::singleline(&mut inline.text)
                    .id(Id::unique("inline-name"))
                    .desired_width(260.0)
                    .margin(Margin::symmetric(14, 11)),
            );
            if !response.has_focus() && !response.lost_focus() {
                response.request_focus();
            }
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if link(ui, "OK", ACCENT, true) || enter {
                *act = Some(Act::ConfirmInline);
            }
            if link(ui, "Cancel", kit::pal::muted(), true) || ui.input(|i| i.key_pressed(Key::Escape)) {
                *act = Some(Act::CancelInline);
            }
        });
        ui.add_space(12.0);
    }
    if app.builder.confirm_delete {
        let count = app
            .builder
            .tree
            .as_ref()
            .and_then(|t| find_node(t, &location, &path))
            .map_or(0, DirNode::file_count);
        let what = if is_location {
            format!("delete the location {location}, its settings and its {}?", plural(count, "file"))
        } else {
            format!("delete this folder and its {}?", plural(count, "file"))
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{what} (your original files are not touched)")).color(kit::pal::amber()));
            if link(ui, "Yes, delete", ACCENT, true) {
                *act = Some(Act::DeleteFolder);
            }
            if link(ui, "Keep", kit::pal::muted(), true) {
                *act = Some(Act::CancelDelete);
            }
        });
        ui.add_space(12.0);
    }

    // The location's settings, then what's wrong with the pack (if anything).
    if advanced {
        if let Some(edit) = &mut app.builder.location_edit {
            draw_location_settings(ui, edit, &mut app.builder.settings_hidden);
        }
    }
    if !problems.is_empty() {
        ui.add_space(8.0);
        for p in problems {
            let (mark, color) = if p.is_error() { ("Problem", kit::pal::error()) } else { ("Note", kit::pal::amber()) };
            ui.label(RichText::new(format!("{mark}: {}", p.text)).font(regular(12.0)).color(color));
        }
    }
    ui.add_space(18.0);

    // The files table.
    let files: Vec<(String, u64, Option<String>)> = app
        .builder
        .tree
        .as_ref()
        .and_then(|t| find_node(t, &location, &path))
        .map(|n| n.files.iter().map(|f| (f.name.clone(), f.size, f.source.clone())).collect())
        .unwrap_or_default();
    let width = ui.available_width();
    if !files.is_empty() {
        egui::Frame::new().stroke(Stroke::new(1.0, LINE)).inner_margin(0).show(ui, |ui| {
            ui.set_width(width - 2.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let (hdr, _) = ui.allocate_exact_size(Vec2::new(width - 2.0, 38.0), Sense::hover());
            let y = hdr.center().y;
            paint_text(ui.painter(), egui::pos2(hdr.left() + 24.0, y), Align2::LEFT_CENTER, "name", regular(13.0), kit::pal::muted());
            paint_text(ui.painter(), egui::pos2(hdr.left() + width * 0.49, y), Align2::LEFT_CENTER, "added from", regular(13.0), kit::pal::muted());
            ui.painter().hline(hdr.x_range(), hdr.bottom(), Stroke::new(1.0, LINE));
            for (i, (name, size, source)) in files.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(Vec2::new(width - 2.0, 41.0), Sense::click());
                let selected = selected_file.as_deref() == Some(name.as_str());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
                let y = rect.center().y;
                let p = ui.painter();
                if selected {
                    p.rect_filled(rect, 0.0, SEL_BG);
                } else if response.hovered() {
                    p.rect_filled(rect, 0.0, HOVER_BG);
                }
                if i + 1 < files.len() {
                    p.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, ROW_LINE));
                }
                paint_text(p, egui::pos2(rect.left() + 24.0, y), Align2::LEFT_CENTER, format!("· {name}"), bold(13.0), if selected { ACCENT } else { kit::pal::text() });
                let from = source.clone().unwrap_or_else(|| human_size(*size));
                // Long source paths are cut off before the × instead of running over it.
                let clip = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + width * 0.49, rect.top()),
                    egui::pos2(rect.right() - 52.0, rect.bottom()),
                );
                paint_text(&p.with_clip_rect(clip), egui::pos2(clip.left(), y), Align2::LEFT_CENTER, from, regular(13.0), kit::pal::muted());
                // The × at the right removes just this file.
                let x_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - 24.0, y), Vec2::splat(28.0));
                let x_response = ui.interact(x_rect, ui.scope_id().with(("rm", name)), Sense::click());
                x_response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !busy, format!("Remove {name}")));
                let color = if x_response.hovered() { kit::pal::error() } else { kit::pal::muted() };
                paint_text(ui.painter(), x_rect.center(), Align2::CENTER_CENTER, "×", regular(14.0), color);
                if x_response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if x_response.clicked() && !busy {
                    *act = Some(Act::RemoveFile(name.clone()));
                } else if response.clicked() {
                    *act = Some(Act::SelectFile(name.clone()));
                }
            }
        });
        ui.add_space(24.0);
    }

    // The drop zone fills the rest of the space.
    let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let height = ui.available_height().max(140.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Drop files or folders here"));
    dashed_rect(ui.painter(), rect, if hovering || response.hovered() { ACCENT } else { LINE });
    if hovering {
        ui.painter().rect_filled(rect, 0.0, SEL_BG.gamma_multiply(0.6));
    }
    let center = rect.center();
    paint_text(ui.painter(), center - Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, "Drop files or folders here", bold(14.0), kit::pal::text());
    let target = match kind {
        _ if is_download(app) && is_location => "→ saved into the folder your friend picks".to_owned(),
        _ if is_download(app) => format!("→ saved into {}\\ in the folder your friend picks", path.replace('/', "\\")),
        Some(kind) if is_location => format!("→ goes into the {}", kind_name(kind)),
        Some(kind) => format!("→ goes into {}\\ in the {}", path.replace('/', "\\"), kind_name(kind)),
        None => String::new(),
    };
    paint_text(ui.painter(), center + Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, target, regular(13.0), kit::pal::muted());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.clicked() && !busy {
        *act = Some(Act::PickFiles);
    }
}

// ------------------------------------------------------------- Actions ---

fn perform(app: &mut App, act: Act) {
    let game = app.builder.game.clone();
    let pack = app.builder.pack.clone();
    let location = app.builder.selected_location.clone();
    let path = app.builder.selected_path.clone();

    match act {
        Act::Back => {
            let to = area(app);
            app.go(to);
        }
        Act::SelectNode(l, p) => {
            app.builder.selected_location = l;
            app.builder.selected_path = p;
            app.builder.selected_file = None;
            app.builder.inline = None;
            app.builder.confirm_delete = false;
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
            app.builder.new_location = None;
            app.builder.confirm_delete = false;
        }
        Act::StartRename => {
            let current = if path.is_empty() { location } else { path.rsplit('/').next().unwrap_or("").to_owned() };
            app.builder.inline = Some(Inline { kind: InlineKind::Rename, text: current });
            app.builder.new_location = None;
            app.builder.confirm_delete = false;
        }
        Act::CancelInline => app.builder.inline = None,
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
        Act::AskDelete => {
            app.builder.confirm_delete = true;
            app.builder.inline = None;
        }
        Act::CancelDelete => app.builder.confirm_delete = false,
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
            app.builder.inline = None;
            app.builder.confirm_delete = false;
        }
        Act::CancelAddLocation => app.builder.new_location = None,
        Act::ConfirmAddLocation => confirm_add_location(app),
        Act::ToggleAdvanced => app.builder.advanced = !app.builder.advanced,
        Act::BuildUpload => {
            save_form_now(app);
            let pending = take_location_edit(app);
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
                        notes: None,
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

/// Check the "+ add location" form and create the location. Mistakes are
/// reported right away, keeping the form open to fix them.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, dirs: Vec<DirNode>, files: usize) -> DirNode {
        DirNode {
            name: name.into(),
            dirs,
            files: (0..files)
                .map(|i| banada_admin::FileItem { name: format!("f{i}"), size: 1, source: None })
                .collect(),
        }
    }

    #[test]
    fn every_kind_has_a_name_and_a_menu_entry() {
        assert_eq!(kind_name(LocationKind::Ask), "picked by player");
        assert_eq!(kind_name(LocationKind::Downloads), "downloads");
        let choices = kind_choices();
        assert_eq!(choices.len(), LocationKind::ALL.len());
        // Every dropdown value maps back to its kind.
        for kind in LocationKind::ALL {
            assert!(!kind_name(kind).is_empty() && !kind_help(kind).is_empty());
            assert_eq!(choices.iter().filter(|(k, _)| *k == kind_key(kind)).count(), 1);
        }
    }

    #[test]
    fn empty_text_means_not_set() {
        let mut value = Some("SkyrimSE.exe".to_owned());
        set_opt(&mut value, String::new());
        assert_eq!(value, None);
        // Typed text is kept exactly (spaces too) so typing isn't disturbed.
        set_opt(&mut value, "My Games ".into());
        assert_eq!(value.as_deref(), Some("My Games "));
    }

    #[test]
    fn tree_lists_locations_with_their_kinds() {
        let tree = PackTree {
            locations: vec![
                node("Downloads", vec![], 1),
                node("GAME", vec![node("Data", vec![node("SKSE", vec![], 2)], 0)], 0),
                node("Tool", vec![], 0),
            ],
        };
        // Tool has no settings, so its name decides: the player picks it.
        let locations = BTreeMap::from([("GAME".to_owned(), LocationConfig::new(LocationKind::Game))]);
        let rows = flatten(&tree, &locations, &HashSet::new());
        let shown: Vec<(&str, Option<&str>)> = rows.iter().map(|r| (r.text.as_str(), r.kind.as_deref())).collect();
        assert_eq!(
            shown,
            [
                ("  Downloads", Some("downloads")),
                ("▾ GAME", Some("game folder")),
                ("└─ Data/", None),
                ("  └─ SKSE/", None),
                ("  Tool", Some("picked by player")),
            ]
        );
        assert_eq!((rows[1].count, rows[3].path.as_str()), (2, "Data/SKSE"));

        // Collapsing GAME hides its folders.
        let collapsed = HashSet::from([("GAME".to_owned(), String::new())]);
        assert_eq!(flatten(&tree, &locations, &collapsed).len(), 3);
        assert!(find_node(&tree, "GAME", "Data/SKSE").is_some());
        assert!(find_node(&tree, "GAME", "Data/Nope").is_none());
    }

    #[test]
    fn only_errors_block_and_errors_come_first() {
        let tree = PackTree { locations: vec![node("GAME", vec![], 1), node("Workshop", vec![], 0)] };
        let locations = BTreeMap::from([
            // A game folder with no way to find it: a warning (players pick it).
            ("GAME".to_owned(), LocationConfig::new(LocationKind::Game)),
            // The workshop without an app id can't work: an error.
            ("Workshop".to_owned(), LocationConfig::new(LocationKind::SteamWorkshop)),
        ]);
        let problems = pack_problems(&tree, &locations, &Experience::Mods);
        assert_eq!(problems.iter().map(Problem::is_error).collect::<Vec<_>>(), [true, false]);

        // Fixing the error leaves just the warning, which doesn't block.
        let mut fixed = locations.clone();
        fixed.get_mut("Workshop").unwrap().steam_app_id = Some("489830".into());
        let problems = pack_problems(&tree, &fixed, &Experience::Mods);
        assert!(problems.len() == 1 && !problems[0].is_error());

        // An empty pack is fine too, with a warning.
        let empty = PackTree { locations: vec![] };
        let problems = pack_problems(&empty, &BTreeMap::new(), &Experience::Mods);
        assert!(problems.len() == 1 && !problems[0].is_error());
    }
}
