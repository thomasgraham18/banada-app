//! The app around the features: the window, left navigation, and the pages
//! that aren't a feature (Home, Activity, Settings). It knows features only
//! through the `Feature` trait and never looks at their ids' meaning.

mod activity;
mod home;
mod settings_page;

use banada_ui::{self as kit, space, text_strong, Icon, NAV_BG, NAV_WIDTH, TITLE_BAR_HEIGHT};
use eframe::egui::{self, Margin, RichText};
use std::sync::Arc;

use crate::{
    features::{self, Cx, Feature},
    services::{
        notify::{Level, Notifications},
        settings::{SettingsStore, StartPage},
        content::{self, ContentChecks},
        tasks::{Ended, Tasks},
        updates::Updates,
    },
};

/// Which page is showing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    /// A feature, by its index in `features`.
    Feature(usize),
    Activity,
    Settings,
}

/// Something a page asks the shell to do (collected while drawing).
pub enum Nav {
    Go(Page),
    /// Press a feature card's button (index into `features`).
    CardAction(usize),
    /// Start a content update: the feature's index and the pack's id.
    StartUpdate(usize, String),
    /// "Check now" for new content.
    CheckContent,
}

pub struct App {
    features: Vec<Box<dyn Feature>>,
    page: Page,
    tasks: Tasks,
    notes: Notifications,
    settings: SettingsStore,
    /// Banada's own updates (app core, not a feature).
    updates: Updates,
    /// The background check for new content (feeds the features).
    content: ContentChecks,
    /// The player tried to close the window while work was running.
    close_blocked: bool,
    /// "Close anyway" was pressed: tasks were asked to stop, and the window
    /// closes as soon as none is running (an install past the point of no
    /// return finishes first, so nothing is left half done).
    close_when_idle: bool,
    /// Debug builds: `BANADA_SCREENSHOT` (see `services::screenshot`).
    #[cfg(debug_assertions)]
    screenshot: crate::services::screenshot::Screenshot,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        kit::setup(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        let mut tasks = Tasks::new(Arc::new(move || ctx.request_repaint()));
        let mut notes = Notifications::default();
        let data_dir = crate::services::dirs::data_dir().ok();
        let (mut settings, damaged) = SettingsStore::open(data_dir);
        if damaged {
            notes.push(
                Level::Info,
                "Settings were reset",
                "Your settings file couldn't be read, so it was set aside and the defaults are used.",
            );
        }
        crate::services::updates::report_unfinished(&mut notes);
        let features = {
            let mut cx = Cx {
                tasks: &mut tasks,
                notes: &mut notes,
                settings: &mut settings,
                egui: &cc.egui_ctx,
            };
            features::all(&mut cx)
        };
        let mut app = App {
            features,
            page: Page::Home,
            tasks,
            notes,
            settings,
            updates: Updates::default(),
            content: ContentChecks::default(),
            close_blocked: false,
            close_when_idle: false,
            #[cfg(debug_assertions)]
            screenshot: crate::services::screenshot::Screenshot::from_env(),
        };
        if app.settings.get().start_page == StartPage::LastUsed {
            let last = app.settings.get().last_page.clone();
            app.page = app.page_from_id(&last).unwrap_or(Page::Home);
        }
        app
    }

