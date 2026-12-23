//! The lights coming on: a ring of light grows from the buddy, the village
//! inside it lit in colour, and the sidebar's lines light one after another.
//! About three seconds; a click or a key finishes it, and with Windows'
//! animations off it is lit at once. It stays until "Come in".

use std::time::{Duration, Instant};

use banada_ui::{
    self as kit, buddy as art, mono, mono_bold,
    sprite::Pose,
    sticker,
    text_strong,
};
use eframe::egui::{
    self, epaint::Mesh, pos2, text::LayoutJob, vec2, Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};

use super::{
    home::{self, BG, CORAL, CYAN, INK, MINT, WHITE},
    layout::{self, Stage},
    words,
};
use crate::{
    features::SignState,
    shell::{buddy, nav_rows, App, Page, Row},
};

/// How long the whole of it takes, and the ring's part of it.
const LENGTH: Duration = Duration::from_secs(3);
const RING: f32 = 0.66;
/// The ring at its largest.
const RADIUS: f32 = 690.0;

#[derive(Default)]
pub struct Reveal {
    began: Option<Instant>,
    done: bool,
}

impl Reveal {
    /// How far along, 0 to 1. `skip`: something was pressed.
    fn progress(&mut self, moves: bool, skip: bool) -> f32 {
        let began = *self.began.get_or_insert_with(Instant::now);
        self.done |= !moves || skip || began.elapsed() >= LENGTH;
        if self.done {
            1.0
        } else {
            began.elapsed().as_secs_f32() / LENGTH.as_secs_f32()
        }
    }
}

/// A northern light: its path, its width, its colour.
type Light = ([(f32, f32); 7], f32, Color32);

/// What the scene is made of.
struct Scene {
    s: Stage,
    /// Where the buddy stands, and how far the village moved with it.
    cx: f32,
    /// The buddy's foot, in units.
    foot: f32,
    center: Pos2,
    radius: f32,
}

impl Scene {
    fn lit(&self, p: Pos2) -> bool {
        p.distance(self.center) <= self.radius
    }
}

