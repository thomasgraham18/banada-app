//! The Inbox's "Logs": what friends' apps send by themselves about what was
//! slow or broke (`banada_admin::diag`), and whether it is collected.
//! `pages::friends::logs` draws it.

use std::path::Path;

use banada_admin::{
    accounts::Accounts,
    diag::{self, Sent},
    usage,
};

/// How much of a log is shown (and copied).
pub const SHOWN: u64 = 48 * 1024;

#[derive(Default)]
pub struct LogsUi {
    pub collecting: bool,
    pub pcs: Vec<(Sent, String)>,
}

/// What a look at the folder found.
pub struct Found {
    collecting: bool,
    pcs: Vec<(Sent, String)>,
}

pub fn look(dir: &Path) -> Found {
    let labels = usage::load_labels(dir);
    let accounts = Accounts::read(dir).unwrap_or_default();
    let alike = banada_admin::accounts::same_names(dir, &accounts, &labels);
    let pcs = diag::list(dir)
        .into_iter()
        .map(|pc| {
            let signed = crate::help::signed_in_as(&accounts, &alike, &pc.id);
            let mut who = format!("{}{}", labels.get(&pc.id).cloned().unwrap_or_else(|| usage::unnamed(&pc.id)), signed.discord);
            if pc.unknown {
                who.push_str(" (not let in)");
            }
            (pc, who)
        })
        .collect();
    Found { collecting: diag::collecting(dir), pcs }
}

impl LogsUi {
    pub fn take(&mut self, found: Found) {
        self.collecting = found.collecting;
        self.pcs = found.pcs;
    }
}

