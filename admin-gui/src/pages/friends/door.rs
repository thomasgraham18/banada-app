//! Friends > Who gets in: the one "Open for" choice over the two switches the
//! site has, who is asking, who comes in without asking, the owner's PCs, the
//! Minecraft whitelist, and who is blocked.

use banada_admin::{
    accounts::ChosenRole,
    block::Who,
    usage::{self, Friend},
};
use banada_core::identity::public_code;
use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Row, Size, Track::*, Tracks, K},
    sticker::Sticker,
};
use eframe::egui;

use crate::{accounts_card::Action, app::App, owner_card::Press, usage_page};

use super::{
    friend::pc_name,
    open_for::{self, Choice, Door},
    Act, Data, FriendsUi, Person, Pop,
};

fn now_door(app: &App) -> Door {
    let owner = app.owner.owner().and_then(Result::ok);
    open_for::door(owner, app.access.as_ref().ok(), app.signin.saved().must_sign_in())
}

pub fn draw(app: &App, ui: &mut egui::Ui, state: &mut FriendsUi, data: &Data, people: &[Person], acts: &mut Vec<Act>) {
    panes::page(ui, "friends-door", |ui, p| {
        super::bar(app, ui, p, acts, |ui, acts| {
            if panes::lk(ui, p.k, "Check again").clicked() {
                acts.push(Act::Refresh);
            }
        });
        let tracks = Tracks::new(&[Fix(470.0), Fr(1.0), Fr(1.0)])
            .wide(&[Fix(580.0), Fr(1.0), Fr(1.0)])
            .small(&[Fix(360.0), Fr(1.0)])
            .tight(&[Fix(300.0), Fr(1.0)]);
        panes::grid(ui, p, "door", &tracks, &[Cell::full(), Cell::scroll(), Cell::span()], |ui, column| match column {
            0 => card(app, ui, p, state),
            1 => {
                asking(app, ui, p.k, state, people, acts);
                without_asking(app, ui, p.k, state, acts);
                code(app, ui, p.k, state, data, acts);
                unnamed(app, ui, p.k, state, data, people, acts);
            }
            _ => {
                own(app, ui, p.k, state, data, acts);
                minecraft(app, ui, p.k, acts);
                blocked(app, ui, p.k, data, acts);
                rest(ui, p.k, state);
            }
        });
    });
}

fn card(app: &App, ui: &mut egui::Ui, p: panes::Page, state: &mut FriendsUi) {
    let k = p.k;
    let door = now_door(app);
    let (title, line) = door.words();
    let color = match door {
        Door::Friends => panes::MI,
        Door::OnlyMe => panes::AM,
        Door::AccessUnknown | Door::OwnerUnknown => panes::ER,
        _ => panes::VI,
    };
    let art = if door == Door::OnlyMe { Sticker::IglooAsleep } else { Sticker::Gate };
    Card::new(title, color).art(Art::Sticker(art)).show(ui, p, |ui| {
        panes::says(ui, k, line, "");
        panes::lab(ui, k, "Open for");
        let chosen = match door {
            Door::OnlyMe => Some(0),
            Door::Friends => Some(1),
            Door::Anyone => Some(2),
            _ => None,
        };
        let owner = app.owner.owner().and_then(Result::ok);
        // Closing needs a PC of the owner's to stay open for.
        let can_close = owner.is_some_and(|o| !o.pcs.is_empty()) && app.busy.is_none();
        let choices = [(Choice::OnlyMe, "Only me"), (Choice::Friends, "Friends"), (Choice::Anyone, "Anyone")];
        panes::split(ui, k, 3, 8.0, |ui, i| {
            let (to, words) = choices[i];
            let off = match to {
                Choice::OnlyMe => !can_close && chosen != Some(0),
                _ => owner.is_none() || app.access.is_err() || (chosen == Some(0) && app.busy.is_some()),
            };
            let look = match () {
                () if chosen == Some(i) => Btn::On,
                () if off => Btn::Off,
                () => Btn::Quiet,
            };
            if panes::btn_tall(ui, k, look, words).clicked() && !off && chosen != Some(i) {
                // Each one asks first, and says what it changes.
                state.pop = Some(Pop::Door(to));
            }
        });
        if owner.is_some_and(|o| o.pcs.is_empty()) {
            panes::fade(ui, k, "Only me needs one of your own PCs: add it under Your own PCs.");
        }
        if door == Door::OnlyMe {
            panes::area(ui, k, "What friends read while it\u{2019}s closed", &mut state.message, "", 2);
            let changed = owner.is_some_and(|o| o.message != state.message);
            panes::bt(ui, k, |ui| {
                let look = if changed && app.busy.is_none() { Btn::Line(panes::CY) } else { Btn::Off };
                if panes::btn(ui, k, look, "Save the message").clicked() && changed && app.busy.is_none() {
                    state.save_message = true;
                }
            });
        }
        if let Some(line) = &pending(app) {
            panes::say(ui, k, 14.0, panes::AM, line);
        }
    });
}

