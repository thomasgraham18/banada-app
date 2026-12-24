//! Today: how things stand, what needs doing, releasing and the message to
//! friends. The page Admin opens on.

use banada_ui::{self as kit, neon};
use banada_admin::desk::{State, What};
use eframe::egui::{self, Color32, RichText};

use crate::{
    app::{tunnel_text, App, Screen},
    pages::{friends::FriendsTab, setup::SetupTab, Tab},
    health_page, layout,
    mods_page::message_line,
    server_page,
    theme::mono,
    usage_page,
};

/// Something to see to: how bad, what, and the page where it is dealt with.
struct Need {
    color: Color32,
    words: String,
    go: Target,
}

/// A page and its tab.
type Target = (Screen, Tab);

const SITE: Target = (Screen::Setup, Tab::Setup(SetupTab::Site));
const KEYS: Target = (Screen::Setup, Tab::Setup(SetupTab::Keys));
const SERVER: Target = (Screen::McServer, Tab::None);
const INBOX: Target = (Screen::Friends, Tab::Friends(FriendsTab::Inbox));
const PEOPLE: Target = (Screen::Friends, Tab::Friends(FriendsTab::Everyone));

fn needs(app: &mut App) -> Vec<Need> {
    let mut needs = Vec::new();
    let mut add = |color, words: String, go| needs.push(Need { color, words, go });
    let serving = app.server.is_some() || app.server_elsewhere;
    if !serving || app.tunnel == Some(crate::worker::Tunnel::Down) {
        add(kit::pal::error(), "Friends can't reach your site.".to_owned(), SITE);
    }
    if app.mcserver.crashed() {
        let why = app.mcserver.panel.crash_words().map(|w| format!(": {w}")).unwrap_or_default();
        add(kit::pal::error(), format!("The Minecraft server crashed{why}"), SERVER);
    }
    let help = app.help.len();
    if help > 0 {
        add(kit::pal::error(), format!("{} waiting for help.", banada_ui::plural(help, "friend")), INBOX);
    }
    let open = app.inbox.open_items();
    if open > 0 {
        add(kit::pal::amber(), format!("{} in the Inbox.", banada_ui::plural(open, "open item")), INBOX);
    }
    if app.inbox.files.unseen() {
        add(kit::pal::amber(), "A friend sent you new files.".to_owned(), INBOX);
    }
    let waiting = usage_page::waiting_pcs(app);
    if waiting > 0 {
        add(kit::pal::amber(), format!("{} waiting to be approved.", banada_ui::plural(waiting, "PC")), PEOPLE);
    }
    if let Err(e) = &app.access {
        add(kit::pal::error(), format!("Can't tell who may get packs: {e}"), PEOPLE);
    }
    for words in health_page::server_trouble(app) {
        add(kit::pal::amber(), words, SITE);
    }
    if let Some(words) = health_page::key_trouble(app) {
        add(kit::pal::amber(), words.to_owned(), KEYS);
    }
    needs
}

fn status_tiles(app: &mut App) -> [(layout::Tile, Target); 4] {
    let serving = app.server.is_some() || app.server_elsewhere;
    let (tunnel_color, tunnel_words) = tunnel_text(app);
    let site = layout::Tile {
        caption: "Site",
        value: if serving && app.tunnel != Some(crate::worker::Tunnel::Down) { "On air" } else { "Off air" }.to_owned(),
        line: tunnel_words.to_owned(),
        color: if serving { tunnel_color } else { kit::pal::error() },
    };
    let panel = &app.mcserver.panel;
    let (state, color) = if app.mcserver.crashed() {
        ("Crashed", kit::pal::error())
    } else if panel.alive() {
        ("Running", kit::pal::mint())
    } else {
        ("Stopped", kit::pal::muted())
    };
    let players = panel.online();
    let server = layout::Tile {
        caption: "Minecraft server",
        value: state.to_owned(),
        line: if !panel.alive() {
            "Start it on Server".to_owned()
        } else if players.is_empty() {
            "Nobody on".to_owned()
        } else {
            players.join(", ")
        },
        color,
    };
    let (pcs, behind, latest) = health_page::versions_behind(app);
    let friends = layout::Tile {
        caption: "Friends",
        value: banada_ui::plural(pcs, "PC"),
        line: match latest {
            _ if behind > 0 => format!("{behind} on an older Banada"),
            Some(v) => format!("All on {v}"),
            None => "No release yet".to_owned(),
        },
        color: if behind > 0 { kit::pal::amber() } else { kit::pal::mint() },
    };
    let open = app.inbox.open_items() + app.help.len();
    let inbox = layout::Tile {
        caption: "Inbox",
        value: if open == 0 { "Clear".to_owned() } else { format!("{open} open") },
        line: if app.inbox.files.unseen() { "New files".to_owned() } else { "No new files".to_owned() },
        color: if app.inbox.needs_a_look() || app.help.len() > 0 { kit::pal::amber() } else { kit::pal::mint() },
    };
    [(site, SITE), (server, SERVER), (friends, PEOPLE), (inbox, INBOX)]
}

