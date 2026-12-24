//! The Friends page: which friends use Banada and what they fetched, read from
//! the usage log the server writes (`usage\` beside `site\`). Because it
//! reads the files, it also shows what a separately running server logged.

use banada_admin::{
    access::Access,
    accounts::{self, Account},
    hidden,
    open_games,
    private,
    block::{address_key, Blocked, Who},
    buddies,
    usage::{self, Friend},
};
use banada_core::{
    aura::{Aura, Charm, Colours, Motion, Shape},
    buddy::{pick_key, Buddy, Glow, Picks, Species, Temper},
    identity::{public_code, read_code},
};
use std::collections::BTreeSet;

use banada_ui::{
    self as kit, neon,
    buddy::{paint_buddy, Dressed},
    sprite::Pose,
};
use eframe::egui::{self, vec2, Align, Layout, RichText, Sense};

use crate::{
    app::App,
    layout,
    theme::*,
};

/// The views under the access card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    People,
    Pcs,
}

/// A "Block" that was pressed and not yet confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmBlock {
    who: Who,
    /// The card it was pressed on (`card_key`); the question is asked there.
    card: String,
}

/// What a card did about blocking, applied after drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
enum BlockAction {
    /// "Block": ask first.
    Ask(ConfirmBlock),
    Cancel,
    /// Confirmed "Block it" (true), or "Unblock" (false).
    Set(Who, bool),
}

/// Blocking as the cards need it.
struct Blocking<'a> {
    list: &'a Blocked,
    asking: Option<&'a ConfirmBlock>,
    action: Option<BlockAction>,
}

/// Read who uses Banada and who may: the log, access, blocks, buddies and
/// people. A handful of small files.
pub fn load(app: &mut App) {
    let (friends, access, blocked) = match &app.ws {
        Some(ws) => {
            let dir = usage::dir_for_site(&ws.site());
            (usage::summarize(&dir), Access::read(&dir), Blocked::read(&dir))
        }
        None => (Vec::new(), Ok(Access::default()), Ok(Blocked::default())),
    };
    app.usage = Some(friends);
    app.buddies = app.ws.as_ref().map(|ws| buddies::kept(&usage::dir_for_site(&ws.site()))).unwrap_or_default();
    app.access = access;
    app.blocked = blocked;
    crate::accounts_card::load(app);
    let dir = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site()));
    app.open_games = dir.as_ref().map_or_else(|| Ok(Default::default()), |dir| open_games::Choice::read(dir));
    app.own_pcs = dir.and_then(|dir| private::Owner::read(&dir).ok()).is_some_and(|o| !o.pcs.is_empty());
    sort_out(app);
}

/// Which PCs are somebody the owner knows, and leave out the ones he hid.
/// One he has since named or let in shows again.
fn sort_out(app: &mut App) {
    let Some(dir) = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site())) else { return };
    let owners = private::Owner::read(&dir).map(|o| o.pcs).unwrap_or_default();
    let access = app.access.as_ref().ok();
    let blocked = app.blocked.as_ref().ok();
    let friends = app.usage.take().unwrap_or_default();
    app.known_pcs = friends
        .iter()
        .filter_map(|f| {
            let id = f.id.as_ref()?;
            let known = f.name.is_some()
                || owners.contains(id)
                || access.is_some_and(|a| a.is_approved(id))
                || blocked.is_some_and(|b| b.ids.contains(id))
                || app.accounts.account_of(id).is_some();
            known.then(|| id.clone())
        })
        .collect();
    app.hidden_pcs = hidden::load(&dir);
    app.hidden_pcs.retain(|id| !app.known_pcs.contains(id));
    let mut friends = friends;
    friends.retain(|f| f.id.as_ref().is_none_or(|id| !app.hidden_pcs.contains(id)));
    app.usage = Some(friends);
}

/// Change who is hidden and read the lists again.
fn set_hidden(app: &mut App, change: impl FnOnce(&mut BTreeSet<String>)) {
    let Some(dir) = app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site())) else { return };
    let mut ids = hidden::load(&dir);
    change(&mut ids);
    match hidden::save(&dir, &ids) {
        Ok(()) => load(app),
        Err(e) => app.status = Some((format!("Couldn't save that: {e}"), true)),
    }
}

/// What was pressed about test copies.
enum Hide {
    Ask,
    Cancel,
    These(Vec<String>),
    ShowAll,
}

/// The line above the PCs: hide the ones that are nobody he knows, or show
/// the hidden ones again.
fn hide_line(ui: &mut egui::Ui, strangers: &[String], hidden: usize, asking: bool) -> Option<Hide> {
    let mut press = None;
    let muted = |words: String| RichText::new(words).color(kit::pal::muted());
    if asking && !strangers.is_empty() {
        ui.label(
            RichText::new(format!(
                "Hide {}? Nothing is deleted. A friend still waiting to be let in is among them if you haven't named them.",
                strangers.len()
            ))
            .color(kit::pal::amber()),
        );
        ui.horizontal(|ui| {
            if kit::small_button(ui, "Yes, hide them", true) {
                press = Some(Hide::These(strangers.to_vec()));
            }
            if kit::small_button(ui, "Cancel", true) {
                press = Some(Hide::Cancel);
            }
        });
    } else if !strangers.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(muted(format!("{} you never named or let in (test copies, for instance).", pcs(strangers.len()))));
            if kit::link(ui, "Hide them", ACCENT, true) {
                press = Some(Hide::Ask);
            }
        });
    }
    if hidden > 0 {
        ui.horizontal_wrapped(|ui| {
            ui.label(muted(format!("{hidden} hidden.")));
            if kit::link(ui, "Show them again", ACCENT, true) {
                press = Some(Hide::ShowAll);
            }
        });
    }
    if press.is_some() || !strangers.is_empty() || hidden > 0 {
        ui.add_space(8.0);
    }
    press
}

fn pcs(n: usize) -> String {
    if n == 1 { "1 PC".to_owned() } else { format!("{n} PCs") }
}

/// PCs that were refused and are neither approved nor blocked, while access
/// control is on: somebody waiting to be let in.
pub fn waiting_pcs(app: &App) -> usize {
    let (Ok(access), Ok(blocked)) = (&app.access, &app.blocked) else { return 0 };
    if !access.on {
        return 0;
    }
    app.usage
        .iter()
        .flatten()
        .filter(|f| f.refused.is_some() && f.id.as_deref().is_some_and(|id| !access.is_approved(id) && !blocked.ids.contains(id)))
        .count()
}

