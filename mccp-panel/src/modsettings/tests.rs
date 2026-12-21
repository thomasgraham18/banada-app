//! The tab, drawn without a window and clicked like a person would, on a
//! scratch server folder.

use std::{fs, path::PathBuf};

use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, Rect};

use super::*;
use crate::{Header, Settings, Tab, TabCx};

const TOML: &str = "#General\r\n[general]\r\n\t#How often mobs spawn.\r\n\t#Range: 0 ~ 100\r\n\t#Default: 10\r\n\tspawnRate = 25\r\n\tenabled = true\r\n";

struct Pack {
    pushed: Vec<(String, bool)>,
}

impl ExtraTab for Pack {
    fn label(&self) -> &str {
        "Pack sync"
    }
    fn draw(&mut self, _: &mut egui::Ui, _: &mut TabCx) {}
    fn push_target(&self) -> Option<Result<String, String>> {
        Some(Ok("Igloo".into()))
    }
    fn push_config(&mut self, _: &Path, rel: &str, replace: bool) -> Result<PushResult, String> {
        self.pushed.push((rel.to_owned(), replace));
        Ok(if replace { PushResult::Copied } else { PushResult::WouldReplace })
    }
}

struct Rig {
    dir: PathBuf,
    ctx: egui::Context,
    page: McServerUi,
    settings: Settings,
    pack: Option<Pack>,
    texts: Vec<(String, Rect)>,
}

impl Rig {
    fn new(name: &str, pack: bool) -> Rig {
        let dir = std::env::temp_dir().join(format!("banada-modsettings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("config")).unwrap();
        fs::write(dir.join("server.properties"), "level-name=world\n").unwrap();
        fs::write(dir.join("config/alpha.toml"), TOML).unwrap();
        fs::write(dir.join("config/beta.json"), "{\"size\": 3}").unwrap();
        fs::write(dir.join("config/gamma.cfg"), "a=1\n").unwrap();
        let ctx = egui::Context::default();
        banada_ui::setup(&ctx);
        let mut page = McServerUi { tab: Tab::ModSettings, javas: Some(Vec::new()), ..McServerUi::default() };
        page.scan = Some(crate::Scan { folder: dir.clone(), info: mccp_core::mcserver::detect(&dir).map_err(|e| e.to_string()), mods: Ok(Vec::new()) });
        page.mod_settings.reload();
        let settings = Settings { server: Some(dir.clone()), ..Settings::default() };
        let mut rig = Rig { dir, ctx, page, settings, pack: pack.then(|| Pack { pushed: Vec::new() }), texts: Vec::new() };
        for _ in 0..200 {
            rig.frame(Vec::new());
            if rig.page.mod_settings.groups.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        rig.frame(Vec::new());
        rig
    }

    fn frame(&mut self, events: Vec<Event>) {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 1100.0))), events, ..Default::default() };
        let header = Header { kicker: None, title: "Server", subtitle: None };
        let (page, settings, pack) = (&mut self.page, &mut self.settings, &mut self.pack);
        let mut out = self.ctx.run_ui(input, |ui| {
            page.draw(ui, settings, &header, pack.as_mut().map(|p| p as &mut dyn ExtraTab));
        });
        out.textures_delta.clear();
        self.texts.clear();
        for s in &out.shapes {
            collect(&s.shape, &mut self.texts);
        }
    }

    fn shows(&self, text: &str) -> bool {
        // Buttons are drawn in capitals.
        self.texts.iter().any(|(t, _)| t.to_lowercase().contains(&text.to_lowercase()))
    }

    fn click(&mut self, text: &str) {
        let found = self.texts.iter().find(|(t, _)| t.to_lowercase() == text.to_lowercase());
        let at = found.unwrap_or_else(|| panic!("no \"{text}\" in {:?}", self.texts.iter().map(|(t, _)| t).collect::<Vec<_>>())).1.center();
        self.click_at(at);
    }

    fn click_at(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        self.frame(Vec::new());
        self.frame(Vec::new());
    }

    /// Replace a text field's contents.
    fn retype(&mut self, old: &str, new: &str) {
        self.click(old);
        let key = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        self.frame(vec![key(egui::Key::A, Modifiers::COMMAND)]);
        self.frame(vec![Event::Text(new.to_owned())]);
        self.frame(Vec::new());
    }

    fn file(&self, rel: &str) -> String {
        fs::read_to_string(self.dir.join(rel)).unwrap()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn collect(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.visual_bounding_rect())),
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
        _ => {}
    }
}

/// With no mods to match, every file is under "Other configs".
fn open_first(rig: &mut Rig) {
    rig.click("Other configs");
    assert!(rig.shows("spawnRate"), "{:?}", rig.texts);
}

