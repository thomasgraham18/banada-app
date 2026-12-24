//! The Mods feature: install mod packs into game folders (the original app).
//! This file holds the state and reacts to clicks; anything slow is handed to
//! the worker thread (see worker.rs). Drawing lives in view.rs and
//! install_page.rs.

mod install_page;
mod theme;
mod view;
pub mod worker;

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{atomic::Ordering, mpsc::TryRecvError},
};

use banada_ui::{self as kit, space, text, Tone};
use eframe::egui::{self, Id, Key, Margin, Modifiers, RichText};

use banada_core::{
    buddy::Doing,
    catalog::{Catalog, Experience},
    pc_card::{PackNews, Verb},
};

use crate::{
    features::{Card, ContentUpdate, Cx, Feature, Playable},
    services::{
        deeds::{Deed, Tool},
        games_running::GameWatch,
        tasks::{Ended, TaskId},
    },
};

use worker::{Command, Event, FolderAsk, GameView, Handle, Pick, PickProblem, Picks};

use install_page::{draw_install_page, InstallPage, Outcome};
use theme::*;
use view::*;

// ------------------------------------------------------------------ State ---

/// The Home badge for a list that failed to load: a refused (unsigned or
/// old) list isn't the server being offline.
pub(crate) fn failure_badge(message: &str) -> &'static str {
    if message == banada_core::error::CONTENT_REJECTED {
        "Refused"
    } else {
        "Offline"
    }
}

enum GameList {
    Loading,
    Failed(String),
    Loaded(Vec<Row>),
}

/// One mod pack in the table, plus its transient UI state.
struct Row {
    view: GameView,
    /// Last result to show under the pack.
    note: Option<(String, NoteKind)>,
    /// Showing "Remove this mod? Yes / Keep it" instead of removing straight away.
    confirm_uninstall: bool,
    /// Showing what Repair does, with "Repair / Not now".
    confirm_repair: bool,
    /// Set when we're asking the player to pick a folder.
    prompt: Option<FolderAsk>,
    /// Folders picked so far for the install in progress (it may ask for
    /// several, one round at a time). Sent with every retry; cleared when
    /// the install ends or the player backs out.
    picks: Picks,
}

#[derive(Clone, Copy)]
enum NoteKind {
    Success,
    Error,
    /// Neutral, e.g. the player cancelled: nothing went wrong.
    Info,
}

/// The single operation in flight (we only ever run one at a time).
struct Busy {
    /// The pack being worked on (empty while loading the list).
    game_id: String,
    what: &'static str,
    /// The player pressed Cancel; we're waiting for the worker to stop.
    cancelling: bool,
    /// The operation as the app's task list knows it (not for list loads).
    task: Option<TaskId>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    All,
    Installed,
    Updates,
}

pub struct Mods {
    worker: Handle,
    /// Is a game with one of the installed packs running?
    watch: GameWatch,
    /// The install page, shown instead of the library while it's set.
    page: Option<InstallPage>,
    games: GameList,
    busy: Option<Busy>,
    /// Selected game (sidebar) and pack (table), by id.
    selected_game: String,
    selected_pack: String,
    tab: Tab,
    filter: String,
    /// Folders the player picked by hand this session, per game id.
    chosen_dirs: HashMap<String, PathBuf>,
    focus_filter: bool,
    /// A background re-check (after new content showed up) is on its way.
    quiet_refresh: bool,
}

/// What the player did this frame (collected while drawing, handled after,
/// so we're not mutating the list while iterating over it).
enum Action {
    SelectGame(String),
    SelectPack(String),
    SetTab(Tab),
    /// Install (or retry, with the folders picked so far).
    Install(GameView),
    /// First click on Uninstall: ask "are you sure?" (pack id).
    AskUninstall(String),
    /// "Keep it": back out of the confirmation (pack id).
    KeepMod(String),
    Uninstall(GameView),
    Repair(GameView),
    /// First click on Repair for a pack that is installed: explain it (pack id).
    AskRepair(String),
    CancelRepair(String),
    CheckFiles(GameView),
    /// Pick the folder the prompt asks for, then retry the install.
    PickFolder(GameView),
    /// Keep the picked folder although it lacks the expected file, and retry.
    UseAnyway(GameView),
    /// Pick the game folder without installing (game id).
    ChooseGameFolder(String),
    DismissPrompt(String),
    Cancel,
    /// Leave the install page (after it has finished).
    PageBack,
    Refresh,
}

