//! Hunter on his half-built wall, watching the work: beside the ice where the
//! page has room for it, else in the ice's front left corner. He is calm: he
//! sits, and now and then blinks, slowly.

use banada_ui::{accent, igloo_art, smooth};
use eframe::egui::{self, vec2, Painter, Rect, Sense};
use rapier3d::prelude::{ColliderBuilder, ColliderHandle, Rotation, Vector};

use super::{
    backdrop,
    boxes::{self, Block},
    camera::{Camera, PITCH},
    ink, Ice, Over,
};

/// What a brick that flew into him says it hit. No buddy has this number.
pub(super) const ID: u64 = 0;
/// A whole brick of the wall, and how high he sits, in the wall's own units.
const BRICK: Vector = Vector::new(0.82, 0.42, 0.56);
const HIGH: f32 = 1.72;
/// Points of the model from his feet to his ears.
const MODEL: f32 = 22.0;
/// The slow blink, in seconds, and how often he does it by himself.
const BLINK: f64 = 2.5;
const EVERY: f64 = 26.0;

/// Where the wall stands and how it is built.
#[derive(Clone, Copy, PartialEq)]
struct Site {
    at: Vector,
    yaw: f32,
    /// The size of all of it.
    size: f32,
    /// Bricks along the ground.
    long: usize,
}

#[derive(Default)]
pub(super) struct Hunter {
    /// His place beside the ice, in points. `None`: he sits on the ice.
    beside: Option<Rect>,
    posts: Vec<ColliderHandle>,
    on: Option<Site>,
    blinked: Option<f64>,
}

impl Site {
    fn turn(&self) -> Rotation {
        Rotation::from_rotation_y(self.yaw)
    }

    fn at(&self, x: f32, y: f32, z: f32) -> Vector {
        self.at + self.turn() * Vector::new(x, y, z) * self.size
    }

    fn wide(&self) -> f32 {
        self.long as f32 * BRICK.x
    }

    /// Where he sits: left of the middle, the wall goes up at the right.
    fn seat(&self) -> Vector {
        self.at(-0.2, 2.0 * BRICK.y, 0.06)
    }

    /// Each brick's middle and size, the lowest first and the nearest last.
    fn bricks(&self) -> Vec<(Vector, Vector)> {
        let left = -self.wide() / 2.0;
        let half = Vector::new(BRICK.x / 2.0, BRICK.y, BRICK.z);
        let mut out = Vec::new();
        let mut row = |level: usize, from: f32, bricks: &[Vector]| {
            let mut x = from;
            for &b in bricks {
                out.push((level, self.at(x + b.x / 2.0, (level as f32 + 0.5) * BRICK.y, 0.0), b * self.size));
                x += b.x;
            }
        };
        row(0, left, &vec![BRICK; self.long]);
        let mut second = vec![BRICK; self.long];
        second[0] = half;
        second.push(half);
        row(1, left, &second);
        row(2, -left - half.x, &[half]);
        let eye = Camera::eye();
        out.sort_by(|a, b| a.0.cmp(&b.0).then((eye - b.1).length().total_cmp(&(eye - a.1).length())));
        out.into_iter().map(|(_, at, size)| (at, size)).collect()
    }
}

impl Ice {
    /// Where he is this frame; the bricks on the ice bump into his wall.
    pub(super) fn set_hunter(&mut self, beside: Option<Rect>) {
        self.hunter.beside = beside;
        let size = 0.84;
        let on = beside.is_none().then(|| Site { at: Vector::new(1.3 - self.cam.hw, 0.0, self.cam.d1 - 0.62), yaw: 0.16, size, long: 3 });
        if on == self.hunter.on && self.hunter.posts.is_empty() == on.is_none() {
            return;
        }
        for post in self.hunter.posts.drain(..) {
            self.world.remove_post(post);
        }
        self.hunter.on = on;
        if let Some(site) = on {
            let wall = Vector::new(site.wide() / 2.0, BRICK.y, BRICK.z / 2.0) * size;
            // Round, so that no brick comes to rest on his head.
            let (round, high) = (0.38 * size, HIGH * size);
            let him = site.seat() + Vector::new(0.0, high / 2.0, 0.0);
            let shapes = [(ColliderBuilder::cuboid(wall.x, wall.y, wall.z), site.at(0.0, BRICK.y, 0.0)), (ColliderBuilder::capsule_y(high / 2.0 - round, round), him)];
            self.hunter.posts = shapes.map(|(shape, middle)| self.world.still(ID, shape, middle, site.yaw)).into();
            // What lay there makes room.
            for i in 0..self.toys.len() {
                let p = self.body(&self.toys[i]).translation();
                let x = self.past_hunter(p.x, p.z);
                if let Some(b) = self.world.phys.bodies.get_mut(self.toys[i].body).filter(|_| x != p.x) {
                    b.set_translation(Vector::new(x, p.y, p.z), true);
                }
            }
        }
        self.place();
    }

