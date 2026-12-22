//! The game room: the games at the shared table (`banada_core::rooms`), with
//! friends over the site or against their buddies on this PC.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use banada_core::{
    buddy::{Friend, Stage, Temper},
    gamenight::{Due, NightAsk, NightState, Phase, Rsvp},
    gamenight_result::NightGame,
    rooms::{self, Answer, Ask, BotStyle, Room, RoomView, Saved, KINDS},
};
use banada_ui::{self as kit, buddy::Dressed, space, text, text_strong};
use eframe::egui::{self, RichText};
use serde_json::Value;

mod night;
pub mod screens;

use self::screens::{screen, Look, Screen, SeatFace, Seated};
use super::{header, page_frame, Desk, Page, Who};
use crate::{
    games::{economy, save::Igloo},
    services::{
        notify::{Level, Notifications},
        rooms::Service,
    },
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

/// Something a friend did, for a pop-up.
pub struct News {
    pub title: String,
    pub body: String,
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
    /// The table on screen, and its game's screen.
    at: Option<(u64, Option<Box<dyn Screen>>)>,
    screens: BTreeMap<u64, Box<dyn Screen>>,
    /// Tables already told of; `None` until the first answer.
    known: Option<BTreeSet<u64>>,
    news: Vec<News>,
    /// The night last told of: its hour, and whether its doors were.
    told_night: Option<(u64, bool)>,
    picking: night::Picking,
    /// Where the night sends the player.
    go: Option<Page>,
    /// A made-up night, for looking at the screen.
    #[cfg(feature = "ui-testing")]
    pretend: Option<NightState>,
    /// A table just asked for: shown when it arrives.
    wanted: Option<NightGame>,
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

    /// Every frame, on any page and in the tray: hear the site, and pay what
    /// the Walrus owes. `signed_in`: there is an account or an approved PC to
    /// ask with. Returns what to pop up.
    pub(super) fn poll(&mut self, ctx: &egui::Context, signed_in: bool, igloo: &mut Igloo, friends: &[Friend], notes: &mut Notifications) -> Vec<News> {
        self.pay_solo(igloo, notes);
        if !signed_in {
            return Vec::new();
        }
        let service = self.service.get_or_insert_with(Service::default);
        service.hear();
        if service.take_fresh().is_some() {
            if let Some(answer) = service.answer() {
                let answer = answer.clone();
                self.heard_rooms(&answer, friends);
                self.heard_night(&answer.night, friends);
                self.pay(&answer.night.dues, igloo, notes);
            }
        }
        // Held while a table is on screen; else looked at once a minute, so
        // that an invitation or a turn is heard of.
        let watch = self.on_screen;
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
            let shells = igloo.update(|i| economy::solo_game(i, id, won));
            if shells > 0 {
                notes.push(Level::Success, format!("The Old Walrus paid you {shells} shells"), "For your first game against the buddies today.");
            }
        }
    }

    fn heard_rooms(&mut self, answer: &Answer, friends: &[Friend]) {
        let mine = answer.rooms.iter().filter(|r| r.your.is_some()).map(|r| r.id);
        let asked: Vec<&RoomView> = answer.rooms.iter().filter(|r| !r.started && r.your.is_none()).collect();
        if let Some(known) = &self.known {
            for room in asked.iter().filter(|r| !known.contains(&r.id)) {
                let friend = friends.iter().find(|f| Some(&f.key) == room.host.as_ref());
                if let (Some(friend), Some(kind)) = (friend, rooms::kind(room.game)) {
                    self.news.push(News { title: format!("{} opened a table", lineup::owner(friend)), body: format!("{} in the game room. Pull up a chair.", kind.name) });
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
            self.news.push(News { title: format!("Game night {}", night::when(night.at, state.now)), body: format!("{who} saved you a chair.") });
        }
        let coming = night.guest(&state.you).is_some_and(|g| matches!(g.rsvp, Some(Rsvp::In | Rsvp::Maybe)) && !g.seated);
        if open && !told.is_some_and(|t| t.1) && coming {
            self.news.push(News { title: "Game night is starting".to_owned(), body: "Your buddy is at the table. Take your seat.".to_owned() });
        }
        self.told_night = Some((night.at, open));
    }

    /// Pay once, save, and only then say so to the site.
    fn pay(&mut self, dues: &[Due], igloo: &mut Igloo, notes: &mut Notifications) {
        if dues.is_empty() {
            return;
        }
        let shells = igloo.update(|i| dues.iter().map(|d| economy::room_due(i, d)).sum::<u32>());
        if shells > 0 {
            let night = dues.iter().any(|d| d.night);
            let why = if night { "For game night." } else { "For playing with the boys." };
            notes.push(Level::Success, format!("The Old Walrus paid you {shells} shells"), why);
        }
        if igloo.on_disk() {
            self.send(Ask::Night { ask: NightAsk::Got { dues: dues.iter().map(|d| d.id).collect() } });
        }
    }

    /// Off to the night's game: the two card tables have pages of their own.
    fn play_night(&mut self, game: NightGame) {
        match game {
            NightGame::Holdem => self.go = Some(Page::Holdem),
            NightGame::Igloo21 => self.go = Some(Page::Igloo21),
            game => {
                let there = self.service.as_ref().and_then(Service::answer).and_then(|a| {
                    let mut of = a.rooms.iter().filter(|r| r.game == game && !r.over);
                    of.find(|r| r.your.is_some() || !r.started).cloned()
                });
                match there {
                    Some(room) => {
                        if room.your.is_none() {
                            self.send(Ask::Sit { room: room.id });
                        }
                        self.at = Some((room.id, None));
                    }
                    None => {
                        self.send(Ask::Open { game, invite: Vec::new(), options: Value::Null });
                        self.wanted = Some(game);
                    }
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
        let Some(kind) = rooms::kind(game) else { return };
        let mut options = options;
        if let Value::Object(o) = &mut options {
            // A game on this PC: chess has no clock then.
            o.insert("solo".to_owned(), true.into());
        }
        let now = now_ms();
        let id = SOLO + now;
        let mut room = Room::open(id, kind, ME, Vec::new(), options, now);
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
        self.tick_solo(ui.ctx());
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        if let Some(id) = self.roomy_table() {
            // All the page is the game's; it scrolls only if zoomed very far.
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(12).show(ui, |ui| self.table(ui, id, desk, friends));
            });
            return;
        }
        kit::page_scroll(ui, |ui| {
            let who = Who::of(desk.settings.get());
            nav = header(ui, Page::GameNight, "Play with the boys", "Game Night", desk.igloo.get(), &who);
            match self.at.as_ref().map(|a| a.0) {
                Some(id) if self.room(id).is_some() => self.table(ui, id, desk, friends),
                _ => {
                    // A table asked for a moment ago, now there.
                    self.arrive();
                    self.night(ui, desk, friends);
                    self.list(ui, desk, friends);
                }
            }
        })});
        nav.or_else(|| self.go.take().map(Nav::Go))
    }

    /// The table on screen, if its game is on and wants the whole page.
    fn roomy_table(&self) -> Option<u64> {
        let room = self.room(self.at.as_ref()?.0)?;
        (room.started && screen(room.game).is_some_and(|s| s.1.roomy())).then_some(room.id)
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

    /// A made-up game against a buddy, for the screen tests: `saved` is a
    /// room as written down, without its id and time.
    #[cfg(feature = "ui-testing")]
    pub(super) fn test_put(&mut self, mut saved: Value, screen: Box<dyn Screen>) -> bool {
        let id = SOLO + now_ms();
        saved["id"] = id.into();
        saved["seats"][0]["key"] = ME.into();
        saved["players"] = serde_json::json!([ME]);
        let Some(room) = serde_json::from_value::<Saved>(saved).ok().and_then(|s| Room::load(s, rooms::kind)) else { return false };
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
        match night::show(ui, &state, &mut self.picking, desk, friends) {
            Some(night::Press::Ask(ask)) => self.send(Ask::Night { ask }),
            Some(night::Press::Play(game)) => self.play_night(game),
            None => {}
        }
        // Countdowns move.
        ui.ctx().request_repaint_after(Duration::from_secs(20));
        ui.add_space(space::M);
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
                        self.wanted = Some(kind.game);
                    }
                    if kit::secondary_button(ui, "Against buddies", true) {
                        self.open_solo(kind.game, options, desk, friends);
                    }
                });
            });
            ui.add_space(space::S);
        }
        if !any {
            ui.label(RichText::new("More games are on the way.").font(text(14.0)).color(kit::pal::muted()));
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
                let free = kind.fill.saturating_sub(room.seats.len());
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
            (name, Some(Dressed { crown: f.crown || f.night_crown, star: f.night_crown, ..Dressed::from_card(&f.card) }))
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
