//! Settings: what the app opens on, and where it keeps its files.

use banada_ui::{self as kit, smooth::Graphics, space, text_strong, Theme};
use eframe::egui::{self, Margin, RichText};

use super::{page_frame, sign_in, Nav, Page};
use crate::{
    features::Cx,
    services::{
        account::Account,
        content::ContentChecks,
        desk_buddy,
        optins::{self, OptIn, Seen},
        settings::StartPage,
        updates::{self, Status, Updates},
    },
};

/// The page's tabs.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Tab {
    #[default]
    General,
    /// Only with a buddy showing.
    Buddy,
    Friends,
    Updates,
    /// Check my PC and Disk space.
    Pc,
    Help,
    Credits,
}

/// Below this width the two columns of a tab go under one another: each has
/// to hold the row of themes, which doesn't wrap.
const TWO_COLUMNS: f32 = 840.0;

/// Two columns of cards side by side, or one after the other when narrow.
fn columns(
    ui: &mut egui::Ui,
    cx: &mut Cx,
    left: impl FnOnce(&mut egui::Ui, &mut Cx),
    right: impl FnOnce(&mut egui::Ui, &mut Cx),
) {
    if ui.available_width() < TWO_COLUMNS * kit::fit::flowing(ui) {
        left(ui, cx);
        ui.add_space(space::M);
        right(ui, cx);
        return;
    }
    ui.spacing_mut().item_spacing.x = space::M;
    ui.columns(2, |sides| {
        // Not `columns`' own layout: that one justifies every line of text.
        let down = egui::Layout::top_down(egui::Align::Min);
        sides[0].with_layout(down, |ui| left(ui, cx));
        sides[1].with_layout(down, |ui| right(ui, cx));
    });
}

/// One line of explanation; the rest of it is its tip.
fn blurb(ui: &mut egui::Ui, short: impl Into<String>, more: impl Into<String>) {
    let more = more.into();
    let response = ui.label(RichText::new(short.into()).color(kit::pal::text_body()));
    if !more.is_empty() {
        response.on_hover_text(more);
    }
}

/// "Send to Thomas": the player's note, and the send in progress or its result.
#[derive(Default)]
pub struct ReportForm {
    note: String,
    sending: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    /// How the last send went (text, is a problem).
    result: Option<(String, bool)>,
}

/// Send the diagnostics with a note to the owner, so friends don't have to
/// copy and paste (or photograph) anything.
pub fn report_card(
    ui: &mut egui::Ui,
    form: &mut ReportForm,
    updates: &Updates,
    content: &ContentChecks,
) {
    if let Some(rx) = &form.sending {
        if let Ok(result) = rx.try_recv() {
            form.sending = None;
            form.result = Some(match result {
                Ok(()) => ("Sent. Thanks!".to_owned(), false),
                Err(why) => (why, true),
            });
            if form.result.as_ref().is_some_and(|r| !r.1) {
                form.note.clear();
            }
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
    }
    let owner = content.owner().unwrap_or("the person who runs the server");
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("Something wrong?")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        blurb(
            ui,
            format!("Send {owner} a note, with details of this PC."),
            "Banada adds its diagnostics (versions, folders, recent errors; paths to your own files are left out) \
             and what Check my PC finds (Windows and its updates, hardware, temperatures, crashes, antivirus, Java).",
        );
        ui.add_space(space::S);
        let sending = form.sending.is_some();
        ui.add_enabled(
            !sending,
            egui::TextEdit::multiline(&mut form.note)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .char_limit(500)
                .hint_text(RichText::new("What happened? (optional)").color(kit::pal::muted())),
        );
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            let label = match content.owner() {
                Some(name) => format!("Send to {name}"),
                None => "Send report".to_owned(),
            };
            if kit::secondary_button(ui, &label, !sending) {
                form.result = None;
                form.sending = Some(crate::services::report::send_report(
                    diagnostics_text(updates, content),
                    form.note.clone(),
                ));
            }
            if sending {
                ui.spinner();
            } else if let Some((text, problem)) = &form.result {
                ui.label(RichText::new(text).color(if *problem {
                    kit::pal::error()
                } else {
                    kit::pal::mint()
                }));
            }
        });
    });
}

