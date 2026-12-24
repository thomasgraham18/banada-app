//! Release > Release: where the newest code, the owner's PCs and everyone
//! stand, what is in it, what friends will read, and who is behind. The work is
//! `release_card`'s and `release_run`'s.

use std::time::Duration;

use banada_admin::{health, usage};
use banada_ui::{
    panes::{self, Btn, Cell, Cta, Page, Stop, Track::Fr, Tracks, K},
    plural,
    sticker::Sticker,
};
use eframe::egui::{self, Color32};

use super::{ask, history};
use crate::{
    app::App,
    release_card::{self, Pop, Press},
    release_run::{self as run, Left, Mode, Plan, State, Status},
};

/// Something pressed, done after the page is drawn.
pub(super) enum Act {
    Old(Press),
    Open(Pop),
    /// "Give it to everyone" with nothing checked yet: check, then ask.
    CheckThenGive,
}

/// One stop's words and button.
struct Stage {
    color: Color32,
    head: String,
    line: String,
    button: Option<(Kind, String, Act)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Coral,
    Quiet,
}

fn stage(color: Color32, head: impl Into<String>, line: impl Into<String>) -> Stage {
    Stage { color, head: head.into(), line: line.into(), button: None }
}

/// What the page knows from the files.
struct Known<'a> {
    public: Option<&'a str>,
    private: Option<&'a str>,
}

impl Known<'_> {
    fn newest_built(&self) -> Option<&str> {
        self.private.or(self.public)
    }
}

fn so_far(seconds: u64) -> String {
    format!("{} min {:02} s", seconds / 60, seconds % 60)
}

fn new_code(status: &Status, known: &Known<'_>) -> Stage {
    let since = || known.newest_built().map_or_else(|| "Nothing new".to_owned(), |v| format!("Nothing new since {v}"));
    match &status.state {
        State::Idle => {
            let mut s = stage(panes::CY, "Not checked", "Look at what is new on main");
            let kind = if known.private.is_some() { Kind::Quiet } else { Kind::Coral };
            s.button = Some((kind, "Check what\u{2019}s new".to_owned(), Act::Old(Press::Check)));
            s
        }
        State::Checking => stage(panes::AM, "Checking", "Looking at the newest code"),
        State::Nothing(_) => stage(panes::MI, "All built", since()),
        State::Ready(plan) if plan.resume => {
            let version = plan.versions[plan.picked.min(plan.versions.len() - 1)].version.clone();
            let mut s = stage(panes::AM, version, "On GitHub, but friends don\u{2019}t have it");
            s.button = Some((Kind::Coral, "Finish it".to_owned(), Act::Open(Pop::Build)));
            s
        }
        State::Ready(plan) if !plan.can_build() => stage(panes::MI, "All built", since()),
        State::Ready(plan) => {
            let n = if plan.new_commits > 0 { plan.new_commits as usize } else { plan.commits.len() };
            let waiting = !plan.private_version.is_empty();
            let next = plan.versions[plan.picked.min(plan.versions.len() - 1)].version.clone();
            let line = if waiting { "Can wait for the next one".to_owned() } else { format!("Would be {next}") };
            let mut s = stage(panes::CY, plural(n, "change"), line);
            s.button = Some(if waiting {
                (Kind::Quiet, "Build for my PCs".to_owned(), Act::Open(Pop::Build))
            } else {
                (Kind::Coral, "Build it for my PCs".to_owned(), Act::Open(Pop::Build))
            });
            s
        }
        State::Running { mode: Mode::Undo, .. } => stage(panes::AM, "Putting back", "The files go back as they were"),
        State::Running { version, started, .. } => {
            let gone = run::now().saturating_sub(*started);
            stage(panes::AM, format!("Building {version}"), format!("{} so far", so_far(gone)))
        }
        State::Done(_) => stage(panes::MI, "All built", "The release is done"),
        State::Problems { .. } => stage(panes::AM, "Out, mostly", "Some last steps failed"),
        // What to do about it stands under the stops.
        State::Stopped { .. } => stage(panes::ER, "Stopped", "The last one stopped"),
        State::Elsewhere => stage(panes::AM, "Releasing", "From the desktop shortcut"),
    }
}

/// The private build waits to be given out, and nothing stands in the way.
fn may_give(state: &State) -> bool {
    matches!(state, State::Idle | State::Nothing(_) | State::Done(_) | State::Ready(_))
}

