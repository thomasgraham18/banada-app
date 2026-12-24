//! The friends as Home's village shows them (`super::village` draws them): who
//! they are, what they are doing, what use-once things they got, and the card
//! a click opens (`super::profile`). Also the Snow Run board, from the same
//! cards.
//!
//! Who opted in has more: a line under the buddy about the pack they just
//! installed or updated, and their PC in the card that opens on a click.
//! "You" shows exactly what friends get. A friend's card also sends the
//! player's buddy over, with a treat if wanted.

use banada_core::{
    buddy::{growth, Card, Doing, Feat, Friend, NightBest, Stage, Standing, DAY_POINTS},
    pc_card::{PackNews, PcCard},
    song::Song,
    village::{clean_spot, Decor, Once},
    visit::Treat,
};
use banada_ui::{self as kit, buddy::Dressed, buddy3d, text_strong};
use eframe::egui::{self, vec2, Rect, RichText, Sense, Stroke};

use crate::{
    games::save::IglooSave,
    services::{
        friends::{self, Sent},
        settings::Settings,
    },
    shell::{
        games::room::{at_table, talk::Shown},
        snow_run::metres,
        Page,
    },
};

use super::profile;
use crate::games::village::VillageSave;
use crate::services::cuts::{cut, Cut};
use crate::services::village::Site;

/// How many the Snow Run board shows.
const BOARD: usize = 5;

/// Is a friend here right now? The Home igloo wakes up for one.
pub fn anyone_here(others: &[Friend]) -> bool {
    others.iter().any(|f| f.here)
}

/// "Sam", or what a friend without a name is called.
pub fn owner(f: &Friend) -> &str {
    if f.owner.is_empty() {
        "A friend"
    } else {
        &f.owner
    }
}

/// What it takes to send the player's buddy to a friend.
pub struct Outing<'a> {
    /// The player's buddy.
    pub name: &'a str,
    /// Appear Offline: it stays home.
    pub hidden: bool,
    pub how: &'a dyn Fn(&str) -> Option<Sent>,
    /// What there is to buy a treat with.
    pub shells: u32,
    /// Treats that can still go this week.
    pub treats_left: usize,
}

/// The player as friends get them.
pub struct You {
    /// Their key in the lineup.
    key: String,
    card: Card,
    standing: Standing,
    pub(super) pc: Option<PcCard>,
    news: Option<PackNews>,
    song: Option<Song>,
    /// Minutes played and fish caught, for your own card.
    pub(super) played: u32,
    pub(super) fish: u32,
    /// What is switched on (`pc` is `None` for a moment after starting).
    pub(super) shares_pc: bool,
    pub(super) shares_news: bool,
    pub(super) shares_song: bool,
    pub(super) offline: bool,
}

/// What goes out about the player, worked out the way it is sent. `None`
/// while friends get no card at all. `rides`: what the site has of Polar
/// Pulse from the player's other PCs.
pub fn you(
    settings: &Settings,
    igloo: &IglooSave,
    rides: &[NightBest],
    pc: impl FnOnce() -> Option<PcCard>,
    song: Option<Song>,
    now: u64,
) -> Option<You> {
    let mut post = super::post(settings, None);
    friends::share(&mut post, settings, pc, song, now);
    let mut card = post.card?;
    card.pulse = igloo.pulse_bests();
    NightBest::merge(&mut card.pulse, rides);
    Some(You {
        key: super::key(settings),
        card,
        standing: crate::games::levels::standing(igloo),
        played: settings.buddy.played,
        fish: settings.buddy.fish,
        pc: post.pc,
        news: post.news,
        song: post.song,
        shares_pc: settings.share_pc_card,
        shares_news: settings.share_pack_activity,
        shares_song: settings.share_song,
        offline: post.appear_offline,
    })
}

impl You {
    pub(super) fn standing(&self) -> Standing {
        self.standing
    }
}

