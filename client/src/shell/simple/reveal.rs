//! The lights coming on: a square of light grows from the buddy until it holds
//! the whole window, the village (Home's own) comes out of the dark inside it,
//! and the signs on the signpost light one after another.
//! About three seconds; a click or a key finishes it, and with Windows'
//! animations off it is lit at once. It stays until "Come in".

use crate::services::voices::{self, Line};
use std::time::{Duration, Instant};

use banada_ui::{self as kit, buddy as art, mono_bold, scene, sprite::Pose};
use eframe::egui::{
    self, epaint::Mesh, pos2, text::LayoutJob, vec2, Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};

use super::{
    home::{self, BG, CYAN, INK, LINE, MINT, WARM},
    layout::{self, Stage},
    vox::{self, Camera, Fit, Pen, Rng},
    words,
};
use crate::{
    features::SignState,
    shell::{buddy, signpost, App, Page},
};

/// How long the whole of it takes, and the light's part of it.
const LENGTH: Duration = Duration::from_secs(3);
const LIGHT: f32 = 0.86;
/// Half the slab's width.
const SLAB: f32 = 230.0;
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
        let line: &'static [&'static str] = if settings.wants_buddy { &["14"] } else { &["15"] };
        voices::tag(voices::TOUR, &format!("{line:?}"), Line::Said(line), ctx.input(|i| i.time));
        let measure = |job: LayoutJob| painter.layout_job(job).size();
        let page = layout::reveal(rect, signpost::width(ctx.content_rect().size()), &name, &said, &measure);
        let s = page.stage;
        let (cx, foot) = (page.cx, page.foot);

        painter.rect_filled(rect, 0, BG);
        // The page beside the signpost, the whole of it lit; the dark goes over.
        let beside = Rect::from_min_max(pos2(page.panel.right(), rect.top()), rect.max);
        let behind = page.who.rect.union(page.said.rect).expand2(vec2(18.0, 13.0) * s.k);
        let clear = [page.buddy, page.name, page.card, page.walrus.rect, behind, page.come_in.rect];
        self.village(ui, beside, &clear);
        let t = self.simple.reveal.progress(moves, skip, self.buddy.village.ready());
        let ease = 1.0 - (1.0 - (t / LIGHT).min(1.0)).powi(3);
        // Dimmer where the buddy stands, so it is what one looks at.
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0, BG.gamma_multiply(0.42));
        let heart = s.at(cx, foot - 230.0);
        home::pool(&painter, heart, vec2(1150.0, 1000.0) * s.k, BG.gamma_multiply(0.8), 0.35);
        let light = lit(rect, heart, ease);
        if ease < 1.0 {
            night(&painter, rect, light, heart, 30.0 * s.k);
            front(&painter, light, &s);
        }

        // The slab it stands on, the buddy, and its name over it.
        // Short of his words.
        let small = if behind.top() < s.at(cx, foot + 70.0).y { ((behind.left() - s.at(cx + 16.0, 0.0).x) / s.k / SLAB).min(1.0) } else { 1.0 };
        slab(&painter, s.at(cx, foot - 58.0), s.k * small, ui.ctx().pixels_per_point());
        if t < 1.0 {
            cubes(&painter, &s, cx, foot, t * LENGTH.as_secs_f32());
        }
        let dressed = buddy::of(self.settings.get());
        art::paint_buddy(&painter, &dressed, s.at(cx, foot), page.buddy.width(), Pose::default());
        painter.text(page.name_at, Align2::CENTER_CENTER, &name, kit::script(page.name_size), WARM);

        home::walrus(&painter, page.walrus, moves);
        painter.rect(behind, 15.0 * s.k, BG.gamma_multiply(0.93), Stroke::new(1.0, LINE), StrokeKind::Inside);
        home::draw(&painter, &page.who);
        home::draw(&painter, &page.said);

        let play = self.sign_card(ui, &painter, &s, page.card_x);
        self.signs_lighting(&painter, page.panel, ctx.content_rect().size(), t);

        // "Come in": the only way on.
        let come_in = home::key(ui, &painter, &s, &page.come_in, CYAN, "Come in");
        if was_done && come_in {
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
    /// "Come in" lands in the one just seen.
    fn village(&mut self, ui: &mut egui::Ui, beside: Rect, clear: &[Rect]) {
        let plots = buddy::village::plots(&mut self.settings, &self.friends);
        let layout = scene::Layout::at_comfort(beside, plots.count, kit::fit::comfort(ui.ctx())).going_on(beside.left() - ui.max_rect().left());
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
        over.set_clip_rect(layout.ground().union(beside).intersect(over.clip_rect()));
        buddy::village::show(&mut over, &mut self.buddy, &mut self.settings, &seen, &plots, &layout, Some(clear));
        // Under a very tall window's village, where Home goes on: still empty.
        let under = Rect::from_min_max(pos2(beside.left(), layout.scene.bottom()), beside.max);
        if under.is_positive() {
            let ground = kit::look().ground;
            over.painter().rect_filled(under, 0, ground);
            // Its last stretch fades into that, behind the signpost too.
            let mut fade = Mesh::default();
            for (y, color) in [(under.top() - layout.scene.height() * 0.3, Color32::TRANSPARENT), (under.top(), ground)] {
                fade.colored_vertex(pos2(ui.max_rect().left(), y), color);
                fade.colored_vertex(pos2(beside.right(), y), color);
            }
            fade.add_triangle(0, 1, 2);
            fade.add_triangle(1, 2, 3);
            ui.painter().add(Shape::mesh(fade));
        }
    }

    /// What the player came for, small and never gone out; no card where there
    /// is nothing to play. True: its button was pressed.
    fn sign_card(&mut self, ui: &egui::Ui, painter: &Painter, s: &Stage, x: f32) -> bool {
        let Some((_, sign)) = self.sign() else { return false };
        painter.rect(s.area(x, 70.0, 360.0, 220.0), 18.0 * s.k, BG.gamma_multiply(0.93), Stroke::new(1.0, LINE), StrokeKind::Inside);
        painter.text(s.at(x + 178.0, 137.0), Align2::CENTER_CENTER, "Minecraft", kit::script(82.0 * s.k), WARM);
        let line = |words: &str, at: Pos2, color| {
            let measure = |job: LayoutJob| painter.layout_job(job).size();
            layout::fitted(&measure, words, mono_bold, s.size(24.0), 0.0, color, 300.0 * s.k, at)
        };
        // Nothing to press yet: say why rather than leave the card empty.
        let say = |words: &str| {
            home::draw(painter, &line(words, s.at(x + 180.0, 233.0), WARM));
            false
        };
        let label = match &sign.state {
            SignState::Ready => "Play",
            SignState::Update => "Update and play",
            SignState::Install => "Install and play",
            SignState::Failed(_) => "Try again",
            SignState::Loading => return say("Getting the list\u{2026}"),
            SignState::Working { left: Some(left), .. } => return say(&format!("About {} min left", words::minutes(*left))),
            SignState::Working { left: None, .. } => return say("Downloading"),
            SignState::Asks => return say("One question first"),
        };
        let area = s.area(x + 28.0, 194.0, 304.0, 68.0);
        let rect = Rect::from_center_size(area.center(), vec2(area.width(), area.height().max(layout::LEAST_PRESS)));
        let label = line(&label.to_uppercase(), rect.center(), INK);
        home::go(ui, painter, s, &layout::Button { rect, label }, true)
    }

    /// The signpost as it will be, its signs lit one after another.
    fn signs_lighting(&self, painter: &Painter, panel: Rect, window: Vec2, t: f32) {
        let signs = self.signs();
        let struck = if t >= 1.0 { signs.len() as f32 } else { t / 0.8 * signs.len() as f32 };
        signpost::paint_still(painter, panel, window, &signs, struck, &buddy::of(self.settings.get()));
    }
}

