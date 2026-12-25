//! The Send files page: the box to drop files on, what waits or is on its
//! way, and what was sent.

use banada_ui::{
    self as kit, fit, human_size, mono, plural,
    pieces::{self, Plan, Press, RowWords, Size},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Layout, Rect, RichText, Sense};

use super::{outbox::Item, Action, SendFiles};
use crate::{
    features::{files, Cx},
    services::{self, tasks::TaskInfo},
};

fn words(ui: &mut egui::Ui, size: Size, say: &str, units: f32, color: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(say).font(size.font(text, units)).color(color)).wrap());
}

/// A size at a row's end, as high as the link beside it so both sit level.
fn amount(ui: &mut egui::Ui, size: Size, bytes: u64) {
    let say = RichText::new(human_size(bytes)).font(size.font(mono, 15.5)).color(kit::pal::muted());
    let high = size.px(34.0);
    ui.allocate_ui_with_layout(vec2(0.0, high), Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_height(high);
        ui.add(egui::Label::new(say).extend());
    });
}

impl SendFiles {
    pub(super) fn draw(&mut self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        pieces::page(ui, "send", |ui, size| {
            // The simple Banada has its own tabs, and nothing else is up there.
            if !crate::shell::is_simple(cx.settings.get()) {
                pieces::top(ui, size, |ui| files::switch(ui, size, cx.settings.get(), "send"), |_| {});
            }
            let task = self.running.and_then(|t| cx.tasks.get(t)).cloned();
            // With nothing sent yet there is only the one column to fill.
            let sent = self.outbox.sent().next().is_some();
            let plan = if sent {
                Plan { usual: &[1.25, 1.0], vast: &[1.2, 1.0], narrow: &[&[(0, 1.0), (1, 1.0)]] }
            } else {
                Plan { usual: &[1.0], vast: &[1.0], narrow: &[&[(0, 1.0)]] }
            };
            pieces::columns(ui, size, "send", &plan, |ui, column| {
                if column == 0 {
                    self.left(ui, size, task.as_ref(), action);
                } else {
                    self.sent_list(ui, size, action);
                }
            });
        });
    }

    fn left(&mut self, ui: &mut egui::Ui, size: Size, task: Option<&TaskInfo>, action: &mut Option<Action>) {
        let less = task.is_some() || self.outbox.waiting().next().is_some();
        let high = if less {
            None
        } else {
            let most = size.px(if size.narrow() { 240.0 } else { 620.0 });
            let room = ui.available_height();
            Some(if size.narrow() || !room.is_finite() { most.max(size.px(300.0)) } else { room.min(most).max(size.px(300.0)) })
        };
        if drop_zone(ui, size, high) {
            *action = Some(Action::Pick);
        }
        if let Some(message) = &self.message {
            words(ui, size, message, 17.0, kit::pal::amber());
        }
        if let Some(task) = task {
            pieces::gap(ui, size);
            self.on_the_way(ui, size, task, action);
        }
        // While one send is under way, only what was added since.
        let waiting: Vec<Item> =
            self.outbox.waiting().filter(|i| task.is_none() || !self.batch.contains(&i.upload)).cloned().collect();
        if !waiting.is_empty() {
            pieces::gap(ui, size);
            self.waiting_list(ui, size, &waiting, task.is_none(), action);
        }
    }

    fn on_the_way(&self, ui: &mut egui::Ui, size: Size, task: &TaskInfo, action: &mut Option<Action>) {
        let owner = self.owner();
        pieces::glow_card(ui, size, kit::accent(), |ui| {
            pieces::label(ui, size, &format!("On the way to {owner}"));
            // The sled does the carrying.
            let sled = |painter: &egui::Painter, rect: Rect| {
                let what = Sticker::IconSend;
                let high = size.px(62.0);
                let wide = high * what.size().x / what.size().y;
                let at = Rect::from_min_size(pos2(rect.center().x - wide / 2.0, rect.bottom() - high), vec2(wide, high));
                sticker::paint_in(painter, at, what, Default::default());
            };
            pieces::walk(ui, size, task.fraction.unwrap_or(0.0), Some(Sticker::LittleCyan), Some(Sticker::LittleAmber), sled);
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
            words(ui, size, "You can go on with something else. If the internet drops, it carries on where it was.", 15.5, kit::pal::muted());
        });
    }

