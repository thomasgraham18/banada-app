//! Pages drawn in "drawing units": the approved drawings are laid out on a
//! large sheet and the whole page is multiplied by one scale, so it keeps its
//! proportions from the smallest window to an ultrawide. `Fit` turns units
//! into points and holds the painters those pages share. Sizes, spacing and
//! colours are the drawings' own (CSS px are egui points at a scale of 1).
//!
//! Positions given to the painters are units from `Fit::origin`; text is
//! placed by the middle of its line.

use std::sync::Arc;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CursorIcon, FontId, Galley, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};

use crate::{
    look, mono_bold, pal, script, spaced_job,
    sticker::{self, Sticker},
    text, text_medium, text_strong, PAGE_MARGIN_TOP, TITLE_BAR_HEIGHT,
};

/// The sheet the full arrangement is drawn on.
pub const SHEET: Vec2 = Vec2::new(2150.0, 1404.0);
/// The largest the full arrangement is drawn.
pub const MOST: f32 = 1.3;
/// Below this the small arrangement is used.
pub const LEAST_FULL: f32 = 0.58;
/// The small arrangement's scale.
pub const SMALL: f32 = 0.74;
/// From this width in units the full arrangement has its wide form.
pub const BIG: f32 = 2600.0;

/// Which arrangement of a page to draw.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arrangement {
    /// The whole page at once. `big`: the ultrawide form, else the 1920 one.
    Full { big: bool },
    /// One column or two, which scrolls.
    Small,
}

/// A page's sheet: its scale, its arrangement, and its size in units.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub fit: Fit,
    pub arrangement: Arrangement,
    /// The width there is, and the window's height under the page's top.
    pub size: Vec2,
}

/// Units to points: `origin` is the unit (0, 0), `k` the scale.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fit {
    pub origin: Pos2,
    pub k: f32,
}

/// The scale and arrangement for `content`: the width right of the sidebar
/// less the page's margins, by the window's height under its title bar.
pub fn choose(content: Vec2) -> (f32, Arrangement) {
    let k = (content.y / SHEET.y).min(content.x / SHEET.x).min(MOST);
    if k >= LEAST_FULL {
        (k, Arrangement::Full { big: content.x / k > BIG })
    } else {
        (SMALL, Arrangement::Small)
    }
}

/// The scale for a page as wide as what is left in `ui`.
fn window_scale(ui: &egui::Ui) -> (f32, Arrangement, Vec2) {
    let content = vec2(ui.available_width(), ui.ctx().content_rect().height() - TITLE_BAR_HEIGHT);
    let (k, arrangement) = choose(content);
    (k, arrangement, content)
}

impl Fit {
    pub fn new(origin: Pos2, k: f32) -> Fit {
        Fit { origin, k }
    }

    /// The sheet for the page that starts at `ui`'s cursor (inside the page's
    /// margins, as `page_scroll` leaves it).
    pub fn page(ui: &egui::Ui) -> Sheet {
        let (k, arrangement, content) = window_scale(ui);
        let size = vec2(content.x, content.y - PAGE_MARGIN_TOP) / k;
        Sheet { fit: Fit::new(ui.cursor().min, k), arrangement, size }
    }

    /// The same scale, with unit (0, 0) somewhere else (units).
    pub fn at(self, x: f32, y: f32) -> Fit {
        Fit::new(self.pos(x, y), self.k)
    }

    pub fn pos(self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.k
    }

    pub fn len(self, units: f32) -> f32 {
        units * self.k
    }

    pub fn vec(self, w: f32, h: f32) -> Vec2 {
        vec2(w, h) * self.k
    }

