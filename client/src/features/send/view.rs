//! The Send files page: the box to drop files on, what waits or is on its
//! way, and what was sent.

use banada_ui::{
    self as kit, fit, human_size, mono,
    pieces::{self, Plan, Press, Size},
    sticker::{self, Sticker},
    text, text_strong,
    tip::Tip as _,
};
use eframe::egui::{self, pos2, vec2, Align, Layout, Rect, RichText, Sense, Vec2};

use super::{outbox::Item, Action, SendFiles};
use crate::{
    features::{files, Cx},
    services::{self, tasks::TaskInfo},
};

fn words(ui: &mut egui::Ui, size: Size, say: &str, units: f32, color: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(say).font(size.font(text, units)).color(color)).wrap());
}

impl SendFiles {
    pub(super) fn draw(&mut self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        pieces::page_roomy(ui, "send", |ui, size| {
            // The simple Banada has its own tabs, and nothing else is up there.
            if !crate::shell::is_simple(cx.settings.get()) {
                pieces::top(ui, size, |ui| files::switch(ui, size, cx.settings.get(), "send"), |_| {});
            }
            let task = self.running.and_then(|t| cx.tasks.get(t)).cloned();
            let plan = Plan { usual: &[1.0], vast: &[1.0], narrow: &[&[(0, 1.0)]] };
            pieces::columns(ui, size, "send", &plan, |ui, _| {
                // One column in the middle, however wide the window is.
                let room = ui.available_width();
                let wide = room.min(size.px(1320.0));
                ui.horizontal_top(|ui| {
                    ui.add_space((room - wide) / 2.0);
                    ui.vertical(|ui| {
                        ui.set_width(wide);
                        self.sled(ui, size, task.as_ref(), action);
                        if self.outbox.sent().next().is_some() {
                            pieces::gap(ui, size);
                            ui.add_space(size.px(18.0));
                            self.sent_shelf(ui, size, action);
                        }
                    });
                });
            });
        });
    }

    /// The box to drop files on, or what is loaded and where it is going.
    fn sled(&mut self, ui: &mut egui::Ui, size: Size, task: Option<&TaskInfo>, action: &mut Option<Action>) {
        // While one send is under way, only what was added since waits.
        let (away, waiting): (Vec<Item>, Vec<Item>) =
            self.outbox.waiting().cloned().partition(|i| task.is_some() && self.batch.contains(&i.upload));
        if let Some(message) = &self.message {
            words(ui, size, message, 17.0, kit::pal::amber());
        }
        if let Some(task) = task {
            self.on_the_way(ui, size, &away, task, action);
            if !waiting.is_empty() {
                pieces::gap(ui, size);
                load(ui, size, &waiting, false, 0.0, action);
            }
            return;
        }
        if waiting.is_empty() {
            if drop_zone(ui, size) {
                *action = Some(Action::Pick);
            }
            return;
        }
        load(ui, size, &waiting, true, 0.0, action);
        let owner = self.owner().to_owned();
        ui.add_space(size.px(18.0));
        ui.vertical_centered(|ui| {
            // Said once where it is the same for all of them.
            let mut said: Vec<&str> = waiting.iter().filter_map(|i| i.problem.as_deref()).collect();
            said.dedup();
            let any = !said.is_empty();
            for problem in said {
                words(ui, size, problem, 17.0, kit::pal::text());
            }
            if any {
                ui.add_space(size.px(16.0));
            }
            ui.scope(|ui| {
                ui.set_max_width(size.px(560.0));
                note_field(ui, size, &mut self.note, &format!("A note for {owner}, if you like"));
            });
            ui.add_space(size.px(12.0));
            let send = match waiting.len() {
                1 => "Send".to_owned(),
                n => format!("Send {n}"),
            };
            if pieces::call(ui, size, &send, true) {
                *action = Some(Action::Send);
            }
        });
    }

    fn on_the_way(&self, ui: &mut egui::Ui, size: Size, away: &[Item], task: &TaskInfo, action: &mut Option<Action>) {
        // What is being sent slides off to the right, once.
        // Tests skip it: they read where the words stand, and these leave the page.
        let gone = if services::animations_on() && !cfg!(test) {
            ui.ctx().animate_bool_with_time(egui::Id::unique(("send-away", task.id)), true, 1.1)
        } else {
            1.0
        };
        load(ui, size, away, false, gone, &mut None);
        let owner = self.owner();
        ui.vertical_centered(|ui| {
            ui.add_space(size.px(24.0));
            pieces::label(ui, size, &format!("On the way to {owner}"));
            ui.scope(|ui| {
                ui.set_max_width(size.px(520.0));
                pieces::bar(ui, size, task.fraction.unwrap_or(0.0), kit::accent());
            });
            if let Some(fraction) = task.fraction {
                let say = RichText::new(format!("{:.0}%", fraction * 100.0)).font(size.font(mono, 15.5));
                ui.label(say.color(kit::pal::muted()));
            }
            if task.cancellable && Press::new("Cancel").small().quiet().show(ui, size) {
                *action = Some(Action::Cancel(task.id));
            }
        });
    }