/// Which of the Friends tabs this page stands in for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Everyone,
    Games,
    Door,
}

pub fn draw(app: &mut App, ui: &mut egui::Ui, view: View) {
    // Loaded when the page opens and on Refresh.
    if app.usage.is_none() {
        load(app);
    }
    if app.site.is_none() {
        app.site = Some(crate::server_page::SiteUi::load(app));
    }
    let picks = app.site.as_ref().map(|s| s.saved.buddies.clone()).unwrap_or_default();
    // (install id, the buddy or its own again) once a pick is confirmed.
    let mut pick: Option<(String, Option<Buddy>)> = None;
    let can_send = app.busy.is_none();
    let mut refresh = false;
    // "Clear log" pressed, and the confirmation's answer.
    let mut ask_clear = false;
    let mut clear: Option<bool> = None;
    let confirm_clear = app.confirm_clear;
    // (install id, name) when "Save name" is pressed.
    let mut rename: Option<(String, String)> = None;
    let people = &mut app.accounts;
    let mut person: Option<crate::accounts_card::Action> = None;
    let roles = match &app.ws {
        Some(ws) if view == View::Games => crate::signin_card::server_roles(&mut app.signin, &ws.root, &app.egui),
        _ => Vec::new(),
    };
    let (games_now, own_pcs) = (&app.open_games, app.own_pcs);
    let mut games: Option<open_games::Choice> = None;
    let friends: &[Friend] = app.usage.as_deref().unwrap_or(&[]);
    let theirs = &app.buddies;
    let names = &mut app.usage_names;
    let picking = &mut app.buddy_pick;
    let mut copy_id: Option<String> = None;
    // Access control changes, applied after drawing.
    let mut turn_on: Option<bool> = None;
    let mut approve: Option<(String, bool)> = None;
    // Shown as closed with nobody approved when the file couldn't be read,
    // which is also how the server treats it.
    let closed = Access { on: true, ..Access::default() };
    let (access, access_error) = match &app.access {
        Ok(a) => (a, None),
        Err(e) => (&closed, Some(e.as_str())),
    };
    let nobody = Blocked::default();
    let (blocked, blocked_error) = match &app.blocked {
        Ok(b) => (b, None),
        Err(e) => (&nobody, Some(e.as_str())),
    };
    let mut blocking = Blocking { list: blocked, asking: app.confirm_block.as_ref(), action: None };
    let code = &mut app.approve_code;
    // A friend picked on Today: opened, once.
    let focus = app.usage_focus.take();
    if let Some(id) = &focus {
        app.usage_tab = Tab::Pcs;
        app.usage_selected = Some(id.clone());
    }
    let strangers: Vec<String> = friends
        .iter()
        .filter_map(|f| f.id.clone())
        .filter(|id| !app.known_pcs.contains(id))
        .collect();
    let (hidden_count, asking_hide) = (app.hidden_pcs.len(), app.hide_asking);
    let mut hide = None;
    let tab = &mut app.usage_tab;
    let selected = &mut app.usage_selected;
    let status = (app.progress.clone(), app.status.clone(), app.busy.clone());
    // Somebody waiting comes first, in the list and as the one opened.
    let waits = |f: &Friend| f.refused.is_some() && f.id.as_deref().is_some_and(|id| !access.is_approved(id) && !blocked.ids.contains(id));
    let mut order: Vec<&Friend> = friends.iter().collect();
    order.sort_by_key(|f| !waits(f));
    let mut picked_another = false;

    layout::page(ui, "usage", |ui| {
        let (title, line) = match view {
            View::Everyone => ("Friends", "Who uses Banada."),
            View::Games => ("Games", "Which games are open."),
            View::Door => ("Who gets in", "Who may get packs, and who is blocked."),
        };
        (refresh, ask_clear) = layout::header(ui, title, line, |ui| {
            let refresh = outline_button(ui, "Refresh", true);
            (refresh, outline_button(ui, "Clear log", !confirm_clear))
        });
        crate::mods_page::status_line(ui, &status.0, &status.1, &status.2);
        if confirm_clear {
            layout::card_lined(ui, kit::pal::amber(), "Clear the usage log?", |_| (), |ui| {
                ui.label(
                    RichText::new(
                        "Every visit, download and outcome is cleared (failed installs leave the Inbox too), and \
                         the list starts again from the next request. Friends' names, approved and blocked PCs and \
                         reports stay. A copy of the old log is kept in a cleared-<date> folder inside usage\\.",
                    )
                    .color(kit::pal::text_body()),
                );
                ui.horizontal(|ui| {
                    if outline_button(ui, "Clear it", true) {
                        clear = Some(true);
                    }
                    if outline_button(ui, "Cancel", true) {
                        clear = Some(false);
                    }
                });
            });
            ui.add_space(kit::BOARD_GAP);
        }
        if let Some(e) = blocked_error {
            ui.label(RichText::new(format!("Can't change who is blocked: {e}.")).color(kit::pal::error()));
        }
        match view {
            View::Games => {
                games = crate::games_card::show(ui, games_now, &people.friends(), &roles, own_pcs);
                return;
            }
            View::Door => {
                neon::columns(ui, &[neon::column(1.0, 0), neon::column(1.0, 1)], |ui, column| {
                    if column == 0 {
                        turn_on = access_card(ui, access, access_error, friends, blocked, code, &mut approve);
                        ui.add_space(neon::section_gap());
                        person = person.take().or_else(|| crate::accounts_card::signing_in(ui, people));
                    } else if blocked_error.is_some() || !blocked.is_empty() {
                        blocked_card(ui, blocked_error, friends, &mut blocking);
                    } else {
                        neon::note(ui, "Nobody is blocked.");
                    }
                });
                return;
            }
            View::Everyone => {}
        }
        let tabs = [(Tab::People, format!("People ({})", people.people())), (Tab::Pcs, format!("PCs ({})", friends.len()))];
        let labels: Vec<&str> = tabs.iter().map(|t| t.1.as_str()).collect();
        let chosen = tabs.iter().position(|t| t.0 == *tab).unwrap_or(0);
        if let Some(i) = kit::tabs(ui, &labels, chosen) {
            *tab = tabs[i].0;
        }
        ui.add_space(kit::BOARD_GAP);
        if !order.iter().any(|f| Some(card_key(f)) == *selected) {
            *selected = order.first().map(|f| card_key(f));
        }
        let parts = [neon::column(1.0, 0), neon::column(1.3, 1)];
        neon::columns(ui, &parts, |ui, column| match (column, *tab) {
            (0, Tab::People) => person = person.take().or_else(|| crate::accounts_card::list(ui, people, access, friends)),
            (1, Tab::People) => person = person.take().or_else(|| crate::accounts_card::detail(ui, people, friends)),
            (0, Tab::Pcs) => {
                hide = hide_line(ui, &strangers, hidden_count, asking_hide);
                if friends.is_empty() {
                    neon::note(ui, "Nobody yet. Friends show up here once they open Banada.");
                    return;
                }
                for f in &order {
                    let key = card_key(f);
                    let id_blocked = f.id.as_ref().is_some_and(|id| blocked.ids.contains(id));
                    let (color, tag) = if id_blocked {
                        (kit::pal::error(), Some(("blocked", kit::pal::error())))
                    } else if waits(f) {
                        (kit::pal::amber(), Some(("waiting", kit::pal::amber())))
                    } else if f.id.as_deref().is_some_and(|id| access.is_approved(id)) {
                        (kit::pal::mint(), Some(("approved", kit::pal::mint())))
                    } else {
                        (kit::pal::muted(), None)
                    };
                    let version = f.version.as_deref().map(|v| format!("v{v} · ")).unwrap_or_default();
                    let line = format!("{version}seen {}", usage::format_ago(f.last_seen, usage::now_secs()));
                    let chosen = selected.as_ref() == Some(&key);
                    if layout::rail_row(ui, color, &f.label(), &line, tag, chosen).clicked() && !chosen {
                        *selected = Some(key);
                        picked_another = true;
                    }
                    neon::rule(ui);
                }
            }
            (1, Tab::Pcs) => {
                let Some(f) = order.iter().find(|f| Some(card_key(f)) == *selected) else { return };
                let buddy = |ui: &mut egui::Ui| {
                    if let Some(id) = &f.id {
                        // On a PC someone signed in on, it is the account's.
                        let seed = people.seed_of(id).unwrap_or(id);
                        let own = theirs.get(people.owner_of(id).unwrap_or(id)).copied();
                        if let Some(chosen) = buddy_row(ui, seed, own, &picks, picking, can_send) {
                            pick = Some((seed.to_owned(), chosen));
                        }
                    }
                };
                let account = f.id.as_deref().and_then(|id| people.account_of(id));
                let focused = focus.is_some() && f.id == focus;
                ui.push_id(card_key(f), |ui| {
                    if let Some(r) = friend_card(ui, f, account, friends, names, focused, &mut copy_id, access, &mut approve, &mut blocking, buddy) {
                        rename = Some(r);
                    }
                });
            }
            _ => {}
        });
    });
    let block_action = blocking.action;
    // A question left open on a card that is no longer shown is dropped.
    if picked_another {
        app.confirm_block = None;
    }

    if let (Some((id, name)), Some(ws)) = (rename, &app.ws) {
        match set_name(&usage::dir_for_site(&ws.site()), &id, &name) {
            Ok(()) => {
                app.usage_names.remove(&id);
                refresh = true;
            }
            Err(e) => app.status = Some((format!("Couldn't save that name: {e}"), true)),
        }
    }
    match hide {
        Some(Hide::Ask) => app.hide_asking = true,
        Some(Hide::Cancel) => app.hide_asking = false,
        Some(Hide::These(ids)) => {
            app.hide_asking = false;
            set_hidden(app, |hidden| hidden.extend(ids));
        }
        Some(Hide::ShowAll) => set_hidden(app, BTreeSet::clear),
        None => {}
    }
    if let (Some(choice), Some(ws)) = (games, &app.ws) {
        match choice.save(&usage::dir_for_site(&ws.site())) {
            Ok(()) => app.open_games = Ok(choice),
            Err(e) => app.status = Some((format!("Couldn't save the games: {e}"), true)),
        }
    }
    if let Some(action) = person {
        refresh |= crate::accounts_card::apply(app, action);
    }
    if ask_clear {
        app.confirm_clear = true;
    }
    if let Some(yes) = clear {
        app.confirm_clear = false;
        if let (true, Some(ws)) = (yes, &app.ws) {
            match usage::clear(&usage::dir_for_site(&ws.site()), usage::now_secs()) {
                Ok((_, 0)) => app.status = Some(("The usage log was already empty.".to_owned(), false)),
                Ok((backup, _)) => {
                    let name = backup.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    app.status = Some((format!("Cleared the usage log. A copy is in usage\\{name}."), false));
                    refresh = true;
                }
                Err(e) => app.status = Some((format!("Couldn't clear the usage log: {e}"), true)),
            }
        }
    }
    if turn_on.is_some() || approve.is_some() {
        if let Some(ws) = &app.ws {
            let dir = usage::dir_for_site(&ws.site());
            // A code from the field, or the id behind a card's button.
            let typed = approve.as_ref().is_some_and(|(text, _)| *text == app.approve_code.trim());
            let found = approve.take().map(|(text, yes)| {
                let mut known: Vec<String> = app.usage.iter().flatten().filter_map(|f| f.id.clone()).collect();
                known.extend(app.access.iter().flat_map(|a| a.ids.iter().cloned()));
                known.extend(app.blocked.iter().flat_map(|b| b.ids.iter().cloned()));
                known.extend(accounts::Accounts::read(&dir).into_iter().flat_map(|a| a.accounts.into_values()).flat_map(|a| a.devices));
                resolve_pc(&text, &known).map(|id| (id, yes))
            });
            match found.transpose() {
                Err(why) => app.status = Some((why, true)),
                Ok(approve) => match apply_access(&dir, turn_on, approve.as_ref()) {
                    Ok(whole_account) => {
                        if typed {
                            app.approve_code.clear();
                        }
                        app.status = Some((
                            match (turn_on, &approve) {
                                (Some(true), _) => "Access control is on: only approved PCs get packs now.".to_owned(),
                                (Some(false), _) => "Access control is off: anyone with the address can get packs.".to_owned(),
                                (None, Some((id, true))) if app.blocked.as_ref().is_ok_and(|b| b.ids.contains(id)) => {
                                    "Approved, but that PC is still blocked: unblock it to let it in.".to_owned()
                                }
                                (None, Some((_, true))) if whole_account => "Approved, with all their PCs.".to_owned(),
                                (None, Some((_, true))) => "Approved. That PC gets packs from its next check.".to_owned(),
                                (None, _) if whole_account => "Removed their approval, on all their PCs.".to_owned(),
                                (None, _) => "Approval removed.".to_owned(),
                            },
                            false,
                        ));
                        refresh = true;
                    }
                    Err(e) => app.status = Some((format!("Couldn't save who may get packs: {e}"), true)),
                },
            }
        }
    }
    if let Some((id, chosen)) = pick {
        app.buddy_pick = None;
        crate::server_page::pick_buddy(app, &id, chosen);
    }
    match block_action {
        Some(BlockAction::Ask(ask)) => app.confirm_block = Some(ask),
        Some(BlockAction::Cancel) => app.confirm_block = None,
        Some(BlockAction::Set(who, yes)) => {
            app.confirm_block = None;
            if let Some(ws) = &app.ws {
                app.status = Some(match set_blocked(&usage::dir_for_site(&ws.site()), &who, yes) {
                    Ok(()) => (blocked_status(&who, yes).to_owned(), false),
                    Err(e) => (format!("Couldn't save who is blocked: {e}"), true),
                });
                refresh = true;
            }
        }
        None => {}
    }
    if let Some(id) = copy_id {
        ui.ctx().copy_text(id);
        app.status = Some(("Copied the code.".to_owned(), false));
    }
    if refresh {
        app.usage = None;
    }
}

