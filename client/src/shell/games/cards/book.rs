//! The little book of rare hands, over Igloo 21's table: two pages of six, as
//! on the approved page. A hand not found yet shows its rule and dashed cards.

use std::sync::Arc;

use banada_core::{blackjack::Card, rare::Rare};
use banada_ui::{self as kit, mono, script, text, text_strong};
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, FontId, Galley, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

use super::rare;
use crate::games::save::IglooSave;

/// The book's sizes in points: `k` a unit of the page.
#[derive(Clone, Copy)]
struct Sizes {
    k: f32,
    /// The whole leaf, and the room between its edge and what is written.
    wide: f32,
    pad: Vec2,
    /// Between the two pages, the fan of cards' column, and between columns.
    between: f32,
    fan: f32,
    gap: f32,
    /// The least a line of the book is high, and the count's column.
    row: f32,
    count: f32,
}

impl Sizes {
    fn new(room: Vec2, comfort: f32) -> Sizes {
        // Larger in a large window, never larger than the window.
        let k = comfort.clamp(1.0, 1.5).min((room.x / 900.0).max(1.0)).min((room.y / 560.0).max(1.0));
        let wide = (900.0 * k).min(room.x);
        // The page's own break, at a window of 1000.
        let narrow = room.x < 972.0;
        let pick = |big: f32, little: f32| k * if narrow { little } else { big };
        Sizes { k, wide, pad: vec2(pick(26.0, 18.0), pick(20.0, 14.0)), between: pick(44.0, 28.0), fan: pick(112.0, 92.0), gap: pick(14.0, 10.0), row: pick(66.0, 60.0), count: 34.0 * k }
    }

    fn page(&self) -> f32 {
        (self.wide - 2.0 * self.pad.x - self.between) / 2.0
    }
}

/// One hand's words, laid out, and how often it was found.
struct Line {
    rare: Rare,
    times: u32,
    name: Arc<Galley>,
    how: Arc<Galley>,
    tall: f32,
}

fn lay(painter: &Painter, sizes: &Sizes, rare: Rare, times: u32) -> Line {
    let k = sizes.k;
    let room = sizes.page() - sizes.fan - 2.0 * sizes.gap - sizes.count;
    let (name, font, color) = if times > 0 {
        (rare.name(), script(25.0 * k), kit::pal::warm_white())
    } else {
        ("Not yet", text_strong(16.0 * k), kit::pal::muted())
    };
    let name = painter.layout(name.to_owned(), font, color, room);
    let how = painter.layout(rare.how().to_owned(), text(14.0 * k), kit::pal::text_body(), room);
    let tall = (name.size().y + 2.0 * k + how.size().y + 6.0 * k).max(sizes.row);
    Line { rare, times, name, how, tall }
}

/// The outline of a card of `size` around `middle`, turned by `angle`.
fn outline(middle: Pos2, size: Vec2, round: f32, angle: f32) -> Vec<Pos2> {
    let turn = egui::emath::Rot2::from_angle(angle);
    let (x, y) = (size.x / 2.0 - round, size.y / 2.0 - round);
    // The four corners, clockwise from the top left one.
    let corners = [vec2(-x, -y), vec2(x, -y), vec2(x, y), vec2(-x, y)];
    let quarter = std::f32::consts::FRAC_PI_2;
    corners
        .into_iter()
        .enumerate()
        .flat_map(|(i, c)| (0..=4).map(move |step| c + egui::Vec2::angled(quarter * (i as f32 - 2.0 + step as f32 / 4.0)) * round))
        .map(|p| middle + turn * p)
        .collect()
}

