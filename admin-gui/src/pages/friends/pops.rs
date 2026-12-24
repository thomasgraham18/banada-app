//! Friends' pop-ups: the questions before something dangerous, and the small
//! forms.

use banada_admin::{accounts::ChosenRole, block::Who, usage, usage::Friend};
use banada_core::{
    aura::{Aura, Charm, Colours, Motion, Shape},
    buddy::{Buddy, Glow, Species, Temper},
};
use banada_ui::{
    panes::{self, Btn, Cta, Row, K},
    sticker::Sticker,
};
use eframe::egui;

use crate::{
    accounts_card::Action,
    app::App,
    community_card::{self, Standing},
    files_card, help, usage_page,
};

use super::{
    friend::{self, pc_name},
    games,
    open_for::{self, Choice},
    Act, Data, FriendsUi, Key, Person,
};

/// The one pop-up that is open.
pub enum Pop {
    Help(Box<help::Do>, String),
    /// A whole person: their account, or their one PC.
    BlockPerson { key: Key, name: String, addresses: bool },
    BlockPc(String),
    /// One address, asked from a PC's details.
    Address { card: String, ip: String },
    TakeBack(Key),
    Write { id: String, name: String, standing: Standing, chosen: usize, words: String },
    Pc(String),
    Buddy { seed: String, now: Buddy, typed: Buddy, picked: bool },
    /// Sign somebody out on every PC: asked when there is more than one.
    SignOutAll { id: String, name: String, pcs: Vec<String> },
    /// Whose PC is this (an install id).
    Claim(String),
    ClearLog,
    Door(Choice),
    Role(Option<ChosenRole>),
    AddPc,
    DeleteFiles(Vec<String>, String),
    LeftOff,
    HideAll(Vec<String>),
    /// Everything that came with an Inbox item.
    Details(String),
    LetIn(games::LetIn),
    SameForAll,
}

impl Pop {
    pub fn block(p: &Person) -> Pop {
        Pop::BlockPerson { key: p.key.clone(), name: p.name.clone(), addresses: false }
    }

    pub fn write(id: &str, name: &str, standing: Standing, chosen: usize) -> Pop {
        let words = community_card::starters(name, standing)[chosen].1.clone();
        Pop::Write { id: id.to_owned(), name: name.to_owned(), standing, chosen, words }
    }
}

/// Buttons side by side, with room over them.
pub fn row(ui: &mut egui::Ui, k: K, body: impl FnOnce(&mut egui::Ui)) {
    panes::gap(ui, k, 14.0);
    panes::bt(ui, k, body);
}

/// A pop-up's last buttons: they stay in view while it scrolls.
pub fn last(ui: &mut egui::Ui, k: K, body: impl FnOnce(&mut egui::Ui)) {
    panes::gap(ui, k, 6.0);
    panes::foot(ui, k, |ui| {
        row(ui, k, body);
        // Room for their outline inside the pop-up's scroll.
        panes::gap(ui, k, 4.0);
    });
}

/// What blocking these addresses also does, seen from the person blocked:
/// their own PCs (`theirs`, by `card_key`) are never among the others shut out.
fn shut_out(friends: &[Friend], ips: &[String], theirs: &[String]) -> Vec<(String, String)> {
    let is_theirs = |f: &Friend| theirs.contains(&usage_page::card_key(f));
    ips.iter()
        .filter_map(|ip| {
            let own = friends.iter().find(|f| is_theirs(f) && f.places.iter().any(|p| &p.ip == ip))?;
            let mut seen: Vec<Friend> = friends.iter().filter(|f| !is_theirs(f)).cloned().collect();
            seen.push(own.clone());
            Some(usage_page::block_question(&Who::Ip(ip.clone()), own, &seen))
        })
        .collect()
}

/// "Not now" and what to do. `Some(true)`: do it; `Some(false)`: close.
fn answer(ui: &mut egui::Ui, k: K, yes: &str, danger: bool, ready: bool) -> Option<bool> {
    let mut answer = None;
    last(ui, k, |ui| {
        if panes::btn_big(ui, k, Btn::Quiet, "Not now").clicked() {
            answer = Some(false);
        }
        let pressed = match (danger, ready) {
            (true, true) => panes::btn_big(ui, k, Btn::Line(panes::ER), yes).clicked(),
            (true, false) => panes::btn_big(ui, k, Btn::Off, yes).clicked(),
            (false, _) => panes::cta(ui, k, Cta::Small, yes, ready).clicked(),
        };
        if pressed && ready {
            answer = Some(true);
        }
    });
    answer
}

