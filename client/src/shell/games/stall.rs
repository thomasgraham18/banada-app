//! The owner's own Snow Market things: their cards under "New on the stall",
//! and where they are drawn by the igloo on Home.

use banada_core::{
    manifest::Sha256,
    shells::Shells,
    stall::{Picture, Place, Thing},
};
use banada_ui::motion::{self, Moving};
use eframe::egui::{Align, Layout, TextureHandle, TextureOptions, UiBuilder};

use super::*;
use crate::{
    games::{market, stall as rules},
    services::stall::{Entry, Shelf},
};

/// How tall a card is, and the room for the picture in it.
const CARD: f32 = 262.0;
const PICTURE: f32 = 82.0;

/// The things this PC can draw: what everything about room is judged by.
fn on_hand(shelf: &Shelf) -> Vec<&Thing> {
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
fn fitted(picture: &Picture, tall: f32, wide: f32) -> Vec2 {
    let (w, h) = (picture.width.max(1) as f32, picture.height.max(1) as f32);
    vec2(w, h) * (tall / h).min(wide / w)
}

/// Its picture resting at `at`, moving as the thing does if `live`.
fn draw(painter: &Painter, entry: &Entry, picture: &Picture, at: Rect, live: bool) {
    let texture = texture(painter.ctx(), &entry.thing.sha256, picture);
    let thing = &entry.thing;
    let moving = Moving { movement: thing.movement(), sky: thing.place() == Some(Place::Sky), phase: motion::phase(&thing.id) };
    moving.draw(painter, texture.id(), at, live);
}

/// "New on the stall" in the Snow Market. Nothing at all with nothing to show.
pub(super) fn section(ui: &mut egui::Ui, desk: &mut Desk, shelf: &Shelf, today: &str) {
    let list = listed(desk.igloo.get(), shelf, today);
    if list.is_empty() {
        return;
    }
    let things = on_hand(shelf);
    ui.label(RichText::new("New on the stall").font(text_strong(20.0)).color(kit::pal::warm_white()));
    ui.add_space(space::S);
    grid(ui, &list, 235.0, 4, CARD, |ui, rect, _, entry| card(ui, rect, entry, &things, today, desk));
    ui.add_space(space::L);
}

fn buy_words(price: Shells) -> String {
    let shells = if price == 1u32 { "shell" } else { "shells" };
    format!("Buy · {} {shells}", price.short())
}

fn card(ui: &mut egui::Ui, rect: Rect, entry: &Entry, things: &[&Thing], today: &str, desk: &mut Desk) {
    let thing = &entry.thing;
    let owned = rules::has(desk.igloo.get(), &thing.id);
    let out = rules::shown(desk.igloo.get(), things).iter().any(|(id, _)| *id == thing.id);
    let line = if out { kit::pal::mint() } else { kit::accent() };
    kit::paint::neon_rect(ui.painter(), rect, 1.0, line.gamma_multiply(0.45), 0.15);
    let inside = rect.shrink(12.0);
    if let Some(picture) = &entry.picture {
        // Room to drift to either side; only the card under the pointer moves.
        let size = fitted(picture, PICTURE, inside.width() / 1.4);
        let middle = pos2(inside.center().x, inside.top() + PICTURE / 2.0);
        let live = desk.moves && ui.rect_contains_pointer(rect);
        let painter = ui.painter().with_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect()));
        draw(&painter, entry, picture, Rect::from_center_size(middle, size), live);
    }
    let words = Rect::from_min_max(pos2(inside.left(), inside.top() + PICTURE + 8.0), inside.max);
    let mut ui = ui.new_child(UiBuilder::new().id_salt(("stall-card", &thing.id)).max_rect(words).layout(Layout::top_down(Align::Min)));
    ui.set_clip_rect(words.expand(4.0).intersect(ui.clip_rect()));
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.add(egui::Label::new(RichText::new(&thing.name).font(text_strong(15.0)).color(kit::pal::warm_white())).truncate());
    ui.label(RichText::new(&thing.about).font(text(12.5)).color(kit::pal::text()));
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        if !owned {
            let short = thing.price.saturating_sub(desk.igloo.get().shells);
            if !short.is_zero() {
                ui.label(RichText::new(format!("{} more to go.", short.count())).font(text(12.5)).color(kit::pal::muted()));
            }
            if kit::secondary_button(ui, &buy_words(thing.price), short.is_zero()) {
                desk.igloo.update(|s| rules::buy(s, &thing.id, today, things));
            }
        } else if entry.picture.is_none() {
            ui.label(RichText::new("Yours. Its picture isn't here yet.").font(text(12.5)).color(kit::pal::muted()));
        } else if kit::secondary_button(ui, if out { "Put away" } else { "Put out" }, true) {
            desk.igloo.update(|s| if out { rules::put_away(s, &thing.id) } else { rules::put_out(s, &thing.id, things) });
        }
    });
}

// ------------------------------------------------------------------ Home ---

/// How tall a thing stands and hangs, and the widest it may be, in the
/// scene's units.
const STANDS: (f32, f32) = (54.0, 64.0);
const HANGS: (f32, f32) = (40.0, 80.0);
/// Where the one in the sky hangs: over the bear's left ear, clear of the
/// paper star, the speech tag and the snoring.
const SKY: (f32, f32) = (172.0, 21.0);
/// From one thing to the next on the ground.
const APART: f32 = 70.0;

