//! The ice of Brick by Brick: the pink cube of 27 bricks, the igloo arch round
//! it, the buddies, and the loose bricks to play with. It draws, hears presses
//! and keeps its own weight and movement; it knows no save, no price and no
//! rule. Loose bricks never earn anything.

use banada_ui::{self as kit, buddy::Dressed};
use eframe::egui::{self, Color32, Event, PointerButton, Pos2, Rect, Sense, Shape};
use rapier3d::prelude::Vector;

use crate::games::bricks::Landmark;

mod arch;
mod backdrop;
mod boxes;
mod buds;
mod camera;
mod cube;
mod fx;
mod hands;
mod hunter;
mod ink;
mod paint;
mod sim;
#[cfg(test)]
mod tests;
mod tidy;
mod melt;
mod toys;
mod world;

use camera::Camera;

/// A block of the arch.
#[derive(Clone, PartialEq)]
pub(super) struct Block {
    pub landmark: Landmark,
    pub built: bool,
    /// The one that is built next.
    pub next: bool,
}

/// Who stands on the ice: the player's own buddy first, then friends.
#[derive(Clone)]
pub(super) struct Bud {
    /// Which one, for as long as they stay.
    pub key: String,
    pub dressed: Dressed,
    pub friend: bool,
}

/// What the player did on the ice this frame.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Did {
    /// The cube was hit here. The page counts it and answers with `hit`.
    Tapped(Pos2),
    /// A buddy was clicked (its key).
    Bud(String),
    /// A brick flew into a buddy.
    Bumped(String),
    /// A block of the arch was clicked.
    Block(usize),
}

/// What the pointer rests on that has something to say.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Over {
    Block(usize),
    Bud(String),
    Hunter,
}

/// What the page tells the ice each frame.
pub(super) struct Now<'a> {
    pub blocks: &'a [Block],
    pub buds: &'a [Bud],
    /// Bricks out of the cube, 0 to 20.
    pub meter: u32,
    /// How much of a flurry is left, 0 to 1. `None`: none is on.
    pub flurry: Option<f32>,
    /// Points a drawing unit.
    pub unit: f32,
    /// Room kept free at the top for the income, in points.
    pub head: f32,
    /// Hunter's place beside the ice, in points. `None`: on the ice.
    pub hunter: Option<Rect>,
    pub moves: bool,
    /// The Winter, for the lanterns' colour.
    pub night: u32,
}

#[derive(Default)]
pub(super) struct Ice {
    cam: Camera,
    world: world::World,
    toys: Vec<toys::Toy>,
    cube: cube::Cube,
    /// The cube as last painted, and as it was at each click of this frame.
    shown: cube::Shown,
    clicked: Vec<cube::Shown>,
    buds: Vec<buds::Friend>,
    hunter: hunter::Hunter,
    blocks: Vec<Block>,
    lit: Vec<arch::Lit>,
    fx: fx::Fx,
    dice: fx::Dice,
    backdrop: Vec<Shape>,
    ctx: Option<egui::Context>,
    /// The ice's own time, which stands still while nothing is drawn.
    clock: f64,
    seen_at: Option<f64>,
    owed: f64,
    started: bool,
    moves: bool,
    night: u32,
    flurry: Option<f32>,
    /// The breath held before the cube bursts.
    freeze: f32,
    /// Spring, as told this frame, and as drawn.
    thaw: Option<f32>,
    thawed: Option<f32>,
    /// A block whose picture is on its way down, and when it gets there.
    landing: Option<(usize, f64)>,
    /// Bricks still to fall from the sky, and when.
    rain: Vec<f64>,
    next_id: u64,
    last_color: Option<Color32>,
    /// Where on the cube it was last hit.
    aim: Vector,
    last_tap: f64,
    tap_at: Pos2,
    mouse: Option<Pos2>,
    over: Option<Over>,
    over_brick: Option<u64>,
    press: Option<hands::Press>,
    held: Option<u64>,
    /// Where the held brick is aimed, and where it has just been.
    hand: Vector,
    trail: Vec<(Vector, f64)>,
    combo_brick: Option<u64>,
    combo_at: f64,
    /// How much the room's outline shows, and until when it is wanted.
    show_box: f32,
    box_for: f64,
    did: Vec<Did>,
}

