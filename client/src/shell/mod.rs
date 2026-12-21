//! The app around the features: the window, left navigation, and the pages
//! that aren't a feature (Home, Activity, Check my PC, Settings). It knows features only
//! through the `Feature` trait and never looks at their ids' meaning.

mod activity;
mod help_bar;
mod check_page;
mod home;
mod settings_page;

use banada_ui::{self as kit, space, NAV_BG, NAV_WIDTH, TITLE_BAR_HEIGHT};
use eframe::egui::{self, Margin, RichText};
use std::sync::Arc;

use crate::{
    features::{self, Cx, Feature},
    services::{
        background::{self, ShowRequest, Tray, TrayAsk},
        notify::{Level, Notifications},
        settings::{SettingsStore, StartPage},
        content::{self, ContentChecks},
        discord::{self, Discord},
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
    CheckPc,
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
    /// Home's Play button: the feature's index and the pack's id.
    Play(usize, String),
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
    /// Settings' "Send to Thomas" form.
    report: settings_page::ReportForm,
    /// "Request help": the owner sees and controls this PC for a while.
    help: help_bar::HelpBar,
    /// The Check my PC page.
    pc_check: check_page::PcCheck,
    /// What the player's Discord profile shows.
    discord: Discord,
    /// The player tried to close the window while work was running.
    close_blocked: bool,
    /// "Close anyway" was pressed: tasks were asked to stop, and the window
    /// closes as soon as none is running (an install past the point of no
    /// return finishes first, so nothing is left half done).
    close_when_idle: bool,
    /// The tray icon (`None` if Windows wouldn't make one: then closing quits).
    tray: Option<Tray>,
    /// Raised by a second Banada start, a pop-up click or the tray.
    show: ShowRequest,
    /// The window is hidden: Banada runs in the tray.
    hidden: bool,
    /// Quit for real (the tray's Quit, an update, "Close anyway").
    quitting: bool,
    /// Debug builds: `BANADA_SCREENSHOT` (see `services::screenshot`).
    #[cfg(debug_assertions)]
    screenshot: crate::services::screenshot::Screenshot,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, show: ShowRequest) -> Self {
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
        crate::services::apply_usage_setting(&mut settings);
        crate::services::updates::report_unfinished(&mut notes);
        crate::services::help::clean_up();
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
            report: Default::default(),
            help: Default::default(),
            pc_check: Default::default(),
            discord: Default::default(),
            close_blocked: false,
            close_when_idle: false,
            tray: Tray::new(&cc.egui_ctx),
            show,
            hidden: background::started_in_tray(),
            quitting: false,
            #[cfg(debug_assertions)]
            screenshot: crate::services::screenshot::Screenshot::from_env(),
        };
        #[cfg(debug_assertions)]
        app.help.preview_from_env();
        if app.settings.get().start_page == StartPage::LastUsed {
            let last = app.settings.get().last_page.clone();
            app.page = app.page_from_id(&last).unwrap_or(Page::Home);
        }
        app
    }

    /// Who runs the server, by name if the site says.
    fn owner(&self) -> String {
        self.content.owner().unwrap_or("the owner").to_owned()
    }

    fn page_id(&self, page: Page) -> &'static str {
        match page {
            Page::Home => "home",
            Page::Activity => "activity",
            Page::CheckPc => "check-pc",
            Page::Settings => "settings",
            Page::Feature(i) => self.features[i].id(),
        }
    }

    fn page_from_id(&self, id: &str) -> Option<Page> {
        match id {
            "home" => Some(Page::Home),
            "activity" => Some(Page::Activity),
            "check-pc" => Some(Page::CheckPc),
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
        if self.page == Page::CheckPc {
            self.pc_check.left();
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
        let toast = self.hidden.then_some((&self.show, ctx));
        announce_updates(features, &mut cx, toast);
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
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.poll_discord();
        if self.settings.save_failed() {
            self.notes.push(
                Level::Error,
                "Couldn't save settings",
                "Your settings will apply until you close the app, but weren't saved.",
            );
        }
    }

    /// Keep the Discord profile up to date, and say once that it shows Banada.
    fn poll_discord(&mut self) {
        let shown = !self.settings.get().hide_from_discord;
        let playing = self.features.iter().find_map(|f| f.playing());
        self.discord.show(discord_activity(shown, playing, !self.hidden, self.buddy_for_discord()));
        if self.discord.has_shown() && !self.settings.get().discord_hint_shown {
            self.notes.push(
                Level::Info,
                "Your Discord profile shows Banada",
                "Friends can see when you're in Banada or playing one of its packs. You can turn that off in Settings.",
            );
            self.settings.update(|s| s.discord_hint_shown = true);
        }
    }

    /// The buddy in the corner of the Discord picture: the web address of its
    /// picture, and its words ("Biscuit the penguin"). None until buddies are in.
    fn buddy_for_discord(&self) -> Option<(String, String)> {
        None
    }

    fn nav_panel(&mut self, ui: &mut egui::Ui) -> Option<Nav> {
        let mut nav = None;
        // Something new to look at in Activity (not while looking at it).
        let unread = self.notes.unread() > 0 && self.page != Page::Activity;
        let activity_dot = unread || self.tasks.any_running();
        let footer = self.content.short_lines();
        let owner = self.owner();
        let help = &mut self.help;
        let panel = egui::Panel::left("shell-nav")
            .exact_size(NAV_WIDTH)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(NAV_BG)
                    .inner_margin(Margin { left: 30, right: 30, top: 6, bottom: space::L as i8 }),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                kit::logo(ui, 48.0);
                ui.add_space(space::XL);
                let mut number = 0;
                let mut item = |ui: &mut egui::Ui, label: &str, page: Page, dot: bool| {
                    number += 1;
                    if kit::nav_entry(ui, Some(number), label, self.page == page, dot).clicked() {
                        nav = Some(Nav::Go(page));
                    }
                };
                item(ui, "Home", Page::Home, false);
                for (i, f) in self.features.iter().enumerate() {
                    item(ui, f.title(), Page::Feature(i), false);
                }
                item(ui, "Activity", Page::Activity, activity_dot);
                item(ui, "Check my PC", Page::CheckPc, false);
                let update_dot = self.updates.available().is_some();
                item(ui, "Settings", Page::Settings, update_dot);

                // At the bottom: the app's version and when content was
                // last checked, in small mono capitals.
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    // Bottom-up: the last line first.
                    for line in footer.iter().rev() {
                        kit::mono_label(ui, line, 11.0, kit::MUTED, 0.06);
                    }
                    kit::mono_label(ui, concat!("Banada ", env!("CARGO_PKG_VERSION")), 11.0, kit::MUTED, 0.06);
                    ui.add_space(space::M);
                    help.nav_button(ui, &owner);
                });
            });
        // The sidebar's edge: a faint cyan line.
        let edge = panel.response.rect;
        ui.painter().vline(
            edge.right(),
            edge.y_range(),
            egui::Stroke::new(1.0, kit::CYAN.gamma_multiply(0.2)),
        );
        nav
    }
}