    /// What has arrived, on shelves.
    fn sent_shelf(&self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        if pieces::head(ui, size, "Sent", |ui| pieces::link("Clear list").quiet().show(ui, size)) {
            *action = Some(Action::ClearSent);
        }
        let today = services::local_date();
        let each = size.px(if size.narrow() { 130.0 } else { 200.0 });
        let room = ui.available_width();
        let across = ((room / each) as usize).max(1);
        let wide = each.min(room);
        let sent: Vec<&Item> = self.outbox.sent().collect();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, size.px(34.0));
            for shelf in sent.chunks(across) {
                let names: Vec<_> = shelf.iter().map(|i| files::name_galley(ui, size, &i.name, wide - size.px(12.0))).collect();
                let high = names.iter().map(|g| g.size().y).fold(0.0, f32::max);
                ui.horizontal_top(|ui| {
                    for (item, name) in shelf.iter().zip(names) {
                        let date = item.sent.as_deref().and_then(|s| s.get(..10)).unwrap_or("");
                        let mut when = files::date_words(date, &today);
                        if let Some(first) = when.get_mut(..1) {
                            first.make_ascii_uppercase();
                        }
                        let object = size.px(if size.narrow() { 64.0 } else { 86.0 });
                        let height = object + high + size.px(52.0);
                        let (rect, response) = ui.allocate_exact_size(vec2(wide, height), Sense::hover());
                        let said = format!("{}, {}, {when}", item.name, human_size(item.size));
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
                        let painter = ui.painter();
                        let art = Rect::from_min_size(pos2(rect.left(), rect.top()), vec2(wide, object));
                        let what = files::block_of(&item.name, item.folder);
                        sticker::paint_in(painter, sticker::fitted(art, what, 1.0), what, Default::default());
                        let y = art.bottom() + size.px(6.0);
                        painter.galley_with_override_text_color(pos2(rect.center().x, y), name, kit::pal::text());
                        let under = pos2(rect.center().x, y + high + size.px(14.0));
                        pieces::line(painter, size, under, egui::Align2::CENTER_CENTER, text, 15.5, kit::pal::muted(), wide, &when);
                        files::ledge(painter, size, rect, false);
                        response.tip(human_size(item.size));
                    }
                });
            }
        });
    }
}

/// The files that wait, as blocks standing on a ledge, each with Remove, and
/// (when `idle`) a tile to add more. `gone` (0 to 1) slides the blocks off the
/// ledge to the right.
fn load(ui: &mut egui::Ui, size: Size, items: &[Item], idle: bool, gone: f32, action: &mut Option<Action>) {
    if items.is_empty() {
        return;
    }
    let object = size.px(if size.narrow() { 92.0 } else { 140.0 });
    let gap = size.px(14.0);
    let room = ui.available_width();
    let wide = size.px(if size.narrow() { 150.0 } else { 230.0 }).min(room);
    let across = (((room + gap) / (wide + gap)) as usize).max(1);
    // The tile that adds more is one more on the last shelf.
    let count = items.len() + usize::from(idle);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, size.px(10.0));
        for first in (0..count).step_by(across) {
            let shelf = first..(first + across).min(count);
            let names: Vec<_> = items
                .iter()
                .take(shelf.end)
                .skip(first)
                .map(|i| files::name_galley(ui, size, &i.name, wide - size.px(12.0)))
                .collect();
            let high = names.iter().map(|g| g.size().y).fold(0.0, f32::max);
            let height = object + high + size.px(40.0);
            let used = shelf.len() as f32 * (wide + gap) - gap;
            // Sliding away leaves the ledge, and its room, behind.
            let slide = if gone < 1.0 { size.px(900.0) * gone * gone } else { 0.0 };
            let away = egui::emath::TSTransform::from_translation(vec2(slide, 0.0));
            let row = ui.with_visual_transform(away, |ui| {
                ui.multiply_opacity(1.0 - gone);
                ui.horizontal_top(|ui| {
                ui.add_space(((room - used) / 2.0).max(0.0));
                let mut names = names.into_iter();
                for n in shelf {
                    let (Some(item), Some(name)) = (items.get(n), names.next()) else {
                        if add_tile(ui, size, vec2(wide.min(size.px(130.0)), height + size.px(34.0))) {
                            *action = Some(Action::Pick);
                        }
                        continue;
                    };
                    ui.push_id(&item.upload, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(wide);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let (rect, response) = ui.allocate_exact_size(vec2(wide, height), Sense::hover());
                            let said = format!("{}, {}", item.name, human_size(item.size));
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
                            let painter = ui.painter();
                            let art = Rect::from_min_size(rect.min, vec2(wide, object));
                            let what = files::block_of(&item.name, item.folder);
                            sticker::paint_in(painter, sticker::fitted(art, what, 1.0), what, Default::default());
                            let y = art.bottom() + size.px(6.0);
                            let color = kit::pal::text();
                            painter.galley_with_override_text_color(pos2(rect.center().x, y), name, color);
                            let under = pos2(rect.center().x, y + high + size.px(14.0));
                            let amount = human_size(item.size);
                            pieces::line(painter, size, under, egui::Align2::CENTER_CENTER, text, 15.5, kit::pal::muted(), wide, &amount);
                            ui.vertical_centered(|ui| {
                                // Not while a send is under way.
                                if ui.add_enabled_ui(idle, |ui| pieces::link("Remove").quiet().show(ui, size)).inner {
                                    *action = Some(Action::Remove(item.upload.clone()));
                                }
                            });
                        });
                    });
                }
                })
                .response
                .rect
            });
            let under = row.inner;
            // The ledge runs the width of the page.
            let ledge = Rect::from_min_size(pos2(under.left() - size.px(6.0), under.bottom()), vec2(room + size.px(12.0), size.px(12.0)));
            ui.allocate_space(vec2(room, size.px(12.0)));
            files::ledge(ui.painter(), size, ledge, false);
        }
    });
}

