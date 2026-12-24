//! What a pack's folders and places are, in words: the kinds of place, the
//! tree as a flat list of rows and what publishing would say about it. No
//! drawing.

use std::collections::{BTreeMap, HashSet};

use banada_admin::{
    check_experience, check_locations, default_kind,
    workspace::{DirNode, PackTree},
    Experience, GameConfig, LocationConfig, LocationKind, PackConfig, Problem,
};

use crate::app::App;

/// "game folder" -> "Game folder", for labels and dropdowns.
pub(crate) fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// How a kind is named in the tree and the kind dropdown.
pub(crate) fn kind_name(kind: LocationKind) -> String {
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
pub(crate) fn kind_help(kind: LocationKind) -> String {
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
pub(crate) fn kind_key(kind: LocationKind) -> String {
    format!("{kind:?}")
}

/// Label and placeholder of the `folder` field, which means something a
/// little different for each kind.
pub(crate) fn folder_field(kind: LocationKind) -> (&'static str, &'static str) {
    match kind {
        LocationKind::Game => ("Install folder name", "e.g. Skyrim Special Edition"),
        LocationKind::SteamWorkshop => ("Item folder (optional)", "e.g. 2934567891"),
        _ => ("Subfolder (optional)", "e.g. My Games/Skyrim"),
    }
}

/// Store typed text in an optional field: empty means "not set".
pub(crate) fn set_opt(value: &mut Option<String>, text: String) {
    *value = (!text.is_empty()).then_some(text);
}

pub(crate) fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}/{name}")
    }
}

pub(crate) fn find_node<'a>(tree: &'a PackTree, location: &str, path: &str) -> Option<&'a DirNode> {
    let mut node = tree.locations.iter().find(|n| n.name == location)?;
    if !path.is_empty() {
        for part in path.split('/') {
            node = node.dirs.iter().find(|d| d.name == part)?;
        }
    }
    Some(node)
}

/// This pack's pack.json and its game's game.json, as last loaded.
pub(crate) fn disk_configs(app: &App) -> (PackConfig, GameConfig) {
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
pub(crate) fn effective_locations(app: &App) -> BTreeMap<String, LocationConfig> {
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
pub(crate) fn pack_problems(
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

/// One visible row of the tree: a place, or a folder in it.
pub(crate) struct TreeRow {
    pub location: String,
    /// The folder inside the place ("" = the place itself).
    pub path: String,
    pub name: String,
    /// How far in it stands.
    pub depth: usize,
    /// The kind, on a place's row only.
    pub kind: Option<String>,
    pub count: usize,
    pub collapsed: bool,
}

/// The tree as a flat list of rows (what is currently visible): each
/// location, then its folders unless it is collapsed.
pub(crate) fn flatten(
    tree: &PackTree,
    locations: &BTreeMap<String, LocationConfig>,
    collapsed: &HashSet<(String, String)>,
) -> Vec<TreeRow> {
    fn children(node: &DirNode, location: &str, path: &str, depth: usize, collapsed: &HashSet<(String, String)>, rows: &mut Vec<TreeRow>) {
        for child in &node.dirs {
            let child_path = join(path, &child.name);
            let folded = collapsed.contains(&(location.to_owned(), child_path.clone()));
            rows.push(TreeRow {
                location: location.to_owned(),
                path: child_path.clone(),
                name: child.name.clone(),
                depth,
                kind: None,
                count: child.file_count(),
                collapsed: folded,
            });
            if !folded {
                children(child, location, &child_path, depth + 1, collapsed, rows);
            }
        }
    }

    let mut rows = Vec::new();
    for node in &tree.locations {
        let folded = collapsed.contains(&(node.name.clone(), String::new()));
        let kind = locations.get(&node.name).map_or_else(|| default_kind(&node.name), |l| l.kind);
        rows.push(TreeRow {
            location: node.name.clone(),
            path: String::new(),
            name: node.name.clone(),
            depth: 0,
            kind: Some(kind_name(kind)),
            count: node.file_count(),
            collapsed: folded,
        });
        if !folded {
            children(node, &node.name, "", 1, collapsed, &mut rows);
        }
    }
    rows
}

/// (value, label) for every kind, in menu order.
pub(crate) fn kind_choices() -> Vec<(String, String)> {
    LocationKind::ALL.iter().map(|k| (kind_key(*k), capital(&kind_name(*k)))).collect()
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
        let shown: Vec<(&str, usize, Option<&str>)> = rows.iter().map(|r| (r.name.as_str(), r.depth, r.kind.as_deref())).collect();
        assert_eq!(
            shown,
            [
                ("Downloads", 0, Some("downloads")),
                ("GAME", 0, Some("game folder")),
                ("Data", 1, None),
                ("SKSE", 2, None),
                ("Tool", 0, Some("picked by player")),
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
