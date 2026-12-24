//! The Inbox page: friends who may need help, in one list: who
//! pressed Request help (`help`), their reports and the installs that failed
//! (`desk`), each with what their PC looks like, and the files they sent
//! (`files_card`). At the bottom, "Past help": the sessions that are over,
//! each with a note the owner can write, which the friend sees. The list is
//! read again every few seconds on a background thread, so the dot in the
//! navigation is right on every page.

use crate::pages::friends::FriendsTab;
use std::{
    collections::BTreeMap,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use banada_admin::{
    desk::{self, Item, State, What},
    help_history, usage,
};
use banada_core::{
    pc::{Level, PcInfo},
    remote_help::{clean_note, HelpSession, NOTE_CHARS},
};
use banada_ui::{self as kit, neon};
use eframe::egui::{self, RichText};

use crate::{
    app::{App, Screen},
    layout,
    files_card::{self, FilesUi},
    logs_card::{self, LogsUi},
    help,
    theme::*,
};

const EVERY: Duration = Duration::from_secs(15);
/// How many finished items the page lists.
const FINISHED_SHOWN: usize = 30;
/// How many past help sessions.
const PAST_SHOWN: usize = 50;

/// One past help session, and whose it was.
struct Past {
    id: String,
    who: String,
    signed: help::SignedIn,
    session: HelpSession,
}

fn past(dir: &std::path::Path) -> Vec<Past> {
    let labels = usage::load_labels(dir);
    let accounts = banada_admin::accounts::Accounts::read(dir).unwrap_or_default();
    let alike = banada_admin::accounts::same_names(dir, &accounts, &labels);
    let named = |(id, session): (String, HelpSession)| {
        let signed = help::signed_in_as(&accounts, &alike, &id);
        let who = format!("{}{}", labels.get(&id).cloned().unwrap_or_else(|| usage::unnamed(&id)), signed.discord);
        Past { id, who, signed, session }
    };
    help_history::all(dir).into_iter().map(named).collect()
}

/// What one background read of the folder brings.
type Read = (Vec<Item>, files_card::Found, Vec<Past>, logs_card::Found);

/// The views of the Inbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Needs,
    Files,
    Finished,
    Logs,
}

#[derive(Default)]
pub struct InboxUi {
    /// `None`: not picked since the page was opened.
    tab: Option<Tab>,
    pub(crate) items: Vec<Item>,
    /// The item opened beside the list.
    selected: Option<String>,
    pub files: FilesUi,
    logs: LogsUi,
    past: Vec<Past>,
    /// Notes being written, by install id and session.
    drafts: BTreeMap<(String, String), String>,
    /// Read at least once.
    looked: bool,
    loading: Option<Receiver<Read>>,
    last: Option<Instant>,
}

impl InboxUi {
    pub fn open_items(&self) -> usize {
        self.items.iter().filter(|i| i.state == State::Open).count()
    }

    /// Someone needs help, or sent files the owner hasn't seen.
    #[allow(dead_code)] // the menu's mark, if it wants one
    pub fn needs_a_look(&self) -> bool {
        self.open_items() > 0 || self.files.unseen()
    }

    /// Read the list again at the next frame.
    pub fn look_again(&mut self) {
        self.last = None;
    }
}

