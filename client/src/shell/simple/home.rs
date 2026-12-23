//! The simple Banada's one screen, drawn as the approved drawings have it: in
//! their own units (a 1920 x 1080 window, title bar and all), scaled to the
//! window there is. Wider windows spread the village out, narrower ones move
//! the two sides together.

use banada_core::buddy::{Buddy, Species};
use banada_ui::{
    self as kit,
    buddy::Dressed,
    mono,
    sticker::{self, Sticker},
    text, text_medium, text_strong,
};
use eframe::egui::{
    self, epaint::{Mesh, TextShape}, pos2, text::LayoutJob, vec2, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};

use super::{words, Gate};
use crate::features::SignState;

pub const BG: Color32 = Color32::from_rgb(0x06, 0x0a, 0x1d);
pub const CYAN: Color32 = Color32::from_rgb(0x7f, 0xf0, 0xff);
pub const PINK: Color32 = Color32::from_rgb(0xff, 0x7f, 0xc4);
pub const CORAL: Color32 = Color32::from_rgb(0xff, 0x8a, 0x73);
pub const MINT: Color32 = Color32::from_rgb(0x5e, 0xf2, 0xb8);
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xb4, 0x68);
pub const VIOLET: Color32 = Color32::from_rgb(0xb9, 0xa0, 0xff);
pub const WHITE: Color32 = Color32::from_rgb(0xf3, 0xf5, 0xff);
pub const SOFT: Color32 = Color32::from_rgb(0xc3, 0xcb, 0xee);
pub const MUTED: Color32 = Color32::from_rgb(0xa3, 0xac, 0xd6);
pub const INK: Color32 = Color32::from_rgb(0x0a, 0x0d, 0x22);
const LINE: Color32 = Color32::from_rgb(0x4b, 0x54, 0x86);
const CABLE: Color32 = Color32::from_rgb(0x56, 0x60, 0x9a);
const PANEL: Color32 = Color32::from_rgb(0x08, 0x0c, 0x22);
const DARK_TUBE: Color32 = Color32::from_rgb(0x4a, 0x3a, 0x68);

/// The drawings' own window, and the narrowest one there is a drawing of.
const WIDE: f32 = 1920.0;
const NARROW: f32 = 1574.0;
const TALL: f32 = 1080.0;
/// What the title bar takes of it.
const TITLE: f32 = 36.0;

/// The drawings' units on the screen.
#[derive(Clone, Copy)]
pub struct Stage {
    /// The page, below the title bar.
    pub rect: Rect,
    /// Points to a unit.
    pub k: f32,
    /// The window in units.
    pub width: f32,
    pub height: f32,
}

impl Stage {
    pub fn of(rect: Rect) -> Stage {
        let k = (rect.height() / (TALL - TITLE)).min(rect.width() / NARROW).max(0.05);
        Stage { rect, k, width: rect.width() / k, height: rect.height() / k + TITLE }
    }

    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.rect.left() + x * self.k, self.rect.top() + (y - TITLE) * self.k)
    }

    pub fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h) * self.k)
    }

    /// 0 at the drawings' own width or wider, 1 at the narrow drawing's.
    pub fn squeeze(&self) -> f32 {
        ((WIDE - self.width) / (WIDE - NARROW)).clamp(0.0, 1.0)
    }

    /// How far the sign's side and Mr. Walrus's side move from where the
    /// 1920 drawing has them.
    pub fn shifts(&self) -> (f32, f32) {
        let t = self.squeeze();
        let spare = (self.width - WIDE).max(0.0);
        (spare / 2.0 - 160.0 * t, spare * 560.0 / 660.0 - 360.0 * t)
    }

    /// How much lower the ground is in a window taller than the drawings'.
    pub fn drop(&self) -> f32 {
        (self.height - TALL).max(0.0)
    }

    pub fn font(&self, font: impl Fn(f32) -> FontId, size: f32) -> FontId {
        font(size * self.k)
    }
}

