//! Settings: what the app opens on, and where it keeps its files.

use banada_ui::{self as kit, space, text_strong};
use eframe::egui::{self, Margin, RichText};

use super::page_frame;
use crate::{
    features::Cx,
    services::{
        content::ContentChecks,
        settings::StartPage,
        updates::{self, Status, Updates},
    },
};

pub fn show(ui: &mut egui::Ui, cx: &mut Cx, updates: &mut Updates, content: &mut ContentChecks) {
    egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        kit::page_scroll(ui, |ui| {
            kit::page_header(ui, "Settings", Some("How Banada starts, updates and where it keeps things."), |_| ());

            kit::card(ui, |ui| {
                ui.label(RichText::new("When Banada opens").font(text_strong(15.0)).color(kit::TEXT));
                ui.add_space(space::S);
                let mut start = cx.settings.get().start_page;
                ui.radio_value(&mut start, StartPage::Home, "Show Home");
                ui.radio_value(&mut start, StartPage::LastUsed, "Go back to the page I had open");
                if start != cx.settings.get().start_page {
                    cx.settings.update(|s| s.start_page = start);
                }
            });
            ui.add_space(space::M);

            updates_card(ui, cx, updates);
            ui.add_space(space::M);

            content_card(ui, cx, content);
            ui.add_space(space::M);

            kit::card(ui, |ui| {
                ui.label(RichText::new("About").font(text_strong(15.0)).color(kit::TEXT));
                ui.add_space(space::S);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Version").color(kit::MUTED));
                    ui.label(
                        RichText::new(env!("CARGO_PKG_VERSION"))
                            .font(kit::mono(13.0))
                            .color(kit::TEXT),
                    );
                });
                let dirs = crate::services::dirs::get();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Copy").color(kit::MUTED));
                    let kind = if crate::services::dirs::is_portable() {
                        "Portable"
                    } else if crate::services::dirs::is_loose() {
                        "Not installed"
                    } else {
                        "Installed"
                    };
                    ui.label(RichText::new(kind).color(kit::TEXT));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Your files and settings").color(kit::MUTED));
                    let folder = dirs.map_or_else(|| "not available".to_owned(), |d| d.data().display().to_string());
                    ui.label(RichText::new(folder).font(kit::mono(13.0)).color(kit::TEXT));
                });
                ui.add_space(space::S);
                ui.horizontal_wrapped(|ui| {
                    if let Some(dirs) = dirs {
                        if kit::secondary_button(ui, "Open log folder", true) {
                            let logs = dirs.logs();
                            // It may not exist yet if nothing could be logged.
                            let _ = std::fs::create_dir_all(&logs);
                            crate::services::open_folder(&logs);
                        }
                    }
                    let id = egui::Id::unique("diagnostics-copied");
                    if kit::secondary_button(ui, "Copy diagnostics", true) {
                        ui.ctx().copy_text(diagnostics_text(updates, content));
                        let now = ui.input(|i| i.time);
                        ui.ctx().data_mut(|d| d.insert_temp(id, now));
                    }
                    let copied_at: Option<f64> = ui.ctx().data(|d| d.get_temp(id));
                    if copied_at.is_some_and(|t| ui.input(|i| i.time) - t < 4.0) {
                        ui.label(RichText::new("Copied. Paste it to the person who runs the server.").color(kit::OK));
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
                    }
                });
                ui.label(
                    RichText::new(
                        "Copies the app version, Windows version, Banada's folders, the last server \
                         check and recent errors. Paths to your own files are left out.",
                    )
                    .color(kit::MUTED),
                );
            });
        });
    });
}

fn diagnostics_text(updates: &Updates, content: &ContentChecks) -> String {
    use crate::services::{diagnostics, dirs};
    let copy = if dirs::is_portable() {
        "Portable"
    } else if dirs::is_loose() {
        "Not installed"
    } else {
        "Installed"
    };
    let updates = match updates.status() {
        Status::NotChecked => "not checked".to_owned(),
        Status::Checking => "checking".to_owned(),
        Status::UpToDate { checked_at } => format!("up to date (checked {checked_at})"),
        Status::Available(r) => format!("{} available", r.version),
        Status::Failed(m) => format!("check failed: {m}"),
    };
    diagnostics::report(&diagnostics::Facts {
        version: updates::CURRENT,
        windows: diagnostics::windows_version(),
        copy,
        data_dir: dirs::get().map(|d| d.data()),
        server: crate::services::SERVER_URL,
        content: content.line(),
        updates,
        errors: crate::services::log::recent_errors(),
    })
}

