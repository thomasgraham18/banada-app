//! A restart asked for from Discord by the owner's helper
//! (`mccp_core::mchelper`). Off until the owner turns it on. Players get a
//! minute's warning, the server is only ever stopped properly (never killed),
//! and nothing from the ask is run as a command.

use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use banada_ui::{self as kit};
use eframe::egui::{self, RichText};
use mccp_core::{
    mchelper::{self, Progress, Why},
    mcplayers,
    mcprocess::State,
    mcserver,
};

use super::{Do, McServerUi};
use crate::Settings;

const LOOK_EVERY: Duration = Duration::from_secs(2);
/// Between the warning and the restart.
const WARNING: Duration = Duration::from_secs(60);
/// One restart this often at most, and `PER_DAY` in any 24 hours.
const APART: Duration = Duration::from_secs(15 * 60);
const PER_DAY: usize = 4;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// A server not up again by then isn't waited for any longer.
const GIVE_UP: Duration = Duration::from_secs(30 * 60);
/// Ids remembered, so none is handled twice.
const REMEMBERED: usize = 32;

#[derive(Default)]
pub(super) struct HelperUi {
    next_look: Option<Instant>,
    seen: Vec<String>,
    /// When the restarts of the last day were taken on.
    used: Vec<Instant>,
    job: Option<Job>,
}

/// The restart under way.
struct Job {
    id: String,
    folder: PathBuf,
    /// The warning, or the restart itself.
    since: Instant,
    phase: Phase,
    /// The process that was there when the job began: another one means it
    /// has restarted.
    old: Option<SystemTime>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Players were told; the minute is running.
    Warned,
    /// Restarting or starting; waiting for it to be up.
    Coming,
}

/// What the panel is doing at the moment an ask is looked at.
#[derive(Clone, Default)]
struct Look {
    state: Option<State>,
    /// An update, a backup or restore, mods or a new server, or the app has
    /// a question about starting.
    busy: bool,
    /// A start or restart is already on its way.
    pending: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Refuse(Why),
    /// Warn the players, then restart.
    Warn,
    /// It crashed: just start it.
    Start,
}

/// What to do about a new ask. `used`: how long ago each earlier restart was.
fn decide(on: bool, look: &Look, used: &[Duration]) -> Decision {
    if !on {
        return Decision::Refuse(Why::Off);
    }
    if look.busy || look.pending || matches!(look.state, Some(State::Starting | State::Stopping)) {
        return Decision::Refuse(Why::Busy);
    }
    let what = match &look.state {
        Some(State::Running) => Decision::Warn,
        Some(State::Stopped { crashed: true, .. }) => Decision::Start,
        _ => return Decision::Refuse(Why::Stopped),
    };
    if used.iter().any(|ago| *ago < APART) || used.iter().filter(|ago| **ago < DAY).count() >= PER_DAY {
        return Decision::Refuse(Why::TooOften);
    }
    what
}

#[derive(Debug, PartialEq, Eq)]
enum Next {
    Wait,
    Restart,
    Start,
    Up,
    Refuse(Why),
}

/// What to do next about a restart under way. `fresh`: the process is not the
/// one the job began with. `elapsed`: since the warning, or the restart.
fn next(phase: Phase, look: &Look, fresh: bool, backing_up: bool, elapsed: Duration) -> Next {
    if fresh && look.state == Some(State::Running) {
        return Next::Up;
    }
    let dead = !look.state.as_ref().is_some_and(State::is_alive);
    match phase {
        Phase::Warned => {
            let due = elapsed >= WARNING;
            // Stopped other than by a crash, and not about to start again.
            if matches!(look.state, None | Some(State::Stopped { crashed: false, .. })) && !look.pending && !look.busy {
                return Next::Refuse(Why::Stopped);
            }
            if !due || (fresh && !dead) {
                return Next::Wait;
            }
            if look.busy {
                return Next::Refuse(Why::Busy);
            }
            // Never stop the server under a zip: restart when it's done.
            if backing_up || look.pending {
                return Next::Wait;
            }
            match &look.state {
                Some(State::Running) => Next::Restart,
                Some(State::Stopped { crashed: true, .. }) => Next::Start,
                _ => Next::Refuse(Why::Busy),
            }
        }
        Phase::Coming => {
            if dead && !look.pending && !backing_up {
                Next::Refuse(Why::Stopped)
            } else {
                Next::Wait
            }
        }
    }
}

