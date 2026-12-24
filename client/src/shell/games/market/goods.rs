//! Goods standing on lit shelves: the picture on the line, the name under it,
//! its price or state under that.

use super::*;

pub(crate) enum State {
    Wearing,
    InUse,
    Yours,
    Resting,
    Price { words: String, can: bool, back: bool },
}

pub(crate) struct Good<'a> {
    pub name: &'a str,
    pub state: State,
    /// Draws it in the place given, standing on its bottom edge.
    pub art: Art<'a>,
}

pub(crate) type Art<'a> = Box<dyn Fn(&Painter, Rect) + 'a>;

/// Over a shelf's picture, under its line, and between two shelves.
const OVER: f32 = 56.0;
const UNDER: f32 = 92.0;
const BETWEEN: f32 = 6.0;

/// How many abreast, and how tall a picture is.
pub(crate) fn shape(sheet: &Sheet, at: Columns, count: usize, one_row: bool) -> (usize, f32) {
    let big = sheet.size.x > 2600.0;
    // Narrow: three to a shelf, or four where three would leave one by itself.
    let columns = if at.small { if count % 3 == 1 && at.left >= 900.0 { 4 } else { 3 } } else if count > 8 { 5 } else { 4 };
    let height = if at.small { 104.0 } else if one_row && count <= columns { if big { 250.0 } else { 230.0 } } else if big { 170.0 } else { 128.0 };
    (columns, height)
}

pub(crate) fn tall(count: usize, columns: usize, height: f32) -> f32 {
    let rows = count.div_ceil(columns);
    rows as f32 * (OVER + height + UNDER) + rows.saturating_sub(1) as f32 * BETWEEN
}

/// The shelves at `x`, `y`, `width` wide. Returns the one clicked.
#[allow(clippy::too_many_arguments)]
pub(crate) fn shelves(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, columns: usize, height: f32, goods: &[Good], chosen: Option<usize>) -> Option<usize> {
    let painter = ui.painter().clone();
    let each = width / columns as f32;
    let mut clicked = None;
    for (row, things) in goods.chunks(columns).enumerate() {
        let top = y + row as f32 * (OVER + height + UNDER + BETWEEN);
        let line = top + OVER + height;
        fit.ledge(&painter, x, x + width, line, kit::accent());
        for (i, good) in things.iter().enumerate() {
            let index = row * columns + i;
            let on = chosen == Some(index);
            let left = x + i as f32 * each;
            let middle = left + each / 2.0;
            let place = fit.rect(left + 4.0, top + 24.0, each - 8.0, OVER - 24.0 + height + UNDER);
            let response = ui.interact(place, ui.scope_id().with(("good", good.name)), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, good.name));
            let hot = response.on_hover_cursor(CursorIcon::PointingHand);
            let wide = (each * 0.82).min(height * 1.7);
            let mut art = fit.rect(middle - wide / 2.0, line - height - 1.0, wide, height);
            if hot.hovered() {
                art = Rect::from_min_max(art.min - vec2(art.width() * 0.04, art.height() * 0.08), pos2(art.right() + art.width() * 0.04, art.bottom()));
            }
            if on {
                fit::pool(&painter, art.center(), art.size() * 0.62, kit::accent().gamma_multiply(0.28 * kit::look().glow));
            }
            if matches!(good.state, State::Resting) {
                let mut faint = painter.clone();
                faint.multiply_opacity(0.35);
                (good.art)(&faint, art);
            } else {
                (good.art)(&painter, art);
            }
            let ink = if on { kit::accent() } else { kit::pal::warm_white() };
            fit.words(&painter, middle, line + 32.0, Align::Center, text_strong, 24.0, 0.0, ink, each - 10.0, good.name);
            let under = line + 66.0;
            let label = |words: &str, color: Color32| {
                fit.words(&painter, middle, under, Align::Center, mono_bold, 17.0, 0.14, color, each - 10.0, &words.to_uppercase());
            };
            match &good.state {
                State::Wearing => label("Wearing it", kit::pal::mint()),
                State::InUse => label("In use", kit::pal::mint()),
                State::Yours => label("Yours", kit::pal::muted()),
                State::Resting => {
                    fit.words(&painter, middle, under, Align::Center, text, 20.0, 0.0, kit::pal::muted(), each - 10.0, "Back on Monday");
                }
                State::Price { words, can, back } => {
                    let color = if *can { kit::pal::warm_white() } else { kit::pal::muted() };
                    let number = painter.layout_no_wrap(words.clone(), fit.font(mono_bold, 24.0), color);
                    let icon = vec2(Sticker::Shell.size().x / Sticker::Shell.size().y, 1.0) * fit.len(24.0);
                    let gap = fit.len(9.0);
                    let at = fit.pos(middle, under) - vec2((icon.x + gap + number.size().x) / 2.0, 0.0);
                    kit::sticker::paint_in(&painter, Rect::from_min_size(at - vec2(0.0, icon.y / 2.0), icon), Sticker::Shell, Pose::default());
                    painter.galley(at + vec2(icon.x + gap, -number.size().y / 2.0), number, color);
                    if *back {
                        fit.words(&painter, middle, top + OVER - 34.0, Align::Center, mono_bold, 17.0, 0.14, kit::pal::amber(), each - 10.0, "BACK AGAIN");
                    }
                }
            }
            if hot.clicked() {
                clicked = Some(index);
            }
        }
    }
    clicked
}
