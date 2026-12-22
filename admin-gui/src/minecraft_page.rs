//! The Minecraft page: Minecraft packs, each one of the owner's Prism
//! instances. A pack is linked to an instance and synced from it (`prism_page`),
//! or made and updated by importing a Prism export zip; its name, description and server can be edited here. They live in
//! `mock/minecraft/`.

use std::path::PathBuf;

use banada_admin::{
    pack_details::{check_version, tidy_version},
    prism_sync::is_linked,
    minecraft::{import_export, pack_dir, preview_export, set_instance_name, ExportPreview, MINECRAFT_FOLDER},
    workspace::{save_pack, PackDoc},
    Experience, PackConfig, PackState,
};
use banada_ui as kit;
use eframe::egui::{self, Align, Layout, Margin, RichText};

use crate::{
    app::{chrome, App, Screen},
    mods_page::{self, confirm_box, free_id, message_line, Act, DeleteTarget},
    prism_page::{self, PrismDo},
    server_page::publish_one,
    theme::*,
    worker::Event,
};

/// An export picked for import, once its contents were read.
pub struct PendingImport {
    pub zip: PathBuf,
    pub preview: Box<ExportPreview>,
    /// The pack it replaces, or `None` for a new pack.
    pub into: Option<String>,
    /// Name for a new pack.
    pub name: String,
    /// "What's new", sent with the pack when it is published.
    pub notes: String,
}

/// The details being edited for one pack.
#[derive(Clone, PartialEq)]
pub struct DetailsForm {
    pub id: String,
    pub name: String,
    pub description: String,
    pub server: String,
    pub author: String,
    pub version: String,
    /// The version friends have (none: never published).
    pub published: Option<String>,
    pub linked: bool,
    /// "What's new", sent with this change.
    pub notes: String,
}

#[derive(Default)]
pub struct MinecraftUi {
    pub pending: Option<PendingImport>,
    pub editing: Option<DetailsForm>,
}

impl DetailsForm {
    /// The version typed for this change: `None` leaves the numbering to Banada.
    fn new_version(&self) -> Result<Option<String>, String> {
        let same = self.published.is_some() && tidy_version(&self.version) == self.published;
        if same || self.version.trim().is_empty() {
            return Ok(None);
        }
        check_version(&self.version, self.published.as_deref()).map(Some)
    }
}

/// What the owner did this frame.
enum Do {
    Pick(Option<String>),
    Import,
    CancelImport,
    Edit(String),
    SaveDetails,
    CancelEdit,
    /// Publish a pack whose last publish didn't happen (or failed).
    Publish(String),
    Mods(Act),
    /// Linking to Prism and syncing from it.
    Prism(PrismDo),
}

/// Every Minecraft pack.
fn packs(app: &App) -> Vec<PackDoc> {
    app.games
        .iter()
        .flat_map(|g| g.packs.iter())
        .filter(|p| p.config.experience == Experience::Minecraft)
        .cloned()
        .collect()
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Minecraft);
    let mut todo: Option<Do> = None;
    let busy = app.busy.is_some();
    let packs = packs(app);
    prism_page::update(app, &packs);

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 32, right: 32, top: 28, bottom: 16 }))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width().min(900.0));
                // Too narrow for one row: the buttons go under the title.
                let wide = ui.available_width() >= 600.0;
                let mut buttons = |ui: &mut egui::Ui| {
                    if app.minecraft.pending.is_some() || app.prism.picking() {
                        return;
                    }
                    if primary_button(ui, "+ New from Prism…", !busy) {
                        todo = Some(Do::Prism(PrismDo::Pick(None)));
                    }
                    if outline_button(ui, "Import a zip…", !busy) {
                        todo = Some(Do::Pick(None));
                    }
                };
                ui.horizontal(|ui| {
                    kit::heading(ui, "Minecraft");
                    if wide {
                        ui.with_layout(Layout::right_to_left(Align::Center), &mut buttons);
                    }
                });
                if !wide {
                    ui.horizontal_wrapped(&mut buttons);
                }
                ui.label(
                    RichText::new(
                        "Your Prism Launcher instances, for friends to install and play in one click. Change and test \
                         mods in Prism, then sync them to friends and your server here.",
                    )
                    .color(kit::pal::text_body()),
                );
                ui.add_space(20.0);
                message_line(ui, app);
                if let Some(target) = app.confirm_delete.clone() {
                    if let Some(a) = confirm_box(ui, app, &target) {
                        todo = Some(Do::Mods(a));
                    }
                }
                if let Some(d) = prism_page::draw_picker(ui, app, busy) {
                    todo = Some(Do::Prism(d));
                }
                if app.prism.picking() {
                    ui.add_space(16.0);
                }
                if let Some(pending) = &mut app.minecraft.pending {
                    if let Some(d) = draw_pending(ui, pending, busy) {
                        todo = Some(d);
                    }
                    ui.add_space(16.0);
                }
                if packs.is_empty() {
                    kit::card(ui, |ui| {
                        ui.label(RichText::new("No Minecraft packs yet. Use + New from Prism.").color(kit::pal::muted()));
                    });
                }
                for pack in &packs {
                    if let Some(d) = draw_pack(ui, app, pack, busy) {
                        todo = Some(d);
                    }
                    ui.add_space(12.0);
                }
            });
        });

    if let Some(d) = todo {
        perform(app, d);
    }
}

