//! The pretend friend: the installed Banada, opened as somebody's very first
//! start, against a pretend site on this PC (`banada_admin::pretend`). This
//! holds who they are and the window that was opened; the page draws it.

use std::{
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{Duration, Instant},
};

use banada_admin::{
    accounts::{ChosenRole, SignInSettings},
    pretend::{self, Persona, PretendSite},
};
use banada_core::pretend::Chosen;

use super::draft::Extras;

/// Growth points the buddy gets after hatching, and what that looks like.
pub const AGES: [(&str, u32); 4] = [("Just hatched", 0), ("Young", 200), ("Grown up", 900), ("Elder", 2500)];

pub struct Pretend {
    pub persona: Persona,
    /// They hatch a buddy themselves, instead of getting the one on the card.
    pub hatch: bool,
    pub extras: Extras,
    /// The roles the owner chose in Banada Admin, as last read.
    pub roles: Vec<ChosenRole>,
    site: Option<PretendSite>,
    /// The pretend friend's Banada, and when it was started.
    banada: Option<(Child, Instant)>,
    /// What just happened, and whether it went wrong.
    pub note: Option<(String, bool)>,
    /// The workspace `roles` were read from.
    read_for: Option<PathBuf>,
}

impl Default for Pretend {
    fn default() -> Self {
        Pretend { persona: stranger(), hatch: false, extras: Extras::default(), roles: Vec::new(), site: None, banada: None, note: None, read_for: None }
    }
}

impl Drop for Pretend {
    /// Its site goes with Admin, so its window does too.
    fn drop(&mut self) {
        self.close_banada();
    }
}

fn stranger() -> Persona {
    Persona { name: "Sam Stranger".into(), role: None, signed_in: false, let_in: false, access_control: true, points: 0, chosen: None, buddy_name: String::new() }
}

/// The three ready-made friends.
pub fn ready_made(roles: &[ChosenRole]) -> Vec<(String, Persona)> {
    let stranger = stranger();
    let mut all = vec![("Brand new stranger".to_owned(), stranger.clone())];
    if let Some(role) = roles.first() {
        let friend = Persona { name: "Robin Friend".into(), role: Some(role.clone()), ..stranger.clone() };
        all.push((format!("Friend: {} role", role.name), friend));
    }
    all.push(("Signed in, waiting for you".into(), Persona { name: "Alex Waiting".into(), signed_in: true, ..stranger }));
    all
}

/// The Banada to open: the installed one. A debug build of Admin may name
/// another (`BANADA_PRETEND_APP`) to try a change before it is released.
fn banada() -> Result<PathBuf, String> {
    let other = std::env::var_os("BANADA_PRETEND_APP").filter(|_| cfg!(debug_assertions)).map(PathBuf::from);
    let exe = match other {
        Some(exe) => exe,
        None => dirs::data_local_dir().ok_or("Windows didn't say where programs are kept.")?.join("Programs").join("Banada").join("banada.exe"),
    };
    if !exe.is_file() {
        return Err("Banada isn't installed on this PC.".into());
    }
    if !pretend::knows_the_switch(&exe) {
        return Err("Your installed Banada is too old for this. It works after the next release.".into());
    }
    Ok(exe)
}

impl Pretend {
    /// The roles there are, and whether Banada here can be opened: looked at
    /// when the friend is picked.
    pub fn look_up(&mut self, root: &Path) {
        if self.read_for.as_deref() == Some(root) {
            return;
        }
        self.read_for = Some(root.to_owned());
        let chosen = SignInSettings::load(root);
        self.roles = chosen.role.iter().cloned().collect();
        if let Some(role) = chosen.friends_role.filter(|r| !self.roles.iter().any(|a| a.id == r.id)) {
            self.roles.push(role);
        }
        self.note = banada().err().map(|why| (why, true));
    }

    /// Look again next time they are picked.
    pub fn forget(&mut self) {
        self.read_for = None;
    }

    pub fn running(&self) -> bool {
        self.site.is_some()
    }

    /// Their Banada is open and waits for the owner.
    pub fn waiting(&self) -> bool {
        self.site.is_some() && self.banada.is_some() && !self.persona.let_in
    }

    pub fn let_in(&mut self) {
        let Some(site) = &self.site else { return };
        self.note = Some(match site.let_in() {
            Ok(()) => ("Let in. Their Banada notices within a minute.".into(), false),
            Err(why) => (why, true),
        });
    }

    fn close_banada(&mut self) {
        if let Some((mut child, _)) = self.banada.take() {
            // Only ever the one this started.
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Open Banada as them, with `chosen` unless they are to hatch one.
    pub fn open(&mut self, workspace: &Path, site: &Path, chosen: Chosen, name: &str) {
        self.persona.buddy_name = name.trim().to_owned();
        self.note = self.start(workspace, site, chosen).err().map(|why| (why, true));
    }

    fn start(&mut self, workspace: &Path, site: &Path, chosen: Chosen) -> Result<(), String> {
        if self.persona.name.trim().is_empty() {
            return Err("Give them a name first.".into());
        }
        let persona = Persona { chosen: (!self.hatch).then_some(chosen), ..self.persona.clone() };
        let exe = banada()?;
        let work = crate::config::dir().ok_or("Couldn't find Banada Admin's own folder.")?.join("pretend-friend");
        let local = dirs::data_local_dir().ok_or("Windows didn't say where programs keep their data.")?;
        self.close_banada();
        self.site = None;
        let running = pretend::start(site, workspace, &work, &persona).map_err(|e| e.to_string())?;
        pretend::fresh_profile(&local, &running.told(&persona))?;
        let child = Command::new(&exe)
            .arg(banada_core::pretend::FLAG)
            .spawn()
            .map_err(|e| format!("Couldn't open Banada: {e}"))?;
        self.banada = Some((child, Instant::now()));
        self.site = Some(running);
        Ok(())
    }

    /// Notice a window that was closed, or one that never opened.
    pub fn watch(&mut self, ctx: &eframe::egui::Context) {
        let Some((child, since)) = &mut self.banada else { return };
        let Ok(Some(_)) = child.try_wait() else {
            ctx.request_repaint_after(Duration::from_secs(1));
            return;
        };
        if since.elapsed() < Duration::from_secs(5) {
            self.note = Some(("Banada didn't stay open. If a pretend friend's window is still up, close it and try again.".into(), true));
        } else {
            self.note = None;
        }
        self.banada = None;
    }
}
