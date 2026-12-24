//! What the Minecraft page shows of a linked pack, worked out from the look at
//! Prism and from a running update: the three stops, the words on the button,
//! how far an update has got. No drawing here.

use std::sync::Arc;

use banada_admin::prism_sync::{Change, Look, ModChange};
use banada_ui::plural;

use super::{PrismUi, Run, Seen, Step, Typed};
use crate::app::App;

pub(crate) fn is_looking(prism: &PrismUi, pack: &str) -> bool {
    prism.looking.as_ref().is_some_and(|l| l.pack == pack) || prism.waiting.iter().any(|(w, _)| w == pack)
}

fn running<'a>(prism: &'a PrismUi, pack: &str) -> Option<&'a Run> {
    prism.run.as_ref().filter(|r| r.pack == pack)
}

/// What is shown of the pack: a running update's own look, else the last one.
pub(crate) fn shown_look(prism: &PrismUi, pack: &str) -> Option<Arc<Look>> {
    match (running(prism, pack), prism.seen.get(pack)) {
        (Some(r), _) => Some(r.look.clone()),
        (None, Some(Seen::Linked(l))) => Some(l.clone()),
        _ => None,
    }
}

/// The button that sends the changes, by who gets them.
pub(crate) fn send_words(look: &Look) -> &'static str {
    match (look.for_friends(), look.for_server()) {
        (true, true) => "Update everyone",
        (false, true) => "Update the server",
        _ => "Update friends",
    }
}

pub(crate) fn updating_words(look: &Look) -> &'static str {
    match (look.for_friends(), look.for_server()) {
        (true, true) => "Updating everyone",
        (false, true) => "Updating the server",
        _ => "Updating friends",
    }
}

/// The coral button: its words, and whether it can be pressed. None when
/// there is nothing to send.
pub(crate) fn send_button(app: &App, pack: &str, busy: bool) -> Option<(&'static str, bool)> {
    let prism = &app.prism;
    let ready = !busy && !is_looking(prism, pack);
    match (running(prism, pack), shown_look(prism, pack).as_deref()) {
        (Some(_), _) => Some(("Updating\u{2026}", false)),
        (None, Some(l)) if !l.in_step() => Some((send_words(l), ready && (!l.for_friends() || prism.typed.chosen(l).is_ok()))),
        _ => None,
    }
}

/// What was typed for one pack's update is never sent with another's.
pub(crate) fn typed_for(prism: &mut PrismUi, pack: &str) {
    if prism.typed_for.as_deref() != Some(pack) {
        prism.typed = Typed::default();
        prism.notes.clear();
        prism.filter.clear();
        prism.typed_for = Some(pack.to_owned());
    }
}

/// Where an update has got to.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Stage {
    Copy,
    Stop,
    BackUp,
    Swap,
    Start,
    Send,
}

pub(crate) struct Running {
    pub stage: Stage,
    /// The server didn't start: its old mods are going back.
    pub undoing: bool,
    /// The server was on before.
    pub was_running: bool,
    /// Since the server was asked to start.
    pub seconds: u64,
    /// Since the update was started.
    pub elapsed: u64,
    pub version: String,
    pub author: String,
    pub notes: String,
    pub progress: String,
}

pub(crate) fn running_now(app: &App, pack: &str) -> Option<Running> {
    let run = running(&app.prism, pack)?;
    let alive = app.mcserver.panel.alive();
    let (stage, undoing, seconds) = match &run.step {
        Step::Staging(_) => (Stage::Copy, false, 0),
        Step::Stopping(_) => (Stage::Stop, false, 0),
        Step::BackingUp(_) => (Stage::BackUp, false, 0),
        Step::Swapping(_) => (Stage::Swap, false, 0),
        Step::Starting { since, .. } => (Stage::Start, false, since.elapsed().as_secs()),
        Step::GivingUp { .. } | Step::Undoing { .. } => (Stage::Start, true, 0),
        Step::Publishing(_) => (Stage::Send, false, 0),
    };
    Some(Running {
        stage,
        undoing,
        was_running: run.was_running || (matches!(run.step, Step::Staging(_)) && alive),
        seconds,
        elapsed: run.since.elapsed().as_secs(),
        version: run.chosen.as_ref().map(|c| c.version.clone()).unwrap_or_default(),
        author: run.chosen.as_ref().map(|c| c.author.clone()).unwrap_or_default(),
        notes: run.notes.clone().unwrap_or_default(),
        progress: app.progress.clone().unwrap_or_default(),
    })
}

