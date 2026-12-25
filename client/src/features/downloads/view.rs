//! The Downloads page: every file and folder the owner put up, standing on
//! neon shelves, and the picked one large on the stand beside them.

use banada_ui::{
    self as kit, fit, human_size, mono, plural,
    pieces::{self, Glyph, Plan, Press, Shape, Size},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use super::{now_secs, thing::Thing, Action, Downloads, List, Pack};
use crate::{
    features::{files, Cx},
    services,
};

/// Rows a folder lists on the stand before "and more".
const INSIDE_SHOWN: usize = 200;

fn words(ui: &mut egui::Ui, size: Size, say: &str, units: f32, color: Color32) -> egui::Response {
    ui.add(egui::Label::new(RichText::new(say).font(size.font(text, units)).color(color)).wrap())
}

/// How far along a thing's download is, 0 to 1.
fn done_of(cx: &Cx, downloads: &Downloads, key: &str) -> Option<f32> {
    let task = downloads.busy(key)?;
    Some(cx.tasks.get(task).and_then(|t| t.fraction).unwrap_or(0.0))
}

impl Downloads {
    pub(super) fn draw(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        pieces::page_roomy(ui, "downloads", |ui, size| {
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
            let things = self.things();
            let broken: Vec<(&str, &str)> = self
                .packs()
                .iter()
                .filter_map(|p| Some((p.entry.name.as_str(), p.tree.as_ref().err()?.as_str())))
                .collect();
            for (name, message) in &broken {
                words(ui, size, &format!("{name}: {message}"), 17.0, kit::pal::amber());
            }
            if things.is_empty() {
                self.without_things(ui, size, action);
                return;
            }
            let picked = self
                .picked
                .as_ref()
                .and_then(|key| things.iter().position(|(_, t)| t.key == *key))
                .unwrap_or(0);
            let plan = Plan { usual: &[1.9, 1.0], vast: &[1.9, 1.0], narrow: &[&[(0, 1.3), (1, 1.0)]] };
            pieces::columns(ui, size, "downloads", &plan, |ui, column| {
                if column == 0 {
                    self.shelves(ui, size, cx, &things, picked, action);
                } else {
                    let (pack, thing) = things[picked];
                    self.stand(ui, size, cx, pack, thing, action);
                }
            });
        });
    }

    /// Loading, nothing to get, or the list didn't load.
    fn without_things(&self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        pieces::middle(ui, size, "downloads-nothing", 620.0, |ui| match &self.list {
            List::Loading => {
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    words(ui, size, "Loading…", 17.0, kit::pal::muted());
                });
            }
            List::Loaded(_) => {
                let owner = self.owner.as_deref().unwrap_or("the owner");
                let say = format!("When {owner} puts files up, they show here.");
                pieces::nothing(ui, size, Sticker::FileFolder, "Nothing here yet", &say);
            }
            List::Failed(failed) => {
                let (title, say) = if failed.asleep {
                    ("Banada's site is asleep", "What you downloaded is still in your folder.".to_owned())
                } else {
                    ("Couldn't load the downloads list", format!("{}\nWhat you downloaded is still in your folder.", failed.message))
                };
                pieces::nothing(ui, size, Sticker::IglooAsleep, title, &say);
                ui.vertical_centered(|ui| {
                    if Press::new("Try again").show(ui, size) {
                        *action = Some(Action::Refresh);
                    }
                });
            }
        });
    }

    /// Where files go: pressing it picks another folder.
    fn saved_to(&self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        let say = self.saved_in.as_deref().map_or_else(|| "Choose where to save".to_owned(), |dir| format!("Saved to {}", shown_folder(dir)));
        let full = self.saved_in.as_deref().map_or_else(String::new, |dir| format!("{}\n", dir.display()));
        let tip = format!("{full}Change the folder downloads are saved in");
        if pieces::link(&say).icon(Glyph::Folder).quiet().tip(&tip).show(ui, size) {
            *action = Some(Action::ChooseFolder);
        }
    }

    fn shelves(&self, ui: &mut egui::Ui, size: Size, cx: &Cx, things: &[(&Pack, &Thing)], picked: usize, action: &mut Option<Action>) {
        let each = size.px(if size.narrow() { 112.0 } else { 190.0 });
        let room = ui.available_width();
        let across = ((room / each) as usize).max(1);
        let wide = room / across as f32;
        let now = now_secs();
        ui.scope(|ui| {
            // Side by side the ledges join into shelves.
            ui.spacing_mut().item_spacing = vec2(0.0, size.px(34.0));
            for (row, shelf) in things.chunks(across).enumerate() {
                // The names of a shelf may take one line or two: all as high as the highest.
                let names: Vec<_> = shelf.iter().map(|(_, t)| files::name_galley(ui, size, &t.name, wide - size.px(12.0))).collect();
                let high = names.iter().map(|g| g.size().y).fold(0.0, f32::max);
                ui.horizontal_top(|ui| {
                    for (i, ((_, thing), name)) in shelf.iter().zip(names).enumerate() {
                        let look = Tile {
                            on: row * across + i == picked,
                            new: self.is_new(thing, now),
                            have: self.have.contains_key(&thing.key),
                            done: done_of(cx, self, &thing.key),
                            high,
                        };
                        if self.tile(ui, size, thing, name, wide, &look) {
                            *action = Some(Action::Select(thing.key.clone()));
                        }
                    }
                });
            }
        });
        ui.add_space(size.px(30.0));
        let new = things.iter().filter(|(_, t)| self.is_new(t, now) && self.busy(&t.key).is_none()).count();
        // Side by side in the middle; under one another where they don't fit.
        let id = ui.scope_id().with("downloads-foot");
        let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
        let room = ui.available_width();
        let row = ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(size.px(28.0), size.px(8.0));
            ui.set_row_height(size.px(40.0));
            ui.add_space(((room - last) / 2.0).max(0.0));
            let from = ui.cursor().left();
            if new > 1 && Press::new(&format!("Get all {new} new")).show(ui, size) {
                *action = Some(Action::GetNew);
            }
            self.saved_to(ui, size, action);
            ui.min_rect().right() - from
        });
        let used = row.inner.min(room);
        if (used - last).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, used));
            ui.ctx().request_repaint();
        }
    }

    /// One thing on its ledge. True when pressed.
    fn tile(&self, ui: &mut egui::Ui, size: Size, thing: &Thing, name: std::sync::Arc<egui::Galley>, wide: f32, look: &Tile) -> bool {
        let object = size.px(if size.narrow() { 74.0 } else { 118.0 });
        let lift = size.px(14.0);
        let top = size.px(8.0) + object + lift;
        let height = top + size.px(6.0) + look.high + size.px(28.0) + size.px(18.0);
        let (rect, response) = ui.allocate_exact_size(vec2(wide, height), Sense::click());
        let state = match (look.done, look.have, look.new) {
            (Some(f), _, _) => format!("downloading, {:.0}%", f * 100.0),
            (None, true, _) => "downloaded".to_owned(),
            (None, false, true) => format!("new, {}", human_size(thing.size)),
            (None, false, false) => human_size(thing.size),
        };
        let said = format!("{}, {state}", thing.name);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, look.on, &said));
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        let painter = ui.painter();
        let hover = response.hovered() && !look.on;
        let up = if look.on { size.px(12.0) } else if hover { size.px(8.0) } else { 0.0 };
        let foot = rect.top() + size.px(8.0) + lift + object - up;
        let middle = rect.center().x;
        if look.on {
            let glow = Rect::from_center_size(pos2(middle, rect.top() + top - size.px(6.0)), vec2(wide * 0.55, size.px(10.0)));
            fit::soft(painter, glow, size.px(5.0), kit::pal::cyan().gamma_multiply(0.45 * kit::look().glow), size.px(34.0), false);
        }
        let art = Rect::from_min_max(pos2(middle - wide / 2.0 + size.px(8.0), foot - object), pos2(middle + wide / 2.0 - size.px(8.0), foot));
        match self.texture(ui.ctx(), thing) {
            Some(texture) => {
                let mut high = object * 0.82;
                if look.new {
                    // Picked, it rises: never up into its "NEW".
                    let badge = painter.layout_no_wrap("NEW".to_owned(), size.font(kit::mono_bold, 14.5), kit::pal::amber()).size().y;
                    high = high.min(foot - rect.top() - badge - size.px(4.0) - size.px(8.0).max(4.0));
                }
                let frame = vec2((object * 1.12).min(art.width()), high);
                let at = Rect::from_min_size(pos2(middle - frame.x / 2.0, foot - high), frame);
                framed(painter, size, at, &texture);
            }
            None => {
                let what = files::block_of(&thing.name, thing.is_folder);
                sticker::paint_in(painter, sticker::fitted(art, what, 1.0), what, Default::default());
            }
        }
        let mut y = rect.top() + top + size.px(6.0);
        let color = if look.on || hover { kit::pal::cyan() } else { kit::pal::text() };
        painter.galley_with_override_text_color(pos2(middle, y), name, color);
        y += look.high + size.px(14.0);
        match look.done {
            Some(fraction) => {
                let at = Rect::from_center_size(pos2(middle, y), vec2(wide * 0.7, size.px(8.0)));
                painter.rect_filled(at, at.height() / 2.0, kit::look().line);
                let full = Rect::from_min_size(at.min, vec2((at.width() * fraction.clamp(0.0, 1.0)).max(at.height()), at.height()));
                painter.rect_filled(full, full.height() / 2.0, kit::pal::mint());
            }
            None => {
                let (say, color) = if look.have {
                    ("Downloaded".to_owned(), kit::pal::muted())
                } else {
                    (human_size(thing.size), kit::pal::muted())
                };
                pieces::line(painter, size, pos2(middle, y), egui::Align2::CENTER_CENTER, text, 15.5, color, wide, &say);
            }
        }
        files::ledge(painter, size, rect, look.on);
        if look.new {
            let tag = painter.layout_no_wrap("NEW".to_owned(), size.font(kit::mono_bold, 14.5), kit::pal::amber());
            let pad = vec2(size.px(9.0), size.px(2.0));
            let at = Rect::from_min_size(pos2(rect.right() - size.px(8.0) - tag.size().x - 2.0 * pad.x, rect.top()), tag.size() + 2.0 * pad);
            painter.rect_filled(at, size.px(8.0), Color32::from_rgb(7, 11, 31));
            painter.rect_stroke(at, size.px(8.0), Stroke::new(size.px(1.5).max(1.0), kit::pal::amber()), StrokeKind::Inside);
            painter.galley(at.min + pad, tag, kit::pal::amber());
        }
        pieces::focus_ring(painter, size, rect.shrink(size.px(4.0)), &response);
        response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    /// The thing's picture on the graphics card, if it came with one.
    fn texture(&self, ctx: &egui::Context, thing: &Thing) -> Option<egui::TextureHandle> {
        let image = thing.picture.as_ref()?;
        let name = format!("download {}@{}", thing.key, thing.stamp);
        let texture = self
            .textures
            .borrow_mut()
            .entry(name.clone())
            .or_insert_with(|| ctx.load_texture(name, image.clone(), egui::TextureOptions::LINEAR))
            .clone();
        Some(texture)
    }

    /// The picked thing, large, with whatever can be seen of it.
    fn stand(&self, ui: &mut egui::Ui, size: Size, cx: &Cx, pack: &Pack, thing: &Thing, action: &mut Option<Action>) {
        ui.push_id(&thing.key, |ui| {
            pieces::glow_card(ui, size, kit::pal::cyan(), |ui| {
                ui.vertical_centered(|ui| {
                    self.stand_art(ui, size, thing);
                    let units = if size.narrow() { 21.0 } else { 28.0 };
                    ui.add(egui::Label::new(RichText::new(&thing.name).font(size.font(text_strong, units)).color(kit::pal::text())).wrap());
                    let mut about = Vec::new();
                    if thing.is_folder {
                        about.push(plural(thing.inside.len(), "file"));
                    }
                    about.push(human_size(thing.size));
                    if let Some(added) = thing.added {
                        about.push(files::day_words(added, now_secs(), &services::local_timestamp()));
                    }
                    ui.add(egui::Label::new(RichText::new(about.join(" · ")).font(size.font(mono, 15.5)).color(kit::pal::muted())).wrap());
                });
                if let Some(note) = &thing.note {
                    note_block(ui, size, note);
                }
                if thing.is_folder {
                    self.inside(ui, size, cx, pack, thing, action);
                }
                ui.vertical_centered(|ui| self.stand_keys(ui, size, cx, thing, action));
            });
        });
    }

    fn stand_art(&self, ui: &mut egui::Ui, size: Size, thing: &Thing) {
        let room = ui.available_width();
        if let Some(texture) = self.texture(ui.ctx(), thing) {
            let shape = texture.size_vec2();
            let wide = room.min(size.px(560.0));
            let high = (wide * shape.y / shape.x.max(1.0)).min(size.px(390.0));
            let (rect, _) = ui.allocate_exact_size(vec2(wide, high), Sense::hover());
            framed(ui.painter(), size, rect, &texture);
            return;
        }
        let small = thing.note.is_some() || thing.is_folder;
        let high = size.px(match (size.narrow(), small) {
            (true, _) => 90.0,
            (false, true) => 130.0,
            (false, false) => 250.0,
        });
        let what = files::block_of(&thing.name, thing.is_folder);
        let (rect, _) = ui.allocate_exact_size(vec2(room, high), Sense::hover());
        sticker::paint_in(ui.painter(), sticker::fitted(rect, what, 0.5), what, Default::default());
    }

    /// A folder's files, each to be had on its own.
    fn inside(&self, ui: &mut egui::Ui, size: Size, cx: &Cx, pack: &Pack, thing: &Thing, action: &mut Option<Action>) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for file in thing.inside.iter().take(INSIDE_SHOWN) {
                let key = super::thing::key_of(&pack.entry.id, &file.path);
                ui.push_id(&file.path, |ui| {
                    let row = vec2(ui.available_width(), size.px(52.0));
                    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                        ui.set_min_height(row.y);
                        if let Some(fraction) = done_of(cx, self, &key) {
                            let say = RichText::new(format!("{:.0}%", fraction * 100.0)).font(size.font(mono, 15.5));
                            ui.add(egui::Label::new(say.color(kit::pal::mint())).extend());
                        } else if self.have.contains_key(&key) {
                            ui.add(egui::Label::new(RichText::new("Got").font(size.font(mono, 15.5)).color(kit::pal::mint())).extend());
                        } else if pieces::link("Get").tip(&format!("Get {}", file.name)).show(ui, size) {
                            *action = Some(Action::Get(key.clone()));
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let what = files::block_of(&file.name, false);
                            let (art, _) = ui.allocate_exact_size(Vec2::splat(size.px(38.0)), Sense::hover());
                            sticker::paint_in(ui.painter(), sticker::fitted(art, what, 0.5), what, Default::default());
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let name = RichText::new(&file.name).font(size.font(text, 17.0)).color(kit::pal::text());
                                ui.add(egui::Label::new(name).truncate());
                                let amount = RichText::new(human_size(file.size)).font(size.font(mono, 14.5));
                                ui.add(egui::Label::new(amount.color(kit::pal::muted())).extend());
                            });
                        });
                    });
                });
                pieces::rule(ui);
            }
        });
        if thing.inside.len() > INSIDE_SHOWN {
            let more = format!("and {} more", thing.inside.len() - INSIDE_SHOWN);
            words(ui, size, &more, 15.5, kit::pal::muted());
        }
    }

    /// Download, stop, or find the copy.
    fn stand_keys(&self, ui: &mut egui::Ui, size: Size, cx: &Cx, thing: &Thing, action: &mut Option<Action>) {
        if let Some(problem) = self.failed.get(&thing.key) {
            words(ui, size, problem, 17.0, kit::pal::error());
        }
        if let Some(task) = self.busy(&thing.key) {
            let fraction = done_of(cx, self, &thing.key).unwrap_or(0.0);
            ui.scope(|ui| {
                ui.set_max_width(size.px(if size.shape == Shape::Tiny { 160.0 } else { 260.0 }));
                pieces::bar(ui, size, fraction, kit::pal::mint());
            });
            if cx.tasks.get(task).is_some_and(|t| t.cancellable) && Press::new("Cancel").small().quiet().show(ui, size) {
                *action = Some(Action::Cancel(task));
            }
        } else if self.have.contains_key(&thing.key) {
            let tip = "Shows it in its folder. Nothing is run.";
            if Press::new("Open").tint(kit::pal::mint()).tip(tip).show(ui, size) {
                *action = Some(Action::Open(thing.key.clone()));
            }
        } else if pieces::call(ui, size, "Download", true) {
            *action = Some(Action::Get(thing.key.clone()));
        }
    }
}

