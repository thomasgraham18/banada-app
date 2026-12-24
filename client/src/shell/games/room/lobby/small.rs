//! The small arrangement: one column that scrolls, over a dock with the
//! picked game and what opens a table of it.

use banada_core::buddy::Friend;
use banada_ui::{
    self as kit,
    fit::{soft, Button, Fit, Part, Sheet},
    text, text_strong,
};
use eframe::egui::{self, vec2, Align, Rect, Sense, Stroke, StrokeKind, UiBuilder};

use super::super::{kind_of, GameRoom};
use super::{
    bar, bet, card_row, cards,
    games::{self, Choice, Shelf},
    night_part, options, picker, scene, tickets, waiting, Did, Picker, Seen, CLICK, GLOW,
};
use crate::shell::{games::Desk, Nav};

/// The small page: everything in one column that scrolls, over the dock.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    room: &mut GameRoom,
    ui: &mut egui::Ui,
    sheet: Sheet,
    desk: &mut Desk,
    friends: &[Friend],
    seen: &Seen,
    did: &mut Did,
) {
    let fit = sheet.fit;
    let (width, height) = (sheet.size.x, sheet.size.y);
    let dock = room.lobby.dock.max(HEAD).min(height * 0.7);
    let mut hovered = None;
    let above = Rect::from_min_size(
        fit.pos(-GLOW, -10.0),
        fit.vec(width + 2.0 * GLOW, height - dock + 10.0),
    );
    let mut content = ui.new_child(UiBuilder::new().max_rect(above));
    content.set_clip_rect(above.expand2(vec2(0.0, 0.0)));
    egui::ScrollArea::vertical()
        .id_salt("room-small")
        .auto_shrink([false, false])
        .show(&mut content, |ui| {
            let at = Fit::new(ui.cursor().min + fit.vec(GLOW, 10.0), fit.k);
            did.nav = bar(ui, at, width, desk);
            let mut y = kit::fit::Fit::len(
                Fit::new(at.origin, 1.0),
                crate::shell::games::bar_height(width),
            ) + 18.0;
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
                how: Shelf {
                    cols: ((width / 200.0) as usize).clamp(2, 6),
                    row: 196.0,
                    picture: 128.0,
                    font: 18.0,
                    told: false,
                },
                width,
            };
            hovered = picker(room, ui, at, &shelf, desk, seen, did);
            let mut y =
                shelf.top + seen.tiles.len().div_ceil(shelf.how.cols) as f32 * shelf.how.row + 16.0;
            if seen.tickets.len() > 1 {
                y += waiting::heading(ui, at, y, width, friends);
                y = tickets(ui, at, y, width, true, &seen.tickets, 1, did) + 16.0;
            }
            y = night_part(room, ui, at, y, width, desk, friends, seen, did);
            let tall = 2.0 * cards::LEAST_ROW + 20.0;
            card_row(
                room,
                ui,
                at,
                cards::Place {
                    y,
                    width,
                    height: tall,
                },
                seen,
            );
            y += tall;
            ui.allocate_rect(at.rect(0.0, -10.0, width, y + 36.0), Sense::hover());
        });
    // Too low to say the pot's words without covering the shelf.
    let low = height < 1100.0;
    docked(
        room,
        ui,
        fit,
        width,
        height - dock,
        height,
        low,
        desk,
        hovered,
        did,
    );
}

/// The dock with only a game's name and what it is.
const HEAD: f32 = 116.0;

