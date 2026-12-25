//! What the card tables are drawn with: the stage they stand on, the top row,
//! the walrus's ledge, buttons, words, chips, cards and Hold'em's line that
//! is also its clock. It draws and lays out, and knows no game
//! and no save: a table says what to write and hears what was pressed.
//!
//! Places are given in drawing units on a `Stage`, the text rooms in points.
//! Words never leave their room: they are written smaller, then cut short.

use banada_ui::decks::{self, Look};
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
pub(in crate::shell) const LEAST_WORDS: f32 = 11.0;
pub(in crate::shell) const LEAST_LABEL: f32 = 10.0;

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

    /// What an ultrawide page adds to the table's width: a little more air.
    fn air(&self) -> f32 {
        ((self.w - 2000.0) * 0.32).clamp(0.0, 220.0)
    }

    /// How wide the lines across the table are, in units; they are centred.
    pub fn span(&self) -> f32 {
        if self.small { 668.0 } else { (self.w - 80.0).min(1040.0 + self.air()) }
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
    /// A thin quiet outline: one thing glows at a time.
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
    /// A lesser move: thin and quiet.
    pub fn new(name: &'a str, line: &'a str, color: Color32) -> Action<'a> {
        Action { name, shows: None, line, color, state: State::Outline, big: (16.0, 14.0), small: (15.0, 13.0), heavy: false }
    }
    /// The filled call to action (Deal, Next hand, ...), at its size.
    pub fn lit(mut self) -> Self {
        (self.state, self.big, self.small, self.heavy) = (State::Lit, (30.0, 17.0), (26.0, 14.0), true);
        self
    }
    /// Dashed and not to be pressed; `why` takes the line's place.
    pub fn cant(mut self, why: &'a str) -> Self {
        (self.state, self.line) = (State::Cant, why);
        self
    }
    /// A button of the page's own (Rules, Undo, a reaction).
    pub fn quiet(mut self) -> Self {
        (self.big, self.small) = ((13.0, 13.0), (12.0, 12.0));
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
        State::Outline => Button::quiet(action.name, &parts, kit::pal::text()),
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
    button.under_ink = (action.state == State::Outline).then_some(kit::pal::muted());
    button.spacing = 0.1;
    button.radius = f32::from(kit::radius::CARD).min(rect.height() / 3.0);
    (button.border, button.glow) = if action.heavy { (2.0, true) } else { (1.0, false) };
    (button.halo, button.still) = (action.heavy, !moves);
    Fit::new(rect.min, 1.0).button(ui, rect, &button).clicked()
}

// -------------------------------------------------------------- The room ---

/// A thin line of the table, `ends` and `y` in units: it doesn't glow.
pub(in crate::shell) fn hairline(ui: &egui::Ui, stage: &Stage, ends: (f32, f32), y: f32, color: Color32) {
    ui.painter().line_segment([stage.at(ends.0, y), stage.at(ends.1, y)], Stroke::new(stage.len(1.5).max(1.0), color));
}

/// The igloo the table stands in: its courses of ice blocks, faint, at the
/// sides of the page. Behind the table and the top row there is nothing.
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
        let out = ((p.x - page.center().x).abs() - half) / stage.len(180.0);
        let below = (p.y - page.top()) / stage.len(80.0) - 1.0;
        line.gamma_multiply(0.4 * out.clamp(0.0, 1.0) * below.clamp(0.0, 1.0))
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
                painter.line_segment(ends, Stroke::new(1.0, ink(ends[0] + (ends[1] - ends[0]) / 2.0)));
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
    /// This one of those left of it (`TopRow::also`).
    Also(usize),
    /// Igloo 21's little book of rare hands.
    Book,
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
    /// More of them, left of it: the room's sound (`room_sound`) last.
    pub also: &'a [&'a str],
    /// The purse as it is to be shown (held back until a hand is over).
    pub save: &'a IglooSave,
    /// Something about the purse: what was just won, or that it isn't used.
    pub note: Option<(&'a str, Color32)>,
    /// How many rare hands the little book has, where the table keeps one.
    pub book: Option<usize>,
}

