//! The player card's face: a buddy in its tall neon room, and under it the
//! little rooms with its level, shells and the rest. One card for your own
//! buddy and every friend's. Yours can also show how you met, or the box its
//! name is typed in, in the same place and just as tall.
//!
//! `show` draws it into any place on a sheet: standing, with whatever height
//! there is to spare going to the big room, or lying down with the room at
//! the left. The drawing is reference/page-kit/player-card.html.

use banada_core::{buddy::{Standing, NAME_CHARS}, naming, ranks, shells::Shells, visit::Treat};
use banada_ui::{
    self as kit,
    buddy::{self as art, Hat},
    buddy3d,
    fit::{self, Fit, Part},
    script,
    sprite::{Play, Pose, Room},
    sticker::Sticker,
    text, text_strong,
    tip::Tip as _,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, CornerRadius, CursorIcon, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use super::{
    names::NAMES,
    profile::{CardData, Foot, How, OwnFoot, Pressed, SendFoot},
    room::{self, Air, Kind, Line},
};
use crate::{
    games::visits,
    shell::games::{levels, room::shelf},
};

/// The card as drawn, in units, with everything on it.
pub(in crate::shell) const CARD: Vec2 = Vec2::new(600.0, 934.0);
/// The big room's height at least, and lying down its width.
const ROOM: f32 = 548.0;
/// Lying down: how tall it is, and the least it is wide.
#[cfg(test)]
pub(in crate::shell) const LYING: Vec2 = Vec2::new(870.0, 390.0);
const BESIDE: f32 = 390.0;
/// The first row of little rooms, the second, and what is between things.
const FIRST: f32 = 112.0;
const SECOND: f32 = 90.0;
const GAP: f32 = 12.0;
/// The line of words under them, with the room over it.
const WORDS: f32 = 42.0;
/// The buttons, with the room over them.
const BUTTONS: f32 = 82.0;
/// What a click on the buddy plays, one after the other.
const MOVES: [Play; 3] = [Play::Happy, Play::Special, Play::Wave];
/// How long the burst lasts after Prestige is pressed.
const BURST: f64 = 1.5;
/// What Mr. Walrus says of a name he won't have.
const NO: [&str; 4] = ["Not in my village.", "I have heard worse. Still no.", "No. Think of the children.", "That stays outside."];

/// What is under the big room.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Side {
    Rooms,
    Met,
    Names,
}

#[cfg(test)]
impl Side {
    pub const ALL: [Side; 3] = [Side::Rooms, Side::Met, Side::Names];
}

/// The card on `side`, for the tests and pictures.
#[cfg(any(test, debug_assertions))]
pub(super) fn turn(ctx: &egui::Context, key: &str, side: Side, name: &str) {
    let mut state = State::of(ctx, key);
    (state.side, state.name, state.fresh) = (side, name.to_owned(), side == Side::Names);
    ctx.data_mut(|d| d.insert_temp(state_id(), state));
}

/// What the card remembers while it is open.
#[derive(Clone)]
struct State {
    /// Whose card.
    key: String,
    side: Side,
    /// What the buddy does, and since when.
    play: Play,
    since: f64,
    clicks: usize,
    /// What is typed in the name box, and whether it has just opened.
    name: String,
    fresh: bool,
    /// Which of the names are suggested.
    ideas: usize,
    /// A buy, of one level or many, takes most of the shells: asked first.
    asking: bool,
    /// Its price is too long for the yes key: the line above says it.
    price_above: bool,
    burst: Option<f64>,
}

fn state_id() -> egui::Id {
    egui::Id::unique("player-card-face")
}

impl State {
    fn of(ctx: &egui::Context, key: &str) -> State {
        ctx.data(|d| d.get_temp::<State>(state_id())).filter(|s| s.key == key).unwrap_or_else(|| State {
            key: key.to_owned(),
            side: Side::Rooms,
            play: Play::Wave,
            since: ctx.input(|i| i.time),
            clicks: 0,
            name: String::new(),
            fresh: false,
            ideas: 0,
            asking: false,
            price_above: false,
            burst: None,
        })
    }

    fn type_name(&mut self, now: &str) {
        (self.side, self.name, self.fresh, self.ideas) = (Side::Names, now.to_owned(), true, first_idea());
    }

    fn cheer(&mut self, now: f64) {
        (self.play, self.since) = (Play::Happy, now);
    }
}

/// The card closed: the next one starts afresh.
pub(super) fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<State>(state_id()));
}

/// Escape while a name is typed goes back to the little rooms. True: it did.
pub(super) fn leave_names(ctx: &egui::Context, key: &str) -> bool {
    let mut state = State::of(ctx, key);
    let left = state.side == Side::Names && ctx.input(|i| i.key_pressed(Key::Escape));
    if left {
        state.side = Side::Rooms;
        ctx.data_mut(|d| d.insert_temp(state_id(), state));
    }
    left
}

/// Whether there is a second row: your hats, or what a friend has.
fn has_second(data: &CardData) -> bool {
    data.mine.is_some() || data.standing.is_some_and(|s| s.purse > Shells::ZERO)
}

/// How tall the standing card is, in units: shorter without a second row or
/// buttons.
pub(super) fn tall(data: &CardData, foot: &Foot) -> f32 {
    let less = if has_second(data) { 0.0 } else { SECOND + GAP };
    CARD.y - less - if matches!(foot, Foot::None) { BUTTONS } else { 0.0 }
}

