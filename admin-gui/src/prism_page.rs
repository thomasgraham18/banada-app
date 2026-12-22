//! "Sync from Prism" on the Minecraft page: link a pack to the owner's Prism
//! instance, see what changed there, and send it to friends and the server
//! in one go (`banada_admin::prism_sync` does the work on disk).
//!
//! A sync runs in steps, moved along once a frame by [`tick`] whichever page
//! is showing: copy everything aside, stop the server, change its mods, start
//! it and wait until it's ready, and only then publish to friends. If the
//! server won't start with the new mods, the old ones go back and friends
//! get nothing.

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
    mcprocess::State,
    mcserver::ServerInfo,
    pack_details::{self, check_version, Chosen},
    prism_sync::{self, Change, Dest, Instance, Look, ModChange, Staged, Swapped},
    usage::file_stamp_now,
    workspace::{PackDoc, Workspace},
    AdminError, HashCache,
};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::{
    app::App,
    mods_page::free_id,
    server_page::publish_one,
    theme::*,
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
enum Seen {
    NotLinked,
    Linked(Box<Look>),
    Failed(String),
}

/// Choosing an instance to link.
struct Picker {
    /// The pack to link, or `None` for a new pack.
    pack: Option<String>,
    instances: Vec<Instance>,
    chosen: usize,
    name: String,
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
    seen: BTreeMap<String, Seen>,
    looking: Option<Looking>,
    /// Packs still to look at, and what to do first.
    waiting: Vec<(String, Option<First>)>,
    stale: bool,
    picker: Option<Picker>,
    /// The pack whose changes are open.
    open: Option<String>,
    /// "Stop the server?" is showing.
    confirm: bool,
    /// The list of where every mod goes is open.
    all_mods: bool,
    filter: String,
    notes: String,
    /// The next update's version and author, once typed over what was offered.
    typed: Typed,
    /// When Prism was last seen open with something still to tell it.
    waiting_for_prism: Option<Instant>,
    run: Option<Run>,
}

#[derive(Default)]
struct Typed {
    version: Option<String>,
    author: Option<String>,
}

impl Typed {
    /// What the next update gets, or why it can't yet.
    fn chosen(&self, look: &Look) -> Result<Chosen, String> {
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
    Open(String),
    Close,
    Dest(String, String, Dest),
    Keep(String, Vec<String>),
    UsePrisms(String, String),
    AskSync,
    CancelSync,
    Sync(String),
}

// -------------------------------------------------------------------- Sync ---

type Outcome<T> = Receiver<Result<T, String>>;

enum Step {
    Staging(Outcome<Staged>),
    Stopping(Instant),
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
    let look = Arc::new((**look).clone());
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
            app.status = Some(("The server's files are being worked on. Sync when that's done.".into(), true));
            return;
        }
        app.mcserver.panel.hold = Some("Banada is syncing the server's mods with Prism.".into());
    }
    app.prism.confirm = false;
    let notes = Some(app.prism.notes.trim().to_owned()).filter(|n| !n.is_empty());
    crate::log::info(format!("sync from Prism: {pack}: {}", look.summary()));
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
    app.prism.run = Some(Run { pack, look, staged: None, swapped: None, was_running: false, notes, chosen, step: Step::Staging(rx) });
}

/// End the run with a message.
fn end(app: &mut App, run: Run, text: String, is_error: bool) {
    if let Some(staged) = &run.staged {
        staged.discard();
    }
    app.mcserver.panel.hold = None;
    if is_error {
        crate::log::error(format!("sync from Prism: {text}"));
    } else {
        crate::log::info(format!("sync from Prism: {text}"));
        app.prism.open = None;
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
                app.busy = Some("syncing from Prism".into());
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
            let (look, staged) = (run.look.clone(), run.staged.clone());
            Next::Step(Step::Swapping(job(app, "changing the server's mods", move |_| {
                let staged = staged.ok_or_else(|| AdminError::Invalid("nothing was copied".into()))?;
                prism_sync::swap_server_mods(&look, &staged, &file_stamp_now())
            })))
        }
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
                    Err(e) => Next::End(format!("{server_words}Friends didn't get the update: {e} Press Sync or Publish to try again."), true),
                }
            }
        },
    }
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

/// The server that goes with a pack: the one chosen on Pack sync.
fn server_for(app: &App, pack: &str) -> bool {
    app.config.mc.server.is_some() && app.config.mc_sync_pack.as_deref() == Some(pack)
}

