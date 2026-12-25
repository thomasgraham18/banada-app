//! The Downloads page: the packs at the left, the picked one's card with its
//! files, where they are saved and what was downloaded before.

use banada_ui::{
    self as kit, fit, human_size, mono, plural,
    pieces::{self, Glyph, Plan, Press, Shape, Size, Tick},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Layout, Rect, RichText, Sense};

use super::{tree::Node, Action, Downloads, List, Pack};
use crate::{
    features::{files, is_newer, Cx},
    services,
};

/// A pack keeps the sticker its id picks.
const STICKERS: [Sticker; 8] = [
    Sticker::SnowGlobe,
    Sticker::SnowFort,
    Sticker::PaperStar,
    Sticker::SnowLantern,
    Sticker::Balloon,
    Sticker::Kite,
    Sticker::Spruce,
    Sticker::Cocoa,
];

fn sticker_of(id: &str) -> Sticker {
    let hash = id.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    STICKERS[hash as usize % STICKERS.len()]
}

/// "1 file", "4 files".
fn files_words(n: usize) -> String {
    plural(n, "file")
}

fn words(ui: &mut egui::Ui, size: Size, say: &str, units: f32, color: egui::Color32) -> egui::Response {
    ui.add(egui::Label::new(RichText::new(say).font(size.font(text, units)).color(color)).wrap())
}

impl Downloads {
    /// The picked pack's place in the list.
    fn picked_in(&self, packs: &[Pack]) -> usize {
        self.picked.as_ref().and_then(|id| packs.iter().position(|p| p.entry.id == *id)).unwrap_or(0)
    }

    pub(super) fn draw(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        pieces::page(ui, "downloads", |ui, size| {
            let refresh = pieces::top(
                ui,
                size,
                |ui| files::switch(ui, size, cx.settings.get(), super::ID),
                |ui| Press::new("Refresh").quiet().icon(Glyph::Again).enabled(self.loader.is_none()).show(ui, size),
            );
            if refresh {
                *action = Some(Action::Refresh);
            }
            if let Some(message) = &self.message {
                words(ui, size, message, 17.0, kit::pal::amber());
            }
            match &self.list {
                List::Loaded(packs) if !packs.is_empty() => self.with_packs(ui, size, cx, packs, action),
                _ => self.without_packs(ui, size, cx, action),
            }
        });
    }