fn draw_pending(ui: &mut egui::Ui, pending: &mut PendingImport, busy: bool) -> Option<Do> {
    let mut todo = None;
    let p = &pending.preview;
    kit::card(ui, |ui| {
        let title = match &pending.into {
            Some(id) => format!("Import a newer export into {id}"),
            None => "Import a new Minecraft pack".to_owned(),
        };
        ui.label(RichText::new(title).font(bold(16.0)).color(kit::pal::text()));
        ui.label(RichText::new(pending.zip.display().to_string()).font(mono(12.0)).color(kit::pal::muted()));
        ui.add_space(8.0);
        match &p.info {
            Ok(info) => {
                ui.label(RichText::new(info.summary()).color(kit::pal::text()));
            }
            Err(why) => {
                ui.label(RichText::new(format!("This isn't a Prism instance export: {why}.")).color(kit::pal::error()));
            }
        }
        ui.add_space(8.0);
        ui.columns(2, |cols| {
            cols[0].label(
                RichText::new(format!("Ships: {} · {}", plural(p.ships.len(), "file"), human_size(p.total_bytes())))
                    .font(bold(14.0))
                    .color(kit::pal::mint()),
            );
            for (group, n) in ExportPreview::groups(p.ships.keys()) {
                cols[0].label(RichText::new(format!("{group}  ({n})")).font(mono(12.0)).color(kit::pal::text_body()));
            }
            cols[1].label(
                RichText::new(format!("Never ships: {}", plural(p.never.len(), "file"))).font(bold(14.0)).color(kit::pal::amber()),
            );
            cols[1].label(
                RichText::new("Worlds and their backups, screenshots, logs, crash reports, Distant Horizons data and map/waypoint data stay with each player.")
                    .color(kit::pal::muted()),
            );
            for (group, n) in ExportPreview::groups(p.never.iter()) {
                cols[1].label(RichText::new(format!("{group}  ({n})")).font(mono(12.0)).color(kit::pal::text_body()));
            }
            for (path, why) in p.ignored.iter().take(10) {
                cols[1].label(RichText::new(format!("Left out: {path} ({why})")).color(kit::pal::muted()));
            }
        });
        ui.add_space(10.0);
        if pending.into.is_none() {
            ui.horizontal(|ui| {
                field_label(ui, "Name");
                text_field(ui, &mut pending.name, !busy);
            });
            ui.add_space(8.0);
        }
        field_label(ui, "What's new (optional): friends see this with the update");
        text_field_hint(ui, &mut pending.notes, !busy, "e.g. Added Create, fixed the crash at spawn");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let ok = p.check().is_ok() && (pending.into.is_some() || !pending.name.trim().is_empty());
            // Importing also publishes: friends get it straight away.
            if primary_button(ui, "Import and publish", ok && !busy) {
                todo = Some(Do::Import);
            }
            if link(ui, "Cancel", kit::pal::muted(), true) {
                todo = Some(Do::CancelImport);
            }
        });
    });
    todo
}