/// The key of the igloo's fire and wind, the same one switch at every game that
/// has them. Nothing in a build without the recording.
pub(in crate::shell) fn room_sound(settings: &crate::services::settings::SettingsStore) -> &'static [&'static str] {
    if !crate::services::place_sounds::has_room() {
        return &[];
    }
    if settings.get().skip_room_sound { &["Room sound off"] } else { &["Room sound on"] }
}

/// It was pressed.
pub(in crate::shell) fn turn_room_sound(settings: &mut crate::services::settings::SettingsStore) {
    settings.update(|s| s.skip_room_sound = !s.skip_room_sound);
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
    let digits = stage.pick(stage.label(31.0).clamp(18.0, 36.0), stage.label(20.0).clamp(16.0, 24.0));
    let tall = stage.pick(20.0, 16.0);
    purse::Sizes {
        digits: mono(digits),
        least: LEAST_LABEL + 2.0,
        label: mono(stage.label(13.0)),
        spacing: stage.pick(0.12, 0.02),
        count: mono(tall * 0.62),
        shell: digits * 0.95,
        treat: tall,
        gap: 6.0,
    }
}

/// The switch's words: they grow with the stage, unlike `kit::segmented`'s.
fn switch_type(stage: &Stage) -> Type {
    let mut style = Type::label(stage, stage.pick(13.0, 11.0));
    style.spacing = 0.1;
    style
}

/// The room each name takes in the switch, the space round it included.
fn switch_widths(painter: &Painter, stage: &Stage, faces: &[&str]) -> Vec<f32> {
    let style = switch_type(stage);
    faces.iter().map(|n| painter.layout_job(job(n, &style, style.font.size, kit::pal::text())).size().x + style.font.size * 1.6).collect()
}

/// The modes side by side as words, the chosen one underlined. `names` are
/// their accessible names. Returns a newly picked one.
fn switch(ui: &mut egui::Ui, stage: &Stage, at: Pos2, faces: &[&str], names: &[&str], chosen: usize) -> Option<usize> {
    let painter = ui.painter().clone();
    let style = switch_type(stage);
    let widths = switch_widths(&painter, stage, faces);
    let tall = style.font.size * 2.6;
    let mut picked = None;
    let mut x = at.x;
    for (i, ((face, name), wide)) in faces.iter().zip(names).zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(x, at.y - tall / 2.0), vec2(wide, tall));
        x += wide;
        let response = ui.interact(rect, ui.scope_id().with(("switch", i)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == chosen, *name));
        let on = i == chosen;
        let color = if on { kit::pal::cyan() } else if response.hovered() { kit::pal::text() } else { kit::pal::muted() };
        let shown = words(&painter, rect.center(), Align2::CENTER_CENTER, wide, face, &style, color);
        if on {
            let y = shown.bottom() + style.font.size * 0.4;
            painter.line_segment([pos2(shown.left(), y), pos2(shown.right(), y)], Stroke::new(2.0, color));
        }
        if response.has_focus() {
            painter.rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.5, kit::look().accent_hover), StrokeKind::Inside);
        }
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
            picked = Some(i);
        }
    }
    picked
}

/// Where the purse lay in the last top row drawn.
const PURSE: &str = "tabletop purse";

/// The little book's key: its words, the count in mint.
fn book_job(stage: &Stage, words: &str, have: usize) -> LayoutJob {
    let style = Type::name(stage, stage.pick(15.0, 12.0));
    let mut both = job(words, &style, style.font.size, kit::pal::text());
    let count = format!(" {have}/{}", banada_core::rare::Rare::ALL.len());
    both.append(&count, 0.0, job(&count, &style, style.font.size, kit::pal::mint()).sections[0].format.clone());
    both
}