impl App {
    pub(crate) fn reveal_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let rect = ui.available_rect_before_wrap();
        let moves = self.buddy.moves();
        let was_done = self.simple.reveal.done;
        let skip = ctx.input(|i| {
            i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, repeat: false, .. } | egui::Event::PointerButton { pressed: true, .. }))
        });
        let t = self.simple.reveal.progress(moves, skip);
        let painter = ui.painter_at(rect);
        let settings = self.settings.get();
        let name = settings.buddy.name.clone();
        // He kept a place for one put away; a new one brought the power back.
        let said = if settings.wants_buddy { words::reveal(&name) } else { words::welcome_back(&name) };
        let friend = self.friends.others().first().map(buddy::lineup::owner).map(str::to_owned);
        let measure = |job: LayoutJob| painter.layout_job(job).size();
        let page = layout::reveal(rect, &name, &said, friend.as_deref(), &measure);
        let s = page.stage;
        let (cx, foot, drop) = (page.cx, page.foot, page.drop);
        let ease = 1.0 - (1.0 - (t / RING).min(1.0)).powi(3);
        let scene = Scene { s, cx, foot, center: s.at(cx, foot - 335.0), radius: RADIUS * ease * s.k };
        let dx = cx - 1040.0;

        painter.rect_filled(rect, 0, BG);
        home::dark_world(&painter, &s, 0.0, 210.0 + dx, drop);
        labels(&painter, &scene, &page, false);
        lit_world(&painter, &scene, dx, drop);
        labels(&painter, &scene, &page, true);
        burst(&painter, &scene);

        // The ring it stands on, the buddy, and its name over it.
        // Short of his words.
        let rx = ((page.who.rect.left() - rect.left()) / s.k - cx - 14.0).clamp(230.0, 310.0);
        let rx = if s.width < 1574.0 { 250.0 } else { rx };
        let ring = scene.s.at(cx, foot - 35.0);
        ellipse(&painter, ring, vec2(rx, 62.0) * s.k, Color32::from_rgb(0x07, 0x1a, 0x2c), Stroke::new(5.0 * s.k, MINT));
        ellipse(&painter, ring, vec2(rx * 0.79, 42.0) * s.k, Color32::TRANSPARENT, Stroke::new(2.5 * s.k, MINT.gamma_multiply(0.5)));
        let dressed = buddy::of(self.settings.get());
        art::paint_buddy(&painter, &dressed, scene.s.at(cx, foot), page.buddy.width(), Pose::default());
        home::neon_script(&painter, page.name_at, &name, page.name_size, None);

        home::walrus(&painter, page.walrus, moves);
        // The wave front can pass behind his words: something dark under them.
        let behind = page.who.rect.union(page.said.rect).expand(10.0 * s.k);
        painter.rect_filled(behind, (14.0 * s.k) as u8, BG.gamma_multiply(0.85));
        home::draw(&painter, &page.who);
        home::draw(&painter, &page.said);

        let play = self.sign_card(ui, &painter, &s, page.card_x);
        self.sidebar(&painter, &s, t);

        // "Come in": the only way on.
        let label = "Come in";
        let area = page.come_in.rect;
        let response = home::press(ui, area, label);
        let fill = if response.hovered() { Color32::from_rgb(0x10, 0x1c, 0x3c) } else { BG };
        home::halo(&painter, &s, area, 14.0, CYAN, 20.0, 0.3);
        painter.rect(area, (14.0 * s.k) as u8, fill, Stroke::new((2.0 * s.k).max(1.0), CYAN), StrokeKind::Inside);
        home::draw(&painter, &page.come_in.label);
        if was_done && response.clicked() {
            self.settings.update(|s| (s.reveal_due, s.wants_buddy) = (false, true));
            self.go(Page::Home);
        }
        if let (true, Some(i)) = (play && was_done, self.sign().map(|(i, _)| i)) {
            self.press_sign(i, true, &ctx);
        }
        if t < 1.0 {
            ctx.request_repaint();
        }
        kit::window::resize_edges(ui);
    }

    /// The sign the player came for, small and never gone out. True: Play.
    fn sign_card(&mut self, ui: &egui::Ui, painter: &Painter, s: &Stage, x: f32) -> bool {
        home::cable(painter, s, x + 80.0, 36.0, 72.0);
        home::cable(painter, s, x + 280.0, 36.0, 72.0);
        let board = s.area(x, 70.0, 360.0, 220.0);
        home::sign_box(painter, s, board, 28.0, true);
        home::neon_script(painter, s.at(x + 178.0, 141.0), "Minecraft", 82.0 * s.k, None);
        let Some((_, sign)) = self.sign() else { return false };
        if let SignState::Working { left, .. } = &sign.state {
            // Still coming: say so rather than leave the card empty.
            let words = left.map_or_else(|| "Downloading".to_owned(), |left| format!("About {} min left", words::minutes(left)));
            home::write(painter, s.at(x + 180.0, 233.0), Align2::CENTER_CENTER, &words, text_strong(s.size(30.0)), WHITE);
        }
        let label = match sign.state {
            SignState::Ready => "Play",
            SignState::Update => "Update and play",
            SignState::Install => "Install and play",
            _ => return false,
        };
        let area = s.area(x + 28.0, 198.0, 304.0, 70.0);
        let area = Rect::from_center_size(area.center(), vec2(area.width(), area.height().max(layout::LEAST_PRESS)));
        let response = home::press(ui, area, label);
        let fill = if response.hovered() { CORAL.lerp_to_gamma(Color32::WHITE, 0.12) } else { CORAL };
        home::halo(painter, s, area, 16.0, CORAL, 24.0, 0.35);
        painter.rect_filled(area, (16.0 * s.k) as u8, fill);
        home::write(painter, area.center(), Align2::CENTER_CENTER, label, text_strong(s.size(30.0)), INK);
        response.clicked()
    }

    /// The sidebar as it will be, its lines striking one after another.
    fn sidebar(&mut self, painter: &Painter, s: &Stage, t: f32) {
        let entries = self.nav_entries();
        let names: Vec<String> = nav_rows(&entries, |_| false, Page::Home)
            .into_iter()
            .map(|row| match row {
                Row::Head { group, .. } => group.label().to_owned(),
                Row::Entry(i) => entries[i].label.clone(),
            })
            .collect();
        let drop = s.drop();
        let panel = s.area(0.0, 36.0, 262.0, 1044.0 + drop);
        painter.rect_filled(panel, 0, BG);
        painter.rect_filled(s.area(259.0, 36.0, 3.0, 1044.0 + drop), 0, Color32::from_rgb(0x2b, 0x34, 0x64));
        let each = 0.8 / names.len().max(1) as f32;
        let struck = (t / each).floor() as usize;
        painter.rect_filled(s.area(259.0, 36.0, 3.0, 66.0 * struck.min(names.len()) as f32 + 80.0), 0, CYAN);
        home::neon_script(painter, s.at(120.0, 88.0), "Banada", 60.0 * s.k, None);
        for (n, name) in names.iter().enumerate() {
            let y = 164.0 + 66.0 * n as f32;
            let (color, line) = if n < struck || t >= 1.0 {
                if n == 1 {
                    (CYAN, CYAN)
                } else {
                    (Color32::from_rgb(0xe4, 0xe9, 0xff), CYAN.gamma_multiply(0.45))
                }
            } else if n == struck {
                (WHITE, CYAN.gamma_multiply(0.9))
            } else {
                (Color32::from_rgb(0x3d, 0x46, 0x7c), Color32::from_rgb(0x23, 0x2b, 0x55))
            };
            let font = (if n == 1 { mono_bold } else { mono })(s.size(19.0));
            let painter = painter.with_clip_rect(s.area(30.0, y, 204.0, 60.0));
            home::write(&painter, s.at(30.0, y + 25.0), Align2::LEFT_CENTER, name, font, color);
            painter.rect_filled(s.area(30.0, y + 50.0, 204.0, 2.0), 0, line);
        }
        let help = s.area(30.0, 996.0 + drop, 204.0, 52.0);
        let help = Rect::from_center_size(help.center(), vec2(help.width(), help.height().max(layout::LEAST_PRESS)));
        painter.rect(help, (14.0 * s.k) as u8, BG, Stroke::new(2.0 * s.k, CYAN), StrokeKind::Inside);
        home::spaced(painter, help.center(), Align2::CENTER_CENTER, "REQUEST HELP", mono(s.size(16.0)), CYAN, 0.12);
    }
}

