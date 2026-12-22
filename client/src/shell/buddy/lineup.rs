//! The friends' lineup on Home: everyone's buddy outside the igloo, the ones
//! whose owners have Banada running lit up, with what their PC is busy with
//! in a line under them. Pointing at one shows how far along
//! it is. Also the Snow Run board, from the same cards.
//!
//! Who opted in has more: a line under the buddy about the pack they just
//! installed or updated, and their PC in the card that opens on a click
//! (`friend_card`). "You" shows exactly what friends get. A friend's card also
//! sends the player's buddy over, with a treat if wanted.

use banada_core::shells::Shells;
use banada_core::{
    buddy::{growth, Card, Doing, Feat, Friend, NightBest, Stage, Standing, DAY_POINTS},
    pc_card::{PackNews, PcCard},
    village::{clean_spot, Decor, Once, Project},
    song::Song,
    visit::Treat,
};
use banada_ui::{self as kit, buddy3d, buddy::{self as art, Dressed}, space, sprite::Pose, text_strong};
use eframe::egui::{self, pos2, vec2, Align, Align2, Layout, Rect, RichText, Sense, Stroke};

use crate::{
    games::visits,
    services::{
        friends::{self, Sent},
        settings::Settings,
    },
    shell::{
        games::room::{at_table, shelf, talk::Shown},
        snow_run::metres,
    },
};

use super::village_row::{self, Scene, THING};
use crate::shell::games::levels;
use crate::games::finishes::Finishes;
use crate::services::village::{Site, BURST_SECS};

/// A grown buddy's size, as on the board.
const SIZE: f32 = 72.0;
/// Room for a name of 14 letters, and for an aura.
const PLACE: f32 = 128.0;
/// The place of a friend who is here: their little igloo, then the buddy.
const PAIR: f32 = 192.0;
/// How far under its usual line the words sit, so an aura's rings on the
/// ground end above them.
const UNDER: f32 = 10.0;
/// A little igloo, for a friend who is here.
const IGLOO: egui::Vec2 = egui::Vec2::new(84.0, 44.0);
/// How high an aura reaches over the ground.
const TALL: f32 = 122.0;
/// On Home the row keeps less than that over its ground, to stand close under
/// the bear: only the tips of an aura reach higher.
const HEAD_ROOM: f32 = 90.0;
/// Under the ground line: the two lines of words.
const WORDS: f32 = 40.0 + UNDER;
/// Room for one more: what someone's PC is busy with.
const STATUS: f32 = 22.0;
/// Room for one more: the song they are listening to.
const SONG: f32 = 18.0;
/// The note before its title.
const NOTE: f32 = 13.0;
/// Room for two more lines: a friend's pack news.
const NEWS: f32 = 32.0;
/// The friend's card that opens on a click.
const CARD_WIDTH: f32 = 420.0;
/// How many the Snow Run board shows.
const BOARD: usize = 5;
/// The emblem beside a name.
const EMBLEM: f32 = 20.0;

/// Is a friend here right now? The Home igloo wakes up for one.
pub fn anyone_here(others: &[Friend]) -> bool {
    others.iter().any(|f| f.here)
}

/// Where things go in a buddy's place, from its left.
#[derive(PartialEq, Debug)]
struct Spots {
    width: f32,
    /// Where the buddy stands; the words go under it.
    stands: f32,
    /// The middle of the little igloo.
    igloo: Option<f32>,
    /// The middles of what stands on the ground beside it.
    things: Vec<f32>,
}

/// A friend who is here has a little igloo and stands to the right of it; the
/// player (the big igloo is theirs) and those away stand alone, unless
/// something of their spot is `mounted` on a little igloo. Each of `things` on
/// the ground (a village decoration, a mug) takes its room on the left, on the
/// side away from the buddy.
fn spots(friend: bool, here: bool, things: usize, mounted: bool) -> Spots {
    let left = things as f32 * THING;
    let things = (0..things).map(|i| THING * i as f32 + 24.0).collect();
    if (friend && here) || mounted {
        // In from the left, so it is nearer its own buddy than the neighbour's.
        Spots { width: PAIR + left, stands: PAIR - PLACE / 2.0 + left, igloo: Some(IGLOO.x / 2.0 + 12.0 + left), things }
    } else {
        Spots { width: PLACE + left, stands: PLACE / 2.0 + left, igloo: None, things }
    }
}

/// Places of these widths in rows no wider than `available` (one that is wider
/// has a row to itself). For each row: which places, and how far from the
/// left each starts, with the row in the middle.
fn rows(widths: &[f32], available: f32) -> Vec<Vec<(usize, f32)>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = 0.0;
    for (i, w) in widths.iter().enumerate() {
        match rows.last_mut() {
            Some(row) if used + w <= available => row.push(i),
            _ => {
                rows.push(vec![i]);
                used = 0.0;
            }
        }
        used += w;
    }
    rows.into_iter()
        .map(|row| {
            let total: f32 = row.iter().map(|&i| widths[i]).sum();
            let mut x = ((available - total) / 2.0).max(0.0).floor();
            row.into_iter()
                .map(|i| {
                    let at = (i, x);
                    x += widths[i];
                    at
                })
                .collect()
        })
        .collect()
}

/// The words over the lineup: how many besides the player are here.
fn inside(others: &[Friend]) -> String {
    match others.iter().filter(|f| f.here).count() {
        0 => "Nobody else inside right now".to_owned(),
        here => format!("{} inside", kit::plural(here, "friend")),
    }
}

/// "Sam", or what a friend without a name is called.
pub fn owner(f: &Friend) -> &str {
    if f.owner.is_empty() { "A friend" } else { &f.owner }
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

/// The button's words, whether it can be pressed, and the line under it.
fn button(mine: &str, hidden: bool, how: Option<Sent>) -> (String, bool, Option<&'static str>) {
    let send = format!("Send {mine} over");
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
            let words = format!("With {} · {}", treat.words(), Shells::from(price).short());
            (treat, words, mine.treats_left > 0 && mine.shells >= price)
        })
    })
}

/// The player as friends get them.
pub struct You {
    /// Their key in the lineup.
    key: String,
    card: Card,
    pc: Option<PcCard>,
    news: Option<PackNews>,
    song: Option<Song>,
    /// What is switched on (`pc` is `None` for a moment after starting).
    shares_pc: bool,
    shares_news: bool,
    shares_song: bool,
    offline: bool,
}

