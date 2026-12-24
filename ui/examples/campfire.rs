//! The fox and Mr. Walrus by a campfire at night, without and with the light
//! of the place (`lit`).
//!
//! `cargo run --release -p banada-ui --example campfire -- still out.png [seconds] [setting]`
//! `... -- film <folder> [seconds] [setting]`: 60 pictures a second. The
//! last word is `now` (as it is drawn today), `potato`, `medium` or `high`;
//! film two and lay them side by side.
//! `... -- speed`: frames a second for one and for twelve, without and with.
//!
//! Without a screen: `xvfb-run -a -s "-screen 0 1920x1080x24" ...`.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

use banada_core::buddy::{Buddy, Species, Stage};
use banada_ui::{
    buddy::Dressed,
    lit::{self, Fire, Lit, Posed, Standing, Who},
    model_files::Villager,
    smooth::{self, Graphics},
    sprite::Pose,
    sticker::{self, Sticker},
};
use eframe::egui::{self, epaint::Mesh, pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, ViewportCommand};

/// One panel, in points. Two side by side make the film.
const PANEL: [f32; 2] = [960.0, 800.0];
const RATE: f64 = 60.0;
const HORIZON: f32 = 330.0;

enum Job {
    Still { out: PathBuf, at: f64, look: Option<Graphics> },
    Film { folder: PathBuf, seconds: f64, look: Option<Graphics> },
    Speed,
}

struct Scene {
    job: Job,
    frame: u32,
    waiting: bool,
    taken: Arc<Mutex<bool>>,
    began: Instant,
    case: usize,
}

fn fox() -> Dressed {
    let mut d = Dressed::plain(Buddy { species: Species::Fox, ..Buddy::of("fox") });
    d.stage = Stage::Grown;
    d
}

fn chance(n: u32) -> f32 {
    let n = n.wrapping_mul(2_654_435_761) ^ (n >> 3).wrapping_mul(40_503);
    (n.wrapping_mul(1_274_126_177) >> 16) as f32 / 65_535.0
}

/// A flat soft shape; `add`: as light added to what is under it.
fn blot(painter: &Painter, at: Pos2, radius: egui::Vec2, color: Color32, strength: f32, add: bool) {
    let c = color.gamma_multiply(strength);
    let c = if add { Color32::from_rgba_premultiplied(c.r(), c.g(), c.b(), 0) } else { c };
    painter.add(banada_ui::scene_soft_ellipse(at, radius, c, 0.1, 1.0));
}

fn band(painter: &Painter, area: Rect, rows: &[(f32, Color32)]) {
    let mut mesh = Mesh::default();
    for &(y, c) in rows {
        for x in [area.left(), area.right()] {
            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, area.top() + y), uv: egui::epaint::WHITE_UV, color: c });
        }
    }
    for i in 0..rows.len() as u32 - 1 {
        let a = 2 * i;
        mesh.indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
    }
    painter.add(Shape::mesh(mesh));
}

