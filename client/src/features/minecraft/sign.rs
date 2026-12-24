//! The sign (`Feature::sign`), the part with no side effects: what one press
//! still has to do (`Chain::next`), what the sign says (`state`), and how far
//! it all is (`Meter`). The feature gathers the `Facts` and does the work
//! through the same functions its page uses.

use std::{collections::VecDeque, time::Duration};

use banada_core::Error;

use crate::features::SignState;

/// What is known about the pack list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ListFact<'a> {
    Loading,
    /// The site won't show it yet (403: not let in).
    Refused,
    /// It couldn't be loaded, for this reason.
    Broken(&'a str),
    Here,
}

/// What of the sign's pack is on this PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Have {
    /// Nothing, or an install that didn't finish or can't be read.
    No,
    Old,
    Current,
}

/// What is being done to the sign's pack right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    CheckingSettings,
    Installing,
    Updating,
    Repairing,
    Removing,
}

#[derive(Clone, Copy, Debug)]
pub struct Facts<'a> {
    pub list: ListFact<'a>,
    /// The list and what's on this PC are being read (again).
    pub reading: bool,
    pub prism: bool,
    pub have: Have,
    /// Why the pack can't be used.
    pub unusable: Option<&'a str>,
    pub name: &'a str,
    /// Prism is being got; true inside: its installer is running.
    pub getting: Option<bool>,
    pub busy: Option<Busy>,
    /// Another pack's files are being changed (nothing can start meanwhile).
    pub others: bool,
    /// The page has a question for the player about this pack.
    pub asking: bool,
}

/// What the chain wants done now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Wait,
    GetPrism,
    /// Install or update the pack.
    Install,
    Launch,
    /// Nothing left to do: forget the press.
    Done,
}

/// One press of the sign, until the game runs (or it stops).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chain {
    /// Start the game at the end.
    pub start: bool,
    got_prism: bool,
    installed: bool,
    /// Why it stopped; a new press makes a new chain.
    pub failed: Option<String>,
}

impl Chain {
    pub fn new(start: bool) -> Self {
        Chain {
            start,
            ..Chain::default()
        }
    }

    /// The next thing to do. Each of the steps is asked for once.
    pub fn next(&mut self, f: &Facts) -> Step {
        if self.failed.is_some() {
            return Step::Wait;
        }
        match f.list {
            ListFact::Loading | ListFact::Refused => return Step::Wait,
            ListFact::Broken(why) => {
                self.failed = Some(plain(At::List, why));
                return Step::Wait;
            }
            ListFact::Here => {}
        }
        if f.asking || f.busy.is_some() || f.getting.is_some() || f.reading {
            return Step::Wait;
        }
        if f.have != Have::Current {
            if let Some(why) = f.unusable {
                self.failed = Some(plain(At::List, why));
                return Step::Wait;
            }
        }
        if !f.prism {
            if self.got_prism {
                self.failed = Some(
                    "Prism Launcher wasn't found after installing it. Nothing is broken.".into(),
                );
                return Step::Wait;
            }
            self.got_prism = true;
            return Step::GetPrism;
        }
        if f.have != Have::Current {
            // Asked for already and nothing came of it (the question was
            // dropped, or the pack moved on again): leave it to the next press.
            if self.installed {
                return Step::Done;
            }
            self.installed = true;
            return Step::Install;
        }
        if !self.start {
            return Step::Done;
        }
        if f.others {
            return Step::Wait;
        }
        Step::Launch
    }
}

