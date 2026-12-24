//! The Inbox's "Files": what friends sent, and the folder it lands in. Files
//! are shown in Explorer, moved or deleted from here, never opened.

use banada_admin::{
    uploads::{Batch, Record},
    usage,
};
use banada_ui::{
    format::human_size,
    panes::{self, Btn, Row, Size, K},
    plural,
    sticker::Sticker,
};
use eframe::egui;

use crate::{app::App, files_card::Act as Do, help};

use super::{Act, Data, FriendsUi, Person, Pop};

/// Files of a batch listed before "And N more".
const SHOWN: usize = 12;

fn key(b: &Batch) -> String {
    format!("{}:{}", b.id, b.files.first().map_or("", |f| f.upload.as_str()))
}

/// The list at the left: one row a batch.
pub fn senders(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, people: &[Person]) {
    let files = &app.inbox.files;
    if !files.batches.iter().any(|b| Some(key(b)) == state.batch) {
        state.batch = None;
    }
    if files.batches.is_empty() {
        panes::note(ui, k, "Nothing sent.");
    }
    for b in &files.batches {
        let bytes = b.files.iter().map(|f| f.size).sum();
        let sub = format!("{}, {}", plural(b.files.len(), "file"), human_size(bytes));
        let on = state.batch == Some(key(b));
        let row = Row::new(&b.who).sub(&sub).on(on).clickable();
        let buddy = people.iter().find(|p| p.pcs.contains(&b.id)).and_then(|p| p.buddy);
        let row = row.buddy(buddy.unwrap_or_else(|| data.buddy_of(&b.id, &b.id)));
        if row.show(ui, k).clicked() {
            state.batch = (!on).then(|| key(b));
        }
    }
}

pub fn batches(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, acts: &mut Vec<Act>) {
    panes::sec(ui, k, "From your friends", "", |ui| {
        let files = &app.inbox.files;
        if files.batches.is_empty() {
            panes::empty(ui, k, Sticker::Mailbox, "No files", "What friends send with Send files shows up here.");
        }
        // One picked at the left shows alone.
        let one = state.batch.clone();
        for b in files.batches.iter().filter(|b| one.as_ref().is_none_or(|s| *s == key(b))) {
            ui.push_id(key(b), |ui| batch(app, ui, k, state, data, b, acts));
        }
    });
}

fn delete(state: &mut FriendsUi, which: Vec<String>, words: String) {
    state.pop = Some(Pop::DeleteFiles(which, words));
}

fn batch(app: &App, ui: &mut egui::Ui, k: K, state: &mut FriendsUi, data: &Data, b: &Batch, acts: &mut Vec<Act>) {
    let files = &app.inbox.files;
    let idle = files.working.is_none();
    let all: Vec<String> = b.files.iter().map(|f| f.upload.clone()).collect();
    let signed = files.signed.get(&b.id).cloned().unwrap_or_default();
    let bytes = b.files.iter().map(|f| f.size).sum();
    let who = format!("{}{}", b.who, signed.discord);
    let sub = format!("{} \u{b7} {} \u{b7} {}", plural(all.len(), "file"), human_size(bytes), usage::format_ago(b.t, data.now));
    let fresh = all.iter().any(|u| files.fresh.contains(u));
    Row::new(&who).sub(&sub).tail(if fresh { "new" } else { "" }, panes::MI).show(ui, k);
    if signed.unnamed {
        panes::fade(ui, k, "Not named by you: the name is their own, from Discord.");
    }
    if signed.same_name {
        panes::say(ui, k, 14.0, panes::AM, &format!("Careful: {}.", help::SAME_NAME));
    }
    if !b.note.is_empty() {
        panes::quote(ui, k, &b.note);
    }
    for f in b.files.iter().take(SHOWN) {
        file(ui, k, state, f, idle, acts);
    }
    if b.files.len() > SHOWN {
        egui::CollapsingHeader::new(format!("And {} more", b.files.len() - SHOWN)).id_salt("more").show(ui, |ui| {
            for f in b.files.iter().skip(SHOWN) {
                file(ui, k, state, f, idle, acts);
            }
        });
    }
    if all.len() > 1 {
        let look = |b| if idle { b } else { Btn::Off };
        panes::bt(ui, k, |ui| {
            if panes::btn(ui, k, look(Btn::Line(panes::CY)), "Move them all to\u{2026}").clicked() && idle {
                acts.push(Act::Files(Do::SaveTo(all.clone())));
            }
            if panes::btn(ui, k, look(Btn::Quiet), "Delete all").clicked() && idle {
                let words = format!("All {} from {}. They\u{2019}re gone for good.", plural(all.len(), "file"), b.who);
                delete(state, all.clone(), words);
            }
        });
    }
    panes::gap(ui, k, 18.0);
}

fn file(ui: &mut egui::Ui, k: K, state: &mut FriendsUi, f: &Record, idle: bool, acts: &mut Vec<Act>) {
    Row::new(&f.name).sub(&human_size(f.size)).show_with(ui, k, |ui| {
        let called = |verb: &str| format!("{verb} {}", f.name);
        if panes::button(ui, k, Btn::Quiet, Size::Usual, "Open folder", &called("Open the folder of")).clicked() {
            acts.push(Act::Files(Do::Show(f.path.clone())));
        }
        let look = if idle { Btn::Quiet } else { Btn::Off };
        if panes::button(ui, k, look, Size::Usual, "Move to\u{2026}", &called("Move")).clicked() && idle {
            acts.push(Act::Files(Do::SaveTo(vec![f.upload.clone()])));
        }
        if panes::button(ui, k, look, Size::Usual, "Delete", &called("Delete")).clicked() && idle {
            delete(state, vec![f.upload.clone()], format!("{}. It\u{2019}s gone for good.", f.name));
        }
    });
}

pub fn folder(app: &App, ui: &mut egui::Ui, k: K, acts: &mut Vec<Act>) {
    panes::sec(ui, k, "Where they go", "", |ui| {
        let folder = &app.inbox.files.folder;
        match folder {
            None => {
                panes::loading(ui, k, "Looking\u{2026}");
                return;
            }
            Some(Err(why)) => {
                let words = format!("The setting for friends\u{2019} files can\u{2019}t be read ({why}). Choose the folder again.");
                panes::say(ui, k, 14.0, panes::ER, &words);
            }
            Some(Ok(dir)) => {
                Row::new("Friends\u{2019} files go in").sub(&dir.display().to_string()).sticker(Sticker::Mailbox).show(ui, k);
            }
        }
        panes::bt(ui, k, |ui| {
            if matches!(folder, Some(Ok(_))) && panes::btn(ui, k, Btn::Quiet, "Open").clicked() {
                acts.push(Act::Files(Do::OpenFolder));
            }
            if panes::btn(ui, k, Btn::Line(panes::CY), "Change").clicked() {
                acts.push(Act::Files(Do::ChangeFolder));
            }
        });
        panes::fade(ui, k, "Files are checked before they land here. Changing the folder leaves the old ones where they are.");
    });
}
