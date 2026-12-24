//! How the buddy grows: points for the days Banada is opened, and for what
//! the player does with it (`Deed`), plus what it achieves on the way.
//!
//! The guard against cheating is small on purpose: each deed counts once a
//! day, extras stop at `EXTRA_A_DAY`, playing only counts while the game
//! really runs, and no more days than have passed since the buddy moved in.
//! The site also cuts down what friends and Discord see (`Card::honest`).

use banada_core::{
    buddy::{growth, Feat, Moment, Stage, DAY_POINTS, EXTRA_A_DAY},
    pc::{days_since_1970, Checkup},
};
use banada_ui::buddy::Hat;

use crate::{
    games::{save::IglooSave, visits::FRIENDS_FOR_A_HAT},
    services::{
        cuts::{cut, Cut},
        deeds::{Deed, Tool},
        notify::{Level, Notifications},
        settings::{BuddySave, SettingsStore},
        year::Event,
    },
};

/// Buddies came to Banada then: no earlier for one that moved in before this
/// was kept.
const FIRST_DAY: &str = "2026-12-20";
/// "Full wardrobe": this many hats.
const WARDROBE: u32 = 4;
/// A slide shorter than this isn't one.
pub const SLIDE: u32 = 100;

/// Time in the buddy's games that makes a day of playing together.
pub const TOGETHER: std::time::Duration = std::time::Duration::from_secs(3 * 60);
/// Tools that look after the PC. The others ask something of the owner, so
/// they earn no points, though they still count towards "Handy".
const CARING: [Tool; 2] = [Tool::CheckPc, Tool::Repair];

/// Growth points for a deed, the first time that day.
pub fn points(deed: &Deed) -> u32 {
    match deed {
        Deed::Brought(_) => 4,
        Deed::Tool(_) if cut(Cut::PcChores) => 0,
        Deed::Tool(tool) if CARING.contains(tool) => 2,
        Deed::Tool(_) => 0,
        Deed::Together => 3,
        Deed::CardHand => 3,
        Deed::Visit => 1,
        Deed::Played(10) => 4,
        Deed::Played(_) => 3,
        Deed::Slide => 1,
    }
}

/// Enough treats this week (`games::economy::feed` counts them): the points
/// of one more day. Once a week, whichever of the player's PCs it is on.
/// False if this week had its bonus day.
pub fn treated(settings: &mut SettingsStore, notes: &mut Notifications) -> bool {
    let save = &settings.get().buddy;
    let week = save.days.div_ceil(7);
    if save.bonus_week >= week {
        return false;
    }
    change(settings, notes, |s| {
        (s.bonus_week, s.bonus_days) = (week, s.bonus_days.saturating_add(1));
        s.extra = s.extra.saturating_add(DAY_POINTS);
    });
    true
}

/// Its growth points. A stage set by hand counts as reached.
pub fn total(save: &BuddySave) -> u32 {
    growth(save.days, save.extra).max(save.made.stage.map_or(0, Stage::from_points))
}

/// What it says when a moment comes.
fn moment_words(moment: Moment) -> &'static str {
    match moment {
        Moment::Snowball => "It rolls snowballs now. It has plans for them. It won't say.",
        Moment::Stargazer => "It found a spyglass. Mostly it looks at the same star.",
        Moment::SnowAngel => "It makes snow angels. It checks each one twice.",
        Moment::Sculptor => "It carves ice now. Every statue looks like someone you know.",
    }
}

/// Announce the earliest moment it has come to and not told of, at most one a
/// day. Returns it.
pub fn next_moment(
    settings: &mut SettingsStore,
    notes: &mut Notifications,
    today: &str,
) -> Option<Moment> {
    let save = &settings.get().buddy;
    let moment = Moment::reached(save.days, total(save))
        .find(|m| !save.moments_told.iter().any(|w| w == m.word()))?;
    if save
        .memories
        .moments
        .iter()
        .any(|m| m.kind == "moment" && m.day == today)
    {
        return None;
    }
    notes.push(
        Level::Success,
        format!("{} picked something up: {}", save.name, moment.label()),
        moment_words(moment),
    );
    settings.update(|s| {
        let save = &mut s.buddy;
        save.moments_told.push(moment.word().to_owned());
        save.moment_days.resize(save.moments_told.len() - 1, 0);
        save.moment_days.push(save.days);
        save.memories.news(today, "moment", moment.word());
    });
    Some(moment)
}