/// "Room on" for "Room sound on", where two keys must share the row.
pub(super) fn brief_of(name: &str) -> &str {
    match name {
        "Room sound on" => "Room on",
        "Room sound off" => "Room off",
        _ => name,
    }
}

/// "All games", the title, the switch, the right-hand button and the purse.
/// Returns what was pressed.
pub(in crate::shell) fn top_row(ui: &mut egui::Ui, stage: &Stage, row: &TopRow, moves: bool) -> Option<Top> {
    igloo_wall(ui, stage);
    top_row_bare(ui, stage, row, moves)
}

/// The same without the wall behind it: for a table that draws its own room
/// (`full_table::ice`).
pub(in crate::shell) fn top_row_bare(ui: &mut egui::Ui, stage: &Stage, row: &TopRow, moves: bool) -> Option<Top> {
    top_row_beside(ui, stage, row, moves, f32::INFINITY)
}

/// The same where the table has a doorway in the middle: the switch says its
/// short names rather than reach `door`, its left side on the screen.
pub(in crate::shell) fn top_row_beside(ui: &mut egui::Ui, stage: &Stage, row: &TopRow, moves: bool, door: f32) -> Option<Top> {
    let stage = &stage.raised(ui.max_rect().top());
    let mut pressed = None;
    let margin = stage.len(stage.pick(40.0, 16.0));
    let middle = stage.at(0.0, stage.pick(44.0, 23.0)).y;
    let gap = stage.len(stage.pick(18.0, 8.0));
    let painter = ui.painter().clone();
    // The row goes to the window's edges, also where the small sheet doesn't.
    let across = if stage.small { ui.max_rect() } else { stage.frame };
    let start = across.left() + margin;
    let end = across.right() - margin;

    let tall = stage.len(stage.pick(36.0, 30.0)).max(26.0);
    let back_wide = stage.len(stage.pick(136.0, 34.0)).max(stage.pick(112.0, 28.0));
    let back = Rect::from_min_size(pos2(start, middle - tall / 2.0), vec2(back_wide, tall));
    let all = Action::new("All games", "", kit::pal::cyan()).quiet().shows(stage.pick("‹ All games", "‹"));
    if action_button(ui, stage, back, &all, moves) {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(ALL_GAMES), true));
        pressed = Some(Top::AllGames);
    }

    let names: Vec<&str> = row.modes.iter().map(|(long, _)| *long).collect();
    let faces: Vec<&str> = row.modes.iter().map(|(long, short)| stage.pick(*long, *short)).collect();
    let switch_wide = if names.len() > 1 { switch_widths(&painter, stage, &faces).iter().sum() } else { 0.0 };
    let wide = |name: &str| {
        let style = Type::name(stage, stage.pick(15.0, 12.0));
        (painter.layout_job(job(name, &style, style.font.size, kit::pal::text())).size().x + 20.0).max(stage.len(stage.pick(86.0, 70.0)))
    };
    let right = row.right.map_or(0.0, wide);
    let also_wide = |faces: &[&str]| faces.iter().map(|face| wide(face) + gap).sum::<f32>();
    // In a narrow window the book's key and the room's sound say less.
    let brief: Vec<&str> = match (row.also, row.book) {
        ([name], Some(_)) => vec![name.strip_prefix("Room ").unwrap_or(name)],
        ([_, _, ..], _) => row.also.iter().map(|name| brief_of(name)).collect(),
        _ => row.also.to_vec(),
    };
    let booked = |words: &str| row.book.map_or(0.0, |have| painter.layout_job(book_job(stage, words, have)).size().x + 20.0 + gap);
    let (long, short) = (booked("Rare hands"), booked("Hands"));
    let button = right + also_wide(&brief);
    let button_gap = if row.right.is_some() { gap } else { 0.0 };

    // The title is written smaller before anything is crowded out.
    let title_size = stage.len(stage.pick(44.0, 29.0)).max(20.0);
    let title_room = end - back.right() - 3.0 * gap - switch_wide - button - short - 180.0;
    let (title_size, _) = fit::shrink(title_size, 18.0, title_room, |size| painter.layout_no_wrap(row.title.to_owned(), kit::script(size), kit::pal::warm_white()).size().x);
    let galley = painter.layout_no_wrap(row.title.to_owned(), kit::script(title_size), kit::pal::warm_white());
    let at = pos2(back.right() + gap, middle - galley.size().y / 2.0);
    let title_end = at.x + galley.size().x;
    kit::paint::glow_galley(&painter, at, &galley, kit::pal::coral_glow());
    named(ui, Rect::from_min_size(at, galley.size()), row.title);
    painter.galley(at, galley, kit::pal::warm_white());

    // The purse as it would be written with all the room there is.
    let sizes = purse_sizes(stage);
    let wants = purse::wants(ui, &sizes, row.save);
    let drawn = if stage.small { stage.at(456.0, 0.0).x } else { stage.at(stage.w - 420.0, 0.0).x };
    // With the book's key the row is full: the purse may then stand further
    // out than the stage, up to the page's own edge.
    let edge = if row.book.is_some() { end.max(ui.max_rect().right() - margin) } else { end };

    // Beside a long purse the switch says its short names, so that the
    // number stays on one line.
    let mut x = title_end + gap;
    let (mut faces, mut switch_wide) = (faces, switch_wide);
    if switch_wide > 0.0 {
        if x + switch_wide + gap + short + also_wide(&brief) + right + button_gap + wants > edge || x + switch_wide > door {
            faces = row.modes.iter().map(|(_, short)| *short).collect();
            switch_wide = switch_widths(&painter, stage, &faces).iter().sum();
        }
        if let Some(i) = switch(ui, stage, pos2(x, middle), &faces, &names, row.chosen) {
            pressed = Some(Top::Mode(i));
        }
        x += switch_wide + gap;
    }

    // Room for the three keys beside the whole purse.
    let space = edge - x - button_gap - wants - right;
    // In a small window two keys at their full length would lie on the arch in
    // the middle of the page.
    let (book, book_words, face): (f32, &str, &[&str]) = if stage.small && row.also.len() > 1 {
        (short, "Hands", &brief[..])
    } else if long + also_wide(row.also) <= space {
        (long, "Rare hands", row.also)
    } else if short + also_wide(row.also) <= space {
        (short, "Hands", row.also)
    } else {
        (short, "Hands", &brief[..])
    };
    let also = also_wide(face);
    let end = (x + book + right + also + button_gap + wants).clamp(end, edge);
    // The book stands before the other two, which stay where they were.
    let (left, room) = right_side(end, drawn - book, x, book + right + also, button_gap, wants);
    if let Some(have) = row.book {
        let rect = Rect::from_min_size(pos2(left, middle - tall / 2.0), vec2(book - gap, tall));
        let name = "Rare hands, your little book";
        if action_button(ui, stage, rect, &Action::new(name, "", kit::pal::cyan()).quiet().shows(""), moves) {
            pressed = Some(Top::Book);
        }
        let galley = painter.layout_job(book_job(stage, book_words, have));
        painter.galley(rect.center() - galley.size() / 2.0, galley, kit::pal::text());
    }
    let left = left + book;
    let mut x = left;
    for (i, (name, face)) in row.also.iter().zip(face).enumerate() {
        let rect = Rect::from_min_size(pos2(x, middle - tall / 2.0), vec2(wide(face), tall));
        x += wide(face) + gap;
        if action_button(ui, stage, rect, &Action::new(name, "", kit::pal::cyan()).quiet().shows(face), moves) {
            pressed = Some(Top::Also(i));
        }
    }
    if let Some(name) = row.right {
        let rect = Rect::from_min_size(pos2(left + also, middle - tall / 2.0), vec2(right, tall));
        if action_button(ui, stage, rect, &Action::new(name, "", kit::pal::cyan()).quiet(), moves) {
            pressed = Some(Top::Right);
        }
    }
    let at = pos2(end, stage.at(0.0, stage.pick(14.0, 2.0)).y);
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
    /// At the left, on a short line of his own (Hold'em).
    pub fn beside(stage: &Stage) -> Ledge {
        let x0 = stage.cx() - stage.span() / 2.0;
        if stage.small {
            Ledge { foot: pos2(x0 + 82.0, 326.0), height: 100.0, line: (x0, x0 + 164.0), bubble: (pos2(x0, 172.0), 164.0) }
        } else {
            Ledge { foot: pos2(x0 + 100.0, 470.0), height: 112.0, line: (x0, x0 + 200.0), bubble: (pos2(x0, 304.0), 220.0) }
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
    hairline(ui, stage, ledge.line, ledge.foot.y, violet.gamma_multiply(0.6));
    let Some(says) = says else { return };
    let (corner, most) = ledge.bubble;
    let mut style = Type::body(stage, stage.pick(16.0, 14.0));
    style.font = kit::walrus::font(stage.font(kit::walrus::units(says, stage.pick(14.5, 12.5))));
    let pad = vec2(0.8, 0.5) * style.font.size;
    let galley = lines_galley(painter, stage.len(most) - 2.0 * pad.x, 8, says, &style, kit::walrus::ink(), Align::Min);
    let mut bubble = Rect::from_min_size(stage.at(corner.x, corner.y), galley.size() + 2.0 * pad);
    // Under the purse, however far down that reaches.
    if let Some(purse) = purse_place(ui) {
        if bubble.intersects(purse) {
            bubble = bubble.translate(vec2(0.0, purse.bottom() + 3.0 - bubble.top()));
        }
    }
    painter.rect_filled(bubble, kit::radius::BUTTON, kit::look().ground);
    painter.rect_stroke(bubble, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), StrokeKind::Inside);
    painter.galley(bubble.min + pad, galley, kit::walrus::ink());
    named(ui, bubble, says);
}