/// What Home's scene already has in it, in its units from its left edge and
/// top.
pub struct Scene {
    /// The line things stand on.
    pub ground: f32,
    /// From here rightwards the ground is empty (the buddy and company end).
    pub free_from: f32,
    /// How far left and right of the scene there is window left.
    pub left_room: f32,
    pub right_room: f32,
    /// Buddies that moved into the village stand at the far left.
    pub residents: bool,
    /// Where the scene's ground line ends; `None`: there is none past the igloo.
    pub line: Option<f32>,
}

/// Where things on the ground may stand (their middles), the best first: to
/// the right of everybody, then what the Snow Market's own things leave free,
/// then left of the scene.
fn spots(save: &IglooSave, scene: &Scene) -> Vec<f32> {
    let half = STANDS.1 / 2.0;
    let mut out: Vec<f32> = (0..rules::OUT_AT_ONCE)
        .map(|n| scene.free_from + half + APART * n as f32)
        .take_while(|x| x + half <= scene.right_room)
        .collect();
    let taken: Vec<(Item, f32)> = market::ground_places(save).into_iter().map(|(item, x, _)| (item, x)).collect();
    // The market's own places; the third is in front of the igloo, so last.
    out.extend([128.0, 46.0, 214.0].into_iter().filter(|spot| {
        let wide = |item| matches!(item, Item::FishingHole | Item::IceRink);
        let free = taken.iter().all(|(item, x)| (x - spot).abs() > if wide(*item) { 90.0 } else { 60.0 });
        free && !(scene.residents && *spot < 100.0)
    }));
    out.extend([-44.0, -44.0 - APART].into_iter().filter(|x| x - half >= scene.left_room));
    out
}

/// Where the things that are out go: each with the box it is drawn in.
fn places(save: &IglooSave, shelf: &Shelf, scene: &Scene) -> Vec<(String, Rect)> {
    let mut free = spots(save, scene).into_iter();
    rules::shown(save, &on_hand(shelf))
        .into_iter()
        .filter_map(|(id, place)| {
            let picture = shelf.entry(&id)?.picture.as_ref()?;
            let at = match place {
                Place::Sky => Rect::from_center_size(pos2(SKY.0, SKY.1), fitted(picture, HANGS.0, HANGS.1)),
                Place::Ground => {
                    let size = fitted(picture, STANDS.0, STANDS.1);
                    Rect::from_min_size(pos2(free.next()? - size.x / 2.0, scene.ground - size.y), size)
                }
            };
            Some((id, at))
        })
        .collect()
}

/// `corner`: the scene's top left on screen; `k`: how large it is drawn;
/// `moves`: Windows wants movement.
pub fn paint_home(ui: &egui::Ui, save: &IglooSave, shelf: &Shelf, corner: Pos2, k: f32, scene: &Scene, moves: bool) {
    let all = places(save, shelf, scene);
    // The ground goes on under what stands past its end.
    let reach = all.iter().map(|(_, at)| at).filter(|at| at.bottom() >= scene.ground).fold(0.0_f32, |far, at| far.max(at.right()));
    if let Some(from) = scene.line.filter(|from| reach > *from) {
        let y = corner.y + scene.ground * k;
        kit::paint::neon_line(ui.painter(), vec![pos2(corner.x + from * k, y), pos2(corner.x + (reach + 6.0) * k, y)], 3.0, kit::pal::violet());
    }
    for (id, at) in all {
        let Some(entry) = shelf.entry(&id) else { continue };
        let Some(picture) = &entry.picture else { continue };
        let at = Rect::from_min_size(corner + at.min.to_vec2() * k, at.size() * k);
        draw(ui.painter(), entry, picture, at, moves);
    }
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

    fn scene(right_room: f32) -> Scene {
        Scene { ground: 225.0, free_from: 590.0, left_room: 0.0, right_room, residents: false, line: None }
    }

    #[test]
    fn they_stand_past_the_buddy_and_hang_over_the_igloo() {
        let got = places(&bought(&["one", "two", "moon"]), &shelf(), &scene(800.0));
        let at = |id: &str| got.iter().find(|(i, _)| i == id).unwrap().1;
        assert!(at("one").left() >= 590.0 && at("two").left() > at("one").right() && at("two").right() <= 800.0);
        assert_eq!((at("one").bottom(), at("moon").center()), (225.0, pos2(SKY.0, SKY.1)));
        assert!(at("moon").bottom() < 60.0);
    }

    #[test]
    fn with_no_room_on_the_right_they_take_the_places_left_free() {
        let mut save = bought(&["one", "two", "three"]);
        let got = places(&save, &shelf(), &scene(640.0));
        assert_eq!(got.iter().map(|(_, r)| r.center().x).collect::<Vec<_>>(), [128.0, 46.0, 214.0]);
        // A sled of the Snow Market's own stands at the first of its places.
        (save.owned, save.out) = (vec![Item::Sled], vec![Item::Sled]);
        let got = places(&save, &shelf(), &scene(670.0));
        assert_eq!(got.iter().map(|(_, r)| r.center().x).collect::<Vec<_>>(), [622.0, 128.0, 214.0]);
    }

    #[test]
    fn a_thing_without_its_picture_is_not_drawn() {
        assert!(places(&bought(&["lost", "gone-from-the-pack"]), &shelf(), &scene(900.0)).is_empty());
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
