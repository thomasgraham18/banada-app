//! Beside a person's card: who they are, how they got in, their PCs and what
//! they did lately. Also everything about one PC, for its pop-up.

use banada_admin::{
    accounts::ApprovedBy,
    block::Who,
    usage::{self, Friend},
};
use banada_core::identity::public_code;
use banada_ui::{
    buddy::Dressed,
    panes::{self, Btn, Row, K},
    sticker::Sticker,
};
use eframe::egui;

use crate::{
    accounts_card::{approved_words, Action},
    app::App,
    community_card, help,
    usage_page::{self, visit_line},
};

use super::{pops, Act, Data, FriendsUi, Key, Person, Pop};

pub fn draw(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, person: &Person, acts: &mut Vec<Act>) {
    ui.push_id(format!("{:?}", person.key), |ui| {
        // Side by side where there is room for both.
        if ui.available_width() >= k.l(640.0) {
            panes::split(ui, k, 2, 36.0, |ui, i| {
                if i == 0 {
                    who(app, ui, k, state, data, person, acts);
                    let_in(app, ui, k, state, data, person, acts);
                } else {
                    pcs(app, ui, k, state, data, person, acts);
                    lately(app, ui, k, data, person, acts);
                }
            });
        } else {
            who(app, ui, k, state, data, person, acts);
            let_in(app, ui, k, state, data, person, acts);
            pcs(app, ui, k, state, data, person, acts);
            lately(app, ui, k, data, person, acts);
        }
    });
}

/// A box that starts as `now` and keeps what is typed for this person. True
/// on Enter, or its button once it says something else.
fn edit(ui: &mut egui::Ui, k: K, draft: &mut Option<(Key, String)>, key: &Key, now: &str, label: &str, button: &str) -> Option<String> {
    let mut text = draft.as_ref().filter(|d| &d.0 == key).map_or_else(|| now.to_owned(), |d| d.1.clone());
    let response = panes::field(ui, k, label, &mut text, "");
    if response.changed() {
        *draft = Some((key.clone(), text.clone()));
    }
    let changed = text.trim() != now;
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut send = entered && changed;
    if changed {
        panes::bt(ui, k, |ui| send |= panes::btn(ui, k, Btn::Line(panes::CY), button).clicked());
    }
    send.then(|| {
        *draft = None;
        text.trim().to_owned()
    })
}

