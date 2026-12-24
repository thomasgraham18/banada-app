//! Friends > Everyone: the list, the opened person's card, and beside it who
//! they are, how they got in, their PCs and what they did lately.

use banada_ui::{
    panes::{self, Art, Card, Cell, Cta, Row, Track::*, Tracks},
    sticker::Sticker,
};
use eframe::egui;

use crate::{
    app::App,
    community_card::{self, Standing},
};

use super::{friend, pops, Act, Data, Filter, FriendsUi, Key, Person, Pop};

const FILTERS: [&str; 4] = ["All", "On now", "Away", "Not on it"];

pub fn draw(app: &App, ui: &mut egui::Ui, state: &mut FriendsUi, data: &Data, people: &[Person], acts: &mut Vec<Act>) {
    let found: Vec<&Person> = {
        let search = state.search.trim().to_lowercase();
        people.iter().filter(|p| state.filter.shows(p) && p.name.to_lowercase().contains(&search)).collect()
    };
    if !state.selected.as_ref().is_some_and(|k| found.iter().any(|p| &p.key == k)) {
        state.selected = found.first().map(|p| p.key.clone());
    }
    let person = state.selected.as_ref().and_then(|k| people.iter().find(|p| &p.key == k));
    panes::page(ui, "friends-everyone", |ui, p| {
        super::bar(app, ui, p, acts, |ui, acts| {
            let lately = people.iter().filter(|p| p.lately).count();
            if lately > 0 {
                panes::st(ui, p.k, panes::MI, &format!("{lately} on now"));
            }
            if panes::lk(ui, p.k, "Check again").clicked() {
                acts.push(Act::Refresh);
            }
        });
        let tracks = Tracks::new(&[Fix(270.0), Fix(470.0), Fr(1.0)])
            .wide(&[Fix(360.0), Fix(580.0), Fr(1.0)])
            .small(&[Fix(340.0), Fr(1.0)])
            .tight(&[Fix(280.0), Fr(1.0)]);
        panes::grid(ui, p, "everyone", &tracks, &[Cell::scroll(), Cell::full(), Cell::span()], |ui, column| match column {
            0 => list(app, ui, p.k, state, data, people, &found),
            1 => match person {
                Some(person) => card(app, ui, p, state, data, person, acts),
                None => panes::empty(ui, p.k, Sticker::LongTable, "Nobody to show", "Friends show up here once they open Banada."),
            },
            _ => {
                if let Some(person) = person {
                    friend::draw(app, ui, p.k, state, data, person, acts);
                }
            }
        });
    });
}

fn list(app: &App, ui: &mut egui::Ui, k: panes::K, state: &mut FriendsUi, data: &Data, people: &[Person], found: &[&Person]) {
    let problems = [
        app.accounts.error.as_ref().map(|e| format!("Can\u{2019}t show who signed in: {e}. Until it is fixed, nobody can sign in.")),
        app.access.as_ref().err().map(|e| format!("Can\u{2019}t change who gets packs: {e}. The site keeps everyone out until it is fixed.")),
        app.blocked.as_ref().err().map(|e| format!("Can\u{2019}t change who is blocked: {e}.")),
    ];
    for words in problems.into_iter().flatten() {
        panes::say(ui, k, 14.0, panes::ER, &words);
        panes::gap(ui, k, 8.0);
    }
    panes::field(ui, k, "", &mut state.search, "Find someone");
    panes::gap(ui, k, 8.0);
    let chosen = Filter::ALL.iter().position(|f| *f == state.filter).unwrap_or(0);
    if let Some(i) = panes::seg_fill(ui, k, &FILTERS, chosen) {
        state.filter = Filter::ALL[i];
    }
    panes::gap(ui, k, 6.0);
    for p in found {
        let tag = match () {
            () if p.you => Some(("You", panes::CY)),
            () if p.waiting => Some(("New", panes::AM)),
            () if p.help => Some(("Help", panes::ER)),
            () => None,
        };
        let row = Row::new(&p.name).sub(&p.line).on(state.selected.as_ref() == Some(&p.key));
        let row = match &p.buddy {
            _ if p.waiting => row.sticker(Sticker::Gate),
            Some(d) => row.buddy(*d),
            None => row.sticker(Sticker::IglooAsleep),
        };
        let pressed = row
            .show_with(ui, k, |ui| {
                if let Some((words, color)) = tag {
                    panes::tag(ui, k, words, color);
                } else if p.lately {
                    panes::st(ui, k, panes::MI, "");
                }
            })
            .clicked();
        if pressed {
            state.selected = Some(p.key.clone());
        }
    }
    if found.is_empty() {
        let words = if people.is_empty() { "Nobody yet. Friends show up here once they open Banada." } else { "Nobody like that." };
        panes::note(ui, k, words);
    }
    let not_on = people.iter().filter(|p| p.not_on).count();
    if !data.community.members.is_empty() {
        let quiet = people.iter().filter(|p| !p.not_on && p.quiet).count();
        let quiet = if quiet > 0 { format!(" ({quiet} gone quiet)") } else { String::new() };
        panes::fade(ui, k, &format!("{} on Banada{quiet}, {not_on} not on it.", people.len() - not_on));
    }
    let community = &app.accounts.community;
    if let Some(why) = &community.problem {
        panes::fade(ui, k, why);
        if community.data.fetched > 0 {
            let ago = banada_admin::usage::format_ago(community.data.fetched, data.now);
            panes::fade(ui, k, &format!("Showing the member list from {ago}."));
        }
    } else if community.asking.is_some() && community.data.members.is_empty() {
        panes::loading(ui, k, "Asking the Discord bot who is in your server\u{2026}");
    }
}

