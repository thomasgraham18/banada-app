//! Numbers and times as the drawing writes them.

use banada_core::shells::Shells;

use crate::games::{
    bricks::{Aim, Buys, Crew, Landmark, Tool},
    save::IglooSave,
};

/// A price on a key: in words, short where those would not fit.
pub(super) fn on_key(n: Shells) -> String {
    let words = n.words();
    if words.len() > 11 { n.short() } else { words }
}

/// What a crew adds: every digit under a million, short from there.
pub(super) fn gain(n: Shells) -> String {
    if n < Shells::from(1_000_000u32) { n.words() } else { n.short() }
}

/// "26 s", "37 min", "7 h 16 min", "3 days", "over a year".
pub(super) fn wait(minutes: f64) -> String {
    let whole = minutes as u64;
    match () {
        _ if minutes < 1.0 => format!("{} s", (minutes * 60.0).ceil().max(1.0)),
        _ if minutes < 60.0 => format!("{} min", minutes.ceil()),
        _ if minutes < 1_440.0 => {
            let (h, m) = (whole / 60, whole % 60);
            if h < 10 && m > 0 { format!("{h} h {m} min") } else { format!("{h} h") }
        }
        _ if minutes < 1_440.0 * 365.0 => {
            let days = whole / 1_440;
            format!("{days} day{}", if days > 1 { "s" } else { "" })
        }
        _ => "over a year".to_owned(),
    }
}

/// How long until `price` is in the purse at `rate` a minute. `None`: it is
/// there, or nothing is earned.
pub(super) fn until(purse: Shells, price: Shells, rate: Shells) -> Option<f64> {
    (purse < price && !rate.is_zero()).then(|| price.saturating_sub(purse).roughly() / rate.roughly())
}

/// "6 h 12 min".
pub(super) fn span(seconds: u64) -> String {
    let (h, m) = (seconds / 3600, seconds % 3600 / 60);
    match (h, m) {
        (0, m) => format!("{} min", m.max(1)),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

fn crew_name(crew: Crew, many: bool) -> &'static str {
    let (one, more) = match crew {
        Crew::Snowman => ("snowman", "snowmen"),
        Crew::Lemmings => ("lemming crew", "lemming crews"),
        Crew::Sled => ("sled team", "sled teams"),
        Crew::Saw => ("ice saw", "ice saws"),
        Crew::Walrus => ("walrus foreman", "walrus foremen"),
        Crew::Kiln => ("aurora kiln", "aurora kilns"),
    };
    if many { more } else { one }
}

/// A thing as it is named in a sentence.
fn thing(save: &IglooSave, aim: Aim) -> String {
    match aim {
        Aim::Crew(crew @ Crew::Saw | crew @ Crew::Kiln) => format!("an {}", crew_name(crew, false)),
        Aim::Crew(crew) => format!("a {}", crew_name(crew, false)),
        Aim::Tool(Tool::Mittens) if save.bricks.level(Tool::Mittens) == 0 => "mittens".to_owned(),
        Aim::Tool(Tool::Mittens) => "better mittens".to_owned(),
        Aim::Tool(Tool::IcePick) if save.bricks.level(Tool::IcePick) == 0 => "an ice pick".to_owned(),
        Aim::Tool(Tool::IcePick) => "a better ice pick".to_owned(),
        Aim::Landmark(Landmark::Igloo) => "your igloo".to_owned(),
        Aim::Landmark(Landmark::Guests) => "a guest igloo".to_owned(),
        Aim::Landmark(l) => format!("the {}", l.label().to_lowercase()),
        Aim::Page => "doubling your shells".to_owned(),
    }
}

/// Under the haul: what it is good for.
pub(super) fn buys_words(save: &IglooSave, buys: Buys) -> String {
    match buys {
        Buys::Enough { aim: Aim::Crew(crew), count } => {
            let more = if save.bricks.count(crew) > 0 { " more" } else { "" };
            format!("Enough for {}{more} {}", Shells::from(count).words(), crew_name(crew, count != 1))
        }
        Buys::Enough { aim: aim @ Aim::Landmark(_), .. } => format!("Enough to build {}", thing(save, aim)),
        Buys::Enough { aim: Aim::Page, .. } => "Enough to double your shells forever".to_owned(),
        Buys::Enough { aim, .. } => format!("Enough for {}", thing(save, aim)),
        Buys::Toward { aim, percent: 45..=55 } => format!("Halfway to {}", thing(save, aim)),
        Buys::Toward { aim, percent } => format!("{percent}% of the way to {}", thing(save, aim)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        assert_eq!([Shells::from(62_480u32), Shells::pow10(9), Shells::pow10(40)].map(on_key), ["62,480", "1 billion", "10Wa"]);
        assert_eq!([0.4, 37.0, 436.0, 700.0, 3_000.0, 1e7].map(wait), ["24 s", "37 min", "7 h 16 min", "11 h", "2 days", "over a year"]);
        assert_eq!([30, 60 * 45, 8 * 3600, 22_320].map(span), ["1 min", "45 min", "8 h", "6 h 12 min"]);
    }
}