/// What the sign says. `pressed`: the chain under way, if any.
pub fn state(f: &Facts, pressed: Option<&Chain>, meter: Option<&Meter>) -> SignState {
    let failed = pressed.and_then(|c| c.failed.as_ref());
    match f.list {
        ListFact::Loading => return SignState::Loading,
        // The shell asks them to sign in and be let in; the press is kept.
        ListFact::Refused => return SignState::Install,
        ListFact::Broken(why) => {
            return SignState::Failed(failed.cloned().unwrap_or_else(|| plain(At::List, why)));
        }
        ListFact::Here => {}
    }
    if f.asking {
        return SignState::Asks;
    }
    let working =
        f.busy.is_some() || f.getting.is_some() || pressed.is_some_and(|c| c.failed.is_none());
    if working {
        let name = f.name;
        let words = match (f.getting, f.busy) {
            (_, Some(Busy::CheckingSettings)) => "Checking your settings".into(),
            (_, Some(Busy::Installing)) => format!("Downloading {name}"),
            (_, Some(Busy::Updating)) => format!("Updating {name}"),
            (_, Some(Busy::Repairing)) => format!("Repairing {name}"),
            (_, Some(Busy::Removing)) => format!("Removing {name}"),
            (Some(false), None) => "Downloading Prism Launcher".into(),
            (Some(true), None) => "Setting up Prism Launcher".into(),
            (None, None) if f.others && f.have == Have::Current => {
                "Waiting for another pack to finish".into()
            }
            (None, None) => "Getting ready".into(),
        };
        return SignState::Working {
            share: meter.and_then(Meter::share),
            left: meter.and_then(Meter::left),
            words,
        };
    }
    if let Some(why) = failed {
        return SignState::Failed(why.clone());
    }
    match f.have {
        Have::Old if f.prism => SignState::Update,
        Have::Current if f.prism => SignState::Ready,
        _ => SignState::Install,
    }
}

/// Where something went wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    List,
    Prism,
    Pack,
    Launch,
}

/// A failure in the few words the sign has room for. The page keeps the
/// whole message.
pub fn plain(at: At, message: &str) -> String {
    let network = Error::Network {
        url: String::new(),
        message: String::new(),
    }
    .user_message();
    if message == network {
        return match at {
            At::Prism => {
                "Couldn't download Prism Launcher. Check your internet. Nothing is broken.".into()
            }
            _ => "Couldn't reach the server. Check your internet. Nothing is broken.".into(),
        };
    }
    let has = |word: &str| message.contains(word);
    let why = if has("disk space") {
        "Couldn't save the files. Check there's free space."
    } else if has("damaged. Nothing was changed") {
        "A download arrived damaged."
    } else if has("Close Prism Launcher first") {
        "Close Prism first, then try again."
    } else if has("didn't close") {
        "Prism didn't close. Close it yourself first."
    } else if has("still using this pack") || has("used by another program") {
        "Close Minecraft and Prism first."
    } else if has("Windows wouldn't let") {
        "Windows wouldn't let Banada change the files."
    } else if has("administrator rights") {
        "Prism's installer wants administrator rights. Get it from prismlauncher.org."
    } else {
        match at {
            At::List => "Banada couldn't use the pack list.",
            At::Prism => "Prism Launcher didn't install.",
            At::Pack => "The pack didn't install. The Minecraft page says why.",
            At::Launch => "Couldn't start Prism Launcher. Check it opens on its own.",
        }
    };
    format!("{why} Nothing is broken.")
}

// ------------------------------------------------------------------ Meter ---

/// Prism's installer is about this big; its real size isn't known before the
/// download starts.
const PRISM_BYTES: u64 = 30_000_000;
/// Running that installer weighs as much as downloading this.
const SETUP_BYTES: u64 = 10_000_000;
/// A pack whose size isn't known.
const PACK_BYTES: u64 = 300_000_000;

/// The parts of the work, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    GetPrism,
    SetUpPrism,
    Pack,
}

/// Speed is measured over this long, and said only after `ENOUGH` of it.
const WINDOW: Duration = Duration::from_secs(20);
const ENOUGH: Duration = Duration::from_secs(4);
/// Nothing moving for this long: the time left can't be said.
const STALL: Duration = Duration::from_secs(10);
/// How fast the time left follows a new estimate, in seconds.
const FOLLOW: f64 = 6.0;

/// How far the whole chain is, never going back, and how long it still takes.
#[derive(Clone, Debug)]
pub struct Meter {
    weights: [f64; 3],
    share: Option<f64>,
    part: Part,
    seen: VecDeque<(Duration, f64)>,
    moved: Duration,
    left: Option<(Duration, f64)>,
}

