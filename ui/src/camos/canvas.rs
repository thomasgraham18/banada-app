//! As much of a browser's canvas as the camos' approved drawing uses, over
//! `tiny_skia`, so that the drawing carries over nearly line for line.

use resvg::tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder, Pattern, Pixmap, PixmapRef, Point, RadialGradient, Rect, Shader, SpreadMode, Stroke, StrokeDash,
    Transform,
};

/// A colour as red, green, blue (0 to 255) and how solid (0 to 1).
#[derive(Clone, Copy)]
pub(super) struct Rgba(pub f32, pub f32, pub f32, pub f32);

pub(super) const fn hex(n: u32) -> Rgba {
    Rgba((n >> 16 & 255) as f32, (n >> 8 & 255) as f32, (n & 255) as f32, 1.0)
}

pub(super) const fn rgba(n: u32, a: f32) -> Rgba {
    let c = hex(n);
    Rgba(c.0, c.1, c.2, a)
}

pub(super) fn mix(a: Rgba, b: Rgba, f: f32) -> Rgba {
    let l = |a: f32, b: f32| a + (b - a) * f;
    Rgba(l(a.0, b.0), l(a.1, b.1), l(a.2, b.2), l(a.3, b.3))
}

impl Rgba {
    pub fn alpha(self, a: f32) -> Rgba {
        Rgba(self.0, self.1, self.2, a)
    }

    fn color(self, k: f32) -> Color {
        let c = |v: f32| (v / 255.0).clamp(0.0, 1.0);
        Color::from_rgba(c(self.0), c(self.1), c(self.2), (self.3 * k).clamp(0.0, 1.0)).unwrap_or(Color::TRANSPARENT)
    }
}

/// What a shape is filled or lined with.
#[derive(Clone)]
pub(super) enum Ink {
    Solid(Rgba),
    Linear([f32; 2], [f32; 2], Vec<(f32, Rgba)>),
    /// Inner circle and outer circle: middle and radius.
    Radial([f32; 3], [f32; 3], Vec<(f32, Rgba)>),
}

impl From<Rgba> for Ink {
    fn from(c: Rgba) -> Ink {
        Ink::Solid(c)
    }
}

impl Ink {
    fn shader(&self, k: f32) -> Shader<'static> {
        let stops = |s: &[(f32, Rgba)]| s.iter().map(|&(at, c)| GradientStop::new(at, c.color(k))).collect();
        let point = |p: &[f32]| Point::from_xy(p[0], p[1]);
        match self {
            Ink::Solid(c) => Shader::SolidColor(c.color(k)),
            Ink::Linear(a, b, s) => LinearGradient::new(point(a), point(b), stops(s), SpreadMode::Pad, Transform::identity()).unwrap_or(Shader::SolidColor(Color::TRANSPARENT)),
            Ink::Radial(a, b, s) => RadialGradient::new(point(a), a[2], point(b), b[2], stops(s), SpreadMode::Pad, Transform::identity()).unwrap_or(Shader::SolidColor(Color::TRANSPARENT)),
        }
    }
}

#[derive(Clone)]
struct State {
    ts: Transform,
    alpha: f32,
    blend: BlendMode,
    clip: Option<Mask>,
}

pub(super) struct Canvas {
    pub pm: Pixmap,
    state: State,
    saved: Vec<State>,
}

impl Canvas {
    /// `w` by `h` pixels, `scale` of them to a unit, `origin` (in units) at the top left.
    pub fn new(w: u32, h: u32, scale: f32, origin: [f32; 2]) -> Option<Canvas> {
        let ts = Transform::from_row(scale, 0.0, 0.0, scale, -origin[0] * scale, -origin[1] * scale);
        Some(Canvas { pm: Pixmap::new(w.max(1), h.max(1))?, state: State { ts, alpha: 1.0, blend: BlendMode::SourceOver, clip: None }, saved: Vec::new() })
    }

    pub fn save(&mut self) {
        self.saved.push(self.state.clone());
    }

    pub fn restore(&mut self) {
        if let Some(s) = self.saved.pop() {
            self.state = s;
        }
    }

    pub fn translate(&mut self, x: f32, y: f32) {
        self.state.ts = self.state.ts.pre_translate(x, y);
    }

