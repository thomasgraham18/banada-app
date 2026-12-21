//! Stand-in for `health.rs` on systems other than Windows (development and
//! tests only): Windows is what would be asked, so nothing is known.

use banada_core::pc::{Antivirus, Screen, Trouble, Updates};

pub struct Drive {
    pub number: u32,
    pub hard_disk: Option<bool>,
    pub failing: bool,
}

pub fn updates(_restart: bool) -> Option<Updates> {
    None
}

pub fn trouble() -> Option<Trouble> {
    None
}

pub fn disk_errors() -> Vec<u32> {
    Vec::new()
}

pub fn antivirus() -> Option<Antivirus> {
    None
}

pub fn drives() -> Vec<Drive> {
    Vec::new()
}

pub fn disk_of(_drive: &str) -> Option<(u32, Option<u8>)> {
    None
}

pub fn card_temperatures() -> Vec<(String, u8)> {
    Vec::new()
}

pub fn screens() -> Vec<Screen> {
    Vec::new()
}