pub(super) struct Place<'a> {
    /// The friend's key; empty for the player.
    pub(super) key: &'a str,
    pub(super) owner: &'a str,
    pub(super) card: &'a Card,
    pub(super) here: bool,
    pub(super) status: Option<Doing>,
    /// Sitting at Igloo 21's friends' table.
    pub(super) at_table: bool,
    /// Sitting at Hold'em's.
    pub(super) at_holdem: bool,
    /// Their level, beside the name. Friends only.
    pub(super) standing: Option<Standing>,
    /// Holds Hold'em's Lucky Tusk.
    pub(super) tusk: bool,
    /// The line for the table they sit at (`at`, any game).
    pub(super) at: Option<&'static str>,
    /// Their trophies, newest first.
    pub(super) holds: &'a [String],
    /// A ruling of Thaw & Order is about them today.
    pub(super) court: bool,
    pub(super) pc: Option<&'a PcCard>,
    /// Only while it is fresh.
    pub(super) news: Option<&'a PackNews>,
    pub(super) song: Option<&'a Song>,
    /// Their Banada can take a treat.
    pub(super) treats: bool,
    /// Best at yesterday's hands of the day.
    pub(super) crown: bool,
    /// With `crown`: Game Night's.
    pub(super) star: bool,
    /// What is out at their spot.
    pub(super) spot: Vec<Decor>,
    /// Their sky lantern is up, or their buddy holds a sparkler.
    pub(super) lantern: bool,
    pub(super) sparkler: bool,
    /// Whose cocoa is by their door, by buddy name.
    pub(super) cocoa: Vec<String>,
}

impl Place<'_> {
    /// Their level as it is shown; `standing` is the real one, to rank by.
    pub(super) fn shown(&self) -> Option<Standing> {
        self.card.shown(self.standing)
    }

    /// The line under its name.
    pub(super) fn doing(&self) -> Option<&'static str> {
        match () {
            _ if self.at.is_some() => self.at,
            _ if self.at_table => Some("At the Igloo 21 table"),
            _ if self.at_holdem => Some("At the Hold'em table"),
            _ => self.status.map(Doing::label),
        }
    }

    pub(super) fn dressed(&self) -> Dressed {
        Dressed {
            crown: self.crown,
            star: self.star,
            ..Dressed::from_card(self.card)
        }
    }
}

/// The words of a spot as things, only what can be.
fn things(words: &[String]) -> Vec<Decor> {
    clean_spot(words.to_vec())
        .iter()
        .filter_map(|w| Decor::ALL.iter().find(|d| d.word() == w).copied())
        .collect()
}

/// Who gets what of the use-once things out. `keys`: each place's lineup key,
/// the player's own for "You"; `names`: the buddies' names. A round of cocoa
/// is for everyone but its sender.
fn hand_out(places: &mut [Place], keys: &[&str], names: &[&str], site: &Site) {
    for out in site.out() {
        let Some(from) = keys.iter().position(|k| *k == out.by) else {
            continue;
        };
        match out.thing {
            Once::SkyLantern => places[from].lantern = true,
            Once::Sparkler => places[from].sparkler = true,
            Once::Cocoa => {
                for (_, place) in places.iter_mut().enumerate().filter(|(i, _)| *i != from) {
                    let name = names[from].to_owned();
                    if !place.cocoa.contains(&name) {
                        place.cocoa.push(name);
                    }
                }
            }
            Once::Firework => {}
        }
    }
}

/// "Cocoa from Biscuit", or from several.
pub(super) fn cocoa_line(from: &[String]) -> Option<String> {
    let (last, rest) = from.split_last()?;
    Some(if rest.is_empty() {
        format!("Cocoa from {last}")
    } else {
        format!("Cocoa from {} and {last}", rest.join(", "))
    })
}

/// The player's own place. `crowns`: the hands' crown, the Lucky Tusk and
/// Game Night's.
pub(super) fn own_place<'a>(
    y: &'a You,
    save: &VillageSave,
    talk: &'a Shown,
    crowns: (bool, bool, bool),
) -> Place<'a> {
    let (crown, tusk, star) = crowns;
    Place {
        key: "",
        owner: "You",
        card: &y.card,
        here: true,
        status: None,
        at_table: false,
        at_holdem: false,
        standing: Some(y.standing),
        tusk,
        pc: y.pc.as_ref(),
        news: y.news.as_ref(),
        treats: false,
        song: y.song.as_ref(),
        spot: save.for_friends(),
        lantern: false,
        sparkler: false,
        cocoa: Vec::new(),
        crown: crown || star,
        star,
        at: None,
        holds: &talk.holds,
        court: talk.court.iter().any(String::is_empty),
    }
}