/// The card, filling `at` (units on `fit`'s sheet). Returns what was pressed.
pub(in crate::shell) fn show(ui: &mut egui::Ui, fit: Fit, at: Rect, lying: bool, data: &CardData, foot: &Foot, mut how: How) -> Option<Pressed> {
    let mut state = State::of(ui.ctx(), &data.key);
    let now = ui.input(|i| i.time);
    let moves = how.moves && kit::smooth::lively() && ui.style().animation_time > 0.0;
    let mut pressed = None;
    let rect = fit.rect(at.left(), at.top(), at.width(), at.height());
    // Its own units: standing it is always 600 wide.
    let fit = Fit::new(rect.min, if lying { fit.k } else { fit.k * at.width() / CARD.x });
    let (w, h) = (rect.width() / fit.k, rect.height() / fit.k);
    let away = data.online.as_ref().is_some_and(|(here, _)| !here);
    let glow = art::glow_color(data.dressed.buddy.glow);
    let peak = matches!(foot, Foot::Own(own) if own.prestige_ready);
    let round = fit.len(22.0);
    let look = kit::look();

    ui.scope_builder(egui::UiBuilder::new().id_salt(("player-card", &data.key)).max_rect(rect), |ui| {
        let painter = ui.painter().clone();
        let shine = if peak { kit::pal::amber().gamma_multiply(0.55) } else { glow.gamma_multiply(if away { 0.1 } else { 0.28 }) };
        fit::soft(&painter, rect, round, shine.gamma_multiply(look.glow), fit.len(30.0), false);
        painter.rect_filled(rect, round, look.ground);

        // The big room, and beside or under it the rest.
        let (room_w, room_h) = if lying { ((w - 760.0).max(BESIDE), h) } else { (w, h - (tall(data, foot) - ROOM)) };
        let r = round.min(255.0) as u8;
        let corners = if lying { CornerRadius { nw: r, sw: r, ..CornerRadius::ZERO } } else { CornerRadius { nw: r, ne: r, ..CornerRadius::ZERO } };
        room::big(&painter, fit, room_w, if lying { h } else { room_h - 3.0 }, glow, away, corners);
        if lying {
            painter.vline(fit.pos(room_w, 0.0).x, rect.y_range().shrink(fit.len(1.5)), Stroke::new(fit.len(3.0).max(1.0), glow));
        }
        in_the_room(ui, fit, vec2(room_w, room_h), lying, data, &mut how, &mut state, moves, &mut pressed);

        let (x, y, wide) = if lying { (room_w + 24.0, ((h - (FIRST + GAP + SECOND + WORDS + BUTTONS - 14.0)) / 2.0).max(14.0), w - room_w - 48.0) } else { (28.0, room_h + 19.0, w - 56.0) };
        let mut y = y;
        match state.side {
            Side::Met => met(ui, fit, x, y, wide, data, glow, &mut state),
            Side::Names => names(ui, fit, x, y, wide, glow, &mut state, &mut pressed, data, foot),
            Side::Rooms => rooms(ui, fit, x, y, wide, data, foot, if away { glow.gamma_multiply(0.6) } else { glow }, peak, &mut state, &mut pressed),
        }
        y += FIRST + WORDS + 14.0 + if has_second(data) { GAP + SECOND } else { 0.0 };
        buttons(ui, fit, x, y + 6.0, wide, data, foot, &mut state, &mut pressed, moves.then_some(now));

        painter.rect_stroke(rect, round, Stroke::new(fit.len(3.0).max(1.0), glow.gamma_multiply(if away { 0.6 } else { 1.0 })), StrokeKind::Inside);
        if let Some(since) = state.burst {
            let t = ((now - since) / BURST) as f32;
            if t < 1.0 {
                room::burst(&ui.ctx().layer_painter(ui.layer_id()), fit, room_w / 2.0, room_h * 0.6, t);
                ui.ctx().request_repaint();
            } else {
                state.burst = None;
                pressed = Some(Pressed::Levels);
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(state_id(), state));
    pressed
}

/// The buttons beside the buddy: how wide and tall, and how far from the
/// room's sides and its foot.
const KEY: Vec2 = vec2(100.0, 44.0);
const KEY_IN: f32 = 22.0;
const KEY_UP: f32 = 67.0;
const KEY_UP_LYING: f32 = 64.0;

/// The rooms the tests look at, and where the words are in them: as drawn, in a
/// window of 1366 by 768 and of 2560 by 1440 (`in_the_room`), and lying down.
#[cfg(test)]
pub(super) const ROOMS: [(Vec2, bool, f32); 4] = [(vec2(600.0, 548.0), false, 172.0), (vec2(600.0, 804.0), false, 255.5), (vec2(600.0, 962.0), false, 318.5), (vec2(390.0, 390.0), true, 118.0)];

/// Where the buddy stands in its room and how large it is, in units or, once
/// `on` the screen, in points.
#[derive(Clone, Copy, Debug)]
pub(in crate::shell) struct Stands {
    /// While it stands, sits or sleeps: its middle, its feet and its size.
    rest: (Pos2, f32),
    /// While it makes a big move: a step back, so that it never goes behind
    /// the buttons or through a wall.
    back: (Pos2, f32),
    /// The lowest the words above it reach.
    top: f32,
    /// Between the buttons and over them it is clear of them: how far to each
    /// side of its middle that is, and where they begin. `None`: no buttons.
    keys: Option<(f32, f32)>,
    /// How far to each side the walls are.
    walls: f32,
    /// From the wall behind it to just before its front edge.
    floor: egui::Rangef,
    /// How far the mouse has taken it from where it stands, and whether it
    /// still has it.
    pub held: (Vec2, bool),
}

/// How far from the room's sides it stays with all of it: the picture ends at
/// the line around the card, 3 units in.
const EDGE: f32 = 5.0;

/// How long the step back takes, in seconds.
const STEP: f32 = 0.25;

impl Stands {
    /// In a room of `size` with or without the buttons (`keys`), under words at
    /// `line_y`.
    pub(super) fn new(size: Vec2, lying: bool, keys: bool, line_y: f32, d: &art::Dressed) -> Stands {
        /// How far a stretch reaches below the feet, of its size.
        const BENDS: f32 = 0.07;
        // Young ones stay a little smaller; the largest stay clear of the words
        // while they wave.
        let age = ((d.relative_size() - 0.5) / 0.7).clamp(0.0, 1.0);
        let of_room = (0.8 + 0.2 * age).min(0.915) / buddy3d::tall(d).max(0.92);
        let floor = size.y - line_y - 26.0;
        let front = if lying { 34.0 } else { 40.0 };
        let (left, right) = buddy3d::wide(d);
        let own = ((floor - front) * of_room).min(size.x * 0.7).min((size.x / 2.0 - 6.0) / left.max(right));
        // Most stand at the front. One with a low, wide tail, fin or arm stands
        // as far back as it takes to be clear of the buttons, and no further.
        let (mut front, mut own) = (front, own);
        if keys {
            let key = if lying { KEY_UP_LYING } else { KEY_UP } + 6.0;
            let between = size.x / 2.0 - KEY_IN - KEY.x - 4.0;
            let skirt = buddy3d::skirt(d);
            while front < floor / 2.0 && skirt.iter().any(|(up, out)| front + up * own < key && out * own > between) {
                front += 1.0;
                own = own.min((floor - front) * of_room);
            }
        }
        let sides = (size.x / 2.0 - 12.0) / buddy3d::roams(d);
        let (own_back, up) = if keys {
            let up = front.max(if lying { KEY_UP_LYING } else { KEY_UP } + 4.0);
            let small = ((floor - up) * of_room / (1.0 + BENDS * of_room)).min(sides).min(own);
            (small, up + BENDS * small)
        } else {
            (own.min(sides), front)
        };
        // Two rows of words.
        let top = line_y + 36.0;
        let at = |up: f32| pos2(size.x / 2.0, size.y - up);
        Stands { held: (Vec2::ZERO, false), rest: (at(front), own), back: (at(up), own_back), top, keys: keys.then(|| (size.x / 2.0 - KEY_IN - KEY.x, size.y - if lying { KEY_UP_LYING } else { KEY_UP })), walls: size.x / 2.0 - EDGE, floor: egui::Rangef::new(room::WALL * size.y, size.y - 12.0) }
    }

    fn on(self, fit: Fit) -> Stands {
        let on = |(foot, own): (Pos2, f32)| (fit.pos(foot.x, foot.y), fit.len(own));
        Stands { held: self.held, rest: on(self.rest), back: on(self.back), top: fit.pos(0.0, self.top).y, keys: self.keys.map(|(x, y)| (fit.len(x), fit.pos(0.0, y).y)), walls: fit.len(self.walls), floor: egui::Rangef::new(fit.pos(0.0, self.floor.min).y, fit.pos(0.0, self.floor.max).y) }
    }

    pub fn rest(&self) -> (Pos2, f32) {
        self.rest
    }

    pub fn back(&self) -> (Pos2, f32) {
        self.back
    }

    /// How far up it has to go not to be behind a button with a part of it at
    /// `at`. That begins `soft` before the button, so it doesn't jump.
    pub fn under(&self, at: Pos2, soft: f32) -> f32 {
        let Some((beside, key)) = self.keys else { return 0.0 };
        let near = (at.x - self.rest.0.x).abs() - beside;
        let much = if soft > 0.0 { step((near / soft + 1.0).clamp(0.0, 1.0)) } else { f32::from(near > 0.0) };
        (at.y - key).max(0.0) * much
    }

    /// How much of its size something `large` may keep to fit between the
    /// walls, and between the words and the buttons.
    pub fn fits(&self, large: Vec2) -> f32 {
        let low = self.keys.map_or(self.rest.0.y, |(_, key)| key);
        (2.0 * self.walls / large.x.max(1.0)).min((low - self.top) / large.y.max(1.0)).min(1.0)
    }

    /// Where the floor is seen, from top to bottom.
    pub fn floor(&self) -> egui::Rangef {
        self.floor
    }

    /// The room itself, on the screen: for `Pose::room`.
    pub fn room(&self) -> Room {
        let around = |far: f32| egui::Rangef::point(self.rest.0.x).expand(far);
        Room { walls: around(self.walls), keys: self.keys.map(|(beside, key)| (around(beside), key)) }
    }

    /// How far to the side it has to go not to be in a wall with a part of it
    /// at `at`.
    pub fn off_the_wall(&self, at: Pos2) -> f32 {
        let x = at.x - self.rest.0.x;
        -x.signum() * (x.abs() - self.walls).max(0.0)
    }

    /// The lowest the words above it reach.
    pub fn top(&self) -> f32 {
        self.top
    }

    /// Its size there for a jump `up` squares high: small enough to stay under
    /// the words, too.
    fn jump(&self, up: f32) -> f32 {
        self.back.1.min((self.back.0.y - self.top) / up.max(0.1))
    }

    /// Where it is now, stepping back smoothly for a big move and forth again
    /// after it.
    pub fn now(&self, ui: &egui::Ui, reach: Reach) -> (Pos2, f32) {
        let t = |what: &str, on| ui.ctx().animate_bool_with_time_and_easing(ui.scope_id().with(what), on, STEP, step);
        let between = |a: (Pos2, f32), b: (Pos2, f32), t: f32| (a.0.lerp(b.0, t), egui::lerp(a.1..=b.1, t));
        let back = between(self.rest, self.back, t("steps-back", reach != Reach::Stands));
        let jumps = t("jumps", matches!(reach, Reach::Jumps(_)));
        if jumps <= 0.0 && !matches!(reach, Reach::Jumps(_)) {
            return back;
        }
        // One jump right after another: from its height to the next one's.
        let id = ui.scope_id().with("how-high");
        let up = match reach {
            Reach::Jumps(up) => up,
            _ => ui.data(|d| d.get_temp(id)).unwrap_or(1.0),
        };
        ui.data_mut(|d| d.insert_temp(id, up));
        let up = ui.ctx().animate_value_with_time(id, up, STEP);
        between(back, (self.back.0, self.jump(up)), jumps)
    }
}

/// How far what it does takes it from where it stands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell) enum Reach {
    Stands,
    /// To the sides or down.
    Out,
    /// Up, too: so many squares.
    Jumps(f32),
}

/// Slow at both ends.
fn step(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// A move that reaches past where it stands. It walks on the spot.
fn is_big(play: Play) -> bool {
    !matches!(play, Play::Idle | Play::Sleep | Play::Walk)
}

/// What `play`, or something of its own like a stretch, takes.
pub(super) fn reach(ui: &egui::Ui, d: &art::Dressed, play: Option<(Play, f64)>) -> Reach {
    match play {
        Some((play, _)) if is_big(play) => Reach::Jumps(buddy3d::sweep(d, play).up),
        _ if buddy3d::reaches(ui.ctx(), d) => Reach::Out,
        _ => Reach::Stands,
    }
}

/// The neon name, the buddy, and what is pressed in the big room.
#[allow(clippy::too_many_arguments)]
fn in_the_room(ui: &mut egui::Ui, fit: Fit, size: Vec2, lying: bool, data: &CardData, how: &mut How, state: &mut State, moves: bool, pressed: &mut Option<Pressed>) {
    let painter = ui.painter().clone();
    let middle = size.x / 2.0;
    // A room taller than drawn has a larger buddy and name in it.
    let grown = if lying { 0.7 } else { (size.y / ROOM).min(1.4) };
    let typed = state.name.trim();
    let name = if state.side == Side::Names && !typed.is_empty() && !naming::refused(typed) { typed } else { &data.name };
    // What a very tall room has over that goes above the name and below it.
    let over = if lying { 0.0 } else { (size.y - ROOM * grown) * 0.4 };
    let name_y = if lying { 72.0 } else { 107.0 * grown + over };
    fit.title(&painter, middle, name_y, Align::Center, 74.0 * grown.min(1.15), size.x * 0.72 - 10.0, name);

    let line_y = if lying { 118.0 } else { 172.0 * grown + over };
    if let Some((here, words)) = &data.online {
        let color = if *here { kit::pal::mint() } else { kit::pal::muted() };
        let said = fit.words(&painter, middle + 9.0, line_y, Align::Center, text, 18.0, 0.0, color, size.x * 0.72 - 30.0, words);
        painter.circle_filled(pos2(said.left() - fit.len(14.0), said.center().y), fit.len(5.0), color);
    } else if let Some(said) = data.mine.as_ref().and_then(|m| m.said.as_ref()) {
        let most = size.x * 0.72 - 16.0;
        fit.two_lines(&painter, middle, line_y, Align::Center, text, 18.0, kit::pal::mint(), most, said);
    }

    let dressed = &data.dressed;
    let relative = dressed.relative_size();
    let stands = Stands::new(size, lying, data.mine.is_some(), line_y, dressed).on(fit);
    let (foot, own) = stands.rest();
    let ground = (foot.y - fit.pos(0.0, 0.0).y) / fit.k;
    let clip = ui.max_rect().shrink(fit.len(3.0)).intersect(ui.clip_rect());
    let inside = painter.with_clip_rect(clip.intersect(fit.rect(0.0, 0.0, size.x, size.y)));
    let away = data.online.as_ref().is_some_and(|(here, _)| !here);
    let time = super::alive(ui, dressed, how.moves);
    let play = time.and_then(|t| {
        let into = t - state.since;
        (into >= 0.0 && into < buddy3d::length(dressed, state.play)).then_some((state.play, into))
    });
    let asleep = away || data.mine.as_ref().is_some_and(|m| m.asleep);
    // A pet or a hello on a click; dragged, it is picked up.
    let clear = if data.mine.is_some() { size.x - 2.0 * 132.0 } else { size.x };
    let hit = Rect::from_center_size(foot - vec2(0.0, own * 0.45), vec2((own * 0.8).min(fit.len(clear)), own * 0.9));
    let id = ui.scope_id().with("say-hi");
    let held_at = ui.data(|d| d.get_temp::<egui::Vec2>(id)).unwrap_or_default();
    let response = ui.interact(hit.translate(held_at), id, if away { Sense::hover() } else { Sense::click_and_drag() });
    let walls = Rect::from_min_max((inside.clip_rect().min - foot + vec2(own * 0.4, own)).to_pos2(), (inside.clip_rect().max - foot - vec2(own * 0.4, 0.0)).to_pos2());
    let (by, lifted) = super::at_home::picked_up(ui, &response, walls, moves);
    ui.data_mut(|d| d.insert_temp(id, by));
    let stands = Stands { held: (by, lifted), ..stands };
    match how.buddy.as_mut() {
        Some(paint) => paint(ui, &inside, &stands, play),
        None => {
            // Asleep, it sleeps on: nobody is there to wave back.
            let play = if asleep { Some((Play::Sleep, time.unwrap_or(0.0))) } else { play };
            let (foot, own) = stands.now(ui, reach(ui, dressed, play));
            let pose = Pose { play, room: Some(stands.room()), lifted, up: -by.y, ..Pose::default() };
            banada_ui::buddy3d::paint_contact(&inside, pos2(foot.x + by.x, foot.y), own, -by.y);
            art::paint_stage(&inside, dressed, super::standing(dressed, foot + by, own), own / relative, pose, time);
        }
    }
    if asleep && play.is_none() || away {
        let up = own / fit.k * buddy3d::tall(dressed).min(1.0);
        room::zs(&painter, fit, middle + own / fit.k * 0.24, ground - up * 0.82, moves.then(|| ui.input(|i| i.time)));
        if moves {
            ui.ctx().request_repaint();
        }
    }
    let say = if data.mine.is_some() { "Pet" } else { "Say hi" };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if data.mine.is_some() { "Pet it" } else { "Say hi" }));
    let mut petted = false;
    // In the hand it is being carried, not petted: no tip over it then.
    let response = if away { response } else { response.on_hover_cursor(CursorIcon::PointingHand) };
    let response = if lifted { response } else { response.tip_in(kit::pal::mint(), say) };
    if !away && response.clicked() {
        state.play = MOVES[state.clicks % MOVES.len()];
        state.clicks += 1;
        state.since = ui.input(|i| i.time);
        petted = data.mine.is_some();
    }

    if let Some(mine) = &data.mine {
        let y = size.y - if lying { KEY_UP_LYING } else { KEY_UP };
        let mint = kit::pal::mint();
        if room::button(ui, fit, Rect::from_min_size(pos2(KEY_IN, y), KEY), Kind::Key(mint), "Pet", &[Part::Words("Pet")], true).clicked() {
            state.cheer(ui.input(|i| i.time));
            petted = true;
        }
        let (word, tip) = if mine.quiet { ("Talk", format!("Let {} talk again", data.name)) } else { ("Shh", format!("{} only speaks up when it matters", data.name)) };
        let hush = room::button(ui, fit, Rect::from_min_size(pos2(size.x - KEY_IN - KEY.x, y), KEY), Kind::Key(kit::pal::violet()), word, &[Part::Words(word)], true);
        if hush.tip_in(kit::pal::violet(), tip).clicked() {
            *pressed = Some(Pressed::Hush(!mine.quiet));
        }
        if room::corner(ui, fit, 18.0, 18.0, "Change name", room::pencil) {
            if state.side == Side::Names {
                state.side = Side::Rooms;
            } else {
                state.type_name(&data.name);
            }
        }
    }
    if how.closes && room::corner(ui, fit, size.x - 62.0, 18.0, "Close", |p, r, c| kit::pieces::glyph(p, r, kit::pieces::Glyph::Cross, c)) {
        *pressed = Some(Pressed::Close);
    }
    if petted {
        *pressed = Some(Pressed::Pet);
    }
}

/// A little room, and what pointing at it and pressing it does: `None` when
/// it is only looked at.
#[allow(clippy::too_many_arguments)]
fn cube(ui: &mut egui::Ui, fit: Fit, at: Rect, air: Air, name: &str, press: bool) -> (Rect, egui::Response) {
    let place = fit.rect(at.left(), at.top(), at.width(), at.height());
    let response = ui.interact(place, ui.scope_id().with(("little-room", name)), if press { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(if press { egui::Role::Button } else { egui::Role::Label }, true, name));
    let back = room::little(ui.painter(), fit, at, air, press && response.hovered(), 2.0);
    if response.has_focus() {
        ui.painter().rect_stroke(place.expand(fit.len(2.0)), fit.len(12.0), Stroke::new(1.5, kit::look().accent_hover), StrokeKind::Outside);
    }
    (back, if press { response.on_hover_cursor(CursorIcon::PointingHand) } else { response })
}

/// "70.2" and "billion shells", or "112,051" and "shells".
fn amount(shells: Shells) -> (String, String) {
    let words = shells.words();
    match words.split_once(' ') {
        Some((number, name)) => (number.to_owned(), format!("{name} shells")),
        None => (words, if shells == 1 { "shell".to_owned() } else { "shells".to_owned() }),
    }
}

/// The level's words: "Level 23", its prestige, and the rank or the unit.
fn level_words(standing: &Standing, data: &CardData) -> (String, Option<String>, String) {
    let branch = data.dressed.branch();
    if standing.prestige >= Standing::PRESTIGES {
        let who = standing.envelope.map_or_else(|| branch.rank(ranks::level_of(standing)), |e| e.unit(branch));
        return ("Prestige Master".to_owned(), None, format!("{who}, level {}", standing.master));
    }
    let prestige = (standing.prestige > 0).then(|| format!("PRESTIGE {}", standing.prestige));
    (format!("Level {}", standing.level), prestige, branch.rank(standing.level).to_owned())
}

/// The little rooms and the line of words under them.
#[allow(clippy::too_many_arguments)]
fn rooms(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, data: &CardData, foot: &Foot, glow: Color32, peak: bool, state: &mut State, pressed: &mut Option<Pressed>) {
    let own = data.mine.is_some();
    let leads = |tag: &str| data.tags.contains(&tag);
    let lit = Air::Lit(glow);
    let days = data.days.max(1);
    let days_label = if days == 1 { "day together" } else { "days together" };
    let mut right = Rect::from_min_size(pos2(x, y), vec2(wide, FIRST));

    if let Some(standing) = &data.standing {
        let first = ((wide - GAP) * 0.6184).round();
        let at = Rect::from_min_size(pos2(x, y), vec2(first, FIRST));
        right = right.with_min_x(x + first + GAP);
        let press = matches!(foot, Foot::Own(_));
        let air = if peak { Air::Lit(kit::pal::amber()) } else { lit };
        let (back, response) = cube(ui, fit, at, air, &levels::words(standing), press);
        // The badge: the same room left of it, above and below.
        let side = 71.0;
        let gap = (back.height() - side) / 2.0;
        badge(ui, fit, Rect::from_min_size(back.min + Vec2::splat(gap), Vec2::splat(side)), standing, data.dressed.branch());
        let (title, prestige, rank) = level_words(standing, data);
        let mut lines = vec![Line { words: &title, of: text_strong, units: if title.len() > 9 { 24.0 } else { 30.0 }, color: kit::pal::text(), tall: if title.len() > 9 { 27.0 } else { 33.0 } }];
        if let Some(prestige) = &prestige {
            lines.push(Line::crown(prestige));
        }
        lines.push(Line::small(&rank));
        if leads("Highest level") && prestige.is_none() {
            lines.push(Line::crown("HIGHEST LEVEL"));
        }
        room::lines(ui.painter(), fit, back.with_min_x(back.left() + gap + side + 6.0), &lines);
        let response = match () {
            _ if leads("Highest level") => response.tip_in(kit::pal::amber(), "Highest level in the group"),
            _ if press => response.tip("All about levels"),
            _ => response,
        };
        if response.clicked() {
            *pressed = Some(Pressed::Levels);
        }
    }

    // Your shells, a friend's, or how long you know each other.
    let shells = data.shells.or(data.standing.map(|s| s.purse).filter(|p| *p > Shells::ZERO));
    match shells {
        Some(shells) => {
            let (number, of) = amount(shells);
            let (back, response) = cube(ui, fit, right, lit, &shells.count(), own);
            let mut lines = vec![Line::number(&number, 32.0), Line::small(&of)];
            if leads("Richest") {
                lines.push(Line::crown("RICHEST"));
            }
            room::lines(ui.painter(), fit, back, &lines);
            if own {
                // Every digit, a click away as at every purse.
                if response.clicked() {
                    kit::roll::switch(ui.ctx());
                }
                let hint = kit::roll::hint(ui.ctx());
                response.tip_amount(kit::pal::amber(), &kit::roll::written(ui.ctx(), shells), "shells", hint);
            } else if leads("Richest") {
                response.tip_in(kit::pal::amber(), "Richest in the group");
            }
        }
        None => {
            let number = days.to_string();
            let (back, _) = cube(ui, fit, right, lit, &format!("{number} {days_label}"), false);
            room::lines(ui.painter(), fit, back, &[Line::number(&number, 32.0), Line::small(days_label)]);
        }
    }

    let second = y + FIRST + GAP;
    let words_y = if has_second(data) { second + SECOND + 28.0 } else { y + FIRST + 28.0 };
    let painter = ui.painter().clone();
    if let Some(mine) = &data.mine {
        let hats: Vec<Hat> = super::unlocks::hats_shown(&mine.hats).collect();
        let each = (wide - 9.0 * (hats.len().max(1) - 1) as f32) / hats.len().max(1) as f32;
        for (i, hat) in hats.into_iter().enumerate() {
            let at = Rect::from_min_size(pos2(x + i as f32 * (each + 9.0), second), vec2(each, SECOND));
            let (has, on) = (mine.hats.contains(&hat), mine.wearing == Some(hat));
            let press = has && !mine.young;
            let air = if on { Air::On } else if has { lit } else { Air::Dark };
            let (back, response) = cube(ui, fit, at, air, hat.label(), press);
            let side = back.width().min(63.0) * if press && response.hovered() { 1.1 } else { 1.0 };
            let place = Rect::from_center_size(back.center(), Vec2::splat(side));
            let place = fit.rect(place.left(), place.top(), side, side);
            if has {
                art::paint_hat(ui.painter(), place, hat, true);
            } else {
                art::paint_hat_shape(ui.painter(), place, hat, kit::look().line.gamma_multiply(0.75));
            }
            let (color, words) = match () {
                _ if !has => (kit::pal::muted(), hat.how()),
                _ if mine.young => (kit::pal::muted(), "Yours. It fits once it's grown"),
                _ if on => (kit::pal::cyan(), "Wearing it"),
                _ => (kit::pal::cyan(), "Put it on"),
            };
            if response.tip_titled(color, hat.label(), words).clicked() {
                *pressed = Some(Pressed::Hat(hat));
            }
        }
        // While a buy is asked about, this line says why.
        if let Some(left_over) = match foot {
            Foot::Own(own) if state.asking => own.leaves,
            _ => None,
        } {
            let why = match foot {
                Foot::Own(own) if state.price_above => format!("Costs {}, leaves you {} shells.", own.most_price.words(), left_over.words()),
                _ => format!("That leaves you {} shells.", left_over.words()),
            };
            fit.words(&painter, x + wide / 2.0, words_y, Align::Center, text_strong, 18.0, 0.0, kit::pal::amber(), wide, &why);
            return;
        }
        let played = data.played.as_ref().map(|p| format!(", {p} played")).unwrap_or_default();
        let together = format!("{}{played}", kit::plural(days as usize, "day"));
        let left = fit.words(&painter, x, words_y, Align::Min, text, 18.0, 0.0, kit::pal::text_body(), wide * 0.4, &together);
        let about = format!("All about {}", data.name);
        let about_wide = (room::wide(&painter, fit, text, 18.0, &about)).min(wide * 0.42);
        if room::link(ui, fit, x + wide, words_y, Align::Max, wide * 0.42, false, &about) {
            *pressed = Some(Pressed::About);
        }
        if mine.met.is_some() {
            let from = (left.right() - fit.origin.x) / fit.k;
            let to = x + wide - about_wide;
            if room::link(ui, fit, (from + to) / 2.0, words_y, Align::Center, to - from - 20.0, false, "How we met") {
                state.side = Side::Met;
            }
        }
        return;
    }

    if let Some(standing) = data.standing.as_ref().filter(|_| has_second(data)) {
        let share = (wide - 30.0) / 510.0;
        let mut left = x;
        let mut next = |w: f32| {
            let at = Rect::from_min_size(pos2(left, second), vec2(w * share, SECOND));
            left += w * share + 10.0;
            at
        };
        // Their trophies, the newest three, or that there are none.
        let mut holds: Vec<&str> = data.holds.iter().map(String::as_str).collect();
        if data.tusk && !holds.contains(&banada_core::talk::TUSK) {
            holds.insert(0, banada_core::talk::TUSK);
        }
        let shown = &holds[..holds.len().min(3)];
        let (back, response) = cube(ui, fit, next(148.0), lit, &kit::plural(holds.len(), "trophy").replace("trophys", "trophies"), false);
        if shown.is_empty() {
            room::lines(ui.painter(), fit, back, &[Line::number("0", 27.0), Line::small("trophies")]);
        } else {
            let each = 38.0_f32.min(back.width() / shown.len() as f32);
            let from = back.center().x - each * shown.len() as f32 / 2.0;
            let said: Vec<String> = shown.iter().enumerate().filter_map(|(i, word)| shelf::paint_trophy(ui.painter(), fit.rect(from + each * i as f32, back.center().y - 27.0, each, 54.0), word)).collect();
            response.tip(said.join("\n"));
        }
        let mut fact = |ui: &mut egui::Ui, w: f32, number: String, label: &str| {
            let (back, response) = cube(ui, fit, next(w), lit, &format!("{number} {label}"), false);
            room::lines(ui.painter(), fit, back, &[Line::number(&number, 27.0), Line::small(label)]);
            response
        };
        let winter = standing.winter.max(1);
        let response = fact(ui, 104.0, winter.to_string(), if winter == 1 { "winter" } else { "winters" });
        response.tip_titled(kit::pal::amber(), "Brick by Brick", kit::plural(standing.landmarks as usize, "landmark"));
        fact(ui, 104.0, kit::format::thousands(days), if days == 1 { "day" } else { "days" });
        let all = super::feats_shown(&data.feats).count();
        let response = fact(ui, 154.0, format!("{}/{all}", data.feats.len()), "achievements");
        if leads("Most things") {
            response.tip_in(kit::pal::amber(), "Most things in the group");
        }
    }

    // How sending went, in the place of who it is: nothing moves for it.
    if let Foot::Friend(SendFoot { send: (.., Some(why)), .. }) = foot {
        fit.words(&painter, x + wide / 2.0, words_y, Align::Center, text, 18.0, 0.0, kit::pal::amber(), wide, why);
        return;
    }
    match data.lately.first() {
        Some(lately) => {
            let who = fit.words(&painter, x, words_y, Align::Min, text, 18.0, 0.0, kit::pal::text_body(), wide * 0.55, &data.line);
            let room = x + wide - (who.right() - fit.origin.x) / fit.k - 24.0;
            let galley = kit::fit::line(&painter, fit.len(room), fit.size(17.0), fit.font(text, 18.0), 0.0, kit::pal::text_body(), lately);
            let place = egui::Align2::RIGHT_CENTER.anchor_size(fit.pos(x + wide, words_y), galley.size());
            let more = galley.elided || data.lately.len() > 1;
            painter.galley(place.min, galley, kit::pal::text_body());
            let response = ui.interact(place, ui.scope_id().with("lately"), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, lately));
            if more {
                response.tip(data.lately.join("\n"));
            }
        }
        None => {
            fit.words(&painter, x + wide / 2.0, words_y, Align::Center, text, 18.0, 0.0, kit::pal::text_body(), wide, &data.line);
        }
    }
}

/// The level's badge, without its number: that stands beside it.
fn badge(ui: &egui::Ui, fit: Fit, at: Rect, standing: &Standing, branch: ranks::Branch) {
    let rect = fit.rect(at.left(), at.top(), at.width(), at.height());
    levels::emblem(ui.painter(), rect, standing, branch, false);
}

/// How you met: four rooms, only for you.
#[allow(clippy::too_many_arguments)]
fn met(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, data: &CardData, glow: Color32, state: &mut State) {
    let each = (wide - GAP) / 2.0;
    const TALL: f32 = 101.0;
    if let Some(met) = data.mine.as_ref().and_then(|m| m.met.as_ref()) {
        for (i, (what, word)) in met.iter().enumerate() {
            let at = Rect::from_min_size(pos2(x + (i % 2) as f32 * (each + GAP), y + (i / 2) as f32 * (TALL + GAP)), vec2(each, TALL));
            let (back, _) = cube(ui, fit, at, Air::Lit(glow), &format!("{what}: {word}"), false);
            room::lines(ui.painter(), fit, back, &[Line { words: what, of: text_strong, units: 18.0, color: kit::pal::text(), tall: 24.0 }, Line::small(word)]);
        }
    }
    let words_y = y + FIRST + GAP + SECOND + 28.0;
    fit.words(ui.painter(), x, words_y, Align::Min, text, 18.0, 0.0, kit::pal::muted(), wide * 0.6, "Only you can see this.");
    if room::link(ui, fit, x + wide, words_y, Align::Max, wide * 0.3, false, "Back") {
        state.side = Side::Rooms;
    }
}

/// The name that would be kept: what is typed, when it is a new one that
/// friends can read.
fn named(typed: &str, now: &str) -> Option<String> {
    let name = typed.trim();
    (!name.is_empty() && name != now && !naming::refused(name)).then(|| name.to_owned())
}

/// The box a name is typed in, `at` in units, as wide and tall as that. The
/// first time it takes the keyboard, with the old name ready to be typed over.
/// True: Enter was pressed in it.
pub(super) fn name_box(ui: &mut egui::Ui, fit: Fit, at: Rect, glow: Color32, name: &mut String, fresh: &mut bool) -> bool {
    let refused = naming::refused(name);
    let color = if refused { kit::pal::coral() } else { glow };
    let place = fit.rect(at.left(), at.top(), at.width(), at.height());
    fit::soft(ui.painter(), place, fit.len(12.0), color.gamma_multiply(0.38 * kit::look().glow), fit.len(20.0), false);
    let back = room::little(ui.painter(), fit, at, Air::Lit(color), false, 3.0);
    // A long name is written smaller, with room for the letters' slant.
    let units = at.height() * 0.46;
    let most = back.width() - 70.0;
    let units = units * (most / (room::wide(ui.painter(), fit, script, units, name) + 26.0)).min(1.0);
    let font = script(fit.size(units));
    let tall = ui.fonts_mut(|f| f.row_height(&font));
    let room = fit.rect(back.center().x - most / 2.0, back.top(), most, back.height());
    let field = Rect::from_center_size(room.center(), vec2(room.width(), tall));
    let id = ui.scope_id().with("name-box");
    // Anywhere in the box is in the field.
    if ui.interact(place, id.with("box"), Sense::click()).on_hover_cursor(CursorIcon::Text).clicked() {
        ui.memory_mut(|m| m.request_focus(id));
    }
    // The last letter leans out of its own width, where the field would cut it.
    let lean = fit.len(units * 0.3);
    let written = font.clone();
    let mut leaning = move |ui: &egui::Ui, words: &dyn egui::TextBuffer, _: f32| {
        let galley = ui.painter().layout_no_wrap(words.as_str().to_owned(), written.clone(), kit::pal::warm_white());
        let mut wider = egui::Galley::clone(&galley);
        wider.rect.max.x += lean;
        std::sync::Arc::new(wider)
    };
    let edit = egui::TextEdit::singleline(name)
        .id(id)
        .font(font)
        .text_color(kit::pal::warm_white())
        .hint_text(egui::RichText::new("A name").color(kit::look().line))
        .align(egui::Align2::CENTER_CENTER)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .layouter(&mut leaning)
        .desired_width(field.width());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field));
    let response = child.add(edit);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Name"));
    if response.changed() {
        *name = naming::typed(name);
    }
    if std::mem::take(fresh) {
        response.request_focus();
        let mut typing = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        typing.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(name.chars().count()))));
        typing.store(ui.ctx(), id);
    }
    let count = format!("{} / {NAME_CHARS}", name.chars().count());
    fit.words(ui.painter(), back.right() - 8.0, back.bottom() - 13.0, Align::Max, kit::mono, 17.0, 0.0, kit::pal::muted(), 90.0, &count);
    // A field of one line lets go of the keyboard at Enter.
    response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

