//! The Console tab: the server's output as it comes (newest at the bottom,
//! filterable), and a box to type commands into it, with Up/Down history.

use mccp_core::mcprocess::{Line, Source};
use banada_ui as kit;
use eframe::egui::{self, Color32, Key, RichText};

use super::{Do, McServerUi};
use crate::theme::*;

const ROW_HEIGHT: f32 = 17.0;

fn color(line: &Line) -> Color32 {
    match line.source {
        Source::Input => kit::pal::cyan(),
        Source::Panel => kit::pal::violet(),
        Source::Err => kit::pal::amber(),
        Source::Out if line.text.contains("/ERROR]") || line.text.contains("/FATAL]") => kit::pal::error(),
        Source::Out if line.text.contains("/WARN]") => kit::pal::amber(),
        Source::Out => kit::pal::text_body(),
    }
}

pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi, room: f32) -> Option<Do> {
    let mut todo = None;
    let alive = page.alive();

    ui.horizontal(|ui| {
        kit::section_label(ui, "Console");
        ui.add_space(16.0);
        ui.allocate_ui(egui::vec2(320.0, 40.0), |ui| {
            text_field_hint(ui, &mut page.console_filter, true, "Show only lines with…");
        });
    });
    ui.add_space(8.0);

    // The command box sits at the bottom; the output takes the rest.
    let height = (room - 110.0).max(120.0);
    let lines: Vec<Line> = match &page.process {
        Some(p) => {
            let needle = page.console_filter.trim().to_lowercase();
            p.with_console(|c| {
                c.lines()
                    .filter(|l| needle.is_empty() || l.text.to_lowercase().contains(&needle))
                    .cloned()
                    .collect()
            })
        }
        None => Vec::new(),
    };
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, look().line_soft))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(height - 16.0);
            if lines.is_empty() {
                let text = if page.process.is_none() {
                    "Nothing yet. Start the server on the Overview tab and its output shows here."
                } else {
                    "No lines match."
                };
                ui.label(RichText::new(text).color(kit::pal::muted()));
                return;
            }
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show_rows(ui, ROW_HEIGHT, lines.len(), |ui, range| {
                    for line in &lines[range] {
                        ui.add(egui::Label::new(RichText::new(&line.text).font(mono(12.0)).color(color(line))).extend());
                    }
                });
        });
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let send = outline_button(ui, "Send", alive && !page.command.trim().is_empty());
            let hint = if alive { "Type a command, e.g. list or say hello (Enter sends)" } else { "Start the server to type commands" };
            let response = text_field_hint(ui, &mut page.command, alive, hint);
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            history_keys(ui, page, &response);
            if (send || enter) && alive && !page.command.trim().is_empty() {
                todo = Some(Do::Send(std::mem::take(&mut page.command)));
                page.history_pos = None;
                response.request_focus();
            }
        });
    });
    todo
}

/// Up and Down in the command box walk through what was sent before.
pub(super) fn history_keys(ui: &egui::Ui, page: &mut McServerUi, response: &egui::Response) {
    if !response.has_focus() || page.history.is_empty() {
        return;
    }
    let (up, down) = ui.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown)));
    if up {
        let pos = page.history_pos.map_or(page.history.len() - 1, |p| p.saturating_sub(1));
        page.history_pos = Some(pos);
        page.command = page.history[pos].clone();
    } else if down {
        match page.history_pos {
            Some(p) if p + 1 < page.history.len() => {
                page.history_pos = Some(p + 1);
                page.command = page.history[p + 1].clone();
            }
            _ => {
                page.history_pos = None;
                page.command.clear();
            }
        }
    }
}
