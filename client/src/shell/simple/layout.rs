//! Where everything of the simple Banada stands, worked out from the window's
//! shape and nothing else, so a test can walk every size. `home` and `reveal`
//! only paint what this says.
//!
//! Numbers are the drawings' units (a 1920 x 1080 window, title bar and all).
//! A wide window has the sign on the left and Mr. Walrus on the right, as
//! drawn; a squarer or taller one stacks them, so its height goes to a bigger
//! sign, a lower walrus and more air, never to a dead middle. Text is never
//! under `LEAST_TEXT` points and nothing to press under `LEAST_PRESS`.

use banada_ui::{self as kit, mono, script, text, text_medium, text_strong};
use eframe::egui::{self, pos2, text::LayoutJob, vec2, Align, Color32, FontId, Pos2, Rect, Vec2};

use super::{
    home::{View, Walrus, AMBER, CYAN, INK, MINT, MUTED, SOFT, VIOLET, WHITE},
    words, Gate,
};
use crate::features::SignState;

pub const LEAST_TEXT: f32 = 13.0;
pub const LEAST_PRESS: f32 = 36.0;
/// The drawings' own width, and the narrowest one there is a drawing of.
pub const WIDE: f32 = 1920.0;
const NARROW: f32 = 1574.0;
const TALL: f32 = 1080.0;
/// What the title bar takes of it.
pub const TITLE: f32 = 36.0;
/// A page at least this many times wider than high stands as drawn.
const SIDE_BY_SIDE: f32 = 1.45;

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
        Stage {
            rect,
            k,
            width: rect.width() / k,
            height: rect.height() / k + TITLE,
        }
    }

    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        pos2(
            self.rect.left() + x * self.k,
            self.rect.top() + (y - TITLE) * self.k,
        )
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

#[derive(Clone, Copy)]
enum Anchor {
    LeftTop,
    CenterTop,
    Center,
}

fn job(words: &str, font: FontId, color: Color32, wrap: f32) -> LayoutJob {
    LayoutJob::simple(words.to_owned(), font, color, wrap)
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
    Line {
        job,
        at: paint,
        rect: Rect::from_min_size(min, size),
    }
}

