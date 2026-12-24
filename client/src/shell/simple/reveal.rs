//! The lights coming on: a ring of light grows from the buddy, the village
//! (Home's own) out of the dark inside it, and the sidebar's lines light one
//! after another.
//! About three seconds; a click or a key finishes it, and with Windows'
//! animations off it is lit at once. It stays until "Come in".

use std::time::{Duration, Instant};

use banada_ui::{self as kit, buddy as art, mono, mono_bold, scene, sprite::Pose, sticker, text_strong};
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
/// The longest the lights wait for the village's ground to be made.
const PATIENCE: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub struct Reveal {
    /// Since it was first shown, and since the lights started.
    shown: Option<Instant>,
    began: Option<Instant>,
    done: bool,
}

impl Reveal {
    /// How far along, 0 to 1. `skip`: something was pressed. `ready`: the
    /// village can be seen, so the lights may start.
    fn progress(&mut self, moves: bool, skip: bool, ready: bool) -> f32 {
        let shown = *self.shown.get_or_insert_with(Instant::now);
        if self.began.is_none() && (ready || shown.elapsed() >= PATIENCE) {
            self.began = Some(Instant::now());
        }
        let spent = self.began.map_or(Duration::ZERO, |began| began.elapsed());
        self.done |= !moves || skip || spent >= LENGTH;
        if self.done {
            1.0
        } else {
            spent.as_secs_f32() / LENGTH.as_secs_f32()
        }
    }
}

/// The ring of light: where the units are, and how far it has grown.
struct Ring {
    s: Stage,
    /// Where the buddy stands, and its foot, in units.
    cx: f32,
    foot: f32,
    center: Pos2,
    radius: f32,
    /// How far of its way, 0 to 1.
    grown: f32,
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
        let painter = ui.painter_at(rect);
        let settings = self.settings.get();
        let name = settings.buddy.name.clone();
        // He kept a place for one put away; a new one brought the power back.
        let said = if settings.wants_buddy { words::reveal(&name) } else { words::welcome_back(&name) };
        let measure = |job: LayoutJob| painter.layout_job(job).size();
        let page = layout::reveal(rect, &name, &said, &measure);
        let s = page.stage;
        let (cx, foot) = (page.cx, page.foot);

        painter.rect_filled(rect, 0, BG);
        // The page beside the sidebar, the whole of it lit; the dark goes over.
        let beside = Rect::from_min_max(pos2(page.panel.right(), rect.top()), rect.max);
        let behind = page.who.rect.union(page.said.rect).expand(10.0 * s.k);
        let mut clear = vec![page.buddy, page.name, page.card, page.walrus.rect, behind, page.come_in.rect];
        // No village name where a bit of ice comes to rest.
        clear.extend(shards(&s, cx, foot, 1.0).map(|shard| Rect::from_points(&shard)));
        let home = self.village(ui, beside, &clear);
        let t = self.simple.reveal.progress(moves, skip, self.buddy.village.ready());
        let ease = 1.0 - (1.0 - (t / RING).min(1.0)).powi(3);
        // Wide enough to light the player's own igloo, wherever Home has it.
        let center = s.at(cx, foot - 335.0);
        let full = (home.left_top().distance(center) + 20.0 * s.k).max(RADIUS * s.k);
        let ring = Ring { s, cx, foot, center, radius: full * ease, grown: ease };
        let painter = ui.painter_at(rect);
        night(&ui.painter_at(beside), beside, &ring);
        wave(&ui.painter_at(beside), &ring);
        burst(&painter, &ring);

        // The ring it stands on, the buddy, and its name over it.
        // Short of his words.
        let rx = ((page.who.rect.left() - rect.left()) / s.k - cx - 14.0).clamp(230.0, 310.0);
        let rx = if s.width < 1574.0 { 250.0 } else { rx };
        let ground = s.at(cx, foot - 35.0);
        ellipse(&painter, ground, vec2(rx, 62.0) * s.k, Color32::from_rgb(0x07, 0x1a, 0x2c), Stroke::new(5.0 * s.k, MINT));
        ellipse(&painter, ground, vec2(rx * 0.79, 42.0) * s.k, Color32::TRANSPARENT, Stroke::new(2.5 * s.k, MINT.gamma_multiply(0.5)));
        let dressed = buddy::of(self.settings.get());
        art::paint_buddy(&painter, &dressed, s.at(cx, foot), page.buddy.width(), Pose::default());
        home::neon_script(&painter, page.name_at, &name, page.name_size, None);

        home::walrus(&painter, page.walrus, moves);
        // The wave front can pass behind his words: something dark under them.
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