/// Mr. Walrus on a name he won't have, or three to pick from. `at` in units.
/// Returns the one picked.
pub(super) fn under_the_box(ui: &mut egui::Ui, fit: Fit, at: Rect, glow: Color32, name: &str, ideas: usize) -> Option<&'static str> {
    if naming::refused(name) {
        let words = NO[name.chars().count() % NO.len()];
        let back = room::little(ui.painter(), fit, at, Air::Lit(glow), false, 2.0);
        let wide = room::wide(ui.painter(), fit, text, 20.0, words);
        let from = back.center().x - (wide + 72.0) / 2.0;
        kit::igloo_art::paint_walrus_face(ui.painter(), fit.rect(from, back.center().y - 32.0, 64.0, 64.0), Pose::default());
        let said = fit.words(ui.painter(), from + 76.0, back.center().y, Align::Min, text, 20.0, 0.0, kit::pal::text(), back.right() - from - 80.0, words);
        ui.interact(said, ui.scope_id().with("walrus-says"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
        return None;
    }
    let each = (at.width() - 22.0) / 3.0;
    let mut picked = None;
    for i in 0..3 {
        let idea = idea(ideas + i);
        let place = Rect::from_min_size(pos2(at.left() + i as f32 * (each + 11.0), at.top()), vec2(each, at.height()));
        let (back, response) = cube(ui, fit, place, Air::Lit(glow), idea, true);
        fit.words(ui.painter(), back.center().x, back.center().y, Align::Center, script, (at.height() * 0.58).min(31.0), 0.0, kit::pal::warm_white(), back.width() - 8.0, idea);
        if response.clicked() {
            picked = Some(idea);
        }
    }
    picked
}

/// The `n`th suggestion: all the names, in an order that looks like none.
fn idea(n: usize) -> &'static str {
    // 57 and 196 share no factor, so every name comes by once.
    NAMES[(n * 57 + 11) % NAMES.len()]
}

