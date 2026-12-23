//! What the card tables are drawn with: the stage they stand on, the top row,
//! the walrus's ledge, buttons, numbers, chips, cards, the line that is also
//! the clock, and the ladder to 21. It draws and lays out, and knows no game
//! and no save: a table says what to write and hears what was pressed.
//!
//! Places are given in drawing units on a `Stage`, the text rooms in points.
//! Words never leave their room: they are written smaller, then cut short.

use std::f32::consts::TAU;
use std::sync::Arc;

use eframe::egui::{text::LayoutJob, Align, FontId, Galley, Shape, StrokeKind};
use igloo_art::Walrus;
use kit::fit::{self, Button, Fit, Kind, Part, Under};

use super::{purse, *};

mod page;
pub(in crate::shell) use page::*;
#[cfg(test)]
pub(in crate::shell) mod sweep;

/// A big stage that fits only under this has hard to read words: the small
/// arrangement is drawn instead. Only in really small windows: everybody sees
/// the same table, the size Banada opens in included.
const BIG_LEAST: f32 = 0.7;
/// How large each stage is drawn in a 1080 high window (`fit::comfort`): a
/// calm group in the middle, with room left round it. Filling the page was
/// overwhelming (the owner, 0.60.0).
const BIG_AT: f32 = 0.88;
const SMALL_AT: f32 = 1.0;
/// A table is a picture more than a page of words: it grows a little faster
/// than `comfort`, and so takes about the same share of every screen.
const GROWS: f32 = 1.9;
/// The most of a page a big stage takes, unless it would be under `BIG_AT`.
const BIG_SHARE: f32 = 0.9;
/// The small stage, in units.
const SMALL: Vec2 = Vec2::new(700.0, 624.0);
/// The big stage: this high, and never narrower than this.
const BIG: Vec2 = Vec2::new(1200.0, 900.0);
/// The least size of a sentence, and of a mono label, in points.
const LEAST_WORDS: f32 = 11.0;
const LEAST_LABEL: f32 = 10.0;

// ------------------------------------------------------------- The stage ---

/// The page under a table: a sheet of units at a comfortable size, or smaller
/// to fit, and centred. Big: 900 units high and as wide as the page (1200 at
/// least), though a table stays together in the middle. Small: 700 by 624.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell) struct Stage {
    /// Where the sheet lies, in points.
    pub frame: Rect,
    pub small: bool,
    /// Points a unit.
    pub u: f32,
    /// The sheet's width and height, in units.
    pub w: f32,
    pub h: f32,
}

impl Stage {
    pub fn new(ctx: &egui::Context, rect: Rect) -> Stage {
        Stage::without(ctx, rect, (0.0, 0.0))
    }

    /// The stage in `rect` when the stage's top `head` units (big, small) are
    /// not in it: something else is drawn there, or nothing is.
    pub fn without(ctx: &egui::Context, rect: Rect, head: (f32, f32)) -> Stage {
        Stage::sized(fit::comfort(ctx).powf(GROWS), fit::unzoomed(ctx, rect.size()), rect, head)
    }

    /// `usual`: the page without Banada's zoom, which gives the size; `rect` is
    /// what it has to fit in.
    fn sized(grown: f32, usual: Vec2, rect: Rect, head: (f32, f32)) -> Stage {
        let scale = |page: Vec2, least: Vec2, head: f32| (page.x / least.x).min(page.y / (least.y - head)).max(0.01);
        let big = scale(rect.size(), BIG, head.0);
        let small = big < BIG_LEAST;
        let (least, head, u) = if small {
            (SMALL, head.1, scale(rect.size(), SMALL, head.1).min(SMALL_AT * grown))
        } else {
            (BIG, head.0, (BIG_AT * grown).min((scale(usual, BIG, head.0) * BIG_SHARE).max(BIG_AT)).min(big))
        };
        // A big stage takes the whole width: its sides spread with it.
        let w = if small { SMALL.x } else { rect.width() / u };
        let h = least.y;
        // A little over the middle: under the top row it would look sunk.
        let spare = (rect.height() - (h - head) * u).max(0.0);
        let centre = rect.center() - vec2(0.0, head * u / 2.0 + spare * 0.15);
        Stage { frame: Rect::from_center_size(centre, vec2(w, h) * u), small, u, w, h }
    }

    /// The same stage moved up to `top`: a page's top row stays at its top
    /// when the page is higher than the table.
    pub fn raised(&self, top: f32) -> Stage {
        Stage { frame: self.frame.translate(vec2(0.0, (top - self.frame.top()).min(0.0))), ..*self }
    }

    /// The middle, in units from the left.
    pub fn cx(&self) -> f32 {
        self.w / 2.0
    }

    /// `big` on a big stage, `small` on a small one.
    pub fn pick<T>(&self, big: T, small: T) -> T {
        if self.small { small } else { big }
    }

    /// The stage's units: from its top left, at its scale.
    pub fn fit(&self) -> Fit {
        Fit::new(self.frame.min, self.u)
    }

    /// Units from the stage's top left.
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.fit().pos(x, y)
    }

    /// `dx` units from the middle (left of it below zero), `y` from the top.
    pub fn mid(&self, dx: f32, y: f32) -> Pos2 {
        self.at(self.cx() + dx, y)
    }

    /// Units as points.
    pub fn len(&self, units: f32) -> f32 {
        self.fit().len(units)
    }

    /// A rectangle by its top left corner, in units.
    pub fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        self.fit().rect(x, y, w, h)
    }

    /// A rectangle whose left edge is `dx` from the middle.
    pub fn mid_area(&self, dx: f32, y: f32, w: f32, h: f32) -> Rect {
        self.area(self.cx() + dx, y, w, h)
    }

    /// A rectangle centred on `dx` from the middle.
    pub fn centred(&self, dx: f32, y: f32, w: f32, h: f32) -> Rect {
        self.mid_area(dx - w / 2.0, y, w, h)
    }

    /// What an ultrawide page adds to the table's width: a little more air.
    fn air(&self) -> f32 {
        ((self.w - 2000.0) * 0.32).clamp(0.0, 220.0)
    }

    /// How wide the lines across the table are, in units; they are centred.
    pub fn span(&self) -> f32 {
        if self.small { 668.0 } else { (self.w - 80.0).min(1240.0 + self.air()) }
    }

    /// How far from the middle a big stage's side columns stand, in units.
    pub fn side(&self) -> f32 {
        (self.cx() - 170.0).min(490.0 + self.air() / 2.0)
    }

    /// The size in points of a sentence written `units` high.
    pub fn font(&self, units: f32) -> f32 {
        (units * self.u).max(LEAST_WORDS)
    }

    /// The same for a mono label.
    pub fn label(&self, units: f32) -> f32 {
        (units * self.u).max(LEAST_LABEL)
    }
}

// ----------------------------------------------------------------- Words ---

/// How something is written. Sizes are given in units.
#[derive(Clone, Debug)]
pub(in crate::shell) struct Type {
    pub font: FontId,
    /// Extra between letters, as a share of the size.
    pub spacing: f32,
    /// It is made no smaller than this to fit: past that it is cut short.
    pub floor: f32,
    pub glow: bool,
    pub caps: bool,
}

