//! The page's pictures: stickers, the crew's lemming and Hunter, and the three
//! drawn for this page (saw, kiln, ice pick).

use banada_ui::{
    sprite::{self, Pose},
    sticker::{self, Sticker},
};
use eframe::egui::{self, pos2, Color32, ColorImage, Id, Painter, Rect, TextureFilter, TextureHandle, TextureOptions};

use crate::games::bricks::{Crew, Landmark, Memory, Tool};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Art {
    Sticker(Sticker),
    Lemming,
    Saw,
    Kiln,
    Pick,
}

const LEMMING: &[u8] = include_bytes!("../../../../../assets/buddies/lemming-crew.png");

impl Art {
    pub fn of_crew(crew: Crew) -> Art {
        match crew {
            Crew::Snowman => Art::Sticker(Sticker::Snowman),
            Crew::Lemmings => Art::Lemming,
            Crew::Sled => Art::Sticker(Sticker::Sled),
            Crew::Saw => Art::Saw,
            Crew::Walrus => Art::Sticker(Sticker::SnowWalrus),
            Crew::Kiln => Art::Kiln,
        }
    }

    pub fn of_tool(tool: Tool) -> Art {
        match tool {
            Tool::Mittens => Art::Sticker(Sticker::QuizMitten),
            Tool::IcePick => Art::Pick,
        }
    }

    pub fn of_landmark(landmark: Landmark) -> Art {
        Art::Sticker(match landmark {
            Landmark::Igloo => Sticker::IglooAwake,
            Landmark::Lanterns => Sticker::Lantern,
            Landmark::Hut => Sticker::PlaceFishingHut,
            Landmark::Guests => Sticker::LittleCyan,
            Landmark::Depot => Sticker::PlaceDepot,
            Landmark::Cocoa => Sticker::PlaceCocoa,
            Landmark::Rink => Sticker::PlaceRink,
            Landmark::Lighthouse => Sticker::PlaceLighthouse,
            Landmark::HotSpring => Sticker::PlaceHotSpring,
            Landmark::Tower => Sticker::PlaceTower,
        })
    }

    pub fn of_memory(memory: Memory) -> Art {
        Art::Sticker(match memory {
            Memory::EarlyRisers => Sticker::Snowman,
            Memory::LongNights => Sticker::Lantern,
            Memory::WarmMittens => Sticker::QuizMitten,
        })
    }

    /// As large as fits in the middle of `rect`.
    pub fn paint(self, painter: &Painter, rect: Rect, pose: Pose) {
        match self {
            Art::Sticker(what) => sticker::paint_in(painter, sticker::fitted(rect, what, 0.5), what, pose),
            Art::Lemming => lemming(painter, rect, pose),
            Art::Saw => drawn(painter, "brick-saw", include_str!("../../../../../assets/bricks/saw.svg"), rect, pose),
            Art::Kiln => drawn(painter, "brick-kiln", include_str!("../../../../../assets/bricks/kiln.svg"), rect, pose),
            Art::Pick => drawn(painter, "brick-pick", include_str!("../../../../../assets/bricks/pick.svg"), rect, pose),
        }
    }
}

/// One of the three SVGs, in its own colours whatever the theme.
fn drawn(painter: &Painter, key: &str, svg: &str, rect: Rect, pose: Pose) {
    let inner = svg.split_once('>').map_or("", |(_, rest)| rest);
    let inner = inner.rsplit_once("</svg>").map_or(inner, |(body, _)| body);
    let side = rect.width().min(rect.height());
    let square = Rect::from_center_size(rect.center(), egui::Vec2::splat(side));
    sprite::paint_fixed(painter, key, [0.0, 0.0, 300.0, 300.0], 0.0, square, pose, |_| inner.to_owned());
}

fn lemming(painter: &Painter, rect: Rect, pose: Pose) {
    let id = Id::unique("lemming-crew");
    let kept = painter.ctx().data(|d| d.get_temp::<TextureHandle>(id));
    let texture = match kept {
        Some(texture) => texture,
        None => {
            let Ok(picture) = eframe::icon_data::from_png_bytes(LEMMING) else { return };
            let image = ColorImage::from_rgba_unmultiplied([picture.width as usize, picture.height as usize], &picture.rgba);
            let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
            let texture = painter.ctx().load_texture("lemming-crew", image, options);
            painter.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
            texture
        }
    };
    let size = texture.size_vec2();
    let size = size * (rect.width() / size.x).min(rect.height() / size.y);
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.image(texture.id(), Rect::from_center_size(rect.center(), size), whole, Color32::WHITE.gamma_multiply(pose.alpha));
}