fn draw_pack(ui: &mut egui::Ui, app: &mut App, pack: &PackDoc, busy: bool) -> Option<Do> {
    let mut todo = None;
    let row = mods_page::row_of(app, MINECRAFT_FOLDER, pack);
    let plan = app.plan_for(&pack.id).cloned();
    kit::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&row.name).font(bold(15.0)).color(kit::pal::text()));
                    kit::badge(ui, row.status.0, row.status.1);
                });
                if let Some(info) = plan.as_ref().and_then(|p| p.manifest.minecraft.as_ref()) {
                    let mut line = info.summary();
                    if let Some(server) = &info.server {
                        line.push_str(&format!(" · joins {server}"));
                    }
                    if let Some(author) = &info.author {
                        line.push_str(&format!(" · by {author}"));
                    }
                    ui.label(RichText::new(line).color(kit::pal::text_body()));
                }
                ui.label(RichText::new(&row.detail).color(kit::pal::muted()));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link(ui, "Delete", kit::pal::error(), !busy) {
                    todo = Some(Do::Mods(Act::AskDelete(DeleteTarget::Pack(row.game.clone(), row.id.clone()))));
                }
                if outline_button(ui, "Edit details", !busy && app.minecraft.editing.is_none()) {
                    todo = Some(Do::Edit(pack.id.clone()));
                }
                if outline_button(ui, "Import a zip…", !busy && app.minecraft.pending.is_none()) {
                    todo = Some(Do::Pick(Some(pack.id.clone())));
                }
                // Normally everything here publishes as it saves; this is for a
                // publish that failed (no key, say) or changes made by hand.
                let waiting = plan.as_ref().is_some_and(|p| matches!(p.state, PackState::Modified { .. } | PackState::Unpublished { .. }));
                if waiting && primary_button(ui, "Publish", !busy) {
                    todo = Some(Do::Publish(pack.id.clone()));
                }
            });
        });
        if let Some(plan) = &plan {
            for problem in &plan.problems {
                let color = if problem.is_error() { kit::pal::error() } else { kit::pal::amber() };
                ui.label(RichText::new(&problem.text).color(color));
            }
        }
        if let Some(d) = prism_page::draw(ui, app, &pack.id, busy) {
            todo = Some(Do::Prism(d));
        }
        if let Some(form) = app.minecraft.editing.as_mut().filter(|f| f.id == pack.id) {
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            egui::Grid::new(("mc-details", &pack.id)).num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                field_label(ui, "Name");
                text_field(ui, &mut form.name, !busy);
                ui.end_row();
                field_label(ui, "Description");
                text_field(ui, &mut form.description, !busy);
                ui.end_row();
                field_label(ui, "Server");
                text_field_hint(ui, &mut form.server, !busy, "play.example.com (optional)");
                ui.end_row();
                field_label(ui, "Author");
                text_field_hint(ui, &mut form.author, !busy, "optional, friends see it");
                ui.end_row();
                field_label(ui, "Version");
                text_field_hint(ui, &mut form.version, !busy, "e.g. 2.0");
                ui.end_row();
                field_label(ui, "What's new");
                text_field_hint(ui, &mut form.notes, !busy, "optional, e.g. New server address");
                ui.end_row();
            });
            let server = form.server.trim();
            let server_ok = server.is_empty() || banada_admin::is_server_address(server);
            if !server_ok {
                ui.label(RichText::new("A server looks like play.example.com or play.example.com:25565.").color(kit::pal::error()));
            }
            let version = form.new_version();
            if let Err(why) = &version {
                ui.label(RichText::new(why).color(kit::pal::error()));
            }
            ui.label(
                RichText::new("Friends join the server when they press Play. Saving publishes the change to friends.")
                    .color(kit::pal::muted()),
            );
            if form.linked {
                let words = "Prism gets the version and author too. To send new mods under a new version, set it under Review and sync instead.";
                ui.add(egui::Label::new(RichText::new(words).color(kit::pal::muted())).wrap());
            }
            ui.horizontal(|ui| {
                if primary_button(ui, "Save and publish", server_ok && version.is_ok() && !form.name.trim().is_empty() && !busy) {
                    todo = Some(Do::SaveDetails);
                }
                if link(ui, "Cancel", kit::pal::muted(), true) {
                    todo = Some(Do::CancelEdit);
                }
            });
        }
    });
    todo
}