/// The folder as it is said: Windows' own Downloads by name, a long path by
/// its end.
fn shown_folder(dir: &std::path::Path) -> String {
    const MOST: usize = 40;
    if dirs::download_dir().is_some_and(|d| d == dir) {
        return "Downloads".to_owned();
    }
    let full = dir.display().to_string();
    let over = full.chars().count().saturating_sub(MOST);
    if over == 0 {
        return full;
    }
    format!("…{}", full.chars().skip(over + 1).collect::<String>())
}

/// What a tile shows besides the thing.
struct Tile {
    on: bool,
    new: bool,
    have: bool,
    done: Option<f32>,
    /// The height of the shelf's names.
    high: f32,
}

/// A picture in its amber frame, filling `rect` (what doesn't fit is cut off).
fn framed(painter: &egui::Painter, size: Size, rect: Rect, texture: &egui::TextureHandle) {
    let shape = texture.size_vec2();
    let (have, want) = (shape.x / shape.y.max(1.0), rect.width() / rect.height().max(1.0));
    let (u, v) = if have > want { (want / have, 1.0) } else { (1.0, have / want) };
    let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(u, v));
    let radius = size.px(8.0);
    fit::soft(painter, rect, radius, kit::pal::amber().gamma_multiply(0.4 * kit::look().glow), size.px(12.0), false);
    painter.add(egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(texture.id(), uv));
    painter.rect_stroke(rect, radius, Stroke::new(size.px(2.0).max(1.0), kit::pal::amber()), StrokeKind::Inside);
}