impl Type {
    fn new(font: FontId, spacing: f32, floor: f32, caps: bool) -> Type {
        Type { font, spacing, floor, glow: false, caps }
    }
    /// A sentence.
    pub fn body(stage: &Stage, units: f32) -> Type {
        Type::new(text(stage.font(units)), 0.0, LEAST_WORDS, false)
    }
    /// A name, or words that matter.
    pub fn strong(stage: &Stage, units: f32) -> Type {
        Type::new(text_strong(stage.font(units)), 0.0, LEAST_WORDS, false)
    }
    /// A heading in the neon script.
    pub fn script(stage: &Stage, units: f32) -> Type {
        Type::new(kit::script(stage.font(units)), 0.0, LEAST_WORDS, false).glowing()
    }
    /// Small mono capitals, spread out.
    pub fn label(stage: &Stage, units: f32) -> Type {
        Type::new(mono(stage.label(units)), 0.12, LEAST_LABEL, true)
    }
    /// An amount: large mono, closed up.
    pub fn number(stage: &Stage, units: f32) -> Type {
        Type::new(kit::mono_bold(stage.font(units)), -0.04, LEAST_WORDS, false)
    }
    /// A button's name.
    pub fn name(stage: &Stage, units: f32) -> Type {
        Type::new(kit::mono_bold(stage.label(units)), 0.1, LEAST_LABEL, true)
    }
    pub fn glowing(mut self) -> Type {
        self.glow = true;
        self
    }
}

fn job(words: &str, style: &Type, size: f32, color: Color32) -> LayoutJob {
    let words = if style.caps { words.to_uppercase() } else { words.to_owned() };
    kit::spaced_job(&words, FontId::new(size, style.font.family.clone()), color, style.spacing)
}

/// One line that goes into `room` points: smaller, then cut short.
fn line_galley(painter: &Painter, room: f32, words: &str, style: &Type, color: Color32) -> Arc<Galley> {
    let shown = if style.caps { words.to_uppercase() } else { words.to_owned() };
    fit::line(painter, room, style.floor, style.font.clone(), style.spacing, color, &shown)
}

/// Up to `rows` lines `room` wide.
fn lines_galley(painter: &Painter, room: f32, rows: usize, words: &str, style: &Type, color: Color32, halign: Align) -> Arc<Galley> {
    let lay = |size: f32| {
        let mut job = job(words, style, size, color);
        (job.wrap.max_width, job.wrap.max_rows, job.wrap.break_anywhere) = (room.max(1.0), rows.max(1), false);
        job.halign = halign;
        painter.layout_job(job)
    };
    // Smaller until every word is there, or the floor is reached.
    let mut size = style.font.size;
    loop {
        let galley = lay(size);
        if size <= style.floor || !galley.elided && galley.size().x <= room + 0.5 {
            return galley;
        }
        size = (size - 0.5).max(style.floor);
    }
}

/// `at.x` is where the line's `halign` side goes, `at.y` its top.
fn put(painter: &Painter, at: Pos2, galley: Arc<Galley>, style: &Type, color: Color32) {
    if style.glow {
        kit::paint::text_halo(painter, at, &galley, color, 0.7);
    }
    painter.galley(at, galley, color);
}

/// One line at `at`, in no more than `room` points. Returns where it went.
pub(in crate::shell) fn words(painter: &Painter, at: Pos2, align: Align2, room: f32, words: &str, style: &Type, color: Color32) -> Rect {
    let galley = line_galley(painter, room, words, style, color);
    // Letter spacing also follows the last letter: not part of the word.
    let extra = galley.job.sections.first().map_or(0.0, |s| s.format.extra_letter_spacing);
    let rect = align.anchor_size(at, vec2(galley.size().x - extra, galley.size().y));
    put(painter, rect.min, galley, style, color);
    rect
}

/// A sentence on up to `rows` lines `room` wide. `align` says which of its
/// corners, edges or middle `at` is.
#[allow(clippy::too_many_arguments)]
pub(in crate::shell) fn paragraph(painter: &Painter, at: Pos2, align: Align2, room: f32, rows: usize, words: &str, style: &Type, color: Color32) -> Rect {
    let galley = lines_galley(painter, room, rows, words, style, color, align.x());
    let size = galley.size();
    let rect = align.anchor_size(at, size);
    let x = match align.x() {
        Align::Min => rect.left(),
        Align::Center => rect.center().x,
        Align::Max => rect.right(),
    };
    put(painter, pos2(x, rect.top()), galley, style, color);
    rect
}

/// A small picture in front of words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell) enum Mark {
    /// A table's own chips (`chip_token`).
    Token,
    Shell,
}

/// `words` with a picture in front of it, placed as one.
#[allow(clippy::too_many_arguments)]
pub(in crate::shell) fn marked(painter: &Painter, at: Pos2, align: Align2, room: f32, mark: Mark, words: &str, style: &Type, color: Color32) -> Rect {
    let side = style.font.size;
    let gap = side * 0.3;
    let galley = line_galley(painter, (room - side - gap).max(0.0), words, style, color);
    let size = vec2(side + gap + galley.size().x, galley.size().y.max(side));
    let rect = align.anchor_size(at, size);
    let icon = Rect::from_center_size(pos2(rect.left() + side / 2.0, rect.center().y), Vec2::splat(side));
    match mark {
        Mark::Token => chip_token(painter, icon.center(), side, kit::pal::amber()),
        Mark::Shell => igloo_art::paint_shell(painter, icon),
    }
    put(painter, pos2(icon.right() + gap, rect.center().y - galley.size().y / 2.0), galley, style, color);
    rect
}

/// Name painted words for screen readers and tests.
pub(in crate::shell) fn named(ui: &egui::Ui, rect: Rect, words: &str) {
    let id = ui.scope_id().with(("said", rect.min.x as i32, rect.min.y as i32));
    ui.interact(rect, id, Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

// --------------------------------------------------------------- Buttons ---

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(in crate::shell) enum State {
    /// An outline in its colour.
    #[default]
    Outline,
    /// Filled: the one call to action of the page.
    Lit,
    /// Dashed: the move can't be made, and its line says why.
    Cant,
}

/// A button's look.
#[derive(Clone, Copy, Debug)]
pub(in crate::shell) struct Action<'a> {
    /// Its name, for screen readers and tests, and on its face (in capitals)
    /// unless `shows` says otherwise.
    pub name: &'a str,
    pub shows: Option<&'a str>,
    /// What it does or costs, or why it can't. May be empty.
    pub line: &'a str,
    pub color: Color32,
    pub state: State,
    /// The name's and the line's sizes in units, big and small stage.
    pub big: (f32, f32),
    pub small: (f32, f32),
    /// A thicker edge and more glow.
    pub heavy: bool,
}

impl<'a> Action<'a> {
    /// A lesser move (Double, Fold, Max, ...).
    pub fn new(name: &'a str, line: &'a str, color: Color32) -> Action<'a> {
        Action { name, shows: None, line, color, state: State::Outline, big: (24.0, 17.0), small: (18.0, 14.0), heavy: false }
    }
    /// Hit and Stand.
    pub fn main(mut self) -> Self {
        (self.big, self.small, self.heavy) = ((42.0, 20.0), (31.0, 16.0), true);
        self
    }
    /// The filled call to action (Deal, Next hand, ...), at its size.
    pub fn lit(mut self) -> Self {
        (self.state, self.big, self.small, self.heavy) = (State::Lit, (52.0, 19.0), (30.0, 15.0), true);
        self
    }
    /// Dashed and not to be pressed; `why` takes the line's place.
    pub fn cant(mut self, why: &'a str) -> Self {
        (self.state, self.line) = (State::Cant, why);
        self
    }
    /// A button of the page's own (Rules, Undo, a reaction).
    pub fn quiet(mut self) -> Self {
        (self.big, self.small) = ((15.0, 13.0), (12.0, 12.0));
        self
    }
    /// Other words on its face.
    pub fn shows(mut self, words: &'a str) -> Self {
        self.shows = Some(words);
        self
    }
    /// Other sizes: name and line, for the stage as it is.
    pub fn sizes(mut self, name: f32, line: f32) -> Self {
        (self.big, self.small) = ((name, line), (name, line));
        self
    }
}

