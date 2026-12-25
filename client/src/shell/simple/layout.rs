//! Where everything of the simple Banada stands, worked out from the window's
//! shape and nothing else, so a test can walk every size. `home` and `reveal`
//! only paint what this says.
//!
//! Numbers are the drawing's units. A wide window has the words and the button
//! on the left and the slab (`world`) on the right; a taller one stacks them,
//! with Mr. Walrus's words over him or, where it is low, beside the slab. What
//! he may say is always kept free, so nothing moves when he speaks. Text is
//! never under `LEAST_TEXT` points and nothing to press under `LEAST_PRESS`.

use banada_ui::{self as kit, mono, mono_bold, script, text_medium, text_strong};
use eframe::egui::{self, pos2, text::LayoutJob, vec2, Align, Color32, FontId, Pos2, Rect, Vec2};

use super::{
    home::{View, Walrus, AMBER, CYAN, INK, MINT, SOFT, TEXT, VIOLET, WARM, WHITE},
    vox::Fit,
    words, world, Gate,
};
use crate::features::SignState;

pub const LEAST_TEXT: f32 = 13.0;
pub const LEAST_PRESS: f32 = 36.0;
/// The lights' own drawing: its width, and the narrowest there is of it.
const WIDE: f32 = 1920.0;
const NARROW: f32 = 1574.0;
const TALL: f32 = 1080.0;
/// What the title bar takes of it.
pub const TITLE: f32 = 36.0;
/// A page at least this many times wider than high has its two halves side
/// by side, and the lights of `reveal` as drawn.
const SIDE_BY_SIDE: f32 = 1.2;
const LIGHTS_WIDE: f32 = 1.45;

/// How big a text comes out.
pub type Measure<'a> = dyn Fn(LayoutJob) -> Vec2 + 'a;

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
    pub fn new(rect: Rect, k: f32) -> Stage {
        Stage { rect, k, width: rect.width() / k, height: rect.height() / k + TITLE }
    }

    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.rect.left() + x * self.k, self.rect.top() + (y - TITLE) * self.k)
    }

    /// The same, with `y` from the page's top.
    fn over(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + vec2(x, y) * self.k
    }

    pub fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h) * self.k)
    }

    /// How much lower the ground is in a window taller than the drawings'.
    pub fn drop(&self) -> f32 {
        (self.height - TALL).max(0.0)
    }

    /// A text size of the drawings', never too small to read.
    pub fn size(&self, units: f32) -> f32 {
        (units * self.k).max(LEAST_TEXT)
    }

    /// The height of something to press.
    fn press(&self, units: f32) -> f32 {
        (units * self.k).max(LEAST_PRESS)
    }
}

/// A text and where it goes.
#[derive(Clone)]
pub struct Line {
    pub job: LayoutJob,
    /// Where the galley is painted: its left, or its middle for centred text.
    pub at: Pos2,
    pub rect: Rect,
}

impl Line {
    fn moved(&mut self, by: Vec2) {
        self.at += by;
        self.rect = self.rect.translate(by);
    }
}

#[derive(Clone, Copy)]
enum Anchor {
    LeftTop,
    CenterTop,
    Center,
}

fn job(words: &str, font: FontId, color: Color32, wrap: f32) -> LayoutJob {
    LayoutJob::simple(words.to_owned(), font, color, wrap)
}

/// His letters are wider than the body text the corner was drawn with.
const WALRUS_SIZE: f32 = 0.85;

fn walrus_job(words: &str, size: f32, wrap: f32) -> LayoutJob {
    let mut job = job(words, kit::walrus::font(size), WARM, wrap);
    job.sections.iter_mut().for_each(|s| s.format.line_height = Some(size * kit::walrus::LEADING));
    job
}

/// Capitals with a little air between them, as on a key.
fn lettered(words: &str, font: FontId, color: Color32, air: f32) -> LayoutJob {
    kit::spaced_job(&words.to_uppercase(), font, color, air)
}

fn spaced(words: &str, font: FontId, color: Color32) -> LayoutJob {
    kit::spaced_job(&words.to_uppercase(), font, color, 0.12)
}

/// Lines `height` points apart.
fn leading(mut job: LayoutJob, height: f32) -> LayoutJob {
    for section in &mut job.sections {
        section.format.line_height = Some(height);
    }
    job
}

