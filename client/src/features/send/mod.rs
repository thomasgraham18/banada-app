//! The Send files feature: files from this PC to the owner, through the
//! site (see `banada_core::upload`). Only approved PCs can. One Send runs as
//! one task, a file at a time, so it shows in Activity with Cancel.

mod outbox;
mod pack;
mod view;

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::Duration,
};

use banada_core::{
    catalog::Catalog,
    upload::{self, SendError, Start, MAX_NOTE_CHARS},
};
use banada_ui::{self as kit, plural, Tone};
use eframe::egui;

use crate::{
    features::{Card, Cx, Feature},
    services::{
        deeds::{Deed, Tool},
        tasks::{Ended, Reporter, TaskId},
    },
};
use outbox::{Item, Outbox};

/// Keep trying this long while the site is out of reach.
const PATIENCE: Duration = Duration::from_secs(3 * 60);

/// How one file went, from the task's thread.
struct Outcome {
    upload: String,
    result: Result<(), Failure>,
}

struct Failure {
    /// `None` when the player stopped it.
    why: Option<String>,
    starts_over: bool,
}

enum Action {
    Pick,
    Remove(String),
    Send,
    Cancel(TaskId),
    ClearSent,
}

pub struct SendFiles {
    outbox: Outbox,
    note: String,
    /// The owner's first name, once the site said it.
    owner: Option<String>,
    running: Option<TaskId>,
    /// The uploads that send is of; files added since wait below it.
    batch: Vec<String>,
    outcomes: (Sender<Outcome>, Receiver<Outcome>),
    /// Why a file wasn't added.
    message: Option<String>,
}

impl SendFiles {
    pub fn new() -> Self {
        SendFiles {
            outbox: Outbox::open(crate::services::dirs::data_dir().ok()),
            note: String::new(),
            owner: None,
            running: None,
            batch: Vec::new(),
            outcomes: mpsc::channel(),
            message: None,
        }
    }

    fn owner(&self) -> &str {
        self.owner.as_deref().unwrap_or("the owner")
    }

    fn send(&mut self, cx: &mut Cx) {
        if self.running.is_some() {
            return;
        }
        self.message = None;
        let items = self.outbox.take_stock();
        if items.is_empty() {
            return;
        }
        self.batch = items.iter().map(|i| i.upload.clone()).collect();
        let batch = upload::new_id();
        let note: String = self.note.trim().chars().take(MAX_NOTE_CHARS).collect();
        let owner = self.owner().to_owned();
        let tell = self.outcomes.0.clone();
        let name = format!("Sending {} to {owner}", plural(items.len(), "file"));
        let task = cx.tasks.spawn(name, move |r| run(r, &items, &batch, &note, &owner, &tell));
        cx.tasks.counts_as(task, Deed::Tool(Tool::Send));
        cx.tasks.keep_private(task);
        self.running = Some(task);
        self.note.clear();
    }

    fn perform(&mut self, cx: &mut Cx, action: Action) {
        match action {
            Action::Pick => {
                if let Some(paths) = rfd::FileDialog::new().set_title("Choose files to send").pick_files() {
                    self.message = self.outbox.add(paths);
                }
            }
            Action::Remove(upload) => self.outbox.remove(&upload),
            Action::Send => self.send(cx),
            Action::Cancel(task) => cx.tasks.cancel(task),
            Action::ClearSent => self.outbox.clear_sent(),
        }
    }
}

