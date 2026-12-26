//! Plinko's page, as the approved web page has it: chips bounce down a wall of
//! igloo blocks into thirteen slots, and 300 drops fill Mr. Walrus's arch.
//!
//! The rules and the money are `games::plinko`: a drop is settled the moment
//! it is made, and this page only acts it out. So the purse shown holds back
//! what is still falling, and leaving the page loses nothing.

use std::time::Duration;

use banada_core::shells::Shells;
use banada_ui::{burner, fire};
use eframe::egui::{self, pos2, vec2, Key as Letter, Rect, Sense};

use self::{
    atlas::Atlas,
    back::Back,
    board::Board,
    brush::Brush,
    crew::Crew,
    layout::Layout,
    lights::{Lights, Room},
    logic::{Run, Table},
    rack::{Act, Rack},
};
use super::{
    full_table::rack::{keys_off, typed},
    tabletop::{self, Stage, Top, TopRow},
    *,
};
use crate::{
    games::plinko::{self as rules, FULL},
    services::plinko_sounds::{self as sounds, Cue},
};

mod atlas;
mod back;
mod board;
mod brush;
mod crew;
mod draw;
mod happens;
mod layout;
mod lights;
mod logic;
mod rack;
#[cfg(test)]
mod tests;

/// How often what drops is written down, at most.
const WRITE: Duration = Duration::from_secs(5);
/// Idle this long, the arch begins to sink, and takes this long from full.
const RESTS: f64 = 5.0;
const SINKS: f32 = 45.0;