fn line(measure: &Measure, mut job: LayoutJob, at: Pos2, anchor: Anchor) -> Line {
    if !matches!(anchor, Anchor::LeftTop) {
        job.halign = Align::Center;
    }
    let size = measure(job.clone());
    let (min, paint) = match anchor {
        Anchor::LeftTop => (at, at),
        Anchor::CenterTop => (at - vec2(size.x / 2.0, 0.0), at),
        Anchor::Center => (at - size / 2.0, at - vec2(0.0, size.y / 2.0)),
    };
    Line { job, at: paint, rect: Rect::from_min_size(min, size) }
}

/// One line, made smaller until it fits `width` (never under `LEAST_TEXT`),
/// with its middle at `at`.
#[allow(clippy::too_many_arguments)]
pub fn fitted(measure: &Measure, words: &str, font: impl Fn(f32) -> FontId, size: f32, air: f32, color: Color32, width: f32, at: Pos2) -> Line {
    let of = |size: f32| kit::spaced_job(words, font(size), color, air);
    let wide = measure(of(size)).x;
    let job = of(if wide > width { (size * width / wide).max(LEAST_TEXT) } else { size });
    let half = measure(job.clone()) / 2.0;
    line(measure, job, at - half, Anchor::LeftTop)
}

/// Something to press with words on it.
pub struct Button {
    pub rect: Rect,
    pub label: Line,
}

/// An underlined link: what takes the click, and the words.
pub struct Link {
    pub hit: Rect,
    pub label: Line,
}

fn link(measure: &Measure, s: &Stage, center: Pos2, words: &str, units: f32, color: Color32) -> Link {
    let label = line(measure, job(words, text_medium(s.size(units)), color, f32::INFINITY), center, Anchor::Center);
    let hit = Rect::from_center_size(center, vec2(label.rect.width() + 12.0, (label.rect.height() + 16.0 * s.k).max(LEAST_PRESS)));
    Link { hit, label }
}

/// Instead of the button while something downloads.
pub struct Working {
    /// All of it.
    pub rect: Rect,
    pub big: Line,
    pub small: Line,
    /// The switch: what takes the click, the track and its words.
    pub hit: Rect,
    pub track: Rect,
    pub label: Line,
}

/// One of the other useful places.
pub struct Tool {
    /// Which of the four.
    pub n: usize,
    pub button: Button,
    pub icon: Rect,
}

impl Tool {
    fn moved(&mut self, by: Vec2) {
        self.button.rect = self.button.rect.translate(by);
        self.button.label.moved(by);
        self.icon = self.icon.translate(by);
    }
}

/// Mr. Walrus's words, and the way to the ice.
pub struct Friend {
    pub who: Option<Line>,
    pub said: Option<Line>,
    pub small: Option<Line>,
    pub crack: Option<Button>,
    pub link: Link,
}

impl Friend {
    /// Who, what he says and what is under it, as one block.
    pub fn words(&self) -> Option<Rect> {
        let lines = [&self.who, &self.said, &self.small].into_iter().flatten().map(|l| l.rect);
        lines.chain(self.crack.iter().map(|c| c.rect)).reduce(|a, b| a.union(b))
    }

    fn moved(&mut self, by: Vec2) {
        for l in [&mut self.who, &mut self.said, &mut self.small].into_iter().flatten().chain(self.crack.as_mut().map(|c| &mut c.label)) {
            l.moved(by);
        }
        if let Some(crack) = &mut self.crack {
            crack.rect = crack.rect.translate(by);
            self.link.hit = self.link.hit.translate(by);
            self.link.label.moved(by);
        }
    }
}

/// The game's name in script: the middle of its left end, or its middle.
pub struct Word {
    pub at: Pos2,
    pub size: f32,
    pub rect: Rect,
}

pub struct Home {
    /// Points to a unit.
    pub stage: Stage,
    pub logo: Word,
    pub settings: Button,
    pub help: Button,
    pub word: Word,
    /// The big button (or "has to say yes").
    pub button: Option<Button>,
    pub under: Option<Line>,
    pub cancel: Option<Link>,
    pub working: Option<Working>,
    pub tools: Vec<Tool>,
    pub friend: Friend,
    /// Where the world's scene stands, and the ice and Mr. Walrus in it.
    pub fit: Fit,
    pub ice: Option<Rect>,
    #[cfg(test)]
    pub walrus: Rect,
}

