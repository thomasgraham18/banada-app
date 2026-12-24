//! Setup > Your site: what friends get their files from.

use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Cta, Page, Row, Track::*, Tracks, AM, CY, ER, MI, MUT},
    sticker::Sticker,
};
use eframe::egui;

use super::{ask, open_folder, Pop};
use crate::{app::App, health_page, server_page, worker::Tunnel};

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) {
    super::bar(app, ui, p, true);
    let k = p.k;
    let facts = health_page::site_facts(app);
    let tracks = Tracks::new(&[Fr(1.0), Fix(470.0), Fr(1.0)]).wide(&[Fr(1.0), Fix(580.0), Fr(1.0)]);
    panes::grid(ui, p, "setup-site-cols", &tracks, &[Cell::scroll(), Cell::full(), Cell::span()], |ui, column| match column {
        0 => behind(app, ui, k, &facts),
        1 => light(app, ui, p, &facts),
        _ => lately(app, ui, k),
    });
}

/// The light is only checked now and then: ask again after a change.
fn look_again(app: &mut App) {
    app.job("looking again", |ctx| {
        ctx.recheck_tunnel();
        Ok(String::new())
    });
}

/// Is this PC (or the background server) sharing the files?
fn sharing(app: &App) -> bool {
    app.server.is_some() || app.server_elsewhere
}

fn behind(app: &mut App, ui: &mut egui::Ui, k: panes::K, facts: &health_page::Site) {
    let port = app.config.serve_port;
    let (color, sub) = if app.server.is_some() {
        (MI, format!("Port {port}, while Admin is open"))
    } else if app.server_elsewhere {
        (MI, format!("Port {port}, by the background server"))
    } else if let Some(why) = &app.server_error {
        (ER, why.clone())
    } else {
        (MUT, format!("Not sharing. It would use port {port}"))
    };
    let (way, way_words) = match app.tunnel {
        Some(Tunnel::Up) => (MI, "Your address answers, so friends see what you\u{2019}ve published"),
        Some(Tunnel::NotPublished) => (AM, "Reachable, but there is no pack list yet. Publish to create it"),
        Some(Tunnel::Down) => (ER, "Your address can\u{2019}t be reached"),
        None => (MUT, "Checking\u{2026}"),
    };
    let mine = env!("CARGO_PKG_VERSION");
    let (back, back_words) = match facts.server.as_deref() {
        None => (MUT, "Asking\u{2026}".to_owned()),
        Some(v) if v == mine => (MI, format!("{v}, same as this app")),
        Some(v) if v.starts_with(|c: char| c.is_ascii_digit()) => (AM, format!("It is {v}, this app is {mine}. The release script updates it")),
        Some(v) => (MUT, format!("{}{}", v[..1].to_uppercase(), &v[1..])),
    };
    panes::sec(ui, k, "Behind it", "", |ui| {
        let (mut stop, mut start, mut how) = (false, false, false);
        Row::new("Your PC shares the files").sub(&sub).dot(color).show_with(ui, k, |ui| {
            // Nothing to start or stop here when the background server does it.
            if app.server.is_some() {
                stop = panes::btn(ui, k, Btn::Quiet, "Stop\u{2026}").clicked();
            } else if !app.server_elsewhere {
                start = panes::btn(ui, k, Btn::Line(CY), "Start").clicked();
            }
        });
        Row::new("The way in from outside").sub(way_words).dot(way).show_with(ui, k, |ui| {
            if app.tunnel == Some(Tunnel::Down) {
                how = panes::btn(ui, k, Btn::Line(ER), "How to fix it").clicked();
            }
        });
        Row::new("The background server").sub(&back_words).dot(back).show(ui, k);
        Row::new("Your address").sub(&app.config.base_url).thin().show(ui, k);
        if stop {
            app.setup_ui.pop = Some(Pop::StopSite);
        }
        if start {
            app.toggle_server();
            look_again(app);
        }
        if how {
            app.toast.say("Check that this PC is sharing the files, and that Cloudflared is running under Services.", false);
        }
    });
    panes::sec(ui, k, "Every file", "", |ui| {
        let (color, words) = match &facts.check {
            None if app.ws.is_none() => (MUT, "Choose a workspace first".to_owned()),
            None if facts.checking => (CY, "Checking every file\u{2026}".to_owned()),
            None => (MUT, "Not checked yet".to_owned()),
            Some(Ok(problems)) if problems.is_empty() => (MI, "Every file is there and signed".to_owned()),
            Some(Ok(problems)) => (ER, banada_ui::plural(problems.len(), "problem")),
            Some(Err(why)) => (ER, format!("The check didn\u{2019}t run: {why}")),
        };
        Row::new(&words).dot(color).thin().show(ui, k);
        if let Some(Ok(problems)) = &facts.check {
            for problem in problems.iter().take(8) {
                panes::say(ui, k, 14.0, ER, problem);
                panes::gap(ui, k, 6.0);
            }
            if problems.len() > 8 {
                panes::fade(ui, k, &format!("And {} more.", problems.len() - 8));
            }
        }
    });
}

