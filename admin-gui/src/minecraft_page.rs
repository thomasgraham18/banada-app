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
use banada_ui::{self as kit, neon};
use eframe::egui::{self, vec2, RichText};

use crate::{
    app::{chrome, App, Screen},
    layout,
    mods_page::{self, confirm_words, free_id, message_line, Act, DeleteTarget},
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
pub(crate) fn packs(app: &App) -> Vec<PackDoc> {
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
    let shown = app.prism.shown(&packs).and_then(|id| packs.iter().find(|p| p.id == id));

    layout::wide_page(ui, "minecraft", |ui| {
        if let Some(d) = draw_header(ui, app, shown, busy) {
            todo = Some(d);
        }
        if packs.len() > 1 {
            if let Some(d) = draw_tabs(ui, &packs, shown) {
                todo = Some(d);
            }
        }
        // The steps say how an update is going.
        if !shown.is_some_and(|p| app.prism.updating(&p.id)) {
            message_line(ui, app);
        }
        if let Some(target) = app.confirm_delete.clone() {
            let words = confirm_words(app, &target);
            neon::panel(ui, kit::pal::error(), |ui| {
                ui.add(egui::Label::new(RichText::new(words).color(kit::pal::text())).wrap());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    if neon::text_action(ui, "Yes, delete", true) {
                        todo = Some(Do::Mods(Act::ConfirmDelete));
                    }
                    if neon::text_action(ui, "Keep", true) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        todo = Some(Do::Mods(Act::CancelDelete));
                    }
                });
            });
            ui.add_space(16.0);
        }
        if let Some(d) = prism_page::draw_picker(ui, app, busy) {
            todo = Some(Do::Prism(d));
        }
        if app.prism.picking() {
            ui.add_space(20.0);
        }
        if let Some(pending) = &mut app.minecraft.pending {
            if let Some(d) = draw_pending(ui, pending, busy) {
                todo = Some(d);
            }
            ui.add_space(20.0);
        }
        let Some(pack) = shown else {
            if !app.prism.picking() && app.minecraft.pending.is_none() {
                neon::panel(ui, kit::accent(), |ui| {
                    ui.label(RichText::new("No Minecraft packs yet").font(bold(22.0)).color(kit::pal::text()));
                    ui.label(RichText::new("Make one from your Prism instance, for friends to play in one click.").color(kit::pal::muted()));
                    ui.add_space(10.0);
                    if neon::call_to_action(ui, "New pack", !busy) {
                        todo = Some(Do::Prism(PrismDo::Pick(None)));
                    }
                });
            }
            return;
        };
        if let Some(form) = app.minecraft.editing.as_mut().filter(|f| f.id == pack.id) {
            if let Some(d) = draw_form(ui, form, busy) {
                todo = Some(d);
            }
            ui.add_space(20.0);
        }
        if let Some(plan) = app.plan_for(&pack.id).filter(|_| !is_empty_link(app, &pack.id)) {
            for problem in &plan.problems {
                let color = if problem.is_error() { kit::pal::error() } else { kit::pal::amber() };
                ui.add(egui::Label::new(RichText::new(&problem.text).color(color)).wrap());
            }
        }
        if let Some(d) = prism_page::draw(ui, app, &pack.id, busy) {
            todo = Some(Do::Prism(d));
        }
    });

    if let Some(d) = todo {
        perform(app, d);
    }
}

/// The names of several packs, as words to press.
fn draw_tabs(ui: &mut egui::Ui, packs: &[PackDoc], shown: Option<&PackDoc>) -> Option<Do> {
    let mut todo = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 22.0;
        for pack in packs {
            let name = pack_name(pack);
            let chosen = shown.is_some_and(|s| s.id == pack.id);
            let color = if chosen { kit::accent() } else { kit::pal::muted() };
            let response = ui.add(egui::Label::new(RichText::new(&name).font(bold(14.0)).color(color)).selectable(false).sense(egui::Sense::click()));
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, &name));
            if chosen || response.hovered() || response.has_focus() {
                let line = egui::Stroke::new(1.0, kit::accent());
                ui.painter().hline(response.rect.x_range(), response.rect.bottom() + 3.0, line);
            }
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                todo = Some(Do::Prism(PrismDo::Show(pack.id.clone())));
            }
        }
    });
    ui.add_space(14.0);
    todo
}

fn pack_name(pack: &PackDoc) -> String {
    pack.config.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| pack.id.clone())
}