/// How grown up it is: by its days and doings, unless one was set by hand.
pub fn stage(save: &BuddySave) -> Stage {
    // The owner's testing editor can set one.
    save.made
        .stage
        .unwrap_or_else(|| Stage::of(save.days, save.extra))
}

/// Count today if it wasn't counted yet. Days only add up: no streaks to lose.
pub fn another_day(settings: &mut SettingsStore, notes: &mut Notifications, today: &str) {
    let save = &settings.get().buddy;
    if save.last_day == today {
        return;
    }
    // A clock that was moved can't make more days than there were.
    let since = days_since_1970(if save.since.is_empty() {
        FIRST_DAY
    } else {
        &save.since
    });
    let passed = days_since_1970(today)
        .zip(since)
        .map_or(0, |(now, then)| now.saturating_sub(then));
    let counts = u64::from(save.days) <= passed;
    change(settings, notes, |s| {
        s.last_day = today.to_owned();
        s.today.clear();
        s.today_extra = 0;
        s.today_played = 0;
        if counts {
            s.days = s.days.saturating_add(1);
        }
    });
}

/// The player did something. Returns the points it was worth now.
pub fn did(
    deed: &Deed,
    settings: &mut SettingsStore,
    notes: &mut Notifications,
    today: &str,
) -> u32 {
    another_day(settings, notes, today);
    let save = &settings.get().buddy;
    let key = deed.key();
    if save.today.contains(&key) {
        return 0;
    }
    let room = (EXTRA_A_DAY.saturating_sub(save.today_extra))
        .min((save.days * EXTRA_A_DAY + save.bonus_days * DAY_POINTS).saturating_sub(save.extra));
    let gained = points(deed).min(room);
    change(settings, notes, |s| {
        s.today.push(key);
        s.today_extra += gained;
        s.extra += gained;
        match deed {
            Deed::Brought(_) => s.brought = s.brought.saturating_add(1),
            Deed::Tool(tool) if !s.tools.iter().any(|t| t == tool.word()) => {
                s.tools.push(tool.word().to_owned())
            }
            _ => {}
        }
    });
    gained
}

/// The game ran for another minute.
pub fn played_a_minute(
    settings: &mut SettingsStore,
    notes: &mut Notifications,
    today: &str,
) -> u32 {
    another_day(settings, notes, today);
    settings.update(|s| {
        s.buddy.played = s.buddy.played.saturating_add(1);
        s.buddy.today_played = s.buddy.today_played.saturating_add(1);
    });
    match settings.get().buddy.today_played {
        minutes @ (10 | 60) => did(&Deed::Played(minutes), settings, notes, today),
        _ => 0,
    }
}

/// Save a change, and say so if it made the buddy grow up.
fn change(settings: &mut SettingsStore, notes: &mut Notifications, f: impl FnOnce(&mut BuddySave)) {
    let before = stage(&settings.get().buddy);
    settings.update(|s| f(&mut s.buddy));
    let save = &settings.get().buddy;
    let now = stage(save);
    if now > before {
        notes.push(
            Level::Success,
            format!(
                "{} grew up: {}",
                save.name,
                super::of(settings.get()).stage_name(now)
            ),
            now.brings(),
        );
        settings.update(|s| {
            let day = s.buddy.last_day.clone();
            s.buddy.memories.news(&day, "stage", now.label());
        });
        settings.note(Event::Stage(now.label().to_owned()));
    }
}

/// "Lookout" and "Calm winter": this many different months.
const LOOKOUT_MONTHS: u32 = 4;
const CALM_MONTHS: u32 = 3;

