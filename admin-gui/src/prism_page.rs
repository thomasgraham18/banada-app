//! Updating from Prism on the Minecraft page, the only place the pack moves:
//! link a pack to the owner's Prism instance, see what changed there, and send
//! it to friends and the server in one go (`banada_admin::prism_sync` does
//! the work on disk). The server's pack is the one linked with its folder.
//!
//! An update runs in steps, moved along once a frame by [`tick`] whichever
//! page is showing: copy everything aside, stop the server, back up its world
//! if mods leave it, change its mods, start it and wait until it's ready, and
//! only then publish to friends. If the server won't start with the new mods,
//! the old ones go back and friends get nothing.
//!
//! What the page shows of it is worked out in `view`; `pages::packs::minecraft`
//! draws it.
//!
//! The Server page runs the same looks, to ask before a Start when friends
//! don't have what the server has ([`friends_warning`]).

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};

use banada_admin::{
    mcbackup,
    mcprocess::State,
    mcserver::{self, ServerInfo},
    pack_details::{self, check_version, Chosen},
    prism_sync::{self, Dest, Instance, Look, Staged, Swapped},
    usage::file_stamp_now,
    workspace::{PackDoc, Workspace},
    AdminError, HashCache,
};
use mccp_panel::StartWarning;

use crate::{
    app::App,
    mods_page::free_id,
    server_page::publish_one,
    worker::Ctx,
};

/// How long the server gets to stop, and to be ready with its new mods.
const STOP_WAIT: Duration = Duration::from_secs(180);
const START_WAIT: Duration = Duration::from_secs(600);
/// It must stay up this long after "Done": some mods crash it just then.
const SETTLE: Duration = Duration::from_secs(5);
/// How often to see whether Prism was closed, while it has yet to be told something.
const CLOSED_CHECK: Duration = Duration::from_secs(3);

/// What is known about one pack's link.
pub(crate) enum Seen {
    NotLinked,
    Linked(Arc<Look>),
    Failed(String),
}

/// Choosing an instance to link.
pub(crate) struct Picker {
    /// The pack to link, or `None` for a new pack.
    pub(crate) pack: Option<String>,
    pub(crate) instances: Vec<Instance>,
    pub(crate) chosen: usize,
    pub(crate) name: String,
}

/// A change to the link, made before looking.
type First = Box<dyn FnOnce(&Workspace, Option<&ServerInfo>, &HashCache) -> Result<(), AdminError> + Send>;

/// A look (or a change to the link, then a look) on its own thread.
struct Looking {
    pack: String,
    rx: Receiver<Seen>,
}

#[derive(Default)]
pub struct PrismUi {
    cache: Arc<HashCache>,
    pub(crate) seen: BTreeMap<String, Seen>,
    looking: Option<Looking>,
    /// Packs still to look at, and what to do first.
    waiting: Vec<(String, Option<First>)>,
    stale: bool,
    pub(crate) picker: Option<Picker>,
    /// The pack the Minecraft page shows, once one was chosen.
    shown: Option<String>,
    /// The pack `typed`, `notes` and `filter` are about.
    pub(crate) typed_for: Option<String>,
    /// The server's pack, and the server folder that was worked out for.
    server_pack: Option<String>,
    server_pack_for: Option<Option<PathBuf>>,
    pub(crate) filter: String,
    pub(crate) notes: String,
    /// The next update's version and author, once typed over what was offered.
    pub(crate) typed: Typed,
    /// When Prism was last seen open with something still to tell it.
    waiting_for_prism: Option<Instant>,
    run: Option<Run>,
}

#[derive(Default)]
pub(crate) struct Typed {
    pub(crate) version: Option<String>,
    pub(crate) author: Option<String>,
}

impl Typed {
    /// What the next update gets, or why it can't yet.
    pub(crate) fn chosen(&self, look: &Look) -> Result<Chosen, String> {
        let d = &look.details;
        let author = match &self.author {
            Some(a) => a.trim().to_owned(),
            None if d.author_clash.is_some() => return Err("Choose the author first.".into()),
            None => d.author.clone(),
        };
        if self.version.is_none() && d.version_clash.is_some() {
            return Err("Choose the version first.".into());
        }
        let version = check_version(self.version.as_deref().unwrap_or(&d.version), d.published.as_deref())?;
        Ok(Chosen { version, author })
    }
}

