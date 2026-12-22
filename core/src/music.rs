//! Polar Pulse's music pack: recordings the owner shares with approved friends
//! only. It is not part of the app, its installer or this repo. The site
//! serves it only while access control is on (`/music.json`, its `.sig`, and
//! `/music/<sha256>`); `music.json` is signed with the content key and names
//! each file's size and SHA-256.

use serde::{Deserialize, Serialize};

use crate::{
    error::{Error, Result},
    manifest::Sha256,
};

/// What tells this apart from everything else the content key signs.
pub const KIND: &str = "banada-music-pack";
pub const SCHEMA: u32 = 1;
/// How many Nights there are.
pub const NIGHTS: u8 = 6;
/// No recording is bigger than this.
pub const MAX_TRACK: u64 = 40 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    /// 1 to 6.
    pub night: u8,
    pub size: u64,
    pub sha256: Sha256,
}

impl Track {
    /// What the file is called in the app's folder.
    pub fn file_name(&self) -> String {
        format!("night-{}.ogg", self.night)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    pub kind: String,
    pub schema: u32,
    /// When it was published (Unix seconds): an older one is refused.
    pub issued: u64,
    pub tracks: Vec<Track>,
}

impl Pack {
    /// Read `bytes`, only after their signature was checked.
    pub fn parse(bytes: &[u8]) -> Result<Pack> {
        let bad = |why: &str| Error::ContentRejected(format!("the music pack: {why}"));
        let pack: Pack = serde_json::from_slice(bytes).map_err(|_| bad("it can't be read"))?;
        if pack.kind != KIND || pack.schema != SCHEMA {
            return Err(bad("it isn't a music pack this Banada knows"));
        }
        let mut seen = [false; NIGHTS as usize];
        for t in &pack.tracks {
            let fresh = (1..=NIGHTS).contains(&t.night) && !std::mem::replace(&mut seen[usize::from(t.night.clamp(1, NIGHTS) - 1)], true);
            if !fresh || t.size == 0 || t.size > MAX_TRACK {
                return Err(bad("its list of tracks is wrong"));
            }
        }
        Ok(pack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(tracks: &[(u8, u64)]) -> Vec<u8> {
        let tracks = tracks.iter().map(|(night, size)| Track { night: *night, size: *size, sha256: Sha256::of_bytes(b"x") }).collect();
        serde_json::to_vec(&Pack { kind: KIND.into(), schema: SCHEMA, issued: 5, tracks }).unwrap()
    }

    #[test]
    fn only_a_sound_music_pack_is_read() {
        assert_eq!(Pack::parse(&pack(&[(1, 10), (6, 10)])).unwrap().tracks.len(), 2);
        for wrong in [&[(0u8, 10u64)][..], &[(7, 10)], &[(2, 10), (2, 10)], &[(1, 0)], &[(1, MAX_TRACK + 1)]] {
            assert!(Pack::parse(&pack(wrong)).is_err(), "{wrong:?}");
        }
        // Another signed file is not a music pack.
        assert!(Pack::parse(br#"{"schema_version": 3, "packs": []}"#).is_err());
    }
}
