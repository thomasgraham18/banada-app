//! The simple Banada's one screen, painted as `layout` says: the words and
//! the buttons at the side of the little world (`world`).

use crate::services::voices;
use banada_ui as kit;
use eframe::egui::{
    self,
    epaint::{Mesh, Shadow},
    pos2,
    text::LayoutJob,
    vec2, Align2, Color32, CursorIcon, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Vec2,
};

use super::{
    layout::{self, Button, Figure, Home, Line, Link, Stage, Tool, Word, Working, KEY_EDGE},
    vox::Rng,
    words,
    world::{Wanted, World},
    Gate,
};
use crate::{
    features::SignState,
    shell::games::{Key, Lit},
};

pub use super::vox::{AMBER, CYAN, LINE, MINT, VIOLET, WARM};
pub const BG: Color32 = Color32::from_rgb(0x07, 0x0b, 0x1f);
pub const CORAL: Color32 = Color32::from_rgb(0xff, 0x8a, 0x7a);
/// The edge under the big button, and both when it can't be pressed.
const CORAL_EDGE: Color32 = Color32::from_rgb(0xa9, 0x4d, 0x4d);
const DULL: Color32 = Color32::from_rgb(0xa5, 0x5f, 0x58);
const DULL_EDGE: Color32 = Color32::from_rgb(0x6d, 0x34, 0x34);
pub const WHITE: Color32 = Color32::from_rgb(0xf3, 0xf5, 0xff);
pub const TEXT: Color32 = Color32::from_rgb(0xdf, 0xe8, 0xff);
pub const SOFT: Color32 = Color32::from_rgb(0xb6, 0xc0, 0xea);
pub const INK: Color32 = BG;
/// A key's cap, at rest and under the pointer.
const CAP: [Color32; 2] = [Color32::from_rgb(0x0a, 0x11, 0x30), Color32::from_rgb(0x12, 0x1d, 0x44)];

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

/// Mr. Walrus, sitting on `figure`'s foot, about its width with his flippers.
pub fn walrus(painter: &Painter, figure: Figure, moves: bool) {
    let time = painter.ctx().input(|i| i.time);
    let watched = moves && kit::smooth::watched(painter.ctx());
    let width = figure.width;
    kit::igloo_art::paint_host(painter, "idle", if watched { time } else { 0.0 }, watched, figure.foot - vec2(width * 0.009, width * 0.07), width / 29.7);
    if watched {
        kit::smooth::next(painter.ctx());
    }
}

pub fn draw(painter: &Painter, line: &Line) {
    draw_at(painter, line, Vec2::ZERO);
}