/// A release still on the owner's PCs only.
fn pending(app: &App) -> Option<String> {
    let site = app.ws.as_ref()?.site();
    let mine = banada_admin::private::pending(&site)?;
    let theirs = banada_admin::private::released_in(&site)?;
    Some(format!("{mine} is on your PCs only; friends have {theirs}. Give it to them under Release Banada."))
}

#[allow(clippy::too_many_arguments)]
fn asking(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, people: &[Person], acts: &mut Vec<Act>) {
    let waiting: Vec<&Person> = people.iter().filter(|p| p.waiting).collect();
    panes::sec(ui, k, &format!("Asking to come in, {}", waiting.len()), "", |ui| {
        if let Err(e) = &app.access {
            panes::say(ui, k, 14.0, panes::ER, &format!("Can\u{2019}t change who gets packs: {e}. The server keeps everyone out until it is fixed."));
        }
        if waiting.is_empty() {
            panes::note(ui, k, "Nobody is asking.");
        }
        for person in waiting {
            let row = Row::new(&person.name).sub(&person.line);
            let row = match person.buddy {
                Some(d) => row.buddy(d),
                None => row.sticker(Sticker::Gate),
            };
            row.show_with(ui, k, |ui| {
                let called = format!("Let {} in", person.name);
                if app.access.is_ok() && panes::button(ui, k, Btn::Line(panes::MI), Size::Usual, "Let in", &called).clicked() {
                    acts.push(super::let_in(person));
                }
                let block = format!("Block {}", person.name);
                if app.blocked.is_ok() && panes::button(ui, k, Btn::Quiet, Size::Usual, "Block", &block).clicked() {
                    state.pop = Some(Pop::block(person));
                }
            });
        }
    });
}

