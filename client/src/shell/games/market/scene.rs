//! What stands on the stage for a thing from the stall: the player's own
//! buddy wearing it, or the yard with the igloo, the thing and the buddy.

use super::*;

/// The picture of `item` in `rect`, over the backdrop. `finish`: one being
/// tried on.
pub(super) fn item(ui: &egui::Ui, painter: &Painter, rect: Rect, item: Item, desk: &Desk, finish: Option<u8>) {
    let thing = Thing::Item(item);
    let time = shimmer(ui, desk);
    let finish = finish.unwrap_or_else(|| finishes::shown(&desk.igloo.get().finishes, thing));
    let mut d = desk.dressed();
    // Drawn for a stage 300 by 260 points, and as much bigger as this one is.
    let s = (rect.width() / 300.0).min(rect.height() / 300.0);
    let ground = rect.top() + rect.height() * kit::backdrop::FEET;
    let middle = rect.center().x;
    let alive = buddy::alive(ui, &d, desk.moves);
    // `own`: its size as shown, kept inside the picture with aura and hat.
    let stand = |d: &Dressed, x: f32, own: f32| {
        let own = own.min((ground - rect.top()) * 0.92 / kit::buddy3d::tall(d).max(1.0));
        art::paint_stage(painter, d, buddy::standing(d, pos2(x, ground), own), own / d.relative_size(), Pose::default(), alive);
    };
    let igloo = |x: f32, w: f32| {
        let house = Rect::from_min_size(pos2(x, ground - w * 183.0 / 404.0), vec2(w, w * 190.0 / 404.0));
        art::paint_igloo(painter, house, true);
        house
    };
    let coat = |draw: &dyn Fn(&Painter)| {
        kit::finish::paint(painter, finish, time, |p| draw(p));
    };
    match item {
        _ if item.is_worn() => {
            d.wear = Some(item);
            d.hat = d.hat.filter(|h| !same_spot(*h, item));
            // Close up, whatever its age.
            d.stage = d.stage.max(Stage::Fledgling);
            // An aura reaches far over its buddy: smaller, so all of it fits.
            let room = if d.buddy.aura.is_some() { 0.48 } else { 0.66 };
            stand(&d, middle, (rect.width() * 0.86).min(rect.height() * room));
        }
        Item::StringLights | Item::LanternRow | Item::AuroraLights | Item::IcicleLights | Item::PathLamps => {
            let house = igloo(rect.left() + 6.0 * s, rect.width() * 0.72);
            coat(&|p| igloo_art::paint_lights(p, item, house));
            stand(&d, rect.right() - rect.width() * 0.15, rect.width() * 0.27);
        }
        Item::PaperStar => {
            let house = igloo(rect.left() + 6.0 * s, rect.width() * 0.72);
            coat(&|p| igloo_art::paint_paper_star(p, house, house.width() / 220.0));
            stand(&d, rect.right() - rect.width() * 0.15, rect.width() * 0.27);
        }
        Item::Kite => {
            igloo(rect.left() + 6.0 * s, rect.width() * 0.5);
            coat(&|p| igloo_art::paint_kite(p, pos2(middle - 10.0 * s, ground), 0.9 * s, 0.0));
            stand(&d, rect.right() - rect.width() * 0.17, rect.width() * 0.31);
        }
        _ if item.on_the_ground() => {
            igloo(rect.left() + 6.0 * s, rect.width() * 0.5);
            let down = match item {
                Item::FishingHole => 8.0,
                Item::IceRink => 11.0,
                _ => 1.0,
            };
            coat(&|p| igloo_art::paint_corner(p, item, pos2(middle, ground + down * s), 1.25 * s));
            stand(&d, rect.right() - rect.width() * 0.17, rect.width() * 0.31);
        }
        Item::FloeColours => {
            for (i, glow) in Glow::ALL.iter().enumerate() {
                let at = pos2(rect.left() + rect.width() * (0.3 + 0.4 * (i % 2) as f32), rect.top() + rect.height() * (0.45 + 0.34 * (i / 2) as f32));
                igloo_art::paint_floe(painter, at, 92.0 * s, art::glow_color(*glow), Default::default());
                art::paint_buddy(painter, &d, buddy::standing(&d, at - vec2(0.0, s), 52.0 * s), 52.0 * s, Default::default());
            }
        }
        Item::CardBacks => {
            for (i, x) in [-58.0, 0.0, 58.0].into_iter().enumerate() {
                let card = Rect::from_center_size(rect.center() + vec2(x, 6.0 * (i as f32 - 1.0).abs()) * s, igloo_art::CARD * 1.1 * s);
                let pose = Pose { angle: (i as f32 - 1.0) * 0.16, ..Default::default() };
                igloo_art::paint_card_back(painter, card, true, pose);
            }
        }
        Item::IceChips => {
            let chips = Rect::from_min_max(pos2(middle - 105.0 * s, ground - 88.0 * s), pos2(middle + 15.0 * s, ground));
            igloo_art::paint_item(painter, chips, item);
            stand(&d, middle + 74.0 * s, 84.0 * s);
        }
        Item::RunTrail => {
            let foot = pos2(rect.right() - 74.0 * s, ground);
            trail(painter, (0..40).map(|i| foot + vec2(-34.0 - 5.0 * i as f32, -24.0 - 34.0 * (i as f32 * 0.16).sin().max(0.0)) * s), s);
            stand(&d, foot.x, 84.0 * s);
        }
        _ => {
            let ground = ground - 24.0 * s;
            let own = (rect.width() * 0.6).min((ground - rect.top()) * 0.75 / kit::buddy3d::tall(&d).max(1.0));
            art::paint_stage(painter, &d, buddy::standing(&d, pos2(middle, ground), own), own / d.relative_size(), Pose::default(), alive);
            let galley = painter.layout_no_wrap(desk.name(), text_strong(16.0 * s.min(1.6)), kit::pal::warm_white());
            let at = pos2(middle - galley.size().x / 2.0, ground + 8.0);
            let name = Rect::from_min_size(at, galley.size());
            painter.rect_filled(name.expand2(vec2(9.0, 5.0)), 4.0, kit::look().ground);
            name_frame(painter, name);
            painter.galley(at, galley, kit::pal::warm_white());
        }
    }
}

/// The bought frame around a name.
pub fn name_frame(painter: &Painter, name: Rect) {
    let outer = name.expand2(vec2(9.0, 5.0));
    kit::paint::neon_rect(painter, outer, 1.0, kit::pal::violet(), 0.4);
    painter.rect_stroke(outer.shrink(3.0), kit::radius::BUTTON, Stroke::new(1.0, kit::pal::mint().gamma_multiply(0.55)), egui::StrokeKind::Inside);
}

/// Three glowing lines after something that moves; the points go from it
/// backwards. `k`: how big a unit is.
pub fn trail(painter: &Painter, points: impl Iterator<Item = Pos2>, k: f32) {
    let points: Vec<Pos2> = points.collect();
    for (dy, color) in [(-8.0, kit::pal::mint()), (0.0, art::glow_color(Glow::Cyan)), (8.0, kit::pal::violet())] {
        for (i, two) in points.windows(2).enumerate() {
            let alpha = 0.75 * (1.0 - i as f32 / points.len() as f32);
            let two = [two[0] + vec2(0.0, dy * k), two[1] + vec2(0.0, dy * k)];
            painter.line_segment(two, Stroke::new(5.0 * k, color.gamma_multiply(alpha * 0.25)));
            painter.line_segment(two, Stroke::new(1.8 * k, color.gamma_multiply(alpha)));
        }
    }
}