    pub fn rect(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.pos(x, y), self.vec(w, h))
    }

    /// A font size in points for one in units, to the half point.
    pub fn size(self, units: f32) -> f32 {
        ((units * self.k * 2.0).round() / 2.0).max(1.0)
    }

    /// `of` (`text`, `mono_bold`, `script`...) at `units`.
    pub fn font(self, of: fn(f32) -> FontId, units: f32) -> FontId {
        of(self.size(units))
    }

    fn galley(self, painter: &Painter, font: FontId, spacing: f32, color: Color32, words: &str) -> Arc<Galley> {
        painter.layout_job(spaced_job(words, font, color, spacing))
    }

    /// One line of words, `spacing` in em between letters, with its middle at
    /// `y` and `x` its left, middle or right by `align`. Shrinks to `most`
    /// units wide. Returns where it went, in points.
    #[allow(clippy::too_many_arguments)]
    pub fn words(self, painter: &Painter, x: f32, y: f32, align: Align, of: fn(f32) -> FontId, units: f32, spacing: f32, color: Color32, most: f32, words: &str) -> Rect {
        let mut galley = self.galley(painter, self.font(of, units), spacing, color, words);
        let room = self.len(most);
        if galley.size().x > room && room > 0.0 {
            let smaller = (self.size(units) * room / galley.size().x * 2.0).floor() / 2.0;
            galley = self.galley(painter, of(smaller.max(1.0)), spacing, color, words);
        }
        let rect = Align2([align, Align::Center]).anchor_size(self.pos(x, y), galley.size());
        painter.galley(rect.min, galley, color);
        rect
    }

    /// Plain words: `words` with no spacing and no limit.
    #[allow(clippy::too_many_arguments)]
    pub fn text(self, painter: &Painter, x: f32, y: f32, align: Align, of: fn(f32) -> FontId, units: f32, color: Color32, words: &str) -> Rect {
        self.words(painter, x, y, align, of, units, 0.0, color, f32::INFINITY, words)
    }

    /// The small spaced mono label in capitals, 16 units in the drawings.
    #[allow(clippy::too_many_arguments)]
    pub fn label(self, painter: &Painter, x: f32, y: f32, align: Align, units: f32, color: Color32, words: &str) -> Rect {
        self.words(painter, x, y, align, mono_bold, units, 0.16, color, f32::INFINITY, &words.to_uppercase())
    }

    /// A title in the neon script, warm white with a coral glow, at most
    /// `most` units wide.
    #[allow(clippy::too_many_arguments)]
    pub fn title(self, painter: &Painter, x: f32, y: f32, align: Align, units: f32, most: f32, words: &str) -> Rect {
        let lay = |size: f32| painter.layout_no_wrap(words.to_owned(), script(size), pal::warm_white());
        let mut galley = lay(self.size(units));
        let room = self.len(most);
        if galley.size().x > room && room > 0.0 {
            galley = lay((self.size(units) * room / galley.size().x).floor().max(1.0));
        }
        let rect = Align2([align, Align::Center]).anchor_size(self.pos(x, y), galley.size());
        crate::paint::glow_galley(painter, rect.min, &galley, pal::coral_glow());
        painter.galley(rect.min, galley, pal::warm_white());
        rect
    }

    /// A glowing neon line from `x0` to `x1`, its top at `y`, `thick` units
    /// (3 in the drawings).
    pub fn neon_line(self, painter: &Painter, x0: f32, x1: f32, y: f32, thick: f32, color: Color32) {
        let rect = self.rect(x0, y, x1 - x0, thick);
        let radius = rect.height() / 2.0;
        let strength = look().glow;
        soft(painter, rect, radius, color.gamma_multiply(0.75 * strength), self.len(30.0), false);
        soft(painter, rect, radius, color.gamma_multiply(0.9 * strength), self.len(12.0), false);
        painter.rect_filled(rect, radius, color);
    }

    /// An outlined card with round corners. `glow`: how strongly it shines
    /// out and in (0: a plain line, 1: the drawings' selected card).
    pub fn card(self, painter: &Painter, rect: Rect, radius: f32, border: f32, color: Color32, glow: f32) {
        let radius = self.len(radius);
        let glow = glow * look().glow;
        if glow > 0.0 {
            soft(painter, rect, radius, color.gamma_multiply(0.55 * glow), self.len(22.0), false);
            soft(painter, rect, radius, color.gamma_multiply(0.22 * glow), self.len(18.0), true);
        }
        painter.rect_stroke(rect, radius, Stroke::new(self.len(border).max(1.0), color), StrokeKind::Inside);
    }

    /// A thin progress line `frac` full, its filled part glowing.
    pub fn progress(self, painter: &Painter, rect: Rect, frac: f32, color: Color32) {
        let radius = rect.height() / 2.0;
        painter.rect_filled(rect, radius, look().track);
        let full = rect.width() * frac.clamp(0.0, 1.0);
        if full > 0.0 {
            let done = Rect::from_min_size(rect.min, vec2(full, rect.height()));
            soft(painter, done, radius, color.gamma_multiply(0.8 * look().glow), self.len(12.0), false);
            painter.rect_filled(done, radius, color);
        }
    }

    /// The tabs: one outlined strip in `rect`, the chosen one filled in the
    /// accent. Each gets an equal share unless its word needs more. `names`
    /// are the accessible names; they show in capitals. Returns the one
    /// clicked.
    pub fn segmented(self, ui: &mut egui::Ui, rect: Rect, names: &[&str], chosen: usize) -> Option<usize> {
        let font = self.font(mono_bold, 16.0);
        let pad = self.len(6.0);
        let galleys: Vec<_> = names.iter().map(|n| self.galley(ui.painter(), font.clone(), 0.12, pal::muted(), &n.to_uppercase())).collect();
        let widths = shares(rect.width(), &galleys.iter().map(|g| g.size().x + 2.0 * pad).collect::<Vec<_>>());
        let radius = self.len(14.0);
        ui.painter().rect_stroke(rect, radius, Stroke::new(self.len(1.5).max(1.0), look().line), StrokeKind::Inside);
        let mut clicked = None;
        let mut x = rect.left();
        for (i, (galley, wide)) in galleys.into_iter().zip(widths).enumerate() {
            let side = Rect::from_min_size(pos2(x, rect.top()), vec2(wide, rect.height()));
            x += wide;
            let response = ui.interact(side, ui.scope_id().with(("fit-tab", names[i])), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == chosen, names[i]));
            let painter = ui.painter();
            let color = if i == chosen {
                let accent = crate::accent();
                soft(painter, side, radius, accent.gamma_multiply(0.53 * look().glow), self.len(18.0), false);
                painter.rect_filled(side, self.len(12.0), accent);
                pal::on_fill()
            } else {
                if response.hovered() {
                    painter.rect_filled(side, self.len(12.0), crate::accent().gamma_multiply(0.08));
                }
                pal::muted()
            };
            painter.galley_with_override_text_color(side.center() - galley.size() / 2.0, galley, color);
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && i != chosen {
                clicked = Some(i);
            }
        }
        clicked
    }

    /// A button filling `rect`.
    pub fn button(self, ui: &mut egui::Ui, rect: Rect, button: &Button) -> Response {
        let enabled = button.enabled && ui.is_enabled();
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let response = ui.interact(rect, ui.scope_id().with(("fit-button", button.name)), sense);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, button.name));
        let hot = enabled && response.hovered();
        let alpha = if enabled { 1.0 } else { 0.4 };
        let painter = ui.painter();
        let radius = self.len(button.radius);
        let shine = look().glow * alpha;
        let ink = match button.kind {
            Kind::Lit => {
                let coral = pal::coral();
                soft(painter, rect, radius, coral.gamma_multiply(if hot { 0.8 } else { 0.53 } * shine), self.len(22.0), false);
                painter.rect_filled(rect, radius, coral.gamma_multiply(alpha));
                pal::on_fill()
            }
            Kind::Outline(color) | Kind::Quiet(color) => {
                let quiet = matches!(button.kind, Kind::Quiet(_));
                let line = if quiet && !hot { look().line } else { color };
                if button.glow || hot {
                    soft(painter, rect, radius, color.gamma_multiply(0.45 * shine), self.len(22.0), false);
                }
                painter.rect_filled(rect, radius, look().ground);
                painter.rect_stroke(rect, radius, Stroke::new(self.len(button.border).max(1.0), line.gamma_multiply(alpha)), StrokeKind::Inside);
                color.gamma_multiply(alpha)
            }
        };

        // The words and pictures in a row, over the small line if there is one.
        let gap = self.len(button.gap);
        let lay = |shrink: f32| {
            let font = mono_bold((self.size(button.size) * shrink * 2.0).floor() / 2.0);
            let parts: Vec<(Option<Arc<Galley>>, Vec2)> = button
                .parts
                .iter()
                .map(|part| match part {
                    Part::Words(words) => {
                        let galley = self.galley(painter, font.clone(), button.spacing, ink, &words.to_uppercase());
                        let size = galley.size();
                        (Some(galley), size)
                    }
                    Part::Picture(what, tall) => (None, what.size() * (self.len(*tall) * shrink / what.size().y)),
                })
                .collect();
            let wide = parts.iter().map(|p| p.1.x).sum::<f32>() + gap * shrink * (parts.len().max(1) - 1) as f32;
            (parts, wide)
        };
        let room = rect.width() - self.len(16.0);
        let (mut parts, mut wide) = lay(1.0);
        let mut shrunk = 1.0;
        if wide > room && wide > 0.0 {
            shrunk = (room / wide).max(0.3);
            (parts, wide) = lay(shrunk);
        }
        let under = button.under.as_ref().map(|under| {
            let (words, font, color) = match under {
                Under::Words(w) => (w, self.font(text_medium, 16.0), if button.kind == Kind::Lit { ink } else { pal::muted() }),
                Under::Figures(w) => (w, self.font(mono_bold, 14.5), pal::muted()),
            };
            let font = FontId::new(font.size.max(9.0), font.family);
            let color = if button.kind == Kind::Lit { color } else { color.gamma_multiply(alpha) };
            let galley = self.galley(painter, font.clone(), 0.0, color, words);
            if galley.size().x > room {
                let smaller = FontId::new(((font.size * room / galley.size().x * 2.0).floor() / 2.0).max(9.0), font.family);
                (self.galley(painter, smaller, 0.0, color, words), color)
            } else {
                (galley, color)
            }
        });
        let tall = parts.iter().map(|p| p.1.y).fold(0.0, f32::max);
        let below = under.as_ref().map_or(0.0, |(g, _)| g.size().y + self.len(4.0));
        let top = rect.center().y - (tall + below) / 2.0;
        let mut x = rect.center().x - wide / 2.0;
        for ((galley, size), part) in parts.into_iter().zip(button.parts) {
            let middle = top + tall / 2.0;
            let at = Rect::from_min_size(pos2(x, middle - size.y / 2.0), size);
            match (galley, part) {
                (Some(galley), _) => {
                    painter.galley(at.min, galley, ink);
                }
                (None, Part::Picture(what, _)) => {
                    sticker::paint_in(painter, at, *what, crate::sprite::Pose { alpha, ..Default::default() });
                }
                _ => {}
            }
            x += size.x + gap * shrunk;
        }
        if let Some((galley, color)) = under {
            painter.galley(pos2(rect.center().x - galley.size().x / 2.0, top + tall + self.len(4.0)), galley, color);
        }
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }

    /// Things standing on a lit line, each in an equal share of the width: the
    /// line is `picture` units under `y`, the names under it. Returns each
    /// one's place, for hover and clicks (name the widgets yourself with
    /// `Response::widget_info` if a click does something).
    #[allow(clippy::too_many_arguments)]
    pub fn shelf(self, ui: &mut egui::Ui, x: f32, y: f32, width: f32, picture: f32, color: Color32, things: &[Shelved]) -> Vec<Response> {
        let painter = ui.painter().clone();
        let each = width / things.len().max(1) as f32;
        self.neon_line(&painter, x, x + width, y + picture, 3.0, color);
        let mut responses = Vec::with_capacity(things.len());
        for (i, thing) in things.iter().enumerate() {
            let left = x + i as f32 * each;
            let tall = (picture - 12.0).max(1.0);
            let wide = (each - 6.0).min(tall * 1.04).max(1.0);
            let art = self.rect(left + (each - wide) / 2.0, y + picture - tall, wide, tall);
            sticker::paint_in(&painter, sticker::fitted(art, thing.sticker, 1.0), thing.sticker, Default::default());
            let middle = left + each / 2.0;
            if !thing.name.is_empty() {
                self.words(&painter, middle, y + picture + 32.0, Align::Center, text_strong, 21.0, 0.0, pal::text(), each - 8.0, thing.name);
            }
            if !thing.under.is_empty() {
                self.words(&painter, middle, y + picture + 58.0, Align::Center, text, 17.0, 0.0, pal::muted(), each - 8.0, thing.under);
            }
            let under = if thing.name.is_empty() { 0.0 } else { 70.0 };
            let place = self.rect(left, y, each, picture + under);
            responses.push(ui.interact(place, ui.scope_id().with(("fit-shelf", x.to_bits(), y.to_bits(), i)), Sense::click()));
        }
        responses
    }
}

