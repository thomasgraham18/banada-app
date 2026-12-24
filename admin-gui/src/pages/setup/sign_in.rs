//! Setup > Signing in: Discord, and your name. Who gets in is under Friends.

use banada_admin::accounts::ChosenRole;
use banada_core::account::REDIRECT;
use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Cta, Page, Row, Track::*, Tracks, CY, ER, MI},
    sticker::Sticker,
};
use eframe::egui;

use super::{ask, forget_typed, Pop};
use crate::{
    app::App,
    pages::friends::FriendsTab,
    server_page::{self, SiteUi},
    signin_card,
};

const DEVELOPERS: &str = "https://discord.com/developers/applications";

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) {
    super::bar(app, ui, p, true);
    let k = p.k;
    let Some(ws) = signin_card::prepare(app) else {
        panes::fade(ui, k, "Choose a workspace first.");
        return;
    };
    if app.site.is_none() {
        app.site = Some(SiteUi::load(app));
    }
    let roles = signin_card::server_roles(&mut app.signin, &ws, &app.egui);
    let tracks = Tracks::new(&[Fix(470.0), Fr(1.0), Fr(1.0)]).wide(&[Fix(580.0), Fr(1.0), Fr(1.0)]);
    panes::grid(ui, p, "setup-sign-cols", &tracks, &[Cell::full(), Cell::scroll(), Cell::span()], |ui, column| match column {
        0 => card(app, ui, p),
        1 => rare(app, ui, k, &roles),
        _ => connection(app, ui, k),
    });
}

fn card(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    let s = &app.signin;
    let set_up = s.saved.is_set_up();
    let busy = s.pending.is_some();
    let (color, words, under) = match &s.result {
        _ if busy => (CY, "Asking Discord\u{2026}".to_owned(), String::new()),
        Some(Ok(words)) => (MI, words.clone(), String::new()),
        Some(Err(why)) => (ER, why.clone(), String::new()),
        None if !set_up => (panes::AM, "Off until the client secret is saved.".to_owned(), "Friends see nothing of it until then.".to_owned()),
        None => (CY, "Friends sign in with Discord, once for each PC.".to_owned(), String::new()),
    };
    let mut check = false;
    Card::new("Signing in", color).art(Art::Sticker(Sticker::Gate)).show(ui, p, |ui| {
        panes::says(ui, k, &words, &under);
        panes::gap(ui, k, 16.0);
        let look = if set_up && !busy { Btn::Line(CY) } else { Btn::Off };
        check = panes::btn_tall(ui, k, look, "Check it with Discord").clicked();
    });
    if check {
        signin_card::check(app);
    }
}

/// Which role hatches from the friends' series. It lets nobody in.
fn rare(app: &mut App, ui: &mut egui::Ui, k: panes::K, roles: &[(String, String)]) {
    const NONE: &str = "Nobody, everyone gets the northern twelve";
    let saved = app.signin.saved.friends_role.clone();
    let mut names = vec![NONE.to_owned()];
    names.extend(roles.iter().map(|r| r.1.clone()));
    // A role the bot hasn't listed (or no longer has) still shows by name.
    let chosen = match &saved {
        None => 0,
        Some(role) => match roles.iter().position(|r| r.0 == role.id) {
            Some(i) => i + 1,
            None => {
                names.push(role.name.clone());
                names.len() - 1
            }
        },
    };
    panes::sec(ui, k, "Who gets the rare animals", "", |ui| {
        if let Some(i) = panes::pick(ui, k, "Out of the Ice buddies hatch for", &names, chosen) {
            let role = i.checked_sub(1).and_then(|i| roles.get(i)).map(|(id, name)| ChosenRole { id: id.clone(), name: name.clone() });
            if i == 0 || role.is_some() {
                signin_card::set_friends_role(app, role);
            }
        }
        if app.signin.listing.is_some() {
            panes::loading(ui, k, "Asking the bot for your roles\u{2026}");
        } else if let Some(Err(why)) = &app.signin.roles {
            panes::say(ui, k, 14.0, panes::AM, &format!("Can\u{2019}t list your roles: {why}"));
        }
        panes::fade(ui, k, "Only looked at when somebody hatches. It doesn\u{2019}t let anyone in.");
        panes::bt(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Quiet, "Who gets in is under Friends").clicked() {
                app.go_to(crate::app::Screen::Friends, crate::pages::Tab::Friends(FriendsTab::Door));
            }
        });
    });
}

