//! "New server": pick a kind and a version, and the panel downloads it into a
//! folder of its own and opens it (`mccp_core::mccreate`).

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};

use banada_ui as kit;
use eframe::egui::{self, RichText};
use mccp_core::{
    mccreate::{self, NewServer, Pack},
    mcprocess,
    mcserver::Loader,
};

use super::{McServerUi, EULA_URL};
use crate::{theme::*, Settings};

type Releases = Result<Vec<String>, String>;

enum Msg {
    Step(String),
    Done(Result<PathBuf, String>),
}

#[derive(Default)]
pub(super) struct CreateUi {
    pub(super) kind: Option<Loader>,
    /// The releases for each kind asked about so far (by its label).
    pub(super) versions: BTreeMap<&'static str, Result<Vec<String>, String>>,
    asking: Option<(&'static str, Receiver<Releases>)>,
    pub(super) version: String,
    pub(super) name: String,
    /// The folder the new server's folder is made in.
    pub(super) parent: Option<PathBuf>,
    pub(super) eula: bool,
    pub(super) pack: Option<(PathBuf, String, Loader, String)>,
    running: Option<Receiver<Msg>>,
    pub(super) step: String,
    pub(super) error: Option<String>,
    /// The Java picked for the server being made.
    pub(super) java: Option<PathBuf>,
}

impl CreateUi {
    pub(super) fn kind(&self) -> Loader {
        self.kind.unwrap_or(Loader::Fabric)
    }

    pub(super) fn busy(&self) -> bool {
        self.running.is_some()
    }
}

impl CreateUi {
    /// Beside the server already chosen.
    pub(super) fn default_parent(&mut self, chosen: Option<&PathBuf>, others: &[PathBuf]) {
        if self.parent.is_none() {
            self.parent = chosen.or(others.first()).and_then(|f| f.parent()).map(PathBuf::from);
        }
    }

    /// Fetch the releases of the chosen kind, once.
    pub(super) fn ask_versions(&mut self, egui: &egui::Context) {
        let key = self.kind().label();
        if !self.versions.contains_key(key) && self.asking.is_none() {
            let (tx, rx) = mpsc::channel();
            let egui = egui.clone();
            let kind = self.kind();
            std::thread::spawn(move || {
                let _ = tx.send(mccreate::versions(kind).map(|v| v.0).map_err(|e| e.to_string()));
                egui.request_repaint();
            });
            self.asking = Some((key, rx));
        }
    }

