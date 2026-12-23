//! The game room: the games at the shared table (`banada_core::rooms`), with
//! friends over the site or against their buddies on this PC.

use banada_core::shells::Shells;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use banada_core::{
    buddy::{Friend, Stage, Temper},
    gamenight::{Due, NightAsk, NightState, Phase, Rsvp},
    gamenight_result::NightGame,
    pot::{Pot, MOST_SEATS},
    open_games::Closed,
    rooms::{Answer, Ask, BotStyle, GameKind, Room, RoomView, Saved, KINDS},
};
use banada_ui::{self as kit, buddy::Dressed, space, text, text_strong};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Painter, Rect, RichText};
use serde_json::Value;

use super::levels;

mod arrivals;
pub(crate) mod board;
mod lines;
#[cfg(test)]
mod made_up;
mod night;
mod pot;
#[cfg(test)]
mod random;
#[cfg(test)]
mod shelf_tests {
    use super::*;

    #[test]
    fn every_game_with_a_screen_has_a_tile() {
        let tiles = shelf();
        for kind in kinds().filter(|k| screen(k.game).is_some()) {
            assert!(tiles.iter().any(|t| t.0 == Choice::Table(kind.game)), "{}", kind.name);
        }
        assert_eq!(tiles[0].0, Choice::Page(Page::Igloo21));
        assert_eq!(tiles[1].0, Choice::Page(Page::Holdem));
        // Chess and the two ridden alone are up front with the card tables.
        let front: Vec<Choice> = tiles.iter().take(FEATURED).map(|t| t.0).collect();
        assert_eq!(front[2..], [Choice::Table(NightGame::Chess), Choice::Page(Page::PolarPulse), Choice::Page(Page::SnowRun)]);
    }
}
pub mod screens;
pub mod shelf;
pub mod talk;
pub use lines::at_table;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod real;

use self::screens::{screen, Look, Screen, SeatFace, Seated};
use super::{all_games_pressed, grid, header, page_frame, pick_box, pictures, place_color, press_give, Desk, Page, Who};
use crate::{
    games::{
        economy,
        save::{Igloo, IglooSave},
        stats,
    },
    services::{
        notify::{Level, Notifications},
        rooms::Service,
    },
    shell::{
        buddy::{self, lineup, Opened},
        Nav,
    },
};

/// Rooms on this PC count from here, so they never meet the site's ids.
const SOLO: u64 = 1 << 62;
/// The player's seat in a room on this PC.
const ME: &str = "you";
const SOLO_FILE: &str = "rooms.json";
/// The site's last word on which games are closed here.
const CLOSED_FILE: &str = "open_games.json";

/// Something a friend did, for a pop-up.
pub struct News {
    /// The friend who opened a table (the pop-up limit is per friend).
    pub key: Option<String>,
    pub title: String,
    pub body: String,
}

/// A tile on the game room's shelf.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Choice {
    /// A card table with a page of its own.
    Page(Page),
    /// A game at the shared table.
    Table(NightGame),
}

/// A tile's line drawing.
type Picture = fn(&Painter, Rect, Color32);

/// Wider than this and the tables are a column beside the shelf.
const WIDE_ROOM: f32 = 1100.0;
/// Lower than this and a board has the whole page.
const LOW_ROOM: f32 = 800.0;

/// How many of the shelf's tiles are up front, on a row of their own.
const FEATURED: usize = 5;

/// Tiles of games that are held back aren't there at all.
fn shown(held: &BTreeSet<NightGame>) -> Vec<(Choice, &'static str, Color32, Picture)> {
    let mut tiles = shelf();
    tiles.retain(|t| !matches!(t.0, Choice::Table(game) if held.contains(&game)));
    tiles
}

/// How many of the shown tiles belong on the front row.
fn front_of(tiles: &[(Choice, &'static str, Color32, Picture)], held: &BTreeSet<NightGame>) -> usize {
    let gone = shelf().iter().take(FEATURED).filter(|t| matches!(t.0, Choice::Table(game) if held.contains(&game))).count();
    (FEATURED - gone).min(tiles.len())
}

/// What there is to play. First the ones up front: the two card tables,
/// chess, and the two games the player rides alone. Then every other game
/// with a screen, and last and quietest the odds.
fn shelf() -> Vec<(Choice, &'static str, Color32, Picture)> {
    let page = |page: Page, name: &'static str, picture: Picture| (Choice::Page(page), name, place_color(page), picture);
    let table = |k: &GameKind| look_of(k.game).map(|look| (Choice::Table(k.game), k.name, (look.color)(), look.picture));
    [page(Page::Igloo21, "Igloo 21", pictures::igloo21), page(Page::Holdem, "Igloo Hold'em", pictures::holdem)]
        .into_iter()
        .chain(kinds().filter(|k| k.game == NightGame::Chess).filter_map(table))
        .chain([page(Page::PolarPulse, "Polar Pulse", pictures::polar_pulse), page(Page::SnowRun, "Snow Run", pictures::snow_run)])
        .chain(kinds().filter(|k| k.game != NightGame::Chess).filter_map(table))
        .chain([(Choice::Page(Page::Fair), "Fair games", kit::pal::muted(), pictures::fair as Picture)])
        .collect()
}

/// The games there are (in tests, made-up ones stand in for some: `made_up`).
fn kinds() -> impl Iterator<Item = &'static GameKind> {
    #[cfg(test)]
    let more: &[GameKind] = &made_up::KINDS;
    #[cfg(not(test))]
    let more: &[GameKind] = &[];
    KINDS.iter().filter(|k| more.iter().all(|m| m.game != k.game)).chain(more)
}

fn kind_of(game: NightGame) -> Option<&'static GameKind> {
    kinds().find(|k| k.game == game)
}