/// The header's row: the title, the pack in one line, the plain actions and
/// the one coral button.
fn draw_header(ui: &mut egui::Ui, app: &App, shown: Option<&PackDoc>, busy: bool) -> Option<Do> {
    const TITLE: f32 = 38.0;
    const GAP: f32 = 18.0;
    let head = shown.map(|p| prism_page::head(app, &p.id, busy));
    let free = app.minecraft.pending.is_none() && !app.prism.picking();
    let editing = app.minecraft.editing.is_some();
    let plan = shown.and_then(|p| app.plan_for(&p.id));
    let line = shown.map(|p| {
        let mut parts = vec![pack_name(p)];
        let published = plan.and_then(|p| p.manifest.minecraft.as_ref());
        let version = head.as_ref().and_then(|h| h.minecraft.clone()).or_else(|| published.map(|i| i.minecraft_version.clone()));
        if let Some(version) = version {
            parts.push(format!("Minecraft {version}"));
        }
        if let Some(server) = p.config.server.as_ref().filter(|s| !s.is_empty()) {
            parts.push(format!("joins {server}"));
        }
        if head.as_ref().is_some_and(|h| h.looking) {
            parts.push("checking…".into());
        }
        parts.join(" · ")
    });
    // Normally everything publishes as it saves; this is for a publish that
    // failed (no key, say) or changes made by hand.
    let empty_link = shown.is_some_and(|p| is_empty_link(app, &p.id));
    let waiting = !empty_link && plan.is_some_and(|p| matches!(p.state, PackState::Modified { .. } | PackState::Unpublished { .. }));

    // The coral button: sending the changes, else a publish that waits, else
    // the link a pack still needs. None while a form is open.
    let pack_id = shown.map(|p| p.id.clone());
    let mut cta: Option<(&str, bool, Do)> = None;
    let mut actions: Vec<(&str, bool, Do)> = Vec::new();
    if let (Some(id), Some(head)) = (&pack_id, &head) {
        if let Some((words, enabled)) = head.send {
            cta = Some((words, enabled && free && !editing, Do::Prism(PrismDo::Sync(id.clone()))));
        }
        if waiting {
            match cta {
                None => cta = Some(("Publish", !busy && free && !editing, Do::Publish(id.clone()))),
                Some(_) => actions.push(("Publish", !busy, Do::Publish(id.clone()))),
            }
        }
        if let Some(enabled) = head.check {
            actions.push(("Check again", enabled, Do::Prism(PrismDo::Look(id.clone()))));
        }
        actions.push(("Edit details", !busy && !editing, Do::Edit(id.clone())));
        // A linked pack comes from Prism: a zip would be undone by the next update.
        if !head.linked && !is_linked_pack(app, id) {
            actions.push(("Import a zip…", !busy && free, Do::Pick(Some(id.clone()))));
        }
    }
    actions.push(("+ New pack", !busy && free, Do::Prism(PrismDo::Pick(None))));

    let width = ui.available_width();
    let title = ui.painter().layout_no_wrap("Minecraft".into(), banada_ui::script(TITLE), egui::Color32::WHITE).size().x + TITLE * 0.2;
    let line_width = line.as_ref().map_or(0.0, |l| ui.painter().layout_no_wrap(l.clone(), regular(15.0), egui::Color32::WHITE).size().x);
    let actions_width: f32 = actions.iter().map(|a| neon::text_action_width(ui, a.0) + GAP).sum();
    let cta_width = cta.as_ref().map_or(0.0, |c| neon::call_to_action_width(ui, c.0) + GAP);
    let one_row = title + GAP + line_width + GAP + actions_width + cta_width <= width;

    let mut todo = None;
    let row = vec2(width, neon::CTA_HEIGHT + 8.0);
    let words = |ui: &mut egui::Ui, line: &str| {
        let text = RichText::new(line).size(15.0).color(kit::pal::muted());
        ui.add(egui::Label::new(text).truncate());
    };
    ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.set_min_height(row.y);
        ui.spacing_mut().item_spacing.x = GAP;
        if let Some((label, enabled, action)) = cta {
            if neon::call_to_action(ui, label, enabled) {
                todo = Some(action);
            }
        }
        if one_row {
            for (label, enabled, action) in actions.drain(..).rev() {
                if neon::text_action(ui, label, enabled) {
                    todo = Some(action);
                }
            }
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            kit::script_title(ui, "Minecraft", TITLE);
            if let Some(line) = line.as_ref().filter(|_| one_row) {
                words(ui, line);
            }
        });
    });
    if !one_row {
        // The line beside the actions, or over them where both don't fit.
        let under = line_width + GAP + 8.0 + actions_width > width;
        if let Some(line) = line.as_ref().filter(|_| under) {
            words(ui, line);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            if let Some(line) = line.as_ref().filter(|_| !under) {
                let text = RichText::new(line).size(15.0).color(kit::pal::muted());
                ui.add(egui::Label::new(text));
                ui.add_space(8.0);
            }
            for (label, enabled, action) in actions {
                if neon::text_action(ui, label, enabled) {
                    todo = Some(action);
                }
            }
        });
    }
    ui.add_space(10.0);
    todo
}