    fn waiting_list(&mut self, ui: &mut egui::Ui, size: Size, waiting: &[Item], idle: bool, action: &mut Option<Action>) {
        let bytes: u64 = waiting.iter().map(|i| i.size).sum();
        pieces::head(ui, size, "To send", |ui| drop(pieces::muted(ui, size, &human_size(bytes))));
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for item in waiting {
                let problem = item.problem.as_deref().unwrap_or("");
                let said = RowWords { title: &item.name, tag: "", words: problem, color: kit::pal::error() };
                ui.push_id(&item.upload, |ui| {
                    pieces::row_with(ui, size, None, said, |ui| {
                        // From the right: the link is the outer one.
                        if ui.add_enabled_ui(idle, |ui| pieces::link("Remove").show(ui, size)).inner {
                            *action = Some(Action::Remove(item.upload.clone()));
                        }
                        amount(ui, size, item.size);
                    });
                });
            }
        });
        if !idle {
            return;
        }
        let owner = self.owner().to_owned();
        ui.add_space(size.px(12.0));
        note_field(ui, size, &mut self.note, &format!("A note for {owner}, if you like"));
        ui.add_space(size.px(12.0));
        if pieces::call(ui, size, &format!("Send {}", plural(waiting.len(), "file")), true) {
            *action = Some(Action::Send);
        }
    }

    fn sent_list(&self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        if pieces::head(ui, size, "Sent", |ui| pieces::link("Clear list").quiet().show(ui, size)) {
            *action = Some(Action::ClearSent);
        }
        let today = services::local_date();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for item in self.outbox.sent() {
                let when = files::when_words(item.sent.as_deref().unwrap_or(""), &today);
                ui.push_id(&item.upload, |ui| {
                    pieces::row(ui, size, None, &item.name, &when, |ui| amount(ui, size, item.size));
                });
            }
        });
    }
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

/// The dashed box to drop files on; a click chooses them instead. `high`: as
/// big as that, with the mailbox on top; `None`: a low strip.
fn drop_zone(ui: &mut egui::Ui, size: Size, high: Option<f32>) -> bool {
    const TITLE: &str = "Drop files here";
    const MORE: &str = "or click to choose them. Screenshots, worlds, logs or anything else, up to 2 GB a file.";
    let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let width = ui.available_width();
    let pad = size.px(22.0);
    let what = Sticker::IconSend;
    let art_high = size.px(match high {
        None => 88.0,
        Some(_) if size.narrow() => 120.0,
        Some(_) => 170.0,
    });
    let art = vec2(art_high * what.size().x / what.size().y, art_high);
    let gap = size.px(if high.is_some() { 8.0 } else { 20.0 });
    let room = (width - 2.0 * pad - if high.is_some() { 0.0 } else { art.x + gap }).max(1.0);
    let lay = |say: &str, of: fn(f32) -> egui::FontId, units: f32| {
        let mut job = egui::text::LayoutJob::simple(say.to_owned(), size.font(of, units), egui::Color32::PLACEHOLDER, room);
        job.halign = if high.is_some() { Align::Center } else { Align::LEFT };
        ui.painter().layout_job(job)
    };
    let title = lay(TITLE, text_strong, 24.0);
    let more = lay(MORE, text, 15.5);
    let texts = title.size().y + size.px(6.0) + more.size().y;
    let height = match high {
        Some(high) => high.max(art.y + gap + texts + 2.0 * pad),
        None => size.px(120.0).max(texts.max(art.y) + 2.0 * pad),
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Drop files here or click to choose them"));
    let lit = hovering || response.hovered();
    let painter = ui.painter();
    let radius = size.px(28.0);
    if lit {
        let glow = kit::look().glow;
        if glow > 0.0 {
            fit::soft(painter, rect, radius, kit::accent().gamma_multiply(0.4 * glow), size.px(24.0), false);
        }
    }
    let color = if lit { kit::accent() } else { kit::look().line };
    pieces::dashed(painter, size, rect.shrink(size.px(1.5)), radius, egui::Stroke::new(size.px(2.5).max(1.5), color));
    let grow = if lit { 1.06 } else { 1.0 };
    let (art_at, x, mut y) = match high {
        Some(_) => {
            let top = rect.center().y - (art.y + gap + texts) / 2.0;
            (Rect::from_min_size(pos2(rect.center().x - art.x / 2.0, top), art), rect.center().x, top + art.y + gap)
        }
        None => {
            let used = art.x + gap + title.size().x.max(more.size().x);
            let left = rect.center().x - used / 2.0;
            let at = Rect::from_min_size(pos2(left, rect.center().y - art.y / 2.0), art);
            (at, left + art.x + gap, rect.center().y - texts / 2.0)
        }
    };
    sticker::paint_in(painter, Rect::from_center_size(art_at.center(), art * grow), what, Default::default());
    let title_high = title.size().y;
    painter.galley(pos2(x, y), title, kit::pal::text());
    y += title_high + size.px(6.0);
    painter.galley(pos2(x, y), more, kit::pal::muted());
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
