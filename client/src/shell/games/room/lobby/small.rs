//! The small arrangement: one column that scrolls, over a dock with the
//! picked game and what opens a table of it.

use banada_core::buddy::Friend;
use banada_ui::{
    self as kit,
    fit::{soft, Button, Fit, Part, Sheet},
    text, text_strong,
};
use eframe::egui::{self, vec2, Align, Rect, Sense, Stroke, StrokeKind, UiBuilder};

use super::{
    bar, bet, card_row, cards, fair_link,
    games::{self, Choice, Shelf},
    night_part, options, picker, scene, tickets, waiting, Did, Picker, Seen, GLOW,
};
use crate::shell::games::{Desk, Page};
use super::super::{kind_of, look_of, GameRoom};

/// The small page: everything in one column that scrolls, over the dock.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(room: &mut GameRoom, ui: &mut egui::Ui, sheet: Sheet, desk: &mut Desk, friends: &[Friend], seen: &Seen, did: &mut Did) {
    let fit = sheet.fit;
    let (width, height) = (sheet.size.x, sheet.size.y);
    let dock = if seen.table.is_some() { room.lobby.dock.max(198.0).min(height * 0.7) } else { 0.0 };
    let mut hovered = None;
    let above = Rect::from_min_size(fit.pos(-GLOW, -10.0), fit.vec(width + 2.0 * GLOW, height - dock + 10.0));
    let mut content = ui.new_child(UiBuilder::new().max_rect(above));
    content.set_clip_rect(above.expand2(vec2(0.0, 0.0)));
    egui::ScrollArea::vertical().id_salt("room-small").auto_shrink([false, false]).show(&mut content, |ui| {
        let at = Fit::new(ui.cursor().min + fit.vec(GLOW, 10.0), fit.k);
        did.nav = bar(ui, at, width, desk);
        let mut y = kit::fit::Fit::len(Fit::new(at.origin, 1.0), crate::shell::games::bar_height(width)) + 18.0;
        // The first table is in sight at once; the others follow the shelf.
        y = match seen.tickets.first() {
            Some(first) => {
                let (tall, pressed) = waiting::draw(ui, at, y, width, true, true, first);
                if pressed {
                    did.ticket = Some(first.room.id);
                }
                y + tall + 16.0
            }
            None => y + waiting::nobody(ui, at, y, width) + 16.0,
        };
        let shelf = Picker {
            title: (y + 26.0, 52.0),
            tabs: [width - 300.0, y + 4.0, 300.0, 44.0],
            top: y + 66.0,
            how: Shelf { cols: ((width / 200.0) as usize).clamp(2, 6), row: 196.0, picture: 128.0, font: 18.0, told: false },
            width,
        };
        hovered = picker(room, ui, at, &shelf, desk, seen, did);
        let mut y = shelf.top + seen.tiles.len().div_ceil(shelf.how.cols) as f32 * shelf.how.row + 16.0;
        if seen.tickets.len() > 1 {
            y += waiting::heading(ui, at, y, width, friends);
            y = tickets(ui, at, y, width, true, &seen.tickets, 1, did) + 16.0;
        }
        y = night_part(room, ui, at, y, width, false, desk, friends, seen, did);
        let tall = 2.0 * cards::LEAST_ROW + 20.0;
        card_row(room, ui, at, cards::Place { y, width, height: tall, columns: false }, seen);
        y += tall + 36.0;
        fair_link(ui, at, width / 2.0, y, true, desk, did);
        ui.allocate_rect(at.rect(0.0, -10.0, width, y + 36.0), Sense::hover());
    });
    // Too low to say the pot's words without covering the shelf.
    let low = height < 900.0;
    docked(room, ui, fit, width, height - dock, height, low, desk, seen, hovered, did);
}