impl PrismUi {
    /// Something may have changed: compare again when the page shows.
    pub fn look_again(&mut self) {
        self.stale = true;
        self.server_pack_for = None;
    }

    /// The linked pack that goes with the server, if any (see [`update`]).
    pub fn server_pack(&self) -> Option<&str> {
        self.server_pack.as_deref()
    }

    /// The pack the Minecraft page shows: the one chosen, else the server's,
    /// else the first linked, else the first.
    pub fn shown(&self, packs: &[PackDoc]) -> Option<String> {
        let has = |id: &String| packs.iter().any(|p| &p.id == id);
        let linked = || packs.iter().find(|p| matches!(self.seen.get(&p.id), Some(Seen::Linked(_)))).map(|p| p.id.clone());
        self.shown
            .clone()
            .filter(|id| has(id))
            .or_else(|| self.server_pack.clone().filter(|id| has(id)))
            .or_else(linked)
            .or_else(|| packs.first().map(|p| p.id.clone()))
    }

    /// An update of this pack is running.
    pub fn updating(&self, pack: &str) -> bool {
        self.run.as_ref().is_some_and(|r| r.pack == pack)
    }

    pub fn picking(&self) -> bool {
        self.picker.is_some()
    }
}

/// What the owner did this frame.
pub enum PrismDo {
    Pick(Option<String>),
    CancelPick,
    Link,
    Unlink(String),
    Look(String),
    /// Show this pack's page.
    Show(String),
    /// From the picker: a zip instead of an instance.
    ImportZip,
    /// Ask before deleting this pack.
    Delete(String),
    Dest(String, String, Dest),
    Keep(String, Vec<String>),
    UsePrisms(String, String),
    Sync(String),
}

// -------------------------------------------------------------------- Sync ---

type Outcome<T> = Receiver<Result<T, String>>;

enum Step {
    Staging(Outcome<Staged>),
    Stopping(Instant),
    /// Mods are leaving the server: the world is copied aside first.
    BackingUp(Outcome<()>),
    Swapping(Outcome<Swapped>),
    /// `ready`: when it said "Done".
    Starting { since: Instant, ready: Option<Instant> },
    /// It didn't start: wait for it to end, then put the old mods back.
    GivingUp { since: Instant, why: String },
    Undoing { rx: Outcome<()>, why: String },
    Publishing(Outcome<Option<String>>),
}

struct Run {
    pack: String,
    look: Arc<Look>,
    staged: Option<Arc<Staged>>,
    swapped: Option<Swapped>,
    /// The server was running before, so it runs again afterwards.
    was_running: bool,
    notes: Option<String>,
    chosen: Option<Chosen>,
    step: Step,
    /// When it was started, for how long it has been going.
    since: Instant,
}

/// Is another program running the server this update changes? (Never asked
/// while our own runs.)
fn running_elsewhere(app: &App, look: &Look) -> bool {
    !app.mcserver.panel.alive() && look.linked_server().is_some_and(mcserver::running_elsewhere)
}

/// What Start and Restart on the Server page ask while friends don't have the
/// mods the server has.
pub fn friends_warning(app: &App) -> Option<StartWarning> {
    if app.prism.run.is_some() {
        return None;
    }
    let server = app.config.mc.server.as_deref()?;
    let Seen::Linked(look) = app.prism.seen.get(app.prism.server_pack()?)? else { return None };
    if look.behind.is_empty() || !look.linked_server().is_some_and(|s| prism_sync::same_server(s, server)) {
        return None;
    }
    let version = look.details.published.as_deref()?;
    let line = format!("Friends are on {version}, which doesn't match this server");
    Some(StartWarning {
        question: format!("{line}, so they may not be able to join."),
        line: format!("{line}."),
        fix: "Update friends".into(),
    })
}

/// Run `f` on the worker thread and hand back its result.
fn job<T: Send + 'static>(app: &mut App, label: &str, f: impl FnOnce(&Ctx) -> Result<T, AdminError> + Send + 'static) -> Outcome<T> {
    let (tx, rx) = mpsc::channel();
    app.job(label, move |ctx| {
        let _ = tx.send(f(ctx).map_err(|e| e.to_string()));
        Ok(String::new())
    });
    rx
}

