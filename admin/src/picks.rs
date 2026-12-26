//! The owner's picks for a friend's hatch: the three Out of the Ice animals
//! they choose from, in place of three at random. Set on the page on the
//! owner's PC (`local_page`), read by `Lineup::offer`. Kept in
//! `usage\hatch-picks.json` (never served), by Discord user id.

use std::{collections::BTreeMap, fs, io, path::Path};

use banada_core::{buddy::Species, hatch::SHAPES};

const FILE: &str = "hatch-picks.json";

pub type Picks = BTreeMap<String, Vec<String>>;

/// Missing: nobody is picked for. `Err`: there, but it can't be read.
pub fn load(usage: &Path) -> io::Result<Picks> {
    match fs::read(usage.join(FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Picks::new()),
        Err(e) => Err(e),
    }
}

/// The animals picked for `account`. A damaged file counts as no picks: a
/// hatch never fails over it.
pub fn of(usage: &Path, account: &str) -> Vec<Species> {
    let words = load(usage).unwrap_or_default().remove(account).unwrap_or_default();
    words.iter().filter_map(|w| Species::of_word(w)).filter(|s| Species::ICE.contains(s)).collect()
}

/// Three different Out of the Ice animals, or none to go back to chance.
pub fn is_choice(words: &[String]) -> bool {
    let known: Vec<Species> = words.iter().filter_map(|w| Species::of_word(w)).filter(|s| Species::ICE.contains(s)).collect();
    words.is_empty() || (words.len() == SHAPES && known.len() == SHAPES && (1..SHAPES).all(|i| !known[..i].contains(&known[i])))
}

/// `words` must pass `is_choice`. A damaged file is left as it is.
pub fn set(usage: &Path, account: &str, words: &[String]) -> io::Result<()> {
    let mut picks = load(usage)?;
    if words.is_empty() {
        picks.remove(account);
    } else {
        picks.insert(account.to_owned(), words.to_vec());
    }
    fs::create_dir_all(usage)?;
    let file = usage.join(FILE);
    let temp = file.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_vec_pretty(&picks).map_err(io::Error::other)?)?;
    fs::rename(&temp, &file)
}