fn mine(status: &Status, known: &Known<'_>, fresh: bool) -> Stage {
    let Some(version) = known.private else {
        return match known.public {
            Some(v) => stage(panes::MI, v, "Same as everyone"),
            None => stage(panes::CY, "Nothing yet", "No release yet"),
        };
    };
    let mut s = stage(panes::CY, version, "Only you have it");
    if may_give(&status.state) {
        let act = match &status.state {
            State::Ready(_) => Act::Open(Pop::Give),
            _ => Act::CheckThenGive,
        };
        // With new code on the way to the owner's PCs, that is not the step to push.
        let kind = if fresh { Kind::Quiet } else { Kind::Coral };
        s.button = Some((kind, "Give it to everyone".to_owned(), act));
    }
    s
}

/// The friends on the newest release and on an older one.
fn friends(app: &App, public: Option<&str>) -> (usize, usize) {
    let behind = |v: &str| public.is_some_and(|p| health::is_behind(v, p));
    let versions = app.today.people.iter().filter(|p| !p.own).filter_map(|p| p.version.as_deref());
    let (older, up): (Vec<_>, Vec<_>) = versions.partition(|v| behind(v));
    (up.len(), older.len())
}

fn everyone(app: &App, known: &Known<'_>) -> Stage {
    let Some(version) = known.public else { return stage(panes::CY, "Nothing yet", "No release yet") };
    let (up, older) = friends(app, known.public);
    let line = match (up, older) {
        (0, 0) => "No friend has opened Banada yet".to_owned(),
        (_, 0) => "All your friends have it".to_owned(),
        (1, _) => format!("1 friend has it, {older} {} older", if older == 1 { "is" } else { "are" }),
        _ => format!("{up} friends have it, {older} {} older", if older == 1 { "is" } else { "are" }),
    };
    stage(if known.private.is_some() { panes::AM } else { panes::MI }, version, line)
}

