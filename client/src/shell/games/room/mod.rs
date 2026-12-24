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
    open_games::Closed,
    pot::Pot,
    rooms::{Answer, Ask, BotStyle, GameKind, Room, RoomView, Saved, KINDS},
};
use banada_ui::{self as kit, buddy::Dressed, fit, space};
use eframe::egui;
use serde_json::Value;

mod arrivals;
pub(crate) mod board;
mod lines;
mod lobby;
#[cfg(test)]
mod made_up;
mod pot;
#[cfg(feature = "ui-testing")]
mod pretend;
#[cfg(test)]
mod random;
pub mod screens;
mod seated;
pub mod shelf;
pub mod talk;
pub use lines::at_table;
#[cfg(test)]
mod real;
#[cfg(test)]
mod tests;

use self::{
    lobby::night,
    screens::{screen, Look, Screen},
};
use super::{all_games_pressed, menu, Desk, Page, Purse, Who};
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
    shell::{buddy::lineup, Nav},
};

/// Rooms on this PC count from here, so they never meet the site's ids.
const SOLO: u64 = 1 << 62;
/// The player's seat in a room on this PC.
const ME: &str = "you";
const SOLO_FILE: &str = "rooms.json";
/// The site's last word on which games are closed here.
const CLOSED_FILE: &str = "open_games.json";
/// Lower than this and a board has the whole page.
const LOW_ROOM: f32 = 800.0;

/// Something a friend did, for a pop-up.
pub struct News {
    /// The friend who opened a table (the pop-up limit is per friend).
    pub key: Option<String>,
    pub title: String,
    pub body: String,
}

/// The games there are (in tests, made-up ones stand in for some: `made_up`).
fn kinds() -> impl Iterator<Item = &'static GameKind> {
    #[cfg(test)]
    let more: &[GameKind] = &made_up::KINDS;
    #[cfg(not(test))]
    let more: &[GameKind] = &[];
    KINDS
        .iter()
        .filter(|k| more.iter().all(|m| m.game != k.game))
        .chain(more)
}

fn kind_of(game: NightGame) -> Option<&'static GameKind> {
    kinds().find(|k| k.game == game)
}

