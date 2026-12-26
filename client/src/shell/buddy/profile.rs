//! The player card: one card for your own buddy and for a friend's, from
//! anywhere. What it says (`CardData`), its foot, what comes back when it is
//! pressed (`Pressed`), and `card`, the same as the modal that opens from Home,
//! the boards and the tables. A part with nothing in it is left out, so an
//! older Banada leaves no holes. How it looks is `face.rs`.

use banada_core::{
    buddy::{Feat, Stage, Standing},
    ranks::{self, Branch},
    shells::Shells,
    visit::Treat,
};
use banada_ui::{
    self as kit,
    buddy::{Dressed, Hat},
    fit::Fit,
    sprite::Play,
};
use eframe::egui::{self, vec2, Painter, Pos2, Rect, Sense};

use super::{
    face,
    lineup::{cocoa_line, Outing, Place, You},
    shelved_page,
};
use crate::{
    games::{self, save::IglooSave, visits},
    services::{friends::Sent, settings::Settings},
    shell::Page,
};

/// Everything a card says about one buddy.
pub(in crate::shell) struct CardData {
    /// Whose: what it remembers while open goes by this. Empty: yours.
    pub key: String,
    pub name: String,
    pub dressed: Dressed,
    /// "Sam's grown fox. Nosy by nature."
    pub line: String,
    /// Online or not, and what they do. Friends only.
    pub online: Option<(bool, String)>,
    /// Their level; `None` from an older Banada.
    pub standing: Option<Standing>,
    /// How long you have had it.
    pub days: u32,
    /// Yours only: how long you played, "260 h".
    pub played: Option<String>,
    /// Their trophies, newest first, and Hold'em's Lucky Tusk.
    pub holds: Vec<String>,
    pub tusk: bool,
    /// Song, news, cocoa, court: a line each.
    pub lately: Vec<String>,
    /// What they lead the group in.
    pub tags: Vec<&'static str>,
    pub feats: Vec<Feat>,
    /// Yours only: every digit of your shells.
    pub shells: Option<Shells>,
    /// Yours only: what only you can change or see.
    pub mine: Option<Mine>,
}

