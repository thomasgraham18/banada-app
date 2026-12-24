//! Mr. Walrus's table: the sign over it, the Walrus behind it, your buddy at
//! it, the seats still free and the chosen game dropped on the cloth. Drawn on
//! a board of 1290 by 940 units, which a tall page makes deeper.

use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::Fit,
    igloo_art, mono_bold, text, text_strong,
};
use eframe::egui::{
    self, vec2, Align, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};

use super::games::Picture;
use crate::shell::{buddy, games::at_the_table};

/// The board it is drawn on.
pub const WIDTH: f32 = 1290.0;
pub const HEIGHT: f32 = 940.0;
/// The most a tall page adds to that.
pub const DEEPEST: f32 = 460.0;
/// The cloth's radius on a board of that height, and where its top is.
const HALF: f32 = 160.0;
const TABLE_TOP: f32 = 565.0;

pub struct Scene<'a> {
    /// The game's name on the sign; none: the room's own.
    pub sign: Option<&'a str>,
    /// The game's colour and drawing.
    pub color: Color32,
    pub picture: Picture,
    pub dressed: Dressed,
    pub name: &'a str,
    /// How many may play; none: no other seats are shown.
    pub players: Option<(usize, usize)>,
    /// Seconds since the game was laid on the table.
    pub since: f64,
    pub moves: bool,
    /// Units the board is taller than the drawing's.
    pub deep: f32,
}

/// Where the dashed seats go, the middle of each, by how many there are. A
/// large table shows five: more would stand over the buddy.
fn seats(others: usize) -> &'static [(f32, f32)] {
    const ALL: [(f32, f32); 5] = [
        (376.0, 501.0),
        (914.0, 501.0),
        (1036.0, 521.0),
        (1146.0, 561.0),
        (1236.0, 621.0),
    ];
    match others {
        // Two play: the one other sits at the right.
        1 => &ALL[1..2],
        n => &ALL[..n.min(ALL.len())],
    }
}

pub fn draw(ui: &egui::Ui, fit: Fit, scene: &Scene) {
    let painter = ui.painter();
    let pink = kit::pal::cards();
    // A deeper board: those behind the table come down and grow, and the
    // cloth takes the rest.
    let head = scene.deep * 0.25;
    let half = HALF + (scene.deep - head) / 2.0;
    let middle = TABLE_TOP + head + half;
    // The lamp's light.
    let lamp = scene.deep / 2.0;
    kit::fit::pool(
        painter,
        fit.pos(645.0, 330.0 + lamp),
        fit.vec(600.0, 390.0 + lamp),
        pink.gamma_multiply(0.12 * kit::look().glow),
    );
    sign(painter, fit, scene);

    let still = at_the_table(ui, scene.moves);
    igloo_art::paint_walrus(
        painter,
        fit.pos(645.0, 625.0 + head),
        fit.len(405.0 + head / 2.0),
        igloo_art::Walrus::Calm,
        still,
    );
    // Alone, without its aura, looking at the table.
    let size = fit.len(330.0);
    let feet = buddy::standing(&scene.dressed, fit.pos(187.0, 690.0 + head), size);
    art::paint_buddy(painter, &scene.dressed, feet, size, still);

    let others = scene.players.map_or(0, |p| p.1.saturating_sub(1));
    for &(x, y) in seats(others) {
        seat(painter, fit, fit.pos(x, y + head));
    }
    cloth(painter, fit, scene.color, middle, half);

    let grown = 1.0 + scene.deep / 900.0;
    let art = Rect::from_center_size(fit.pos(645.0, middle - 27.0), fit.vec(340.0, 215.0) * grown);
    let drop = fit.len(drop(scene.since, scene.moves));
    (scene.picture)(painter, art.translate(vec2(0.0, drop)), scene.color);

    let words = |x: f32, width: f32, name: &str, under: &str, color: Color32| {
        fit.words(
            painter,
            x,
            middle - 21.0,
            Align::Center,
            text_strong,
            25.0,
            0.0,
            kit::pal::text(),
            width,
            name,
        );
        fit.words(
            painter,
            x,
            middle + 11.0,
            Align::Center,
            mono_bold,
            16.0,
            0.16,
            color,
            width,
            &under.to_uppercase(),
        );
    };
    words(220.0, 200.0, scene.name, "You", kit::accent());
    if let Some((least, most)) = scene.players {
        // Drawn small, the cloth has no room for the last word.
        let mut players = players_words((least, most));
        if fit.len(330.0) < 125.0 && least < most {
            players = players.replace(" players", "");
        }
        words(
            1045.0,
            330.0,
            &format!("{} free", kit::plural(others, "seat")),
            &players,
            kit::pal::muted(),
        );
    }
}

/// "2 to 6 players".
pub fn players_words((least, most): (usize, usize)) -> String {
    if least >= most {
        format!("{most} players")
    } else {
        format!("{least} to {most} players")
    }
}