/// What the chosen theme looks like.
fn describe(theme: Theme) -> &'static str {
    match theme {
        Theme::Igloo => "Cyan lines on night blue.",
        Theme::Dark => "Violet lines on black.",
        Theme::Hearth => "Lamp light on warm dark brown.",
        Theme::Aurora => "Orchid lines on a spruce-green night.",
        Theme::Daylight => "Ink on snow, for a bright room.",
    }
}

/// Banada's colours, and how big everything is.
fn look_card(ui: &mut egui::Ui, cx: &mut Cx) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("Look")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        let theme = cx.settings.get().theme;
        let chosen = Theme::ALL.iter().position(|t| *t == theme).unwrap_or(0);
        ui.horizontal_wrapped(|ui| {
            if let Some(side) = kit::segmented(
                ui,
                Theme::ALL.map(Theme::label),
                chosen,
                [kit::accent(); 5],
                true,
            ) {
                cx.settings.update(|s| s.theme = Theme::ALL[side]);
                kit::switch_theme(ui.ctx(), Theme::ALL[side]);
            }
            ui.label(RichText::new(describe(theme)).color(kit::pal::muted()));
        });
        ui.add_space(space::S);
        let graphics = cx.settings.get().graphics;
        let chosen = Graphics::ALL
            .iter()
            .position(|g| *g == graphics)
            .unwrap_or(1);
        ui.horizontal_wrapped(|ui| {
            if let Some(side) = kit::segmented(
                ui,
                Graphics::ALL.map(Graphics::label),
                chosen,
                [kit::accent(); 3],
                true,
            ) {
                cx.settings.update(|s| s.graphics = Graphics::ALL[side]);
            }
            ui.label(
                RichText::new(format!("Graphics. {}", graphics.about())).color(kit::pal::muted()),
            );
        });
        let mut rests = cx.settings.get().rest_when_away;
        if ui
            .checkbox(&mut rests, "Pause animations when I click away")
            .changed()
        {
            cx.settings.update(|s| s.rest_when_away = rests);
        }
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            if let Some(zoom) = kit::zoom::picker(ui, cx.settings.get().zoom) {
                cx.settings.update(|s| s.zoom = zoom);
            }
            ui.label(
                RichText::new("Size. Also Ctrl and + or -, or Ctrl and the scroll wheel.")
                    .color(kit::pal::muted()),
            );
        });
    });
}

