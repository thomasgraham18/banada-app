//! Publishing: what is still waiting to go out (with one button for all
//! of it), the message to friends, an invite to copy, this PC's server and the
//! public address.
//! Publishing and the message are on Today, the server and your name on Setup.

use banada_admin::{site_settings::SiteSettings, Bump, PackPlan, PackState, PublishOptions};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::{
    app::{tunnel_text, App},
    layout,
    theme::*,
    worker::Tunnel,
};

/// One pack that publishing would change.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub id: String,
    pub name: String,
    /// "New · version 1.0.0" or "Update · 1.0.0 → 1.0.1".
    pub what: String,
    pub bytes: u64,
    /// The first problem that stops publishing, if any.
    pub problem: Option<String>,
}

/// What "Publish all changes" would do: every pack that isn't a draft and is
/// new or changed. Drafts are published from their own page.
pub fn changes_of(plans: &[PackPlan]) -> Vec<Change> {
    plans
        .iter()
        // Empty packs install nothing; "Publish all" leaves them out (see `empty_of`).
        .filter(|p| p.files > 0)
        .filter_map(|p| {
            let what = match &p.state {
                PackState::Unpublished { next } => format!("New · version {next}"),
                PackState::Modified { published, next } => format!("Update · {published} → {next}"),
                PackState::Live { .. } | PackState::Draft => return None,
            };
            Some(Change {
                id: p.id.clone(),
                name: p.manifest.name.clone(),
                what,
                bytes: p.bytes,
                problem: p.problems.iter().find(|x| x.is_error()).map(|x| x.text.clone()),
            })
        })
        .collect()
}

/// New or changed packs with no files: not published by "Publish all".
pub fn empty_of(plans: &[PackPlan]) -> Vec<String> {
    plans
        .iter()
        .filter(|p| p.files == 0 && matches!(p.state, PackState::Unpublished { .. } | PackState::Modified { .. }))
        .map(|p| p.manifest.name.clone())
        .collect()
}

/// The message-to-friends card: what is being typed, what is saved in
/// `mock/site.json`, and what the live pack list says.
#[derive(Debug, Clone, Default)]
pub struct SiteUi {
    pub form: SiteSettings,
    pub saved: SiteSettings,
    pub live: SiteSettings,
}

impl SiteUi {
    pub fn load(app: &App) -> Self {
        let Some(ws) = &app.ws else { return Self::default() };
        let saved = SiteSettings::load(&ws.mock()).unwrap_or_default().cleaned();
        let live = std::fs::read(ws.site().join("catalog.json"))
            .ok()
            .and_then(|b| banada_core::catalog::Catalog::parse(&b).ok())
            .map(|c| SiteSettings { message: c.message, owner: c.owner, buddies: c.buddies }.cleaned())
            .unwrap_or_default();
        SiteUi { form: saved.clone(), saved, live }
    }

    /// Saved, but friends don't have it yet.
    fn unpublished(&self) -> bool {
        self.saved != self.live
    }
}

pub fn changes(app: &App) -> Vec<Change> {
    changes_of(&app.plans)
}

pub fn publish_summary(report: &banada_admin::PublishReport) -> String {
    use banada_admin::PackStatus;
    let changed = report.packs.iter().filter(|p| !matches!(p.status, PackStatus::Unchanged { .. })).count();
    if changed == 0 && !report.catalog_changed {
        "Everything was already published.".to_owned()
    } else if changed == 0 {
        "Published the pack list.".to_owned()
    } else {
        format!("Published {} ({} new on the server).", plural(changed, "pack"), plural(report.blobs_added, "file"))
    }
}

/// The status bar line after a publish, once its updates are posted in
/// Discord (when the bot link is on; see `banada_admin::discord`).
pub fn publish_line(ctx: &crate::worker::Ctx, report: &banada_admin::PublishReport) -> String {
    let mut line = publish_summary(report);
    ctx.progress("posting in Discord…");
    if let Some(discord) = banada_admin::discord::announce_publish(&ctx.ws.site(), report) {
        line.push(' ');
        line.push_str(&discord);
    }
    line
}