/// Every frame, on every page.
pub fn tick(app: &mut App) {
    files_card::tick(app);
    if app.screen != Screen::Friends || app.friends_tab != FriendsTab::Inbox {
        app.inbox.tab = None;
    }
    if app.inbox.tab != Some(Tab::Files) {
        app.inbox.files.left();
    }
    let inbox = &mut app.inbox;
    if let Some(rx) = &inbox.loading {
        match rx.try_recv() {
            Ok((items, files, past, logs)) => {
                inbox.logs.take(logs);
                inbox.past = past;
                inbox.items = items;
                inbox.files.take(files);
                inbox.looked = true;
                inbox.loading = None;
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => inbox.loading = None,
        }
    }
    let Some(ws) = &app.ws else { return };
    if let Some(wait) = inbox.last.and_then(|t| EVERY.checked_sub(t.elapsed())) {
        app.egui.request_repaint_after(wait);
        return;
    }
    let dir = usage::dir_for_site(&ws.site());
    let (tx, rx) = mpsc::channel();
    let ctx = app.egui.clone();
    thread::spawn(move || {
        let _ = tx.send(({
            let hidden = banada_admin::hidden::load(&dir);
            let mut items = desk::items(&dir, usage::now_secs());
            items.retain(|i| i.id.as_ref().is_none_or(|id| !hidden.contains(id)));
            items
        }, files_card::look(&dir), past(&dir), logs_card::look(&dir)));
        ctx.request_repaint();
    });
    inbox.loading = Some(rx);
    inbox.last = Some(Instant::now());
}

/// What was pressed on an item.
enum Act {
    Done(String, bool),
    Copy(String),
    /// Open this friend on the Usage page.
    Friend(String),
    /// Keep the note on a past session: install id, session, note.
    Note(String, String, String),
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let needs = app.inbox.open_items() + app.help.len();
    let new_files = app.inbox.files.unseen();
    // Decided once the folder has been read.
    let tab = app.inbox.tab.unwrap_or(if needs == 0 && new_files { Tab::Files } else { Tab::Needs });
    if app.inbox.looked {
        app.inbox.tab = Some(tab);
    }
    if tab == Tab::Files {
        if let Some(ws) = &app.ws {
            files_card::seen(&mut app.inbox.files, usage::dir_for_site(&ws.site()));
        }
    }
    let mut act = None;
    let mut switch = None;
    let mut files_act = None;
    let mut helping = None;
    let now = usage::now_secs();
    // Taken out while the page borrows the rest of the app.
    let selected_was = app.inbox.selected.take();
    let mut drafts = std::mem::take(&mut app.inbox.drafts);
    let mut logs = std::mem::take(&mut app.inbox.logs);
    let name = |pack: &str| app.plan_for(pack).map_or_else(|| pack.to_owned(), |p| p.manifest.name.clone());
    let (open, finished): (Vec<&Item>, Vec<&Item>) = app.inbox.items.iter().partition(|i| i.state == State::Open);
    let status = (app.progress.clone(), app.status.clone(), app.busy.clone());
    let mut picked = None;
    let mut selected = selected_was;
    let mut logs_switch = None;
    layout::page(ui, "inbox", |ui| {
        layout::header(ui, "Inbox", "Help requests, reports, failed installs and files from friends.", |_| ());
        crate::mods_page::status_line(ui, &status.0, &status.1, &status.2);
        let files: usize = app.inbox.files.count();
        let labels = [
            format!("Needs you ({needs})"),
            format!("Files ({files})"),
            format!("Finished ({})", finished.len()),
            "Logs".to_owned(),
        ];
        let tabs = [Tab::Needs, Tab::Files, Tab::Finished, Tab::Logs];
        let chosen = tabs.iter().position(|t| *t == tab).unwrap_or(0);
        if let Some(i) = kit::tabs(ui, &labels.each_ref().map(String::as_str), chosen) {
            picked = Some(tabs[i]);
        }
        ui.add_space(kit::BOARD_GAP);
        if !app.inbox.looked {
            ui.spinner();
        }
        match tab {
            Tab::Needs => {
                if !open.iter().any(|i| Some(&i.key) == selected.as_ref()) {
                    selected = open.first().map(|i| i.key.clone());
                }
                let parts = [neon::column(1.0, 0), neon::column(1.3, 1), neon::column(1.0, 0)];
                neon::columns(ui, &parts, |ui, column| match column {
                    0 => {
                        layout::card(ui, "Waiting", |_| (), |ui| {
                            if app.inbox.looked && open.is_empty() {
                                neon::note(ui, "Nothing waiting.");
                            }
                            for item in &open {
                                let (dot, kind) = match &item.what {
                                    What::Report { .. } => (kit::pal::amber(), "report"),
                                    What::Failed { .. } => (kit::pal::error(), "failed"),
                                };
                                let line = usage::format_ago(item.t, now);
                                let chosen = selected.as_ref() == Some(&item.key);
                                if layout::rail_row(ui, dot, &item.who, &line, Some((kind, dot)), chosen).clicked() {
                                    selected = Some(item.key.clone());
                                }
                                neon::rule(ui);
                            }
                        });
                        if !app.inbox.past.is_empty() {
                            ui.add_space(neon::section_gap());
                            let count = app.inbox.past.len().to_string();
                            neon::fold(ui, "past-help", "Past help", &count, false, |ui| draw_past(ui, &app.inbox.past, &mut drafts, &mut act));
                        }
                    }
                    1 => {
                        if app.inbox.looked && open.is_empty() && app.help.len() == 0 {
                            neon::note(ui, "Nobody needs help right now.");
                        }
                        helping = help::cards(&app.help, ui, |ui, request| draw_pc(ui, request.pc.as_ref(), request.t));
                        if let Some(item) = open.iter().find(|i| Some(&i.key) == selected.as_ref()) {
                            let color = match &item.what {
                                What::Report { .. } => kit::pal::amber(),
                                What::Failed { .. } => kit::pal::error(),
                            };
                            neon::panel(ui, color, |ui| draw_item(ui, item, &name, now, &mut act));
                        }
                    }
                    _ => {
                        layout::card(ui, "Files from friends", |_| (), |ui| files_act = files_card::draw(&app.inbox.files, ui, now));
                        if let Some(ws) = &app.ws {
                            ui.add_space(neon::section_gap());
                            logs_switch = logs_card::draw(&mut logs, ui, &usage::dir_for_site(&ws.site()), now);
                        }
                    }
                });
            }
            Tab::Files => files_act = files_card::draw(&app.inbox.files, ui, now),
            Tab::Finished => {
                let shown = finished.len().min(FINISHED_SHOWN);
                kit::board(ui, 0.5, &kit::alternating(0..shown), |ui, i| draw_item(ui, finished[i], &name, now, &mut act));
                draw_past(ui, &app.inbox.past, &mut drafts, &mut act);
                if finished.is_empty() && app.inbox.past.is_empty() {
                    ui.label(RichText::new("Nothing finished yet.").color(kit::pal::muted()));
                }
            }
            Tab::Logs => {
                if let Some(ws) = &app.ws {
                    switch = logs_card::draw(&mut logs, ui, &usage::dir_for_site(&ws.site()), now);
                }
            }
        }
    });
    if picked.is_some() {
        app.inbox.tab = picked;
    }
    app.inbox.selected = selected;
    let switch = switch.or(logs_switch);

    app.inbox.drafts = drafts;
    app.inbox.logs = logs;
    if let (Some(collect), Some(ws)) = (switch, &app.ws) {
        match banada_admin::diag::set_collecting(&usage::dir_for_site(&ws.site()), collect) {
            Ok(()) => {
                app.inbox.loading = None;
                app.inbox.look_again();
            }
            Err(e) => app.status = Some((format!("Couldn't save that: {e}"), true)),
        }
    }
    if let Some(todo) = helping {
        help::perform(app, ui.ctx(), todo);
    }
    if let Some(act) = files_act {
        files_card::perform(app, act);
    }
    match act {
        Some(Act::Done(key, done)) => {
            let Some(ws) = &app.ws else { return };
            match desk::set_done(&usage::dir_for_site(&ws.site()), &key, done, now) {
                Ok(()) => {
                    // Show it now; the next read confirms it.
                    if let Some(item) = app.inbox.items.iter_mut().find(|i| i.key == key) {
                        item.state = if done { State::Done } else { State::Open };
                    }
                    app.inbox.loading = None;
                    app.inbox.look_again();
                }
                Err(e) => app.status = Some((format!("Couldn't save that: {e}"), true)),
            }
        }
        Some(Act::Copy(text)) => {
            ui.ctx().copy_text(text);
            app.status = Some(("Copied.".to_owned(), false));
        }
        Some(Act::Friend(id)) => {
            app.go_to(Screen::Friends, crate::pages::Tab::Friends(FriendsTab::Everyone));
            app.usage_focus = Some(id);
        }
        Some(Act::Note(id, session, note)) => {
            let Some(ws) = &app.ws else { return };
            match help_history::set_note(&usage::dir_for_site(&ws.site()), &id, &session, &note) {
                Ok(()) => {
                    // Show it now; the next read confirms it.
                    if let Some(p) = app.inbox.past.iter_mut().find(|p| p.id == id && p.session.id == session) {
                        p.session.note = clean_note(&note);
                    }
                    app.inbox.drafts.remove(&(id, session));
                    app.inbox.loading = None;
                    app.inbox.look_again();
                    app.status = Some(("Note saved. They see it on their Activity page.".to_owned(), false));
                }
                Err(e) => app.status = Some((format!("Couldn't save that: {e}"), true)),
            }
        }
        None => {}
    }
}

/// The help sessions that are over, newest first, each with its note.
fn draw_past(ui: &mut egui::Ui, past: &[Past], drafts: &mut BTreeMap<(String, String), String>, act: &mut Option<Act>) {
    if past.is_empty() {
        return;
    }
    ui.add_space(8.0);
    kit::section_label(ui, &format!("Past help ({})", past.len()));
    ui.add_space(8.0);
    ui.scope(|ui| {
            for p in past.iter().take(PAST_SHOWN) {
                let key = (p.id.clone(), p.session.id.clone());
                let mut note = drafts.get(&key).unwrap_or(&p.session.note).clone();
                kit::card(ui, |ui| {
                    let who = ui
                        .horizontal_wrapped(|ui| {
                            let who = ui.label(RichText::new(&p.who).font(bold(14.0)).color(kit::pal::text()));
                            help::name_notes(ui, &p.signed);
                            let when = mccp_core::time::local_words(p.session.asked);
                            ui.label(RichText::new(format!("{when} · {}", p.session.length_words())).color(kit::pal::text_body()));
                            who.id
                        })
                        .inner;
                    let changed = clean_note(&note) != p.session.note;
                    let (field, save) = kit::split_row(
                        ui,
                        |ui| {
                            let width = ui.available_width();
                            let edit = egui::TextEdit::singleline(&mut note)
                                .id_salt(&key)
                                .char_limit(NOTE_CHARS)
                                .desired_width(width)
                                .hint_text(RichText::new("A note about it (they see it too)").color(kit::pal::muted()));
                            // Named for whose session it is.
                            ui.add(edit).labelled_by(who)
                        },
                        |ui| kit::small_button(ui, "Save note", changed),
                    );
                    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if field.changed() {
                        drafts.insert(key.clone(), note.clone());
                    }
                    if save || (entered && changed) {
                        *act = Some(Act::Note(key.0.clone(), key.1.clone(), note.clone()));
                    }
                });
                ui.add_space(8.0);
            }
        });
}

fn draw_item(ui: &mut egui::Ui, item: &Item, name: &dyn Fn(&str) -> String, now: u64, act: &mut Option<Act>) {
    kit::card(ui, |ui| {
        let ((), (toggle, copy)) = kit::split_row(
            ui,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    match &item.id {
                        Some(id) => {
                            if kit::link(ui, &item.who, kit::pal::text(), true) {
                                *act = Some(Act::Friend(id.clone()));
                            }
                        }
                        None => drop(ui.label(RichText::new(&item.who).font(bold(14.0)).color(kit::pal::text()))),
                    }
                    match (&item.what, item.state) {
                        (_, State::Done) => kit::badge(ui, "done", kit::Tone::Neutral),
                        (_, State::Sorted(_)) => kit::badge(ui, "works now", kit::Tone::Ok),
                        (What::Report { .. }, _) => kit::badge(ui, "report", kit::Tone::Accent),
                        (What::Failed { .. }, _) => kit::badge(ui, "failed", kit::Tone::Error),
                    };
                    let mut line = usage::format_ago(item.t, now);
                    if let Some(v) = &item.app_version {
                        line.push_str(&format!(" · Banada {v}"));
                    }
                    ui.label(RichText::new(line).color(kit::pal::text_body()));
                });
            },
            |ui| {
                // Right to left: the first button added is the rightmost.
                let toggle = match item.state {
                    State::Open => kit::small_button(ui, "Done", true),
                    State::Done => kit::small_button(ui, "Open again", true),
                    State::Sorted(_) => false,
                };
                (toggle, kit::small_button(ui, "Copy", true))
            },
        );
        if toggle {
            *act = Some(Act::Done(item.key.clone(), item.state == State::Open));
        }
        if copy {
            *act = Some(Act::Copy(as_text(item, name)));
        }
        match &item.what {
            What::Report { note, .. } => match note {
                Some(note) => drop(ui.label(RichText::new(format!("\u{201c}{note}\u{201d}")).color(kit::pal::text()))),
                None => drop(ui.label(RichText::new("Sent their diagnostics without a note.").color(kit::pal::muted()))),
            },
            What::Failed { outcome, .. } => {
                ui.label(RichText::new(failed_line(item, name)).color(kit::pal::text()));
                if let Some(error) = &outcome.error {
                    ui.label(RichText::new(error).color(if item.state == State::Open { kit::pal::error() } else { kit::pal::text_body() }));
                }
            }
        }
        if let State::Sorted(t) = item.state {
            ui.label(RichText::new(format!("It worked {}.", usage::format_ago(t, now))).color(kit::pal::mint()));
        }
        draw_pc(ui, item.pc.as_ref(), item.t);
        if let What::Report { text, .. } = &item.what {
            egui::CollapsingHeader::new(RichText::new("Diagnostics").color(kit::pal::text_body())).id_salt(&item.key).show(ui, |ui| {
                ui.label(RichText::new(text).font(mono(12.0)).color(kit::pal::text_body()));
            });
        }
    });
}

