//! The apps' little icons: PNGs inside WinUtil's release, turned into
//! textures the first time each one is drawn.

use std::collections::HashMap;

use base64::Engine;
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

/// WinUtil's icons are 48 x 48; anything much bigger isn't one.
const MAX_SIDE: u32 = 256;

#[derive(Default)]
pub struct Icons {
    /// `None`: it couldn't be read, so don't try again.
    made: HashMap<String, Option<TextureHandle>>,
}

impl Icons {
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        png: Option<&String>,
    ) -> Option<TextureHandle> {
        if let Some(made) = self.made.get(key) {
            return made.clone();
        }
        let texture = png
            .and_then(|b64| decode(b64))
            .map(|image| ctx.load_texture(format!("winutil-{key}"), image, TextureOptions::LINEAR));
        self.made.insert(key.to_owned(), texture.clone());
        texture
    }
}

fn decode(b64: &str) -> Option<ColorImage> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().ok()?;
    if reader.info().width > MAX_SIDE || reader.info().height > MAX_SIDE {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    let size = [frame.width as usize, frame.height as usize];
    let pixels = &buf[..frame.buffer_size()];
    match frame.color_type {
        png::ColorType::Rgba => Some(ColorImage::from_rgba_unmultiplied(size, pixels)),
        png::ColorType::GrayscaleAlpha => {
            let rgba: Vec<u8> = pixels
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|&[grey, alpha]| [grey, grey, grey, alpha])
                .collect();
            Some(ColorImage::from_rgba_unmultiplied(size, &rgba))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_broken_icon_is_just_missing() {
        assert!(super::decode("not base64!").is_none());
        assert!(super::decode("aGVsbG8=").is_none());
    }
}