fn without_asking(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, acts: &mut Vec<Act>) {
    panes::sec(ui, k, "Comes in without asking", "", |ui| {
        let saved = app.signin.saved();
        let role = saved.role.clone();
        match app.signin.roles() {
            Some(Ok(all)) => {
                let mut names = vec!["Nobody, I let everyone in myself".to_owned()];
                names.extend(all.iter().map(|r| format!("Anyone with the role \u{201c}{}\u{201d}", r.name)));
                let gone = role.as_ref().filter(|c| !all.iter().any(|r| r.id == c.id));
                if let Some(c) = gone {
                    names.push(format!("The role \u{201c}{}\u{201d}", c.name));
                }
                let chosen = match &role {
                    None => 0,
                    Some(c) => all.iter().position(|r| r.id == c.id).map_or(names.len() - 1, |i| i + 1),
                };
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                if let Some(i) = panes::pick(ui, k, "From your Discord server", &names, chosen) {
                    if i != chosen {
                        let new = (i > 0).then(|| all.get(i - 1).map(|r| ChosenRole { id: r.id.clone(), name: r.name.clone() })).flatten();
                        if i == 0 || new.is_some() {
                            state.pop = Some(Pop::Role(new));
                        }
                    }
                }
                if let Some(c) = gone {
                    panes::say(ui, k, 14.0, panes::AM, &format!("\u{201c}{}\u{201d} isn\u{2019}t a role you can pick in your server any more. Until you pick another, nobody gets in or loses approval because of a role.", c.name));
                }
                if let Some(c) = &role {
                    if all.iter().any(|r| r.id == c.id && r.self_assign) {
                        panes::say(ui, k, 14.0, panes::AM, &format!("People can give themselves \u{201c}{}\u{201d}, so they could let themselves in.", c.name));
                    }
                }
                panes::fade(ui, k, "If you change it, you first see who would lose their way in.");
            }
            other => {
                let words = role.as_ref().map_or_else(|| "Nobody, I let everyone in myself".to_owned(), |r| format!("Anyone with the role \u{201c}{}\u{201d}", r.name));
                Row::new(&words).sub("From your Discord server").sticker(Sticker::Lantern).show(ui, k);
                if let Some(Err(why)) = other {
                    panes::fade(ui, k, &format!("Can\u{2019}t list your roles: {why}"));
                }
            }
        }
        if app.signin.listing() {
            panes::loading(ui, k, "Asking the bot for your roles\u{2026}");
        } else if panes::lk(ui, k, "Refresh the roles").clicked() {
            acts.push(Act::Roles);
        }
        let mut must = saved.required;
        if panes::sw(ui, k, &mut must, "Everyone has to sign in with Discord", "Off: PCs you let in before still count").clicked() {
            acts.push(Act::MustSignIn(must));
        }
        if saved.required && !saved.is_set_up() {
            panes::say(ui, k, 14.0, panes::AM, "This counts once the client secret is saved: until then nobody can sign in.");
        }
    });
}

fn code(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, acts: &mut Vec<Act>) {
    panes::sec(ui, k, "Got a code from a friend?", "It\u{2019}s in their Settings", |ui| {
        let entered = panes::cmd(ui, k, &mut state.code, "Like 4f2a-9c01-b7de", "Let in");
        if entered && !state.code.trim().is_empty() && app.access.is_ok() {
            acts.push(Act::ApprovePc(state.code.trim().to_owned(), true));
        }
        // Not the PCs that are in because their person is.
        let by_account = |id: &str| data.accounts.of_device(id).and_then(|a| data.accounts.accounts.get(a)).is_some_and(|a| a.approved);
        let alone = data.access.ids.iter().filter(|id| !by_account(id)).count();
        // An unreadable list is not an empty one, and nothing can be added to it.
        let words = if app.access.is_ok() {
            format!("{} let in by their PC alone.", banada_ui::plural(alone, "PC"))
        } else {
            "A code can\u{2019}t be used until approved.json is fixed.".to_owned()
        };
        panes::fade(ui, k, &words);
    });
}