/// Check my PC finished: note what the tech achievements count. Months need
/// not follow each other, and none is ever lost.
pub fn checked(
    checkup: &Checkup,
    settings: &mut SettingsStore,
    notes: &mut Notifications,
    today: &str,
) {
    let Some(month) = today.get(..7) else { return };
    let save = &settings.get().buddy;
    // Was open last time, and was looked at again and found in order.
    let dug_out = save.pc_open.iter().any(|w| checkup.fine.contains(w));
    settings.update(|s| {
        let save = &mut s.buddy;
        // What couldn't be read this time stays open.
        save.pc_open
            .retain(|w| !checkup.fine.contains(w) && !checkup.open.contains(w));
        save.pc_open.extend(checkup.open.iter().cloned());
        let note = |months: &mut Vec<String>, need: u32| {
            if months.len() < need as usize && !months.iter().any(|m| m == month) {
                months.push(month.to_owned());
            }
        };
        note(&mut save.checked_months, LOOKOUT_MONTHS);
        if checkup.clear {
            note(&mut save.clear_months, CALM_MONTHS);
        }
    });
    let seen: &[Feat] = if dug_out { &[Feat::DugOut] } else { &[] };
    achieve(seen, settings, notes);
}

/// Earned by something having happened once, whenever that was.
fn done(feat: Feat, save: &BuddySave) -> bool {
    let used = |tool: Tool| save.tools.iter().any(|t| t == tool.word());
    match feat {
        Feat::WeatherReport => used(Tool::CheckPc),
        Feat::MendedNet => used(Tool::Repair),
        Feat::ClearSkies => !save.clear_months.is_empty(),
        _ => false,
    }
}

/// How far along an achievement is, if it counts something: have, need.
pub fn progress(feat: Feat, save: &BuddySave) -> Option<(u32, u32)> {
    let (have, need) = match feat {
        Feat::IceLegs => (save.best, 1000),
        Feat::ParcelService => (save.brought, 10),
        Feat::Handy => (save.tools.len() as u32, 3),
        Feat::Marathon => (save.played / 60, 10),
        Feat::GoneFishing => (save.fish, 100),
        Feat::Avalanche => (save.best, 5000),
        Feat::Regular => (save.days, 7),
        Feat::Furniture => (save.days, 100),
        Feat::Wardrobe => (save.hats.len() as u32, WARDROBE),
        Feat::Lookout => (save.checked_months.len() as u32, LOOKOUT_MONTHS),
        Feat::CalmWinter => (save.clear_months.len() as u32, CALM_MONTHS),
        // Visits are counted in the igloo (`games::visits`).
        Feat::Unpacked
        | Feat::FullIgloo
        | Feat::NightWatch
        | Feat::OpenDoor
        | Feat::OutVisiting => return None,
        // Once is enough: no bar to fill.
        Feat::WeatherReport | Feat::ClearSkies | Feat::DugOut | Feat::MendedNet => return None,
        // Seen at the Hold'em table, once.
        Feat::DealtIn | Feat::CardShark | Feat::StoneFace | Feat::NorthernLights => return None,
    };
    Some((have.min(need), need))
}

/// `progress`, with the two visiting ones, which are counted in the igloo.
pub fn progress_with_visits(feat: Feat, save: &BuddySave, igloo: &IglooSave) -> Option<(u32, u32)> {
    let of = FRIENDS_FOR_A_HAT as u32;
    match feat {
        Feat::OpenDoor => Some(((igloo.hosted.len() as u32).min(of), of)),
        Feat::OutVisiting => Some(((igloo.visited.len() as u32).min(of), of)),
        _ => progress(feat, save),
    }
}