/// Opening, closing and keeping quiet.
fn habits_card(ui: &mut egui::Ui, cx: &mut Cx) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("Opening and closing")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        // The Line Igloo two-sided switch, not egui's round radio buttons.
        let chosen = match cx.settings.get().start_page {
            StartPage::Home => 0,
            StartPage::LastUsed => 1,
        };
        if let Some(side) = kit::segmented(
            ui,
            ["Show Home", "The page I had open"],
            chosen,
            [kit::accent(), kit::accent()],
            true,
        ) {
            let start = if side == 0 {
                StartPage::Home
            } else {
                StartPage::LastUsed
            };
            cx.settings.update(|s| s.start_page = start);
        }
        ui.add_space(space::S);
        let mut tray = !cx.settings.get().quit_on_close;
        let keep = ui
            .checkbox(&mut tray, "Keep Banada running by the clock when I close it")
            .on_hover_text("From there it can tell you when a pack has a new version. Right-click its icon to quit.");
        if keep.changed() {
            cx.settings.update(|s| s.quit_on_close = !tray);
        }
        if cfg!(windows) {
            let mut start = crate::services::background::starts_with_windows();
            if ui
                .checkbox(
                    &mut start,
                    "Start Banada by the clock when I sign in to Windows",
                )
                .changed()
            {
                if let Err(why) = crate::services::background::set_start_with_windows(start) {
                    cx.notes.push(
                        crate::services::notify::Level::Error,
                        "Couldn't change the start-up setting",
                        why,
                    );
                }
            }
        }
        let mut dnd = cx.settings.get().do_not_disturb;
        let quiet = ui.checkbox(&mut dnd, "Do Not Disturb").on_hover_text(
            "Stops Banada's Windows pop-ups, and your buddy's chatter and waving when a friend comes in. New versions \
             still show on Home and in Activity.",
        );
        if quiet.changed() {
            cx.settings.update(|s| s.do_not_disturb = dnd);
        }
        // Only friends who are signed in have a table to sit at.
        if sign_in::offered(cx.settings.get()) && super::buddy::has_buddy(cx.settings.get()) {
            let mut table = !cx.settings.get().skip_table_news;
            let news = ui
                .checkbox(&mut table, "Tell me when a friend opens a table")
                .on_hover_text("Any game. A Windows pop-up, at most every half hour for each friend. Do Not Disturb stops it too.");
            if news.changed() {
                cx.settings.update(|s| s.skip_table_news = !table);
            }
        }
        let mut player = cx.settings.get().show_player;
        let shown = ui.checkbox(&mut player, "Show the music player").on_hover_text(
            "While Spotify or another player is playing or paused on this PC, a small player shows at the bottom of Banada, and \
             Banada's preview on the taskbar gets Previous, Play or Pause and Next. \
             It needs no sign-in, and what you listen to stays on your PC.",
        );
        if shown.changed() {
            cx.settings.update(|s| s.show_player = player);
        }
        useful_switch(ui, cx);
        if super::buddy::has_buddy(cx.settings.get()) {
            ui.add_space(space::M);
            let on = cx.settings.get().buddy.tour.is_some();
            let hint = "Mr. Walrus's two-minute tour of Banada.";
            if ui
                .add_enabled_ui(!on, |ui| kit::small_button(ui, "Show me around", true))
                .inner
            {
                cx.settings
                    .update(|s| s.buddy.tour = Some(Default::default()));
            }
            ui.label(RichText::new(hint).color(kit::pal::muted()));
        }
    });
}

/// Put the buddy away for the simple Banada, or bring it back. It is kept
/// as it is either way.
fn useful_switch(ui: &mut egui::Ui, cx: &mut Cx) {
    let settings = cx.settings.get();
    let name = settings.buddy.name.clone();
    if super::buddy::has_buddy(settings) {
        ui.add_space(space::M);
        if kit::small_button(ui, "Just the useful stuff", true) {
            cx.settings
                .update(|s| (s.just_useful, s.offer_declined) = (true, true));
        }
        ui.label(
            RichText::new(format!(
                "The simple Banada, without {name} and the games. Nothing is lost."
            ))
            .color(kit::pal::muted()),
        );
    } else if settings.just_useful && !name.is_empty() {
        ui.add_space(space::M);
        if kit::small_button(ui, &super::simple::words::bring_back(&name), true) {
            super::simple::bring_back(cx.settings);
        }
    }
}