impl Mods {
    /// The mono line over the page title: how many packs, how many are
    /// installed, how many have updates.
    fn eyebrow(&self) -> String {
        match &self.games {
            GameList::Loading => "Loading the list".into(),
            GameList::Failed(_) => "Server offline".into(),
            GameList::Loaded(rows) => {
                let installed = rows.iter().filter(|r| view::is_installed(r)).count();
                let updates = rows.iter().filter(|r| view::has_update(r)).count();
                let mut line = format!(
                    "{} · {} installed",
                    kit::plural(rows.len(), "pack"),
                    installed
                );
                if updates > 0 {
                    line.push_str(&format!(" · {}", kit::plural(updates, "update")));
                }
                line
            }
        }
    }

    pub fn new(cx: &mut Cx) -> Self {
        let worker = worker::spawn(cx.egui.clone());
        let _ = worker.commands.send(Command::Refresh { quiet: false });
        Mods {
            worker,
            watch: GameWatch::default(),
            page: None,
            games: GameList::Loading,
            // The first load is an operation like any other (keeps Refresh off).
            busy: Some(Busy {
                game_id: String::new(),
                what: "Loading",
                cancelling: false,
                task: None,
            }),
            selected_game: String::new(),
            selected_pack: String::new(),
            tab: Tab::All,
            filter: String::new(),
            chosen_dirs: HashMap::new(),
            focus_filter: false,
            quiet_refresh: false,
        }
    }

    /// Take in a background re-check: new data for every pack, keeping
    /// what's on screen for each (notes, folder prompts, picks). A pack
    /// whose manifest couldn't be fetched this time keeps its old row.
    fn merge_views(&mut self, views: Vec<GameView>) {
        let old = match std::mem::replace(&mut self.games, GameList::Loading) {
            GameList::Loaded(rows) => rows,
            _ => Vec::new(),
        };
        let fresh = views
            .into_iter()
            .map(|view| Row {
                view,
                note: None,
                confirm_uninstall: false,
                confirm_repair: false,
                prompt: None,
                picks: Picks::new(),
            })
            .collect();
        let rows = crate::features::merge_fresh(
            old,
            fresh,
            |r| r.view.entry.id.as_str(),
            |r| r.view.latest.is_some(),
            |o, r| {
                r.note = o.note;
                r.confirm_uninstall = o.confirm_uninstall;
                r.confirm_repair = o.confirm_repair;
                r.prompt = o.prompt;
                r.picks = o.picks;
            },
        );
        self.games = GameList::Loaded(rows);
    }

    fn row_mut(&mut self, pack_id: &str) -> Option<&mut Row> {
        match &mut self.games {
            GameList::Loaded(rows) => rows.iter_mut().find(|r| r.view.entry.id == pack_id),
            _ => None,
        }
    }

    /// Keep the selection pointing at something that exists and is visible.
    fn fix_selection(&mut self) {
        let GameList::Loaded(rows) = &self.games else {
            return;
        };
        let groups = groups(rows, &self.filter);
        if !groups.iter().any(|g| g.id == self.selected_game) {
            self.selected_game = groups.first().map(|g| g.id.clone()).unwrap_or_default();
        }
        let visible = visible_packs(rows, &self.selected_game, self.tab, &self.filter);
        if !visible
            .iter()
            .any(|r| r.view.entry.id == self.selected_pack)
        {
            self.selected_pack = visible
                .first()
                .map(|r| r.view.entry.id.clone())
                .unwrap_or_default();
        }
    }

    /// The operation in flight has ended: clear `busy` and tell the app's
    /// task list how it ended (it turns that into a notification).
    fn end_busy(&mut self, cx: &mut Cx, ended: Ended) {
        // Nothing runs now, so nothing is being cancelled.
        self.worker.cancel.store(false, Ordering::Relaxed);
        if let Some(task) = self.busy.take().and_then(|b| b.task) {
            cx.tasks.finish(task, ended);
        }
    }