#[derive(Default)]
pub struct Plinko {
    board: Board,
    run: Run,
    lights: Lights,
    rack: Rack,
    crew: Crew,
    back: Back,
    atlas: Atlas,
    lay: Option<Layout>,
    /// The page has been looked at since it was last left.
    open: bool,
    /// About half the purse as it was then: the floor until the player says.
    half: Option<Shells>,
    /// The arch as it shows, in blocks, and how many are lit.
    level: f32,
    lit: u32,
    /// Mr. Walrus has said what the arch is for.
    told: bool,
    /// What Mr. Walrus says, and until when.
    says: Option<(&'static str, f64)>,
    /// Since when the board shakes.
    shake: Option<f64>,
    seen_at: f64,
    rules: bool,
    /// Space is holding Drop.
    spaced: bool,
}

impl Plinko {
    /// What is in the air is paid already.
    pub fn left(&mut self, igloo: &mut Igloo) {
        self.board.clear();
        (self.run, self.open, self.rules, self.told, self.says, self.shake) = (Run::default(), false, false, false, None, None);
        self.rack.rest();
        self.lights = Lights::default();
        igloo.write_now();
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk) -> Option<Nav> {
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            let area = ui.max_rect();
            ui.allocate_rect(area, Sense::hover());
            nav = self.page(ui, area, desk);
        });
        nav
    }

    /// The page was just opened: the night goes on where it was.
    fn sit_down(&mut self, desk: &Desk, now: f64) {
        let save = desk.igloo.get();
        self.open = true;
        self.half = Some(save.plinko.floor.unwrap_or_else(|| logic::half(save.shells)));
        self.board.fill = save.plinko.fill as f32;
        self.board.last_drop = self.board.time;
        self.board.best = self.board.best.max(save.plinko.best);
        self.level = self.board.fill / FULL as f32 * rules::BLOCKS as f32;
        self.lit = self.level as u32;
        self.seen_at = now;
    }

    fn floor(&self, desk: &Desk) -> Shells {
        desk.igloo.get().plinko.floor.or(self.half).unwrap_or(Shells::ZERO)
    }

    /// Let `change` drop, start or stop something, and say what came of it.
    fn act(&mut self, desk: &mut Desk, change: impl FnOnce(&mut Table)) {
        let Some(lay) = self.lay else { return };
        let floor = self.floor(desk);
        let (board, run) = (&mut self.board, &mut self.run);
        let (says, poured) = desk.igloo.update_often(WRITE, |save| {
            let mut table = Table { save, board, run, lay: &lay, floor, says: Vec::new(), poured: false };
            change(&mut table);
            (table.says, table.poured)
        });
        let now = self.board.time;
        if let Some(&words) = says.last() {
            self.says = Some((words, now + 2.6));
        }
        if poured {
            self.crew.walrus("pleased", now);
            sounds::play(Cue::Pour, 0.0);
        }
    }

    fn keys(&mut self, ui: &egui::Ui, acts: &mut Vec<Act>) {
        if typed(ui, Letter::Space) {
            self.spaced = true;
            acts.push(Act::Down);
        }
        if self.spaced && !ui.input(|i| i.key_down(Letter::Space) && i.focused) {
            self.spaced = false;
            acts.push(Act::Up);
        }
        for (i, key) in [Letter::Num1, Letter::Num2, Letter::Num3, Letter::Num4, Letter::Num5].into_iter().enumerate() {
            if typed(ui, key) {
                acts.push(Act::Pick(i));
            }
        }
        for (key, act) in [
            (Letter::ArrowUp, Act::NudgeMany(true)),
            (Letter::ArrowDown, Act::NudgeMany(false)),
            (Letter::ArrowRight, Act::NudgeChip(true)),
            (Letter::ArrowLeft, Act::NudgeChip(false)),
            (Letter::T, Act::Line),
            (Letter::A, Act::Auto),
        ] {
            if typed(ui, key) {
                acts.push(act);
            }
        }
    }

    fn obey(&mut self, desk: &mut Desk, act: Act, off: [bool; 5]) {
        let save = desk.igloo.get();
        let (chip, many) = (usize::from(save.plinko.chip).min(4), many_of(save));
        let floor = self.floor(desk);
        match act {
            Act::Down => self.act(desk, |t| t.press()),
            Act::Up => self.run.release(),
            Act::Line => self.act(desk, |t| t.line_up(many)),
            Act::Auto => self.act(desk, |t| t.auto_key()),
            Act::Pick(i) if i < 5 && !off[i] => desk.igloo.update(|s| s.plinko.chip = i as u8),
            Act::Pick(_) => {}
            Act::NudgeChip(up) => {
                let next = if up { chip + 1 } else { chip.wrapping_sub(1) };
                if next < 5 && !off[next] {
                    desk.igloo.update(|s| s.plinko.chip = next as u8);
                }
            }
            Act::Many(n) => desk.igloo.update(|s| s.plinko.many = n.max(1)),
            Act::NudgeMany(up) => desk.igloo.update(|s| s.plinko.many = logic::many_step(many, up)),
            Act::Floor(n) => self.set_floor(desk, n),
            Act::NudgeFloor(up) => self.set_floor(desk, logic::floor_step(floor, up)),
            Act::Ceiling(n) => desk.igloo.update(|s| s.plinko.ceiling = logic::ceiling_at(n, floor)),
            Act::NudgeCeiling(up) => {
                let purse = logic::shown(desk.igloo.get(), self.board.held());
                desk.igloo.update(|s| s.plinko.ceiling = logic::ceiling_step(s.plinko.ceiling, floor, purse, up));
            }
        }
    }

    fn set_floor(&mut self, desk: &mut Desk, floor: Shells) {
        desk.igloo.update(|s| {
            s.plinko.floor = Some(floor);
            s.plinko.ceiling = s.plinko.ceiling.map(|at| at.max(floor));
        });
        self.run.resting = false;
    }

    fn page(&mut self, ui: &mut egui::Ui, area: Rect, desk: &mut Desk) -> Option<Nav> {
        let lay = Layout::new(area);
        if let Some(old) = self.lay.replace(lay) {
            if old != lay {
                self.board.moved(&old, &lay);
                self.lights.look_away();
                self.rack.arcs.clear();
            }
        }
        let now = ui.input(|i| i.time);
        if !self.open {
            self.sit_down(desk, now);
        }
        let real = ((now - self.seen_at) as f32).clamp(0.0, 0.05);
        self.seen_at = now;
        let moves = desk.moves && lively(ui);

        // What is pressed by key, before anything can take it.
        if self.rules && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Letter::Escape)) {
            self.rules = false;
        }
        keys_off(ui.ctx(), self.rules);
        let mut acts = Vec::new();
        self.keys(ui, &mut acts);
        let escaped = !self.rules && desk.igloo.get().plinko.line > 0 && typed(ui, Letter::Escape);
        if escaped {
            self.act(desk, |t| t.halt());
        }

        let mut events = Vec::new();
        self.board.advance(&lay, real, moves, &mut events);
        self.hear(&lay, &events);
        if logic::Table::due(desk.igloo.get(), &self.run) {
            self.act(desk, |t| t.tick(real));
        }
        self.arch(desk, real);
        sounds::drawn(self.board.balls.len(), real);

        let save = desk.igloo.get();
        let held = self.board.held();
        let shown = logic::shown(save, held);
        let picked = usize::from(save.plinko.chip).min(4);
        let amounts: [Shells; 5] = std::array::from_fn(|i| rules::chip(save, i, held));
        let off: [bool; 5] = std::array::from_fn(|i| i != picked && shown < amounts[i]);
        let set = save.chip_set;

        let hot: f32 = self.board.keys.iter().map(|k| k.heat).sum();
        let room = Room { pouring: self.board.raining(), banner: self.board.banner.is_some(), full: (self.level / rules::BLOCKS as f32).min(1.0), hot, teasing: self.board.teasing().is_some() };
        if let Some(k) = self.board.teasing() {
            self.lights.wait_at(lay.slot_x(k), lay.slots, self.board.time);
        }
        self.lights.step(&lay, room, self.board.time, real, moves);
        let wild = self.lights.wild;
        let roll = (self.board.rand.roll(), self.board.rand.roll());
        if moves {
            self.crew.wild(wild, self.board.time, roll);
        }
        self.rack.wake(&mut self.board, &lay, picked, off, if moves { wild } else { 0.0 }, real);

        let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        let brush = Brush { painter: &painter, lay };
        let dark = self.lights.dark();
        let time = self.board.time;
        self.back.paint(&painter, &lay, dark);
        if moves && fire::wanted() && burner::works() {
            self.fire(ui, &brush);
        }
        draw::arch(&brush, self.level, !self.board.waiting.is_empty(), time);
        self.crew.paint(&brush, wild, time, moves);
        self.lights.beams(&brush, time, moves);
        self.lights.lamps(&brush, time, moves);
        draw::arcs(&brush, &self.rack.arcs, time);
        draw::blocks(&brush, &self.board, &self.lights);
        draw::slots(&brush, &self.board, moves);
        // Tests have no screen to see them on, and no time to draw them.
        let pictures = (!cfg!(test)).then(|| self.atlas.texture(ui.ctx(), set, lay.len(56.0) * ui.ctx().pixels_per_point())).flatten();
        draw::balls(&brush, &self.board, pictures);
        draw::pops(&brush, &self.board);
        draw::bits(&brush, &self.board, pictures);
        draw::banner(&brush, &self.board, moves);

        // Over the board, and shaken by a 100x.
        let shaken = self.shake.filter(|_| moves).map_or(0.0, |at| shake((self.board.time - at) as f32));
        let over = Layout { origin: lay.origin + vec2(0.0, lay.len(shaken)), ..lay };
        let brush = Brush { painter: &painter, lay: over };
        self.rack.arch_tip(ui, &brush);
        self.rack.chips(ui, &brush, set, amounts, picked, off, &mut acts);
        let d = f32::from(dark) / 50.0;
        let plinko = &desk.igloo.get().plinko;
        self.rack.stats(ui, &brush, plinko.dropped, self.board.best, self.board.won, self.board.lost, 1.0 - 0.4 * d);

        let (line, many, floor) = (plinko.line, many_of(desk.igloo.get()), self.floor(desk));
        let many_words = logic::field_words(Shells::from(many));
        let wide = painter.layout_no_wrap(many_words, brush::mono(brush.font(18.0)), egui::Color32::WHITE).size().x / lay.u + 14.0;
        let keys = over.keys(wide.clamp(58.0, 124.0));
        let line_words = if line > 0 { format!("{} left", logic::brief(line)) } else { format!("Drop {}", logic::brief(many)) };
        let auto_words = auto_words(line > 0, self.run.auto, self.run.resting);
        self.rack.keys(ui, &brush, &keys, &line_words, auto_words, self.run.auto, line > 0, self.spaced, &mut acts);
        let ceiling = desk.igloo.get().plinko.ceiling;
        let can = [many > 10, many < 1000, !floor.is_zero(), true, ceiling.is_some(), true];
        self.rack.steps(ui, &brush, &keys, [Shells::from(many), floor, ceiling.unwrap_or(Shells::ZERO)], can, &mut acts);
        if let Some((words, until)) = self.says {
            let left = until - self.board.time;
            if left < -0.25 {
                self.says = None;
            } else {
                let alpha = ((2.6 - left) / 0.25).min(1.0).min((left + 0.25) / 0.25).clamp(0.0, 1.0);
                self.rack.says(ui, &brush, words, alpha as f32);
            }
        }

        let nav = self.top(ui, area, desk, over, 1.0 - 0.5 * d);
        if self.rules && rack::rules(ui, &lay) {
            self.rules = false;
            ui.ctx().request_repaint();
        }

        // A number typed and let go by the very click on a key is in before
        // the key acts.
        acts.sort_by_key(|act| !matches!(act, Act::Many(_) | Act::Floor(_) | Act::Ceiling(_)));
        for act in acts {
            let wheel = matches!(act, Act::NudgeChip(_) | Act::NudgeMany(_) | Act::NudgeFloor(_) | Act::NudgeCeiling(_));
            let turning = wheel && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::MouseWheel { .. })));
            if !turning || !self.rules && self.rack.counts(now) {
                self.obey(desk, act, off);
            }
            ui.ctx().request_repaint();
        }
        self.wake(ui, desk, moves);
        nav
    }

    /// The top row, as at the card tables, with what is still falling held back
    /// from the purse.
    fn top(&mut self, ui: &mut egui::Ui, area: Rect, desk: &mut Desk, lay: Layout, alpha: f32) -> Option<Nav> {
        let mut seen = desk.igloo.get().clone();
        seen.shells = logic::shown(&seen, self.board.held());
        let stage = Stage::new(ui.ctx(), area);
        let row = TopRow {
            title: "Plinko",
            modes: &[],
            chosen: 0,
            right: Some("Rules"),
            also: tabletop::SOUND,
            save: &seen,
            note: None,
            short: false,
            book: None,
            extra: None,
        };
        let shaken = Rect::from_min_size(pos2(area.left(), lay.origin.y), area.size());
        let mut over = ui.new_child(egui::UiBuilder::new().id_salt("plinko-top").max_rect(shaken));
        over.set_clip_rect(area);
        over.multiply_opacity(alpha);
        // The arch, as wide as it is where the keys end.
        let arch = lay.rect(lay.arch());
        let (round, up) = (arch.width() / 2.0, arch.bottom() - tabletop::row_foot(&stage, shaken.top()));
        let half = if up < round { (round * round - up.max(0.0).powi(2)).sqrt() + 5.0 } else { f32::NEG_INFINITY };
        let door = [arch.center().x - half, arch.center().x + half];
        match tabletop::top_row_beside(&mut over, &stage, &row, desk.moves, door) {
            Some(Top::AllGames) => return Some(Nav::Go(Page::GameNight)),
            Some(Top::Right) => self.rules = !self.rules,
            Some(Top::Also(_)) => crate::shell::sound_panel::pressed(ui.ctx()),
            _ => return None,
        }
        ui.ctx().request_repaint();
        None
    }

    /// Ask for the next frame only while something moves.
    fn wake(&self, ui: &egui::Ui, desk: &Desk, moves: bool) {
        let ctx = ui.ctx();
        if !kit::smooth::watched(ctx) && self.board.air() == 0 {
            return;
        }
        let due = logic::Table::due(desk.igloo.get(), &self.run) && !(self.run.auto && self.run.resting);
        if self.board.busy() || due || self.lights.changing() || self.rack.heat.iter().any(|h| *h > 0.02) || (self.level - self.board.fill / FULL as f32 * rules::BLOCKS as f32).abs() > 0.05 {
            ctx.request_repaint();
        } else if moves {
            // The buddies breathe and the lamps drift.
            kit::smooth::next(ctx);
        }
        if self.run.auto && self.run.resting {
            ctx.request_repaint_after(Duration::from_millis(160));
        }
        // The arch waits, then sinks.
        if self.board.fill > 0.0 && self.board.air() == 0 {
            let wait = (RESTS - (self.board.time - self.board.last_drop)).max(0.15);
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
        if let Some((_, until)) = self.says {
            ctx.request_repaint_after(Duration::from_secs_f64((until - self.board.time).clamp(0.0, 3.0)));
        }
    }
}

/// The A key: what pressing it does now, or what Auto waits for.
fn auto_words(line: bool, auto: bool, resting: bool) -> &'static str {
    match (line, auto, resting) {
        (false, _, true) => "Waiting",
        (true, ..) | (_, true, _) => "Stop",
        _ => "Auto",
    }
}

fn many_of(save: &IglooSave) -> u64 {
    if save.plinko.many == 0 { 10 } else { save.plinko.many }
}

fn lively(ui: &egui::Ui) -> bool {
    kit::smooth::lively() && ui.style().animation_time > 0.0
}

/// The page's shake, `t` seconds in: how far down (units).
fn shake(t: f32) -> f32 {
    const AT: [(f32, f32); 6] = [(0.0, 0.0), (0.2, 7.0), (0.4, -5.0), (0.6, 4.0), (0.8, -2.0), (1.0, 0.0)];
    let p = (t / 0.45).clamp(0.0, 1.0);
    AT.windows(2).find(|w| p <= w[1].0).map_or(0.0, |w| w[0].1 + (w[1].1 - w[0].1) * (p - w[0].0) / (w[1].0 - w[0].0))
}