/// Is something being downloaded, as the world shows it?
pub fn working(view: &View) -> Option<f32> {
    match &view.state {
        Some(SignState::Working { share, .. }) if view.gate == Gate::Open => Some(share.unwrap_or(0.0).clamp(0.0, 1.0)),
        _ => None,
    }
}

/// Script with the middle of its line at `y`, from `x` on or about it.
fn script_at(s: &Stage, measure: &Measure, words: &str, size: f32, at: Pos2, centered: bool) -> Word {
    let wide = measure(job(words, script(size), WARM, f32::INFINITY));
    // The letters: the script's line has much air over and under them.
    let left = if centered { at.x - wide.x / 2.0 } else { at.x };
    let rect = Rect::from_min_size(pos2(left, at.y - size * 0.42), vec2(wide.x, size * 0.86)).intersect(s.rect.expand(size));
    Word { at: pos2(left + wide.x / 2.0, at.y), size, rect }
}

/// The words left (`x` is their left) or in the middle (`x` is that).
struct Side {
    x: f32,
    middle: bool,
    /// The button's top, its size, and how wide the words may be.
    top: f32,
    size: Vec2,
    wrap: f32,
}

struct Sign {
    button: Option<Button>,
    under: Option<Line>,
    cancel: Option<Link>,
    working: Option<Working>,
}

fn sign(s: &Stage, measure: &Measure, view: &View, side: &Side) -> Sign {
    let Side { x, middle, top, size, wrap } = *side;
    let anchor = if middle { Anchor::CenterTop } else { Anchor::LeftTop };
    let wrap = wrap * s.k;
    let mut out = Sign { button: None, under: None, cancel: None, working: None };
    if working(view).is_some() {
        let Some(SignState::Working { left, words: doing, share }) = &view.state else { return out };
        let big = match left.map(words::minutes) {
            _ if left.is_some_and(|l| l.as_secs() < 50) => "Less than a minute left".to_owned(),
            Some(1) => "About 1 minute left".to_owned(),
            Some(n) => format!("About {n} minutes left"),
            None => doing.clone(),
        };
        // One line: smaller before it wraps.
        let units = s.size(44.0);
        let wide = measure(job(&big, mono_bold(units), WARM, f32::INFINITY)).x;
        let units = if wide > wrap { (units * wrap / wide * 0.98).max(LEAST_TEXT) } else { units };
        let at = s.over(x, top);
        let big = line(measure, job(&big, mono_bold(units), WARM, wrap), at, anchor);
        let small = if share.is_some_and(|p| p >= 1.0) { doing.as_str() } else { "Microsoft asks who you are, once." };
        let at = pos2(at.x, big.rect.bottom().max(s.over(x, top + 64.0).y));
        let small = line(measure, job(small, text_medium(s.size(24.0)), SOFT, wrap), at, anchor);
        let words = "Start the game when it\u{2019}s done";
        let label = job(words, text_medium(s.size(24.0)), TEXT, f32::INFINITY);
        let long = measure(label.clone());
        let knob = vec2((52.0 * s.k).max(44.0), (30.0 * s.k).max(26.0));
        let gap = 18.0 * s.k;
        let width = knob.x + gap + long.x;
        let hit = Rect::from_min_size(pos2(if middle { at.x - width / 2.0 } else { at.x }, small.rect.bottom() + 16.0 * s.k), vec2(width, LEAST_PRESS.max(long.y)));
        let track = Rect::from_min_size(pos2(hit.left(), hit.center().y - knob.y / 2.0), knob);
        let label = line(measure, label, pos2(track.right() + gap, hit.center().y - long.y / 2.0), Anchor::LeftTop);
        let rect = big.rect.union(small.rect).union(hit);
        out.working = Some(Working { rect, big, small, hit, track, label });
        return out;
    }
    let at = s.over(if middle { x - size.x / 2.0 } else { x }, top);
    let area = Rect::from_min_size(at, vec2(size.x * s.k, (size.y * s.k).max(LEAST_PRESS)));
    let room = area.width() - 40.0 * s.k;
    let label = if view.gate == Gate::Owner {
        let words = format!("{} has to say yes", capital(&view.owner));
        fitted(measure, &words, mono_bold, s.size(28.0), 0.0, AMBER, room, area.center())
    } else {
        let words = match &view.state {
            Some(SignState::Ready) => "Play",
            Some(SignState::Update) => "Update and play",
            Some(SignState::Failed(_)) => "Try again",
            Some(SignState::Asks) => "Continue",
            None if view.gate == Gate::Open => "Open Minecraft",
            _ => "Install and play",
        };
        fitted(measure, &words.to_uppercase(), mono_bold, s.size(32.0), 0.07, INK, room, area.center())
    };
    out.button = Some(Button { rect: area, label });
    let Some((strong, strong_color, rest)) = under_words(view) else { return out };
    let mut words = LayoutJob::default();
    let font = s.size(24.0);
    let format = |font_id: FontId, color| egui::TextFormat { font_id, color, line_height: Some(font * 1.4), ..Default::default() };
    words.append(&strong, 0.0, format(text_strong(font), strong_color));
    words.append(&rest, 0.0, format(text_medium(font), SOFT));
    words.wrap.max_width = wrap;
    let at = pos2(s.over(x, 0.0).x, area.bottom() + 38.0 * s.k);
    let mut under = line(measure, words, at, anchor);
    if view.in_browser && view.gate == Gate::SignIn {
        // After the words, on their line.
        let size = link(measure, s, Pos2::ZERO, "Cancel", 21.0, CYAN).label.rect.width();
        let gap = 16.0 * s.k;
        if middle {
            under.moved(vec2(-(size + gap) / 2.0, 0.0));
        }
        out.cancel = Some(link(measure, s, pos2(under.rect.right() + gap + size / 2.0, under.rect.center().y), "Cancel", 21.0, CYAN));
    }
    out.under = Some(under);
    out
}