/// The status and "Check what's new" at the right of the tabs.
fn actions(ui: &mut egui::Ui, k: K, status: &Status, able: bool, acts: &mut Vec<Act>) {
    match &status.state {
        State::Ready(_) | State::Nothing(_) => {
            panes::st(ui, k, panes::MI, "Checked");
        }
        State::Checking => {
            panes::st(ui, k, panes::AM, "Checking");
        }
        State::Running { .. } | State::Elsewhere => {
            panes::st(ui, k, panes::AM, "Building");
        }
        State::Stopped { .. } => {
            panes::st(ui, k, panes::ER, "Stopped");
        }
        _ => {}
    }
    // A new check would take a stopped run's place, and its way back with it.
    let free = matches!(status.state, State::Idle | State::Nothing(_) | State::Ready(_));
    if free && able && panes::lk(ui, k, "Check what\u{2019}s new").clicked() {
        acts.push(Act::Old(Press::Check));
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    crate::pages::today::keep_read(app);
    let status = app.release.status();
    let public = app.today.facts.public.clone();
    let private = app.today.facts.private.clone();
    let known = Known { public: public.as_deref(), private: private.as_deref() };
    let has_repo = app.release.has_repo();
    let able = has_repo && app.ws.is_some();
    if let State::Ready(plan) = &status.state {
        release_card::take_plan(&mut app.release, plan, status.run.as_deref());
    }
    ask::follow(app, &status);
    let mut acts = Vec::new();

    panes::page(ui, "release", |ui, p| {
        let k = p.k;
        super::bar(app, ui, p, |ui, _| actions(ui, k, &status, able, &mut acts));
        if !has_repo {
            let why = if cfg!(debug_assertions) {
                "A debug build only tries releases out: set BANADA_RELEASE_REPO to a scratch clone."
            } else {
                "Run this tool from the Banada repository (or install it from a release) to release from here."
            };
            panes::empty(ui, k, Sticker::Sled, "Can\u{2019}t release from here", why);
            history::draw(app, ui, k);
            return;
        }
        if app.ws.is_none() {
            panes::empty(ui, k, Sticker::Sled, "Open a workspace first.", "");
            return;
        }
        if let Some(error) = app.release.error.clone() {
            panes::warn(ui, k, panes::ER, &error, |_| ());
            panes::gap(ui, k, 14.0);
        }
        let fresh = matches!(&status.state, State::Ready(plan) if plan.can_build() && plan.private_version.is_empty());
        let stages = [new_code(&status, &known), mine(&status, &known, fresh), everyone(app, &known)];
        flow(ui, p, stages, matches!(status.state, State::Running { .. }), &mut acts);
        panes::gap(ui, k, 22.0);
        let tracks = Tracks::new(&[Fr(1.1), Fr(1.0), Fr(0.8)]).wide(&[Fr(1.2), Fr(1.0), Fr(0.8)]).tight(&[Fr(1.0)]);
        panes::grid(ui, p, "release", &tracks, &[Cell::scroll(), Cell::scroll(), Cell::span()], |ui, column| match column {
            0 => left(app, ui, k, &status, &mut acts),
            1 => words(app, ui, k, &status),
            _ => {
                older(app, ui, k, &known);
                panes::gap(ui, k, 18.0);
                history::draw(app, ui, k);
            }
        });
    });
    ask::draw(app, ui.ctx(), &status, &mut acts);
    history::pop(app, ui.ctx());
    crate::buddies::play_over(app, ui.ctx());

    for act in acts {
        match act {
            Act::Old(press) => release_card::act(app, press, &status),
            Act::Open(pop) => {
                app.release.error = None;
                app.release.pop = Some((pop, true));
            }
            Act::CheckThenGive => {
                app.release.want_give = true;
                release_card::act(app, Press::Check, &status);
            }
        }
    }
}

fn flow(ui: &mut egui::Ui, p: Page, stages: [Stage; 3], running: bool, acts: &mut Vec<Act>) {
    let pictures = [Sticker::BrickStack, Sticker::IglooAwake, Sticker::LongTable];
    let labels = ["New code", "Your PCs", "Everyone"];
    let stops: Vec<Stop<'_>> = stages
        .iter()
        .zip(pictures.into_iter().zip(labels))
        .map(|(s, (picture, label))| Stop { color: s.color, label, head: &s.head, line: &s.line, picture })
        .collect();
    let shown: Vec<Option<(Kind, &str)>> = stages.iter().map(|s| s.button.as_ref().map(|(k, w, _)| (*k, w.as_str()))).collect();
    let k = p.k;
    let mut pressed = None;
    panes::stops(ui, p, &stops, &[running, false], |ui, i| {
        let Some((kind, words)) = shown[i] else { return };
        let clicked = match kind {
            Kind::Coral => panes::cta(ui, k, Cta::Small, words, true).clicked(),
            Kind::Quiet => panes::btn_big(ui, k, Btn::Quiet, words).clicked(),
        };
        if clicked {
            pressed = Some(i);
        }
    });
    drop(shown);
    drop(stops);
    if let Some((_, _, act)) = pressed.and_then(|i| stages.into_iter().nth(i)).and_then(|s| s.button) {
        acts.push(act);
    }
}

/// The steps of the run, with what each took.
fn steps(ui: &mut egui::Ui, k: K, status: &Status, now: u64, failed: bool) {
    let all: Vec<_> = run::all_steps().collect();
    let at = status.taken.last().and_then(|(id, _)| all.iter().position(|s| s.0 == id)).unwrap_or(0);
    let took = |i: usize| {
        let id = all[i].0;
        let from = status.taken.iter().position(|(s, _)| s == id)?;
        let end = status.taken.get(from + 1).map_or(now, |n| n.1);
        let s = end.saturating_sub(status.taken[from].1);
        Some(if s < 60 { format!("{s} s") } else { format!("{} min", s / 60) })
    };
    let times: Vec<String> = (0..all.len()).map(|i| took(i).unwrap_or_default()).collect();
    let rows: Vec<(&str, &str)> = all.iter().zip(&times).map(|(s, t)| (s.1, t.as_str())).collect();
    panes::steps(ui, k, &rows, at, failed);
}

fn log_link(ui: &mut egui::Ui, k: K, status: &Status, words: &str, acts: &mut Vec<Act>) {
    if status.log.is_empty() {
        return;
    }
    panes::bt(ui, k, |ui| {
        if panes::btn(ui, k, Btn::Quiet, words).clicked() {
            acts.push(Act::Open(Pop::Log));
        }
    });
}

fn commits(ui: &mut egui::Ui, k: K, plan: &Plan) {
    let title = match () {
        _ if plan.can_build() => "What\u{2019}s in the new code".to_owned(),
        _ => format!("What\u{2019}s in {}", plan.private_version),
    };
    let count = plural(plan.commits.len(), "thing");
    panes::sec(ui, k, &title, &count, |ui| {
        for commit in &plan.commits {
            panes::Row::new(commit).plain().thin().dot(panes::MI).show(ui, k);
        }
        if plan.commits.is_empty() {
            panes::fade(ui, k, "No changes are listed.");
        }
        if plan.can_build() {
            panes::fade(ui, k, "Also updated: the site server and Banada Admin.");
        }
        for warning in &plan.warnings {
            panes::gap(ui, k, 8.0);
            panes::say(ui, k, 14.0, panes::AM, warning);
        }
    });
}

fn left(app: &App, ui: &mut egui::Ui, k: K, status: &Status, acts: &mut Vec<Act>) {
    let able = app.ws.is_some();
    let now = run::now();
    match &status.state {
        State::Idle => panes::sec(ui, k, "What\u{2019}s new", "", |ui| {
            panes::fade(ui, k, "Check what\u{2019}s new to see it. Nothing changes until you confirm.");
        }),
        State::Checking => {
            panes::loading(ui, k, "Checking what\u{2019}s ready\u{2026}");
            log_link(ui, k, status, "Show the details", acts);
        }
        State::Nothing(text) => panes::sec(ui, k, "What went out", "", |ui| {
            panes::say(ui, k, 15.0, panes::TX, text);
            log_link(ui, k, status, "Show the details", acts);
        }),
        State::Ready(plan) => {
            commits(ui, k, plan);
            log_link(ui, k, status, "Show the details", acts);
        }
        State::Running { mode, version, started, quiet, .. } => {
            let title = match mode {
                Mode::Undo => "Putting the files back".to_owned(),
                _ => format!("Building {version}"),
            };
            let gone = so_far(now.saturating_sub(*started));
            let time = |ui: &mut egui::Ui| {
                panes::value(ui, k, &gone, panes::MUT);
            };
            panes::sec_with(ui, k, &title, time, |ui| {
                if *mode != Mode::Undo {
                    steps(ui, k, status, now, false);
                } else {
                    panes::loading(ui, k, "Putting the files back\u{2026}");
                }
                if *quiet {
                    panes::gap(ui, k, 8.0);
                    panes::say(ui, k, 14.0, panes::AM, "This is taking longer than usual. Have a look at the details.");
                }
                panes::fade(ui, k, "You can close Banada Admin. The release carries on, and shows up here again.");
                log_link(ui, k, status, "Show the details", acts);
            });
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        State::Done(text) => panes::sec(ui, k, "Done", "", |ui| {
            panes::say(ui, k, 15.0, panes::TX, text);
            panes::fade(ui, k, "A new Banada Admin is offered at the top of the window when it is ready.");
            panes::bt(ui, k, |ui| {
                if panes::btn_big(ui, k, Btn::Quiet, "OK").clicked() {
                    acts.push(Act::Old(Press::Dismiss));
                }
            });
            log_link(ui, k, status, "Show the details", acts);
        }),
        State::Problems { text, list } => {
            panes::warn(ui, k, panes::AM, text, |_| ());
            panes::gap(ui, k, 10.0);
            for (_, problem) in list {
                panes::Row::new(problem).plain().dot(panes::AM).show(ui, k);
            }
            panes::bt(ui, k, |ui| {
                if let Some(words) = run::retry_words(list) {
                    if panes::cta(ui, k, Cta::Small, words, able).clicked() {
                        acts.push(Act::Old(Press::Carry(Mode::Finish)));
                    }
                }
                if panes::btn_big(ui, k, Btn::Quiet, "OK").clicked() {
                    acts.push(Act::Old(Press::Dismiss));
                }
            });
            log_link(ui, k, status, "Show the whole log", acts);
        }
        State::Stopped { code, text, left } => {
            let text = if code == "changed" { "Something changed since you looked, so nothing was released." } else { text };
            panes::warn(ui, k, panes::ER, text, |_| ());
            if *left == Left::Pushed {
                panes::gap(ui, k, 10.0);
                panes::say(ui, k, 15.0, panes::TX, "It is on GitHub but friends don\u{2019}t have it yet. Check again to finish it.");
            }
            panes::bt(ui, k, |ui| {
                // A new check would take this run's place, and its way back with it.
                let dismiss = match left {
                    Left::Files | Left::Published => {
                        let (words, mode) = if *left == Left::Files {
                            ("Put the files back", Mode::Undo)
                        } else {
                            ("Finish the last steps", Mode::Finish)
                        };
                        if panes::cta(ui, k, Cta::Small, words, able).clicked() {
                            acts.push(Act::Old(Press::Carry(mode)));
                        }
                        "Leave it"
                    }
                    _ => {
                        if panes::btn_big(ui, k, Btn::Line(panes::CY), "Check again").clicked() {
                            acts.push(Act::Old(Press::Check));
                        }
                        "OK"
                    }
                };
                if panes::btn_big(ui, k, Btn::Quiet, dismiss).clicked() {
                    acts.push(Act::Old(Press::Dismiss));
                }
            });
            panes::gap(ui, k, 18.0);
            if status.taken.is_empty() {
                log_link(ui, k, status, "Show the whole log", acts);
            } else {
                let end = status.taken.last().map_or(now, |s| s.1);
                panes::sec(ui, k, "How far it got", "", |ui| {
                    steps(ui, k, status, end, true);
                    log_link(ui, k, status, "Show the whole log", acts);
                });
            }
        }
        State::Elsewhere => panes::sec(ui, k, "Releasing", "", |ui| {
            panes::fade(ui, k, "A release is already running from the desktop shortcut.");
        }),
    }
}

/// What friends will read: editable while it is still to be built.
fn words(app: &mut App, ui: &mut egui::Ui, k: K, status: &Status) {
    let release = &mut app.release;
    panes::sec(ui, k, "What friends will read", "In Banada and Discord", |ui| match &status.state {
        State::Ready(plan) if !plan.private_version.is_empty() => {
            panes::say(ui, k, 15.0, panes::TX, &plan.private_notes);
            panes::fade(ui, k, "Nothing is built again: these are the files you have been using, with their notes.");
        }
        State::Ready(plan) => {
            if panes::area(ui, k, "You can change it", &mut release.notes, "", 10).changed() {
                release.edited = true;
            }
            if release.edited && release.notes != plan.notes {
                panes::bt(ui, k, |ui| {
                    if panes::btn(ui, k, Btn::Quiet, "Use the suggested words").clicked() {
                        release.notes = plan.notes.clone();
                        release.edited = false;
                    }
                });
            }
        }
        // What is going out, or just did: a check can't be asked for now.
        State::Running { .. } | State::Done(_) | State::Problems { .. } | State::Stopped { .. } if !release.notes.trim().is_empty() => {
            panes::say(ui, k, 15.0, panes::TX, &release.notes);
        }
        _ => panes::fade(ui, k, "Check what\u{2019}s new to see the suggested words."),
    });
}

fn older(app: &App, ui: &mut egui::Ui, k: K, known: &Known<'_>) {
    let now = usage::now_secs();
    panes::sec(ui, k, "Friends on an older one", "", |ui| {
        let behind: Vec<_> = app
            .today
            .people
            .iter()
            .filter(|p| !p.own)
            .filter(|p| p.version.as_deref().zip(known.public).is_some_and(|(v, l)| health::is_behind(v, l)))
            .collect();
        if known.public.is_none() {
            panes::fade(ui, k, "No release yet.");
            return;
        }
        if behind.is_empty() {
            panes::fade(ui, k, "Nobody is on an older one.");
            return;
        }
        for person in behind {
            let seen = format!("seen {}", usage::format_ago(person.seen, now));
            let version = person.version.as_deref().unwrap_or_default();
            let row = panes::Row::new(&person.name).sub(&seen).value(version, panes::AM);
            let row = match person.buddy {
                Some(d) => row.buddy(d),
                None => row.sticker(Sticker::SnowLantern),
            };
            row.show(ui, k);
        }
        panes::fade(ui, k, "Banada updates itself the next time they open it.");
    });
}

/// The state the Give pop-up needs: a plan with a private build in it.
pub(super) fn ready_to_give(status: &Status) -> Option<&Plan> {
    match &status.state {
        State::Ready(plan) if !plan.private_version.is_empty() => Some(plan),
        _ => None,
    }
}