/// What Banada tells its own site, and the switch to stop it.
fn usage_card(ui: &mut egui::Ui, cx: &mut Cx) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("Who uses Banada")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        let accounts = if sign_in::offered(cx.settings.get()) {
            "If you sign in with Discord, the site keeps your Discord name, picture and number, which of your PCs are \
             yours, and your buddy, and your Minecraft name if you save one. "
        } else {
            ""
        };
        let all = ui.make_persistent_id("usage-all");
        let mut open: bool = ui.data(|d| d.get_temp(all).unwrap_or(false));
        ui.label(
            RichText::new("Banada tells its own site a random code for this PC and its version. Friends on the same server see your buddy and first name.")
                .color(kit::pal::text_body()),
        );
        if kit::link(
            ui,
            if open {
                "Show less"
            } else {
                "Everything that's sent"
            },
            kit::accent(),
            true,
        ) {
            open = !open;
            ui.data_mut(|d| d.insert_temp(all, open));
        }
        if open {
            ui.label(
            RichText::new(format!(
                "Banada sends a random code with each request to its own site, along with its version. The \
                 code is made on this PC and says nothing about you. The person who runs the server uses it \
                 to let this PC get packs, so if they ask, send them the code below. Like any website, the \
                 site also notes the internet address each request comes from. If an install fails, Banada adds \
                 what Check my PC finds, so they can help. Banada also sends them its activity log (what it did, what was slow \
                 or broke), without paths, file names you send, messages or passwords. {accounts}Friends on the same server see your buddy, your first \
                 name, whether Banada is running, and whether you are installing or updating a pack, playing it or \
                 getting help. Turn off the switch below to stay out of that, or use Appear Offline under What friends can see.",
            ))
            .color(kit::pal::text_body()),
        );
        }
        ui.add_space(space::S);
        // Never the install id itself: that one stays on this PC.
        let code = banada_core::identity::public_code(&cx.settings.get().install_id);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("This PC's code: {code}"))
                    .font(kit::fonts::mono(13.0))
                    .color(kit::pal::text()),
            );
            if kit::small_button(ui, "Copy", true) {
                ui.ctx().copy_text(code.clone());
            }
        });
        ui.add_space(space::S);
        let mut send = !cx.settings.get().skip_usage_id;
        if ui.checkbox(&mut send, "Let the site log what I download and whether installs worked, and send Banada's activity log").changed() {
            cx.settings.update(|s| s.skip_usage_id = !send);
            crate::services::apply_usage_setting(cx.settings);
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    cx: &mut Cx,
    winutil: Option<Page>,
    tab: &mut Tab,
    updates: &mut Updates,
    content: &mut ContentChecks,
    report: &mut ReportForm,
    account: &mut Account,
    desk_away: Option<desk_buddy::Reason>,
) -> Option<Nav> {
    let mut nav = None;
    egui::CentralPanel::default()
        .frame(page_frame())
        .show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                kit::page_header(ui, "Settings", None, |_| ());

                let buddy = super::buddy::has_buddy(cx.settings.get());
                if *tab == Tab::Buddy && !buddy {
                    *tab = Tab::General;
                }
                let picked = if buddy {
                    pick(
                        ui,
                        *tab,
                        [
                            Tab::General,
                            Tab::Buddy,
                            Tab::Friends,
                            Tab::Updates,
                            Tab::Pc,
                            Tab::Help,
                            Tab::Credits,
                        ],
                    )
                } else {
                    pick(
                        ui,
                        *tab,
                        [
                            Tab::General,
                            Tab::Friends,
                            Tab::Updates,
                            Tab::Pc,
                            Tab::Help,
                            Tab::Credits,
                        ],
                    )
                };
                if let Some(picked) = picked {
                    *tab = picked;
                    ui.ctx().request_repaint();
                }
                ui.add_space(space::L);

                match *tab {
                    Tab::General => columns(ui, cx, look_card, habits_card),
                    Tab::Buddy => {
                        columns(ui, cx, |ui, cx| buddy_card(ui, cx, desk_away), visits_card)
                    }
                    Tab::Friends => columns(ui, cx, sharing_card, |ui, cx| {
                        if sign_in::offered(cx.settings.get()) {
                            sign_in::settings_card(ui, account, cx.settings);
                            ui.add_space(space::M);
                        }
                        discord_card(ui, cx);
                    }),
                    Tab::Updates => columns(
                        ui,
                        cx,
                        |ui, cx| updates_card(ui, cx, updates),
                        |ui, cx| content_card(ui, cx, content),
                    ),
                    // Room below for more of the PC tools.
                    Tab::Pc => {
                        let mut tools = None;
                        columns(
                            ui,
                            cx,
                            |ui, cx| nav = pc_card(ui, cx),
                            |ui, _| tools = tools_card(ui, winutil),
                        );
                        nav = nav.take().or(tools);
                    }
                    Tab::Credits => super::credits::show(ui),
                    Tab::Help => columns(
                        ui,
                        cx,
                        |ui, cx| {
                            report_card(ui, report, updates, content);
                            ui.add_space(space::M);
                            usage_card(ui, cx);
                        },
                        |ui, _| about_card(ui, updates, content),
                    ),
                }
            });
        });
    nav
}

