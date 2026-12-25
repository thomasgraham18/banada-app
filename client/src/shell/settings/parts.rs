//! Small things this page draws that the shared pieces don't.

use std::sync::Arc;

use banada_ui::{
    self as kit,
    pieces::{self, Size},
    text,
};
use eframe::egui::{self, pos2, vec2, Sense, Stroke, StrokeKind};

/// Words that wrap, as a label of their own.
pub(super) fn para(ui: &mut egui::Ui, size: Size, words: &str, of: fn(f32) -> egui::FontId, units: f32, color: egui::Color32) -> egui::Response {
    ui.add(egui::Label::new(egui::RichText::new(words).font(size.font(of, units)).color(color)).wrap())
}

/// The same, centred.
pub(super) fn centred(ui: &mut egui::Ui, size: Size, words: &str, of: fn(f32) -> egui::FontId, units: f32, color: egui::Color32) -> egui::Response {
    ui.vertical_centered(|ui| para(ui, size, words, of, units, color)).inner
}

/// Thousands of lines, in letters of one width, in a box `most` high that
/// scrolls: only the ones in sight are laid out.
pub(super) fn long(ui: &mut egui::Ui, size: Size, words: &'static str, most: f32) {
    let font = size.font(banada_ui::mono, 14.5);
    let (letter, row) = ui.fonts_mut(|f| (f.glyph_width(&font, 'm'), f.row_height(&font)));
    // Room for the scroll bar.
    let across = ((ui.available_width() - size.px(16.0)) / letter).floor().max(8.0) as usize;
    let id = egui::Id::unique(("settings-long", words.as_ptr() as usize, words.len(), across));
    let lines = ui.data(|d| d.get_temp::<Arc<Vec<String>>>(id)).unwrap_or_else(|| {
        let lines = Arc::new(joined(words).iter().flat_map(|line| if ruled(line) { vec![&line[..line.len().min(across)]] } else { wrapped(line, across) }).map(str::to_owned).collect::<Vec<_>>());
        ui.data_mut(|d| d.insert_temp(id, lines.clone()));
        lines
    });
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt(id).max_height(most).min_scrolled_height(most).show_rows(ui, row, lines.len(), |ui, seen| {
            ui.set_width(ui.available_width());
            for line in &lines[seen] {
                ui.add(egui::Label::new(egui::RichText::new(line).font(font.clone()).color(kit::pal::muted())).extend());
            }
        });
    });
}

/// `words` with the lines that were only broken to fit another page put back
/// together. Lists keep their lines: a line is joined to the next when it was
/// full, stops in the middle of a sentence, and the next doesn't start anew.
fn joined(words: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut before = "";
    for line in words.lines() {
        let next = line.trim_start();
        let first = next.split(' ').next().unwrap_or("");
        let last = before.trim_end().rsplit(' ').next().unwrap_or("");
        let full = before.trim_end().chars().count() + 1 + first.chars().count() > 66;
        let item = first.ends_with([')', '.']) && first.len() < 5 || ["*", "-", "Copyright", "http:"].iter().any(|s| first.starts_with(s));
        // "name 1.2.3: MIT", one of a list.
        let named = before.split(' ').nth(1).is_some_and(|v| v.ends_with(':') && v.starts_with(|c: char| c.is_ascii_digit()));
        let ends = ruled(before) || last.contains("://") || last.ends_with(['.', ':', ')', '>']) && next.starts_with(char::is_uppercase);
        match out.last_mut() {
            Some(open) if full && !next.is_empty() && !item && !named && !ends => {
                open.truncate(open.trim_end().len());
                open.push(' ');
                open.push_str(next);
            }
            _ => out.push(line.to_owned()),
        }
        before = line;
    }
    out
}

/// A line of dashes between two parts.
fn ruled(line: &str) -> bool {
    line.len() > 3 && line.bytes().all(|b| b == b'-')
}

/// `line` in pieces of at most `across` letters, broken at spaces where it can be.
fn wrapped(line: &str, across: usize) -> Vec<&str> {
    let (mut out, mut rest) = (Vec::new(), line);
    while let Some((end, _)) = rest.char_indices().nth(across) {
        let cut = match rest[..end].rfind(' ') {
            Some(space) if !rest[..space].trim().is_empty() => space,
            _ => end,
        };
        out.push(&rest[..cut]);
        rest = rest[cut..].trim_start();
    }
    out.push(rest);
    out
}

/// An outlined place to type: `rows` lines high, lit while typed in. `name`
/// is its accessible name.
#[allow(clippy::too_many_arguments)]
pub(super) fn field(ui: &mut egui::Ui, size: Size, value: &mut String, name: &str, hint: &str, rows: usize, limit: usize, width: f32, enabled: bool) -> egui::Response {
    let id = ui.make_persistent_id(("settings-field", name));
    let focused = ui.memory(|m| m.has_focus(id));
    let font = size.font(text, 17.0);
    let row = ui.fonts_mut(|f| f.row_height(&font));
    let pad = vec2(size.px(14.0), size.px(10.0));
    let high = (rows as f32 * row + 2.0 * pad.y).max(size.px(48.0));
    let (rect, _) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
    if focused {
        pieces::shine(ui.painter(), size, rect, 13.0, kit::accent(), (0.35, 16.0), (0.0, 0.0));
    }
    let edge = if focused { kit::accent() } else { kit::look().line };
    ui.painter().rect_stroke(rect, size.px(13.0), Stroke::new(size.px(1.5).max(1.0), edge), StrokeKind::Inside);
    let inside = if rows == 1 {
        egui::Rect::from_min_max(pos2(rect.left() + pad.x, rect.center().y - row / 2.0), pos2(rect.right() - pad.x, rect.center().y + row / 2.0))
    } else {
        rect.shrink2(pad)
    };
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(inside).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    let edit = if rows == 1 { egui::TextEdit::singleline(value) } else { egui::TextEdit::multiline(value).desired_rows(rows) };
    let response = child.add_enabled(
        enabled,
        edit.id(id)
            .font(font)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .char_limit(limit)
            .hint_text(egui::RichText::new(hint).color(kit::pal::muted()))
            .desired_width(inside.width()),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, enabled, name));
    response
}

#[cfg(test)]
mod tests {
    use super::{joined, wrapped};

    #[test]
    fn long_lines_break_at_spaces() {
        assert_eq!(wrapped("one two three", 8), ["one two", "three"]);
        assert_eq!(wrapped("https://x.ca/a ok", 8), ["https://", "x.ca/a", "ok"]);
        assert_eq!(wrapped("", 8), [""]);
        assert_eq!(wrapped("ł ń", 8), ["ł ń"]);
    }

    #[test]
    fn sentences_are_put_back_together_and_lists_are_not() {
        let page = "This is all of it, with the licence each of the many different\npart comes under.\n\nshort\nlines";
        assert_eq!(joined(page), ["This is all of it, with the licence each of the many different part comes under.", "", "short", "lines"]);
        let parts = format!("{}\nISC: libloading", "-".repeat(80));
        assert_eq!(joined(&parts).len(), 2);
        let list = "DM Mono: Copyright 2020 The DM Mono Project Authors (https://github.com/x)\nSIL Open Font License 1.1";
        assert_eq!(joined(list).len(), 2);
        let crates = "a-rather-long-name-for-something 0.6.2: CC0-1.0 OR MIT-0 OR Apache-2.0\nanother-long-one 1.0.0: MIT";
        assert_eq!(joined(crates).len(), 2);
    }
}
