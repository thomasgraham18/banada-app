//! Minecraft packs, each one of the owner's Prism instances: linked to an
//! instance and synced from it (`prism_page`), or made and updated by
//! importing a Prism export zip. What can be done to them is here;
//! `pages::packs::minecraft` draws it. They live in `mock/minecraft/`.

use std::path::PathBuf;

use banada_admin::{
    pack_details::{check_version, tidy_version},
    prism_sync::is_linked,
    minecraft::{import_export, pack_dir, preview_export, set_instance_name, ExportPreview, MINECRAFT_FOLDER},
    workspace::{save_pack, PackDoc},
    Experience, PackConfig, PackState,
};
use banada_ui::{human_size, plural};

use crate::{
    app::App,
    mods_page::{self, free_id, Act, DeleteTarget},
    prism_page::{self, PrismDo},
    server_page::publish_one,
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
    /// The list of "Everything else" that is open.
    pub sheet: Option<crate::pages::packs::minecraft::Sheet>,
    /// "Update everyone" was pressed for this pack and is asking.
    pub asking: Option<String>,
}

impl DetailsForm {
    /// The version typed for this change: `None` leaves the numbering to Banada.
    pub(crate) fn new_version(&self) -> Result<Option<String>, String> {
        let same = self.published.is_some() && tidy_version(&self.version) == self.published;
        if same || self.version.trim().is_empty() {
            return Ok(None);
        }
        check_version(&self.version, self.published.as_deref()).map(Some)
    }
}

/// What the owner did this frame.
pub(crate) enum Do {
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

pub(crate) fn pack_name(pack: &PackDoc) -> String {
    pack.config.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| pack.id.clone())
}

pub(crate) fn is_linked_pack(app: &App, id: &str) -> bool {
    app.ws.as_ref().is_some_and(|ws| is_linked(ws, id))
}

/// A new pack that waits for its first update from Prism: it has no files to
/// publish, and nothing wrong with it either.
pub(crate) fn is_empty_link(app: &App, id: &str) -> bool {
    is_linked_pack(app, id) && app.plan_for(id).is_some_and(|p| p.files == 0)
}

/// Why a linked pack takes no zip.
const LINKED_NO_ZIP: &str = "That pack is linked to Prism, so it's updated from Prism, not from a zip.";

pub(crate) fn perform(app: &mut App, todo: Do) {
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