/// The friends' download page (thomasg.ca, so it's up even when this PC is off).
pub const DOWNLOAD_PAGE: &str = "https://thomasg.ca/banada";

/// What "Copy invite" puts on the clipboard: the link, and the one thing a
/// friend needs to know before the unsigned installer warns them.
pub fn invite_text() -> String {
    format!(
        "I made an app called Banada that gets our mods and packs in one click. Download it here: {DOWNLOAD_PAGE}\n\
         If Windows says it protected your PC, click More info, then Run anyway."
    )
}

/// What is still waiting to go out, with one button for all of it. Packs are
/// published where they are edited, so this shows only when something is left.
pub fn publish_card(app: &mut App, ui: &mut egui::Ui) {
    let busy = app.busy.is_some();
    let changes = changes(app);
    let blocked = changes.iter().any(|c| c.problem.is_some());
    let drafts = app.plans.iter().filter(|p| p.state == PackState::Draft).count();
    let empty = empty_of(&app.plans);
    let site_unpublished = app.site.as_ref().is_some_and(SiteUi::unpublished);
    // Once everything is out, the next publish starts with an empty note.
    if changes.is_empty() && !busy {
        app.publish_notes.clear();
    }
    // Only when something is waiting (or the site has no pack list yet).
    if changes.is_empty() && !site_unpublished && app.tunnel != Some(Tunnel::NotPublished) {
        return;
    }
    let mut publish = false;
    // Also offered with no changes: it writes a missing pack list.
    let label = match (changes.is_empty(), site_unpublished) {
        (false, _) => "Publish all changes",
        (true, true) => "Publish message",
        (true, false) => "Publish again",
    };
    layout::card(
        ui,
        "Waiting to be published",
        |ui| publish = primary_button(ui, label, !busy && !blocked),
        |ui| {
            let line = if changes.is_empty() {
                "Nothing new: everything is published.".to_owned()
            } else {
                let total: u64 = changes.iter().map(|c| c.bytes).sum();
                format!("{} · {} in total", plural(changes.len(), "pack"), human_size(total))
            };
            ui.label(RichText::new(line).color(kit::pal::muted()));
            for c in &changes {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&c.name).font(bold(14.0)).color(kit::pal::text()));
                    ui.label(RichText::new(&c.what).color(ACCENT));
                    ui.label(RichText::new(human_size(c.bytes)).color(kit::pal::muted()));
                });
                if let Some(problem) = &c.problem {
                    ui.label(RichText::new(format!("Can't publish yet: {problem}")).color(kit::pal::error()));
                }
            }
            if !changes.is_empty() {
                ui.add_space(14.0);
                field_label(ui, "What's new (optional): friends see this with the update");
                ui.add_enabled(
                    !busy,
                    egui::TextEdit::multiline(&mut app.publish_notes)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .hint_text(RichText::new("e.g. Added Create, fixed the crash at spawn").color(kit::pal::muted()))
                        .margin(egui::Margin::symmetric(14, 11)),
                );
            }
            if !empty.is_empty() {
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!(
                        "Left out because they have no files yet: {}.",
                        empty.join(", ")
                    ))
                    .color(kit::pal::amber()),
                );
            }
            if drafts > 0 {
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!(
                        "{} not included: open one and press Publish when it's ready.",
                        plural(drafts, "draft")
                    ))
                    .color(kit::pal::muted()),
                );
            }
        },
    );
    if publish {
        let notes = Some(app.publish_notes.clone()).filter(|n| !n.trim().is_empty());
        publish_all(app, notes);
    }
}

/// Save the message or your name, whichever `keep` takes from the form, and
/// send the list out. What is half typed in the other stays unsaved.
fn save_site(app: &mut App, keep: impl FnOnce(&SiteSettings, &mut SiteSettings)) {
    let (Some(site), Some(ws)) = (app.site.as_mut(), &app.ws) else { return };
    let mut next = site.saved.clone();
    keep(&site.form, &mut next);
    match next.save(&ws.mock()) {
        Ok(()) => {
            site.saved = next.cleaned();
            publish_message(app);
        }
        Err(e) => app.status = Some((format!("Couldn't save that: {e}"), true)),
    }
}