/// The night, the snow, a patch of ice and twinkles; `lit`: with what the fire
/// does to them.
fn ground(painter: &Painter, area: Rect, time: f64, lit: bool) {
    let c = Color32::from_rgb;
    band(painter, area, &[(0.0, c(6, 9, 28)), (HORIZON, c(24, 32, 78))]);
    for i in 0..90 {
        let at = area.min + vec2(chance(i) * area.width(), chance(i + 300) * HORIZON * 0.9);
        painter.circle_filled(at, 0.8 + chance(i + 7), Color32::from_white_alpha(40 + (110.0 * chance(i + 11)) as u8));
    }
    let far = area.min + vec2(0.0, HORIZON);
    for (x, w, h) in [(120.0, 420.0, 70.0), (520.0, 520.0, 95.0), (900.0, 400.0, 60.0)] {
        painter.add(Shape::convex_polygon(vec![far + vec2(x - w / 2.0, 0.0), far + vec2(x, -h), far + vec2(x + w / 2.0, 0.0)], c(36, 46, 100), Stroke::NONE));
    }
    band(painter, Rect::from_min_max(far, area.max), &[(0.0, c(62, 76, 140)), (120.0, c(92, 108, 176)), (area.height() - HORIZON, c(64, 78, 142))]);
    // A patch of ice where Mr. Walrus sits.
    let ice = ice_at(area);
    painter.add(banada_ui::scene_soft_ellipse(ice.center(), ice.size() / 2.0, c(118, 146, 216), 0.9, 1.0));
    painter.line_segment([ice.center() + vec2(-120.0, -14.0), ice.center() + vec2(-60.0, -24.0)], Stroke::new(2.0, Color32::from_white_alpha(70)));
    painter.line_segment([ice.center() + vec2(70.0, 26.0), ice.center() + vec2(130.0, 14.0)], Stroke::new(2.0, Color32::from_white_alpha(50)));
    if lit {
        let fire = fire_at(area);
        let now = flicker(time);
        blot(painter, fire + vec2(0.0, 8.0), vec2(390.0, 150.0), c(255, 140, 70), 0.30 * now, true);
        blot(painter, fire + vec2(0.0, -30.0), vec2(150.0, 130.0), c(255, 170, 90), 0.26 * now, true);
        // Snow catching the light, a few at a time.
        for i in 0..150 {
            let at = area.min + vec2(chance(i + 900) * area.width(), HORIZON + 14.0 + chance(i + 1200).powf(1.3) * (area.height() - HORIZON - 30.0));
            let on = ((time as f32 * (0.5 + chance(i + 60)) + chance(i + 61) * 6.0).fract() * std::f32::consts::PI).sin().powi(14);
            if on < 0.05 {
                continue;
            }
            let near = (1.0 - (at - fire).length() / 420.0).clamp(0.0, 1.0);
            let col = c(190, 215, 255).lerp_to_gamma(c(255, 200, 130), near);
            let s = 2.0 + 3.5 * chance(i + 62);
            for d in [vec2(s, 0.0), vec2(0.0, s)] {
                painter.line_segment([at - d * on, at + d * on], Stroke::new(1.2, col.gamma_multiply(on)));
            }
        }
    }
}

fn ice_at(area: Rect) -> Rect {
    Rect::from_center_size(area.min + vec2(752.0, 652.0), vec2(400.0, 104.0))
}

fn fire_at(area: Rect) -> Pos2 {
    area.min + vec2(520.0, 588.0)
}

fn flicker(time: f64) -> f32 {
    let t = time as f32;
    1.0 + 0.09 * (t * 9.1).sin() + 0.06 * (t * 23.0 + 1.0).sin() + 0.04 * (t * 37.0).sin()
}

/// The fire as the one standing there sees it.
fn lit_for(s: &Standing, fire: Pos2, time: f64) -> Lit {
    let wobble = (time as f32 * 11.0).sin() * 0.5;
    let at = [(fire.x - s.foot.x) / s.scale + wobble, 8.0 + wobble, 15.0];
    Lit { fire: Some(Fire { at, colour: [0xff, 0x9a, 0x4a], strength: flicker(time), reach: 46.0 }), ..Lit::default() }
}

fn flames(painter: &Painter, at: Pos2, time: f64) {
    let what = if (time * 2.5) as i64 % 2 == 1 { Sticker::CampfireB } else { Sticker::CampfireA };
    let size = what.size() * 190.0 / what.size().x;
    let rect = Rect::from_min_size(at - vec2(size.x * what.foot().x, size.y * what.foot().y), size);
    sticker::paint_in(painter, rect, what, Pose::default());
}

fn label(painter: &Painter, area: Rect, words: &str) {
    painter.text(area.min + vec2(28.0, 22.0), Align2::LEFT_TOP, words, FontId::proportional(34.0), Color32::from_rgb(255, 243, 224));
}