/// What goes out about the player, worked out the way it is sent. `None`
/// while friends get no card at all.
pub fn you(settings: &Settings, pc: impl FnOnce() -> Option<PcCard>, song: Option<Song>, now: u64) -> Option<You> {
    let mut post = super::post(settings, None);
    friends::share(&mut post, settings, pc, song, now);
    Some(You {
        key: super::key(settings),
        card: post.card?,
        pc: post.pc,
        news: post.news,
        song: post.song,
        shares_pc: settings.share_pc_card,
        shares_news: settings.share_pack_activity,
        shares_song: settings.share_song,
        offline: post.appear_offline,
    })
}

struct Place<'a> {
    /// The friend's key; empty for the player.
    key: &'a str,
    owner: &'a str,
    card: &'a Card,
    here: bool,
    status: Option<Doing>,
    /// Sitting at Igloo 21's friends' table.
    at_table: bool,
    /// Sitting at Hold'em's.
    at_holdem: bool,
    /// Their level, beside the name. Friends only.
    standing: Option<Standing>,
    /// Holds Hold'em's Lucky Tusk.
    tusk: bool,
    /// The line for the table they sit at (`at`, any game).
    at: Option<&'static str>,
    /// Their trophies, newest first.
    holds: &'a [String],
    /// A ruling of Thaw & Order is about them today.
    court: bool,
    pc: Option<&'a PcCard>,
    /// Only while it is fresh.
    news: Option<&'a PackNews>,
    song: Option<&'a Song>,
    /// Their Banada can take a treat.
    treats: bool,
    /// Best at yesterday's hands of the day.
    crown: bool,
    /// With `crown`: Game Night's.
    star: bool,
    /// What is out at their spot.
    spot: Vec<Decor>,
    /// Their sky lantern is up, or their buddy holds a sparkler.
    lantern: bool,
    sparkler: bool,
    /// Whose cocoa is by their door, by buddy name.
    cocoa: Vec<String>,
}

impl Place<'_> {
    /// The line under its name.
    fn doing(&self) -> Option<&'static str> {
        match () {
            _ if self.at.is_some() => self.at,
            _ if self.at_table => Some("At the Igloo 21 table"),
            _ if self.at_holdem => Some("At the Hold'em table"),
            _ => self.status.map(Doing::label),
        }
    }

    fn dressed(&self) -> Dressed {
        Dressed { crown: self.crown, star: self.star, ..Dressed::from_card(self.card) }
    }

    fn spots(&self) -> Spots {
        let mounted = self.spot.iter().any(|d| d.on_igloo());
        let ground = self.spot.iter().filter(|d| !d.on_igloo()).count() + usize::from(!self.cocoa.is_empty());
        spots(!self.key.is_empty(), self.here, ground, mounted)
    }
}

/// The words of a spot as things, only what can be.
fn things(words: &[String]) -> Vec<Decor> {
    clean_spot(words.to_vec()).iter().filter_map(|w| Decor::ALL.iter().find(|d| d.word() == w).copied()).collect()
}