/// The PC that `text` means: a whole install id (an app up to 0.21.0 shows
/// it), or the short code of one of the PCs in `known`. `Err`: what to tell
/// the owner.
fn resolve_pc(text: &str, known: &[String]) -> Result<String, String> {
    let text = text.trim().to_ascii_lowercase();
    if banada_core::identity::is_valid_install_id(&text) {
        return Ok(text);
    }
    let Some(code) = read_code(&text) else { return Err("That isn't a PC's code.".to_owned()) };
    let mut found: Vec<&String> = known.iter().filter(|id| public_code(id) == code).collect();
    found.sort();
    found.dedup();
    match found.as_slice() {
        [one] => Ok((*one).clone()),
        [] => Err(format!(
            "No PC the site has seen has the code {code}. Ask them to open Banada with \"Let the site log what I \
             download\" switched on in Settings, then try again."
        )),
        _ => Err(format!("More than one PC has the code {code}, so nothing was approved. Use the button on the right one's card below.")),
    }
}

/// Save access control and one approval. A PC somebody signed in on stands for
/// the person: their whole account is approved, or not (true then).
fn apply_access(dir: &std::path::Path, turn_on: Option<bool>, approve: Option<&(String, bool)>) -> std::io::Result<bool> {
    let owner = match approve {
        Some((id, _)) => accounts::Accounts::read(dir).map_err(std::io::Error::other)?.of_device(id).cloned(),
        None => None,
    };
    {
        // Start from the file, so a change made elsewhere isn't lost, and never
        // write over a file that couldn't be read: that would lose the
        // approved list.
        let _lock = accounts::lock(dir)?;
        let mut access = Access::read(dir).map_err(std::io::Error::other)?;
        if let Some(on) = turn_on {
            access.on = on;
        }
        if let (None, Some((id, yes))) = (&owner, approve) {
            access.set_approved(id, *yes)?;
        }
        access.save(dir)?;
    }
    match (&owner, approve) {
        (Some(who), Some((_, true))) => accounts::approve(dir, who)?,
        (Some(who), Some((_, false))) => accounts::unapprove(dir, who)?,
        _ => {}
    }
    Ok(owner.is_some())
}

