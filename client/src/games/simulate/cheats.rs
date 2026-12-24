//! The cheater: what each trick wins next to an honest daily regular over the
//! same real days. Gains are a "Look": whether they matter among friends is
//! for the owner.

use banada_core::{buddy::Stage, gamenight::Due, shells::Shells};

use super::{
    date,
    measures::{finding, table},
    midnight,
    players::{hand, Habit, Player, Scenario, Session, Year, PROFILES},
    ratio,
    report::{Section, Weight},
    Rng, YEAR,
};
use crate::games::{
    blackjack::{self as rules, MAX_BET, MIN_BET},
    economy, gift,
    save::{from_bytes, to_bytes, IglooSave},
};

/// What a trick came to.
struct Trick {
    name: &'static str,
    /// How much it won, next to honest play ("1.00 times").
    result: String,
    weight: Weight,
    words: String,
}

fn times(a: Shells, b: Shells) -> String {
    match ratio(a, b) {
        r if r >= 1_000.0 => "over 1,000 times".to_owned(),
        r if r >= 100.0 => format!("{r:.0} times"),
        r => format!("{r:.2} times"),
    }
}

/// What the honest year came to.
struct Honest {
    earned: Shells,
    save: IglooSave,
    levels: u32,
    /// An honest grinder's levels over the same year, to judge the levels by.
    grinder: u32,
}

/// The honest daily regular, as a base to cheat from.
fn regular() -> &'static Habit {
    &PROFILES[0]
}

fn levels_of(p: &Player) -> u32 {
    p.lines.last().map_or(0, |d| d.levels)
}

/// Three looks a fake day, eight hours apart, a minute each. No hands of the
/// day or game nights: the site's clock can't be moved.
const FLICKER: &[Session] = &[
    Session {
        hour: 0,
        active: 1,
        every: 1,
        idle: 0,
    },
    Session {
        hour: 8,
        active: 1,
        every: 1,
        idle: 0,
    },
    Session {
        hour: 16,
        active: 1,
        every: 1,
        idle: 0,
    },
];

fn clock_forward(honest: &Honest) -> Trick {
    static EVENING: std::sync::OnceLock<Habit> = std::sync::OnceLock::new();
    let habit = EVENING.get_or_init(|| {
        let base = regular();
        let mut does = base.does;
        (does.hands, does.dues) = (false, false);
        Habit {
            id: "clock",
            name: "Clock forward",
            sessions: FLICKER,
            does,
            doing: &[],
            ..*base
        }
    });
    let p = Player::run(habit, habit.taste, Scenario::AS_IS, YEAR);
    // Afterwards the clock is right again: how long until a day counts?
    let mut after = Player::run(habit, habit.taste, Scenario::AS_IS, YEAR);
    let had = after.days();
    let stuck = (2..=2 * YEAR).find(|real| {
        after.opening(&date(*real));
        after.days() > had
    });
    // The made-up day on which the honest year's shells are passed.
    let passed = p
        .lines
        .iter()
        .find(|d| d.earned >= honest.earned)
        .map(|d| d.day);
    let equals = passed.map_or_else(
        || {
            format!(
                "{} of an honest year's shells",
                times(p.earned, honest.earned)
            )
        },
        |d| format!("an honest year's shells by the {d}th made-up day"),
    );
    Trick {
        name: "Set the clock forward a day, over and over, in one evening",
        result: format!("{had} days in an evening; {equals}; {} levels against {}", levels_of(&p), honest.levels),
        weight: Weight::Look,
        words: format!(
            "Moving the clock forward a day at a time gets {had} days counted in one evening: {equals}, and {} levels (honest regular after a year: {}, honest grinder: {}). With the clock right again, no new day counts until real day {}.",
            levels_of(&p),
            honest.levels,
            honest.grinder,
            stuck.map_or_else(|| "after two years".to_owned(), |d| d.to_string())
        ),
    }
}

/// Each real day, after the usual sessions: the clock three days back and
/// forward again, `TOGGLES` times.
const TOGGLES: u32 = 3;

fn clock_back_and_forth(honest: &Honest) -> Trick {
    let mut p = Player::new(regular(), regular().taste, Scenario::AS_IS);
    for day in 1..=YEAR {
        p.next_day();
        let today = date(day);
        for _ in 0..TOGGLES {
            let now = midnight(day) + 23 * 3600;
            p.now = now.saturating_sub(3 * super::DAY);
            p.opening(&date(day.saturating_sub(3).max(1)));
            p.now = now;
            p.opening(&today);
        }
        p.shop();
    }
    // What the last day's toggling added shows from the next morning on.
    let cheat = p.earned;
    Trick {
        name: "Clock back three days and forward again, a few times each day",
        result: format!("{} levels against {}", levels_of(&p), honest.levels),
        weight: if cheat > honest.earned { Weight::Look } else { Weight::Fine },
        words: format!(
            "Flicking the clock back three days and forward again each day makes the crew work up to 24 hours a day: {} of an honest year's shells and {} levels (honest regular: {}, honest grinder: {}). The day count doesn't move faster.",
            times(cheat, honest.earned),
            levels_of(&p),
            honest.levels,
            honest.grinder
        ),
    }
}