fn close(ui: &mut egui::Ui, k: K) -> bool {
    let mut pressed = false;
    last(ui, k, |ui| pressed = panes::btn_big(ui, k, Btn::Quiet, "Close").clicked());
    pressed
}

/// A friend's Request help: connect (asked first), or put it away.
pub fn help_buttons(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, request: &banada_admin::help::Request, name: &str, acts: &mut Vec<Act>) {
    let asked = help::Asked::of(&app.help, request);
    if asked.error.is_some() || asked.connecting || !asked.new {
        panes::says(ui, k, "", &asked.words(request, name));
    }
    let (connect, password) = (asked.connect_label(), asked.password.cloned());
    let words = if asked.new { "Connect and help" } else { connect };
    let away = if asked.new { "Not now" } else { asked.remove_label() };
    row(ui, k, |ui| {
        if let Some(password) = password {
            if panes::cta(ui, k, Cta::Large, words, !app.help.busy()).clicked() {
                state.pop = Some(Pop::Help(Box::new(help::Do::Connect(request.clone(), password)), name.to_owned()));
            }
        }
        if !asked.connecting && panes::btn_big(ui, k, Btn::Quiet, away).clicked() {
            acts.push(Act::Help(Box::new(help::Do::Remove(request.clone()))));
        }
    });
}

pub fn show(app: &App, ctx: &egui::Context, state: &mut FriendsUi, data: &Data, people: &[Person], acts: &mut Vec<Act>) {
    let Some(pop) = state.pop.take() else { return };
    let k = panes::window_scale(ctx);
    let (title, color, wide) = head(app, data, &pop);
    let mut pop = pop;
    let mut done = false;
    let closed = panes::ask(ctx, k, &title, color, wide, |ui| {
        done = body(app, ui, k, state, data, people, &mut pop, acts).is_some();
    });
    // Unless the body opened another.
    if state.pop.is_none() && !closed && !done {
        state.pop = Some(pop);
    }
}

fn head(app: &App, data: &Data, pop: &Pop) -> (String, egui::Color32, bool) {
    let cy = |t: &str| (t.to_owned(), panes::CY, false);
    let er = |t: String| (t, panes::ER, false);
    match pop {
        Pop::Help(_, name) => cy(&format!("Help {name}")),
        Pop::BlockPerson { name, .. } => er(format!("Block {name}?")),
        Pop::BlockPc(id) => er(format!("Block {}?", pc_name(app, data, id))),
        Pop::Address { ip, .. } => er(format!("Block {}?", banada_admin::block::address_key(ip).unwrap_or_else(|| ip.clone()))),
        Pop::TakeBack(_) => er("Take it back?".to_owned()),
        Pop::Write { name, .. } => cy(&format!("Write to {name}")),
        Pop::Pc(key) => (pc_name(app, data, key), panes::CY, true),
        Pop::Buddy { .. } => ("Pick a buddy".to_owned(), panes::CY, false),
        Pop::SignOutAll { name, .. } => er(format!("Sign {name} out?")),
        Pop::Claim(_) => cy("Whose PC is this?"),
        Pop::ClearLog => er("Start the visits log again?".to_owned()),
        Pop::Door(Choice::OnlyMe) => er("Close Banada to friends?".to_owned()),
        Pop::Door(Choice::Anyone) => er("Let anyone in?".to_owned()),
        Pop::Door(Choice::Friends) => er("Open to friends?".to_owned()),
        Pop::Role(_) => cy("Change the role?"),
        Pop::AddPc => cy("Add one of your PCs"),
        Pop::DeleteFiles(..) => er("Delete these files?".to_owned()),
        Pop::LeftOff => cy("Left off the list"),
        Pop::HideAll(_) => cy("Hide them all?"),
        Pop::Details(_) => ("The whole story".to_owned(), panes::CY, true),
        Pop::LetIn(l) => cy(l.title()),
        Pop::SameForAll => cy("The same games for all?"),
    }
}

