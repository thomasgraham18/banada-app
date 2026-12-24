//! Friends > Inbox: who is waiting (help requests, reports, failed installs),
//! the files they sent, what is finished, and their apps' logs.

use banada_admin::{
    desk::{Item, State, What},
    help::Request,
    usage,
};
use banada_core::{
    pc::{Level, PcInfo},
    remote_help::{clean_note, NOTE_CHARS},
};
use banada_ui::{
    buddy::Dressed,
    panes::{self, Art, Btn, Card, Cell, Cta, Field, Row, Track::*, Tracks, K},
    sticker::Sticker,
};
use eframe::egui;

use crate::{
    app::App,
    help,
    inbox_page::{as_text, failed_line, Past, Tab, FINISHED_SHOWN, PAST_SHOWN},
};

use super::{files, likely, logs, pops, Act, Data, FriendsUi, Person, Pop};

/// Notes being written, by install id and session.
pub type Drafts = std::collections::BTreeMap<(String, String), String>;

/// Someone waiting for an answer.
enum Waiting<'a> {
    Help(&'a Request, &'a str),
    Item(&'a Item),
}

impl Waiting<'_> {
    fn id(&self) -> String {
        match self {
            Waiting::Help(r, _) => format!("help:{}", r.id),
            Waiting::Item(i) => i.key.clone(),
        }
    }
}

fn waiting(app: &App) -> Vec<Waiting<'_>> {
    let asking = app.help.requests().iter().map(|r| Waiting::Help(&r.0, &r.1));
    let items = app.inbox.items.iter().filter(|i| i.state == State::Open).map(Waiting::Item);
    asking.chain(items).collect()
}

fn pack_name(app: &App) -> impl Fn(&str) -> String + '_ {
    |pack| app.plan_for(pack).map_or_else(|| pack.to_owned(), |p| p.manifest.name.clone())
}

/// Their buddy, if anything is known about them.
fn buddy(data: &Data, people: &[Person], id: &str) -> Dressed {
    people.iter().find(|p| p.pcs.iter().any(|pc| pc == id)).and_then(|p| p.buddy).unwrap_or_else(|| data.buddy_of(id, id))
}

/// Which view shows. Decided once the folder has been read: straight to new
/// files when nobody is waiting. Files shown count as seen.
pub fn open(app: &mut App) -> Tab {
    let count = app.help.len() + app.inbox.open_items();
    let tab = app.inbox.tab.unwrap_or(if count == 0 && app.inbox.files.unseen() { Tab::Files } else { Tab::Needs });
    if app.inbox.looked {
        app.inbox.tab = Some(tab);
    }
    if tab == Tab::Files {
        if let Some(ws) = &app.ws {
            let dir = usage::dir_for_site(&ws.site());
            crate::files_card::seen(&mut app.inbox.files, dir);
        }
    }
    tab
}

