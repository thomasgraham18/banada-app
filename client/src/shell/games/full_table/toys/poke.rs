//! Poke Mr. Walrus or your buddy: he has a word, it hops.

use crate::shell::games::full_table::{Clip, Scene};

/// What he says, in turn, and how he moves (the page the owner tried).
const POKES: [(&str, Clip); 4] = [
    ("Yes?", Clip::Nod),
    ("I\u{2019}m old. Gently.", Clip::Nod),
    ("Still here.", Clip::Idle),
    ("The cards are down there.", Clip::Nod),
];
const ENOUGH: &str = "Right. That\u{2019}s enough of that.";
/// How long his words stand, in seconds.
const SAID: f64 = 2.2;
const ALOUD: f64 = 3.8;
/// He and your buddy take a breath between pokes.
const BREATH: f64 = 0.35;
const BUDDY_BREATH: f64 = 0.25;
/// This many pokes, each this close to the last, and he has had enough.
const TOO_MANY: u32 = 4;
const CLOSE: f64 = 1.5;
/// Your buddy's hop: how long and how high (units), and how long its happy
/// move is played.
const HOP: f64 = 0.42;
const HIGH: f32 = 16.0;
const HAPPY: f64 = 1.6;
const SETTLE: f64 = 0.6;

#[derive(Default)]
pub struct Pokes {
    words: Option<(&'static str, f64)>,
    last: Option<f64>,
    row: u32,
    said: usize,
    buddy: Option<f64>,
}

impl Pokes {
    /// A poke at `now`: what he says and does, unless he is still at the last.
    pub fn walrus(&mut self, now: f64) -> Option<Clip> {
        if self.last.is_some_and(|t| now - t < BREATH) {
            return None;
        }
        self.row = if self.last.is_some_and(|t| now - t < CLOSE) { self.row + 1 } else { 1 };
        self.last = Some(now);
        let (words, clip) = if self.row >= TOO_MANY {
            self.row = 0;
            (ENOUGH, Clip::Groan)
        } else {
            self.said += 1;
            POKES[(self.said - 1) % POKES.len()]
        };
        self.words = Some((words, now + SAID));
        Some(clip)
    }

    /// He says something of the table's own.
    pub fn say(&mut self, words: &'static str, now: f64) {
        self.words = Some((words, now + SAID));
    }

    /// The same for words he says aloud, which stand as long as that takes.
    pub fn say_aloud(&mut self, words: &'static str, now: f64) {
        self.words = Some((words, now + ALOUD));
    }

    pub fn words(&self, now: f64) -> Option<&'static str> {
        self.words.filter(|w| now < w.1).map(|w| w.0)
    }

    /// Your buddy was poked. False: it is still at the last one.
    pub fn buddy(&mut self, now: f64) -> bool {
        let rested = self.buddy.is_none_or(|t| now - t >= BUDDY_BREATH);
        if rested {
            self.buddy = Some(now);
        }
        rested
    }

    /// Once your buddy has been poked: how high it is off the felt (units),
    /// and how far into its happy move. After the move it is that move's first
    /// pose, standing: a buddy that is given no move keeps the last one it
    /// was in.
    pub fn hop(&self, now: f64) -> Option<(f32, f64)> {
        let since = now - self.buddy?;
        let up = if since < HOP { (since / HOP * std::f64::consts::PI).sin() as f32 * HIGH } else { 0.0 };
        Some((up, if since < HAPPY { since } else { 0.0 }))
    }

    /// Still moving, or settling back to stand.
    pub fn hopping(&self, now: f64) -> bool {
        self.buddy.is_some_and(|t| now - t < HAPPY + SETTLE)
    }
}

impl Scene {
    /// What he says because you poked him or bent his card, if he still is.
    pub(in crate::shell::games) fn poked(&self) -> Option<&'static str> {
        self.pokes.words(self.now())
    }

    /// Your buddy's hop, if you have just poked it.
    pub(in crate::shell::games) fn hop(&self) -> Option<(f32, f64)> {
        self.pokes.hop(self.now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_takes_a_breath_and_has_his_limit() {
        let mut p = Pokes::default();
        assert_eq!(p.walrus(10.0), Some(Clip::Nod));
        assert_eq!(p.walrus(10.1), None);
        for t in [10.5, 11.0] {
            assert!(p.walrus(t).is_some());
        }
        assert_eq!(p.walrus(11.5), Some(Clip::Groan));
        assert_eq!(p.words(12.0), Some(ENOUGH));
        assert_eq!(p.words(20.0), None);
        assert!(p.buddy(20.0) && !p.buddy(20.1));
    }
}
