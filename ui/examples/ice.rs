//! Ice things at night, as they are and with light moving inside them (`ice`).
//!
//! `cargo run --release -p banada-ui --example ice -- <folder> still out.png [seconds]`
//! `... -- <folder> film <frames folder> [seconds]`: 60 pictures a second.
//! `... -- <folder> speed`: milliseconds a frame for thirty things, without and with.
//! The folder holds each thing's `<name>.png` and its mask `<name>.ice.png`.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

use banada_ui::ice::Ice;
use eframe::egui::{self, pos2, vec2, Align2, Color32, ColorImage, FontId, Rect, TextureHandle, TextureOptions, ViewportCommand};

const SIZE: [f32; 2] = [1280.0, 760.0];
const RATE: f64 = 60.0;
/// What is shown, and whether a fire is inside it.
const THINGS: [(&str, bool); 6] = [("igloo-awake", true), ("little-cyan", true), ("ice-window", false), ("ice-block-0", false), ("snow-globe", false), ("hut", true)];

enum Job {
    Still { out: PathBuf, at: f64 },
    Film { folder: PathBuf, seconds: f64 },
    Speed,
}

struct Scene {
    job: Job,
    from: PathBuf,
    things: Vec<(TextureHandle, Ice, bool)>,
    frame: u32,
    waiting: bool,
    taken: Arc<Mutex<bool>>,
    began: Instant,
    lit: bool,
}

impl Scene {
    fn load(&mut self, ctx: &egui::Context) {
        for (name, fire) in THINGS {
            let read = |end: &str| std::fs::read(self.from.join(format!("{name}{end}"))).expect("a picture");
            let picture = eframe::icon_data::from_png_bytes(&read(".png")).unwrap();
            let image = ColorImage::from_rgba_unmultiplied([picture.width as usize, picture.height as usize], &picture.rgba);
            let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
            self.things.push((texture, Ice::new(ctx, name, &read(".ice.png")).unwrap(), fire));
        }
    }

    fn thing(&self, painter: &egui::Painter, i: usize, within: Rect, time: f64, lit: bool) {
        let (texture, ice, fire) = &self.things[i % self.things.len()];
        let size = texture.size_vec2();
        let size = size * (within.width() / size.x).min(within.height() / size.y);
        let rect = Rect::from_min_size(pos2(within.center().x - size.x / 2.0, within.bottom() - size.y), size);
        painter.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        if lit {
            ice.light(painter, rect, time, fire.then_some(Color32::from_rgb(255, 150, 70)), i as u32);
        }
    }
}

fn save(image: &egui::ColorImage, to: &std::path::Path) {
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
    let size = resvg::tiny_skia::IntSize::from_wh(image.size[0] as u32, image.size[1] as u32).unwrap();
    resvg::tiny_skia::Pixmap::from_vec(bytes, size).unwrap().save_png(to).unwrap();
}

impl eframe::App for Scene {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        if !matches!(self.job, Job::Speed) {
            input.time = Some(f64::from(self.frame) / RATE);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.things.is_empty() {
            self.load(&ctx);
        }
        let painter = ctx.layer_painter(egui::LayerId::background());
        ctx.request_repaint();
        let screen = ctx.content_rect();
        painter.rect_filled(screen, 0, Color32::from_rgb(24, 32, 80));
        if std::mem::take(&mut *self.taken.lock().unwrap()) {
            self.waiting = false;
            self.frame += 1;
        }
        let now = f64::from(self.frame) / RATE;
        let (to, last) = match &self.job {
            Job::Speed => {
                const WARM: u32 = 20;
                let time = ctx.input(|i| i.time);
                for i in 0..30 {
                    let min = screen.min + vec2(210.0 * (i % 6) as f32, 150.0 * (i / 6) as f32);
                    self.thing(&painter, i, Rect::from_min_size(min, vec2(200.0, 140.0)), time, self.lit);
                }
                self.frame += 1;
                if self.frame == WARM {
                    self.began = Instant::now();
                }
                let seconds = self.began.elapsed().as_secs_f32();
                if self.frame > WARM && seconds > 8.0 {
                    println!("30 things {}: {:.2} ms a frame", if self.lit { "with light" } else { "without" }, seconds * 1000.0 / (self.frame - WARM) as f32);
                    if self.lit {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    self.lit = true;
                    self.frame = 0;
                }
                return;
            }
            Job::Still { out, at } => ((now >= *at).then(|| out.clone()), now > *at + 0.02),
            Job::Film { folder, seconds } => ((now < *seconds).then(|| folder.join(format!("{:05}.png", self.frame))), now >= *seconds),
        };
        // Left: as they are. Right: with the light in them.
        for (half, words) in ["As it is", "Light in the ice"].into_iter().enumerate() {
            let left = screen.left() + 640.0 * half as f32;
            painter.text(pos2(left + 28.0, 20.0), Align2::LEFT_TOP, words, FontId::proportional(32.0), Color32::from_rgb(255, 243, 224));
            for i in 0..THINGS.len() {
                let min = pos2(left + 20.0 + 305.0 * (i % 2) as f32, 70.0 + 228.0 * (i / 2) as f32);
                self.thing(&painter, i, Rect::from_min_size(min, vec2(295.0, 216.0)), now, half == 1);
            }
        }
        painter.vline(screen.left() + 640.0, screen.y_range(), (2.0, Color32::from_white_alpha(60)));
        if last {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        match to {
            Some(to) if !self.waiting => {
                self.waiting = true;
                let taken = self.taken.clone();
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                    save(&image, &to);
                    *taken.lock().unwrap() = true;
                })));
            }
            Some(_) => {}
            None => self.frame += 1,
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let from = PathBuf::from(args.first().expect("the folder of pictures"));
    let number = |i: usize, or: f64| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let job = match args.get(1).map(String::as_str) {
        Some("still") => Job::Still { out: args.get(2).expect("where to").into(), at: number(3, 1.0) },
        Some("film") => {
            let folder = PathBuf::from(args.get(2).expect("a folder"));
            std::fs::create_dir_all(&folder).unwrap();
            Job::Film { folder, seconds: number(3, 9.0) }
        }
        _ => Job::Speed,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(SIZE),
        glow_options: eframe::egui_glow::GlowConfiguration { vsync: false, ..Default::default() },
        ..Default::default()
    };
    eframe::run_native("Ice", options, Box::new(move |cc| {
        banada_ui::setup(&cc.egui_ctx);
        Ok(Box::new(Scene { job, from, things: Vec::new(), frame: 0, waiting: false, taken: Default::default(), began: Instant::now(), lit: false }))
    }))
}