/// The task: send every file, and say how each went.
fn run(r: &Reporter, items: &[Item], batch: &str, note: &str, owner: &str, tell: &Sender<Outcome>) -> Ended {
    let (server, turn) = match crate::services::account::social_server() {
        Ok(s) => s,
        Err(e) => return Ended::Failed(e.user_message()),
    };
    let total: u64 = items.iter().map(|i| i.size).sum();
    let mut before = 0u64;
    let mut arrived = 0;
    let mut last_problem = String::new();
    for (n, item) in items.iter().enumerate() {
        // A folder is packed here, and what was packed goes away with this turn.
        let packed = item.folder.then(|| {
            r.progress(Some(if total == 0 { 0.0 } else { before as f32 / total as f32 }), format!("Packing {}", item.name));
            pack::zip(&item.path, &item.upload, &|| r.is_cancelled())
        });
        let sender = upload::Sender {
            server: &server,
            cancel: Arc::new(AtomicBool::new(false)),
            sent: Arc::new(AtomicU64::new(0)),
            patience: PATIENCE,
        };
        let status = match items.len() {
            1 => format!("Sending {}", item.name),
            all => format!("Sending {} ({} of {all})", item.name, n + 1),
        };
        // The sending blocks, so it gets a thread, and this one reports.
        let result = packed.transpose().and_then(|zip| {
            let (path, name, size) = match &zip {
                Some(zip) => (zip.path.as_path(), format!("{}.zip", item.name), zip.size),
                None => (item.path.as_path(), item.name.clone(), item.size),
            };
            let start = Start { upload: item.upload.clone(), batch: batch.to_owned(), name, size, note: note.to_owned() };
            thread::scope(|s| {
                let sending = s.spawn(|| sender.send(path, &start));
                while !sending.is_finished() {
                    if r.is_cancelled() {
                        sender.cancel.store(true, Ordering::Relaxed);
                    }
                    let sent = before + sender.sent.load(Ordering::Relaxed);
                    r.progress(Some(if total == 0 { 1.0 } else { sent as f32 / total as f32 }), status.as_str());
                    thread::sleep(Duration::from_millis(100));
                }
                sending.join().unwrap_or(Err(SendError::Offline("it crashed".into())))
            })
        });
        before += item.size;
        if matches!(result, Err(SendError::SignInFirst)) {
            crate::services::account::heard(401, turn);
        }
        let stop = result.as_ref().is_err_and(SendError::stops_all);
        let result = result.map_err(|e| {
            crate::services::log::error_local(format!("send files: {} ({} bytes): {e:?}", item.name, item.size));
            // For the log that is sent: what went wrong, not which file.
            let kind = format!("{e:?}");
            let kind = kind.split(['(', ' ']).next().unwrap_or_default();
            crate::services::log::info(format!("send files: a file of {} bytes didn't go: {kind}", item.size));
            last_problem = e.message(owner);
            let stopped = matches!(e, SendError::Cancelled);
            Failure { why: (!stopped).then(|| last_problem.clone()), starts_over: e.starts_over() }
        });
        arrived += usize::from(result.is_ok());
        let _ = tell.send(Outcome { upload: item.upload.clone(), result });
        if stop {
            break;
        }
    }
    let so_far = format!("{arrived} of {} sent.", plural(items.len(), "file"));
    if arrived == items.len() {
        Ended::Finished(format!("Sent to {owner}."))
    } else if r.is_cancelled() {
        Ended::Cancelled(format!("Stopped. {so_far}"))
    } else if items.len() == 1 {
        Ended::Failed(last_problem)
    } else {
        Ended::Failed(format!("{so_far} {last_problem}"))
    }
}

impl Feature for SendFiles {
    fn id(&self) -> &'static str {
        "send"
    }

    fn title(&self) -> &str {
        "Send files"
    }

    fn icon(&self) -> kit::Icon {
        kit::Icon::Upload
    }

    fn news(&self) -> Option<String> {
        if self.running.is_some() {
            return Some(format!("Sending files to {}", self.owner()));
        }
        match self.outbox.waiting().count() {
            0 => None,
            n => Some(format!("{} not sent yet", plural(n, "file"))),
        }
    }

    fn card(&self) -> Card {
        Card {
            title: "Send files".into(),
            status: match self.outbox.waiting().count() {
                0 => format!("Screenshots, worlds or logs, to {}.", self.owner()),
                n => format!("{} not sent yet.", plural(n, "file")),
            },
            badge: self.running.map(|_| ("Sending".to_owned(), Tone::Accent)),
            action: None,
        }
    }

    fn catalog_changed(&mut self, catalog: &Catalog, _cx: &mut Cx) {
        self.owner.clone_from(&catalog.owner);
    }

    fn poll(&mut self, cx: &mut Cx) {
        while let Ok(Outcome { upload, result }) = self.outcomes.1.try_recv() {
            match result {
                Ok(()) => self.outbox.arrived(&upload, crate::services::local_timestamp()),
                Err(f) => self.outbox.failed(&upload, f.why, f.starts_over),
            }
        }
        if self.running.is_some_and(|t| cx.tasks.get(t).is_none_or(|t| !t.running())) {
            self.running = None;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.message = self.outbox.add(dropped);
        }
        let mut action = None;
        self.draw(ui, cx, &mut action);
        if let Some(action) = action {
            self.perform(cx, action);
        }
    }
}