/// The dock at the foot of the small page: the game picked or pointed at, and
/// opening the picked one.
#[allow(clippy::too_many_arguments)]
fn docked(
    room: &mut GameRoom,
    ui: &mut egui::Ui,
    fit: Fit,
    width: f32,
    top: f32,
    bottom: f32,
    low: bool,
    desk: &Desk,
    hovered: Option<Choice>,
    did: &mut Did,
) {
    let shown = hovered
        .or(room.lobby.chosen)
        .and_then(|c| games::shelf().into_iter().find(|t| t.choice == c));
    let color = shown.map_or(kit::pal::cards(), |s| s.color);
    let ui_ctx = ui.ctx().clone();
    let plate = fit.rect(-14.0, top, width + 28.0, bottom - top + 20.0);
    let painter = ui.painter().clone();
    let radius = fit.len(26.0);
    soft(
        &painter,
        plate,
        radius,
        color.gamma_multiply(0.4 * kit::look().glow),
        fit.len(24.0),
        false,
    );
    painter.rect_filled(plate, radius, kit::look().ground);
    painter.rect_stroke(
        plate,
        radius,
        Stroke::new(fit.len(2.5).max(1.0), color),
        StrokeKind::Inside,
    );
    // Nothing under it takes its clicks.
    ui.interact(
        plate.with_max_y(fit.pos(0.0, bottom).y),
        ui.scope_id().with("room-dock"),
        Sense::click(),
    );
    let fits = |room: &mut GameRoom, needs: f32| {
        if (needs - room.lobby.dock).abs() > 1.0 {
            room.lobby.dock = needs;
            ui_ctx.request_repaint();
        }
    };
    let Some(shown) = shown else {
        fit.words(
            &painter,
            width / 2.0,
            top + 38.0,
            Align::Center,
            text_strong,
            26.0,
            0.0,
            color,
            width,
            "Mr. Walrus\u{2019}s game room",
        );
        fit.words(
            &painter,
            width / 2.0,
            top + 74.0,
            Align::Center,
            text,
            18.0,
            0.0,
            kit::pal::text(),
            width,
            "Pick a game and he puts it on the table.",
        );
        return fits(room, HEAD);
    };
    (shown.picture)(
        &painter,
        fit.rect(6.0, top + 18.0, 106.0, 70.0),
        shown.color,
    );
    let name = fit.words(
        &painter,
        124.0,
        top + 34.0,
        Align::Min,
        text_strong,
        26.0,
        0.0,
        shown.color,
        width - 350.0,
        shown.name,
    );
    let mut about = shown.choice.about().to_owned();
    if let Some(kind) = shown.choice.table().and_then(kind_of) {
        about += &format!(
            " {}.",
            upper_first(&scene::players_words((kind.min, kind.max)))
        );
    }
    let mut job = kit::spaced_job(&about, fit.font(text, 18.0), kit::pal::text(), 0.0);
    job.wrap.max_width = fit.len(width - 124.0);
    job.wrap.max_rows = 2;
    let galley = painter.layout_job(job);
    let mut y = (top + 52.0 + galley.size().y / fit.k).max(top + 94.0) + 6.0;
    painter.galley(fit.pos(124.0, top + 52.0), galley, kit::pal::text());
    if hovered.is_some() {
        fit.words(
            &painter,
            width - 10.0,
            top + 34.0,
            Align::Max,
            text,
            17.0,
            0.0,
            kit::pal::muted(),
            216.0,
            CLICK,
        );
        return;
    }
    let game = match shown.choice {
        Choice::Table(game) => game,
        Choice::Page(page) => {
            let wide = width.min(560.0);
            if bet::play(
                ui,
                fit,
                fit.rect((width - wide) / 2.0, y + 2.0, wide, 66.0),
                18.0,
                shown.choice,
            ) {
                did.nav = Some(Nav::Go(page));
            }
            return fits(room, y + 2.0 + 66.0 + 18.0 - top);
        }
    };
    let Some(kind) = kind_of(game) else { return };

    // One small choice goes beside the name; more take rows of their own.
    let size = room.lobby.options_size / fit.k;
    let beside =
        size.x > 0.0 && size.y <= 44.0 && 124.0 + name.width() / fit.k + 30.0 + size.x <= width;
    // Tall choices on a low window would cover the shelf: they wait for a press.
    let folds = !beside && fit.len(size.y) > 0.25 * ui.ctx().content_rect().height();
    let hidden = folds && !room.lobby.unfolded;
    if folds {
        let parts = [Part::Words(if hidden { "Options" } else { "Hide options" })];
        let button = Button {
            size: 16.0,
            ..Button::outline(
                if hidden { "Options" } else { "Hide options" },
                &parts,
                kit::accent(),
            )
        };
        if fit
            .button(
                ui,
                fit.rect(width - 214.0, top + 18.0, 204.0, 44.0),
                &button,
            )
            .clicked()
        {
            room.lobby.unfolded = hidden;
            ui.ctx().request_repaint();
        }
    }
    let (x, at) = if beside {
        (width - 10.0 - size.x / 2.0, top + 22.0)
    } else {
        (6.0 + size.x / 2.0, y)
    };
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
    did.bet = bet::buttons(
        ui,
        fit,
        open,
        buddies,
        &bet::Look {
            open: 18.0,
            buddies: 16.0,
            tip,
        },
        &offer,
    )
    .or(pressed);
    fits(room, y + 6.0 + 66.0 + 18.0 - top);
}

fn upper_first(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}
