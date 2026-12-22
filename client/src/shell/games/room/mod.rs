//! The game room: the games at the shared table (`banada_core::rooms`), with
//! friends over the site or against their buddies on this PC.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use banada_core::{
    buddy::{Friend, Stage, Temper},
    gamenight_result::NightGame,
    rooms::{self, Ask, BotStyle, Room, RoomView, Saved, KINDS},
};
use banada_ui::{self as kit, buddy::Dressed, space, text, text_strong};
use eframe::egui::{self, RichText};
use serde_json::Value;

pub mod screens;

use self::screens::{screen, Look, Screen, SeatFace, Seated};
use super::{header, page_frame, Desk, Page, Who};
use crate::{
    services::rooms::Service,
    shell::{
        buddy::{self, lineup},
        Nav,
    },
};

/// Rooms on this PC count from here, so they never meet the site's ids.
const SOLO: u64 = 1 << 62;
/// The player's seat in a room on this PC.
const ME: &str = "you";
const SOLO_FILE: &str = "rooms.json";

/// A table a friend opened, to tell the player about.
pub struct Opened {
    pub key: String,
    pub game: &'static str,
}

#[derive(Default)]
pub struct GameRoom {
    service: Option<Service>,
    /// Games against buddies.
    solo: Vec<Room>,
    solo_dir: Option<PathBuf>,
    /// The table on screen, and its game's screen.
    at: Option<(u64, Option<Box<dyn Screen>>)>,
    screens: BTreeMap<u64, Box<dyn Screen>>,
    /// Tables already told of; `None` until the first answer.
    known: Option<BTreeSet<u64>>,
    news: Vec<Opened>,
    /// A table just asked for: shown when it arrives.
    wanted: Option<(NightGame, bool)>,
    on_screen: bool,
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
        let solo = saved.into_iter().filter_map(|s| Room::load(s, rooms::kind)).collect();
        GameRoom { solo, solo_dir: data_dir, ..Default::default() }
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
        self.on_screen = false;
    }

    /// Every frame, on any page and in the tray: hear the site. `signed_in`:
    /// there is an account or an approved PC to ask with. Returns the tables
    /// friends just opened.
    pub fn poll(&mut self, ctx: &egui::Context, signed_in: bool) -> Vec<Opened> {
        if !signed_in || KINDS.is_empty() {
            return Vec::new();
        }
        let service = self.service.get_or_insert_with(Service::default);
        service.hear();
        if service.take_fresh().is_some() {
            if let Some(answer) = service.answer() {
                let mine = answer.rooms.iter().filter(|r| r.your.is_some()).map(|r| r.id);
                let asked: Vec<&RoomView> = answer.rooms.iter().filter(|r| !r.started && r.your.is_none()).collect();
                if let Some(known) = &mut self.known {
                    for room in asked.iter().filter(|r| !known.contains(&r.id)) {
                        if let (Some(key), Some(kind)) = (&room.host, rooms::kind(room.game)) {
                            self.news.push(Opened { key: key.clone(), game: kind.name });
                        }
                    }
                }
                let seen = asked.iter().map(|r| r.id).chain(mine).collect();
                self.known.get_or_insert_with(BTreeSet::new).extend::<BTreeSet<u64>>(seen);
            }
        }
        // Held while a table is on screen; else looked at once a minute, so
        // that an invitation or a turn is heard of.
        let watch = self.on_screen;
        if let Some(wait) = service.go(watch, true, move_on(ctx)) {
            ctx.request_repaint_after(wait);
        }
        std::mem::take(&mut self.news)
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

    fn open_solo(&mut self, game: NightGame, options: Value, buddies: usize, desk: &Desk, friends: &[Friend]) {
        let Some(kind) = rooms::kind(game) else { return };
        let now = now_ms();
        let id = SOLO + now;
        let mut room = Room::open(id, kind, ME, Vec::new(), options, now);
        let mut pals: Vec<(String, BotStyle)> = friends.iter().map(|f| (f.key.clone(), style(&Dressed::from_card(&f.card)))).collect();
        // No friends yet: the player's own buddy's twin makes up the numbers.
        let own = style(&desk.dressed());
        for i in pals.len()..kind.min.max(2) - 1 {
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
        self.tick_solo(ui.ctx());
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| kit::page_scroll(ui, |ui| {
            let who = Who::of(desk.settings.get());
            nav = header(ui, Page::GameNight, "Play with the boys", "Game Night", desk.igloo.get(), &who);
            match self.at.as_ref().map(|a| a.0) {
                Some(id) if self.room(id).is_some() => self.table(ui, id, desk, friends),
                _ => {
                    // A table asked for a moment ago, now there.
                    self.arrive();
                    self.list(ui, desk, friends);
                }
            }
        }));
        nav
    }

    fn arrive(&mut self) {
        let Some((game, _)) = self.wanted else { return };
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

    /// The games to open, and the tables there are.
    fn list(&mut self, ui: &mut egui::Ui, desk: &Desk, friends: &[Friend]) {
        let here: Vec<RoomView> = self
            .solo
            .iter()
            .map(|r| r.shown(ME, now_ms()))
            .chain(self.service.as_ref().and_then(Service::answer).into_iter().flat_map(|a| a.rooms.clone()))
            .collect();
        for room in &here {
            let Some(kind) = rooms::kind(room.game) else { continue };
            let names: Vec<String> = room.seats.iter().enumerate().map(|(i, _)| face(room, i, desk, friends).name).collect();
            kit::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(kind.name).font(text_strong(16.0)));
                    ui.label(RichText::new(names.join(", ")).font(text(13.0)).color(kit::pal::muted()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = match () {
                            _ if room.your.is_some() && room.your.is_some_and(|s| room.turn.contains(&s)) => "Your move",
                            _ if room.your.is_some() => "Open",
                            _ if !room.started => "Join",
                            _ => "Watch",
                        };
                        let may = room.your.is_some() || !room.started || room.view.is_some();
                        if may && kit::secondary_button(ui, label, true) {
                            if room.your.is_none() && !room.started {
                                self.send(Ask::Sit { room: room.id });
                            }
                            self.at = Some((room.id, None));
                        }
                    });
                });
            });
            ui.add_space(space::S);
        }
        let mut any = false;
        for kind in KINDS.iter() {
            let Some((Look { about, color }, choices)) = screen(kind.game) else { continue };
            any = true;
            kit::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(kind.name).font(text_strong(18.0)).color(color()));
                    ui.label(RichText::new(about).font(text(13.0)).color(kit::pal::muted()));
                });
                // The same screen each frame, so that its choices stay.
                let screen = self.screens.entry(kind.game as u64).or_insert_with(|| choices);
                let options = screen.options(ui);
                ui.horizontal(|ui| {
                    if kit::primary_button(ui, "Open a table", self.service.is_some()) {
                        self.send(Ask::Open { game: kind.game, invite: Vec::new(), options: options.clone() });
                        self.wanted = Some((kind.game, false));
                    }
                    if kit::secondary_button(ui, "Against buddies", true) {
                        let buddies = kind.min.max(2) - 1;
                        self.open_solo(kind.game, options, buddies, desk, friends);
                    }
                });
            });
            ui.add_space(space::S);
        }
        if !any {
            ui.label(RichText::new("The game room is being built.").font(text(14.0)).color(kit::pal::muted()));
        }
    }

    /// One table: waiting for the start, or the game.
    fn table(&mut self, ui: &mut egui::Ui, id: u64, desk: &mut Desk, friends: &[Friend]) {
        let Some(room) = self.room(id) else { return };
        let Some(kind) = rooms::kind(room.game) else { return };
        let faces: Vec<SeatFace> = (0..room.seats.len()).map(|i| face(&room, i, desk, friends)).collect();
        let mut leave = false;
        ui.horizontal(|ui| {
            if kit::secondary_button(ui, "All tables", true) {
                self.at = None;
            }
            if room.your.is_some() && !room.over {
                let label = if room.started { "Give up my seat" } else { "Leave" };
                leave = kit::secondary_button(ui, label, true);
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
        if !room.started {
            waiting(ui, &room, &faces);
            let host = room.your == Some(0);
            if host {
                let free = kind.max - room.seats.len();
                ui.horizontal(|ui| {
                    if kit::primary_button(ui, "Start", room.seats.len() >= kind.min) {
                        self.send(Ask::Start { room: id, buddies: 0 });
                    }
                    if free > 0 && kit::secondary_button(ui, "Start with buddies", true) {
                        self.send(Ask::Start { room: id, buddies: free.min(u8::MAX as usize) as u8 });
                    }
                });
            } else if room.your.is_none() && kit::primary_button(ui, "Join", true) {
                self.send(Ask::Sit { room: id });
            }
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
            (name, Some(Dressed { crown: f.crown, ..Dressed::from_card(&f.card) }))
        }
        None if seat.buddy => ("A buddy".to_owned(), Some(Dressed::plain(buddy::of(desk.settings.get()).buddy))),
        None => ("A friend".to_owned(), None),
    };
    SeatFace { name, dressed, buddy: seat.buddy, away: seat.away }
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
            ui.painter().text(egui::pos2(rect.center().x, rect.bottom() - 10.0), egui::Align2::CENTER_CENTER, &face.name, text_strong(13.0), kit::pal::warm_white());
        }
    });
    ui.add_space(space::S);
    let line = if room.seats.len() < 2 { "Waiting for the others." } else { "Start when everyone's in." };
    ui.label(RichText::new(line).font(text(13.0)).color(kit::pal::muted()));
    ui.add_space(space::S);
}