/// The fox and Mr. Walrus by their fire.
fn pair(painter: &Painter, area: Rect, time: f64, look: Option<Graphics>, words: &str) {
    // Today's look is drawn at High end too, so that only the light differs.
    smooth::set(look.unwrap_or(Graphics::HighEnd));
    let painter = painter.with_clip_rect(area);
    let on = look.is_some_and(|s| s != Graphics::Potato);
    ground(&painter, area, time, on);
    let fire = fire_at(area);
    // Each does a little something now and then.
    let part = |from: f64, clip: &'static str, long: f64| if time >= from && time < from + long { (clip, time - from) } else { ("idle", time) };
    let (fox_clip, fox_t) = part(2.6, "happy", 2.0);
    let (walrus_clip, walrus_t) = part(5.2, "wave", 2.4);
    let d = fox();
    let stands = [
        Standing { who: Who::Buddy(&d), foot: area.min + vec2(292.0, 640.0), scale: 16.0, mirrored: true, clip: fox_clip, time: fox_t },
        Standing { who: Who::Villager(Villager::Walrus), foot: area.min + vec2(752.0, 628.0), scale: 14.5, mirrored: true, clip: walrus_clip, time: walrus_t },
    ];
    let posed: Vec<(Posed, Lit)> = stands.iter().filter_map(|s| Some((lit::pose(&painter, s)?, lit_for(s, fire, time)))).collect();
    // Only Mr. Walrus sits on ice.
    if let Some((p, l)) = posed.last().filter(|_| on) {
        p.reflection(&painter.with_clip_rect(ice_at(area).intersect(area)), l, 0.28);
    }
    // The shadow, then the flat patch every scene lays under who stands on it.
    for (p, l) in posed.iter().filter(|_| on) {
        p.ground(&painter, l, 0.85);
    }
    for (s, _) in stands.iter().zip(&posed) {
        blot(&painter, s.foot, vec2(s.scale * 7.0, s.scale * 1.1), Color32::from_rgb(8, 12, 44), 0.55, false);
    }
    for (i, (p, l)) in posed.iter().enumerate() {
        let others: Vec<&Posed> = posed.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, (p, _))| p).collect();
        if on {
            p.paint(&painter, l, &others);
        } else {
            p.plain(&painter);
        }
    }
    flames(&painter, fire, time);
    label(&painter, area, words);
}

/// `n` moving buddies, for the speed.
fn crowd(painter: &Painter, area: Rect, n: usize, time: f64, setting: Graphics, on: bool) {
    smooth::set(setting);
    let fire = area.center();
    let d = fox();
    for i in 0..n {
        let big = n == 1;
        let foot = if big { area.min + vec2(360.0, 640.0) } else { area.min + vec2(160.0 + 320.0 * (i % 6) as f32, 340.0 + 330.0 * (i / 6) as f32) };
        let s = Standing { who: if i % 2 == 0 { Who::Buddy(&d) } else { Who::Villager(Villager::Walrus) }, foot, scale: if big { 17.0 } else { 9.0 }, mirrored: i % 4 > 1, clip: "idle", time: time + i as f64 * 0.37 };
        // Each its own, or their idle habits would be shared.
        let painter = painter.clone();
        if let Some(p) = lit::pose(&painter, &s) {
            let l = lit_for(&s, fire, time);
            if on {
                p.ground(&painter, &l, 0.85);
                p.paint(&painter, &l, &[]);
            } else {
                p.plain(&painter);
            }
        }
    }
}

/// How many, at which setting, and with the light or without it. Potato has none.
const CASES: [(usize, Graphics, bool); 10] = [
    (1, Graphics::Potato, false),
    (1, Graphics::Medium, false),
    (1, Graphics::Medium, true),
    (1, Graphics::HighEnd, false),
    (1, Graphics::HighEnd, true),
    (12, Graphics::Potato, false),
    (12, Graphics::Medium, false),
    (12, Graphics::Medium, true),
    (12, Graphics::HighEnd, false),
    (12, Graphics::HighEnd, true),
];

fn save(image: &egui::ColorImage, to: &std::path::Path) {
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
    let size = resvg::tiny_skia::IntSize::from_wh(image.size[0] as u32, image.size[1] as u32).unwrap();
    resvg::tiny_skia::Pixmap::from_vec(bytes, size).unwrap().save_png(to).unwrap();
}