/// The dashed tile after the files: choose more.
fn add_tile(ui: &mut egui::Ui, size: Size, tile: Vec2) -> bool {
    let (rect, response) = ui.allocate_exact_size(tile, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add more files"));
    let color = if response.hovered() { kit::accent() } else { kit::look().line };
    let painter = ui.painter();
    pieces::dashed(painter, size, rect.shrink(size.px(1.5)), size.px(16.0), egui::Stroke::new(size.px(2.0).max(1.5), color));
    let (c, r) = (rect.center() - vec2(0.0, size.px(12.0)), size.px(12.0));
    let line = egui::Stroke::new(size.px(2.5).max(1.5), kit::pal::muted());
    painter.line_segment([c - vec2(r, 0.0), c + vec2(r, 0.0)], line);
    painter.line_segment([c - vec2(0.0, r), c + vec2(0.0, r)], line);
    let under = pos2(rect.center().x, c.y + size.px(34.0));
    pieces::line(painter, size, under, egui::Align2::CENTER_CENTER, text, 15.5, kit::pal::muted(), rect.width(), "Add");
    pieces::focus_ring(painter, size, rect, &response);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The note that goes with the files.
fn note_field(ui: &mut egui::Ui, size: Size, note: &mut String, hint: &str) {
    let id = ui.make_persistent_id("send-note");
    let focused = ui.memory(|m| m.has_focus(id));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(48.0)), Sense::hover());
    let radius = size.px(13.0);
    let glow = kit::look().glow;
    if focused && glow > 0.0 {
        fit::soft(ui.painter(), rect, radius, kit::accent().gamma_multiply(0.35 * glow), size.px(16.0), false);
    }
    let line = if focused { kit::accent() } else { kit::look().line };
    ui.painter().rect_stroke(rect, radius, egui::Stroke::new(size.px(1.5).max(1.0), line), egui::StrokeKind::Inside);
    let font = size.font(text, 17.0);
    let high = ui.fonts_mut(|f| f.row_height(&font));
    let inside = Rect::from_min_max(pos2(rect.left() + size.px(14.0), rect.center().y - high / 2.0), pos2(rect.right() - size.px(14.0), rect.center().y + high / 2.0));
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(inside).layout(Layout::left_to_right(Align::Center)));
    let response = child.add(
        egui::TextEdit::singleline(note)
            .id(id)
            .font(font)
            .char_limit(banada_core::upload::MAX_NOTE_CHARS)
            .frame(egui::Frame::NONE)
            .hint_text(RichText::new(hint).color(kit::pal::muted()))
            .desired_width(inside.width()),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, hint));
}

