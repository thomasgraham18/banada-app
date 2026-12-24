//! The owner's own Snow Market things: their cards under "New on the stall",
//! and what of them is out in Home's village.

use banada_core::{
    manifest::Sha256,
    shells::Shells,
    stall::{Picture, Place, Thing},
};
use banada_ui::motion::{self, Moving};
use eframe::egui::{Align, Layout, TextureHandle, TextureOptions, UiBuilder};

use super::*;
use crate::{
    games::stall as rules,
    services::stall::{Entry, Shelf},
};

/// How tall a card is, and the room for the picture in it.
const CARD: f32 = 262.0;
const PICTURE: f32 = 82.0;

/// The things this PC can draw: what everything about room is judged by.
pub fn on_hand(shelf: &Shelf) -> Vec<&Thing> {
    shelf
        .entries
        .iter()
        .filter(|e| e.picture.is_some())
        .map(|e| &e.thing)
        .collect()
}

/// The cards to show: what is for sale and can be drawn, and what the player
/// has.
fn listed<'a>(save: &IglooSave, shelf: &'a Shelf, today: &str) -> Vec<&'a Entry> {
    shelf
        .entries
        .iter()
        .filter(|e| rules::has(save, &e.thing.id) || e.picture.is_some() && e.thing.for_sale(today))
        .collect()
}

/// The picture as a texture, made once.
fn texture(ctx: &egui::Context, hash: &Sha256, picture: &Picture) -> TextureHandle {
    let id = egui::Id::unique(("stall-picture", hash.to_hex()));
    ctx.data(|d| d.get_temp::<TextureHandle>(id))
        .unwrap_or_else(|| {
            let size = [picture.width as usize, picture.height as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, &picture.rgba);
            let texture = ctx.load_texture(
                hash.to_hex(),
                image,
                TextureOptions {
                    mipmap_mode: Some(egui::TextureFilter::Linear),
                    ..TextureOptions::LINEAR
                },
            );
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
    let moving = Moving {
        movement: thing.movement(),
        sky: thing.place() == Some(Place::Sky),
        phase: motion::phase(&thing.id),
    };
    moving.draw(painter, texture.id(), at, live);
}

/// "New on the stall" in the Snow Market. Nothing at all with nothing to show.
pub(super) fn section(ui: &mut egui::Ui, desk: &mut Desk, shelf: &Shelf, today: &str) {
    let list = listed(desk.igloo.get(), shelf, today);
    if list.is_empty() {
        return;
    }
    let things = on_hand(shelf);
    ui.label(
        RichText::new("New on the stall")
            .font(text_strong(20.0))
            .color(kit::pal::warm_white()),
    );
    ui.add_space(space::S);
    grid(ui, &list, 235.0, 4, CARD, |ui, rect, _, entry| {
        card(ui, rect, entry, &things, today, desk)
    });
    ui.add_space(space::L);
}

fn buy_words(price: Shells) -> String {
    let shells = if price == 1u32 { "shell" } else { "shells" };
    format!("Buy · {} {shells}", price.short())
}

fn card(
    ui: &mut egui::Ui,
    rect: Rect,
    entry: &Entry,
    things: &[&Thing],
    today: &str,
    desk: &mut Desk,
) {
    let thing = &entry.thing;
    let owned = rules::has(desk.igloo.get(), &thing.id);
    let out = rules::shown(desk.igloo.get(), things)
        .iter()
        .any(|(id, _)| *id == thing.id);
    let line = if out { kit::pal::mint() } else { kit::accent() };
    kit::paint::neon_rect(ui.painter(), rect, 1.0, line.gamma_multiply(0.45), 0.15);
    let inside = rect.shrink(12.0);
    if let Some(picture) = &entry.picture {
        // Room to drift to either side; only the card under the pointer moves.
        let size = fitted(picture, PICTURE, inside.width() / 1.4);
        let middle = pos2(inside.center().x, inside.top() + PICTURE / 2.0);
        let live = desk.moves && ui.rect_contains_pointer(rect);
        let painter = ui
            .painter()
            .with_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect()));
        draw(
            &painter,
            entry,
            picture,
            Rect::from_center_size(middle, size),
            live,
        );
    }
    let words = Rect::from_min_max(
        pos2(inside.left(), inside.top() + PICTURE + 8.0),
        inside.max,
    );
    let mut ui = ui.new_child(
        UiBuilder::new()
            .id_salt(("stall-card", &thing.id))
            .max_rect(words)
            .layout(Layout::top_down(Align::Min)),
    );
    ui.set_clip_rect(words.expand(4.0).intersect(ui.clip_rect()));
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.add(
        egui::Label::new(
            RichText::new(&thing.name)
                .font(text_strong(15.0))
                .color(kit::pal::warm_white()),
        )
        .truncate(),
    );
    ui.label(
        RichText::new(&thing.about)
            .font(text(12.5))
            .color(kit::pal::text()),
    );
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        if !owned {
            let short = thing.price.saturating_sub(desk.igloo.get().shells);
            if !short.is_zero() {
                ui.label(
                    RichText::new(format!("{} more to go.", short.count()))
                        .font(text(12.5))
                        .color(kit::pal::muted()),
                );
            }
            if kit::secondary_button(ui, &buy_words(thing.price), short.is_zero()) {
                desk.igloo
                    .update(|s| rules::buy(s, &thing.id, today, things));
            }
        } else if entry.picture.is_none() {
            ui.label(
                RichText::new("Yours. Its picture isn't here yet.")
                    .font(text(12.5))
                    .color(kit::pal::muted()),
            );
        } else if kit::secondary_button(ui, if out { "Put away" } else { "Put out" }, true) {
            desk.igloo.update(|s| {
                if out {
                    rules::put_away(s, &thing.id)
                } else {
                    rules::put_out(s, &thing.id, things)
                }
            });
        }
    });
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
        let picture = Some(Arc::new(Picture {
            width: 8,
            height: 8,
            rgba: vec![255; 256],
        }));
        let entries = [
            ("one", Place::Ground),
            ("two", Place::Ground),
            ("three", Place::Ground),
            ("moon", Place::Sky),
            ("lost", Place::Ground),
        ]
        .map(|(id, p)| Entry {
            thing: thing(id, p, 1),
            picture: picture.clone().filter(|_| id != "lost"),
        });
        Shelf {
            entries: entries.to_vec(),
        }
    }

    fn bought(ids: &[&str]) -> IglooSave {
        let bought = ids
            .iter()
            .map(|id| rules::Bought {
                id: (*id).into(),
                name: (*id).into(),
                out: true,
            })
            .collect();
        IglooSave {
            bought,
            ..Default::default()
        }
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
        let ids = |save: &IglooSave| {
            listed(save, &shelf, "2026-12-22")
                .iter()
                .map(|e| e.thing.id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&IglooSave::default()), ["three", "moon"]);
        assert_eq!(
            ids(&bought(&["one", "lost"])),
            ["one", "three", "moon", "lost"]
        );
    }
}