fn who(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, person: &Person, acts: &mut Vec<Act>) {
    panes::sec(ui, k, "Who they are", "", |ui| match &person.key {
        Key::Account(id) => account_rows(app, ui, k, state, data, person, id, acts),
        Key::Member(id) => member_rows(ui, k, state, data, person, id, acts),
        Key::Pc(key) => {
            let Some((f, install)) = data.pc(key).and_then(|f| Some((f, f.id.clone()?))) else {
                panes::note(ui, k, "Their Banada sends no code, so it can\u{2019}t be named.");
                return;
            };
            let now = f.name.clone().unwrap_or_default();
            if let Some(name) = edit(ui, k, &mut state.name, &person.key, &now, "What you call them", "Save name") {
                acts.push(Act::NamePc(install, name));
            }
            if let Some(d) = person.buddy {
                buddy_row(ui, k, state, data, d, key);
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn account_rows(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, person: &Person, id: &str, acts: &mut Vec<Act>) {
    let Some(a) = data.accounts.accounts.get(id) else { return };
    let now = a.label.clone().unwrap_or_default();
    // Empty means their Discord name.
    if let Some(name) = edit(ui, k, &mut state.name, &person.key, &now, "What you call them (empty: their Discord name)", "Save name") {
        acts.push(Act::Person(Action::Rename(id.to_owned(), name)));
    }
    let linked = a.minecraft.as_ref().and_then(|m| m.name.clone());
    if app.accounts.minecraft.on || linked.is_some() {
        let looking = app.accounts.mc_names.asking.as_ref().is_some_and(|(who, _)| who == id);
        let button = if linked.is_some() { "Change name" } else { "Set name" };
        let typed = edit(ui, k, &mut state.minecraft, &person.key, linked.as_deref().unwrap_or_default(), "Their Minecraft name", button);
        if let Some(name) = typed.filter(|n| !n.is_empty() && app.accounts.mc_names.asking.is_none()) {
            acts.push(Act::Person(Action::SetName(id.to_owned(), name)));
        }
        if looking {
            panes::loading(ui, k, "Asking Mojang\u{2026}");
        } else if let Some((_, why)) = app.accounts.mc_names.failed.as_ref().filter(|(who, _)| who == id) {
            panes::say(ui, k, 13.5, panes::ER, why);
        }
        if linked.is_some() && !looking {
            panes::bt(ui, k, |ui| {
                if panes::lk_in(ui, k, panes::MUT, "Clear name").clicked() {
                    acts.push(Act::Person(Action::ClearName(id.to_owned())));
                }
            });
        }
    }
    let name = if a.username.is_empty() { a.discord_name.clone() } else { format!("@{}", a.username) };
    let mut words = if a.username.is_empty() || a.username == a.discord_name {
        "On Discord. ".to_owned()
    } else {
        format!("{} on Discord. ", a.discord_name)
    };
    words.push_str(match a.member {
        Some(true) => "In your server",
        Some(false) => "Not in your server",
        None => "Server: can\u{2019}t tell",
    });
    let signed: Vec<&String> = a.devices.iter().filter(|pc| data.accounts.has_session(pc, data.now)).collect();
    words.push_str(&match (signed.len(), a.devices.len()) {
        (0, _) => ", signed out".to_owned(),
        (1, 1) => ", signed in on their PC".to_owned(),
        (n, all) => format!(", signed in on {n} of {all} PCs"),
    });
    let seen = community_card::standing(id, data.accounts, data.community, data.friends, data.now).1;
    words.push_str(&format!(". {}", seen.words(data.now)));
    Row::new(&name).sub(&words).sticker(Sticker::Lantern).show_with(ui, k, |ui| {
        if !signed.is_empty() && panes::btn(ui, k, Btn::Quiet, "Sign out").clicked() {
            if let [only] = signed.as_slice() {
                acts.push(Act::Person(Action::SignOut(id.to_owned(), (*only).clone())));
            } else {
                let pcs = signed.iter().map(|pc| (*pc).clone()).collect();
                state.pop = Some(Pop::SignOutAll { id: id.to_owned(), name: person.name.clone(), pcs });
            }
        }
    });
    if a.label.is_none() {
        panes::fade(ui, k, "Not named by you: the name is their own, from Discord.");
    }
    if app.accounts.alike.contains(id) {
        panes::say(ui, k, 14.0, panes::AM, &format!("Careful: {}.", help::SAME_NAME));
    }
    if let Some(d) = person.buddy {
        buddy_row(ui, k, state, data, d, &a.buddy_seed);
    }
}

/// Their buddy, and the owner's way to pick one by hand.
fn buddy_row(ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, d: Dressed, seed: &str) {
    let picked = data.picks.contains_key(&banada_core::buddy::pick_key(seed));
    let b = d.buddy;
    let aura = b.aura.map(|a| format!(", {} aura", a.shape.label().to_lowercase())).unwrap_or_default();
    let name = format!("{} \u{b7} {} and {} \u{b7} {}{aura}", b.species.label(), b.glow.word(), b.accent.word(), b.temper.word());
    let whose = if picked { "Buddy, picked by you" } else { "Buddy, their own" };
    Row::new(&name).sub(whose).buddy(d).show_with(ui, k, |ui| {
        if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "Pick\u{2026}", "Pick a buddy").clicked() {
            state.pop = Some(Pop::Buddy { seed: seed.to_owned(), now: b, typed: b, picked });
        }
    });
}

/// Somebody in the server who never signed in: which PC is theirs.
fn member_rows(ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, person: &Person, id: &str, acts: &mut Vec<Act>) {
    let Some(m) = data.community.members.iter().find(|m| m.id == id) else { return };
    let joined = if m.joined > 0 { format!("In your server since {}", community_card::joined_words(m.joined)) } else { "In your server".to_owned() };
    let mut sub = format!("{joined}, never signed in");
    if let Some(t) = data.community.messaged.get(id) {
        sub.push_str(&format!(". Message copied {}", usage::format_ago(*t, data.now)));
    }
    let seen = community_card::standing(id, data.accounts, data.community, data.friends, data.now).1;
    if seen.last.is_some() {
        sub.push_str(&format!(". Their PC: {}", seen.words(data.now)));
    }
    Row::new(&format!("@{}", m.username)).sub(&sub).sticker(Sticker::Lantern).show(ui, k);
    let act = |a| Act::Person(Action::Community(a));
    if let (Some(d), Some(pc)) = (person.buddy, person.pcs.first()) {
        buddy_row(ui, k, state, data, d, pc);
    }
    // Somebody not on Banada has this on their card already.
    if !person.not_on {
        panes::bt(ui, k, |ui| {
            if panes::lk_in(ui, k, panes::MUT, "Leave them off this list").clicked() {
                acts.push(act(community_card::Action::LeaveOut(id.to_owned(), true)));
            }
        });
    }
    if data.community.pcs.get(id).is_some_and(|p| !p.is_empty()) {
        panes::bt(ui, k, |ui| {
            if panes::lk(ui, k, "That isn\u{2019}t their PC").clicked() {
                acts.push(act(community_card::Action::Unlink(id.to_owned())));
            }
        });
        return;
    }
    for (pc, label) in community_card::maybe_theirs(m, data.accounts, data.community, data.friends) {
        panes::say(ui, k, 14.0, panes::AM, &format!("The PC you named \u{201c}{label}\u{201d} may be theirs."));
        panes::bt(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Line(panes::CY), "Yes, it\u{2019}s theirs").clicked() {
                acts.push(act(community_card::Action::Link(id.to_owned(), pc.clone())));
            }
        });
    }
    let free = community_card::free_pcs(data.accounts, data.community, data.friends);
    if !free.is_empty() {
        let mut names = vec!["Pick their PC\u{2026}"];
        names.extend(free.iter().map(|f| f.1));
        if let Some(i) = panes::pick(ui, k, "Which PC is theirs", &names, 0).filter(|i| *i > 0) {
            acts.push(act(community_card::Action::Link(id.to_owned(), free[i - 1].0.clone())));
        }
    }
}

fn let_in(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, person: &Person, acts: &mut Vec<Act>) {
    if person.not_on || matches!(person.key, Key::Member(_)) {
        return;
    }
    panes::sec(ui, k, "Let in", "", |ui| {
        let account = match &person.key {
            Key::Account(id) => data.accounts.accounts.get(id).map(|a| (id.clone(), a)),
            _ => None,
        };
        let install = match &person.key {
            Key::Pc(key) => data.pc(key).and_then(|f| f.id.clone()),
            _ => None,
        };
        let approved = account.as_ref().map_or_else(|| install.as_deref().is_some_and(|id| data.access.is_approved(id)), |a| a.1.approved);
        let denied = account.as_ref().is_some_and(|a| a.1.denied);
        let by_role = account.as_ref().is_some_and(|a| a.1.approved && a.1.approved_by != Some(ApprovedBy::Owner));
        let how = match () {
            () if person.blocked => "Blocked".to_owned(),
            () if approved => account.as_ref().map_or_else(|| "Approved".to_owned(), |a| capital(&approved_words(a.1))),
            () if person.waiting => "Waiting for you".to_owned(),
            () if denied => "Approval removed".to_owned(),
            () => "Not let in".to_owned(),
        };
        let sub = match () {
            () if person.blocked => "The site refuses them everything",
            () if person.waiting => "They have asked. Nothing works for them until you say yes",
            () if by_role => "For as long as they have it",
            () if approved => "Counts for all their PCs",
            () => "Packs and online things stay off",
        };
        let mut buttons = |ui: &mut egui::Ui| {
            if person.blocked {
                if panes::btn(ui, k, Btn::Quiet, "Unblock").clicked() {
                    match (&account, &install) {
                        (Some(a), _) => acts.push(Act::Person(Action::Block(a.0.clone(), false))),
                        (None, Some(id)) => acts.push(Act::Block(Who::Id(id.clone()), false)),
                        _ => {}
                    }
                }
                return;
            }
            if by_role && panes::btn(ui, k, Btn::Line(panes::MI), "Keep them in anyway").clicked() {
                if let Some(a) = &account {
                    acts.push(Act::Person(Action::Approve(a.0.clone())));
                }
            }
            if approved {
                if panes::btn(ui, k, Btn::Quiet, "Take it back").clicked() {
                    state.pop = Some(Pop::TakeBack(person.key.clone()));
                }
            } else if !person.waiting && app.access.is_ok() && panes::btn(ui, k, Btn::Line(panes::MI), "Let in").clicked() {
                match (&account, &install) {
                    (Some(a), _) => acts.push(Act::Person(Action::Approve(a.0.clone()))),
                    (None, Some(id)) => acts.push(Act::ApprovePc(id.clone(), true)),
                    _ => {}
                }
            }
        };
        let row = Row::new(&how).sub(sub).sticker(Sticker::Gate);
        // Two buttons don't fit beside the words.
        if by_role && !person.blocked {
            row.show(ui, k);
            panes::bt(ui, k, buttons);
        } else {
            row.show_with(ui, k, |ui| buttons(ui));
        }
        if let Some((_, a)) = &account {
            let linked = a.minecraft.as_ref().and_then(|m| m.name.as_deref());
            if app.accounts.minecraft.on || linked.is_some() {
                let words = match linked {
                    Some(name) if a.may_play() && app.accounts.minecraft.on => format!("On it, as {name}"),
                    Some(name) if !app.accounts.minecraft.on => format!("{name}. The whitelist switch is off"),
                    Some(name) if a.approved => format!("{name}: not whitelisted until you press Keep them in anyway"),
                    Some(name) => format!("{name}: not whitelisted"),
                    None => "Goes on by itself once they give a Minecraft name".to_owned(),
                };
                let can = app.accounts.minecraft.on && linked.is_some() && a.may_play();
                Row::new("Minecraft whitelist").sub(&words).sticker(Sticker::SnowFort).show_with(ui, k, |ui| {
                    if can {
                        panes::st(ui, k, panes::MI, "Can join");
                    }
                });
            }
        }
        let may_block = !person.blocked && !person.you && (account.is_some() || install.is_some()) && app.blocked.is_ok();
        if may_block {
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Line(panes::ER), &format!("Block {}", person.name)).clicked() {
                    state.pop = Some(Pop::block(person));
                }
            });
        }
    });
}