/// Check my PC and Disk space, for whoever wants a look now. Banada checks by
/// itself (`services::pc_watch`).
fn pc_card(ui: &mut egui::Ui, cx: &mut Cx) -> Option<Nav> {
    let mut nav = None;
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("Checks")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        blurb(
            ui,
            "Banada checks it quietly once a day and only tells you on Home if something needs you.",
            "It waits while a game or a full-screen program is up. It only looks: nothing is changed or deleted.",
        );
        if !cx.settings.get().pc_watch.day.is_empty() {
            ui.label(
                RichText::new(format!("Last checked {}.", cx.settings.get().pc_watch.day))
                    .color(kit::pal::muted()),
            );
        }
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            if kit::secondary_button(ui, "Check my PC", true) {
                nav = Some(Nav::Go(Page::CheckPc));
            }
            // Disk space clears folders of this PC: not for a pretend friend.
            if !crate::services::pretend::on() && kit::secondary_button(ui, "Disk space", true) {
                nav = Some(Nav::Go(Page::Space));
            }
        });
    });
    nav
}

/// What else Banada has for this PC, for the few who want it. `winutil`: its
/// page, where there is one.
fn tools_card(ui: &mut egui::Ui, winutil: Option<Page>) -> Option<Nav> {
    let mut nav = None;
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("Tools")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        blurb(
            ui,
            "How long you have played each game, and WinUtil for installing programs and tuning Windows.",
            "The hours are counted and kept on this PC.",
        );
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            if kit::secondary_button(ui, "Game hours", true) {
                nav = Some(Nav::Go(Page::Hours));
            }
            if let Some(page) = winutil {
                if kit::secondary_button(ui, "WinUtil", true) {
                    nav = Some(Nav::Go(page));
                }
            }
        });
    });
    nav
}

/// The tab switch. The one just clicked, if any.
fn pick<const N: usize>(ui: &mut egui::Ui, tab: Tab, tabs: [Tab; N]) -> Option<Tab> {
    let chosen = tabs.iter().position(|t| *t == tab).unwrap_or(0);
    let labels = tabs.map(|t| match t {
        Tab::General => "General",
        Tab::Buddy => "Buddy",
        Tab::Friends => "Friends",
        Tab::Updates => "Updates",
        Tab::Pc => "This PC",
        Tab::Help => "Help",
        Tab::Credits => "Credits",
    });
    kit::segmented(ui, labels, chosen, [kit::accent(); N], true).map(|i| tabs[i])
}

fn about_card(ui: &mut egui::Ui, updates: &Updates, content: &ContentChecks) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("About")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Version").color(kit::pal::muted()));
            ui.label(
                RichText::new(env!("CARGO_PKG_VERSION"))
                    .font(kit::mono(13.0))
                    .color(kit::pal::text()),
            );
        });
        let dirs = crate::services::dirs::get();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Copy").color(kit::pal::muted()));
            let kind = if crate::services::dirs::is_portable() {
                "Portable"
            } else if crate::services::dirs::is_loose() {
                "Not installed"
            } else {
                "Installed"
            };
            ui.label(RichText::new(kind).color(kit::pal::text()));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Your files and settings").color(kit::pal::muted()));
            let folder = dirs.map_or_else(
                || "not available".to_owned(),
                |d| d.data().display().to_string(),
            );
            ui.label(
                RichText::new(folder)
                    .font(kit::mono(13.0))
                    .color(kit::pal::text()),
            );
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
                let to = content.owner().unwrap_or("the person who runs the server");
                ui.label(
                    RichText::new(format!("Copied. Paste it to {to}.")).color(kit::pal::mint()),
                );
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(500));
            }
        });
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(
                    "Request help uses RustDesk, a separate free program (AGPL-3.0 licence).",
                )
                .color(kit::pal::muted()),
            );
            ui.hyperlink_to("Its source code", banada_core::remote_help::SOURCE_URL);
        });
        ui.label(
            RichText::new("Copied diagnostics leave out paths to your own files.")
                .color(kit::pal::muted()),
        );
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
        ui.label(
            RichText::new("New mods and files")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        blurb(
            ui,
            "Nothing updates until you press the button.",
            "Banada looks for new versions of the packs you installed or downloaded.",
        );
        ui.label(RichText::new(content.line()).color(kit::pal::muted()));
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            if kit::secondary_button(ui, "Check now", !content.checking()) {
                let ctx = cx.egui.clone();
                content.check_now(move || ctx.request_repaint());
            }
            let mut auto = !cx.settings.get().skip_content_checks;
            if ui
                .checkbox(&mut auto, "Check every 15 minutes while Banada is open")
                .changed()
            {
                cx.settings.update(|s| s.skip_content_checks = !auto);
            }
        });
    });
}