#[allow(clippy::too_many_arguments)]
pub fn draw(app: &App, ui: &mut egui::Ui, tab: Tab, state: &mut FriendsUi, drafts: &mut Drafts, data: &Data, people: &[Person], acts: &mut Vec<Act>) {
    let count = app.help.len() + app.inbox.open_items();
    panes::page(ui, "friends-inbox", |ui, p| {
        super::bar(app, ui, p, acts, |ui, acts| {
            if panes::lk(ui, p.k, "Check again").clicked() {
                acts.push(Act::Refresh);
            }
        });
        let tracks = if tab == Tab::Logs {
            Tracks::new(&[Fix(340.0), Fr(1.0)]).wide(&[Fix(420.0), Fr(1.0)]).small(&[Fix(320.0), Fr(1.0)])
        } else {
            Tracks::new(&[Fix(340.0), Fr(1.0), Fr(0.8)])
                .wide(&[Fix(420.0), Fr(1.1), Fr(0.8)])
                .small(&[Fix(320.0), Fr(1.0)])
        };
        let cells: &[Cell] = match tab {
            Tab::Logs => &[Cell::scroll(), Cell::full()],
            Tab::Needs => &[Cell::scroll(), Cell::full(), Cell::span()],
            _ => &[Cell::scroll(), Cell::scroll(), Cell::span()],
        };
        let waiting = waiting(app);
        if !waiting.iter().any(|w| Some(w.id()) == state.item) {
            state.item = waiting.first().map(Waiting::id);
        }
        let opened = waiting.iter().find(|w| Some(w.id()) == state.item);
        panes::grid(ui, p, "inbox", &tracks, cells, |ui, column| {
            let k = p.k;
            if column == 0 {
                let files = app.inbox.files.count();
                let labels = [format!("Waiting {count}"), format!("Files {files}"), format!("Finished {}", app.inbox.items.iter().filter(|i| i.state != State::Open).count()), "Logs".to_owned()];
                let tabs = [Tab::Needs, Tab::Files, Tab::Finished, Tab::Logs];
                let chosen = tabs.iter().position(|t| *t == tab).unwrap_or(0);
                if let Some(i) = panes::seg_fill(ui, k, &labels.each_ref().map(String::as_str), chosen) {
                    acts.push(Act::InboxTab(tabs[i]));
                }
                panes::gap(ui, k, 6.0);
                match tab {
                    Tab::Needs => list(app, ui, k, state, data, people, &waiting, acts),
                    Tab::Files => files::senders(app, ui, k, state, data, people),
                    Tab::Finished => panes::note(ui, k, "What you marked done, what sorted itself out, and past help."),
                    Tab::Logs => logs::list(app, ui, k, state, data, people, acts),
                }
                return;
            }
            if !app.inbox.looked {
                if column == 1 {
                    panes::loading(ui, k, "Reading the inbox\u{2026}");
                }
                return;
            }
            match (tab, column) {
                (Tab::Needs, 1) => match opened {
                    Some(w) => card(app, ui, p, state, data, people, w, acts),
                    None => panes::empty(ui, k, Sticker::Mailbox, "Nothing waiting", "Help requests, reports and failed installs show up here."),
                },
                (Tab::Needs, _) => {
                    if let Some(w) = opened {
                        side(app, ui, k, state, data, w, acts);
                    }
                }
                (Tab::Files, 1) => files::batches(app, ui, k, state, data, acts),
                (Tab::Files, _) => files::folder(app, ui, k, acts),
                (Tab::Finished, 1) => answered(app, ui, k, state, data, acts),
                (Tab::Finished, _) => helped(app, ui, k, drafts, acts),
                (Tab::Logs, _) => logs::read(app, ui, k, state, acts),
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn list(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, people: &[Person], waiting: &[Waiting], acts: &mut Vec<Act>) {
    for w in waiting {
        let (name, what, t, id) = match w {
            Waiting::Help(r, name) => (*name, "Wants help", r.t, Some(r.id.as_str())),
            Waiting::Item(i) => {
                let what = if matches!(i.what, What::Failed { .. }) { "Install failed" } else { "Sent a report" };
                (i.who.as_str(), what, i.t, i.id.as_deref())
            }
        };
        let ago = usage::format_ago(t, data.now);
        let row = Row::new(name).sub(what).value(&ago, panes::MUT).on(state.item.as_deref() == Some(&w.id()));
        let row = match id {
            Some(id) => row.buddy(buddy(data, people, id)),
            None => row.sticker(Sticker::Mailbox),
        };
        if row.clickable().show(ui, k).clicked() {
            state.item = Some(w.id());
        }
    }
    if app.inbox.looked && waiting.is_empty() {
        panes::note(ui, k, "Nothing waiting.");
    }
    panes::gap(ui, k, 8.0);
    let mut collect = app.inbox.logs.collecting;
    let words = "What their app did and what broke. Never file names, messages or passwords";
    if app.inbox.looked && panes::sw(ui, k, &mut collect, "Collect everyone\u{2019}s logs", words).clicked() {
        acts.push(Act::Collect(collect));
    }
}

#[allow(clippy::too_many_arguments)]
fn card(app: &App, ui: &mut egui::Ui, p: panes::Page, state: &mut FriendsUi, data: &Data, people: &[Person], w: &Waiting, acts: &mut Vec<Act>) {
    let k = p.k;
    match w {
        Waiting::Help(request, name) => {
            let d = buddy(data, people, &request.id);
            let sub = format!("Wants help, {}", usage::format_ago(request.t, data.now));
            let signed = help::signed_in_as(data.accounts, &app.accounts.alike, &request.id);
            Card::new(name, panes::ER).art(Art::Buddy(&d)).sub(&sub).show(ui, p, |ui| {
                notes(ui, k, &signed);
                panes::gap(ui, k, 10.0);
                pops::help_buttons(app, ui, k, state, request, name, acts);
            });
        }
        Waiting::Item(item) => {
            let failed = matches!(item.what, What::Failed { .. });
            let d = item.id.as_deref().map(|id| buddy(data, people, id));
            let art = d.as_ref().map_or(Art::Sticker(Sticker::Mailbox), Art::Buddy);
            let sub = format!("{}, {}", if failed { "Install failed" } else { "Sent a report" }, usage::format_ago(item.t, data.now));
            let color = if failed { panes::ER } else { panes::AM };
            let name = pack_name(app);
            Card::new(&item.who, color).art(art).sub(&sub).show(ui, p, |ui| {
                match &item.what {
                    What::Report { note: Some(note), .. } => panes::says(ui, k, &format!("\u{201c}{note}\u{201d}"), ""),
                    What::Report { .. } => panes::says(ui, k, "", "Sent their diagnostics without a note."),
                    What::Failed { outcome, .. } => {
                        panes::says(ui, k, &failed_line(item, &name), outcome.error.as_deref().unwrap_or_default());
                    }
                }
                panes::gap(ui, k, 14.0);
                if panes::cta(ui, k, Cta::Full, "Mark it done", true).clicked() {
                    acts.push(Act::Done(item.key.clone(), true));
                }
                panes::bt(ui, k, |ui| {
                    if panes::lk(ui, k, "Copy it for Claude").clicked() {
                        acts.push(Act::Copy(as_text(item, &name), "Copied."));
                    }
                    if let Some(id) = &item.id {
                        if panes::lk_in(ui, k, panes::MUT, "Their card").clicked() {
                            acts.push(Act::Card(id.clone()));
                        }
                    }
                });
            });
        }
    }
}

/// What the owner should know about a name a friend chose themselves.
fn notes(ui: &mut egui::Ui, k: K, signed: &help::SignedIn) {
    if !signed.discord.is_empty() {
        panes::fade(ui, k, &format!("On Discord as{}", signed.discord.replace(['(', ')'], "")));
    }
    if signed.unnamed {
        panes::fade(ui, k, "Not named by you: the name is their own, from Discord.");
    }
    if signed.same_name {
        panes::say(ui, k, 14.0, panes::AM, &format!("Careful: {}.", help::SAME_NAME));
    }
}

fn their_pc(ui: &mut egui::Ui, k: K, pc: Option<&PcInfo>, version: Option<&str>, t: u64) {
    if let Some(v) = version {
        Row::new(&format!("Banada {v}")).dot(panes::CY).thin().show(ui, k);
    }
    let Some(pc) = pc else {
        panes::note(ui, k, "Their Banada is too old to describe the PC.");
        return;
    };
    if !pc.windows.is_empty() {
        Row::new(&pc.windows).dot(panes::CY).thin().show(ui, k);
    }
    let mut parts = Vec::new();
    if pc.memory_mb > 0 {
        parts.push(format!("{} GB", (pc.memory_mb as f64 / 1024.0).round()));
    }
    parts.extend(pc.graphics.iter().map(|g| g.name.clone()));
    if !parts.is_empty() {
        Row::new(&parts.join(", ")).dot(panes::CY).thin().show(ui, k);
    }
    // Judged as it was then: a driver doesn't get older while the item waits.
    for f in pc.check(t, None).iter().filter(|f| f.level > Level::Fine) {
        let color = if f.level == Level::Problem { panes::ER } else { panes::AM };
        // "Disk C:" brings its own colon.
        Row::new(&format!("{}: {}", f.what.trim_end_matches(':'), f.have)).dot(color).thin().show(ui, k);
    }
}

fn likely_why(ui: &mut egui::Ui, k: K, why: Option<(likely::From, String)>) {
    if let Some((from, why)) = why {
        panes::sec(ui, k, "Likely why", from.words(), |ui| {
            panes::say(ui, k, 15.0, panes::TX, &why);
        });
    }
}

/// Beside the card: their PC and, when the facts say, why it happened.
fn side(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, w: &Waiting, acts: &mut Vec<Act>) {
    let (id, pc, version, t) = match w {
        Waiting::Help(r, _) => (Some(r.id.as_str()), r.pc.as_ref(), data.pc(&r.id).and_then(|f| f.version.as_deref()), r.t),
        Waiting::Item(i) => (i.id.as_deref(), i.pc.as_ref(), i.app_version.as_deref(), i.t),
    };
    panes::sec(ui, k, "Their PC", "", |ui| {
        their_pc(ui, k, pc, version, t);
        let logged = id.filter(|id| app.inbox.logs.pcs.iter().any(|p| p.0.id == *id));
        panes::bt(ui, k, |ui| {
            if let Waiting::Item(item) = w {
                if panes::btn(ui, k, Btn::Quiet, "Everything about their PC").clicked() {
                    state.pop = Some(Pop::Details(item.key.clone()));
                }
            }
            if let Some(id) = logged {
                if panes::btn(ui, k, Btn::Quiet, "Their log").clicked() {
                    acts.push(Act::Log(id.to_owned()));
                }
            }
        });
    });
    let why = match w {
        Waiting::Help(..) => likely::why(None, pc, "", t),
        Waiting::Item(item) => match &item.what {
            What::Report { text, .. } => likely::why(None, pc, text, t),
            What::Failed { outcome, .. } => likely::why(outcome.error.as_deref(), pc, "", t),
        },
    };
    likely_why(ui, k, why);
}

/// Everything that came with an item, for its pop-up.
pub fn details(app: &App, ui: &mut egui::Ui, k: K, data: &Data, key: &str) {
    let Some(item) = app.inbox.items.iter().find(|i| i.key == key) else {
        panes::note(ui, k, "That one isn\u{2019}t in the inbox any more.");
        return;
    };
    let ago = usage::format_ago(item.t, data.now);
    panes::lab(ui, k, &format!("{}, {ago}", item.who));
    let text = as_text(item, &pack_name(app));
    egui::ScrollArea::vertical().id_salt("details").max_height(k.l(420.0)).show(ui, |ui| {
        panes::say(ui, k, 13.0, panes::TX, &text);
    });
}

fn answered(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, acts: &mut Vec<Act>) {
    let finished: Vec<&Item> = app.inbox.items.iter().filter(|i| i.state != State::Open).collect();
    panes::sec(ui, k, "Answered", "", |ui| {
        if finished.is_empty() {
            panes::note(ui, k, "Nothing finished yet.");
        }
        let name = pack_name(app);
        for item in finished.iter().take(FINISHED_SHOWN) {
            let mut sub = match &item.what {
                What::Report { note, .. } => note.clone().unwrap_or_else(|| "Sent a report".to_owned()),
                What::Failed { .. } => failed_line(item, &name),
            };
            sub.push_str(&match item.state {
                State::Sorted(t) => format!(". It worked {}.", usage::format_ago(t, data.now)),
                _ => format!(". {}", usage::format_ago(item.t, data.now)),
            });
            Row::new(&item.who).sub(&sub).sticker(Sticker::Mailbox).show_with(ui, k, |ui| {
                if matches!(item.state, State::Sorted(_)) {
                    panes::st(ui, k, panes::MI, "Works now");
                } else if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "Open again", &format!("Open {}\u{2019}s again", item.who)).clicked() {
                    acts.push(Act::Done(item.key.clone(), false));
                }
                if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "Copy", &format!("Copy {}\u{2019}s for Claude", item.who)).clicked() {
                    acts.push(Act::Copy(as_text(item, &name), "Copied."));
                }
                if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "More", &format!("More about {}\u{2019}s", item.who)).clicked() {
                    state.pop = Some(Pop::Details(item.key.clone()));
                }
            });
        }
    });
}

/// The help sessions that are over, newest first, each with its note.
fn helped(app: &App, ui: &mut egui::Ui, k: K, drafts: &mut Drafts, acts: &mut Vec<Act>) {
    panes::sec(ui, k, "People you helped", "", |ui| {
        if app.inbox.past.is_empty() {
            panes::note(ui, k, "Nobody yet.");
        }
        for p in app.inbox.past.iter().take(PAST_SHOWN) {
            ui.push_id((&p.id, &p.session.id), |ui| past(ui, k, p, drafts, acts));
        }
    });
}

fn past(ui: &mut egui::Ui, k: K, p: &Past, drafts: &mut Drafts, acts: &mut Vec<Act>) {
    let key = (p.id.clone(), p.session.id.clone());
    let mut note = drafts.get(&key).unwrap_or(&p.session.note).clone();
    let when = mccp_core::time::local_words(p.session.asked);
    Row::new(&p.who).sub(&format!("{when} \u{b7} {}", p.session.length_words())).plain().show(ui, k);
    notes(ui, k, &p.signed);
    // Named for whose session it is.
    let label = format!("A note about {}. They see it too", p.who);
    let field = panes::input(ui, k, &mut note, Field { label: &label, limit: NOTE_CHARS, ..Field::default() });
    if field.changed() {
        drafts.insert(key.clone(), note.clone());
    }
    let changed = clean_note(&note) != p.session.note;
    let mut save = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && changed;
    if changed {
        panes::bt(ui, k, |ui| save |= panes::btn(ui, k, Btn::Line(panes::CY), "Save the note").clicked());
    }
    if save {
        acts.push(Act::Note(key.0, key.1, note));
    }
    panes::gap(ui, k, 12.0);
}