/// `None` while it is still going.
fn finished<T>(rx: &Outcome<T>) -> Option<Result<T, String>> {
    match rx.try_recv() {
        Ok(r) => Some(r),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("something unexpected went wrong inside the admin tool".into())),
    }
}

fn begin(app: &mut App, pack: String) {
    if app.busy.is_some() || app.prism.run.is_some() {
        return;
    }
    let Some(Seen::Linked(look)) = app.prism.seen.get(&pack) else { return };
    let look = look.clone();
    if look.in_step() {
        return;
    }
    let chosen = match app.prism.typed.chosen(&look) {
        Ok(c) => Some(c),
        Err(_) if !look.for_friends() => None,
        Err(why) => {
            app.status = Some((why, true));
            return;
        }
    };
    if look.for_server() {
        if app.mcserver.panel.busy() {
            app.status = Some(("The server's files are being worked on. Update when that's done.".into(), true));
            return;
        }
        if running_elsewhere(app, &look) {
            app.status = Some((mcserver::RUNNING_ELSEWHERE.into(), true));
            return;
        }
        app.mcserver.panel.hold = Some("Banada is updating the server from Prism.".into());
    }
    let notes = Some(app.prism.notes.trim().to_owned()).filter(|n| !n.is_empty());
    crate::log::info(format!("update from Prism: {pack}: {}", look.summary()));
    let rx = {
        let (look, pack) = (look.clone(), pack.clone());
        job(app, "copying from Prism", move |ctx| {
            // No point stopping the server if friends can't be reached after.
            if look.for_friends() {
                ctx.sign(&[])?;
            }
            prism_sync::stage(&ctx.ws, &pack, &look, &|done, total| {
                if done % 50 == 0 || done == total {
                    ctx.progress(format!("Copying from Prism: {done} of {total}"));
                }
            })
        })
    };
    app.prism.shown = Some(pack.clone());
    app.prism.run = Some(Run { pack, look, staged: None, swapped: None, was_running: false, notes, chosen, step: Step::Staging(rx), since: Instant::now() });
}

/// End the run with a message.
fn end(app: &mut App, run: Run, text: String, is_error: bool) {
    if let Some(staged) = &run.staged {
        staged.discard();
    }
    app.mcserver.panel.hold = None;
    if is_error {
        crate::log::error(format!("update from Prism: {text}"));
    } else {
        crate::log::info(format!("update from Prism: {text}"));
        app.prism.notes.clear();
        app.prism.typed = Typed::default();
    }
    app.busy = None;
    app.progress = None;
    app.status = Some((text, is_error));
    app.prism.look_again();
    rescan(app);
}

fn rescan(app: &mut App) {
    if let Some(folder) = app.config.mc.server.clone() {
        let egui = app.egui.clone();
        app.mcserver.panel.rescan(folder, &egui);
    }
}

/// Runs every frame, whichever page is showing: moves a sync along.
pub fn tick(app: &mut App) {
    let Some(mut run) = app.prism.run.take() else { return };
    app.egui.request_repaint_after(Duration::from_millis(250));
    let step = std::mem::replace(&mut run.step, Step::Stopping(Instant::now()));
    let next = advance(app, &mut run, step);
    match next {
        Next::Step(step) => {
            run.step = step;
            // Between jobs too, so nothing else starts meanwhile.
            if app.busy.is_none() {
                app.busy = Some("updating from Prism".into());
            }
            app.prism.run = Some(run);
        }
        Next::End(text, is_error) => end(app, run, text, is_error),
    }
}

enum Next {
    Step(Step),
    End(String, bool),
}