/// One small card of a fan; `face` none: the dashed place of a hand not found.
fn small_card(painter: &Painter, middle: Pos2, angle: f32, k: f32, face: Option<Card>) {
    let size = vec2(32.0, 45.0) * k;
    let Some(card) = face else {
        // The empty places stand straight.
        let mut edge = outline(middle, size, 5.0 * k, 0.0);
        edge.extend(edge.first().copied());
        painter.extend(Shape::dashed_line(&edge, Stroke::new(1.5 * k, kit::look().line), 4.0 * k, 3.0 * k));
        return;
    };
    let edge = outline(middle, size, 5.0 * k, angle);
    painter.add(Shape::convex_polygon(edge, kit::look().surface, Stroke::new(1.5 * k, kit::pal::muted())));
    let turn = egui::emath::Rot2::from_angle(angle);
    let at = |x: f32, y: f32| middle + turn * (vec2(x, y) * k - size / 2.0);
    let rank = painter.layout_no_wrap(card.face().to_owned(), text_strong(14.0 * k), kit::pal::warm_white());
    painter.add(egui::epaint::TextShape::new(at(4.0, 3.0), rank, kit::pal::warm_white()).with_angle(angle));
    let suit = Rect::from_center_size(at(22.5, 34.5), Vec2::splat(13.0 * k));
    kit::igloo_art::paint_suit(painter, suit, card.suit());
}