impl Meter {
    /// `prism`: it has to be got too. `bytes`: what the pack downloads (0:
    /// not known).
    pub fn new(prism: bool, bytes: u64) -> Self {
        let bytes = if bytes == 0 { PACK_BYTES } else { bytes };
        let (get, set_up) = if prism {
            (PRISM_BYTES, SETUP_BYTES)
        } else {
            (0, 0)
        };
        Meter {
            weights: [get as f64, set_up as f64, bytes as f64],
            share: None,
            part: Part::GetPrism,
            seen: VecDeque::new(),
            moved: Duration::ZERO,
            left: None,
        }
    }

    pub fn share(&self) -> Option<f32> {
        self.share.map(|s| s as f32)
    }

    /// Prism's installer was the last part seen.
    pub fn setting_up(&self) -> bool {
        self.part == Part::SetUpPrism
    }

    pub fn left(&self) -> Option<Duration> {
        self.left.map(|(_, s)| Duration::from_secs_f64(s))
    }

    /// Where the work is: `part`, `fraction` of the way through it (`None`:
    /// can't be measured just now). `now` counts from any fixed moment.
    pub fn at(&mut self, now: Duration, part: Part, fraction: Option<f32>) {
        if part != self.part {
            self.part = part;
            self.seen.clear();
        }
        let n = part as usize;
        let before: f64 = self.weights[..n].iter().sum();
        let total: f64 = self.weights.iter().sum();
        let inside = f64::from(fraction.unwrap_or(0.0).clamp(0.0, 1.0));
        let here = (before + self.weights[n] * inside) / total;
        if fraction.is_none() && self.share.is_none() && before == 0.0 {
            return;
        }
        let was = self.share.unwrap_or(0.0);
        let share = was.max(here);
        self.share = Some(share);
        if fraction.is_none() {
            self.seen.clear();
            self.left = None;
            return;
        }
        if share > was || self.seen.is_empty() {
            self.moved = now;
        }
        self.seen.push_back((now, share));
        while self
            .seen
            .front()
            .is_some_and(|(t, _)| now.saturating_sub(*t) > WINDOW)
        {
            self.seen.pop_front();
        }
        if now.saturating_sub(self.moved) > STALL {
            self.left = None;
            return;
        }
        let Some(&(since, from)) = self.seen.front() else {
            return;
        };
        let span = now.saturating_sub(since);
        if span < ENOUGH || share - from < 0.005 {
            // Not enough to measure: what was said before counts down.
            if let Some((t, s)) = self.left {
                self.left = Some((now, (s - now.saturating_sub(t).as_secs_f64()).max(1.0)));
            }
            return;
        }
        let raw = (1.0 - share) * span.as_secs_f64() / (share - from);
        let said = match self.left {
            None => raw,
            Some((t, s)) => {
                let dt = now.saturating_sub(t).as_secs_f64();
                let expected = (s - dt).max(0.0);
                expected + (raw - expected) * (1.0 - (-dt / FOLLOW).exp())
            }
        };
        self.left = Some((now, said.clamp(1.0, 86_400.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts<'a>() -> Facts<'a> {
        Facts {
            list: ListFact::Here,
            reading: false,
            prism: false,
            have: Have::No,
            unusable: None,
            name: "Pack",
            getting: None,
            busy: None,
            others: false,
            asking: false,
        }
    }

    fn words(s: SignState) -> String {
        match s {
            SignState::Working { words, .. } => words,
            other => panic!("not working: {other:?}"),
        }
    }

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn every_state() {
        let say = |f: Facts| state(&f, None, None);
        assert_eq!(
            say(Facts {
                list: ListFact::Loading,
                ..facts()
            }),
            SignState::Loading
        );
        assert_eq!(
            say(Facts {
                list: ListFact::Refused,
                ..facts()
            }),
            SignState::Install
        );
        assert!(matches!(
            say(Facts {
                list: ListFact::Broken("x"),
                ..facts()
            }),
            SignState::Failed(_)
        ));
        assert_eq!(say(facts()), SignState::Install);
        assert_eq!(
            say(Facts {
                prism: true,
                ..facts()
            }),
            SignState::Install
        );
        assert_eq!(
            say(Facts {
                prism: true,
                have: Have::Old,
                ..facts()
            }),
            SignState::Update
        );
        assert_eq!(
            say(Facts {
                prism: true,
                have: Have::Current,
                ..facts()
            }),
            SignState::Ready
        );
        // Installed, but Prism is gone: the press gets it again.
        assert_eq!(
            say(Facts {
                have: Have::Current,
                ..facts()
            }),
            SignState::Install
        );
        assert_eq!(
            say(Facts {
                asking: true,
                busy: Some(Busy::Installing),
                ..facts()
            }),
            SignState::Asks
        );
        assert_eq!(
            words(say(Facts {
                busy: Some(Busy::Removing),
                ..facts()
            })),
            "Removing Pack"
        );
        assert_eq!(
            words(say(Facts {
                getting: Some(true),
                ..facts()
            })),
            "Setting up Prism Launcher"
        );
        let mut failed = Chain::new(true);
        failed.failed = Some("No.".into());
        assert_eq!(
            state(&facts(), Some(&failed), None),
            SignState::Failed("No.".into())
        );
        let waiting = Facts {
            prism: true,
            have: Have::Current,
            others: true,
            ..facts()
        };
        assert_eq!(
            words(state(&waiting, Some(&Chain::new(true)), None)),
            "Waiting for another pack to finish"
        );
        assert_eq!(say(waiting), SignState::Ready);
    }

    #[test]
    fn one_press_goes_from_nothing_to_playing() {
        let mut c = Chain::new(true);
        // Pressed while the list loads, then while not let in: kept.
        assert_eq!(
            c.next(&Facts {
                list: ListFact::Loading,
                ..facts()
            }),
            Step::Wait
        );
        assert_eq!(
            c.next(&Facts {
                list: ListFact::Refused,
                ..facts()
            }),
            Step::Wait
        );
        assert_eq!(c.next(&facts()), Step::GetPrism);
        assert_eq!(
            c.next(&Facts {
                getting: Some(false),
                ..facts()
            }),
            Step::Wait
        );
        // The task ended; Prism isn't seen until the list is read again.
        assert_eq!(
            c.next(&Facts {
                reading: true,
                ..facts()
            }),
            Step::Wait
        );
        let have_prism = Facts {
            prism: true,
            ..facts()
        };
        assert_eq!(c.next(&have_prism), Step::Install);
        assert_eq!(
            c.next(&Facts {
                busy: Some(Busy::Installing),
                ..have_prism
            }),
            Step::Wait
        );
        let done = Facts {
            have: Have::Current,
            ..have_prism
        };
        assert_eq!(
            c.next(&Facts {
                others: true,
                ..done
            }),
            Step::Wait
        );
        assert_eq!(c.next(&done), Step::Launch);
    }

    #[test]
    fn the_start_switch_can_be_turned_off_on_the_way() {
        let mut c = Chain::new(true);
        let have_prism = Facts {
            prism: true,
            have: Have::Old,
            ..facts()
        };
        assert_eq!(c.next(&have_prism), Step::Install);
        c.start = false;
        assert_eq!(
            c.next(&Facts {
                have: Have::Current,
                ..have_prism
            }),
            Step::Done
        );
    }

    #[test]
    fn a_step_is_asked_for_once() {
        let mut c = Chain::new(true);
        assert_eq!(c.next(&facts()), Step::GetPrism);
        assert_eq!(c.next(&facts()), Step::Wait);
        assert!(c.failed.as_ref().unwrap().contains("wasn't found"));
        let mut c = Chain::new(true);
        let have_prism = Facts {
            prism: true,
            ..facts()
        };
        assert_eq!(c.next(&have_prism), Step::Install);
        assert_eq!(c.next(&have_prism), Step::Done);
    }

    #[test]
    fn after_a_failure_a_new_press_goes_on_from_there() {
        let mut c = Chain::new(true);
        assert_eq!(c.next(&facts()), Step::GetPrism);
        let have_prism = Facts {
            prism: true,
            ..facts()
        };
        assert_eq!(c.next(&have_prism), Step::Install);
        c.failed = Some(plain(At::Pack, "something"));
        assert_eq!(c.next(&have_prism), Step::Wait);
        assert!(matches!(
            state(&have_prism, Some(&c), None),
            SignState::Failed(_)
        ));
        let mut again = Chain::new(true);
        assert_eq!(
            again.next(&have_prism),
            Step::Install,
            "Prism isn't got twice"
        );
    }

    #[test]
    fn a_broken_pack_or_list_stops_the_chain() {
        let mut c = Chain::new(true);
        assert_eq!(
            c.next(&Facts {
                unusable: Some("bad"),
                ..facts()
            }),
            Step::Wait
        );
        assert!(c.failed.is_some());
        let mut c = Chain::new(true);
        c.next(&Facts {
            list: ListFact::Broken("bad"),
            ..facts()
        });
        assert!(c.failed.is_some());
    }

    #[test]
    fn failures_are_short_and_plain() {
        let network = Error::Network {
            url: String::new(),
            message: String::new(),
        }
        .user_message();
        for at in [At::List, At::Prism, At::Pack, At::Launch] {
            for message in [
                network.as_str(),
                "anything at all",
                "make sure you have enough free disk space",
            ] {
                let said = plain(at, message);
                assert!(
                    said.ends_with("Nothing is broken.") && said.len() < 110,
                    "{said}"
                );
            }
        }
    }

    #[test]
    fn the_share_never_goes_back_across_the_steps() {
        let mut m = Meter::new(true, 160_000_000);
        m.at(secs(0), Part::GetPrism, None);
        assert_eq!(m.share(), None, "nothing to say yet");
        let steps = [
            (Part::GetPrism, Some(0.5)),
            (Part::GetPrism, Some(1.0)),
            (Part::SetUpPrism, None),
            (Part::Pack, None),
            (Part::Pack, Some(0.0)),
            (Part::Pack, Some(0.6)),
            // Tried again: the download starts over.
            (Part::Pack, Some(0.1)),
            (Part::Pack, Some(1.0)),
        ];
        let mut last = 0.0;
        for (i, (part, fraction)) in steps.into_iter().enumerate() {
            m.at(secs(i as u64), part, fraction);
            let now = m.share().unwrap();
            assert!(now >= last, "{i}: {now} < {last}");
            last = now;
        }
        assert_eq!(last, 1.0);
        // Prism is a small part of it: 40 of 200.
        let mut m = Meter::new(true, 160_000_000);
        m.at(secs(0), Part::Pack, Some(0.0));
        assert!((m.share().unwrap() - 0.2).abs() < 1e-6);
    }

    #[test]
    fn time_left_waits_for_real_progress_and_does_not_jump() {
        let mut m = Meter::new(false, 1000);
        // 1% a second.
        for t in 0..4 {
            m.at(secs(t), Part::Pack, Some(t as f32 / 100.0));
            assert_eq!(m.left(), None, "too soon at {t}");
        }
        for t in 4..=20 {
            m.at(secs(t), Part::Pack, Some(t as f32 / 100.0));
        }
        let steady = m.left().unwrap().as_secs_f64();
        assert!((steady - 80.0).abs() < 2.0, "{steady}");
        // Ten times as fast for one second: it moves only part of the way.
        m.at(secs(21), Part::Pack, Some(0.30));
        let after = m.left().unwrap().as_secs_f64();
        assert!(
            after < steady && after > steady - 15.0,
            "{steady} -> {after}"
        );
        // Nothing moving: not said.
        for t in 22..40 {
            m.at(secs(t), Part::Pack, Some(0.30));
        }
        assert_eq!(m.left(), None);
        // Not measurable (the installer runs): not said.
        m.at(secs(41), Part::Pack, None);
        assert_eq!(m.left(), None);
    }
}