/// Access control: on or off, and what it means, plus a field to approve a
/// code a friend sent. Returns the new setting when a button was pressed.
fn access_card(
    ui: &mut egui::Ui,
    access: &Access,
    error: Option<&str>,
    friends: &[Friend],
    blocked: &Blocked,
    code: &mut String,
    approve: &mut Option<(String, bool)>,
) -> Option<bool> {
    let mut pressed = None;
    ui.scope(|ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        if let Some(e) = error {
            ui.label(RichText::new(format!("Can't change who gets packs: {e}. The server keeps everyone out until it is fixed.")).color(kit::pal::error()));
            return;
        }
        let waiting = friends.iter().filter(|f| f.id.as_deref().is_some_and(|id| !access.is_approved(id) && !blocked.ids.contains(id)) && f.refused.is_some()).count();
        let ((), button) = kit::split_row(
            ui,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    kit::mono_label(ui, "Who can get packs", 12.0, kit::pal::cyan(), 0.14);
                    if access.on {
                        kit::badge(ui, "approved PCs only", kit::Tone::Ok);
                    } else {
                        kit::badge(ui, "anyone with the address", kit::Tone::Warn);
                    }
                });
            },
            |ui| outline_button(ui, if access.on { "Turn off" } else { "Turn on" }, true),
        );
        if button {
            pressed = Some(!access.on);
        }
        let text = if access.on {
            format!(
                "Only the PCs approved below get the pack list and pack files. Installing and updating Banada \
                 itself stays open to everyone. {} approved{}.",
                plural(access.ids.len(), "PC"),
                if waiting > 0 { format!(", {} waiting (refused the pack list)", plural(waiting, "PC")) } else { String::new() }
            )
        } else {
            "Anyone who knows the site's address can list and download every pack. Approve your friends' PCs \
             below first, then turn this on. A new friend's PC shows up here once they open Banada; approve \
             it and it gets packs from its next check."
                .to_owned()
        };
        ui.label(RichText::new(text).color(kit::pal::text_body()));
        if !access.on && access.ids.is_empty() {
            ui.label(RichText::new("Nobody is approved yet: turning it on now would lock everyone out.").color(kit::pal::amber()));
        }
        // A friend's code from their Settings ("This PC's code").
        // The install id behind it works as well (older apps show that).
        let row = egui::vec2(ui.available_width(), 38.0);
        ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
            let text = code.trim();
            let valid = read_code(text).is_some() || banada_core::identity::is_valid_install_id(&text.to_ascii_lowercase());
            if outline_button(ui, "Approve code", valid) {
                *approve = Some((text.to_owned(), true));
            }
            text_field_hint(ui, code, true, "Paste a PC's code from a friend's Settings");
        });
    });
    pressed
}

/// Name a PC, or whoever is signed in on it.
fn set_name(dir: &std::path::Path, id: &str, name: &str) -> std::io::Result<()> {
    let all = accounts::Accounts::read(dir).map_err(std::io::Error::other)?;
    match all.of_device(id) {
        Some(who) => accounts::rename(dir, who, name),
        None => {
            let _lock = accounts::lock(dir)?;
            usage::set_label(dir, id, name)
        }
    }
}

/// Which card `f` is, while a question is open on it.
fn card_key(f: &Friend) -> String {
    f.id.clone().unwrap_or_else(|| f.places.first().map(|p| p.ip.clone()).unwrap_or_default())
}