    /// Loading, nothing to get, or the list didn't load.
    fn without_packs(&self, ui: &mut egui::Ui, size: Size, cx: &Cx, action: &mut Option<Action>) {
        let plan = Plan { usual: &[1.3, 1.0], vast: &[1.3, 1.0], narrow: &[&[(0, 1.0), (1, 1.0)]] };
        pieces::columns(ui, size, "downloads-none", &plan, |ui, column| {
            if column == 1 {
                self.saved_to(ui, size, cx, action);
                pieces::gap(ui, size);
                self.before(ui, size, action);
                return;
            }
            pieces::middle(ui, size, "nothing", 620.0, |ui| match &self.list {
                List::Loading => {
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        words(ui, size, "Loading…", 17.0, kit::pal::muted());
                    });
                }
                List::Loaded(_) => {
                    let owner = self.owner.as_deref().unwrap_or("the owner");
                    let say = format!("When {owner} puts files up, they show here.");
                    pieces::nothing(ui, size, Sticker::IconDownloads, "Nothing to download yet", &say);
                }
                List::Failed(failed) => {
                    let title = if failed.asleep { "Banada's site is asleep" } else { "Couldn't load the downloads list" };
                    let say = format!("{}\nWhat you downloaded is still in your folder.", failed.message);
                    pieces::nothing(ui, size, Sticker::IglooAsleep, title, &say);
                    ui.vertical_centered(|ui| {
                        if Press::new("Try again").show(ui, size) {
                            *action = Some(Action::Refresh);
                        }
                    });
                }
            });
        });
    }

    fn with_packs(&self, ui: &mut egui::Ui, size: Size, cx: &Cx, packs: &[Pack], action: &mut Option<Action>) {
        // The packs' column has its width; the other two share what is left.
        let room = ui.available_width() / size.u;
        let (usual, vast) = {
            let share = |list: f32, gap: f32, a: f32, b: f32| {
                let free = (room - list - 2.0 * gap).max(2.0);
                [list, free * a / (a + b), free * b / (a + b)]
            };
            (share(340.0, 48.0, 1.25, 1.0), share(460.0, 72.0, 1.1, 0.9))
        };
        let narrow_list = [(0, 270.0), (1, (room - 302.0).max(270.0))];
        let narrow: [&[(usize, f32)]; 2] = [&narrow_list, &[(2, 1.0)]];
        let plan = Plan { usual: &usual, vast: &vast, narrow: &narrow };
        let picked = self.picked_in(packs);
        pieces::columns(ui, size, "downloads", &plan, |ui, column| match column {
            0 => {
                self.list_of(ui, size, cx, packs, picked, action);
                if !size.narrow() {
                    pieces::gap(ui, size);
                    self.saved_to(ui, size, cx, action);
                }
            }
            1 => self.card_of(ui, size, cx, picked, &packs[picked], action),
            _ => {
                if size.narrow() {
                    self.saved_to(ui, size, cx, action);
                    pieces::gap(ui, size);
                }
                self.before(ui, size, action);
            }
        });
    }

    fn list_of(&self, ui: &mut egui::Ui, size: Size, cx: &Cx, packs: &[Pack], picked: usize, action: &mut Option<Action>) {
        let owner = self.owner.as_deref().unwrap_or("the owner");
        pieces::label(ui, size, &format!("From {owner}"));
        ui.add_space(size.px(2.0));
        for (i, pack) in packs.iter().enumerate() {
            let running = self.running.iter().find(|r| r.pack == pack.entry.id).and_then(|r| cx.tasks.get(r.task));
            let newer = self.history.newest_version(&pack.entry.id, &pack.entry.name).is_some_and(|have| is_newer(&pack.version, have));
            let about = match &pack.tree {
                Ok(tree) => format!("{} · {}", files_words(tree.files.len()), human_size(tree.root.size)),
                Err(_) => "Its file list didn't load".to_owned(),
            };
            let note = if let Some(task) = running {
                Some((format!("Downloading {:.0}%", task.fraction.unwrap_or(0.0) * 100.0), kit::accent()))
            } else if self.failed.contains_key(&pack.entry.id) {
                Some(("Didn't work".to_owned(), kit::pal::error()))
            } else {
                newer.then(|| ("New version".to_owned(), kit::pal::amber()))
            };
            if pack_button(ui, size, &pack.entry.id, &pack.entry.name, &about, note, i == picked) {
                *action = Some(Action::Show(pack.entry.id.clone()));
            }
        }
    }

    /// Where files go.
    fn saved_to(&self, ui: &mut egui::Ui, size: Size, cx: &Cx, action: &mut Option<Action>) {
        pieces::label(ui, size, "Saved to");
        let dir = Self::destination(cx);
        let change = if dir.is_some() { "Change folder" } else { "Choose folder" };
        let shown = dir.map_or_else(|| "No folder yet".to_owned(), |d| d.display().to_string());
        ui.horizontal(|ui| {
            let (art, _) = ui.allocate_exact_size(size.fit(egui::Pos2::ZERO).vec(50.0, 62.0), Sense::hover());
            let square = Rect::from_center_size(art.center(), size.fit(egui::Pos2::ZERO).vec(50.0, 46.0));
            sticker::paint_in(ui.painter(), sticker::fitted(square, Sticker::TreatJar, 0.5), Sticker::TreatJar, Default::default());
            ui.add(egui::Label::new(RichText::new(shown).font(size.font(mono, 17.0))).wrap());
        });
        pieces::rule(ui);
        ui.add_space(size.px(8.0));
        ui.horizontal_wrapped(|ui| {
            if Press::new(change).small().show(ui, size) {
                *action = Some(Action::ChooseFolder);
            }
            if cx.settings.get().downloads_folder.is_some() && Press::new("Use Downloads folder").small().quiet().show(ui, size) {
                *action = Some(Action::UseDefaultFolder);
            }
        });
    }

    fn before(&self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        let any = !self.history.entries().is_empty();
        let clear = pieces::head(ui, size, "Downloaded before", |ui| any && pieces::link("Clear history").quiet().show(ui, size));
        if clear {
            *action = Some(Action::ClearHistory);
        }
        if !any {
            words(ui, size, "Nothing downloaded yet.", 17.0, kit::pal::muted());
            return;
        }
        let today = services::local_date();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, entry) in self.history.entries().iter().enumerate() {
                let said = format!("{} · {} · {}", entry.what, human_size(entry.bytes), files::when_words(&entry.when, &today));
                let place = entry.paths.first().map(|p| p.display().to_string()).unwrap_or_default();
                ui.push_id(i, |ui| {
                    pieces::row(ui, size, None, &entry.pack, &said, |ui| {
                        if pieces::link("Show in folder").icon(Glyph::Folder).tip(&place).show(ui, size) {
                            *action = Some(Action::ShowInFolder(i));
                        }
                    });
                });
            }
        });
    }

    /// The picked pack: what it is, what's in it, and getting it.
    fn card_of(&self, ui: &mut egui::Ui, size: Size, cx: &Cx, i: usize, pack: &Pack, action: &mut Option<Action>) {
        let have = self.history.newest_version(&pack.entry.id, &pack.entry.name);
        let newer = have.filter(|have| is_newer(&pack.version, have));
        ui.push_id(&pack.entry.id, |ui| {
            pieces::glow_card(ui, size, kit::accent(), |ui| {
                pack_head(ui, size, pack);
                if let Some(have) = newer {
                    let say = format!("You have {have}. The new one is saved next to it, and yours stays.");
                    words(ui, size, &say, 17.0, kit::pal::amber());
                }
                let tree = match &pack.tree {
                    Ok(tree) => tree,
                    Err(message) => {
                        words(ui, size, message, 17.0, kit::pal::error());
                        return;
                    }
                };
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let pressed = pieces::head(ui, size, "What's in it", |ui| {
                        let all = pieces::link("All").show(ui, size);
                        let mut none = pieces::link("None");
                        if pack.selected.is_empty() {
                            none = none.quiet();
                        }
                        let none = none.show(ui, size);
                        (all || none).then_some(all)
                    });
                    if let Some(on) = pressed {
                        *action = Some(Action::Tick(i, tree.root.file_paths(), on));
                    }
                    // The two links stand a little under their label.
                    ui.add_space(size.px(8.0));
                    for child in tree.root.children.values() {
                        draw_node(ui, size, i, pack, child, 0, action);
                    }
                });
                if let Some(problem) = self.failed.get(&pack.entry.id) {
                    words(ui, size, problem, 17.0, kit::pal::error());
                }
                let mut running = self.running.iter().filter(|r| r.pack == pack.entry.id).filter_map(|r| cx.tasks.get(r.task)).peekable();
                if running.peek().is_some() {
                    for task in running {
                        progress(ui, size, cx, task, action);
                    }
                    return;
                }
                let picked = tree.files.iter().filter(|f| pack.selected.contains(f.path.as_str()));
                let (count, bytes) = picked.fold((0, 0u64), |(n, b), f| (n + 1, b.saturating_add(f.size)));
                ui.horizontal_wrapped(|ui| {
                    let some = count > 0 && count < tree.files.len();
                    if some {
                        if pieces::call(ui, size, &format!("Download {}", files_words(count)), true) {
                            *action = Some(Action::Download(i, Some(pack.selected.clone())));
                        }
                        pieces::muted(ui, size, &human_size(bytes));
                        if pieces::link(&format!("or everything, {}", human_size(tree.root.size))).show(ui, size) {
                            *action = Some(Action::Download(i, None));
                        }
                    } else {
                        let label = if newer.is_some() { "Download new version" } else { "Download all" };
                        if pieces::call(ui, size, label, true) {
                            *action = Some(Action::Download(i, None));
                        }
                        pieces::muted(ui, size, &human_size(tree.root.size));
                    }
                });
            });
        });
    }
}