/// A friend's place. `court`: a ruling is about them today.
pub(super) fn of_friend(f: &Friend, court: bool, now: u64) -> Place<'_> {
    Place {
        key: &f.key,
        owner: owner(f),
        card: &f.card,
        here: f.here,
        status: f.status,
        at_table: f.at_table && f.here,
        at_holdem: f.at_holdem && f.here,
        tusk: f.tusk,
        standing: f.standing,
        at: f.at.as_deref().filter(|_| f.here).map(at_table),
        holds: &f.holds,
        court,
        pc: f.pc.as_ref().filter(|_| !cut(Cut::PcCard)),
        news: f
            .news
            .as_ref()
            .filter(|n| n.fresh(now) && !cut(Cut::PackActivity)),
        song: f.song.as_ref().filter(|_| f.here),
        treats: f.treats,
        spot: things(&f.spot),
        lantern: false,
        sparkler: false,
        cocoa: Vec::new(),
        crown: f.crown || f.night_crown,
        star: f.night_crown,
    }
}

/// Everyone in the village, the player first (with an empty key), with the
/// use-once things out handed to them. `crowns`: the player's crown, Hold'em's
/// tusk and Game Night's crown.
#[allow(clippy::too_many_arguments)]
pub(super) fn people<'a>(
    mine: Option<&'a You>,
    others: &'a [Friend],
    save: &VillageSave,
    site: &Site,
    (crown, tusk, star): (bool, bool, bool),
    talk: &'a Shown,
    now: u64,
) -> Vec<Place<'a>> {
    let me = mine.map(|y| own_place(y, save, talk, (crown, tusk, star)));
    let theirs = others
        .iter()
        .map(|f| of_friend(f, talk.court.contains(&f.key), now));
    let mut places: Vec<Place> = me.into_iter().chain(theirs).collect();
    let keys: Vec<&str> = mine
        .map(|y| y.key.as_str())
        .into_iter()
        .chain(others.iter().map(|f| f.key.as_str()))
        .collect();
    let names: Vec<&str> = mine
        .map(|y| y.card.name.as_str())
        .into_iter()
        .chain(others.iter().map(|f| f.card.name.as_str()))
        .collect();
    hand_out(&mut places, &keys, &names, site);
    places
}

/// The whole card over the page. `clicked`: whose was asked for just now (a
/// key). Returns the key of the friend the player sends their buddy to, and
/// the treat to go with it.
pub(super) fn cards(
    ui: &egui::Ui,
    places: &[Place],
    mine: Option<&You>,
    clicked: Option<String>,
    moves: bool,
    outing: &Outing,
) -> Option<(String, Option<Treat>)> {
    // Whose card is open.
    let id = egui::Id::unique("friend-card");
    let open: Option<String> = clicked.or_else(|| ui.data(|d| d.get_temp(id)));
    let mut send = None;
    let shown = open
        .as_deref()
        .and_then(|key| places.iter().find(|p| p.key == key));
    let keep = shown.is_some_and(|place| {
        let people: Vec<(Option<Standing>, u32)> =
            places.iter().map(|p| (p.standing, p.card.best)).collect();
        let me = places
            .iter()
            .position(|p| p.key == place.key)
            .unwrap_or_default();
        let tags = profile::best_in_group(&people, me);
        let (keep, sent) = profile::card(
            ui.ctx(),
            place,
            mine.filter(|_| place.key.is_empty()),
            &tags,
            moves,
            outing,
        );
        send = sent.map(|treat| (place.key.to_owned(), treat));
        keep
    });
    if !keep {
        profile::forget(ui.ctx());
    }
    ui.data_mut(|d| match open.filter(|_| keep) {
        Some(key) => {
            d.insert_temp(id, key);
        }
        None => {
            d.remove::<String>(id);
        }
    });
    send
}

/// Whose, where there is little room. A friend who goes by someone else's
/// name comes as "Name (@username)": the username tells them apart.
pub(super) fn told_apart(owner: &str) -> String {
    owner.rsplit_once(" (@").map_or_else(
        || owner.to_owned(),
        |(_, user)| format!("@{}", user.trim_end_matches(')')),
    )
}

/// The small "in court" mark: a judge's gavel on its block.
pub(super) fn gavel(painter: &egui::Painter, foot: egui::Pos2, height: f32) {
    let at = |x: f32, y: f32| foot + vec2((x - 0.5) * height, (y - 1.0) * height);
    let color = kit::pal::amber();
    for path in [
        [
            (0.15, 0.3),
            (0.45, 0.05),
            (0.7, 0.35),
            (0.4, 0.6),
            (0.15, 0.3),
        ]
        .as_slice(),
        &[(0.55, 0.48), (0.95, 0.85)],
        &[
            (0.05, 1.0),
            (0.55, 1.0),
            (0.55, 0.85),
            (0.05, 0.85),
            (0.05, 1.0),
        ],
    ] {
        kit::paint::neon_line(
            painter,
            path.iter().map(|&(x, y)| at(x, y)).collect(),
            1.2,
            color,
        );
    }
}

