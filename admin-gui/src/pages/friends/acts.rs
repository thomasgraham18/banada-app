//! What the tabs ask for, done with the functions the old pages called, with
//! the same arguments. Nothing here writes a file of its own.

use std::path::Path;

use banada_admin::{accounts::{self, ChosenRole}, block::Who, desk, help_history, open_games, usage};
use banada_core::{buddy::Buddy, remote_help::clean_note};
use eframe::egui;

use crate::{
    accounts_card::{self, Action},
    app::{App, Screen},
    community_card,
    files_card,
    help,
    owner_card::{self, Press},
    signin_card, usage_page,
};

use super::{open_for::Step, FriendsTab};

pub enum Act {
    Tab(FriendsTab),
    InboxTab(crate::inbox_page::Tab),
    /// Read everything again.
    Refresh,
    Person(Action),
    /// Block a whole account, or these PCs, and these addresses too.
    BlockThem { account: Option<String>, pcs: Vec<String>, ips: Vec<String> },
    /// Approve every one of these PCs (install ids).
    LetInPcs(Vec<String>),
    /// Sign an account out on these PCs.
    SignOutAll(String, Vec<String>),
    /// Approve (or not) the PC a code or an id means.
    ApprovePc(String, bool),
    Block(Who, bool),
    NamePc(String, String),
    Hide(Vec<String>),
    ShowHidden,
    ClearLog,
    /// Put words on the clipboard and say so.
    Copy(String, &'static str),
    PickBuddy(String, Option<Buddy>),
    /// "Open for": the steps of one choice, in order.
    Door(Vec<Step>),
    Owner(Press),
    Role(Option<ChosenRole>),
    MustSignIn(bool),
    Roles,
    Gift(String),
    Pretend,
    /// Open their card on Everyone (an install id).
    Card(String),
    /// Their log on the Inbox.
    Log(String),
    Help(Box<help::Do>),
    Files(files_card::Act),
    Collect(bool),
    Done(String, bool),
    Note(String, String, String),
    Games(open_games::Choice),
    /// Words copied for somebody: note it and open their Discord profile.
    Write(String, String),
}

pub fn run(app: &mut App, ctx: &egui::Context, act: Act) {
    let Some((root, dir)) = app.ws.as_ref().map(|ws| (ws.root.clone(), usage::dir_for_site(&ws.site()))) else { return };
    match act {
        Act::Tab(tab) => app.go_to(Screen::Friends, crate::pages::Tab::Friends(tab)),
        Act::InboxTab(tab) => app.inbox.tab = Some(tab),
        Act::Refresh => {
            app.usage = None;
            app.inbox.look_again();
            signin_card::list_roles(&mut app.signin, &root, ctx.clone());
        }
        Act::Person(action) => {
            if accounts_card::apply(app, action) {
                app.usage = None;
            }
        }
        Act::BlockThem { account, pcs, ips } => {
            app.status = Some(match block_them(&dir, account.as_deref(), &pcs, &ips) {
                Ok(()) if account.is_some() => ("Blocked, with all their PCs.".to_owned(), false),
                Ok(()) => ("Blocked. The site refuses them from now on.".to_owned(), false),
                Err(why) => (why, true),
            });
            app.usage = None;
        }
        Act::LetInPcs(pcs) => {
            for id in pcs {
                // Stop at the first that fails, so that its error stays.
                if !usage_page::approve(app, &id, true) {
                    break;
                }
            }
        }
        Act::SignOutAll(id, pcs) => {
            for pc in pcs {
                if !accounts_card::apply(app, Action::SignOut(id.clone(), pc)) {
                    break;
                }
            }
            app.usage = None;
        }
        Act::ApprovePc(text, yes) => {
            if usage_page::approve(app, &text, yes) && app.friends.code.trim() == text {
                app.friends.code.clear();
            }
        }
        Act::Block(who, yes) => usage_page::block(app, &who, yes),
        Act::NamePc(id, name) => usage_page::name_pc(app, &id, &name),
        Act::Hide(ids) => usage_page::set_hidden(app, |hidden| hidden.extend(ids)),
        Act::ShowHidden => usage_page::set_hidden(app, |hidden| hidden.clear()),
        Act::ClearLog => usage_page::clear_log(app),
        Act::Copy(text, said) => {
            ctx.copy_text(text);
            app.status = Some((said.to_owned(), false));
        }
        Act::PickBuddy(id, buddy) => crate::server_page::pick_buddy(app, &id, buddy),
        Act::Door(steps) => {
            for step in steps {
                match step {
                    // A switch that couldn't be saved stops here: never open
                    // to the wrong people.
                    Step::Access(on) => {
                        if !usage_page::set_access(app, on) {
                            break;
                        }
                    }
                    Step::Close => owner_card::act(app, Press::Close),
                    Step::Open => owner_card::act(app, Press::Open),
                }
            }
        }
        Act::Owner(press) => {
            owner_card::act(app, press);
            // Whose PCs are the owner's decides who is known.
            app.usage = None;
        }
        Act::Role(role) => {
            let saved = signin_card::change(&mut app.signin, &root, |s| s.role = role.clone());
            app.status = Some(match saved {
                Ok(()) => ("Saved the role.".to_owned(), false),
                Err(e) => (e, true),
            });
        }
        Act::MustSignIn(yes) => {
            if let Err(e) = signin_card::change(&mut app.signin, &root, |s| s.required = yes) {
                app.status = Some((e, true));
            }
        }
        Act::Roles => signin_card::list_roles(&mut app.signin, &root, ctx.clone()),
        Act::Gift(key) => {
            app.go(Screen::Buddies);
            app.buddies_ui.pick_friend(&key);
        }
        Act::Pretend => {
            app.go(Screen::Buddies);
            app.buddies_ui.pick_pretend();
        }
        Act::Card(id) => {
            app.go_to(Screen::Friends, crate::pages::Tab::Friends(FriendsTab::Everyone));
            app.usage_focus = Some(id);
        }
        Act::Log(id) => {
            app.go_to(Screen::Friends, crate::pages::Tab::Friends(FriendsTab::Inbox));
            app.inbox.tab = Some(crate::inbox_page::Tab::Logs);
            app.friends.log.pick(&id);
        }
        Act::Help(todo) => help::perform(app, ctx, *todo),
        Act::Files(todo) => files_card::perform(app, todo),
        Act::Collect(yes) => match banada_admin::diag::set_collecting(&dir, yes) {
            Ok(()) => {
                app.inbox.logs.collecting = yes;
                app.inbox.changed();
            }
            Err(e) => app.status = Some((format!("Couldn't save that: {e}"), true)),
        },
        Act::Done(key, done) => match desk::set_done(&dir, &key, done, usage::now_secs()) {
            Ok(()) => {
                // Show it now; the next read confirms it.
                if let Some(item) = app.inbox.items.iter_mut().find(|i| i.key == key) {
                    item.state = if done { desk::State::Done } else { desk::State::Open };
                }
                app.inbox.changed();
            }
            Err(e) => app.status = Some((format!("Couldn't save that: {e}"), true)),
        },
        Act::Note(id, session, note) => match help_history::set_note(&dir, &id, &session, &note) {
            Ok(()) => {
                if let Some(p) = app.inbox.past.iter_mut().find(|p| p.id == id && p.session.id == session) {
                    p.session.note = clean_note(&note);
                }
                app.inbox.drafts.remove(&(id, session));
                app.inbox.changed();
                app.status = Some(("Note saved. They see it on their Activity page.".to_owned(), false));
            }
            Err(e) => app.status = Some((format!("Couldn't save that: {e}"), true)),
        },
        Act::Games(choice) => match choice.save(&dir) {
            Ok(()) => app.open_games = Ok(choice),
            Err(e) => app.status = Some((format!("Couldn't save the games: {e}"), true)),
        },
        Act::Write(id, words) => {
            ctx.copy_text(words);
            community_card::open_profile(ctx, &id);
            if community_card::apply(app, &community_card::Action::Messaged(id)) {
                app.usage = None;
            }
        }
    }
}

/// Block an account (or single PCs), then these addresses. When the account or
/// a PC can't be blocked nothing more is done; an address that can't be is
/// named, and the others are still blocked.
fn block_them(dir: &Path, account: Option<&str>, pcs: &[String], ips: &[String]) -> Result<(), String> {
    if let Some(id) = account {
        accounts::set_blocked(dir, id, true).map_err(|e| format!("Couldn't block them: {e}. No address was blocked either."))?;
    }
    for id in pcs {
        usage_page::set_blocked(dir, &Who::Id(id.clone()), true)
            .map_err(|e| format!("Couldn't block their PC: {e}. No address was blocked either."))?;
    }
    let failed: Vec<String> = ips
        .iter()
        .filter_map(|ip| usage_page::set_blocked(dir, &Who::Ip(ip.clone()), true).err().map(|e| format!("{ip} ({e})")))
        .collect();
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("Blocked them, but couldn't block the address {}.", failed.join(" or ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_admin::{accounts::{sign_in, Profile}, block::Blocked};

    #[test]
    fn a_block_that_fails_stops_and_a_failed_address_is_named() {
        let dir = std::env::temp_dir().join(format!("banada-friends-block-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pc = "a".repeat(32);
        let sam = Profile { id: "1000001".into(), username: "sam".into(), ..Profile::default() };
        sign_in(&dir, &pc, &sam, None, None, usage::now_secs()).unwrap();
        let ips = vec!["not-an-address".to_owned(), "203.0.113.5".to_owned()];
        // No such account: the addresses are left alone.
        let why = block_them(&dir, Some("999"), &[], &ips).unwrap_err();
        assert!(why.starts_with("Couldn't block them"), "{why}");
        assert!(Blocked::read(&dir).unwrap().ips.is_empty());
        let why = block_them(&dir, Some("1000001"), &[], &ips).unwrap_err();
        assert!(why.contains("not-an-address") && !why.contains("203.0.113.5"), "{why}");
        let blocked = Blocked::read(&dir).unwrap();
        assert!(blocked.ids.contains(&pc) && blocked.ips.contains("203.0.113.5"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