impl eframe::App for App {
    /// Runs before every frame, and also while the window is hidden in the
    /// tray: background work (checks, tasks, updates) and the tray's clicks.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.help.logic(ctx);
        self.poll(ctx);
        let asks = self.tray.as_ref().map(Tray::poll).unwrap_or_default();
        for ask in asks {
            match ask {
                TrayAsk::Open => self.show.raise(),
                TrayAsk::CheckNow => {
                    let repaint = ctx.clone();
                    self.content.check_now(move || repaint.request_repaint());
                }
                TrayAsk::Quit => self.quit(ctx),
            }
        }
        if self.show.take() {
            self.show_window(ctx);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Nobody stays connected to a PC where Banada isn't open.
        self.help.help.shut_down();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(debug_assertions)]
        self.screenshot.poll(&ctx);

        // Closing mid-task would leave half-finished work behind (an install
        // can be recovered next launch, but it's kinder not to need that).
        // Closing the window normally keeps Banada in the tray (work goes on
        // there); the tray's Quit really ends it.
        let working = self.tasks.any_running();
        if !self.quitting && ctx.input(|i| i.viewport().close_requested()) {
            if self.keeps_in_tray() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_window(&ctx);
            } else if working {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.close_blocked = true;
            }
        }
        if !working {
            self.close_blocked = false;
            if self.close_when_idle {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        // The window has no Windows frame: this is its title bar.
        egui::Panel::top("shell-title-bar")
            .exact_size(TITLE_BAR_HEIGHT)
            .frame(egui::Frame::new().fill(NAV_BG))
            .show(ui, |ui| kit::window::title_bar(ui, |_| ()));

        let mut nav = self.nav_panel(ui);

        if self.close_blocked {
            egui::Panel::top("shell-close-blocked")
                .frame(
                    egui::Frame::new()
                        .fill(kit::WARN.gamma_multiply(0.06))
                        .stroke(egui::Stroke::new(1.0, kit::WARN.gamma_multiply(0.5)))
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

        let owner = self.owner();
        self.help.show(ui, &owner, &mut self.notes);

        if let Some(go) = self.update_banner(ui) {
            nav = Some(go);
        }

        // The ground behind every page (pages draw on a transparent frame).
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0, kit::BG);

        let page = self.page;
        let App {
            features,
            tasks,
            notes,
            settings,
            updates,
            content,
            report,
            pc_check,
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
            Page::CheckPc => check_page::show(ui, pc_check, |ui| settings_page::report_card(ui, report, updates, content)),
            Page::Settings => settings_page::show(ui, &mut cx, updates, content, report),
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
            Some(Nav::Play(i, entry_id)) => {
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
                if features[i].play(&entry_id, &mut cx) {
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

/// What the Discord profile says: the game being played, else that Banada is
/// open. Nothing while Banada only waits in the tray.
fn discord_activity(
    shown: bool,
    playing: Option<features::Playing>,
    open: bool,
    buddy: Option<(String, String)>,
) -> Option<discord::Activity> {
    if !shown {
        return None;
    }
    match playing {
        Some(game) => Some(discord::Activity {
            details: format!("Playing {}", game.name),
            state: game.detail,
            since: Some(game.since),
            buddy,
        }),
        None if open => Some(discord::Activity { details: "In the app".into(), state: String::new(), since: None, buddy }),
        None => None,
    }
}

/// One notification per pack per new version, remembered in settings so
/// it isn't repeated on the next check or after a restart. With `toast`
/// (Banada is in the tray), each also gets a Windows pop-up.
fn announce_updates(features: &[Box<dyn Feature>], cx: &mut Cx, toast: Option<(&ShowRequest, &egui::Context)>) {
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
        if let Some((show, ctx)) = toast {
            background::toast(
                &format!("New version of {}", update.name),
                &format!("Version {} is ready. Click to open Banada and update.", update.available_version),
                show,
                ctx,
            );
        }
        cx.notes.push(Level::Info, format!("New version of {}", update.name), body);
        let key = content::announce_key(&update);
        cx.settings.update(|s| {
            s.announced_updates.insert(key, update.available_version.clone());
        });
    }
}

impl App {
    /// Closing hides the window instead of quitting (the player's setting,
    /// and only when there is a tray icon to come back from).
    fn keeps_in_tray(&self) -> bool {
        self.tray.is_some() && !self.settings.get().quit_on_close
    }

    fn hide_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.hidden = true;
        if !self.settings.get().tray_hint_shown {
            background::toast(
                "Banada is still running",
                "It's in the tray by the clock, and tells you about new versions. Right-click its icon to quit.",
                &self.show,
                ctx,
            );
            self.settings.update(|s| s.tray_hint_shown = true);
        }
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.hidden = false;
        ctx.request_repaint();
    }

    /// The tray's Quit. Work still running? Show the window and ask first.
    fn quit(&mut self, ctx: &egui::Context) {
        if self.tasks.any_running() {
            self.show_window(ctx);
            self.close_blocked = true;
        } else {
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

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
                    .fill(kit::ACCENT.gamma_multiply(0.05))
                    .stroke(egui::Stroke::new(1.0, kit::ACCENT.gamma_multiply(0.5)))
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

/// The frame every shell page sits in: transparent, over the ground the
/// shell paints; the margins are inside `kit::page_scroll`, so the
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
                    notes: None,
                    action: "Update".into(),
                    problem: None,
                    busy: None,
                })
                .collect()
        }
    }

    #[test]
    fn discord_shows_the_game_first_and_nothing_from_the_tray() {
        let game = || Some(features::Playing { name: "The Pack".into(), detail: "Minecraft 26.4".into(), since: 5 });
        let says = |shown, playing, open| discord_activity(shown, playing, open, None).map(|a| (a.details, a.since));
        assert_eq!(says(true, game(), true), Some(("Playing The Pack".into(), Some(5))));
        // Playing with Banada in the tray still counts; just sitting there doesn't.
        assert_eq!(says(true, game(), false), Some(("Playing The Pack".into(), Some(5))));
        assert_eq!(says(true, None, true), Some(("In the app".into(), None)));
        assert_eq!(says(true, None, false), None);
        assert_eq!(says(false, game(), true), None);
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
        announce_updates(&features, &mut cx, None);
        announce_updates(&features, &mut cx, None);
        let titles: Vec<String> = cx.notes.newest_first().map(|n| n.title.clone()).collect();
        assert_eq!(titles, ["New version of kit", "New version of kit"]);
        assert_eq!(cx.settings.get().announced_updates.len(), 2);

        // A newer version of one of them: one more notification.
        features[0] = Box::new(Fake("mods", vec![("kit", "1.2.0")]));
        announce_updates(&features, &mut cx, None);
        announce_updates(&features, &mut cx, None);
        assert_eq!(cx.notes.newest_first().count(), 3);
        assert!(cx.notes.newest_first().next().unwrap().body.contains("1.2.0"));
    }
}