    /// Start from a Modrinth pack, chosen in a file box.
    pub(super) fn choose_pack(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("Modrinth pack", &["mrpack"]).pick_file() else { return };
        match Pack::read(&path) {
            Ok(p) => {
                if self.name.is_empty() {
                    self.name = p.name.clone();
                }
                self.pack = Some((path, p.name.clone(), p.kind, p.minecraft.clone()));
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    /// Choose the folder the new server's folder is made in.
    pub(super) fn choose_parent(&mut self) {
        if let Some(p) = rfd::FileDialog::new().set_title("Make the server's folder in\u{2026}").pick_folder() {
            self.parent = Some(p);
        }
    }

    /// The Minecraft the new server will run.
    pub(super) fn minecraft(&self) -> String {
        self.pack.as_ref().map_or_else(|| self.version.clone(), |p| p.3.clone())
    }

    /// Where it goes.
    pub(super) fn folder(&self) -> Option<PathBuf> {
        self.parent.as_ref().map(|p| p.join(folder_name(&self.name)))
    }

    /// Is everything filled in (Java found, too)?
    pub(super) fn ready(&self, java: Option<&PathBuf>) -> bool {
        self.eula && java.is_some() && self.parent.is_some() && !self.name.trim().is_empty() && !self.minecraft().is_empty()
    }

    /// Make the server, on a thread of its own.
    pub(super) fn begin(&mut self, java: PathBuf, taken: &[u16], egui: &egui::Context) {
        let Some(folder) = self.folder() else { return };
        let new = NewServer {
            kind: self.kind(),
            minecraft: self.minecraft(),
            loader_version: None,
            folder,
            name: self.name.trim().to_owned(),
            eula: self.eula,
            pack: self.pack.as_ref().map(|p| p.0.clone()),
            port: free_port(taken),
        };
        self.java = Some(java.clone());
        self.error = None;
        self.step = "Starting\u{2026}".to_owned();
        let (tx, rx) = mpsc::channel();
        let egui = egui.clone();
        std::thread::spawn(move || {
            let result = mccreate::create(&new, &java, &mut |step| {
                let _ = tx.send(Msg::Step(step.to_owned()));
                egui.request_repaint();
            });
            let _ = tx.send(Msg::Done(result.map_err(|e| e.to_string())));
            egui.request_repaint();
        });
        self.running = Some(rx);
    }
}

/// The newest Java found that is new enough.
pub(super) fn java_for(minecraft: &str, javas: Option<&[mcprocess::JavaInstall]>) -> Option<PathBuf> {
    if minecraft.is_empty() {
        return None;
    }
    let need = mcprocess::required_java(minecraft);
    javas?.iter().find(|j| j.major.is_some_and(|m| m >= need)).map(|j| j.path.clone())
}

/// The folder name for a server called `name`.
fn folder_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    // Windows keeps these names for devices.
    let reserved = ["con", "prn", "aux", "nul"].contains(&out.as_str())
        || (out.len() == 4 && (out.starts_with("com") || out.starts_with("lpt")) && out.ends_with(|c: char| c.is_ascii_digit()));
    if out.is_empty() || reserved { "minecraft-server".to_owned() } else { out }
}

/// A port for a new server: none to set unless another one has the usual 25565.
fn free_port(taken: &[u16]) -> Option<u16> {
    if !taken.contains(&25565) {
        return None;
    }
    (25566..25666).find(|p| !taken.contains(p))
}

/// Take what the threads have said. When a server is ready it becomes the
/// panel's server.
pub(super) fn tick(page: &mut McServerUi, s: &mut Settings) {
    let Some(c) = &mut page.create else { return };
    if let Some((key, rx)) = &c.asking {
        match rx.try_recv() {
            Ok(list) => {
                c.versions.insert(key, list);
                c.asking = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => c.asking = None,
        }
    }
    let mut done = None;
    if let Some(rx) = &c.running {
        loop {
            match rx.try_recv() {
                Ok(Msg::Step(step)) => c.step = step,
                Ok(Msg::Done(result)) => {
                    done = Some(result);
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    done = Some(Err("Making the server stopped unexpectedly.".to_owned()));
                    break;
                }
            }
        }
    }
    let Some(result) = done else { return };
    c.running = None;
    match result {
        Ok(folder) => {
            crate::log::info(format!("made a new server in {}", folder.display()));
            s.java = c.java.take();
            s.server = Some(folder.clone());
            page.settings_changed = true;
            page.create = None;
            page.process = None;
            page.filter.clear();
            page.backups.reload_list();
            page.tab = super::Tab::Overview;
            page.message = Some(("The new server is ready. Press Start server.".into(), false));
            let egui = page.egui.clone();
            page.rescan(folder, &egui);
        }
        Err(e) => {
            crate::log::error(format!("couldn't make a new server: {e}"));
            c.error = Some(e);
        }
    }
}

/// The form. Sets `page.create` to `None` on Cancel.
pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi, s: &Settings) {
    let egui = page.egui.clone();
    let javas = page.javas.clone();
    let taken = page.others.ports.clone();
    let mut look_again = false;
    let mut cancel = false;
    let Some(c) = &mut page.create else { return };
    let busy = c.busy();
    c.default_parent(s.server.as_ref(), &page.others.folders);

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let kind = c.kind();
        kit::card(ui, |ui| {
            ui.label(RichText::new("New server").font(bold(18.0)).color(kit::pal::text()));
            ui.add_space(8.0);
            if let Some((_, name, kind, minecraft)) = &c.pack {
                ui.label(RichText::new(format!("From the pack \"{name}\": {} for Minecraft {minecraft}.", kind.label())).color(kit::pal::text_body()));
            } else {
                ui.horizontal(|ui| {
                    kit::mono_label(ui, "Kind", 11.0, kit::pal::muted(), 0.12);
                    ui.add_space(12.0);
                    let names = mccreate::KINDS.map(Loader::label);
                    let chosen = mccreate::KINDS.iter().position(|k| *k == kind).unwrap_or(0);
                    if let Some(i) = kit::segmented(ui, names, chosen, [accent(); 4], !busy) {
                        c.kind = Some(mccreate::KINDS[i]);
                        c.version.clear();
                    }
                });
                ui.label(
                    RichText::new(match kind {
                        Loader::Vanilla => "Plain Minecraft, from Mojang.",
                        Loader::Fabric => "Light and quick to update, for mods.",
                        Loader::NeoForge => "For big mod packs.",
                        _ => "Runs plugins and is lighter on the PC.",
                    })
                    .color(kit::pal::muted()),
                );
                ui.add_space(6.0);
                let key = c.kind().label();
                c.ask_versions(&egui);
                match c.versions.get(key) {
                    None => {
                        ui.spinner();
                    }
                    Some(Err(e)) => {
                        ui.add(egui::Label::new(RichText::new(e).color(kit::pal::error())).wrap());
                        if outline_button(ui, "Try again", !busy) {
                            c.versions.remove(key);
                        }
                    }
                    Some(Ok(list)) => {
                        if c.version.is_empty() {
                            c.version = list.first().cloned().unwrap_or_default();
                        }
                        let choices: Vec<(String, String)> = list.iter().map(|v| (v.clone(), v.clone())).collect();
                        ui.horizontal(|ui| {
                            kit::mono_label(ui, "Minecraft", 11.0, kit::pal::muted(), 0.12);
                            ui.add_space(12.0);
                            let label = c.version.clone();
                            ui.add_enabled_ui(!busy, |ui| {
                                dropdown(ui, "mc-new-version", &label, &choices, &mut c.version);
                            });
                        });
                    }
                }
            }
            ui.horizontal(|ui| {
                if c.pack.is_some() {
                    if outline_button(ui, "Don't use the pack", !busy) {
                        c.pack = None;
                    }
                } else if outline_button(ui, "Start from a Modrinth pack…", !busy) {
                    c.choose_pack();
                }
            });
        });
        ui.add_space(12.0);

        let minecraft = c.minecraft();
        kit::card(ui, |ui| {
            field_label(ui, "Name");
            text_field_hint(ui, &mut c.name, !busy, "The boys");
            ui.add_space(8.0);
            field_label(ui, "Where");
            let folder = c.folder();
            ui.horizontal(|ui| {
                if outline_button(ui, "Choose…", !busy) {
                    c.choose_parent();
                }
                let text = folder.map_or_else(|| "Pick where its folder goes.".to_owned(), |f| f.display().to_string());
                ui.add(egui::Label::new(RichText::new(text).font(mono(12.0)).color(kit::pal::text_body())).truncate());
            });
        });
        ui.add_space(12.0);

        // Java: the newest found that is new enough.
        let need = (!minecraft.is_empty()).then(|| mcprocess::required_java(&minecraft));
        let java = java_for(&minecraft, javas.as_deref());
        kit::card(ui, |ui| {
            match (need, &java, &javas) {
                (Some(need), Some(_), _) => {
                    ui.label(RichText::new(format!("Java {need} or newer is needed, and it's on this PC.")).color(kit::pal::mint()));
                }
                (Some(need), None, Some(_)) => {
                    ui.label(RichText::new(format!("This Minecraft needs Java {need}, which isn't on this PC yet.")).color(kit::pal::amber()));
                    ui.horizontal(|ui| {
                        if link(ui, "Get Java from Adoptium", accent(), true) {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://adoptium.net/temurin/releases/?version={need}")));
                        }
                        ui.add_space(12.0);
                        look_again = outline_button(ui, "Look again", true);
                    });
                }
                _ => {}
            }
            ui.horizontal(|ui| {
                ui.add_enabled(!busy, egui::Checkbox::new(&mut c.eula, "I accept Minecraft's EULA"));
                if link(ui, "Read it", accent(), true) {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(EULA_URL));
                }
            });
        });
        ui.add_space(12.0);

        if let Some(e) = &c.error {
            ui.add(egui::Label::new(RichText::new(e).color(kit::pal::error())).wrap());
            ui.add_space(8.0);
        }
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(&c.step).color(kit::pal::text_body()));
            });
            return;
        }
        let ready = c.ready(java.as_ref());
        ui.horizontal(|ui| {
            if primary_button(ui, "Create server", ready) {
                if let Some(java) = java.clone() {
                    c.begin(java, &taken, &egui);
                }
            }
            cancel = outline_button(ui, "Cancel", true);
        });
    });

    if look_again {
        page.find_java(&egui);
    }
    if cancel {
        page.create = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_a_folder_windows_accepts() {
        assert_eq!(folder_name("The boys 2!"), "the-boys-2");
        assert_eq!(folder_name("  ../.. "), "minecraft-server");
        assert_eq!(folder_name("CON"), "minecraft-server");
        assert_eq!(folder_name("com1"), "minecraft-server");
    }

    #[test]
    fn a_second_server_gets_its_own_port() {
        assert_eq!(free_port(&[]), None);
        assert_eq!(free_port(&[25570]), None);
        assert_eq!(free_port(&[25565, 25566]), Some(25567));
    }
}