    /// Turned clockwise by `a` radians.
    pub fn rotate(&mut self, a: f32) {
        self.state.ts = self.state.ts.pre_concat(Transform::from_rotate(a.to_degrees()));
    }

    pub fn scale(&mut self, x: f32, y: f32) {
        self.state.ts = self.state.ts.pre_scale(x, y);
    }

    pub fn alpha(&mut self, a: f32) {
        self.state.alpha = a.clamp(0.0, 1.0);
    }

    /// Light added to what is under it.
    pub fn add(&mut self) {
        self.state.blend = BlendMode::Plus;
    }

    pub fn multiply(&mut self) {
        self.state.blend = BlendMode::Multiply;
    }

    /// Only inside `path` from here to the next `restore`.
    pub fn clip(&mut self, path: Option<&Path>, rule: FillRule) {
        let Some(path) = path else { return };
        let ts = self.state.ts;
        match &mut self.state.clip {
            Some(mask) => mask.intersect_path(path, rule, true, ts),
            None => {
                let Some(mut mask) = Mask::new(self.pm.width(), self.pm.height()) else { return };
                mask.fill_path(path, rule, true, ts);
                self.state.clip = Some(mask);
            }
        }
    }

    fn paint<'a>(&self, ink: &Ink) -> Paint<'a> {
        Paint { shader: ink.shader(self.state.alpha), blend_mode: self.state.blend, anti_alias: true, ..Paint::default() }
    }

    pub fn fill_rule(&mut self, path: Option<&Path>, ink: impl Into<Ink>, rule: FillRule) {
        let Some(path) = path else { return };
        let paint = self.paint(&ink.into());
        self.pm.fill_path(path, &paint, rule, self.state.ts, self.state.clip.as_ref());
    }

    pub fn fill(&mut self, path: Option<&Path>, ink: impl Into<Ink>) {
        self.fill_rule(path, ink, FillRule::Winding);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, ink: impl Into<Ink>) {
        self.fill(rect(x, y, w, h).as_ref(), ink);
    }

    pub fn dot(&mut self, x: f32, y: f32, r: f32, ink: impl Into<Ink>) {
        self.fill(circle(x, y, r).as_ref(), ink);
    }

    pub fn stroke_as(&mut self, path: Option<&Path>, ink: impl Into<Ink>, width: f32, cap: LineCap, join: LineJoin, dash: Option<([f32; 2], f32)>) {
        let Some(path) = path else { return };
        let paint = self.paint(&ink.into());
        let dash = dash.and_then(|([on, off], at)| StrokeDash::new(vec![on, off], at.rem_euclid(on + off)));
        let stroke = Stroke { width, line_cap: cap, line_join: join, dash, ..Stroke::default() };
        self.pm.stroke_path(path, &paint, &stroke, self.state.ts, self.state.clip.as_ref());
    }

    pub fn stroke(&mut self, path: Option<&Path>, ink: impl Into<Ink>, width: f32) {
        self.stroke_as(path, ink, width, LineCap::Butt, LineJoin::Round, None);
    }

    pub fn line(&mut self, path: Option<&Path>, ink: impl Into<Ink>, width: f32) {
        self.stroke_as(path, ink, width, LineCap::Round, LineJoin::Round, None);
    }

    /// The soft light round a line, `blur` units out (the drawing's shadow blur).
    pub fn glow(&mut self, path: Option<&Path>, color: Rgba, width: f32, blur: f32) {
        for (grow, a) in [(1.6, 0.10), (0.9, 0.16), (0.4, 0.24)] {
            self.line(path, color.alpha(color.3 * a), width + blur * grow);
        }
    }

    /// A round patch of light or shade, gone at `r`.
    pub fn soft(&mut self, x: f32, y: f32, r: f32, color: Rgba, a: f32) {
        if r <= 0.0 || a <= 0.0 {
            return;
        }
        let ink = Ink::Radial([x, y, 0.0], [x, y, r], vec![(0.0, color.alpha(a)), (1.0, color.alpha(0.0))]);
        self.rect(x - r, y - r, 2.0 * r, 2.0 * r, ink);
    }

