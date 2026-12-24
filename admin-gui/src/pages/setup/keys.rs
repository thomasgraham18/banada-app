//! Setup > Keys: the two that sign what friends get, and the picture key.

use banada_admin::{health::KeyState, pictures, usage};
use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Cta, Page, Row, Track::*, Tracks, AM, CY, ER, MI},
    sticker::Sticker,
};
use eframe::egui;

use super::{ask, forget_typed, Pop};
use crate::{app::App, config, health_page, pictures_view};

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) {
    super::bar(app, ui, p, true);
    let k = p.k;
    let (content, release) = health_page::keys(app);
    let tracks = Tracks::new(&[Fix(470.0), Fr(1.0), Fr(1.0)]).wide(&[Fix(580.0), Fr(1.0), Fr(1.0)]);
    panes::grid(ui, p, "setup-key-cols", &tracks, &[Cell::full(), Cell::scroll(), Cell::span()], |ui, column| match column {
        0 => card(app, ui, p, content.as_ref(), release.as_ref()),
        1 => panes::sec(ui, k, "The two that matter", "", |ui| {
            key_row(ui, k, "For packs", content.as_ref(), "Lose it and nobody gets new packs until an app update");
            key_row(ui, k, "For Banada itself", release.as_ref(), "Lose it and there are no more app updates");
            panes::fade(ui, k, "A USB stick or a password manager will do. Never send them to anyone.");
        }),
        _ => picture_key(app, ui, k),
    });
}

fn good(key: Option<&KeyState>) -> bool {
    key.is_some_and(|k| k.matches_app == Some(true))
}

fn key_row(ui: &mut egui::Ui, k: panes::K, name: &str, key: Option<&KeyState>, lose: &str) {
    let (color, words) = match key {
        None => (ER, "Can\u{2019}t tell where it should be (no USERPROFILE)".to_owned()),
        Some(key) if !key.present => (ER, format!("Missing ({})", key.path.display())),
        Some(key) => match key.matches_app {
            Some(true) => (MI, "Here, and the one Banada trusts".to_owned()),
            Some(false) => (ER, "Here, but NOT the one built into Banada".to_owned()),
            None => (ER, "Here, but it can\u{2019}t be read".to_owned()),
        },
    };
    let sub = format!("{words}. {lose}");
    Row::new(name).sub(&sub).dot(color).show(ui, k);
}

fn card(app: &mut App, ui: &mut egui::Ui, p: Page, content: Option<&KeyState>, release: Option<&KeyState>) {
    let k = p.k;
    let (backup, recent) = health_page::backup_words(app);
    let here = good(content) && good(release);
    let color = match () {
        _ if !here => ER,
        _ if !recent => AM,
        _ => MI,
    };
    let (mut backed_up, mut open) = (false, false);
    Card::new("Your keys", color).art(Art::Sticker(Sticker::Lantern)).show(ui, p, |ui| {
        let trouble = if here { "" } else { "A signing key is missing or isn\u{2019}t the one Banada trusts." };
        panes::says(ui, k, trouble, "");
        panes::says(ui, k, &backup, "");
        panes::gap(ui, k, 16.0);
        backed_up = if recent {
            panes::btn_tall(ui, k, Btn::Line(CY), "I backed them up today").clicked()
        } else {
            panes::cta(ui, k, Cta::Full, "I backed them up today", true).clicked()
        };
        panes::gap(ui, k, 12.0);
        ui.vertical_centered(|ui| open = panes::lk(ui, k, "Open the folder they\u{2019}re in").clicked());
    });
    if backed_up {
        health_page::backed_up(app);
    }
    if open {
        health_page::open_key_folder();
    }
}

fn browse(ui: &egui::Ui, url: &'static str) {
    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
}