fn perform(app: &mut App, todo: Do) {
    match todo {
        Do::Mods(act) => mods_page::perform(app, act),
        Do::Prism(d) => prism_page::perform(app, d),
        Do::Pick(into) => {
            let Some(zip) = rfd::FileDialog::new()
                .set_title("Choose the zip Prism exported")
                .add_filter("Prism export", &["zip"])
                .pick_file()
            else {
                return;
            };
            app.job("reading the export", move |ctx| {
                let preview = Box::new(preview_export(&zip)?);
                ctx.send(Event::ExportPreview { zip, preview, into });
                Ok(String::new())
            });
        }
        Do::CancelImport => app.minecraft.pending = None,
        Do::Import => {
            let Some(pending) = app.minecraft.pending.take() else { return };
            let id = match &pending.into {
                Some(id) => id.clone(),
                None => {
                    let taken: Vec<String> = app.games.iter().flat_map(|g| g.packs.iter().map(|p| p.id.clone())).collect();
                    match free_id(&pending.name, &taken) {
                        Some(id) => id,
                        None => {
                            app.status = Some(("The name needs at least one letter or digit.".into(), true));
                            app.minecraft.pending = Some(pending);
                            return;
                        }
                    }
                }
            };
            let name = pending.name.trim().to_owned();
            let notes = Some(pending.notes.trim().to_owned()).filter(|n| !n.is_empty());
            app.job("importing the export", move |ctx| {
                ctx.progress("Unpacking the export…");
                let report = import_export(&ctx.ws, &pending.zip, &id, &name)?;
                let imported = format!(
                    "{} {}: {}, {} ({} left out).",
                    if report.replaced { "Updated" } else { "Imported" },
                    report.pack_id,
                    plural(report.files, "file"),
                    human_size(report.bytes),
                    report.left_out
                );
                // Then straight out to friends. If that fails, the import
                // stays and the pack's Publish button offers it again.
                let published = publish_one(ctx, &report.pack_id, notes);
                ctx.reload()?;
                Ok(format!("{imported} {}", published?))
            });
        }
        Do::Edit(id) => {
            let Some(pack) = packs(app).into_iter().find(|p| p.id == id) else { return };
            let published = app.plan_for(&id).and_then(|p| match &p.state {
                PackState::Live { version } => Some(version.clone()),
                PackState::Modified { published, .. } => Some(published.clone()),
                _ => None,
            });
            app.minecraft.editing = Some(DetailsForm {
                author: pack.config.author.clone().unwrap_or_default(),
                version: published.clone().or_else(|| pack.config.next_version.clone()).unwrap_or_else(|| "1.0.0".into()),
                published,
                linked: app.ws.as_ref().is_some_and(|ws| is_linked(ws, &id)),
                name: pack.config.name.clone().unwrap_or_else(|| id.clone()),
                description: pack.config.description.clone(),
                server: pack.config.server.clone().unwrap_or_default(),
                notes: String::new(),
                id,
            });
        }
        Do::CancelEdit => app.minecraft.editing = None,
        Do::SaveDetails => {
            let Some(form) = app.minecraft.editing.take() else { return };
            let Some(pack) = packs(app).into_iter().find(|p| p.id == form.id) else { return };
            let Ok(version) = form.new_version() else {
                app.minecraft.editing = Some(form);
                return;
            };
            let mut config = PackConfig {
                name: Some(form.name.trim().to_owned()),
                description: form.description.trim().to_owned(),
                server: Some(form.server.trim().to_owned()).filter(|s| !s.is_empty()),
                author: Some(form.author.trim().to_owned()).filter(|a| !a.is_empty()),
                ..pack.config
            };
            if let Some(version) = version {
                config.version = None;
                config.next_version = Some(version);
            }
            let notes = Some(form.notes.trim().to_owned()).filter(|n| !n.is_empty());
            app.job("saving", move |ctx| {
                save_pack(&ctx.ws.mock(), MINECRAFT_FOLDER, &form.id, &config)?;
                // Prism shows the instance under this name.
                set_instance_name(&pack_dir(&ctx.ws, &form.id), &form.name)?;
                let published = publish_one(ctx, &form.id, notes);
                prism_page::tell_prism(&ctx.ws, &form.id);
                ctx.reload()?;
                Ok(format!("Saved. {}", published?))
            });
        }
        Do::Publish(id) => {
            app.job("publishing", move |ctx| {
                let published = publish_one(ctx, &id, None);
                ctx.reload()?;
                published
            });
        }
    }
}
