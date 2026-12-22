//! The friends' lineup on Home: everyone's buddy outside the igloo, the ones
//! whose owners have Banada running lit up, with what their PC is busy with
//! in a line under them. Pointing at one shows how far along
//! it is. Also the Snow Run board, from the same cards.
//!
//! Who opted in has more: a line under the buddy about the pack they just
//! installed or updated, and their PC in the card that opens on a click
//! (`friend_card`). "You" shows exactly what friends get. A friend's card also
//! sends the player's buddy over, with a treat if wanted.

use banada_core::{
    buddy::{growth, Card, Doing, Feat, Friend, NightBest, Stage, DAY_POINTS},
    pc_card::{PackNews, PcCard},
    song::Song,
    visit::Treat,
};
use banada_ui::{self as kit, buddy::{self as art, Dressed}, space, sprite::Pose, text_strong};
use eframe::egui::{self, pos2, vec2, Align, Align2, Layout, Rect, RichText, Sense, Stroke};

use crate::{
    games::visits,
    services::{
        friends::{self, Sent},
        settings::Settings,
    },
    shell::snow_run::metres,
};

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

/// Is a friend here right now? The Home igloo wakes up for one.
pub fn anyone_here(others: &[Friend]) -> bool {
    others.iter().any(|f| f.here)
}

/// A friend who is here has a little igloo and stands to the right of it; the
/// player (the big igloo is theirs) and those away stand alone. Returns how
/// wide the place is, and from its left where the buddy stands and the middle
/// of the igloo. The words go under the buddy.
fn spots(friend: bool, here: bool) -> (f32, f32, Option<f32>) {
    if friend && here {
        // In from the left, so it is nearer its own buddy than the neighbour's.
        (PAIR, PAIR - PLACE / 2.0, Some(IGLOO.x / 2.0 + 12.0))
    } else {
        (PLACE, PLACE / 2.0, None)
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

/// The words over the lineup: how many besides the player.
fn inside(others: usize) -> String {
    format!("{} inside", kit::plural(others, "friend"))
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
            let words = format!("With {} · {price}", treat.words());
            (treat, words, mine.treats_left > 0 && mine.shells >= price)
        })
    })
}

/// The player as friends get them.
pub struct You {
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
    pc: Option<&'a PcCard>,
    /// Only while it is fresh.
    news: Option<&'a PackNews>,
    song: Option<&'a Song>,
    /// Their Banada can take a treat.
    treats: bool,
    /// Best at yesterday's hands of the day.
    crown: bool,
}

impl Place<'_> {
    /// The line under its name.
    fn doing(&self) -> Option<&'static str> {
        if self.at_table { Some("At the Igloo 21 table") } else { self.status.map(Doing::label) }
    }

    fn dressed(&self) -> Dressed {
        Dressed { crown: self.crown, ..Dressed::from_card(self.card) }
    }
}

