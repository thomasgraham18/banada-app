//! The Story tab: the chapters of its story heard so far.

use banada_ui::{self as kit, fit, space, text, text_strong};
use eframe::egui::{self, vec2, Align2, RichText, Sense};

use super::{super::story, super::tale, alone, Me};

/// The least and most width of a column of the story, at the usual size.
const STORY_COLUMN: f32 = 480.0;
const WIDEST_COLUMN: f32 = 680.0;
/// The least height of the buddy on its line, with the words under it.
const LINE_ROOM: f32 = 290.0;

pub(super) fn show(ui: &mut egui::Ui, me: &Me, by: f32) {
    ui.scope(|ui| {
        fit::flow(ui, by);
        its_story(ui, me, by);
    });
}

/// The next chapter is only a closed row, and nothing unheard is on the page.
fn its_story(ui: &mut egui::Ui, me: &Me, by: f32) {
    let (name, species) = (me.save.name.as_str(), me.dressed.buddy.species);
    let title = |ui: &mut egui::Ui| {
        kit::section_label_scaled(ui, &format!("{name}'s story"), by);
        ui.add_space(space::S * by);
    };
    let Some(story) = story::of(species) else {
        return title(ui);
    };
    let heard = tale::heard(&me.save.memories, species).min(story.chapters.len());
    if heard == 0 {
        title(ui);
        on_its_line(ui, me, by, &format!("{name} hasn't told it yet."));
        return;
    }
    // Side by side, so that no line runs the width of a big screen.
    let columns = ((ui.available_width() / (STORY_COLUMN * by)) as usize).clamp(1, heard);
    // In whole points, so that egui's columns land on its grid.
    let gap = (space::XXL * by).round();
    let gaps = gap * (columns - 1) as f32;
    let column =
        (ui.available_width() - gaps).min(columns as f32 * WIDEST_COLUMN * by) / columns as f32;
    let wide = column.floor() * columns as f32 + gaps;
    // In the middle, over the buddy.
    let beside = ((ui.available_width() - wide) / 2.0).floor().max(0.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(beside);
        ui.vertical(|ui| {
            ui.set_width(wide);
            title(ui);
            ui.spacing_mut().item_spacing.x = gap;
            ui.columns(columns, |sides| {
                for (i, chapter) in story.chapters[..heard].iter().enumerate() {
                    // Not egui's columns' own layout, which justifies the lines.
                    sides[i % columns].vertical(|ui| {
                        ui.label(
                            RichText::new(chapter.title)
                                .font(text_strong(16.0 * by))
                                .color(kit::pal::warm_white()),
                        );
                        for beat in chapter.beats {
                            ui.label(
                                RichText::new(beat.replace("{name}", name))
                                    .font(text(15.0 * by))
                                    .color(kit::pal::text()),
                            );
                        }
                        ui.add_space(space::M * by);
                    });
                }
            });
        });
    });
    if heard < story.chapters.len() {
        on_its_line(ui, me, by, "The next part isn't told yet.");
    }
}

/// The buddy on its line where the next chapter will be, with `words` under it.
fn on_its_line(ui: &mut egui::Ui, me: &Me, by: f32, words: &str) {
    // Larger where the window has the height, and close under the words.
    let least = LINE_ROOM * by;
    let tall =
        (ui.clip_rect().bottom() - ui.cursor().top() - space::XL * by).clamp(least, least * 2.0);
    let larger = (tall / least).min(1.7);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    let painter = ui.painter();
    let foot = rect.center_bottom() - vec2(0.0, 64.0 * by + (tall - least * larger) * 0.9);
    let half = (rect.width() / 2.0).min(420.0 * by);
    kit::paint::neon_line(
        painter,
        vec![foot - vec2(half, 0.0), foot + vec2(half, 0.0)],
        2.0,
        kit::accent(),
    );
    alone(
        painter,
        &me.dressed,
        foot,
        190.0 * larger * by * me.dressed.relative_size(),
        Default::default(),
    );
    painter.text(
        foot + vec2(0.0, 34.0 * by),
        Align2::CENTER_CENTER,
        words,
        text(15.0 * by),
        kit::pal::muted(),
    );
}