fn look(page: &McServerUi) -> Look {
    let state = page.state();
    let dead = !state.as_ref().is_some_and(State::is_alive);
    Look {
        state,
        busy: page.hold.is_some() || page.mr.working() || page.create.is_some() || page.start_warning.is_some(),
        pending: page.restart_after_stop
            || page.start_after_backup
            || page.live.restart_after_backup
            || page.live.asked_left().is_some()
            // An end not dealt with yet may still start it again.
            || (dead && page.process.is_some() && !page.end_handled),
    }
}

fn answer(folder: &std::path::Path, id: &str, state: Progress, why: Option<Why>) {
    if let Err(e) = mchelper::write_answer(folder, id, state, why) {
        crate::log::error(format!("couldn't answer the restart asked from Discord: {e}"));
    }
}

/// Each frame.
pub(super) fn tick(page: &mut McServerUi, s: &mut Settings) {
    if s.server.is_none() && page.helper.job.is_none() {
        return;
    }
    // Keep looking with the window idle or minimized.
    page.egui.request_repaint_after(LOOK_EVERY);
    advance(page, s);
    let now = Instant::now();
    if page.helper.next_look.is_some_and(|t| now < t) {
        return;
    }
    page.helper.next_look = Some(now + LOOK_EVERY);
    let Some(folder) = s.server.clone() else { return };
    if !folder.join(mchelper::ASK).exists() {
        return;
    }
    // Another app is running this server: the ask is for it.
    if !page.alive() && mcserver::running_elsewhere(&folder) {
        return;
    }
    let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let Some(ask) = mchelper::take_ask(&folder, unix) else { return };
    take(page, s, folder, ask.id);
}

/// A new ask, already out of the folder.
fn take(page: &mut McServerUi, s: &mut Settings, folder: PathBuf, id: String) {
    let helper = &mut page.helper;
    if helper.seen.contains(&id) {
        return;
    }
    helper.seen.push(id.clone());
    if helper.seen.len() > REMEMBERED {
        helper.seen.remove(0);
    }
    helper.used.retain(|t| t.elapsed() < DAY);
    let used: Vec<Duration> = helper.used.iter().map(Instant::elapsed).collect();
    let mut now = look(page);
    // One under way already, or a backup.
    now.busy |= page.helper.job.is_some() || page.backups.busy();
    let decision = decide(s.helper_restart, &now, &used);
    if let Decision::Refuse(why) = decision {
        crate::log::info(format!("a restart was asked from Discord and refused: {why:?}"));
        answer(&folder, &id, Progress::Refused, Some(why));
        return;
    }
    crate::log::info("a restart of the Minecraft server was asked from Discord");
    answer(&folder, &id, Progress::Restarting, None);
    page.helper.used.push(Instant::now());
    let phase = if decision == Decision::Warn { Phase::Warned } else { Phase::Coming };
    page.helper.job = Some(Job { id, folder, since: Instant::now(), phase, old: page.started_at });
    if decision == Decision::Warn {
        if let Some(p) = &page.process {
            let _ = p.send(&mcplayers::say("The server restarts in 1 minute."));
        }
    } else {
        start(page, s);
    }
}

fn start(page: &mut McServerUi, s: &mut Settings) {
    super::start(page, s);
    if let Some(p) = &page.process {
        p.note("Started again, as asked from Discord.");
    }
}