    fn page_id(&self, page: Page) -> &'static str {
        match page {
            Page::Home => "home",
            Page::Activity => "activity",
            Page::Settings => "settings",
            Page::Feature(i) => self.features[i].id(),
        }
    }

    fn page_from_id(&self, id: &str) -> Option<Page> {
        match id {
            "home" => Some(Page::Home),
            "activity" => Some(Page::Activity),
            "settings" => Some(Page::Settings),
            _ => self.features.iter().position(|f| f.id() == id).map(Page::Feature),
        }
    }

    fn go(&mut self, page: Page) {
        if page == self.page {
            return;
        }
        if self.page == Page::Activity {
            // The player has seen them now.
            self.notes.mark_all_read();
        }
        self.page = page;
        let id = self.page_id(page).to_owned();
        self.settings.update(|s| s.last_page = id);
    }

    /// Every frame: let features pick up background results, and turn ended
    /// tasks into notifications.
    fn poll(&mut self, ctx: &egui::Context) {
        let App {
            features,
            tasks,
            notes,
            settings,
            ..
        } = self;
        let mut cx = Cx {
            tasks,
            notes,
            settings,
            egui: ctx,
        };
        for feature in features.iter_mut() {
            feature.poll(&mut cx);
        }
        let auto = !cx.settings.get().skip_content_checks;
        let repaint = {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        let (fresh, wait) = self.content.poll(auto, repaint);
        if let Some(catalog) = fresh {
            for feature in features.iter_mut() {
                feature.catalog_changed(&catalog, &mut cx);
            }
        }
        if let Some(wait) = wait {
            ctx.request_repaint_after(wait);
        }
        announce_updates(features, &mut cx);
        for (task, ended) in self.tasks.poll() {
            let (level, body) = match ended {
                Ended::Finished(m) => (Level::Success, m),
                Ended::Failed(m) => (Level::Error, m),
                Ended::Cancelled(m) => (Level::Info, m),
            };
            self.notes.push(level, task.name, body);
        }
        let repaint = {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        if let Some(wait) = self.updates.poll(&self.settings, &mut self.notes, repaint) {
            ctx.request_repaint_after(wait);
        }
        if self.updates.after_tasks(&self.tasks, &mut self.notes) {
            // The installer is running and will start the new version.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.settings.save_failed() {
            self.notes.push(
                Level::Error,
                "Couldn't save settings",
                "Your settings will apply until you close the app, but weren't saved.",
            );
        }
    }

    fn nav_panel(&mut self, ui: &mut egui::Ui) -> Option<Nav> {
        let mut nav = None;
        // Something new to look at in Activity (not while looking at it).
        let unread = self.notes.unread() > 0 && self.page != Page::Activity;
        let activity_dot = unread || self.tasks.any_running();
        egui::Panel::left("shell-nav")
            .exact_size(NAV_WIDTH)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(NAV_BG)
                    .inner_margin(Margin::symmetric(space::S as i8 + 4, space::M as i8)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = space::XS;
                let mut item = |ui: &mut egui::Ui, icon: Icon, label: &str, page: Page, dot: bool| {
                    if kit::nav_item_with_icon(ui, Some(icon), label, self.page == page, dot).clicked() {
                        nav = Some(Nav::Go(page));
                    }
                };
                item(ui, Icon::Home, "Home", Page::Home, false);
                for (i, f) in self.features.iter().enumerate() {
                    item(ui, f.icon(), f.title(), Page::Feature(i), false);
                }
                item(ui, Icon::Pulse, "Activity", Page::Activity, activity_dot);
                let update_dot = self.updates.available().is_some();
                item(ui, Icon::Sliders, "Settings", Page::Settings, update_dot);

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(space::S);
                        ui.label(
                            RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                                .font(kit::mono(12.0))
                                .color(kit::MUTED),
                        );
                    });
                });
            });
        nav
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        #[cfg(debug_assertions)]
        self.screenshot.poll(&ctx);

        // Closing mid-task would leave half-finished work behind (an install
        // can be recovered next launch, but it's kinder not to need that).
        let working = self.tasks.any_running();
        if working && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_blocked = true;
        }
        if !working {
            self.close_blocked = false;
            if self.close_when_idle {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        // The window has no Windows frame: this is its title bar.
        egui::Panel::top("shell-title-bar")
            .exact_size(TITLE_BAR_HEIGHT)
            .frame(egui::Frame::new().fill(NAV_BG))
            .show(ui, |ui| kit::window::title_bar(ui, wordmark));

        let mut nav = self.nav_panel(ui);

        if self.close_blocked {
            egui::Panel::top("shell-close-blocked")
                .frame(
                    egui::Frame::new()
                        .fill(kit::WARN.gamma_multiply(0.12))
                        .inner_margin(Margin::symmetric(space::L as i8, space::S as i8)),
                )
                .show(ui, |ui| {
                    if self.close_when_idle {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Stopping safely… Banada closes as soon as it can.")
                                    .color(kit::WARN),
                            );
                        });
                        return;
                    }
                    let (_, close_anyway) = kit::split_row(
                        ui,
                        |ui| {
                            ui.label(
                                RichText::new("Wait for the current task to finish, then close the app.")
                                    .color(kit::WARN),
                            );
                        },
                        |ui| kit::secondary_button(ui, "Close anyway", true),
                    );
                    if close_anyway {
                        // Ask every task to stop where it safely can.
                        let ids: Vec<_> = self.tasks.running().map(|t| t.id).collect();
                        for id in ids {
                            self.tasks.cancel(id);
                        }
                        self.close_when_idle = true;
                    }
                });
        }

        if let Some(go) = self.update_banner(ui) {
            nav = Some(go);
        }

        // Behind every page: faint glows, so the background isn't flat.
        // Pages draw on a transparent background to let them show.
        kit::paint::backdrop(ui.painter(), ui.available_rect_before_wrap());

        let page = self.page;
        let App {
            features,
            tasks,
            notes,
            settings,
            updates,
            content,
            ..
        } = self;
        let mut cx = Cx {
            tasks,
            notes,
            settings,
            egui: &ctx,
        };
        match page {
            Page::Feature(i) => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::new())
                    .show(ui, |ui| features[i].ui(ui, &mut cx));
            }
            Page::Home => nav = home::show(ui, features, &cx, content).or(nav),
            Page::Activity => activity::show(ui, &mut cx),
            Page::Settings => settings_page::show(ui, &mut cx, updates, content),
        }

        match nav {
            Some(Nav::Go(page)) => self.go(page),
            Some(Nav::CardAction(i)) => {
                let App {
                    features,
                    tasks,
                    notes,
                    settings,
                    ..
                } = self;
                let mut cx = Cx {
                    tasks,
                    notes,
                    settings,
                    egui: &ctx,
                };
                if features[i].card_action(&mut cx) {
                    self.go(Page::Feature(i));
                }
            }
            Some(Nav::StartUpdate(i, entry_id)) => {
                let App {
                    features,
                    tasks,
                    notes,
                    settings,
                    ..
                } = self;
                let mut cx = Cx {
                    tasks,
                    notes,
                    settings,
                    egui: &ctx,
                };
                if features[i].start_update(&entry_id, &mut cx) {
                    self.go(Page::Feature(i));
                }
            }
            Some(Nav::CheckContent) => {
                let repaint = ctx.clone();
                self.content.check_now(move || repaint.request_repaint());
            }
            None => {}
        }

        // Last, so the window's edges sit on top of everything.
        kit::window::resize_edges(ui);
    }
}

