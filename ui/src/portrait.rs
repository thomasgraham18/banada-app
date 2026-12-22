//! People's Discord pictures: fetched once, each on its own thread, and kept
//! while the app is open. Until one is here (or without one), the first
//! letter of the name.

use std::{collections::HashMap, sync::mpsc::Receiver, thread};

use banada_core::account::fetch_avatar;
use eframe::egui::{self, vec2, Align2, ColorImage, Sense, Stroke, TextureHandle, TextureOptions};

use crate::{accent, text_strong};

enum Picture {
    Coming(Receiver<ColorImage>),
    Here(TextureHandle),
    Missing,
}

/// By web address (`account::Me::avatar`).
#[derive(Default)]
pub struct Portraits(HashMap<String, Picture>);

impl Portraits {
    fn get(&mut self, ctx: &egui::Context, url: &str) -> Option<&TextureHandle> {
        if !self.0.contains_key(url) {
            let (tx, rx) = std::sync::mpsc::channel();
            let (from, ctx) = (url.to_owned(), ctx.clone());
            thread::spawn(move || {
                if let Some(p) = fetch_avatar(&from).and_then(|png| eframe::icon_data::from_png_bytes(&png).ok()) {
                    let _ = tx.send(ColorImage::from_rgba_unmultiplied([p.width as usize, p.height as usize], &p.rgba));
                }
                // Dropped first, so the next frame knows there is no more to come.
                drop(tx);
                ctx.request_repaint();
            });
            self.0.insert(url.to_owned(), Picture::Coming(rx));
        }
        let picture = self.0.get_mut(url)?;
        if let Picture::Coming(rx) = picture {
            match rx.try_recv() {
                Ok(image) => *picture = Picture::Here(ctx.load_texture("portrait", image, TextureOptions::LINEAR)),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => *picture = Picture::Missing,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        match picture {
            Picture::Here(texture) => Some(texture),
            _ => None,
        }
    }

    /// A round picture, `size` across.
    pub fn show(&mut self, ui: &mut egui::Ui, url: Option<&str>, name: &str, size: f32) {
        let ctx = ui.ctx().clone();
        if let Some(texture) = url.and_then(|url| self.get(&ctx, url)) {
            ui.add(egui::Image::new(texture).fit_to_exact_size(vec2(size, size)).corner_radius(size / 2.0));
            return;
        }
        let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
        ui.painter().circle_stroke(rect.center(), size / 2.0 - 1.0, Stroke::new(1.5, accent()));
        let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, letter, text_strong(size * 0.42), crate::pal::warm_white());
    }
}
