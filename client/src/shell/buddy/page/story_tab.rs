//! The Story tab: the chapters of its story heard so far.

use banada_core::buddy::Species;
use banada_ui::{self as kit, space, text, text_strong};
use eframe::egui::{self, RichText};

use super::{super::story, super::tale, Me};
use crate::services::memories::Memories;

/// The least width of a column of the story.
const STORY_COLUMN: f32 = 440.0;

pub(super) fn show(ui: &mut egui::Ui, me: &Me) {
    its_story(ui, &me.save.name, me.dressed.buddy.species, &me.save.memories);
}

/// The next chapter is only a closed row, and nothing unheard is on the page.
fn its_story(ui: &mut egui::Ui, name: &str, species: Species, memories: &Memories) {
    kit::section_label(ui, &format!("{name}'s story"));
    ui.add_space(space::S);
    let Some(story) = story::of(species) else { return };
    let heard = tale::heard(memories, species).min(story.chapters.len());
    // Side by side, so that no line runs the width of a big screen.
    let columns = ((ui.available_width() / STORY_COLUMN) as usize).clamp(1, heard.max(1));
    ui.columns(columns, |sides| {
        for (i, chapter) in story.chapters[..heard].iter().enumerate() {
            let ui = &mut sides[i % columns];
            ui.label(RichText::new(chapter.title).font(text_strong(15.0)).color(kit::pal::warm_white()));
            for beat in chapter.beats {
                ui.label(RichText::new(beat.replace("{name}", name)).font(text(14.0)).color(kit::pal::text()));
            }
            ui.add_space(space::M);
        }
    });
    if heard < story.chapters.len() {
        let words = if heard == 0 { format!("{name} hasn't told it yet.") } else { "The next part isn't told yet.".to_owned() };
        ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::muted()));
    }
}
