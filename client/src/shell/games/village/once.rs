//! The use-once things on one shelf, each with its button and how many are
//! left today.

use super::*;

const ART: f32 = 170.0;
/// Under the line: the name, the words, the button and two lines.
const BELOW: f32 = 320.0;

pub(super) fn show(ui: &mut egui::Ui, fit: Fit, at: Columns, desk: &mut Desk, y: f32, lowest: f32) -> f32 {
    let painter = ui.painter().clone();
    let columns = if at.small { 2 } else { 4 };
    let offline = desk.settings.get().appear_offline;
    let status = desk.village.status(desk.igloo.get(), offline);
    let art = if at.small { 130.0 } else { ART };
    let row = art + BELOW;
    let rows = Once::ALL.len().div_ceil(columns);
    let tall = rows as f32 * row + if status.is_some() { 50.0 } else { 0.0 };
    let mut y = y + ((lowest - y - tall) / 2.0).max(0.0);
    let width = at.left;
    if let Some(words) = &status {
        let color = if words == Note::Done.words() { kit::pal::mint() } else { kit::pal::muted() };
        said(ui, fit, width / 2.0, y + 18.0, Align::Center, 24.0, color, width, words);
        y += 50.0;
    }
    let each = width / columns as f32;
    for (i, &once) in Once::ALL.iter().enumerate() {
        let x = (i % columns) as f32 * each;
        let top = y + (i / columns) as f32 * row;
        let line = top + art;
        if i % columns == 0 {
            fit.ledge(&painter, 0.0, width, line, kit::accent());
        }
        let middle = x + each / 2.0;
        village_art::paint_fit(&painter, Piece::Once(once), fit.rect(middle - art / 2.0, line - art + 20.0, art, art - 24.0), glow(desk));
        let name = fit.words(&painter, middle, line + 34.0, Align::Center, text_strong, 24.0, 0.0, kit::pal::warm_white(), each - 20.0, once.label());
        named(ui, name, once.word(), once.label());
        said(ui, fit, middle, line + 72.0, Align::Center, 21.0, kit::pal::text_body(), each - 40.0, rules::about_once(once));

        let can = desk.village.can_use(desk.igloo.get(), once, offline);
        let price = Shells::from(once.price());
        let accessible = format!("Use {}, {} shells", once.label(), price.words());
        let amount = price.short();
        let parts = [Part::Words("Use"), Part::Picture(Sticker::Shell, 26.0), Part::Words(&amount)];
        let mut button = Button::outline(&accessible, &parts, kit::accent());
        button.enabled = can;
        let mut mine = own(ui, once.word());
        if fit.button(&mut mine, fit.rect(middle - 100.0, line + 160.0, 200.0, 56.0), &button).clicked() && desk.village.use_it(desk.igloo, once, offline) {
            mine.ctx().request_repaint();
        }
        let left = desk.village.left_today(desk.igloo.get(), once);
        said(ui, fit, middle, line + 244.0, Align::Center, 20.0, kit::pal::muted(), each - 20.0, &format!("{left} left today"));
        let save = desk.igloo.get();
        let short = price.saturating_sub(save.shells);
        if !short.is_zero() && left > 0 && save.village.pending.is_none() {
            said(ui, fit, middle, line + 278.0, Align::Center, 20.0, kit::pal::muted(), each - 20.0, &format!("{} more to go.", short.count()));
        }
    }
    y + rows as f32 * row
}