    /// Apply everything the worker has said since the last frame.
    fn drain_events(&mut self, cx: &mut Cx) {
        loop {
            let event = match self.worker.events.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // The worker thread is gone; don't wait on it forever.
                    let message =
                        "The installer stopped working. Please close it and open it again.";
                    self.end_busy(cx, Ended::Failed(message.into()));
                    self.games = GameList::Failed(message.into());
                    break;
                }
            };
            match event {
                Event::Games {
                    result,
                    quiet: true,
                } => {
                    self.quiet_refresh = false;
                    // A failure changes nothing: the server may just be off.
                    if let Ok(views) = result {
                        self.merge_views(views);
                    }
                }
                Event::Games {
                    result: Ok(views),
                    quiet: false,
                } => {
                    self.busy = None;
                    self.games = GameList::Loaded(
                        views
                            .into_iter()
                            .map(|view| Row {
                                view,
                                note: None,
                                confirm_uninstall: false,
                                confirm_repair: false,
                                prompt: None,
                                picks: Picks::new(),
                            })
                            .collect(),
                    );
                }
                Event::Games {
                    result: Err(message),
                    quiet: false,
                } => {
                    self.busy = None;
                    self.games = GameList::Failed(message);
                }
                Event::Progress { game_id, progress } => {
                    // Ignore stragglers from an operation that already ended.
                    if let Some(page) = self
                        .page
                        .as_mut()
                        .filter(|p| p.pack_id == game_id && p.running())
                    {
                        page.on_progress(progress);
                        if let Some(task) = self.busy.as_ref().and_then(|b| b.task) {
                            let status = page.step_label(page.phase, true);
                            cx.tasks.update(
                                task,
                                Some(page.overall_fraction()),
                                sentence_case(status),
                            );
                            cx.tasks.set_cancellable(task, page.can_cancel());
                        }
                    }
                }
                Event::NeedFolder { game_id, ask } => {
                    let pause = if ask.is_game {
                        "Stopped to ask where the game is. Pick the folder on the Mods page."
                    } else {
                        "Stopped to ask for a folder. Pick it on the Mods page."
                    };
                    self.end_busy(cx, Ended::Cancelled(pause.into()));
                    // Back to the library, where the folder prompt lives.
                    self.page = None;
                    let mut forget = None;
                    if let Some(row) = self.row_mut(&game_id) {
                        if ask.problem == Some(PickProblem::NotAFolder) {
                            // Forget the unusable pick so the path line stays honest.
                            // (A pick missing its verify file is kept: the player
                            // may still say "use it anyway".)
                            row.picks.remove(&ask.key);
                            if ask.is_game {
                                forget = Some(row.view.entry.game_id().to_owned());
                            }
                        }
                        row.prompt = Some(ask);
                    }
                    if let Some(game) = forget {
                        self.chosen_dirs.remove(&game);
                    }
                }
                Event::Finished { view, message } => {
                    self.end_busy(cx, Ended::Finished(message.clone()));
                    if let Some(page) = self.page.as_mut().filter(|p| p.pack_id == view.entry.id) {
                        page.phase = 4;
                        page.fraction = 1.0;
                        page.file = format!("{} installed", plural(page.file_count, "file"));
                        page.log(format!("done: {}", message.to_lowercase()));
                        page.outcome = Some(Outcome::Done(message.clone()));
                    }
                    if let Some(row) = self.row_mut(&view.entry.id) {
                        row.view = *view;
                        row.note = Some((message, NoteKind::Success));
                        row.prompt = None;
                        row.picks.clear();
                    }
                }
                Event::Failed {
                    game_id,
                    message,
                    installed_now,
                    cancelled,
                } => {
                    self.end_busy(
                        cx,
                        if cancelled {
                            Ended::Cancelled(message.clone())
                        } else {
                            Ended::Failed(message.clone())
                        },
                    );
                    if let Some(page) = self.page.as_mut().filter(|p| p.pack_id == game_id) {
                        page.log(message.to_lowercase());
                        page.outcome = Some(if cancelled {
                            Outcome::Cancelled(message.clone())
                        } else {
                            Outcome::Failed(message.clone())
                        });
                    }
                    match self.row_mut(&game_id) {
                        Some(row) => {
                            // A failed install may have been rolled back.
                            row.view.installed = installed_now;
                            row.picks.clear();
                            let kind = if cancelled {
                                NoteKind::Info
                            } else {
                                NoteKind::Error
                            };
                            row.note = Some((message, kind));
                        }
                        None => self.games = GameList::Failed(message),
                    }
                }
            }
        }
    }

    fn start(&mut self, cx: &mut Cx, what: &'static str, pack_id: &str, cmd: Command) {
        let mut had_it = false;
        let mut pack = None;
        if let Some(row) = self.row_mut(pack_id) {
            had_it = is_installed(row);
            pack = Some((row.view.entry.name.clone(), row.view.entry.version.clone()));
            row.note = None;
            row.prompt = None;
            row.confirm_uninstall = false;
            row.confirm_repair = false;
        }
        // Only installs and repairs can be cancelled (until files are moved). A cancel left
        // over from the last install is cleared here, on the UI thread,
        // before the worker starts, so neither side can see a stale one.
        self.worker.cancel.store(false, Ordering::Relaxed);
        let cancel = matches!(cmd, Command::Install { .. } | Command::CheckFiles { .. })
            .then(|| self.worker.cancel.clone());
        let verb = match what {
            "Installing" => "Install",
            "Removing" => "Remove",
            "Repairing" => "Repair",
            other => other,
        };
        // An action ("Install example-game") reads right both while it runs
        // (Activity) and as the title of the notification when it ends.
        let task = cx.tasks.track(format!("{verb} {pack_id}"), cancel);
        match what {
            "Installing" => {
                cx.tasks.counts_as(task, Deed::Brought(pack_id.to_owned()));
                cx.tasks.shows_as(
                    task,
                    if had_it {
                        Doing::Updating
                    } else {
                        Doing::Installing
                    },
                );
                if let Some((pack, version)) = pack {
                    let verb = if had_it {
                        Verb::Updated
                    } else {
                        Verb::Installed
                    };
                    cx.tasks.announces(
                        task,
                        PackNews {
                            pack,
                            version,
                            verb,
                            t: 0,
                        },
                    );
                }
            }
            "Repairing" => cx.tasks.counts_as(task, Deed::Tool(Tool::Repair)),
            _ => {}
        }
        self.busy = Some(Busy {
            game_id: pack_id.to_owned(),
            what,
            cancelling: false,
            task: Some(task),
        });
        if self.worker.commands.send(cmd).is_err() {
            // The worker is gone; don't leave the UI waiting forever.
            let message = "The installer stopped working. Please restart it.";
            self.end_busy(cx, Ended::Failed(message.into()));
            self.games = GameList::Failed(message.into());
        }
    }

    fn perform(&mut self, cx: &mut Cx, action: Action) {
        match action {
            Action::SelectGame(id) => {
                self.selected_game = id;
                self.selected_pack.clear(); // fix_selection picks the first pack
            }
            Action::SelectPack(id) => self.selected_pack = id,
            Action::SetTab(tab) => self.tab = tab,
            Action::Install(view) => {
                let id = view.entry.id.clone();
                // A game folder chosen with "change" counts as a pick for
                // the pack's game location(s).
                // Failing that, the folder another pack of this game found,
                // which is the one the header shows.
                let game_dir = self
                    .chosen_dirs
                    .get(view.entry.game_id())
                    .cloned()
                    .or_else(|| {
                        let GameList::Loaded(rows) = &self.games else {
                            return None;
                        };
                        if view.game_dir().is_some() {
                            return None; // the worker finds it again itself
                        }
                        known_game_dir(rows, view.entry.game_id()).map(|f| f.path.clone())
                    });
                let game_keys = view
                    .info
                    .as_ref()
                    .map(|i| i.game_locations.clone())
                    .unwrap_or_default();
                let picks = match self.row_mut(&id) {
                    Some(row) => {
                        if let Some(dir) = game_dir {
                            for key in game_keys {
                                // Keep an existing pick of the same folder (it may be "use it anyway").
                                if row.picks.get(&key).is_none_or(|p| p.path != dir) {
                                    row.picks.insert(key, Pick::new(dir.clone()));
                                }
                            }
                        }
                        row.picks.clone()
                    }
                    None => Picks::new(),
                };
                self.page = Some(InstallPage::new(&view));
                self.start(
                    cx,
                    "Installing",
                    &id,
                    Command::Install {
                        game: view.entry,
                        picks,
                    },
                );
            }
            Action::AskUninstall(id) => {
                if let Some(row) = self.row_mut(&id) {
                    row.confirm_uninstall = true;
                }
            }
            Action::KeepMod(id) => {
                if let Some(row) = self.row_mut(&id) {
                    row.confirm_uninstall = false;
                }
            }
            Action::Uninstall(view) => {
                let id = view.entry.id.clone();
                self.start(cx, "Removing", &id, Command::Uninstall { view });
            }
            Action::Repair(view) => {
                let id = view.entry.id.clone();
                self.start(cx, "Repairing", &id, Command::Repair { view });
            }
            Action::AskRepair(id) => {
                if let Some(row) = self.row_mut(&id) {
                    row.confirm_repair = true;
                }
            }
            Action::CancelRepair(id) => {
                if let Some(row) = self.row_mut(&id) {
                    row.confirm_repair = false;
                }
            }
            Action::CheckFiles(view) => {
                let id = view.entry.id.clone();
                self.start(cx, "Repairing", &id, Command::CheckFiles { view });
            }
            Action::PickFolder(view) => {
                let id = view.entry.id.clone();
                let Some(ask) = self.row_mut(&id).and_then(|r| r.prompt.clone()) else {
                    return;
                };
                let title = if ask.is_game {
                    format!("Select the {} folder", view.entry.game_name())
                } else {
                    format!("Select the folder for \"{}\"", ask.label)
                };
                // The dialog blocks this thread until the player closes it,
                // which is fine: it's modal anyway.
                let picked = rfd::FileDialog::new().set_title(title).pick_folder();
                // If they closed the dialog, the prompt simply stays showing.
                if let Some(dir) = picked {
                    if ask.is_game {
                        // Remembered for this game's other packs too.
                        self.chosen_dirs
                            .insert(view.entry.game_id().to_owned(), dir.clone());
                    }
                    if let Some(row) = self.row_mut(&id) {
                        row.picks.insert(ask.key, Pick::new(dir));
                    }
                    self.perform(cx, Action::Install(view));
                }
            }
            Action::UseAnyway(view) => {
                if let Some(row) = self.row_mut(&view.entry.id) {
                    if let Some(FolderAsk {
                        key,
                        problem: Some(PickProblem::MissingFile { folder, .. }),
                        ..
                    }) = row.prompt.clone()
                    {
                        row.picks.insert(
                            key,
                            Pick {
                                path: folder,
                                force: true,
                            },
                        );
                    }
                }
                self.perform(cx, Action::Install(view));
            }
            Action::ChooseGameFolder(game_id) => {
                let picked = rfd::FileDialog::new()
                    .set_title("Select the game folder")
                    .pick_folder();
                if let Some(dir) = picked {
                    // Checked against the pack's rules when the player installs.
                    self.chosen_dirs.insert(game_id, dir);
                }
            }
            Action::DismissPrompt(id) => {
                // Backing out ends this install attempt: start fresh next time.
                if let Some(row) = self.row_mut(&id) {
                    row.prompt = None;
                    row.picks.clear();
                }
            }
            Action::Cancel => {
                self.worker.cancel.store(true, Ordering::Relaxed);
                if let Some(busy) = &mut self.busy {
                    busy.cancelling = true;
                    // So Activity says "Cancelling…" too.
                    if let Some(task) = busy.task {
                        cx.tasks.cancel(task);
                    }
                }
                if let Some(page) = &mut self.page {
                    page.cancelling = true;
                    page.log("cancelling…");
                }
            }
            Action::PageBack => self.page = None,
            Action::Refresh => {
                self.games = GameList::Loading;
                self.busy = Some(Busy {
                    game_id: String::new(),
                    what: "Loading",
                    cancelling: false,
                    task: None,
                });
                let _ = self.worker.commands.send(Command::Refresh { quiet: false });
            }
        }
    }

    /// Up/Down/Enter and "/" when the player isn't typing in the filter box.
    fn keyboard(&mut self, ctx: &egui::Context) -> Option<Action> {
        if let Some(page) = &self.page {
            let (esc, enter) =
                ctx.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
            return if page.running() {
                (esc && page.can_cancel()).then_some(Action::Cancel)
            } else {
                (esc || enter).then_some(Action::PageBack)
            };
        }
        if ctx.egui_wants_keyboard_input() {
            // Typing in the filter: Escape clears it and leaves the box.
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.filter.clear();
                ctx.memory_mut(|m| m.surrender_focus(Id::unique(FILTER_ID)));
            }
            return None;
        }
        // "/" jumps to the filter box. Swallow the character so it isn't typed.
        let slash = ctx.input_mut(|i| {
            let hit = i.consume_key(Modifiers::NONE, Key::Slash);
            if hit {
                i.events
                    .retain(|e| !matches!(e, egui::Event::Text(t) if t == "/"));
            }
            hit
        });
        if slash {
            self.focus_filter = true;
        }

        let GameList::Loaded(rows) = &self.games else {
            return None;
        };
        let visible = visible_packs(rows, &self.selected_game, self.tab, &self.filter);
        let current = visible
            .iter()
            .position(|r| r.view.entry.id == self.selected_pack);

        let (up, down, enter) = ctx.input(|i| {
            (
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::Enter),
            )
        });
        if up || down {
            let next = match (current, up) {
                (Some(i), true) => i.saturating_sub(1),
                (Some(i), false) => (i + 1).min(visible.len().saturating_sub(1)),
                (None, _) => 0,
            };
            return visible
                .get(next)
                .map(|r| Action::SelectPack(r.view.entry.id.clone()));
        }
        if enter && self.busy.is_none() {
            let row = visible.get(current?)?;
            return primary_action(row).map(|(_, action)| action);
        }
        None
    }
}