/// Move the restart under way along.
fn advance(page: &mut McServerUi, s: &mut Settings) {
    let Some(job) = &page.helper.job else { return };
    // Another folder was picked (only possible once it has stopped).
    if s.server.as_ref() != Some(&job.folder) {
        finish(page, Progress::Refused, Some(Why::Stopped));
        return;
    }
    // The owner turned it off during the warning.
    if !s.helper_restart && job.phase == Phase::Warned {
        finish(page, Progress::Refused, Some(Why::Off));
        return;
    }
    let elapsed = job.since.elapsed();
    let fresh = page.started_at != job.old;
    let step = next(job.phase, &look(page), fresh, page.backups.busy(), elapsed);
    match step {
        Next::Wait if elapsed > GIVE_UP => finish(page, Progress::Refused, Some(Why::Stopped)),
        Next::Wait => {}
        Next::Up => finish(page, Progress::Up, None),
        Next::Refuse(why) => finish(page, Progress::Refused, Some(why)),
        Next::Restart | Next::Start => {
            if let Some(job) = &mut page.helper.job {
                (job.phase, job.since) = (Phase::Coming, Instant::now());
            }
            if step == Next::Start {
                start(page, s);
                return;
            }
            if let Some(p) = &page.process {
                p.note("Restart asked from Discord.");
                let _ = p.send(&mcplayers::say("Restarting now. Back in a minute!"));
            }
            super::perform(page, s, Do::Restart);
            // It couldn't be told to stop.
            if !page.restart_after_stop {
                finish(page, Progress::Refused, Some(Why::Busy));
            }
        }
    }
}

/// The restart is over, one way or the other.
fn finish(page: &mut McServerUi, state: Progress, why: Option<Why>) {
    let Some(job) = page.helper.job.take() else { return };
    // Refused before anything happened: it doesn't count.
    if job.phase == Phase::Warned && state == Progress::Refused {
        page.helper.used.pop();
    }
    answer(&job.folder, &job.id, state, why);
}

/// The owner pressed Stop (or Kill): that is the last word.
pub(super) fn stopped(page: &mut McServerUi) {
    finish(page, Progress::Refused, Some(Why::Stopped));
}

/// The app is closing, which stops the server.
pub(super) fn closing(page: &McServerUi) {
    if let Some(job) = &page.helper.job {
        answer(&job.folder, &job.id, Progress::Refused, Some(Why::Stopped));
    }
}