fn top_buttons(s: &Stage, measure: &Measure) -> (Button, Button) {
    let button = |words: &str, right: f32| {
        let label = lettered(words, mono_bold(s.size(16.0)), TEXT, 0.07);
        let size = measure(label.clone());
        let area = Rect::from_min_size(pos2(right - size.x - 42.0 * s.k, s.over(0.0, 24.0).y), vec2(size.x + 42.0 * s.k, s.press(48.0)));
        let label = line(measure, label, area.center() - size / 2.0, Anchor::LeftTop);
        Button { rect: area, label }
    };
    let help = button("Request help", s.over(s.width - 44.0, 0.0).x);
    let settings = button("Settings", help.rect.left() - 16.0 * s.k);
    (settings, help)
}

/// The other places in a row that starts at 0, 0.
fn tools(s: &Stage, measure: &Measure, movies: bool) -> Vec<Tool> {
    let mut x = 0.0;
    ["Other mods", "Shared files", "My PC", "Movies & shows"]
        .into_iter()
        .enumerate()
        .filter(|(n, _)| *n != 3 || movies)
        .map(|(n, name)| {
            let label = lettered(name, mono_bold(s.size(17.0)), TEXT, 0.04);
            let size = measure(label.clone());
            let icon = (30.0 * s.k).max(20.0);
            let rect = Rect::from_min_size(pos2(x, 0.0), vec2(size.x + icon + 51.0 * s.k, s.press(62.0)));
            x = rect.right() + 18.0 * s.k;
            let icon = Rect::from_center_size(pos2(rect.left() + 16.0 * s.k + icon / 2.0, rect.center().y), Vec2::splat(icon));
            let label = line(measure, label, pos2(icon.right() + 13.0 * s.k, rect.center().y - size.y / 2.0), Anchor::LeftTop);
            Tool { n, button: Button { rect, label }, icon }
        })
        .collect()
}

