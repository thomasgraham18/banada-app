//! Which plot a friend has. The list is kept in the order friends were first
//! seen, and a friend's number in it is theirs for good, so that nobody moves
//! when someone comes or goes.

use banada_ui::scene::MOST_PLOTS;

use crate::services::{memories::days_between, memories::weekday, settings::VillagePlot};

/// More friends than a lineup ever has: the list stops growing here.
const KEPT: usize = 64;

/// Each of `friends` (their key, and whether they are here) their number, in
/// the order given. New ones join `kept` at its end; when every drawn plot is
/// taken, they take over one whose friend is no longer `listed`.
pub fn settle(kept: &mut Vec<VillagePlot>, friends: &[(&str, bool)], listed: Option<&[String]>, today: &str) -> Vec<usize> {
    let mut new: Vec<&str> = friends.iter().map(|f| f.0).filter(|key| !kept.iter().any(|p| p.key == *key)).collect();
    new.sort_unstable();
    for key in new {
        let gone = |p: &VillagePlot| listed.is_some_and(|l| !l.contains(&p.key)) && !friends.iter().any(|f| f.0 == p.key);
        let free = (kept.len() >= MOST_PLOTS).then(|| kept.iter().position(gone)).flatten();
        let plot = VillagePlot { key: key.to_owned(), ..VillagePlot::default() };
        match free {
            Some(n) => kept[n] = plot,
            None if kept.len() < KEPT => kept.push(plot),
            None => {}
        }
    }
    let numbers = friends
        .iter()
        .map(|&(key, here)| {
            let n = kept.iter().position(|p| p.key == key).unwrap_or(KEPT - 1);
            if let Some(plot) = kept.get_mut(n).filter(|p| here && (p.here != today || p.lantern)) {
                if std::mem::take(&mut plot.lantern) {
                    today.clone_into(&mut plot.back);
                }
                today.clone_into(&mut plot.here);
            }
            n
        })
        .collect();
    // It moves on only to someone who is away.
    let holder = lantern(kept, friends, today).filter(|&i| !friends[i].1).map(|i| friends[i].0);
    for plot in kept.iter_mut() {
        plot.lantern = holder == Some(plot.key.as_str()) && plot.back != today;
    }
    numbers
}

/// How long a friend is away before the lantern is hung out for them.
const AWAY: u64 = 7;

/// Whose igloo the village's lantern is at, by their place in `friends`:
/// whoever came back to it today, or else who has been away longest, a week or
/// more. `None`: it burns in its own place.
pub fn lantern(kept: &[VillagePlot], friends: &[(&str, bool)], today: &str) -> Option<usize> {
    let of = |i: usize| kept.iter().find(|p| p.key == friends[i].0);
    let back = (0..friends.len()).find(|&i| of(i).is_some_and(|p| p.back == today));
    back.or_else(|| {
        (0..friends.len())
            .filter(|&i| !friends[i].1)
            .filter_map(|i| of(i).filter(|p| !p.here.is_empty() && days_between(&p.here, today) >= AWAY).map(|p| (p.here.as_str(), i)))
            .min()
            .map(|(_, i)| i)
    })
}

/// Who is drawn where.
#[derive(PartialEq, Eq, Debug, Default)]
pub struct Plots {
    /// How many plots the village is laid out with.
    pub count: usize,
    /// Which plot, and which friend (their place in the list given).
    pub drawn: Vec<(usize, usize)>,
    /// The friends counted on the last plot: "+N".
    pub rest: Vec<usize>,
}

/// The plots for friends of these numbers. Those past the last plot share it,
/// with whoever has that one, unless there is only one of them.
pub fn arrange(numbers: &[usize]) -> Plots {
    let last = MOST_PLOTS - 1;
    let past = numbers.iter().any(|n| *n > last);
    let sharing: Vec<usize> = (0..numbers.len()).filter(|&i| past && numbers[i] >= last).collect();
    let mut plots = Plots { count: numbers.iter().map(|n| n + 1).max().unwrap_or(0).min(MOST_PLOTS), ..Plots::default() };
    for (i, &n) in numbers.iter().enumerate() {
        if !sharing.contains(&i) {
            plots.drawn.push((n, i));
        }
    }
    match sharing[..] {
        [one] => plots.drawn.push((last, one)),
        _ => plots.rest = sharing,
    }
    plots
}