fn advance(app: &mut App, run: &mut Run, step: Step) -> Next {
    match step {
        Step::Staging(rx) => match finished(&rx) {
            None => Next::Step(Step::Staging(rx)),
            Some(Err(e)) => Next::End(e, true),
            Some(Ok(staged)) => {
                run.staged = Some(Arc::new(staged));
                if !run.look.for_server() {
                    return publish(app, run);
                }
                if running_elsewhere(app, &run.look) {
                    return Next::End(format!("{} Nothing was changed.", mcserver::RUNNING_ELSEWHERE), true);
                }
                run.was_running = app.mcserver.panel.alive();
                app.progress = Some("Stopping the server…".into());
                match app.mcserver.panel.stop_server(Some("The server is getting new mods and restarts now. Back in a minute!")) {
                    Ok(()) => Next::Step(Step::Stopping(Instant::now())),
                    Err(e) => Next::End(format!("The server couldn't be stopped, so nothing was changed: {e}"), true),
                }
            }
        },
        Step::Stopping(since) => {
            if app.mcserver.panel.alive() {
                if since.elapsed() > STOP_WAIT {
                    return Next::End("The server didn't stop, so nothing was changed. See Server, Console.".into(), true);
                }
                return Next::Step(Step::Stopping(since));
            }
            if run.look.leaves_server().next().is_none() {
                return swap(app, run);
            }
            match run.look.linked_server().map(PathBuf::from) {
                Some(server) => back_up(app, server),
                None => swap(app, run),
            }
        }
        Step::BackingUp(rx) => match finished(&rx) {
            None => Next::Step(Step::BackingUp(rx)),
            Some(Err(e)) => {
                let back = start_again(app, run);
                Next::End(format!("The world couldn't be backed up, so nothing was changed: {e}{back}"), true)
            }
            Some(Ok(())) => swap(app, run),
        },
        Step::Swapping(rx) => match finished(&rx) {
            None => Next::Step(Step::Swapping(rx)),
            Some(Err(e)) => {
                let back = start_again(app, run);
                Next::End(format!("The server's mods couldn't be changed, so friends got nothing either: {e}{back}"), true)
            }
            Some(Ok(swapped)) => {
                run.swapped = Some(swapped);
                match app.mcserver.panel.start_server(&app.config.mc) {
                    Ok(()) => {
                        app.progress = Some("Starting the server with its new mods…".into());
                        Next::Step(Step::Starting { since: Instant::now(), ready: None })
                    }
                    Err(why) => Next::Step(Step::GivingUp { since: Instant::now(), why }),
                }
            }
        },
        Step::Starting { since, ready } => match app.mcserver.panel.state() {
            Some(State::Running) => {
                let ready = ready.unwrap_or_else(Instant::now);
                if ready.elapsed() < SETTLE {
                    Next::Step(Step::Starting { since, ready: Some(ready) })
                } else {
                    publish(app, run)
                }
            }
            Some(State::Starting) if since.elapsed() < START_WAIT => {
                app.progress = Some(format!("Starting the server with its new mods… {} s", since.elapsed().as_secs()));
                Next::Step(Step::Starting { since, ready })
            }
            Some(State::Starting) => {
                let _ = app.mcserver.panel.stop_server(None);
                Next::Step(Step::GivingUp { since: Instant::now(), why: "it wasn't ready after 10 minutes".into() })
            }
            _ => {
                let why = app.mcserver.panel.crash_words().unwrap_or_else(|| "it stopped while starting".into());
                Next::Step(Step::GivingUp { since: Instant::now(), why })
            }
        },
        Step::GivingUp { since, why } => {
            if app.mcserver.panel.alive() {
                if since.elapsed() > STOP_WAIT {
                    app.mcserver.panel.kill_server();
                }
                return Next::Step(Step::GivingUp { since, why });
            }
            app.progress = Some("Putting the server's old mods back…".into());
            let swapped = run.swapped.take().unwrap_or_default();
            Next::Step(Step::Undoing { rx: job(app, "putting the server's old mods back", move |_| swapped.undo()), why })
        }
        Step::Undoing { rx, why } => match finished(&rx) {
            None => Next::Step(Step::Undoing { rx, why }),
            Some(result) => {
                let back = match result {
                    Ok(()) => format!(" Its old mods are back.{}", start_again(app, run)),
                    Err(e) => format!(" {e}"),
                };
                Next::End(format!("The server didn't start with the new mods ({why}), so friends got nothing.{back}"), true)
            }
        },
        Step::Publishing(rx) => match finished(&rx) {
            None => Next::Step(Step::Publishing(rx)),
            Some(result) => {
                let server = run.look.for_server();
                if server && !run.was_running {
                    let _ = app.mcserver.panel.stop_server(None);
                }
                let server_words = match (server, run.was_running) {
                    (false, _) => "",
                    (true, true) => "The server is running with its new mods. ",
                    (true, false) => "The server started fine with its new mods and is stopping again. ",
                };
                match result {
                    Ok(published) => Next::End(format!("{server_words}{}", published.unwrap_or_default()).trim().to_owned(), false),
                    Err(e) => Next::End(format!("{server_words}Friends didn't get the update: {e} Press Update friends or Publish to try again."), true),
                }
            }
        },
    }
}