impl Ice {
    /// Draws the ice in `area` and says what was done on it.
    pub fn show(&mut self, ui: &mut egui::Ui, area: Rect, now: &Now) -> Vec<Did> {
        self.ctx = Some(ui.ctx().clone());
        self.begin(area, now);
        let response = ui.interact(area, ui.scope_id().with("ice"), Sense::click_and_drag());
        let cube = self.cube_button(ui);
        let time = ui.input(|i| i.time);
        let passed = self.seen_at.map_or(0.0, |before| (time - before).clamp(0.0, 0.05));
        self.seen_at = Some(time);
        self.pointer(ui, &response, &cube);
        self.pass(passed);
        self.paint(ui);
        self.show_hunter(ui);
        if kit::smooth::watched(ui.ctx()) && self.moving() {
            kit::smooth::next(ui.ctx());
        }
        self.thaw = None;
        std::mem::take(&mut self.did)
    }

    /// What the page says this frame.
    fn begin(&mut self, area: Rect, now: &Now) {
        (self.moves, self.night) = (now.moves, now.night);
        self.clicked.clear();
        let cam = &self.cam;
        if !self.started || cam.area != area || cam.k != now.unit || cam.head != now.head {
            self.resize(area, now.unit, now.head);
        }
        self.set_hunter(now.hunter);
        self.set_blocks(now.blocks);
        self.set_buds(now.buds);
        if self.thaw != self.thawed {
            self.thawed = self.thaw;
            self.melted(self.thaw);
        }
        self.follow(now.meter, now.flurry);
        self.started = true;
    }

    fn resize(&mut self, area: Rect, unit: f32, head: f32) {
        self.cam = Camera::fit(area, unit, head);
        self.backdrop.clear();
        let (hw, d0, d1) = (self.cam.hw, self.cam.d0, self.cam.d1);
        self.world.fit(hw, d0, d1, self.cam.roof);
        for i in 0..self.toys.len() {
            let body = self.toys[i].body;
            if let Some(b) = self.world.phys.bodies.get_mut(body) {
                let p = b.translation();
                let x = p.x.clamp(0.6 - hw, hw - 0.6);
                b.set_translation(Vector::new(x, p.y, p.z.clamp(d0 + 0.6, d1 - 0.6)), true);
            }
        }
        self.place();
    }

    /// The button over the cube, for screen readers, tests and the tour. The
    /// press itself is heard with the rest of the ice.
    fn cube_button(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let rect = self.cube_rect(&self.cam);
        let block = ui.interact(rect, ui.scope_id().with("cube"), Sense::click());
        kit::guide::arrow(ui, crate::shell::tour::CUBE, rect, kit::guide::Side::Above);
        block.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Cut a brick"));
        // A click that no pointer made.
        if block.clicked() && !block.clicked_by(PointerButton::Primary) {
            self.clicked.push(self.shown);
            self.did.push(Did::Tapped(rect.center()));
        }
        block
    }

    /// Presses act as they happen, and every one of them.
    fn pointer(&mut self, ui: &egui::Ui, response: &egui::Response, cube: &egui::Response) {
        let (events, latest, down) = ui.input(|i| (i.events.clone(), i.pointer.latest_pos(), i.pointer.primary_down()));
        let area = self.cam.area.intersect(ui.clip_rect());
        // Something over the ice, a card or a button, keeps its presses.
        let layer = ui.layer_id();
        let free = response.contains_pointer() || cube.contains_pointer() || response.is_pointer_button_down_on() || cube.is_pointer_button_down_on();
        let ours = |at: Pos2| free && area.contains(at) && ui.ctx().layer_id_at(at).is_none_or(|l| l == layer);
        for event in events {
            match event {
                Event::PointerMoved(at) if self.press.is_some() || self.held.is_some() => self.moved(at),
                Event::PointerButton { pos, button: PointerButton::Primary, pressed, .. } => {
                    if !pressed {
                        self.up();
                    } else if ours(pos) {
                        self.down(pos);
                    }
                }
                _ => {}
            }
        }
        // Let go somewhere nobody heard it.
        if !down {
            self.up();
        }
        let icon = self.hover(latest.filter(|&at| ours(at)));
        if self.held.is_some() || latest.is_some_and(ours) {
            ui.ctx().set_cursor_icon(icon);
        }
    }

