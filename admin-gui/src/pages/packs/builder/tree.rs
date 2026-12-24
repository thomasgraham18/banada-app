//! "What's in it": the pack's places, folders and files as one list, with the
//! drop zone under it.

use banada_admin::{workspace::DirNode, LocationConfig};
use banada_ui::{
    human_size,
    panes::{self, Btn, Page, Row, Size, AM, CY, ER},
    plural,
    sticker::Sticker,
};
use eframe::egui;

use super::{
    model::{capital, effective_locations, find_node, flatten, kind_name, pack_problems, TreeRow},
    Act,
};
use crate::app::App;

/// Files listed under a folder that isn't the selected one, and in the one
/// that is (a pack can hold thousands).
const SOME: usize = 6;
const MOST: usize = 300;

/// One file's line.
struct FileLine {
    name: String,
    sub: String,
}

fn files_of(tree: &banada_admin::workspace::PackTree, location: &str, path: &str, most: usize) -> (Vec<FileLine>, usize) {
    let Some(node) = find_node(tree, location, path) else { return (Vec::new(), 0) };
    let shown = node
        .files
        .iter()
        .take(most)
        .map(|f| {
            let size = human_size(f.size);
            let sub = f.source.as_ref().map_or_else(|| size.clone(), |s| format!("{size} \u{b7} from {s}"));
            FileLine { name: f.name.clone(), sub }
        })
        .collect();
    (shown, node.files.len().saturating_sub(most))
}

/// What the list calls a place.
fn place_name(key: &str) -> String {
    if key == "GAME" { "The game\u{2019}s folder".to_owned() } else { key.to_owned() }
}

/// `name_of_pack`: the section's head for a download. `screen`: on the pack's
/// own screen, where "Advanced" isn't needed.
pub(crate) fn files(app: &mut App, ui: &mut egui::Ui, p: Page, name_of_pack: &str, screen: bool, acts: &mut Vec<Act>) {
    let k = p.k;
    let busy = app.busy.is_some();
    let download = super::is_download(app);
    let title = if download { name_of_pack } else { "What\u{2019}s in it" };
    let Some(tree) = &app.builder.tree else {
        panes::sec(ui, k, title, "", |ui| {
            if busy {
                panes::loading(ui, k, "Reading the files\u{2026}");
            } else {
                panes::empty(ui, k, Sticker::IglooAsleep, "Can\u{2019}t read this pack\u{2019}s files", "The message above says why.");
                panes::bt(ui, k, |ui| {
                    if panes::btn(ui, k, Btn::Line(CY), "Try again").clicked() {
                        app.builder.pack.clear();
                    }
                });
            }
        });
        return;
    };
    let locations: std::collections::BTreeMap<String, LocationConfig> = effective_locations(app);
    let items: usize = tree.locations.iter().map(DirNode::file_count).sum();
    let size = app.plan_for(&app.builder.pack).map(|p| format!(", {}", human_size(p.bytes))).unwrap_or_default();
    let side = format!("{}{size}", plural(items, "file"));
    let rows = flatten(tree, &locations, &app.builder.collapsed);
    let experience = banada_admin::Experience::from(app.builder.form.experience.clone());
    let problems = pack_problems(tree, &locations, &experience);
    // A download pack has one place for files; naming it says nothing.
    let bare = download && tree.locations.len() == 1;
    let selected = (app.builder.selected_location.clone(), app.builder.selected_path.clone());
    let has_location = !selected.0.is_empty();

    // The count keeps the width it was measured at: a new one is measured afresh.
    ui.push_id(("files", &side), |ui| panes::sec(ui, k, title, &side, |ui| {
        if tree.locations.is_empty() {
            panes::empty(ui, k, Sticker::Sled, "This pack has nowhere to put files yet", "Add a place on your friend\u{2019}s PC: the game folder, Documents, a folder they pick, \u{2026}");
        }
        for row in &rows {
            let here = selected == (row.location.clone(), row.path.clone());
            let inside = if bare { row.depth.saturating_sub(1) } else { row.depth };
            if !(bare && row.path.is_empty()) {
                // Its own id: its buttons keep their widths when rows come and go.
                ui.push_id((&row.location, &row.path), |ui| folder_row(ui, p, row, inside, here, &locations, busy, acts));
            }
            if row.collapsed {
                continue;
            }
            // Files stand under their folder, after its folders.
            let last_of_folder = !rows.iter().any(|r| r.location == row.location && under(&r.path, &row.path));
            if last_of_folder {
                // This folder, then every folder above it that ends here.
                let mut path = row.path.clone();
                loop {
                    let steps = if path.is_empty() { 0 } else { path.split('/').count() };
                    let depth = if bare { steps } else { steps + 1 };
                    let open = selected == (row.location.clone(), path.clone());
                    let (list, more) = files_of(tree, &row.location, &path, if open { MOST } else { SOME });
                    for file in &list {
                        let chosen = open && app.builder.selected_file.as_deref() == Some(file.name.as_str());
                        let line = Row::new(&file.name).sub(&file.sub).plain().thin().dot(CY).indent(depth).on(chosen);
                        let said = format!("Remove {}", file.name);
                        let mut remove = false;
                        let clicked = ui
                            .push_id((&row.location, &path, &file.name), |ui| {
                                line.show_with(ui, k, |ui| {
                                    let how = if busy { Btn::Off } else { Btn::Quiet };
                                    remove = panes::button(ui, k, how, Size::Usual, "Delete", &said).clicked();
                                })
                                .clicked()
                            })
                            .inner;
                        if remove || clicked {
                            acts.push(Act::SelectNode(row.location.clone(), path.clone()));
                            acts.push(if remove { Act::AskRemoveFile(file.name.clone()) } else { Act::SelectFile(file.name.clone()) });
                        }
                    }
                    if more > 0 {
                        let words = format!("and {} more", plural(more, "file"));
                        if Row::new(&words).plain().thin().indent(depth).clickable().show(ui, k).clicked() {
                            acts.push(Act::SelectNode(row.location.clone(), path.clone()));
                        }
                    }
                    if path.is_empty() {
                        break;
                    }
                    let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent).to_owned();
                    // The parent's files wait for its last folder.
                    let siblings: Vec<&TreeRow> = rows
                        .iter()
                        .filter(|r| r.location == row.location && !r.path.is_empty() && r.path.rsplit_once('/').map_or("", |(q, _)| q) == parent)
                        .collect();
                    if siblings.last().is_none_or(|r| r.path != path) {
                        break;
                    }
                    path = parent;
                }
            }
        }
        if has_location {
            let target = drop_words(download, &selected, locations.get(&selected.0));
            if panes::drop_zone(ui, k, Sticker::Sled, "Drop files or folders here", &target).clicked() && !busy {
                acts.push(Act::PickFiles);
            }
        }
        panes::bt(ui, k, |ui| {
            let quiet = if busy { Btn::Off } else { Btn::Quiet };
            if has_location && panes::btn(ui, k, quiet, "New folder").clicked() {
                acts.push(Act::StartNewFolder);
            }
            if !download || tree.locations.is_empty() {
                let words = if tree.locations.is_empty() { "Add a place to install to" } else { "Add another place on their PC" };
                if panes::btn(ui, k, if busy { Btn::Off } else { Btn::Line(CY) }, words).clicked() {
                    acts.push(Act::StartAddLocation);
                }
            }
            if !screen && panes::btn(ui, k, Btn::Quiet, "Advanced").clicked() {
                acts.push(Act::Advanced);
            }
        });
        if download {
            panes::fade(ui, k, "Everything here is saved into the folder your friend picks, keeping these folders.");
        } else {
            panes::fade(ui, k, "Each top folder is a place on your friend\u{2019}s PC. What is inside it is copied there as it is.");
        }
        for problem in &problems {
            panes::gap(ui, k, 6.0);
            let (mark, color) = if problem.is_error() { ("Problem", ER) } else { ("Note", AM) };
            panes::say(ui, k, 14.0, color, &format!("{mark}: {}", problem.text));
        }
    }));
}

