//! The 3D buddies' files, inside the program: `ui/models/<name>.buddy`, all
//! ages of one species each, made by `scripts/pack_buddies.py` from the GLB
//! files Blender writes. Here they become GLB again, one age at a time, when
//! it is first shown.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use banada_core::buddy::{Species, Stage};

use crate::model::{Model, Moves, Stance};

macro_rules! files {
    ($($name:literal)+) => {
        pub(crate) const FILES: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../models/", $name, ".buddy")))),+];
    };
}
files! {
    "puffin" "fox" "seal" "owl" "narwhal" "penguin" "bear" "hare" "reindeer" "lynx" "otter" "crab"
    "dragon" "trex" "kraken" "yeti" "phoenix" "sabertooth" "mammoth" "fenrir" "cerberus" "megalodon"
    "minotaur" "griffin" "mothman" "gremlin" "nessie" "sloth"
    "walrus" "muskox" "lemming" "tern" "ellie" "hunter" "alien"
}

/// A model with its moves.
pub struct Figure {
    pub model: Arc<Model>,
    pub moves: Moves,
    girth: std::sync::OnceLock<[f32; 2]>,
    /// How it gets its paws over its eyes when it dances (`dance`).
    pub(crate) reach: std::sync::OnceLock<crate::dance::Reach>,
}

impl Figure {
    /// From a GLB file. None if it is no buddy.
    pub fn read(glb: &[u8]) -> Option<Figure> {
        Some(Figure { model: Arc::new(Model::read(glb)?), moves: Moves::read(glb)?, girth: Default::default(), reach: Default::default() })
    }

    /// How far it stands out from its middle and how high it is, as if it were
    /// a young one: what its aura is made to fit.
    pub(crate) fn girth(&self) -> [f32; 2] {
        *self.girth.get_or_init(|| {
            let still = Stance { yaw: self.model.turn, clip: Some((&self.moves, "idle", 0.0)), ..Stance::default() };
            self.model.girth(&still).map(|v| v / self.model.size)
        })
    }
}

/// Kept once read: a few milliseconds each.
fn figure(name: &'static str, age: usize) -> Option<Arc<Figure>> {
    type Read = HashMap<(&'static str, usize), Option<Arc<Figure>>>;
    static READ: LazyLock<Mutex<Read>> = LazyLock::new(Mutex::default);
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    read.entry((name, age))
        .or_insert_with(|| {
            let mut figure = Figure::read(&glb(name, age)?)?;
            // The village's own keep their moves as they were made.
            if !["walrus", "muskox", "lemming", "tern", "ellie", "hunter"].contains(&name) {
                figure.moves = figure.moves.firm();
            }
            Some(Arc::new(figure))
        })
        .clone()
}

/// Its files' name. `alien`: it is drawn as that, whatever its animal.
pub(crate) fn name(species: Species, alien: bool) -> &'static str {
    if alien || banada_core::buddy::drawn_as_alien(species.word()) { "alien" } else { species.word() }
}

pub fn of(species: Species, alien: bool, stage: Stage) -> Option<Arc<Figure>> {
    figure(name(species, alien), stage as usize)
}

/// Those who aren't anybody's buddy.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Villager {
    Walrus,
    NanaMoss,
    Pip,
    Isla,
    /// Ellie Mae, the keeper of Banada: grown only.
    Ellie,
    /// Hunter, the foreman of Brick by Brick. He says nothing.
    Hunter,
}

pub fn villager(who: Villager) -> Option<Arc<Figure>> {
    match who {
        Villager::Walrus => figure("walrus", 3),
        Villager::NanaMoss => figure("muskox", 2),
        Villager::Pip => figure("lemming", 2),
        Villager::Isla => figure("tern", 2),
        Villager::Ellie => figure("ellie", 2),
        Villager::Hunter => figure("hunter", 2),
    }
}

/// The GLB file of a species at an age (0 to 3).
pub(crate) fn glb(name: &str, age: usize) -> Option<Vec<u8>> {
    let (_, file) = FILES.iter().find(|(n, _)| *n == name)?;
    let word = |i: usize| Some(u32::from_le_bytes(file.get(i * 4..i * 4 + 4)?.try_into().ok()?) as usize);
    let from = 32 + (0..age).map(|a| word(a * 2)).sum::<Option<usize>>()?;
    let (small, big) = (word(age * 2)?, word(age * 2 + 1)?);
    if small == 0 {
        return None;
    }
    let packed = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(file.get(from..from + small)?, big).ok()?;
    unpack(&packed)
}

/// Something to wear, by its file's name.
pub(crate) fn thing(name: &'static str) -> Option<Arc<Model>> {
    type Read = HashMap<&'static str, Option<Arc<Model>>>;
    static READ: LazyLock<Mutex<Read>> = LazyLock::new(Mutex::default);
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    read.entry(name)
        .or_insert_with(|| {
            const FILE: &[u8] = include_bytes!("../models/worn.buddy");
            let mut r = Reader(FILE);
            let words = r.word()? as usize;
            let table: HashMap<String, [usize; 3]> = serde_json::from_slice(r.take(words)?).ok()?;
            let [from, small, big] = *table.get(name)?;
            let packed = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(r.0.get(from..from + small)?, big).ok()?;
            Some(Arc::new(Model::read(&unpack(&packed)?)?))
        })
        .clone()
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    /// Steps from one number to the next, down each of `many` columns; their
    /// low bytes come first. Gives the numbers, a row after the other.
    fn steps(&mut self, count: usize, many: usize, wide: usize) -> Option<Vec<i64>> {
        let bytes = self.take(count * wide)?;
        let rows = count.checked_div(many)?;
        let mut out = vec![0i64; count];
        for column in 0..many {
            let mut now = 0i64;
            for row in 0..rows {
                let i = column * rows + row;
                let z = (0..wide).fold(0i64, |v, b| v | i64::from(bytes[b * count + i]) << (8 * b));
                now += if z & 1 == 1 { -(z + 1) / 2 } else { z / 2 };
                out[row * many + column] = now;
            }
        }
        Some(out)
    }
}

/// The reverse of `packed` in the script.
fn unpack(packed: &[u8]) -> Option<Vec<u8>> {
    let mut r = Reader(packed);
    let (words, parts) = (r.word()? as usize, r.word()?);
    let mut json = r.take(words)?.to_vec();
    let mut body: Vec<u8> = Vec::new();
    for _ in 0..parts {
        let (kind, how, count) = (r.byte()?, r.byte()?, r.word()? as usize);
        match kind {
            0 => body.extend_from_slice(r.take(count)?),
            1 => {
                let (low, step) = (f32::from_bits(r.word()?), f32::from_bits(r.word()?));
                body.extend(r.steps(count, usize::from(how), 2)?.into_iter().flat_map(|v| (low + v as f32 * step).to_le_bytes()));
            }
            _ => {
                let all = r.steps(count, 3, 4)?;
                if how == 2 {
                    body.extend(all.into_iter().flat_map(|v| (v as u16).to_le_bytes()));
                } else {
                    body.extend(all.into_iter().flat_map(|v| (v as u32).to_le_bytes()));
                }
            }
        }
        body.resize(body.len().next_multiple_of(4), 0);
    }
    json.resize(json.len().next_multiple_of(4), b' ');
    let mut out = Vec::with_capacity(28 + json.len() + body.len());
    out.extend(b"glTF");
    for word in [2, (28 + json.len() + body.len()) as u32, json.len() as u32] {
        out.extend(word.to_le_bytes());
    }
    out.extend(b"JSON");
    out.extend(json);
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(body);
    Some(out)
}