// ------------------------------------------------ Lines, numbers, plates ---

/// How it ended: large glowing words centred on `dx` from the middle at `y`,
/// and a plain sentence under them. `shown`: 0 to 1, as it comes up.
#[allow(clippy::too_many_arguments)]
pub(in crate::shell) fn headline(ui: &egui::Ui, stage: &Stage, dx: f32, y: f32, room: f32, label: &str, line: &str, color: Color32, shown: f32) {
    if shown <= 0.0 {
        return;
    }
    let ease = 1.0 - (1.0 - shown.min(1.0)).powi(3);
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(ease);
    let mut style = Type::name(stage, stage.pick(40.0, 25.0)).glowing();
    style.spacing = 0.08;
    let top = words(&painter, stage.mid(dx, y), Align2::CENTER_TOP, stage.len(room), label, &style, color);
    named(ui, top, label);
    if !line.is_empty() {
        let under = pos2(top.center().x, top.bottom() + stage.len(stage.pick(5.0, 2.0)));
        let said = paragraph(&painter, under, Align2::CENTER_TOP, stage.len(room), 2, line, &Type::body(stage, stage.pick(18.0, 14.0)), kit::pal::text());
        named(ui, said, line);
    }
}

// ------------------------------------------------------- Chips and cards ---

/// An arc of a circle, turns from the right going down.
fn arc(c: Pos2, r: f32, from: f32, part: f32) -> Vec<Pos2> {
    (0..=6).map(|i| c + Vec2::angled((from + part * i as f32 / 6.0) * TAU) * r).collect()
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
/// 2, star 3), or its back (`None`), as `look` has them.
pub(in crate::shell) fn card(painter: &Painter, rect: Rect, face: Option<(&str, u8)>, shade: Shade, look: &Look) {
    let Some((rank, suit)) = face else {
        if !decks::paint_back(painter, rect, look, Default::default()) {
            plain_back(painter, rect);
        }
        return;
    };
    let pose = kit::sprite::Pose { alpha: if shade == Shade::Dim { 0.45 } else { 1.0 }, ..Default::default() };
    if decks::paint_face(painter, rect, look, rank, suit, pose) {
        // Only the winning cards glow.
        if shade == Shade::Lit {
            kit::paint::neon_rect(painter, rect, (rect.width() * 0.024).max(2.0), kit::pal::mint(), 0.8);
        }
        return;
    }
    let w = rect.width();
    let dim = shade == Shade::Dim;
    let edge = if shade == Shade::Lit { kit::pal::mint() } else { kit::pal::muted().gamma_multiply(if dim { 0.35 } else { 0.95 }) };
    painter.rect_filled(rect, w * 0.13, kit::look().ground);
    // Only the winning cards glow.
    let glow = if shade == Shade::Lit { 0.8 } else { 0.0 };
    kit::paint::neon_rect(painter, rect, (w * 0.016).max(1.3), edge, glow);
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

/// A card's back as thin as its front: it doesn't glow.
fn plain_back(painter: &Painter, rect: Rect) {
    let w = rect.width();
    let violet = kit::pal::violet();
    painter.rect_filled(rect, w * 0.13, kit::look().ground);
    painter.rect_stroke(rect, w * 0.13, Stroke::new((w * 0.016).max(1.3), violet.gamma_multiply(0.8)), StrokeKind::Inside);
    let ink = Stroke::new((w * 0.022).max(1.0), violet.gamma_multiply(0.55));
    // An igloo: the dome, its floor and the door.
    let floor = rect.center() + vec2(0.0, w * 0.13);
    let dome = |r: f32, from: Pos2| Shape::line((0..=16).map(|i| from + Vec2::angled(TAU / 2.0 * (1.0 + i as f32 / 16.0)) * r).collect(), ink);
    painter.add(dome(w * 0.27, floor));
    painter.add(dome(w * 0.09, floor + vec2(w * 0.07, 0.0)));
    painter.line_segment([floor - vec2(w * 0.32, 0.0), floor + vec2(w * 0.32, 0.0)], ink);
}

/// The place of a card still to come: dashed, with what it will be.
pub(in crate::shell) fn card_place(painter: &Painter, stage: &Stage, rect: Rect, label: &str) {
    fit::dashed(painter, rect, rect.width() * 0.11, 1.5, kit::look().line);
    paragraph(painter, rect.center(), Align2::CENTER_CENTER, rect.width() - 8.0, 3, label, &Type::body(stage, 16.0), kit::pal::muted());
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
        assert_eq!(s.span(), 1040.0);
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
                    let row = TopRow { title: "Igloo Hold'em", modes: &[("Solo", "Solo"), ("Friends' table", "Friends")], chosen: 0, right: Some("Leave game"), also: &["Room sound off"], save: &save, note: Some(("not used here, this table has its own chips", kit::pal::muted())), book: None };
                    assert_eq!(top_row(ui, &s, &row, true), None);
                    ledge(ui, &s, &Ledge::beside(&s), Walrus::Calm, Some("Evening. How much are you in for?"), false);
                    assert!(!action_button(ui, &s, s.mid_area(-100.0, 300.0, 200.0, 80.0), &Action::new("Hit", "take a card", kit::pal::mint()), true));
                    assert!(!action_button(ui, &s, s.mid_area(-45.0, 400.0, 90.0, 40.0), &Action::new("Split", "", kit::pal::violet()).cant("needs two equal cards"), true));
                    headline(ui, &s, 0.0, 350.0, 600.0, "You win 1.8B", "Your 19 beats his 18.", kit::pal::mint(), 1.0);
                    card(ui.painter(), s.area(0.0, 0.0, 80.0, 112.0), Some(("10", 1)), Shade::Dim, &Default::default());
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