/// The logo and name at the left of the title bar.
fn wordmark(ui: &mut egui::Ui) {
    ui.add_space(space::M + 4.0);
    let (mark, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
    kit::paint::gradient_rect(ui.painter(), mark, 6.0, false, |t| kit::paint::brand(t, 1.0));
    ui.painter().text(
        mark.center() + egui::vec2(0.0, -0.5),
        egui::Align2::CENTER_CENTER,
        "b",
        text_strong(14.0),
        kit::ON_ACCENT,
    );
    ui.add_space(space::XS);
    ui.label(RichText::new("banada").font(text_strong(15.0)).color(kit::TEXT));
}

/// One notification per pack per new version, remembered in settings so
/// it isn't repeated on the next check or after a restart.
fn announce_updates(features: &[Box<dyn Feature>], cx: &mut Cx) {
    let updates: Vec<_> = features.iter().flat_map(|f| f.updates()).collect();
    let due: Vec<_> = content::to_announce(&updates, &cx.settings.get().announced_updates)
        .into_iter()
        .cloned()
        .collect();
    for update in due {
        let body = if update.installed_version.is_empty() {
            format!("Version {} is available. Update it from Home.", update.available_version)
        } else {
            format!(
                "Version {} is available (you have {}). Update it from Home.",
                update.available_version, update.installed_version
            )
        };
        cx.notes.push(Level::Info, format!("New version of {}", update.name), body);
        let key = content::announce_key(&update);
        cx.settings.update(|s| {
            s.announced_updates.insert(key, update.available_version.clone());
        });
    }
}

impl App {
    /// A thin bar at the top while a newer Banada is available or being
    /// installed. Returns where to go if "What's new" was pressed.
    fn update_banner(&mut self, ui: &mut egui::Ui) -> Option<Nav> {
        let waiting = self.updates.ready_version();
        if waiting.is_none() && !self.updates.show_banner() {
            return None;
        }
        let mut nav = None;
        egui::Panel::top("shell-update")
            .frame(
                egui::Frame::new()
                    .fill(kit::ACCENT.gamma_multiply(0.12))
                    .inner_margin(Margin::symmetric(space::L as i8, space::S as i8)),
            )
            .show(ui, |ui| {
                if let Some(version) = &waiting {
                    ui.label(
                        RichText::new(format!(
                            "Banada {version} is ready. It will restart to update when the current task finishes."
                        ))
                        .color(kit::TEXT),
                    );
                    return;
                }
                let Some(release) = self.updates.available() else { return };
                let version = release.version.clone();
                let busy = self.updates.busy();
                let (whats_new, (later, start)) = kit::split_row(
                    ui,
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("Banada {version} is available.")).color(kit::TEXT));
                            kit::link(ui, "What's new", kit::ACCENT, true)
                        })
                        .inner
                    },
                    |ui| {
                        // Right to left: the first button added is the rightmost.
                        let later = kit::small_button(ui, "Later", true);
                        let start = kit::small_button(ui, crate::services::updates::action_label(), !busy);
                        (later, start)
                    },
                );
                if whats_new {
                    nav = Some(Nav::Go(Page::Settings));
                }
                if later {
                    self.updates.dismiss();
                }
                if start {
                    self.updates.start(&mut self.tasks);
                }
            });
        nav
    }
}