fn capital(words: &str) -> String {
    let mut c = words.chars();
    c.next().map(|first| first.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The owner's name for a PC, else its code.
pub fn pc_name(app: &App, data: &Data, key: &str) -> String {
    let f = data.pc(key);
    let named = app.accounts.labels.get(key).cloned().or_else(|| f.and_then(|f| f.name.clone()));
    named.unwrap_or_else(|| {
        let id = f.and_then(|f| f.id.as_deref()).or(f.is_none().then_some(key));
        id.map_or_else(|| "A PC without a code".to_owned(), |id| format!("PC {}", public_code(id)))
    })
}

fn pcs(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, person: &Person, acts: &mut Vec<Act>) {
    if person.not_on {
        return;
    }
    panes::sec(ui, k, "PCs", "", |ui| {
        if person.pcs.is_empty() {
            panes::note(ui, k, "No PC yet.");
        }
        for key in &person.pcs {
            let f = data.pc(key);
            let name = pc_name(app, data, key);
            let mut sub = String::new();
            if let Some(f) = f {
                if let Some(v) = &f.version {
                    sub.push_str(&format!("Banada {v} \u{b7} "));
                }
                sub.push_str(&format!("seen {}", usage::format_ago(f.last_seen, data.now)));
            } else {
                sub.push_str("Not in the log");
            }
            let code = f.map_or(Some(key.clone()), |f| f.id.clone()).map(|id| public_code(&id));
            if let Some(code) = &code {
                sub.push_str(&format!("\nCode {code}"));
            }
            if let Some(country) = f.and_then(|f| f.places.first()).and_then(|p| p.country.as_ref()) {
                sub.push_str(&format!(" \u{b7} {country}"));
            }
            Row::new(&name).sub(&sub).sticker(Sticker::Hut).show_with(ui, k, |ui| {
                if let Some(code) = &code {
                    let called = format!("Copy code of {name}");
                    if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "Copy code", &called).clicked() {
                        acts.push(Act::Copy(code.clone(), "Copied the code."));
                    }
                }
                let called = format!("More about {name}");
                if f.is_some() && panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "More", &called).clicked() {
                    state.pop = Some(Pop::Pc(key.clone()));
                }
            });
        }
    });
}