/// A music note around `middle`, drawn: the fonts have none.
pub(super) fn note(painter: &egui::Painter, middle: egui::Pos2, color: egui::Color32) {
    let head = middle + vec2(-1.0, 3.5);
    let top = head + vec2(2.5, -9.0);
    let line = Stroke::new(1.4, color);
    painter.circle_filled(head, 2.7, color);
    painter.line_segment([head + vec2(2.0, 0.0), top], line);
    painter.line_segment([top, top + vec2(3.5, 2.5)], line);
}

/// How far along a buddy is.
pub(super) fn progress(ui: &mut egui::Ui, place: &Place, d: &Dressed) {
    ui.set_max_width(260.0);
    let b = d.buddy;
    ui.label(
        RichText::new(&place.card.name)
            .font(text_strong(15.0))
            .color(kit::pal::warm_white()),
    );
    ui.label(
        RichText::new(format!(
            "{} · {}",
            d.animal(),
            b.temper.label().to_lowercase()
        ))
        .color(kit::pal::muted()),
    );
    for line in facts(place.card, d) {
        ui.label(RichText::new(line).color(kit::pal::text()));
    }
    if place.owner != "You" {
        let (words, color) = if place.here {
            ("Online right now", kit::pal::mint())
        } else {
            ("Not online right now", kit::pal::muted())
        };
        ui.label(RichText::new(words).color(color));
    }
}

/// Days until this stage for a buddy that does nothing but be there.
pub fn days_until(next: Stage, days: u32, points: u32) -> usize {
    let by_points = next
        .from_points()
        .saturating_sub(points)
        .div_ceil(DAY_POINTS);
    by_points.max(next.least_days().saturating_sub(days)) as usize
}

fn facts(card: &Card, d: &Dressed) -> Vec<String> {
    let mut lines = vec![format!("{} · day {}", d.age_name(), card.days.max(1))];
    if let Some(next) = d.stage.next().filter(|_| !d.night) {
        lines.push(format!(
            "{} in {} or sooner",
            d.stage_name(next),
            kit::plural(
                days_until(next, card.days, growth(card.days, card.extra)),
                "day"
            )
        ));
    }
    if !card.feats.is_empty() {
        let won: Vec<Feat> = Feat::ALL
            .iter()
            .copied()
            .filter(|f| card.feats.iter().any(|w| w == f.word()))
            .collect();
        lines.push(format!(
            "{} of {} achievements",
            card.feats.len(),
            super::feats_shown(&won).count()
        ));
    }
    if let Some(hat) = d.hat {
        lines.push(format!("Wearing its {}", hat.label().to_lowercase()));
    }
    if card.best > 0 && !super::shelved_page(Page::SnowRun) {
        lines.push(format!("Best Snow Run: {}", metres(card.best)));
    }
    lines
}

/// The Snow Run board: the best few, and the player whatever their place.
/// Each: whose, their buddy, metres.
pub fn board(mine: Dressed, best: u32, others: &[Friend]) -> Vec<(String, Dressed, u32)> {
    ranked(mine, best, others, |f| f.card.best)
}

/// Polar Pulse's board for one Night, the same way.
pub fn pulse_board(
    mine: Dressed,
    best: NightBest,
    night: usize,
    others: &[Friend],
) -> Vec<(String, Dressed, NightBest)> {
    ranked(mine, best, others, |f| {
        f.card.pulse.get(night).copied().unwrap_or_default()
    })
}

/// The best few of those who have a score, and always the player.
fn ranked<S: Copy + Ord + Default>(
    mine: Dressed,
    best: S,
    others: &[Friend],
    score: impl Fn(&Friend) -> S,
) -> Vec<(String, Dressed, S)> {
    let mut rows: Vec<_> = others
        .iter()
        .filter(|f| score(f) > S::default())
        .map(|f| (told_apart(owner(f)), Dressed::from_card(&f.card), score(f)))
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.2));
    // Ahead of whoever has the same.
    let place = rows.iter().position(|r| r.2 <= best).unwrap_or(rows.len());
    rows.insert(place, ("You".to_owned(), mine, best));
    if place >= BOARD {
        rows.swap(BOARD - 1, place);
    }
    rows.truncate(BOARD);
    rows
}