/// How a stop stands, for its colour.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stands {
    /// Prism, where things are tried.
    Source,
    Same,
    Behind,
    /// Being changed right now.
    Changing,
    /// Not part of this.
    Out,
}

/// One of Prism, the server and friends.
pub(crate) struct Where {
    pub label: &'static str,
    pub head: String,
    pub line: String,
    pub stands: Stands,
}

fn who_is_online(alive: bool, online: usize) -> String {
    match (alive, online) {
        (false, _) => "the server is off".into(),
        (true, 0) => "nobody online".into(),
        (true, n) => format!("{n} online"),
    }
}

/// The three stops, and whether the arrows between them are lit.
pub(crate) fn stops(look: &Look, has_server: bool, alive: bool, online: usize, run: Option<&Running>) -> ([Where; 3], [bool; 2]) {
    use Stands::*;
    let changed = match (look.mods.len(), look.other_files()) {
        (0, 0) => "nothing new".into(),
        (0, f) => format!("{} new or changed", plural(f, "file")),
        (n, _) => format!("{n} new or changed"),
    };
    let prism = Where {
        label: "Prism",
        head: "Where you test".into(),
        line: format!("{}, {changed}", plural(look.choices.len(), "mod")),
        stands: Source,
    };

    let to_change = look.mods.iter().filter(|m| m.server).count();
    let place = |label, head: &str, stands, line: String| Where { label, head: head.into(), stands, line };
    let who = who_is_online(alive, online);
    let mut server = if !has_server {
        place("Server", "Not in this pack", Out, "Updates here go to friends only".into())
    } else if look.server_blocked.is_some() {
        place("Server", "Can't be updated", Behind, "Its version doesn't match".into())
    } else if look.for_server() {
        place("Server", "Behind", Behind, format!("{} to change, {who}", plural(to_change, "mod")))
    } else if !look.drift.is_empty() {
        place("Server", "Changed there", Behind, format!("{} changed on the server itself", plural(look.drift.len(), "mod")))
    } else {
        let line = if alive { format!("Running, {who}") } else { "The server is off".into() };
        place("Server", "The same", Same, line)
    };

    let mut what = Vec::new();
    let mods = look.mods.iter().filter(|m| m.friends).count();
    if mods > 0 {
        what.push(plural(mods, "mod"));
    }
    if look.other_files() > 0 {
        what.push(plural(look.other_files(), "file"));
    }
    let version = look.details.published.clone();
    let have = version.as_ref().map(|v| format!("They have {v}"));
    let mut friends = match &have {
        None => place("Friends", "Nothing yet", Behind, "The pack was never published".into()),
        Some(have) if !what.is_empty() => place("Friends", "Behind", Behind, format!("{have}. {} to change", what.join(" and "))),
        Some(have) if look.for_friends() => place("Friends", "Behind", Behind, format!("{have}. A new version or author to send")),
        Some(have) if !look.behind.is_empty() => place("Friends", "Behind", Behind, format!("{have}, not what the server has")),
        Some(have) => place("Friends", "The same", Same, have.clone()),
    };

    let mut lit = [!look.for_server() && has_server, !look.for_friends() && version.is_some()];
    if let Some(run) = run {
        let for_server = look.for_server();
        lit = [for_server || has_server, run.stage == Stage::Send || !look.for_friends()];
        if for_server {
            let (head, line) = match run.stage {
                _ if run.undoing => ("Not starting", "Putting its old mods back".to_owned()),
                Stage::Copy => ("Getting ready", "Copying from Prism".to_owned()),
                Stage::Stop => ("Stopping", "Players are warned first".to_owned()),
                Stage::BackUp => ("Backing up", "The world is copied aside".to_owned()),
                Stage::Swap => ("Changing mods", "Putting in its new mods".to_owned()),
                Stage::Start => ("Starting", format!("With its new mods, {} s", run.seconds)),
                Stage::Send => ("The same", "It started with its new mods".to_owned()),
            };
            server = place("Server", head, if run.stage == Stage::Send { Same } else { Changing }, line);
        }
        if look.for_friends() {
            let sending = run.stage == Stage::Send;
            let line = if sending || !for_server {
                format!("Sending {}", run.version)
            } else {
                format!("They get {} once the server is up", run.version)
            };
            friends = place("Friends", if sending { "Updating now" } else { "Waiting" }, Changing, line);
        }
    }
    ([prism, server, friends], lit)
}

