//! Form fields shared by the admin tool and the server panel: a label, text
//! fields that fill the row, and a dropdown.

use eframe::egui::{self, RichText};


/// Muted label above a form field.
/// Returns the label, for a field to be `labelled_by`.
pub fn field_label(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.label(RichText::new(text).color(crate::pal::muted()))
}

/// A single-line text field that fills the available width.
pub fn text_field(ui: &mut egui::Ui, text: &mut String, enabled: bool) -> egui::Response {
    let width = ui.available_width();
    ui.add_enabled(
        enabled,
        egui::TextEdit::singleline(text)
            .desired_width(width)
            .margin(egui::Margin::symmetric(14, 11)),
    )
}

/// Like `text_field`, with greyed placeholder text shown while it is empty.
pub fn text_field_hint(ui: &mut egui::Ui, text: &mut String, enabled: bool, hint: &str) -> egui::Response {
    let width = ui.available_width();
    ui.add_enabled(
        enabled,
        egui::TextEdit::singleline(text)
            .desired_width(width)
            .hint_text(RichText::new(hint).color(crate::pal::muted()))
            .margin(egui::Margin::symmetric(14, 11)),
    )
}

/// A dropdown that fills the available width. `choices` are (value, label).
pub fn dropdown(
    ui: &mut egui::Ui,
    id: &str,
    selected_label: &str,
    choices: &[(String, String)],
    current: &mut String,
) -> bool {
    let mut changed = false;
    let width = ui.available_width();
    egui::ComboBox::from_id_salt(id)
        .width(width - 2.0)
        .truncate()
        .selected_text(selected_label.to_owned())
        .show_ui(ui, |ui| {
            for (value, label) in choices {
                if ui.selectable_label(current == value, label).clicked() && current != value {
                    *current = value.clone();
                    changed = true;
                }
            }
        });
    changed
}