/// The same, moved with the key it is on.
fn draw_at(painter: &Painter, line: &Line, by: Vec2) {
    let galley = painter.layout_job(line.job.clone());
    painter.galley(line.at + by, galley, WHITE);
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

pub fn show(ui: &mut egui::Ui, view: &View, world: &mut World) -> Shown {
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let painter = ui.painter_at(rect);
    let measure = |job: LayoutJob| painter.layout_job(job).size();
    let page = layout::home(rect, view, &measure);
    painter.rect_filled(rect, 0, BG);
    sky(&painter, rect, &page);
    let share = layout::working(view).unwrap_or(1.0);
    world.show(ui, &painter, page.fit, &Wanted { share, ice: page.ice.is_some(), moves: view.moves });

    script(&painter, &page.logo, "Banada");
    script(&painter, &page.word, "Minecraft");
    let mut action = main(ui, &painter, &page, view);
    for tool in &page.tools {
        if place(ui, &painter, &page.stage, tool) {
            action = Some(Action::Open(tool.n));
        }
    }
    if quiet(ui, &painter, &page.stage, &page.settings, "Settings", 13.0, CYAN).clicked() {
        action = Some(Action::Settings);
    }
    let help = quiet(ui, &painter, &page.stage, &page.help, "Request help", 13.0, CYAN);
    action = friend(ui, &painter, &page, view).or(action);
    if matches!(action, Some(Action::WhoIsIt)) {
        world.act("nod", ui.input(|i| i.time));
    }
    Shown { action, help }
}

/// Small square stars, none of them behind words.
fn sky(painter: &Painter, rect: Rect, page: &Home) {
    let written = [Some(page.logo.rect), Some(page.word.rect), Some(page.settings.rect.union(page.help.rect)), page.button.as_ref().map(|b| b.rect), page.under.as_ref().map(|u| u.rect), page.working.as_ref().map(|w| w.rect), page.friend.words()];
    let mut dice = Rng(4);
    let mut mesh = Mesh::default();
    for _ in 0..(rect.width() * rect.height() / 16000.0) as usize {
        let at = rect.min + vec2(dice.next() * rect.width(), dice.next() * rect.height() * 0.62).floor();
        let size = if dice.next() < 0.13 { 3.0 } else { 2.0 };
        let strength = 0.14 + 0.42 * dice.next();
        if !written.iter().flatten().any(|r| r.expand2(vec2(90.0, 20.0)).contains(at)) {
            mesh.add_colored_rect(Rect::from_min_size(at, Vec2::splat(size)), Color32::from_rgb(200, 215, 255).gamma_multiply(strength));
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// A name in script.
pub fn script(painter: &Painter, word: &Word, words: &str) {
    painter.text(word.at, Align2::CENTER_CENTER, words, kit::script(word.size), WARM);
}

/// The big button and the line under it, or how the download goes.
fn main(ui: &egui::Ui, painter: &Painter, page: &Home, view: &View) -> Option<Action> {
    let s = &page.stage;
    if let Some(drawn) = &page.working {
        return while_working(ui, painter, s, drawn, view);
    }
    let mut action = None;
    if let Some(button) = &page.button {
        if view.gate == Gate::Owner {
            painter.rect(button.rect, 18.0 * s.k, CAP[0], Stroke::new((2.0 * s.k).max(1.5), AMBER), StrokeKind::Inside);
            draw(painter, &button.label);
        } else {
            let ready = !(view.in_browser && view.gate == Gate::SignIn || view.gate == Gate::Open && view.state == Some(SignState::Loading));
            if go(ui, painter, s, button, ready) {
                action = Some(Action::Press);
            }
        }
    }
    if let Some(under) = &page.under {
        draw(painter, under);
    }
    if let Some(cancel) = &page.cancel {
        if link(ui, painter, cancel, CYAN, "Cancel") {
            action = Some(Action::CancelSignIn);
        }
    }
    action
}

/// The page's one filled button: coral on a darker edge, which it sinks onto.
pub fn go(ui: &egui::Ui, painter: &Painter, s: &Stage, button: &Button, ready: bool) -> bool {
    let response = press(ui, button.rect, &button.label.job.text);
    let sunk = if ready { kit::feel::press(ui, &response).clamp(-0.3, 1.0) } else { 0.0 };
    let (edge, round) = (8.0 * s.k, 18.0 * s.k);
    let cap = button.rect.translate(vec2(0.0, edge * sunk));
    if ready {
        let glow = Shadow { offset: [0, 0], blur: (34.0 * s.k) as u8, spread: 0, color: Color32::from_rgb(0xff, 0x6a, 0x5c).gamma_multiply(0.4 * (1.0 - sunk.max(0.0))) };
        painter.add(glow.as_shape(cap, round));
    }
    let under = Rect::from_min_max(cap.min, pos2(cap.max.x, button.rect.bottom() + edge));
    painter.rect_filled(under, round, if ready { CORAL_EDGE } else { DULL_EDGE });
    let fill = if ready { CORAL } else { DULL };
    painter.rect_filled(cap, round, if ready && response.hovered() { fill.lerp_to_gamma(Color32::WHITE, 0.12) } else { fill });
    draw_at(painter, &button.label, vec2(0.0, edge * sunk));
    ready && response.clicked()
}

/// A dark key on an edge of its colour.
pub fn key(ui: &egui::Ui, painter: &Painter, s: &Stage, button: &Button, color: Color32, name: &str) -> bool {
    let response = press(ui, button.rect, name);
    let key = Key { rect: button.rect, round: 15.0 * s.k, depth: KEY_EDGE * s.k, edge: (2.0 * s.k).max(1.5), color, lit: Lit::None, enabled: true, dead: None, fill: CAP };
    let cap = key.paint(ui, s.k, &response, response.id);
    draw_at(painter, &button.label, cap.min - button.rect.min);
    response.clicked()
}

/// Everything else that is pressed: a thin line that takes its colour under
/// the pointer.
fn quiet(ui: &egui::Ui, painter: &Painter, s: &Stage, button: &Button, name: &str, round: f32, color: Color32) -> Response {
    let response = press(ui, button.rect, name);
    let hot = response.hovered();
    let down = vec2(0.0, if response.is_pointer_button_down_on() { 2.0 } else { 0.0 });
    let edge = Stroke::new(1.0, if hot { color } else { LINE });
    painter.rect(button.rect.translate(down), round * s.k, BG.gamma_multiply(0.8), edge, StrokeKind::Inside);
    let galley = painter.layout_job(button.label.job.clone());
    let shape = egui::epaint::TextShape::new(button.label.at + down, galley, TEXT);
    painter.add(if hot { shape.with_override_text_color(color) } else { shape });
    response
}

/// The four places' pictures, in lines on a square of 30.
type Lines = &'static [(&'static [(f32, f32)], bool)];
const PLACES: [(Color32, Lines); 4] = [
    (AMBER, &[(&[(4.0, 9.0), (15.0, 4.0), (26.0, 9.0), (26.0, 21.0), (15.0, 26.0), (4.0, 21.0)], true), (&[(4.0, 9.0), (15.0, 14.0), (26.0, 9.0)], false), (&[(15.0, 14.0), (15.0, 26.0)], false)]),
    (VIOLET, &[(&[(4.0, 8.0), (26.0, 8.0), (26.0, 24.0), (4.0, 24.0)], true), (&[(4.0, 8.0), (15.0, 17.0), (26.0, 8.0)], false)]),
    (CYAN, &[(&[(4.0, 5.0), (26.0, 5.0), (26.0, 20.0), (4.0, 20.0)], true), (&[(15.0, 20.0), (15.0, 25.0)], false), (&[(9.0, 25.5), (21.0, 25.5)], false)]),
    (
        MINT,
        &[
            (&[(4.0, 6.0), (26.0, 6.0), (26.0, 24.0), (4.0, 24.0)], true),
            (&[(4.0, 11.0), (26.0, 11.0)], false),
            (&[(9.0, 6.0), (12.0, 11.0)], false),
            (&[(16.0, 6.0), (19.0, 11.0)], false),
            (&[(12.5, 14.5), (18.0, 17.5), (12.5, 20.5)], true),
        ],
    ),
];

/// One of the four other places.
fn place(ui: &egui::Ui, painter: &Painter, s: &Stage, tool: &Tool) -> bool {
    let (color, lines) = PLACES[tool.n];
    let response = quiet(ui, painter, s, &tool.button, &tool.button.label.job.text, 15.0, color);
    let unit = tool.icon.width() / 30.0;
    let down = if response.is_pointer_button_down_on() { 2.0 } else { 0.0 };
    let stroke = Stroke::new((1.8 * unit).max(1.2), color);
    for (points, closed) in lines {
        let points = points.iter().map(|(x, y)| tool.icon.min + vec2(*x, *y) * unit + vec2(0.0, down)).collect();
        painter.add(if *closed { Shape::closed_line(points, stroke) } else { Shape::line(points, stroke) });
    }
    response.clicked()
}

/// No button while it works: how long, and whether to start it after.
fn while_working(ui: &egui::Ui, painter: &Painter, s: &Stage, drawn: &Working, view: &View) -> Option<Action> {
    draw(painter, &drawn.big);
    draw(painter, &drawn.small);
    let response = ui.interact(drawn.hit, ui.scope_id().with("simple-start-after"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, view.start_after, drawn.label.job.text.clone()));
    let on = ui.ctx().animate_bool_with_time(response.id, view.start_after, 0.12);
    let track = drawn.track;
    let color = LINE.lerp_to_gamma(MINT, on);
    let round = track.height() * 0.3;
    painter.rect(track, round, CAP[0].lerp_to_gamma(Color32::from_rgb(0x0f, 0x2f, 0x3a), on), Stroke::new((2.0 * s.k).max(1.5), color), StrokeKind::Inside);
    let inside = track.shrink(track.height() * 0.2);
    let x = egui::lerp(inside.left()..=inside.right() - inside.height(), on);
    painter.rect_filled(Rect::from_min_size(pos2(x, inside.top()), Vec2::splat(inside.height())), round * 0.5, color);
    draw(painter, &drawn.label);
    if response.has_focus() {
        painter.rect_stroke(drawn.hit.expand(4.0), 8, Stroke::new(2.0, WHITE), StrokeKind::Outside);
    }
    response.clicked().then_some(Action::StartAfter(!view.start_after))
}

/// An underlined link.
fn link(ui: &egui::Ui, painter: &Painter, link: &Link, color: Color32, name: &str) -> bool {
    let response = press(ui, link.hit, name);
    draw(painter, &link.label);
    let rect = link.label.rect;
    // A grey one shows its line only under the pointer.
    let line = if response.hovered() { color } else { color.gamma_multiply(if color == SOFT { 0.0 } else { 0.47 }) };
    painter.hline(rect.x_range(), rect.bottom() + 1.0, Stroke::new(1.0, line));
    response.clicked()
}

/// Mr. Walrus's words, and the way to the ice.
fn friend(ui: &egui::Ui, painter: &Painter, page: &Home, view: &View) -> Option<Action> {
    let friend = &page.friend;
    for line in [&friend.who, &friend.said, &friend.small].into_iter().flatten() {
        draw(painter, line);
    }
    let heard: Option<&'static [&'static str]> = match &view.walrus {
        Walrus::Greets => Some(&["12"]),
        Walrus::Offer { said, .. } if said == words::PRESSED => Some(&["13"]),
        Walrus::Offer { .. } => Some(&["16"]),
        _ => None,
    };
    if let Some(line) = heard {
        voices::tag(voices::TOUR, &format!("{line:?}"), voices::Line::Said(line), ui.input(|i| i.time));
    }
    match &view.walrus {
        Walrus::Greets | Walrus::Quiet => link(ui, painter, &friend.link, CYAN, words::WHO_IS_IT).then_some(Action::WhoIsIt),
        Walrus::Away(name) => link(ui, painter, &friend.link, CYAN, &words::bring_back(name)).then_some(Action::BringBack),
        Walrus::Offer { .. } => {
            let mut action = None;
            if let Some(crack) = &friend.crack {
                action = key(ui, painter, &page.stage, crack, CYAN, words::CRACK).then_some(Action::Crack);
            }
            if link(ui, painter, &friend.link, SOFT, words::NOT_NOW) {
                action = Some(Action::NotNow);
            }
            action
        }
    }
}