impl eframe::App for Scene {
    /// The clock is ours when filming: one sixtieth for every picture kept.
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        // No pointer, or both sides would turn their heads after it.
        input.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_)));
        match &self.job {
            Job::Film { .. } | Job::Still { .. } => input.time = Some(f64::from(self.frame) / RATE),
            Job::Speed => {}
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let painter = ctx.layer_painter(egui::LayerId::background());
        ctx.request_repaint();
        let screen = ctx.content_rect();
        let time = ctx.input(|i| i.time);
        let panel = Rect::from_min_size(screen.min, vec2(PANEL[0], PANEL[1]));
        let words = |s: Option<Graphics>| match s {
            None => "Now",
            Some(Graphics::Potato) => "Potato",
            Some(Graphics::Medium) => "Shadows and light, Medium",
            Some(Graphics::HighEnd) => "Shadows and light, High end",
        };
        let taken = self.taken.clone();
        let shoot = |to: PathBuf, ctx: &egui::Context| {
            let taken = taken.clone();
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                save(&image, &to);
                *taken.lock().unwrap() = true;
            })));
        };
        if std::mem::take(&mut *self.taken.lock().unwrap()) {
            self.waiting = false;
            self.frame += 1;
        }
        match &self.job {
            Job::Still { out, at, look } => {
                let now = f64::from(self.frame) / RATE;
                pair(&painter, panel, now, *look, words(*look));
                if now >= *at {
                    if self.frame as f64 > at * RATE + 1.5 {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    } else if !self.waiting {
                        self.waiting = true;
                        shoot(out.clone(), &ctx);
                    }
                } else {
                    self.frame += 1;
                }
            }
            Job::Film { folder, seconds, look } => {
                let now = f64::from(self.frame) / RATE;
                pair(&painter, panel, now, *look, words(*look));
                if now >= *seconds {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                } else if !self.waiting {
                    self.waiting = true;
                    shoot(folder.join(format!("{:05}.png", self.frame)), &ctx);
                }
            }
            Job::Speed => {
                const WARM: u32 = 20;
                let (n, setting, on) = CASES[self.case];
                painter.rect_filled(screen, 0, Color32::from_rgb(92, 108, 176));
                crowd(&painter, screen, n, time, setting, on);
                self.frame += 1;
                if self.frame == WARM {
                    self.began = Instant::now();
                }
                let seconds = self.began.elapsed().as_secs_f32();
                if self.frame > WARM && seconds > 6.0 {
                    let each = seconds * 1000.0 / (self.frame - WARM) as f32;
                    println!("{n:2} at {:8} {}: {each:7.2} ms a frame", setting.label(), if on { "with   " } else { "without" });
                    self.case += 1;
                    self.frame = 0;
                    if self.case == CASES.len() {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                        self.case = 0;
                    }
                }
            }
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, or: f64| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let look = |i: usize| match args.get(i).map(String::as_str) {
        Some("now") => None,
        Some("potato") => Some(Graphics::Potato),
        Some("medium") => Some(Graphics::Medium),
        _ => Some(Graphics::HighEnd),
    };
    let job = match args.first().map(String::as_str) {
        Some("still") => Job::Still { out: args.get(1).expect("where to").into(), at: number(2, 1.0), look: look(3) },
        Some("film") => {
            let folder = PathBuf::from(args.get(1).expect("a folder"));
            std::fs::create_dir_all(&folder).unwrap();
            Job::Film { folder, seconds: number(2, 9.0), look: look(3) }
        }
        _ => Job::Speed,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(if matches!(job, Job::Speed) { [PANEL[0] * 2.0, PANEL[1]] } else { PANEL }),
        glow_options: eframe::egui_glow::GlowConfiguration { vsync: false, ..Default::default() },
        ..Default::default()
    };
    eframe::run_native("Campfire", options, Box::new(move |cc| {
        banada_ui::setup(&cc.egui_ctx);
        Ok(Box::new(Scene { job, frame: 0, waiting: false, taken: Default::default(), began: Instant::now(), case: 0 }))
    }))
}