pub fn spaced(painter: &Painter, at: Pos2, align: Align2, words: &str, font: FontId, color: Color32, spacing: f32) -> Rect {
    let galley = painter.layout_job(kit::spaced_job(words, font, color, spacing));
    let rect = align.anchor_size(at, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

pub fn write(painter: &Painter, at: Pos2, align: Align2, words: &str, font: FontId, color: Color32) -> Rect {
    painter.text(at, align, words, font, color)
}

/// Lines of text from `at` down, `height` units apart, wrapped at `width`.
#[allow(clippy::too_many_arguments)]
fn lines(painter: &Painter, s: &Stage, at: Pos2, words: &str, font: FontId, color: Color32, height: f32, width: f32) -> Rect {
    let mut job = LayoutJob::simple(words.to_owned(), font, color, width * s.k);
    for section in &mut job.sections {
        section.format.line_height = Some(height * s.k);
    }
    let galley = painter.layout_job(job);
    let rect = Rect::from_min_size(at, galley.size());
    painter.galley(at, galley, color);
    rect
}

/// A soft round light (or shade): `color` in the middle, fading from `from`
/// of the way out to nothing at the edge.
pub fn pool(painter: &Painter, center: Pos2, size: Vec2, color: Color32, from: f32) {
    const AROUND: u32 = 64;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for ring in [from.max(0.01), 1.0] {
        let shade = if ring < 1.0 { color } else { Color32::TRANSPARENT };
        for i in 0..AROUND {
            let (s, c) = (i as f32 / AROUND as f32 * std::f32::consts::TAU).sin_cos();
            mesh.colored_vertex(center + vec2(c * size.x, s * size.y) * ring / 2.0, shade);
        }
    }
    for i in 0..AROUND {
        let next = (i + 1) % AROUND;
        let (a, b, c, d) = (1 + i, 1 + next, 1 + AROUND + i, 1 + AROUND + next);
        mesh.add_triangle(0, a, b);
        mesh.add_triangle(a, c, d);
        mesh.add_triangle(a, d, b);
    }
    painter.add(Shape::mesh(mesh));
}

/// The neon glow around an outline, `spread` units out: a ring of colour
/// that fades as it goes, one smooth mesh.
pub fn halo(painter: &Painter, s: &Stage, rect: Rect, radius: f32, color: Color32, spread: f32, strength: f32) {
    const CORNER: u32 = 12;
    const RINGS: u32 = 8;
    let radius = (radius * s.k).min(rect.height() / 2.0);
    let inner = rect.shrink(radius);
    // Round the outline: each corner's middle, and the way out from it.
    let mut around = Vec::new();
    let corners = [inner.right_bottom(), inner.left_bottom(), inner.left_top(), inner.right_top()];
    for (quarter, corner) in corners.into_iter().enumerate() {
        for i in 0..=CORNER {
            let (sin, cos) = ((quarter as f32 + i as f32 / CORNER as f32) * std::f32::consts::FRAC_PI_2).sin_cos();
            around.push((corner, vec2(cos, sin)));
        }
    }
    let mut mesh = Mesh::default();
    for ring in 0..=RINGS {
        let part = ring as f32 / RINGS as f32;
        let shade = color.gamma_multiply(strength * (1.0 - part).powi(2));
        for (corner, out) in &around {
            mesh.colored_vertex(*corner + *out * (radius + spread * s.k * part), shade);
        }
    }
    let n = around.len() as u32;
    for ring in 0..RINGS {
        for i in 0..n {
            let (a, b) = (ring * n + i, ring * n + (i + 1) % n);
            mesh.add_triangle(a, a + n, b + n);
            mesh.add_triangle(a, b + n, b);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// The made-up sky's points, as the drawings roll them.
fn roll(i: f64) -> f32 {
    let v = (i * 127.1 + 3.0).sin() * 43758.5;
    (v - v.floor()) as f32
}

pub fn stars(painter: &Painter, s: &Stage, dx: f32, count: u32, strength: f32) {
    let color = Color32::from_rgb(0xcf, 0xe6, 0xff);
    for i in 0..count {
        let i = f64::from(i);
        let size = 2.0 + roll(i + 7.0) * 2.5;
        let at = s.at(roll(i) * WIDE + dx + size / 2.0, 50.0 + roll(i + 99.0) * 560.0 + size / 2.0);
        painter.circle_filled(at, size * s.k / 2.0, color.gamma_multiply(strength * (0.3 + roll(i + 5.0) * 0.7)));
    }
}

/// The village's houses: the picture, the middle and the width.
pub const VILLAGE: [(Sticker, f32, f32); 11] = [
    (Sticker::GreatSpruce, 30.0, 170.0),
    (Sticker::Lighthouse, 150.0, 190.0),
    (Sticker::LittleCyan, 345.0, 215.0),
    (Sticker::Harbour, 590.0, 240.0),
    (Sticker::Spruce, 760.0, 110.0),
    (Sticker::Spruce, 1000.0, 120.0),
    (Sticker::Hut, 1130.0, 240.0),
    (Sticker::MarketStall, 1345.0, 200.0),
    (Sticker::Spruce, 1490.0, 110.0),
    (Sticker::LittleAmber, 1640.0, 225.0),
    (Sticker::GreatSpruce, 1815.0, 190.0),
];

/// A picture's place: its middle at `x`, its bottom at `base`, `width` wide.
pub fn standing(s: &Stage, what: Sticker, x: f32, base: f32, width: f32) -> Rect {
    let height = width * what.size().y / what.size().x;
    s.area(x - width / 2.0, base - height, width, height)
}

/// The line of the snow, as the drawings' curve.
pub fn ridge_points(s: &Stage, y: f32, dx: f32) -> Vec<Pos2> {
    let curve = |p: [(f32, f32); 4], t: f32| {
        let u = 1.0 - t;
        let mix = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
        (mix(p[0].0, p[1].0, p[2].0, p[3].0), mix(p[0].1, p[1].1, p[2].1, p[3].1))
    };
    let parts = [
        [(-10.0, y + 16.0), (300.0, y - 22.0), (620.0, y + 6.0), (960.0, y - 6.0)],
        [(960.0, y - 6.0), (1300.0, y - 18.0), (1600.0, y + 20.0), (1930.0, y - 14.0)],
    ];
    let mut points = Vec::new();
    for part in parts {
        for i in 0..=40 {
            let (x, y) = curve(part, i as f32 / 40.0);
            points.push(s.at(x + dx, y));
        }
    }
    points
}

/// The snow under the village, down to the bottom of the window.
fn ridge(painter: &Painter, s: &Stage, dx: f32, base: f32) {
    let points = ridge_points(s, base - 12.0, dx);
    let mut mesh = Mesh::default();
    for p in &points {
        mesh.colored_vertex(*p, Color32::from_rgb(0x07, 0x0c, 0x22));
        mesh.colored_vertex(pos2(p.x, s.rect.bottom()), Color32::from_rgb(0x07, 0x0c, 0x22));
    }
    for i in 0..points.len() as u32 - 1 {
        let a = 2 * i;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 2, a + 1, a + 3);
    }
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::line(points, Stroke::new(2.5 * s.k, Color32::from_rgb(0x39, 0x43, 0x7a).gamma_multiply(0.8))));
}

/// The sky and the village with the power out, `dx` across.
pub fn dark_world(painter: &Painter, s: &Stage, dx: f32, houses: f32) {
    let drop = s.drop();
    // A wide window gets a second village beside the first.
    let copies = ((s.width - dx.min(0.0)) / WIDE).ceil().max(1.0) as i32;
    for n in 0..copies {
        let across = WIDE * n as f32;
        stars(painter, s, dx + across, 55, 0.55);
        for (what, x, width) in VILLAGE {
            sticker::paint_unlit(painter, standing(s, what, x + across + houses, 800.0 + drop, width), what);
        }
        ridge(painter, s, dx + across, 800.0 + drop);
    }
}

fn ice_dragon() -> Dressed {
    Dressed::plain(Buddy { species: Species::Dragon, ..Buddy::of("somebody in the ice") })
}

/// The block with somebody in it: middle `x`, bottom `base`, `width` wide.
fn ice(painter: &Painter, s: &Stage, x: f32, base: f32, width: f32) {
    let rect = standing(s, Sticker::IceBlock0, x, base, width);
    pool(painter, rect.center(), rect.size() * 1.35, CYAN.gamma_multiply(0.38), 0.55);
    sticker::paint(painter, rect, Sticker::IceBlock0);
    let inside = Rect::from_min_size(rect.min + vec2(0.165 * rect.width(), 0.345 * rect.height()), Vec2::splat(rect.width() * 0.52));
    let shade = Color32::from_rgb(0x36, 0x6c, 0xb0).gamma_multiply(0.82);
    kit::buddy3d::paint_shape(painter, &ice_dragon(), inside, shade, kit::sprite::Pose::default());
    for eye in [0.417, 0.537] {
        let at = rect.min + vec2(eye * rect.width(), 0.515 * rect.height());
        pool(painter, at, Vec2::splat(rect.width() * 0.11), Color32::WHITE.gamma_multiply(0.6), 0.2);
        painter.circle_filled(at, rect.width() * 0.023, Color32::from_rgb(0xea, 0xff, 0xff));
    }
    sticker::paint_in(painter, rect, Sticker::IceBlock0, kit::sprite::Pose { alpha: 0.22, ..Default::default() });
}

/// Mr. Walrus, sitting with his middle at `x` and his bottom at `base`, about
/// `width` wide with his flippers.
pub fn walrus(painter: &Painter, s: &Stage, x: f32, base: f32, width: f32, moves: bool) {
    let time = painter.ctx().input(|i| i.time);
    let watched = moves && kit::smooth::watched(painter.ctx());
    kit::igloo_art::paint_host(painter, "idle", if watched { time } else { 0.0 }, watched, s.at(x - width * 0.009, base - width * 0.07), width * s.k / 29.7);
    if watched {
        kit::smooth::next(painter.ctx());
    }
}

/// Who is speaking, over what he says.
pub fn who(painter: &Painter, s: &Stage, x: f32, y: f32) {
    spaced(painter, s.at(x, y), Align2::LEFT_TOP, &words::WHO.to_uppercase(), s.font(mono, 17.0), VIOLET, 0.16);
}

pub fn say(painter: &Painter, s: &Stage, x: f32, y: f32, size: f32, said: &str, width: f32) -> Rect {
    lines(painter, s, s.at(x, y), said, s.font(text_medium, size), WHITE, size * 1.28, width)
}

/// Something to press, named for those who can't see it.
pub fn press(ui: &egui::Ui, rect: Rect, name: &str) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with(("simple", name)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(4.0), 10, Stroke::new(2.0, WHITE), StrokeKind::Outside);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// An underlined link with its middle at `at`.
fn link(ui: &egui::Ui, s: &Stage, at: Pos2, words: &str, size: f32, color: Color32) -> bool {
    let rect = write(ui.painter(), at, Align2::CENTER_CENTER, words, s.font(text_medium, size), color);
    let response = press(ui, rect.expand2(vec2(6.0, 8.0) * s.k), words);
    let thick = if response.hovered() { 3.0 } else { 2.0 };
    ui.painter().hline(rect.x_range(), rect.bottom() + 1.0 * s.k, Stroke::new(thick * s.k, color));
    response.clicked()
}

/// The script's words, glowing, with their middle at `at`.
pub fn neon_script(painter: &Painter, at: Pos2, words: &str, size: f32, clip: Option<f32>) {
    let galley = painter.layout_no_wrap(words.to_owned(), kit::script(size), Color32::from_rgb(0xff, 0xf3, 0xea));
    let pos = at - galley.size() / 2.0;
    let painter = match clip {
        Some(right) => painter.with_clip_rect(painter.clip_rect().intersect(Rect::everything_left_of(right))),
        None => painter.clone(),
    };
    let glow = Color32::from_rgb(0xff, 0x6a, 0x50);
    for (radius, alpha) in [(size * 0.075, 0.025), (size * 0.045, 0.045), (size * 0.026, 0.07), (size * 0.012, 0.14)] {
        for i in 0..16 {
            let (sin, cos) = (i as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
            painter.galley_with_override_text_color(pos + vec2(cos, sin) * radius, galley.clone(), glow.gamma_multiply(alpha));
        }
    }
    painter.galley(pos, galley, Color32::from_rgb(0xff, 0xf3, 0xea));
}

/// The same with the tubes off: only their outline.
fn dark_script(painter: &Painter, s: &Stage, at: Pos2, words: &str, size: f32) {
    let galley = painter.layout_no_wrap(words.to_owned(), kit::script(size), WHITE);
    let pos = at - galley.size() / 2.0;
    for i in 0..16 {
        let (sin, cos) = (i as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
        painter.add(TextShape::new(pos + vec2(cos, sin) * 2.6 * s.k, galley.clone(), WHITE).with_override_text_color(Color32::from_rgb(0x58, 0x47, 0x6f)));
    }
    painter.add(TextShape::new(pos, galley, WHITE).with_override_text_color(Color32::from_rgb(0x0b, 0x10, 0x29)));
}

pub fn cable(painter: &Painter, s: &Stage, x: f32, from: f32, to: f32) {
    painter.rect_filled(s.area(x, from, 3.0, to - from), 0, CABLE);
}

/// The box of the sign, lit in pink or dark.
pub fn sign_box(painter: &Painter, s: &Stage, rect: Rect, radius: f32, lit: bool) {
    if lit {
        halo(painter, s, rect, radius, PINK, 16.0, 0.55);
        halo(painter, s, rect, radius, PINK, 80.0, 0.11);
    }
    let edge = if lit { PINK } else { DARK_TUBE };
    painter.rect(rect, (radius * s.k) as u8, PANEL, Stroke::new(5.0 * s.k, edge), StrokeKind::Inside);
    let inner = rect.shrink(17.0 * s.k);
    painter.rect_stroke(inner, ((radius - 14.0) * s.k) as u8, Stroke::new(1.5 * s.k, edge.gamma_multiply(0.33)), StrokeKind::Middle);
}

/// What the screen shows.
pub struct View {
    pub state: Option<SignState>,
    pub gate: Gate,
    /// The game server: not known, off (`Some(None)`), or up with so many.
    pub server: Option<Option<u32>>,
    pub offline: bool,
    pub in_browser: bool,
    pub problem: Option<String>,
    pub owner: String,
    pub start_after: bool,
    pub walrus: Walrus,
    /// Movies & shows is there.
    pub movies: bool,
    pub moves: bool,
}

/// What Mr. Walrus is doing.
pub enum Walrus {
    /// Small beside the ice, with his first words.
    Greets,
    /// After "Not now": silent and smaller.
    Quiet,
    /// Large, with the two answers.
    Offer { said: String, carries_on: bool },
    /// Their buddy (this name) is put away.
    Away(String),
}

pub enum Action {
    Press,
    CancelSignIn,
    StartAfter(bool),
    /// A picture: 0 to 3.
    Open(usize),
    Settings,
    WhoIsIt,
    Crack,
    NotNow,
    BringBack,
}

pub struct Shown {
    pub action: Option<Action>,
    /// "Request help", for its pop-up.
    pub help: egui::Response,
}

pub fn show(ui: &mut egui::Ui, view: &View) -> Shown {
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let s = Stage::of(rect);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0, BG);
    let (l, r) = s.shifts();
    let drop = s.drop();
    let offer = matches!(view.walrus, Walrus::Offer { .. });
    dark_world(&painter, &s, 0.0, 0.0);
    // Shade behind the words, so the village doesn't fight them.
    pool(&painter, s.at(1625.0 + l, 620.0), vec2(590.0, 400.0) * s.k, BG.gamma_multiply(0.82), 0.45);
    pool(&painter, s.at(760.0 + l, 680.0), vec2(1000.0, 240.0) * s.k, BG.gamma_multiply(0.93), 0.4);
    pool(&painter, s.at(760.0 + l, 890.0 + drop), vec2(1300.0, 220.0) * s.k, CORAL.gamma_multiply(0.13), 0.0);

    let mut action = None;
    // The sign's side gives way to the big offer where there isn't room.
    let side = if offer {
        let room = 1360.0 + r - 80.0;
        let scale = (room / 1080.0).min(1.0);
        let left = if scale < 1.0 { 40.0 } else { 220.0 + l };
        Stage { rect: Rect::from_min_max(pos2(s.rect.left() + (left - 220.0 * scale) * s.k, s.rect.top()), s.rect.max), k: s.k * scale, ..s }
    } else {
        Stage { rect: s.rect.translate(vec2(l * s.k, 0.0)), ..s }
    };
    action = sign(ui, &painter, &side, view).or(action);

    if !offer {
        action = pictures(ui, &painter, &s, view, l).or(action);
    }

    // The top: the logo, Settings and Request help.
    if s.squeeze() < 0.5 {
        neon_script(&painter, s.at(125.0, 94.0), "Banada", 56.0 * s.k, None);
    }
    let button = |words: &str, right: f32, color: Color32, edge: Color32| -> egui::Response {
        let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), s.font(mono, 17.0), color, 0.12));
        let width = galley.size().x / s.k + 54.0;
        let area = s.area(s.width - right - width, 66.0, width, 54.0);
        let response = press(ui, area, words);
        let fill = if response.hovered() { Color32::from_rgb(0x10, 0x18, 0x38) } else { BG };
        painter.rect(area, (14.0 * s.k) as u8, fill, Stroke::new(2.0 * s.k, edge), StrokeKind::Inside);
        painter.galley(area.center() - galley.size() / 2.0, galley, color);
        response
    };
    let help = button("Request help", 44.0, CYAN, CYAN);
    let help_width = help.rect.width() / s.k;
    if button("Settings", 44.0 + help_width + 21.0, MUTED, LINE).clicked() {
        action = Some(Action::Settings);
    }

    action = friend(ui, &painter, &s, view, r).or(action);
    Shown { action, help }
}

/// The hanging sign and what is under it.
fn sign(ui: &egui::Ui, painter: &Painter, s: &Stage, view: &View) -> Option<Action> {
    let working = match &view.state {
        Some(SignState::Working { share, .. }) if view.gate == Gate::Open => Some(share.unwrap_or(0.0).clamp(0.0, 1.0)),
        _ => None,
    };
    let lit = working.is_none_or(|p| p >= 1.0) && view.gate != Gate::Owner;
    cable(painter, s, 400.0, TITLE, 118.0);
    cable(painter, s, 1117.0, TITLE, 118.0);
    let board = s.area(220.0, 116.0, 1080.0, 356.0);
    sign_box(painter, s, board, 44.0, lit);
    let middle = s.at(755.0, 292.0);
    if lit {
        neon_script(painter, middle, "Minecraft", 250.0 * s.k, None);
    } else {
        dark_script(painter, s, middle, "Minecraft", 250.0 * s.k);
        if let Some(share) = working.filter(|p| *p > 0.0) {
            neon_script(painter, middle, "Minecraft", 250.0 * s.k, Some(s.at(225.0 + 1070.0 * share, 0.0).x));
        }
    }
    if let Some(share) = working {
        return while_working(ui, painter, s, view, share);
    }

    cable(painter, s, 480.0, 472.0, 512.0);
    cable(painter, s, 1037.0, 472.0, 512.0);
    let area = s.area(350.0, 510.0, 820.0, 150.0);
    let center = s.at(760.0, 585.0);
    let mut action = None;
    if view.gate == Gate::Owner {
        let words = format!("{} has to say yes", capital(&view.owner));
        painter.rect(area, (34.0 * s.k) as u8, BG, Stroke::new(3.0 * s.k, AMBER), StrokeKind::Inside);
        write(painter, center, Align2::CENTER_CENTER, &words, s.font(text_strong, 54.0), AMBER);
    } else {
        let (label, size) = match &view.state {
            Some(SignState::Ready) => ("Play", 78.0),
            Some(SignState::Update) => ("Update and play", 58.0),
            Some(SignState::Failed(_)) => ("Try again", 58.0),
            Some(SignState::Asks) => ("Continue", 58.0),
            None if view.gate == Gate::Open => ("Open Minecraft", 58.0),
            _ => ("Install and play", 58.0),
        };
        let ready = !(view.in_browser && view.gate == Gate::SignIn || view.gate == Gate::Open && view.state == Some(SignState::Loading));
        let fill = if ready { CORAL } else { CORAL.gamma_multiply(0.45) };
        halo(painter, s, area, 34.0, CORAL, 26.0, if ready { 0.45 } else { 0.1 });
        halo(painter, s, area, 34.0, CORAL, 90.0, if ready { 0.07 } else { 0.0 });
        let response = press(ui, area, label);
        let fill = if ready && response.hovered() { fill.lerp_to_gamma(Color32::WHITE, 0.12) } else { fill };
        painter.rect_filled(area, (34.0 * s.k) as u8, fill);
        write(painter, center, Align2::CENTER_CENTER, label, s.font(text_strong, size), INK);
        if ready && response.clicked() {
            action = Some(Action::Press);
        }
    }
    under(ui, painter, s, view).or(action)
}

/// The one line under the button.
fn under(ui: &egui::Ui, painter: &Painter, s: &Stage, view: &View) -> Option<Action> {
    let plain = |words: &str| (String::new(), WHITE, words.to_owned());
    let (strong, strong_color, rest) = match view.gate {
        Gate::Owner => plain("You\u{2019}re signed in. This starts by itself once you\u{2019}re let in."),
        Gate::SignIn if view.in_browser => plain("Go on in your web browser\u{2026}"),
        Gate::SignIn => match &view.problem {
            Some(why) => plain(why),
            None => ("Discord asks if it\u{2019}s you. ".to_owned(), WHITE, "Then it downloads and starts.".to_owned()),
        },
        Gate::Open => match &view.state {
            Some(SignState::Loading) => plain("Getting the list\u{2026}"),
            Some(SignState::Install) => plain("It downloads, then starts."),
            Some(SignState::Update) => plain("Your worlds stay."),
            Some(SignState::Failed(why)) => plain(why),
            Some(SignState::Asks) => plain("There is one thing to answer first."),
            Some(SignState::Ready) if view.offline => plain("Couldn\u{2019}t check for updates. You can still play."),
            Some(SignState::Ready) => match view.server {
                Some(Some(players)) => {
                    let on = match players {
                        0 => "Nobody\u{2019}s on yet.".to_owned(),
                        1 => "1 person is on.".to_owned(),
                        n => format!("{n} people are on."),
                    };
                    ("Server\u{2019}s up. ".to_owned(), MINT, on)
                }
                Some(None) => plain("The server is off right now."),
                None => return None,
            },
            _ => return None,
        },
    };
    let mut job = LayoutJob::default();
    let format = |font: FontId, color| egui::TextFormat { font_id: font, color, ..Default::default() };
    job.append(&strong, 0.0, format(s.font(text_strong, 27.0), strong_color));
    job.append(&rest, 0.0, format(s.font(text, 27.0), SOFT));
    job.wrap.max_width = 1080.0 * s.k;
    job.halign = egui::Align::Center;
    let galley = painter.layout_job(job);
    let at = s.at(760.0, 688.0);
    let height = galley.size().y;
    painter.galley(at, galley, SOFT);
    if view.in_browser && view.gate == Gate::SignIn && link(ui, s, at + vec2(0.0, height + 30.0 * s.k), "Cancel", 24.0, CYAN) {
        return Some(Action::CancelSignIn);
    }
    None
}

/// No button while it works: how long, and whether to start it after.
fn while_working(ui: &egui::Ui, painter: &Painter, s: &Stage, view: &View, share: f32) -> Option<Action> {
    let Some(SignState::Working { left, words: doing, .. }) = &view.state else { return None };
    let big = match left.map(words::minutes) {
        _ if left.is_some_and(|l| l.as_secs() < 50) => "Less than a minute left".to_owned(),
        Some(1) => "About 1 minute left".to_owned(),
        Some(n) => format!("About {n} minutes left"),
        None => doing.clone(),
    };
    let size = if left.is_some() { 58.0 } else { 46.0 };
    write(painter, s.at(760.0, 538.0), Align2::CENTER_CENTER, &big, s.font(text_strong, size), WHITE);
    let line = if share >= 1.0 { doing.as_str() } else { "When the sign\u{2019}s lit, it\u{2019}s in. Microsoft asks who you are, once." };
    write(painter, s.at(760.0, 597.0), Align2::CENTER_CENTER, line, s.font(text, 25.0), SOFT);

    let label = "Start the game when it\u{2019}s done";
    let galley = painter.layout_no_wrap(label.to_owned(), s.font(text, 25.0), WHITE);
    let width = (62.0 + 18.0) * s.k + galley.size().x;
    let left_edge = s.at(760.0, 0.0).x - width / 2.0;
    let center_y = s.at(0.0, 654.0).y;
    let track = Rect::from_min_size(pos2(left_edge, center_y - 17.0 * s.k), vec2(62.0, 34.0) * s.k);
    let whole = Rect::from_min_size(track.min, vec2(width, 34.0 * s.k)).expand(4.0);
    let response = ui.interact(whole, ui.scope_id().with("simple-start-after"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, view.start_after, label));
    if view.start_after {
        halo(painter, s, track, 17.0, MINT, 16.0, 0.35);
    }
    painter.rect_filled(track, (17.0 * s.k) as u8, if view.start_after { MINT } else { LINE });
    let knob = if view.start_after { track.right() - 17.0 * s.k } else { track.left() + 17.0 * s.k };
    painter.circle_filled(pos2(knob, center_y), 13.0 * s.k, Color32::from_rgb(0x06, 0x16, 0x2a));
    painter.galley(pos2(track.right() + 18.0 * s.k, center_y - galley.size().y / 2.0), galley, WHITE);
    if response.has_focus() {
        painter.rect_stroke(whole, 8, Stroke::new(2.0, WHITE), StrokeKind::Outside);
    }
    response.clicked().then_some(Action::StartAfter(!view.start_after))
}

/// The four places under the snow line.
fn pictures(ui: &egui::Ui, painter: &Painter, s: &Stage, view: &View, l: f32) -> Option<Action> {
    let all = [
        (Sticker::PlaceDepot, 370.0, 150.0, "Other mods"),
        (Sticker::Mailbox, 610.0, 92.0, "Shared files"),
        (Sticker::Spyglass, 850.0, 104.0, "My PC"),
        (Sticker::IceWindow, 1090.0, 120.0, "Movies & shows"),
    ];
    let mut action = None;
    let squeeze = s.squeeze();
    let drop = s.drop();
    for (n, (what, x, width, name)) in all.into_iter().enumerate() {
        if n == 3 && !view.movies {
            continue;
        }
        let x = x + (300.0 + n as f32 * 205.0 - x) * squeeze + l;
        let area = s.area(x - 100.0, 835.0 + drop, 200.0, 170.0);
        let response = press(ui, area, name);
        let lift = if response.hovered() || response.has_focus() { 8.0 } else { 0.0 };
        sticker::paint(painter, standing(s, what, x, 955.0 + drop - lift, width), what);
        let color = if lift > 0.0 { CYAN } else { WHITE };
        write(painter, s.at(x, 985.0 + drop), Align2::CENTER_CENTER, name, s.font(text_strong, 23.0), color);
        if response.clicked() {
            action = Some(Action::Open(n));
        }
    }
    action
}

/// Mr. Walrus's corner.
fn friend(ui: &egui::Ui, painter: &Painter, s: &Stage, view: &View, r: f32) -> Option<Action> {
    let drop = s.drop();
    match &view.walrus {
        Walrus::Greets => {
            pool(painter, s.at(1640.0 + r, 950.0 + drop), vec2(620.0, 200.0) * s.k, CYAN.gamma_multiply(0.15), 0.0);
            ice(painter, s, 1440.0 + r, 975.0 + drop, 170.0);
            walrus(painter, s, 1690.0 + r, 988.0 + drop, 350.0, view.moves);
            who(painter, s, 1400.0 + r, 490.0 + drop);
            say(painter, s, 1400.0 + r, 522.0 + drop, 32.0, words::FIRST, 500.0);
            who_is_it(ui, s, 1440.0 + r, drop, words::WHO_IS_IT).then_some(Action::WhoIsIt)
        }
        Walrus::Quiet => {
            pool(painter, s.at(1640.0 + r, 950.0 + drop), vec2(620.0, 200.0) * s.k, CYAN.gamma_multiply(0.15), 0.0);
            ice(painter, s, 1540.0 + r, 975.0 + drop, 120.0);
            walrus(painter, s, 1710.0 + r, 985.0 + drop, 250.0, view.moves);
            who_is_it(ui, s, 1540.0 + r, drop, words::WHO_IS_IT).then_some(Action::WhoIsIt)
        }
        Walrus::Away(name) => {
            pool(painter, s.at(1640.0 + r, 950.0 + drop), vec2(620.0, 200.0) * s.k, CYAN.gamma_multiply(0.15), 0.0);
            walrus(painter, s, 1690.0 + r, 985.0 + drop, 280.0, view.moves);
            who_is_it(ui, s, 1650.0 + r, drop, &words::bring_back(name)).then_some(Action::BringBack)
        }
        Walrus::Offer { said, carries_on } => {
            pool(painter, s.at(1500.0 + r, 960.0 + drop), vec2(1100.0, 330.0) * s.k, CYAN.gamma_multiply(0.18), 0.0);
            ice(painter, s, 1190.0 + r, 1030.0 + drop, 320.0);
            walrus(painter, s, 1590.0 + r, 1050.0 + drop, 570.0, view.moves);
            let x = 1360.0 + r;
            who(painter, s, x, 176.0);
            let spoken = say(painter, s, x, 208.0, 40.0, said, 530.0);
            let y = spoken.bottom() + 18.0 * s.k;
            let mut small = words::OFFER.to_owned();
            if *carries_on {
                small = format!("{small}\n{}", words::CARRIES_ON);
            }
            let under = lines(painter, s, pos2(spoken.left(), y), &small, s.font(text, 22.0), SOFT, 31.0, 470.0);

            let top = under.bottom() + 24.0 * s.k;
            let galley = painter.layout_job(kit::spaced_job(&words::CRACK.to_uppercase(), s.font(mono, 23.0), CYAN, 0.12));
            let button = Rect::from_min_size(pos2(under.left(), top), vec2(galley.size().x + 72.0 * s.k, 76.0 * s.k));
            let response = press(ui, button, words::CRACK);
            halo(painter, s, button, 14.0, CYAN, 22.0, 0.3);
            let fill = if response.hovered() { Color32::from_rgb(0x10, 0x1c, 0x3c) } else { BG };
            painter.rect(button, (14.0 * s.k) as u8, fill, Stroke::new(3.0 * s.k, CYAN), StrokeKind::Inside);
            painter.galley(button.center() - galley.size() / 2.0, galley, CYAN);
            let mut action = response.clicked().then_some(Action::Crack);
            let not_now = pos2(button.right() + (34.0 + 46.0) * s.k, button.center().y - 2.0 * s.k);
            if link(ui, s, not_now, words::NOT_NOW, 24.0, SOFT) {
                action = Some(Action::NotNow);
            }
            action
        }
    }
}

fn who_is_it(ui: &egui::Ui, s: &Stage, x: f32, drop: f32, words: &str) -> bool {
    link(ui, s, s.at(x, 1014.0 + drop), words, 22.0, CYAN)
}

/// "the owner" at the start of a button.
fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}