/// Draw the pop-up's inside. `Some`: it is done with; `None`: nothing was
/// pressed that closes it (so `?` on an answer keeps it open).
#[allow(clippy::too_many_arguments)]
fn body(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, people: &[Person], pop: &mut Pop, acts: &mut Vec<Act>) -> Option<()> {
    let say = |ui: &mut egui::Ui, words: &str| {
        panes::say(ui, k, 16.0, panes::TX, words);
    };
    match pop {
        Pop::Help(todo, name) => {
            say(ui, &format!("{name}\u{2019}s screen opens in RustDesk. They can press Stop at any moment, and closing the window ends it."));
            let yes = answer(ui, k, "Connect", false, !app.help.busy())?;
            if yes {
                acts.push(Act::Help(todo.clone()));
            }
            return Some(());
        }
        Pop::BlockPerson { key, name, addresses } => {
            let account = matches!(key, Key::Account(_));
            let theirs = people.iter().find(|p| &p.key == key).map(|p| p.pcs.clone()).unwrap_or_default();
            say(ui, if account {
                "The site refuses all their PCs everything, and they can\u{2019}t sign in on another one with this Discord account."
            } else if theirs.len() > 1 {
                "The site refuses these PCs everything: packs, updates, reports and help. If they delete Banada\u{2019}s data and install it again they get a new ID; block their address too to stop that."
            } else {
                "The site refuses this PC everything: packs, updates, reports and help. If they delete Banada\u{2019}s data and install it again they get a new ID; block their address too to stop that."
            });
            // The latest address of each of their PCs.
            let mut ips: Vec<String> = theirs.iter().filter_map(|id| Some(data.pc(id)?.places.first()?.ip.clone())).collect();
            ips.sort();
            ips.dedup();
            if !ips.is_empty() {
                panes::sw(ui, k, addresses, "Block their internet address too", "Shuts out everyone in their house");
                if *addresses {
                    for (title, text) in shut_out(data.friends, &ips, &theirs) {
                        panes::say(ui, k, 14.0, panes::AM, &format!("{title} {text}"));
                    }
                }
            }
            if answer(ui, k, &format!("Block {name}"), true, true)? {
                let account = match key {
                    Key::Account(id) => Some(id.clone()),
                    _ => None,
                };
                // An account takes its PCs with it.
                let pcs = if account.is_some() { Vec::new() } else { theirs.iter().filter_map(|id| data.pc(id)?.id.clone()).collect() };
                let ips = if *addresses { ips } else { Vec::new() };
                acts.push(Act::BlockThem { account, pcs, ips });
            }
            return Some(());
        }
        Pop::BlockPc(id) => {
            if let Some(f) = data.pc(id) {
                say(ui, &usage_page::block_question(&Who::Id(id.clone()), f, data.friends).1);
            }
            if answer(ui, k, "Block it", true, true)? {
                acts.push(Act::Block(Who::Id(id.clone()), true));
            }
            return Some(());
        }
        Pop::Address { card, ip } => {
            let who = Who::Ip(ip.clone());
            if let Some(f) = data.pc(card) {
                say(ui, &usage_page::block_question(&who, f, data.friends).1);
            }
            if answer(ui, k, "Block it", true, true)? {
                acts.push(Act::Block(who, true));
            }
            return Some(());
        }
        Pop::TakeBack(key) => {
            say(ui, "Packs and online things stop on all their PCs. Their buddy and shells are kept, and you can let them in again.");
            if answer(ui, k, "Take it back", true, true)? {
                match key {
                    Key::Account(id) => acts.push(Act::Person(Action::Unapprove(id.clone()))),
                    Key::Pc(card) => {
                        if let Some(id) = data.pc(card).and_then(|f| f.id.clone()) {
                            acts.push(Act::ApprovePc(id, false));
                        }
                    }
                    Key::Member(_) => {}
                }
            }
            return Some(());
        }
        Pop::Write { id, name, standing, chosen, words } => {
            panes::lab(ui, k, "What about");
            let starters = community_card::starters(name, *standing);
            if let Some(i) = panes::seg(ui, k, &[starters[0].0, starters[1].0], *chosen) {
                (*chosen, *words) = (i, starters[i].1.clone());
            }
            panes::area(ui, k, "You can change it", words, "", 5);
            panes::fade(ui, k, "Copies it and opens their Discord profile. Paste it to them there.");
            if let Some(t) = data.community.messaged.get(id) {
                panes::fade(ui, k, &format!("Last copied {}.", usage::format_ago(*t, data.now)));
            }
            if answer(ui, k, "Copy and open Discord", false, !words.trim().is_empty())? {
                acts.push(Act::Write(id.clone(), words.trim().to_owned()));
                return Some(());
            }
            return Some(());
        }
        Pop::Pc(key) => {
            if friend::pc_details(app, ui, k, state, data, key, acts) {
                return Some(());
            }
        }
        Pop::Buddy { seed, now, typed, picked } => {
            buddy_form(ui, k, seed, typed);
            panes::fade(ui, k, "Goes out with the pack list. Its name, days and hats stay.");
            let ready = app.busy.is_none();
            let mut done = false;
            last(ui, k, |ui| {
                if panes::btn_big(ui, k, Btn::Quiet, "Not now").clicked() {
                    done = true;
                }
                if *picked && panes::btn_big(ui, k, if ready { Btn::Quiet } else { Btn::Off }, "Back to their own").clicked() {
                    acts.push(Act::PickBuddy(seed.clone(), None));
                    done = true;
                }
                if panes::cta(ui, k, Cta::Small, "Send this buddy", ready && typed != now).clicked() {
                    acts.push(Act::PickBuddy(seed.clone(), Some(*typed)));
                    done = true;
                }
            });
            if done {
                return Some(());
            }
        }
        Pop::SignOutAll { id, pcs, .. } => {
            let all = match pcs.len() {
                2 => "both PCs".to_owned(),
                n => format!("all {n} PCs"),
            };
            say(ui, &format!("This signs them out on {all}. They sign in with Discord again to go on. To sign out only one, use More beside it."));
            if answer(ui, k, "Sign out all", true, true)? {
                acts.push(Act::SignOutAll(id.clone(), pcs.clone()));
            }
            return Some(());
        }
        Pop::Claim(id) => {
            // Only someone who never signed in can have a PC linked to them:
            // a signed-in PC is already its account's.
            let members: Vec<_> = data.community.members.iter().filter(|m| !data.accounts.accounts.contains_key(&m.id)).collect();
            if members.is_empty() {
                panes::note(ui, k, "Nobody in your Discord server is left to give it to. Name it instead.");
            }
            for m in members {
                if Row::new(&m.name).clickable().show(ui, k).clicked() {
                    use community_card::Action::Link;
                    acts.push(Act::Person(Action::Community(Link(m.id.clone(), id.clone()))));
                    return Some(());
                }
            }
            let now = data.pc(id).and_then(|f| f.name.clone()).unwrap_or_default();
            let mut name = state.name.as_ref().filter(|d| d.0 == Key::Pc(id.clone())).map_or_else(|| now.clone(), |d| d.1.clone());
            if panes::field(ui, k, "Or give it a name", &mut name, "e.g. Alex").changed() {
                state.name = Some((Key::Pc(id.clone()), name.clone()));
            }
            if answer(ui, k, "Save name", false, !name.trim().is_empty() && name.trim() != now)? {
                acts.push(Act::NamePc(id.clone(), name.trim().to_owned()));
                state.name = None;
            }
            return Some(());
        }
        Pop::ClearLog => {
            say(ui, "Every visit, download and outcome is cleared (failed installs leave the Inbox too), and the list starts again from the next request. Friends\u{2019} names, approved and blocked PCs and reports stay. A copy of the old log is kept in a cleared-<date> folder inside usage\\.");
            if answer(ui, k, "Clear it", true, true)? {
                acts.push(Act::ClearLog);
            }
            return Some(());
        }
        Pop::Door(to) => {
            let owner = app.owner.owner().and_then(Result::ok);
            let closed = owner.is_some_and(|o| o.closed);
            let access_on = app.access.as_ref().is_ok_and(|a| a.on);
            let approved = app.access.as_ref().map_or(0, |a| a.ids.len());
            match to {
                Choice::OnlyMe => {
                    let lately = people.iter().filter(|p| p.lately && !p.you).count();
                    if lately > 0 {
                        say(ui, &format!("{} on now. They see your message, and packs and online things pause.", banada_ui::plural(lately, "friend")));
                    } else {
                        say(ui, "Friends see your message, and packs and online things pause.");
                    }
                    panes::fade(ui, k, "Nothing is lost. Approvals, buddies, shells and saves stay, and your own PCs keep working.");
                }
                Choice::Anyone => {
                    say(ui, "Anyone who knows the address could get every pack.");
                    if app.signin.saved().must_sign_in() {
                        panes::fade(ui, k, "Playing online still needs a Discord sign-in, since that switch stays on.");
                    }
                }
                Choice::Friends => {
                    say(ui, "Only people you let in get packs and play online.");
                    if approved == 0 {
                        panes::say(ui, k, 15.0, panes::AM, "Nobody is approved yet: this would lock everyone out.");
                    }
                }
            }
            if *to == Choice::OnlyMe {
                panes::area(ui, k, "What friends read while it\u{2019}s closed", &mut state.message, "", 2);
            }
            let yes = match to {
                Choice::OnlyMe => "Close it",
                Choice::Anyone => "Let anyone in",
                Choice::Friends => "Open to friends",
            };
            if answer(ui, k, yes, *to != Choice::Friends, app.busy.is_none())? {
                acts.push(Act::Door(open_for::steps(*to, closed, access_on)));
            }
            return Some(());
        }
        Pop::Role(new) => {
            let all = banada_admin::accounts::Accounts::read(&app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site())).unwrap_or_default());
            match all {
                Ok(all) => {
                    let words = crate::signin_card::change_words(&all, app.signin.saved().role.as_ref(), new.as_ref());
                    for line in &words {
                        panes::say(ui, k, 15.0, panes::AM, line);
                    }
                    if words.is_empty() {
                        say(ui, "Nobody loses their way in.");
                    }
                }
                Err(why) => {
                    panes::say(ui, k, 15.0, panes::AM, &format!("Can\u{2019}t show who this affects: {why}"));
                }
            }
            if answer(ui, k, "Change it", false, true)? {
                acts.push(Act::Role(new.clone()));
            }
            return Some(());
        }
        Pop::AddPc => {
            let owner = app.owner.owner().and_then(Result::ok);
            let mine = |id: &str| owner.is_some_and(|o| o.pcs.contains(id));
            let this = app.owner.this_pc().filter(|id| !mine(id));
            let mut ids: Vec<String> = this.into_iter().map(str::to_owned).collect();
            ids.extend(data.friends.iter().filter_map(|f| f.id.clone()).filter(|id| !mine(id) && Some(id.as_str()) != this));
            for id in &ids {
                let name = pc_name(app, data, id);
                let seen = data.pc(id).map(|f| format!("Seen {}", usage::format_ago(f.last_seen, data.now)));
                let sub = if Some(id.as_str()) == this { "This PC".to_owned() } else { seen.unwrap_or_default() };
                let called = format!("{name} is mine");
                let mut pressed = false;
                Row::new(&name).sub(&sub).sticker(Sticker::Hut).show_with(ui, k, |ui| {
                    pressed = panes::button(ui, k, Btn::Line(panes::CY), panes::Size::Usual, "This is mine", &called).clicked();
                });
                if pressed {
                    acts.push(Act::Owner(crate::owner_card::Press::Add(id.clone())));
                    return Some(());
                }
            }
            panes::fade(ui, k, "Not here? Open Banada on it once.");
            if close(ui, k) {
                return Some(());
            }
        }
        Pop::DeleteFiles(which, words) => {
            say(ui, words);
            if answer(ui, k, "Delete for good", true, app.inbox.files.working.is_none())? {
                acts.push(Act::Files(files_card::Act::Delete(which.clone())));
            }
            return Some(());
        }
        Pop::LeftOff => {
            let gone: Vec<_> = data.community.members.iter().filter(|m| data.community.left_out.contains(&m.id)).collect();
            if gone.is_empty() {
                panes::note(ui, k, "Nobody is left off.");
            }
            for m in gone {
                Row::new(&m.name).show_with(ui, k, |ui| {
                    if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "Bring back", &format!("Bring back {}", m.name)).clicked() {
                        use community_card::Action::LeaveOut;
                        acts.push(Act::Person(Action::Community(LeaveOut(m.id.clone(), false))));
                    }
                });
            }
            if close(ui, k) {
                return Some(());
            }
        }
        Pop::HideAll(ids) => {
            say(ui, &format!("Hide {}? Nothing is deleted. A friend still waiting to be let in is among them if you haven\u{2019}t named them.", ids.len()));
            if answer(ui, k, "Yes, hide them", false, true)? {
                acts.push(Act::Hide(ids.clone()));
            }
            return Some(());
        }
        Pop::Details(key) => {
            super::inbox::details(app, ui, k, data, key);
            if close(ui, k) {
                return Some(());
            }
        }
        Pop::LetIn(form) => {
            if games::let_in_form(app, ui, k, form, acts) {
                return Some(());
            }
        }
        Pop::SameForAll => {
            say(ui, "Takes back every tester and early pass, so everyone has the same open games. Shells, trophies and saves stay.");
            if answer(ui, k, "Same for all", false, true)? {
                if let Ok(choice) = &app.open_games {
                    let mut next = choice.clone();
                    next.end_extras();
                    acts.push(Act::Games(next));
                }
            }
            return Some(());
        }
    }
    None
}