/// Give what was just achieved. `seen`: the three nobody counts, if true now.
pub fn achieve(seen: &[Feat], settings: &mut SettingsStore, notes: &mut Notifications) {
    for &feat in Feat::ALL {
        let save = &settings.get().buddy;
        if save.feats.contains(&feat) || super::unlocks::pc_chore(feat) && cut(Cut::PcChores) {
            continue;
        }
        let hat = Hat::of(feat);
        // Earned before there were achievements.
        let had = hat.is_some_and(|h| save.hats.contains(&h));
        if !(had
            || seen.contains(&feat)
            || done(feat, save)
            || progress(feat, save).is_some_and(|(have, need)| have >= need))
        {
            continue;
        }
        settings.update(|s| {
            s.buddy.feats.push(feat);
            if let Some(hat) = hat.filter(|_| !had) {
                // The very first one goes straight on.
                if s.buddy.hats.is_empty() {
                    s.buddy.style(|b| b.wearing = Some(hat));
                }
                s.buddy.hats.push(hat);
            }
        });
        if had {
            continue;
        }
        if let Some(hat) = hat {
            settings.note(Event::Hat(hat.word().to_owned()));
        }
        settings.update(|s| {
            let day = s.buddy.last_day.clone();
            s.buddy.memories.news(&day, "feat", feat.word());
        });
        let name = &settings.get().buddy.name;
        let with = hat.map_or_else(String::new, |h| {
            format!(" It comes with a hat: {}.", h.label().to_lowercase())
        });
        notes.push(
            Level::Success,
            format!("{name} achieved: {}", feat.label()),
            format!("{}.{with}", feat.how()),
        );
    }
}

/// The things that help it grow, in the order its page shows them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Helps {
    TurnedUp,
    Brought,
    Pack,
    Hour,
    BuddyGame,
    /// Win a hand at Igloo 21.
    CardHand,
    /// Cut (`Cut::PcChores`): its page leaves it out.
    Tool,
    Slide,
    Visit,
}

/// One of them: its points, how often it counted today and how often it can
/// (0 = as often as there are things).
pub struct Help {
    pub what: Helps,
    pub points: u32,
    pub done: usize,
    pub of: usize,
}