/// Draw a button in `rect` (points): `kit`'s one button, in the stage's
/// sizes. True: pressed. `moves`: things may move.
pub(in crate::shell) fn action_button(ui: &mut egui::Ui, stage: &Stage, rect: Rect, action: &Action, moves: bool) -> bool {
    let (name, line) = stage.pick(action.big, action.small);
    let parts = [Part::Words(action.shows.unwrap_or(action.name))];
    let mut button = match action.state {
        State::Outline => Button::outline(action.name, &parts, action.color),
        State::Lit => Button::lit(action.name, &parts),
        State::Cant => Button::cant(action.name, &parts),
    };
    if action.state == State::Lit {
        button.kind = Kind::Lit(action.color);
    }
    // Points are units here: the stage has its own least sizes.
    button.size = stage.label(name);
    button.under = (!action.line.is_empty()).then(|| Under::Words(action.line.to_owned()));
    button.under_size = stage.font(line);
    button.under_ink = (action.state == State::Outline).then(kit::pal::text);
    button.spacing = 0.1;
    button.radius = f32::from(kit::radius::CARD).min(rect.height() / 3.0);
    (button.border, button.glow) = if action.heavy { (2.0, true) } else { (1.5, false) };
    (button.halo, button.still) = (true, !moves);
    Fit::new(rect.min, 1.0).button(ui, rect, &button).clicked()
}

// -------------------------------------------------------------- The room ---

/// A line of the table goes on past it to both edges of the page, fading: a
/// wide window has a room in it, not a table cut out of black.
fn to_the_edges(ui: &egui::Ui, stage: &Stage, y: f32, width: f32, color: Color32) {
    let page = ui.max_rect();
    let y = stage.at(0.0, y).y;
    let half = stage.len(stage.span() / 2.0);
    for (from, to) in [(stage.mid(0.0, 0.0).x - half, page.left()), (stage.mid(0.0, 0.0).x + half, page.right())] {
        if (to - from).abs() < 2.0 || (to < from) != (from < stage.mid(0.0, 0.0).x) {
            continue;
        }
        // Steps of whole points: shorter ones land on each other.
        let parts = (((to - from).abs() / 12.0) as usize).clamp(1, 60);
        for i in 0..parts {
            let x = |i: usize| egui::lerp(from..=to, i as f32 / parts as f32).round();
            let dim = 0.55 * (1.0 - i as f32 / parts as f32);
            ui.painter().line_segment([pos2(x(i), y), pos2(x(i + 1), y)], Stroke::new(width, color.gamma_multiply(dim)));
        }
    }
}

/// The igloo the table stands in: its courses of ice blocks, very faint,
/// over the whole page and fainter still behind the table.
fn igloo_wall(ui: &egui::Ui, stage: &Stage) {
    let page = ui.max_rect();
    let painter = ui.painter().with_clip_rect(page.intersect(ui.clip_rect()));
    let line = kit::look().line;
    let foot = pos2(page.center().x, page.bottom() + page.height() * 0.12);
    // Wider than high, so that every window has the same wall in it.
    let wide = (page.width() / page.height()).clamp(1.0, 3.0) * 0.62;
    let course = stage.len(stage.pick(125.0, 105.0));
    let half = stage.len(stage.span() / 2.0);
    let ink = |p: Pos2| {
        let out = ((p.x - page.center().x).abs() - half * 0.75) / (half * 0.5);
        line.gamma_multiply(0.16 + 0.5 * out.clamp(0.0, 1.0))
    };
    let on = |r: f32, a: f32| foot + vec2(-a.cos() * r * wide, -a.sin() * r);
    let far = page.height() * 1.6;
    let mut r = course * 2.0;
    let mut row = 0;
    while r < far {
        const STEPS: usize = 72;
        let points: Vec<Pos2> = (0..=STEPS).map(|i| on(r, i as f32 / STEPS as f32 * TAU / 2.0)).collect();
        for w in points.windows(2) {
            if page.expand(4.0).contains(w[0]) || page.expand(4.0).contains(w[1]) {
                painter.line_segment([w[0], w[1]], Stroke::new(1.0, ink(w[0])));
            }
        }
        // Blocks of about one length, each course half a block on.
        let blocks = ((r * TAU / 2.0) / (course * 2.1)).round().max(3.0);
        for i in 0..=blocks as usize {
            let a = (i as f32 + 0.5 * (row % 2) as f32) / blocks * TAU / 2.0;
            let ends = [on(r, a), on(r + course, a)];
            if a <= TAU / 2.0 && ends.iter().any(|p| page.contains(*p)) {
                painter.line_segment(ends, Stroke::new(1.0, ink(ends[0])));
            }
        }
        r += course;
        row += 1;
    }
}

// --------------------------------------------------------------- Top row ---

/// What was pressed in the top row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell) enum Top {
    /// The table should go: `Some(Nav::Go(Page::GameNight))`. The game room
    /// has already been told to show its list.
    AllGames,
    /// This place in `TopRow::modes` was picked.
    Mode(usize),
    /// The right-hand button.
    Right,
}

pub(in crate::shell) struct TopRow<'a> {
    /// The script title.
    pub title: &'a str,
    /// The switch: each mode's name and its short name. Two, three, or none
    /// (no switch). The full name stays its accessible name.
    pub modes: &'a [(&'a str, &'a str)],
    pub chosen: usize,
    /// "Rules", "Leave game".
    pub right: Option<&'a str>,
    /// The purse as it is to be shown (held back until a hand is over).
    pub save: &'a IglooSave,
    /// Something about the purse: what was just won, or that it isn't used.
    pub note: Option<(&'a str, Color32)>,
}

/// Where the right-hand button starts and how much room the purse has after
/// it (points). `drawn` is where the button is drawn when there is room,
/// `least` where the switch lets it start at the earliest, `wants` the
/// purse's width, `end` its right edge. No button: `button` and `gap` are 0.
fn right_side(end: f32, drawn: f32, least: f32, button: f32, gap: f32, wants: f32) -> (f32, f32) {
    let left = drawn.min(end - wants - gap - button).max(least);
    (left, (end - left - button - gap).max(0.0))
}