/// This feature's id (`Feature::id`, and the owner of its tasks).
const ID: &str = "mods";

/// "copying into game folder" -> "Copying into game folder".
fn sentence_case(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

impl Feature for Mods {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &str {
        "Mods"
    }

    fn icon(&self) -> banada_ui::Icon {
        banada_ui::Icon::Layers
    }

    fn news(&self) -> Option<String> {
        self.busy
            .as_ref()
            .filter(|b| !b.game_id.is_empty())
            .map(|b| format!("{} {}", b.what, b.game_id))
    }

    fn card(&self) -> Card {
        let (status, badge) = match &self.games {
            GameList::Loading => ("Loading the mod list…".to_owned(), None),
            GameList::Failed(m) => (
                "Couldn't load the mod list.".to_owned(),
                Some((failure_badge(m).to_owned(), Tone::Error)),
            ),
            GameList::Loaded(rows) => {
                let installed = rows.iter().filter(|r| is_installed(r)).count();
                let updates = rows.iter().filter(|r| has_update(r)).count();
                let status = if installed == 0 {
                    format!(
                        "{} available, none installed yet.",
                        plural(rows.len(), "pack")
                    )
                } else {
                    format!("{} of {} installed.", installed, plural(rows.len(), "pack"))
                };
                let badge = match updates {
                    0 => None,
                    1 => Some(("1 update".to_owned(), Tone::Accent)),
                    n => Some((format!("{n} updates"), Tone::Accent)),
                };
                (status, badge)
            }
        };
        let status = match self.busy.as_ref().filter(|b| !b.game_id.is_empty()) {
            Some(b) => format!("{} {}…", b.what, b.game_id),
            None => status,
        };
        Card {
            title: "Mods".into(),
            status,
            badge,
            // No button: Home's "Check now" and the Mods page's Refresh cover it.
            action: None,
        }
    }

    fn has_installed(&self) -> bool {
        matches!(&self.games, GameList::Loaded(rows) if rows.iter().any(is_installed))
    }

    fn catalog_changed(&mut self, catalog: &Catalog, _cx: &mut Cx) {
        if self.quiet_refresh || matches!(self.games, GameList::Loading) {
            return; // a list is on its way already
        }
        let offered: BTreeMap<&str, &str> = catalog
            .of(&Experience::Mods)
            .map(|e| (e.id.as_str(), e.version.as_str()))
            .collect();
        let same = match &self.games {
            GameList::Loaded(rows) => {
                rows.len() == offered.len()
                    && rows
                        .iter()
                        // A row whose manifest didn't load is fetched again.
                        .all(|r| {
                            r.view.latest.is_some()
                                && offered.get(r.view.entry.id.as_str())
                                    == Some(&r.view.entry.version.as_str())
                        })
            }
            _ => false,
        };
        if !same {
            self.quiet_refresh = true;
            let _ = self.worker.commands.send(Command::Refresh { quiet: true });
        }
    }

    /// One Play row per Steam game that has an installed pack: Steam starts
    /// the game (`steam://rungameid/<app id>`). Updates stay in Updates.
    fn playables(&self) -> Vec<Playable> {
        let GameList::Loaded(rows) = &self.games else {
            return Vec::new();
        };
        let mut seen = std::collections::BTreeSet::new();
        rows.iter()
            .filter(|r| is_installed(r))
            .filter_map(|r| {
                let app_id = r.view.info.as_ref()?.steam_app_id?;
                seen.insert(r.view.entry.game_id().to_owned())
                    .then(|| Playable {
                        entry_id: r.view.entry.id.clone(),
                        name: r.view.entry.game_name().to_owned(),
                        detail: format!("Starts through Steam · with {}", r.view.entry.name),
                        update: false,
                        ready: self.busy.is_none() && app_id > 0,
                        status: None,
                    })
            })
            .collect()
    }

    fn play(&mut self, entry_id: &str, _cx: &mut Cx) -> bool {
        let GameList::Loaded(rows) = &self.games else {
            return false;
        };
        let Some(app_id) = rows
            .iter()
            .find(|r| r.view.entry.id == entry_id)
            .and_then(|r| r.view.info.as_ref()?.steam_app_id)
        else {
            return false;
        };
        if crate::services::pretend::on() {
            return false;
        }
        // Steam is asked to start the game; Banada starts nothing itself.
        if let Err(e) = std::process::Command::new("explorer.exe")
            .arg(format!("steam://rungameid/{app_id}"))
            .spawn()
        {
            crate::services::log::error(format!("mods: starting Steam game {app_id}: {e}"));
        }
        false
    }

    fn updates(&self) -> Vec<ContentUpdate> {
        let GameList::Loaded(rows) = &self.games else {
            return Vec::new();
        };
        rows.iter()
            .filter_map(|row| {
                let Status::UpdateAvailable { installed, latest } = status_of(&row.view) else {
                    return None;
                };
                let id = &row.view.entry.id;
                let busy = match &self.busy {
                    Some(b) if &b.game_id == id => Some(format!("{}…", b.what)),
                    Some(b) if b.game_id.is_empty() => Some("Loading the mod list…".to_owned()),
                    Some(_) => Some("Waiting for another mod task".to_owned()),
                    None => None,
                };
                let problem = match &row.note {
                    Some((message, NoteKind::Error)) => Some(message.clone()),
                    _ => None,
                };
                Some(ContentUpdate {
                    feature_id: ID,
                    entry_id: id.clone(),
                    name: row.view.entry.name.clone(),
                    installed_version: installed,
                    available_version: latest,
                    download_bytes: row.view.changes.as_ref().map(|c| c.bytes),
                    summary: row
                        .view
                        .changes
                        .as_ref()
                        .map(|c| c.summary())
                        .unwrap_or_default(),
                    notes: row.view.entry.notes.clone(),
                    action: "Update".into(),
                    problem,
                    busy,
                })
            })
            .collect()
    }

    fn start_update(&mut self, entry_id: &str, cx: &mut Cx) -> bool {
        if self.busy.is_some() {
            return false;
        }
        let view = match &self.games {
            GameList::Loaded(rows) => rows
                .iter()
                .find(|r| r.view.entry.id == entry_id && has_update(r))
                .map(|r| r.view.clone()),
            _ => None,
        };
        let Some(view) = view else { return false };
        self.selected_game = view.entry.game_id().to_owned();
        self.selected_pack = view.entry.id.clone();
        // The usual install path, with all its checks and the install page.
        self.perform(cx, Action::Install(view));
        true
    }

    fn poll(&mut self, cx: &mut Cx) {
        // Cancel may also come from Activity, which sets the same flag.
        // Checked before the events, so the page shows it at once. The flag
        // is only ever true while an install runs (`start` clears it).
        if self.worker.cancel.load(Ordering::Relaxed) {
            if let Some(page) = self.page.as_mut().filter(|p| p.running() && !p.cancelling) {
                page.cancelling = true;
                page.log("cancelling…");
            }
            if let Some(busy) = &mut self.busy {
                busy.cancelling = true;
            }
        }
        self.drain_events(cx);
        self.fix_selection();
        let packs = match &self.games {
            GameList::Loaded(rows) => rows
                .iter()
                .map(|r| &r.view)
                .filter(|v| v.installed.is_some())
                .map(|v| {
                    let e = &v.entry;
                    (
                        e.id.clone(),
                        e.name.clone(),
                        e.game_name.clone().unwrap_or_else(|| e.name.clone()),
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        let ctx = cx.egui.clone();
        self.watch
            .watch_packs(packs, || Box::new(move || ctx.request_repaint()));
    }

    fn played(&self) -> Option<String> {
        self.watch.game().map(|g| g.name)
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let ctx = ui.ctx().clone();
        let mut action: Option<Action> = self.keyboard(&ctx);
        let idle = self.busy.is_none();

        if let Some(page) = &self.page {
            if let Some(a) = draw_install_page(ui, page) {
                action = Some(a);
            }
            if let Some(action) = action {
                self.perform(cx, action);
            }
            return;
        }

        // ---- page header
        egui::Panel::top("mods-top")
            .exact_size(118.0)
            .frame(bar_frame(Margin {
                left: kit::PAGE_MARGIN_X as i8,
                right: kit::PAGE_MARGIN_X as i8,
                top: kit::PAGE_MARGIN_TOP as i8,
                bottom: 0,
            }))
            .show(ui, |ui| {
                let eyebrow = self.eyebrow();
                kit::page_header_with(ui, Some(&eyebrow), "Mods", None, |ui| {
                    if kit::secondary_button(ui, "Check for updates", idle) {
                        action = Some(Action::Refresh);
                    }
                });
            });

        // ---- footer: server status and keyboard hints
        let dot_color = match &self.games {
            GameList::Loaded(_) => kit::pal::mint(),
            GameList::Loading => kit::pal::amber(),
            GameList::Failed(_) => kit::pal::error(),
        };
        egui::Panel::bottom("mods-footer")
            .exact_size(34.0)
            .frame(bar_frame(Margin::symmetric(space::XL as i8, 0)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = space::S;
                    kit::dot(ui, dot_color, 7.0);
                    ui.label(
                        RichText::new(server_host())
                            .font(regular(12.0))
                            .color(kit::pal::muted()),
                    );
                    ui.add_space(space::M);
                    ui.label(
                        RichText::new("↑↓ select   Enter install   / filter")
                            .font(text(12.0))
                            .color(kit::pal::muted()),
                    );
                });
            });

        // ---- games list
        // In a narrow window (zoomed in) it gives the pack names its room.
        let games_width = if ui.ctx().content_rect().width() < kit::zoom::NARROW {
            SIDEBAR_NARROW
        } else {
            SIDEBAR_WIDTH
        };
        egui::Panel::left("mods-sidebar")
            .exact_size(games_width + kit::PAGE_MARGIN_X)
            .resizable(false)
            .frame(bar_frame(Margin {
                // Under the title, and off the line over it as the list is.
                left: kit::PAGE_MARGIN_X as i8,
                right: space::S as i8,
                top: space::M as i8,
                bottom: 0,
            }))
            .show(ui, |ui| {
                kit::section_label(ui, "Games");
                ui.add_space(space::S);
                ui.spacing_mut().item_spacing.y = 2.0;
                if let GameList::Loaded(rows) = &self.games {
                    for g in groups(rows, &self.filter) {
                        let selected = g.id == self.selected_game;
                        if sidebar_item(ui, &g, selected).clicked() {
                            action = Some(Action::SelectGame(g.id.clone()));
                        }
                    }
                }
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.add_space(space::L);
                kit::section_label(ui, "Filter");
                let id = Id::unique(FILTER_ID);
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .id(id)
                        .hint_text(RichText::new("Type to filter  ( / )").color(kit::pal::muted()))
                        .margin(Margin::symmetric(10, 8))
                        .desired_width(games_width - space::S),
                );
                if std::mem::take(&mut self.focus_filter) {
                    ui.memory_mut(|m| m.request_focus(id));
                }
            });

        // ---- main area
        // The margins are inside the scroll area (and the messages' frame),
        // so the scroll bar sits at the window's right edge.
        let margin = Margin {
            left: space::L as i8,
            right: space::XL as i8,
            top: space::M as i8,
            bottom: space::M as i8,
        };
        egui::CentralPanel::default()
            .frame(bar_frame(Margin::ZERO))
            .show(ui, |ui| match &self.games {
                GameList::Loading => {
                    bar_frame(margin).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Loading the mod list…").color(kit::pal::muted()),
                            );
                        });
                    });
                }
                GameList::Failed(message) => {
                    bar_frame(margin).show(ui, |ui| {
                        ui.label(RichText::new(message).color(kit::pal::error()));
                    });
                }
                GameList::Loaded(rows) if rows.is_empty() => {
                    bar_frame(margin).show(ui, |ui| {
                        ui.label(
                            RichText::new("There are no mods available yet.")
                                .color(kit::pal::muted()),
                        );
                    });
                }
                GameList::Loaded(rows) => {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            bar_frame(margin).show(ui, |ui| {
                                let view = MainView {
                                    rows,
                                    busy: self.busy.as_ref(),
                                    chosen_dirs: &self.chosen_dirs,
                                    game: &self.selected_game,
                                    pack: &self.selected_pack,
                                    tab: self.tab,
                                    filter: &self.filter,
                                };
                                if let Some(a) = draw_main(ui, &view) {
                                    action = Some(a);
                                }
                            });
                        });
                }
            });

        if let Some(action) = action {
            self.perform(cx, action);
        }
    }
}

#[cfg(test)]
mod badge_tests {
    #[test]
    fn a_refused_list_is_not_called_offline() {
        assert_eq!(
            super::failure_badge(banada_core::error::CONTENT_REJECTED),
            "Refused"
        );
        assert_eq!(
            super::failure_badge("Couldn't reach the server."),
            "Offline"
        );
    }
}