/// The neon sign, hung over the table: the game's name in its colour.
fn sign(painter: &Painter, fit: Fit, scene: &Scene) {
    let color = if scene.sign.is_some() {
        scene.color
    } else {
        kit::pal::cards()
    };
    for x in [330.0, 960.0] {
        painter.line_segment(
            [fit.pos(x, 0.0), fit.pos(x, 44.0)],
            Stroke::new(fit.len(3.0).max(1.0), kit::look().line),
        );
    }
    let plate = fit.rect(195.0, 44.0, 900.0, 170.0);
    painter.rect_filled(plate, fit.len(34.0), kit::look().ground);
    fit.card(painter, plate, 34.0, 3.5, color, 1.0);
    painter.rect_stroke(
        fit.rect(207.0, 56.0, 876.0, 146.0),
        fit.len(25.0),
        Stroke::new(fit.len(2.0).max(1.0), color.gamma_multiply(0.35)),
        StrokeKind::Inside,
    );
    match scene.sign {
        Some(name) => fit.title_in(
            painter,
            645.0,
            131.0,
            Align::Center,
            100.0,
            830.0,
            (Color32::WHITE.lerp_to_gamma(color, 0.55), color),
            name,
        ),
        None => fit.title(
            painter,
            645.0,
            131.0,
            Align::Center,
            88.0,
            850.0,
            "Mr. Walrus\u{2019}s game room",
        ),
    };
}

/// A free chair: a dashed ring with a plus.
fn seat(painter: &Painter, fit: Fit, at: Pos2) {
    painter.circle_filled(at, fit.len(46.0), kit::look().ground);
    let ring = ellipse(at, Vec2::splat(fit.len(45.0)));
    let line = Stroke::new(fit.len(2.5).max(1.0), kit::look().line);
    painter.extend(Shape::dashed_line(&ring, line, fit.len(10.0), fit.len(8.0)));
    let galley = painter.layout_no_wrap("+".to_owned(), fit.font(text, 48.0), kit::pal::muted());
    painter.galley(at - galley.size() / 2.0, galley, kit::pal::muted());
}

/// The points of an ellipse, closed.
fn ellipse(center: Pos2, radius: Vec2) -> Vec<Pos2> {
    const AROUND: usize = 96;
    (0..=AROUND)
        .map(|i| {
            let angle = i as f32 / AROUND as f32 * std::f32::consts::TAU;
            center + vec2(angle.cos() * radius.x, angle.sin() * radius.y)
        })
        .collect()
}

/// A line that shines.
fn neon(painter: &Painter, fit: Fit, points: Vec<Pos2>, width: f32, color: Color32) {
    let strength = kit::look().glow;
    for (extra, alpha) in [(22.0, 0.05), (14.0, 0.09), (8.0, 0.16), (4.0, 0.22)] {
        painter.add(Shape::line(
            points.clone(),
            Stroke::new(
                fit.len(width + extra),
                color.gamma_multiply(alpha * strength),
            ),
        ));
    }
    painter.add(Shape::line(
        points,
        Stroke::new(fit.len(width).max(1.0), color),
    ));
}

/// The table: its side, and its cloth lit in the game's colour, its middle at
/// `middle` and `half` as deep.
fn cloth(painter: &Painter, fit: Fit, color: Color32, middle: f32, half: f32) {
    let ground = kit::look().ground;
    let rim = color.lerp_to_gamma(kit::pal::violet().lerp_to_gamma(kit::pal::run(), 0.5), 0.5);
    let dark = ground.lerp_to_gamma(rim, 0.06);
    // The side hangs below the front half: heights from the cloth's middle.
    let at = |x: f32, down: f32| fit.pos(x, middle + down * half / HALF);
    let bezier = |p: [(f32, f32); 4]| {
        (0..=32).map(move |i| {
            let t = i as f32 / 32.0;
            let u = 1.0 - t;
            let along = |f: fn(&(f32, f32)) -> f32| {
                u * u * u * f(&p[0])
                    + 3.0 * u * u * t * f(&p[1])
                    + 3.0 * u * t * t * f(&p[2])
                    + t * t * t * f(&p[3])
            };
            at(along(|p| p.0), along(|p| p.1))
        })
    };
    let mut side = vec![at(45.0, 0.0)];
    side.extend(bezier([
        (45.0, 20.0),
        (45.0, 120.0),
        (315.0, 205.0),
        (645.0, 200.0),
    ]));
    side.extend(bezier([
        (645.0, 200.0),
        (975.0, 195.0),
        (1245.0, 120.0),
        (1245.0, 20.0),
    ]));
    side.push(at(1245.0, 0.0));
    painter.add(Shape::convex_polygon(side.clone(), dark, Stroke::NONE));
    neon(painter, fit, side, 3.0, rim);

    // The cloth, lighter towards the back of its middle.
    let (center, radius) = (fit.pos(645.0, middle), fit.vec(600.0, half));
    let lit = ground.lerp_to_gamma(color, 0.17);
    let edge = ground.lerp_to_gamma(color, 0.04);
    let ring = ellipse(center, radius);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center - vec2(0.0, radius.y * 0.3), lit);
    ring.iter().for_each(|p| mesh.colored_vertex(*p, edge));
    for i in 1..ring.len() as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(Shape::mesh(mesh));
    neon(painter, fit, ring, 4.0, color);
    painter.add(Shape::line(
        ellipse(center, fit.vec(545.0, half - 25.0)),
        Stroke::new(fit.len(2.0).max(1.0), color.gamma_multiply(0.35)),
    ));
}

/// How long a game takes to land.
const DROP: f64 = 0.5;

/// How far over its place a game laid down `since` seconds ago still is, in
/// units: it falls, and bounces once.
fn drop(since: f64, moves: bool) -> f32 {
    let t = (since / DROP) as f32;
    match () {
        _ if !moves || t >= 1.0 => 0.0,
        _ if t < 0.65 => -130.0 * (1.0 - (t / 0.65).powi(2)),
        _ => -18.0 * ((t - 0.65) / 0.35 * std::f32::consts::PI).sin(),
    }
}

/// Is it still on its way?
pub fn dropping(since: f64, moves: bool) -> bool {
    moves && since < DROP
}