/// Somewhere among the suggestions.
pub(super) fn first_idea() -> usize {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |d| d.subsec_millis() as usize)
}

#[allow(clippy::too_many_arguments)]
fn names(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, glow: Color32, state: &mut State, pressed: &mut Option<Pressed>, data: &CardData, foot: &Foot) {
    // Without a foot the buttons come where the words are.
    let low = matches!(foot, Foot::None);
    let (first, second) = if low { (102.0, 60.0) } else { (FIRST, SECOND) };
    let entered = name_box(ui, fit, Rect::from_min_size(pos2(x, y), vec2(wide, first)), glow, &mut state.name, &mut state.fresh);
    let under = Rect::from_min_size(pos2(x, y + first + GAP), vec2(wide, second));
    if let Some(idea) = under_the_box(ui, fit, under, glow, &state.name, state.ideas) {
        state.name = idea.to_owned();
    }
    let words_y = y + FIRST + GAP + SECOND + 28.0;
    if !low && room::link(ui, fit, x + wide / 2.0, words_y, Align::Center, wide, true, "Never mind") {
        state.side = Side::Rooms;
    }
    if entered {
        call_it(ui, state, data, pressed);
    }
}

fn call_it(ui: &egui::Ui, state: &mut State, data: &CardData, pressed: &mut Option<Pressed>) {
    if let Some(name) = named(&state.name, &data.name) {
        *pressed = Some(Pressed::Name(name));
        state.side = Side::Rooms;
        state.cheer(ui.input(|i| i.time));
    } else {
        ui.memory_mut(|m| m.request_focus(ui.scope_id().with("name-box")));
    }
}