/// The dock at the foot of the small page: the picked game, and opening it.
#[allow(clippy::too_many_arguments)]
fn docked(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, width: f32, top: f32, bottom: f32, low: bool, desk: &Desk, seen: &Seen, hovered: Option<Page>, did: &mut Did) {
    let shown = hovered.map(Choice::Page).or_else(|| seen.table.map(Choice::Table));
    let Some(shown) = shown.and_then(|c| games::shelf().into_iter().find(|t| t.choice == c)) else { return };
    let plate = fit.rect(-14.0, top, width + 28.0, bottom - top + 20.0);
    let painter = ui.painter().clone();
    let radius = fit.len(26.0);
    soft(&painter, plate, radius, shown.color.gamma_multiply(0.4 * kit::look().glow), fit.len(24.0), false);
    painter.rect_filled(plate, radius, kit::look().ground);
    painter.rect_stroke(plate, radius, Stroke::new(fit.len(2.5).max(1.0), shown.color), StrokeKind::Inside);
    // Nothing under it takes its clicks.
    ui.interact(plate.with_max_y(fit.pos(0.0, bottom).y), ui.scope_id().with("room-dock"), Sense::click());
    (shown.picture)(&painter, fit.rect(6.0, top + 18.0, 106.0, 70.0), shown.color);
    let name = fit.words(&painter, 124.0, top + 34.0, Align::Min, text_strong, 26.0, 0.0, shown.color, width - 350.0, shown.name);
    let about = match shown.choice {
        Choice::Table(game) => {
            let players = kind_of(game).map_or_else(String::new, |k| format!(" {}.", upper_first(&scene::players_words((k.min, k.max)))));
            format!("{}{players}", look_of(game).map_or("", |l| l.about))
        }
        Choice::Page(_) => format!("{}. Click it to play.", shown.short),
    };
    let mut job = kit::spaced_job(&about, fit.font(text, 18.0), kit::pal::text(), 0.0);
    job.wrap.max_width = fit.len(width - 124.0);
    job.wrap.max_rows = 2;
    let galley = painter.layout_job(job);
    let mut y = (top + 52.0 + galley.size().y / fit.k).max(top + 94.0) + 6.0;
    painter.galley(fit.pos(124.0, top + 52.0), galley, kit::pal::text());
    let Choice::Table(game) = shown.choice else { return };
    if hovered.is_some() {
        return;
    }
    let Some(kind) = kind_of(game) else { return };

    // One small choice goes beside the name; more take rows of their own.
    let size = room.lobby.options_size / fit.k;
    let beside = size.x > 0.0 && size.y <= 44.0 && 124.0 + name.width() / fit.k + 30.0 + size.x <= width;
    // Tall choices on a low window would cover the shelf: they wait for a press.
    let folds = !beside && fit.len(size.y) > 0.25 * ui.ctx().content_rect().height();
    let hidden = folds && !room.lobby.unfolded;
    if folds {
        let parts = [Part::Words(if hidden { "Options" } else { "Hide options" })];
        let button = Button { size: 16.0, ..Button::outline(if hidden { "Options" } else { "Hide options" }, &parts, kit::accent()) };
        if fit.button(ui, fit.rect(width - 214.0, top + 18.0, 204.0, 44.0), &button).clicked() {
            room.lobby.unfolded = hidden;
            ui.ctx().request_repaint();
        }
    }
    let (x, at) = if beside { (width - 10.0 - size.x / 2.0, top + 22.0) } else { (6.0 + size.x / 2.0, y) };
    // Folded away, what was last chosen stands.
    if !hidden {
        options(room, ui, fit, x, at, width - 12.0, game);
    }
    if !beside && !hidden && size.y > 0.0 {
        y += size.y + 10.0;
    }
    let offer = bet::offer(room, desk.igloo.get(), kind, &room.lobby.options);
    // On a low window the words wait under the pointer, unless they say why
    // no table can be opened.
    let tip = (low && offer.can_open && !offer.notes.is_empty()).then(|| offer.notes.join(" "));
    if tip.is_none() {
        let (notes, tall) = bet::notes(ui, fit, width - 12.0, &offer, false);
        bet::paint_notes(ui, fit, 6.0, y, notes);
        y += tall;
    }
    let chips = !offer.chips.is_empty();
    let mut pressed = None;
    let zoom = 0.7;
    let chips_wide = bet::chips_width(&offer, zoom);
    let mut x = 6.0;
    if chips {
        pressed = bet::chips(ui, fit, 6.0, y, zoom, &offer);
        x = chips_wide + 25.0;
        // No room beside the chips: the buttons go under them.
        if width - x < 420.0 {
            (x, y) = (6.0, y + 104.0 * zoom + 8.0);
        }
    }
    let span = width - x - 14.0;
    let open = fit.rect(x, y + 6.0, span * 0.56, 66.0);
    let buddies = fit.rect(x + 14.0 + span * 0.56, y + 6.0, span * 0.44, 66.0);
    did.bet = bet::buttons(ui, fit, open, buddies, &bet::Look { open: 18.0, buddies: 16.0, tip }, &offer).or(pressed);
    let needs = y + 6.0 + 66.0 + 18.0 - top;
    if (needs - room.lobby.dock).abs() > 1.0 {
        room.lobby.dock = needs;
        ui.ctx().request_repaint();
    }
}

fn upper_first(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}