/// The square of light, `grown` of its way from `heart` to past the window.
fn lit(page: Rect, heart: Pos2, grown: f32) -> Rect {
    let to = page.expand(page.width() * 0.03);
    Rect::from_min_max(heart.lerp(to.min, grown), heart.lerp(to.max, grown))
}

/// The dark over everything outside it: the village is a shape in it.
fn night(painter: &Painter, page: Rect, light: Rect, heart: Pos2, round: f32) {
    const CORNER: usize = 8;
    let round = round.min(light.width() / 2.0).min(light.height() / 2.0);
    let inner = light.shrink(round);
    let far = page.width() + page.height();
    let dark = BG.gamma_multiply(0.86);
    let mut mesh = Mesh::default();
    for (i, corner) in [inner.right_bottom(), inner.left_bottom(), inner.left_top(), inner.right_top()].into_iter().enumerate() {
        for step in 0..=CORNER {
            let (sin, cos) = ((i as f32 + step as f32 / CORNER as f32) * std::f32::consts::FRAC_PI_2).sin_cos();
            let edge = corner + vec2(cos, sin) * round;
            let mut out = (edge - heart).normalized();
            if out == Vec2::ZERO {
                out = vec2(cos, sin);
            }
            mesh.colored_vertex(edge, dark);
            mesh.colored_vertex(edge + out * far * 1.5, dark);
        }
    }
    let n = mesh.vertices.len() as u32;
    for a in (0..n).step_by(2) {
        mesh.add_triangle(a, a + 1, (a + 3) % n);
        mesh.add_triangle(a, (a + 3) % n, (a + 2) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// The front of the light: a neon line.
fn front(painter: &Painter, light: Rect, s: &Stage) {
    let round = 30.0 * s.k;
    for (wide, strength) in [(34.0, 0.05), (20.0, 0.1), (10.0, 0.22)] {
        painter.rect_stroke(light, round, Stroke::new(wide * s.k, CYAN.gamma_multiply(strength)), StrokeKind::Middle);
    }
    painter.rect_stroke(light, round, Stroke::new((3.0 * s.k).max(1.5), Color32::from_rgb(0xc4, 0xf8, 0xff)), StrokeKind::Middle);
}

/// The buddy's own small slab, as the world on the first screen has one.
fn slab(painter: &Painter, middle: Pos2, k: f32, pixels: f32) {
    let camera = Camera::new([0.0, 7.0, 14.0], [0.0; 3], 1150.0, Pos2::ZERO);
    let at = |y: f32| -> Vec<Pos2> {
        let corners = [(2.1, 1.0), (-2.1, 1.0), (-2.1, -1.0), (2.1, -1.0)];
        let round = |(i, (x, z)): (usize, (f32, f32))| {
            (0..=8).map(move |step| {
                let (sin, cos) = ((i as f32 + step as f32 / 8.0) * std::f32::consts::FRAC_PI_2).sin_cos();
                [x + cos * 0.8, y, z + sin * 0.8]
            })
        };
        corners.into_iter().enumerate().flat_map(round).map(|p| camera.at(p)).collect()
    };
    let (top, under) = (at(0.0), at(-0.42));
    let mut pen = Pen::new(Fit { origin: middle, scale: k }, pixels);
    pen.blob(Pos2::ZERO, vec2(420.0, 210.0), CYAN.gamma_multiply(0.13), 0.4);
    let side = Color32::from_rgb(0x10, 0x1b, 0x48);
    pen.shape(&under, side);
    for i in 0..top.len() {
        let j = (i + 1) % top.len();
        pen.shape(&[top[i], top[j], under[j], under[i]], side);
    }
    let line = 2.2f32.max(1.35 / k);
    pen.outline(&under, line, LINE);
    pen.shape(&top, Color32::from_rgb(0x12, 0x25, 0x60));
    pen.outline(&top, line, MINT);
    painter.add(Shape::mesh(pen.mesh));
}

/// What the ice was: little cubes flying off the slab, `t` seconds on.
fn cubes(painter: &Painter, s: &Stage, cx: f32, foot: f32, t: f32) {
    let mut dice = Rng(8);
    let origin = s.at(cx, foot - 155.0);
    for i in 0..34 {
        let (sin, cos) = (-std::f32::consts::PI * dice.next()).sin_cos();
        let speed = vec2(cos * (200.0 + 620.0 * dice.next()), sin * (300.0 + 560.0 * dice.next()));
        let turn = dice.next() * 7.0 + (dice.next() - 0.5) * 7.0 * t;
        let half = (8.0 + 17.0 * dice.next()) * s.k;
        let middle = origin + (speed * t + vec2(0.0, 450.0 * t * t)) * s.k;
        let color = [CYAN, CYAN, vox::BLUE, MINT][i % 4];
        let (sin, cos) = turn.sin_cos();
        let at = |x: f32, y: f32| middle + vec2(x * cos - y * sin, x * sin + y * cos) * half;
        let line = Stroke::new((2.2 * s.k).max(1.2), color);
        // Its front, then the edges of its top and side behind it.
        painter.add(Shape::convex_polygon(vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], Color32::from_rgb(0x0b, 0x21, 0x40).gamma_multiply(0.8), line));
        painter.add(Shape::line(vec![at(-1.0, -1.0), at(-0.36, -1.64), at(1.64, -1.64), at(1.64, 0.36), at(1.0, 1.0)], line));
        painter.line_segment([at(1.0, -1.0), at(1.64, -1.64)], line);
    }
}