/// The big card: are the lights on for friends?
fn light(app: &mut App, ui: &mut egui::Ui, p: Page, facts: &health_page::Site) {
    let k = p.k;
    let problems = matches!(&facts.check, Some(Ok(found)) if !found.is_empty()) || matches!(&facts.check, Some(Err(_)));
    let dark = app.tunnel == Some(Tunnel::Down) || (!sharing(app) && app.tunnel != Some(Tunnel::Up));
    let (title, color, words) = match () {
        _ if dark => ("Lights out", ER, "Friends can\u{2019}t reach your site right now."),
        _ if app.tunnel.is_none() => ("Looking", CY, "Seeing whether friends can reach your site."),
        _ if app.tunnel == Some(Tunnel::NotPublished) => ("Nothing yet", AM, "Your site answers, but nothing is published."),
        _ if problems => ("Light\u{2019}s on", AM, "Friends can reach your site, but the file check found trouble."),
        _ => ("Light\u{2019}s on", MI, "Friends can reach your site."),
    };
    let host = app.config.base_url.split_once("://").map_or(app.config.base_url.as_str(), |(_, rest)| rest).trim_end_matches('/').to_owned();
    let can_check = app.ws.is_some() && !facts.checking;
    let (mut retry, mut check) = (false, false);
    Card::new(title, color).art(Art::Sticker(Sticker::Lighthouse)).show(ui, p, |ui| {
        panes::says(ui, k, words, &host);
        panes::gap(ui, k, 16.0);
        if dark {
            retry = panes::cta(ui, k, Cta::Full, "Try again", app.busy.is_none()).clicked();
            panes::gap(ui, k, 10.0);
        }
        check = panes::btn_tall(ui, k, if can_check { Btn::Line(CY) } else { Btn::Off }, "Check every file").clicked();
    });
    if retry {
        if !sharing(app) {
            app.toggle_server();
        }
        look_again(app);
    }
    if check {
        health_page::check_site(app);
    }
}

fn lately(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    let seen = app.server.is_some().then(|| app.server_stats.lock().ok()).flatten().map(|s| (s.count, s.last.as_ref().map(server_page::last_request)));
    let side = match &seen {
        Some((count, _)) => format!("{} since Admin started", banada_ui::plural(*count as usize, "request")),
        None => String::new(),
    };
    panes::sec(ui, k, "Lately", &side, |ui| {
        match &seen {
            Some((_, Some(last))) => {
                Row::new(last).sub("The last thing asked of this PC").dot(CY).thin().show(ui, k);
            }
            Some(_) => panes::fade(ui, k, "Nothing has been asked for yet."),
            None if app.server_elsewhere => panes::fade(ui, k, "The background server answers, so visits aren\u{2019}t counted here."),
            None => panes::fade(ui, k, "This PC isn\u{2019}t sharing."),
        }
        panes::bt(ui, k, |ui| {
            if let Some(dir) = crate::log::dir() {
                if panes::btn(ui, k, Btn::Quiet, "Open the log folder").clicked() {
                    let _ = std::fs::create_dir_all(&dir);
                    open_folder(&dir);
                }
            }
        });
    });
    panes::sec(ui, k, "Your packs live in", "", |ui| {
        let Some(root) = app.ws.as_ref().map(|ws| ws.root.clone()) else {
            panes::fade(ui, k, "No workspace is open.");
            return;
        };
        let words = root.display().to_string();
        Row::new(&words).sticker(Sticker::PlaceDepot).show_with(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Quiet, "Open").clicked() {
                open_folder(&root);
            }
        });
    });
}

pub fn pops(app: &mut App, ctx: &egui::Context) {
    if !matches!(app.setup_ui.pop, Some(Pop::StopSite)) {
        return;
    }
    let mut stop = false;
    let closed = ask(
        ctx,
        "Take your site down?",
        ER,
        |ui, k| {
            panes::say(ui, k, 16.0, panes::TX, "Friends can\u{2019}t get packs, play online or see each other until you start it again.");
        },
        |ui, k| stop = panes::btn_big(ui, k, Btn::Line(ER), "Stop it").clicked(),
    );
    if stop && app.server.is_some() {
        app.toggle_server();
        look_again(app);
    }
    if stop || closed {
        app.setup_ui.pop = None;
    }
}