/// Who gets what of the use-once things out. `keys`: each place's lineup key,
/// the player's own for "You"; `names`: the buddies' names. A round of cocoa
/// is for everyone but its sender.
fn hand_out(places: &mut [Place], keys: &[&str], names: &[&str], site: &Site) {
    for out in site.out() {
        let Some(from) = keys.iter().position(|k| *k == out.by) else { continue };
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
fn cocoa_line(from: &[String]) -> Option<String> {
    let (last, rest) = from.split_last()?;
    Some(if rest.is_empty() { format!("Cocoa from {last}") } else { format!("Cocoa from {} and {last}", rest.join(", ")) })
}

/// Who or what stands in a row.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stand {
    /// The village gate, before the first.
    Gate,
    Person(usize),
    /// The other projects, after the last.
    Project(Project),
}

/// The village in order: the gate, everyone, then what else was built.
fn stands(people: usize, built: &[Project]) -> Vec<Stand> {
    let gate = built.contains(&Project::Arch).then_some(Stand::Gate);
    let after = village_row::AFTER.into_iter().filter(|p| built.contains(p)).map(Stand::Project);
    gate.into_iter().chain((0..people).map(Stand::Person)).chain(after).collect()
}

/// Nothing at all until there is someone besides the player. Returns the key
/// of the friend the player sends their buddy to, and the treat to go with it.
/// `short`: the window is low, so the village is drawn smaller.
#[allow(clippy::too_many_arguments)]
pub fn show(ui: &mut egui::Ui, mine: Option<&You>, others: &[Friend], village: &Scene, moves: bool, now: u64, outing: &Outing, short: bool, (crown, tusk, star): (bool, bool, bool), talk: &'_ Shown) -> Option<(String, Option<Treat>)> {
    if others.is_empty() {
        return None;
    }
    let me = mine.map(|y| Place { key: "", owner: "You", card: &y.card, here: true, status: None, at_table: false, at_holdem: false, standing: None, tusk, pc: y.pc.as_ref(), news: y.news.as_ref(), treats: false, song: y.song.as_ref(), spot: village.save.spot(), lantern: false, sparkler: false, cocoa: Vec::new(), crown: crown || star, star, at: None, holds: &talk.holds, court: talk.court.iter().any(String::is_empty) });
    let theirs = others.iter().map(|f| Place {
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
        court: talk.court.contains(&f.key),
        pc: f.pc.as_ref(),
        news: f.news.as_ref().filter(|n| n.fresh(now)),
        song: f.song.as_ref().filter(|_| f.here),
        treats: f.treats,
        spot: things(&f.spot),
        lantern: false,
        sparkler: false,
        cocoa: Vec::new(),
        crown: f.crown || f.night_crown,
        star: f.night_crown,
    });
    let mut places: Vec<Place> = me.into_iter().chain(theirs).collect();
    let keys: Vec<&str> = mine.map(|y| y.key.as_str()).into_iter().chain(others.iter().map(|f| f.key.as_str())).collect();
    let names: Vec<&str> = mine.map(|y| y.card.name.as_str()).into_iter().chain(others.iter().map(|f| f.card.name.as_str())).collect();
    hand_out(&mut places, &keys, &names, village.site);
    // Who sent the firework that is going off.
    let burst = village.burst.as_ref().and_then(|b| Some((keys.iter().position(|k| *k == b.by).map(|i| names[i])?, b.since)));
    let from = burst.map(|(name, _)| format!("FROM {}", name.to_uppercase()));
    // Whose card is open.
    let id = egui::Id::unique("friend-card");
    let mut open: Option<String> = ui.data(|d| d.get_temp(id));
    let mut send = None;
    // How large the figures are, and the room over their ground.
    let size = if short { 0.75 } else { 1.0 };
    let head = if short { 68.0 } else { HEAD_ROOM };
    let under = if short { 4.0 } else { UNDER };
    let stands = stands(places.len(), &village.save.built);
    let widths: Vec<f32> = stands
        .iter()
        .map(|stand| match *stand {
            Stand::Gate => village_row::project_width(Project::Arch, size),
            Stand::Person(i) => places[i].spots().width,
            Stand::Project(p) => village_row::project_width(p, size),
        })
        .collect();
    let rows = rows(&widths, ui.available_width());
    // The count sits in the empty corner over the first row, or on a line of
    // its own when that row reaches that far.
    let count = inside(others);
    let job = kit::spaced_job(&count.to_uppercase(), kit::mono(12.0), kit::accent(), 0.2);
    let words_wide = ui.painter().layout_job(job).size().x;
    let beside = rows.first().and_then(|row| row.first()).is_some_and(|&(_, x)| x > words_wide + space::M);
    let from_line = |painter: &egui::Painter, at: egui::Pos2| {
        if let Some(from) = &from {
            let galley = painter.layout_job(kit::spaced_job(from, kit::mono(11.0), kit::pal::amber(), 0.14));
            painter.galley(at, galley, kit::pal::amber());
        }
    };
    if !beside {
        let line = ui.cursor().min;
        kit::section_label(ui, &count);
        from_line(ui.painter(), line + vec2(words_wide + space::L, 1.0));
        ui.add_space(space::S);
    }
    // Every row stands on ground as long as the widest row, so that a second
    // one doesn't float on a stub.
    let wide = rows
        .iter()
        .filter_map(|row| row.first().zip(row.last()).map(|(&(_, from), &(last, x))| x + widths[last] - from))
        .fold(0.0, f32::max);
    // A bauble each, in the order they stand.
    let glows: Vec<egui::Color32> = places.iter().map(|p| art::glow_color(p.card.buddy.glow)).collect();
    let time = village_row::clock(ui, moves);
    for (n, row) in rows.into_iter().enumerate() {
        if n > 0 {
            ui.add_space(space::M);
        }
        let people = || row.iter().filter_map(|&(i, _)| match stands[i] {
            Stand::Person(p) => Some(&places[p]),
            _ => None,
        });
        let mut words = WORDS - UNDER + under;
        if people().any(|p| p.doing().is_some()) {
            words += STATUS;
        }
        if people().any(|p| p.song.is_some()) {
            words += SONG;
        }
        if people().any(|p| p.news.is_some()) {
            words += NEWS;
        }
        // Nothing to name under a row of buildings.
        if people().next().is_none() {
            words = under + 10.0;
        }
        // A row with a tall building grows to hold it, and the first row for
        // what is in the sky; so does a row with a lantern over it.
        let head = row.iter().fold(head, |head, &(i, _)| match stands[i] {
            Stand::Gate => head.max(village_row::project_height(Project::Arch, size)),
            Stand::Project(p) => head.max(village_row::project_height(p, size)),
            Stand::Person(_) => head,
        });
        let room = if short { 36.0 } else { 56.0 };
        let lantern = people().any(|p| p.lantern) || (n == 0 && burst.is_some());
        let sky = if lantern { room } else if n == 0 { village_row::sky_room(village.save, short) } else { 0.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), sky + head + words), Sense::hover());
        let ground = rect.top() + sky + head;
        let half = wide.min(rect.width()) / 2.0;
        let (from_x, to) = (rect.center().x - half, rect.center().x + half);
        let mut next = None;
        if sky > 0.0 {
            // Not over the count.
            let clear = if beside { rect.left() + words_wide + space::M } else { rect.left() };
            let area = Rect::from_min_max(pos2(from_x.max(clear), rect.top()), pos2(to, rect.top() + sky));
            next = village_row::paint_sky(ui.painter(), area, village.save, time, village.finishes).filter(|_| ui.is_rect_visible(area));
        }
        if beside && n == 0 {
            let galley = ui.painter().layout_job(kit::spaced_job(&count.to_uppercase(), kit::mono(12.0), kit::accent(), 0.2));
            ui.painter().galley(rect.left_top() + vec2(0.0, space::S), galley, kit::accent());
            from_line(ui.painter(), rect.left_top() + vec2(0.0, space::S + 20.0));
        }
        // The ground the village stands on, as long as the village is wide.
        let path = village.save.path();
        match path.filter(|p| *p != Decor::Bunting) {
            Some(bought) => village_row::finished(ui.painter(), village.finishes, bought, time, |painter| {
                village_row::paint_path(painter, path, from_x, to, ground + 1.0);
            }),
            None => village_row::paint_path(ui.painter(), path, from_x, to, ground + 1.0),
        }
        if path == Some(Decor::Bunting) {
            let igloos: Vec<Rect> = row
                .iter()
                .filter_map(|&(i, x)| match stands[i] {
                    Stand::Person(p) => places[p].spots().igloo.map(|middle| house(rect.left() + x + middle, ground, size)),
                    _ => None,
                })
                .collect();
            village_row::finished(ui.painter(), village.finishes, Decor::Bunting, time, |painter| {
                village_row::paint_bunting(painter, &igloos, ground, size);
            });
        }
        let mut moving = false;
        for (i, x) in row {
            let slot = Rect::from_min_max(pos2(rect.left() + x, rect.top() + sky), pos2(rect.left() + x + widths[i], rect.bottom()));
            let foot = pos2(slot.center().x, ground);
            let project = match stands[i] {
                Stand::Person(p) => {
                    let place = &places[p];
                    // A friend's finishes aren't known: theirs are plain.
                    let mine = if place.key.is_empty() { village.finishes } else { &Finishes::new() };
                    let (clicked, mut moved) = one(ui, slot, place, moves, (head, under), size, time, mine);
                    if place.lantern {
                        let x = slot.left() + place.spots().stands;
                        village_row::paint_lantern(ui.painter(), x, rect.top(), sky, time);
                        moved = true;
                    }
                    moving |= moved && ui.is_rect_visible(rect);
                    if clicked {
                        open = Some(place.key.to_owned());
                    }
                    continue;
                }
                Stand::Gate => Project::Arch,
                Stand::Project(p) => p,
            };
            let moved = village_row::paint_project(ui.painter(), project, foot, size, &glows, village, time);
            moving |= moved && ui.is_rect_visible(slot);
        }
        if moving && time.is_some() {
            next = Some(village_row::FRAME);
        }
        // A burst also plays while the window isn't focused; with movement
        // off it stands still until its time is up.
        if let (0, Some((_, since))) = (n, burst) {
            let area = Rect::from_min_max(pos2(from_x, rect.top()), pos2(to, rect.top() + sky));
            village_row::paint_burst(ui.painter(), area, since, moves.then(|| ui.input(|i| i.time)));
            next = Some(if moves { village_row::FRAME } else { f64::from((BURST_SECS - since).max(0.1)) });
        }
        if let Some(secs) = next {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(secs));
        }
    }
    let shown = open.as_deref().and_then(|key| places.iter().find(|p| p.key == key));
    let keep = shown.is_some_and(|place| {
        let (keep, sent) = friend_card(ui.ctx(), place, mine.filter(|_| place.key.is_empty()), moves, outing);
        send = sent.map(|treat| (place.key.to_owned(), treat));
        keep
    });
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