fn connection(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    let set_up = app.signin.saved.is_set_up();
    let (name, sub) = if set_up {
        ("The secret is saved", "It stays on this PC")
    } else {
        ("Not set up", "Nobody can sign in yet")
    };
    let owner = app.site.as_ref().and_then(|s| s.saved.owner.clone()).unwrap_or_default();
    let first = if owner.trim().is_empty() {
        "Banada says \u{201c}Tell Thomas\u{201d} and \u{201c}Send to Thomas\u{201d}".to_owned()
    } else {
        format!("Banada says \u{201c}Tell {0}\u{201d} and \u{201c}Send to {0}\u{201d}", owner.trim())
    };
    let busy = app.busy.is_some();
    panes::sec(ui, k, "The connection to Discord", "Set up once", |ui| {
        Row::new(name).sub(sub).sticker(Sticker::Lantern).show_with(ui, k, |ui| {
            let words = if set_up { "Change it" } else { "Set it up" };
            if panes::btn(ui, k, Btn::Quiet, words).clicked() {
                app.setup_ui.pop = Some(Pop::Discord(app.signin.saved.client_secret.clone()));
            }
        });
        Row::new("Your first name").sub(&first).show_with(ui, k, |ui| {
            if panes::btn(ui, k, if busy { Btn::Off } else { Btn::Quiet }, "Change").clicked() {
                app.setup_ui.pop = Some(Pop::Name(owner.clone()));
            }
        });
    });
}

pub fn pops(app: &mut App, ctx: &egui::Context) {
    match app.setup_ui.pop.take() {
        Some(Pop::Discord(secret)) => discord(app, ctx, secret),
        Some(Pop::Name(name)) => first_name(app, ctx, name),
        other => app.setup_ui.pop = other,
    }
}

fn discord(app: &mut App, ctx: &egui::Context, mut secret: String) {
    let (mut save, mut check) = (false, false);
    let mut field = None;
    let ready = !secret.trim().is_empty() && app.signin.pending.is_none();
    let changed = secret.trim() != app.signin.saved.client_secret;
    let result = app.signin.result.clone();
    let busy = app.signin.pending.is_some();
    let closed = ask(
        ctx,
        "The connection to Discord",
        CY,
        |ui, k| {
            Row::new("Open your Banada app at Discord, then OAuth2").number("1", MI, 14.0).show_with(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Quiet, "Open").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(DEVELOPERS));
                }
            });
            Row::new("Add this address there").sub(REDIRECT).number("2", MI, 14.0).show_with(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Quiet, "Copy").clicked() {
                    ui.ctx().copy_text(REDIRECT.to_owned());
                }
            });
            Row::new("Press Reset Secret, and paste it here").number("3", MI, 14.0).show(ui, k);
            field = Some(panes::password(ui, k, "The secret", &mut secret, "It stays on this PC").id);
            panes::gap(ui, k, 10.0);
            match &result {
                _ if busy => panes::loading(ui, k, "Asking Discord\u{2026}"),
                Some(Ok(words)) => {
                    panes::st(ui, k, MI, words);
                }
                Some(Err(why)) => {
                    panes::say(ui, k, 14.0, ER, why);
                }
                None => {}
            }
        },
        |ui, k| {
            check = panes::btn_big(ui, k, if ready { Btn::Line(CY) } else { Btn::Off }, "Check").clicked();
            save = panes::cta(ui, k, Cta::Small, "Save", changed).clicked();
        },
    );
    let mut close = closed;
    if save {
        close = signin_card::save_secret(app, &secret);
    }
    // "Check" saves what was typed first, as it always did.
    if check && signin_card::save_secret(app, &secret) {
        signin_card::check(app);
    }
    if close {
        if let Some(id) = field {
            forget_typed(ctx, id);
        }
    } else {
        app.setup_ui.pop = Some(Pop::Discord(secret));
    }
}

fn first_name(app: &mut App, ctx: &egui::Context, mut name: String) {
    let mut save = false;
    let saved = app.site.as_ref().and_then(|s| s.saved.owner.clone()).unwrap_or_default();
    let changed = name.trim() != saved.trim();
    let closed = ask(
        ctx,
        "Your first name",
        CY,
        |ui, k| {
            panes::field(ui, k, "Banada says \u{201c}Tell\u{201d} and \u{201c}Send to\u{201d} with it", &mut name, "Thomas");
        },
        |ui, k| save = panes::cta(ui, k, Cta::Small, "Save name", changed).clicked(),
    );
    if save {
        server_page::save_name(app, &name);
    } else if !closed {
        app.setup_ui.pop = Some(Pop::Name(name));
    }
}