/// PCs nobody has named or let in: test copies, for instance.
#[allow(clippy::too_many_arguments)]
fn unnamed(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, people: &[Person], acts: &mut Vec<Act>) {
    let listed = |f: &Friend| people.iter().any(|p| p.pcs.contains(&usage_page::card_key(f)));
    // Those waiting are listed above, under Asking to come in.
    let strangers: Vec<&Friend> = data.strangers().into_iter().filter(|f| !listed(f)).collect();
    panes::sec(ui, k, "PCs without a name", "", |ui| {
        if strangers.is_empty() {
            panes::note(ui, k, "None.");
        }
        for f in &strangers {
            let card = usage_page::card_key(f);
            let name = pc_name(app, data, &card);
            let sub = format!("Seen {}", usage::format_ago(f.last_seen, data.now));
            Row::new(&name).sub(&sub).sticker(Sticker::Hut).show_with(ui, k, |ui| {
                if panes::button(ui, k, Btn::Quiet, Size::Usual, "More", &format!("More about {name}")).clicked() {
                    state.pop = Some(Pop::Pc(card.clone()));
                }
                let Some(id) = &f.id else { return };
                if panes::button(ui, k, Btn::Quiet, Size::Usual, "Hide", &format!("Hide {name}")).clicked() {
                    acts.push(Act::Hide(vec![id.clone()]));
                }
                let whose = format!("Whose is {name}?");
                if panes::button(ui, k, Btn::Line(panes::CY), Size::Usual, "Whose is it?", &whose).clicked() {
                    state.pop = Some(Pop::Claim(id.clone()));
                }
            });
        }
        let ids: Vec<String> = strangers.iter().filter_map(|f| f.id.clone()).collect();
        let hidden = app.hidden_pcs.len();
        panes::bt(ui, k, |ui| {
            if ids.len() > 1 && panes::lk_in(ui, k, panes::MUT, "Hide them all").clicked() {
                state.pop = Some(Pop::HideAll(ids.clone()));
            }
            if hidden > 0 && panes::lk(ui, k, &format!("Show {hidden} hidden ones")).clicked() {
                acts.push(Act::ShowHidden);
            }
        });
    });
}

fn own(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, acts: &mut Vec<Act>) {
    panes::sec(ui, k, "Your own PCs", "Always get in, and get new builds first", |ui| {
        let owner = match app.owner.owner() {
            Some(Ok(owner)) => owner,
            Some(Err(why)) => {
                panes::say(ui, k, 14.0, panes::ER, &format!("Can\u{2019}t read which PCs are yours: {why}"));
                return;
            }
            None => return,
        };
        if owner.pcs.is_empty() {
            panes::note(ui, k, "None picked yet.");
        }
        // The last one can't go while closed: nobody could get in.
        let may_remove = !owner.closed || owner.pcs.len() > 1;
        for id in &owner.pcs {
            let this = app.owner.this_pc() == Some(id);
            let seen = data.friends.iter().find(|f| f.id.as_ref() == Some(id));
            let name = match seen {
                Some(_) => pc_name(app, data, id),
                None if this => "This PC".to_owned(),
                None => "A PC that hasn\u{2019}t been seen lately".to_owned(),
            };
            let mut sub = seen.map_or_else(String::new, |f| format!("Seen {} \u{b7} ", usage::format_ago(f.last_seen, data.now)));
            sub.push_str(&format!("Code {}", public_code(id)));
            if this && seen.is_some() {
                sub.push_str(" \u{b7} this PC");
            }
            Row::new(&name).sub(&sub).sticker(Sticker::Hut).show_with(ui, k, |ui| {
                let called = format!("Remove {name} from your PCs");
                if may_remove && app.busy.is_none() && panes::button(ui, k, Btn::Quiet, Size::Usual, "Remove", &called).clicked() {
                    acts.push(Act::Owner(Press::Remove(id.clone())));
                }
                if seen.is_some() && panes::button(ui, k, Btn::Quiet, Size::Usual, "More", &format!("More about {name}")).clicked() {
                    state.pop = Some(Pop::Pc(id.clone()));
                }
            });
        }
        panes::bt(ui, k, |ui| {
            if let Some(id) = app.owner.this_pc().filter(|id| !owner.pcs.contains(*id)) {
                if panes::btn(ui, k, Btn::Line(panes::CY), "Add this PC").clicked() {
                    acts.push(Act::Owner(Press::Add(id.to_owned())));
                }
            }
            if panes::btn(ui, k, Btn::Quiet, "Add another PC").clicked() {
                state.pop = Some(Pop::AddPc);
            }
            if panes::btn(ui, k, Btn::Quiet, "Open a pretend friend\u{2026}").clicked() {
                acts.push(Act::Pretend);
            }
        });
    });
}