    /// `x`, or the nearest beside his wall if a brick at (x, z) would be in it.
    pub(super) fn past_hunter(&self, x: f32, z: f32) -> f32 {
        match self.hunter.on {
            Some(s) if z > s.at.z - 0.8 => x.max(s.at.x + s.wide() * s.size / 2.0 + 0.6),
            _ => x,
        }
    }

    /// Whether (x, z) on the ice is too near his wall for a pile.
    pub(super) fn by_hunter(&self, x: f32, z: f32) -> bool {
        self.hunter.on.is_some_and(|s| (s.at.x - x).abs() < s.wide() * s.size / 2.0 + 0.55 && (s.at.z - z).abs() < 0.95)
    }

    pub(super) fn hunter_on_ice(&self) -> Option<Vector> {
        self.hunter.on.map(|s| s.at + Vector::new(0.0, 0.6, 0.0))
    }

    /// The slow blink: that's a yes.
    pub(super) fn hunter_blinks(&mut self) {
        if self.moves && self.hunter.blinked.is_none_or(|at| self.clock - at > BLINK) {
            self.hunter.blinked = Some(self.clock);
        }
    }

    /// The wall, the eye it is seen with and how it stands.
    fn hunter_site(&self) -> (Camera, Site) {
        match (self.hunter.on, self.hunter.beside) {
            (Some(site), _) => (self.cam, site),
            (None, beside) => {
                let room = beside.unwrap_or(self.cam.area);
                let site = Site { at: Vector::ZERO, yaw: 0.12, size: 1.0, long: 4 };
                // From the lowest corner of the wall to his ears.
                let u = (room.height() / 2.94).min(room.width() / 3.9);
                let foot = egui::pos2(room.center().x, room.bottom() - 0.42 * u);
                (Camera::on(foot, u, self.cam.k, room), site)
            }
        }
    }

    /// The box he takes on screen, for the pointer.
    pub(super) fn hunter_rect(&self) -> Rect {
        let (cam, site) = self.hunter_site();
        let seen = cam.at(site.seat());
        let high = HIGH * site.size * seen.q;
        Rect::from_min_max(seen.at - vec2(high * 0.42, high), seen.at + vec2(high * 0.42, high * 0.06))
    }

    /// Him and his wall, beside the ice. Nothing if he is on it.
    pub(super) fn show_hunter(&mut self, ui: &mut egui::Ui) {
        if self.hunter.on.is_some() {
            return;
        }
        let response = ui.interact(self.hunter_rect(), ui.scope_id().with("hunter"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Hunter"));
        if response.hovered() {
            self.over = Some(Over::Hunter);
        }
        if response.clicked() {
            self.hunter_blinks();
        }
        let cam = self.hunter_site().0;
        // Light on the ground, so that it stands on something.
        let foot = cam.see(0.0, 0.0, 0.0);
        let light = ink::oval(foot.at, vec2(2.5, 2.5 * PITCH.sin()) * foot.q);
        ui.painter().add(backdrop::fan(&light, |p| ink::faded(accent(), if p.distance(foot.at) < 1.0 { 0.3 } else { 0.0 })));
        let painter = ui.painter().clone();
        self.paint_hunter(ui, &painter, &cam);
    }

    pub(super) fn paint_hunter(&self, ui: &egui::Ui, painter: &Painter, cam: &Camera) {
        let site = self.hunter_site().1;
        let u = cam.u * site.size / 62.0;
        for (at, size) in site.bricks() {
            boxes::paint(painter, cam, &Block { turn: site.turn(), at, size, color: accent(), flash: 0.0, cell: None }, u);
        }
        let seen = cam.at(site.seat());
        let scale = HIGH * site.size * seen.q / MODEL;
        ink::spot(painter, seen.at, vec2(7.5, 2.6) * scale, ink::faded(ink::rgb(0x0003_0614), 0.5));
        let moves = self.moves && smooth::watched(ui.ctx());
        if moves {
            smooth::next(ui.ctx());
        }
        let time = ui.input(|i| i.time);
        let asked = self.hunter.blinked.map(|at| self.clock - at).filter(|t| *t < BLINK);
        let own = Some(time % EVERY).filter(|t| *t < BLINK);
        let (clip, t) = asked.or(own).filter(|_| moves).map_or(("sit", if moves { time } else { 0.0 }), |t| ("blink", t));
        igloo_art::paint_foreman(painter, clip, t, moves, seen.at, scale);
    }
}