/// How the purse is written in the top row.
fn purse_sizes(stage: &Stage) -> purse::Sizes {
    let digits = stage.pick(stage.label(38.0).clamp(18.0, 40.0), stage.label(20.0).clamp(16.0, 24.0));
    let tall = stage.pick(20.0, 16.0);
    purse::Sizes {
        digits: mono(digits),
        least: LEAST_LABEL + 2.0,
        label: mono(stage.label(13.0)),
        // Closer where the number's name shares the treats' line.
        spacing: stage.pick(0.12, 0.02),
        count: mono(tall * 0.62),
        shell: digits * 0.95,
        treat: tall,
        gap: 6.0,
    }
}

/// The switch's words: they grow with the stage, unlike `kit::segmented`'s.
fn switch_type(stage: &Stage) -> Type {
    let mut style = Type::label(stage, stage.pick(14.0, 11.0));
    style.spacing = 0.1;
    style
}

/// How wide each name is in the switch.
fn switch_widths(painter: &Painter, stage: &Stage, faces: &[&str]) -> Vec<f32> {
    let style = switch_type(stage);
    faces.iter().map(|n| painter.layout_job(job(n, &style, style.font.size, kit::pal::text())).size().x + style.font.size * 1.7).collect()
}

/// The modes side by side in one outline, the chosen one filled. `names` are
/// their accessible names. Returns a newly picked one.
fn switch(ui: &mut egui::Ui, stage: &Stage, at: Pos2, faces: &[&str], names: &[&str], chosen: usize) -> Option<usize> {
    let painter = ui.painter().clone();
    let style = switch_type(stage);
    let widths = switch_widths(&painter, stage, faces);
    let tall = style.font.size * 2.3;
    let all = Rect::from_min_size(pos2(at.x, at.y - tall / 2.0), vec2(widths.iter().sum(), tall));
    let round = tall * 0.36;
    painter.rect_stroke(all, round, Stroke::new(1.5, kit::look().line), StrokeKind::Outside);
    let mut picked = None;
    let mut x = all.left();
    for (i, ((face, name), wide)) in faces.iter().zip(names).zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(x, all.top()), vec2(wide, tall));
        x += wide;
        let response = ui.interact(rect, ui.scope_id().with(("switch", i)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == chosen, *name));
        let on = i == chosen;
        if on {
            painter.rect_filled(rect, round, kit::accent());
            kit::paint::neon_rect(&painter, rect, 1.0, kit::accent(), 0.6);
        } else if response.hovered() {
            painter.rect_filled(rect, round, kit::accent().gamma_multiply(0.1));
        }
        let color = if on { kit::pal::on_fill() } else if response.hovered() { kit::pal::text() } else { kit::pal::muted() };
        let galley = line_galley(&painter, wide, face, &style, color);
        let extra = style.font.size * style.spacing;
        put(&painter, rect.center() - (galley.size() - vec2(extra, 0.0)) / 2.0, galley, &style, color);
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
            picked = Some(i);
        }
    }
    picked
}

/// Where the purse lay in the last top row drawn.
const PURSE: &str = "tabletop purse";

/// "All games", the title, the switch, the right-hand button and the purse.
/// Returns what was pressed.
pub(in crate::shell) fn top_row(ui: &mut egui::Ui, stage: &Stage, row: &TopRow, moves: bool) -> Option<Top> {
    igloo_wall(ui, stage);
    let stage = &stage.raised(ui.max_rect().top());
    let mut pressed = None;
    let margin = stage.len(stage.pick(40.0, 16.0));
    let middle = stage.at(0.0, stage.pick(44.0, 23.0)).y;
    let gap = stage.len(stage.pick(18.0, 8.0));
    let painter = ui.painter().clone();
    let start = stage.frame.left() + margin;
    let end = stage.frame.right() - margin;

    let tall = stage.len(stage.pick(40.0, 30.0)).max(26.0);
    let back_wide = stage.len(stage.pick(150.0, 34.0)).max(stage.pick(116.0, 28.0));
    let back = Rect::from_min_size(pos2(start, middle - tall / 2.0), vec2(back_wide, tall));
    let all = Action::new("All games", "", kit::pal::cyan()).quiet().shows(stage.pick("‹ All games", "‹"));
    if action_button(ui, stage, back, &all, moves) {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(ALL_GAMES), true));
        pressed = Some(Top::AllGames);
    }

    let names: Vec<&str> = row.modes.iter().map(|(long, _)| *long).collect();
    let faces: Vec<&str> = row.modes.iter().map(|(long, short)| stage.pick(*long, *short)).collect();
    let switch_wide = if names.len() > 1 { switch_widths(&painter, stage, &faces).iter().sum() } else { 0.0 };
    let button = row.right.map_or(0.0, |name| {
        let style = Type::name(stage, stage.pick(15.0, 12.0));
        (painter.layout_job(job(name, &style, style.font.size, kit::pal::text())).size().x + 20.0).max(stage.len(stage.pick(120.0, 70.0)))
    });
    let button_gap = if row.right.is_some() { gap } else { 0.0 };

    // The title is written smaller before anything is crowded out.
    let title_size = stage.len(stage.pick(50.0, 29.0)).max(20.0);
    let title_room = end - back.right() - 3.0 * gap - switch_wide - button - 180.0;
    let (title_size, _) = fit::shrink(title_size, 18.0, title_room, |size| painter.layout_no_wrap(row.title.to_owned(), kit::script(size), kit::pal::warm_white()).size().x);
    let galley = painter.layout_no_wrap(row.title.to_owned(), kit::script(title_size), kit::pal::warm_white());
    let at = pos2(back.right() + gap, middle - galley.size().y / 2.0);
    let title_end = at.x + galley.size().x;
    kit::paint::glow_galley(&painter, at, &galley, kit::pal::coral_glow());
    named(ui, Rect::from_min_size(at, galley.size()), row.title);
    painter.galley(at, galley, kit::pal::warm_white());

    let mut x = title_end + gap;
    if switch_wide > 0.0 {
        if let Some(i) = switch(ui, stage, pos2(x, middle), &faces, &names, row.chosen) {
            pressed = Some(Top::Mode(i));
        }
        x += switch_wide + gap;
    }

    // The purse as it would be written with all the room there is.
    let sizes = purse_sizes(stage);
    let wants = if stage.small { purse::wants_low(ui, &sizes, row.save) } else { purse::wants(ui, &sizes, row.save) };
    let drawn = if stage.small { stage.at(456.0, 0.0).x } else { stage.at(stage.w - 420.0, 0.0).x };
    let (left, room) = right_side(end, drawn, x, button, button_gap, wants);
    if let Some(name) = row.right {
        let rect = Rect::from_min_size(pos2(left, middle - tall / 2.0), vec2(button, tall));
        if action_button(ui, stage, rect, &Action::new(name, "", kit::pal::cyan()).quiet(), moves) {
            pressed = Some(Top::Right);
        }
    }
    let at = pos2(end, stage.at(0.0, stage.pick(4.0, 2.0)).y);
    let purse = purse::paint(ui, purse::Room::Column { at, wide: room, low: stage.small }, &sizes, row.save, row.note);
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(PURSE), purse));
    pressed
}

/// Where [`top_row`] drew the purse this frame.
pub(super) fn purse_place(ui: &egui::Ui) -> Option<Rect> {
    ui.data(|d| d.get_temp::<Rect>(egui::Id::unique(PURSE)))
}

// ------------------------------------------------------------- The ledge ---