/// The message on everyone's Home.
pub fn message_card(app: &mut App, ui: &mut egui::Ui) {
    let busy = app.busy.is_some();
    let Some(site) = app.site.as_mut() else { return };
    let mut send = false;
    let edited = cleaned_text(&site.form.message) != cleaned_text(&site.saved.message);
    let unsent = site.unpublished();
    layout::card(ui, "Message to friends", |_| (), |ui| {
        let title = ui.label(
            RichText::new("On everyone's Home, e.g. \"Server restarts Friday 8pm\". Empty for none.").color(kit::pal::muted()),
        );
        let mut message = site.form.message.clone().unwrap_or_default();
        ui.add_enabled(
            !busy,
            egui::TextEdit::multiline(&mut message)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(14, 11)),
        )
        .labelled_by(title.id);
        site.form.message = Some(message);
        ui.horizontal(|ui| {
            // Saving sends it out too: no separate publish step.
            let label = if edited || !unsent { "Save and send" } else { "Send" };
            send = primary_button(ui, label, !busy && (edited || unsent));
            let note = if edited {
                "Not sent yet."
            } else if unsent {
                "Saved, but friends don't have it yet."
            } else {
                "Friends have this."
            };
            ui.label(RichText::new(note).color(kit::pal::muted()));
        });
    });
    if send {
        save_site(app, |form, next| next.message = form.message.clone());
    }
}

/// The owner's first name, as the app says it.
pub fn name_card(app: &mut App, ui: &mut egui::Ui) {
    let busy = app.busy.is_some();
    if app.site.is_none() {
        app.site = Some(SiteUi::load(app));
    }
    let Some(site) = app.site.as_mut() else { return };
    let mut send = false;
    let edited = cleaned_text(&site.form.owner) != cleaned_text(&site.saved.owner);
    layout::card(ui, "Your first name", |_| (), |ui| {
        let label = field_label(ui, "The app says \"Tell Thomas\" and \"Send to Thomas\"");
        let mut owner = site.form.owner.clone().unwrap_or_default();
        ui.add_enabled(
            !busy,
            egui::TextEdit::singleline(&mut owner).hint_text("Thomas").desired_width(f32::INFINITY).margin(egui::Margin::symmetric(14, 9)),
        )
        .labelled_by(label.id);
        site.form.owner = Some(owner);
        send = outline_button(ui, "Save name", !busy && edited);
    });
    if send {
        save_site(app, |form, next| next.owner = form.owner.clone());
    }
}

fn cleaned_text(text: &Option<String>) -> String {
    text.as_deref().unwrap_or_default().trim().to_owned()
}

/// The download link with two lines to paste into Discord.
pub fn copy_invite(app: &mut App, ctx: &egui::Context) {
    ctx.copy_text(invite_text());
    app.status = Some((format!("Copied the invite ({DOWNLOAD_PAGE}). Paste it to a friend on Discord."), false));
}

