//! The quiet look over this PC: "Check my PC" once a day by itself, a few
//! minutes after Banada starts, never during a game or while something fills
//! the screen. It only reads. What matters becomes one line under Home's
//! greeting; the rest stays on the page, which Settings opens.

use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use banada_core::pc::{Checkup, Finding, Fix, Level};
use eframe::egui;
use serde::{Deserialize, Serialize};

/// How long after Banada starts before the first look.
const FIRST: Duration = Duration::from_secs(3 * 60);
/// A game or a film was on: ask again after this long.
const BUSY: Duration = Duration::from_secs(10 * 60);
/// Today's is done: how often to see whether it is tomorrow.
const DONE: Duration = Duration::from_secs(60 * 60);

/// Something worth a word on Home.
#[derive(Clone, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    /// `Finding::what`.
    pub what: String,
    pub words: String,
    /// The Disk space page is where it is sorted out.
    pub space: bool,
}

/// What the last look found, kept in the settings.
#[derive(Clone, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// The day of the last look, "YYYY-MM-DD".
    pub day: String,
    /// The worst first.
    notes: Vec<Note>,
    /// Said "Okay" to: not said again until it changes.
    seen: Vec<Note>,
}

/// Only what can't wait: something broken, or a disk filling up. Waiting
/// updates, an old driver and the like stay on the page.
fn note(f: &Finding) -> Option<Note> {
    let space = f.fix == Some(Fix::FreeSpace);
    let problem = f.level == Level::Problem;
    if !(problem || (space && f.level == Level::Warning)) {
        return None;
    }
    let words = match f.what.as_str() {
        what if space => format!(
            "{what} is {} full",
            if problem { "almost" } else { "getting" }
        ),
        what if what.starts_with("Disk ") => format!("{what} may be failing"),
        "Antivirus" => "No antivirus is on".into(),
        "Blue screens" => "Windows has had a blue screen lately".into(),
        "Graphics" => "Your graphics card has no driver".into(),
        what => format!("{what} needs a look"),
    };
    Some(Note {
        what: f.what.clone(),
        words,
        space,
    })
}

impl Saved {
    /// Take in a look made on `day`, by itself or from the page.
    pub fn record(&mut self, found: &[Finding], day: &str) {
        self.day = day.to_owned();
        self.notes = found.iter().filter_map(note).collect();
        // An "Okay" holds until the thing is read as fine or says something
        // else. A part Windows didn't answer about this time changes nothing.
        let fine = |what: &str| {
            // Blue screens have no line of their own once they are gone.
            let what = if what == "Blue screens" {
                "Crashes"
            } else {
                what
            };
            found.iter().any(|f| f.what == what && note(f).is_none())
        };
        let notes = &self.notes;
        self.seen.retain(|s| {
            !fine(&s.what) && !notes.iter().any(|n| n.what == s.what && n.words != s.words)
        });
    }

    fn unseen(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().filter(|n| !self.seen.contains(n))
    }

    /// Home's line, and whether the Disk space page is the one it opens.
    pub fn line(&self) -> Option<(String, bool)> {
        let mut unseen = self.unseen();
        let first = unseen.next()?;
        let words = match unseen.count() {
            0 => first.words.clone(),
            1 => format!("{}, and one more thing needs a look", first.words),
            more => format!("{}, and {more} more things need a look", first.words),
        };
        Some((words, first.space))
    }

    /// "Okay": everything said so far has been heard.
    pub fn okay(&mut self) {
        let new: Vec<Note> = self.unseen().cloned().collect();
        self.seen.extend(new);
    }
}

type Found = Option<(Vec<Finding>, Checkup)>;

/// The look itself, off the UI thread.
#[derive(Default)]
pub struct Watch {
    next: Option<Instant>,
    looking: Option<Receiver<Found>>,
}

impl Watch {
    /// Cheap to call every frame. `done`: today's look has been made. Returns
    /// a finished look.
    pub fn poll(&mut self, ctx: &egui::Context, done: bool) -> Found {
        // A test run or a pretend friend doesn't read this PC by itself.
        if cfg!(any(test, feature = "ui-testing")) || super::pretend::on() {
            return None;
        }
        if let Some(rx) = &self.looking {
            match rx.try_recv() {
                Ok(found) => {
                    self.looking = None;
                    self.next = Some(Instant::now() + if found.is_some() { DONE } else { BUSY });
                    return found;
                }
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => {
                    self.looking = None;
                    self.next = Some(Instant::now() + BUSY);
                }
            }
        }
        let now = Instant::now();
        let next = *self.next.get_or_insert(now + FIRST);
        if now < next {
            ctx.request_repaint_after(next - now);
        } else if done {
            self.next = Some(now + DONE);
            ctx.request_repaint_after(DONE);
        } else {
            self.looking = Some(look(ctx.clone()));
        }
        None
    }
}

fn look(ctx: egui::Context) -> Receiver<Found> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let found = (!super::desk_buddy::game_or_fullscreen()).then(|| {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let info = super::pc::gather();
            let found = info.check(now, super::pc::needs_java());
            let checkup = info.checkup(&found);
            (found, checkup)
        });
        let _ = tx.send(found);
        ctx.request_repaint();
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(level: Level, what: &str, fix: Option<Fix>) -> Finding {
        Finding {
            level,
            what: what.into(),
            have: String::new(),
            advice: String::new(),
            fix,
        }
    }

    fn full(level: Level) -> Finding {
        finding(level, "Disk C:", Some(Fix::FreeSpace))
    }

    #[test]
    fn only_what_matters_is_said() {
        let mut saved = Saved::default();
        saved.record(
            &[
                finding(Level::Warning, "Windows Update", Some(Fix::WindowsUpdate)),
                finding(Level::Fine, "Java", None),
            ],
            "2027-01-01",
        );
        assert_eq!((saved.day.as_str(), saved.line()), ("2027-01-01", None));
        saved.record(
            &[
                finding(Level::Problem, "Antivirus", Some(Fix::Security)),
                full(Level::Warning),
            ],
            "2027-01-02",
        );
        assert_eq!(
            saved.line(),
            Some((
                "No antivirus is on, and one more thing needs a look".into(),
                false
            ))
        );
        saved.record(&[full(Level::Warning)], "2027-01-03");
        assert_eq!(saved.line(), Some(("Disk C: is getting full".into(), true)));
    }

    #[test]
    fn okay_holds_until_it_changes() {
        let mut saved = Saved::default();
        saved.record(&[full(Level::Warning)], "2027-01-01");
        saved.okay();
        saved.record(&[full(Level::Warning)], "2027-01-02");
        assert_eq!(saved.line(), None);
        // Not read this time: still heard.
        saved.record(&[], "2027-01-03");
        saved.record(&[full(Level::Warning)], "2027-01-04");
        assert_eq!(saved.line(), None);
        saved.record(&[full(Level::Problem)], "2027-01-05");
        assert_eq!(saved.line(), Some(("Disk C: is almost full".into(), true)));
        saved.okay();
        // Sorted out, then back.
        saved.record(&[finding(Level::Fine, "Disk C:", None)], "2027-01-06");
        saved.record(&[full(Level::Problem)], "2027-01-07");
        assert!(saved.line().is_some());
    }
}