fn look_now(ws: &Workspace, pack: &str, server: Option<&ServerInfo>, cache: &HashCache) -> Seen {
    match prism_sync::load_link(ws, pack) {
        Ok(None) => Seen::NotLinked,
        Ok(Some(_)) => {
            tell_prism(ws, pack);
            match prism_sync::look(ws, pack, server, cache) {
                Ok(look) => Seen::Linked(Box::new(look)),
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
    let server = app.mcserver.panel.info().filter(|_| server_for(app, pack)).cloned();
    let (cache, egui, id) = (app.prism.cache.clone(), app.egui.clone(), pack.to_owned());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let done = first.map_or(Ok(()), |first| first(&ws, server.as_ref(), &cache));
        let seen = match done {
            Ok(()) => look_now(&ws, &id, server.as_ref(), &cache),
            Err(e) => Seen::Failed(e.to_string()),
        };
        let _ = tx.send(seen);
        egui.request_repaint();
    });
    app.prism.looking = Some(Looking { pack: pack.to_owned(), rx });
}

/// While the Minecraft page shows: take a finished look, start the next.
pub fn update(app: &mut App, packs: &[PackDoc]) {
    if let Some(l) = &app.prism.looking {
        let seen = match l.rx.try_recv() {
            Ok(seen) => seen,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Seen::Failed("Comparing with Prism failed unexpectedly.".into()),
        };
        app.prism.seen.insert(l.pack.clone(), seen);
        app.prism.looking = None;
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
    if server_for(app, &next) {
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
            if instances.is_empty() {
                app.status = Some(("No Prism Launcher instances were found on this PC.".into(), true));
                return;
            }
            // Linking again: start from the instance it has now.
            let now = pack.as_ref().zip(app.ws.as_ref()).and_then(|(id, ws)| prism_sync::load_link(ws, id).ok().flatten());
            let chosen = now.and_then(|l| instances.iter().position(|i| i.folder == l.instance)).unwrap_or(0);
            let name = instances[chosen].name.clone();
            app.prism.picker = Some(Picker { pack, instances, chosen, name });
        }
        PrismDo::CancelPick => app.prism.picker = None,
        PrismDo::Link => link(app),
        PrismDo::Unlink(pack) => {
            app.prism.open = None;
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
        PrismDo::Open(pack) => {
            app.prism.confirm = false;
            app.prism.all_mods = false;
            app.prism.filter.clear();
            app.prism.typed = Typed::default();
            app.prism.open = Some(pack);
        }
        PrismDo::Close => {
            app.prism.open = None;
            app.prism.confirm = false;
        }
        PrismDo::Dest(pack, key, dest) => {
            look_after(app, &pack.clone(), move |ws, _, _| prism_sync::set_dest(ws, &pack, &key, dest));
        }
        PrismDo::Keep(pack, files) => {
            look_after(app, &pack.clone(), move |ws, _, _| prism_sync::keep_shipping(ws, &pack, &files));
        }
        PrismDo::UsePrisms(pack, key) => {
            look_after(app, &pack.clone(), move |ws, _, _| prism_sync::use_prisms(ws, &pack, &key));
        }
        PrismDo::AskSync => app.prism.confirm = true,
        PrismDo::CancelSync => app.prism.confirm = false,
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
    // No pack goes with the server yet, so this one does.
    if app.config.mc.server.is_some() && app.config.mc_sync_pack.is_none() {
        app.config.mc_sync_pack = Some(id.clone());
        crate::config::save(&app.config);
    }
    look_after(app, &id, {
        let id = id.clone();
        move |ws, server, cache| prism_sync::link(ws, &id, &folder, server.map(|s| s.folder.as_path()), cache).map(|_| ())
    });
    app.prism.open = Some(id);
    if new {
        app.reload();
    }
}

// ----------------------------------------------------------------- Drawing ---

/// The card for choosing an instance.
pub fn draw_picker(ui: &mut egui::Ui, app: &mut App, busy: bool) -> Option<PrismDo> {
    let mut todo = None;
    let picker = app.prism.picker.as_mut()?;
    kit::card(ui, |ui| {
        let title = match &picker.pack {
            Some(id) => format!("Link {id} to a Prism instance"),
            None => "New pack from a Prism instance".to_owned(),
        };
        ui.label(RichText::new(title).font(bold(16.0)).color(kit::pal::text()));
        ui.label(
            RichText::new("Prism stays the place where you change and test mods. Linking copies nothing yet: you see what would change first.")
                .color(kit::pal::muted()),
        );
        ui.add_space(8.0);
        let choices: Vec<(String, String)> =
            picker.instances.iter().enumerate().map(|(n, i)| (n.to_string(), format!("{} · {}", i.name, i.summary))).collect();
        let mut current = picker.chosen.to_string();
        if dropdown(ui, "prism-instance", &choices[picker.chosen].1, &choices, &mut current) {
            picker.chosen = current.parse().unwrap_or(0);
            picker.name = picker.instances[picker.chosen].name.clone();
        }
        ui.add_space(8.0);
        if picker.pack.is_none() {
            field_label(ui, "Name friends see");
            text_field(ui, &mut picker.name, !busy);
            ui.add_space(8.0);
        }
        ui.horizontal(|ui| {
            if primary_button(ui, "Link", !busy && !picker.name.trim().is_empty()) {
                todo = Some(PrismDo::Link);
            }
            if link_button(ui, "Cancel") {
                todo = Some(PrismDo::CancelPick);
            }
        });
    });
    todo
}

fn link_button(ui: &mut egui::Ui, text: &str) -> bool {
    kit::link(ui, text, kit::pal::muted(), true)
}

/// The Prism part of a pack's card.
pub fn draw(ui: &mut egui::Ui, app: &mut App, pack: &str, busy: bool) -> Option<PrismDo> {
    let mut todo = None;
    let looking = app.prism.looking.as_ref().is_some_and(|l| l.pack == pack) || app.prism.waiting.iter().any(|(w, _)| w == pack);
    let running = app.prism.run.as_ref().is_some_and(|r| r.pack == pack);
    let has_server = server_for(app, pack);
    let online = app.mcserver.panel.online();
    let server_alive = app.mcserver.panel.alive();
    let progress = app.progress.clone().or_else(|| app.busy.clone());
    let id = pack.to_owned();
    ui.add_space(8.0);
    kit::divider(ui);
    ui.add_space(8.0);
    let PrismUi { seen, open, confirm, all_mods, filter, notes, typed, picker, .. } = &mut app.prism;
    let enabled = !busy && !looking && !running;
    match seen.get(pack) {
        _ if running => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Syncing from Prism").font(bold(14.0)).color(ACCENT));
            });
            ui.label(RichText::new(progress.unwrap_or_default()).color(kit::pal::text_body()));
        }
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Comparing with Prism…").color(kit::pal::text_body()));
            });
        }
        Some(Seen::NotLinked) => {
            let ((), pressed) = kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new("Link this pack to your Prism instance to sync changes without exporting a zip.").color(kit::pal::text_body()));
                },
                |ui| kit::small_button(ui, "Link to Prism…", enabled && picker.is_none()),
            );
            if pressed {
                todo = Some(PrismDo::Pick(Some(id)));
            }
        }
        Some(Seen::Failed(why)) => {
            ui.add(egui::Label::new(RichText::new(why).color(kit::pal::error())).wrap());
            ui.horizontal(|ui| {
                if kit::small_button(ui, "Check again", enabled) {
                    todo = Some(PrismDo::Look(id.clone()));
                }
                if kit::small_button(ui, "Link again…", enabled && picker.is_none()) {
                    todo = Some(PrismDo::Pick(Some(id)));
                }
            });
        }
        Some(Seen::Linked(look)) => {
            let is_open = open.as_deref() == Some(pack);
            let ((), pressed) = kit::split_row(
                ui,
                |ui| {
                    let tone = if look.in_step() { kit::pal::mint() } else { ACCENT };
                    ui.add(egui::Label::new(RichText::new(look.summary()).font(bold(14.0)).color(tone)).wrap());
                    let mut line = format!("Prism · {} · {}", look.instance_name, look.info.summary());
                    if looking {
                        line.push_str(" · checking…");
                    }
                    ui.label(RichText::new(line).font(mono(11.0)).color(kit::pal::muted()));
                    if let Some(note) = &look.details.note {
                        ui.add(egui::Label::new(RichText::new(note).color(kit::pal::amber())).wrap());
                    }
                    if look.details.prism_behind() {
                        let what = match (&look.details.tell_version, &look.details.tell_author) {
                            (Some(v), None) => format!("version {v}"),
                            (Some(v), Some(_)) => format!("version {v} and the author"),
                            _ => "the author".to_owned(),
                        };
                        ui.label(RichText::new(format!("Prism gets {what} once it's closed.")).color(kit::pal::muted()));
                    }
                },
                |ui| {
                    let mut d = None;
                    if is_open {
                        if kit::small_button(ui, "Close", !running) {
                            d = Some(PrismDo::Close);
                        }
                    } else if look.in_step() {
                        if kit::small_button(ui, "Mods", enabled) {
                            d = Some(PrismDo::Open(id.clone()));
                        }
                    } else if primary_button(ui, "Review and sync", enabled) {
                        d = Some(PrismDo::Open(id.clone()));
                    }
                    if kit::small_button(ui, "Check again", enabled) {
                        d = Some(PrismDo::Look(id.clone()));
                    }
                    d
                },
            );
            todo = pressed;
            if is_open {
                ui.add_space(10.0);
                let review = Review { id: &id, look, enabled, has_server, online: &online, server_alive };
                if let Some(d) = review.draw(ui, confirm, all_mods, filter, notes, typed) {
                    todo = Some(d);
                }
            }
        }
    }
    todo
}