/// What Mr. Walrus says, with its top left at 0, 0. The link stands with the
/// answers, or at 0, 0 when there are none.
fn friend(s: &Stage, measure: &Measure, walrus: &Walrus) -> Friend {
    let who = || line(measure, spaced(words::WHO, mono_bold(s.size(15.0)), VIOLET), Pos2::ZERO, Anchor::LeftTop);
    let said = |words: &str, who: &Line| line(measure, walrus_job(words, s.size(21.0), f32::INFINITY), pos2(0.0, who.rect.bottom() + 9.0 * s.k), Anchor::LeftTop);
    let mut out = Friend { who: None, said: None, small: None, crack: None, link: link(measure, s, Pos2::ZERO, words::WHO_IS_IT, 21.0, CYAN) };
    match walrus {
        Walrus::Greets => {
            let name = who();
            out.said = Some(said(words::FIRST, &name));
            out.who = Some(name);
        }
        Walrus::Quiet => {}
        Walrus::Away(name) => out.link = link(measure, s, Pos2::ZERO, &words::bring_back(name), 21.0, CYAN),
        Walrus::Offer { said: spoken, carries_on } => {
            let name = who();
            let spoken = said(spoken, &name);
            let mut small = words::OFFER.to_owned();
            if *carries_on {
                small = format!("{small}\n{}", words::CARRIES_ON);
            }
            let font = s.size(19.0);
            let small = line(measure, leading(job(&small, text_medium(font), SOFT, f32::INFINITY), font * 1.4), pos2(0.0, spoken.rect.bottom() + 12.0 * s.k), Anchor::LeftTop);
            let label = lettered(words::CRACK, mono_bold(s.size(18.0)), CYAN, 0.07);
            let size = measure(label.clone());
            let area = Rect::from_min_size(pos2(0.0, small.rect.bottom() + 18.0 * s.k), vec2(size.x + 54.0 * s.k, s.press(56.0)));
            let label = line(measure, label, area.center() - size / 2.0, Anchor::LeftTop);
            let width = link(measure, s, Pos2::ZERO, words::NOT_NOW, 21.0, SOFT).hit.width();
            out.link = link(measure, s, pos2(area.right() + 14.0 * s.k + width / 2.0, area.center().y), words::NOT_NOW, 21.0, SOFT);
            (out.who, out.said, out.small, out.crack) = (Some(name), Some(spoken), Some(small), Some(Button { rect: area, label }));
        }
    }
    out
}

/// The room his longest words need: the drawing's, or more where the letters
/// can't get smaller.
fn longest(s: &Stage, measure: &Measure) -> Vec2 {
    let all = friend(s, measure, &Walrus::Offer { said: words::downloading(None), carries_on: true });
    let rect = all.words().unwrap_or(Rect::NOTHING).union(all.link.hit);
    vec2(rect.right(), rect.bottom()) / s.k + vec2(0.0, KEY_EDGE)
}

/// How far a key's cap stands over its edge.
pub const KEY_EDGE: f32 = 6.0;