/// Closes the shelved games too. Not in tests, which play them on made-up
/// sites for other things' sake.
fn put_away(closed: Closed) -> Closed {
    if cfg!(test) {
        closed
    } else {
        closed.shelve()
    }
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
    /// The room's own page: what is picked there.
    lobby: lobby::Lobby,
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

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn dice(n: u32) -> u32 {
    let mut bytes = [0; 8];
    let _ = getrandom::fill(&mut bytes);
    (u64::from_le_bytes(bytes) % u64::from(n.max(1))) as u32
}

fn style(d: &Dressed) -> BotStyle {
    BotStyle {
        temper: d.buddy.temper,
        skill: d.stage as u8,
    }
}

impl GameRoom {
    pub fn new(data_dir: Option<PathBuf>) -> Self {
        let saved: Vec<Saved> = data_dir
            .as_ref()
            .and_then(|d| std::fs::read(d.join(SOLO_FILE)).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let solo = saved
            .into_iter()
            .filter_map(|s| Room::load(s, kind_of))
            .collect();
        let closed = data_dir
            .as_ref()
            .and_then(|d| std::fs::read(d.join(CLOSED_FILE)).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .map_or_else(Closed::at_first, put_away);
        let arrivals = arrivals::Arrivals::load(data_dir.as_deref());
        GameRoom {
            solo,
            solo_dir: data_dir,
            closed,
            arrivals,
            ..Default::default()
        }
    }

    /// Home's line about newly opened games, until the room has been seen.
    pub fn new_at_the_table(&self) -> Option<String> {
        let names: Vec<&str> = kinds()
            .filter(|k| self.arrivals.fresh.contains(&k.game))
            .map(|k| k.name)
            .collect();
        arrivals::words(&names)
    }

    fn heard_closed(&mut self, closed: &Closed) {
        // Also from a site that doesn't know yet what has been shelved.
        let closed = &put_away(closed.clone());
        if self.arrivals.heard(&closed.held) {
            self.arrivals.save(self.solo_dir.as_deref());
        }
        if *closed == self.closed {
            return;
        }
        self.closed = closed.clone();
        if self
            .lobby
            .chosen
            .and_then(lobby::games::Choice::table)
            .is_some_and(|g| self.closed.held.contains(&g))
        {
            self.lobby.chosen = None;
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
    pub(super) fn poll(
        &mut self,
        ctx: &egui::Context,
        signed_in: bool,
        igloo: &mut Igloo,
        friends: &[Friend],
        notes: &mut Notifications,
    ) -> Vec<News> {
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
        let watch =
            self.on_screen || economy::pot::held(igloo.get(), economy::pot::Whose::Room).is_some();
        if let Some(service) = &mut self.service {
            if let Some(wait) = service.go(watch, true, move_on(ctx)) {
                ctx.request_repaint_after(wait);
            }
        }
        std::mem::take(&mut self.news)
    }

    /// Games against buddies are paid here: the site never sees them.
    fn pay_solo(&mut self, igloo: &mut Igloo, notes: &mut Notifications) {
        let done: Vec<(u64, bool)> = self
            .solo
            .iter()
            .filter_map(|r| Some((r.id, r.won(ME)?)))
            .filter(|d| !igloo.get().room_paid.contains(&d.0))
            .collect();
        for (id, won) in done {
            self.tell_owner(id, won);
            let shells = igloo.update(|i| economy::solo_game(i, id, won));
            self.tell_away(id, won);
            if !shells.is_zero() {
                notes.push(
                    Level::Success,
                    format!("Mr. Walrus paid you {} shells", shells.words()),
                    "For your first game against the buddies today.",
                );
            }
        }
    }

    /// The friend whose buddy was played against hears how it went.
    fn tell_away(&self, id: u64, won: bool) {
        // Chess says its own (`tell_owner`).
        let Some(room) = self
            .solo
            .iter()
            .find(|r| r.id == id && r.kind().game != NightGame::Chess)
        else {
            return;
        };
        let winners = room.shown(ME, now_ms()).winners;
        let real = |i: usize| {
            room.seats()
                .get(i)
                .filter(|s| s.buddy.is_some() && !s.key.starts_with("twin-"))
        };
        // The buddy that won; if the player did, the first one at the table.
        let buddy = if won {
            (0..room.seats().len()).find_map(real)
        } else {
            winners.first().and_then(|&w| real(w))
        };
        if let (Some(buddy), Some(game)) = (
            buddy,
            serde_json::to_value(room.kind().game)
                .ok()
                .as_ref()
                .and_then(Value::as_str),
        ) {
            crate::services::talk::post_away(game, &buddy.key, won);
        }
    }

    /// The play counters of the games against buddies.
    fn count_solo(&mut self, igloo: &mut Igloo) {
        let now = now_ms();
        for room in self
            .solo
            .iter()
            .filter(|r| r.over() || r.kind().game == NightGame::Dice)
        {
            let shown = room.shown(ME, now);
            if stats::room_due(igloo.get(), &shown) {
                igloo.update(|i| stats::room(i, &shown, true));
            }
        }
    }

    /// A friend hears that their buddy was played at chess while they were out.
    fn tell_owner(&self, id: u64, won: bool) {
        let Some(room) = self
            .solo
            .iter()
            .find(|r| r.id == id && r.kind().game == NightGame::Chess)
        else {
            return;
        };
        let shown = room.shown(ME, now_ms());
        // Mr. Walrus sitting in is nobody's buddy.
        if shown
            .view
            .as_ref()
            .is_some_and(|v| v["strength"] == "walrus")
        {
            return;
        }
        for seat in shown
            .seats
            .iter()
            .filter(|s| s.buddy && !s.key.starts_with("twin-"))
        {
            crate::services::talk::post_away("chess", &seat.key, won);
        }
    }

    fn heard_rooms(&mut self, answer: &Answer, save: &IglooSave, friends: &[Friend]) {
        let mine = answer
            .rooms
            .iter()
            .filter(|r| r.your.is_some())
            .map(|r| r.id);
        // Shells are being played for: say so to one who is elsewhere.
        let playing = answer
            .rooms
            .iter()
            .find(|r| r.stake.is_some() && r.your.is_some() && r.started && !r.over && !r.settling);
        if let Some(room) = playing.filter(|r| self.pots.started != Some(r.id)) {
            self.pots.started = Some(room.id);
            if let (false, Some(kind)) = (self.on_screen, kind_of(room.game)) {
                self.news.push(News {
                    key: None,
                    title: "Your game has started".to_owned(),
                    body: format!(
                        "{}, for the pot. Three missed turns and you're out.",
                        kind.name
                    ),
                });
            }
        }
        let asked: Vec<&RoomView> = answer
            .rooms
            .iter()
            .filter(|r| !r.started && r.your.is_none())
            .collect();
        if let Some(known) = &self.known {
            for room in asked.iter().filter(|r| !known.contains(&r.id)) {
                let friend = friends.iter().find(|f| Some(&f.key) == room.host.as_ref());
                if let (Some(friend), Some(kind)) = (friend, kind_of(room.game)) {
                    let seat = room.stake.map_or_else(
                        || "Pull up a chair.".to_owned(),
                        |n| format!("Your seat: {}.", pot::quote(save, n)),
                    );
                    self.news.push(News {
                        key: Some(friend.key.clone()),
                        title: format!("{} opened a table", lineup::owner(friend)),
                        body: format!("{} in the game room. {seat}", kind.name),
                    });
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
            self.news.push(News {
                key: None,
                title: format!("Game night {}", night::when(night.at, state.now)),
                body: format!("{who} saved you a chair."),
            });
        }
        let coming = night
            .guest(&state.you)
            .is_some_and(|g| matches!(g.rsvp, Some(Rsvp::In | Rsvp::Maybe)) && !g.seated);
        if open && !told.is_some_and(|t| t.1) && coming {
            self.news.push(News {
                key: None,
                title: "Game night is starting".to_owned(),
                body: "Your buddy is at the table. Take your seat.".to_owned(),
            });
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
            let why = if night {
                "For game night."
            } else {
                "For playing with the boys."
            };
            notes.push(
                Level::Success,
                format!("Mr. Walrus paid you {} shells", shells.words()),
                why,
            );
        }
        if igloo.on_disk() {
            self.send(Ask::Night {
                ask: NightAsk::Got {
                    dues: dues.iter().map(|d| d.id).collect(),
                },
            });
        }
    }

    /// Off to the night's game: the two card tables have pages of their own.
    /// A night's table is never one for the pot.
    fn play_night(&mut self, game: NightGame) {
        match game {
            NightGame::Holdem => self.go = Some(Page::Holdem),
            NightGame::Igloo21 => self.go = Some(Page::Igloo21),
            game => {
                let there = self
                    .service
                    .as_ref()
                    .and_then(Service::answer)
                    .and_then(|a| {
                        let mut of = a.rooms.iter().filter(|r| r.game == game && !r.over);
                        of.find(|r| r.your.is_some() || (!r.started && r.stake.is_none()))
                            .cloned()
                    });
                match there {
                    Some(room) => {
                        if room.your.is_none() {
                            self.send(Ask::Sit {
                                room: room.id,
                                pot: None,
                            });
                        }
                        self.at = Some((room.id, None));
                    }
                    None if kind_of(game).is_none_or(|k| k.pot != Pot::Only) => {
                        self.send(Ask::Open {
                            game,
                            invite: Vec::new(),
                            options: Value::Null,
                            pot: None,
                        });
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
        let Some(kind) =
            kind_of(game).filter(|k| k.pot != Pot::Only && !self.closed.held.contains(&k.game))
        else {
            return;
        };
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
        let mut pals: Vec<(String, BotStyle)> = friends
            .iter()
            .map(|f| (f.key.clone(), style(&Dressed::from_card(&f.card))))
            .collect();
        // No friends yet: the player's own buddy's twin makes up the numbers.
        let own = style(&desk.dressed());
        let buddies = kind.solo_buddies.max(kind.min.saturating_sub(1)).max(1);
        for i in pals.len()..buddies {
            pals.push((
                format!("twin-{i}"),
                BotStyle {
                    temper: if own.temper == Temper::Chatty {
                        Temper::Nosy
                    } else {
                        Temper::Chatty
                    },
                    skill: Stage::Fledgling as u8,
                },
            ));
        }
        if room.start(ME, &pals, buddies, now, &mut dice) {
            // One game of a kind against buddies: the new one replaces it.
            self.solo.retain(|r| r.kind().game != game);
            self.solo.push(room);
            self.at = Some((id, None));
            self.save_solo();
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        desk: &mut Desk,
        friends: &[Friend],
    ) -> Option<Nav> {
        self.on_screen = true;
        if !self.arrivals.fresh.is_empty() {
            self.arrivals.fresh.clear();
            self.arrivals.save(self.solo_dir.as_deref());
        }
        self.tick_solo(ui.ctx());
        let mut nav = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                // In a low window the bar gives its room to the board.
                let low = ui.available_height() < LOW_ROOM;
                if let Some(id) = self.roomy_table(low) {
                    // All the page is the game's; it scrolls only if zoomed very far.
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Frame::new()
                                .inner_margin(12)
                                .show(ui, |ui| self.table(ui, id, desk, friends));
                        });
                    return;
                }
                if all_games_pressed(ui.ctx()) {
                    self.at = None;
                }
                self.side.held.clone_from(&self.closed.held);
                let table = self
                    .at
                    .as_ref()
                    .map(|a| a.0)
                    .filter(|&id| self.room(id).is_some());
                if table.is_some() || self.side.open() {
                    // A table, or a side page: the bar, and it under it.
                    let by = fit::comfort(ui.ctx());
                    kit::page_scroll(ui, |ui| {
                        let who = Who::of(desk.settings.get());
                        nav = menu(
                            ui,
                            Page::GameNight,
                            &who,
                            Some(&Purse {
                                save: desk.igloo.get(),
                                change: None,
                            }),
                        );
                        ui.add_space(space::M);
                        match table {
                            Some(id) => self.table(ui, id, desk, friends),
                            None => self.side.show(ui, desk, friends, by),
                        }
                    });
                    return;
                }
                // A table asked for a moment ago, now there.
                self.arrive();
                let margin = egui::Margin {
                    left: kit::PAGE_MARGIN_X as i8,
                    right: kit::PAGE_MARGIN_X as i8,
                    top: kit::PAGE_MARGIN_TOP as i8,
                    bottom: 0,
                };
                let mut page = |ui: &mut egui::Ui| {
                    egui::Frame::new()
                        .inner_margin(margin)
                        .show(ui, |ui| nav = lobby::show(self, ui, desk, friends))
                };
                let sheet = fit::Fit::page(
                    &ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect() - margin)),
                );
                if sheet.arrangement == fit::Arrangement::Full
                    && sheet.fit.pos(0.0, sheet.size.y).y > ui.max_rect().bottom() + 1.0
                {
                    // Too low a window for the whole page. The bar stands in the
                    // margin, so that the page is as wide as without it.
                    fit::bar_in_margin(ui);
                    egui::ScrollArea::vertical()
                        .id_salt("room-page")
                        .auto_shrink([false, false])
                        .show(ui, |ui| page(ui));
                } else {
                    page(ui);
                }
            });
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
        let mine = self
            .service
            .as_ref()
            .and_then(Service::answer)
            .and_then(|a| {
                a.rooms
                    .iter()
                    .find(|r| r.game == game && r.your.is_some() && !r.over)
                    .map(|r| r.id)
            });
        if let Some(id) = mine {
            self.at = Some((id, None));
            self.wanted = None;
        }
    }

    fn room(&self, id: u64) -> Option<RoomView> {
        if id >= SOLO {
            return self
                .solo
                .iter()
                .find(|r| r.id == id)
                .map(|r| r.shown(ME, now_ms()));
        }
        self.service
            .as_ref()?
            .answer()?
            .rooms
            .iter()
            .find(|r| r.id == id)
            .cloned()
    }

    fn send(&mut self, ask: Ask) {
        if let Some(service) = &mut self.service {
            service.send(ask);
            service.retry();
        }
    }

    /// `board <game>` of the screen tests: a game against buddies, also of one
    /// that is still held.
    #[cfg(feature = "ui-testing")]
    pub(super) fn test_board(
        &mut self,
        game: NightGame,
        settings: &crate::services::settings::SettingsStore,
        friends: &[Friend],
    ) -> bool {
        self.closed.held.remove(&game);
        let Some(kind) = kind_of(game) else {
            return false;
        };
        let id = SOLO + now_ms();
        let mut room = Room::open(
            id,
            kind,
            ME,
            Vec::new(),
            serde_json::json!({ "solo": true }),
            now_ms(),
        );
        let own = style(&crate::shell::buddy::of(settings.get()));
        let mut pals: Vec<(String, BotStyle)> = friends
            .iter()
            .map(|f| (f.key.clone(), style(&Dressed::from_card(&f.card))))
            .collect();
        let buddies = kind.solo_buddies.max(kind.min.saturating_sub(1)).max(1);
        pals.extend((pals.len()..buddies).map(|i| {
            (
                format!("twin-{i}"),
                BotStyle {
                    temper: own.temper,
                    skill: Stage::Fledgling as u8,
                },
            )
        }));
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
        let Some(room) = serde_json::from_value::<Saved>(saved)
            .ok()
            .and_then(|s| Room::load(s, kind_of))
        else {
            return false;
        };
        self.solo.retain(|r| r.kind().game != room.kind().game);
        self.solo.push(room);
        self.at = Some((id, Some(screen)));
        true
    }
}

fn move_on(ctx: &egui::Context) -> impl Fn() + Clone + Send + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}