/// A thing on a shelf: its sticker, its name and a small line (both may be
/// empty).
pub struct Shelved<'a> {
    pub sticker: Sticker,
    pub name: &'a str,
    pub under: &'a str,
}

/// What a button holds, side by side: words (shown in capitals) or a sticker
/// this many units tall.
pub enum Part<'a> {
    Words(&'a str),
    Picture(Sticker, f32),
}

/// The small line under a button's words.
pub enum Under {
    /// A sentence, in DM Sans.
    Words(String),
    /// A sum, in DM Mono.
    Figures(String),
}

/// How a button looks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Filled coral: the one call to action of a page.
    Lit,
    /// Outlined in this colour, its words too.
    Outline(Color32),
    /// A quiet outline in the line colour, its words in this one.
    Quiet(Color32),
}

/// What `Fit::button` draws. Sizes are units. Start from `lit`, `outline` or
/// `quiet` and change what differs.
pub struct Button<'a> {
    /// The accessible name.
    pub name: &'a str,
    pub parts: &'a [Part<'a>],
    pub under: Option<Under>,
    pub kind: Kind,
    pub size: f32,
    pub spacing: f32,
    pub gap: f32,
    pub border: f32,
    pub radius: f32,
    /// An outline one that shines while it rests.
    pub glow: bool,
    pub enabled: bool,
}

