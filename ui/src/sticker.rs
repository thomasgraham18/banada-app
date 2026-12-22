//! Places and games as 3D stickers (Blender, drawn with their own border): a
//! picture made once and kept as a texture, placed like any other drawing.

use eframe::egui::{pos2, Color32, ColorImage, Id, Painter, Rect, TextureFilter, TextureHandle, TextureOptions, Vec2};

macro_rules! stickers {
    ($($name:ident = $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Sticker { $($name),* }

        impl Sticker {
            pub const ALL: &'static [Sticker] = &[$(Sticker::$name),*];

            fn file(self) -> &'static [u8] {
                match self { $(Sticker::$name => include_bytes!(concat!("../../assets/places/", $file, ".png"))),* }
            }
        }
    };
}

stickers! {
    IglooAsleep = "igloo-asleep",
    IglooAwake = "igloo-awake",
    LittleMint = "little-mint",
    LittleAmber = "little-amber",
    LittleViolet = "little-violet",
    PolarPulse = "polar-pulse",
    SnowRun = "snow-run",
    Igloo21 = "igloo-21",
    Holdem = "holdem",
    Kings = "kings",
}

fn texture(painter: &Painter, what: Sticker) -> TextureHandle {
    let id = Id::unique(("sticker", what as usize));
    if let Some(texture) = painter.ctx().data(|d| d.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let picture = eframe::icon_data::from_png_bytes(what.file()).expect("a sticker is a PNG");
    let image = ColorImage::from_rgba_unmultiplied([picture.width as usize, picture.height as usize], &picture.rgba);
    let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
    let texture = painter.ctx().load_texture(format!("sticker-{what:?}"), image, options);
    painter.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

/// As large as fits in `rect`: across its middle, and `down` it (0 top, 0.5 middle, 1 standing on the bottom).
pub fn paint(painter: &Painter, rect: Rect, what: Sticker, down: f32) {
    let texture = texture(painter, what);
    let size: Vec2 = texture.size_vec2();
    let size = size * (rect.width() / size.x).min(rect.height() / size.y);
    let at = pos2(rect.center().x - size.x / 2.0, rect.top() + (rect.height() - size.y) * down);
    painter.image(texture.id(), Rect::from_min_size(at, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sticker_opens() {
        for what in Sticker::ALL {
            let picture = eframe::icon_data::from_png_bytes(what.file()).expect("a PNG");
            assert!(picture.width > 100 && picture.height > 100, "{what:?}");
        }
    }
}