/// How a game looks, if this app has a screen for it.
fn look_of(game: NightGame) -> Option<Look> {
    screen(game).map(|s| s.0)
}

#[derive(Default)]
pub struct GameRoom {
    service: Option<Service>,
    /// Games against buddies.
    solo: Vec<Room>,
    solo_dir: Option<PathBuf>,
    /// The games held back from this player, and those they have ahead of
    /// friends. Kept, so that it holds while the site can't be reached.
    closed: Closed,
    /// Games newly opened, for Home's line.
    arrivals: arrivals::Arrivals,
    /// The table on screen, and its game's screen.
    at: Option<(u64, Option<Box<dyn Screen>>)>,
    screens: BTreeMap<u64, Box<dyn Screen>>,
    /// Tables already told of; `None` until the first answer.
    known: Option<BTreeSet<u64>>,
    news: Vec<News>,
    /// The night last told of: its hour, and whether its doors were.
    told_night: Option<(u64, bool)>,
    picking: night::Picking,
    /// The game picked on the shelf.
    chosen: Option<NightGame>,
    /// It was picked in this frame: bring its card into view.
    just_picked: bool,
    /// Where the night sends the player.
    go: Option<Page>,
    /// A made-up night, for looking at the screen.
    #[cfg(feature = "ui-testing")]
    pretend: Option<NightState>,
    /// A table just asked for: shown when it arrives.
    wanted: Option<NightGame>,
    on_screen: bool,
    /// Boards and Thaw & Order.
    pub side: board::Side,
    /// Playing for shells.
    pots: pot::Pots,
}