/// The dashed box to drop files on; a click chooses them instead.
fn drop_zone(ui: &mut egui::Ui, size: Size) -> bool {
    const TITLE: &str = "Drop files here";
    const MORE: &str = "or click to choose them. Up to 2 GB a file.";
    let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let width = ui.available_width();
    let pad = size.px(26.0);
    let what = Sticker::IconSend;
    let art_high = size.px(if size.narrow() { 110.0 } else { 170.0 });
    let art = vec2(art_high * what.size().x / what.size().y, art_high);
    let gap = size.px(8.0);
    let room = (width - 2.0 * pad).max(1.0);
    let lay = |say: &str, of: fn(f32) -> egui::FontId, units: f32| {
        let mut job = egui::text::LayoutJob::simple(say.to_owned(), size.font(of, units), egui::Color32::PLACEHOLDER, room);
        job.halign = Align::Center;
        ui.painter().layout_job(job)
    };
    let title = lay(TITLE, text_strong, 26.0);
    let more = lay(MORE, text, 15.5);
    let texts = title.size().y + gap + more.size().y;
    let height = size.px(if size.narrow() { 280.0 } else { 360.0 }).max(art.y + gap + texts + 2.0 * pad);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Drop files here or click to choose them"));
    let lit = hovering || response.hovered();
    let painter = ui.painter();
    let radius = size.px(28.0);
    let glow = kit::look().glow;
    if lit && glow > 0.0 {
        fit::soft(painter, rect, radius, kit::accent().gamma_multiply(0.4 * glow), size.px(24.0), false);
    }
    let color = if lit { kit::accent() } else { kit::look().line };
    pieces::dashed(painter, size, rect.shrink(size.px(1.5)), radius, egui::Stroke::new(size.px(2.5).max(1.5), color));
    let grow = if lit { 1.06 } else { 1.0 };
    let top = rect.center().y - (art.y + gap + texts) / 2.0;
    let art_at = Rect::from_min_size(pos2(rect.center().x - art.x / 2.0, top), art);
    sticker::paint_in(painter, Rect::from_center_size(art_at.center(), art * grow), what, Default::default());
    let mut y = art_at.bottom() + gap;
    let high = title.size().y;
    painter.galley(pos2(rect.center().x, y), title, kit::pal::text());
    y += high + gap;
    painter.galley(pos2(rect.center().x, y), more, kit::pal::muted());
    if response.has_focus() {
        painter.rect_stroke(rect.expand(size.px(3.0)), radius, egui::Stroke::new(size.px(3.0).max(1.5), kit::pal::text()), egui::StrokeKind::Outside);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::mpsc};

    use super::super::Outbox;
    use super::*;
    use crate::services::{notify::Notifications, settings::SettingsStore, tasks::Tasks};

    fn page(files: &[std::path::PathBuf], sent: bool) -> SendFiles {
        let mut outbox = Outbox::open(None);
        if sent {
            assert_eq!(outbox.add(vec![files[0].clone()]), None);
            let id = outbox.take_stock()[0].upload.clone();
            outbox.arrived(&id, "2026-12-21 20:14:00".into());
        }
        SendFiles {
            outbox,
            note: String::new(),
            owner: Some("Thomas".into()),
            running: None,
            batch: Vec::new(),
            outcomes: mpsc::channel(),
            message: None,
        }
    }

    #[test]
    fn send_fits() {
        let dir = std::env::temp_dir().join(format!("banada-send-view-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let files = [dir.join("base plans.png"), dir.join("a screenshot with a very long name, taken 2026-12-23 at night.png")];
        files.iter().for_each(|f| fs::write(f, b"x").unwrap());

        let mut settings = SettingsStore::open(None).0;
        let mut tasks = Tasks::new(std::sync::Arc::new(|| {}));
        let mut notes = Notifications::default();
        let (stop, wait) = mpsc::channel::<()>();
        let task = tasks.spawn("Sending".to_owned(), move |r| {
            r.progress(Some(0.7), "Sending The Long Winter.zip (1 of 2)");
            let _ = wait.recv();
            crate::services::tasks::Ended::Finished(String::new())
        });

        let mut waiting = page(&files, true);
        waiting.outbox.add(files.to_vec());
        let id = waiting.outbox.take_stock()[0].upload.clone();
        waiting.outbox.failed(&id, Some("The internet dropped. Press Send to carry on.".into()), false);
        waiting.message = Some("A folder is a folder.".into());
        let mut running = page(&files, true);
        running.outbox.add(files.to_vec());
        running.batch = running.outbox.take_stock().iter().map(|i| i.upload.clone()).collect();
        running.running = Some(task);
        for (name, mut page) in [
            ("Send files, first time", page(&files, false)),
            ("Send files, waiting", waiting),
            ("Send files, on the way", running),
        ] {
            crate::shell::sizes::fits(name, |ui| {
                let ctx = ui.ctx().clone();
                drop(tasks.poll());
                let cx = Cx { tasks: &mut tasks, notes: &mut notes, settings: &mut settings, egui: &ctx, friends: &[] };
                page.draw(ui, &cx, &mut None);
            });
        }
        drop(stop);
        let _ = fs::remove_dir_all(dir);
    }
}