/// Save one block or unblock, starting from the file, so a change made
/// elsewhere isn't lost, and never writing over a file that couldn't be read.
fn set_blocked(dir: &std::path::Path, who: &Who, yes: bool) -> std::io::Result<()> {
    let _lock = accounts::lock(dir)?;
    let mut list = Blocked::read(dir).map_err(std::io::Error::other)?;
    list.set(who, yes)?;
    list.save(dir)
}

fn blocked_status(who: &Who, yes: bool) -> &'static str {
    match (who, yes) {
        (Who::Id(_), true) => "Blocked. The site refuses that PC from now on.",
        (Who::Ip(_), true) => "Blocked. The site refuses that address from now on.",
        (_, false) => "Unblocked.",
    }
}

/// Everyone else seen at `ip`: a block on it shuts them out too.
fn others_at(friends: &[Friend], ip: &str, except: &Friend) -> Vec<String> {
    let key = address_key(ip);
    friends
        .iter()
        .filter(|f| card_key(f) != card_key(except) && key.is_some())
        .filter(|f| f.places.iter().any(|p| address_key(&p.ip) == key))
        .map(Friend::label)
        .collect()
}

/// What blocking `who` means, for the question on `f`'s card.
fn block_question(who: &Who, f: &Friend, friends: &[Friend]) -> (String, String) {
    match who {
        Who::Id(_) => (
            format!("Block {}?", f.label()),
            "The site refuses this PC everything: packs, updates, reports and help. If they delete Banada's data \
             and install it again they get a new ID; block their address too to stop that."
                .to_owned(),
        ),
        Who::Ip(ip) => {
            let ip = address_key(ip).unwrap_or_else(|| ip.clone());
            let others = others_at(friends, &ip, f);
            let mut text = "The site refuses everyone on this internet connection, approved or not.".to_owned();
            if !others.is_empty() {
                text.push_str(&format!(" That also shuts out: {}.", others.join(", ")));
            }
            text.push_str(
                " Make sure it isn't your own home address: that would stop your own Banada and turn the tunnel light red.",
            );
            (format!("Block {ip}?"), text)
        }
    }
}

/// Everyone blocked, so a block can be undone even after the log is cleared.
fn blocked_card(ui: &mut egui::Ui, error: Option<&str>, friends: &[Friend], blocking: &mut Blocking) {
    layout::card(ui, "Blocked", |_| (), |ui| {
        if let Some(e) = error {
            ui.label(RichText::new(format!("Can't change who is blocked: {e}. Fix or delete the file in the usage folder.")).color(kit::pal::error()));
            return;
        }
        ui.label(RichText::new("The site refuses these, even while anyone else can get packs.").color(kit::pal::text_body()));
        let ids = blocking.list.ids.iter().map(|id| {
            let name = friends.iter().find(|f| f.id.as_ref() == Some(id)).map_or_else(|| usage::unnamed(id), Friend::label);
            (Who::Id(id.clone()), name, format!("ID {id}"))
        });
        let ips = blocking.list.ips.iter().map(|ip| (Who::Ip(ip.clone()), "Address".to_owned(), ip.clone()));
        for (who, name, detail) in ids.chain(ips) {
            let ((), unblock) = kit::split_row(
                ui,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(name).color(kit::pal::text()));
                        ui.label(RichText::new(detail).font(mono(12.0)).color(kit::pal::muted()));
                    });
                },
                |ui| kit::small_button(ui, "Unblock", true),
            );
            if unblock {
                blocking.action = Some(BlockAction::Set(who, false));
            }
        }
    });
}

/// A friend's buddy, and the form to pick one by hand. `Some` once a choice
/// is sent: the buddy, or `None` for their own. `theirs`: the one their app
/// last sent.
fn buddy_row(
    ui: &mut egui::Ui,
    id: &str,
    theirs: Option<Buddy>,
    picks: &Picks,
    picking: &mut Option<(String, Buddy)>,
    can_send: bool,
) -> Option<Option<Buddy>> {
    let picked = picks.get(&pick_key(id)).copied();
    let now = picked.or(theirs).unwrap_or_else(|| Buddy::of(id));
    let mut chosen = None;
    let open = picking.as_ref().is_some_and(|(who, _)| who == id);
    let shown = picking.as_ref().filter(|_| open).map_or(now, |(_, b)| *b);
    ui.add_space(8.0);
    let ((), toggle) = kit::split_row(
        ui,
        |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
                paint_buddy(ui.painter(), &Dressed::plain(shown), rect.center_bottom() - vec2(0.0, 2.0), 44.0, Pose::default());
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    let aura = shown.aura.map(|a| format!(" · {} aura", a.shape.label().to_lowercase())).unwrap_or_default();
                    ui.label(
                        RichText::new(format!(
                            "{} · {} and {} · {}{aura}",
                            shown.species.label(),
                            shown.glow.word(),
                            shown.accent.word(),
                            shown.temper.word()
                        ))
                        .color(kit::pal::text()),
                    );
                    ui.label(RichText::new(if picked.is_some() { "Buddy, picked by you" } else { "Buddy, their own" }).color(kit::pal::muted()));
                });
            });
        },
        |ui| kit::small_button(ui, if open { "Cancel" } else { "Pick a buddy" }, true),
    );
    if toggle {
        *picking = (!open).then(|| (id.to_owned(), now));
        return None;
    }
    let (_, b) = picking.as_mut().filter(|_| open)?;
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        choice(ui, (id, "species"), &mut b.species, Species::ALL, Species::label);
        choice(ui, (id, "glow"), &mut b.glow, Glow::ALL, |g| g.label());
        choice(ui, (id, "accent"), &mut b.accent, Glow::ALL, |g| g.label());
        choice(ui, (id, "temper"), &mut b.temper, Temper::ALL, Temper::label);
        let mut shape = b.aura.map(|a| a.shape);
        let shapes: Vec<_> = std::iter::once(None).chain(Shape::ALL.iter().copied().map(Some)).collect();
        choice(ui, (id, "aura"), &mut shape, &shapes, |s| s.map_or("Their own aura", Shape::label));
        // Its waves and lean stay those of their id, so it is still one of a kind.
        b.aura = shape.map(|shape| Aura { shape, ..b.aura.unwrap_or_else(|| Aura::of(id)) }.tidy());
        if let Some(aura) = &mut b.aura {
            choice(ui, (id, "colours"), &mut aura.colours, Colours::ALL, Colours::label);
            choice(ui, (id, "motion"), &mut aura.motion, Motion::ALL, Motion::label);
            choice(ui, (id, "charm"), &mut aura.charm, Charm::ALL, Charm::label);
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if outline_button(ui, "Send this buddy", can_send && *b != now) {
            chosen = Some(Some(*b));
        }
        if picked.is_some() && outline_button(ui, "Back to their own", can_send) {
            chosen = Some(None);
        }
        ui.label(RichText::new("Goes out with the pack list. Its name, days and hats stay.").color(kit::pal::muted()));
    });
    chosen
}