/// A little igloo whose middle is at `x`, `size` times as large as on the board.
fn house(x: f32, ground: f32, size: f32) -> Rect {
    let house = IGLOO * size;
    Rect::from_min_size(pos2(x - house.x / 2.0, ground - house.y), house)
}

/// Whose, where there is little room. A friend who goes by someone else's
/// name comes as "Name (@username)": the username tells them apart.
fn told_apart(owner: &str) -> String {
    owner.rsplit_once(" (@").map_or_else(|| owner.to_owned(), |(_, user)| format!("@{}", user.trim_end_matches(')')))
}

/// One buddy outside, its ground `head` under the top of its place, its words
/// `under` their usual line and itself `size` times as large as on the board,
/// with what is out at its spot. Returns whether it was clicked, and whether
/// something at its spot moves with `village`'s time.
#[allow(clippy::too_many_arguments)]
fn one(ui: &mut egui::Ui, rect: Rect, place: &Place, moves: bool, (head, under): (f32, f32), size: f32, village: Option<f64>, finishes: &Finishes) -> (bool, bool) {
    let dressed = place.dressed();
    // The aura of somebody who isn't here keeps still.
    let time = super::aura_time(ui, &dressed, moves && place.here);
    let painter = ui.painter();
    let alpha = if place.here { 1.0 } else { 0.45 };
    let spots = place.spots();
    let foot = pos2(rect.left() + spots.stands, rect.top() + head);
    let glow = art::glow_color(dressed.buddy.glow);
    // What is at their spot stays while they are away, dimmed like them.
    let mut dimmed = painter.clone();
    dimmed.multiply_opacity(alpha);
    let on_ground = place.spot.iter().filter(|d| !d.on_igloo());
    let many = on_ground.clone().count();
    for (thing, x) in on_ground.zip(&spots.things) {
        village_row::finished(&dimmed, finishes, *thing, village, |painter| {
            village_row::paint_thing(painter, *thing, rect.left() + x, foot.y, size, glow);
        });
    }
    // The mug is nearest the door.
    if let Some(x) = spots.things.get(many).filter(|_| !place.cocoa.is_empty()) {
        village_row::paint_mug(&dimmed, rect.left() + x, foot.y, size);
    }
    let mut moving = false;
    if let Some(x) = spots.igloo {
        let house = house(rect.left() + x, foot.y, size);
        art::paint_little_igloo(&dimmed, house, glow);
        moving = village_row::paint_mounted(&dimmed, &place.spot, house, place.here, village.filter(|_| place.here), finishes);
    }
    let stand = super::standing(&dressed, foot, SIZE * size * dressed.relative_size());
    art::paint_stage(painter, &dressed, stand, SIZE * size, Pose { alpha, ..Pose::default() }, time);
    // The newest trophy that moves stands beside whoever holds it.
    shelf::paint_in_hand(&dimmed, foot + vec2(SIZE * size * 0.46, 0.0), 30.0 * size, place.holds, place.tusk);
    if place.court {
        gavel(&dimmed, foot - vec2(SIZE * size * 0.46, 0.0), 24.0 * size);
    }
    if place.sparkler {
        village_row::paint_sparkler(&dimmed, foot, size, village);
        moving = true;
    }
    let color = if place.here { kit::pal::warm_white() } else { kit::pal::muted() };
    let mut bar = None;
    match &place.standing {
        Some(standing) => {
            // The emblem and level, then the rank if there is room for it
            // and the name, centred together.
            let name = painter.layout_no_wrap(place.card.name.clone(), text_strong(14.0), color);
            let tag = levels::rank_tag_width(painter, EMBLEM, standing);
            let mark = levels::rank_mark(painter, place.card.buddy.species, standing, text_strong(14.0), color);
            let mark = Some(mark).filter(|m| tag + 5.0 + m.width() + name.size().x <= rect.width() - 6.0);
            let before = mark.as_ref().map_or(0.0, levels::RankMark::width);
            let left = foot + vec2(-(tag + 5.0 + before + name.size().x) / 2.0, 13.0 + under);
            levels::rank_tag(painter, left, EMBLEM, standing);
            bar = mark.and_then(|m| m.paint(painter, left + vec2(tag + 5.0, 0.0)));
            painter.galley(left + vec2(tag + 5.0 + before, -name.size().y / 2.0), name, color);
        }
        None => {
            painter.text(foot + vec2(0.0, 13.0 + under), Align2::CENTER_CENTER, &place.card.name, text_strong(14.0), color);
        }
    }
    let color = if place.here { kit::pal::mint() } else { kit::pal::muted() };
    let who: String = told_apart(place.owner).chars().take(12).collect();
    let galley = painter.layout_job(kit::spaced_job(&who.to_uppercase(), kit::mono(10.0), color, 0.14));
    painter.galley(pos2(foot.x - galley.size().x / 2.0, foot.y + 24.0 + under), galley, color);
    if let Some(doing) = place.doing() {
        painter.text(foot + vec2(0.0, 46.0 + under), Align2::CENTER_CENTER, doing, kit::text(12.0), kit::pal::muted());
    }
    let mut top = if place.doing().is_some() { 56.0 } else { 38.0 };
    if let Some(song) = place.song {
        // One line: a long title is cut off, the card has it whole.
        let mut job = egui::text::LayoutJob::simple(song.title.clone(), kit::text(11.0), kit::pal::mint(), PLACE - NOTE - 8.0);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = painter.layout_job(job);
        let left = pos2(foot.x - (NOTE + galley.size().x) / 2.0, foot.y + top + under);
        note(painter, left + vec2(3.0, galley.size().y / 2.0), kit::pal::mint());
        painter.galley(left + vec2(NOTE, 0.0), galley, kit::pal::mint());
        top += SONG;
    }
    if let Some(news) = place.news {
        let mut job = egui::text::LayoutJob::simple(news.words(), kit::text(11.0), kit::accent(), PLACE - 8.0);
        job.wrap.max_rows = 2;
        job.halign = Align::Center;
        painter.galley(foot + vec2(0.0, top + under), painter.layout_job(job), kit::accent());
    }

    let response = ui.interact(rect.shrink(4.0), ui.scope_id().with(("friend", rect.left() as i32, rect.top() as i32)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}, {}", place.card.name, place.owner)));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let clicked = response.clicked();
    response.on_hover_ui(|ui| {
        progress(ui, place, &dressed);
        if place.court {
            ui.label(RichText::new("In court today. See Thaw & Order.").color(kit::pal::amber()));
        }
        ui.label(RichText::new("Click for the whole card").color(kit::accent()));
    });
    levels::classified_hover(ui, bar);
    (clicked, moving)
}

/// The small "in court" mark: a judge's gavel on its block.
fn gavel(painter: &egui::Painter, foot: egui::Pos2, height: f32) {
    let at = |x: f32, y: f32| foot + vec2((x - 0.5) * height, (y - 1.0) * height);
    let color = kit::pal::amber();
    for path in [
        [(0.15, 0.3), (0.45, 0.05), (0.7, 0.35), (0.4, 0.6), (0.15, 0.3)].as_slice(),
        &[(0.55, 0.48), (0.95, 0.85)],
        &[(0.05, 1.0), (0.55, 1.0), (0.55, 0.85), (0.05, 0.85), (0.05, 1.0)],
    ] {
        kit::paint::neon_line(painter, path.iter().map(|&(x, y)| at(x, y)).collect(), 1.2, color);
    }
}

/// A music note around `middle`, drawn: the fonts have none.
fn note(painter: &egui::Painter, middle: egui::Pos2, color: egui::Color32) {
    let head = middle + vec2(-1.0, 3.5);
    let top = head + vec2(2.5, -9.0);
    let line = Stroke::new(1.4, color);
    painter.circle_filled(head, 2.7, color);
    painter.line_segment([head + vec2(2.0, 0.0), top], line);
    painter.line_segment([top, top + vec2(3.5, 2.5)], line);
}

/// A friend's card over the page: their buddy, their news and their PC, as
/// far as they share them, and for a friend the button that sends the player's
/// buddy over, with or without a treat. `you`: it is the player's own. Returns
/// whether it stays open, and what was pressed to send.
fn friend_card(ctx: &egui::Context, place: &Place, you: Option<&You>, moves: bool, outing: &Outing) -> (bool, Option<Option<Treat>>) {
    let visit = (!place.key.is_empty()).then(|| button(outing.name, outing.hidden, (outing.how)(place.key)));
    let treats = visit.as_ref().and_then(|v| treat_buttons(outing, place.treats, v.1));
    let screen = ctx.content_rect();
    let width = CARD_WIDTH.min(screen.width() - 80.0);
    let frame = egui::Frame::new().fill(kit::look().ground).stroke(Stroke::new(1.0, kit::look().line)).inner_margin(24);
    let modal = egui::Modal::new(egui::Id::unique("friend-card-window")).frame(frame).show(ctx, |ui| {
        ui.set_width(width);
        // A short window scrolls; the buttons stay in sight.
        let below = match () {
            _ if treats.is_some() => 270.0,
            _ if visit.is_some() => 200.0,
            _ => 170.0,
        };
        egui::ScrollArea::vertical().max_height((screen.height() - below).max(160.0)).show(ui, |ui| {
            ui.set_width(width);
            card_top(ui, place, moves);
            shelf::row(ui, place.holds);
            if let Some(line) = cocoa_line(&place.cocoa) {
                ui.add_space(space::M);
                ui.label(RichText::new(line).font(kit::text_medium(15.0)).color(kit::pal::amber()));
            }
            if let Some(song) = place.song {
                ui.add_space(space::M);
                let line = if you.is_some() { song.line("You") } else { song.line(place.owner) };
                ui.label(RichText::new(line).font(kit::text_medium(15.0)).color(kit::pal::mint()));
            }
            if let Some(news) = place.news {
                ui.add_space(space::M);
                let line = if you.is_some() { news.line("You") } else { news.line(place.owner) };
                ui.label(RichText::new(line).font(kit::text_medium(15.0)).color(kit::accent()));
            }
            ui.add_space(space::M);
            kit::divider(ui);
            ui.add_space(space::M);
            kit::section_label(ui, "PC");
            ui.add_space(space::S);
            match (place.pc, you) {
                (Some(pc), _) => pc_facts(ui, pc),
                (None, Some(you)) if you.shares_pc => muted(ui, "Having a look at your PC. It shows up in a moment."),
                (None, Some(_)) => muted(ui, "Friends don't see your PC. You can turn that on in Settings > What friends can see."),
                (None, None) => muted(ui, "Not shared."),
            }
            if let Some(you) = you {
                ui.add_space(space::M);
                if !you.shares_news {
                    muted(ui, "Friends don't see what you install or update. You can turn that on in Settings > What friends can see.");
                } else if you.offline {
                    muted(ui, "While you appear offline, friends don't see what you installed or updated.");
                }
                if !you.shares_song {
                    muted(ui, "Friends don't see what you listen to. You can turn that on in Settings > What friends can see.");
                }
                muted(ui, "This is what friends see of you.");
            }
        });
        ui.add_space(space::M);
        let (close, mut send) = ui
            .horizontal_wrapped(|ui| {
                let send = visit.as_ref().is_some_and(|(label, can, _)| kit::small_button(ui, label, *can));
                (kit::small_button(ui, "Close", true), send.then_some(None))
            })
            .inner;
        if let Some(treats) = &treats {
            ui.add_space(space::S);
            muted(ui, &format!("Or send a treat along, paid in shells. {} left this week.", outing.treats_left));
            ui.horizontal_wrapped(|ui| {
                for (treat, label, can) in treats {
                    if kit::small_button(ui, label, *can) {
                        send = Some(Some(*treat));
                    }
                }
            });
        }
        if let Some(note) = visit.as_ref().and_then(|v| v.2) {
            muted(ui, note);
        }
        (close, send)
    });
    let (close, send) = modal.inner;
    (!(close || modal.should_close()), send)
}

fn muted(ui: &mut egui::Ui, words: &str) {
    ui.label(RichText::new(words).color(kit::pal::muted()));
}

/// The buddy with its name and whose it is.
fn card_top(ui: &mut egui::Ui, place: &Place, moves: bool) {
    let dressed = place.dressed();
    let time = super::alive(ui, &dressed, moves && place.here);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(PLACE, TALL), Sense::hover());
        let foot = pos2(rect.center().x, rect.bottom() - 4.0);
        art::paint_stage(ui.painter(), &dressed, super::standing(&dressed, foot, SIZE * dressed.relative_size()), SIZE, Pose::default(), time);
        ui.add_space(space::S);
        ui.vertical(|ui| {
            ui.add_space(space::XL);
            ui.horizontal(|ui| {
                if let Some(standing) = &place.standing {
                    let color = kit::pal::warm_white();
                    let mark = levels::rank_mark(ui.painter(), dressed.buddy.species, standing, text_strong(20.0), color);
                    let name = ui.painter().layout_no_wrap(place.card.name.clone(), text_strong(20.0), color).size().x;
                    if mark.width() + name + levels::rank_tag_width(ui.painter(), EMBLEM, standing) + 2.0 * ui.spacing().item_spacing.x <= ui.available_width() {
                        let (rect, _) = ui.allocate_exact_size(vec2(mark.width() - ui.spacing().item_spacing.x, 28.0), Sense::hover());
                        let bar = mark.paint(ui.painter(), rect.left_center());
                        levels::classified_hover(ui, bar);
                    }
                }
                ui.label(RichText::new(&place.card.name).font(text_strong(20.0)).color(kit::pal::warm_white()));
                if let Some(standing) = &place.standing {
                    let wide = levels::rank_tag_width(ui.painter(), EMBLEM, standing);
                    let (rect, response) = ui.allocate_exact_size(vec2(wide, EMBLEM), Sense::hover());
                    levels::rank_tag(ui.painter(), rect.left_center(), EMBLEM, standing);
                    response.on_hover_text(levels::words(standing));
                }
            });
            kit::mono_label(ui, place.owner, 11.0, if place.here { kit::pal::mint() } else { kit::pal::muted() }, 0.14);
            let b = dressed.buddy;
            muted(ui, &format!("{} · {}", dressed.age_name(), b.species.label()));
        });
    });
}