/// A full backup of the stopped server's world.
fn back_up(app: &mut App, server: PathBuf) -> Next {
    app.progress = Some("Backing up the world…".into());
    Next::Step(Step::BackingUp(job(app, "backing up the world", move |ctx| {
        ctx.progress("Backing up the world…");
        let mut files = 0;
        let free = mcbackup::free_space(&server);
        let zip = prism_sync::back_up_world(&server, &file_stamp_now(), free, &mut |_| {
            files += 1;
            if files % 50 == 0 {
                ctx.progress(format!("Backing up the world: {files} files so far. A big world takes a while."));
            }
        })?;
        if let Some(zip) = zip {
            crate::log::info(format!("backed up the world to {}", zip.display()));
        }
        Ok(())
    })))
}

/// Change the stopped server's mods.
fn swap(app: &mut App, run: &Run) -> Next {
    // A backup takes a while: someone may have started it meanwhile.
    if running_elsewhere(app, &run.look) {
        return Next::End(format!("{} Nothing was changed.", mcserver::RUNNING_ELSEWHERE), true);
    }
    let (look, staged) = (run.look.clone(), run.staged.clone());
    Next::Step(Step::Swapping(job(app, "changing the server's mods", move |_| {
        let staged = staged.ok_or_else(|| AdminError::Invalid("nothing was copied".into()))?;
        prism_sync::swap_server_mods(&look, &staged, &file_stamp_now())
    })))
}

/// After the old mods are back: run the server again if it was running.
fn start_again(app: &mut App, run: &Run) -> String {
    if !run.was_running {
        return String::new();
    }
    match app.mcserver.panel.start_server(&app.config.mc) {
        Ok(()) => " The server is starting again as it was.".into(),
        Err(e) => format!(" The server couldn't be started again: {e}"),
    }
}

/// The server is fine (or wasn't involved): record that, then friends.
fn publish(app: &mut App, run: &Run) -> Next {
    let (look, staged, pack, notes) = (run.look.clone(), run.staged.clone(), run.pack.clone(), run.notes.clone());
    let chosen = run.chosen.clone();
    Next::Step(Step::Publishing(job(app, "publishing to friends", move |ctx| {
        prism_sync::server_done(&ctx.ws, &pack, &look)?;
        if !look.for_friends() {
            return Ok(None);
        }
        let staged = staged.ok_or_else(|| AdminError::Invalid("nothing was copied".into()))?;
        let chosen = chosen.ok_or_else(|| AdminError::Invalid("no version was chosen".into()))?;
        prism_sync::commit_pack(&ctx.ws, &look, &staged, &chosen)?;
        let published = publish_one(ctx, &pack, notes);
        tell_prism(&ctx.ws, &pack);
        ctx.reload()?;
        published.map(Some)
    })))
}

// ----------------------------------------------------------------- Looking ---

/// Give Prism the pack's version and author, if it is closed. If it's open,
/// the page notices when it closes.
pub fn tell_prism(ws: &Workspace, pack: &str) {
    if pack_details::prism_open() {
        return;
    }
    if let Err(e) = pack_details::fill_prism(ws, pack) {
        crate::log::error(format!("version and author of {pack} to Prism: {e}"));
    }
}

/// Work out which pack goes with the server, when that may have changed.
fn find_server_pack(app: &mut App) {
    let server = app.config.mc.server.clone();
    if app.prism.server_pack_for.as_ref() == Some(&server) {
        return;
    }
    let Some(ws) = app.ws.as_ref() else { return };
    app.prism.server_pack = server.as_deref().and_then(|s| prism_sync::server_pack(ws, s));
    app.prism.server_pack_for = Some(server);
}