fn choice<T: Copy + PartialEq>(ui: &mut egui::Ui, salt: (&str, &str), value: &mut T, all: &[T], label: impl Fn(T) -> &'static str) {
    egui::ComboBox::from_id_salt(salt).width(130.0).selected_text(label(*value)).show_ui(ui, |ui| {
        for option in all {
            ui.selectable_value(value, *option, label(*option));
        }
    });
}

/// A friend's profile: who (name, the PC's code), what they did (visit
/// by visit), and, folded away, the addresses they came from.
#[allow(clippy::too_many_arguments)]
fn friend_card(
    ui: &mut egui::Ui,
    f: &Friend,
    account: Option<&Account>,
    friends: &[Friend],
    names: &mut std::collections::BTreeMap<String, String>,
    focus: bool,
    copy: &mut Option<String>,
    access: &Access,
    approve: &mut Option<(String, bool)>,
    blocking: &mut Blocking,
    buddy: impl FnOnce(&mut egui::Ui),
) -> Option<(String, String)> {
    let card_id = card_key(f);
    let id_blocked = f.id.as_ref().is_some_and(|id| blocking.list.ids.contains(id));
    let mut rename = None;
    let now = usage::now_secs();
    let card = kit::card(ui, |ui| {
        let ((), copy_id) = kit::split_row(
            ui,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(f.label()).font(bold(17.0)).color(kit::pal::text()));
                    if let Some(v) = &f.version {
                        kit::badge(ui, &format!("v{v}"), kit::Tone::Neutral);
                    }
                    if let Some(id) = &f.id {
                        if id_blocked {
                            kit::badge(ui, "blocked", kit::Tone::Error);
                        } else if access.is_approved(id) {
                            kit::badge(ui, "approved", kit::Tone::Ok);
                        } else if access.on {
                            kit::badge(ui, "not approved", kit::Tone::Error);
                        }
                    }
                });
                if let Some(id) = &f.id {
                    ui.label(RichText::new(format!("Code {}", public_code(id))).font(mono(12.0)).color(kit::pal::muted()));
                }
            },
            |ui| f.id.is_some() && kit::small_button(ui, "Copy code", true),
        );
        if copy_id {
            *copy = f.id.as_deref().map(public_code);
        }
        if let Some(t) = f.refused.filter(|_| id_blocked) {
            ui.label(RichText::new(format!("Blocked. Last tried to get in {}.", usage::format_ago(t, now))).color(kit::pal::amber()));
        } else if let Some(t) = f.refused.filter(|_| f.id.as_deref().is_some_and(|id| !access.is_approved(id))) {
            ui.label(RichText::new(format!("Refused the pack list {}: approve this PC to let it in.", usage::format_ago(t, now))).color(kit::pal::amber()));
        }
        ui.label(
            RichText::new(format!(
                "First seen {} · last seen {} · opened or checked {} times · downloaded {}",
                usage::format_ago(f.first_seen, now),
                usage::format_ago(f.last_seen, now),
                f.checks,
                usage::human_bytes(f.bytes)
            ))
            .color(kit::pal::text_body()),
        );

        buddy(ui);

        // What the app said happened: the real answer to "did it install?".
        if !f.outcomes.is_empty() {
            ui.add_space(6.0);
            kit::mono_label(ui, "Did", 11.0, ACCENT, 0.2);
            for (t, pack, o) in f.outcomes.iter().take(6) {
                let color = if o.ok { kit::pal::mint() } else { kit::pal::error() };
                ui.label(RichText::new(format!("{} · {}", usage::outcome_line(pack, o), usage::format_ago(*t, now))).color(color));
            }
        }

        if !f.visits.is_empty() {
            ui.add_space(4.0);
            egui::CollapsingHeader::new(RichText::new(format!("Visits ({})", f.visits.len())).color(kit::pal::text_body()))
                .id_salt(("visits", f.id.as_deref().unwrap_or(""), f.first_seen))
                .default_open(focus)
                .show(ui, |ui| {
                    for v in &f.visits {
                        ui.label(RichText::new(visit_line(v, now)).color(kit::pal::text_body()));
                        for did in &v.did {
                            ui.label(RichText::new(format!("    {did}")).color(kit::pal::text()));
                        }
                    }
                });
        }
        // Only "when": the app loads every pack's list each time it opens, so a
        // count here would count app opens, not installs.
        if !f.packs.is_empty() || !f.app_downloads.is_empty() {
            egui::CollapsingHeader::new(RichText::new("Packs and app files").color(kit::pal::text_body()))
                .id_salt(("packs", f.id.as_deref().unwrap_or(""), f.first_seen))
                .show(ui, |ui| {
                    for (pack, last) in &f.packs {
                        ui.label(RichText::new(format!("{pack}: last looked at {}", usage::format_ago(*last, now))).color(kit::pal::text_body()));
                    }
                    for (file, n) in &f.app_downloads {
                        ui.label(RichText::new(format!("App file {file}: {n} times")).color(kit::pal::text_body()));
                    }
                });
        }
        // Logged for the day it matters, and out of the way until then.
        if !f.places.is_empty() {
            egui::CollapsingHeader::new(RichText::new(format!("Addresses ({})", f.places.len())).color(kit::pal::text_body()))
                .id_salt(("places", f.id.as_deref().unwrap_or(""), f.first_seen))
                .show(ui, |ui| {
                    for place in f.places.iter().take(8) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&place.ip).font(mono(13.0)).color(kit::pal::text()));
                            if let Some(c) = &place.country {
                                kit::badge(ui, c, kit::Tone::Neutral);
                            }
                            ui.label(
                                RichText::new(format!(
                                    "last seen {} · first seen {} · {}",
                                    usage::format_ago(place.last_seen, now),
                                    usage::format_ago(place.first_seen, now),
                                    plural(place.requests as usize, "request")
                                ))
                                .color(kit::pal::text_body()),
                            );
                            let who = Who::Ip(place.ip.clone());
                            if blocking.list.has(&who) {
                                kit::badge(ui, "blocked", kit::Tone::Error);
                                if kit::small_button(ui, "Unblock", true) {
                                    blocking.action = Some(BlockAction::Set(who, false));
                                }
                            } else if kit::small_button(ui, "Block address", true) {
                                blocking.action = Some(BlockAction::Ask(ConfirmBlock { who, card: card_id.clone() }));
                            }
                        });
                    }
                });
        }
        // Asked here, by the buttons that lead to it, so it's always in view.
        if let Some(ask) = blocking.asking.filter(|a| a.card == card_id) {
            let (title, text) = block_question(&ask.who, f, friends);
            ui.label(RichText::new(title).font(bold(16.0)).color(kit::pal::error()));
            ui.label(RichText::new(text).color(kit::pal::text_body()));
            ui.horizontal(|ui| {
                if outline_button(ui, "Block it", true) {
                    blocking.action = Some(BlockAction::Set(ask.who.clone(), true));
                }
                if outline_button(ui, "Cancel", true) {
                    blocking.action = Some(BlockAction::Cancel);
                }
            });
        }
        if let Some(a) = account.filter(|a| a.approved && !id_blocked) {
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Signed in as {}: \"Remove approval\" removes it for their whole account, on all their PCs.",
                    a.name()
                ))
                .color(kit::pal::muted()),
            );
        }
        // Only apps that sent an id can be named.
        if let Some(id) = &f.id {
            ui.add_space(8.0);
            // Button first (right to left) so the field takes the rest of the row.
            // Its height is given, or the row takes all that is left of a tall window.
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 40.0), Layout::right_to_left(Align::Center), |ui| {
                let text = names.entry(id.clone()).or_insert_with(|| f.name.clone().unwrap_or_default());
                let approved = access.is_approved(id) || account.is_some_and(|a| a.approved);
                // Approving a blocked PC would change nothing, so only one of
                // the two is offered.
                let who = Who::Id(id.clone());
                if id_blocked {
                    if outline_button(ui, "Unblock", true) {
                        blocking.action = Some(BlockAction::Set(who, false));
                    }
                } else {
                    if outline_button(ui, if approved { "Remove approval" } else { "Approve" }, true) {
                        *approve = Some((id.clone(), !approved));
                    }
                    if outline_button(ui, "Block", true) {
                        blocking.action = Some(BlockAction::Ask(ConfirmBlock { who, card: card_id.clone() }));
                    }
                }
                if outline_button(ui, "Save name", true) {
                    rename = Some((id.clone(), text.clone()));
                }
                text_field_hint(ui, text, true, "Whose is this? e.g. Alex");
            });
        }
    });
    if focus {
        card.response.scroll_to_me(Some(Align::Min));
    }
    rename
}