/// The four facts, then the score they make.
fn pc_facts(ui: &mut egui::Ui, pc: &PcCard) {
    for (what, value) in pc_rows(pc) {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(92.0, 18.0), Layout::left_to_right(Align::Min), |ui| {
                ui.set_min_width(92.0);
                muted(ui, what);
            });
            ui.add(egui::Label::new(RichText::new(value).color(kit::pal::text())).wrap());
        });
    }
    ui.add_space(space::M);
    let score = pc.score();
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(108.0, 50.0), Sense::hover());
        kit::paint::glow_text(ui.painter(), rect.left_center(), Align2::LEFT_CENTER, &score.to_string(), kit::mono_bold(44.0), kit::accent(), kit::accent());
        muted(ui, "of 1000");
        kit::tag(ui, pc.tier(), kit::pal::mint());
    });
    kit::progress_bar(ui, score as f32 / 1000.0, ui.available_width());
    muted(ui, "Worked out from these parts. The graphics card counts most.");
}

/// What is known of a PC, in the order shown.
fn pc_rows(pc: &PcCard) -> Vec<(&'static str, String)> {
    let known = |text: &str| if text.is_empty() { "Unknown".to_owned() } else { text.to_owned() };
    let memory = if pc.memory_gb == 0 { "Unknown".to_owned() } else { format!("{} GB", pc.memory_gb) };
    vec![("Processor", known(&pc.processor)), ("Graphics", known(&pc.graphics)), ("Memory", memory), ("Windows on", pc.storage.label().to_owned())]
}

