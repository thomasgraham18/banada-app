//! The 3D buddies on the graphics card, checked and measured.
//!
//! `cargo run --release -p banada-ui --example smooth -- compare out.png`:
//! the same buddies by the card (above) and the processor (below), and how
//! far apart the two are.
//! `... -- speed`: how many frames a second twelve moving buddies get, at each
//! Graphics setting, without waiting for the screen.
//! With `auras` at the end, each of them in its aura; with `walrus`, twelve
//! of Mr. Walrus.

use std::time::Instant;

use banada_core::{
    aura::{Aura, Shape},
    buddy::{Buddy, Species, Stage},
};
use banada_ui::{
    buddy::{paint_buddy, paint_stage, Dressed},
    gpu, igloo_art,
    smooth::{self, Graphics},
    sprite::{Play, Pose},
};
use eframe::egui::{self, pos2, Color32, Rect, ViewportCommand};

const SIZE: [f32; 2] = [1200.0, 640.0];

struct Check {
    out: Option<String>,
    frame: u32,
    began: Instant,
    /// Seconds each frame took the processor.
    work: Vec<f32>,
    level: usize,
    auras: bool,
    walrus: bool,
    /// Alien elders in this look (0: as `who` has them).
    look: u8,
}

impl Check {
    fn paint(&self, painter: &egui::Painter, n: usize, foot: egui::Pos2, size: f32, pose: Pose, time: Option<f64>) {
        if self.walrus && time.is_some() {
            return igloo_art::paint_walrus(painter, foot, size, igloo_art::Walrus::Pleased, pose);
        }
        let mut d = who(n);
        if self.look > 0 {
            (d.look, d.alien, d.night, d.stage) = (self.look, n.is_multiple_of(2), true, Stage::Elder);
        }
        if self.auras {
            d.buddy.aura = Some(Aura { shape: Shape::ALL[n % 4], ..Aura::of(&n.to_string()) }.tidy());
            paint_stage(painter, &d, foot, 0.6 * size / d.relative_size(), pose, time);
        } else {
            paint_buddy(painter, &d, foot, size, pose);
        }
    }
}

fn who(n: usize) -> Dressed {
    let species = [Species::Fox, Species::Owl, Species::Crab, Species::Otter, Species::Griffin, Species::Kraken][n % 6];
    let mut d = Dressed::plain(Buddy { species, ..Buddy::of(&n.to_string()) });
    d.stage = Stage::ALL[n % 4];
    d.crown = n == 2;
    d
}

fn compare(shot: &egui::ColorImage, out: &str) {
    let [w, h] = shot.size;
    let half = h / 2;
    let (mut far, mut most) = ([0u32; 4], 0);
    for i in 0..half * w {
        let (a, b) = (shot.pixels[i], shot.pixels[i + half * w]);
        let d = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
        most = most.max(d);
        far[match d {
            0..=2 => 0,
            3..=24 => 1,
            25..=80 => 2,
            _ => 3,
        }] += 1;
    }
    gpu::switch_off(false);
    println!("card in use: {}; pixels off by 0-2: {}, 3-24: {}, 25-80: {}, more: {}; most {most}", gpu::in_use(), far[0], far[1], far[2], far[3]);
    let bytes: Vec<u8> = shot.pixels.iter().flat_map(|p| p.to_array()).collect();
    let size = resvg::tiny_skia::IntSize::from_wh(w as u32, h as u32).unwrap();
    resvg::tiny_skia::Pixmap::from_vec(bytes, size).unwrap().save_png(out).unwrap();
}

impl eframe::App for Check {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.rect_filled(Rect::EVERYTHING, 0, Color32::from_rgb(7, 11, 31));
        self.frame += 1;
        ctx.request_repaint();
        if let Some(out) = self.out.clone() {
            for (row, off) in [(0.0, false), (1.0, true)] {
                gpu::switch_off(off);
                if self.walrus {
                    for (n, how) in [igloo_art::Walrus::Pleased, igloo_art::Walrus::Winking, igloo_art::Walrus::Groaning].into_iter().enumerate() {
                        igloo_art::paint_walrus(&painter, pos2(200.0 + 400.0 * n as f32, 300.0 + 320.0 * row), 300.0, how, Pose::default());
                    }
                    continue;
                }
                // At a moment both have: the processor's are twelve a second.
                for n in 0..5 {
                    let play = Some((Play::ALL[n + 3], 0.5));
                    self.paint(&painter, n, pos2(110.0 + 200.0 * n as f32, 280.0 + 320.0 * row), 200.0, Pose { play, flip: n % 2 == 1, ..Pose::default() }, None);
                }
                igloo_art::paint_walrus(&painter, pos2(1090.0, 280.0 + 320.0 * row), 170.0, igloo_art::Walrus::Pleased, Pose::default());
            }
            if self.frame == 8 {
                let shown = ctx.clone();
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                    compare(&image, &out);
                    shown.send_viewport_cmd(ViewportCommand::Close);
                })));
            }
            return;
        }
        let work = Instant::now();
        let time = ctx.input(|i| i.time);
        for n in 0..12 {
            let at = pos2(100.0 + 200.0 * (n % 6) as f32, 300.0 + 310.0 * (n / 6) as f32);
            self.paint(&painter, n, at, 200.0, Pose { play: Some((Play::ALL[n % 8], time)), ..Pose::default() }, Some(time));
        }
        self.work.push(work.elapsed().as_secs_f32());
        const WARM: u32 = 30;
        if self.frame == WARM {
            self.began = Instant::now();
            self.work.clear();
        }
        if self.frame > WARM && self.began.elapsed().as_secs_f32() > 4.0 {
            let seconds = self.began.elapsed().as_secs_f32();
            let each = self.work.iter().sum::<f32>() / self.work.len() as f32;
            let which = Graphics::ALL.get(self.level).map_or("the processor, 12 pictures a second", |g| g.label());
            println!("{which}: {:.0} frames a second, {:.2} ms of the processor for twelve (card in use: {})", self.work.len() as f32 / seconds, each * 1000.0, gpu::in_use());
            self.level += 1;
            self.frame = 0;
            match Graphics::ALL.get(self.level) {
                Some(g) => smooth::set(*g),
                None if self.level == 3 => gpu::switch_off(true),
                None => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
    }
}

fn main() -> eframe::Result {
    let auras = std::env::args().any(|a| a == "auras");
    let walrus = std::env::args().any(|a| a == "walrus");
    // `look1` to `look3`.
    let look = std::env::args().find_map(|a| a.strip_prefix("look").and_then(|n| n.parse().ok())).unwrap_or(0);
    let mut args = std::env::args().skip(1);
    let out = (args.next().as_deref() == Some("compare")).then(|| args.next().unwrap_or("compare.png".into()));
    smooth::set(if out.is_some() { Graphics::Medium } else { Graphics::Potato });
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size(SIZE), glow_options: eframe::egui_glow::GlowConfiguration { vsync: false, ..Default::default() }, ..Default::default() };
    eframe::run_native("Smooth", options, Box::new(move |cc| {
        println!("{}", unsafe { cc.gl.as_ref().map(|gl| eframe::glow::HasContext::get_parameter_string(&**gl, eframe::glow::RENDERER)).unwrap_or_default() });
        Ok(Box::new(Check { out, frame: 0, began: Instant::now(), work: Vec::new(), level: 0, auras, walrus, look }))
    }))
}
