//! The simple Banada's one screen, painted as `layout` says.

use banada_core::buddy::{Buddy, Species};
use banada_ui::{
    self as kit,
    buddy::Dressed,
    sticker::{self, Sticker},
};
use eframe::egui::{
    self,
    epaint::{Mesh, TextShape},
    pos2,
    text::LayoutJob,
    vec2, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};

use super::{
    layout::{self, Button, Figure, Home, Line, Link, Stage, Working, WIDE},
    words, Gate,
};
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

pub fn write(
    painter: &Painter,
    at: Pos2,
    align: Align2,
    words: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    painter.text(at, align, words, font, color)
}

/// A soft round light (or shade): `color` in the middle, fading from `from`
/// of the way out to nothing at the edge.
pub fn pool(painter: &Painter, center: Pos2, size: Vec2, color: Color32, from: f32) {
    const AROUND: u32 = 64;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for ring in [from.max(0.01), 1.0] {
        let shade = if ring < 1.0 {
            color
        } else {
            Color32::TRANSPARENT
        };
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
pub fn halo(
    painter: &Painter,
    s: &Stage,
    rect: Rect,
    radius: f32,
    color: Color32,
    spread: f32,
    strength: f32,
) {
    const CORNER: u32 = 12;
    const RINGS: u32 = 8;
    let radius = (radius * s.k).min(rect.height() / 2.0);
    let inner = rect.shrink(radius);
    // Round the outline: each corner's middle, and the way out from it.
    let mut around = Vec::new();
    let corners = [
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
        inner.right_top(),
    ];
    for (quarter, corner) in corners.into_iter().enumerate() {
        for i in 0..=CORNER {
            let (sin, cos) = ((quarter as f32 + i as f32 / CORNER as f32)
                * std::f32::consts::FRAC_PI_2)
                .sin_cos();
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
    // As high up a tall window as the drawings' sky.
    let high = 560.0 + s.drop();
    for i in 0..count {
        let i = f64::from(i);
        let size = 2.0 + roll(i + 7.0) * 2.5;
        let at = s.at(
            roll(i) * WIDE + dx + size / 2.0,
            50.0 + roll(i + 99.0) * high + size / 2.0,
        );
        painter.circle_filled(
            at,
            size * s.k / 2.0,
            color.gamma_multiply(strength * (0.3 + roll(i + 5.0) * 0.7)),
        );
    }
}

/// The village's houses: the picture, the middle and the width.
const VILLAGE: [(Sticker, f32, f32); 11] = [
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
fn standing(s: &Stage, what: Sticker, x: f32, base: f32, width: f32) -> Rect {
    let height = width * what.size().y / what.size().x;
    s.area(x - width / 2.0, base - height, width, height)
}

/// The line of the snow, as the drawings' curve.
fn ridge_points(s: &Stage, y: f32, dx: f32) -> Vec<Pos2> {
    let curve = |p: [(f32, f32); 4], t: f32| {
        let u = 1.0 - t;
        let mix = |a: f32, b: f32, c: f32, d: f32| {
            u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
        };
        (
            mix(p[0].0, p[1].0, p[2].0, p[3].0),
            mix(p[0].1, p[1].1, p[2].1, p[3].1),
        )
    };
    let parts = [
        [
            (-10.0, y + 16.0),
            (300.0, y - 22.0),
            (620.0, y + 6.0),
            (960.0, y - 6.0),
        ],
        [
            (960.0, y - 6.0),
            (1300.0, y - 18.0),
            (1600.0, y + 20.0),
            (1930.0, y - 14.0),
        ],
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
        mesh.colored_vertex(
            pos2(p.x, s.rect.bottom()),
            Color32::from_rgb(0x07, 0x0c, 0x22),
        );
    }
    for i in 0..points.len() as u32 - 1 {
        let a = 2 * i;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 2, a + 1, a + 3);
    }
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::line(
        points,
        Stroke::new(
            2.5 * s.k,
            Color32::from_rgb(0x39, 0x43, 0x7a).gamma_multiply(0.8),
        ),
    ));
}

/// The sky and the village with the power out, `dx` across, its ground at
/// `800 + drop`.
pub fn dark_world(painter: &Painter, s: &Stage, dx: f32, houses: f32, drop: f32) {
    // A wide window gets a second village beside the first.
    let copies = ((s.width - dx.min(0.0)) / WIDE).ceil().max(1.0) as i32;
    for n in 0..copies {
        let across = WIDE * n as f32;
        stars(painter, s, dx + across, 55, 0.55);
        for (what, x, width) in VILLAGE {
            sticker::paint_unlit(
                painter,
                standing(s, what, x + across + houses, 800.0 + drop, width),
                what,
            );
        }
        ridge(painter, s, dx + across, 800.0 + drop);
    }
}

fn ice_dragon() -> Dressed {
    Dressed::plain(Buddy {
        species: Species::Dragon,
        ..Buddy::of("somebody in the ice")
    })
}

/// The block with somebody in it.
fn ice(painter: &Painter, figure: Figure) {
    let width = figure.width;
    let height = width * Sticker::IceBlock0.size().y / Sticker::IceBlock0.size().x;
    let rect = Rect::from_min_size(figure.foot - vec2(width / 2.0, height), vec2(width, height));
    pool(
        painter,
        rect.center(),
        rect.size() * 1.35,
        CYAN.gamma_multiply(0.38),
        0.55,
    );
    sticker::paint(painter, rect, Sticker::IceBlock0);
    let inside = Rect::from_min_size(
        rect.min + vec2(0.165 * rect.width(), 0.345 * rect.height()),
        Vec2::splat(rect.width() * 0.52),
    );
    let shade = Color32::from_rgb(0x36, 0x6c, 0xb0).gamma_multiply(0.82);
    kit::buddy3d::paint_shape(
        painter,
        &ice_dragon(),
        inside,
        shade,
        kit::sprite::Pose::default(),
    );
    for eye in [0.417, 0.537] {
        let at = rect.min + vec2(eye * rect.width(), 0.515 * rect.height());
        pool(
            painter,
            at,
            Vec2::splat(rect.width() * 0.11),
            Color32::WHITE.gamma_multiply(0.6),
            0.2,
        );
        painter.circle_filled(
            at,
            rect.width() * 0.023,
            Color32::from_rgb(0xea, 0xff, 0xff),
        );
    }
    sticker::paint_in(
        painter,
        rect,
        Sticker::IceBlock0,
        kit::sprite::Pose {
            alpha: 0.22,
            ..Default::default()
        },
    );
}

/// Mr. Walrus, sitting on `figure`'s foot, about its width with his flippers.
pub fn walrus(painter: &Painter, figure: Figure, moves: bool) {
    let time = painter.ctx().input(|i| i.time);
    let watched = moves && kit::smooth::watched(painter.ctx());
    let width = figure.width;
    kit::igloo_art::paint_host(
        painter,
        "idle",
        if watched { time } else { 0.0 },
        watched,
        figure.foot - vec2(width * 0.009, width * 0.07),
        width / 29.7,
    );
    if watched {
        kit::smooth::next(painter.ctx());
    }
}

pub fn draw(painter: &Painter, line: &Line) {
    let galley = painter.layout_job(line.job.clone());
    painter.galley(line.at, galley, WHITE);
}

/// Something to press, named for those who can't see it.
pub fn press(ui: &egui::Ui, rect: Rect, name: &str) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with(("simple", name)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(4.0),
            10,
            Stroke::new(2.0, WHITE),
            StrokeKind::Outside,
        );
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// An underlined link.
fn link(ui: &egui::Ui, s: &Stage, link: &Link, color: Color32, name: &str) -> bool {
    let response = press(ui, link.hit, name);
    draw(ui.painter(), &link.label);
    let thick = if response.hovered() { 3.0 } else { 2.0 };
    let rect = link.label.rect;
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() + 1.0 * s.k,
        Stroke::new(thick * s.k, color),
    );
    response.clicked()
}

/// The script's words, glowing, with their middle at `at`.
pub fn neon_script(painter: &Painter, at: Pos2, words: &str, size: f32, clip: Option<f32>) {
    let galley = painter.layout_no_wrap(
        words.to_owned(),
        kit::script(size),
        Color32::from_rgb(0xff, 0xf3, 0xea),
    );
    let pos = at - galley.size() / 2.0;
    let painter = match clip {
        Some(right) => painter.with_clip_rect(
            painter
                .clip_rect()
                .intersect(Rect::everything_left_of(right)),
        ),
        None => painter.clone(),
    };
    let glow = Color32::from_rgb(0xff, 0x6a, 0x50);
    for (radius, alpha) in [
        (size * 0.075, 0.025),
        (size * 0.045, 0.045),
        (size * 0.026, 0.07),
        (size * 0.012, 0.14),
    ] {
        for i in 0..16 {
            let (sin, cos) = (i as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
            painter.galley_with_override_text_color(
                pos + vec2(cos, sin) * radius,
                galley.clone(),
                glow.gamma_multiply(alpha),
            );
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
        painter.add(
            TextShape::new(pos + vec2(cos, sin) * 2.6 * s.k, galley.clone(), WHITE)
                .with_override_text_color(Color32::from_rgb(0x58, 0x47, 0x6f)),
        );
    }
    painter.add(
        TextShape::new(pos, galley, WHITE)
            .with_override_text_color(Color32::from_rgb(0x0b, 0x10, 0x29)),
    );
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
    painter.rect(
        rect,
        (radius * s.k) as u8,
        PANEL,
        Stroke::new(5.0 * s.k, edge),
        StrokeKind::Inside,
    );
    let inner = rect.shrink(17.0 * s.k);
    painter.rect_stroke(
        inner,
        ((radius - 14.0) * s.k) as u8,
        Stroke::new(1.5 * s.k, edge.gamma_multiply(0.33)),
        StrokeKind::Middle,
    );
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
    let painter = ui.painter_at(rect);
    let measure = |job: LayoutJob| painter.layout_job(job).size();
    let page = layout::home(rect, view, &measure);
    let s = page.stage;
    painter.rect_filled(rect, 0, BG);
    dark_world(&painter, &s, 0.0, 0.0, page.drop);
    // Shade behind the words, so the village doesn't fight them.
    let words = [
        page.friend.words(),
        page.button.as_ref().map(|b| b.rect),
        page.under.as_ref().map(|u| u.rect),
    ];
    for area in words.into_iter().flatten() {
        pool(
            &painter,
            area.center(),
            area.size() * 1.6,
            BG.gamma_multiply(0.85),
            0.5,
        );
    }
    if let Some(button) = &page.button {
        pool(
            &painter,
            pos2(button.rect.center().x, button.rect.bottom() + 230.0 * s.k),
            vec2(1300.0, 220.0) * s.k,
            CORAL.gamma_multiply(0.13),
            0.0,
        );
    }

    let mut action = sign(ui, &painter, &page, view);
    action = pictures(ui, &painter, &page).or(action);

    if let Some((at, size)) = page.logo {
        neon_script(&painter, at, "Banada", size, None);
    }
    let button = |button: &Button, words: &str, edge: Color32| -> egui::Response {
        let response = press(ui, button.rect, words);
        let fill = if response.hovered() {
            Color32::from_rgb(0x10, 0x18, 0x38)
        } else {
            BG
        };
        painter.rect(
            button.rect,
            (14.0 * s.k) as u8,
            fill,
            Stroke::new((2.0 * s.k).max(1.0), edge),
            StrokeKind::Inside,
        );
        draw(&painter, &button.label);
        response
    };
    let help = button(&page.help, "Request help", CYAN);
    if button(&page.settings, "Settings", LINE).clicked() {
        action = Some(Action::Settings);
    }

    action = friend(ui, &painter, &page, view).or(action);
    Shown { action, help }
}

/// The hanging sign and what is under it.
fn sign(ui: &egui::Ui, painter: &Painter, page: &Home, view: &View) -> Option<Action> {
    let working = layout::working(view);
    let lit = working.is_none_or(|p| p >= 1.0) && view.gate != Gate::Owner;
    let (s, board) = (&page.stage, &page.board);
    let at = |x: f32, y: f32| board.rect.min + vec2(x, y) * board.k;
    for x in [180.0, 897.0] {
        let cable = Rect::from_min_max(
            pos2(at(x, 0.0).x, s.rect.top()),
            pos2(at(x + 3.0, 0.0).x, board.rect.top() + 2.0 * board.k),
        );
        painter.rect_filled(cable, 0, CABLE);
    }
    // The sign's own units.
    let sk = Stage { k: board.k, ..*s };
    sign_box(painter, &sk, board.rect, 44.0, lit);
    let middle = at(535.0, 176.0);
    let size = 250.0 * board.k;
    if lit {
        neon_script(painter, middle, "Minecraft", size, None);
    } else {
        dark_script(painter, &sk, middle, "Minecraft", size);
        if let Some(share) = working.filter(|p| *p > 0.0) {
            neon_script(
                painter,
                middle,
                "Minecraft",
                size,
                Some(at(5.0 + 1070.0 * share, 0.0).x),
            );
        }
    }
    if let Some(drawn) = &page.working {
        return while_working(ui, painter, &sk, drawn, view);
    }
    let mut action = None;
    if let Some(button) = &page.button {
        for x in [260.0, 817.0] {
            let cable = Rect::from_min_max(
                pos2(at(x, 0.0).x, board.rect.bottom()),
                pos2(at(x + 3.0, 0.0).x, button.rect.top() + 2.0),
            );
            painter.rect_filled(cable, 0, CABLE);
        }
        let radius = (34.0 * board.k) as u8;
        if view.gate == Gate::Owner {
            painter.rect(
                button.rect,
                radius,
                BG,
                Stroke::new((3.0 * board.k).max(1.5), AMBER),
                StrokeKind::Inside,
            );
        } else {
            let ready = !(view.in_browser && view.gate == Gate::SignIn
                || view.gate == Gate::Open && view.state == Some(SignState::Loading));
            let fill = if ready {
                CORAL
            } else {
                CORAL.gamma_multiply(0.45)
            };
            halo(
                painter,
                &sk,
                button.rect,
                34.0,
                CORAL,
                26.0,
                if ready { 0.45 } else { 0.1 },
            );
            halo(
                painter,
                &sk,
                button.rect,
                34.0,
                CORAL,
                90.0,
                if ready { 0.07 } else { 0.0 },
            );
            let name = button.label.job.text.clone();
            let response = press(ui, button.rect, &name);
            let fill = if ready && response.hovered() {
                fill.lerp_to_gamma(Color32::WHITE, 0.12)
            } else {
                fill
            };
            painter.rect_filled(button.rect, radius, fill);
            if ready && response.clicked() {
                action = Some(Action::Press);
            }
        }
        draw(painter, &button.label);
    }
    if let Some(under) = &page.under {
        draw(painter, under);
    }
    if let Some(cancel) = &page.cancel {
        if link(ui, s, cancel, CYAN, "Cancel") {
            action = Some(Action::CancelSignIn);
        }
    }
    action
}

/// No button while it works: how long, and whether to start it after.
fn while_working(
    ui: &egui::Ui,
    painter: &Painter,
    s: &Stage,
    drawn: &Working,
    view: &View,
) -> Option<Action> {
    draw(painter, &drawn.big);
    draw(painter, &drawn.small);
    let response = ui
        .interact(
            drawn.hit,
            ui.scope_id().with("simple-start-after"),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::CheckBox,
            true,
            view.start_after,
            drawn.label.job.text.clone(),
        )
    });
    let track = drawn.track;
    let half = track.height() / 2.0;
    if view.start_after {
        halo(painter, s, track, 17.0, MINT, 16.0, 0.35);
    }
    painter.rect_filled(
        track,
        half as u8,
        if view.start_after { MINT } else { LINE },
    );
    let knob = if view.start_after {
        track.right() - half
    } else {
        track.left() + half
    };
    painter.circle_filled(
        pos2(knob, track.center().y),
        half * 0.76,
        Color32::from_rgb(0x06, 0x16, 0x2a),
    );
    draw(painter, &drawn.label);
    if response.has_focus() {
        painter.rect_stroke(drawn.hit, 8, Stroke::new(2.0, WHITE), StrokeKind::Outside);
    }
    response
        .clicked()
        .then_some(Action::StartAfter(!view.start_after))
}

/// The four places under the snow line.
fn pictures(ui: &egui::Ui, painter: &Painter, page: &Home) -> Option<Action> {
    let all = [
        Sticker::PlaceDepot,
        Sticker::Mailbox,
        Sticker::Spyglass,
        Sticker::IceWindow,
    ];
    let mut action = None;
    for picture in &page.pictures {
        let what = all[picture.n];
        let response = press(ui, picture.area, &picture.name.job.text);
        let lift = if response.hovered() || response.has_focus() {
            8.0 * page.stage.k
        } else {
            0.0
        };
        let size = vec2(picture.width, picture.width * what.size().y / what.size().x);
        let at = picture.foot - vec2(size.x / 2.0, size.y + lift);
        sticker::paint(painter, Rect::from_min_size(at, size), what);
        let color = if lift > 0.0 { CYAN } else { WHITE };
        let galley = painter.layout_job(picture.name.job.clone());
        painter.galley_with_override_text_color(picture.name.at, galley, color);
        if response.clicked() {
            action = Some(Action::Open(picture.n));
        }
    }
    action
}

/// Mr. Walrus's corner.
fn friend(ui: &egui::Ui, painter: &Painter, page: &Home, view: &View) -> Option<Action> {
    let (s, friend) = (&page.stage, &page.friend);
    let below = friend.walrus.foot - vec2(friend.walrus.width * 0.15, 30.0 * s.k);
    let (size, shade) = match view.walrus {
        Walrus::Offer { .. } => (vec2(1100.0, 330.0), 0.18),
        _ => (vec2(620.0, 200.0), 0.15),
    };
    pool(painter, below, size * s.k, CYAN.gamma_multiply(shade), 0.0);
    if let Some(block) = friend.ice {
        ice(painter, block);
    }
    walrus(painter, friend.walrus, view.moves);
    for line in [&friend.who, &friend.said, &friend.small]
        .into_iter()
        .flatten()
    {
        draw(painter, line);
    }
    match &view.walrus {
        Walrus::Greets | Walrus::Quiet => {
            link(ui, s, &friend.link, CYAN, words::WHO_IS_IT).then_some(Action::WhoIsIt)
        }
        Walrus::Away(name) => {
            link(ui, s, &friend.link, CYAN, &words::bring_back(name)).then_some(Action::BringBack)
        }
        Walrus::Offer { .. } => {
            let mut action = None;
            if let Some(crack) = &friend.crack {
                let response = press(ui, crack.rect, words::CRACK);
                halo(painter, s, crack.rect, 14.0, CYAN, 22.0, 0.3);
                let fill = if response.hovered() {
                    Color32::from_rgb(0x10, 0x1c, 0x3c)
                } else {
                    BG
                };
                painter.rect(
                    crack.rect,
                    (14.0 * s.k) as u8,
                    fill,
                    Stroke::new((3.0 * s.k).max(1.5), CYAN),
                    StrokeKind::Inside,
                );
                draw(painter, &crack.label);
                action = response.clicked().then_some(Action::Crack);
            }
            if link(ui, s, &friend.link, SOFT, words::NOT_NOW) {
                action = Some(Action::NotNow);
            }
            action
        }
    }
}
