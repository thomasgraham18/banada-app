//! Background tasks shared by every feature, so Activity can show them all
//! and the window knows when closing would interrupt something.
//!
//! Two ways in:
//! - `spawn`: run a closure on its own thread. It reports progress through a
//!   `Reporter` and returns how it ended. A panic becomes `Failed`.
//! - `track`: a feature that runs work on its own thread (Mods has its own
//!   worker) registers the work here and reports for it from the UI thread
//!   (`update`, `finish`).
//!
//! Either way a task ends exactly once: the first `Ended` wins and anything
//! after is ignored. `poll` (UI thread, every frame) hands out each ending
//! once, so the shell can turn it into a notification.

use std::{
    collections::{HashMap, HashSet},
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::Instant,
};

use banada_core::{buddy::Doing, pc_card::PackNews};

use super::deeds::Deed;

pub type TaskId = u64;

/// Asks the UI to draw a new frame (so it picks up messages promptly).
pub type Repaint = Arc<dyn Fn() + Send + Sync>;

/// How a task ended. The text is a plain-English sentence for the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    Finished(String),
    Failed(String),
    Cancelled(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum TaskState {
    Running,
    Ended(Ended),
}

/// What Activity shows about one task.
#[derive(Clone, Debug)]
pub struct TaskInfo {
    pub id: TaskId,
    /// e.g. "Installing example-game".
    pub name: String,
    /// 0.0 to 1.0, or `None` while there is no measurable progress.
    pub fraction: Option<f32>,
    /// What it's doing right now, e.g. "Downloading pack".
    pub status: String,
    /// Whether Cancel would do anything right now.
    pub cancellable: bool,
    pub state: TaskState,
    /// What it counts as for the buddy, if it finishes well.
    pub deed: Option<Deed>,
    /// What friends see while it runs.
    pub doing: Option<Doing>,
    /// The pack it installs or updates, remembered if it finishes well.
    pub news: Option<PackNews>,
    /// Cancel was pressed: later progress keeps saying "Cancelling…" and
    /// doesn't offer Cancel again.
    cancel_requested: bool,
}

const CANCELLING: &str = "Cancelling…";

impl TaskInfo {
    pub fn running(&self) -> bool {
        self.state == TaskState::Running
    }
}

enum Msg {
    Progress {
        id: TaskId,
        fraction: Option<f32>,
        status: String,
    },
    Ended {
        id: TaskId,
        ended: Ended,
    },
}

/// Handed to a spawned task's closure: report progress, check for Cancel.
pub struct Reporter {
    id: TaskId,
    tx: Sender<Msg>,
    cancel: Arc<AtomicBool>,
    repaint: Repaint,
}

impl Reporter {
    pub fn progress(&self, fraction: Option<f32>, status: impl Into<String>) {
        let _ = self.tx.send(Msg::Progress {
            id: self.id,
            fraction,
            status: status.into(),
        });
        (self.repaint)();
    }

    /// The flag itself, for code that checks it while it works.
    pub fn cancel_flag(&self) -> &AtomicBool {
        &self.cancel
    }

    #[cfg_attr(not(test), allow(dead_code))] // for future task code
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// How many ended tasks Activity keeps listing.
const KEEP_ENDED: usize = 20;

pub struct Tasks {
    next_id: TaskId,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    /// Oldest first.
    tasks: Vec<TaskInfo>,
    cancels: HashMap<TaskId, Arc<AtomicBool>>,
    /// When each running task began, for the log.
    began: HashMap<TaskId, Instant>,
    /// Tasks whose messages name the player's own files (see `keep_private`).
    private: HashSet<TaskId>,
    /// Endings not yet handed out by `poll`.
    just_ended: Vec<(TaskInfo, Ended)>,
    repaint: Repaint,
}

impl Tasks {
    pub fn new(repaint: Repaint) -> Self {
        let (tx, rx) = mpsc::channel();
        Tasks {
            next_id: 1,
            tx,
            rx,
            tasks: Vec::new(),
            cancels: HashMap::new(),
            began: HashMap::new(),
            private: HashSet::new(),
            just_ended: Vec::new(),
            repaint,
        }
    }

    fn add(&mut self, name: String, cancel: Option<Arc<AtomicBool>>) -> TaskId {
        let id = self.next_id;
        self.next_id += 1;
        super::log::info(format!("task {id} started: {name}"));
        self.began.insert(id, Instant::now());
        self.tasks.push(TaskInfo {
            id,
            name,
            fraction: None,
            status: String::new(),
            cancellable: cancel.is_some(),
            state: TaskState::Running,
            deed: None,
            doing: None,
            news: None,
            cancel_requested: false,
        });
        if let Some(cancel) = cancel {
            self.cancels.insert(id, cancel);
        }
        id
    }

    /// Run `work` on a new thread. It must return how it ended; a panic is
    /// reported as `Failed` with a friendly message.
    /// Run `work` on its own thread as a task (app updates use this; Mods
    /// has its own worker and uses `track`).
    pub fn spawn<F>(&mut self, name: impl Into<String>, work: F) -> TaskId
    where
        F: FnOnce(&Reporter) -> Ended + Send + 'static,
    {
        let cancel = Arc::new(AtomicBool::new(false));
        let id = self.add(name.into(), Some(cancel.clone()));
        let reporter = Reporter {
            id,
            tx: self.tx.clone(),
            cancel,
            repaint: self.repaint.clone(),
        };
        let started = thread::Builder::new()
            .name(format!("task-{id}"))
            .spawn(move || {
                let ended = catch_unwind(AssertUnwindSafe(|| work(&reporter)))
                    .unwrap_or_else(|_| Ended::Failed(UNEXPECTED.into()));
                let _ = reporter.tx.send(Msg::Ended { id, ended });
                (reporter.repaint)();
            });
        if started.is_err() {
            self.end(
                id,
                Ended::Failed("Couldn't start the task. Please try again.".into()),
            );
        }
        id
    }

    /// Register work that runs elsewhere (a feature's own worker thread).
    /// `cancel` is the flag that work checks, if it can be cancelled.
    pub fn track(&mut self, name: impl Into<String>, cancel: Option<Arc<AtomicBool>>) -> TaskId {
        self.add(name.into(), cancel)
    }

    /// When this task finishes well, it helps the buddy grow.
    pub fn counts_as(&mut self, id: TaskId, deed: Deed) {
        if let Some(t) = self.get_running_mut(id) {
            t.deed = Some(deed);
        }
    }

    /// Friends may see this while the task runs.
    pub fn shows_as(&mut self, id: TaskId, doing: Doing) {
        if let Some(t) = self.get_running_mut(id) {
            t.doing = Some(doing);
        }
    }

    /// This task installs or updates a pack: news if it finishes well
    /// (`t` is filled in then).
    pub fn announces(&mut self, id: TaskId, news: PackNews) {
        if let Some(t) = self.get_running_mut(id) {
            t.news = Some(news);
        }
    }

    /// Progress for a tracked task. Ignored once it has ended.
    pub fn update(&mut self, id: TaskId, fraction: Option<f32>, status: impl Into<String>) {
        if let Some(t) = self.get_running_mut(id) {
            t.fraction = fraction.map(|f| f.clamp(0.0, 1.0));
            if !t.cancel_requested {
                t.status = status.into();
            }
        }
    }

    /// Whether Cancel is offered right now (e.g. not once files are being
    /// replaced). Never offered again once Cancel was pressed.
    pub fn set_cancellable(&mut self, id: TaskId, cancellable: bool) {
        let has_flag = self.cancels.contains_key(&id);
        if let Some(t) = self.get_running_mut(id) {
            t.cancellable = cancellable && has_flag && !t.cancel_requested;
        }
    }

    /// End a tracked task. Only the first call counts.
    pub fn finish(&mut self, id: TaskId, ended: Ended) {
        self.end(id, ended);
    }

    /// Ask a task to stop. It ends (as `Cancelled`, or however it really
    /// ended) when the work notices.
    pub fn cancel(&mut self, id: TaskId) {
        let cancellable = self.get(id).is_some_and(|t| t.running() && t.cancellable);
        if let (true, Some(flag)) = (cancellable, self.cancels.get(&id)) {
            flag.store(true, Ordering::Relaxed);
            if let Some(t) = self.get_running_mut(id) {
                t.status = CANCELLING.into();
                t.cancellable = false;
                t.cancel_requested = true;
            }
        }
    }

    /// This task's messages may name the player's own files: keep them out
    /// of the log that is sent by itself.
    pub fn keep_private(&mut self, id: TaskId) {
        self.private.insert(id);
    }

    /// Apply messages from task threads, then hand out every task that ended
    /// since the last call (each exactly once).
    pub fn poll(&mut self) -> Vec<(TaskInfo, Ended)> {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Progress {
                    id,
                    fraction,
                    status,
                } => self.update(id, fraction, status),
                Msg::Ended { id, ended } => self.end(id, ended),
            }
        }
        std::mem::take(&mut self.just_ended)
    }

    fn end(&mut self, id: TaskId, ended: Ended) {
        let began = self.began.get(&id).copied();
        let private = self.private.remove(&id);
        let Some(t) = self.get_running_mut(id) else {
            return; // Unknown, or already ended: the first ending wins.
        };
        let took = began.map_or_else(String::new, |at| {
            format!(" after {}", banada_core::trace::secs(at.elapsed()))
        });
        match &ended {
            _ if private => {
                let how = match &ended {
                    Ended::Finished(_) => "finished",
                    Ended::Failed(m) => {
                        super::log::error_local(format!("task {id} failed: {m}"));
                        "failed"
                    }
                    Ended::Cancelled(_) => "cancelled",
                };
                super::log::info(format!("task {id} {how}{took}"));
            }
            Ended::Finished(m) => super::log::info(format!("task {id} finished{took}: {m}")),
            Ended::Failed(m) => {
                super::log::error(format!("task {id} failed{took}, at \"{}\": {m}", t.status))
            }
            Ended::Cancelled(m) => super::log::info(format!(
                "task {id} cancelled{took}, at \"{}\": {m}",
                t.status
            )),
        }
        t.state = TaskState::Ended(ended.clone());
        t.cancellable = false;
        if matches!(ended, Ended::Finished(_)) {
            t.fraction = Some(1.0);
        }
        let info = t.clone();
        self.cancels.remove(&id);
        self.began.remove(&id);
        self.just_ended.push((info, ended));
        self.prune();
    }

    /// Forget the oldest ended tasks beyond `KEEP_ENDED`.
    fn prune(&mut self) {
        let ended = self.tasks.iter().filter(|t| !t.running()).count();
        let mut extra = ended.saturating_sub(KEEP_ENDED);
        self.tasks.retain(|t| {
            if extra > 0 && !t.running() {
                extra -= 1;
                false
            } else {
                true
            }
        });
    }

    pub fn get(&self, id: TaskId) -> Option<&TaskInfo> {
        self.tasks.iter().find(|t| t.id == id)
    }

    fn get_running_mut(&mut self, id: TaskId) -> Option<&mut TaskInfo> {
        self.tasks.iter_mut().find(|t| t.id == id && t.running())
    }

    /// Every task still listed (running, and the last few that ended), oldest first.
    #[cfg(test)]
    pub fn all(&self) -> &[TaskInfo] {
        &self.tasks
    }

    pub fn running(&self) -> impl Iterator<Item = &TaskInfo> {
        self.tasks.iter().filter(|t| t.running())
    }

    pub fn any_running(&self) -> bool {
        self.running().next().is_some()
    }

    /// Drop every ended task from the list.
    pub fn clear_ended(&mut self) {
        self.tasks.retain(TaskInfo::running);
    }
}