/// A button of the foot: its kind, name, what is on it, whether it can be
/// pressed, and its tip (a colour, a title or none, the words).
type Choice<'a> = (Kind, &'a str, &'a [Part<'a>], bool, Option<(Color32, String, String)>);

const BETWEEN: f32 = 14.0;

/// Buttons side by side in the middle of `wide`: how wide each is by its
/// words. Returns which was pressed.
fn row(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, all: &[Choice]) -> Option<usize> {
    let places = places(ui, fit, x, y, wide, all);
    draw(ui, fit, &places, all)
}

/// Where `row` stands each of its buttons.
fn places(ui: &egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, all: &[Choice]) -> Vec<Rect> {
    let size = |kind: Kind, parts: &[Part]| match kind {
        Kind::Call => vec2(room::parts_wide(ui.painter(), fit, parts, 18.0) + 44.0, 56.0),
        Kind::Key(_) => vec2((room::parts_wide(ui.painter(), fit, parts, 17.0) + 28.0).max(96.0), 52.0),
    };
    let sizes: Vec<Vec2> = all.iter().map(|b| size(b.0, b.2)).collect();
    let between = BETWEEN * (all.len() - 1) as f32;
    let used: f32 = sizes.iter().map(|s| s.x).sum();
    // Long words: every button gives a little.
    let share = ((wide - between) / used).min(1.0);
    let mut at = x + (wide - used * share - between) / 2.0;
    sizes
        .into_iter()
        .map(|size| {
            let place = Rect::from_min_size(pos2(at, y + (56.0 - size.y) / 2.0), vec2(size.x * share, size.y));
            at += size.x * share + BETWEEN;
            place
        })
        .collect()
}