/// "Away since Tuesday", from the day they were last here.
pub fn away_words(here: &str, today: &str) -> String {
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    if here.is_empty() {
        return "Away".to_owned();
    }
    match days_between(here, today) {
        0 => "Away for now".to_owned(),
        1..=6 => format!("Away since {}", DAYS[weekday(here) as usize % 7]),
        _ => match crate::shell::buddy::day_words(here) {
            // Without the year.
            Some(day) => format!("Away since {}", day.rsplit_once(' ').map_or(day.as_str(), |d| d.0)),
            None => "Away".to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("f{i:02}")).collect()
    }

    fn numbers(kept: &mut Vec<VillagePlot>, here: &[&str], listed: &[String]) -> Vec<usize> {
        let friends: Vec<(&str, bool)> = here.iter().map(|k| (*k, true)).collect();
        settle(kept, &friends, Some(listed), "2026-12-23")
    }

    #[test]
    fn a_friend_keeps_their_plot_whoever_comes_and_goes() {
        let mut kept = Vec::new();
        let all: Vec<String> = ["kim", "sam", "jo"].map(str::to_owned).to_vec();
        assert_eq!(numbers(&mut kept, &["sam", "kim"], &all), [1, 0]);
        assert_eq!(numbers(&mut kept, &["jo", "sam"], &all), [2, 1]);
        // In another order, and with one gone from view.
        assert_eq!(numbers(&mut kept, &["sam", "jo", "kim"], &all), [1, 2, 0]);
        assert_eq!(kept.iter().map(|p| p.key.as_str()).collect::<Vec<_>>(), ["kim", "sam", "jo"]);
        assert_eq!(kept[0].here, "2026-12-23");
    }

    #[test]
    fn the_lantern_waits_for_whoever_has_been_away_longest() {
        let mut kept = Vec::new();
        let all: Vec<String> = ["kim", "sam", "jo"].map(str::to_owned).to_vec();
        let mut on = |day: &str, here: [bool; 3]| {
            let friends: Vec<(&str, bool)> = ["kim", "sam", "jo"].into_iter().zip(here).collect();
            settle(&mut kept, &friends, Some(&all), day);
            lantern(&kept, &friends, day)
        };
        assert_eq!(on("2026-12-01", [true, true, true]), None);
        assert_eq!(on("2026-12-03", [false, true, true]), None, "not a week yet");
        assert_eq!(on("2026-12-09", [false, false, true]), Some(0));
        assert_eq!(on("2026-12-20", [false, false, true]), Some(0), "longer away than sam");
        // Back: it stays with them that day, whether they stay on or not.
        assert_eq!(on("2026-12-21", [true, false, true]), Some(0));
        assert_eq!(on("2026-12-21", [false, false, true]), Some(0));
        assert_eq!(on("2026-12-22", [true, false, true]), Some(1), "on to the next");
        // And it is there for sam's return too, that day only.
        assert_eq!(on("2026-12-23", [true, true, true]), Some(1));
        assert_eq!(on("2026-12-24", [true, true, true]), None);
    }

    #[test]
    fn with_every_plot_taken_a_newcomer_takes_the_plot_of_one_who_left() {
        let mut kept = Vec::new();
        let mut all = keys(MOST_PLOTS);
        let here: Vec<&str> = all.iter().map(String::as_str).collect();
        numbers(&mut kept, &here, &all);
        all[3] = "new".into();
        assert_eq!(numbers(&mut kept, &["new"], &all), [3]);
        // Nobody left: the next number.
        all.push("more".into());
        assert_eq!(numbers(&mut kept, &["more"], &all), [MOST_PLOTS]);
        let many = keys(100);
        let here: Vec<&str> = many.iter().map(String::as_str).collect();
        numbers(&mut kept, &here, &many);
        assert!(kept.len() <= KEPT);
    }

    #[test]
    fn those_past_the_last_plot_are_counted_on_it() {
        let drawn = arrange(&(0..16).collect::<Vec<_>>());
        assert_eq!((drawn.count, drawn.drawn.len(), drawn.rest.len()), (16, 16, 0));
        let more = arrange(&(0..20).collect::<Vec<_>>());
        assert_eq!((more.count, more.drawn.len(), more.rest.clone()), (16, 15, (15..20).collect()));
        // One past it, and its own plot empty: they stand there.
        assert_eq!(arrange(&[0, 17]).drawn, [(0, 0), (15, 1)]);
        assert_eq!(arrange(&[2]).count, 3);
        assert_eq!(arrange(&[]), Plots::default());
    }

    #[test]
    fn away_is_told_by_the_day() {
        assert_eq!(away_words("", "2026-12-23"), "Away");
        assert_eq!(away_words("2026-12-22", "2026-12-23"), "Away since Tuesday");
        assert_eq!(away_words("2026-12-12", "2026-12-23"), "Away since 12 Dec");
    }
}