fn picture_key(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    let Some(dir) = config::dir() else { return };
    let (has, month) = *app.setup_ui.openai.get_or_insert_with(|| (pictures::load_key(&dir).is_some(), pictures::drawn_this_month(&dir, usage::now_secs())));
    panes::sec(ui, k, "For drawing Snow Market pictures", "From OpenAI", |ui| {
        if has {
            let sub = format!("{} drawn this month", banada_ui::plural(month as usize, "picture"));
            Row::new("Your key is saved").sub(&sub).dot(MI).show_with(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Quiet, "What it cost").clicked() {
                    browse(ui, pictures::USAGE_PAGE);
                }
            });
        } else {
            Row::new("No key yet").sub("Needed to draw a picture from your words").dot(panes::MUT).show(ui, k);
        }
        panes::bt(ui, k, |ui| {
            let words = if has { "Use another key" } else { "Add a key" };
            if panes::btn(ui, k, Btn::Line(CY), words).clicked() {
                app.setup_ui.pop = Some(Pop::AiKey(String::new()));
            }
            if has && panes::btn(ui, k, Btn::Quiet, "Forget it\u{2026}").clicked() {
                app.setup_ui.pop = Some(Pop::ForgetKey);
            }
        });
        if let Some(why) = &app.setup_ui.openai_trouble {
            panes::say(ui, k, 14.0, ER, why);
        }
    });
}

/// The key on disk changed: read it again, here and in the Snow Market.
fn changed(app: &mut App) {
    app.setup_ui.openai = None;
    app.setup_ui.openai_trouble = None;
    pictures_view::key_changed();
}

pub fn pops(app: &mut App, ctx: &egui::Context) {
    match app.setup_ui.pop.take() {
        Some(Pop::AiKey(pasted)) => paste(app, ctx, pasted),
        Some(Pop::ForgetKey) => forget(app, ctx),
        other => app.setup_ui.pop = other,
    }
}

fn paste(app: &mut App, ctx: &egui::Context, mut pasted: String) {
    let mut save = false;
    let mut field = None;
    let ready = !pasted.trim().is_empty();
    let why = app.setup_ui.openai_trouble.clone();
    let closed = ask(
        ctx,
        "A key from OpenAI",
        CY,
        |ui, k| {
            panes::note(ui, k, "Drawing costs a few cents a picture, paid to OpenAI from your own account.");
            for (n, words, url) in [("1", "Make an account and add some credit", pictures::BILLING_PAGE), ("2", "Make an API key", pictures::KEYS_PAGE)] {
                Row::new(words).number(n, MI, 14.0).show_with(ui, k, |ui| {
                    if panes::btn(ui, k, Btn::Quiet, "Open").clicked() {
                        browse(ui, url);
                    }
                });
            }
            field = Some(panes::password(ui, k, "Paste it here", &mut pasted, "sk-\u{2026}").id);
            panes::fade(ui, k, "It stays on this PC.");
            if let Some(why) = &why {
                panes::say(ui, k, 14.0, ER, why);
            }
        },
        |ui, k| save = panes::cta(ui, k, Cta::Small, "Save the key", ready).clicked(),
    );
    let mut close = closed;
    if save {
        let dir = config::dir();
        let saved = pictures::Key::new(&pasted).map_err(str::to_owned).and_then(|key| {
            let dir = dir.ok_or_else(|| "No settings folder.".to_owned())?;
            pictures::save_key(&dir, &key).map_err(|e| format!("The key couldn\u{2019}t be saved: {e}"))
        });
        match saved {
            Ok(()) => {
                changed(app);
                close = true;
            }
            Err(why) => app.setup_ui.openai_trouble = Some(why),
        }
    }
    if close {
        if let Some(id) = field {
            forget_typed(ctx, id);
        }
        if closed {
            app.setup_ui.openai_trouble = None;
        }
    } else {
        app.setup_ui.pop = Some(Pop::AiKey(pasted));
    }
}

fn forget(app: &mut App, ctx: &egui::Context) {
    let mut yes = false;
    let closed = ask(
        ctx,
        "Forget the key?",
        ER,
        |ui, k| {
            panes::say(ui, k, 16.0, panes::TX, "To draw again you\u{2019}d paste one in again.");
        },
        |ui, k| yes = panes::btn_big(ui, k, Btn::Line(ER), "Yes, forget it").clicked(),
    );
    if yes {
        if let Some(dir) = config::dir() {
            match pictures::forget_key(&dir) {
                Ok(()) => changed(app),
                Err(e) => app.setup_ui.openai_trouble = Some(format!("The key couldn\u{2019}t be removed: {e}")),
            }
        }
    } else if !closed {
        app.setup_ui.pop = Some(Pop::ForgetKey);
    }
}
