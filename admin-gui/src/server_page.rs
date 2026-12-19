//! The Publish page: this PC's server, the public address friends use, and
//! one button that publishes every change, with a preview of what changes.

use banada_admin::{Bump, PackPlan, PackState, PublishOptions};
use banada_ui as kit;
use eframe::egui::{self, Align, Layout, Margin, RichText};

use crate::{
    app::{chrome, tunnel_text, App, Screen},
    mods_page::message_line,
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

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Server);
    let busy = app.busy.is_some();
    let changes = changes(app);
    let blocked = changes.iter().any(|c| c.problem.is_some());
    let drafts = app.plans.iter().filter(|p| p.state == PackState::Draft).count();
    let empty = empty_of(&app.plans);
    let (tunnel_color, tunnel_words) = tunnel_text(app);
    let tunnel_help = match app.tunnel {
        Some(Tunnel::Up) => "Friends' copies of Banada can see what you've published.",
        Some(Tunnel::NotPublished) => "The tunnel works, but there is no pack list yet. Publish to create it.",
        Some(Tunnel::Down) => {
            "Friends can't reach your server. Check that this tool is serving and that the Cloudflare tunnel is running."
        }
        None => "",
    };
    let mut publish = false;
    let mut toggle = false;

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 32, right: 32, top: 28, bottom: 16 }))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width().min(900.0));
                kit::heading(ui, "Publish");
                ui.label(RichText::new("Share your changes with friends, and see whether they can reach you.").color(DESC));
                ui.add_space(20.0);
                message_line(ui, app);

                kit::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Changes to publish").font(bold(16.0)).color(TEXT));
                            let line = if changes.is_empty() {
                                "Nothing new: everything is published.".to_owned()
                            } else {
                                let total: u64 = changes.iter().map(|c| c.bytes).sum();
                                format!("{} · {} in total", plural(changes.len(), "pack"), human_size(total))
                            };
                            ui.label(RichText::new(line).color(MUTED));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            // Also offered with no changes: it writes a missing pack list.
                            let label = if changes.is_empty() { "Publish again" } else { "Publish all changes" };
                            if primary_button(ui, label, !busy && !blocked) {
                                publish = true;
                            }
                        });
                    });
                    for c in &changes {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&c.name).font(bold(14.0)).color(TEXT));
                            ui.label(RichText::new(&c.what).color(ACCENT));
                            ui.label(RichText::new(human_size(c.bytes)).color(MUTED));
                        });
                        if let Some(problem) = &c.problem {
                            ui.label(RichText::new(format!("Can't publish yet: {problem}")).color(RED));
                        }
                    }
                    if !empty.is_empty() {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!(
                                "Left out because they have no files yet: {}.",
                                empty.join(", ")
                            ))
                            .color(AMBER),
                        );
                    }
                    if drafts > 0 {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!(
                                "{} not included: open one and press Publish when it's ready.",
                                plural(drafts, "draft")
                            ))
                            .color(MUTED),
                        );
                    }
                });
                ui.add_space(16.0);

                kit::card(ui, |ui| {
                    ui.label(RichText::new("Your server").font(bold(16.0)).color(TEXT));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let (color, words) = if app.server.is_some() {
                            (GREEN, format!("Serving on this PC, port {}", app.config.serve_port))
                        } else if let Some(e) = &app.server_error {
                            (RED, e.clone())
                        } else {
                            (MUTED, "Not serving".to_owned())
                        };
                        kit::dot(ui, color, 8.0);
                        ui.label(RichText::new(words).color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = if app.server.is_some() { "Stop" } else { "Start" };
                            if outline_button(ui, label, true) {
                                toggle = true;
                            }
                        });
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        kit::dot(ui, tunnel_color, 8.0);
                        ui.label(RichText::new(format!("{}: {tunnel_words}", app.config.base_url)).color(TEXT));
                    });
                    if !tunnel_help.is_empty() {
                        ui.label(RichText::new(tunnel_help).color(MUTED));
                    }
                    ui.add_space(12.0);
                    if let Some(dir) = crate::log::dir() {
                        if link(ui, "Open log folder", ACCENT, true) {
                            let _ = std::fs::create_dir_all(&dir);
                            let _ = std::process::Command::new("explorer.exe").arg(&dir).spawn();
                        }
                    }
                });
            });
        });

    if toggle {
        app.toggle_server();
    }
    if publish {
        publish_all(app);
    }
}

/// Publish every pack that isn't a draft.
fn publish_all(app: &mut App) {
    app.job("publishing", |ctx| {
        // Without the key, or on a site someone else changed, nothing is published.
        ctx.sign(&[])?;
        let report = banada_admin::publish_with(
            &PublishOptions {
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
        Ok(publish_summary(&report))
    });
}

#[cfg(test)]
mod tests {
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
