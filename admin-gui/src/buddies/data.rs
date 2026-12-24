//! What the page reads from the usage folder, and when it reads it again: by
//! itself, as soon as one of the files changes.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use banada_admin::{
    access::Access,
    accounts::{Accounts, People},
    buddies::{self, Row},
    private::Owner,
    village::{self, GoalLine, PotLine, Unreadable},
};
use banada_core::{
    buddy::{Species, Wipe},
    village::ACTIVE_SECS,
};
use eframe::egui;

/// How often the files are looked at.
const LOOK_EVERY: Duration = Duration::from_secs(2);

pub struct Person {
    pub row: Row,
    /// Empty: not named yet.
    pub name: String,
}

impl Person {
    pub fn who(&self) -> &str {
        if self.name.is_empty() {
            "Not named yet"
        } else {
            &self.name
        }
    }
}

#[derive(Default)]
pub struct Data {
    pub dir: PathBuf,
    /// The owner's own first, then by name.
    pub people: Vec<Person>,
    /// The key of the owner's own row.
    pub own: Option<String>,
    /// Species claimed by signed-in friends, and how many there are.
    pub claimed: (usize, usize),
    pub pots: Option<Result<Vec<PotLine>, Unreadable>>,
    pub goal: Option<Result<GoalLine, Unreadable>>,
    pub wipe: Wipe,
    /// Why the list may be missing people: a file that can't be read.
    pub problem: Option<String>,
}

impl Data {
    pub fn person(&self, key: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.row.key == key)
    }

    /// The first other friend whose buddy is this animal.
    pub fn taken(&self, species: Species, but: &str) -> Option<&str> {
        self.people.iter().find(|p| p.row.key != but && p.row.card.as_ref().is_some_and(|c| c.buddy.species == species)).map(Person::who)
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn people(dir: &Path) -> People {
    People::load(dir, Access::read(dir).unwrap_or_default())
}

/// The list reads a damaged file as an empty one, so it is said here.
fn problem(dir: &Path) -> Option<String> {
    let buddies = match std::fs::read(dir.join("buddies.json")) {
        Ok(bytes) => serde_json::from_slice::<serde_json::Value>(&bytes).err().map(|e| format!("buddies.json is damaged ({e})")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(format!("buddies.json can't be read ({e})")),
    };
    buddies.or_else(|| Accounts::read(dir).err()).map(|why| format!("Can\u{2019}t show every buddy: {why}."))
}

fn load(dir: &Path, known_pcs: &std::collections::BTreeSet<String>) -> Data {
    let who = people(dir);
    let hidden = banada_admin::hidden::load(dir);
    let pcs = Owner::read(dir).map(|o| o.pcs).unwrap_or_default();
    let rows: Vec<Row> = buddies::rows(dir).into_iter().filter(|r| !hidden.contains(&r.key) || known_pcs.contains(&r.key)).collect();
    let own = buddies::own_row(rows.iter().map(|r| r.key.as_str()), &pcs, &who.accounts).map(str::to_owned);
    let mut list: Vec<Person> = rows.into_iter().map(|row| Person { name: who.name(&row.key), row }).collect();
    // His own, then named friends by name, then the rest by their buddy's name.
    list.sort_by_cached_key(|p| {
        let buddy = p.row.card.as_ref().map(|c| c.name.to_lowercase());
        (own.as_deref() != Some(&p.row.key), p.name.is_empty(), p.name.to_lowercase(), buddy, p.row.key.clone())
    });
    Data {
        claimed: buddies::claimed(dir, &who.accounts),
        pots: Some(village::board(dir, &who)),
        goal: Some(village::goals(dir, &who, now())),
        wipe: buddies::last_wipe(dir),
        problem: problem(dir),
        people: list,
        own,
        dir: dir.to_owned(),
    }
}

/// Who has opened Banada lately, for the size of a newly picked goal.
pub fn active(dir: &Path) -> Vec<(String, u64)> {
    let who = people(dir);
    let since = now().saturating_sub(ACTIVE_SECS);
    let rows = buddies::rows(dir).into_iter().filter(|r| r.card.is_some() && r.last >= since && who.is_friend(&r.key));
    rows.map(|r| (r.key, r.last)).collect()
}

/// When each file that the page shows was last written.
type Stamps = BTreeMap<PathBuf, (SystemTime, u64)>;

fn stamps(dir: &Path) -> Stamps {
    let Ok(entries) = std::fs::read_dir(dir) else { return Stamps::new() };
    let json = entries.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json"));
    json.filter_map(|e| {
        let m = e.metadata().ok()?;
        Some((e.path(), (m.modified().ok()?, m.len())))
    })
    .collect()
}

/// The page's copy of the files.
#[derive(Default)]
pub struct Reading {
    pub data: Option<Data>,
    stamps: Stamps,
    looked: Option<Instant>,
}

impl Reading {
    /// Read again next frame.
    pub fn refresh(&mut self) {
        self.data = None;
    }

    /// Read if there is nothing yet or a file has changed. True if it did.
    pub fn keep(&mut self, ctx: &egui::Context, dir: &Path, known_pcs: &std::collections::BTreeSet<String>) -> bool {
        ctx.request_repaint_after(LOOK_EVERY);
        let due = self.looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY);
        let same_dir = self.data.as_ref().is_some_and(|d| d.dir == dir);
        if same_dir && !due {
            return false;
        }
        self.looked = Some(Instant::now());
        let stamps = stamps(dir);
        if same_dir && stamps == self.stamps {
            return false;
        }
        self.stamps = stamps;
        self.data = Some(load(dir, known_pcs));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_file_is_told_apart_from_no_buddies() {
        let dir = std::env::temp_dir().join(format!("banada-buddies-problem-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(problem(&dir), None);
        std::fs::write(dir.join("buddies.json"), "{broken").unwrap();
        assert!(problem(&dir).unwrap().contains("buddies.json is damaged"));
        std::fs::write(dir.join("buddies.json"), "{}").unwrap();
        std::fs::write(dir.join("accounts.json"), "{broken").unwrap();
        assert!(problem(&dir).unwrap().contains("accounts.json"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
