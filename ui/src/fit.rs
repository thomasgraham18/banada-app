//! The two ways a page follows the window's size.
//!
//! **Flowing pages** (lists, settings, numbers) are laid out by `ui` as usual:
//! call `flow` with `comfort`'s factor inside it, and text and gaps have the
//! size that suits the window.
//!
//! **Drawn pages** are in "drawing units": the approved drawings are laid out
//! on a large sheet and the whole page is multiplied by one scale, so it keeps its
//! proportions from the smallest window to an ultrawide. `Fit` turns units
//! into points and holds the painters those pages share. Sizes, spacing and
//! colours are the drawings' own (CSS px are egui points at a scale of 1).
//!
//! Positions given to the painters are units from `Fit::origin`; text is
//! placed by the middle of its line.

use std::sync::Arc;

use eframe::egui::{
    self, emath::GuiRounding as _, pos2, vec2, Align, Align2, Color32, CursorIcon, FontId, Galley, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};

pub mod ask;
mod bubble;
mod button;
pub mod parts;

pub use bubble::Tail;
pub use button::{dashed, Button, Kind, Part, Under};

use crate::{
    look, mono_bold, pal, script, spaced_job,
    sticker::{self, Sticker},
    text, text_strong, PAGE_MARGIN_TOP, TITLE_BAR_HEIGHT,
};

/// The sheet the full arrangement is drawn on.
pub const SHEET: Vec2 = Vec2::new(2150.0, 1404.0);
/// The most sheet a page is given. Up to there a wide window's extra room goes
/// into its columns and between them; past it the page stands in the middle
/// and only its lines go on to the edges (`Sheet::beside`).
pub const MOST_SHEET: Vec2 = Vec2::new(4600.0, 1900.0);
/// The least width of the full arrangement: its columns close up to that
/// before everything gets smaller.
pub const NARROWEST: f32 = 1600.0;
/// The scale of a drawn page at the comfortable size (`comfort` is 1).
pub const USUAL: f32 = 0.7;
/// The full arrangement is never drawn smaller than this. A window a little
/// too low for it scrolls; one too narrow, or lower than `LOWEST` of the
/// sheet, gets the small arrangement.
pub const LEAST_FULL: f32 = 0.47;
const LOWEST: f32 = 0.38;
/// A window that shows this many units of height at the full arrangement's
/// scale leaves too much of itself empty.
const TALL: f32 = 2000.0;
/// The small arrangement's scale.
pub const SMALL: f32 = 0.64;
/// No text is written smaller than this, in points: past it, a line is cut.
pub const LEAST_TEXT: f32 = 9.0;

/// Which arrangement of a page to draw.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arrangement {
    /// The whole page at once, the same in every window.
    Full,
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
    /// The room at each side of the page, in units, in a very wide window.
    pub beside: f32,
    /// The height (units) that shows before anything is scrolled; `size` has a least.
    pub shown: f32,
}

impl Sheet {
    /// A measure of the full arrangement at this width, from what it is on
    /// sheets 1600, 2200 and 3400 units wide.
    pub fn wide(&self, [narrow, usual, most]: [f32; 3]) -> f32 {
        let along = |from: f32, to: f32| ((self.size.x - from) / (to - from)).max(0.0);
        // Past the widest it goes on growing at the same pace.
        narrow + (usual - narrow) * along(NARROWEST, 2200.0).min(1.0) + (most - usual) * along(2200.0, 3400.0)
    }