/// How much of a board's line is left for the name.
fn name_room(width: f32, score: f32, left_of_score: f32) -> f32 {
    width - 46.0 - score - 12.0 - left_of_score
}

/// One line of a board: the buddy, whose it is, and the score on the right.
/// `left_of_score` is kept free for what a board draws there itself.
/// Returns the line and how wide the score is.
pub fn board_row(
    ui: &mut egui::Ui,
    width: f32,
    name: &str,
    buddy: &Dressed,
    score: &str,
    left_of_score: f32,
    color: egui::Color32,
) -> (Rect, f32) {
    let (row, _) = ui.allocate_exact_size(vec2(width, 50.0), Sense::hover());
    let painter = ui.painter();
    buddy3d::paint_head(
        painter,
        buddy,
        Rect::from_center_size(row.left_center() + vec2(17.0, 0.0), vec2(34.0, 34.0)),
        1.0,
    );
    let words = painter.layout_job(kit::spaced_job(
        &score.to_uppercase(),
        kit::mono(12.0),
        color,
        0.14,
    ));
    let size = words.size();
    let room = name_room(row.width(), size.x, left_of_score);
    kit::paint::text_elided(
        painter,
        row.left_center() + vec2(46.0, 0.0),
        name,
        kit::text_medium(15.0),
        kit::pal::text(),
        room,
    );
    painter.galley(
        row.right_center() - vec2(size.x, size.y / 2.0),
        words,
        color,
    );
    painter.hline(
        row.x_range(),
        row.bottom() - 0.5,
        Stroke::new(1.0, kit::look().line),
    );
    (row, size.x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::Buddy;

    fn friend(owner: &str, best: u32) -> Friend {
        let card = Card {
            name: "Pixel".into(),
            buddy: Buddy::of(owner),
            days: 31,
            hat: Some("toque".into()),
            best,
            extra: 45,
            feats: vec!["unpacked".into()],
            grown: None,
            night: None,
            worn: None,
            pulse: vec![],
        };
        Friend {
            key: owner.into(),
            owner: owner.into(),
            card,
            here: false,
            treats: false,
            status: None,
            pc: None,
            news: None,
            song: None,
            jam: None,
            crown: false,
            spot: vec![],
            at_table: false,
            at_holdem: false,
            tusk: false,
            night_crown: false,
            standing: None,
            holds: vec![],
            at: None,
        }
    }

    #[test]
    fn a_shared_name_is_told_apart_under_the_buddy() {
        assert_eq!(told_apart("Sam"), "Sam");
        assert_eq!(told_apart("Sam (@mallory)"), "@mallory");
        assert_eq!(told_apart("Sam (@sam) (@eve)"), "@eve");
    }

    #[test]
    fn a_narrow_board_still_has_room_for_names() {
        // Snow Run's column in the smallest window.
        assert!(name_room(177.0, 61.0, 0.0) >= 55.0);
        // Polar Pulse keeps room for its pearls.
        assert_eq!(name_room(480.0, 61.0, 64.0), 297.0);
    }

    #[test]
    fn the_pulse_board_is_per_night() {
        let ride = |percent| NightBest {
            aurora: false,
            percent,
            pearls: 0,
        };
        let mut sam = friend("Sam", 0);
        sam.card.pulse = vec![ride(100), ride(40)];
        let mut jo = friend("Jo", 0);
        jo.card.pulse = vec![ride(60)];
        let names = |night, mine| {
            pulse_board(
                Dressed::plain(Buddy::of("me")),
                ride(mine),
                night,
                &[jo.clone(), sam.clone()],
            )
            .into_iter()
            .map(|r| r.0)
            .collect::<Vec<_>>()
        };
        assert_eq!(names(0, 80), ["Sam", "You", "Jo"]);
        // Only those who rode that Night, and the player even without a try.
        assert_eq!(names(1, 0), ["Sam", "You"]);
        assert_eq!(names(2, 0), ["You"]);
    }

    #[test]
    fn the_board_has_the_best_and_always_you() {
        let me = Dressed::plain(Buddy::of("me"));
        let names = |best, others: &[Friend]| {
            board(me, best, others)
                .into_iter()
                .map(|r| r.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(0, &[]), ["You"]);
        assert_eq!(
            names(
                1412,
                &[friend("Jo", 866), friend("Sam", 1980), friend("", 0)]
            ),
            ["Sam", "You", "Jo"]
        );
        let many: Vec<_> = (1..=7).map(|i| friend(&format!("F{i}"), i * 100)).collect();
        assert_eq!(names(50, &many), ["F7", "F6", "F5", "F4", "You"]);
        assert_eq!(names(700, &many), ["You", "F7", "F6", "F5", "F4"]);
    }

    #[test]
    fn the_igloo_wakes_for_a_friend_who_is_here() {
        assert!(!anyone_here(&[]));
        let mut friends = [friend("Jo", 0), friend("Sam", 0)];
        assert!(!anyone_here(&friends), "in the lineup, but away");
        friends[1].here = true;
        assert!(anyone_here(&friends));
    }

    #[test]
    fn use_once_things_go_to_the_right_places() {
        use crate::services::village::Site;
        use banada_core::village::Out;
        let card = friend("Sam", 0).card;
        let place = |key: &'static str| Place {
            key,
            owner: "x",
            card: &card,
            here: true,
            status: None,
            at_table: false,
            at_holdem: false,
            standing: None,
            tusk: false,
            at: None,
            holds: &[],
            court: false,
            pc: None,
            news: None,
            treats: false,
            song: None,
            spot: vec![],
            lantern: false,
            sparkler: false,
            cocoa: vec![],
            crown: false,
            star: false,
        };
        let mut places = [place(""), place("sam"), place("jo")];
        let out = |thing, by: &str, left| Out {
            id: "p".into(),
            thing,
            by: by.into(),
            left,
        };
        let news = banada_core::village::News {
            out: vec![
                out(Once::SkyLantern, "me", 9),
                out(Once::Sparkler, "sam", 9),
                out(Once::Cocoa, "jo", 9),
                out(Once::Cocoa, "me", 9),
                out(Once::Sparkler, "jo", 0),
                out(Once::Cocoa, "nobody", 9),
            ],
            ..Default::default()
        };
        hand_out(
            &mut places,
            &["me", "sam", "jo"],
            &["Biscuit", "Pixel", "Moose"],
            &Site::of(Some(news)),
        );
        assert_eq!(
            places.each_ref().map(|p| (p.lantern, p.sparkler)),
            [(true, false), (false, true), (false, false)]
        );
        assert_eq!(
            places.each_ref().map(|p| cocoa_line(&p.cocoa)),
            [
                Some("Cocoa from Moose".into()),
                Some("Cocoa from Moose and Biscuit".into()),
                Some("Cocoa from Biscuit".into()),
            ]
        );
    }

    #[test]
    fn you_are_shown_as_friends_get_you() {
        let mut settings = Settings {
            install_id: "0".repeat(32),
            ..Settings::default()
        };
        settings.buddy.name = "Pixel".into();
        settings.pack_news = Some(PackNews {
            pack: "SMP".into(),
            version: "2".into(),
            verb: banada_core::pc_card::Verb::Updated,
            t: 100,
        });
        let pc = || Some(PcCard::default());
        let igloo = IglooSave::default();
        let off = you(&settings, &igloo, &[], pc, None, 200).expect("a buddy");
        assert_eq!(
            (off.pc, off.news, off.shares_pc, off.shares_news),
            (None, None, false, false)
        );
        (settings.share_pc_card, settings.share_pack_activity) = (true, true);
        let rides = [NightBest {
            aurora: false,
            percent: 40,
            pearls: 0,
        }];
        let on = you(&settings, &igloo, &rides, pc, None, 200).expect("a buddy");
        assert_eq!(
            (on.pc, on.news),
            (
                pc().filter(|_| !cut(Cut::PcCard)),
                settings
                    .pack_news
                    .clone()
                    .filter(|_| !cut(Cut::PackActivity))
            )
        );
        assert_eq!((on.standing.level, on.card.pulse[0].percent), (1, 40));
        settings.skip_usage_id = true;
        assert!(you(&settings, &igloo, &[], pc, None, 200).is_none());
    }

    #[test]
    fn progress_in_plain_words() {
        let f = friend("Sam", 1980);
        let d = Dressed::from_card(&f.card);
        let [grown, elder] = [Stage::Grown, Stage::Elder].map(|s| s.name(d.buddy.species));
        assert_eq!(
            facts(&f.card, &d),
            [
                &format!("{grown} · day 31"),
                &format!("{elder} in 149 days or sooner"),
                &format!(
                    "1 of {} achievements",
                    super::super::feats_shown(&[]).count()
                ),
                "Wearing its toque"
            ]
        );
    }
}
