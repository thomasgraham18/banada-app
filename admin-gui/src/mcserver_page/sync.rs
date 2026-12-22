//! Mod settings' "Copy to Prism" (`mccp_panel::ConfigTarget`): a server's
//! config goes into the Prism instance linked to the server's pack, and from
//! there to friends with the next update. The standalone server app has no
//! packs, so it has no such button.

use std::path::Path;

use banada_admin::{prism_sync, usage::file_stamp_now, workspace::Workspace};
use mccp_panel::{ConfigTarget, CopyResult};

use crate::{app::App, minecraft_page};

pub struct ToPrism {
    ws: Option<Workspace>,
    /// The server's pack: (id, name).
    pack: Option<(String, String)>,
    /// Something was copied: compare with Prism again.
    pub copied: bool,
}

const NOT_LINKED: &str = "Link your pack to Prism on the Minecraft page first.";

impl ToPrism {
    pub fn new(app: &App) -> ToPrism {
        let pack = app.prism.server_pack().map(|id| {
            let found = minecraft_page::packs(app).into_iter().find(|p| p.id == id);
            let name = found.and_then(|p| p.config.name).filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_owned());
            (id.to_owned(), name)
        });
        ToPrism { ws: app.ws.clone(), pack, copied: false }
    }
}

impl ConfigTarget for ToPrism {
    fn name(&self) -> Result<String, String> {
        self.pack.as_ref().map(|(_, name)| name.clone()).ok_or_else(|| NOT_LINKED.into())
    }

    fn copy(&mut self, folder: &Path, rel: &str, replace: bool) -> Result<CopyResult, String> {
        let (Some(ws), Some((id, _))) = (&self.ws, &self.pack) else { return Err(NOT_LINKED.into()) };
        let done = prism_sync::copy_config(ws, id, folder, rel, replace, &file_stamp_now()).map_err(|e| e.to_string())?;
        self.copied |= done == prism_sync::Copied::Copied;
        Ok(match done {
            prism_sync::Copied::Copied => CopyResult::Copied,
            prism_sync::Copied::Same => CopyResult::Same,
            prism_sync::Copied::WouldReplace => CopyResult::WouldReplace,
        })
    }
}