    /// In a window wider than the page: a wall of ice blocks at both sides,
    /// clearest at the window's edges and gone before the page begins. Drawn
    /// behind everything, and it stays put when the page scrolls.
    pub fn walls(&self, ui: &egui::Ui) {
        const BLOCK: Vec2 = Vec2::new(190.0, 95.0);
        const JOINT: f32 = 7.0;
        if self.beside < BLOCK.x {
            return;
        }
        let painter = ui.painter();
        let place = ui.clip_rect();
        let page = self.fit.pos(0.0, 0.0).x..=self.fit.pos(self.size.x, 0.0).x;
        let strip = self.fit.len(self.beside);
        let block = self.fit.vec(BLOCK.x, BLOCK.y);
        let line = Stroke::new(self.fit.len(1.5).max(1.0), look().line);
        for row in 0..(place.height() / block.y).ceil() as usize {
            // Every other row starts half a block in.
            let start = if row % 2 == 0 { 0.0 } else { -block.x / 2.0 };
            for i in 0..=(strip / block.x).ceil() as usize {
                let in_from_edge = start + i as f32 * block.x;
                let seen = 1.0 - (in_from_edge + block.x) / strip;
                if seen <= 0.0 {
                    break;
                }
                let color = line.color.gamma_multiply((1.6 * seen).min(1.0));
                let y = place.top() + row as f32 * block.y;
                for x in [place.left() + in_from_edge, place.right() - in_from_edge - block.x] {
                    let one = Rect::from_min_size(pos2(x, y), block).shrink(self.fit.len(JOINT / 2.0));
                    debug_assert!(one.right() < *page.start() || one.left() > *page.end());
                    painter.rect_stroke(one, self.fit.len(10.0), Stroke::new(line.width, color), StrokeKind::Inside);
                }
            }
        }
    }
}

/// Units to points: `origin` is the unit (0, 0), `k` the scale.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fit {
    pub origin: Pos2,
    pub k: f32,
}

/// How big things are in a window `high` points high, as a factor of their
/// usual size: the same up to a 1080 screen, then a little bigger, and from
/// some size on they stop and the window only gives them room. What fits is
/// for each page to see to.
fn comfort_at(high: f32) -> f32 {
    (1.0 + (high / 1080.0 - 1.0) * 0.6).clamp(1.0, 1.6)
}

/// `page`'s size as it would be without Banada's own zoom. Pages take their
/// size from this, so that zooming makes them bigger or smaller instead of
/// being fitted away.
pub fn unzoomed(ctx: &egui::Context, page: Vec2) -> Vec2 {
    page + ctx.content_rect().size() * (ctx.zoom_factor() - 1.0)
}

/// The scroll bar of what follows stands in the page's margin, so that a page
/// is as wide, and as large, with it as without.
pub fn bar_in_margin(ui: &mut egui::Ui) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle {
        // Always there to be seen, not only under the pointer.
        dormant_handle_opacity: 0.5,
        ..egui::style::ScrollStyle::floating()
    };
}

/// How big things are in this window, as a factor of their usual size.
pub fn comfort(ctx: &egui::Context) -> f32 {
    comfort_at(ctx.content_rect().height() * ctx.zoom_factor())
}

/// The scale and arrangement of a drawn page. `usual` is its room without
/// zoom, which gives its size; `content` the room there is, which has to be
/// wide enough for the columns. Both are the width right of the sidebar less
/// the page's margins, by the height from the title bar to the window's foot
/// or the music player.
fn choose(comfort: f32, usual: Vec2, content: Vec2, tall_runs_down: bool) -> (f32, Arrangement) {
    let k = (USUAL * comfort).min(usual.y / SHEET.y).min(usual.x / NARROWEST);
    let low = k < LEAST_FULL && usual.y >= LOWEST * SHEET.y && usual.x >= LEAST_FULL * NARROWEST;
    let k = if low { LEAST_FULL } else { k };
    // Much taller than the sheet, and held small by the width: the small
    // arrangement is bigger and runs down the window.
    let tall = tall_runs_down && k < SMALL && usual.y > TALL * k;
    match () {
        _ if k < LEAST_FULL || tall => (SMALL, Arrangement::Small),
        // Zoomed in until the columns no longer stand side by side: the small
        // arrangement, at the size the page has.
        _ if content.x / k < NARROWEST - 1.0 => (k.max(SMALL * 0.9), Arrangement::Small),
        _ => (k, Arrangement::Full),
    }
}

impl Fit {
    pub fn new(origin: Pos2, k: f32) -> Fit {
        Fit { origin, k }
    }