/// This PC's server and the public address, the first half of Setup's site card.
pub fn server_lines(app: &mut App, ui: &mut egui::Ui) {
    let (tunnel_color, tunnel_words) = tunnel_text(app);
    let tunnel_help = match app.tunnel {
        Some(Tunnel::Up) => "Friends' copies of Banada can see what you've published.",
        Some(Tunnel::NotPublished) => "The tunnel works, but there is no pack list yet. Publish to create it.",
        Some(Tunnel::Down) => {
            "Friends can't reach your server. Check that this tool is serving and that the Cloudflare tunnel is running."
        }
        None => "",
    };
    let mut toggle = false;
    let (color, words) = if app.server.is_some() {
        (kit::pal::mint(), format!("Serving on this PC, port {}", app.config.serve_port))
    } else if app.server_elsewhere {
        (kit::pal::mint(), format!("Served by the background server, port {}", app.config.serve_port))
    } else if let Some(e) = &app.server_error {
        (kit::pal::error(), e.clone())
    } else {
        (kit::pal::muted(), "Not serving".to_owned())
    };
    // Nothing to start or stop here when the background server does it.
    let can_toggle = app.server.is_some() || !app.server_elsewhere;
    let label = if app.server.is_some() { "Stop" } else { "Start" };
    layout::line_row(ui, color, &words, |ui| {
        if can_toggle {
            toggle = kit::small_button(ui, label, true);
        }
    });
    layout::line_row(ui, tunnel_color, &format!("{}: {tunnel_words}", app.config.base_url), |_| ());
    // The last thing asked of this PC's server.
    let requests = app.server.is_some().then(|| app.server_stats.lock().ok()).flatten().and_then(|s| {
        s.last.as_ref().map(|last| format!("{} · last {}", banada_ui::plural(s.count as usize, "request"), last_request(last)))
    });
    if let Some(words) = requests {
        ui.add(egui::Label::new(RichText::new(words).color(kit::pal::muted())).truncate());
    }
    if !tunnel_help.is_empty() {
        ui.label(RichText::new(tunnel_help).color(kit::pal::muted()));
    }
    if let Some(dir) = crate::log::dir() {
        if link(ui, "Open log folder", ACCENT, true) {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::process::Command::new("explorer.exe").arg(&dir).spawn();
        }
    }
    if toggle {
        app.toggle_server();
    }
}

/// "GET /manifests/a-long-pack-name.json 200", with a long path shortened.
fn last_request(log: &banada_admin::RequestLog) -> String {
    const MAX: usize = 28;
    let path = if log.path.chars().count() > MAX {
        format!("{}…", log.path.chars().take(MAX - 1).collect::<String>())
    } else {
        log.path.clone()
    };
    format!("{} {path} {}", log.method, log.status)
}

/// Publish one pack right away (inside a job), for the pages that publish
/// as they save. Returns the line for the status bar.
pub fn publish_one(ctx: &crate::worker::Ctx, id: &str, notes: Option<String>) -> Result<String, banada_admin::AdminError> {
    // Without the key, or on a site someone else changed, nothing is published.
    ctx.sign(&[])?;
    ctx.progress("publishing…");
    let report = banada_admin::publish_with(
        &PublishOptions {
            notes,
            mock: ctx.ws.mock(),
            site: ctx.ws.site(),
            base_url: ctx.base_url.clone(),
            bump: Bump::Patch,
            only: Some(vec![id.to_owned()]),
        },
        &ctx.cache,
        &|event| match event {
            banada_admin::Event::Hashing { file, .. } => ctx.progress(format!("Checking {file}")),
            banada_admin::Event::BlobAdded { file, .. } => ctx.progress(format!("Copying {file}")),
            banada_admin::Event::Pack { .. } => {}
        },
    )?;
    ctx.sign(&report.written)?;
    ctx.recheck_tunnel();
    Ok(publish_line(ctx, &report))
}

/// Publish only the pack list (message, owner name, game names), leaving
/// every pack exactly as it is on the site (`only` with no ids).
pub fn publish_list(ctx: &crate::worker::Ctx) -> Result<(), banada_admin::AdminError> {
    ctx.sign(&[])?;
    let report = banada_admin::publish_with(
        &PublishOptions {
            notes: None,
            mock: ctx.ws.mock(),
            site: ctx.ws.site(),
            base_url: ctx.base_url.clone(),
            bump: Bump::Patch,
            only: Some(Vec::new()),
        },
        &ctx.cache,
        &|_| {},
    )?;
    ctx.sign(&report.written)?;
    ctx.recheck_tunnel();
    Ok(())
}

/// Give a friend's install a buddy picked by hand (`None` = its own again)
/// and send it out with the pack list.
pub fn pick_buddy(app: &mut App, install_id: &str, buddy: Option<banada_core::buddy::Buddy>) {
    let Some(mock) = app.ws.as_ref().map(|ws| ws.mock()) else { return };
    let key = banada_core::buddy::pick_key(install_id);
    // From the file: what is being typed on Today or Setup stays unsaved.
    let saved = SiteSettings::load(&mock).and_then(|mut settings| {
        match buddy {
            Some(b) => settings.buddies.insert(key, b),
            None => settings.buddies.remove(&key),
        };
        settings.save(&mock)?;
        Ok(settings.cleaned())
    });
    match saved {
        Ok(saved) => {
            if let Some(site) = &mut app.site {
                site.form.buddies = saved.buddies.clone();
                site.saved = saved;
            }
            app.job("sending the buddy", |ctx| {
                let sent = publish_list(ctx);
                ctx.reload()?;
                sent?;
                Ok("Sent: the buddy is there next time their Banada checks.".to_owned())
            });
        }
        Err(e) => app.status = Some((format!("Couldn't save that buddy: {e}"), true)),
    }
}