/// One line of a page, from `at`.
fn line(ui: &mut egui::Ui, sizes: &Sizes, at: Pos2, line: &Line) {
    let k = sizes.k;
    let rect = Rect::from_min_size(at, vec2(sizes.page(), line.tall));
    let painter = ui.painter();
    let cards = line.rare.example();
    let step = if cards.len() >= 5 { 12.0 } else { 18.0 } * k;
    let first = at.x + sizes.fan / 2.0 - step * (cards.len() - 1) as f32 / 2.0;
    for (i, card) in cards.iter().enumerate() {
        let angle = ((i as f32 - (cards.len() - 1) as f32 / 2.0) * 4.0).to_radians();
        small_card(painter, pos2(first + step * i as f32, rect.center().y), angle, k, (line.times > 0).then_some(*card));
    }
    let x = at.x + sizes.fan + sizes.gap;
    let top = rect.center().y - (line.name.size().y + 2.0 * k + line.how.size().y) / 2.0;
    painter.galley(pos2(x, top), line.name.clone(), Color32::WHITE);
    painter.galley(pos2(x, top + line.name.size().y + 2.0 * k), line.how.clone(), Color32::WHITE);
    let said = if line.times > 0 {
        painter.text(pos2(rect.right(), rect.center().y), egui::Align2::RIGHT_CENTER, format!("×{}", line.times), mono(17.0 * k), kit::pal::mint());
        format!("{}: {} Found {}.", line.rare.name(), line.rare.how(), kit::plural(line.times as usize, "time"))
    } else {
        format!("Not yet: {}", line.rare.how())
    };
    ui.interact(rect, ui.scope_id().with(("rare", line.rare.word())), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
}

/// The × in the leaf's corner. True: pressed.
fn close_button(ui: &mut egui::Ui, leaf: Rect, k: f32) -> bool {
    let rect = Rect::from_min_size(pos2(leaf.right() - 58.0 * k, leaf.top() + 10.0 * k), Vec2::splat(44.0 * k));
    let response = ui.interact(rect, ui.scope_id().with("rare-close"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
    // The keyboard starts here.
    if ui.memory(|m| m.focused().is_none()) {
        response.request_focus();
    }
    if response.has_focus() {
        ui.painter().rect_stroke(rect, 10.0 * k, Stroke::new(2.0, kit::pal::cyan()), StrokeKind::Inside);
    }
    let ink = if response.hovered() { kit::pal::warm_white() } else { kit::pal::text_body() };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "×", text(26.0 * k), ink);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The book over the page. True when it is to be closed: its ×, or a press
/// beside it. (The keys that close it are taken by the page, before the table
/// can hear them.)
pub(super) fn show(ctx: &egui::Context, save: &IglooSave) -> bool {
    let room = ctx.content_rect().size() - Vec2::splat(28.0);
    let shade = kit::look().ground.gamma_multiply(0.8);
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("rare-book")).frame(egui::Frame::NONE).backdrop_color(shade).show(ctx, |ui| {
        let sizes = Sizes::new(room, kit::fit::comfort(ctx));
        let k = sizes.k;
        let painter = ui.painter().clone();
        let lines: Vec<Line> = Rare::ALL.iter().map(|&r| lay(&painter, &sizes, r, save.found(r))).collect();
        let title = painter.layout_no_wrap("Rare hands".to_owned(), script(36.0 * k), kit::pal::warm_white());
        let count: FontId = mono(15.0 * k);
        let have = painter.layout_no_wrap(format!("{} of {} found", rare::have(save), Rare::ALL.len()), count, kit::pal::mint());
        let head = title.size().y + 2.0 * k + have.size().y + 12.0 * k;
        let pages: Vec<&[Line]> = lines.chunks(6).collect();
        let tall = pages.iter().map(|p| p.iter().map(|l| l.tall).sum::<f32>()).fold(0.0, f32::max);
        // (The 8 are the edge and the lip.)
        let whole = head + tall + 2.0 * sizes.pad.y + 8.0;
        let (leaf, _) = ui.allocate_exact_size(vec2(sizes.wide, whole.min(room.y)), Sense::hover());
        let round = CornerRadius::same((18.0 * k) as u8);
        let cyan = kit::pal::cyan();
        let glow = egui::epaint::Shadow { offset: [0, 0], blur: 18, spread: 1, color: cyan.gamma_multiply(0.3 * kit::look().glow) };
        painter.add(glow.as_shape(leaf, round));
        // The cyan shows under the leaf as its thicker lip.
        painter.rect_filled(leaf, round, cyan);
        let inside = Rect::from_min_max(leaf.min + Vec2::splat(2.0), leaf.max - vec2(2.0, 6.0));
        painter.rect_filled(inside, round, kit::look().ground);
        // A scroll bar, in a low window, goes by the leaf's edge.
        let written = Rect::from_min_max(inside.min + sizes.pad - vec2(2.0, 0.0), inside.max - vec2(4.0, sizes.pad.y));
        let mut page = ui.new_child(egui::UiBuilder::new().id_salt("rare-leaf").max_rect(written));
        egui::ScrollArea::vertical().max_height(written.height()).auto_shrink(false).show(&mut page, |ui| {
            let (all, _) = ui.allocate_exact_size(vec2(sizes.wide - 2.0 * sizes.pad.x, head + tall), Sense::hover());
            let painter = ui.painter().clone();
            let under = all.top() + title.size().y + 2.0 * k;
            painter.galley(all.min, title.clone(), Color32::WHITE);
            ui.interact(Rect::from_min_size(all.min, title.size()), ui.scope_id().with("rare-title"), Sense::hover())
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Rare hands"));
            painter.galley(pos2(all.left(), under), have.clone(), Color32::WHITE);
            ui.interact(Rect::from_min_size(pos2(all.left(), under), have.size()), ui.scope_id().with("rare-have"), Sense::hover())
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, have.text()));
            let top = all.top() + head;
            let fold = [pos2(all.center().x, top), pos2(all.center().x, top + tall)];
            painter.extend(Shape::dashed_line(&fold, Stroke::new(1.0, kit::look().line), 4.0, 4.0));
            for (i, page) in pages.iter().enumerate() {
                let x = all.left() + i as f32 * (sizes.page() + sizes.between);
                let mut y = top;
                for (n, hand) in page.iter().enumerate() {
                    if n > 0 {
                        painter.hline(x..=x + sizes.page(), y, Stroke::new(1.0, kit::look().line_soft));
                    }
                    line(ui, &sizes, pos2(x, y), hand);
                    y += hand.tall;
                }
            }
        });
        close = close_button(ui, leaf, k);
    });
    close || modal.should_close()
}