/// How far along a buddy is.
fn progress(ui: &mut egui::Ui, place: &Place, d: &Dressed) {
    ui.set_max_width(260.0);
    let b = d.buddy;
    ui.label(RichText::new(&place.card.name).font(text_strong(15.0)).color(kit::pal::warm_white()));
    ui.label(RichText::new(format!("{} · {}", b.species.label(), b.temper.label().to_lowercase())).color(kit::pal::muted()));
    for line in facts(place.card, d) {
        ui.label(RichText::new(line).color(kit::pal::text()));
    }
    if place.owner != "You" {
        let (words, color) = if place.here { ("Online right now", kit::pal::mint()) } else { ("Not online right now", kit::pal::muted()) };
        ui.label(RichText::new(words).color(color));
    }
}

/// Days until this stage for a buddy that does nothing but be there.
pub fn days_until(next: Stage, days: u32, points: u32) -> usize {
    let by_points = next.from_points().saturating_sub(points).div_ceil(DAY_POINTS);
    by_points.max(next.least_days().saturating_sub(days)) as usize
}

fn facts(card: &Card, d: &Dressed) -> Vec<String> {
    let mut lines = vec![format!("{} · day {}", d.age_name(), card.days.max(1))];
    if let Some(next) = d.stage.next().filter(|_| !d.night) {
        lines.push(format!("{} in {} or sooner", next.name(d.buddy.species), kit::plural(days_until(next, card.days, growth(card.days, card.extra)), "day")));
    }
    if !card.feats.is_empty() {
        lines.push(format!("{} of {} achievements", card.feats.len(), Feat::ALL.len()));
    }
    if let Some(hat) = d.hat {
        lines.push(format!("Wearing its {}", hat.label().to_lowercase()));
    }
    if card.best > 0 {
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
pub fn pulse_board(mine: Dressed, best: NightBest, night: usize, others: &[Friend]) -> Vec<(String, Dressed, NightBest)> {
    ranked(mine, best, others, |f| f.card.pulse.get(night).copied().unwrap_or_default())
}

/// The best few of those who have a score, and always the player.
fn ranked<S: Copy + Ord + Default>(mine: Dressed, best: S, others: &[Friend], score: impl Fn(&Friend) -> S) -> Vec<(String, Dressed, S)> {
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
pub fn board_row(ui: &mut egui::Ui, width: f32, name: &str, buddy: &Dressed, score: &str, left_of_score: f32, color: egui::Color32) -> (Rect, f32) {
    let (row, _) = ui.allocate_exact_size(vec2(width, 50.0), Sense::hover());
    let painter = ui.painter();
    buddy3d::paint_head(painter, buddy, Rect::from_center_size(row.left_center() + vec2(17.0, 0.0), vec2(34.0, 34.0)), 1.0);
    let words = painter.layout_job(kit::spaced_job(&score.to_uppercase(), kit::mono(12.0), color, 0.14));
    let size = words.size();
    let room = name_room(row.width(), size.x, left_of_score);
    kit::paint::text_elided(painter, row.left_center() + vec2(46.0, 0.0), name, kit::text_medium(15.0), kit::pal::text(), room);
    painter.galley(row.right_center() - vec2(size.x, size.y / 2.0), words, color);
    painter.hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, kit::look().line));
    (row, size.x)
}


#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::Buddy;

    fn friend(owner: &str, best: u32) -> Friend {
        let card = Card { name: "Pixel".into(), buddy: Buddy::of(owner), days: 31, hat: Some("toque".into()), best, extra: 45, feats: vec!["unpacked".into()], grown: None, night: None, pulse: vec![] };
        Friend { key: owner.into(), owner: owner.into(), card, here: false, treats: false, status: None, pc: None, news: None, song: None, jam: None, crown: false, spot: vec![], at_table: false, at_holdem: false, tusk: false, night_crown: false, standing: None, holds: vec![], at: None }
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
        let ride = |percent| NightBest { aurora: false, percent, pearls: 0 };
        let mut sam = friend("Sam", 0);
        sam.card.pulse = vec![ride(100), ride(40)];
        let mut jo = friend("Jo", 0);
        jo.card.pulse = vec![ride(60)];
        let names = |night, mine| {
            pulse_board(Dressed::plain(Buddy::of("me")), ride(mine), night, &[jo.clone(), sam.clone()]).into_iter().map(|r| r.0).collect::<Vec<_>>()
        };
        assert_eq!(names(0, 80), ["Sam", "You", "Jo"]);
        // Only those who rode that Night, and the player even without a try.
        assert_eq!(names(1, 0), ["Sam", "You"]);
        assert_eq!(names(2, 0), ["You"]);
    }

    #[test]
    fn the_board_has_the_best_and_always_you() {
        let me = Dressed::plain(Buddy::of("me"));
        let names = |best, others: &[Friend]| board(me, best, others).into_iter().map(|r| r.0).collect::<Vec<_>>();
        assert_eq!(names(0, &[]), ["You"]);
        assert_eq!(names(1412, &[friend("Jo", 866), friend("Sam", 1980), friend("", 0)]), ["Sam", "You", "Jo"]);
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
        use banada_core::village::Out;
        use crate::services::village::Site;
        let card = friend("Sam", 0).card;
        let place = |key: &'static str| Place { key, owner: "x", card: &card, here: true, status: None, at_table: false, at_holdem: false, standing: None, tusk: false, at: None, holds: &[], court: false, pc: None, news: None, treats: false, song: None, spot: vec![], lantern: false, sparkler: false, cocoa: vec![], crown: false, star: false };
        let mut places = [place(""), place("sam"), place("jo")];
        let out = |thing, by: &str, left| Out { id: "p".into(), thing, by: by.into(), left };
        let news = banada_core::village::News {
            out: vec![out(Once::SkyLantern, "me", 9), out(Once::Sparkler, "sam", 9), out(Once::Cocoa, "jo", 9), out(Once::Cocoa, "me", 9), out(Once::Sparkler, "jo", 0), out(Once::Cocoa, "nobody", 9)],
            ..Default::default()
        };
        hand_out(&mut places, &["me", "sam", "jo"], &["Biscuit", "Pixel", "Moose"], &Site::of(Some(news)));
        assert_eq!(places.each_ref().map(|p| (p.lantern, p.sparkler)), [(true, false), (false, true), (false, false)]);
        assert_eq!(places.each_ref().map(|p| cocoa_line(&p.cocoa)), [
            Some("Cocoa from Moose".into()),
            Some("Cocoa from Moose and Biscuit".into()),
            Some("Cocoa from Biscuit".into()),
        ]);
        // The mug takes a place on the ground.
        assert_eq!(places[1].spots().things.len(), 1);
    }

    /// Every two things that stand on the ground, and a mug: none runs into
    /// another or into the little igloo.
    #[test]
    fn two_things_and_a_mug_keep_apart() {
        let ground: Vec<Decor> = Decor::ALL.iter().copied().filter(|d| d.place() == banada_core::village::Place::Spot && !d.on_igloo()).collect();
        let card = friend("Sam", 0).card;
        for (i, a) in ground.iter().enumerate() {
            for b in &ground[i + 1..] {
                let place = Place { key: "sam", owner: "x", card: &card, here: true, status: None, at_table: false, at_holdem: false, standing: None, tusk: false, at: None, holds: &[], court: false, pc: None, news: None, treats: false, song: None, spot: vec![*a, *b], lantern: false, sparkler: false, cocoa: vec!["Moose".into()], crown: false, star: false };
                let at = place.spots();
                assert_eq!(at.things.len(), 3);
                assert!(at.things.windows(2).all(|w| w[1] - w[0] >= THING), "{a:?} {b:?}");
                assert!(at.things[2] + THING / 2.0 <= at.igloo.unwrap() - IGLOO.x / 2.0, "{a:?} {b:?}");
                assert!(at.stands + PLACE / 2.0 <= at.width);
            }
        }
    }

    #[test]
    fn a_little_igloo_and_its_buddy_dont_overlap() {
        for (friend, here) in [(false, true), (true, false)] {
            assert_eq!(spots(friend, here, 0, false), Spots { width: PLACE, stands: PLACE / 2.0, igloo: None, things: vec![] });
        }
        assert!(spots(false, true, 0, true).igloo.is_some(), "something on it: your own place gets one too");
        // With none, one or two things of a spot, and a mug besides.
        for (friend, here, mounted, things) in (0..=3).flat_map(|n| [(true, true, false, n), (true, true, true, n), (false, true, false, n), (false, true, true, n), (true, false, false, n)]) {
            let at = spots(friend, here, things, mounted);
            // The biggest buddy there is, an elder: its body fills about this
            // much of its drawing.
            let own = SIZE * 132.0 / 116.0 * 0.7;
            let boxed = |x: f32, w: f32, h: f32| Rect::from_min_max(pos2(x - w / 2.0, TALL - h), pos2(x + w / 2.0, TALL));
            let buddy = boxed(at.stands, own, own);
            let mut all: Vec<Rect> = at.things.iter().map(|x| boxed(*x, THING - 0.5, 60.0)).collect();
            assert_eq!(all.len(), things);
            all.extend(at.igloo.map(|x| boxed(x, IGLOO.x, IGLOO.y)));
            all.push(buddy);
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    assert!(!a.intersects(*b), "{things} {mounted}: {a:?} {b:?}");
                }
                assert!(a.left() >= 0.0 && a.right() <= at.width, "{a:?} {}", at.width);
            }
            // The words under the buddy are inside the place, and clear of
            // what stands on the other side.
            assert!(at.stands + (PLACE - 8.0) / 2.0 <= at.width);
        }
    }

    #[test]
    fn the_gate_goes_first_and_the_rest_last() {
        use Project::*;
        assert_eq!(stands(2, &[]), [Stand::Person(0), Stand::Person(1)]);
        let built = [Wish, Arch, Bell, GreatSpruce, Walrus, Bandstand];
        let p = Stand::Project;
        assert_eq!(stands(1, &built), [Stand::Gate, Stand::Person(0), p(GreatSpruce), p(Bell), p(Bandstand), p(Walrus), p(Wish)]);
    }

    /// With no friends the village isn't drawn, whatever was bought.
    #[test]
    fn nothing_is_drawn_without_friends() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let save = crate::games::village::VillageSave { owned: Decor::ALL.to_vec(), out: Decor::ALL.to_vec(), built: Project::ALL.to_vec(), last_wish: None, pending: None };
        let finishes = Finishes::new();
        let scene = Scene { save: &save, finishes: &finishes, playing: true, came: None, site: &Site::Unknown, burst: None };
        let mine = You { key: "me".into(), card: friend("Me", 0).card, pc: None, news: None, shares_pc: false, shares_news: false, shares_song: false, song: None, offline: false };
        let outing = Outing { name: "Pixel", hidden: false, how: &|_| None, shells: 0, treats_left: 0 };
        let drawn = |others: &[Friend]| {
            let mut used = 0.0;
            for short in [false, true] {
                let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(700.0, 900.0))), ..Default::default() }, |ui| {
                    let top = ui.cursor().top();
                    assert_eq!(show(ui, Some(&mine), others, &scene, true, 100, &outing, short, (false, false, false), &Default::default()), None);
                    used = ui.cursor().top() - top;
                });
                out.textures_delta.clear();
            }
            used
        };
        assert_eq!(drawn(&[]), 0.0);
        assert!(drawn(&[friend("Jo", 0)]) > 100.0);
    }

    #[test]
    fn rows_are_in_the_middle() {
        assert_eq!(rows(&[PLACE, PAIR], 1000.0), [vec![(0, 340.0), (1, 468.0)]]);
        for count in 1..=10 {
            let widths: Vec<f32> = std::iter::once(PLACE).chain((1..count).map(|i| if i % 3 == 0 { PLACE } else { PAIR })).collect();
            for available in [150.0, 620.0, 950.0] {
                let laid = rows(&widths, available);
                let all: Vec<usize> = laid.iter().flatten().map(|p| p.0).collect();
                assert_eq!(all, (0..count).collect::<Vec<_>>(), "everyone, in order");
                for row in laid {
                    let (first, last) = (row[0], row[row.len() - 1]);
                    let (left, right) = (first.1, available - last.1 - widths[last.0]);
                    if row.len() > 1 || widths[first.0] <= available {
                        assert!(left >= 0.0 && right >= 0.0 && (left - right).abs() <= 1.0, "{left} {right}");
                    }
                    assert!(row.windows(2).all(|p| p[0].1 + widths[p[0].0] <= p[1].1));
                }
            }
        }
    }

    #[test]
    fn the_count_has_those_here_but_not_the_player() {
        let here = |owner: &str| Friend { here: true, ..friend(owner, 0) };
        let away = friend("Jo", 0);
        assert_eq!(inside(&[here("Sam"), away.clone()]), "1 friend inside");
        assert_eq!(inside(&[here("Sam"), away.clone(), here("Kim")]), "2 friends inside");
        assert_eq!(inside(&[away]), "Nobody else inside right now");
    }

    #[test]
    fn the_send_button_says_how_it_went() {
        assert_eq!(button("Biscuit", false, None), ("Send Biscuit over".into(), true, None));
        assert!(!button("Biscuit", true, None).1, "appearing offline keeps it home");
        for how in [Sent::Sending, Sent::Ok, Sent::Already, Sent::No, Sent::Unsupported] {
            assert!(!button("Biscuit", false, Some(how)).1, "{how:?}");
        }
        assert!(button("Biscuit", false, Some(Sent::Failed)).1);
    }

    #[test]
    fn you_are_shown_as_friends_get_you() {
        let mut settings = Settings { install_id: "0".repeat(32), ..Settings::default() };
        settings.buddy.name = "Pixel".into();
        settings.pack_news = Some(PackNews { pack: "SMP".into(), version: "2".into(), verb: banada_core::pc_card::Verb::Updated, t: 100 });
        let pc = || Some(PcCard::default());
        let off = you(&settings, pc, None, 200).expect("a buddy");
        assert_eq!((off.pc, off.news, off.shares_pc, off.shares_news), (None, None, false, false));
        (settings.share_pc_card, settings.share_pack_activity) = (true, true);
        let on = you(&settings, pc, None, 200).expect("a buddy");
        assert_eq!((on.pc, on.news), (pc(), settings.pack_news.clone()));
        settings.skip_usage_id = true;
        assert!(you(&settings, pc, None, 200).is_none());
    }

    #[test]
    fn a_pc_in_plain_words() {
        let rows = pc_rows(&PcCard { processor: "Ryzen".into(), memory_gb: 16, ..PcCard::default() });
        let words: Vec<&str> = rows.iter().map(|r| r.1.as_str()).collect();
        assert_eq!(words, ["Ryzen", "Unknown", "16 GB", "Unknown"]);
    }

    #[test]
    fn progress_in_plain_words() {
        let f = friend("Sam", 1980);
        let d = Dressed::from_card(&f.card);
        let [grown, elder] = [Stage::Grown, Stage::Elder].map(|s| s.name(d.buddy.species));
        assert_eq!(facts(&f.card, &d), [&format!("{grown} · day 31"), &format!("{elder} in 149 days or sooner"), &format!("1 of {} achievements", Feat::ALL.len()), "Wearing its toque", "Best Snow Run: 1,980 m"]);
    }
}