    /// Home's village in `beside`, as a picture: laid out as Home lays it, so
    /// "Come in" lands in the one just seen. Returns where the player's igloo
    /// is.
    fn village(&mut self, ui: &mut egui::Ui, beside: Rect, clear: &[Rect]) -> Rect {
        let plots = buddy::village::plots(&mut self.settings, &self.friends);
        let layout = scene::Layout::at_comfort(beside, plots.count, kit::fit::comfort(ui.ctx()));
        let shelf = self.games.stall.shelf();
        let seen = buddy::village::Seen {
            igloo: self.games.igloo.get(),
            owner: self.content.owner().unwrap_or("the owner"),
            friends: &self.friends,
            stall: &shelf,
            song: self.media.song(),
            playing: buddy::village_row::anybody_playing(&self.media, self.friends.others()),
            burst: None,
        };
        let mut over = ui.new_child(egui::UiBuilder::new().id_salt("reveal-village").max_rect(beside));
        over.set_clip_rect(beside.intersect(over.clip_rect()));
        buddy::village::show(&mut over, &mut self.buddy, &mut self.settings, &seen, &plots, &layout, Some(clear));
        // Where Home has its tiles: their band, still empty.
        if layout.strip.height > 0.0 {
            let band = Rect::from_min_max(pos2(beside.left(), layout.scene.bottom()), beside.max);
            over.painter().rect_filled(band, 0, kit::look().ground);
            over.painter().hline(band.x_range(), band.top(), Stroke::new(2.0, kit::accent().gamma_multiply(0.5)));
        }
        layout.rect(scene::HOME, sticker::Sticker::IglooAwake.size())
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

/// The points of a circle, `AROUND` of them and the first again.
fn circle(center: Pos2, radius: f32) -> impl Iterator<Item = Pos2> {
    (0..=AROUND).map(move |i| {
        let (sin, cos) = (i as f32 / AROUND as f32 * std::f32::consts::TAU).sin_cos();
        center + vec2(cos, sin) * radius
    })
}

const AROUND: u32 = 96;

/// The dark over everything outside the ring: the village is a shape in it.
fn night(painter: &Painter, page: Rect, ring: &Ring) {
    let far = [page.left_top(), page.right_top(), page.left_bottom(), page.right_bottom()]
        .map(|corner| corner.distance(ring.center))
        .into_iter()
        .fold(ring.radius, f32::max)
        * 1.01;
    let dark = BG.gamma_multiply(0.85);
    let mut mesh = Mesh::default();
    for (inner, outer) in circle(ring.center, ring.radius).zip(circle(ring.center, far)) {
        mesh.colored_vertex(inner, dark);
        mesh.colored_vertex(outer, dark);
    }
    for i in 0..AROUND {
        let a = 2 * i;
        mesh.add_triangle(a, a + 1, a + 3);
        mesh.add_triangle(a, a + 3, a + 2);
    }
    painter.add(Shape::mesh(mesh));
}

/// The front of the light.
fn wave(painter: &Painter, ring: &Ring) {
    if ring.radius <= 0.0 {
        return;
    }
    let round: Vec<Pos2> = circle(ring.center, ring.radius).collect();
    soft_line(painter, &round, 44.0 * ring.s.k, CYAN.gamma_multiply(0.55));
    painter.circle_stroke(ring.center, ring.radius, Stroke::new(6.0 * ring.s.k, Color32::from_rgb(0xea, 0xff, 0xff)));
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

/// A number from 0 to 1 that is always the same for `i`.
fn roll(i: u32) -> f32 {
    ((i * 61 + 17) % 101) as f32 / 101.0
}

/// The bits of ice, `grown` of their way out, around a buddy at `cx` standing
/// at `foot`.
fn shards(s: &Stage, cx: f32, foot: f32, grown: f32) -> impl Iterator<Item = [Pos2; 4]> + '_ {
    let drop = foot - 975.0;
    (0..15).map(move |i| {
        let a = std::f32::consts::PI * (1.19 + 0.62 * i as f32 / 16.0) + roll(i) * 0.1;
        let far = (330.0 + roll(i + 60) * 190.0) * grown;
        let size = 20.0 + roll(i + 80) * 30.0;
        let middle = s.at(cx + a.cos() * far * 1.12, 770.0 + drop + a.sin() * far * 0.7);
        let (sin, cos) = (roll(i + 3) * std::f32::consts::TAU).sin_cos();
        [(-1.0, 0.5), (-0.3, -1.0), (0.9, -0.4), (0.5, 0.8)].map(|(x, y): (f32, f32)| middle + vec2(x * cos - y * sin, x * sin + y * cos) * size * s.k)
    })
}

/// Rays and bits of ice flying off over the buddy.
fn burst(painter: &Painter, ring: &Ring) {
    let s = &ring.s;
    let grown = ring.grown;
    if grown <= 0.0 {
        return;
    }
    let drop = ring.foot - 975.0;
    let white = Color32::from_rgb(0xea, 0xff, 0xff);
    for i in 0..30 {
        let a = std::f32::consts::PI * (1.13 + 0.74 * i as f32 / 29.0);
        let inner = (300.0 + roll(i + 20) * 70.0) * grown;
        let outer = inner + 50.0 + roll(i + 40) * 120.0;
        let at = |r: f32| s.at(ring.cx + a.cos() * r, 740.0 + drop + a.sin() * r * 0.95);
        painter.line_segment([at(inner), at(outer)], Stroke::new(3.5 * s.k, white.gamma_multiply(0.25 + roll(i) * 0.4)));
    }
    for shard in shards(s, ring.cx, ring.foot, grown) {
        painter.add(Shape::closed_line(shard.to_vec(), Stroke::new(9.0 * s.k, CYAN)));
        painter.add(Shape::convex_polygon(shard.to_vec(), Color32::from_rgb(0xd9, 0xf4, 0xff), Stroke::new(3.0 * s.k, Color32::from_rgb(0x1f, 0x2c, 0x6b))));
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