/// The sticker, name, version and what it is.
fn pack_head(ui: &mut egui::Ui, size: Size, pack: &Pack) {
    let what = sticker_of(&pack.entry.id);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size.px(20.0);
        if size.shape != Shape::Tiny {
            let side = size.px(if size.narrow() { 84.0 } else { 116.0 });
            let high = side.min(ui.available_width() / 4.0);
            let (rect, _) = ui.allocate_exact_size(vec2(high * what.size().x / what.size().y, high), Sense::hover());
            sticker::paint_in(ui.painter(), rect, what, Default::default());
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = size.px(6.0);
            let gap = size.px(10.0);
            let name = RichText::new(&pack.entry.name).font(size.font(text_strong, 28.0));
            let wide = |say: &str, font| ui.painter().layout_no_wrap(say.to_owned(), font, egui::Color32::PLACEHOLDER).size().x;
            let tag = wide(&pack.version, size.font(kit::mono_bold, 14.5)) + size.px(18.0);
            // Beside the name where both fit, else under it.
            let beside = wide(&pack.entry.name, size.font(text_strong, 28.0)) + gap + tag <= ui.available_width();
            let version = |ui: &mut egui::Ui| {
                if !pack.version.is_empty() {
                    pieces::tag(ui, size, &pack.version, kit::accent());
                }
            };
            if beside {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.add(egui::Label::new(name).extend());
                    version(ui);
                });
            } else {
                ui.add(egui::Label::new(name).wrap());
                version(ui);
            }
            if !pack.entry.description.is_empty() {
                words(ui, size, &pack.entry.description, 17.0, kit::pal::muted());
            }
        });
    });
}