fn lately(app: &App, ui: &mut egui::Ui, k: K, data: &Data, person: &Person, acts: &mut Vec<Act>) {
    let theirs: Vec<&Friend> = person.pcs.iter().filter_map(|id| data.pc(id)).collect();
    if theirs.is_empty() {
        return;
    }
    panes::sec(ui, k, "Lately", "", |ui| {
        let mut did: Vec<(u64, String)> = Vec::new();
        for f in &theirs {
            did.extend(f.visits.iter().map(|v| (v.start, "Opened Banada".to_owned())));
            did.extend(f.outcomes.iter().map(|(t, pack, o)| (*t, usage::outcome_line(pack, o))));
        }
        did.sort_by_key(|d| std::cmp::Reverse(d.0));
        for (t, words) in did.iter().take(5) {
            let ago = usage::format_ago(*t, data.now);
            Row::new(words).dot(panes::CY).value(&ago, panes::MUT).thin().show(ui, k);
        }
        if did.is_empty() {
            panes::note(ui, k, "Nothing logged yet.");
        }
        let logged = person.pcs.iter().find(|id| app.inbox.logs.pcs.iter().any(|p| &p.0.id == *id));
        if let Some(id) = logged {
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Line(panes::CY), "Read their app\u{2019}s log").clicked() {
                    acts.push(Act::Log(id.clone()));
                }
            });
        }
        let first = theirs.iter().map(|f| f.first_seen).filter(|t| *t > 0).min();
        if let Some(first) = first {
            let visits: u64 = theirs.iter().map(|f| f.sittings).sum();
            let bytes: u64 = theirs.iter().map(|f| f.bytes).sum();
            panes::fade(ui, k, &format!(
                "First seen {}. {}, {} downloaded.",
                usage::format_ago(first, data.now),
                banada_ui::plural(visits as usize, "visit"),
                usage::human_bytes(bytes)
            ));
        }
    });
}