/// The whole of the simple Banada's first screen in a page of `rect`.
pub fn home(rect: Rect, view: &View, measure: &Measure) -> Home {
    let (w, h) = (rect.width(), rect.height());
    let shape = w / h;
    let wide = shape >= SIDE_BY_SIDE;
    // Squarer and taller windows have smaller words, so the world gets the room.
    let k = if wide {
        (h / 1044.0).min(w / 1560.0).min(if shape < 1.5 { (w / 1800.0).max(0.76) } else { f32::INFINITY })
    } else {
        (w / 1000.0).min(h / 1000.0).min((h / 1330.0).max(0.76))
    };
    let s = Stage::new(rect, k.clamp(0.05, 1.3));
    let (width, height) = (s.width, s.height - TITLE);
    let m = world::marks();
    let across = m.right - m.left;
    // The room past a comfortable width goes to both sides and the middle.
    let edge = (width - width.min(2320.0)) / 2.0;
    let margin = (44.0 + (width - 2.0 * edge - 1560.0) * 0.21).clamp(44.0, 126.0);

    let logo = script_at(&s, measure, "Banada", (44.0 * s.k).max(28.0), s.over(45.0, 45.0), false);
    let (settings, help) = top_buttons(&s, measure);
    let mut tools = tools(&s, measure, view.movies);
    let row = tools.iter().map(|t| t.button.rect).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
    let floor = height - 40.0 - row.height() / s.k;
    let mut slab = floor - 58.0;
    let talk = longest(&s, measure);
    let clear = 100.0f32.max((settings.rect.bottom() - rect.top()) / s.k + 24.0);

    let (scale, left, side, word, beside);
    if wide {
        let x = edge + margin;
        let inset = if width > 1700.0 { 50.0 } else { 36.0 };
        let room = width - edge - inset - (x + 700.0);
        let above = clear + talk.y + 16.0;
        scale = 1.16f32
            .min(room / across)
            .min((slab - 100.0) / (m.bottom - 225.0))
            .min((slab - above) / (m.bottom - m.walrus_top))
            .max(0.3);
        let spare = room - across * scale;
        left = width - edge - inset - across * scale - if spare > 60.0 { spare / 2.0 } else { 0.0 };
        // Up towards the middle, but his longest words stay clear of Settings.
        let at = (width - 36.0 - talk.x).min(left + (1500.0 - m.left) * scale);
        let under = tree_over(at, left, scale, &m);
        slab -= ((slab - 100.0 - (m.bottom - 225.0) * scale) * 0.4).min(slab - (m.bottom - under) * scale - above).clamp(-26.0, 150.0);
        let top = (height * 0.245).clamp(130.0, 320.0);
        word = script_at(&s, measure, "Minecraft", 182.0 * s.k, s.over(x - 1.0, top + 91.0), false);
        side = Side { x, middle: false, top: top + 246.0, size: vec2(560.0, 106.0), wrap: 640.0 };
        beside = false;
        let by = s.over(x, floor) - row.min;
        tools.iter_mut().for_each(|t| t.moved(by));
    } else {
        // Under the button's words, before anything of the scene.
        const HEAD: f32 = 184.0 + 128.0 + 44.0;
        let most = 1.06f32.min((width - 88.0) / across);
        let tall = m.bottom - m.walrus_top;
        let spare = (slab - 92.0 - HEAD - talk.y - 24.0 - tall * most).max(0.0);
        let top = 92.0 + (spare * 0.3).min(120.0);
        slab -= (spare * 0.35).min(150.0);
        let high = slab - top - HEAD;
        // His words over him if the window is tall, beside the slab if not.
        let over = most.min((high - talk.y - 24.0) / tall);
        let next = 1.06f32.min((width - 88.0 - talk.x - 40.0) / across).min(high / (m.bottom - 225.0));
        beside = next > over;
        scale = over.max(next).max(0.3);
        left = (width - across * scale - if beside { talk.x + 40.0 } else { 0.0 }) / 2.0;
        word = script_at(&s, measure, "Minecraft", 148.0 * s.k, s.over(width / 2.0, top + 74.0), true);
        side = Side { x: width / 2.0, middle: true, top: top + 184.0, size: vec2(520.0, 92.0), wrap: 800.0 };
        let by = s.over(width / 2.0 - row.width() / s.k / 2.0, floor) - row.min;
        tools.iter_mut().for_each(|t| t.moved(by));
    }
    let fit = Fit { origin: s.over(left - m.left * scale, slab - m.bottom * scale), scale: scale * s.k };
    let sign = sign(&s, measure, view, &side);

    let mut friend = friend(&s, measure, &view.walrus);
    if let Some(words) = friend.words() {
        let size = words.union(if friend.crack.is_some() { friend.link.hit } else { words }).max.to_vec2() / s.k + vec2(0.0, if friend.crack.is_some() { KEY_EDGE } else { 0.0 });
        let at = if beside {
            vec2(left + across * scale + 34.0, slab - (m.bottom - 560.0) * scale - size.y * 0.62)
        } else {
            let right = if wide { width - if width > 1700.0 { 44.0 } else { 36.0 } - edge * 0.2 } else { width - 34.0 };
            let x = (left + (1500.0 - m.left) * scale).min(right - size.x);
            let under = slab - (m.bottom - tree_over(x, left, scale, &m)) * scale;
            vec2(x, (under - if friend.crack.is_some() { 14.0 } else { 16.0 } - size.y).max(clear - 8.0))
        };
        friend.moved(s.over(at.x, at.y) - Pos2::ZERO);
    }
    if friend.crack.is_none() {
        // Under what it is about, clear of the row beside it.
        let about = if matches!(view.walrus, Walrus::Away(_)) { m.walrus.x } else { m.ice_x };
        let half = friend.link.hit.width() / 2.0;
        let mut at = pos2(fit.at(pos2(about, 0.0)).x, s.over(0.0, slab + 26.0).y);
        if wide {
            let row = tools.last().map_or(0.0, |t| t.button.rect.right());
            at.x = at.x.max(row + 12.0 + half);
        } else {
            at.y = at.y.min(s.over(0.0, floor).y - 2.0 - LEAST_PRESS / 2.0);
        }
        at.x = at.x.min(rect.right() - 8.0 - half);
        friend.link.hit = friend.link.hit.translate(at - Pos2::ZERO);
        friend.link.label.moved(at - Pos2::ZERO);
    }
    #[cfg(test)]
    let walrus = fit.area(Rect::from_min_max(m.walrus - vec2(125.0, m.walrus.y - m.walrus_top - 14.0), m.walrus + vec2(145.0, 0.0)));
    let ice = (!matches!(view.walrus, Walrus::Away(_))).then(|| fit.area(world::ice_area()));
    let Sign { button, under, cancel, working } = sign;
    Home { stage: s, logo, settings, help, word, button, under, cancel, working, tools, friend, fit, ice, #[cfg(test)] walrus }
}

/// How low words from `x` on may reach in the scene: to Mr. Walrus's head, or
/// to a tree where they stand over one.
fn tree_over(x: f32, left: f32, scale: f32, m: &world::Marks) -> f32 {
    let at = |scene: f32| left + (scene - m.left) * scale;
    if x < at(1190.0) {
        232.0
    } else if x < at(1385.0) {
        325.0f32.min(m.walrus_top)
    } else {
        m.walrus_top
    }
}

/// The line under the button: what is said strongly, and the rest.
fn under_words(view: &View) -> Option<(String, Color32, String)> {
    let plain = |words: &str| (String::new(), WARM, words.to_owned());
    Some(match view.gate {
        Gate::Owner => plain("You\u{2019}re signed in. This starts by itself once you\u{2019}re let in."),
        Gate::SignIn if view.in_browser => plain("Go on in your web browser\u{2026}"),
        Gate::SignIn => match &view.problem {
            Some(why) => plain(why),
            None => ("Discord asks if it\u{2019}s you. ".to_owned(), WARM, "Then it downloads and starts.".to_owned()),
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
    })
}

/// "the owner" at the start of a button.
fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

// ------------------------------------------------------------- The reveal ---

#[derive(Clone, Copy)]
pub struct Figure {
    pub foot: Pos2,
    pub width: f32,
    pub rect: Rect,
}

fn figure(s: &Stage, x: f32, base: f32, width: f32, tall: f32) -> Figure {
    let (foot, width) = (s.at(x, base), width * s.k);
    Figure { foot, width, rect: Rect::from_min_max(foot - vec2(width / 2.0, width * tall), foot + vec2(width / 2.0, 0.0)) }
}

/// Mr. Walrus's height for his width.
const WALRUS_TALL: f32 = 0.74;

fn walrus(s: &Stage, x: f32, base: f32, width: f32) -> Figure {
    figure(s, x, base, width, WALRUS_TALL)
}

/// What stands over the village in the reveal: the buddy, the signpost as it
/// will be, the sign small in the corner and "Come in".
pub struct Reveal {
    pub stage: Stage,
    /// Where the buddy stands (units).
    pub cx: f32,
    /// The buddy's foot (units) and size.
    pub foot: f32,
    pub buddy: Rect,
    /// The signpost.
    pub panel: Rect,
    /// The sign's card: its left (units).
    pub card_x: f32,
    pub card: Rect,
    /// The name in script: its middle and size.
    pub name_at: Pos2,
    pub name_size: f32,
    pub name: Rect,
    pub who: Line,
    pub said: Line,
    pub walrus: Figure,
    pub come_in: Button,
}

/// `beside`: how wide the signpost is, in points.
pub fn reveal(rect: Rect, beside: f32, name: &str, said: &str, measure: &Measure) -> Reveal {
    let wide = rect.width() >= rect.height() * LIGHTS_WIDE;
    let k = if wide { (rect.height() / (TALL - TITLE)).min(rect.width() / NARROW) } else { (rect.width() / 1150.0).min(rect.height() / 1380.0) };
    let s = Stage::new(rect, k.max(0.05));
    let drop = s.drop();
    let post = beside / s.k;
    let spare = s.width - WIDE;
    // Where the buddy stands, how big it is, and where his corner is.
    let (cx, foot, grow, walrus_x, walrus_base, walrus_w, words_x, wrap, words_top, button_top) = if wide {
        let cx = 1040.0 + spare * if spare < 0.0 { 0.75 } else { 0.5 };
        let grow = (1.0 + drop / 700.0).min(1.3);
        let walrus_x = 1755.0 + s.width - WIDE;
        (cx, 912.0 + drop, grow.min((walrus_x - 395.0 - cx - 6.0) / 215.0).max(0.9), walrus_x, 1050.0 + drop, 330.0, walrus_x - 395.0, 250.0, 882.0 + drop, 996.0 + drop)
    } else {
        let cx = (post + s.width) / 2.0;
        // His corner is a band of its own along the bottom.
        let bottom = s.height;
        let grow = (1.0 + (s.height - TITLE - 1380.0).max(0.0) / 900.0).min((s.width - post - 40.0) / 430.0).min(1.5);
        (cx, bottom - 432.0, grow, s.width - 190.0, bottom - 12.0, 340.0, post + 38.0, s.width - post - 38.0 - 380.0, bottom - 210.0, bottom - 340.0)
    };
    let size = 430.0 * grow;
    let buddy = s.area(cx - size / 2.0, foot - size, size, size);
    let panel = Rect::from_min_size(rect.min, vec2(beside, rect.height()));
    let card_x = 1520.0 + s.width - WIDE;
    let card_x = if wide { card_x } else { s.width - 400.0 };
    let card = s.area(card_x, 70.0, 360.0, 220.0);

    // The name: over the buddy, never into the card or off the page.
    let top = foot - size;
    let name_y = if wide { 268.0 + drop * 0.4 } else { (290.0 + top + 40.0) / 2.0 };
    // As high as there is room for between the sign's card and the buddy.
    let tallest = if wide { 2.0 * (top + 40.0 - name_y).max(120.0) } else { top + 40.0 - 290.0 };
    let widest = (760.0f32).min(2.0 * (cx - post - 28.0)).min(2.0 * (s.width - 20.0 - cx));
    let measured = |units: f32| measure(job(name, script(units * s.k), WHITE, f32::INFINITY));
    let most = measured(270.0);
    let fit = |wide: f32, tall: f32| 270.0 * (wide * s.k / most.x).min(tall * s.k / most.y).min(1.0);
    // Two ways past the card: low enough to go under it, or narrow enough to
    // stand beside it. Whichever leaves the name bigger.
    let under = fit(widest, tallest.min(2.0 * (name_y - 290.0).max(0.0)));
    let beside = fit(widest.min(2.0 * (card_x - 16.0 - cx)), tallest);
    let units = under.max(beside);
    let name_size = (units * s.k).max(LEAST_TEXT);
    let name_at = s.at(cx, name_y);
    let name_rect = Rect::from_center_size(name_at, measured(units));

    let walrus = walrus(&s, walrus_x, walrus_base, walrus_w);
    let x = s.at(words_x, 0.0).x;
    let mut who = line(measure, spaced(words::WHO, mono(s.size(17.0)), VIOLET), pos2(x, s.at(0.0, words_top).y), Anchor::LeftTop);
    let font = s.size(28.0 * WALRUS_SIZE);
    let mut spoken = line(measure, walrus_job(said, font, wrap * s.k), pos2(x, who.rect.bottom() + 10.0 * s.k), Anchor::LeftTop);
    let over = (spoken.rect.bottom() - (rect.bottom() - 8.0)).max(0.0);
    // Right beside him in his own band too.
    let near = if wide { 0.0 } else { (walrus.rect.left() - 44.0 * s.k - who.rect.right().max(spoken.rect.right())).max(0.0) };
    for l in [&mut who, &mut spoken] {
        l.moved(vec2(near, -over));
    }

    let words = "Come in";
    let label = spaced(words, mono(s.size(20.0)), CYAN);
    let text_size = measure(label.clone());
    let area = Rect::from_min_size(s.at(cx - 130.0, button_top), vec2(260.0 * s.k, s.press(58.0)));
    let area = area.translate(vec2(0.0, -(area.bottom() - (rect.bottom() - (14.0 + KEY_EDGE) * s.k)).max(0.0)));
    let label = line(measure, label, area.center() - text_size / 2.0, Anchor::LeftTop);
    let come_in = Button { rect: area, label };

    Reveal { stage: s, cx, foot, buddy, panel, card_x, card, name_at, name_size, name: name_rect, who, said: spoken, walrus, come_in }
}
