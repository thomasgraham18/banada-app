//! Every kind of tooltip, open at once, saved as a picture.
//!
//! `xvfb-run -a -s "-screen 0 2560x1600x24" cargo run -p banada-ui --example tips -- out.png [WIDTHxHEIGHT] [zoom]`

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use banada_core::blackjack::SideKind;
use banada_ui::{pal, tip::Tip as _};
use eframe::egui::{self, pos2, vec2, Rect, Sense, ViewportCommand};

struct Tips {
    out: PathBuf,
    zoom: f32,
    frame: u32,
    taken: Arc<Mutex<bool>>,
}

impl eframe::App for Tips {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.set_zoom_factor(self.zoom);
        ctx.memory_mut(|m| m.set_everything_is_visible(true));
        ui.painter().rect_filled(ui.max_rect(), 0.0, banada_ui::look().ground);
        let size = ui.max_rect().size();
        // An owner at a fraction of the window: its tip opens under it.
        let mut owner = |x: f32, y: f32, name: &str| {
            let rect = Rect::from_center_size(pos2(size.x * x, size.y * y), vec2(96.0, 30.0));
            let response = ui.interact(rect, ui.scope_id().with(name), Sense::hover());
            ui.painter().rect_stroke(rect, 8.0, egui::Stroke::new(1.0, pal::muted()), egui::StrokeKind::Inside);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, name, banada_ui::mono(12.0), pal::text());
            response
        };
        owner(0.14, 0.04, "Pairs").tip_side_bet(SideKind::Pairs, 5);
        owner(0.45, 0.04, "21+3").tip_side_bet(SideKind::Poker, 0);
        owner(0.80, 0.04, "Bounty").tip_side_bet(SideKind::Bounty, 0);
        owner(0.12, 0.54, "Say hi").tip_in(pal::mint(), "Say hi");
        owner(0.34, 0.54, "Voice").tip_titled(banada_ui::accent(), "Play in voice", "Banada Bot plays it in your voice channel.\nYour player pauses.");
        owner(0.62, 0.54, "Shells").tip_amount(pal::amber(), "12.4 million", "shells", "Click to show every digit");
        owner(0.84, 0.54, "Long").tip("A friend on a Banada older than the big gifts gets 1 million, or nothing until they update.");
        owner(0.08, 0.78, "Side").tip_beside("Settings");
        owner(0.50, 0.95, "Above").tip("Opens over its owner when there is no room under it");
        self.frame += 1;
        if self.frame == 20 {
            let (out, taken) = (self.out.clone(), self.taken.clone());
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                let file = std::fs::File::create(&out).expect("a file");
                let mut png = png::Encoder::new(std::io::BufWriter::new(file), image.width() as u32, image.height() as u32);
                png.set_color(png::ColorType::Rgba);
                png.set_depth(png::BitDepth::Eight);
                png.write_header().and_then(|mut w| w.write_image_data(&bytes)).expect("written");
                *taken.lock().unwrap() = true;
            })));
        }
        if *self.taken.lock().unwrap() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().unwrap_or_else(|| "tips.png".into()));
    let size = args.next().unwrap_or_else(|| "1280x960".into());
    let (w, h) = size.split_once('x').expect("WIDTHxHEIGHT");
    let zoom = args.next().map_or(1.0, |z| z.parse().expect("a number"));
    let window = [w.parse::<f32>().expect("a width"), h.parse::<f32>().expect("a height")];
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size(window), ..Default::default() };
    eframe::run_native(
        "Tips",
        options,
        Box::new(move |cc| {
            banada_ui::setup(&cc.egui_ctx);
            banada_ui::neon::use_neon(&cc.egui_ctx);
            Ok(Box::new(Tips { out, zoom, frame: 0, taken: Default::default() }))
        }),
    )
}
