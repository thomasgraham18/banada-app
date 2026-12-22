//! Today: how things stand, what needs doing, releasing and the message to
//! friends. The page Admin opens on.

use banada_ui::{self as kit, Side};
use eframe::egui::{self, Color32, RichText};

use crate::{
    app::{chrome, tunnel_text, App, Screen},
    health_page, layout,
    mods_page::message_line,
    server_page, usage_page,
};

#[derive(Clone, Copy)]
enum Card {
    Publish,
    Release,
    OnlyMe,
    Message,
    Versions,
}

/// Something to see to: how bad, what, and the page where it is dealt with.
struct Need {
    color: Color32,
    words: String,
    go: Screen,
}

fn needs(app: &mut App) -> Vec<Need> {
    let mut needs = Vec::new();
    let mut add = |color, words: String, go| needs.push(Need { color, words, go });
    let serving = app.server.is_some() || app.server_elsewhere;
    if !serving || app.tunnel == Some(crate::worker::Tunnel::Down) {
        add(kit::pal::error(), "Friends can't reach your site.".to_owned(), Screen::Settings);
    }
    if app.mcserver.crashed() {
        let why = app.mcserver.panel.crash_words().map(|w| format!(": {w}")).unwrap_or_default();
        add(kit::pal::error(), format!("The Minecraft server crashed{why}"), Screen::McServer);
    }
    let help = app.help.len();
    if help > 0 {
        add(kit::pal::error(), format!("{} waiting for help.", banada_ui::plural(help, "friend")), Screen::Inbox);
    }
    let open = app.inbox.open_items();
    if open > 0 {
        add(kit::pal::amber(), format!("{} in the Inbox.", banada_ui::plural(open, "open item")), Screen::Inbox);
    }
    if app.inbox.files.unseen() {
        add(kit::pal::amber(), "A friend sent you new files.".to_owned(), Screen::Inbox);
    }
    let waiting = usage_page::waiting_pcs(app);
    if waiting > 0 {
        add(kit::pal::amber(), format!("{} waiting to be approved.", banada_ui::plural(waiting, "PC")), Screen::Usage);
    }
    if let Err(e) = &app.access {
        add(kit::pal::error(), format!("Can't tell who may get packs: {e}"), Screen::Usage);
    }
    for words in health_page::server_trouble(app) {
        add(kit::pal::amber(), words, Screen::Settings);
    }
    if let Some(words) = health_page::key_trouble(app) {
        add(kit::pal::amber(), words.to_owned(), Screen::Settings);
    }
    needs
}

fn status_tiles(app: &mut App) -> [(layout::Tile, Screen); 4] {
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
    [(site, Screen::Settings), (server, Screen::McServer), (friends, Screen::Usage), (inbox, Screen::Inbox)]
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Today);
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
        let needs = needs(app);
        if needs.is_empty() {
            ui.horizontal(|ui| {
                kit::dot(ui, kit::pal::mint(), 8.0);
                ui.label(RichText::new("Nothing needs you.").color(kit::pal::mint()));
            });
        } else {
            layout::card_lined(ui, kit::pal::amber().gamma_multiply(0.6), "Needs you", |_| (), |ui| {
                for need in &needs {
                    if layout::rail_row(ui, need.color, &need.words, "", Some(("Open", kit::pal::muted())), false).clicked() {
                        go = Some(need.go);
                    }
                }
            });
        }
        ui.add_space(kit::BOARD_GAP);
        let cards = [
            (Card::Publish, Side::Left),
            (Card::Release, Side::Left),
            (Card::OnlyMe, Side::Left),
            (Card::Message, Side::Right),
            (Card::Versions, Side::Right),
        ];
        kit::board(ui, 0.58, &cards, |ui, card| match card {
            Card::Publish => server_page::publish_card(app, ui),
            Card::Release => crate::release_card::draw(app, ui),
            Card::OnlyMe => crate::owner_card::draw(app, ui),
            Card::Message => server_page::message_card(app, ui),
            Card::Versions => open_profile = health_page::versions_card(app, ui).or(open_profile.take()),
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
        app.go(Screen::Usage);
        app.usage_focus = Some(id);
    } else if let Some(screen) = go {
        app.go(screen);
    }
}