/// Where Mr. Walrus stands, his line and his bubble, all in units.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell) struct Ledge {
    /// The middle of where he stands; the line runs at this height.
    pub foot: Pos2,
    pub height: f32,
    /// The line's two ends.
    pub line: (f32, f32),
    /// The bubble's top left, and the most it is wide.
    pub bubble: (Pos2, f32),
}

impl Ledge {
    /// The dealer's: in the middle, on a line across the table (Igloo 21).
    pub fn across(stage: &Stage) -> Ledge {
        let (cx, half) = (stage.cx(), stage.span() / 2.0);
        let (y, height) = stage.pick((250.0, 170.0), (142.0, 92.0));
        let bubble = stage.pick((pos2(cx + 190.0, 120.0), 300.0), (pos2(cx + 120.0, 64.0), 214.0));
        Ledge { foot: pos2(cx, y), height, line: (cx - half, cx + half), bubble }
    }

    /// At the left, on a short line of his own (Hold'em).
    pub fn beside(stage: &Stage) -> Ledge {
        let x0 = stage.cx() - stage.span() / 2.0;
        if stage.small {
            Ledge { foot: pos2(x0 + 82.0, 326.0), height: 100.0, line: (x0, x0 + 164.0), bubble: (pos2(x0, 172.0), 164.0) }
        } else {
            Ledge { foot: pos2(x0 + 190.0, 630.0), height: 215.0, line: (x0, x0 + 380.0), bubble: (pos2(x0, 330.0), 370.0) }
        }
    }
}

/// How wide `paint_walrus` is asked to be for him to stand this high.
const WALRUS_WIDTH: f32 = 1.2;

/// Mr. Walrus on his violet line, saying `says`.
pub(in crate::shell) fn ledge(ui: &egui::Ui, stage: &Stage, ledge: &Ledge, face: Walrus, says: Option<&str>, moves: bool) {
    let painter = ui.painter();
    let foot = stage.at(ledge.foot.x, ledge.foot.y);
    igloo_art::paint_walrus(painter, foot, stage.len(ledge.height * WALRUS_WIDTH), face, super::at_the_table(ui, moves));
    let violet = kit::pal::violet();
    kit::paint::neon_line(painter, vec![stage.at(ledge.line.0, ledge.foot.y), stage.at(ledge.line.1, ledge.foot.y)], stage.len(3.0).max(2.0), violet);
    if ledge.line.1 - ledge.line.0 > stage.span() - 1.0 {
        to_the_edges(ui, stage, ledge.foot.y, stage.len(3.0).max(2.0), violet);
    }
    let Some(says) = says else { return };
    let (corner, most) = ledge.bubble;
    let style = Type::body(stage, stage.pick(18.0, 14.0));
    let pad = vec2(0.8, 0.5) * style.font.size;
    let galley = lines_galley(painter, stage.len(most) - 2.0 * pad.x, 4, says, &style, kit::pal::text(), Align::Min);
    let mut bubble = Rect::from_min_size(stage.at(corner.x, corner.y), galley.size() + 2.0 * pad);
    // Under the purse, however far down that reaches.
    if let Some(purse) = purse_place(ui) {
        if bubble.intersects(purse) {
            bubble = bubble.translate(vec2(0.0, purse.bottom() + 3.0 - bubble.top()));
        }
    }
    painter.rect_filled(bubble, kit::radius::BUTTON, kit::look().ground);
    painter.rect_stroke(bubble, kit::radius::BUTTON, Stroke::new(1.5, violet), StrokeKind::Inside);
    painter.galley(bubble.min + pad, galley, kit::pal::text());
    named(ui, bubble, says);
}

// ------------------------------------------------ Lines, numbers, plates ---

/// The line across the table at `y` units that is also the clock: `part`
/// (0 to 1) of it is lit, with `label` in a box on it.
pub(in crate::shell) fn turn_bar(ui: &egui::Ui, stage: &Stage, y: f32, label: &str, part: f32, color: Color32) {
    let painter = ui.painter();
    let (left, span) = (stage.cx() - stage.span() / 2.0, stage.span());
    let width = stage.len(stage.pick(4.0, 3.0)).max(2.0);
    painter.line_segment([stage.at(left, y), stage.at(left + span, y)], Stroke::new(width, kit::look().line));
    to_the_edges(ui, stage, y, width, kit::look().line);
    let part = part.clamp(0.0, 1.0);
    if part > 0.0 {
        kit::paint::neon_line(painter, vec![stage.at(left, y), stage.at(left + span * part, y)], width, color);
    }
    let style = Type::label(stage, stage.pick(17.0, 13.0)).glowing();
    let galley = line_galley(painter, stage.len(span) - 40.0, label, &style, color);
    let size = vec2(galley.size().x + stage.len(36.0), galley.size().y.max(stage.len(stage.pick(31.0, 23.0))) + 3.0);
    let plate = Rect::from_center_size(stage.mid(0.0, y), size);
    painter.rect_filled(plate, kit::radius::BUTTON, kit::look().ground);
    painter.rect_stroke(plate, kit::radius::BUTTON, Stroke::new(1.5, color), StrokeKind::Inside);
    let extra = style.font.size * style.spacing;
    put(painter, plate.center() - (galley.size() - vec2(extra, 0.0)) / 2.0, galley, &style, color);
    named(ui, plate, label);
}

/// A label over an amount.
#[derive(Clone, Copy, Debug)]
pub(in crate::shell) struct Number<'a> {
    pub label: &'a str,
    pub amount: &'a str,
    pub label_color: Color32,
    pub color: Color32,
    /// The amount's size in units.
    pub size: f32,
    pub glow: bool,
}

/// `at` is the top of the number, at its left, middle or right (`align`);
/// `room` in points. Returns what it covers.
pub(in crate::shell) fn number(ui: &egui::Ui, stage: &Stage, at: Pos2, align: Align, room: f32, n: &Number) -> Rect {
    let painter = ui.painter();
    let anchor = Align2([align, Align::Min]);
    let label = words(painter, at, anchor, room, n.label, &Type::label(stage, stage.pick(16.0, 12.0)), n.label_color);
    let mut style = Type::number(stage, n.size);
    style.glow = n.glow;
    let below = pos2(at.x, label.bottom() + stage.len(stage.pick(6.0, 2.0)));
    let amount = words(painter, below, anchor, room, n.amount, &style, n.color);
    let all = label.union(amount);
    named(ui, all, &format!("{} {}", n.label, n.amount));
    all
}

/// The bet: a ring in `rect` (points) with `label`, the short amount, under
/// it every digit (`digits`) or, where those don't fit, `name` (the number's
/// words), and the chips laid on it.
#[derive(Clone, Copy, Debug)]
pub(in crate::shell) struct Ring<'a> {
    pub label: &'a str,
    pub amount: &'a str,
    pub digits: &'a str,
    pub name: &'a str,
    /// Each chip's colour and words.
    pub chips: &'a [(Color32, &'a str)],
    pub color: Color32,
}

/// What `digits` says beyond the short `amount` over it: "50 shells" under
/// "50" is only "shells".
pub(in crate::shell) fn more_than<'a>(digits: &'a str, amount: &str) -> &'a str {
    digits.strip_prefix(amount).and_then(|rest| rest.strip_prefix(", ").or_else(|| rest.strip_prefix(' '))).unwrap_or(digits)
}