fn publish_message(app: &mut App) {
    app.job("sending the message", |ctx| {
        let sent = publish_list(ctx);
        ctx.reload()?;
        sent?;
        Ok("Sent: friends see it next time Banada checks.".to_owned())
    });
}

/// Publish every pack that isn't a draft. `notes` go with the packs that get
/// a new version.
pub(crate) fn publish_all(app: &mut App, notes: Option<String>) {
    app.job("publishing", |ctx| {
        // Without the key, or on a site someone else changed, nothing is published.
        ctx.sign(&[])?;
        let report = banada_admin::publish_with(
            &PublishOptions {
                notes,
                mock: ctx.ws.mock(),
                site: ctx.ws.site(),
                base_url: ctx.base_url.clone(),
                bump: Bump::Patch,
                only: None,
            },
            &ctx.cache,
            &|event| match event {
                banada_admin::Event::Hashing { file, .. } => ctx.progress(format!("Checking {file}")),
                banada_admin::Event::BlobAdded { file, .. } => ctx.progress(format!("Copying {file}")),
                banada_admin::Event::Pack { .. } => {}
            },
        )?;
        ctx.sign(&report.written)?;
        ctx.reload()?;
        ctx.recheck_tunnel();
        Ok(publish_line(ctx, &report))
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_invite_has_the_link_and_the_smartscreen_steps() {
        let text = super::invite_text();
        assert!(text.contains("Download it here: https://thomasg.ca/banada\n"), "{text}");
        assert!(text.ends_with("click More info, then Run anyway."));
        assert_eq!(text.lines().count(), 2);
    }

    use super::*;
    use banada_admin::HashCache;
    use std::fs;

    #[test]
    fn the_preview_lists_new_and_changed_packs_but_not_drafts() {
        let dir = std::env::temp_dir().join(format!("banada-admin-gui-changes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (mock, site) = (dir.join("mock"), dir.join("site"));
        let file = |p: &str, text: &str| {
            let path = mock.join(p);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        file("g/live/GAME/a.txt", "a");
        file("g/draft/pack.json", r#"{"draft": true}"#);
        file("g/draft/GAME/b.txt", "b");
        file("downloads/pics/pack.json", r#"{"experience": "files", "name": "Pictures"}"#);
        file("downloads/pics/DOWNLOADS/c.png", "c");
        file("g/empty/pack.json", "{}");
        let quiet = |_: banada_admin::Event| {};
        let cache = HashCache::new();

        let plans = banada_admin::plan(&mock, &site, Bump::Patch, &cache, &quiet).unwrap();
        let mut ids: Vec<String> = changes_of(&plans).into_iter().map(|c| c.id).collect();
        ids.sort();
        assert_eq!(ids, ["live", "pics"]);
        assert_eq!(empty_of(&plans), ["empty"]);

        banada_admin::publish(
            &PublishOptions {
                notes: None,
                mock: mock.clone(),
                site: site.clone(),
                base_url: "http://x".into(),
                bump: Bump::Patch,
                only: None,
            },
            &quiet,
        )
        .unwrap();
        let plans = banada_admin::plan(&mock, &site, Bump::Patch, &cache, &quiet).unwrap();
        assert!(changes_of(&plans).is_empty());

        file("g/live/GAME/a.txt", "a, changed");
        let plans = banada_admin::plan(&mock, &site, Bump::Patch, &cache, &quiet).unwrap();
        let c = changes_of(&plans);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].what, "Update · 1.0.0 → 1.0.1");
        let _ = fs::remove_dir_all(&dir);
    }
}
