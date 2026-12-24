//! Which PCs are the owner's (only they get a private release) and the "closed
//! for work" switch that shuts Banada for everyone else
//! (`banada_admin::private`). Friends > Who gets in draws them.
//!
//! Closing also puts the message where every version of Banada shows one, the
//! message on Home, and opening puts back what was there.

use std::path::PathBuf;

use banada_admin::{
    private::{self, Owner},
    site_settings::SiteSettings,
    usage,
};

use crate::{app::App, server_page::publish_list};

#[derive(Default)]
pub struct OwnerUi {
    /// The workspace `owner` was read from.
    loaded_for: Option<PathBuf>,
    owner: Option<Result<Owner, String>>,
    /// The message as typed.
    message: String,
    this_pc: Option<String>,
}

pub enum Press {
    Close,
    Open,
    SaveMessage,
    Add(String),
    Remove(String),
}

/// Put `message` on everyone's Home and send the list out.
fn show_on_home(app: &mut App, message: Option<String>, done: &'static str) {
    let Some(mock) = app.ws.as_ref().map(|ws| ws.mock()) else { return };
    let saved = SiteSettings::load(&mock).and_then(|mut settings| {
        settings.message = message;
        settings.save(&mock)?;
        Ok(settings.cleaned())
    });
    match saved {
        Ok(saved) => {
            if let Some(site) = &mut app.site {
                site.form.message = saved.message.clone();
                site.saved = saved;
            }
            app.job("sending the message", move |ctx| {
                let sent = publish_list(ctx);
                ctx.reload()?;
                sent?;
                Ok(done.to_owned())
            });
        }
        Err(e) => app.status = Some((format!("Couldn't change the message on Home: {e}"), true)),
    }
}

pub fn act(app: &mut App, press: Press) {
    let Some(ws) = app.ws.as_ref() else { return };
    let dir = usage::dir_for_site(&ws.site());
    // Read again: the server or a release may have added a PC since.
    let mut owner = match Owner::read(&dir) {
        Ok(owner) => owner,
        Err(e) => {
            app.status = Some((e, true));
            return;
        }
    };
    let on_home = SiteSettings::load(&ws.mock()).ok().and_then(|s| s.message);
    let typed = app.owner.message.trim().to_owned();
    let mut home: Option<(Option<String>, &'static str)> = None;
    match press {
        Press::Add(id) => {
            owner.pcs.insert(id);
        }
        Press::Remove(id) => {
            owner.pcs.remove(&id);
        }
        Press::Close => {
            // The PC this is pressed on is his: never shut it out.
            if let Some(id) = &app.owner.this_pc {
                owner.pcs.insert(id.clone());
            }
            if !owner.closed {
                owner.message_before = on_home;
            }
            owner.closed = true;
            owner.message = typed;
            home = Some((Some(owner.closed_message().to_owned()), "Banada is closed to everyone but you."));
        }
        Press::SaveMessage => {
            owner.message = typed;
            home = Some((Some(owner.closed_message().to_owned()), "Friends see the new message."));
        }
        Press::Open => {
            owner.closed = false;
            home = Some((owner.message_before.take(), "Banada is open to friends again."));
        }
    }
    if let Err(e) = owner.save(&dir) {
        app.status = Some((format!("Couldn't save that: {e}"), true));
        return;
    }
    app.owner.owner = Some(Ok(owner));
    if let Some((message, done)) = home {
        show_on_home(app, message, done);
    }
}

/// Read `owner.json`, once for each workspace.
pub fn load(app: &mut App, root: &std::path::Path, site: &std::path::Path) {
    let state = &mut app.owner;
    if state.loaded_for.as_deref() != Some(root) {
        let read = Owner::read(&usage::dir_for_site(site));
        state.message = read.as_ref().map(|o| o.closed_message().to_owned()).unwrap_or_default();
        state.owner = Some(read);
        state.this_pc = private::this_pcs_id();
        state.loaded_for = Some(root.to_owned());
    }
}

impl OwnerUi {
    /// `owner.json` as last read; `None` before that.
    pub fn owner(&self) -> Option<Result<&Owner, &str>> {
        self.owner.as_ref().map(|o| o.as_ref().map_err(String::as_str))
    }

    pub fn this_pc(&self) -> Option<&str> {
        self.this_pc.as_deref()
    }

    /// The closed message as typed.
    pub fn message(&mut self) -> &mut String {
        &mut self.message
    }

    /// Read the file again next frame.
    pub fn forget(&mut self) {
        self.loaded_for = None;
    }
}
