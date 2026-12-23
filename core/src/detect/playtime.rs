//! Counting the time games are played: which of the open games the time
//! belongs to, and when a whole minute of it has gone by. No clock of its own.

use std::collections::BTreeMap;

/// A longer gap than this between two looks is the PC asleep (or stuck), and
/// none of it counts.
pub const GAP: u64 = 60;

/// Which game the time goes to, one at a time: the one in front, else the one
/// counted before while it is still open, else any that is.
pub fn choose(before: Option<&str>, front: Option<&str>, open: &[&str]) -> Option<String> {
    front
        .or_else(|| before.filter(|b| open.contains(b)))
        .or_else(|| open.first().copied())
        .map(str::to_owned)
}

#[derive(Default)]
pub struct Meter {
    /// The game at the last look, and when that was (seconds).
    last: Option<(String, u64)>,
    /// Seconds of each not yet a minute.
    over: BTreeMap<String, u64>,
}

impl Meter {
    pub fn playing(&self) -> Option<&str> {
        self.last.as_ref().map(|(game, _)| game.as_str())
    }

    /// Another look, at `now`. The time since the last one counts if the same
    /// game was there then. The game's name each time a minute of it is full.
    pub fn look(&mut self, now: u64, game: Option<String>) -> Option<String> {
        let since = match (&self.last, &game) {
            (Some((was, at)), Some(is)) if was == is => now.checked_sub(*at).filter(|s| *s <= GAP).unwrap_or(0),
            _ => 0,
        };
        self.last = game.map(|g| (g, now));
        let (game, _) = self.last.as_ref()?;
        let seconds = self.over.entry(game.clone()).or_default();
        *seconds += since;
        (*seconds >= 60).then(|| {
            *seconds -= 60;
            game.clone()
        })
    }
}

/// A readable name for a game known only by its program: the folder under
/// `XboxGames`, or the file's name without what engines add to it.
pub fn name_of(program: &str) -> String {
    let parts: Vec<&str> = program.split(['\\', '/']).collect();
    if let Some(at) = parts.iter().position(|p| p.eq_ignore_ascii_case("XboxGames")) {
        if at + 2 < parts.len() {
            return parts[at + 1].to_owned();
        }
    }
    let file = parts.last().copied().unwrap_or_default();
    let mut name = file.rsplit_once('.').map_or(file, |(name, _)| name);
    for tail in ["-Win64-Shipping", "-WinGDK-Shipping"] {
        if let Some(cut) = name.len().checked_sub(tail.len()).filter(|at| name.get(*at..).is_some_and(|t| t.eq_ignore_ascii_case(tail))) {
            name = &name[..cut];
        }
    }
    name.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minute_is_counted_once_it_has_gone_by() {
        let mut meter = Meter::default();
        let a = || Some("A".to_owned());
        let told: Vec<_> = (0..=8).filter_map(|i| meter.look(i * 15, a())).collect();
        assert_eq!(told, ["A", "A"]);
    }

    #[test]
    fn sleep_and_other_games_do_not_count() {
        let mut meter = Meter::default();
        let game = |g: &str| Some(g.to_owned());
        assert_eq!(meter.look(0, game("A")), None);
        assert_eq!(meter.look(45, game("A")), None);
        // Asleep for an hour.
        assert_eq!(meter.look(3645, game("A")), None);
        assert_eq!(meter.look(3660, game("B")), None);
        assert_eq!(meter.look(3675, None), None);
        // What was over is kept for when it comes back.
        assert_eq!(meter.look(3690, game("A")), None);
        assert_eq!(meter.look(3705, game("A")), game("A"));
    }

    #[test]
    fn the_game_in_front_gets_the_time() {
        assert_eq!(choose(Some("A"), Some("B"), &["A", "B"]), Some("B".into()));
        assert_eq!(choose(Some("B"), None, &["A", "B"]), Some("B".into()));
        assert_eq!(choose(Some("C"), None, &["A"]), Some("A".into()));
        assert_eq!(choose(Some("C"), None, &[]), None);
    }

    #[test]
    fn names_a_game_by_its_program() {
        assert_eq!(name_of(r"C:\Riot Games\VALORANT\live\VALORANT-Win64-Shipping.exe"), "VALORANT");
        assert_eq!(name_of(r"C:\XboxGames\Sea of Thieves\Content\x.exe"), "Sea of Thieves");
        assert_eq!(name_of(r"D:\Games\Hades.exe"), "Hades");
    }
}