impl<'a> Button<'a> {
    fn new(name: &'a str, parts: &'a [Part<'a>], kind: Kind, border: f32) -> Self {
        Button { name, parts, under: None, kind, size: 18.0, spacing: 0.12, gap: 14.0, border, radius: 14.0, glow: false, enabled: true }
    }

    pub fn lit(name: &'a str, parts: &'a [Part<'a>]) -> Self {
        Button::new(name, parts, Kind::Lit, 2.5)
    }

    pub fn outline(name: &'a str, parts: &'a [Part<'a>], color: Color32) -> Self {
        Button::new(name, parts, Kind::Outline(color), 1.5)
    }

    pub fn quiet(name: &'a str, parts: &'a [Part<'a>], color: Color32) -> Self {
        Button::new(name, parts, Kind::Quiet(color), 1.5)
    }
}

/// `width` shared as CSS `flex: 1` shares it: equally, but nobody narrower
/// than `least` while the others can give way.
fn shares(width: f32, least: &[f32]) -> Vec<f32> {
    let n = least.len();
    let mut held = vec![false; n];
    loop {
        let taken: f32 = (0..n).filter(|i| held[*i]).map(|i| least[i]).sum();
        let free = held.iter().filter(|h| !**h).count().max(1);
        let share = (width - taken) / free as f32;
        let mut changed = false;
        for i in 0..n {
            if !held[i] && least[i] > share {
                held[i] = true;
                changed = true;
            }
        }
        if !changed {
            let out: Vec<f32> = (0..n).map(|i| if held[i] { least[i] } else { share }).collect();
            let all: f32 = out.iter().sum();
            let squeeze = if all > width { width / all } else { 1.0 };
            return out.iter().map(|w| w * squeeze).collect();
        }
    }
}

/// The points around a rounded rectangle, `PER` to a corner.
fn outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    const PER: usize = 8;
    let r = radius.clamp(0.0, rect.width().min(rect.height()) / 2.0);
    let corners = [
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 1.0),
        (pos2(rect.left() + r, rect.top() + r), 2.0),
        (pos2(rect.right() - r, rect.top() + r), 3.0),
    ];
    let quarter = std::f32::consts::FRAC_PI_2;
    corners.iter().flat_map(|&(c, from)| (0..=PER).map(move |i| c + Vec2::angled((from + i as f32 / PER as f32) * quarter) * r)).collect()
}

/// A soft shine off a rounded rectangle's edge, as CSS's box shadow of
/// `blur`: outwards, or inwards (`inset`). `color`'s strength is the shadow's.
pub fn soft(painter: &Painter, rect: Rect, radius: f32, color: Color32, blur: f32, inset: bool) {
    if color.a() == 0 && color.r() == 0 && color.g() == 0 && color.b() == 0 || blur <= 0.0 || !rect.is_positive() {
        return;
    }
    // Half at the edge, gone at the blur.
    const STEPS: [(f32, f32); 6] = [(0.0, 0.5), (0.15, 0.38), (0.3, 0.27), (0.5, 0.16), (0.75, 0.07), (1.0, 0.0)];
    let mut mesh = Mesh::default();
    let mut count = 0;
    for (i, (far, strength)) in STEPS.into_iter().enumerate() {
        let d = far * blur * if inset { -1.0 } else { 1.0 };
        let at = rect.expand(d);
        if !at.is_positive() {
            break;
        }
        let points = outline(at, (radius + d).max(0.0));
        count = points.len() as u32;
        let shade = color.gamma_multiply(strength);
        for p in points {
            mesh.colored_vertex(p, shade);
        }
        if i > 0 {
            let (before, now) = ((i as u32 - 1) * count, i as u32 * count);
            for j in 0..count {
                let next = (j + 1) % count;
                mesh.add_triangle(before + j, before + next, now + j);
                mesh.add_triangle(before + next, now + next, now + j);
            }
        }
    }
    if count > 0 {
        painter.add(Shape::mesh(mesh));
    }
}

/// A round glow, strongest in the middle, gone at `radius`.
pub fn pool(painter: &Painter, center: Pos2, radius: Vec2, color: Color32) {
    const AROUND: u32 = 48;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for i in 0..AROUND {
        let angle = i as f32 / AROUND as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(center + vec2(angle.cos() * radius.x, angle.sin() * radius.y), Color32::TRANSPARENT);
    }
    for i in 0..AROUND {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % AROUND);
    }
    painter.add(Shape::mesh(mesh));
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_window_gets_its_arrangement() {
        // The window less the sidebar and margins, under the title bar.
        let of = |w: f32, h: f32| choose(vec2(w - 340.0, h - 36.0));
        assert_eq!(of(3440.0, 1440.0), (1.0, Arrangement::Full { big: true }));
        let (k, a) = of(1920.0, 1080.0);
        assert!((k - 0.735).abs() < 0.001 && a == Arrangement::Full { big: false });
        assert_eq!(of(1280.0, 800.0), (SMALL, Arrangement::Small));
        assert_eq!(of(960.0, 660.0), (SMALL, Arrangement::Small));
        assert_eq!(of(5120.0, 2880.0).0, MOST);
    }

    #[test]
    fn units_become_points() {
        let fit = Fit::new(pos2(10.0, 20.0), 0.5);
        assert_eq!(fit.rect(4.0, 6.0, 100.0, 40.0), Rect::from_min_size(pos2(12.0, 23.0), vec2(50.0, 20.0)));
        assert_eq!(fit.size(17.0), 8.5);
        assert_eq!(fit.at(10.0, 0.0).pos(0.0, 0.0), pos2(15.0, 20.0));
    }

    #[test]
    fn tabs_share_like_flex() {
        assert_eq!(shares(100.0, &[10.0, 10.0]), [50.0, 50.0]);
        assert_eq!(shares(100.0, &[70.0, 10.0, 10.0]), [70.0, 15.0, 15.0]);
        let tight = shares(100.0, &[80.0, 80.0]);
        assert!((tight.iter().sum::<f32>() - 100.0).abs() < 0.01);
    }

    #[test]
    fn everything_draws() {
        let ctx = egui::Context::default();
        crate::setup(&ctx);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960.0, 660.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let Sheet { fit, size, .. } = Fit::page(ui);
            assert!(size.x > 0.0);
            let painter = ui.painter().clone();
            fit.label(&painter, 0.0, 0.0, Align::Min, 16.0, pal::muted(), "Label");
            fit.title(&painter, 0.0, 50.0, Align::Min, 90.0, 100.0, "A long title");
            fit.card(&painter, fit.rect(0.0, 0.0, 300.0, 100.0), 20.0, 1.5, pal::mint(), 1.0);
            fit.progress(&painter, fit.rect(0.0, 120.0, 300.0, 4.0), 0.5, pal::mint());
            assert_eq!(fit.segmented(ui, fit.rect(0.0, 140.0, 400.0, 48.0), &["Today", "Story"], 0), None);
            let parts = [Part::Words("Level up"), Part::Picture(Sticker::Shell, 26.0), Part::Words("112,051")];
            let response = fit.button(ui, fit.rect(0.0, 200.0, 300.0, 80.0), &Button::lit("Level up", &parts));
            assert!(!response.clicked());
            let things = [Shelved { sticker: Sticker::SnowGlobe, name: "Winter 1", under: "14 landmarks" }];
            assert_eq!(fit.shelf(ui, 0.0, 300.0, 400.0, 176.0, pal::amber(), &things).len(), 1);
        });
        out.textures_delta.clear();
    }
}
