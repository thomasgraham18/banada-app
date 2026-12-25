//! Records: a snow globe for every Winter, and the numbers reached.

use banada_core::shells::Shells;
use banada_ui::{self as kit, mono_bold, sprite::Pose, sticker::Sticker, text_medium, text_strong, tip::Tip as _};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind};

use super::{art::Art, cards::Units, parts};
use crate::games::bricks as rules;

/// A snow globe for every Winter that melted.
pub(super) fn shelf(ui: &mut egui::Ui, u: Units, globes: &[rules::Globe]) {
    let each = vec2(u.len(130.0), u.len(150.0));
    let fit = ((ui.available_width() + u.len(20.0)) / (each.x + u.len(20.0))).floor().max(1.0) as usize;
    let newest: Vec<&rules::Globe> = globes.iter().rev().collect();
    for row in newest.chunks(fit) {
        let wide = row.len() as f32 * each.x + (row.len() - 1) as f32 * u.len(20.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = u.len(20.0);
            ui.add_space(((ui.available_width() - wide) / 2.0).max(0.0));
            for globe in row {
                let (rect, response) = ui.allocate_exact_size(each, Sense::hover());
                let painter = ui.painter();
                Art::Sticker(Sticker::SnowGlobe).paint(painter, Rect::from_min_size(rect.min, vec2(each.x, u.len(88.0))), Pose::default());
                let said = format!("Winter {}", globe.night);
                painter.text(pos2(rect.center().x, rect.top() + u.len(108.0)), Align2::CENTER_CENTER, &said, text_strong(u.size(16.0)), kit::pal::warm_white());
                let under = format!("Day {}, {} built", globe.day, globe.landmarks);
                painter.text(pos2(rect.center().x, rect.top() + u.len(132.0)), Align2::CENTER_CENTER, under, text_medium(u.size(14.0)), kit::pal::muted());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
                if !globe.friends.is_empty() {
                    response.tip(format!("With {}", globe.friends.join(", ")));
                }
            }
        });
    }
}

/// The names of numbers: those the purse has reached are lit.
pub(super) fn numbers(ui: &mut egui::Ui, u: Units, save: &rules::BrickSave) {
    let shown = (save.named + 2).max(6);
    let names: Vec<(u32, &str)> = (1..shown).filter_map(|step| Shells::pow10(3 * (step + 1)).name()).collect();
    let font = mono_bold(u.size(14.0));
    let wide = |word: &str, ui: &egui::Ui| ui.painter().layout_no_wrap(word.to_owned(), font.clone(), Color32::WHITE).size().x + u.len(22.0);
    let gap = u.len(10.0);
    let room = ui.available_width();
    let mut rows: Vec<(Vec<(u32, &str)>, f32)> = vec![(Vec::new(), 0.0)];
    for (step, word) in names {
        let w = wide(word, ui);
        match rows.last_mut() {
            Some((row, used)) if row.is_empty() || *used + gap + w <= room => {
                *used += if row.is_empty() { w } else { gap + w };
                row.push((step, word));
            }
            _ => rows.push((vec![(step, word)], w)),
        }
    }
    for (row, used) in rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.add_space(((ui.available_width() - used) / 2.0).max(0.0));
            for (step, word) in row {
                let (rect, response) = ui.allocate_exact_size(vec2(wide(word, ui), u.len(28.0)), Sense::hover());
                let reached = step <= save.named;
                let color = if reached { kit::pal::mint() } else { kit::pal::muted().gamma_multiply(0.75) };
                ui.painter().rect_stroke(rect, u.len(9.0), Stroke::new(1.0, parts::hair()), StrokeKind::Inside);
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, word, font.clone(), color);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, word));
                let day = save.names.iter().find(|n| n.step == step).and_then(|n| crate::shell::buddy::day_words(&n.day));
                if let Some(day) = day {
                    response.tip(day);
                }
            }
        });
    }
}