/// Is `path` a folder somewhere under `parent`?
fn under(path: &str, parent: &str) -> bool {
    !path.is_empty() && (parent.is_empty() || path.strip_prefix(parent).is_some_and(|rest| rest.starts_with('/')))
}

#[allow(clippy::too_many_arguments)]
fn folder_row(
    ui: &mut egui::Ui,
    p: Page,
    row: &TreeRow,
    depth: usize,
    here: bool,
    locations: &std::collections::BTreeMap<String, LocationConfig>,
    busy: bool,
    acts: &mut Vec<Act>,
) {
    let k = p.k;
    let name = if row.path.is_empty() { place_name(&row.name) } else { row.name.clone() };
    let mut parts = Vec::new();
    if let Some(kind) = &row.kind {
        parts.push(capital(kind));
        if let Some(folder) = locations.get(&row.location).and_then(|l| l.folder.clone().or_else(|| l.path.clone())) {
            parts.push(folder);
        }
    }
    parts.push(plural(row.count, "file"));
    if row.collapsed {
        parts.push("folded".to_owned());
    }
    let sub = parts.join(" \u{b7} ");
    let mut pressed = None;
    let line = Row::new(&name).sub(&sub).sticker(Sticker::PlaceDepot).indent(depth).on(here);
    let line = if row.path.is_empty() { line } else { line.plain() };
    let clicked = line
        .show_with(ui, k, |ui| {
            let how = if busy { Btn::Off } else { Btn::Quiet };
            for (words, said, act) in [
                ("Add files", format!("Add files to {}", row.name), Act::PickFiles),
                ("Rename", format!("Rename {}", row.name), Act::StartRename),
                ("Delete", format!("Delete {}", row.name), Act::AskDelete),
            ] {
                if panes::button(ui, k, how, Size::Usual, words, &said).clicked() {
                    pressed = Some(act);
                }
            }
        })
        .clicked();
    let at = || Act::SelectNode(row.location.clone(), row.path.clone());
    if let Some(act) = pressed {
        acts.push(at());
        acts.push(act);
    } else if clicked {
        // A second click on the selected folder folds or unfolds it.
        acts.push(if here { Act::ToggleNode(row.location.clone(), row.path.clone()) } else { at() });
    }
}

/// Where dropped files go.
fn drop_words(download: bool, selected: &(String, String), config: Option<&LocationConfig>) -> String {
    let (location, path) = selected;
    let windows = path.replace('/', "\\");
    match config.map(|c| c.kind) {
        _ if download && path.is_empty() => "They are saved into the folder your friend picks".to_owned(),
        _ if download => format!("They are saved into {windows}\\ in the folder your friend picks"),
        Some(kind) if path.is_empty() => format!("They go into {location}, the {}, keeping their own folders", kind_name(kind)),
        Some(kind) => format!("They go into {windows}\\ in the {}, keeping their own folders", kind_name(kind)),
        None => String::new(),
    }
}