pub(in crate::shell) fn bet_ring(ui: &egui::Ui, stage: &Stage, rect: Rect, ring: &Ring) {
    let painter = ui.painter();
    let d = rect.width().min(rect.height());
    let c = rect.center();
    let top = c.y - d / 2.0;
    kit::paint::neon_circle(painter, c, d / 2.0 - 2.0, (d * 0.01).max(2.0), ring.color);
    let mut label = Type::label(stage, 17.0);
    label.font.size = (d * 0.043).max(LEAST_LABEL);
    words(painter, pos2(c.x, top + d * 0.098), Align2::CENTER_TOP, d * 0.6, ring.label, &label, ring.color);
    let mut big = Type::number(stage, 92.0).glowing();
    big.font.size = (d * 0.235).max(LEAST_WORDS);
    let amount = words(painter, pos2(c.x, top + d * 0.18), Align2::CENTER_TOP, d * 0.8, ring.amount, &big, kit::pal::warm_white());
    let mut under = Type::body(stage, 20.0);
    under.font.size = (d * 0.051).max(LEAST_WORDS);
    let room = d * 0.86;
    let whole = fit::shrink(under.font.size, under.floor, room, |size| painter.layout_no_wrap(ring.digits.to_owned(), FontId::new(size, under.font.family.clone()), kit::pal::muted()).size().x).1;
    let line = if whole { more_than(ring.digits, ring.amount) } else { ring.name };
    // A word that only finishes the number stands right under it; more digits
    // stand a little apart.
    let y = if whole && line != ring.digits { amount.bottom() - d * 0.02 } else { top + d * 0.44 };
    words(painter, pos2(c.x, y), Align2::CENTER_TOP, room, line, &under, kit::pal::muted());
    let n = ring.chips.len();
    if n > 0 {
        let chip_d = d * 0.23;
        let step = if n > 1 { (d * 0.26).min(d * 0.52 / (n - 1) as f32) } else { 0.0 };
        for (i, (color, value)) in ring.chips.iter().enumerate() {
            let x = c.x + step * (i as f32 - (n - 1) as f32 / 2.0);
            let y = top + d * 0.69 + if i % 2 == 1 { d * 0.035 } else { 0.0 };
            chip(painter, pos2(x, y), chip_d, *color, value, false);
        }
    }
    named(ui, rect, &format!("{} {} ({line})", ring.label, ring.amount));
}

/// The outlined plate that says how it ended. `shown`: 0 to 1, as it comes up.
pub(in crate::shell) fn result_plate(ui: &egui::Ui, stage: &Stage, rect: Rect, label: &str, color: Color32, shown: f32) {
    if shown <= 0.0 {
        return;
    }
    let ease = 1.0 - (1.0 - shown.min(1.0)).powi(3);
    let painter = ui.painter();
    let rect = Rect::from_center_size(rect.center(), rect.size() * vec2(0.8 + 0.2 * ease, 1.0));
    let faded = color.gamma_multiply(ease);
    let round = f32::from(kit::radius::CARD).min(rect.height() / 3.0);
    painter.rect_filled(rect, round, kit::look().ground);
    kit::paint::neon_rect(painter, rect, 2.0, faded, 0.9 * ease);
    let mut style = Type::name(stage, stage.pick(30.0, 19.0)).glowing();
    style.spacing = 0.08;
    style.font.size = style.font.size.min(rect.height() * 0.5);
    words(painter, rect.center(), Align2::CENTER_CENTER, rect.width() - rect.height().max(32.0), label, &style, faded);
    named(ui, rect, label);
}

// ------------------------------------------------------- Chips and cards ---

/// An arc of a circle, turns from the right going down.
fn arc(c: Pos2, r: f32, from: f32, part: f32) -> Vec<Pos2> {
    (0..=6).map(|i| c + Vec2::angled((from + part * i as f32 / 6.0) * TAU) * r).collect()
}

/// A chip, `d` points across, with its worth on it.
pub(in crate::shell) fn chip(painter: &Painter, c: Pos2, d: f32, color: Color32, value: &str, dim: bool) {
    let color = if dim { color.gamma_multiply(0.4) } else { color };
    painter.circle_filled(c, d * 0.47, kit::look().ground);
    kit::paint::neon_circle(painter, c, d * 0.47, (d * 0.035).max(1.2), color);
    for i in 0..6 {
        painter.add(Shape::line(arc(c, d * 0.41, i as f32 / 6.0, 0.054), Stroke::new(d * 0.08, color)));
    }
    painter.circle_stroke(c, d * 0.35, Stroke::new((d * 0.015).max(1.0), color));
    let share = if value.chars().count() > 4 { 0.17 } else { 0.215 };
    let style = Type { font: kit::mono_bold((d * share).max(LEAST_LABEL)), spacing: 0.0, floor: 8.0, glow: false, caps: false };
    words(painter, c, Align2::CENTER_CENTER, d * 0.64, value, &style, if dim { kit::pal::muted() } else { kit::pal::warm_white() });
}