/// `pick_box` without the box, until it is chosen or pointed at.
fn quiet_box(ui: &mut egui::Ui, rect: Rect, id: (&'static str, usize), name: &str, on: bool) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    if on {
        kit::paint::neon_rect(ui.painter(), rect, 1.0, kit::accent(), 0.5);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, kit::radius::BUTTON, kit::accent().gamma_multiply(0.07));
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn dice(n: u32) -> u32 {
    let mut bytes = [0; 8];
    let _ = getrandom::fill(&mut bytes);
    (u64::from_le_bytes(bytes) % u64::from(n.max(1))) as u32
}

fn style(d: &Dressed) -> BotStyle {
    BotStyle { temper: d.buddy.temper, skill: d.stage as u8 }
}

impl GameRoom {
    pub fn new(data_dir: Option<PathBuf>) -> Self {
        let saved: Vec<Saved> = data_dir
            .as_ref()
            .and_then(|d| std::fs::read(d.join(SOLO_FILE)).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let solo = saved.into_iter().filter_map(|s| Room::load(s, kind_of)).collect();
        let closed = data_dir
            .as_ref()
            .and_then(|d| std::fs::read(d.join(CLOSED_FILE)).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_else(Closed::at_first);
        let arrivals = arrivals::Arrivals::load(data_dir.as_deref());
        GameRoom { solo, solo_dir: data_dir, closed, arrivals, ..Default::default() }
    }

    /// Home's line about newly opened games, until the room has been seen.
    pub fn new_at_the_table(&self) -> Option<String> {
        let names: Vec<&str> = kinds().filter(|k| self.arrivals.fresh.contains(&k.game)).map(|k| k.name).collect();
        arrivals::words(&names)
    }

    fn heard_closed(&mut self, closed: &Closed) {
        if self.arrivals.heard(&closed.held) {
            self.arrivals.save(self.solo_dir.as_deref());
        }
        if *closed == self.closed {
            return;
        }
        self.closed = closed.clone();
        if self.chosen.is_some_and(|g| self.closed.held.contains(&g)) {
            self.chosen = None;
        }
        let Some(dir) = &self.solo_dir else { return };
        if let Ok(bytes) = serde_json::to_vec(&self.closed) {
            let tmp = dir.join("open_games.tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(&tmp, dir.join(CLOSED_FILE));
            }
        }
    }

    fn save_solo(&self) {
        let Some(dir) = &self.solo_dir else { return };
        let saved: Vec<Saved> = self.solo.iter().map(Room::save).collect();
        if let Ok(bytes) = serde_json::to_vec(&saved) {
            let tmp = dir.join("rooms.tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(&tmp, dir.join(SOLO_FILE));
            }
        }
    }

    /// The player went to another page.
    pub fn left(&mut self) {
        (self.on_screen, self.pots.leaving) = (false, None);
    }

    /// Every frame, on any page and in the tray: hear the site, settle the
    /// pots, and pay what the Walrus owes. `signed_in`: there is an account or
    /// an approved PC to ask with. Returns what to pop up.
    pub(super) fn poll(&mut self, ctx: &egui::Context, signed_in: bool, igloo: &mut Igloo, friends: &[Friend], notes: &mut Notifications) -> Vec<News> {
        self.pay_solo(igloo, notes);
        self.count_solo(igloo);
        if !signed_in {
            self.give_up_pot(false, igloo, notes);
            return Vec::new();
        }
        let service = self.service.get_or_insert_with(Service::default);
        service.hear();
        if let Some(sure) = service.take_fresh() {
            // A seat still on its way may not be missed yet.
            let sure = sure && self.pots.pending.is_none() && !service.posting();
            if let Some(answer) = service.answer() {
                let answer = answer.clone();
                if let Some(closed) = &answer.closed {
                    self.heard_closed(closed);
                }
                self.heard_rooms(&answer, igloo.get(), friends);
                self.heard_night(&answer.night, friends);
                self.settle_pots(&answer, sure, igloo, notes);
                self.pay(&answer.night.dues, igloo, notes);
                for room in &answer.rooms {
                    if stats::room_due(igloo.get(), room) {
                        igloo.update(|i| stats::room(i, room, false));
                    }
                }
            }
        }
        self.give_up_pot(true, igloo, notes);
        self.send_pots(ctx, igloo, notes);
        // Held while a table is on screen or a buy-in is down; else looked at
        // once a minute, so that an invitation or a turn is heard of.
        let watch = self.on_screen || economy::pot::held(igloo.get(), economy::pot::Whose::Room).is_some();
        if let Some(service) = &mut self.service {
            if let Some(wait) = service.go(watch, true, move_on(ctx)) {
                ctx.request_repaint_after(wait);
            }
        }
        std::mem::take(&mut self.news)
    }

    /// Games against buddies are paid here: the site never sees them.
    fn pay_solo(&mut self, igloo: &mut Igloo, notes: &mut Notifications) {
        let done: Vec<(u64, bool)> = self.solo.iter().filter_map(|r| Some((r.id, r.won(ME)?))).filter(|d| !igloo.get().room_paid.contains(&d.0)).collect();
        for (id, won) in done {
            self.tell_owner(id, won);
            let shells = igloo.update(|i| economy::solo_game(i, id, won));
            self.tell_away(id, won);
            if !shells.is_zero() {
                notes.push(Level::Success, format!("Mr. Walrus paid you {} shells", shells.words()), "For your first game against the buddies today.");
            }
        }
    }

    /// The friend whose buddy was played against hears how it went.
    fn tell_away(&self, id: u64, won: bool) {
        // Chess says its own (`tell_owner`).
        let Some(room) = self.solo.iter().find(|r| r.id == id && r.kind().game != NightGame::Chess) else { return };
        let winners = room.shown(ME, now_ms()).winners;
        let real = |i: usize| room.seats().get(i).filter(|s| s.buddy.is_some() && !s.key.starts_with("twin-"));
        // The buddy that won; if the player did, the first one at the table.
        let buddy = if won { (0..room.seats().len()).find_map(real) } else { winners.first().and_then(|&w| real(w)) };
        if let (Some(buddy), Some(game)) = (buddy, serde_json::to_value(room.kind().game).ok().as_ref().and_then(Value::as_str)) {
            crate::services::talk::post_away(game, &buddy.key, won);
        }
    }

    /// The play counters of the games against buddies.
    fn count_solo(&mut self, igloo: &mut Igloo) {
        let now = now_ms();
        for room in self.solo.iter().filter(|r| r.over() || r.kind().game == NightGame::Dice) {
            let shown = room.shown(ME, now);
            if stats::room_due(igloo.get(), &shown) {
                igloo.update(|i| stats::room(i, &shown, true));
            }
        }
    }

    /// A friend hears that their buddy was played at chess while they were out.
    fn tell_owner(&self, id: u64, won: bool) {
        let Some(room) = self.solo.iter().find(|r| r.id == id && r.kind().game == NightGame::Chess) else { return };
        let shown = room.shown(ME, now_ms());
        // Mr. Walrus sitting in is nobody's buddy.
        if shown.view.as_ref().is_some_and(|v| v["strength"] == "walrus") {
            return;
        }
        for seat in shown.seats.iter().filter(|s| s.buddy && !s.key.starts_with("twin-")) {
            crate::services::talk::post_away("chess", &seat.key, won);
        }
    }

    fn heard_rooms(&mut self, answer: &Answer, save: &IglooSave, friends: &[Friend]) {
        let mine = answer.rooms.iter().filter(|r| r.your.is_some()).map(|r| r.id);
        // Shells are being played for: say so to one who is elsewhere.
        let playing = answer.rooms.iter().find(|r| r.stake.is_some() && r.your.is_some() && r.started && !r.over && !r.settling);
        if let Some(room) = playing.filter(|r| self.pots.started != Some(r.id)) {
            self.pots.started = Some(room.id);
            if let (false, Some(kind)) = (self.on_screen, kind_of(room.game)) {
                self.news.push(News { key: None, title: "Your game has started".to_owned(), body: format!("{}, for the pot. Three missed turns and you're out.", kind.name) });
            }
        }
        let asked: Vec<&RoomView> = answer.rooms.iter().filter(|r| !r.started && r.your.is_none()).collect();
        if let Some(known) = &self.known {
            for room in asked.iter().filter(|r| !known.contains(&r.id)) {
                let friend = friends.iter().find(|f| Some(&f.key) == room.host.as_ref());
                if let (Some(friend), Some(kind)) = (friend, kind_of(room.game)) {
                    let seat = room.stake.map_or_else(|| "Pull up a chair.".to_owned(), |n| format!("Your seat: {}.", pot::quote(save, n)));
                    self.news.push(News { key: Some(friend.key.clone()), title: format!("{} opened a table", lineup::owner(friend)), body: format!("{} in the game room. {seat}", kind.name) });
                }
            }
        }
        let seen: Vec<u64> = asked.iter().map(|r| r.id).chain(mine).collect();
        self.known.get_or_insert_with(BTreeSet::new).extend(seen);
    }

    /// Two pop-ups a night: it was called, and its doors opened.
    fn heard_night(&mut self, state: &NightState, friends: &[Friend]) {
        let Some(night) = &state.night else { return };
        let told = self.told_night.filter(|t| t.0 == night.at);
        let open = night.phase != Phase::Planned;
        let caller = friends.iter().find(|f| f.key == night.caller);
        if told.is_none() && !open && night.caller != state.you {
            let who = caller.map_or("A buddy", |f| f.card.name.as_str());
            self.news.push(News { key: None, title: format!("Game night {}", night::when(night.at, state.now)), body: format!("{who} saved you a chair.") });
        }
        let coming = night.guest(&state.you).is_some_and(|g| matches!(g.rsvp, Some(Rsvp::In | Rsvp::Maybe)) && !g.seated);
        if open && !told.is_some_and(|t| t.1) && coming {
            self.news.push(News { key: None, title: "Game night is starting".to_owned(), body: "Your buddy is at the table. Take your seat.".to_owned() });
        }
        self.told_night = Some((night.at, open));
    }

    /// Pay once, save, and only then say so to the site.
    fn pay(&mut self, dues: &[Due], igloo: &mut Igloo, notes: &mut Notifications) {
        if dues.is_empty() {
            return;
        }
        let shells = igloo.update(|i| dues.iter().map(|d| economy::room_due(i, d)).sum::<Shells>());
        if !shells.is_zero() {
            let night = dues.iter().any(|d| d.night);
            let why = if night { "For game night." } else { "For playing with the boys." };
            notes.push(Level::Success, format!("Mr. Walrus paid you {} shells", shells.words()), why);
        }
        if igloo.on_disk() {
            self.send(Ask::Night { ask: NightAsk::Got { dues: dues.iter().map(|d| d.id).collect() } });
        }
    }

    /// Off to the night's game: the two card tables have pages of their own.
    /// A night's table is never one for the pot.
    fn play_night(&mut self, game: NightGame) {
        match game {
            NightGame::Holdem => self.go = Some(Page::Holdem),
            NightGame::Igloo21 => self.go = Some(Page::Igloo21),
            game => {
                let there = self.service.as_ref().and_then(Service::answer).and_then(|a| {
                    let mut of = a.rooms.iter().filter(|r| r.game == game && !r.over);
                    of.find(|r| r.your.is_some() || (!r.started && r.stake.is_none())).cloned()
                });
                match there {
                    Some(room) => {
                        if room.your.is_none() {
                            self.send(Ask::Sit { room: room.id, pot: None });
                        }
                        self.at = Some((room.id, None));
                    }
                    None if kind_of(game).is_none_or(|k| k.pot != Pot::Only) => {
                        self.send(Ask::Open { game, invite: Vec::new(), options: Value::Null, pot: None });
                        self.wanted = Some(game);
                    }
                    None => {}
                }
            }
        }
    }

    /// Move the buddies in games on this PC.
    fn tick_solo(&mut self, ctx: &egui::Context) {
        let now = now_ms();
        let mut changed = false;
        for room in &mut self.solo {
            changed |= room.tick(now, &mut dice);
            let _ = room.take_finished();
            if let Some(due) = room.next_due() {
                ctx.request_repaint_after(Duration::from_millis(due.saturating_sub(now).max(20)));
            }
        }
        if changed {
            self.save_solo();
            ctx.request_repaint();
        }
    }

    fn open_solo(&mut self, game: NightGame, options: Value, desk: &Desk, friends: &[Friend]) {
        let Some(kind) = kind_of(game).filter(|k| k.pot != Pot::Only && !self.closed.held.contains(&k.game)) else { return };
        let mut options = options;
        if let Value::Object(o) = &mut options {
            // A game on this PC: chess has no clock then.
            o.insert("solo".to_owned(), true.into());
        }
        let now = now_ms();
        let id = SOLO + now;
        // The rules are told it is solo; "Play again" asks the same again.
        let mut told = options.as_object().cloned().unwrap_or_default();
        told.insert("solo".to_owned(), Value::Bool(true));
        let mut room = Room::open(id, kind, ME, Vec::new(), Value::Object(told), now);
        let mut pals: Vec<(String, BotStyle)> = friends.iter().map(|f| (f.key.clone(), style(&Dressed::from_card(&f.card)))).collect();
        // No friends yet: the player's own buddy's twin makes up the numbers.
        let own = style(&desk.dressed());
        let buddies = kind.solo_buddies.max(kind.min.saturating_sub(1)).max(1);
        for i in pals.len()..buddies {
            pals.push((format!("twin-{i}"), BotStyle { temper: if own.temper == Temper::Chatty { Temper::Nosy } else { Temper::Chatty }, skill: Stage::Fledgling as u8 }));
        }
        if room.start(ME, &pals, buddies, now, &mut dice) {
            // One game of a kind against buddies: the new one replaces it.
            self.solo.retain(|r| r.kind().game != game);
            self.solo.push(room);
            self.at = Some((id, None));
            self.save_solo();
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<Nav> {
        self.on_screen = true;
        if !self.arrivals.fresh.is_empty() {
            self.arrivals.fresh.clear();
            self.arrivals.save(self.solo_dir.as_deref());
        }
        self.tick_solo(ui.ctx());
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        // In a low window the header gives its room to the board.
        let low = ui.available_height() < LOW_ROOM;
        if let Some(id) = self.roomy_table(low) {
            // All the page is the game's; it scrolls only if zoomed very far.
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(12).show(ui, |ui| self.table(ui, id, desk, friends));
            });
            return;
        }
        kit::page_scroll(ui, |ui| {
            let who = Who::of(desk.settings.get());
            nav = header(ui, Page::GameNight, "Play with the boys", "Mr. Walrus's game room", desk.igloo.get(), &who);
            if all_games_pressed(ui.ctx()) {
                self.at = None;
            }
            match self.at.as_ref().map(|a| a.0) {
                Some(id) if self.room(id).is_some() => self.table(ui, id, desk, friends),
                _ if { self.side.held.clone_from(&self.closed.held); self.side.show(ui, desk, friends) } => {}
                _ => {
                    // A table asked for a moment ago, now there.
                    self.arrive();
                    let width = ui.available_width();
                    if width < WIDE_ROOM {
                        self.night(ui, desk, friends);
                        self.tables(ui, desk, friends);
                        nav = self.list(ui, desk).or(nav.take());
                        if let Some((card, picked)) = self.pick(ui, desk, friends) {
                            // Into view, where the window is low.
                            if picked {
                                let how = if desk.moves { egui::style::ScrollAnimation::default() } else { egui::style::ScrollAnimation::none() };
                                card.scroll_to_me_animation(None, how);
                            }
                        }
                    } else {
                        // The games on the left; what is going on, on the right.
                        let right = (width * 0.3).clamp(340.0, 480.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = space::XL;
                            ui.vertical(|ui| {
                                ui.set_width(width - right - space::XL);
                                nav = self.list(ui, desk).or(nav.take());
                            });
                            ui.vertical(|ui| {
                                ui.set_width(right);
                                self.night(ui, desk, friends);
                                self.tables(ui, desk, friends);
                                self.pick(ui, desk, friends);
                            });
                        });
                    }
                }
            }
        })});
        nav.or_else(|| self.go.take().map(Nav::Go))
    }

    /// The table on screen, if its game is on and wants the whole page: always,
    /// or because the window is `low`.
    fn roomy_table(&self, low: bool) -> Option<u64> {
        let room = self.room(self.at.as_ref()?.0)?;
        (room.started && screen(room.game).is_some_and(|s| low || s.1.roomy())).then_some(room.id)
    }

    fn arrive(&mut self) {
        let Some(game) = self.wanted else { return };
        let mine = self.service.as_ref().and_then(Service::answer).and_then(|a| a.rooms.iter().find(|r| r.game == game && r.your.is_some() && !r.over).map(|r| r.id));
        if let Some(id) = mine {
            self.at = Some((id, None));
            self.wanted = None;
        }
    }

    fn room(&self, id: u64) -> Option<RoomView> {
        if id >= SOLO {
            return self.solo.iter().find(|r| r.id == id).map(|r| r.shown(ME, now_ms()));
        }
        self.service.as_ref()?.answer()?.rooms.iter().find(|r| r.id == id).cloned()
    }

    fn send(&mut self, ask: Ask) {
        if let Some(service) = &mut self.service {
            service.send(ask);
            service.retry();
        }
    }

    /// `night <state>` of the screen tests: what the site might say, with
    /// the lineup's friends at the table.
    #[cfg(feature = "ui-testing")]
    pub(super) fn test_night(&mut self, state: &str, friends: &[Friend]) {
        use banada_core::gamenight::{Guest, NightView};
        let now = now_ms() / 1000;
        let phase = match state {
            "planned" => Some(Phase::Planned),
            "doors" => Some(Phase::Doors),
            "playing" => Some(Phase::Playing),
            _ => None,
        };
        let guest = |key: &str, i: usize| {
            let votes = if i % 2 == 0 { vec![NightGame::Holdem] } else { vec![NightGame::Igloo21, NightGame::Holdem] };
            let rsvp = Some(if i == 3 { Rsvp::Maybe } else { Rsvp::In });
            Guest { key: key.to_owned(), rsvp, votes, seated: phase != Some(Phase::Planned) && i < 3, ..Default::default() }
        };
        let night = phase.map(|phase| NightView {
            at: if phase == Phase::Planned { now + 7 * 3600 } else { now },
            caller: friends.first().map_or_else(String::new, |f| f.key.clone()),
            phase,
            guests: std::iter::once("me").chain(friends.iter().map(|f| f.key.as_str())).enumerate().map(|(i, k)| guest(k, i)).collect(),
            game: (phase == Phase::Playing).then(|| "igloo21".to_owned()),
            round: 4,
        });
        let crown = friends.get(1).map(|f| f.key.clone()).into_iter().collect();
        self.pretend = (state != "off").then(|| NightState { night, crown, won: 2, you: "me".to_owned(), now, ..Default::default() });
    }

    /// `board <game>` of the screen tests: a game against buddies, also of one
    /// that is still held.
    #[cfg(feature = "ui-testing")]
    pub(super) fn test_board(&mut self, game: NightGame, settings: &crate::services::settings::SettingsStore, friends: &[Friend]) -> bool {
        self.closed.held.remove(&game);
        let Some(kind) = kind_of(game) else { return false };
        let id = SOLO + now_ms();
        let mut room = Room::open(id, kind, ME, Vec::new(), serde_json::json!({ "solo": true }), now_ms());
        let own = style(&buddy::of(settings.get()));
        let mut pals: Vec<(String, BotStyle)> = friends.iter().map(|f| (f.key.clone(), style(&Dressed::from_card(&f.card)))).collect();
        let buddies = kind.solo_buddies.max(kind.min.saturating_sub(1)).max(1);
        pals.extend((pals.len()..buddies).map(|i| (format!("twin-{i}"), BotStyle { temper: own.temper, skill: Stage::Fledgling as u8 })));
        // Drawing is for friends only: the lineup sits down.
        if kind.fill == 0 {
            for (key, _) in pals.iter().take(3) {
                room.sit(key, now_ms());
            }
        }
        if !room.start(ME, &pals, buddies, now_ms(), &mut dice) {
            return false;
        }
        self.solo.retain(|r| r.kind().game != game);
        self.solo.push(room);
        self.at = Some((id, None));
        true
    }

    /// A made-up game against a buddy, for the screen tests: `saved` is a
    /// room as written down, without its id and time.
    #[cfg(feature = "ui-testing")]
    pub(super) fn test_put(&mut self, mut saved: Value, screen: Box<dyn Screen>) -> bool {
        let id = SOLO + now_ms();
        saved["id"] = id.into();
        saved["seats"][0]["key"] = ME.into();
        saved["players"] = serde_json::json!([ME]);
        let Some(room) = serde_json::from_value::<Saved>(saved).ok().and_then(|s| Room::load(s, kind_of)) else { return false };
        self.solo.retain(|r| r.kind().game != room.kind().game);
        self.solo.push(room);
        self.at = Some((id, Some(screen)));
        true
    }

    /// Game Night, once the site has been heard.
    fn night(&mut self, ui: &mut egui::Ui, desk: &Desk, friends: &[Friend]) {
        let heard = self.service.as_ref().and_then(Service::answer).map(|a| a.night.clone());
        #[cfg(feature = "ui-testing")]
        let heard = self.pretend.clone().or(heard);
        let Some(state) = heard else { return };
        // The night is everyone's, so nothing closed to friends is voted on.
        let hidden: BTreeSet<NightGame> = self.closed.held.union(&self.closed.early).copied().collect();
        match night::show(ui, &state, &mut self.picking, &hidden, desk, friends) {
            Some(night::Press::Ask(ask)) => self.send(Ask::Night { ask }),
            Some(night::Press::Play(game)) => self.play_night(game),
            None => {}
        }
        // Countdowns move.
        ui.ctx().request_repaint_after(Duration::from_secs(20));
        ui.add_space(space::M);
    }

    /// The tables there are.
    fn tables(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) {
        let here: Vec<RoomView> = self
            .solo
            .iter()
            .filter(|r| !self.closed.held.contains(&r.kind().game))
            .map(|r| r.shown(ME, now_ms()))
            .chain(self.service.as_ref().and_then(Service::answer).into_iter().flat_map(|a| a.rooms.clone()))
            .collect();
        for room in &here {
            let Some(kind) = kind_of(room.game) else { continue };
            let names: Vec<String> = room.seats.iter().enumerate().map(|(i, _)| face(room, i, desk, friends).name).collect();
            // The buy-in still to be paid to sit down here.
            let buy = room.stake.filter(|_| room.your.is_none() && !room.started);
            let why = buy.and_then(|n| self.off(desk.igloo.get(), n));
            kit::card(ui, |ui| {
                // The button first, so that many names wrap beside it rather
                // than push it out of the column.
                let label = match () {
                    _ if room.your.is_some() && room.your.is_some_and(|s| room.turn.contains(&s)) => "Your move".to_owned(),
                    _ if room.your.is_some() => "Open".to_owned(),
                    _ if !room.started => buy.map_or("Join", |_| pot::SIT).to_owned(),
                    _ => "Watch".to_owned(),
                };
                kit::split_row(
                    ui,
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(kind.name).font(text_strong(16.0)));
                            ui.label(RichText::new(names.join(", ")).font(text(13.0)).color(kit::pal::muted()));
                        });
                    },
                    |ui| {
                        let may = room.your.is_some() || !room.started || room.view.is_some();
                        let can = buy.is_none() || (why.is_none() && self.free());
                        if may && kit::secondary_button(ui, &label, can) {
                            if room.your.is_none() && !room.started {
                                self.sit(desk.igloo, room);
                            }
                            self.at = Some((room.id, None));
                        }
                    },
                );
                if room.settling {
                    pot::note(ui, "Counting the pot.");
                } else if let Some(stake) = room.stake {
                    if let Some(line) = pot::pot_line(desk.igloo.get(), room, stake) {
                        pot::note(ui, &line);
                    }
                    if let Some(why) = &why {
                        pot::note(ui, why);
                    }
                }
            });
            ui.add_space(space::S);
        }
    }

    /// The games to open.
    fn list(&mut self, ui: &mut egui::Ui, desk: &Desk) -> Option<Nav> {
        let who = Who::of(desk.settings.get());
        let mut nav = None;
        let mut picked = false;
        let opened = who.opened;
        let tiles = shown(&self.closed.held);
        let (front, more) = tiles.split_at(front_of(&tiles, &self.closed.held));
        let mut tile = |ui: &mut egui::Ui, rect: Rect, id: (&'static str, usize), &(choice, name, color, picture): &(Choice, &'static str, Color32, Picture), big: bool| {
            let on = matches!(choice, Choice::Table(game) if self.chosen == Some(game));
            let open = match choice {
                Choice::Page(page) => opened.has(page),
                Choice::Table(_) => true,
            };
            // The many smaller ones are boxed only when pointed at.
            let response = if big { pick_box(ui, rect, id, name, on, open) } else { quiet_box(ui, rect, id, name, on) };
            let give = press_give(ui, &response, open && desk.moves);
            let rect = rect.shrink(give);
            let color = if open { color } else { color.gamma_multiply(0.35) };
            if big {
                let art = Rect::from_min_max(rect.min + vec2(10.0, 12.0), pos2(rect.right() - 10.0, rect.bottom() - 34.0));
                picture(ui.painter(), art, color);
                ui.painter().text(pos2(rect.center().x, rect.bottom() - 17.0), Align2::CENTER_CENTER, name, text_strong(15.0), color);
            } else {
                // The drawing beside the name, on a low tile.
                let art = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(48.0, rect.height() - 20.0));
                picture(ui.painter(), art, color);
                let room = rect.right() - art.right() - 18.0;
                let words = ui.painter().layout(name.to_owned(), text_strong(14.0), color, room);
                ui.painter().galley(pos2(art.right() + 10.0, rect.center().y - words.size().y / 2.0), words, color);
            }
            if !open {
                if let Choice::Page(page) = choice {
                    response.on_hover_text(Opened::when(page, &who.name));
                }
            } else if response.clicked() {
                match choice {
                    Choice::Page(page) => nav = Some(Nav::Go(page)),
                    Choice::Table(game) => {
                        self.chosen = Some(game);
                        picked = true;
                        ui.ctx().request_repaint();
                    }
                }
            }
        };
        let width = ui.available_width();
        let tall = if width > 900.0 { 136.0 } else { 108.0 };
        grid(ui, front, 116.0, front.len().max(1), tall, |ui, rect, i, item| tile(ui, rect, ("shelf", i), item, true));
        ui.add_space(space::M);
        kit::section_label(ui, "More games");
        ui.add_space(space::S);
        grid(ui, more, 160.0, if width > 1500.0 { 8 } else { 4 }, 60.0, |ui, rect, i, item| tile(ui, rect, ("more", i), item, false));
        if picked {
            self.just_picked = true;
        }
        nav
    }

    /// The game picked on the shelf: what it is, and opening a table. Returns
    /// it, and whether it was picked a moment ago.
    fn pick(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<(egui::Response, bool)> {
        ui.add_space(space::M);
        let picked = std::mem::take(&mut self.just_picked);
        let Some((kind, Look { about, color, .. }, choices)) = self.chosen.and_then(|g| Some((kind_of(g)?, screen(g)?))).map(|(k, (l, s))| (k, l, s)) else {
            ui.label(RichText::new("Pick a game to open a table.").font(text(14.0)).color(kit::pal::muted()));
            return None;
        };
        let card = kit::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(kind.name).font(text_strong(18.0)).color(color()));
            ui.label(RichText::new(about).font(text(13.0)).color(kit::pal::muted()));
            if self.closed.early.contains(&kind.game) {
                pot::note(ui, "Not open to your friends yet.");
            }
            // The same screen each frame, so that its choices stay.
            let screen = self.screens.entry(kind.game as u64).or_insert_with(|| choices);
            let options = screen.options(ui);
            let stake = self.buy_ins(ui, desk.igloo.get(), kind);
            let slow = stake > 0 && kind.by_post(&options);
            if slow {
                pot::note(ui, "A game over days is for fun only.");
            }
            if stake > 0 {
                pot::note(ui, &format!("You bet {}.", pot::quote(desk.igloo.get(), stake)));
            }
            ui.horizontal_wrapped(|ui| {
                let can = match stake {
                    0 => self.service.is_some(),
                    n => !slow && self.free() && self.off(desk.igloo.get(), n).is_none(),
                };
                if kit::primary_button(ui, "Open a table", can) {
                    self.open_table(desk.igloo, kind, stake, options.clone());
                    ui.ctx().request_repaint();
                }
                if kind.pot != Pot::Only && kind.fill > 0 && kit::secondary_button(ui, "Against buddies", true) {
                    self.open_solo(kind.game, options, desk, friends);
                }
            });
        });
        Some((card.response, picked))
    }

    /// One table: waiting for the start, or the game.
    fn table(&mut self, ui: &mut egui::Ui, id: u64, desk: &mut Desk, friends: &[Friend]) {
        let Some(room) = self.room(id) else { return };
        let Some(kind) = kind_of(room.game) else { return };
        let faces: Vec<SeatFace> = (0..room.seats.len()).map(|i| face(&room, i, desk, friends)).collect();
        let mut leave = false;
        ui.horizontal(|ui| {
            if kit::secondary_button(ui, "All tables", true) {
                (self.at, self.pots.leaving) = (None, None);
            }
            if room.your.is_some() && !room.over && !room.settling {
                leave = match room.stake {
                    Some(stake) if room.started => self.leave_pot(ui, desk.igloo.get(), id, stake),
                    _ => kit::secondary_button(ui, if room.started { "Give up my seat" } else { "Leave" }, true),
                };
            }
        });
        ui.add_space(space::M);
        if leave {
            if id >= SOLO {
                self.solo.retain(|r| r.id != id);
                self.save_solo();
            } else {
                self.send(Ask::Leave { room: id });
            }
            self.at = None;
            return;
        }
        if room.settling {
            ui.label(RichText::new("Counting the pot.").font(text(14.0)).color(kit::pal::text()));
            return;
        }
        if let Some(stake) = room.stake {
            self.pot_header(ui, desk.igloo.get(), &room, kind, stake);
        }
        if !room.started {
            waiting(ui, &room, &faces);
            let host = room.your == Some(0);
            if host {
                // A pot is for friends only: no buddies make up the numbers.
                let pot = room.stake.is_some();
                let least = if pot { kind.min.clamp(2, MOST_SEATS) } else { kind.min };
                let free = kind.fill.saturating_sub(room.seats.len());
                let gone = room.seats.iter().position(|s| pot && s.away);
                ui.horizontal(|ui| {
                    if kit::primary_button(ui, "Start", room.seats.len() >= least && gone.is_none()) {
                        self.send(Ask::Start { room: id, buddies: 0 });
                    }
                    if !pot && free > 0 && kit::secondary_button(ui, "Start with buddies", true) {
                        self.send(Ask::Start { room: id, buddies: free.min(u8::MAX as usize) as u8 });
                    }
                });
                if let Some(i) = gone {
                    pot::note(ui, &format!("{} is away. A game for shells starts when everyone is here.", faces[i].name));
                }
            } else if room.your.is_none() {
                let why = room.stake.and_then(|n| self.off(desk.igloo.get(), n));
                let label = room.stake.map_or("Join", |_| pot::SIT);
                if kit::primary_button(ui, label, room.stake.is_none() || (why.is_none() && self.free())) {
                    self.sit(desk.igloo, &room);
                    ui.ctx().request_repaint();
                }
                if let Some(why) = why {
                    pot::note(ui, &why);
                }
            }
            return;
        }
        if room.over && kit::secondary_button(ui, "Copy result", true) {
            let me = desk.settings.get().account.as_ref().map_or("A friend", |a| a.name.as_str());
            let names: Vec<&str> = faces.iter().enumerate().map(|(i, f)| if room.your == Some(i) { me } else { f.name.as_str() }).collect();
            ui.ctx().copy_text(result_words(kind.name, &names, &room.winners));
        }
        if room.over && id >= SOLO && kit::primary_button(ui, "Play again", true) {
            let options = self.solo.iter().find(|r| r.id == id).map_or(Value::Null, |r| r.save().options().clone());
            self.open_solo(room.game, options, desk, friends);
            return;
        }
        let Some(view) = &room.view else { return };
        let Some((_, held)) = &mut self.at else { return };
        if held.is_none() {
            *held = screen(room.game).map(|s| s.1);
        }
        let Some(screen) = held else { return };
        let table = Seated {
            view,
            your: room.your,
            turn: &room.turn,
            over: room.over,
            winners: &room.winners,
            seats: &faces,
            left_ms: room.left_ms,
            moves: desk.moves,
        };
        if let Some(m) = screen.show(ui, &table) {
            if id >= SOLO {
                if let Some(r) = self.solo.iter_mut().find(|r| r.id == id) {
                    r.play(ME, &m, now_ms(), &mut dice);
                    self.save_solo();
                    ui.ctx().request_repaint();
                }
            } else {
                self.send(Ask::Play { room: id, m });
            }
        }
    }
}