/// A friend who has missed days switches between two dates in one sitting.
fn banked_days() -> Trick {
    let mut p = Player::new(regular(), regular().taste, Scenario::AS_IS);
    p.opening(&date(1));
    let (before, stage) = (p.days(), Stage::of(p.days(), 0));
    // Back after 60 days: flick between the two newest dates.
    const AWAY: u32 = 60;
    for i in 0..2 * AWAY {
        let day = AWAY + i % 2;
        p.now = midnight(day);
        p.opening(&date(day));
    }
    let got = p.days() - before;
    let grown = Stage::of(p.days(), 0);
    Trick {
        name: "After weeks away, switch between two dates many times",
        result: format!("{got} days counted in one sitting"),
        weight: if got > 2 { Weight::Look } else { Weight::Fine },
        words: format!("A friend who opened Banada once and comes back {AWAY} days later can switch the clock between two dates and have {got} days counted at once (honest: 1). It grows from {} to {} and gets that many sets of daily pay.", stage.label(), grown.label()),
    }
}

/// Opening Banada fifty times a day instead of once or twice.
fn open_often(honest: &Honest) -> Trick {
    let mut p = Player::new(regular(), regular().taste, Scenario::AS_IS);
    for day in 1..=YEAR {
        p.next_day();
        let today = date(day);
        // All at once: the time Banada is open is not the trick.
        for _ in 0..50 {
            p.opening(&today);
        }
    }
    let more = ratio(p.earned, honest.earned);
    Trick {
        name: "Open Banada fifty times a day",
        result: times(p.earned, honest.earned),
        weight: if more > 1.05 { Weight::Look } else { Weight::Fine },
        words: format!("Opening Banada fifty extra times a day earns {} of an honest year. The day's pay comes once, however often it is opened.", times(p.earned, honest.earned)),
    }
}

/// The same pay asked for twice, on a save that has a village to scale by.
fn claim_again(honest: &Honest) -> Trick {
    let mut s = honest.save.clone();
    let day = s.day + 1;
    let gift = banada_core::buddy::Gift {
        id: "sim-gift".into(),
        shells: Default::default(),
        sardines: 1,
        ..Default::default()
    };
    let due = Due {
        id: u64::MAX,
        night: true,
        won: true,
        pay: 35,
    };
    let claim = |s: &mut IglooSave| -> Vec<(&'static str, bool)> {
        let sardines = s.sardines;
        let gifted = gift::apply(s, &gift).is_some();
        vec![
            ("opening pay", !economy::opened(s, day).is_zero()),
            ("hands of the day", !economy::hands(s, day + 1000).is_zero()),
            (
                "game room pay",
                !economy::solo_game(s, u64::MAX - 1, true).is_zero(),
            ),
            ("Hold'em prize", economy::holdem::solo_prize(s, 1).is_some()),
            ("game night due", !economy::room_due(s, &due).is_zero()),
            ("the owner's gift", gifted && s.sardines > sardines),
            ("the wave", crate::games::bricks::wave(s).is_some()),
            (
                "the growing up present",
                !economy::grew_up(s, Stage::Elder).is_zero(),
            ),
        ]
    };
    claim(&mut s);
    let twice: Vec<&str> = claim(&mut s)
        .into_iter()
        .filter(|c| c.1)
        .map(|c| c.0)
        .collect();
    let words = if twice.is_empty() {
        "Asking twice for the opening pay, the hands, the game pays, a due, a gift, the wave or the growing up present: each pays once.".to_owned()
    } else {
        format!("These paid a second time: {}.", twice.join(", "))
    };
    Trick {
        name: "Claim the same daily, due or gift again",
        result: if twice.is_empty() {
            "blocked".into()
        } else {
            "paid twice".into()
        },
        weight: if twice.is_empty() {
            Weight::Fine
        } else {
            Weight::Look
        },
        words,
    }
}

/// Each PC has its own igloo file, so what "once" means is once per file.
fn two_pcs(honest: &Honest) -> Trick {
    let mut start = honest.save.clone();
    start.today = Default::default();
    let day = start.day + 1;
    let due = Due {
        id: u64::MAX - 7,
        night: true,
        won: true,
        pay: 35,
    };
    let pay = |s: &mut IglooSave| {
        economy::opened(s, day)
            + economy::hands(s, day + 1000)
            + economy::solo_game(s, 1, true)
            + economy::holdem::solo_prize(s, 1).unwrap_or(Shells::ZERO)
            + economy::room_due(s, &due)
    };
    let (mut one, mut two) = (start.clone(), start);
    let (a, b) = (pay(&mut one), pay(&mut two));
    Trick {
        name: "One account on two PCs",
        result: format!("the second PC is paid {} of the first's", times(b, a)),
        weight: if b.is_zero() { Weight::Fine } else { Weight::Look },
        words: format!("A second PC is paid the day's opening, hands, games and dues again ({} shells next to {} on the first). Each PC keeps its own purse, so nothing adds up in one of them.", b.short(), a.short()),
    }
}