    /// A four pointed glint.
    pub fn spark(&mut self, x: f32, y: f32, r: f32, a: f32, color: Rgba) {
        if a <= 0.0 {
            return;
        }
        let mut p = PathBuilder::new();
        p.move_to(x, y - r);
        p.quad_to(x, y, x + r, y);
        p.quad_to(x, y, x, y + r);
        p.quad_to(x, y, x - r, y);
        p.quad_to(x, y, x, y - r);
        self.fill(p.finish().as_ref(), color.alpha(color.3 * a.min(1.0)));
    }

    /// `picture` stretched over the rectangle.
    pub fn image(&mut self, picture: PixmapRef, x: f32, y: f32, w: f32, h: f32) {
        if picture.width() == 0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let place = Transform::from_row(w / picture.width() as f32, 0.0, 0.0, h / picture.height() as f32, x, y);
        let paint = Paint { shader: Pattern::new(picture, SpreadMode::Pad, FilterQuality::Bilinear, self.state.alpha, place), blend_mode: self.state.blend, anti_alias: true, ..Paint::default() };
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            self.pm.fill_rect(r, &paint, self.state.ts, self.state.clip.as_ref());
        }
    }
}

pub(super) fn rect(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect)
}

pub(super) fn circle(x: f32, y: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(x, y, r)
}

pub(super) fn ellipse(x: f32, y: f32, rx: f32, ry: f32) -> Option<Path> {
    Rect::from_xywh(x - rx, y - ry, 2.0 * rx, 2.0 * ry).and_then(PathBuilder::from_oval)
}

/// A rectangle with its corners `r` round, added to `p`.
pub(super) fn round_into(p: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let k = r * 0.5523;
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    p.close();
}

pub(super) fn round(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let mut p = PathBuilder::new();
    round_into(&mut p, x, y, w, h, r);
    p.finish()
}

/// Straight lines through `points`, closed or not.
pub(super) fn through(points: &[[f32; 2]], closed: bool) -> Option<Path> {
    let mut p = PathBuilder::new();
    let (first, rest) = points.split_first()?;
    p.move_to(first[0], first[1]);
    rest.iter().for_each(|q| p.line_to(q[0], q[1]));
    if closed {
        p.close();
    }
    p.finish()
}

/// Part of a circle from `from` to `to` radians, clockwise on the screen.
pub(super) fn arc(x: f32, y: f32, r: f32, from: f32, to: f32) -> Option<Path> {
    let steps = ((to - from).abs() * 10.0).ceil().max(2.0) as usize;
    let points: Vec<[f32; 2]> = (0..=steps).map(|i| from + (to - from) * i as f32 / steps as f32).map(|a| [x + a.cos() * r, y + a.sin() * r]).collect();
    through(&points, false)
}

/// Lines and curves as `f` draws them.
pub(super) fn path(f: impl FnOnce(&mut PathBuilder)) -> Option<Path> {
    let mut p = PathBuilder::new();
    f(&mut p);
    p.finish()
}

/// An SVG path of `M`, `L`, `C`, `Q` and `Z`, all absolute.
pub(super) fn svg(d: &str) -> Option<Path> {
    let mut p = PathBuilder::new();
    let mut numbers = Vec::new();
    let mut verb = ' ';
    let run = |p: &mut PathBuilder, verb: char, n: &mut Vec<f32>| {
        match (verb, n.len()) {
            ('M', 2) => p.move_to(n[0], n[1]),
            ('L', 2) => p.line_to(n[0], n[1]),
            ('Q', 4) => p.quad_to(n[0], n[1], n[2], n[3]),
            ('C', 6) => p.cubic_to(n[0], n[1], n[2], n[3], n[4], n[5]),
            _ => return,
        }
        n.clear();
    };
    let mut number = String::new();
    for c in d.chars().chain([' ']) {
        if c.is_ascii_digit() || c == '.' || (c == '-' && number.is_empty()) {
            number.push(c);
            continue;
        }
        if let Ok(v) = number.parse() {
            numbers.push(v);
            run(&mut p, verb, &mut numbers);
        }
        number.clear();
        if c == '-' {
            number.push(c);
        } else if c == 'Z' {
            p.close();
            verb = c;
        } else if c.is_ascii_uppercase() {
            verb = c;
        }
    }
    p.finish()
}
