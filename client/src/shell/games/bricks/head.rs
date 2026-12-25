//! The head of the page, as at the card tables: "All games", the script title,
//! the room's sound, Records and the purse.

use banada_ui::{
    self as kit,
    fit::{Fit, LEAST_TEXT},
    mono_bold,
    sticker::{self, Sticker},
};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::{
    deals::View,
    layout::{Arr, Layout},
    tips, Press,
};

/// A quiet key of the head: its right or left end at `x`. Returns where it went.
fn out(ui: &mut egui::Ui, fit: Fit, x: f32, align: Align, face: &str, name: &str) -> (Rect, bool) {
    let galley = ui.painter().layout_job(kit::spaced_job(&face.to_uppercase(), fit.font(mono_bold, 13.0), Color32::PLACEHOLDER, 0.08));
    let size = vec2(galley.size().x + fit.len(30.0), fit.len(38.0));
    let left = fit.pos(x, 0.0).x - if align == Align::Max { size.x } else { 0.0 };
    let area = Rect::from_min_size(pos2(left, fit.pos(0.0, 23.0).y), size);
    let response = ui.interact(area, ui.scope_id().with(("brick-head", name)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let hot = response.hovered() || response.has_focus();
    let line = if hot { kit::accent() } else { kit::look().line };
    ui.painter().rect_stroke(area, fit.len(12.0), Stroke::new(1.0, line), StrokeKind::Inside);
    ui.painter().galley_with_override_text_color(area.center() - galley.size() / 2.0, galley, if hot { kit::accent() } else { kit::pal::text() });
    (area, response.on_hover_cursor(CursorIcon::PointingHand).clicked())
}

pub(super) fn show(ui: &mut egui::Ui, lay: &Layout, view: &View, room: &[&str], out_presses: &mut Vec<Press>) {
    let fit = lay.fit;
    let tall = lay.arr == Arr::Tall;
    let gap = if tall { 14.0 } else { 20.0 };
    let (back, leave) = out(ui, fit, 28.0, Align::Min, if tall { "\u{2039}" } else { "\u{2039} All games" }, "All games");
    if leave {
        out_presses.push(Press::Leave);
    }
    let after = (back.right() - fit.origin.x) / fit.k + gap;
    let title = fit.words(ui.painter(), after, 43.0, Align::Min, kit::script, if tall { 30.0 } else { 34.0 }, 0.0, kit::pal::warm_white(), 260.0, "Brick by Brick");

    let right = lay.width - 28.0;
    let from = purse(ui, lay, view, right, title.right() + fit.len(gap + 130.0 + if room.is_empty() { 0.0 } else { gap + if tall { 100.0 } else { 160.0 } }));
    let records = (from - fit.origin.x) / fit.k - gap;
    let (records, pressed) = out(ui, fit, records, Align::Max, "Records", "Records");
    if pressed {
        out_presses.push(Press::Records);
    }
    for name in room {
        let left = (records.left() - fit.origin.x) / fit.k - gap;
        if out(ui, fit, left, Align::Max, if tall { super::super::tabletop::brief_of(name) } else { name }, name).1 {
            out_presses.push(Press::RoomSound);
        }
    }
}

/// The shell and every digit of the shells, its right end at `right` units and
/// no further left than `limit` points. A click writes it in words. Returns
/// its left end, in points.
fn purse(ui: &mut egui::Ui, lay: &Layout, view: &View, right: f32, limit: f32) -> f32 {
    let fit = lay.fit;
    let shown = view.save.shown();
    let rolled = kit::roll::roll(ui.ctx(), egui::Id::unique("purse shells"), shown);
    let font = fit.font(mono_bold, if lay.arr == Arr::Tall { 21.0 } else { 25.0 });
    let end = fit.pos(right, 42.0);
    let shell = fit.vec(36.0, 30.0);
    let room = (end.x - limit - shell.x - fit.len(9.0)).max(fit.len(120.0));
    // Past what the head can carry it is written in words.
    let most = match lay.arr {
        Arr::Wide | Arr::Side => 27,
        Arr::Mid => 19,
        Arr::Tall => 11,
    };
    let long = rolled.text.len() > most;
    // Room for the longest it is written, so that a click moves nothing.
    let keep = ui.painter().layout_no_wrap(kit::roll::widest(shown), font.clone(), Color32::WHITE).size().x.min(room);
    let number = if long {
        let words = if lay.arr == Arr::Tall { shown.words() } else { shown.words_steady() };
        let galley = kit::fit::line(ui.painter(), room, LEAST_TEXT, font, 0.0, kit::pal::warm_white(), &words);
        let rect = Rect::from_min_size(pos2(end.x - galley.size().x, end.y - galley.size().y / 2.0), galley.size());
        ui.painter().galley(rect.min, galley, kit::pal::warm_white());
        rect
    } else {
        let laid = rolled.lay(ui.painter(), room, &font, LEAST_TEXT, 0.0);
        let rect = Rect::from_min_size(pos2(end.x - laid.size.x, end.y - laid.size.y / 2.0), laid.size);
        rolled.paint(ui.painter(), &laid, rect, true, kit::pal::warm_white());
        rect
    };
    let picture = Rect::from_min_size(pos2(number.left() - fit.len(9.0) - shell.x, end.y - shell.y / 2.0), shell);
    sticker::paint(ui.painter(), picture, Sticker::Shell);
    let all = picture.union(number);
    let words = format!("Your shells: {}", rolled.text);
    let response = ui.interact(all, ui.scope_id().with("purse-shells"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
    if response.clicked() {
        kit::roll::switch(ui.ctx());
    }
    let title = rolled.name.clone().unwrap_or_else(|| rolled.text.clone());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hint = kit::roll::hint(ui.ctx());
    tips::show(response, title, format!("{} shells\n{hint}", rolled.text), Vec::new());
    all.left().min(end.x - keep - fit.len(9.0) - shell.x)
}

