//! Places and things as 3D stickers, made in Blender with their own line and
//! border (`files.rs`, written by scripts/pack_places.py). A picture is opened
//! once, kept as a texture and then placed, turned, squashed or faded for free.
//! What is made of light (glows, smoke, notes, sparks) stays drawn: `neon`.

mod files;

use eframe::egui::{emath::Rot2, pos2, vec2, Color32, ColorImage, Id, Mesh, Painter, Pos2, Rect, Shape, TextureFilter, TextureHandle, TextureOptions, Vec2};

pub use files::Sticker;

use crate::sprite::Pose;

/// A sticker's file. `size` and `foot` (where the thing's own middle touches
/// the ground, or where it turns or hangs) are in the picture's pixels.
struct Made {
    png: &'static [u8],
    size: [f32; 2],
    foot: [f32; 2],
    unit: f32,
}

impl Sticker {
    /// Width by height, for keeping its shape.
    pub fn size(self) -> Vec2 {
        self.made().size.into()
    }

    /// Where its foot is, from the picture's top left, as a share of the picture.
    pub fn foot(self) -> Vec2 {
        Vec2::from(self.made().foot) / self.size()
    }

    /// How tall it is, in the units it was modelled in: things keep their sizes to each other with it.
    pub fn units_tall(self) -> f32 {
        let made = self.made();
        made.size[1] / made.unit
    }
}

fn texture(painter: &Painter, what: Sticker) -> TextureHandle {
    let id = Id::unique(("sticker", what));
    if let Some(texture) = painter.ctx().data(|d| d.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let picture = eframe::icon_data::from_png_bytes(what.made().png).expect("a sticker is a PNG");
    let image = ColorImage::from_rgba_unmultiplied([picture.width as usize, picture.height as usize], &picture.rgba);
    let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
    let texture = painter.ctx().load_texture(format!("sticker-{what:?}"), image, options);
    painter.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

/// The largest that fits in `rect` with its shape kept: in the middle across, and
/// `down` it (0 at the top, 0.5 in the middle, 1 standing on the bottom).
pub fn fitted(rect: Rect, what: Sticker, down: f32) -> Rect {
    let size = what.size();
    let size = size * (rect.width() / size.x).min(rect.height() / size.y);
    Rect::from_min_size(pos2(rect.center().x - size.x / 2.0, rect.top() + (rect.height() - size.y) * down), size)
}

/// As large as fits in the middle of `rect`.
pub fn paint(painter: &Painter, rect: Rect, what: Sticker) {
    paint_in(painter, fitted(rect, what, 0.5), what, Pose::default());
}

/// Standing with its foot at `foot`, `height` tall.
pub fn stand(painter: &Painter, foot: Pos2, height: f32, what: Sticker, pose: Pose) {
    let size = what.size() * (height / what.size().y);
    paint_in(painter, Rect::from_min_size(foot - what.foot() * size, size), what, pose);
}

/// Exactly over `rect`. The pose turns and squashes it about its foot.
pub fn paint_in(painter: &Painter, rect: Rect, what: Sticker, pose: Pose) {
    let foot = rect.min + what.foot() * rect.size();
    let turn = Rot2::from_angle(pose.angle);
    let mut mesh = Mesh::with_texture(texture(painter, what).id());
    mesh.add_rect_with_uv(rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(pose.alpha));
    for v in &mut mesh.vertices {
        let from = v.pos - foot;
        v.pos = foot + turn * vec2(from.x * pose.scale.x * if pose.flip { -1.0 } else { 1.0 }, from.y * pose.scale.y);
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sticker_opens_at_its_size() {
        for what in Sticker::ALL {
            let picture = eframe::icon_data::from_png_bytes(what.made().png).expect("a PNG");
            assert_eq!(vec2(picture.width as f32, picture.height as f32), what.size(), "{what:?}");
        }
    }
}