/// The places' names: dim outside the light, in their colours inside.
fn labels(painter: &Painter, scene: &Scene, page: &layout::Reveal, lit: bool) {
    let s = &scene.s;
    for (name, x, y, color, _) in &page.labels {
        let at = s.at(*x, *y);
        if lit != scene.lit(at) {
            continue;
        }
        let color = if lit { *color } else { Color32::from_rgb(0x3d, 0x46, 0x7c) };
        home::write(painter, at, Align2::CENTER_CENTER, name, text_strong(s.size(22.0)), color);
    }
}

/// The sky, the village and the snow inside the ring.
fn lit_world(painter: &Painter, scene: &Scene, dx: f32, drop: f32) {
    let s = &scene.s;
    let (center, radius) = (scene.center, scene.radius);
    if radius <= 0.0 {
        return;
    }
    // The sky: a disc, lighter in the middle.
    const AROUND: u32 = 96;
    let rings = [(0.0, Color32::from_rgb(0x1c, 0x2f, 0x6b)), (0.42, Color32::from_rgb(0x10, 0x1b, 0x47)), (1.0, Color32::from_rgb(0x0a, 0x12, 0x33))];
    let mut mesh = Mesh::default();
    for (part, color) in rings {
        for i in 0..AROUND {
            let (sin, cos) = (i as f32 / AROUND as f32 * std::f32::consts::TAU).sin_cos();
            mesh.colored_vertex(center + vec2(cos, sin) * radius * part, color);
        }
    }
    for ring in 0..2 {
        for i in 0..AROUND {
            let (a, b) = (ring * AROUND + i, ring * AROUND + (i + 1) % AROUND);
            mesh.add_triangle(a, a + AROUND, b + AROUND);
            mesh.add_triangle(a, b + AROUND, b);
        }
    }
    painter.add(Shape::mesh(mesh));
    // The northern lights, soft.
    let paths: [Light; 3] = [
        ([(250.0, 380.0), (520.0, 180.0), (720.0, 470.0), (1000.0, 290.0), (1280.0, 110.0), (1500.0, 190.0), (1850.0, 330.0)], 70.0, MINT),
        ([(250.0, 470.0), (560.0, 300.0), (760.0, 520.0), (1060.0, 400.0), (1360.0, 280.0), (1500.0, 300.0), (1850.0, 450.0)], 54.0, home::VIOLET),
        ([(300.0, 270.0), (600.0, 120.0), (800.0, 330.0), (1100.0, 190.0), (1400.0, 50.0), (1600.0, 130.0), (1800.0, 220.0)], 34.0, CYAN),
    ];
    for (path, width, color) in paths {
        let points: Vec<Pos2> = [&path[0..4], &path[3..7]]
            .iter()
            .flat_map(|p| {
                (0..=30).map(move |i| {
                    let t = i as f32 / 30.0;
                    let u = 1.0 - t;
                    let mix = |f: fn((f32, f32)) -> f32| u * u * u * f(p[0]) + 3.0 * u * u * t * f(p[1]) + 3.0 * u * t * t * f(p[2]) + t * t * t * f(p[3]);
                    s.at(mix(|p| p.0) + dx, mix(|p| p.1))
                })
            })
            .filter(|p| p.distance(center) < radius - width * s.k / 2.0)
            .collect();
        soft_line(painter, &points, width * 0.8 * s.k, color.gamma_multiply(0.22));
    }
    // Stars, houses and snow, only where the light is.
    for i in 0..90 {
        let at = s.at(((i * 211 + 37) % 1920) as f32 + dx, 50.0 + ((i * 97) % 560) as f32);
        if scene.lit(at) {
            painter.circle_filled(at, (1.2 + (i % 3) as f32 * 0.6) * s.k, Color32::from_rgb(0xcf, 0xe6, 0xff).gamma_multiply(0.7));
        }
    }
    for (what, x, width) in home::VILLAGE {
        let place: Rect = home::standing(s, what, x + 210.0 + dx, 800.0 + drop, width);
        sticker::paint_in_circle(painter, place, what, center, radius);
    }
    let line = home::ridge_points(s, 788.0 + drop, 0.0);
    let inside: Vec<Pos2> = line.into_iter().filter(|p| scene.lit(*p)).collect();
    if inside.len() > 1 {
        let ground = Color32::from_rgb(0x08, 0x12, 0x30);
        let mut mesh = Mesh::default();
        for p in &inside {
            let below = center.y + (radius * radius - (p.x - center.x).powi(2)).max(0.0).sqrt();
            mesh.colored_vertex(*p, ground);
            mesh.colored_vertex(pos2(p.x, below.min(s.rect.bottom()).max(p.y)), ground);
        }
        for i in 0..inside.len() as u32 - 1 {
            let a = 2 * i;
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 2, a + 1, a + 3);
        }
        painter.add(Shape::mesh(mesh));
        painter.add(Shape::line(inside.clone(), Stroke::new(10.0 * s.k, CYAN.gamma_multiply(0.18))));
        painter.add(Shape::line(inside, Stroke::new(3.0 * s.k, CYAN.gamma_multiply(0.9))));
    }
    // The wave front.
    let round: Vec<Pos2> = (0..=AROUND)
        .map(|i| {
            let (sin, cos) = (i as f32 / AROUND as f32 * std::f32::consts::TAU).sin_cos();
            center + vec2(cos, sin) * radius
        })
        .collect();
    soft_line(painter, &round, 44.0 * s.k, CYAN.gamma_multiply(0.55));
    painter.circle_stroke(center, radius, Stroke::new(6.0 * s.k, Color32::from_rgb(0xea, 0xff, 0xff)));
}