pub fn helps(save: &BuddySave) -> [Help; 9] {
    let count = |deed: &Deed| usize::from(save.today.contains(&deed.key()));
    let starting = |with: &str| save.today.iter().filter(|k| k.starts_with(with)).count();
    let cared = CARING.iter().map(|&t| count(&Deed::Tool(t))).sum();
    let help = |what, points, done, of| Help {
        what,
        points,
        done,
        of,
    };
    [
        help(Helps::TurnedUp, DAY_POINTS, 1, 1),
        help(
            Helps::Brought,
            points(&Deed::Brought(String::new())),
            starting("brought:"),
            0,
        ),
        help(
            Helps::Pack,
            points(&Deed::Played(10)),
            count(&Deed::Played(10)),
            1,
        ),
        help(
            Helps::Hour,
            points(&Deed::Played(60)),
            count(&Deed::Played(60)),
            1,
        ),
        help(
            Helps::BuddyGame,
            points(&Deed::Together),
            count(&Deed::Together),
            1,
        ),
        help(
            Helps::CardHand,
            points(&Deed::CardHand),
            count(&Deed::CardHand),
            1,
        ),
        help(
            Helps::Tool,
            points(&Deed::Tool(Tool::CheckPc)),
            cared,
            CARING.len(),
        ),
        help(Helps::Slide, points(&Deed::Slide), count(&Deed::Slide), 1),
        help(Helps::Visit, points(&Deed::Visit), count(&Deed::Visit), 1),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (SettingsStore, Notifications) {
        let (mut store, _) = SettingsStore::open(None);
        store.update(|s| {
            s.install_id = "0123456789abcdef0123456789abcdef".into();
            s.buddy.name = "Biscuit".into();
            s.buddy.since = "2027-01-01".into();
        });
        (store, Notifications::default())
    }

    #[test]
    fn it_grows_by_days_opened_and_never_back() {
        let (mut settings, mut notes) = store();
        for day in 1..=20 {
            let day = format!("2027-01-{day:02}");
            another_day(&mut settings, &mut notes, &day);
            another_day(&mut settings, &mut notes, &day); // the same day counts once
        }
        assert_eq!(settings.get().buddy.days, 20);
        assert_eq!(stage(&settings.get().buddy), Stage::Fledgling);
        assert_eq!(notes.newest_first().count(), 1);
        // A long time away changes nothing but the next day.
        another_day(&mut settings, &mut notes, "2027-09-01");
        assert_eq!(settings.get().buddy.days, 21);
    }

    #[test]
    fn moving_the_clock_makes_no_extra_days() {
        let (mut settings, mut notes) = store();
        another_day(&mut settings, &mut notes, "2027-01-01");
        // Back and forth between two days: there were only two.
        for _ in 0..10 {
            another_day(&mut settings, &mut notes, "2027-01-02");
            another_day(&mut settings, &mut notes, "2027-01-01");
        }
        assert_eq!(settings.get().buddy.days, 2);
        for _ in 0..10 {
            for deed in [
                Deed::Brought("a".into()),
                Deed::Brought("b".into()),
                Deed::Slide,
                Deed::Tool(Tool::Repair),
            ] {
                did(&deed, &mut settings, &mut notes, "2027-01-02");
                did(&deed, &mut settings, &mut notes, "2027-01-01");
            }
        }
        assert!(
            settings.get().buddy.extra <= 20,
            "never more than twice as fast"
        );
    }

    #[test]
    fn deeds_count_once_a_day_and_up_to_a_limit() {
        let (mut settings, mut notes) = store();
        let day = "2027-01-01";
        let pack = Deed::Brought("mods".into());
        assert_eq!(did(&pack, &mut settings, &mut notes, day), 4);
        assert_eq!(
            did(&pack, &mut settings, &mut notes, day),
            0,
            "reinstalling it doesn't help"
        );
        assert_eq!(settings.get().buddy.brought, 1);
        let tool = points(&Deed::Tool(Tool::CheckPc));
        assert_eq!(
            did(&Deed::Tool(Tool::CheckPc), &mut settings, &mut notes, day),
            tool
        );
        assert_eq!(did(&Deed::CardHand, &mut settings, &mut notes, day), 3);
        assert_eq!(
            did(&Deed::CardHand, &mut settings, &mut notes, day),
            0,
            "one hand a day"
        );
        assert_eq!(
            did(
                &Deed::Brought("minecraft".into()),
                &mut settings,
                &mut notes,
                day
            ),
            3 - tool
        );
        assert_eq!(
            did(&Deed::Tool(Tool::Send), &mut settings, &mut notes, day),
            0,
            "that was enough for today"
        );
        assert_eq!(settings.get().buddy.tools, ["check-pc", "send"]);
        assert_eq!(
            growth(settings.get().buddy.days, settings.get().buddy.extra),
            20
        );
        assert_eq!(
            did(&pack, &mut settings, &mut notes, "2027-01-02"),
            4,
            "a new day"
        );
    }

    #[test]
    fn asking_the_owner_for_things_grows_nothing_but_still_counts_as_tools() {
        if cut(Cut::PcChores) {
            return;
        }
        let (mut settings, mut notes) = store();
        for tool in [Tool::Help, Tool::Send] {
            assert_eq!(
                did(&Deed::Tool(tool), &mut settings, &mut notes, "2027-01-01"),
                0
            );
        }
        assert_eq!(
            did(&Deed::Together, &mut settings, &mut notes, "2027-01-01"),
            3
        );
        assert_eq!(
            did(&Deed::Visit, &mut settings, &mut notes, "2027-01-01"),
            1
        );
        assert_eq!(
            did(
                &Deed::Tool(Tool::CheckPc),
                &mut settings,
                &mut notes,
                "2027-01-01"
            ),
            2
        );
        assert_eq!(settings.get().buddy.tools, ["help", "send", "check-pc"]);
        let tools = &helps(&settings.get().buddy)[6];
        assert_eq!(tools.what, Helps::Tool);
        assert_eq!((tools.done, tools.of), (1, 2));
    }

    fn checkup(clear: bool, open: &[&str], fine: &[&str]) -> Checkup {
        let words = |w: &[&str]| w.iter().map(|w| w.to_string()).collect();
        Checkup {
            clear,
            open: words(open),
            fine: words(fine),
        }
    }

    #[test]
    fn dug_out_needs_the_same_thing_found_in_order_later() {
        if cut(Cut::PcChores) {
            return;
        }
        let (mut settings, mut notes) = store();
        let has = |s: &SettingsStore, f| s.get().buddy.feats.contains(&f);
        checked(
            &checkup(false, &["Disk C:"], &[]),
            &mut settings,
            &mut notes,
            "2027-01-01",
        );
        // Not read the next time: neither sorted out nor forgotten.
        checked(
            &checkup(false, &[], &["Windows Update"]),
            &mut settings,
            &mut notes,
            "2027-01-02",
        );
        assert!(!has(&settings, Feat::DugOut));
        assert_eq!(settings.get().buddy.pc_open, ["Disk C:"]);
        checked(
            &checkup(true, &[], &["Disk C:"]),
            &mut settings,
            &mut notes,
            "2027-01-03",
        );
        assert!(has(&settings, Feat::DugOut) && has(&settings, Feat::ClearSkies));
        assert!(settings.get().buddy.pc_open.is_empty());
    }

    #[test]
    fn months_add_up_with_gaps_and_stop_when_earned() {
        if cut(Cut::PcChores) {
            return;
        }
        let (mut settings, mut notes) = store();
        for day in ["2027-01-01", "2027-01-20", "2027-03-05", "2027-07-09"] {
            checked(&checkup(true, &[], &[]), &mut settings, &mut notes, day);
        }
        let save = &settings.get().buddy;
        assert!(save.feats.contains(&Feat::CalmWinter) && !save.feats.contains(&Feat::Lookout));
        assert_eq!(progress(Feat::Lookout, save), Some((3, 4)));
        for day in ["2027-08-01", "2027-09-01"] {
            checked(&checkup(false, &[], &[]), &mut settings, &mut notes, day);
        }
        let save = &settings.get().buddy;
        assert!(save.feats.contains(&Feat::Lookout));
        assert_eq!((save.checked_months.len(), save.clear_months.len()), (4, 3));
    }

    #[test]
    fn a_check_or_repair_from_before_counts() {
        if cut(Cut::PcChores) {
            return;
        }
        let (mut settings, mut notes) = store();
        did(
            &Deed::Tool(Tool::Repair),
            &mut settings,
            &mut notes,
            "2027-01-01",
        );
        achieve(&[], &mut settings, &mut notes);
        let feats = &settings.get().buddy.feats;
        assert!(feats.contains(&Feat::MendedNet) && !feats.contains(&Feat::WeatherReport));
    }

    #[test]
    fn chores_win_nothing_while_cut_and_what_was_won_stays() {
        if !cut(Cut::PcChores) {
            return;
        }
        let (mut settings, mut notes) = store();
        settings.update(|s| s.buddy.feats = vec![Feat::Handy]);
        for tool in [Tool::CheckPc, Tool::Repair, Tool::Send] {
            assert_eq!(
                did(&Deed::Tool(tool), &mut settings, &mut notes, "2027-01-01"),
                0
            );
        }
        checked(
            &checkup(true, &[], &[]),
            &mut settings,
            &mut notes,
            "2027-01-01",
        );
        let feats = &settings.get().buddy.feats;
        assert_eq!(*feats, [Feat::Handy]);
        let shown: Vec<Feat> = crate::shell::buddy::feats_shown(feats)
            .filter(|f| super::super::unlocks::pc_chore(*f))
            .collect();
        assert_eq!(shown, [Feat::Handy]);
    }

    #[test]
    fn a_bonus_day_counts_once_a_week() {
        let (mut settings, mut notes) = store();
        settings.update(|s| (s.buddy.days, s.buddy.extra) = (3, 20));
        assert_eq!(stage(&settings.get().buddy), Stage::Hatchling);
        assert!(treated(&mut settings, &mut notes));
        let save = &settings.get().buddy;
        assert_eq!(
            (save.days, save.extra, stage(save)),
            (3, 30, Stage::Fledgling)
        );
        assert_eq!(notes.newest_first().count(), 1, "growing up is announced");
        // Also when another PC gave it.
        let mut there = BuddySave {
            days: 3,
            ..Default::default()
        };
        there.take(&save.keep());
        settings.update(|s| s.buddy = there);
        assert!(!treated(&mut settings, &mut notes));
        settings.update(|s| s.buddy.days = 15);
        assert!(treated(&mut settings, &mut notes));
        assert_eq!(settings.get().buddy.extra, 40);
    }

    #[test]
    fn playing_counts_after_ten_minutes_and_an_hour() {
        let (mut settings, mut notes) = store();
        let gains: Vec<u32> = (1..=70)
            .map(|_| played_a_minute(&mut settings, &mut notes, "2027-01-01"))
            .collect();
        let when: Vec<_> = gains
            .iter()
            .enumerate()
            .filter(|(_, g)| **g > 0)
            .map(|(i, g)| (i + 1, *g))
            .collect();
        assert_eq!(when, [(10, 4), (60, 3)]);
        assert_eq!(
            (settings.get().buddy.played, settings.get().buddy.days),
            (70, 1)
        );
    }

    #[test]
    fn hats_come_with_achievements_once() {
        let (mut settings, mut notes) = store();
        // From before achievements: nothing is announced again.
        settings.update(|s| s.buddy.hats = vec![Hat::Toque]);
        achieve(&[], &mut settings, &mut notes);
        assert_eq!(settings.get().buddy.feats, [Feat::Unpacked]);
        assert_eq!(notes.newest_first().count(), 0);
        settings.update(|s| s.buddy.best = 1000);
        for _ in 0..3 {
            achieve(&[Feat::NightWatch], &mut settings, &mut notes);
        }
        assert_eq!(
            settings.get().buddy.hats,
            [Hat::Toque, Hat::Goggles, Hat::Lantern]
        );
        assert_eq!(notes.newest_first().count(), 2);
        achieve(&[Feat::FullIgloo], &mut settings, &mut notes);
        assert!(
            settings.get().buddy.feats.contains(&Feat::Wardrobe),
            "the fourth hat brings one more"
        );
    }

    #[test]
    fn the_first_hat_goes_on_by_itself() {
        let (mut settings, mut notes) = store();
        achieve(&[Feat::NightWatch], &mut settings, &mut notes);
        achieve(&[Feat::Unpacked], &mut settings, &mut notes);
        assert_eq!(settings.get().buddy.wearing, Some(Hat::Lantern));
    }

    #[test]
    fn moments_are_told_once_and_one_a_day() {
        let (mut settings, mut notes) = store();
        settings.update(|s| s.buddy.days = 39);
        assert_eq!(next_moment(&mut settings, &mut notes, "2027-03-01"), None);
        // Already past three when this comes.
        settings.update(|s| s.buddy.days = 140);
        assert_eq!(
            next_moment(&mut settings, &mut notes, "2027-03-01"),
            Some(Moment::Snowball)
        );
        assert_eq!(next_moment(&mut settings, &mut notes, "2027-03-01"), None);
        assert_eq!(
            next_moment(&mut settings, &mut notes, "2027-03-02"),
            Some(Moment::Stargazer)
        );
        assert_eq!(
            next_moment(&mut settings, &mut notes, "2027-03-03"),
            Some(Moment::SnowAngel)
        );
        assert_eq!(next_moment(&mut settings, &mut notes, "2027-03-04"), None);
        let save = &settings.get().buddy;
        assert_eq!(save.moments_told, ["snowball", "stargazer", "snow_angel"]);
        assert_eq!(save.moment_days, [140, 140, 140]);
        assert!(save
            .memories
            .moments
            .iter()
            .any(|m| m.kind == "moment" && m.detail == "snowball" && m.day == "2027-03-01"));
        let first = notes.newest_first().last().unwrap();
        assert_eq!(first.title, "Biscuit picked something up: Snowball season");
        assert_eq!(notes.newest_first().count(), 3);
        // A stage set by hand is at least its points.
        let grown = BuddySave {
            made: banada_core::buddy::Made {
                stage: Some(Stage::Grown),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(total(&grown), 300);
    }

    #[test]
    fn a_full_day_can_reach_the_limit_without_playing() {
        let (settings, _) = store();
        let sum: u32 = helps(&settings.get().buddy)
            .iter()
            .skip(1)
            .map(|h| h.points * h.of.max(1) as u32)
            .sum();
        assert!(sum >= EXTRA_A_DAY);
    }
}