/// What is only on your own card.
pub(in crate::shell) struct Mine {
    pub hats: Vec<Hat>,
    pub wearing: Option<Hat>,
    /// Too young for hats.
    pub young: bool,
    /// Asked to be quiet.
    pub quiet: bool,
    pub asleep: bool,
    /// What it is saying.
    pub said: Option<String>,
    /// How you met, from the questions at the start.
    pub met: Option<[(String, &'static str); 4]>,
}

impl Mine {
    pub fn of(settings: &Settings) -> Mine {
        let save = &settings.buddy;
        let dressed = super::of(settings);
        Mine {
            hats: save.hats.clone(),
            wearing: dressed.hat,
            young: dressed.stage <= Stage::Hatchling,
            quiet: save.memories.quiet,
            asleep: false,
            said: None,
            met: save.met.as_ref().and_then(|m| m.answers.as_ref()).map(banada_core::quiz::Answers::how_we_met),
        }
    }
}

/// What stands at the foot of the card.
pub(in crate::shell) enum Foot {
    None,
    /// Yours: Level up and buying many.
    Own(OwnFoot),
    /// A friend's: send your buddy over.
    Friend(SendFoot),
}

pub(in crate::shell) struct OwnFoot {
    /// The level the button buys.
    #[cfg_attr(not(test), allow(dead_code))]
    pub level: u32,
    /// Its price; `None`: at the top.
    pub price: Option<Shells>,
    pub affordable: bool,
    /// How many the purse buys at once, and what they cost together.
    pub most: u32,
    pub most_price: Shells,
    /// With too few shells to buy two: how many the dimmed "Buy" key stands
    /// for, ten or what is left up to the top, and their price.
    pub short: Option<(u32, Shells)>,
    /// What that leaves, when it takes more than half: ask first.
    pub leaves: Option<Shells>,
    pub prestige_ready: bool,
    /// "First Lieutenant at 25".
    pub next_rank: Option<String>,
}

/// The levels the dimmed "Buy" key names, as drawn.
const BUY_SHOWN: u32 = 10;

impl OwnFoot {
    pub fn of(save: &IglooSave, species: banada_core::buddy::Species) -> OwnFoot {
        use games::levels as rules;
        let standing = rules::standing(save);
        let price = rules::next_price(save);
        let most = rules::most(save);
        let most_price = rules::price_for(save, most).unwrap_or_default();
        let to_go = if save.rank.is_master() { BUY_SHOWN } else { rules::TOP.saturating_sub(save.rank.level()).min(BUY_SHOWN) };
        let short = (most <= 1 && to_go > 1).then(|| rules::price_for(save, to_go).map(|p| (to_go, p))).flatten();
        let next_rank = Branch::of(species).next(ranks::level_of(&standing)).filter(|_| !save.rank.is_master()).map(|(name, at)| format!("{name} at {at}"));
        OwnFoot {
            level: if save.rank.is_master() { save.rank.master + 1 } else { save.rank.level() + 1 },
            price,
            affordable: price.is_some_and(|p| save.shells >= p),
            most,
            most_price,
            short,
            leaves: rules::left_after_most(save),
            prestige_ready: rules::can_prestige(save),
            next_rank,
        }
    }
}

pub(in crate::shell) struct SendFoot {
    /// The send button: its accessible name, whether it can be pressed, and
    /// how it went.
    pub send: (String, bool, Option<&'static str>),
    /// Your buddy's name.
    pub mine: String,
    /// Whether their Banada can take a treat.
    pub takes: bool,
    /// The sardine and salmon buttons; `None`: a treat can't go now.
    pub treats: Option<[(Treat, String, bool); 2]>,
    pub treats_left: usize,
}

impl SendFoot {
    pub fn of(outing: &Outing, key: &str, takes: bool) -> SendFoot {
        let send = button(outing.name, outing.hidden, (outing.how)(key));
        let treats = treat_buttons(outing, takes, send.1);
        SendFoot { send, mine: outing.name.to_owned(), takes, treats, treats_left: outing.treats_left }
    }
}

/// What was pressed on a card.
#[derive(Clone, PartialEq, Debug)]
pub(in crate::shell) enum Pressed {
    LevelUp,
    BuyMost,
    /// The level itself, or "Prestige": the Levels page.
    Levels,
    /// Send your buddy over, with a treat or without.
    Send(Option<Treat>),
    Pet,
    /// Be quiet, or talk again.
    Hush(bool),
    /// Put it on, or take it off.
    Hat(Hat),
    /// A new name, already known to be fine.
    Name(String),
    /// "All about Waffles": its page.
    About,
    Close,
}

/// Paints the buddy on the card instead of `show`: standing on the point, a
/// grown one `size` points square (as `kit::buddy::paint_stage`), making the
/// move it was asked for.
pub(in crate::shell) type Buddy<'a> = &'a mut dyn FnMut(&mut egui::Ui, &Painter, &face::Stands, Option<(Play, f64)>);

/// How a card is drawn, past what it says.
#[derive(Default)]
pub(in crate::shell) struct How<'a> {
    /// Windows wants things to move.
    pub moves: bool,
    /// It lies over a page: a close button in its corner.
    pub closes: bool,
    pub buddy: Option<Buddy<'a>>,
}

/// The card closed: the next one starts afresh.
pub(super) fn forget(ctx: &egui::Context) {
    face::forget(ctx);
}

impl CardData {
    /// A place in the lineup. `you`: it is the player's own. `tags`: what
    /// they lead the group in.
    pub(super) fn of(place: &Place, you: Option<&You>, tags: &[&'static str]) -> CardData {
        let dressed = place.dressed();
        let own = you.is_some();
        let by = if own { "You" } else { place.owner };
        let mut lately = Vec::new();
        lately.extend(place.song.map(|song| song.line(by)));
        lately.extend(place.news.map(|news| news.line(by)));
        lately.extend(cocoa_line(&place.cocoa));
        if place.court {
            lately.push("In court today. See Thaw & Order.".to_owned());
        }
        let c = place.card;
        let online = (!own).then(|| {
            let words = match (place.here, place.doing()) {
                (false, _) => "Not online right now".to_owned(),
                (true, Some(doing)) => format!("Online, {}", uncapital(doing)),
                (true, None) => "Online now".to_owned(),
            };
            (place.here, words)
        });
        CardData {
            key: place.key.to_owned(),
            name: c.name.clone(),
            line: who_line(if own { "Your".to_owned() } else { format!("{}'s", place.owner) }, &dressed),
            dressed,
            online,
            standing: place.shown(),
            days: c.days,
            played: you.and_then(|you| played_words(you.played)),
            holds: place.holds.to_vec(),
            tusk: place.tusk,
            lately,
            tags: tags.to_vec(),
            feats: earned(&c.feats),
            shells: you.map(|y| y.standing().purse),
            mine: None,
        }
    }

    /// Your own card, from your settings and igloo. What the page knows
    /// besides (`holds`, `tusk`, `tags`, `lately`) starts empty.
    pub fn own(settings: &Settings, igloo: &IglooSave) -> CardData {
        let save = &settings.buddy;
        let dressed = super::of(settings);
        let real = games::levels::standing(igloo);
        let standing = save.made.worn.map_or(real, |w| w.over(real));
        CardData {
            key: String::new(),
            name: save.name.clone(),
            line: who_line("Your".to_owned(), &dressed),
            dressed,
            online: None,
            standing: Some(standing),
            days: save.days,
            played: played_words(save.played),
            holds: Vec::new(),
            tusk: false,
            lately: Vec::new(),
            tags: Vec::new(),
            feats: save.feats.clone(),
            shells: Some(igloo.shown()),
            mine: Some(Mine::of(settings)),
        }
    }
}

/// The achievements earned that this build knows.
fn earned(feats: &[String]) -> Vec<Feat> {
    Feat::ALL.iter().copied().filter(|f| feats.iter().any(|w| w == f.word())).collect()
}

fn uncapital(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map(|c| c.to_lowercase().chain(chars).collect()).unwrap_or_default()
}

/// "Sam's grown fox. Nosy by nature."
fn who_line(whose: String, d: &Dressed) -> String {
    format!("{whose} {}. {} by nature.", d.age_in_words(), d.buddy.temper.label())
}

/// "260 h" from the minutes played; `None`: not yet.
fn played_words(minutes: u32) -> Option<String> {
    match minutes {
        0 => None,
        1..60 => Some(format!("{minutes} min")),
        _ => Some(format!("{} h", kit::format::thousands(minutes / 60))),
    }
}

/// The card over the page. Returns whether it stays open, and what was
/// pressed.
pub(super) fn card(ctx: &egui::Context, data: &CardData, foot: &Foot, moves: bool) -> (bool, Option<Pressed>) {
    // Room for the shine around it.
    const SHINE: f32 = 14.0;
    const LARGEST: f32 = 1.3;
    // Escape in the name box only leaves that.
    let left_names = face::leave_names(ctx, &data.key);
    let screen = ctx.content_rect();
    // As drawn: nearly the window's height, with a little more air in a tall one.
    let air = (screen.height() * 0.05 - 20.0).max(2.0 * SHINE);
    let room = vec2(screen.width() - 2.0 * SHINE - 16.0, screen.height() - kit::TITLE_BAR_HEIGHT - air);
    let size = vec2(face::CARD.x, face::tall(data, foot));
    // As if it were the tallest, so friends' cards are all one size.
    let k = (room.x / size.x).min(room.y / face::CARD.y).min(LARGEST);
    let frame = egui::Frame::new().inner_margin(SHINE as i8);
    // In the middle of what is under the title bar.
    let id = egui::Id::unique("friend-card-window");
    let area = egui::Modal::default_area(id).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, kit::TITLE_BAR_HEIGHT / 2.0));
    let modal = egui::Modal::new(id).area(area).frame(frame).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(size * k, Sense::hover());
        ui.set_clip_rect(rect.expand(SHINE + 40.0));
        face::show(ui, Fit::new(rect.min, k), Rect::from_min_size(Pos2::ZERO, size), false, data, foot, How { moves, closes: true, buddy: None })
    });
    let close = modal.inner == Some(Pressed::Close) || modal.should_close() && !left_names;
    (!close, modal.inner)
}