const UNEXPECTED: &str = "Something unexpected went wrong. Please try again, and tell the \
                          person who runs the server if it keeps happening.";

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn tasks() -> Tasks {
        Tasks::new(Arc::new(|| {}))
    }

    /// Poll until `n` endings have arrived (or fail after a few seconds).
    fn wait_for(tasks: &mut Tasks, n: usize) -> Vec<(TaskInfo, Ended)> {
        let start = Instant::now();
        let mut out = Vec::new();
        while out.len() < n {
            out.extend(tasks.poll());
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "timed out waiting for tasks"
            );
            thread::sleep(Duration::from_millis(5));
        }
        out
    }

    #[test]
    fn spawned_task_reports_progress_and_ends_once() {
        let mut t = tasks();
        let (go_tx, go_rx) = mpsc::channel::<()>();
        let id = t.spawn("Work", move |r| {
            r.progress(Some(0.5), "Halfway");
            go_rx.recv().unwrap();
            Ended::Finished("Done.".into())
        });
        // Progress arrives while it's still running.
        let start = Instant::now();
        while t.get(id).unwrap().status != "Halfway" {
            assert!(t.poll().is_empty());
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(t.get(id).unwrap().fraction, Some(0.5));
        assert!(t.any_running());

        go_tx.send(()).unwrap();
        let ended = wait_for(&mut t, 1);
        assert_eq!(ended[0].1, Ended::Finished("Done.".into()));
        assert_eq!(ended[0].0.id, id);
        assert!(!t.any_running());
        // Handed out once only.
        thread::sleep(Duration::from_millis(20));
        assert!(t.poll().is_empty());
    }

    #[test]
    fn a_panic_becomes_a_friendly_failure() {
        let mut t = tasks();
        t.spawn("Boom", |_| panic!("bug"));
        let ended = wait_for(&mut t, 1);
        assert!(matches!(&ended[0].1, Ended::Failed(m) if m.starts_with("Something unexpected")));
    }

    #[test]
    fn cancel_sets_the_flag_the_task_sees() {
        let mut t = tasks();
        let id = t.spawn("Long", |r| {
            let start = Instant::now();
            while !r.is_cancelled() {
                if start.elapsed() > Duration::from_secs(5) {
                    return Ended::Failed("never cancelled".into());
                }
                thread::sleep(Duration::from_millis(2));
            }
            Ended::Cancelled("Stopped.".into())
        });
        assert!(t.get(id).unwrap().cancellable);
        t.cancel(id);
        assert!(!t.get(id).unwrap().cancellable, "no second cancel");
        let ended = wait_for(&mut t, 1);
        assert_eq!(ended[0].1, Ended::Cancelled("Stopped.".into()));
    }

    #[test]
    fn tracked_tasks_end_exactly_once() {
        let mut t = tasks();
        let flag = Arc::new(AtomicBool::new(false));
        let id = t.track("Installing a", Some(flag.clone()));
        t.update(id, Some(2.0), "Copying");
        assert_eq!(t.get(id).unwrap().fraction, Some(1.0), "clamped");

        t.set_cancellable(id, false);
        t.cancel(id);
        assert!(!flag.load(Ordering::Relaxed), "not cancellable right now");
        t.set_cancellable(id, true);
        t.cancel(id);
        assert!(flag.load(Ordering::Relaxed));
        // Progress that was already on its way doesn't undo the cancel.
        t.update(id, Some(0.5), "Downloading");
        t.set_cancellable(id, true);
        let info = t.get(id).unwrap();
        assert_eq!(
            (info.status.as_str(), info.cancellable, info.fraction),
            (CANCELLING, false, Some(0.5))
        );

        t.finish(id, Ended::Failed("Nope.".into()));
        t.finish(id, Ended::Finished("Late.".into()));
        t.update(id, Some(0.1), "ignored");
        let ended = t.poll();
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].1, Ended::Failed("Nope.".into()));
        assert_eq!(t.get(id).unwrap().status, "Cancelling…");
        assert!(t.poll().is_empty());

        // Without a flag there is nothing to cancel.
        let id = t.track("Removing a", None);
        t.set_cancellable(id, true);
        assert!(!t.get(id).unwrap().cancellable);
    }

    #[test]
    fn old_ended_tasks_are_pruned_and_can_be_cleared() {
        let mut t = tasks();
        for i in 0..(KEEP_ENDED + 5) {
            let id = t.track(format!("t{i}"), None);
            t.finish(id, Ended::Finished(String::new()));
        }
        let running = t.track("still going", None);
        assert_eq!(t.poll().len(), KEEP_ENDED + 5);
        assert_eq!(t.all().len(), KEEP_ENDED + 1);
        assert_eq!(t.all()[0].name, "t5", "oldest dropped first");
        t.clear_ended();
        assert_eq!(t.all().len(), 1);
        assert_eq!(t.all()[0].id, running);
    }
}