/// One line, made smaller until it fits `width` (never under `LEAST_TEXT`).
fn fitted(
    measure: &Measure,
    words: &str,
    font: impl Fn(f32) -> FontId,
    size: f32,
    color: Color32,
    width: f32,
    at: Pos2,
) -> Line {
    let wide = measure(job(words, font(size), color, f32::INFINITY)).x;
    let size = if wide > width {
        (size * width / wide).max(LEAST_TEXT)
    } else {
        size
    };
    line(
        measure,
        job(words, font(size), color, width),
        at,
        Anchor::Center,
    )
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

fn link(
    measure: &Measure,
    s: &Stage,
    center: Pos2,
    words: &str,
    units: f32,
    color: Color32,
) -> Link {
    let label = line(
        measure,
        job(words, text_medium(s.size(units)), color, f32::INFINITY),
        center,
        Anchor::Center,
    );
    let hit = Rect::from_center_size(
        center,
        vec2(
            label.rect.width() + 12.0,
            (label.rect.height() + 16.0 * s.k).max(LEAST_PRESS),
        ),
    );
    Link { hit, label }
}

/// The board of the sign: where, how big, and how many points one of its units
/// is.
pub struct Board {
    pub rect: Rect,
    pub k: f32,
}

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

pub struct Picture {
    /// Which of the four.
    pub n: usize,
    pub area: Rect,
    /// The sticker's middle, bottom and width.
    pub foot: Pos2,
    pub width: f32,
    pub name: Line,
}

/// A figure standing: the middle of its bottom, its width, and what it covers.
#[derive(Clone, Copy)]
pub struct Figure {
    pub foot: Pos2,
    pub width: f32,
    pub rect: Rect,
}

fn figure(s: &Stage, x: f32, base: f32, width: f32, tall: f32) -> Figure {
    let (foot, width) = (s.at(x, base), width * s.k);
    Figure {
        foot,
        width,
        rect: Rect::from_min_max(
            foot - vec2(width / 2.0, width * tall),
            foot + vec2(width / 2.0, 0.0),
        ),
    }
}

/// Mr. Walrus's height for his width, and the ice's.
const WALRUS_TALL: f32 = 0.74;
const ICE_TALL: f32 = 1.05;

fn walrus(s: &Stage, x: f32, base: f32, width: f32) -> Figure {
    figure(s, x, base, width, WALRUS_TALL)
}

fn ice(s: &Stage, x: f32, base: f32, width: f32) -> Figure {
    figure(s, x, base, width, ICE_TALL)
}

/// Mr. Walrus, the ice and his words.
pub struct Friend {
    pub who: Option<Line>,
    pub said: Option<Line>,
    pub small: Option<Line>,
    pub crack: Option<Button>,
    pub link: Link,
    pub ice: Option<Figure>,
    pub walrus: Figure,
}

impl Friend {
    /// Who, what he says and what is under it, as one block.
    pub fn words(&self) -> Option<Rect> {
        let lines = [&self.who, &self.said, &self.small]
            .into_iter()
            .flatten()
            .map(|l| l.rect);
        lines
            .chain(self.crack.iter().map(|c| c.rect))
            .reduce(|a, b| a.union(b))
    }
}

pub struct Home {
    /// For the sky, the village (its ground at `800 + drop`) and the stars.
    pub stage: Stage,
    pub drop: f32,
    pub logo: Option<(Pos2, f32)>,
    pub settings: Button,
    pub help: Button,
    pub board: Board,
    /// The big button (or "has to say yes").
    pub button: Option<Button>,
    pub under: Option<Line>,
    pub cancel: Option<Link>,
    pub working: Option<Working>,
    pub pictures: Vec<Picture>,
    pub friend: Friend,
}

/// The line under the button: what is said strongly, and the rest.
fn under_words(view: &View) -> Option<(String, Color32, String)> {
    let plain = |words: &str| (String::new(), WHITE, words.to_owned());
    Some(match view.gate {
        Gate::Owner => {
            plain("You\u{2019}re signed in. This starts by itself once you\u{2019}re let in.")
        }
        Gate::SignIn if view.in_browser => plain("Go on in your web browser\u{2026}"),
        Gate::SignIn => match &view.problem {
            Some(why) => plain(why),
            None => (
                "Discord asks if it\u{2019}s you. ".to_owned(),
                WHITE,
                "Then it downloads and starts.".to_owned(),
            ),
        },
        Gate::Open => match &view.state {
            Some(SignState::Loading) => plain("Getting the list\u{2026}"),
            Some(SignState::Install) => plain("It downloads, then starts."),
            Some(SignState::Update) => plain("Your worlds stay."),
            Some(SignState::Failed(why)) => plain(why),
            Some(SignState::Asks) => plain("There is one thing to answer first."),
            Some(SignState::Ready) if view.offline => {
                plain("Couldn\u{2019}t check for updates. You can still play.")
            }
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

/// Where the sign's side stands: the middle of the board, its top, and its
/// scale against the drawing.
#[derive(Clone, Copy)]
struct Side {
    x: f32,
    top: f32,
    g: f32,
    /// The furthest a line under the button may reach to either side.
    half: f32,
}

struct Sign {
    board: Board,
    button: Option<Button>,
    under: Option<Line>,
    cancel: Option<Link>,
    working: Option<Working>,
}

/// Is something being downloaded, as the sign shows it?
pub fn working(view: &View) -> Option<f32> {
    match &view.state {
        Some(SignState::Working { share, .. }) if view.gate == Gate::Open => {
            Some(share.unwrap_or(0.0).clamp(0.0, 1.0))
        }
        _ => None,
    }
}

fn sign(s: &Stage, measure: &Measure, view: &View, side: Side) -> Sign {
    let Side { x, top, g, half } = side;
    let board = Board {
        rect: s.area(x - 540.0 * g, top, 1080.0 * g, 356.0 * g),
        k: s.k * g,
    };
    // The sign's own units, with the same floors.
    let sk = Stage { k: s.k * g, ..*s };
    let wrap = (1080.0 * g).min(half * 2.0) * s.k;
    let mut out = Sign {
        board,
        button: None,
        under: None,
        cancel: None,
        working: None,
    };
    let center = |y: f32| s.at(x, y);
    if working(view).is_some() {
        let Some(SignState::Working {
            left,
            words: doing,
            share,
        }) = &view.state
        else {
            return out;
        };
        let big = match left.map(words::minutes) {
            _ if left.is_some_and(|l| l.as_secs() < 50) => "Less than a minute left".to_owned(),
            Some(1) => "About 1 minute left".to_owned(),
            Some(n) => format!("About {n} minutes left"),
            None => doing.clone(),
        };
        let units = if left.is_some() { 58.0 } else { 46.0 };
        let gap = 10.0 * s.k;
        let at = pos2(center(0.0).x, out.board.rect.bottom() + 30.0 * g * s.k);
        // One line: smaller before it wraps.
        let size = sk.size(units);
        let wide = measure(job(&big, text_strong(size), WHITE, f32::INFINITY)).x;
        let size = if wide > wrap {
            (size * wrap / wide * 0.98).max(LEAST_TEXT)
        } else {
            size
        };
        let big = line(
            measure,
            job(&big, text_strong(size), WHITE, wrap),
            at,
            Anchor::CenterTop,
        );
        let small = if share.is_some_and(|p| p >= 1.0) {
            doing.as_str()
        } else {
            "When the sign\u{2019}s lit, it\u{2019}s in. Microsoft asks who you are, once."
        };
        let at = pos2(at.x, big.rect.bottom() + gap);
        let small = line(
            measure,
            job(small, text(sk.size(25.0)), SOFT, wrap),
            at,
            Anchor::CenterTop,
        );
        let words = "Start the game when it\u{2019}s done";
        let label = measure(job(words, text(sk.size(25.0)), WHITE, f32::INFINITY));
        let height = sk.press(34.0).max(label.y);
        let knob = vec2(62.0, 34.0) * (sk.k).max(16.0 / 34.0);
        let width = knob.x + 18.0 * sk.k + label.x;
        let y = small.rect.bottom() + gap + height / 2.0;
        let left_edge = at.x - width / 2.0;
        let track = Rect::from_min_size(pos2(left_edge, y - knob.y / 2.0), knob);
        let label = line(
            measure,
            job(words, text(sk.size(25.0)), WHITE, f32::INFINITY),
            pos2(track.right() + 18.0 * sk.k, y - label.y / 2.0),
            Anchor::LeftTop,
        );
        let hit = Rect::from_min_size(pos2(left_edge, y - height / 2.0), vec2(width, height));
        let rect = big.rect.union(small.rect).union(hit);
        out.working = Some(Working {
            rect,
            big,
            small,
            hit,
            track,
            label,
        });
        return out;
    }
    let y = top + 356.0 * g + 38.0 * g;
    let area = Rect::from_min_size(
        s.at(x - 410.0 * g, y),
        vec2(820.0 * g * s.k, sk.press(150.0)),
    );
    let label = if view.gate == Gate::Owner {
        let words = format!("{} has to say yes", capital(&view.owner));
        fitted(
            measure,
            &words,
            text_strong,
            sk.size(54.0),
            AMBER,
            area.width() - 40.0 * sk.k,
            area.center(),
        )
    } else {
        let (words, units) = match &view.state {
            Some(SignState::Ready) => ("Play", 78.0),
            Some(SignState::Update) => ("Update and play", 58.0),
            Some(SignState::Failed(_)) => ("Try again", 58.0),
            Some(SignState::Asks) => ("Continue", 58.0),
            None if view.gate == Gate::Open => ("Open Minecraft", 58.0),
            _ => ("Install and play", 58.0),
        };
        fitted(
            measure,
            words,
            text_strong,
            sk.size(units),
            INK,
            area.width() - 24.0,
            area.center(),
        )
    };
    out.button = Some(Button { rect: area, label });
    let Some((strong, strong_color, rest)) = under_words(view) else {
        return out;
    };
    let mut words = LayoutJob::default();
    let format = |font: FontId, color| egui::TextFormat {
        font_id: font,
        color,
        ..Default::default()
    };
    words.append(
        &strong,
        0.0,
        format(text_strong(sk.size(27.0)), strong_color),
    );
    words.append(&rest, 0.0, format(text(sk.size(27.0)), SOFT));
    words.wrap.max_width = wrap;
    let at = pos2(area.center().x, area.bottom() + 24.0 * g * s.k);
    let under = line(measure, words, at, Anchor::CenterTop);
    if view.in_browser && view.gate == Gate::SignIn {
        let high = link(measure, &sk, at, "Cancel", 24.0, CYAN).hit.height();
        let center = pos2(at.x, under.rect.bottom() + 2.0 + high / 2.0);
        out.cancel = Some(link(measure, &sk, center, "Cancel", 24.0, CYAN));
    }
    out.under = Some(under);
    out
}

fn top_buttons(s: &Stage, measure: &Measure) -> (Button, Button) {
    let button = |words: &str, right: f32, color: Color32| {
        let label = spaced(words, mono(s.size(17.0)), color);
        let size = measure(label.clone());
        let area = Rect::from_min_size(
            pos2(right - size.x - 54.0 * s.k - 8.0, s.at(0.0, 48.0).y),
            vec2(size.x + 54.0 * s.k + 8.0, s.press(54.0)),
        );
        let label = line(measure, label, area.center() - size / 2.0, Anchor::LeftTop);
        Button { rect: area, label }
    };
    let help = button("Request help", s.at(s.width - 44.0, 0.0).x, CYAN);
    let settings = button("Settings", help.rect.left() - 21.0 * s.k, MUTED);
    (settings, help)
}

fn pictures(
    s: &Stage,
    measure: &Measure,
    movies: bool,
    x: [f32; 4],
    top: f32,
    width: f32,
) -> Vec<Picture> {
    let all = [
        (150.0, "Other mods"),
        (92.0, "Shared files"),
        (104.0, "My PC"),
        (120.0, "Movies & shows"),
    ];
    all.into_iter()
        .enumerate()
        .filter(|(n, _)| *n != 3 || movies)
        .map(|(n, (sticker, name))| {
            let center = s.at(x[n], top + 150.0);
            let name = line(
                measure,
                job(name, text_strong(s.size(23.0)), WHITE, f32::INFINITY),
                center,
                Anchor::Center,
            );
            let area = Rect::from_min_max(
                s.at(x[n] - width / 2.0, top),
                pos2(
                    s.at(x[n] + width / 2.0, 0.0).x,
                    name.rect.bottom().max(s.at(0.0, top + 170.0).y),
                ),
            );
            Picture {
                n,
                area,
                foot: s.at(x[n], top + 120.0),
                width: sticker * s.k,
                name,
            }
        })
        .collect()
}

/// Where Mr. Walrus's corner goes, in units.
struct Corner {
    /// The words: their left, width, and the top they'd like.
    x: f32,
    wrap: f32,
    top: f32,
    ice: Option<(f32, f32, f32)>,
    walrus: (f32, f32, f32),
    link: (f32, f32),
}

fn friend(s: &Stage, measure: &Measure, view: &View, corner: Corner) -> Friend {
    let Corner {
        x,
        wrap,
        top,
        ice: ice_at,
        walrus: walrus_at,
        link: (link_x, link_y),
    } = corner;
    let walrus = walrus(s, walrus_at.0, walrus_at.1, walrus_at.2);
    let ice = ice_at.map(|(x, base, width)| ice(s, x, base, width));
    let who = |y: f32| {
        line(
            measure,
            spaced(words::WHO, mono(s.size(17.0)), VIOLET),
            pos2(s.at(x, 0.0).x, y),
            Anchor::LeftTop,
        )
    };
    let said = |words: &str, units: f32, at: Pos2| {
        let font = s.size(units);
        line(
            measure,
            leading(
                job(words, text_medium(font), WHITE, wrap * s.k),
                font * 1.28,
            ),
            at,
            Anchor::LeftTop,
        )
    };
    let lift = |who: &mut Line, said: &mut Line, floor: f32| {
        // Never down into the figures below.
        let over = (said.rect.bottom() - floor).max(0.0);
        for l in [who, said] {
            l.at.y -= over;
            l.rect = l.rect.translate(vec2(0.0, -over));
        }
    };
    // How far down the words may reach: to the figures under them, or the
    // page's foot where they stand beside them.
    let span = s.at(x, 0.0).x..s.at(x + wrap, 0.0).x;
    let figures = ice
        .into_iter()
        .chain([walrus])
        .filter(|f| f.rect.left() < span.end && f.rect.right() > span.start)
        .map(|f| f.rect.top() - 6.0)
        .fold(s.rect.bottom() - 8.0, f32::min);
    let mut out = Friend {
        who: None,
        said: None,
        small: None,
        crack: None,
        ice,
        walrus,
        link: link(
            measure,
            s,
            s.at(link_x, link_y),
            words::WHO_IS_IT,
            22.0,
            CYAN,
        ),
    };
    match &view.walrus {
        Walrus::Greets => {
            let mut name = who(s.at(0.0, top).y);
            let mut words = said(
                words::FIRST,
                32.0,
                pos2(name.rect.left(), name.rect.bottom() + 10.0 * s.k),
            );
            lift(&mut name, &mut words, figures);
            (out.who, out.said) = (Some(name), Some(words));
        }
        Walrus::Quiet => {}
        Walrus::Away(name) => {
            out.link = link(
                measure,
                s,
                s.at(link_x, link_y),
                &words::bring_back(name),
                22.0,
                CYAN,
            )
        }
        Walrus::Offer {
            said: spoken,
            carries_on,
        } => {
            let name = who(s.at(0.0, top).y);
            let spoken = said(
                spoken,
                40.0,
                pos2(name.rect.left(), name.rect.bottom() + 12.0 * s.k),
            );
            let mut small = words::OFFER.to_owned();
            if *carries_on {
                small = format!("{small}\n{}", words::CARRIES_ON);
            }
            let font = s.size(22.0);
            let at = pos2(spoken.rect.left(), spoken.rect.bottom() + 18.0 * s.k);
            let small = line(
                measure,
                leading(job(&small, text(font), SOFT, wrap * s.k), font * 1.4),
                at,
                Anchor::LeftTop,
            );
            let label = spaced(words::CRACK, mono(s.size(23.0)), CYAN);
            let size = measure(label.clone());
            let area = Rect::from_min_size(
                pos2(small.rect.left(), small.rect.bottom() + 20.0 * s.k),
                vec2(size.x + (72.0 * s.k).max(28.0), s.press(76.0)),
            );
            let label = line(measure, label, area.center() - size / 2.0, Anchor::LeftTop);
            let width = link(measure, s, area.center(), words::NOT_NOW, 24.0, SOFT)
                .hit
                .width();
            let center = pos2(area.right() + 34.0 * s.k + width / 2.0, area.center().y);
            out.link = link(measure, s, center, words::NOT_NOW, 24.0, SOFT);
            (out.who, out.said, out.small, out.crack) = (
                Some(name),
                Some(spoken),
                Some(small),
                Some(Button { rect: area, label }),
            );
        }
    }
    // Nothing stands on the link.
    for figure in out.ice.iter_mut().chain([&mut out.walrus]) {
        if out.crack.is_none() && figure.rect.intersects(out.link.hit) {
            let up = vec2(0.0, out.link.hit.top() - 1.0 - figure.rect.bottom());
            (figure.foot, figure.rect) = (figure.foot + up, figure.rect.translate(up));
        }
    }
    out
}

/// The whole of the simple Banada's first screen in a page of `rect`.
pub fn home(rect: Rect, view: &View, measure: &Measure) -> Home {
    let offer = matches!(view.walrus, Walrus::Offer { .. });
    if rect.width() >= rect.height() * SIDE_BY_SIDE {
        side_by_side(rect, view, measure, offer)
    } else {
        stacked(rect, view, measure, offer)
    }
}

/// The logo only where the sign leaves it room.
fn clear_of(logo: Option<(Pos2, f32)>, board: Rect) -> Option<(Pos2, f32)> {
    logo.filter(|(at, size)| at.x + size * 1.7 < board.left() || at.y + size * 0.8 < board.top())
}

/// As drawn: the sign's side left, Mr. Walrus's side right. Wider windows
/// spread the village out, narrower ones move the two sides together.
fn side_by_side(rect: Rect, view: &View, measure: &Measure, offer: bool) -> Home {
    let k = (rect.height() / (TALL - TITLE))
        .min(rect.width() / NARROW)
        .max(0.05);
    let s = Stage::new(rect, k);
    let squeeze = ((WIDE - s.width) / (WIDE - NARROW)).clamp(0.0, 1.0);
    let spare = (s.width - WIDE).max(0.0);
    let (l, r) = (
        spare / 2.0 - 160.0 * squeeze,
        spare * 560.0 / 660.0 - 360.0 * squeeze,
    );
    let drop = s.drop();
    let (settings, help) = top_buttons(&s, measure);
    let logo = (squeeze < 0.5).then(|| (s.at(125.0, 94.0), s.size(56.0)));

    // Mr. Walrus first: the sign's side gets what he leaves.
    let corner = match &view.walrus {
        Walrus::Greets => Corner {
            x: 1400.0 + r,
            wrap: 500.0,
            top: 490.0 + drop,
            ice: Some((1440.0 + r, 975.0 + drop, 170.0)),
            walrus: (1690.0 + r, 988.0 + drop, 350.0),
            link: (1440.0 + r, 1014.0 + drop),
        },
        Walrus::Quiet => Corner {
            x: 0.0,
            wrap: 1.0,
            top: 0.0,
            ice: Some((1540.0 + r, 975.0 + drop, 120.0)),
            walrus: (1710.0 + r, 985.0 + drop, 250.0),
            link: (1540.0 + r, 1014.0 + drop),
        },
        Walrus::Away(_) => Corner {
            x: 0.0,
            wrap: 1.0,
            top: 0.0,
            ice: None,
            walrus: (1690.0 + r, 985.0 + drop, 280.0),
            link: (1650.0 + r, 1014.0 + drop),
        },
        Walrus::Offer { .. } => Corner {
            x: 1360.0 + r,
            wrap: 530.0,
            top: 176.0 + drop * 0.4,
            ice: Some((
                1190.0 + r + 80.0 * squeeze,
                1030.0 + drop,
                320.0 - 90.0 * squeeze,
            )),
            walrus: (
                1590.0 + r + 60.0 * squeeze,
                1050.0 + drop,
                570.0 - 90.0 * squeeze,
            ),
            link: (0.0, 0.0),
        },
    };
    let friend = friend(&s, measure, view, corner);
    // The first thing of his on the right of the sign.
    let edge = friend
        .words()
        .map_or(f32::INFINITY, |w| (w.left() - rect.left()) / k);

    let side = if offer {
        // The sign's side gives way to the big offer.
        let ice = friend
            .ice
            .map_or(f32::INFINITY, |i| (i.rect.left() - rect.left()) / k);
        let room = edge.min(1360.0 + r) - 80.0;
        let g = (room / 1080.0).min(1.0);
        let left = if g < 1.0 {
            40.0
        } else {
            (220.0 + l).min(edge - 1110.0)
        };
        let x = left + 540.0 * g;
        Side {
            x,
            top: 116.0 + drop * 0.15,
            g,
            half: (ice - x - 16.0).max(260.0),
        }
    } else {
        let x = 760.0 + l;
        let room = (edge - 20.0 - x) / 410.0;
        let g = (1.0 + drop / 500.0)
            .min(1.25)
            .min(room)
            .min((x - 16.0) / 540.0)
            .max(1.0);
        Side {
            x,
            top: 116.0 + drop * 0.3,
            g,
            half: (edge - 20.0 - x).min((x - 16.0).max(300.0)),
        }
    };
    let sign = sign(&s, measure, view, side);
    let shown = if offer {
        Vec::new()
    } else {
        let x = [370.0, 610.0, 850.0, 1090.0];
        let x = std::array::from_fn(|n| x[n] + (300.0 + n as f32 * 205.0 - x[n]) * squeeze + l);
        pictures(&s, measure, view.movies, x, 835.0 + drop, 200.0)
    };
    let logo = clear_of(logo, sign.board.rect);
    let Sign {
        board,
        button,
        under,
        cancel,
        working,
    } = sign;
    Home {
        stage: s,
        drop,
        logo,
        settings,
        help,
        board,
        button,
        under,
        cancel,
        working,
        pictures: shown,
        friend,
    }
}

/// Sign on top, Mr. Walrus along the bottom; the four pictures in a row of
/// their own, or beside him where the window is wide enough for that.
fn stacked(rect: Rect, view: &View, measure: &Measure, offer: bool) -> Home {
    let row = rect.width() >= rect.height() * 1.2;
    let (need_w, need_h) = if row {
        (1520.0, 1150.0)
    } else {
        (1120.0, 1280.0)
    };
    let k = (rect.width() / need_w)
        .min(rect.height() / need_h)
        .max(0.05);
    let s = Stage::new(rect, k);
    let (settings, help) = top_buttons(&s, measure);
    let logo = Some((s.at(125.0, 90.0), s.size(56.0)));
    let (middle, bottom) = (s.width / 2.0, s.height);
    // What is left over beyond the least the page needs.
    let spare = (s.height - TITLE - need_h).max(0.0);
    // Very tall: his words over him, and both bigger.
    let grand = !row && spare >= 330.0;
    let shown = !offer;

    let (band, corner) = if row {
        // Pictures left, his words, the ice and him.
        // Three pictures leave him more room than four.
        let left = if shown {
            if view.movies {
                650.0
            } else {
                550.0
            }
        } else {
            (s.width - 1080.0) / 2.0
        };
        let right = s.width - 16.0;
        let wrap = (right - 505.0 - left).clamp(320.0, 530.0);
        match &view.walrus {
            Walrus::Offer { .. } => {
                let x = (s.width / 2.0 - 600.0).max(30.0);
                let corner = Corner {
                    x,
                    wrap: 500.0,
                    top: bottom - 470.0,
                    ice: Some((x + 650.0, bottom - 40.0, 240.0)),
                    walrus: (x + 1000.0, bottom - 16.0, 440.0),
                    link: (0.0, 0.0),
                };
                (470.0, corner)
            }
            _ => {
                let corner = Corner {
                    x: left,
                    wrap,
                    top: bottom - 250.0,
                    ice: Some((right - 420.0, bottom - 56.0, 150.0)),
                    walrus: (right - 180.0, bottom - 14.0, 340.0),
                    link: (right - 420.0, bottom - 36.0),
                };
                (280.0, corner)
            }
        }
    } else {
        let x0 = middle - 560.0;
        let b = if grand { 1.45 } else { 1.0 };
        match &view.walrus {
            Walrus::Offer { .. } if grand => {
                let corner = Corner {
                    x: x0 + 260.0,
                    wrap: 640.0,
                    top: bottom - 900.0,
                    ice: Some((x0 + 260.0, bottom - 70.0, 300.0)),
                    walrus: (x0 + 760.0, bottom - 16.0, 560.0),
                    link: (0.0, 0.0),
                };
                (900.0, corner)
            }
            Walrus::Offer { .. } => {
                let corner = Corner {
                    x: x0 + 24.0,
                    wrap: 500.0,
                    top: bottom - 480.0,
                    ice: Some((x0 + 650.0, bottom - 40.0, 220.0)),
                    walrus: (x0 + 930.0, bottom - 16.0, 370.0),
                    link: (0.0, 0.0),
                };
                (490.0, corner)
            }
            _ => {
                let ice_w = 170.0 * b;
                let (words_x, ice_x, walrus_x) = if grand {
                    (x0 + 310.0, x0 + 330.0, x0 + 700.0)
                } else {
                    (x0 + 40.0, x0 + 660.0, x0 + 900.0)
                };
                let top = if grand {
                    bottom - 690.0
                } else {
                    bottom - 250.0
                };
                let corner = Corner {
                    x: words_x,
                    wrap: if grand { 560.0 } else { 500.0 },
                    top,
                    ice: Some((ice_x, bottom - 56.0, ice_w)),
                    walrus: (walrus_x, bottom - 14.0, 350.0 * b),
                    link: (ice_x, bottom - 36.0),
                };
                (if grand { 700.0 } else { 300.0 }, corner)
            }
        }
    };
    let corner = match &view.walrus {
        Walrus::Away(_) => Corner {
            ice: None,
            walrus: (middle + 250.0, bottom - 14.0, 320.0),
            link: (middle + 250.0 - 40.0, bottom - 36.0),
            ..corner
        },
        _ => corner,
    };
    let friend = friend(&s, measure, view, corner);

    // The sign grows with what is left over.
    let below = if shown && !row { 190.0 } else { 0.0 };
    let g = ((s.height - 130.0 - band - below - 90.0) / 600.0)
        .min((s.width - 40.0) / 1080.0)
        .clamp(0.6, 1.3);
    let air = (s.height - 130.0 - band - below - 90.0 - 572.0 * g).max(0.0);
    let side = Side {
        x: middle,
        top: 130.0 + air * 0.3,
        g,
        half: middle - 16.0,
    };
    let sign = sign(&s, measure, view, side);
    let text_bottom = [
        sign.under.as_ref().map(|l| l.rect.bottom()),
        sign.cancel.as_ref().map(|l| l.hit.bottom()),
        sign.working.as_ref().map(|w| w.rect.bottom()),
        sign.button.as_ref().map(|b| b.rect.bottom()),
        Some(sign.board.rect.bottom()),
    ]
    .into_iter()
    .flatten()
    .fold(0.0, f32::max);
    let text_bottom = (text_bottom - rect.top()) / k + TITLE;
    let friend_top = [
        friend.words(),
        friend.ice.map(|i| i.rect),
        Some(friend.walrus.rect),
    ]
    .into_iter()
    .flatten()
    .map(|r| (r.top() - rect.top()) / k + TITLE)
    .fold(f32::INFINITY, f32::min);
    let (pictures, ground) = if !shown {
        (Vec::new(), friend_top - 20.0)
    } else if row {
        let top = bottom - 215.0;
        (
            pictures(
                &s,
                measure,
                view.movies,
                std::array::from_fn(|n| 90.0 + n as f32 * 155.0),
                top,
                150.0,
            ),
            top - 35.0,
        )
    } else {
        // Halfway between the sign's words and his.
        let top = (text_bottom + (friend_top - text_bottom - 175.0) / 2.0).max(text_bottom + 6.0);
        (
            pictures(
                &s,
                measure,
                view.movies,
                std::array::from_fn(|n| middle - 330.0 + n as f32 * 220.0),
                top,
                210.0,
            ),
            top - 35.0,
        )
    };
    let drop = ground - 800.0;
    let logo = clear_of(logo, sign.board.rect);
    let Sign {
        board,
        button,
        under,
        cancel,
        working,
    } = sign;
    Home {
        stage: s,
        drop,
        logo,
        settings,
        help,
        board,
        button,
        under,
        cancel,
        working,
        pictures,
        friend,
    }
}

/// "the owner" at the start of a button.
fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

// ------------------------------------------------------------- The reveal ---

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
    let wide = rect.width() >= rect.height() * SIDE_BY_SIDE;
    let k = if wide {
        (rect.height() / (TALL - TITLE)).min(rect.width() / NARROW)
    } else {
        (rect.width() / 1150.0).min(rect.height() / 1380.0)
    };
    let s = Stage::new(rect, k.max(0.05));
    let drop = s.drop();
    let post = beside / s.k;
    let spare = s.width - WIDE;
    // Where the buddy stands, how big it is, and where his corner is.
    let (cx, foot, grow, walrus_x, walrus_base, walrus_w, words_x, wrap, words_top, button_top) =
        if wide {
            let cx = 1040.0 + spare * if spare < 0.0 { 0.75 } else { 0.5 };
            let grow = (1.0 + drop / 700.0).min(1.3);
            let walrus_x = 1755.0 + s.width - WIDE;
            (
                cx,
                975.0 + drop,
                grow.min((walrus_x - 395.0 - cx - 6.0) / 215.0).max(0.9),
                walrus_x,
                1050.0 + drop,
                330.0,
                walrus_x - 395.0,
                250.0,
                882.0 + drop,
                1014.0 + drop,
            )
        } else {
            let cx = (post + s.width) / 2.0;
            // His corner is a band of its own along the bottom.
            let bottom = s.height;
            let grow = (1.0 + (s.height - TITLE - 1380.0).max(0.0) / 900.0)
                .min((s.width - post - 40.0) / 430.0)
                .min(1.5);
            (
                cx,
                bottom - 370.0,
                grow,
                s.width - 190.0,
                bottom - 12.0,
                340.0,
                post + 38.0,
                s.width - post - 38.0 - 380.0,
                bottom - 210.0,
                bottom - 340.0,
            )
        };
    let size = 430.0 * grow;
    let buddy = s.area(cx - size / 2.0, foot - size, size, size);
    let panel = Rect::from_min_size(rect.min, vec2(beside, rect.height()));
    let card_x = 1520.0 + s.width - WIDE;
    let card_x = if wide { card_x } else { s.width - 400.0 };
    let card = s.area(card_x, 70.0, 360.0, 220.0);

    // The name: over the buddy, never into the card or off the page.
    let top = foot - size;
    let name_y = if wide {
        268.0 + drop * 0.4
    } else {
        (290.0 + top + 40.0) / 2.0
    };
    // As high as there is room for between the sign's card and the buddy.
    let tallest = if wide {
        2.0 * (top + 40.0 - name_y).max(120.0)
    } else {
        top + 40.0 - 290.0
    };
    let widest = (760.0f32)
        .min(2.0 * (cx - post - 28.0))
        .min(2.0 * (s.width - 20.0 - cx));
    let measured = |units: f32| measure(job(name, script(units * s.k), WHITE, f32::INFINITY));
    let most = measured(270.0);
    let fit =
        |wide: f32, tall: f32| 270.0 * (wide * s.k / most.x).min(tall * s.k / most.y).min(1.0);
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
    let mut who = line(
        measure,
        spaced(words::WHO, mono(s.size(17.0)), VIOLET),
        pos2(x, s.at(0.0, words_top).y),
        Anchor::LeftTop,
    );
    let font = s.size(28.0);
    let mut spoken = line(
        measure,
        leading(job(said, text_medium(font), WHITE, wrap * s.k), font * 1.28),
        pos2(x, who.rect.bottom() + 10.0 * s.k),
        Anchor::LeftTop,
    );
    let over = (spoken.rect.bottom() - (rect.bottom() - 8.0)).max(0.0);
    for l in [&mut who, &mut spoken] {
        l.at.y -= over;
        l.rect = l.rect.translate(vec2(0.0, -over));
    }

    let words = "Come in";
    let label = spaced(words, mono(s.size(20.0)), CYAN);
    let text_size = measure(label.clone());
    let area = Rect::from_min_size(
        s.at(cx - 130.0, button_top),
        vec2(260.0 * s.k, s.press(58.0)),
    );
    let area = area.translate(vec2(0.0, -(area.bottom() - (rect.bottom() - 4.0)).max(0.0)));
    let label = line(
        measure,
        label,
        area.center() - text_size / 2.0,
        Anchor::LeftTop,
    );
    let come_in = Button { rect: area, label };

    Reveal {
        stage: s,
        cx,
        foot,
        buddy,
        panel,
        card_x,
        card,
        name_at,
        name_size,
        name: name_rect,
        who,
        said: spoken,
        walrus,
        come_in,
    }
}