/// Every switch that decides what others see of the player, in one place.
fn sharing_card(ui: &mut egui::Ui, cx: &mut Cx) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("What friends can see")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        blurb(
            ui,
            "Friends see your buddy and what Banada is busy with.",
            "While Banada runs, also in the tray, friends see your buddy lit up on their Home, with a line under it while you \
             install or update a pack, play it or get help.",
        );
        let settings = cx.settings.get();
        if !super::buddy::has_buddy(settings) {
            ui.label(
                RichText::new(
                    "You have no buddy showing yet, so friends see nothing of you for now.",
                )
                .color(kit::pal::muted()),
            );
        } else if settings.skip_usage_id {
            ui.label(
                RichText::new("The switch under Help, Who uses Banada, is off, so friends see nothing of you in Banada.").color(kit::pal::muted()),
            );
        }
        ui.add_space(space::S);
        let mut offline = cx.settings.get().appear_offline;
        let box_ = ui
            .checkbox(&mut offline, "Appear Offline")
            .on_hover_text("Friends still see your buddy, but you look offline.");
        if box_.changed() {
            cx.settings.update(|s| s.appear_offline = offline);
        }
        for o in optins::offered().filter(|o| o.seen == Seen::InBanada) {
            optin_switch(ui, cx, o);
        }
        let mut heard = !cx.settings.get().skip_games_talk;
        let games = ui.checkbox(&mut heard, "Friends hear about my games").on_hover_text(
            "Thaw & Order: Mr. Walrus jokes about who beat who, and friends see it. Off, none mention you.",
        );
        if games.changed() {
            cx.settings.update(|s| s.skip_games_talk = !heard);
        }
    });
}

/// Buddies calling on each other.
fn visits_card(ui: &mut egui::Ui, cx: &mut Cx) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("Visits")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        blurb(
            ui,
            "Friends' buddies drop by, and yours may wander over.",
            "Friends can send their buddy over to yours, and now and then one wanders over by itself. It leaves a few shells, \
             a sardine or just footprints. Your buddy never leaves home. Off, nobody visits and yours never wanders.",
        );
        ui.add_space(space::S);
        let mut visits = !cx.settings.get().skip_visits;
        if ui.checkbox(&mut visits, "Let buddies visit").changed() {
            cx.settings.update(|s| s.skip_visits = !visits);
        }
    });
}

/// What the player's Discord profile says.
fn discord_card(ui: &mut egui::Ui, cx: &mut Cx) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("On your Discord profile")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        let mut show = !cx.settings.get().hide_from_discord;
        let box_ = ui.checkbox(&mut show, "Show Banada on my Discord profile").on_hover_text(
            "While Discord is open on this PC, your profile can show that you're in Banada, or which of its Minecraft packs \
             you're playing and for how long.",
        );
        if box_.changed() {
            cx.settings.update(|s| s.hide_from_discord = !show);
        }
        for o in optins::offered().filter(|o| o.seen == Seen::OnDiscord) {
            optin_switch(ui, cx, o);
        }
    });
}

/// One opt-in's switch, with what it shows; greyed out while it would do nothing.
fn optin_switch(ui: &mut egui::Ui, cx: &mut Cx, o: &OptIn) {
    ui.add_space(space::S);
    let blocked = (o.blocked)(cx.settings.get());
    let mut on = (o.get)(cx.settings.get());
    // What others will see is its tip.
    let box_ = ui
        .add_enabled(blocked.is_none(), egui::Checkbox::new(&mut on, o.title))
        .on_hover_text(o.words)
        .on_disabled_hover_text(o.words);
    if box_.changed() {
        cx.settings.update(|s| (o.set)(s, on));
    }
    if let Some(why) = blocked {
        ui.label(RichText::new(why).color(kit::pal::amber()));
    }
}