    /// The sheet for the page that starts at `ui`'s cursor (inside the page's
    /// margins, as `page_scroll` leaves it). In a very wide window it stands
    /// in the middle.
    pub fn page(ui: &egui::Ui) -> Sheet {
        Fit::sheet(ui, true)
    }

    /// `page` for one that spreads itself over a tall window (the game room):
    /// it keeps the full arrangement there.
    pub fn page_whole(ui: &egui::Ui) -> Sheet {
        Fit::sheet(ui, false)
    }

    fn sheet(ui: &egui::Ui, tall_runs_down: bool) -> Sheet {
        let ctx = ui.ctx();
        // The page's own foot: the music player may stand under it.
        let window = ctx.content_rect();
        let foot = window.bottom().min(ui.clip_rect().bottom());
        // And its own top: the simple Banada has a bar over it.
        let top = (window.top() + TITLE_BAR_HEIGHT).max(ui.clip_rect().top());
        let content = vec2(ui.available_width(), foot - top);
        let (k, arrangement) = choose(comfort(ctx), unzoomed(ctx, content), content, tall_runs_down);
        let mut size = vec2(content.x, content.y - PAGE_MARGIN_TOP) / k;
        let shown = size.y;
        let mut origin = ui.cursor().min;
        let mut beside = 0.0;
        if arrangement == Arrangement::Full {
            let least = SHEET.y - PAGE_MARGIN_TOP / LEAST_FULL;
            beside = ((size.x - MOST_SHEET.x) / 2.0).max(0.0);
            origin.x += beside * k;
            size = vec2(size.x - 2.0 * beside, size.y.clamp(least, MOST_SHEET.y));
        }
        Sheet { fit: Fit::new(origin, k), arrangement, size, beside, shown }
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

    /// A font size in points for one in units, to the half point, and never
    /// under `LEAST_TEXT`.
    pub fn size(self, units: f32) -> f32 {
        ((units * self.k * 2.0).round() / 2.0).max(LEAST_TEXT)
    }

    /// `of` (`text`, `mono_bold`, `script`...) at `units`.
    pub fn font(self, of: fn(f32) -> FontId, units: f32) -> FontId {
        of(self.size(units))
    }

    fn galley(self, painter: &Painter, font: FontId, spacing: f32, color: Color32, words: &str) -> Arc<Galley> {
        painter.layout_job(spaced_job(words, font, color, spacing))
    }

    /// One line of words, `spacing` in em between letters, with its middle at
    /// `y` and `x` its left, middle or right by `align`. No wider than `most`
    /// units (`line`). Returns where it went, in points.
    #[allow(clippy::too_many_arguments)]
    pub fn words(self, painter: &Painter, x: f32, y: f32, align: Align, of: fn(f32) -> FontId, units: f32, spacing: f32, color: Color32, most: f32, words: &str) -> Rect {
        let room = if most > 0.0 { self.len(most) } else { f32::INFINITY };
        let galley = line(painter, room, LEAST_TEXT, self.font(of, units), spacing, color, words);
        let rect = Align2([align, Align::Center]).anchor_size(self.pos(x, y), galley.size());
        painter.galley(rect.min, galley, color);
        rect
    }

    /// Plain words: `words` with no spacing and no limit.
    #[allow(clippy::too_many_arguments)]
    pub fn text(self, painter: &Painter, x: f32, y: f32, align: Align, of: fn(f32) -> FontId, units: f32, color: Color32, words: &str) -> Rect {
        self.words(painter, x, y, align, of, units, 0.0, color, f32::INFINITY, words)
    }

    /// Words (`align` across, about `x`) with their first line's middle at
    /// `y`, which go on to a second line when they are wider than `width`.
    /// Returns how much lower that makes what follows.
    #[allow(clippy::too_many_arguments)]
    pub fn two_lines(self, painter: &Painter, x: f32, y: f32, align: Align, of: fn(f32) -> FontId, units: f32, color: Color32, width: f32, words: &str) -> f32 {
        let (galley, more) = self.wrapped(painter, align, of, units, color, width, words);
        let first = galley.rows.first().map_or(0.0, |row| row.height());
        painter.galley(self.pos(x, y) - vec2(0.0, first / 2.0), galley, color);
        more
    }

    /// The units that `two_lines` returns, before anything is drawn.
    pub fn second_line(self, painter: &Painter, of: fn(f32) -> FontId, units: f32, width: f32, words: &str) -> f32 {
        self.wrapped(painter, Align::Min, of, units, pal::text(), width, words).1
    }

    #[allow(clippy::too_many_arguments)]
    fn wrapped(self, painter: &Painter, align: Align, of: fn(f32) -> FontId, units: f32, color: Color32, width: f32, words: &str) -> (Arc<Galley>, f32) {
        let mut job = spaced_job(words, self.font(of, units), color, 0.0);
        job.halign = align;
        job.wrap.max_width = self.len(width);
        // A third only in a narrow box, where two would cut the words short.
        job.wrap.max_rows = 3;
        let galley = painter.layout_job(job);
        let first = galley.rows.first().map_or(0.0, |row| row.height());
        let more = (galley.size().y - first) / self.k;
        (galley, more)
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
        self.title_in(painter, x, y, align, units, most, (pal::warm_white(), pal::coral_glow()), words)
    }

    /// `title` with its own colour and glow.
    #[allow(clippy::too_many_arguments)]
    pub fn title_in(self, painter: &Painter, x: f32, y: f32, align: Align, units: f32, most: f32, (color, glow): (Color32, Color32), words: &str) -> Rect {
        let lay = |size: f32| painter.layout_no_wrap(words.to_owned(), script(size), color);
        let mut galley = lay(self.size(units));
        let room = self.len(most);
        if galley.size().x > room && room > 0.0 {
            galley = lay((self.size(units) * room / galley.size().x).floor().max(LEAST_TEXT));
        }
        let rect = Align2([align, Align::Center]).anchor_size(self.pos(x, y), galley.size());
        crate::paint::glow_galley(painter, rect.min, &galley, glow);
        painter.galley(rect.min, galley, color);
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

    /// A neon line things stand on, its light rising a little above it.
    pub fn ledge(self, painter: &Painter, x0: f32, x1: f32, y: f32, color: Color32) {
        let glow = color.gamma_multiply(0.2 * look().glow);
        let mut mesh = Mesh::default();
        for (at, color) in [(self.pos(x0, y - 24.0), Color32::TRANSPARENT), (self.pos(x1, y - 24.0), Color32::TRANSPARENT), (self.pos(x1, y), glow), (self.pos(x0, y), glow)] {
            mesh.colored_vertex(at, color);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(Shape::mesh(mesh));
        self.neon_line(painter, x0, x1, y, 3.0, color);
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

    /// The tabs: one outlined strip in `rect`, each word in its own quiet color
    /// so that none is overlooked, the chosen one outlined with a soft glow and
    /// the same room around every word. `names` are the accessible names; they
    /// show in capitals. `colors`: one for each, `tab_colors` unless they mean
    /// something. Returns the one clicked.
    pub fn segmented(self, ui: &mut egui::Ui, rect: Rect, names: &[&str], colors: &[Color32], chosen: usize) -> Option<usize> {
        let font = self.font(mono_bold, 16.0);
        let pad = self.len(14.0);
        let spaced = |spacing| names.iter().map(|n| self.galley(ui.painter(), font.clone(), spacing, pal::muted(), &n.to_uppercase())).collect::<Vec<_>>();
        let mut galleys = spaced(0.12);
        // In a strip too narrow to leave room between the words, the letters close up first.
        let tight = |galleys: &[Arc<Galley>]| galleys.iter().map(|g| g.size().x + 2.0 * pad).sum::<f32>() > rect.width();
        if tight(&galleys) {
            galleys = spaced(0.0);
        }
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
            let own = colors[i % colors.len()];
            let color = if i == chosen {
                let corner = self.len(12.0);
                soft(painter, side, corner, own.gamma_multiply(0.3 * look().glow), self.len(12.0), false);
                painter.rect_filled(side, corner, look().ground.lerp_to_gamma(own, 0.15));
                painter.rect_stroke(side, corner, Stroke::new(self.len(2.0).max(1.0), own), StrokeKind::Inside);
                own
            } else if response.hovered() {
                painter.rect_filled(side, self.len(12.0), own.gamma_multiply(0.09));
                own
            } else {
                pal::muted().lerp_to_gamma(own, 0.85)
            };
            painter.galley_with_override_text_color(side.center() - galley.size() / 2.0, galley, color);
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && i != chosen {
                clicked = Some(i);
            }
        }
        clicked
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

/// The colors of up to four tabs, in their order.
pub fn tab_colors() -> [Color32; 4] {
    [crate::accent(), pal::violet(), pal::amber(), pal::mint()]
}

/// The size at which something `width_at(size)` wide goes into `room`, not
/// under `floor` (nor over `size`), and whether it goes.
pub fn shrink(size: f32, floor: f32, room: f32, width_at: impl Fn(f32) -> f32) -> (f32, bool) {
    let floor = floor.min(size);
    let mut at = size;
    loop {
        let wide = width_at(at);
        if wide <= room {
            return (at, true);
        }
        if at <= floor {
            return (at, false);
        }
        // Down in half points, and always down.
        at = ((at * room / wide * 2.0).floor() / 2.0).min(at - 0.5).max(floor);
    }
}

/// One line that goes into `room` points: written smaller, down to `floor`,
/// then cut short. `spacing` is in em between letters.
pub fn line(painter: &Painter, room: f32, floor: f32, font: FontId, spacing: f32, color: Color32, words: &str) -> Arc<Galley> {
    let job = |size: f32| spaced_job(words, FontId::new(size, font.family.clone()), color, spacing);
    let (size, goes) = shrink(font.size, floor, room, |size| painter.layout_job(job(size)).size().x);
    let mut job = job(size);
    if !goes {
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
    }
    painter.layout_job(job)
}

/// A thing on a shelf: its sticker, its name and a small line (both may be
/// empty).
pub struct Shelved<'a> {
    pub sticker: Sticker,
    pub name: &'a str,
    pub under: &'a str,
}

/// `width` shared so that every one has the same room to spare around its
/// `least`; all give way alike when there is too little.
fn shares(width: f32, least: &[f32]) -> Vec<f32> {
    let all: f32 = least.iter().sum();
    if all > width {
        return least.iter().map(|w| w * width / all).collect();
    }
    let spare = (width - all) / least.len().max(1) as f32;
    least.iter().map(|w| w + spare).collect()
}

/// By how much `flow` has scaled `ui`: for widgets with sizes of their own.
pub fn flowing(ui: &egui::Ui) -> f32 {
    ui.spacing().interact_size.x / INTERACT_WIDE
}

/// egui's own.
const INTERACT_WIDE: f32 = 40.0;

/// Text, boxes and gaps in `ui`, all `by` the same amount.
pub fn flow(ui: &mut egui::Ui, by: f32) {
    let style = ui.style_mut();
    for font in style.text_styles.values_mut() {
        font.size *= by;
    }
    // On egui's grid, or what is laid out with it lands between pixels.
    style.spacing.item_spacing = (style.spacing.item_spacing * by).round_ui();
    style.spacing.icon_width *= by;
    style.spacing.icon_width_inner *= by;
    style.spacing.interact_size *= by;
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

    /// What a window `w` by `h` gets with the sidebar open, zoomed by `zoom`.
    fn page(w: f32, h: f32, zoom: f32) -> (f32, Arrangement) {
        let room = |zoom: f32| vec2(w, h) / zoom - vec2(340.0, TITLE_BAR_HEIGHT);
        choose(comfort_at(h), room(1.0), room(zoom), true)
    }

    #[test]
    fn things_grow_a_little_and_stop() {
        assert_eq!((comfort_at(720.0), comfort_at(1080.0)), (1.0, 1.0));
        assert!((comfort_at(1440.0) - 1.2).abs() < 0.001);
        assert_eq!((comfort_at(2160.0), comfort_at(9000.0)), (1.6, 1.6));
    }

    #[test]
    fn full_screens_and_the_first_window_show_the_whole_page() {
        // The Steam survey's screens, some at 125% and 150%, and the window as
        // it first opens on them.
        let screens = [
            (1280.0, 720.0), (1280.0, 800.0), (1360.0, 768.0), (1366.0, 768.0), (1440.0, 900.0), (1470.0, 956.0), (1512.0, 982.0),
            (1536.0, 864.0), (1536.0, 960.0), (1600.0, 900.0), (1680.0, 1050.0), (1706.0, 1066.0), (1920.0, 1080.0), (1920.0, 1200.0),
            (2048.0, 1152.0), (2560.0, 1080.0), (2560.0, 1440.0), (2560.0, 1600.0), (3440.0, 1440.0), (3840.0, 2160.0), (5120.0, 1440.0),
            (1600.0, 960.0), (1472.0, 792.0), (1302.0, 696.0),
        ];
        for (w, h) in screens {
            assert!(matches!(page(w, h, 1.0).1, Arrangement::Full), "{w} by {h}");
        }
        assert_eq!(page(1920.0, 1080.0, 1.0).0, USUAL);
        assert!((page(3440.0, 1440.0, 1.0).0 - USUAL * 1.2).abs() < 0.001);
        assert_eq!(page(960.0, 660.0, 1.0), (SMALL, Arrangement::Small));
    }

    #[test]
    fn zoom_is_not_fitted_away() {
        // In points the scale stays, so on the screen it grows with the zoom.
        for zoom in [0.8, 0.9, 1.1, 1.25] {
            assert_eq!(page(1920.0, 1080.0, zoom).0, USUAL, "{zoom}");
            assert!(matches!(page(1920.0, 1080.0, zoom).1, Arrangement::Full), "{zoom}");
        }
        assert_eq!(page(1920.0, 1080.0, 1.75), (USUAL, Arrangement::Small));
    }

    #[test]
    fn units_become_points() {
        let fit = Fit::new(pos2(10.0, 20.0), 0.5);
        assert_eq!(fit.rect(4.0, 6.0, 100.0, 40.0), Rect::from_min_size(pos2(12.0, 23.0), vec2(50.0, 20.0)));
        assert_eq!((fit.size(21.0), fit.size(17.0)), (10.5, LEAST_TEXT));
        assert_eq!(fit.at(10.0, 0.0).pos(0.0, 0.0), pos2(15.0, 20.0));
    }

    #[test]
    fn text_shrinks_to_its_room_and_stops_at_the_floor() {
        let wide = |size: f32| size * 10.0;
        assert_eq!(shrink(20.0, 11.0, 300.0, wide), (20.0, true));
        assert_eq!(shrink(20.0, 11.0, 150.0, wide), (15.0, true));
        assert_eq!(shrink(20.0, 11.0, 50.0, wide), (11.0, false));
        // Already under the floor: not made bigger.
        assert_eq!(shrink(9.0, 11.0, 50.0, wide), (9.0, false));
    }

    #[test]
    fn tabs_have_the_same_room_around_their_words() {
        assert_eq!(shares(100.0, &[10.0, 10.0]), [50.0, 50.0]);
        assert_eq!(shares(100.0, &[70.0, 10.0, 11.0]), [73.0, 13.0, 14.0]);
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
            assert_eq!(fit.segmented(ui, fit.rect(0.0, 140.0, 400.0, 48.0), &["Today", "Story"], &tab_colors(), 0), None);
            let parts = [Part::Words("Level up"), Part::Picture(Sticker::Shell, 26.0), Part::Words("112,051")];
            let response = fit.button(ui, fit.rect(0.0, 200.0, 300.0, 80.0), &Button::lit("Level up", &parts));
            assert!(!response.clicked());
            let things = [Shelved { sticker: Sticker::SnowGlobe, name: "Winter 1", under: "14 landmarks" }];
            assert_eq!(fit.shelf(ui, 0.0, 300.0, 400.0, 176.0, pal::amber(), &things).len(), 1);
        });
        out.textures_delta.clear();
    }
}