/// The friend's PC on one line, and anything about it that may be the reason.
fn draw_pc(ui: &mut egui::Ui, pc: Option<&PcInfo>, t: u64) {
    let Some(pc) = pc else {
        ui.label(RichText::new("Their Banada is too old to describe the PC.").color(kit::pal::muted()));
        return;
    };
    ui.label(RichText::new(pc.summary()).font(mono(12.0)).color(kit::pal::muted()));
    // Judged as it was then: a driver doesn't get older while the item waits.
    // Rows of text only: no need for the height of a button.
    ui.spacing_mut().interact_size.y = 18.0;
    for f in pc.check(t, None).iter().filter(|f| f.level > Level::Fine) {
        let color = if f.level == Level::Problem { kit::pal::error() } else { kit::pal::amber() };
        ui.horizontal_wrapped(|ui| {
            kit::dot(ui, color, 8.0);
            // "Disk C:" brings its own colon.
            ui.label(RichText::new(format!("{}: {}", f.what.trim_end_matches(':'), f.have)).color(color));
        });
    }
}

/// "Installing Our SMP 1.0.4 failed 3 times".
fn failed_line(item: &Item, name: &dyn Fn(&str) -> String) -> String {
    let What::Failed { pack, outcome, times } = &item.what else { return String::new() };
    if outcome.action == "help" {
        return match *times {
            1 => "Request help didn't get through".into(),
            n => format!("Request help didn't get through {n} times"),
        };
    }
    let verb = match outcome.action.as_str() {
        "update" => "Updating",
        "repair" => "Repairing",
        "remove" => "Removing",
        "download" => "Downloading",
        _ => "Installing",
    };
    let mut line = format!("{verb} {}", name(pack));
    if !outcome.pack_version.is_empty() {
        line.push_str(&format!(" {}", outcome.pack_version));
    }
    line.push_str(" failed");
    if *times > 1 {
        line.push_str(&format!(" {times} times"));
    }
    line
}

/// The whole item as text, to paste somewhere.
fn as_text(item: &Item, name: &dyn Fn(&str) -> String) -> String {
    let mut parts = vec![format!("{}, {}", item.who, usage::format_utc(item.t))];
    match &item.what {
        What::Report { note, .. } => parts.extend(note.clone()),
        What::Failed { outcome, .. } => {
            parts.push(failed_line(item, name));
            parts.extend(outcome.error.clone());
        }
    }
    parts.extend(item.pc.as_ref().map(|pc| pc.summary()));
    if let What::Report { text, .. } = &item.what {
        parts.push(format!("\n{text}"));
    }
    parts.join("\n")
}
