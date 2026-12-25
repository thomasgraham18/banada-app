//! The owner's own Snow Market things: which of them the market shows, their
//! pictures, and what of them is out in Home's village.

use banada_core::{
    manifest::Sha256,
    stall::{Picture, Place, Thing},
};
use banada_ui::motion::{self, Moving};
use eframe::egui::{TextureHandle, TextureOptions};

use super::*;
use crate::{
    games::stall as rules,
    services::stall::{Entry, Shelf},
};

/// The things this PC can draw: what everything about room is judged by.
pub fn on_hand(shelf: &Shelf) -> Vec<&Thing> {
    shelf.entries.iter().filter(|e| e.picture.is_some()).map(|e| &e.thing).collect()
}

/// What the market shows: what is for sale and can be drawn, and what the player
/// has.
pub(super) fn listed<'a>(save: &IglooSave, shelf: &'a Shelf, today: &str) -> Vec<&'a Entry> {
    shelf.entries.iter().filter(|e| rules::has(save, &e.thing.id) || e.picture.is_some() && e.thing.for_sale(today)).collect()
}

/// The picture as a texture, made once.
fn texture(ctx: &egui::Context, hash: &Sha256, picture: &Picture) -> TextureHandle {
    let id = egui::Id::unique(("stall-picture", hash.to_hex()));
    ctx.data(|d| d.get_temp::<TextureHandle>(id)).unwrap_or_else(|| {
        let size = [picture.width as usize, picture.height as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, &picture.rgba);
        let texture = ctx.load_texture(hash.to_hex(), image, TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR });
        ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    })
}

/// How large a picture is drawn: `tall` high, or less if that is wider than
/// `wide`.
pub fn fitted(picture: &Picture, tall: f32, wide: f32) -> Vec2 {
    let (w, h) = (picture.width.max(1) as f32, picture.height.max(1) as f32);
    vec2(w, h) * (tall / h).min(wide / w)
}

/// Its picture resting at `at`, moving as the thing does if `live`.
pub fn draw(painter: &Painter, entry: &Entry, picture: &Picture, at: Rect, live: bool) {
    let texture = texture(painter.ctx(), &entry.thing.sha256, picture);
    let thing = &entry.thing;
    let moving = Moving { movement: thing.movement(), sky: thing.place() == Some(Place::Sky), phase: motion::phase(&thing.id) };
    moving.draw(painter, texture.id(), at, live);
}

// ------------------------------------------------------------------ Home ---

/// What is out, to stand in Home's village: each with its picture and whether
/// it stands on the ground or hangs in the sky.
pub fn out_at_home<'a>(save: &IglooSave, shelf: &'a Shelf) -> Vec<(&'a Entry, &'a Picture, Place)> {
    rules::shown(save, &on_hand(shelf))
        .into_iter()
        .filter_map(|(id, place)| {
            let entry = shelf.entry(&id)?;
            Some((entry, entry.picture.as_deref()?, place))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::stall::tests::thing;
    use std::sync::Arc;

    fn shelf() -> Shelf {
        let picture = Some(Arc::new(Picture { width: 8, height: 8, rgba: vec![255; 256] }));
        let entries = [("one", Place::Ground), ("two", Place::Ground), ("three", Place::Ground), ("moon", Place::Sky), ("lost", Place::Ground)]
            .map(|(id, p)| Entry { thing: thing(id, p, 1), picture: picture.clone().filter(|_| id != "lost") });
        Shelf { entries: entries.to_vec() }
    }

    fn bought(ids: &[&str]) -> IglooSave {
        let bought = ids.iter().map(|id| rules::Bought { id: (*id).into(), name: (*id).into(), out: true }).collect();
        IglooSave { bought, ..Default::default() }
    }

    #[test]
    fn a_thing_without_its_picture_is_not_drawn() {
        let shelf = shelf();
        assert!(out_at_home(&bought(&["lost", "gone-from-the-pack"]), &shelf).is_empty());
        assert_eq!(out_at_home(&bought(&["one", "moon"]), &shelf).len(), 2);
    }

    #[test]
    fn the_cards_are_what_is_for_sale_and_what_is_theirs() {
        let mut shelf = shelf();
        shelf.entries[0].thing.off = true;
        shelf.entries[1].thing.from = Some("2027-01-01".into());
        let ids = |save: &IglooSave| listed(save, &shelf, "2026-12-22").iter().map(|e| e.thing.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&IglooSave::default()), ["three", "moon"]);
        assert_eq!(ids(&bought(&["one", "lost"])), ["one", "three", "moon", "lost"]);
    }
}