/// The three newest things waiting in the Inbox. True when one is clicked.
fn newest_in_inbox(app: &App, ui: &mut egui::Ui) -> bool {
    let now = banada_admin::usage::now_secs();
    let newest: Vec<_> = app.inbox.items.iter().filter(|i| i.state == State::Open).take(3).collect();
    let mut clicked = false;
    layout::card(ui, "Newest in your Inbox", |_| (), |ui| {
        if newest.is_empty() {
            neon::note(ui, "Nothing waiting.");
        }
        for item in &newest {
            let (dot, what) = match &item.what {
                What::Report { .. } => (kit::pal::amber(), "sent a report"),
                What::Failed { .. } => (kit::pal::error(), "had an install fail"),
            };
            let ago = banada_admin::usage::format_ago(item.t, now);
            clicked |= layout::rail_row(ui, dot, &format!("{} {what}", item.who), "", Some((&ago, kit::pal::muted())), false).clicked();
            neon::rule(ui);
        }
    });
    clicked
}

/// Who is playing and what the console last said. True to go to Server.
fn on_the_server(app: &App, ui: &mut egui::Ui) -> bool {
    let panel = &app.mcserver.panel;
    let players = panel.online();
    let lines = panel.tail(5);
    layout::card(ui, "On the server now", |ui| kit::link(ui, "Open", kit::pal::cyan(), true), |ui| {
        if !panel.alive() {
            neon::note(ui, "The server is stopped.");
            return;
        }
        if players.is_empty() {
            neon::note(ui, "Nobody is on.");
        } else {
            ui.horizontal_wrapped(|ui| {
                for name in &players {
                    kit::dot(ui, kit::pal::mint(), 8.0);
                    ui.label(RichText::new(name).color(kit::pal::text()));
                }
            });
        }
        for line in &lines {
            ui.add(egui::Label::new(RichText::new(line).font(mono(12.0)).color(kit::pal::text_body())).truncate());
        }
    })
    .0
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    if app.usage.is_none() {
        usage_page::load(app);
    }
    if app.site.is_none() {
        app.site = Some(server_page::SiteUi::load(app));
    }
    let mut go = None;
    let mut open_profile = None;
    let (mut refresh, mut invite) = (false, false);
    layout::page(ui, "today", |ui| {
        (refresh, invite) = layout::header(ui, "Today", "How things stand, and what needs you.", |ui| {
            let invite = kit::secondary_button(ui, "Copy invite", true);
            (kit::secondary_button(ui, "Refresh", true), invite)
        });
        message_line(ui, app);
        let (tiles, pages): (Vec<_>, Vec<_>) = status_tiles(app).into_iter().unzip();
        if let Some(i) = layout::tiles(ui, &tiles) {
            go = Some(pages[i]);
        }
        ui.add_space(neon::section_gap() - 12.0);
        let needs = needs(app);
        let parts = [neon::column(1.0, 0), neon::column(1.0, 0), neon::column(1.0, 1), neon::column(1.0, 1)];
        neon::columns(ui, &parts, |ui, column| match column {
            0 => {
                layout::stacked(ui, |ui| {
                    if needs.is_empty() {
                        ui.horizontal(|ui| {
                            kit::dot(ui, kit::pal::mint(), 8.0);
                            ui.label(RichText::new("Nothing needs you.").color(kit::pal::mint()));
                        });
                        return;
                    }
                    layout::card(ui, "Needs you", |_| (), |ui| {
                        for need in &needs {
                            if layout::rail_row(ui, need.color, &need.words, "", Some(("Open", kit::pal::muted())), false).clicked() {
                                go = Some(need.go);
                            }
                            neon::rule(ui);
                        }
                    });
                });
                layout::stacked(ui, |ui| server_page::publish_card(app, ui));
                layout::stacked(ui, |ui| crate::release_card::draw(app, ui));
            }
            1 => layout::stacked(ui, |ui| crate::owner_card::draw(app, ui)),
            2 => layout::stacked(ui, |ui| server_page::message_card(app, ui)),
            _ => layout::stacked(ui, |ui| open_profile = health_page::versions_card(app, ui).or(open_profile.take())),
        });
        neon::columns(ui, &[neon::column(1.0, 0), neon::column(1.0, 1)], |ui, column| {
            if column == 0 {
                if newest_in_inbox(app, ui) {
                    go = Some(INBOX);
                }
            } else if on_the_server(app, ui) {
                go = Some(SERVER);
            }
        });
    });
    if invite {
        server_page::copy_invite(app, ui.ctx());
    }
    if refresh {
        app.health = None;
        app.usage = None;
        app.site = None;
    }
    if let Some(id) = open_profile {
        app.go_to(PEOPLE.0, PEOPLE.1);
        app.usage_focus = Some(id);
    } else if let Some((screen, tab)) = go {
        app.go_to(screen, tab);
    }
}