    /// The page changed something: draw it.
    fn wake(&self) {
        if let Some(ctx) = self.ctx.as_ref().filter(|ctx| kit::smooth::watched(ctx)) {
            kit::smooth::next(ctx);
        }
    }

    fn spray(&mut self, at: Pos2, color: Color32, n: usize) {
        if self.moves {
            self.fx.spray(&mut self.dice, at, color, n, self.cam.k);
        }
    }

    /// The cube was hit at `at` (`None`: with a key, somewhere on it) and gave
    /// `paid` ("+12"). `burst`: that was the twentieth brick.
    pub fn hit(&mut self, at: Option<Pos2>, paid: Option<String>, burst: bool) {
        self.struck(at, paid, burst);
        self.wake();
    }

    /// While the cube bursts or falls, taps pay but don't count.
    pub fn busy(&self) -> bool {
        self.cube.fall > 0.0 || self.freeze > 0.0
    }

    /// Block `i` of the arch has just been built.
    pub fn build(&mut self, i: usize) {
        self.light_block(i);
        self.hunter_blinks();
        self.wake();
    }

    /// The crew slides `n` bricks on to the ice (`None`: mixed colours).
    pub fn deliver(&mut self, color: Option<Color32>, n: u32) {
        for _ in 0..n.min(28) {
            self.slide(color);
        }
        self.wake();
    }

    /// Bricks rain down: a haul, a page.
    pub fn pour(&mut self, n: u32) {
        for i in 0..n.min(28) {
            if self.moves {
                self.rain.push(self.clock + f64::from(i) * 0.055);
            } else {
                self.rain();
            }
        }
        self.rain.sort_by(f64::total_cmp);
        self.wake();
    }

    /// Something heavy happened: everybody hops, everything jumps a little.
    pub fn shock(&mut self) {
        if self.moves {
            self.fx.shake = self.fx.shake.max(0.6);
        }
        self.jolt(5.0);
        self.cheer_all();
        self.wake();
    }

    fn bud_of(&self, key: &str) -> Option<usize> {
        self.buds.iter().position(|u| u.key == key)
    }

    pub fn cheer(&mut self, bud: &str) {
        if let Some(i) = self.bud_of(bud) {
            self.cheer_one(i, 5.0);
            self.wake();
        }
    }

    /// Words that float up from a buddy, e.g. "+120".
    pub fn pop(&mut self, bud: &str, words: String) {
        if let Some(at) = self.over(bud) {
            self.fx.pop(&mut self.dice, words, at, kit::pal::mint(), 1.3, 1.1);
            self.wake();
        }
    }

    /// Every loose brick goes back into tidy piles. False: there was none.
    pub fn restack(&mut self) -> bool {
        let any = self.tidy();
        self.wake();
        any
    }

    /// Spring, 0 to 1: the cube melts from the top and the blocks go dark.
    /// Said every frame while it lasts.
    pub fn thaw(&mut self, share: f32) {
        self.thaw = Some(share.clamp(0.0, 1.0));
        self.wake();
    }

    /// Nothing loose lies about.
    pub fn clear(&mut self) {
        while !self.toys.is_empty() {
            self.drop_toy(0);
        }
        self.rain.clear();
        self.fx = fx::Fx::default();
        self.wake();
    }

    /// The point over a buddy's head, for their words.
    pub fn over(&self, bud: &str) -> Option<Pos2> {
        match self.bud_of(bud) {
            Some(i) => Some(self.cam.see(self.buds[i].x, 1.75, self.buds[i].z).at),
            None => self.started.then(|| self.cam.area.center()),
        }
    }

    /// The block or buddy under the pointer, for its tip.
    pub fn hovered(&self) -> Option<Over> {
        self.over.clone()
    }

    /// Where that is on screen.
    pub fn spot(&self, over: &Over) -> Rect {
        match over {
            Over::Block(i) if *i < self.blocks.len() => self.block_rect(*i),
            Over::Bud(key) => self.bud_of(key).map_or(self.cam.area, |i| self.bud_rect(i)),
            Over::Hunter => self.hunter_rect(),
            Over::Block(_) => self.cam.area,
        }
    }
}