/// What the person's card is lit with.
fn color(p: &Person) -> egui::Color32 {
    match () {
        () if p.help || p.blocked => panes::ER,
        () if p.waiting => panes::AM,
        () if p.lately => panes::MI,
        () if p.not_on => panes::CY,
        () => panes::VI,
    }
}

fn card(app: &App, ui: &mut egui::Ui, p: panes::Page, state: &mut FriendsUi, data: &Data, person: &Person, acts: &mut Vec<Act>) {
    let k = p.k;
    let art = match &person.buddy {
        _ if person.waiting => Art::Sticker(Sticker::Gate),
        Some(d) => Art::Buddy(d),
        None => Art::Sticker(Sticker::IglooAsleep),
    };
    let version = person.pcs.iter().filter_map(|id| data.pc(id)?.version.clone()).max_by_key(|v| {
        v.split('.').map(|n| n.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>()
    });
    Card::new(&person.name, color(person)).art(art).show(ui, p, |ui| {
        let words = match &person.buddy {
            Some(d) if !person.waiting => format!("{} \u{b7} {}", d.animal(), person.line),
            _ => person.line.clone(),
        };
        let linked = match &person.key {
            Key::Account(id) => data.accounts.accounts.get(id).and_then(|a| a.minecraft.as_ref()?.name.as_deref()),
            _ => None,
        };
        let server = app.config.mc.server.clone().or_else(|| app.accounts.minecraft.server.clone());
        let played = linked.zip(server).and_then(|(name, server)| state.hours.words(ui.ctx(), server, name));
        panes::says(ui, k, &words, played.as_deref().unwrap_or_default());
        if !person.pcs.is_empty() && !person.waiting {
            let (visits, pcs) = (person.visits.to_string(), person.pcs.len().to_string());
            let version = version.as_deref().unwrap_or("\u{2013}");
            let pc_words = if person.pcs.len() > 1 { "PCs" } else { "PC" };
            panes::stats(ui, k, &[(&visits, "visits", panes::TX), (&pcs, pc_words, panes::TX), (version, "Banada", panes::TX)]);
        }
        panes::gap(ui, k, 16.0);
        foot(app, ui, k, state, data, person, acts);
    });
}

/// The card's buttons: what there is to do about them now.
fn foot(app: &App, ui: &mut egui::Ui, k: panes::K, state: &mut FriendsUi, data: &Data, person: &Person, acts: &mut Vec<Act>) {
    let request = app.help.requests().iter().find(|r| person.pcs.contains(&r.0.id));
    if person.waiting {
        let ready = app.access.is_ok();
        if panes::cta(ui, k, Cta::Full, "Let them in", ready).clicked() {
            acts.push(super::let_in(person));
        }
        panes::bt(ui, k, |ui| {
            if panes::lk_in(ui, k, panes::ER, "Block").clicked() {
                state.pop = Some(Pop::block(person));
            }
        });
    } else if let (true, Some((request, name, _))) = (person.help, request) {
        pops::help_buttons(app, ui, k, state, request, name, acts);
    } else if let (true, Key::Member(id)) = (person.not_on, &person.key) {
        let words = format!("Copy an invite for {}", person.name);
        if panes::cta(ui, k, Cta::Full, &words, true).clicked() {
            state.pop = Some(Pop::write(id, &person.name, Standing::NotOn, 0));
        }
        panes::bt(ui, k, |ui| {
            if panes::lk(ui, k, "Ask why not").clicked() {
                state.pop = Some(Pop::write(id, &person.name, Standing::NotOn, 1));
            }
            if panes::lk_in(ui, k, panes::MUT, "Leave them off this list").clicked() {
                use crate::accounts_card::Action;
                acts.push(Act::Person(Action::Community(community_card::Action::LeaveOut(id.clone(), true))));
            }
        });
    } else {
        let gift = match &person.key {
            Key::Account(id) => Some(id.clone()),
            Key::Pc(id) => data.pc(id).and_then(|f| f.id.clone()),
            Key::Member(_) => person.pcs.first().cloned(),
        };
        let write = person.key.discord().filter(|_| !person.you);
        panes::split(ui, k, if gift.is_some() && write.is_some() { 2 } else { 1 }, 10.0, |ui, i| {
            let first = i == 0 && gift.is_some();
            if first {
                let words = if person.you { "Your buddy" } else { "Give a gift" };
                if panes::btn_tall(ui, k, panes::Btn::Line(panes::CY), words).clicked() {
                    acts.push(Act::Gift(gift.clone().unwrap_or_default()));
                }
            } else if let Some(id) = write {
                if panes::btn_tall(ui, k, panes::Btn::Line(panes::CY), "Write to them").clicked() {
                    let standing = community_card::standing(id, data.accounts, data.community, data.friends, data.now).0;
                    let chosen = usize::from(standing == Standing::Active);
                    state.pop = Some(Pop::write(id, &person.name, standing, chosen));
                }
            }
        });
    }
}