fn minecraft(app: &App, ui: &mut egui::Ui, k: K, acts: &mut Vec<Act>) {
    panes::sec(ui, k, "Minecraft", "", |ui| {
        let mc = &app.accounts.minecraft;
        let mut on = mc.on;
        let sub = "Once they give a Minecraft name. People you added yourself always stay";
        if panes::sw(ui, k, &mut on, "Put friends on the whitelist", sub).clicked() && (mc.server.is_some() || !on) {
            acts.push(Act::Person(Action::Minecraft(on)));
        }
        let folder = mc.server.as_ref().map_or_else(|| "Not chosen yet: the switch needs it".to_owned(), |d| d.display().to_string());
        Row::new("The server\u{2019}s folder").sub(&folder).sticker(Sticker::SnowFort).show_with(ui, k, |ui| {
            if panes::button(ui, k, Btn::Quiet, Size::Usual, "Change", "Change the server\u{2019}s folder").clicked() {
                acts.push(Act::Person(Action::ChooseServer));
            }
        });
        if let Some(problem) = &app.accounts.minecraft_problem {
            panes::say(ui, k, 14.0, panes::ER, problem);
        }
        panes::fade(ui, k, "Friends with your chosen role, or whom you approve, are added once they save their Minecraft name. Names you added by hand are never removed. Nothing proves a saved name is theirs, so clear a wrong one. Their buddies are listed there too, for a mod to show. Turning this off leaves everyone on the whitelist. Keep Whitelist on in the server\u{2019}s settings, or anyone can join.");
    });
}

fn blocked(app: &App, ui: &mut egui::Ui, k: K, data: &Data, acts: &mut Vec<Act>) {
    panes::sec(ui, k, "Blocked", "", |ui| {
        if let Err(e) = &app.blocked {
            panes::say(ui, k, 14.0, panes::ER, &format!("Can\u{2019}t change who is blocked: {e}. Fix or delete the file in the usage folder."));
            return;
        }
        let accounts: Vec<(&String, &str)> = data.accounts.accounts.iter().filter(|a| a.1.blocked).map(|(id, a)| (id, a.name())).collect();
        if accounts.is_empty() && data.blocked.ids.is_empty() && data.blocked.ips.is_empty() {
            panes::note(ui, k, "Nobody.");
        }
        let unblock = |ui: &mut egui::Ui, name: &str| panes::button(ui, k, Btn::Quiet, Size::Usual, "Unblock", &format!("Unblock {name}")).clicked();
        for (id, name) in accounts {
            Row::new(name).sub("All their PCs").sticker(Sticker::IceBlock2).show_with(ui, k, |ui| {
                if unblock(ui, name) {
                    acts.push(Act::Person(Action::Block(id.clone(), false)));
                }
            });
        }
        for id in &data.blocked.ids {
            let name = pc_name(app, data, id);
            Row::new(&name).sub(&format!("One PC, ID {}", public_code(id))).sticker(Sticker::IceBlock2).show_with(ui, k, |ui| {
                if unblock(ui, &name) {
                    acts.push(Act::Block(Who::Id(id.clone()), false));
                }
            });
        }
        for ip in &data.blocked.ips {
            Row::new(ip).sub("An internet address").sticker(Sticker::IceBlock2).show_with(ui, k, |ui| {
                if unblock(ui, ip) {
                    acts.push(Act::Block(Who::Ip(ip.clone()), false));
                }
            });
        }
    });
}

fn rest(ui: &mut egui::Ui, k: K, state: &mut FriendsUi) {
    panes::gap(ui, k, 12.0);
    panes::bt(ui, k, |ui| {
        if panes::lk_in(ui, k, panes::MUT, "Clear the visits log\u{2026}").clicked() {
            state.pop = Some(Pop::ClearLog);
        }
        if panes::lk_in(ui, k, panes::MUT, "People you left off the list").clicked() {
            state.pop = Some(Pop::LeftOff);
        }
    });
}
