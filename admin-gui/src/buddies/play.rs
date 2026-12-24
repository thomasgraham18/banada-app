//! "Play a friend" away from the Buddies page: the card on Release > Testing
//! and the pop-up Today opens too. Both use the Buddies page's own pretend
//! friend, so what was picked there counts here.

use std::path::Path;

use banada_ui::panes::{self, Art, Btn, Card, Cta, Page, K};
use eframe::egui::{self, vec2, Rect};

use super::{
    draft,
    pretend::{ready_made, AGES},
    Page as Buddies,
};
use crate::app::{App, Screen};

const PRIVATE: &str = "On this PC only. Your friends and Discord hear nothing.";

/// Open Banada as the pretend friend, wearing what was picked for them.
pub(super) fn open(page: &mut Buddies, root: &Path, site: &Path) {
    let drafted = page.drafts.get(super::PRETEND);
    let base = draft::pretend_base();
    let Some(look) = drafted.and_then(|d| d.look.as_ref()).or(base.look.as_ref()) else { return };
    let extras = page.pretend.extras;
    page.pretend.open(root, site, draft::chosen(look, extras), &look.name);
}

fn folders(app: &App) -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    app.ws.as_ref().map(|ws| (ws.root.clone(), ws.site()))
}

/// Their buddy as it would hatch, for the card's picture.
fn buddy(page: &Buddies) -> Option<banada_ui::buddy::Dressed> {
    let drafted = page.drafts.get(super::PRETEND);
    let base = draft::pretend_base();
    let look = drafted.and_then(|d| d.look.as_ref()).or(base.look.as_ref())?;
    Some(super::animal::drawn(look, base.natural))
}

/// Which ready-made friend is picked, by what makes them differ.
fn which(page: &Buddies) -> usize {
    let p = &page.pretend.persona;
    ready_made(&page.pretend.roles)
        .iter()
        .position(|(_, r)| r.role == p.role && r.signed_in == p.signed_in)
        .unwrap_or(0)
}

/// Release > Testing's card: who they are, and the one button.
pub fn play_card(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    let folders = folders(app);
    let page = &mut app.buddies_ui.page;
    if let Some((root, _)) = &folders {
        page.pretend.look_up(root);
    }
    let all = ready_made(&page.pretend.roles);
    let words: Vec<&str> = all
        .iter()
        .map(|(_, r)| match () {
            _ if r.role.is_some() => "Has the role",
            _ if r.signed_in => "Waiting",
            _ => "New",
        })
        .collect();
    let (mut pick, mut go, mut more, mut let_in) = (None, false, false, false);
    let d = buddy(page);
    let paint = |ui: &mut egui::Ui, rect: Rect| {
        if let Some(d) = &d {
            let side = rect.width().min(rect.height()).min(k.l(260.0));
            let at = Rect::from_center_size(rect.center(), vec2(side, side));
            panes::art::buddy(ui.painter(), d, at, 1.0, 1.0);
        }
    };
    let mut card = Card::new("Play a friend", panes::VI).art(Art::Paint(&paint)).centred().title_size(54.0).sub("Opens Banada as somebody\u{2019}s very first start.");
    if p.small {
        card = card.art_high(190.0);
    }
    card.show(ui, p, |ui| {
        panes::says(ui, k, "", PRIVATE);
        panes::gap(ui, k, 12.0);
        pick = panes::seg_fill(ui, k, &words, which(page));
        panes::gap(ui, k, 12.0);
        if page.pretend.waiting() && panes::btn_tall(ui, k, Btn::Line(panes::CY), "Let them in now").clicked() {
            let_in = true;
        }
        let button = if page.pretend.running() { "Start over" } else { "Open Banada as them" };
        go = panes::cta(ui, k, Cta::Full, button, folders.is_some()).clicked();
        panes::gap(ui, k, 10.0);
        ui.vertical_centered(|ui| more = panes::lk(ui, k, "Pick their buddy, rank and more").clicked());
        if folders.is_none() {
            panes::says(ui, k, "", "Open a workspace first.");
        }
        if let Some((note, bad)) = &page.pretend.note {
            panes::say(ui, k, 14.0, if *bad { panes::AM } else { panes::MI }, note);
        }
    });
    if let Some(i) = pick {
        page.pretend.persona = all[i].1.clone();
    }
    if let_in {
        page.pretend.let_in();
    }
    if go {
        if let Some((root, site)) = &folders {
            open(page, root, site);
        }
    }
    page.playing |= more;
}