/// The On/Off row on Overview.
pub(super) fn setting(ui: &mut egui::Ui, page: &mut McServerUi, s: &mut Settings) {
    ui.horizontal_wrapped(|ui| {
        kit::mono_label(ui, "Restart from Discord", 11.0, kit::pal::muted(), 0.12);
        ui.add_space(12.0);
        let on = s.helper_restart;
        if let Some(side) = kit::segmented(ui, ["On", "Off"], if on { 0 } else { 1 }, [kit::pal::mint(), kit::pal::muted()], true) {
            s.helper_restart = side == 0;
            page.settings_changed = true;
        }
        ui.label(RichText::new("lets your Banada helper do it; players get a minute's warning").color(kit::pal::muted()));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef";
    const CRASHED: State = State::Stopped { crashed: true, code: Some(1) };
    const STOPPED: State = State::Stopped { crashed: false, code: Some(0) };
    const M: Duration = Duration::from_secs(60);

    fn at(state: State) -> Look {
        Look { state: Some(state), ..Look::default() }
    }

    #[test]
    fn each_ask_is_decided_by_the_rules() {
        use Decision::*;
        assert_eq!(decide(false, &at(State::Running), &[]), Refuse(Why::Off));
        assert_eq!(decide(true, &at(State::Running), &[]), Warn);
        assert_eq!(decide(true, &at(CRASHED), &[]), Start);
        assert_eq!(decide(true, &at(STOPPED), &[]), Refuse(Why::Stopped));
        assert_eq!(decide(true, &Look::default(), &[]), Refuse(Why::Stopped), "never started");
        for state in [State::Starting, State::Stopping] {
            assert_eq!(decide(true, &at(state), &[]), Refuse(Why::Busy));
        }
        assert_eq!(decide(true, &Look { busy: true, ..at(State::Running) }, &[]), Refuse(Why::Busy));
        assert_eq!(decide(true, &Look { pending: true, ..at(CRASHED) }, &[]), Refuse(Why::Busy));
    }

    #[test]
    fn one_restart_per_quarter_hour_and_four_a_day() {
        let used = |ago: &[Duration]| decide(true, &at(State::Running), ago);
        assert_eq!(used(&[14 * M]), Decision::Refuse(Why::TooOften));
        assert_eq!(used(&[15 * M]), Decision::Warn);
        assert_eq!(used(&[20 * M, 40 * M, 60 * M]), Decision::Warn);
        assert_eq!(used(&[20 * M, 40 * M, 60 * M, 80 * M]), Decision::Refuse(Why::TooOften));
        assert_eq!(used(&[20 * M, 40 * M, 60 * M, DAY]), Decision::Warn);
    }

    #[test]
    fn the_minute_passes_and_then_the_state_is_looked_at_again() {
        let warned = |look, fresh, backup, secs| next(Phase::Warned, &look, fresh, backup, Duration::from_secs(secs));
        let running = at(State::Running);
        assert_eq!(warned(running.clone(), false, false, 59), Next::Wait);
        assert_eq!(warned(running.clone(), false, false, 60), Next::Restart);
        assert_eq!(warned(running.clone(), false, true, 90), Next::Wait, "a backup first");
        assert_eq!(warned(Look { busy: true, ..running.clone() }, false, false, 60), Next::Refuse(Why::Busy));
        assert_eq!(warned(at(State::Stopping), false, false, 60), Next::Refuse(Why::Busy));
        assert_eq!(warned(at(STOPPED), false, false, 10), Next::Refuse(Why::Stopped), "stopped from the console");
        assert_eq!(warned(at(CRASHED), false, false, 10), Next::Wait);
        assert_eq!(warned(at(CRASHED), false, false, 60), Next::Start);
        assert_eq!(warned(Look { pending: true, ..at(STOPPED) }, false, false, 60), Next::Wait);
        // Restarted meanwhile by somebody else: that was it.
        assert_eq!(warned(at(State::Starting), true, false, 60), Next::Wait);
        assert_eq!(warned(running.clone(), true, false, 30), Next::Up);
    }

    #[test]
    fn up_is_said_when_the_new_process_runs() {
        let coming = |look, fresh| next(Phase::Coming, &look, fresh, false, M);
        assert_eq!(coming(at(State::Running), false), Next::Wait, "the old one, not stopped yet");
        assert_eq!(coming(at(State::Stopping), false), Next::Wait);
        assert_eq!(coming(Look { pending: true, ..at(STOPPED) }, false), Next::Wait);
        assert_eq!(coming(at(State::Starting), true), Next::Wait);
        assert_eq!(coming(at(State::Running), true), Next::Up);
        assert_eq!(coming(at(CRASHED), true), Next::Refuse(Why::Stopped));
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mccp-panel-helper-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn unix() -> u64 {
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
    }

    #[test]
    fn an_ask_in_the_folder_is_taken_and_answered_once() {
        let dir = folder("once");
        let mut page = McServerUi::default();
        let mut s = Settings { server: Some(dir.clone()), ..Settings::default() };
        mchelper::write_ask(&dir, ID, unix()).unwrap();
        tick(&mut page, &mut s);
        assert!(!dir.join(mchelper::ASK).exists());
        let got = mchelper::read_answer(&dir).unwrap();
        assert_eq!((got.id.as_str(), got.state, got.why), (ID, Progress::Refused, Some(Why::Off)));
        // The same id again: thrown away without a word.
        std::fs::remove_file(dir.join(mchelper::ANSWER)).unwrap();
        mchelper::write_ask(&dir, ID, unix()).unwrap();
        page.helper.next_look = None;
        tick(&mut page, &mut s);
        assert!(!dir.join(mchelper::ASK).exists() && !dir.join(mchelper::ANSWER).exists());
        // On, but never started.
        s.helper_restart = true;
        mchelper::write_ask(&dir, &"a".repeat(16), unix()).unwrap();
        page.helper.next_look = None;
        tick(&mut page, &mut s);
        assert_eq!(mchelper::read_answer(&dir).unwrap().why, Some(Why::Stopped));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn stop_cancels_the_restart_and_gives_the_turn_back() {
        let dir = folder("stop");
        let mut page = McServerUi::default();
        page.helper.used.push(Instant::now());
        page.helper.job = Some(Job { id: ID.into(), folder: dir.clone(), since: Instant::now(), phase: Phase::Warned, old: None });
        stopped(&mut page);
        assert!(page.helper.job.is_none() && page.helper.used.is_empty());
        let got = mchelper::read_answer(&dir).unwrap();
        assert_eq!((got.state, got.why), (Progress::Refused, Some(Why::Stopped)));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Run the panel until `done`, or give up.
    #[cfg(unix)]
    fn until(page: &mut McServerUi, s: &mut Settings, done: impl Fn(&McServerUi) -> bool) {
        let egui = egui::Context::default();
        let start = Instant::now();
        while !done(page) {
            assert!(start.elapsed() < Duration::from_secs(20), "stuck: {:?}", page.tail(10));
            page.tick(s, &egui);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The whole way with a stand-in for Java that says "Done" and obeys "stop".
    #[cfg(unix)]
    #[test]
    fn a_running_server_is_warned_restarted_and_reported_up() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("whole");
        std::fs::write(dir.join("server.jar"), "").unwrap();
        std::fs::write(dir.join("eula.txt"), "eula=true\n").unwrap();
        let java = dir.join("java");
        std::fs::write(
            &java,
            "#!/bin/sh\necho '[12:00:00] [Server thread/INFO]: Done (1.0s)! For help, type \"help\"'\n\
             while read line; do echo \"got $line\"; [ \"$line\" = stop ] && exit 0; done\n",
        )
        .unwrap();
        std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut s = Settings { server: Some(dir.clone()), java: Some(java), helper_restart: true, ..Settings::default() };
        let mut page = McServerUi::default();
        page.prepare(&s, &egui::Context::default());
        until(&mut page, &mut s, |p| p.info().is_some());
        page.start_server(&s).unwrap();
        until(&mut page, &mut s, |p| p.state() == Some(State::Running));
        let first = page.started_at;

        mchelper::write_ask(&dir, ID, unix()).unwrap();
        page.helper.next_look = None;
        until(&mut page, &mut s, |p| p.helper.job.is_some());
        assert_eq!(mchelper::read_answer(&dir).unwrap().state, Progress::Restarting);
        until(&mut page, &mut s, |p| p.tail(50).iter().any(|l| l.contains("got say The server restarts in 1 minute.")));
        assert_eq!(page.started_at, first, "not before the minute is over");
        // The minute passes.
        let job = page.helper.job.as_mut().unwrap();
        job.since = job.since.checked_sub(WARNING).unwrap();
        until(&mut page, &mut s, |p| p.helper.job.is_none());
        assert_eq!(mchelper::read_answer(&dir).unwrap().state, Progress::Up);
        assert!(page.started_at != first && page.state() == Some(State::Running));
        page.shut_down();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_setting_is_off_in_older_files() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(!s.helper_restart);
        let s = Settings { helper_restart: true, ..Settings::default() };
        assert!(serde_json::to_string(&s).unwrap().contains(r#""mc_helper_restart":true"#));
    }
}