/// A text file's first lines, as they are.
fn note_block(ui: &mut egui::Ui, size: Size, note: &str) {
    let inset = size.px(14.0);
    let room = ui.available_width();
    let galley = pieces::lay(ui, size, note, mono, 15.0, kit::pal::muted(), room - inset);
    let (rect, response) = ui.allocate_exact_size(vec2(room, galley.size().y), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, note));
    let bar = Rect::from_min_size(rect.min, vec2(size.px(3.0).max(1.5), rect.height()));
    ui.painter().rect_filled(bar, 0.0, kit::pal::cyan());
    ui.painter().galley(pos2(rect.left() + inset, rect.top()), galley, kit::pal::muted());
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::HashMap, sync::mpsc};

    use banada_core::{catalog::CatalogEntry, manifest::Manifest};

    use super::super::{history, thing, Failed, Running, Tree};
    use super::*;
    use crate::services::{notify::Notifications, settings::SettingsStore, tasks::Tasks};

    /// A pack with a picture, a note, a torrent and a folder, as Banada Admin
    /// writes it.
    fn pack(id: &str) -> Pack {
        use base64::Engine as _;
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(360, 240, image::Rgba([40, 90, 160, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let picture = base64::engine::general_purpose::STANDARD.encode(png);
        let files: Vec<String> = [
            "village at night.png",
            "The Long Night.torrent",
            "server ip and codes, with a much longer name than most.txt",
            "LAN night stuff/map.zip",
            "LAN night stuff/setup.exe",
            "LAN night stuff/read me.txt",
        ]
        .iter()
        .map(|p| format!(r#"{{"location":"D","path":"{p}","sha256":"{}","size":84000000}}"#, "ab".repeat(32)))
        .collect();
        let json = format!(
            r#"{{"schema_version":3,"id":"{id}","game_id":"g","name":"Shared","version":"1.4.0","locations":{{"D":{{"kind":"downloads"}}}},"files":[{}],
                "previews":{{"village at night.png":{{"picture":"{picture}"}},"server ip and codes, with a much longer name than most.txt":{{"note":"play.example.net\nDoor code 4471\nBring a headset."}}}},
                "added":{{"village at night.png":{now},"The Long Night.torrent":{now}}}}}"#,
            files.join(","),
            now = now_secs(),
        );
        let entry: CatalogEntry = serde_json::from_value(serde_json::json!({
            "id": id, "name": "Shared", "version": "1.4.0", "experience": "files", "manifest_url": "manifests/x.json",
        }))
        .unwrap();
        let manifest = Manifest::parse(json.as_bytes()).unwrap();
        let tree = Tree::new(&manifest).unwrap();
        let things = thing::things(id, &tree, &manifest);
        Pack { entry, tree: Ok(tree), version: "1.4.0".into(), things }
    }

    fn page(list: List, picked: Option<&str>) -> Downloads {
        let (finished_tx, finished_rx) = mpsc::channel();
        let mut page = Downloads {
            list,
            loader: None,
            picked: picked.map(str::to_owned),
            owner: Some("Thomas".into()),
            quiet_load: false,
            failed: HashMap::new(),
            history: history::History::open(None),
            have: HashMap::new(),
            looked: None,
            running: Vec::new(),
            saved_in: Some("/home/someone/A rather long folder of Banada downloads".into()),
            finished_tx,
            finished_rx,
            message: None,
            textures: RefCell::default(),
        };
        page.look();
        page
    }

    #[test]
    fn downloads_fits() {
        let mut settings = SettingsStore::open(None).0;
        let mut tasks = Tasks::new(std::sync::Arc::new(|| {}));
        let mut notes = Notifications::default();
        let (stop, wait) = mpsc::channel::<()>();
        let task = tasks.spawn("Downloading".to_owned(), move |r| {
            r.progress(Some(0.4), "Downloading map.zip");
            let _ = wait.recv();
            services::tasks::Ended::Finished(String::new())
        });
        let packs = || List::Loaded(vec![pack("shared")]);
        let mut busy = page(packs(), Some("shared/LAN night stuff"));
        busy.running.push(Running { task, key: "shared/LAN night stuff".into() });
        let mut got = page(packs(), Some("shared/village at night.png"));
        got.have.insert("shared/village at night.png".into(), "/tmp/x".into());
        got.failed.insert("shared/village at night.png".into(), "The download stopped.".into());
        let failed = List::Failed(Failed { message: "Banada couldn't reach the server.".into(), asleep: true });
        let note = "shared/server ip and codes, with a much longer name than most.txt";
        for (name, page) in [
            ("Downloads", page(packs(), None)),
            ("Downloads, a note", page(packs(), Some(note))),
            ("Downloads, a folder running", busy),
            ("Downloads, downloaded", got),
            ("Downloads, nothing", page(List::Loaded(Vec::new()), None)),
            ("Downloads, site off", page(failed, None)),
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

    #[test]
    fn what_is_new_and_what_changed() {
        let mut page = page(List::Loaded(vec![pack("shared")]), None);
        let now = now_secs();
        let new = |page: &Downloads| page.things().iter().filter(|(_, t)| page.is_new(t, now)).count();
        assert_eq!(new(&page), 2);
        // Newest first: the two with a day, then the rest by name.
        let names: Vec<&str> = page.things().iter().map(|(_, t)| t.name.as_str()).collect();
        assert_eq!(names[..2], ["The Long Night.torrent", "village at night.png"]);

        // A copy fetched earlier, when the file was different.
        let saved = std::env::temp_dir().join(format!("banada-thing-{}", std::process::id()));
        std::fs::write(&saved, b"x").unwrap();
        page.history.add(history::Entry {
            pack_id: "shared".into(),
            pack: "Shared".into(),
            version: "1.3.0".into(),
            what: "village at night.png".into(),
            paths: vec![saved.clone()],
            bytes: 1,
            when: "2026-12-20 19:32:00".into(),
            got: vec!["shared/village at night.png@0000".into()],
        });
        page.look();
        assert!(!page.have.contains_key("shared/village at night.png"));
        assert_eq!(new(&page), 1);
        let updates = crate::features::Feature::updates(&page);
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].installed_version, "1.3.0");

        // Fetched again as it is now: it is here, and nothing is left to get.
        let stamp = page.things().iter().find(|(_, t)| t.name == "village at night.png").unwrap().1.stamp.clone();
        page.history.add(history::Entry {
            pack_id: "shared".into(),
            pack: "Shared".into(),
            version: "1.4.0".into(),
            what: "village at night.png".into(),
            paths: vec![saved.clone()],
            bytes: 1,
            when: "2026-12-25 03:00:00".into(),
            got: vec![format!("shared/village at night.png@{stamp}")],
        });
        page.look();
        assert_eq!(page.have.get("shared/village at night.png"), Some(&saved));
        assert!(crate::features::Feature::updates(&page).is_empty());
        std::fs::remove_file(saved).unwrap();
    }
}