/// What `me` leads in among `people` (each their standing and best Snow Run):
/// only with at least three known in it, and nobody level with them.
pub(super) fn best_in_group(people: &[(Option<Standing>, u32)], me: usize) -> Vec<&'static str> {
    fn leads<T: Ord>(values: Vec<Option<T>>, me: usize) -> bool {
        let Some(Some(mine)) = values.get(me) else { return false };
        values.iter().flatten().count() >= 3 && values.iter().enumerate().all(|(i, v)| i == me || v.as_ref().is_none_or(|v| v < mine))
    }
    let of = |f: fn(&Standing) -> (u32, u32, u32)| people.iter().map(|p| p.0.as_ref().map(f)).collect::<Vec<_>>();
    let mine = people.get(me).and_then(|p| p.0);
    let mut tags = Vec::new();
    if mine.is_some_and(|s| s.purse > Shells::ZERO) && leads(people.iter().map(|p| p.0.map(|s| s.purse)).collect(), me) {
        tags.push("Richest");
    }
    if leads(of(|s| (s.prestige, s.master, s.level)), me) {
        tags.push("Highest level");
    }
    if mine.is_some_and(|s| s.things > 0) && leads(of(|s| (s.things, 0, 0)), me) {
        tags.push("Most things");
    }
    if !shelved_page(Page::SnowRun) && leads(people.iter().map(|p| (p.1 > 0).then_some(p.1)).collect(), me) {
        tags.push("Longest Snow Run");
    }
    tags
}

