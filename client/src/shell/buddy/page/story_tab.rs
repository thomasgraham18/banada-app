//! The Story tab: the chapters of its story heard so far.

use banada_core::buddy::Species;
use banada_ui::{self as kit, fit, space, text, text_strong};
use eframe::egui::{self, vec2, RichText};

use super::{super::story, super::tale, Me};
use crate::services::memories::Memories;

/// The least and most width of a column of the story, at the usual size.
const STORY_COLUMN: f32 = 440.0;
const WIDEST_COLUMN: f32 = 620.0;

pub(super) fn show(ui: &mut egui::Ui, me: &Me, by: f32) {
    ui.scope(|ui| {
        fit::flow(ui, by);
        its_story(ui, &me.save.name, me.dressed.buddy.species, &me.save.memories, by);
    });
}

/// The next chapter is only a closed row, and nothing unheard is on the page.
fn its_story(ui: &mut egui::Ui, name: &str, species: Species, memories: &Memories, by: f32) {
    kit::section_label_scaled(ui, &format!("{name}'s story"), by);
    ui.add_space(space::S * by);
    let Some(story) = story::of(species) else { return };
    let heard = tale::heard(memories, species).min(story.chapters.len());
    // Side by side, so that no line runs the width of a big screen.
    let columns = ((ui.available_width() / (STORY_COLUMN * by)) as usize).clamp(1, heard.max(1));
    // In whole points, so that egui's columns land on its grid.
    let gaps = ui.spacing().item_spacing.x * (columns - 1) as f32;
    let column = (ui.available_width() - gaps).min(columns as f32 * WIDEST_COLUMN * by) / columns as f32;
    let wide = column.floor() * columns as f32 + gaps;
    ui.allocate_ui(vec2(wide, 0.0), |ui| {
        ui.columns(columns, |sides| {
            for (i, chapter) in story.chapters[..heard].iter().enumerate() {
                // Not egui's columns' own layout, which justifies the lines.
                sides[i % columns].vertical(|ui| {
                    ui.label(RichText::new(chapter.title).font(text_strong(15.0 * by)).color(kit::pal::warm_white()));
                    for beat in chapter.beats {
                        ui.label(RichText::new(beat.replace("{name}", name)).font(text(14.0 * by)).color(kit::pal::text()));
                    }
                    ui.add_space(space::M * by);
                });
            }
        });
    });
    if heard < story.chapters.len() {
        let words = if heard == 0 { format!("{name} hasn't told it yet.") } else { "The next part isn't told yet.".to_owned() };
        ui.label(RichText::new(words).font(text(14.0 * by)).color(kit::pal::muted()));
    }
}
