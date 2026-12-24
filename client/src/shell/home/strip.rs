//! The strip under the village: one tile per feature, and Updates. Tiles are
//! cards with pictures where the strip is tall, one low row where it isn't,
//! and in a low window they are below the village instead.

use std::sync::Arc;

use banada_ui::{
    self as kit,
    scene,
    sprite::Pose,
    sticker::{self, Sticker},
    Tone,
};
use eframe::egui::{self, pos2, vec2, Color32, CursorIcon, Galley, Painter, Rect, Sense, Stroke, StrokeKind, Vec2};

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
/// A tile's status: its size, and the least it is written in before it is
/// cut.
const STATUS: f32 = 13.0;
const LEAST_STATUS: f32 = 10.5;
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
        (true, _) => {
            // As many across as it takes for the rows to be high enough.
            let most_rows = ((band.height() / LOW) as usize).max(1);
            let columns = strip.columns.max(tiles.len().div_ceil(most_rows));
            (columns, tiles.len().div_ceil(columns))
        }
        (false, true) => (tiles.len(), 1),
        (false, false) => grid(tiles.len(), band.width()),
    };
    let size = vec2(band.width() / columns as f32, band.height() / rows as f32);
    let by = kit::fit::comfort(ui.ctx());
    let mut asked = None;
    let laid: Vec<Laid> = tiles.iter().map(|tile| Laid::new(ui.painter(), tile, size, strip.cards, by)).collect();
    // Every title at the same height, whichever has a second line under it.
    let high = laid.iter().map(|l| l.high).fold(0.0, f32::max);
    for (n, (tile, laid)) in tiles.into_iter().zip(laid).enumerate() {
        let at = band.min + vec2((n % columns) as f32 * size.x, (n / columns) as f32 * size.y);
        let cell = Rect::from_min_size(at, size);
        if n % columns > 0 {
            ui.painter().vline(cell.left(), cell.y_range(), Stroke::new(1.0, look.line_soft));
        }
        if let Some(go) = one(ui, cell, tile, laid, high, n, by) {
            asked = Some(go);
        }
    }
    asked
}

/// The room left of and over a tile's words.
const PAD: Vec2 = vec2(14.0, 8.0);
const TITLE_HIGH: f32 = 20.0;

/// What of a tile is measured before it is drawn.
struct Laid {
    /// How wide its picture is; 0: it has none.
    picture: f32,
    badge: Option<(Arc<Galley>, Color32)>,
    /// Where the status starts, right of the badge.
    beside: f32,
    /// `None` in a very low row, which has room for the title alone.
    status: Option<Arc<Galley>>,
    high: f32,
}

impl Laid {
    fn new(painter: &Painter, tile: &Tile, cell: Vec2, card: bool, by: f32) -> Laid {
        let inside = cell - 2.0 * PAD;
        // A card has its picture to the left of the words.
        let picture = if card && tile.picture.is_some() { (PICTURE * by).min(inside.y).min(inside.x * 0.3) } else { 0.0 };
        let mut laid = Laid { picture, badge: None, beside: 0.0, status: None, high: TITLE_HIGH * by };
        if cell.y < 50.0 {
            return laid;
        }
        laid.badge = tile.badge.as_ref().map(|(words, tone)| (painter.layout_no_wrap(words.to_uppercase(), kit::mono(10.0 * by), tone.color()), tone.color()));
        laid.beside = laid.badge.as_ref().map_or(0.0, |(badge, _)| badge.size().x + 8.0);
        let color = if tile.lit { kit::accent() } else { kit::pal::text_body() };
        let wide = inside.x - laid.beside - if picture > 0.0 { picture + PAD.x } else { 0.0 };
        let status = status(painter, &tile.status, color, wide, by);
        laid.high += status.size().y;
        laid.status = Some(status);
        laid
    }
}

/// One tile, its words `by` times their usual size and `high` in all.
fn one(ui: &mut egui::Ui, cell: Rect, tile: Tile, laid: Laid, high: f32, n: usize, by: f32) -> Option<Do> {
    let id = ui.scope_id().with(("home-tile", n));
    let response = ui.interact(cell, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tile.title));
    if response.hovered() {
        ui.painter().rect_filled(cell, 0, kit::accent().gamma_multiply(0.06));
    }
    let mut inside = cell.shrink2(PAD);
    let painter = ui.painter().with_clip_rect(cell.intersect(ui.clip_rect()));
    if let Some(what) = tile.picture.filter(|_| laid.picture > 0.0) {
        let side = laid.picture;
        let room = Rect::from_min_size(pos2(inside.left(), cell.center().y - side / 2.0), vec2(side, side));
        sticker::paint_in(&painter, sticker::fitted(room, what, 1.0), what, Pose::default());
        inside.min.x = room.right() + PAD.x;
    }
    inside = Rect::from_center_size(pos2(inside.center().x, cell.center().y), vec2(inside.width(), high));
    // The button sits at the right of the title.
    let mut asked = None;
    let mut wide = inside.width();
    if let Some((label, go)) = tile.action {
        let galley = painter.layout_no_wrap(label.clone(), kit::text_strong(12.0 * by), kit::accent());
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
    let title = kit::fit::line(&painter, wide, 12.0 * by, kit::text_strong(15.0 * by), 0.0, kit::pal::text(), &tile.title);
    painter.galley(inside.min + vec2(0.0, (TITLE_HIGH * by * 0.9 - title.size().y) / 2.0), title, kit::pal::text());
    let under = inside.min + vec2(0.0, TITLE_HIGH * by);
    if let Some(status) = laid.status {
        if let Some((badge, color)) = laid.badge {
            let first = status.rows.first().map_or(0.0, |row| row.height());
            painter.galley(under + vec2(0.0, (first - badge.size().y) / 2.0), badge, color);
        }
        painter.galley(under + vec2(laid.beside, 0.0), status, Color32::PLACEHOLDER);
    }
    let clicked = response.on_hover_text(&tile.status).clicked();
    asked.or(clicked.then_some(tile.click))
}

/// A tile's status in `wide`: on one line if it goes, else smaller, else on
/// two.
fn status(painter: &Painter, words: &str, color: Color32, wide: f32, by: f32) -> Arc<Galley> {
    let lay = |size: f32, rows: usize| {
        let mut job = egui::text::LayoutJob::simple(words.to_owned(), kit::text(size), color, wide.max(0.0));
        job.wrap.max_rows = rows;
        painter.layout_job(job)
    };
    let (usual, least) = (STATUS * by, LEAST_STATUS * by);
    [(usual, 1), (usual - 1.0, 1), (usual - 1.0, 2), (least, 2)].into_iter().map(|(size, rows)| lay(size, rows)).find(|g| !g.elided).unwrap_or_else(|| lay(least, 2))
}