/// Is this the server's pack?
pub(crate) fn server_for(app: &App, pack: &str) -> bool {
    app.config.mc.server.is_some() && app.prism.server_pack() == Some(pack)
}

fn look_now(ws: &Workspace, pack: &str, server: Option<&ServerInfo>, cache: &HashCache) -> Seen {
    match prism_sync::load_link(ws, pack) {
        Ok(None) => Seen::NotLinked,
        Ok(Some(_)) => {
            tell_prism(ws, pack);
            match prism_sync::look(ws, pack, server, cache) {
                Ok(look) => Seen::Linked(Arc::new(look)),
                Err(e) => Seen::Failed(e.to_string()),
            }
        }
        Err(e) => Seen::Failed(e.to_string()),
    }
}

/// Change the link, then look: started by [`update`] once the server is known.
fn look_after(app: &mut App, pack: &str, first: impl FnOnce(&Workspace, Option<&ServerInfo>, &HashCache) -> Result<(), AdminError> + Send + 'static) {
    app.prism.waiting.insert(0, (pack.to_owned(), Some(Box::new(first))));
}

fn start_look(app: &mut App, pack: &str, first: Option<First>) {
    let Some(ws) = app.ws.clone() else { return };
    // The configured server, once read.
    let info = app.mcserver.panel.info().filter(|i| Some(&i.folder) == app.config.mc.server.as_ref()).cloned();
    let (cache, egui, id) = (app.prism.cache.clone(), app.egui.clone(), pack.to_owned());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let done = first.map_or(Ok(()), |first| first(&ws, info.as_ref(), &cache));
        let seen = match done {
            Ok(()) => {
                // Only the server's own pack looks at it.
                let server = info.filter(|i| prism_sync::server_pack(&ws, &i.folder).as_deref() == Some(id.as_str()));
                look_now(&ws, &id, server.as_ref(), &cache)
            }
            Err(e) => Seen::Failed(e.to_string()),
        };
        let _ = tx.send(seen);
        egui.request_repaint();
    });
    app.prism.looking = Some(Looking { pack: pack.to_owned(), rx });
}

/// While the Minecraft or Server page shows: take a finished look, start the
/// next.
pub fn update(app: &mut App, packs: &[PackDoc]) {
    find_server_pack(app);
    if let Some(l) = &app.prism.looking {
        let seen = match l.rx.try_recv() {
            Ok(seen) => seen,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Seen::Failed("Comparing with Prism failed unexpectedly.".into()),
        };
        app.prism.seen.insert(l.pack.clone(), seen);
        app.prism.looking = None;
        // It may have been linked or unlinked.
        app.prism.server_pack_for = None;
        find_server_pack(app);
    }
    if app.prism.run.is_some() || app.busy.is_some() {
        return;
    }
    watch_prism(app);
    if std::mem::take(&mut app.prism.stale) {
        app.prism.waiting.retain(|(_, first)| first.is_some());
        app.prism.waiting.extend(packs.iter().map(|p| (p.id.clone(), None)));
        app.prism.seen.retain(|id, _| packs.iter().any(|p| &p.id == id));
    }
    let Some(next) = app.prism.waiting.first().map(|(id, _)| id.clone()) else { return };
    // A change to a link may make it the server's pack: have the server read.
    let changing = app.prism.waiting.first().is_some_and(|(_, first)| first.is_some());
    if server_for(app, &next) || (changing && app.config.mc.server.is_some() && app.prism.server_pack().is_none()) {
        let egui = app.egui.clone();
        app.mcserver.panel.prepare(&app.config.mc, &egui);
        if !app.mcserver.panel.prepared(&app.config.mc) {
            egui.request_repaint_after(Duration::from_millis(100));
            return;
        }
    }
    let (_, first) = app.prism.waiting.remove(0);
    start_look(app, &next, first);
}