/// Show the pop-up from anywhere.
pub fn play_popup(app: &mut App) {
    app.buddies_ui.page.playing = true;
    // Looked up again: Banada may have been installed or updated since.
    app.buddies_ui.page.pretend.forget();
}

/// Once a frame, where the card or the pop-up can be: the pop-up while it is
/// open, and noticing that their Banada was closed.
pub fn play_over(app: &mut App, ctx: &egui::Context) {
    let folders = folders(app);
    let page = &mut app.buddies_ui.page;
    page.pretend.watch(ctx);
    if !page.playing {
        return;
    }
    let Some((root, site)) = folders else {
        page.playing = false;
        return;
    };
    page.pretend.look_up(&root);
    let k = panes::window_scale(ctx);
    let (mut close, mut go, mut to_buddies) = (false, false, false);
    close |= panes::ask(ctx, k, "Play a friend", panes::VI, true, |ui| {
        panes::note(ui, k, PRIVATE);
        body(ui, k, page);
        panes::gap(ui, k, 18.0);
        panes::acts(ui, k, |ui| {
            to_buddies = panes::btn_big(ui, k, Btn::Quiet, "Everything else, on Buddies").clicked();
            close |= panes::btn_big(ui, k, Btn::Quiet, "Close").clicked();
            let button = if page.pretend.running() { "Start over" } else { "Open Banada as them" };
            go = panes::cta(ui, k, Cta::Small, button, !page.pretend.persona.name.trim().is_empty()).clicked();
        });
    });
    if go {
        open(page, &root, &site);
    }
    if close || to_buddies {
        page.playing = false;
    }
    if to_buddies {
        app.buddies_ui.pick_pretend();
        app.go(Screen::Buddies);
    }
}

fn body(ui: &mut egui::Ui, k: K, page: &mut Buddies) {
    let p = &mut page.pretend;
    panes::field(ui, k, "Their name", &mut p.persona.name, "Sam Stranger");
    panes::lab(ui, k, "Their Discord role");
    let mut names = vec!["None".to_owned()];
    names.extend(p.roles.iter().map(|r| r.name.clone()));
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let chosen = p.persona.role.as_ref().and_then(|r| p.roles.iter().position(|a| a == r)).map_or(0, |i| i + 1);
    if let Some(i) = panes::seg(ui, k, &names, chosen) {
        p.persona.role = i.checked_sub(1).and_then(|i| p.roles.get(i).cloned());
    }
    panes::gap(ui, k, 8.0);
    panes::sw(ui, k, &mut p.persona.signed_in, "Already signed in when Banada opens", "");
    panes::sw(ui, k, &mut p.persona.let_in, "You have already let them in", "");
    panes::sw(ui, k, &mut p.persona.access_control, "Only people you let in get packs", "");
    panes::sw(ui, k, &mut p.hatch, "They hatch a buddy themselves", "Off: they skip the hatch, with the buddy picked on Buddies");
    if p.hatch {
        panes::lab(ui, k, "Their buddy, once hatched");
        let words: Vec<&str> = AGES.iter().map(|a| a.0).collect();
        let at = AGES.iter().position(|a| a.1 == p.persona.points).unwrap_or(0);
        if let Some(i) = panes::seg(ui, k, &words, at) {
            p.persona.points = AGES[i].1;
        }
    }
    if p.waiting() {
        panes::bt(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Line(panes::CY), "Let them in now").clicked() {
                p.let_in();
            }
        });
    }
    if let Some((note, bad)) = &p.note {
        panes::gap(ui, k, 12.0);
        panes::say(ui, k, 15.0, if *bad { panes::AM } else { panes::MI }, note);
    }
}