/// The open list of changes, and the Sync button.
struct Review<'a> {
    id: &'a str,
    look: &'a Look,
    enabled: bool,
    has_server: bool,
    online: &'a [String],
    server_alive: bool,
}

impl Review<'_> {
    fn draw(
        &self,
        ui: &mut egui::Ui,
        confirm: &mut bool,
        all_mods: &mut bool,
        filter: &mut String,
        notes: &mut String,
        typed: &mut Typed,
    ) -> Option<PrismDo> {
        let mut todo = None;
        let look = self.look;
        if let Some(why) = &look.server_blocked {
            ui.add(egui::Label::new(RichText::new(why).color(kit::pal::amber())).wrap());
            ui.add_space(6.0);
        } else if !self.has_server {
            ui.label(RichText::new("Friends only. To include your server, choose this pack on Server, Pack sync, then link again.").color(kit::pal::muted()));
            ui.add_space(6.0);
        }
        if look.game_open {
            ui.label(RichText::new("Minecraft is open. Settings it saves when it closes come along with the next sync.").color(kit::pal::muted()));
            ui.add_space(6.0);
        }
        if !look.mods.is_empty() {
            kit::section_label(ui, "Mods");
            for m in &look.mods {
                if let Some(d) = self.mod_row(ui, m) {
                    todo = Some(d);
                }
            }
            kit::divider(ui);
            ui.add_space(12.0);
        }
        self.other_files(ui);
        if let Some(d) = self.stops(ui) {
            todo = Some(d);
        }
        if !look.drift.is_empty() {
            kit::section_label(ui, "Changed on the server itself");
            ui.label(RichText::new("These stay as they are unless you choose Prism's.").color(kit::pal::muted()));
            for d in &look.drift {
                kit::divider(ui);
                let ((), pressed) = kit::split_row(
                    ui,
                    |ui| {
                        ui.label(RichText::new(&d.name).font(kit::text_medium(14.0)).color(kit::pal::text()));
                        let server = d.server.as_deref().unwrap_or("not there");
                        ui.label(RichText::new(format!("Prism {} · server {server}", d.prism)).font(mono(11.0)).color(kit::pal::muted()));
                    },
                    |ui| kit::small_button(ui, "Use Prism's", self.enabled),
                );
                if pressed {
                    todo = Some(PrismDo::UsePrisms(self.id.to_owned(), d.key.clone()));
                }
            }
            kit::divider(ui);
            ui.add_space(12.0);
        }
        if !look.in_step() {
            if let Some(d) = self.sync(ui, confirm, notes, typed) {
                todo = Some(d);
            }
            ui.add_space(12.0);
        }
        if let Some(d) = self.all_mods(ui, all_mods, filter) {
            todo = Some(d);
        }
        todo
    }

    fn mod_row(&self, ui: &mut egui::Ui, m: &ModChange) -> Option<PrismDo> {
        kit::divider(ui);
        let ((), picked) = kit::split_row(
            ui,
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&m.name).font(kit::text_medium(14.0)).color(kit::pal::text()));
                    let (word, tone) = match m.change {
                        Change::Added => ("New", kit::Tone::Ok),
                        Change::Updated => ("Update", kit::Tone::Accent),
                        Change::Removed => ("Removed", kit::Tone::Warn),
                        Change::TurnedOn => ("Turned on", kit::Tone::Ok),
                        Change::TurnedOff => ("Turned off", kit::Tone::Warn),
                    };
                    kit::badge(ui, word, tone);
                });
                let versions = match (&m.old, &m.new) {
                    (Some(a), Some(b)) if a == b && m.change == Change::Updated => format!("{a} (built again)"),
                    (Some(a), Some(b)) if a != b => format!("{a} → {b}"),
                    (a, b) => b.as_ref().or(a.as_ref()).cloned().unwrap_or_default(),
                };
                let who = match (m.friends, m.server) {
                    (true, true) => "friends and the server",
                    (false, true) => "the server",
                    _ => "friends",
                };
                ui.label(RichText::new(format!("{versions} · changes for {who}")).font(mono(11.0)).color(kit::pal::muted()));
            },
            // One that is gone from Prism has nowhere left to go.
            |ui| if m.new.is_none() && m.change == Change::Removed { None } else { self.dest_menu(ui, "change", &m.key, m.dest) },
        );
        picked
    }

    fn dest_menu(&self, ui: &mut egui::Ui, salt: &str, key: &str, dest: Dest) -> Option<PrismDo> {
        let mut picked = dest;
        ui.add_enabled_ui(self.enabled, |ui| {
            egui::ComboBox::from_id_salt((salt, self.id, key)).width(170.0).selected_text(dest.label()).show_ui(ui, |ui| {
                for d in Dest::ALL {
                    ui.selectable_value(&mut picked, d, d.label());
                }
            });
        });
        (picked != dest).then(|| PrismDo::Dest(self.id.to_owned(), key.to_owned(), picked))
    }

    fn other_files(&self, ui: &mut egui::Ui) {
        let look = self.look;
        let lists = [("New", &look.added), ("Changed", &look.changed), ("Removed", &look.removed)];
        if lists.iter().all(|(_, l)| l.is_empty()) {
            return;
        }
        kit::section_label(ui, "Settings and other files, for friends");
        for (word, list) in lists.into_iter().filter(|(_, l)| !l.is_empty()) {
            egui::CollapsingHeader::new(RichText::new(format!("{word} · {}", plural(list.len(), "file"))).color(kit::pal::text_body()))
                .id_salt(("prism-files", word, self.id))
                .show(ui, |ui| file_list(ui, list));
        }
        ui.add_space(12.0);
    }

    fn stops(&self, ui: &mut egui::Ui) -> Option<PrismDo> {
        let stops = &self.look.stops;
        if stops.is_empty() {
            return None;
        }
        let mut todo = None;
        kit::section_label(ui, "Will stop shipping");
        ui.label(RichText::new("Friends have these now, but you unticked them in Prism's export list (.packignore).").color(kit::pal::muted()));
        for file in stops.iter().take(30) {
            let ((), pressed) = kit::split_row(
                ui,
                |ui| {
                    ui.add(egui::Label::new(RichText::new(file).font(mono(11.0)).color(kit::pal::text_body())).truncate());
                },
                |ui| kit::small_button(ui, "Keep shipping", self.enabled),
            );
            if pressed {
                todo = Some(PrismDo::Keep(self.id.to_owned(), vec![file.clone()]));
            }
        }
        if stops.len() > 30 {
            ui.label(RichText::new(format!("and {} more", stops.len() - 30)).color(kit::pal::muted()));
        }
        ui.add_space(12.0);
        todo
    }

    /// The next update's version and author. Prism gets them too.
    fn details(&self, ui: &mut egui::Ui, typed: &mut Typed) {
        let d = &self.look.details;
        kit::section_label(ui, "This update");
        ui.columns(2, |cols| {
            let now = d.published.as_ref().map(|v| format!(" (friends have {v})")).unwrap_or_default();
            let one = |ui: &mut egui::Ui, label: String, typed: &mut Option<String>, offered: &str, clash: &Option<(String, String)>| {
                field_label(ui, &label);
                let mut text = typed.clone().unwrap_or_else(|| offered.to_owned());
                if text_field(ui, &mut text, self.enabled).changed() {
                    *typed = Some(text);
                }
                let Some((prisms, ours)) = clash else { return };
                ui.label(RichText::new("Changed in both places. Which one?").color(kit::pal::amber()));
                for (whose, value) in [("Prism's", prisms), ("Banada's", ours)] {
                    let value_words = if value.is_empty() { "(empty)" } else { value };
                    if kit::link(ui, &format!("{whose}: {value_words}"), ACCENT, self.enabled) {
                        *typed = Some(value.clone());
                    }
                }
            };
            one(&mut cols[0], format!("Version{now}"), &mut typed.version, &d.version, &d.version_clash);
            one(&mut cols[1], "Author".into(), &mut typed.author, &d.author, &d.author_clash);
        });
        if let Err(why) = typed.chosen(self.look) {
            ui.label(RichText::new(why).color(kit::pal::error()));
        }
        ui.add_space(8.0);
    }

    fn sync(&self, ui: &mut egui::Ui, confirm: &mut bool, notes: &mut String, typed: &mut Typed) -> Option<PrismDo> {
        let mut todo = None;
        let look = self.look;
        let mut ready = self.enabled;
        if look.for_friends() {
            self.details(ui, typed);
            ready &= typed.chosen(look).is_ok();
            field_label(ui, "What's new (optional): friends see this with the update");
            text_field_hint(ui, notes, self.enabled, "e.g. Added Create, fixed the crash at spawn");
            ui.add_space(8.0);
        }
        if !look.for_server() {
            if primary_button(ui, "Sync", ready) {
                todo = Some(PrismDo::Sync(self.id.to_owned()));
            }
            return todo;
        }
        if !*confirm {
            if primary_button(ui, "Sync…", ready) {
                todo = Some(PrismDo::AskSync);
            }
            return todo;
        }
        let words = match (self.server_alive, self.online) {
            (false, _) => "The server is off. It's started once to check the new mods, then stopped again.".to_owned(),
            (true, []) => "The server restarts with its new mods. Nobody is online.".to_owned(),
            (true, names) => format!("The server restarts with its new mods. Online now: {}.", names.join(", ")),
        };
        ui.add(egui::Label::new(RichText::new(words).color(kit::pal::amber())).wrap());
        let leaving: Vec<&str> = look.leaves_server().map(|m| m.name.as_str()).collect();
        if !leaving.is_empty() {
            let text = format!(
                "Without {}, any of its blocks and items disappear from the world for good. Back up the world first (Server, Backups) if you might want them.",
                leaving.join(", ")
            );
            ui.add(egui::Label::new(RichText::new(text).color(kit::pal::error())).wrap());
        }
        ui.label(RichText::new("Friends get the update once the server is running. If it won't start, its old mods go back and friends get nothing.").color(kit::pal::muted()));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if primary_button(ui, "Sync now", ready) {
                todo = Some(PrismDo::Sync(self.id.to_owned()));
            }
            if link_button(ui, "Cancel") {
                todo = Some(PrismDo::CancelSync);
            }
        });
        todo
    }

    /// Where every mod goes, and the link itself.
    fn all_mods(&self, ui: &mut egui::Ui, shown: &mut bool, filter: &mut String) -> Option<PrismDo> {
        let mut todo = None;
        ui.horizontal(|ui| {
            let words = if *shown { "Hide the full list" } else { "Where each mod goes" };
            if kit::link(ui, words, ACCENT, true) {
                *shown = !*shown;
            }
            ui.add_space(16.0);
            if kit::link(ui, "Link again…", kit::pal::muted(), self.enabled) {
                todo = Some(PrismDo::Pick(Some(self.id.to_owned())));
            }
            ui.add_space(16.0);
            if kit::link(ui, "Unlink", kit::pal::muted(), self.enabled) {
                todo = Some(PrismDo::Unlink(self.id.to_owned()));
            }
        });
        if !*shown {
            return todo;
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Taking the server off a mod leaves the server's own copy where it is.").color(kit::pal::muted()));
        text_field_hint(ui, filter, true, "Find a mod");
        let find = filter.trim().to_lowercase();
        for m in self.look.choices.iter().filter(|m| m.name.to_lowercase().contains(&find)) {
            kit::divider(ui);
            let ((), picked) = kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new(&m.name).color(kit::pal::text()));
                },
                |ui| self.dest_menu(ui, "all", &m.key, m.dest),
            );
            if picked.is_some() {
                todo = picked;
            }
        }
        todo
    }
}

fn file_list(ui: &mut egui::Ui, files: &[String]) {
    const MOST: usize = 60;
    for file in files.iter().take(MOST) {
        ui.add(egui::Label::new(RichText::new(file).font(mono(11.0)).color(kit::pal::text_body())).truncate());
    }
    if files.len() > MOST {
        ui.label(RichText::new(format!("and {} more", files.len() - MOST)).color(kit::pal::muted()));
    }
}