/// The buddy's own switches: dancing, what it blurts, and the desktop.
fn buddy_card(ui: &mut egui::Ui, cx: &mut Cx, desk_away: Option<desk_buddy::Reason>) {
    kit::card(ui, |ui| {
        let name = cx.settings.get().buddy.name.clone();
        ui.label(
            RichText::new("Your buddy")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        let mut dance = !cx.settings.get().skip_buddy_dance;
        let box_ = ui.checkbox(&mut dance, "Buddy dances to my music").on_hover_text(format!(
            "When music or a video plays on this PC, {name} dances along and may say something about the song. What your \
             buddy hears never leaves your PC."
        ));
        if box_.changed() {
            cx.settings.update(|s| s.skip_buddy_dance = !dance);
        }
        let mut unhinged = !cx.settings.get().skip_unhinged;
        if ui
            .checkbox(
                &mut unhinged,
                format!("Unhinged: {name} sometimes says rude, crude, out-of-line stuff"),
            )
            .changed()
        {
            cx.settings.update(|s| s.skip_unhinged = !unhinged);
        }
        ui.add_space(space::M);
        let mut desk = cx.settings.get().desk_buddy;
        let box_ = ui.checkbox(&mut desk, format!("Let {name} out on my desktop")).on_hover_text(format!(
            "{name} strolls along the bottom of your main screen, while Banada is open or in the tray. It leaves for games, \
             anything fullscreen and battery. Click it to make it hop, double-click to open Banada, right-click to send it home."
        ));
        if box_.changed() {
            cx.settings.update(|s| s.desk_buddy = desk);
        }
        if desk {
            let staying = if cx.settings.get().may_disturb() {
                desk_away.map(|r| r.words())
            } else {
                Some("Do Not Disturb is on")
            };
            if let Some(why) = staying {
                ui.label(
                    RichText::new(format!("Staying in for now: {why}.")).color(kit::pal::muted()),
                );
            }
        }
    });
}

fn updates_card(ui: &mut egui::Ui, cx: &mut Cx, updates: &mut Updates) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("Banada updates")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            ui.label(RichText::new("You have").color(kit::pal::muted()));
            ui.label(
                RichText::new(updates::CURRENT)
                    .font(kit::mono(13.0))
                    .color(kit::pal::text()),
            );
        });
        let portable = crate::services::dirs::is_portable();
        match updates.status().clone() {
            Status::NotChecked => {
                ui.label(RichText::new("Not checked yet.").color(kit::pal::muted()));
            }
            Status::Checking => {
                ui.label(RichText::new("Checking for updates...").color(kit::pal::muted()));
            }
            Status::UpToDate { checked_at } => {
                ui.label(
                    RichText::new(format!("You're up to date (checked at {checked_at})."))
                        .color(kit::pal::muted()),
                );
            }
            Status::Failed(message) => {
                ui.label(RichText::new(message).color(kit::pal::error()));
            }
            Status::Available(release) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("New version").color(kit::pal::muted()));
                    ui.label(
                        RichText::new(&release.version)
                            .font(kit::mono(13.0))
                            .color(kit::accent()),
                    );
                });
                if !release.notes.is_empty() {
                    ui.add_space(space::XS);
                    egui::Frame::new()
                        .fill(kit::look().field)
                        .corner_radius(kit::radius::BUTTON)
                        .inner_margin(Margin::same(space::S as i8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(&release.notes).color(kit::pal::text()));
                        });
                }
                ui.add_space(space::S);
                if let Some(v) = updates.ready_version() {
                    ui.label(
                        RichText::new(format!(
                            "Banada {v} is ready and will restart to update when the current task finishes."
                        ))
                        .color(kit::pal::muted()),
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
                            .color(kit::pal::muted()),
                        );
                    }
                    if portable {
                        ui.label(
                            RichText::new(
                                "This is a portable copy, so it can't update itself. The new version \
                                 is saved to your Downloads folder; unzip it over this one.",
                            )
                            .color(kit::pal::muted()),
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
            if ui
                .checkbox(&mut auto, "Check for updates automatically")
                .changed()
            {
                cx.settings.update(|s| s.skip_update_checks = !auto);
            }
        });
    });
}