fn draw(ui: &mut egui::Ui, fit: Fit, places: &[Rect], all: &[Choice]) -> Option<usize> {
    let mut hit = None;
    for (i, ((kind, name, parts, enabled, tip), &place)) in all.iter().zip(places).enumerate() {
        let mut response = room::button(ui, fit, place, *kind, name, parts, *enabled);
        if let Some((color, title, words)) = tip {
            response = match (title.is_empty(), enabled) {
                (_, false) => response.tip_off(words),
                (true, _) => response.tip_in(*color, words),
                _ => response.tip_titled(*color, title, words),
            };
        }
        if response.clicked() {
            hit = Some(i);
        }
    }
    hit
}

#[allow(clippy::too_many_arguments)]
fn buttons(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, data: &CardData, foot: &Foot, state: &mut State, pressed: &mut Option<Pressed>, time: Option<f64>) {
    if state.side == Side::Names {
        let name = state.name.trim().to_owned();
        let good = named(&name, &data.name).is_some();
        let words = format!("Call it {}", if name.is_empty() || naming::refused(&name) { "that" } else { &name });
        let call = [Part::Words(&words)];
        let shuffle = [Part::Words("Shuffle")];
        let leave = [Part::Words("Never mind")];
        let mut all: Vec<Choice> = vec![(Kind::Call, &words, &call, good, None), (Kind::Key(kit::pal::violet()), "Shuffle", &shuffle, true, None)];
        let low = matches!(foot, Foot::None);
        if low {
            all.push((Kind::Key(kit::accent()), "Never mind", &leave, true, None));
        }
        match row(ui, fit, x, if low { y - 88.0 } else { y }, wide, &all) {
            Some(0) => call_it(ui, state, data, pressed),
            Some(1) => state.ideas += 3,
            Some(_) => state.side = Side::Rooms,
            None => {}
        }
        return;
    }
    match foot {
        Foot::None => {}
        Foot::Own(own) => mine(ui, fit, x, y, wide, own, state, pressed, time),
        Foot::Friend(f) => {
            let (name, can, _) = &f.send;
            let words = if name.starts_with("Send ") { format!("Send {} over", f.mine) } else { name.clone() };
            let call = [Part::Words(&words)];
            // A treat that can't go now keeps its place.
            let prices = [Treat::Sardine, Treat::Salmon].map(|t| (t, visits::price(t).to_string()));
            let fish = [Sticker::Sardine, Sticker::Salmon];
            let parts: Vec<[Part; 2]> = prices.iter().zip(fish).map(|((_, price), fish)| [Part::Picture(fish, 25.0), Part::Words(price)]).collect();
            let left = match f.treats_left {
                0 => "No treats left this week".to_owned(),
                n => format!("{} left this week", kit::plural(n, "treat")),
            };
            let of = |i: usize| f.treats.as_ref().map(|t| &t[i]);
            let says = |i: usize| of(i).map_or(["Bring a sardine", "Bring a salmon"][i], |t| t.1.as_str());
            let tip = |i: usize, color| Some((color, ["Bring a sardine", "Bring a salmon"][i].to_owned(), left.clone()));
            let (cyan, pink) = (kit::pal::cyan(), kit::look().cards);
            let mut all: Vec<Choice> = vec![(Kind::Call, name, &call, *can, None)];
            if f.takes {
                all.push((Kind::Key(cyan), says(0), &parts[0], of(0).is_some_and(|t| t.2), tip(0, cyan)));
                all.push((Kind::Key(pink), says(1), &parts[1], of(1).is_some_and(|t| t.2), tip(1, pink)));
            }
            match row(ui, fit, x, y, wide, &all) {
                Some(0) => *pressed = Some(Pressed::Send(None)),
                Some(i) => *pressed = Some(Pressed::Send(Some(prices[i - 1].0))),
                None => {}
            }
        }
    }
}