fn buddy_form(ui: &mut egui::Ui, k: K, seed: &str, b: &mut Buddy) {
    fn choose<T: Copy + PartialEq>(ui: &mut egui::Ui, k: K, label: &str, value: &mut T, all: &[T], name: impl Fn(T) -> &'static str) {
        let names: Vec<&str> = all.iter().map(|o| name(*o)).collect();
        let chosen = all.iter().position(|o| o == value).unwrap_or(0);
        if let Some(i) = panes::pick(ui, k, label, &names, chosen) {
            *value = all[i];
        }
    }
    panes::split(ui, k, 2, 14.0, |ui, side| {
        if side == 0 {
            choose(ui, k, "Animal", &mut b.species, Species::ALL, Species::label);
            choose(ui, k, "Glow", &mut b.glow, Glow::ALL, |g| g.label());
            choose(ui, k, "Accent", &mut b.accent, Glow::ALL, |g| g.label());
            choose(ui, k, "Temper", &mut b.temper, Temper::ALL, Temper::label);
        } else {
            let mut shape = b.aura.map(|a| a.shape);
            let shapes: Vec<_> = std::iter::once(None).chain(Shape::ALL.iter().copied().map(Some)).collect();
            choose(ui, k, "Aura", &mut shape, &shapes, |s| s.map_or("Their own aura", Shape::label));
            // Its waves and lean stay those of their id, so it is still one of
            // a kind.
            b.aura = shape.map(|shape| Aura { shape, ..b.aura.unwrap_or_else(|| Aura::of(seed)) }.tidy());
            if let Some(aura) = &mut b.aura {
                choose(ui, k, "Colours", &mut aura.colours, Colours::ALL, Colours::label);
                choose(ui, k, "Motion", &mut aura.motion, Motion::ALL, Motion::label);
                choose(ui, k, "Charm", &mut aura.charm, Charm::ALL, Charm::label);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_admin::usage::Place;

    #[test]
    fn blocking_an_address_names_the_housemates_and_never_the_one_blocked() {
        let pc = |id: char, name: &str, ip: &str| Friend {
            id: Some(id.to_string().repeat(32)),
            name: Some(name.to_owned()),
            places: vec![Place { ip: ip.to_owned(), ..Place::default() }],
            ..Friend::default()
        };
        // The housemate comes first in the log: the question is still Sam's.
        let friends = [pc('a', "Alex", "203.0.113.5"), pc('b', "Sam", "203.0.113.5"), pc('c', "Sam laptop", "203.0.113.5")];
        let theirs = ["b".repeat(32), "c".repeat(32)];
        let said = shut_out(&friends, &["203.0.113.5".to_owned()], &theirs);
        assert_eq!(said.len(), 1);
        assert!(said[0].1.contains("That also shuts out: Alex."), "{}", said[0].1);
        assert!(!said[0].1.contains("Sam"), "{}", said[0].1);
    }
}
