//! The owner's own Snow Market things: their rows under "New on the stall",
//! and what of them is out in Home's village.

use banada_core::{
    manifest::Sha256,
    shells::Shells,
    stall::{Picture, Place, Thing},
};
use banada_ui::motion::{self, Moving};
use banada_ui::fit::{Button, Part};
use eframe::egui::{Align, TextureHandle, TextureOptions};

use super::*;
use crate::{
    games::stall as rules,
    services::stall::{Entry, Shelf},
};

/// The things this PC can draw: what everything about room is judged by.
pub fn on_hand(shelf: &Shelf) -> Vec<&Thing> {
    shelf.entries.iter().filter(|e| e.picture.is_some()).map(|e| &e.thing).collect()
}

/// The cards to show: what is for sale and can be drawn, and what the player
/// has.
fn listed<'a>(save: &IglooSave, shelf: &'a Shelf, today: &str) -> Vec<&'a Entry> {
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

/// "New on the stall" in the Snow Market, from `y` down, `width` units wide.
/// Nothing at all with nothing to show. Returns where the page goes on.
#[allow(clippy::too_many_arguments)]
pub(super) fn section(ui: &mut egui::Ui, fit: Fit, desk: &mut Desk, shelf: &Shelf, today: &str, y: f32, width: f32) -> f32 {
    let list = listed(desk.igloo.get(), shelf, today);
    if list.is_empty() {
        return y;
    }
    let things = on_hand(shelf);
    let painter = ui.painter().clone();
    let label = fit.label(&painter, 0.0, y + 14.0, Align::Min, 19.0, kit::pal::violet(), "New on the stall");
    super::market::named(ui, label, "stall-title", "New on the stall");
    let mut y = y + 30.0;
    // Two abreast where there is room for them.
    let columns = if width >= 1000.0 && list.len() > 1 { 2 } else { 1 };
    let each = (width - 40.0 * (columns - 1) as f32) / columns as f32;
    for row in list.chunks(columns) {
        let tall = row.iter().map(|e| row_tall(ui, fit, desk, e, each)).fold(0.0, f32::max);
        for (i, entry) in row.iter().enumerate() {
            let place = Rect::from_min_size(pos2(i as f32 * (each + 40.0), y), vec2(each, tall));
            one(ui, fit, place, entry, &things, today, desk);
        }
        y += tall;
        painter.hline(fit.pos(0.0, 0.0).x..=fit.pos(width, 0.0).x, fit.pos(0.0, y).y, Stroke::new(1.0, kit::look().line_soft));
    }
    y + 8.0
}

/// The picture's room, the gap, and the button with what is said under it.
const PICTURE: (f32, f32) = (130.0, 84.0);
const GAP: f32 = 24.0;
const BUTTON: f32 = 250.0;

fn words_wide(width: f32) -> f32 {
    width - PICTURE.0 - GAP - BUTTON - GAP
}

fn row_tall(ui: &egui::Ui, fit: Fit, _desk: &Desk, entry: &Entry, width: f32) -> f32 {
    let more = fit.second_line(ui.painter(), text, 21.0, words_wide(width), &entry.thing.about);
    (66.0 + more + 22.0).max(118.0)
}

/// One thing: its picture, its name and words, and what can be done.
#[allow(clippy::too_many_arguments)]
fn one(ui: &mut egui::Ui, fit: Fit, place: Rect, entry: &Entry, things: &[&Thing], today: &str, desk: &mut Desk) {
    let thing = &entry.thing;
    let owned = rules::has(desk.igloo.get(), &thing.id);
    let out = rules::shown(desk.igloo.get(), things).iter().any(|(id, _)| *id == thing.id);
    let (x, y) = (place.left(), place.top());
    let middle = y + place.height() / 2.0;
    let painter = ui.painter().clone();
    let area = fit.rect(x, y, place.width(), place.height());
    if let Some(picture) = &entry.picture {
        // Room to drift to either side; only the one under the pointer moves.
        let size = fitted(picture, fit.len(PICTURE.1), fit.len(PICTURE.0) / 1.4);
        let at = fit.pos(x + PICTURE.0 / 2.0, middle);
        let live = desk.moves && ui.rect_contains_pointer(area);
        let painter = painter.with_clip_rect(area.intersect(ui.clip_rect()));
        draw(&painter, entry, picture, Rect::from_center_size(at, size), live);
    }
    let left = x + PICTURE.0 + GAP;
    let wide = words_wide(place.width());
    let top = middle - (place.height() - 22.0).max(0.0) / 2.0 + 14.0;
    let name = fit.words(&painter, left, top, Align::Min, text_strong, 26.0, 0.0, kit::pal::warm_white(), wide, &thing.name);
    super::market::named(ui, name, &format!("stall-{}", thing.id), &thing.name);
    fit.two_lines(&painter, left, top + 34.0, Align::Min, text, 21.0, kit::pal::muted(), wide, &thing.about);

    let button_x = x + place.width() - BUTTON;
    let mut mine = super::market::own(ui, ("stall", &thing.id));
    let note = |ui: &mut egui::Ui, y: f32, words: &str| {
        let rect = fit.words(ui.painter(), button_x + BUTTON / 2.0, y, Align::Center, text, 19.0, 0.0, kit::pal::muted(), BUTTON, words);
        super::market::named(ui, rect, "stall-note", words);
    };
    if !owned {
        let short = thing.price.saturating_sub(desk.igloo.get().shells);
        let accessible = buy_words(thing.price);
        let amount = thing.price.short();
        let parts = [Part::Words("Buy"), Part::Picture(Sticker::Shell, 26.0), Part::Words(&amount)];
        let mut button = Button::outline(&accessible, &parts, kit::accent());
        button.enabled = short.is_zero();
        let at = middle - if short.is_zero() { 28.0 } else { 40.0 };
        if fit.button(&mut mine, fit.rect(button_x, at, BUTTON, 56.0), &button).clicked() {
            desk.igloo.update(|s| rules::buy(s, &thing.id, today, things));
        }
        if !short.is_zero() {
            note(&mut mine, at + 74.0, &format!("{} more to go.", short.count()));
        }
    } else if entry.picture.is_none() {
        note(&mut mine, middle, "Yours. Its picture isn't here yet.");
    } else {
        let words = if out { "Put away" } else { "Put out" };
        let parts = [Part::Words(words)];
        let color = if out { kit::pal::mint() } else { kit::accent() };
        if fit.button(&mut mine, fit.rect(button_x, middle - 28.0, BUTTON, 56.0), &Button::outline(words, &parts, color)).clicked() {
            desk.igloo.update(|s| if out { rules::put_away(s, &thing.id) } else { rules::put_out(s, &thing.id, things) });
        }
    }
}

fn buy_words(price: Shells) -> String {
    let shells = if price == 1u32 { "shell" } else { "shells" };
    format!("Buy · {} {shells}", price.short())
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