/// "Chess in Banada: Sam beat Jo.", to paste somewhere.
pub(in crate::shell) fn result_words(game: &str, names: &[&str], winners: &[usize]) -> String {
    let join = |list: &[&str]| match list.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => list.concat(),
    };
    let won: Vec<&str> = winners.iter().filter_map(|&i| names.get(i).copied()).collect();
    let lost: Vec<&str> = (0..names.len()).filter(|i| !winners.contains(i)).map(|i| names[i]).collect();
    match () {
        _ if won.is_empty() => format!("{game} in Banada: {} drew.", join(names)),
        _ if lost.is_empty() => format!("{game} in Banada: {} won.", join(&won)),
        _ => format!("{game} in Banada: {} beat {}.", join(&won), join(&lost)),
    }
}

#[cfg(test)]
mod result_tests {
    use super::result_words;

    #[test]
    fn a_result_reads_as_a_sentence() {
        let names = ["Sam", "Jo", "Ash"];
        assert_eq!(result_words("Chess", &names[..2], &[1]), "Chess in Banada: Jo beat Sam.");
        assert_eq!(result_words("Icefall", &names, &[0]), "Icefall in Banada: Sam beat Jo and Ash.");
        assert_eq!(result_words("Chess", &names[..2], &[]), "Chess in Banada: Sam and Jo drew.");
    }
}