/// A chip that can be clicked. `name`: its accessible name and hover text
/// ("Add 60M shells to the bet"). True: pressed.
#[allow(clippy::too_many_arguments)]
pub(in crate::shell) fn chip_choice(ui: &mut egui::Ui, c: Pos2, d: f32, color: Color32, value: &str, name: &str, enabled: bool, moves: bool) -> bool {
    let enabled = enabled && ui.is_enabled();
    let id = ui.scope_id().with(("chip", name));
    let response = ui.interact(Rect::from_center_size(c, Vec2::splat(d)), id, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    let c = if moves { c + vec2(0.0, kit::bounce(ui, &response)) } else { c };
    let painter = ui.painter();
    if enabled && response.hovered() {
        painter.circle_filled(c, d * 0.54, color.gamma_multiply(0.16));
    }
    chip(painter, c, d, color, value, !enabled);
    if response.has_focus() {
        painter.circle_stroke(c, d * 0.54, Stroke::new(1.5, kit::look().accent_hover));
    }
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    response.on_hover_text(name).clicked() && enabled
}

/// A table's own chips as a sign (never the shell), `d` points across.
pub(in crate::shell) fn chip_token(painter: &Painter, c: Pos2, d: f32, color: Color32) {
    let k = d / 24.0;
    painter.circle_stroke(c, 10.5 * k, Stroke::new(1.8 * k, color));
    for i in 0..6 {
        painter.add(Shape::line(arc(c, 7.5 * k, i as f32 / 6.0, 0.083), Stroke::new(3.0 * k, color)));
    }
}

/// A card's height for each point of its width.
pub(in crate::shell) const CARD_TALL: f32 = 1.4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(in crate::shell) enum Shade {
    #[default]
    Plain,
    /// Part of the winning hand.
    Lit,
    Dim,
}

/// A card `rect.width()` wide: its rank and suit (snowflake 0, fish 1, moon
/// 2, star 3), or its back (`None`; `aurora`: the bought one).
pub(in crate::shell) fn card(painter: &Painter, rect: Rect, face: Option<(&str, u8)>, shade: Shade, aurora: bool) {
    let Some((rank, suit)) = face else {
        igloo_art::paint_card_back(painter, rect, aurora, Default::default());
        return;
    };
    let w = rect.width();
    let dim = shade == Shade::Dim;
    let suit_color = igloo_art::suit_color(suit);
    let edge = if shade == Shade::Lit { kit::pal::mint() } else if dim { suit_color.gamma_multiply(0.4) } else { suit_color };
    painter.rect_filled(rect, w * 0.13, kit::look().ground);
    let glow = match shade {
        Shade::Lit => 1.0,
        Shade::Plain => 0.4,
        Shade::Dim => 0.0,
    };
    kit::paint::neon_rect(painter, rect, (w * 0.02).max(1.5), edge, glow);
    let ink = if dim { kit::pal::muted().gamma_multiply(0.7) } else { kit::pal::warm_white() };
    let galley = painter.layout_no_wrap(rank.to_owned(), text_strong(w * 0.46), ink);
    painter.galley(rect.min + vec2(0.1, 0.03) * w, galley, ink);
    let large = Rect::from_min_size(rect.max - vec2(0.58, 0.59) * w, Vec2::splat(w * 0.5));
    let mut clipped = painter.clone();
    if dim {
        clipped.multiply_opacity(0.4);
    }
    igloo_art::paint_suit(&clipped, large, suit);
}

/// The place of a card still to come: dashed, with what it will be.
pub(in crate::shell) fn card_place(painter: &Painter, stage: &Stage, rect: Rect, label: &str) {
    fit::dashed(painter, rect, rect.width() * 0.11, 1.5, kit::look().line);
    paragraph(painter, rect.center(), Align2::CENTER_CENTER, rect.width() - 8.0, 3, label, &Type::body(stage, 16.0), kit::pal::muted());
}

// ------------------------------------------------------------ The ladder ---

/// Where `total` (or a mark) stands on a ladder from 0 to 24 that starts at
/// `left` and is `width` long. Past 24 it stays at the end.
fn ladder_x(total: u32, left: f32, width: f32) -> f32 {
    left + width * total.min(24) as f32 / 24.0
}

/// Your total against 17 and 21 at `y` units, centred. A soft total is given
/// as the higher number.
pub(in crate::shell) fn ladder(ui: &egui::Ui, stage: &Stage, y: f32, total: u32) {
    let painter = ui.painter();
    let width = stage.pick((stage.w * 0.56).min(1000.0), 480.0);
    let left = stage.cx() - width / 2.0;
    let x = |n: u32| ladder_x(n, left, width);
    let at = |n: u32, dy: f32| stage.at(x(n), y + dy);
    let thick = stage.len(stage.pick(4.0, 3.0)).max(2.0);
    let over = total > 21;
    let (cyan, violet, mint, coral) = (kit::pal::cyan(), kit::pal::violet(), kit::pal::mint(), kit::pal::coral());
    painter.line_segment([at(0, 0.0), at(21, 0.0)], Stroke::new(thick, kit::look().line));
    painter.extend(Shape::dashed_line(&[at(21, 0.0), at(24, 0.0)], Stroke::new(thick, coral), 8.0, 6.0));
    kit::paint::neon_line(painter, vec![at(0, 0.0), at(total.min(21), 0.0)], thick, cyan);
    if over {
        kit::paint::neon_line(painter, vec![at(21, 0.0), at(total, 0.0)], thick, coral);
    }
    let tick = stage.pick(14.0, 9.0);
    for (n, color) in [(17, violet), (21, mint)] {
        painter.line_segment([at(n, -tick), at(n, tick)], Stroke::new(stage.len(3.0).max(2.0), color));
    }
    let circle = stage.len(stage.pick(46.0, 32.0)).max(24.0);
    let rise = stage.pick(27.0, 19.0);
    words(painter, at(17, -rise), Align2::CENTER_BOTTOM, stage.len(60.0), "17", &Type::number(stage, stage.pick(18.0, 14.0)), violet);
    words(painter, at(21, -rise), Align2::CENTER_BOTTOM, stage.len(60.0), "21", &Type::number(stage, stage.pick(24.0, 16.0)).glowing(), mint);
    // Under the line, below the circle. The two captions that stay, then
    // yours, a row lower where it would run into them.
    let row = at(0, 0.0).y + circle / 2.0 + 2.0;
    let style = Type::body(stage, stage.pick(16.0, 12.0));
    let apart = stage.len(x(21) - x(17));
    let mine = if over { coral } else { cyan };
    let you = if over { "you, over 21" } else { "you" };
    let galley = painter.layout_no_wrap(you.to_owned(), style.font.clone(), mine);
    let mut place = Align2::CENTER_TOP.anchor_size(pos2(at(total, 0.0).x, row), galley.size());
    // His caption is the short one where "you" would come close to the long.
    let long = stage.pick("Walrus must stop", "he stops");
    let wide = painter.layout_no_wrap(long.to_owned(), style.font.clone(), violet).size().x.min(apart * 1.2);
    let near = (place.center().x - at(17, 0.0).x).abs() < (place.width() + wide) / 2.0 + stage.len(24.0);
    let stop = words(painter, pos2(at(17, 0.0).x, row), Align2::CENTER_TOP, apart * 1.2, if near { "he stops" } else { long }, &style, violet);
    let beyond = pos2(at(21, 0.0).x + 10.0, row);
    let lose = words(painter, beyond, Align2::LEFT_TOP, (stage.frame.right() - beyond.x).max(0.0), stage.pick("over 21, you lose", "over: you lose"), &style, coral);
    // Right beside 17 there is no room for "you": the circle says where.
    let crowded = !over && place.intersects(stop.expand(stage.len(16.0)));
    if !crowded && place.intersects(lose.expand(4.0)) {
        place = place.translate(vec2(0.0, galley.size().y));
    }
    if !crowded {
        painter.galley(place.min, galley, mine);
    }
    let c = at(total, 0.0);
    painter.circle_filled(c, circle / 2.0, kit::look().ground);
    kit::paint::neon_circle(painter, c, circle / 2.0, 2.0, mine);
    words(painter, c, Align2::CENTER_CENTER, circle - 6.0, &total.to_string(), &Type::number(stage, stage.pick(22.0, 15.0)), kit::pal::warm_white());
    let all = Rect::from_min_max(pos2(at(0, 0.0).x, c.y - stage.len(rise + 24.0)), pos2(at(24, 0.0).x, place.bottom().max(stop.bottom())));
    named(ui, all, &format!("You have {total}. The Walrus must stop at 17. Over 21, you lose."));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(width: f32, height: f32) -> Stage {
        let page = Rect::from_min_size(pos2(10.0, 20.0), vec2(width, height));
        Stage::sized(1.0, page.size(), page, (0.0, 0.0))
    }

    #[test]
    fn a_roomy_page_gets_the_big_stage() {
        // Full screen at 1920 by 1080: it does not fill the page.
        let s = stage(1700.0, 1044.0);
        assert!(!s.small);
        assert_eq!((s.u, s.h), (BIG_AT, 900.0));
        assert!((s.w - 1700.0 / BIG_AT).abs() < 0.01);
        assert_eq!((s.span(), s.side()), (1240.0, 490.0));
        assert_eq!(s.frame.left(), 10.0);
        // Held back by the width.
        let s = stage(960.0, 1100.0);
        assert_eq!((s.small, s.u, s.w), (false, 0.8, 1200.0));
    }

    #[test]
    fn a_table_takes_the_same_share_of_common_screens_and_zoom_changes_it() {
        let share = |high: f32| {
            let page = Rect::from_min_size(Pos2::ZERO, vec2(high * 1.6, high - 36.0));
            let grown = (1.0 + (high / 1080.0 - 1.0) * 0.6f32).clamp(1.0, 1.35).powf(GROWS);
            Stage::sized(grown, page.size(), page, (0.0, 0.0)).frame.height() / page.height()
        };
        for high in [1080.0, 1200.0, 1440.0, 1600.0] {
            assert!((0.70..0.84).contains(&share(high)), "{high}: {}", share(high));
        }
        // Zoomed to 125 %: less room in points, the same size in them, so larger.
        let usual = vec2(1660.0, 1044.0);
        let zoomed = Rect::from_min_size(Pos2::ZERO, vec2(1276.0, 828.0));
        let s = Stage::sized(1.0, usual, zoomed, (0.0, 0.0));
        assert!(!s.small && s.u * 1.25 > 1.08 * BIG_AT, "{}", s.u);
    }

    #[test]
    fn a_low_or_narrow_page_gets_the_small_one_centred() {
        assert!(stage(839.0, 900.0).small);
        assert!(stage(1500.0, 629.0).small);
        // The size Banada opens in has the full table.
        assert!(!stage(1010.0, 750.0).small);
        // The smallest window.
        let s = stage(700.0, 624.0);
        assert_eq!((s.small, s.u, s.w, s.h, s.span()), (true, 1.0, 700.0, 624.0, 668.0));
        let s = stage(1300.0, 624.0);
        assert_eq!((s.u, s.frame.left()), (1.0, 10.0 + 300.0));
        assert_eq!(s.pick("big", "small"), "small");
    }

    #[test]
    fn on_a_high_page_the_top_row_stays_at_the_top_and_the_table_is_centred() {
        let s = stage(1200.0, 1100.0);
        assert_eq!((s.raised(20.0).frame.top(), s.raised(20.0).u), (20.0, s.u));
        // Never down.
        assert_eq!(s.raised(500.0), s);
        // A table given only what is under the row lies where it would have.
        let whole = stage(1660.0, 1044.0);
        let under = Rect::from_min_max(pos2(10.0, 20.0 + 80.0 * whole.u), pos2(1670.0, 1064.0));
        let s = Stage::sized(1.0, under.size(), under, (80.0, 48.0));
        assert!((s.frame.top() - whole.frame.top()).abs() < 0.01 && s.u == whole.u, "{s:?} {whole:?}");
    }

    #[test]
    fn words_are_never_unreadably_small() {
        let s = stage(350.0, 312.0);
        assert_eq!((s.u, s.font(18.0), s.label(12.0)), (0.5, LEAST_WORDS, LEAST_LABEL));
        assert_eq!((s.font(40.0), s.label(30.0)), (20.0, 15.0));
    }

    #[test]
    fn the_ladder_places_totals_and_pins_the_far_ones() {
        assert_eq!(ladder_x(0, 100.0, 480.0), 100.0);
        assert_eq!(ladder_x(17, 100.0, 480.0), 440.0);
        assert_eq!(ladder_x(21, 100.0, 480.0), 520.0);
        assert_eq!(ladder_x(22, 100.0, 480.0), 540.0);
        assert_eq!(ladder_x(30, 100.0, 480.0), 580.0);
    }

    #[test]
    fn the_button_makes_way_for_a_long_purse() {
        // Room to spare: it stands where it is drawn.
        assert_eq!(right_side(1000.0, 600.0, 400.0, 100.0, 10.0, 200.0), (600.0, 290.0));
        // A longer purse pushes it left, as far as the switch lets it.
        assert_eq!(right_side(1000.0, 600.0, 400.0, 100.0, 10.0, 350.0), (540.0, 350.0));
        assert_eq!(right_side(1000.0, 600.0, 400.0, 100.0, 10.0, 900.0), (400.0, 490.0));
    }

    /// Everything at the small stage and two big ones, with a purse of 31
    /// digits: nothing panics, and words stay in their room.
    #[test]
    fn the_pieces_draw() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let save = IglooSave { shells: Shells::pow10(30), ..IglooSave::default() };
        for size in [vec2(700.0, 624.0), vec2(1400.0, 760.0), vec2(3180.0, 1360.0)] {
            for _ in 0..2 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                ctx.run_ui(input, |ui| {
                    let s = Stage::new(ui.ctx(), ui.max_rect());
                    let row = TopRow { title: "Igloo Hold'em", modes: &[("Solo", "Solo"), ("Friends' table", "Friends")], chosen: 0, right: Some("Leave game"), save: &save, note: Some(("not used here, this table has its own chips", kit::pal::muted())) };
                    assert_eq!(top_row(ui, &s, &row, true), None);
                    ledge(ui, &s, &Ledge::across(&s), Walrus::Calm, Some("Evening. How much are you in for?"), false);
                    assert!(!action_button(ui, &s, s.centred(0.0, 300.0, 200.0, 80.0), &Action::new("Hit", "take a card", kit::pal::mint()).main(), true));
                    assert!(!action_button(ui, &s, s.centred(0.0, 400.0, 90.0, 40.0), &Action::new("Split", "", kit::pal::violet()).cant("needs two equal cards"), true));
                    assert!(!chip_choice(ui, s.mid(0.0, 500.0), s.len(80.0), kit::pal::mint(), "60M", "Add 60M shells to the bet", true, true));
                    bet_ring(ui, &s, s.centred(0.0, 154.0, 252.0, 252.0), &Ring { label: "Your bet", amount: "1.8B", digits: "1,800,000,000 shells", name: "1.80 billion shells", chips: &[(kit::pal::violet(), "1.2B"); 9], color: kit::pal::amber() });
                    number(ui, &s, s.mid(0.0, 300.0), Align::Center, 80.0, &Number { label: "You have left", amount: "46.4B", label_color: kit::pal::muted(), color: kit::pal::warm_white(), size: 30.0, glow: true });
                    turn_bar(ui, &s, 428.0, "Your turn", 0.6, kit::pal::cyan());
                    result_plate(ui, &s, s.centred(0.0, 242.0, 380.0, 40.0), "You win 1.8B shells", kit::pal::mint(), 1.0);
                    for total in [4, 14, 17, 21, 26] {
                        ladder(ui, &s, 270.0, total);
                    }
                    card(ui.painter(), s.area(0.0, 0.0, 80.0, 112.0), Some(("10", 1)), Shade::Dim, false);
                    card_place(ui.painter(), &s, s.area(90.0, 0.0, 62.0, 87.0), "next card");
                    marked(ui.painter(), s.mid(0.0, 200.0), Align2::CENTER_TOP, 100.0, Mark::Token, "bet 60", &Type::strong(&s, 20.0), kit::pal::amber());
                    let long = "a very long sentence that has no hope of fitting";
                    let r = words(ui.painter(), pos2(0.0, 0.0), Align2::LEFT_TOP, 90.0, long, &Type::body(&s, 18.0), kit::pal::text());
                    assert!(r.width() <= 90.5, "{r:?}");
                    let r = paragraph(ui.painter(), pos2(0.0, 0.0), Align2::LEFT_TOP, 90.0, 2, long, &Type::body(&s, 18.0), kit::pal::text());
                    assert!(r.width() <= 90.5 && r.height() < 60.0, "{r:?}");
                })
                .textures_delta
                .clear();
            }
        }
    }
}