fn content_card(ui: &mut egui::Ui, cx: &mut Cx, content: &mut ContentChecks) {
    kit::card(ui, |ui| {
        ui.label(RichText::new("New mods and files").font(text_strong(15.0)).color(kit::TEXT));
        ui.add_space(space::S);
        ui.label(
            RichText::new(
                "Banada looks for new versions of the packs you installed or downloaded. \
                 It never updates anything without you pressing the button.",
            )
            .color(kit::TEXT_BODY),
        );
        ui.label(RichText::new(content.line()).color(kit::MUTED));
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            if kit::secondary_button(ui, "Check now", !content.checking()) {
                let ctx = cx.egui.clone();
                content.check_now(move || ctx.request_repaint());
            }
            let mut auto = !cx.settings.get().skip_content_checks;
            if ui.checkbox(&mut auto, "Check every 15 minutes while Banada is open").changed() {
                cx.settings.update(|s| s.skip_content_checks = !auto);
            }
        });
    });
}

fn updates_card(ui: &mut egui::Ui, cx: &mut Cx, updates: &mut Updates) {
    kit::card(ui, |ui| {
        ui.label(RichText::new("Banada updates").font(text_strong(15.0)).color(kit::TEXT));
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            ui.label(RichText::new("You have").color(kit::MUTED));
            ui.label(RichText::new(updates::CURRENT).font(kit::mono(13.0)).color(kit::TEXT));
        });
        let portable = crate::services::dirs::is_portable();
        match updates.status().clone() {
            Status::NotChecked => {
                ui.label(RichText::new("Not checked yet.").color(kit::MUTED));
            }
            Status::Checking => {
                ui.label(RichText::new("Checking for updates...").color(kit::MUTED));
            }
            Status::UpToDate { checked_at } => {
                ui.label(
                    RichText::new(format!("You're up to date (checked at {checked_at}).")).color(kit::MUTED),
                );
            }
            Status::Failed(message) => {
                ui.label(RichText::new(message).color(kit::ERROR));
            }
            Status::Available(release) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("New version").color(kit::MUTED));
                    ui.label(RichText::new(&release.version).font(kit::mono(13.0)).color(kit::ACCENT));
                });
                if !release.notes.is_empty() {
                    ui.add_space(space::XS);
                    egui::Frame::new()
                        .fill(kit::FIELD_BG)
                        .corner_radius(kit::radius::BUTTON)
                        .inner_margin(Margin::same(space::S as i8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(&release.notes).color(kit::TEXT));
                        });
                }
                ui.add_space(space::S);
                if let Some(v) = updates.ready_version() {
                    ui.label(
                        RichText::new(format!(
                            "Banada {v} is ready and will restart to update when the current task finishes."
                        ))
                        .color(kit::MUTED),
                    );
                } else {
                    let label = updates::action_label();
                    if kit::primary_button(ui, label, !updates.busy()) {
                        updates.start(cx.tasks);
                    }
                    if crate::services::dirs::is_loose() {
                        ui.label(
                            RichText::new(
                                "This copy of Banada isn't installed. Installing it gives you a Start \
                                 menu shortcut and automatic updates; afterwards you can delete this \
                                 file and use the shortcut.",
                            )
                            .color(kit::MUTED),
                        );
                    }
                    if portable {
                        ui.label(
                            RichText::new(
                                "This is a portable copy, so it can't update itself. The new version \
                                 is saved to your Downloads folder; unzip it over this one.",
                            )
                            .color(kit::MUTED),
                        );
                    }
                }
            }
        }
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            let checking = matches!(updates.status(), Status::Checking);
            if kit::secondary_button(ui, "Check now", !checking && !updates.busy()) {
                let ctx = cx.egui.clone();
                updates.check_now(move || ctx.request_repaint());
            }
            let mut auto = !cx.settings.get().skip_update_checks;
            if ui.checkbox(&mut auto, "Check for updates automatically").changed() {
                cx.settings.update(|s| s.skip_update_checks = !auto);
            }
        });
    });
}