/// Level up and buying many; at the top, Prestige.
#[allow(clippy::too_many_arguments)]
fn mine(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, own: &OwnFoot, state: &mut State, pressed: &mut Option<Pressed>, time: Option<f64>) {
    let shell = || Part::Picture(Sticker::Shell, 24.0);
    let amber = kit::pal::amber();
    if own.prestige_ready {
        if room::prestige(ui, fit, Rect::from_min_size(pos2(x, y - 3.0), vec2(wide, 62.0)), time) && state.burst.is_none() {
            let now = ui.input(|i| i.time);
            state.cheer(now);
            match time {
                Some(_) => state.burst = Some(now),
                None => *pressed = Some(Pressed::Levels),
            }
        }
        if time.is_some() {
            kit::smooth::next(ui.ctx());
        }
        return;
    }
    let buy = format!("Buy {}", own.most);
    // Where "Level up" would buy it: only one level can be, so it is the buy.
    let one = own.most == 1;
    let price = own.price.map_or_else(String::new, |p| p.words());
    let up = [Part::Words("Level up"), shell(), Part::Words(&price)];
    let many = [Part::Words(&buy)];
    let short = own.short.map(|(n, price)| (format!("Buy {n}"), price.count()));
    let dimmed = short.as_ref().map(|(words, _)| [Part::Words(words.as_str())]);
    let mut all: Vec<Choice> = vec![(Kind::Call, "Level up", &up, own.affordable, own.next_rank.clone().map(|r| (amber, String::new(), r)))];
    // One level to buy is what "Level up" does already.
    if own.most > 1 {
        all.push((Kind::Key(amber), "Buy as many as I can", &many, true, Some((amber, String::new(), own.most_price.count()))));
    } else if let (Some(parts), Some((_, price))) = (&dimmed, &short) {
        all.push((Kind::Key(amber), "Buy as many as I can", parts, false, Some((amber, String::new(), price.clone()))));
    }
    if state.asking && own.leaves.is_some() {
        let price = own.most_price.words();
        let (words, name) = if one { ("Buy 1", "Yes, level up") } else { (buy.as_str(), "Buy them all") };
        let (priced, bare, no) = ([Part::Words(words), shell(), Part::Words(&price)], [Part::Words(words)], [Part::Words("Not now")]);
        // "Not now" takes the very place that was pressed, so pressed twice
        // nothing is bought; the yes stands beside it, towards the other key.
        let pressed_key = places(ui, fit, x, y, wide, &all)[usize::from(!one)];
        let space = if one { x + wide - pressed_key.right() } else { pressed_key.left() - x } - BETWEEN;
        let full = room::parts_wide(ui.painter(), fit, &priced, 18.0) + 44.0;
        state.price_above = full > space;
        let yes: &[Part] = if state.price_above { &bare } else { &priced };
        let width = if state.price_above { (room::parts_wide(ui.painter(), fit, yes, 18.0) + 44.0).min(space) } else { full };
        let (from, to) = if one {
            let from = pressed_key.right() + BETWEEN;
            (from, from + width)
        } else {
            let to = pressed_key.left() - BETWEEN;
            (to - width, to)
        };
        let beside = Rect::from_min_max(pos2(from, y), pos2(to, y + 56.0));
        let keys: [Choice; 2] = [(Kind::Key(amber), "Not now", &no, true, None), (Kind::Call, name, yes, true, None)];
        match draw(ui, fit, &[pressed_key, beside], &keys) {
            Some(0) => state.asking = false,
            Some(_) => {
                state.asking = false;
                if one {
                    *pressed = Some(Pressed::LevelUp);
                    state.cheer(ui.input(|i| i.time));
                } else {
                    *pressed = Some(Pressed::BuyMost);
                }
            }
            None => {}
        }
        return;
    }
    state.asking = false;
    match row(ui, fit, x, y, wide, &all) {
        Some(0) if one && own.leaves.is_some() => state.asking = true,
        Some(0) => {
            *pressed = Some(Pressed::LevelUp);
            state.cheer(ui.input(|i| i.time));
        }
        Some(_) if own.leaves.is_some() => state.asking = true,
        Some(_) => *pressed = Some(Pressed::BuyMost),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every animal in every move: its head and tail never go behind Pet or
    /// Shh, nor through a wall.
    #[test]
    fn no_move_takes_it_behind_a_button_or_through_a_wall() {
        use banada_core::buddy::{Buddy, Species, Stage};
        const SIDE: u32 = 64;
        // As drawn, in a tall window, and lying down.
        let rooms = ROOMS;
        let one = |species: Species| {
            let d = banada_ui::buddy::Dressed { stage: Stage::Grown, ..banada_ui::buddy::Dressed::plain(Buddy { species, ..Buddy::of("test") }) };
            for play in Play::ALL.into_iter().filter(|p| is_big(*p)) {
                let length = buddy3d::length(&d, play);
                let mut looked = 0;
                let up = buddy3d::sweep(&d, play).up;
                for part in 1..4 {
                    let t = length * f64::from(part) / 4.0;
                    // Only once it has stepped back: a short one repeats.
                    if t < f64::from(STEP) {
                        continue;
                    }
                    looked += 1;
                    let (pixels, square) = buddy3d::picture(&d, SIDE, false, Some((play, t))).unwrap();
                    let feet = buddy3d::square_foot(&d, square);
                    for (size, lying, line_y) in rooms {
                        let stands = Stands::new(size, lying, true, line_y, &d);
                        let (foot, own) = (stands.back.0, stands.jump(up));
                        let k = own / square;
                        let key = size.y - if lying { KEY_UP_LYING } else { KEY_UP };
                        // The middle of each of its pixels.
                        for (i, _) in pixels.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] > 127) {
                            let x = ((i as u32 % SIDE) as f32 + 0.5 - SIDE as f32 / 2.0) * k;
                            let y = foot.y + ((i as u32 / SIDE) as f32 + 0.5 - feet) * k;
                            let said = format!("{species:?} {play:?} {part} in {size}: {x} {y}");
                            assert!(x.abs() < size.x / 2.0 - 3.0, "wall: {said}");
                            assert!(y < key || x.abs() < size.x / 2.0 - KEY_IN - KEY.x, "button: {said}");
                        }
                    }
                }
                assert!(looked > 0, "{species:?} {play:?}: over before it has stepped back");
            }
        };
        std::thread::scope(|s| {
            for some in Species::ALL.chunks(7) {
                s.spawn(move || some.iter().copied().for_each(one));
            }
        });
    }

    /// The 28 at each age, standing, asleep and walking on the spot.
    #[test]
    fn it_stands_clear_of_the_buttons() {
        use banada_core::buddy::{Buddy, Species, Stage};
        const SIDE: u32 = 96;
        let rooms = ROOMS;
        let one = |species: Species| {
            for stage in Stage::ALL {
                let d = banada_ui::buddy::Dressed { stage, ..banada_ui::buddy::Dressed::plain(Buddy { species, ..Buddy::of("test") }) };
                let stands = rooms.map(|(size, lying, line_y)| Stands::new(size, lying, true, line_y, &d).rest());
                // What it does by itself while it stands, where it then is.
                for (clip, back, pixels) in buddy3d::pastimes(&d, SIDE, 4) {
                    let (_, square) = buddy3d::picture(&d, SIDE, false, None).unwrap();
                    let feet = buddy3d::square_foot(&d, square);
                    for (size, lying, line_y) in rooms {
                        let stands = Stands::new(size, lying, true, line_y, &d);
                        let (foot, own) = if back { stands.back() } else { stands.rest() };
                        let k = own / square;
                        let key = size.y - if lying { KEY_UP_LYING } else { KEY_UP };
                        for (i, _) in pixels.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] > 127) {
                            let x = (((i as u32 % SIDE) as f32 + 0.5 - SIDE as f32 / 2.0) * k).abs();
                            let y = foot.y + ((i as u32 / SIDE) as f32 + 0.5 - feet) * k;
                            // Off the walls it is moved as it goes (`Pose::room`).
                            let beside = size.x / 2.0 - KEY_IN - KEY.x;
                            assert!(y < key || x < beside, "{species:?} {stage:?} {clip} in {size}: {x} {y}");
                        }
                    }
                }
                for play in [Play::Idle, Play::Sleep, Play::Walk] {
                    for part in 0..5 {
                        let t = buddy3d::length(&d, play) * f64::from(part) / 5.0;
                        let (pixels, square) = buddy3d::picture(&d, SIDE, false, Some((play, t))).unwrap();
                        let feet = buddy3d::square_foot(&d, square);
                        for ((size, lying, _), (foot, own)) in rooms.into_iter().zip(stands) {
                            let k = own / square;
                            let key = size.y - if lying { KEY_UP_LYING } else { KEY_UP };
                            for (i, _) in pixels.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] > 127) {
                                let x = ((i as u32 % SIDE) as f32 + 0.5 - SIDE as f32 / 2.0) * k;
                                let y = foot.y + ((i as u32 / SIDE) as f32 + 0.5 - feet) * k;
                                assert!(y < key || x.abs() < size.x / 2.0 - KEY_IN - KEY.x, "{species:?} {stage:?} {play:?} {part} in {size}: {x} {y}");
                            }
                        }
                    }
                }
            }
        };
        std::thread::scope(|s| {
            for some in Species::ALL.chunks(7) {
                s.spawn(move || some.iter().copied().for_each(one));
            }
        });
    }

    /// The 28 at each age, bare and in what stands highest.
    #[test]
    fn no_jump_covers_the_words() {
        use banada_core::buddy::{Buddy, Species, Stage};
        use banada_ui::buddy::{Dressed, Hat};
        const SIDE: u32 = 72;
        let rooms = ROOMS;
        let one = |species: Species| {
            let hats = |stage| [Hat::Toque, Hat::Scarf, Hat::ChefHat].into_iter().filter(move |_| stage != Stage::Hatchling).map(Some).chain([None]);
            for (stage, hat) in Stage::ALL.into_iter().flat_map(|stage| hats(stage).map(move |hat| (stage, hat))) {
                let d = Dressed { stage, hat, ..Dressed::plain(Buddy { species, ..Buddy::of("test") }) };
                for play in Play::ALL.into_iter().filter(|p| is_big(*p)) {
                    let high = buddy3d::sweep(&d, play).up;
                    for part in 0..6 {
                        let (pixels, square) = buddy3d::picture(&d, SIDE, false, Some((play, buddy3d::length(&d, play) * f64::from(part) / 6.0))).unwrap();
                        let first = pixels.as_chunks::<4>().0.iter().position(|p| p[3] > 127).unwrap() as u32 / SIDE;
                        let up = (buddy3d::square_foot(&d, square) - first as f32) / square;
                        for (size, lying, line_y) in rooms {
                            for keys in [true, false] {
                                let stands = Stands::new(size, lying, keys, line_y, &d);
                                let (foot, own) = (stands.back.0, stands.jump(high));
                                assert!(foot.y - up * own >= stands.top - 0.5, "{species:?} {stage:?} {hat:?} {play:?} {part} in {size}: {}", foot.y - up * own);
                            }
                        }
                    }
                }
            }
        };
        std::thread::scope(|s| {
            for some in Species::ALL.chunks(7) {
                s.spawn(move || some.iter().copied().for_each(one));
            }
        });
    }

    #[test]
    fn every_name_is_suggested_once_before_one_comes_back() {
        let mut all: Vec<&str> = (0..NAMES.len()).map(idea).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), NAMES.len());
        assert!(NAMES.iter().all(|n| !naming::refused(n) && naming::typed(n) == *n));
    }

    #[test]
    fn a_name_is_kept_only_when_it_is_new_and_kind() {
        assert_eq!(named(" Tuna ", "Waffles").as_deref(), Some("Tuna"));
        for typed in ["", "  ", "Waffles", "Dumbo"] {
            assert_eq!(named(typed, "Waffles"), None, "{typed}");
        }
    }
}