/// While Prism has yet to hear a version or author: once it closes, look
/// again (which tells it first).
fn watch_prism(app: &mut App) {
    let behind = app.prism.seen.values().any(|s| matches!(s, Seen::Linked(l) if l.details.prism_behind()));
    if !behind {
        app.prism.waiting_for_prism = None;
        return;
    }
    app.egui.request_repaint_after(CLOSED_CHECK);
    if app.prism.waiting_for_prism.is_some_and(|t| t.elapsed() < CLOSED_CHECK) {
        return;
    }
    if pack_details::prism_open() {
        app.prism.waiting_for_prism = Some(Instant::now());
    } else if app.prism.waiting_for_prism.take().is_some() {
        // It was open and now it isn't. (If telling it fails while it's
        // closed, this doesn't try again and again.)
        app.prism.stale = true;
    }
}

pub fn perform(app: &mut App, todo: PrismDo) {
    match todo {
        PrismDo::Pick(pack) => {
            let instances = prism_sync::instances();
            // A new pack can still come from a zip, which the picker offers.
            if instances.is_empty() && pack.is_some() {
                app.status = Some(("No Prism Launcher instances were found on this PC.".into(), true));
                return;
            }
            // Linking again: start from the instance it has now.
            let now = pack.as_ref().zip(app.ws.as_ref()).and_then(|(id, ws)| prism_sync::load_link(ws, id).ok().flatten());
            let chosen = now.and_then(|l| instances.iter().position(|i| i.folder == l.instance)).unwrap_or(0);
            let name = instances.get(chosen).map(|i| i.name.clone()).unwrap_or_default();
            app.prism.picker = Some(Picker { pack, instances, chosen, name });
        }
        PrismDo::CancelPick => app.prism.picker = None,
        PrismDo::Link => link(app),
        PrismDo::Unlink(pack) => {
            look_after(app, &pack.clone(), move |ws, _, _| prism_sync::unlink(ws, &pack));
        }
        PrismDo::Look(pack) => {
            app.status = None;
            // The server too: its version may have changed outside Banada.
            if server_for(app, &pack) {
                rescan(app);
            }
            look_after(app, &pack, |_, _, _| Ok(()));
        }
        PrismDo::Show(pack) => app.prism.shown = Some(pack),
        // The Minecraft page does these.
        PrismDo::ImportZip | PrismDo::Delete(_) => {}
        PrismDo::Dest(pack, key, dest) => {
            look_after(app, &pack.clone(), move |ws, _, _| prism_sync::set_dest(ws, &pack, &key, dest));
        }
        PrismDo::Keep(pack, files) => {
            look_after(app, &pack.clone(), move |ws, _, _| prism_sync::keep_shipping(ws, &pack, &files));
        }
        PrismDo::UsePrisms(pack, key) => {
            look_after(app, &pack.clone(), move |ws, _, _| prism_sync::use_prisms(ws, &pack, &key));
        }
        PrismDo::Sync(pack) => begin(app, pack),
    }
}

fn link(app: &mut App) {
    let Some(picker) = app.prism.picker.take() else { return };
    let folder: PathBuf = picker.instances[picker.chosen].folder.clone();
    let id = match &picker.pack {
        Some(id) => id.clone(),
        None => {
            let taken: Vec<String> = app.games.iter().flat_map(|g| g.packs.iter().map(|p| p.id.clone())).collect();
            let Some(id) = free_id(&picker.name, &taken) else {
                app.status = Some(("The name needs at least one letter or digit.".into(), true));
                app.prism.picker = Some(picker);
                return;
            };
            let made = app.ws.as_ref().map(|ws| prism_sync::create_pack(ws, &id, &picker.name));
            if let Some(Err(e)) = made {
                app.status = Some((e.to_string(), true));
                return;
            }
            id
        }
    };
    let new = picker.pack.is_none();
    look_after(app, &id, {
        let id = id.clone();
        move |ws, info, cache| {
            // The server too, if it is this pack's already or nobody's.
            let server = info.map(|i| i.folder.as_path()).filter(|s| prism_sync::link_takes_server(ws, &id, s));
            prism_sync::link(ws, &id, &folder, server, cache).map(|_| ())
        }
    });
    app.prism.shown = Some(id);
    if new {
        app.reload();
    }
}

mod view;
pub(crate) use view::*;