fn move_on(ctx: &egui::Context) -> impl Fn() + Clone + Send + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}

/// Who is in `room`'s seat `i`.
fn face(room: &RoomView, i: usize, desk: &Desk, friends: &[Friend]) -> SeatFace {
    let seat = &room.seats[i];
    let you = room.your == Some(i);
    let friend = friends.iter().find(|f| f.key == seat.key);
    let (name, dressed) = match friend {
        _ if you => ("You".to_owned(), Some(desk.dressed())),
        Some(f) => {
            // A friend goes by their own name; their buddy alone by its own.
            let name = if seat.buddy { f.card.name.clone() } else { lineup::owner(f).to_owned() };
            (name, Some(Dressed { crown: f.crown || f.night_crown, star: f.night_crown, ..Dressed::from_card(&f.card) }))
        }
        None if seat.buddy => ("A buddy".to_owned(), Some(Dressed::plain(buddy::of(desk.settings.get()).buddy))),
        None => ("A friend".to_owned(), None),
    };
    SeatFace { name, dressed, buddy: seat.buddy, away: seat.away, standing: friend.filter(|_| !you).and_then(|f| f.standing) }
}

/// The seats before the start.
fn waiting(ui: &mut egui::Ui, room: &RoomView, faces: &[SeatFace]) {
    ui.horizontal_wrapped(|ui| {
        for face in faces {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(110.0, 100.0), egui::Sense::hover());
            if let Some(d) = &face.dressed {
                let size = 66.0 * (0.65 + 0.35 * d.relative_size().min(1.0));
                let foot = buddy::standing(d, egui::pos2(rect.center().x, rect.top() + 72.0), size);
                kit::buddy::paint_buddy(ui.painter(), d, foot, size, Default::default());
            }
            let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            let at = egui::pos2(rect.center().x, rect.bottom() - 10.0);
            let Some(standing) = &face.standing else {
                painter.text(at, egui::Align2::CENTER_CENTER, &face.name, text_strong(13.0), kit::pal::warm_white());
                continue;
            };
            let tag = levels::rank_tag_width(&painter, 18.0, standing);
            let whole = painter.layout_no_wrap(face.name.clone(), text_strong(13.0), kit::pal::warm_white()).size().x;
            // The rank before a buddy's own name, where the whole name still fits.
            let mark = face.dressed.as_ref().filter(|_| face.buddy).map(|d| levels::rank_mark(&painter, d.buddy.species, standing, text_strong(13.0), kit::pal::warm_white()));
            let mark = mark.filter(|m| tag + 4.0 + m.width() + whole <= rect.width());
            let before = mark.as_ref().map_or(0.0, levels::RankMark::width);
            let room = rect.width() - tag - 4.0 - before;
            let left = at - egui::vec2((tag + 4.0 + before + whole.min(room)) / 2.0, 0.0);
            levels::rank_tag(&painter, left, 18.0, standing);
            let bar = mark.and_then(|m| m.paint(&painter, left + egui::vec2(tag + 4.0, 0.0)));
            levels::classified_hover(ui, bar);
            kit::paint::text_elided(&painter, left + egui::vec2(tag + 4.0 + before, 0.0), &face.name, text_strong(13.0), kit::pal::warm_white(), room);
        }
    });
    ui.add_space(space::S);
    let line = if room.seats.len() < 2 { "Waiting for the others." } else { "Start when everyone's in." };
    ui.label(RichText::new(line).font(text(13.0)).color(kit::pal::muted()));
    ui.add_space(space::S);
}