/// Nothing at all until there is someone besides the player. Returns the key
/// of the friend the player sends their buddy to, and the treat to go with it.
/// `short`: the window is low, so the village is drawn smaller.
#[allow(clippy::too_many_arguments)]
pub fn show(ui: &mut egui::Ui, mine: Option<&You>, others: &[Friend], moves: bool, now: u64, outing: &Outing, short: bool, crown: bool) -> Option<(String, Option<Treat>)> {
    if others.is_empty() {
        return None;
    }
    let me = mine.map(|y| Place { key: "", owner: "You", card: &y.card, here: true, status: None, at_table: false, pc: y.pc.as_ref(), news: y.news.as_ref(), treats: false, song: y.song.as_ref(), crown });
    let theirs = others.iter().map(|f| Place {
        key: &f.key,
        owner: owner(f),
        card: &f.card,
        here: f.here,
        status: f.status,
        at_table: f.at_table && f.here,
        pc: f.pc.as_ref(),
        news: f.news.as_ref().filter(|n| n.fresh(now)),
        song: f.song.as_ref().filter(|_| f.here),
        treats: f.treats,
        crown: f.crown,
    });
    let places: Vec<Place> = me.into_iter().chain(theirs).collect();
    // Whose card is open.
    let id = egui::Id::unique("friend-card");
    let mut open: Option<String> = ui.data(|d| d.get_temp(id));
    let mut send = None;
    // How large the figures are, and the room over their ground.
    let size = if short { 0.75 } else { 1.0 };
    let head = if short { 68.0 } else { HEAD_ROOM };
    let under = if short { 4.0 } else { UNDER };
    let widths: Vec<f32> = places.iter().map(|p| spots(!p.key.is_empty(), p.here).0).collect();
    let rows = rows(&widths, ui.available_width());
    // The count sits in the empty corner over the first row, or on a line of
    // its own when that row reaches that far.
    let count = inside(others.len());
    let job = kit::spaced_job(&count.to_uppercase(), kit::mono(12.0), kit::accent(), 0.2);
    let words_wide = ui.painter().layout_job(job).size().x;
    let beside = rows.first().and_then(|row| row.first()).is_some_and(|&(_, x)| x > words_wide + space::M);
    if !beside {
        kit::section_label(ui, &count);
        ui.add_space(space::S);
    }
    // Every row stands on ground as long as the widest row, so that a second
    // one doesn't float on a stub.
    let wide = rows
        .iter()
        .filter_map(|row| row.first().zip(row.last()).map(|(&(_, from), &(last, x))| x + widths[last] - from))
        .fold(0.0, f32::max);
    for (n, row) in rows.into_iter().enumerate() {
        if n > 0 {
            ui.add_space(space::M);
        }
        let mut words = WORDS - UNDER + under;
        if row.iter().any(|&(i, _)| places[i].doing().is_some()) {
            words += STATUS;
        }
        if row.iter().any(|&(i, _)| places[i].song.is_some()) {
            words += SONG;
        }
        if row.iter().any(|&(i, _)| places[i].news.is_some()) {
            words += NEWS;
        }
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), head + words), Sense::hover());
        if beside && n == 0 {
            let galley = ui.painter().layout_job(kit::spaced_job(&count.to_uppercase(), kit::mono(12.0), kit::accent(), 0.2));
            ui.painter().galley(rect.left_top() + vec2(0.0, space::S), galley, kit::accent());
        }
        // The ground the village stands on, as long as the village is wide.
        {
            let half = wide.min(rect.width()) / 2.0;
            let (from, to) = (rect.center().x - half, rect.center().x + half);
            let y = rect.top() + head + 1.0;
            kit::paint::neon_line(ui.painter(), vec![pos2(from, y), pos2(to, y)], 3.0, kit::pal::violet());
        }
        for (i, x) in row {
            let place = &places[i];
            let slot = Rect::from_min_size(pos2(rect.left() + x, rect.top()), vec2(widths[i], rect.height()));
            if one(ui, slot, place, moves, (head, under), size) {
                open = Some(place.key.to_owned());
            }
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

/// Whose, where there is little room. A friend who goes by someone else's
/// name comes as "Name (@username)": the username tells them apart.
fn told_apart(owner: &str) -> String {
    owner.rsplit_once(" (@").map_or_else(|| owner.to_owned(), |(_, user)| format!("@{}", user.trim_end_matches(')')))
}

/// One buddy outside, its ground `head` under the top of its place, its words
/// `under` their usual line and itself `size` times as large as on the board. True when it was clicked.
fn one(ui: &mut egui::Ui, rect: Rect, place: &Place, moves: bool, (head, under): (f32, f32), size: f32) -> bool {
    let dressed = place.dressed();
    // The aura of somebody who isn't here keeps still.
    let time = super::aura_time(ui, &dressed, moves && place.here);
    let painter = ui.painter();
    let alpha = if place.here { 1.0 } else { 0.45 };
    let (_, stands, igloo) = spots(!place.key.is_empty(), place.here);
    let foot = pos2(rect.left() + stands, rect.top() + head);
    if let Some(x) = igloo {
        let house = IGLOO * size;
        let house = Rect::from_min_size(pos2(rect.left() + x - house.x / 2.0, foot.y - house.y), house);
        art::paint_little_igloo(painter, house, art::glow_color(dressed.buddy.glow));
    }
    let stand = super::standing(&dressed, foot, SIZE * size * dressed.relative_size());
    art::paint_stage(painter, &dressed, stand, SIZE * size, Pose { alpha, ..Pose::default() }, time);
    let color = if place.here { kit::pal::warm_white() } else { kit::pal::muted() };
    painter.text(foot + vec2(0.0, 13.0 + under), Align2::CENTER_CENTER, &place.card.name, text_strong(14.0), color);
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
        ui.label(RichText::new("Click for the whole card").color(kit::accent()));
    });
    clicked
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
    let time = super::aura_time(ui, &dressed, moves && place.here);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(PLACE, TALL), Sense::hover());
        let foot = pos2(rect.center().x, rect.bottom() - 4.0);
        art::paint_stage(ui.painter(), &dressed, super::standing(&dressed, foot, SIZE * dressed.relative_size()), SIZE, Pose::default(), time);
        ui.add_space(space::S);
        ui.vertical(|ui| {
            ui.add_space(space::XL);
            ui.label(RichText::new(&place.card.name).font(text_strong(20.0)).color(kit::pal::warm_white()));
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
pub fn days_until(next: Stage, points: u32) -> usize {
    next.from_points().saturating_sub(points).div_ceil(DAY_POINTS) as usize
}

fn facts(card: &Card, d: &Dressed) -> Vec<String> {
    let mut lines = vec![format!("{} · day {}", d.age_name(), card.days.max(1))];
    if let Some(next) = d.stage.next().filter(|_| !d.night) {
        lines.push(format!("{} in {} or sooner", next.name(d.buddy.species), kit::plural(days_until(next, growth(card.days, card.extra)), "day")));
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

/// One line of a board: the buddy, whose it is, and the score on the right.
/// Returns the line and how wide the score is.
pub fn board_row(ui: &mut egui::Ui, width: f32, name: &str, buddy: &Dressed, score: &str, color: egui::Color32) -> (Rect, f32) {
    let (row, _) = ui.allocate_exact_size(vec2(width, 50.0), Sense::hover());
    let painter = ui.painter();
    art::paint_buddy(painter, buddy, row.left_center() + vec2(17.0, 17.0), 34.0, Pose::default());
    let words = painter.layout_job(kit::spaced_job(&score.to_uppercase(), kit::mono(12.0), color, 0.14));
    let size = words.size();
    // Room for what a board may put left of the score.
    let room = row.width() - 46.0 - size.x - 12.0 - 64.0;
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
        Friend { key: owner.into(), owner: owner.into(), card, here: false, treats: false, status: None, pc: None, news: None, song: None, crown: false, at_table: false }
    }

    #[test]
    fn a_shared_name_is_told_apart_under_the_buddy() {
        assert_eq!(told_apart("Sam"), "Sam");
        assert_eq!(told_apart("Sam (@mallory)"), "@mallory");
        assert_eq!(told_apart("Sam (@sam) (@eve)"), "@eve");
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
    fn a_little_igloo_and_its_buddy_dont_overlap() {
        for (friend, here) in [(false, true), (true, false)] {
            assert_eq!(spots(friend, here), (PLACE, PLACE / 2.0, None));
        }
        let (width, stands, Some(igloo)) = spots(true, true) else { panic!("a friend who is here has an igloo") };
        let igloo = Rect::from_min_max(pos2(igloo - IGLOO.x / 2.0, TALL - IGLOO.y), pos2(igloo + IGLOO.x / 2.0, TALL));
        // The biggest buddy there is, an elder: its body fills about this
        // much of its drawing.
        let own = SIZE * 132.0 / 116.0 * 0.7;
        let buddy = Rect::from_min_max(pos2(stands - own / 2.0, TALL - own), pos2(stands + own / 2.0, TALL));
        assert!(!igloo.intersects(buddy), "{igloo:?} {buddy:?}");
        // Both inside the place, and so are the words under the buddy.
        assert!(igloo.left() >= 0.0 && buddy.right() <= width);
        assert!(stands + (PLACE - 8.0) / 2.0 <= width);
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
    fn the_count_leaves_the_player_out() {
        assert_eq!(inside(1), "1 friend inside");
        assert_eq!(inside(2), "2 friends inside");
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
        let [young, grown] = [Stage::Fledgling, Stage::Grown].map(|s| s.name(d.buddy.species));
        assert_eq!(facts(&f.card, &d), [&format!("{young} · day 31"), &format!("{grown} in 55 days or sooner"), &format!("1 of {} achievements", Feat::ALL.len()), "Wearing its toque", "Best Snow Run: 1 980 m"]);
    }
}