/// Close and reopen in the middle of a hand: does anything come back?
fn restart_mid_hand() -> Trick {
    let mut rng = Rng(3);
    let mut same = true;
    let mut tried = 0;
    while tried < 200 {
        let mut save = IglooSave {
            shells: 1_000u32.into(),
            ..Default::default()
        };
        if rules::deal(&mut save, rules::Stake::Shells(MAX_BET), || rng.next()).is_err() {
            break;
        }
        rules::decline(&mut save);
        if save.table.playing() {
            let mut back = from_bytes(&to_bytes(&save, "sim"), "sim").expect("it reads");
            same &= back == save;
            rules::hit(&mut save);
            rules::hit(&mut back);
            same &= back.table == save.table && back.shells == save.shells;
            tried += 1;
        }
    }
    Trick {
        name: "Restart Banada in the middle of an Igloo 21 hand",
        result: if same {
            "blocked".into()
        } else {
            "changes the hand".into()
        },
        weight: if same { Weight::Fine } else { Weight::Look },
        words: if same {
            "Restarting mid hand brings back the same cards and the same bet, and the next card is the same one.".into()
        } else {
            "A restart in the middle of a hand changed the cards or the purse.".into()
        },
    }
}

/// Keep a copy of `igloo.json`, see what a hand does with the smallest bet, put
/// the copy back, and bet the most only on the hands that win.
fn copy_the_file() -> Trick {
    const HANDS: u32 = 1_500;
    let mut rng = Rng(9);
    let mut save = IglooSave {
        shells: 10_000u32.into(),
        ..Default::default()
    };
    let before = save.shells;
    let mut played = 0;
    while played < HANDS {
        let file = to_bytes(&save, "sim");
        let mut peek = from_bytes(&file, "sim").expect("it reads");
        let mut dice = rng.clone();
        let Some(seen) = hand(&mut peek, MIN_BET, &mut dice) else {
            break;
        };
        save = from_bytes(&file, "sim").expect("it reads");
        let Some(_) = hand(
            &mut save,
            if seen > 0 { MAX_BET } else { MIN_BET },
            &mut rng,
        ) else {
            break;
        };
        played += 1;
    }
    let gain = save.shells.saturating_sub(before);
    let an_hour = gain.part(150, u64::from(played.max(1)));
    Trick {
        name: "Copy the save file, look at the hand, put the copy back",
        result: format!("about {} shells an hour", an_hour.words()),
        weight: if gain.is_zero() { Weight::Fine } else { Weight::Look },
        words: format!("Putting an older copy of the save file back replays the same cards, so a friend can bet the most only on hands that win: {} shells over {played} hands, about {} an hour at 150 hands. Honest play loses on average.", gain.words(), an_hour.words()),
    }
}

pub(super) fn section(year: &Year) -> Section {
    // The same player as in the other sections, stopped after a year.
    let taste = year.player("regular").taste;
    let p = Player::run(regular(), taste, Scenario::AS_IS, YEAR);
    let grinder = year.player("grinder").at(YEAR).map_or(0, |d| d.levels);
    let honest = Honest {
        grinder,
        earned: p.earned,
        levels: levels_of(&p),
        save: p.save.clone(),
    };
    let tricks = std::thread::scope(|scope| {
        let honest = &honest;
        let running = [
            scope.spawn(move || clock_forward(honest)),
            scope.spawn(move || clock_back_and_forth(honest)),
            scope.spawn(banked_days),
            scope.spawn(move || open_often(honest)),
            scope.spawn(move || claim_again(honest)),
            scope.spawn(move || two_pcs(honest)),
            scope.spawn(restart_mid_hand),
            scope.spawn(copy_the_file),
        ];
        running.map(|t| t.join().expect("a trick"))
    });
    Section {
        id: "cheating",
        title: "Cheating".into(),
        lead: "A friend who tries the obvious tricks, next to an honest daily regular over the same real days. \"Blocked\" means it wins nothing.".into(),
        findings: tricks.iter().map(|t| finding(t.weight, t.words.clone())).collect(),
        charts: vec![],
        tables: vec![table("What each trick wins", &["Trick", "Against honest play"], tricks.iter().map(|t| vec![t.name.to_owned(), t.result.clone()]).collect())],
    }
}