/// "1.2.1 → 1.2.3", or what there is of it.
pub(crate) fn versions(m: &ModChange) -> String {
    match (&m.old, &m.new) {
        (Some(a), Some(b)) if a == b && m.change == Change::Updated => format!("{a} (built again)"),
        (Some(a), Some(b)) if a != b => format!("{a} \u{2192} {b}"),
        (a, b) => b.as_ref().or(a.as_ref()).cloned().unwrap_or_default(),
    }
}

/// What "What will happen" says, a line a step.
pub(crate) fn will_happen(look: &Look, alive: bool, online: &[String]) -> Vec<String> {
    let mut lines = Vec::new();
    if look.for_server() {
        lines.push(match (alive, online) {
            (false, _) => "The server is off. It starts once to check the new mods, then stops again.".to_owned(),
            (true, []) => "The server restarts with its new mods. Nobody is online.".to_owned(),
            (true, names) => format!("{} warned, then the server restarts.", who_are_warned(names)),
        });
        let leaving: Vec<&str> = look.leaves_server().map(|m| m.name.as_str()).collect();
        if !leaving.is_empty() {
            lines.push(format!(
                "The world is backed up first. Without {}, any of its blocks and items disappear from the world for good.",
                leaving.join(", ")
            ));
        }
        if look.for_friends() {
            lines.push("Friends get the update once the server is up.".to_owned());
        }
    } else {
        lines.push("Friends get the update. The server isn't touched.".to_owned());
    }
    lines
}

/// "Jo is", "Jo and Kim are", "Jo, Kim and Sam are".
fn who_are_warned(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => format!("{one} is"),
        [most @ .., last] => format!("{} and {last} are", most.join(", ")),
    }
}

/// If the new mods don't start.
pub(crate) fn safety_line(look: &Look) -> Option<&'static str> {
    look.for_server().then_some(if look.for_friends() {
        "If the server won't start, its old mods go back and friends get nothing."
    } else {
        "If it won't start, its old mods go back."
    })
}

/// The steps of a running update and where it is among them.
pub(crate) fn steps(look: &Look, run: &Running) -> (Vec<String>, usize) {
    let mut steps: Vec<(Stage, String, String, String)> = Vec::new();
    let mut add = |stage, now: &str, done: &str, later: &str| steps.push((stage, now.into(), done.into(), later.into()));
    add(Stage::Copy, "Copying from Prism", "Copied from Prism", "Copy from Prism");
    if look.for_server() {
        if run.was_running {
            add(Stage::Stop, "Warning players, stopping the server", "Players warned, server stopped", "Warn players, stop the server");
        } else {
            add(Stage::Stop, "Checking the server is off", "The server was off", "Check the server is off");
        }
        if look.leaves_server().next().is_some() {
            add(Stage::BackUp, "Backing up the world", "Backed up the world", "Back up the world");
        }
        add(Stage::Swap, "Putting the new mods in", "New mods put in", "Put the new mods in");
        add(Stage::Start, "Starting the server", "Server started", "Start the server");
    }
    if look.for_friends() {
        let v = &run.version;
        add(Stage::Send, &format!("Sending {v} to friends"), "Sent to friends", &format!("Send {v} to friends"));
    }
    let at = steps.iter().position(|s| s.0 >= run.stage).unwrap_or(steps.len());
    let mut words: Vec<String> = steps
        .into_iter()
        .enumerate()
        .map(|(i, (_, now, done, later))| match i.cmp(&at) {
            std::cmp::Ordering::Less => done,
            std::cmp::Ordering::Equal if run.undoing => "The server didn't start".into(),
            std::cmp::Ordering::Equal => now,
            std::cmp::Ordering::Greater => later,
        })
        .collect();
    if run.undoing {
        words.push("Putting the old mods back".into());
    }
    (words, at)
}