/// A line that fades out to both sides, as a blurred one does.
fn soft_line(painter: &Painter, points: &[Pos2], half: f32, color: Color32) {
    const ACROSS: [(f32, f32); 7] = [(-1.0, 0.0), (-0.66, 0.11), (-0.33, 0.45), (0.0, 1.0), (0.33, 0.45), (0.66, 0.11), (1.0, 0.0)];
    let n = ACROSS.len() as u32;
    let mut mesh = Mesh::default();
    // Closed: the last point is the first again.
    let last = points.len().saturating_sub(1);
    let closed = last > 1 && points[0].distance(points[last]) < 1.0;
    for (i, p) in points.iter().enumerate() {
        let before = if closed && i == 0 { last - 1 } else { i.saturating_sub(1) };
        let after = if closed && i == last { 1 } else { (i + 1).min(last) };
        let side = (points[after] - points[before]).normalized().rot90();
        // An open line fades out at its ends too.
        let ends = if closed { 1.0 } else { (i.min(last - i) as f32 / 10.0).min(1.0) };
        for (part, strength) in ACROSS {
            mesh.colored_vertex(*p + side * half * part, color.gamma_multiply(strength * ends));
        }
    }
    for i in 1..points.len() as u32 {
        for j in 0..n - 1 {
            let (a, b) = ((i - 1) * n + j, i * n + j);
            mesh.add_triangle(a, a + 1, b + 1);
            mesh.add_triangle(a, b + 1, b);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Rays and bits of ice flying off over the buddy.
fn burst(painter: &Painter, scene: &Scene) {
    let s = &scene.s;
    let grown = (scene.radius / (RADIUS * s.k)).clamp(0.0, 1.0);
    if grown <= 0.0 {
        return;
    }
    let roll = |i: u32| ((i * 61 + 17) % 101) as f32 / 101.0;
    let drop = scene.foot - 975.0;
    let white = Color32::from_rgb(0xea, 0xff, 0xff);
    for i in 0..30 {
        let a = std::f32::consts::PI * (1.13 + 0.74 * i as f32 / 29.0);
        let inner = (300.0 + roll(i + 20) * 70.0) * grown;
        let outer = inner + 50.0 + roll(i + 40) * 120.0;
        let at = |r: f32| s.at(scene.cx + a.cos() * r, 740.0 + drop + a.sin() * r * 0.95);
        painter.line_segment([at(inner), at(outer)], Stroke::new(3.5 * s.k, white.gamma_multiply(0.25 + roll(i) * 0.4)));
    }
    for i in 0..15 {
        let a = std::f32::consts::PI * (1.19 + 0.62 * i as f32 / 16.0) + roll(i) * 0.1;
        let far = (330.0 + roll(i + 60) * 190.0) * grown;
        let size = 20.0 + roll(i + 80) * 30.0;
        let middle = s.at(scene.cx + a.cos() * far * 1.12, 770.0 + drop + a.sin() * far * 0.7);
        let (sin, cos) = (roll(i + 3) * std::f32::consts::TAU).sin_cos();
        let shard: Vec<Pos2> = [(-1.0, 0.5), (-0.3, -1.0), (0.9, -0.4), (0.5, 0.8)]
            .into_iter()
            .map(|(x, y): (f32, f32)| middle + vec2(x * cos - y * sin, x * sin + y * cos) * size * s.k)
            .collect();
        painter.add(Shape::closed_line(shard.clone(), Stroke::new(9.0 * s.k, CYAN)));
        painter.add(Shape::convex_polygon(shard, Color32::from_rgb(0xd9, 0xf4, 0xff), Stroke::new(3.0 * s.k, Color32::from_rgb(0x1f, 0x2c, 0x6b))));
    }
}

fn ellipse(painter: &Painter, center: Pos2, radius: Vec2, fill: Color32, stroke: Stroke) {
    let points: Vec<Pos2> = (0..96)
        .map(|i| {
            let (sin, cos) = (i as f32 / 96.0 * std::f32::consts::TAU).sin_cos();
            center + vec2(cos * radius.x, sin * radius.y)
        })
        .collect();
    painter.add(Shape::closed_line(points.clone(), Stroke::new(stroke.width * 3.0, stroke.color.gamma_multiply(0.15))));
    painter.add(Shape::convex_polygon(points, fill, stroke));
}
