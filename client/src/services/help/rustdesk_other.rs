//! Stand-in for `rustdesk.rs` on systems other than Windows (development and
//! tests only): there is no remote help there.

use std::{
    convert::Infallible,
    path::Path,
    sync::atomic::AtomicBool,
};

use super::{options_for, Access, Desk};

pub struct Host(Infallible);

/// Nothing reads them here, but the tests.
const _: fn(Access) -> Vec<(&'static str, &'static str)> = options_for;

impl Host {
    pub fn start(_portable: &Path, _data_dir: &Path, _password: &str, _access: Access, _stop: &AtomicBool) -> Result<Host, String> {
        Err("Remote help works only on Windows.".into())
    }

    pub fn online(&self) -> bool {
        match self.0 {}
    }

    pub fn id(&self, _stop: &AtomicBool) -> Option<String> {
        match self.0 {}
    }
}

impl Desk for Host {
    fn running(&mut self) -> bool {
        match self.0 {}
    }

    fn connected(&mut self) -> bool {
        match self.0 {}
    }
}

pub fn clean_up(_data_dir: &Path) {}
