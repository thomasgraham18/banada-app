//! The ground as a picture: made on a thread of its own at the screen's pixels,
//! kept until the size or the village changes, and shown stretched while the
//! next one is being made, so the window never waits for it.

use std::sync::mpsc::{channel, Receiver, TryRecvError};

use eframe::egui::{
    epaint::{Mesh, Vertex},
    pos2, vec2, Color32, ColorImage, Context, Painter, Pos2, Rect, Shape, TextureHandle, TextureId, TextureOptions, TextureWrapMode,
};

use super::{
    alive,
    ground::{self, Built},
    layout::Layout,
    palette::Palette,
};
use crate::{
    sprite,
    tokens::{theme, Theme},
};

/// The longest side of a picture, in pixels, where the graphics card takes it.
const MOST: f32 = 3440.0;
/// The aurora is soft: this many pixels to a unit of the picture.
const AURORA_PIXELS: f32 = 0.2;

/// What a picture is made of.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Key {
    /// The scene's space, and how far it goes on beside it.
    area: [i32; 3],
    pixels: [u32; 2],
    friends: usize,
    built: Built,
    theme: Theme,
}

struct Images {
    ground: ColorImage,
    aurora: ColorImage,
}

struct Shown {
    key: Key,
    ground: TextureHandle,
    aurora: TextureHandle,
}

/// The kept picture, and the one being made.
#[derive(Default)]
pub struct Backdrop {
    shown: Option<Shown>,
    making: Option<(Key, Receiver<Option<Images>>)>,
    asked: Option<Key>,
    /// One that could not be made: not to be tried again and again.
    failed: Option<Key>,
}

fn key(layout: &Layout, built: Built, ctx: &Context) -> Key {
    let size = layout.ground().size() * ctx.pixels_per_point();
    let most = MOST.min(ctx.input(|i| i.max_texture_side) as f32);
    let fit = (most / size.max_elem()).min(1.0);
    Key {
        area: [layout.area.width().round() as i32, layout.area.height().round() as i32, layout.beside.round() as i32],
        pixels: [(size.x * fit).round().max(1.0) as u32, (size.y * fit).round().max(1.0) as u32],
        friends: layout.plots.len(),
        built,
        theme: theme(),
    }
}

fn picture(view: Rect, body: &str, pixels: [u32; 2]) -> Option<ColorImage> {
    let rgba = sprite::render(ground::view_box(view), body, pixels)?;
    Some(ColorImage::from_rgba_premultiplied(pixels.map(|v| v as usize), &rgba))
}

fn images(layout: &Layout, key: Key) -> Option<Images> {
    let palette = Palette::of(key.theme);
    let body = ground::body(layout, key.built, &palette);
    let sky = ground::aurora_view(layout);
    let small = [(sky.x * AURORA_PIXELS).round() as u32, (sky.y * AURORA_PIXELS).round() as u32];
    Some(Images {
        ground: picture(ground::view(layout), &body, key.pixels)?,
        aurora: picture(Rect::from_min_size(Pos2::ZERO, sky), &ground::aurora(&palette), small)?,
    })
}

/// The ground over `rect`, each height of it sampled as far aside as the view
/// has it. The picture is mirrored past its edge where it would leave a gap.
fn picture_moved(painter: &Painter, texture: TextureId, rect: Rect, frame: &alive::Frame) {
    const ROWS: u32 = 32;
    let mut mesh = Mesh::with_texture(texture);
    for i in 0..=ROWS {
        let v = i as f32 / ROWS as f32;
        let y = rect.top() + rect.height() * v;
        let by = frame.depth.at(y);
        for (x, u) in [(rect.left(), 0.0), (rect.right(), 1.0)] {
            let uv = pos2(u - by.x / rect.width(), v - by.y / rect.height());
            mesh.vertices.push(Vertex { pos: pos2(x, y), uv, color: Color32::WHITE });
        }
    }
    for i in 0..ROWS {
        let a = 2 * i;
        mesh.indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
    }
    painter.add(Shape::mesh(mesh));
}

impl Backdrop {
    /// Is what was last painted the picture asked for, not an older one?
    pub fn ready(&self) -> bool {
        self.shown.as_ref().is_some_and(|s| Some(s.key) == self.asked)
    }

    /// Paint the ground of `layout` and the aurora, `aurora` 0 to 1 of its
    /// strength.
    pub fn paint(&mut self, painter: &Painter, layout: &Layout, built: Built, aurora: f32) {
        self.paint_alive(painter, layout, built, aurora, &alive::Frame::default());
    }

    /// `paint` as one frame of the living village: moved with the view, under
    /// that hour's and weather's sky.
    pub fn paint_alive(&mut self, painter: &Painter, layout: &Layout, built: Built, aurora: f32, frame: &alive::Frame) {
        let ctx = painter.ctx();
        let asked = key(layout, built, ctx);
        self.asked = Some(asked);
        self.take(ctx);
        if self.making.is_none() && self.failed != Some(asked) && self.shown.as_ref().is_none_or(|s| s.key != asked) {
            self.make(ctx, layout.clone(), asked);
        }
        let ground = layout.ground();
        let painter = painter.with_clip_rect(ground.intersect(painter.clip_rect()));
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let Some(shown) = &self.shown else {
            painter.rect_filled(ground, 0, Palette::of(theme()).sky_mid);
            return;
        };
        picture_moved(&painter, shown.ground.id(), ground, frame);
        let sky = Rect::from_min_size(layout.scene.min, vec2(layout.map.x, ground::SKY) * layout.scale);
        // It shows on a clear night only.
        let clear = frame.air.day == alive::Daytime::Night && matches!(frame.air.weather, alive::Weather::Clear | alive::Weather::Flurries);
        let aurora = if clear { aurora.clamp(0.0, 1.0) } else { 0.0 };
        let by = frame.depth.at(sky.top());
        painter.image(shown.aurora.id(), sky.translate(by), whole, Color32::WHITE.gamma_multiply(aurora));
        alive::grade(&painter, layout, frame.air);
    }

    /// Take the picture the thread has finished, if it has.
    fn take(&mut self, ctx: &Context) {
        let Some((key, done)) = &self.making else { return };
        let images = match done.try_recv() {
            Ok(images) => images,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        let key = *key;
        self.making = None;
        let Some(images) = images else {
            self.failed = Some(key);
            return;
        };
        // Mirrored past its edges, for the view to look a little beyond them.
        let options = TextureOptions { wrap_mode: TextureWrapMode::MirroredRepeat, ..TextureOptions::LINEAR };
        let load = |name, image| ctx.load_texture(name, image, options);
        self.shown = Some(Shown { key, ground: load("village-ground", images.ground), aurora: load("village-aurora", images.aurora) });
    }

    fn make(&mut self, ctx: &Context, layout: Layout, key: Key) {
        let (send, done) = channel();
        let ctx = ctx.clone();
        let made = std::thread::Builder::new().name("village".to_owned()).spawn(move || {
            // Nobody listens any more: the page was closed.
            let _ = send.send(images(&layout, key));
            ctx.request_repaint();
        });
        if made.is_ok() {
            self.making = Some((key, done));
        }
    }
}