/// The frame every shell page sits in: transparent, so the window's
/// backdrop shows; the margins are inside `kit::page_scroll`, so the
/// scroll bar is at the window's edge.
fn page_frame() -> egui::Frame {
    egui::Frame::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::ContentUpdate;

    /// A feature that only reports updates.
    struct Fake(&'static str, Vec<(&'static str, &'static str)>);

    impl Feature for Fake {
        fn id(&self) -> &'static str {
            self.0
        }
        fn title(&self) -> &str {
            self.0
        }
        fn card(&self) -> features::Card {
            features::Card {
                title: String::new(),
                status: String::new(),
                badge: None,
                action: None,
            }
        }
        fn ui(&mut self, _: &mut egui::Ui, _: &mut Cx) {}
        fn updates(&self) -> Vec<ContentUpdate> {
            self.1
                .iter()
                .map(|(id, version)| ContentUpdate {
                    feature_id: self.0,
                    entry_id: (*id).into(),
                    name: (*id).into(),
                    installed_version: "1.0.0".into(),
                    available_version: (*version).into(),
                    download_bytes: None,
                    summary: String::new(),
                    action: "Update".into(),
                    problem: None,
                    busy: None,
                })
                .collect()
        }
    }

    #[test]
    fn updates_from_every_feature_are_announced_once() {
        let mut tasks = Tasks::new(Arc::new(|| {}));
        let mut notes = Notifications::default();
        let (mut settings, _) = SettingsStore::open(None);
        let ctx = egui::Context::default();
        let mut cx = Cx {
            tasks: &mut tasks,
            notes: &mut notes,
            settings: &mut settings,
            egui: &ctx,
        };
        // The same pack id in two features is two different things.
        let mut features: Vec<Box<dyn Feature>> = vec![
            Box::new(Fake("mods", vec![("kit", "1.1.0")])),
            Box::new(Fake("downloads", vec![("kit", "2.0.0")])),
        ];
        announce_updates(&features, &mut cx);
        announce_updates(&features, &mut cx);
        let titles: Vec<String> = cx.notes.newest_first().map(|n| n.title.clone()).collect();
        assert_eq!(titles, ["New version of kit", "New version of kit"]);
        assert_eq!(cx.settings.get().announced_updates.len(), 2);

        // A newer version of one of them: one more notification.
        features[0] = Box::new(Fake("mods", vec![("kit", "1.2.0")]));
        announce_updates(&features, &mut cx);
        announce_updates(&features, &mut cx);
        assert_eq!(cx.notes.newest_first().count(), 3);
        assert!(cx.notes.newest_first().next().unwrap().body.contains("1.2.0"));
    }
}