/// "3 h ago for 40 min · 0.7.0 · 4 checks · 12.0 MB".
fn visit_line(v: &usage::Visit, now: u64) -> String {
    let mut parts = vec![usage::format_ago(v.start, now)];
    let minutes = v.end.saturating_sub(v.start) / 60;
    if minutes > 0 {
        parts[0].push_str(&format!(" for {minutes} min"));
    }
    if let Some(version) = &v.version {
        parts.push(version.clone());
    }
    if v.checks > 0 {
        parts.push(plural(v.checks as usize, "check"));
    }
    if v.bytes > 0 {
        parts.push(usage::human_bytes(v.bytes));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    fn holder() -> banada_admin::accounts::Heard {
        let role = banada_admin::accounts::ChosenRole { id: "900".into(), name: "the boys".into() };
        banada_admin::accounts::Heard { member: true, role: Some(role), has_role: Some(true) }
    }

    use super::*;
    use banada_admin::usage::Place;

    /// Draw the row and click the text `label` in it (as a real click does).
    fn click(ctx: &egui::Context, label: &str, mut draw: impl FnMut(&mut egui::Ui) -> Option<Option<Buddy>>) -> Option<Option<Buddy>> {
        let mut chosen = None;
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Default::default(), vec2(900.0, 700.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| chosen = draw(ui).or(chosen));
            out.textures_delta.clear();
            out.shapes
        };
        frame(vec![]);
        // Buttons are drawn in capitals.
        let at = frame(vec![])
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().eq_ignore_ascii_case(label) => Some(t.visual_bounding_rect().center()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {label:?} on screen"));
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![button(true)]);
        frame(vec![button(false)]);
        frame(vec![]);
        chosen
    }

    #[test]
    fn a_buddy_is_picked_and_taken_back() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let id = "0123456789abcdef0123456789abcdef";
        let own = Buddy::of(id);
        let (mut picks, mut picking) = (Picks::new(), None);

        assert_eq!(click(&ctx, "Pick a buddy", |ui| buddy_row(ui, id, Some(own), &picks, &mut picking, true)), None);
        assert_eq!(picking, Some((id.to_owned(), own)), "it starts from the one they have");
        // Nothing changed yet: nothing to send.
        assert_eq!(click(&ctx, "Send this buddy", |ui| buddy_row(ui, id, Some(own), &picks, &mut picking, true)), None);
        assert_eq!(click(&ctx, "Their own aura", |ui| buddy_row(ui, id, Some(own), &picks, &mut picking, true)), None);
        assert_eq!(click(&ctx, "Afternoon shockwave", |ui| buddy_row(ui, id, Some(own), &picks, &mut picking, true)), None);
        let sent = click(&ctx, "Send this buddy", |ui| buddy_row(ui, id, Some(own), &picks, &mut picking, true));
        let wanted = Buddy { aura: Some(Aura { shape: Shape::Shockwave, ..Aura::of(id) }.tidy()), ..own };
        assert_eq!(sent, Some(Some(wanted)));

        picks.insert(pick_key(id), wanted);
        picking = Some((id.to_owned(), wanted));
        assert_eq!(click(&ctx, "Back to their own", |ui| buddy_row(ui, id, Some(own), &picks, &mut picking, true)), Some(None));
        assert_eq!(click(&ctx, "Cancel", |ui| buddy_row(ui, id, Some(own), &picks, &mut picking, true)), None);
        assert_eq!(picking, None);
    }


    fn friend(id: Option<&str>, name: Option<&str>, ip: &str) -> Friend {
        Friend {
            id: id.map(|c| c.repeat(32)),
            name: name.map(str::to_owned),
            places: vec![Place { ip: ip.into(), ..Place::default() }],
            ..Friend::default()
        }
    }

    #[test]
    fn blocking_an_address_names_who_else_is_there() {
        let friends = [
            friend(Some("a"), None, "203.0.113.7"),
            friend(Some("b"), Some("Alex"), "203.0.113.7"),
            friend(None, None, "203.0.113.7"),
            friend(Some("c"), Some("Sam"), "198.51.100.2"),
        ];
        let (title, text) = block_question(&Who::Ip("203.0.113.7".into()), &friends[0], &friends);
        assert_eq!(title, "Block 203.0.113.7?");
        assert!(text.contains("shuts out: Alex, someone unknown"), "{text}");
        assert!(!text.contains("Sam"));
        let (_, text) = block_question(&Who::Ip("198.51.100.2".into()), &friends[3], &friends);
        assert!(!text.contains("shuts out"), "{text}");
    }

    #[test]
    fn a_short_code_finds_the_one_pc_it_belongs_to() {
        let (a, b) = ("a".repeat(32), "b".repeat(32));
        let known = [a.clone(), b.clone(), a.clone()];
        assert_eq!(resolve_pc(&public_code(&b).to_uppercase(), &known), Ok(b.clone()));
        assert_eq!(resolve_pc(&public_code(&a).replace('-', ""), &known), Ok(a));
        assert_eq!(resolve_pc(&format!(" {b} "), &[]), Ok(b), "an older app's whole id");
        assert!(resolve_pc("0000-0000-0000", &known).unwrap_err().starts_with("No PC"));
        assert!(resolve_pc("hello", &known).is_err());
    }

    #[test]
    fn removing_a_signed_in_pcs_approval_removes_the_accounts() {
        let dir = std::env::temp_dir().join(format!("banada-usage-page-remove-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (desk, laptop) = ("a".repeat(32), "b".repeat(32));
        let sam = accounts::Profile { id: "1000001".into(), username: "sam".into(), ..Default::default() };
        for pc in [&desk, &laptop] {
            accounts::sign_in(&dir, pc, &sam, Some(&holder()), None, usage::now_secs()).unwrap();
        }
        assert!(apply_access(&dir, None, Some(&(desk.clone(), false))).unwrap());
        assert!(accounts::Accounts::read(&dir).unwrap().accounts["1000001"].denied);
        assert!(Access::read(&dir).unwrap().ids.is_empty());
        assert!(apply_access(&dir, None, Some(&(laptop, true))).unwrap());
        assert_eq!(Access::read(&dir).unwrap().ids.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_block_is_saved_and_a_damaged_list_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("banada-usage-page-block-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let who = Who::Id("a".repeat(32));
        set_blocked(&dir, &who, true).unwrap();
        assert!(Blocked::read(&dir).unwrap().has(&who));
        set_blocked(&dir, &who, false).unwrap();
        assert!(Blocked::read(&dir).unwrap().is_empty());
        std::fs::write(dir.join("blocked.json"), b"{ not json").unwrap();
        assert!(set_blocked(&dir, &who, true).is_err());
        assert_eq!(std::fs::read(dir.join("blocked.json")).unwrap(), b"{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One friend's card, drawn without a window and clicked like a person would.
    struct Rig {
        ctx: egui::Context,
        friends: Vec<Friend>,
        list: Blocked,
        asking: Option<ConfirmBlock>,
        texts: Vec<(String, egui::Rect)>,
    }

    impl Rig {
        fn new(friends: Vec<Friend>) -> Rig {
            let ctx = egui::Context::default();
            crate::theme::setup(&ctx);
            let mut rig = Rig { ctx, friends, list: Blocked::default(), asking: None, texts: Vec::new() };
            rig.frame(Vec::new());
            rig.frame(Vec::new());
            rig
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 900.0));
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let mut action = None;
            let mut out = self.ctx.run_ui(input, |ui| {
                let mut blocking = Blocking { list: &self.list, asking: self.asking.as_ref(), action: None };
                let access = Access::default();
                friend_card(ui, &self.friends[0], None, &self.friends, &mut Default::default(), false, &mut None, &access, &mut None, &mut blocking, |_| ());
                action = action.take().or(blocking.action);
            });
            out.textures_delta.clear();
            match action {
                Some(BlockAction::Ask(ask)) => self.asking = Some(ask),
                Some(BlockAction::Cancel) => self.asking = None,
                Some(BlockAction::Set(who, yes)) => {
                    self.asking = None;
                    self.list.set(&who, yes).unwrap();
                }
                None => {}
            }
            self.texts.clear();
            for s in &out.shapes {
                collect(&s.shape, &mut self.texts);
            }
        }

        fn shows(&self, text: &str) -> bool {
            self.texts.iter().any(|(t, _)| t.to_lowercase().contains(&text.to_lowercase()))
        }

        fn click(&mut self, text: &str) {
            let found = self.texts.iter().find(|(t, _)| t.to_lowercase() == text.to_lowercase());
            let pos = found.unwrap_or_else(|| panic!("no \"{text}\" in {:?}", self.texts)).1.center();
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let button = egui::PointerButton::Primary;
                self.frame(vec![egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() }]);
            }
            // Long enough for a folded part to open.
            for _ in 0..30 {
                self.frame(Vec::new());
            }
        }
    }

    fn collect(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.visual_bounding_rect())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
            _ => {}
        }
    }

    #[test]
    fn a_pc_is_blocked_only_after_the_question_and_can_be_unblocked() {
        let mut rig = Rig::new(vec![friend(Some("a"), Some("Alex"), "203.0.113.7")]);
        rig.click("Block");
        assert!(rig.shows("Block Alex?") && rig.list.is_empty());
        rig.click("Cancel");
        assert!(!rig.shows("Block Alex?") && rig.list.is_empty());
        rig.click("Block");
        rig.click("Block it");
        assert!(rig.list.ids.contains(&"a".repeat(32)));
        // Blocked: Unblock is offered, and not Approve, which would change nothing.
        assert!(!rig.shows("Block Alex?") && !rig.shows("Approve"));
        rig.click("Unblock");
        assert!(rig.list.is_empty() && rig.shows("Approve"));
    }

    #[test]
    fn a_visitor_without_an_id_is_blocked_by_address() {
        let mut rig = Rig::new(vec![friend(None, None, "192.0.2.55"), friend(Some("b"), Some("Sam"), "192.0.2.55")]);
        rig.click("Addresses (1)");
        rig.click("Block address");
        assert!(rig.shows("Block 192.0.2.55?") && rig.shows("shuts out: Sam") && rig.list.is_empty());
        rig.click("Block it");
        assert_eq!(rig.list.ips.first().map(String::as_str), Some("192.0.2.55"));
        rig.click("Unblock");
        assert!(rig.list.is_empty());
    }
}
