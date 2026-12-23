//! The strip under the village: one tile per feature, and Updates. Tiles are
//! cards with pictures where the strip is tall, one low row where it isn't,
//! and in a low window they are below the village instead.

use banada_ui::{
    self as kit,
    scene,
    sprite::Pose,
    sticker::{self, Sticker},
    Tone,
};
use eframe::egui::{self, pos2, vec2, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::{Do, Section};
use crate::{
    features::{ContentUpdate, Feature},
    shell::{Nav, Page},
};

/// The least a tile is wide where there are rows to spare, and in the one low
/// row under the village; and how high a row is below it.
const WIDE: f32 = 150.0;
const NARROW: f32 = 118.0;
const LOW: f32 = 62.0;
/// The most a card's picture is wide and high.
const PICTURE: f32 = 80.0;

struct Tile {
    title: String,
    status: String,
    badge: Option<(String, Tone)>,
    /// The tile's own button.
    action: Option<(String, Nav)>,
    click: Do,
    picture: Option<Sticker>,
    /// Its status is something to do.
    lit: bool,
}

fn picture(id: &str) -> Option<Sticker> {
    Some(match id {
        "mods" => Sticker::PlaceDepot,
        "send" => Sticker::Mailbox,
        "requests" => Sticker::IceWindow,
        "winutil" => Sticker::SnowFort,
        "minecraft" => Sticker::IglooAwake,
        "downloads" => Sticker::Sled,
        _ => return None,
    })
}

fn tiles(features: &[Box<dyn Feature>]) -> Vec<Tile> {
    let mut out: Vec<Tile> = features
        .iter()
        .enumerate()
        .map(|(i, feature)| {
            let card = feature.card();
            Tile {
                title: card.title,
                status: card.status,
                badge: card.badge,
                action: card.action.map(|a| (a, Nav::CardAction(i))),
                click: Do::Nav(Nav::Go(Page::Feature(i))),
                picture: picture(feature.id()),
                lit: false,
            }
        })
        .collect();
    out.push(updates(features));
    out
}

fn updates(features: &[Box<dyn Feature>]) -> Tile {
    let waiting: Vec<(usize, ContentUpdate)> = features.iter().enumerate().flat_map(|(i, f)| f.updates().into_iter().map(move |u| (i, u))).collect();
    let mut tile = Tile {
        title: "Updates".to_owned(),
        status: "Everything is up to date".to_owned(),
        badge: None,
        action: None,
        click: Do::Below(Section::Updates),
        picture: Some(Sticker::Lantern),
        lit: !waiting.is_empty(),
    };
    match &waiting[..] {
        [] => {}
        [(i, update)] => {
            tile.status = format!("{} {}", update.name, update.available_version);
            match &update.busy {
                Some(busy) => tile.status = format!("{}: {busy}", update.name),
                None => {
                    let label = if update.problem.is_some() { "Retry" } else { update.action.as_str() };
                    tile.action = Some((label.to_owned(), Nav::StartUpdate(*i, update.entry_id.clone())));
                }
            }
        }
        many => tile.status = format!("{} waiting", many.len()),
    }
    tile
}

/// How high the tiles are in a low window, `wide` wide.
pub(super) fn height_below(features: &[Box<dyn Feature>], wide: f32) -> f32 {
    grid(features.len() + 1, wide).1 as f32 * LOW
}

/// How many across and down.
fn grid(tiles: usize, wide: f32) -> (usize, usize) {
    let columns = ((wide / WIDE) as usize).clamp(1, tiles.max(1));
    (columns, tiles.div_ceil(columns))
}

/// The tiles in `band`, as `strip` says: cards with pictures in its columns
/// where it is tall enough for them.
pub(super) fn show(ui: &mut egui::Ui, band: Rect, strip: scene::Strip, features: &[Box<dyn Feature>]) -> Option<Do> {
    let look = kit::look();
    ui.painter().rect_filled(band, 0, look.ground);
    ui.painter().hline(band.x_range(), band.top(), Stroke::new(2.0, kit::accent().gamma_multiply(0.5)));
    let tiles = tiles(features);
    // One row under the village while they fit; else two, of titles alone.
    let one_row = !strip.cards && band.height() < 2.0 * LOW && band.width() >= NARROW * tiles.len() as f32;
    let (columns, rows) = match (strip.cards, one_row) {
        (true, _) => (strip.columns, tiles.len().div_ceil(strip.columns)),
        (false, true) => (tiles.len(), 1),
        (false, false) => grid(tiles.len(), band.width()),
    };
    let size = vec2(band.width() / columns as f32, band.height() / rows as f32);
    let mut asked = None;
    for (n, tile) in tiles.into_iter().enumerate() {
        let at = band.min + vec2((n % columns) as f32 * size.x, (n / columns) as f32 * size.y);
        let cell = Rect::from_min_size(at, size);
        if n % columns > 0 {
            ui.painter().vline(cell.left(), cell.y_range(), Stroke::new(1.0, look.line_soft));
        }
        if let Some(go) = one(ui, cell, tile, strip.cards, n) {
            asked = Some(go);
        }
    }
    asked
}

fn one(ui: &mut egui::Ui, cell: Rect, tile: Tile, card: bool, n: usize) -> Option<Do> {
    let id = ui.scope_id().with(("home-tile", n));
    let response = ui.interact(cell, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tile.title));
    if response.hovered() {
        ui.painter().rect_filled(cell, 0, kit::accent().gamma_multiply(0.06));
    }
    let mut inside = cell.shrink2(vec2(14.0, 8.0));
    let painter = ui.painter().with_clip_rect(cell.intersect(ui.clip_rect()));
    // A card has its picture to the left of the words.
    if let Some(what) = tile.picture.filter(|_| card) {
        let side = PICTURE.min(inside.height()).min(inside.width() * 0.3);
        let room = Rect::from_min_size(pos2(inside.left(), cell.center().y - side / 2.0), vec2(side, side));
        sticker::paint_in(&painter, sticker::fitted(room, what, 1.0), what, Pose::default());
        inside.min.x = room.right() + 14.0;
    }
    inside = Rect::from_center_size(pos2(inside.center().x, cell.center().y), vec2(inside.width(), inside.height().min(42.0)));
    // A very low row has room for the title alone.
    let terse = cell.height() < 50.0;
    let text = |words: &str, font: egui::FontId, color: Color32, at: egui::Pos2, wide: f32| {
        kit::paint::text_elided(&painter, at, words, font, color, wide)
    };
    // The button sits at the right of the title.
    let mut asked = None;
    let mut wide = inside.width();
    if let Some((label, go)) = tile.action {
        let galley = painter.layout_no_wrap(label.clone(), kit::text_strong(12.0), kit::accent());
        let button = Rect::from_min_size(pos2(inside.right() - galley.size().x - 14.0, inside.top()), galley.size() + vec2(14.0, 6.0));
        painter.rect_stroke(button, 8.0, Stroke::new(1.0, kit::accent()), StrokeKind::Inside);
        painter.galley(button.min + vec2(7.0, 3.0), galley, kit::accent());
        let press = ui.interact(button, id.with("action"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        press.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        if press.clicked() {
            asked = Some(Do::Nav(go));
        }
        wide -= button.width() + 8.0;
    }
    let title_at = if terse { pos2(inside.left(), cell.center().y) } else { inside.min + vec2(0.0, 9.0) };
    text(&tile.title, kit::text_strong(15.0), kit::pal::text(), title_at, wide);
    if terse {
        let clicked = response.on_hover_text(&tile.status).clicked();
        return asked.or(clicked.then_some(tile.click));
    }
    let badge = tile.badge.map(|(words, tone)| (painter.layout_no_wrap(words.to_uppercase(), kit::mono(10.0), tone.color()), tone));
    let mut left = inside.left();
    if let Some((galley, tone)) = badge {
        let at = pos2(left, inside.top() + 31.0 - galley.size().y / 2.0);
        let width = galley.size().x;
        painter.galley(at, galley, tone.color());
        left += width + 8.0;
    }
    let color = if tile.lit { kit::accent() } else { kit::pal::text_body() };
    text(&tile.status, kit::text(13.0), color, pos2(left, inside.top() + 31.0), inside.right() - left);
    let clicked = response.on_hover_text(&tile.status).clicked();
    asked.or(clicked.then_some(tile.click))
}