/// The visit button's words, whether it can be pressed, and the line under it.
fn button(mine: &str, hidden: bool, how: Option<Sent>) -> (String, bool, Option<&'static str>) {
    let send = format!("Send {mine} to visit");
    if hidden {
        return (send, false, Some("Not while you appear offline."));
    }
    match how {
        None => (send, true, None),
        Some(Sent::Sending) => ("On the way…".to_owned(), false, None),
        Some(Sent::Ok) => ("Sent".to_owned(), false, Some("It will turn up at their door.")),
        Some(Sent::Already) => (send, false, Some("Not again until tomorrow.")),
        Some(Sent::No) => (send, false, Some("Not possible right now.")),
        Some(Sent::Unsupported) => (send, false, Some("The server can't do visits yet.")),
        Some(Sent::Failed) => (send, true, Some("The server didn't answer. Try again?")),
        Some(Sent::NoTreat) => (send, true, Some("Their Banada can't take treats yet.")),
        Some(Sent::Enough) => (send, true, Some("No more treats this week.")),
    }
}

/// The buttons that send the buddy over with a treat: the words, and whether
/// there are shells and treats left for it. `None` when a visit can't go now,
/// or their Banada can't take one.
fn treat_buttons(mine: &Outing, takes: bool, can_send: bool) -> Option<[(Treat, String, bool); 2]> {
    (takes && can_send).then(|| {
        [Treat::Sardine, Treat::Salmon].map(|treat| {
            let price = visits::price(treat);
            let words = format!("Bring {} · {}", treat.words(), Shells::from(price).count());
            (treat, words, mine.treats_left > 0 && mine.shells >= price)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::{Worn, WornRank};
    use super::super::lineup::of_friend;
    use banada_core::buddy::{Buddy, Card, Friend};

    #[test]
    fn a_buy_that_takes_most_of_the_shells_is_asked_about() {
        let foot = |shells: u32| OwnFoot::of(&IglooSave { shells: Shells::from(shells), ..IglooSave::default() }, banada_core::buddy::Species::Owl);
        let much = foot(5_000);
        assert!(much.most > 1);
        assert_eq!(much.leaves.map(|left| left + much.most_price), Some(Shells::from(5_000_u32)));
        // One level that takes most of the shells is asked about too.
        let one = foot(100);
        assert_eq!(one.most, 1);
        assert_eq!(one.leaves.map(|left| left + one.most_price), Some(Shells::from(100_u32)));
        // Nothing to buy is nothing to ask.
        assert_eq!(foot(0).leaves, None);
        // With too few shells the Buy key stays, dimmed, as drawn.
        assert_eq!(foot(0).short.map(|s| s.0), Some(10));
        assert!(foot(100).short.is_some_and(|(_, price)| price > Shells::from(100_u32)));
        assert_eq!(much.short, None);
    }

    #[test]
    fn a_bare_friends_card_draws() {
        let card = Card { name: "Comet".into(), buddy: Buddy::of("Kim"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let kim = friend(card, None);
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let outing = Outing { name: "Pixel", hidden: false, how: &|_| None, shells: 0, treats_left: 0 };
        for size in [vec2(960.0, 660.0), vec2(600.0, 500.0)] {
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    let (keep, sent) = card_of(ui.ctx(), &kim, &outing);
                    assert!(keep && sent.is_none());
                });
                out.textures_delta.clear();
                assert!(out.shapes.len() > 10);
            }
        }
    }

    fn friend(card: Card, standing: Option<Standing>) -> Friend {
        Friend { key: "kim".into(), owner: String::new(), card, here: false, treats: false, status: None, pc: None, news: None, song: None, jam: None, crown: false, spot: vec![], at_table: false, at_holdem: false, tusk: false, night_crown: false, standing, holds: vec![], at: None }
    }

    #[test]
    fn a_worn_rank_shows_but_the_real_one_is_ranked() {
        let rank = WornRank { level: 40, prestige: 2, master: 0, envelope: None };
        let worn = Worn { alien: true, rank: Some(rank), ..Worn::default() };
        let card = Card { name: "Comet".into(), buddy: Buddy::of("Kim"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: Some(worn), pulse: vec![], deck: None, camo: None };
        let kim = friend(card, Some(Standing { level: 3, things: 7, ..Standing::default() }));
        let place = of_friend(&kim, false, 100);
        let shown = CardData::of(&place, None, &[]).standing.unwrap();
        assert_eq!((shown.level, shown.prestige, shown.things), (40, 2, 7));
        // What the plates read, and what the group is ranked by.
        assert_eq!((place.shown(), place.standing), (Some(shown), kim.standing));
        assert!(CardData::of(&place, None, &[]).line.contains("alien"));
    }

    fn card_of(ctx: &egui::Context, friend: &Friend, outing: &Outing) -> (bool, Option<Pressed>) {
        let place = of_friend(friend, false, 100);
        let foot = Foot::Friend(SendFoot::of(outing, place.key, place.treats));
        card(ctx, &CardData::of(&place, None, &[]), &foot, true)
    }

    #[test]
    fn the_best_of_the_group_needs_three_and_no_tie() {
        let of = |level, prestige, purse: u32, things| Some(Standing { level, prestige, master: 0, purse: purse.into(), things, envelope: None, ..Standing::default() });
        let people = [(of(5, 1, 900, 3), 200), (of(40, 0, 100, 3), 100), (of(2, 0, 50, 1), 0), (None, 900)];
        // A prestige beats any level; a tie in things is nobody's.
        assert_eq!(best_in_group(&people, 0), ["Richest", "Highest level"]);
        assert_eq!(best_in_group(&people, 1), Vec::<&str>::new());
        // Snow Run is put away: nobody is told of it.
        assert!(best_in_group(&people, 3).is_empty());
        // Only two known.
        assert!(best_in_group(&people[..2], 0).is_empty());
        assert!(best_in_group(&[(of(1, 0, 0, 0), 0), (None, 0), (None, 0)], 0).is_empty());
    }

    /// A friend's card with everything on it and the longest words.
    fn full_friend() -> Friend {
        let name = "Bartholomew Snowdrop".to_owned();
        let feats = Feat::ALL.iter().map(|f| f.word().to_owned()).collect();
        let card = Card { name, buddy: Buddy::of("Kim"), days: 4000, hat: None, best: 123_456, extra: 0, feats, grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let standing = Standing { level: 50, prestige: 4, purse: Shells::PURSE, winter: 12, landmarks: 40, pages: 30, ..Standing::default() };
        let holds = ["night", "chess", "cards"].map(str::to_owned).to_vec();
        Friend { owner: "Maximiliana".into(), here: true, treats: true, holds, ..friend(card, Some(standing)) }
    }

    #[test]
    fn your_level_and_what_the_next_one_is_come_from_one_place() {
        let settings = crate::services::settings::SettingsStore::open(None).0;
        let mut igloo = IglooSave::default();
        igloo.rank.level = 23;
        let own = CardData::own(settings.get(), &igloo);
        assert_eq!((own.standing.map(|s| s.level), OwnFoot::of(&igloo, own.dressed.buddy.species).level), (Some(23), 24));
    }

    #[test]
    fn the_send_button_says_how_it_went() {
        assert_eq!(button("Biscuit", false, None), ("Send Biscuit to visit".into(), true, None));
        assert!(!button("Biscuit", true, None).1, "appearing offline keeps it home");
        for how in [Sent::Sending, Sent::Ok, Sent::Already, Sent::No, Sent::Unsupported] {
            assert!(!button("Biscuit", false, Some(how)).1, "{how:?}");
        }
        assert!(button("Biscuit", false, Some(Sent::Failed)).1);
    }

    #[test]
    fn time_played_in_words() {
        assert_eq!((played_words(0), played_words(59), played_words(15_600)), (None, Some("59 min".into()), Some("260 h".into())));
    }

    /// Yours with everything on it and the longest words. `top`: at the top of
    /// its levels.
    fn full_own(top: bool) -> (CardData, Foot) {
        let settings = crate::services::settings::SettingsStore::open(None).0;
        let mut igloo = IglooSave { shells: Shells::PURSE, ..IglooSave::default() };
        igloo.rank.prestige = 4;
        igloo.rank.level = if top { 50 } else { 23 };
        let mut own = CardData::own(settings.get(), &igloo);
        own.name = "Snickerdoodles".into();
        (own.days, own.played) = (3_210, Some("12,345 h".into()));
        let answers = banada_core::quiz::Answers { pull: 2, banana: 2, hour: 5, grab: banada_core::quiz::Grab::Hand, grab_ms: 1800 };
        if let Some(mine) = &mut own.mine {
            mine.hats = Hat::ALL.to_vec();
            mine.met = Some(answers.how_we_met());
            mine.said = Some("Everyone's asleep. The igloo is ours, and so is the last of the cocoa.".into());
        }
        let foot = Foot::Own(OwnFoot::of(&igloo, own.dressed.buddy.species));
        (own, foot)
    }

    #[test]
    fn a_friends_card_fits_every_window() {
        let kim = full_friend();
        let outing = Outing { name: "Maximiliana Wintrop", hidden: false, how: &|_| Some(Sent::Enough), shells: 9000, treats_left: 3 };
        crate::shell::sizes::fits("A friend's card", |ui| {
            card_of(ui.ctx(), &kim, &outing);
        });
    }

    #[test]
    fn your_card_fits_every_window() {
        for top in [false, true] {
            let (own, foot) = full_own(top);
            for foot in [&foot, &Foot::None] {
                for side in face::Side::ALL {
                    crate::shell::sizes::fits(&format!("Your card, {side:?}, top {top}"), |ui| {
                        face::turn(ui.ctx(), "", side, "Snickerdoodles");
                        card(ui.ctx(), &own, foot, false);
                    });
                }
            }
        }
    }

    #[test]
    fn your_card_lying_down_fits_every_window() {
        let (own, foot) = full_own(false);
        for side in face::Side::ALL {
            crate::shell::sizes::fits(&format!("Your card lying down, {side:?}"), |ui| {
                face::turn(ui.ctx(), "", side, "Snickerdoodles");
                egui::CentralPanel::default().show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        // As the page draws it: at its sheet's scale, no wider than it.
                        let k = Fit::page(ui).fit.k.min(ui.available_width() / face::LYING.x);
                        let (rect, _) = ui.allocate_exact_size(face::LYING * k, Sense::hover());
                        face::show(ui, Fit::new(rect.min, k), Rect::from_min_size(Pos2::ZERO, face::LYING), true, &own, &foot, How::default());
                    });
                });
            });
        }
    }
}