#[test]
fn edit_save_and_restore() {
    let mut rig = Rig::new("edit", false);
    open_first(&mut rig);
    assert!(rig.shows("Default: 10"));
    assert!(!rig.shows("Push to client pack"));
    // Out of range: shown, and not saved.
    rig.retype("25", "500");
    assert!(rig.shows("must be 0 to 100"));
    rig.click("Save");
    assert_eq!(rig.file("config/alpha.toml"), TOML);
    rig.retype("500", "40");
    rig.click("Save");
    assert_eq!(rig.file("config/alpha.toml"), TOML.replace("25", "40"));
    // Back again, from the backups.
    rig.click("Backups · 1");
    rig.click("Restore");
    assert_eq!(rig.file("config/alpha.toml"), TOML);
    assert!(rig.shows("Backups · 2"));
}

#[test]
fn switch_and_reset_to_default() {
    let mut rig = Rig::new("switch", false);
    open_first(&mut rig);
    rig.click("Off");
    rig.click("Reset");
    rig.click("Save");
    assert_eq!(rig.file("config/alpha.toml"), TOML.replace("25", "10").replace("true", "false"));
}

#[test]
fn unsaved_changes_are_asked_about() {
    let mut rig = Rig::new("leave", false);
    open_first(&mut rig);
    rig.click("Off");
    rig.click("beta.json");
    assert!(rig.shows("Save the changes to alpha.toml?"));
    rig.click("Save and go");
    assert_eq!(rig.file("config/alpha.toml"), TOML.replace("true", "false"));
    assert!(rig.shows("size"));
}

#[test]
fn search_finds_settings_in_other_files() {
    let mut rig = Rig::new("search", false);
    rig.page.mod_settings.search = "mobs spawn".into();
    rig.frame(Vec::new());
    rig.click("Other configs");
    assert!(rig.shows("spawnRate"));
    assert!(!rig.texts.iter().any(|(t, _)| t == "enabled"));
    rig.page.mod_settings.search = "nothing like this".into();
    rig.frame(Vec::new());
    assert!(rig.shows("No setting matches."));
}

#[test]
fn starting_over_deletes_after_a_backup() {
    let mut rig = Rig::new("reset", false);
    open_first(&mut rig);
    rig.click("Start over…");
    assert!(rig.dir.join("config/alpha.toml").exists());
    rig.click("Yes, start over");
    assert!(!rig.dir.join("config/alpha.toml").exists());
    rig.click("Restore");
    assert_eq!(rig.file("config/alpha.toml"), TOML);
}

#[test]
fn pushing_asks_before_replacing() {
    let mut rig = Rig::new("push", true);
    open_first(&mut rig);
    rig.click("Push to client pack");
    assert!(rig.shows("Replace the pack's copy?"));
    rig.click("Yes, replace it");
    assert_eq!(rig.pack.as_ref().unwrap().pushed, [("config/alpha.toml".to_owned(), false), ("config/alpha.toml".to_owned(), true)]);
    assert!(rig.shows("Copied config/alpha.toml into Igloo."));
}

#[test]
fn pushing_a_password_is_asked_about_first() {
    let mut rig = Rig::new("secret", true);
    fs::write(rig.dir.join("config/alpha.toml"), "botToken = \"abc\"\nspawnRate = 1\n").unwrap();
    open_first(&mut rig);
    rig.click("Push to client pack");
    assert!(rig.shows("botToken"));
    assert!(rig.pack.as_ref().unwrap().pushed.is_empty());
    rig.click("Copy it anyway");
    assert_eq!(rig.pack.as_ref().unwrap().pushed.len(), 1);
}

#[test]
fn text_files_open_as_text_and_keep_line_ends() {
    let mut rig = Rig::new("text", false);
    open_first(&mut rig);
    rig.click("Text");
    let open = rig.page.mod_settings.open.as_ref().unwrap();
    assert_eq!(open.working, TOML);
    rig.click("gamma.cfg");
    assert!(rig.page.mod_settings.view == View::Text);
    assert_eq!(view::line_changes("a\nb\nb", "b\nc"), (vec!["a", "b"], vec!["c"]));
}

#[test]
fn restart_badge_only_after_a_change_while_running() {
    let mut rig = Rig::new("badge", false);
    open_first(&mut rig);
    let dir = rig.dir.clone();
    written(&mut rig.page, &dir, false);
    assert!(!rig.page.mod_settings.restart_needed());
    written(&mut rig.page, &dir, true);
    assert!(rig.page.mod_settings.restart_needed());
    rig.page.mod_settings.server_started();
    assert!(!rig.page.mod_settings.restart_needed());
}