fn progress(ui: &mut egui::Ui, size: Size, cx: &Cx, task: &services::tasks::TaskInfo, action: &mut Option<Action>) {
    let fraction = task.fraction.unwrap_or(0.0);
    pieces::walk(ui, size, fraction, None, None, files::walker(ui, cx.settings.get()));
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if task.cancellable && Press::new("Cancel").small().quiet().show(ui, size) {
                *action = Some(Action::Cancel(task.id));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let say = match task.fraction {
                    Some(f) => format!("{}, {:.0}%", task.status, f * 100.0),
                    None => task.status.clone(),
                };
                words(ui, size, &say, 17.0, kit::pal::text());
            });
        });
    });
}

/// One pack in the list: its sticker, name, size and what's new about it.
fn pack_button(
    ui: &mut egui::Ui,
    size: Size,
    id: &str,
    name: &str,
    about: &str,
    note: Option<(String, egui::Color32)>,
    on: bool,
) -> bool {
    let width = ui.available_width();
    let (pad_x, pad_y, gap) = (size.px(14.0), size.px(10.0), size.px(16.0));
    let art = size.fit(egui::Pos2::ZERO).vec(68.0, 64.0);
    let room = (width - 2.0 * pad_x - gap - art.x).max(1.0);
    let lay = |say: &str, of: fn(f32) -> egui::FontId, units: f32| ui.painter().layout(say.to_owned(), size.font(of, units), egui::Color32::PLACEHOLDER, room);
    let head = lay(name, text_strong, 18.5);
    let under = lay(about, text, 15.5);
    let note = note.map(|(say, color)| (lay(&say, text, 15.5), color));
    let texts = head.size().y + under.size().y + note.as_ref().map_or(0.0, |(g, _)| g.size().y);
    let height = (texts + 2.0 * pad_y).max(size.px(86.0));
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let said = match &note {
        Some((g, _)) => format!("{name}, {about}, {}", g.text()),
        None => format!("{name}, {about}"),
    };
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &said));
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let painter = ui.painter();
    let radius = size.px(18.0);
    if on {
        let glow = kit::look().glow;
        if glow > 0.0 {
            fit::soft(painter, rect, radius, kit::accent().gamma_multiply(0.42 * glow), size.px(16.0), false);
        }
        painter.rect_stroke(rect, radius, egui::Stroke::new(size.px(2.0).max(1.5), kit::accent()), egui::StrokeKind::Inside);
    }
    let what = sticker_of(id);
    let square = Rect::from_min_size(pos2(rect.left() + pad_x, rect.center().y - art.y / 2.0), art);
    sticker::paint_in(painter, sticker::fitted(square, what, 0.5), what, Default::default());
    let x = square.right() + gap;
    let mut y = rect.center().y - texts / 2.0;
    let color = if response.hovered() && !on { kit::accent() } else { kit::pal::text() };
    let high = head.size().y;
    painter.galley(pos2(x, y), head, color);
    y += high;
    let high = under.size().y;
    painter.galley(pos2(x, y), under, kit::pal::muted());
    y += high;
    if let Some((galley, color)) = note {
        painter.galley(pos2(x, y), galley, color);
    }
    if response.has_focus() {
        painter.rect_stroke(rect.expand(size.px(3.0)), radius, egui::Stroke::new(size.px(3.0).max(1.5), kit::pal::text()), egui::StrokeKind::Outside);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The fold button of a folder: a chevron, pointing right while folded.
fn fold(ui: &mut egui::Ui, size: Size, folded: bool, folder: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(size.fit(egui::Pos2::ZERO).vec(28.0, 34.0), Sense::click());
    let name = format!("{} {folder}", if folded { "Open" } else { "Fold" });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let color = if response.hovered() { kit::pal::text() } else { kit::pal::muted() };
    let c = rect.center();
    let p = |x: f32, y: f32| c + size.fit(egui::Pos2::ZERO).vec(x, y);
    let points = if folded { vec![p(-2.5, -5.5), p(3.0, 0.0), p(-2.5, 5.5)] } else { vec![p(-5.5, -2.5), p(0.0, 3.0), p(5.5, -2.5)] };
    ui.painter().add(egui::Shape::line(points, egui::Stroke::new(size.px(1.7).max(1.0), color)));
    if response.has_focus() {
        ui.painter().rect_stroke(rect, size.px(8.0), egui::Stroke::new(size.px(2.0).max(1.5), kit::pal::text()), egui::StrokeKind::Inside);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// One line of the pack's files, then its children if it's an open folder.
fn draw_node(ui: &mut egui::Ui, size: Size, i: usize, pack: &Pack, node: &Node, depth: usize, action: &mut Option<Action>) {
    let (on, total) = node.ticked(&pack.selected);
    let state = match on {
        0 => Tick::Off,
        n if n == total => Tick::On,
        _ => Tick::Partly,
    };
    let folded = pack.collapsed.contains(&node.path);
    ui.add_space(size.px(3.0));
    ui.push_id(&node.path, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size.px(10.0);
            ui.spacing_mut().interact_size.y = size.px(36.0);
            ui.add_space(size.px(32.0) * (depth as f32).min(8.0));
            if node.is_folder() {
                if fold(ui, size, folded, &node.path) {
                    *action = Some(Action::Fold(i, node.path.clone()));
                }
            } else {
                ui.add_space(size.px(28.0) + ui.spacing().item_spacing.x);
            }
            // As high as a tick from the start, so the parts sit level.
            let rest = vec2(ui.available_width(), size.px(36.0));
            ui.allocate_ui_with_layout(rest, Layout::right_to_left(Align::Center), |ui| {
                ui.set_min_height(rest.y);
                let amount = RichText::new(human_size(node.size)).font(size.font(mono, 15.5)).color(kit::pal::muted());
                ui.add(egui::Label::new(amount).extend());
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    // A half-ticked folder becomes fully ticked.
                    if pieces::tick(ui, size, state, &node.name, node.is_folder(), true) {
                        *action = Some(Action::Tick(i, node.file_paths(), on < total));
                    }
                });
            });
        });
    });
    ui.add_space(size.px(3.0));
    pieces::rule(ui);
    if node.is_folder() && !folded {
        for child in node.children.values() {
            draw_node(ui, size, i, pack, child, depth + 1, action);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, sync::mpsc};

    use banada_core::{catalog::CatalogEntry, manifest::Manifest};

    use super::super::{history, Failed, Running, Tree};
    use super::*;
    use crate::services::{notify::Notifications, settings::SettingsStore, tasks::Tasks};

    fn pack(id: &str, name: &str) -> Pack {
        let files: Vec<String> = ["shaderpacks/Northern Lights v3.zip", "shaderpacks/Northern Lights v3 lite with a long name.zip", "settings/potato.txt", "Read me first.txt"]
            .iter()
            .map(|p| format!(r#"{{"location":"D","path":"{p}","sha256":"{}","size":84000000}}"#, "ab".repeat(32)))
            .collect();
        let json = format!(
            r#"{{"schema_version":3,"id":"{id}","game_id":"g","name":"{name}","version":"1.4.0","locations":{{"D":{{"kind":"downloads"}}}},"files":[{}]}}"#,
            files.join(",")
        );
        let entry: CatalogEntry = serde_json::from_value(serde_json::json!({
            "id": id, "name": name, "version": "1.4.0", "experience": "files", "manifest_url": "manifests/x.json",
            "description": "The shaders and light settings for the server, with a look for slow PCs too.",
        }))
        .unwrap();
        Pack {
            entry,
            tree: Tree::new(&Manifest::parse(json.as_bytes()).unwrap()),
            version: "1.4.0".into(),
            selected: BTreeSet::from(["Read me first.txt".to_owned()]),
            collapsed: BTreeSet::new(),
        }
    }

    fn page(list: List) -> Downloads {
        let (finished_tx, finished_rx) = mpsc::channel();
        let mut history = history::History::open(None);
        history.add(history::Entry {
            pack_id: "shaders".into(),
            pack: "Banada shader pack".into(),
            version: "1.3.0".into(),
            what: "Whole pack".into(),
            paths: vec!["/home/someone/Downloads/Banada shader pack".into()],
            bytes: 109_000_000,
            when: "2026-12-20 19:32:00".into(),
        });
        Downloads {
            list,
            loader: None,
            picked: None,
            owner: Some("Thomas".into()),
            quiet_load: false,
            failed: Default::default(),
            history,
            running: Vec::new(),
            finished_tx,
            finished_rx,
            message: None,
        }
    }

    #[test]
    fn downloads_fits() {
        let mut settings = SettingsStore::open(None).0;
        settings.update(|s| {
            s.buddy.name = "Biscuit".into();
            s.downloads_folder = Some("/home/someone/Banada downloads".into());
        });
        let mut tasks = Tasks::new(std::sync::Arc::new(|| {}));
        let mut notes = Notifications::default();
        let (stop, wait) = mpsc::channel::<()>();
        let task = tasks.spawn("Downloading".to_owned(), move |r| {
            r.progress(Some(0.4), "Downloading Northern Lights v3.zip");
            let _ = wait.recv();
            services::tasks::Ended::Finished(String::new())
        });
        let packs = || List::Loaded(vec![pack("shaders", "Banada shader pack"), pack("worlds", "Our old worlds, every one from before the big move")]);
        let mut busy = page(packs());
        busy.running.push(Running { task, pack: "shaders".into() });
        let failed = List::Failed(Failed { message: "Banada couldn't reach the server.".into(), asleep: true });
        for (name, page) in [
            ("Downloads", page(packs())),
            ("Downloads, running", busy),
            ("Downloads, nothing", page(List::Loaded(Vec::new()))),
            ("Downloads, site off", page(failed)),
        ] {
            crate::shell::sizes::fits(name, |ui| {
                let ctx = ui.ctx().clone();
                drop(tasks.poll());
                let cx = Cx { tasks: &mut tasks, notes: &mut notes, settings: &mut settings, egui: &ctx, friends: &[] };
                page.draw(ui, &cx, &mut None);
            });
        }
        drop(stop);
    }
}