fn draw_pending(ui: &mut egui::Ui, pending: &mut PendingImport, busy: bool) -> Option<Do> {
    let mut todo = None;
    let p = &pending.preview;
    neon::panel(ui, kit::accent(), |ui| {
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
                let label = field_label(ui, "Name");
                neon::field(ui, "zip-name", &mut pending.name, 360.0, !busy, "").labelled_by(label.id);
            });
            ui.add_space(8.0);
        }
        let label = field_label(ui, "What's new (optional): friends see this with the update");
        let width = ui.available_width().min(640.0);
        neon::field(ui, "zip-notes", &mut pending.notes, width, !busy, "e.g. Added Create, fixed the crash at spawn").labelled_by(label.id);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let ok = p.check().is_ok() && (pending.into.is_some() || !pending.name.trim().is_empty());
            // Importing also publishes: friends get it straight away.
            ui.spacing_mut().item_spacing.x = 18.0;
            if neon::call_to_action(ui, "Import and publish", ok && !busy) {
                todo = Some(Do::Import);
            }
            if neon::text_action(ui, "Cancel", true) {
                todo = Some(Do::CancelImport);
            }
        });
    });
    todo
}

fn is_linked_pack(app: &App, id: &str) -> bool {
    app.ws.as_ref().is_some_and(|ws| is_linked(ws, id))
}

/// A new pack that waits for its first update from Prism: it has no files to
/// publish, and nothing wrong with it either.
fn is_empty_link(app: &App, id: &str) -> bool {
    is_linked_pack(app, id) && app.plan_for(id).is_some_and(|p| p.files == 0)
}

/// Why a linked pack takes no zip.
const LINKED_NO_ZIP: &str = "That pack is linked to Prism, so it's updated from Prism, not from a zip.";

/// The panel for a pack's name, description, server, author and version.
fn draw_form(ui: &mut egui::Ui, form: &mut DetailsForm, busy: bool) -> Option<Do> {
    const LABEL: f32 = 110.0;
    let mut todo = None;
    neon::panel(ui, kit::accent(), |ui| {
        ui.label(RichText::new("Details").font(bold(18.0)).color(kit::pal::text()));
        let width = (ui.available_width() - LABEL - 12.0).min(520.0);
        egui::Grid::new(("mc-details", &form.id)).num_columns(2).min_col_width(LABEL).spacing([12.0, 8.0]).show(ui, |ui| {
            let row = |ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str| {
                let name = field_label(ui, label);
                neon::field(ui, label, value, width, !busy, hint).labelled_by(name.id);
                ui.end_row();
            };
            row(ui, "Name", &mut form.name, "");
            row(ui, "Description", &mut form.description, "");
            row(ui, "Server", &mut form.server, "play.example.com (optional)");
            row(ui, "Author", &mut form.author, "optional, friends see it");
            row(ui, "Version", &mut form.version, "e.g. 2.0");
            row(ui, "What's new", &mut form.notes, "optional, e.g. New server address");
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
        let words = "Friends join the server when they press Play. Saving publishes the change to friends.";
        ui.add(egui::Label::new(RichText::new(words).color(kit::pal::muted())).wrap());
        if form.linked {
            let words = "Prism gets the version and author too. To send new mods under a new version, set it under This update instead.";
            ui.add(egui::Label::new(RichText::new(words).color(kit::pal::muted())).wrap());
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            if neon::call_to_action(ui, "Save and publish", server_ok && version.is_ok() && !form.name.trim().is_empty() && !busy) {
                todo = Some(Do::SaveDetails);
            }
            if neon::text_action(ui, "Cancel", true) {
                todo = Some(Do::CancelEdit);
            }
        });
    });
    todo
}

fn perform(app: &mut App, todo: Do) {
    match todo {
        Do::Mods(act) => mods_page::perform(app, act),
        Do::Prism(PrismDo::ImportZip) => {
            prism_page::perform(app, PrismDo::CancelPick);
            perform(app, Do::Pick(None));
        }
        Do::Prism(PrismDo::Delete(id)) => {
            mods_page::perform(app, Act::AskDelete(DeleteTarget::Pack(MINECRAFT_FOLDER.into(), id)));
        }
        Do::Prism(d) => prism_page::perform(app, d),
        Do::Pick(into) => {
            if into.as_deref().is_some_and(|id| is_linked_pack(app, id)) {
                app.status = Some((LINKED_NO_ZIP.into(), true));
                return;
            }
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
            // Linked since the zip was picked.
            if pending.into.as_deref().is_some_and(|id| is_linked_pack(app, id)) {
                app.status = Some((LINKED_NO_ZIP.into(), true));
                return;
            }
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
                linked: is_linked_pack(app, &id),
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
