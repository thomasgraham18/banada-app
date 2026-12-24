//! A files pack's files as a folder tree, which of them the player ticked,
//! and what that selection turns into on disk ("picks").
//!
//! A pick is one thing placed straight into the destination folder: a whole
//! folder (with everything under it) or a single file. Ticking a folder's
//! every file picks the folder itself, so its structure is kept; a lone
//! file lands on its own.

use std::collections::{BTreeMap, BTreeSet};

use banada_core::manifest::{FileEntry, Manifest};

/// A folder or a file in the pack.
#[derive(Debug, Default)]
pub struct Node {
    pub name: String,
    /// Full path in the pack ("a/b/c.txt"; "" for the root).
    pub path: String,
    pub children: BTreeMap<String, Node>,
    /// Index into `Tree::files` for a file; `None` for a folder.
    pub file: Option<usize>,
    /// Bytes in this file, or in everything under this folder.
    pub size: u64,
}

impl Node {
    pub fn is_folder(&self) -> bool {
        self.file.is_none()
    }

    /// Every file path at or under this node.
    pub fn file_paths(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect(&self, out: &mut Vec<String>) {
        if self.file.is_some() {
            out.push(self.path.clone());
        }
        for child in self.children.values() {
            child.collect(out);
        }
    }

    /// How many of this node's files are ticked, out of how many.
    pub fn ticked(&self, selected: &BTreeSet<String>) -> (usize, usize) {
        let paths = self.file_paths();
        let on = paths.iter().filter(|p| selected.contains(*p)).count();
        (on, paths.len())
    }
}

/// The pack's files as a tree.
#[derive(Debug)]
pub struct Tree {
    pub root: Node,
    pub files: Vec<FileEntry>,
}

/// One thing to put into the destination folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    /// Its name in the destination (before any " (1)").
    pub name: String,
    pub is_folder: bool,
    /// The files, each with its path below the pick ("" for a lone file).
    pub files: Vec<(String, FileEntry)>,
}

impl Tree {
    /// Build the tree. Files of a "files" pack all share one location, so
    /// only their paths matter; two files with one path (possible only in
    /// a pack the admin tool wouldn't publish) can't both be downloaded.
    pub fn new(manifest: &Manifest) -> Result<Tree, String> {
        let mut root = Node::default();
        for (i, file) in manifest.files.iter().enumerate() {
            let path = file.path.as_str();
            let mut node = &mut root;
            let mut so_far = String::new();
            let parts: Vec<&str> = path.split('/').collect();
            for (depth, part) in parts.iter().enumerate() {
                if !so_far.is_empty() {
                    so_far.push('/');
                }
                so_far.push_str(part);
                if node.file.is_some() {
                    return Err(format!("{path} is inside a file"));
                }
                node.size = node.size.saturating_add(file.size);
                node = node
                    .children
                    .entry((*part).to_owned())
                    .or_insert_with(|| Node {
                        name: (*part).to_owned(),
                        path: so_far.clone(),
                        ..Node::default()
                    });
                if depth == parts.len() - 1 {
                    if node.file.is_some() || !node.children.is_empty() {
                        return Err(format!("{path} is listed twice"));
                    }
                    node.file = Some(i);
                    node.size = file.size;
                }
            }
        }
        Ok(Tree {
            root,
            files: manifest.files.clone(),
        })
    }

    pub fn all_paths(&self) -> BTreeSet<String> {
        self.root.file_paths().into_iter().collect()
    }

    /// The files to fetch for a selection, as picks. Anything not in the
    /// tree is ignored.
    pub fn picks(&self, selected: &BTreeSet<String>) -> Vec<Pick> {
        let mut out = Vec::new();
        for child in self.root.children.values() {
            self.pick_into(child, selected, &mut out);
        }
        out
    }

    fn pick_into(&self, node: &Node, selected: &BTreeSet<String>, out: &mut Vec<Pick>) {
        if let Some(i) = node.file {
            if selected.contains(&node.path) {
                out.push(Pick {
                    name: node.name.clone(),
                    is_folder: false,
                    files: vec![(String::new(), self.files[i].clone())],
                });
            }
            return;
        }
        let (on, total) = node.ticked(selected);
        if on == 0 {
            return;
        }
        if on == total {
            let prefix = format!("{}/", node.path);
            let files = node
                .file_paths()
                .into_iter()
                .filter_map(|path| {
                    let entry = self.files.iter().find(|f| f.path.as_str() == path)?;
                    Some((path.strip_prefix(&prefix)?.to_owned(), entry.clone()))
                })
                .collect();
            out.push(Pick {
                name: node.name.clone(),
                is_folder: true,
                files,
            });
            return;
        }
        for child in node.children.values() {
            self.pick_into(child, selected, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(paths: &[(&str, u64)]) -> Manifest {
        let files: Vec<String> = paths
            .iter()
            .map(|(p, size)| {
                format!(
                    r#"{{"location":"D","path":"{p}","sha256":"{}","size":{size}}}"#,
                    "ab".repeat(32)
                )
            })
            .collect();
        let json = format!(
            r#"{{"schema_version":3,"id":"t","game_id":"g","name":"T","version":"1.0.0",
                "locations":{{"D":{{"kind":"downloads"}}}},"files":[{}]}}"#,
            files.join(",")
        );
        Manifest::parse(json.as_bytes()).unwrap()
    }

    fn set(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|p| (*p).to_owned()).collect()
    }

    #[test]
    fn whole_folders_are_picked_as_folders() {
        let m = manifest(&[
            ("Kit/README.txt", 10),
            ("Kit/docs/a.txt", 5),
            ("Kit/docs/b.txt", 7),
            ("loose.txt", 1),
        ]);
        let tree = Tree::new(&m).unwrap();
        assert_eq!(tree.root.size, 23);
        assert_eq!(tree.root.children["Kit"].size, 22);

        let all = tree.picks(&tree.all_paths());
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].name.as_str(), all[0].is_folder), ("Kit", true));
        let inside: Vec<&str> = all[0].files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(inside, ["README.txt", "docs/a.txt", "docs/b.txt"]);
        assert_eq!(
            (all[1].name.as_str(), all[1].is_folder),
            ("loose.txt", false)
        );

        // Part of Kit: its full sub-folder and a lone file.
        let some = tree.picks(&set(&["Kit/docs/a.txt", "Kit/docs/b.txt"]));
        assert_eq!(some.len(), 1);
        assert_eq!((some[0].name.as_str(), some[0].is_folder), ("docs", true));
        let one = tree.picks(&set(&["Kit/docs/b.txt"]));
        assert_eq!((one[0].name.as_str(), one[0].is_folder), ("b.txt", false));
        assert_eq!(one[0].files[0].0, "");
        assert!(tree.picks(&BTreeSet::new()).is_empty());
    }

    #[test]
    fn ticked_counts_follow_the_selection() {
        let m = manifest(&[("Kit/a", 1), ("Kit/b", 1)]);
        let tree = Tree::new(&m).unwrap();
        assert_eq!(tree.root.children["Kit"].ticked(&set(&["Kit/a"])), (1, 2));
    }

    #[test]
    fn a_path_listed_twice_is_refused() {
        let m = manifest(&[("a/b", 1), ("a", 1)]);
        assert!(Tree::new(&m).is_err());
    }
}