/// Everything about one PC, in its pop-up. True when Close was pressed.
pub fn pc_details(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, key: &str, acts: &mut Vec<Act>) -> bool {
    let mut close = false;
    let mut shut = |ui: &mut egui::Ui| close |= panes::btn(ui, k, Btn::Quiet, "Close").clicked();
    let Some(f) = data.pc(key) else {
        panes::note(ui, k, "The log no longer has this PC.");
        pops::last(ui, k, shut);
        return close;
    };
    let now = data.now;
    let ago = |t| usage::format_ago(t, now);
    let id = f.id.as_deref();
    let blocked = id.is_some_and(|id| data.blocked.ids.contains(id));
    let owner = id.and_then(|id| data.accounts.of_device(id)).cloned();
    if let Some(t) = f.refused.filter(|_| blocked) {
        panes::say(ui, k, 15.0, panes::AM, &format!("Blocked. Last tried to get in {}.", ago(t)));
    } else if let Some(t) = f.refused.filter(|_| id.is_some_and(|id| !data.access.is_approved(id))) {
        panes::say(ui, k, 15.0, panes::AM, &format!("Refused the pack list {}: let this PC in to get packs.", ago(t)));
    }
    let head = f.version.as_ref().map_or_else(|| "Banada".to_owned(), |v| format!("Banada {v}"));
    let sub = format!(
        "First seen {}, last seen {}. Opened or checked {} times, downloaded {}",
        ago(f.first_seen),
        ago(f.last_seen),
        f.checks,
        usage::human_bytes(f.bytes)
    );
    Row::new(&head).sub(&sub).show(ui, k);
    if !f.outcomes.is_empty() {
        panes::lab(ui, k, "Did");
        for (t, pack, o) in f.outcomes.iter().take(6) {
            let color = if o.ok { panes::MI } else { panes::ER };
            panes::say(ui, k, 14.0, color, &format!("{} \u{b7} {}", usage::outcome_line(pack, o), ago(*t)));
        }
    }
    if !f.visits.is_empty() {
        panes::lab(ui, k, &format!("Visits ({})", f.visits.len()));
        let lines = |ui: &mut egui::Ui| {
            for v in &f.visits {
                panes::say(ui, k, 14.0, panes::MUT, &visit_line(v, now));
                for did in &v.did {
                    panes::say(ui, k, 14.0, panes::TX, &format!("    {did}"));
                }
            }
        };
        egui::ScrollArea::vertical().id_salt("pc-visits").max_height(k.l(160.0)).show(ui, lines);
    }
    // Only "when": the app loads every pack's list each time it opens.
    if !f.packs.is_empty() || !f.app_downloads.is_empty() {
        panes::lab(ui, k, "Packs and app files");
        for (pack, last) in &f.packs {
            panes::say(ui, k, 14.0, panes::MUT, &format!("{pack}: last looked at {}", ago(*last)));
        }
        for (file, n) in &f.app_downloads {
            panes::say(ui, k, 14.0, panes::MUT, &format!("App file {file}: {n} times"));
        }
    }
    if !f.places.is_empty() {
        panes::lab(ui, k, &format!("Addresses ({})", f.places.len()));
    }
    for place in f.places.iter().take(8) {
        let mut sub = format!(
            "last seen {}, first seen {}, {}",
            ago(place.last_seen),
            ago(place.first_seen),
            banada_ui::plural(place.requests as usize, "request")
        );
        if let Some(c) = &place.country {
            sub = format!("{c}, {sub}");
        }
        let who = Who::Ip(place.ip.clone());
        let has = data.blocked.has(&who);
        let row = Row::new(&place.ip).sub(&sub);
        let row = if has { row.tail("blocked", panes::ER) } else { row };
        row.show_with(ui, k, |ui| {
            if app.blocked.is_err() {
                return;
            }
            if has {
                if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "Unblock", &format!("Unblock {}", place.ip)).clicked() {
                    acts.push(Act::Block(who.clone(), false));
                }
            } else if panes::button(ui, k, Btn::Line(panes::ER), panes::Size::Usual, "Block this address", &format!("Block {}", place.ip)).clicked() {
                state.pop = Some(Pop::Address { card: usage_page::card_key(f), ip: place.ip.clone() });
            }
        });
    }
    let Some(id) = id else {
        pops::last(ui, k, shut);
        return close;
    };
    // Every PC's buddy can be picked, whoever's card it is on or none.
    let account = owner.as_ref().and_then(|o| data.accounts.accounts.get(o).map(|a| (o.clone(), a.buddy_seed.clone())));
    let (buddy_key, seed) = account.unwrap_or_else(|| (id.to_owned(), id.to_owned()));
    buddy_row(ui, k, state, data, data.buddy_of(&buddy_key, &seed), &seed);
    if let Some(a) = owner.as_ref().and_then(|o| data.accounts.accounts.get(o)).filter(|a| a.approved && !blocked) {
        panes::fade(ui, k, &format!("Signed in as {}: approval counts for their whole account, on all their PCs.", a.name()));
    }
    let now_name = f.name.clone().unwrap_or_default();
    // Somebody signed in is named on their card.
    if owner.is_none() {
        let key = Key::Pc(key.to_owned());
        if let Some(name) = edit(ui, k, &mut state.name, &key, &now_name, "Whose is this? e.g. Alex", "Save name") {
            acts.push(Act::NamePc(id.to_owned(), name));
        }
    }
    pops::last(ui, k, |ui| {
        if let Some(who) = &owner {
            let account = data.accounts.accounts.get(who);
            if account.is_some_and(|a| a.devices.len() > 1 && a.buddy_seed != id) && panes::btn(ui, k, Btn::Quiet, "Use this PC\u{2019}s buddy").clicked() {
                acts.push(Act::Person(Action::BuddyOf(who.clone(), id.to_owned())));
            }
            if data.accounts.has_session(id, now) && panes::btn(ui, k, Btn::Quiet, "Sign this PC out").clicked() {
                acts.push(Act::Person(Action::SignOut(who.clone(), id.to_owned())));
            }
        } else {
            if panes::btn(ui, k, Btn::Quiet, "Send this PC to someone else").clicked() {
                state.pop = Some(Pop::Claim(id.to_owned()));
            }
            let approved = data.access.is_approved(id);
            let words = if approved { "Remove approval" } else { "Approve" };
            // Approving a blocked PC would change nothing.
            if !blocked && app.access.is_ok() && panes::btn(ui, k, Btn::Quiet, words).clicked() {
                acts.push(Act::ApprovePc(id.to_owned(), !approved));
            }
        }
        if app.blocked.is_err() {
        } else if blocked {
            if panes::btn(ui, k, Btn::Quiet, "Unblock this PC").clicked() {
                acts.push(Act::Block(Who::Id(id.to_owned()), false));
            }
        } else if panes::btn(ui, k, Btn::Line(panes::ER), "Block only this PC").clicked() {
            state.pop = Some(Pop::BlockPc(id.to_owned()));
        }
        shut(ui);
    });
    close
}
