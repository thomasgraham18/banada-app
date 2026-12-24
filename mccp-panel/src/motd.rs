//! The server name maker: builds the server-list message (`motd`) from
//! pieces of text, each with a Minecraft colour and bold / italic /
//! underline / strikethrough / scrambled, and shows how it will look in
//! the game's server list. The `§` codes are written for the owner; the raw
//! code is still there to paste or tweak by hand.

use banada_ui::tip::Tip as _;
use mccp_core::motd::{self, Motd, Piece, Style};
use banada_ui as kit;
use eframe::egui::{self, text::LayoutJob, Color32, CursorIcon, RichText, Sense, Stroke, StrokeKind, TextFormat};

use crate::theme::*;

/// The maker's copy of the message, kept in step with the form's text.
#[derive(Default)]
pub(super) struct MotdMaker {
    pub(super) motd: Motd,
    /// The code `motd` was read from or last written as: when the form's
    /// text differs (Undo, a new file), it is read again.
    code: Option<String>,
}

/// The server list shows two lines.
const LINES: usize = 2;

pub(super) fn mc_color(code: Option<char>) -> Color32 {
    let [r, g, b] = code.and_then(motd::rgb).unwrap_or(motd::DEFAULT_RGB);
    Color32::from_rgb(r, g, b)
}

impl MotdMaker {
    /// Read the form's text again when it differs from what was last read or
    /// written (Undo, a new file).
    pub(super) fn sync(&mut self, code: &str) {
        if self.code.as_deref() != Some(code) {
            self.motd = Motd::parse(code);
            self.code = Some(code.to_owned());
        }
        while self.motd.lines.len() < LINES {
            self.motd.lines.push(vec![Piece::default()]);
        }
    }

    /// The pieces were edited: the form's text is their code.
    pub(super) fn write(&mut self, code: &mut String) {
        *code = self.motd.to_code();
        self.code = Some(code.clone());
    }
}

/// The message as the server list shows it: Minecraft's colours on a dark
/// panel, two lines.
pub(super) fn preview(ui: &mut egui::Ui, message: &Motd, server_name: &str) {
    egui::Frame::new()
        .fill(Color32::from_rgb(0x10, 0x10, 0x10))
        .stroke(Stroke::new(1.0, look().line))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(server_name).font(regular(15.0)).color(Color32::WHITE));
            for n in 0..LINES {
                let mut job = LayoutJob::default();
                for piece in message.lines.get(n).map(|l| l.as_slice()).unwrap_or_default() {
                    job.append(&piece.text, 0.0, format(piece.style));
                }
                if job.text.is_empty() {
                    // Keep the second line's height even when it's empty.
                    job.append(" ", 0.0, format(Style::default()));
                }
                ui.label(job);
            }
        });
}

fn format(style: Style) -> TextFormat {
    let color = mc_color(style.color);
    let line = |on: bool| if on { Stroke::new(1.0, color) } else { Stroke::NONE };
    TextFormat {
        font_id: if style.bold { bold(15.0) } else { regular(15.0) },
        color,
        italics: style.italic,
        underline: line(style.underline),
        strikethrough: line(style.strike),
        ..Default::default()
    }
}

/// The maker. `code` is the form's `motd` value; true when it was changed.
pub(super) fn draw(ui: &mut egui::Ui, maker: &mut MotdMaker, code: &mut String) -> bool {
    maker.sync(code);
    let mut edited = false;

    preview(ui, &maker.motd, "Your server");
    ui.add_space(12.0);

    for (n, line) in maker.motd.lines.iter_mut().enumerate().take(LINES) {
        kit::mono_label(ui, &format!("Line {}", n + 1), 11.0, kit::pal::muted(), 0.2);
        ui.add_space(4.0);
        let mut remove = None;
        let count = line.len();
        for (i, piece) in line.iter_mut().enumerate() {
            ui.push_id((n, i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.allocate_ui(egui::vec2(220.0, 36.0), |ui| {
                        let hint = if n == 0 { "e.g. Banada MC" } else { "e.g. Whitelist only" };
                        edited |= text_field_hint(ui, &mut piece.text, true, hint).changed();
                    });
                    edited |= swatches(ui, &mut piece.style.color);
                    ui.add_space(6.0);
                    let s = &mut piece.style;
                    edited |= toggle(ui, "B", &mut s.bold, "Bold");
                    edited |= toggle(ui, "I", &mut s.italic, "Italic");
                    edited |= toggle(ui, "U", &mut s.underline, "Underline");
                    edited |= toggle(ui, "S", &mut s.strike, "Strikethrough");
                    edited |= toggle(ui, "K", &mut s.scrambled, "Scrambled letters (they keep changing in the game; shown plain here)");
                    if count > 1 {
                        ui.add_space(6.0);
                        if kit::link(ui, "Remove", accent(), true) {
                            remove = Some(i);
                        }
                    }
                });
            });
        }
        if let Some(i) = remove {
            line.remove(i);
            edited = true;
        }
        if kit::link(ui, "+ Add a differently styled piece", accent(), true) {
            // Start from the last piece's colour: the usual next step is a
            // word in bold or another colour on the same line.
            let style = line.last().map(|p| Style { color: p.style.color, ..Style::default() }).unwrap_or_default();
            line.push(Piece { text: String::new(), style });
            edited = true;
        }
        ui.add_space(10.0);
    }

    if edited {
        maker.write(code);
    }

    // The raw code, with the line break shown as \n so it fits one field.
    kit::mono_label(ui, "Code", 11.0, kit::pal::muted(), 0.2);
    ui.add_space(4.0);
    let mut raw = code.replace('\n', "\\n");
    if text_field(ui, &mut raw, true).changed() {
        *code = raw.replace("\\n", "\n");
        edited = true;
    }
    edited
}

/// The 16 colours plus "none" (Minecraft's default gray), as small squares.
fn swatches(ui: &mut egui::Ui, color: &mut Option<char>) -> bool {
    let mut changed = false;
    ui.spacing_mut().item_spacing.x = 3.0;
    let options = std::iter::once((None, "Default (gray)")).chain(motd::COLORS.iter().map(|(c, name, _)| (Some(*c), *name)));
    for (code, name) in options {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *color == code, name));
        let painter = ui.painter();
        painter.rect_filled(rect.shrink(2.0), 0, mc_color(code));
        if code.is_none() {
            // "No colour": a slash through the gray square.
            painter.line_segment([rect.left_bottom() + egui::vec2(2.0, -2.0), rect.right_top() + egui::vec2(-2.0, 2.0)], Stroke::new(1.5, kit::look().ground));
        }
        let chosen = *color == code;
        if chosen {
            painter.rect_stroke(rect.expand(1.0), 0, Stroke::new(1.5, accent()), StrokeKind::Inside);
        } else if response.hovered() {
            painter.rect_stroke(rect, 0, Stroke::new(1.0, accent().gamma_multiply(0.6)), StrokeKind::Inside);
        }
        let response = response.on_hover_cursor(CursorIcon::PointingHand).tip(name);
        if response.clicked() && !chosen {
            *color = code;
            changed = true;
        }
    }
    ui.spacing_mut().item_spacing.x = 6.0;
    changed
}

/// A small square on/off button with one letter, filled cyan when on.
fn toggle(ui: &mut egui::Ui, letter: &str, on: &mut bool, name: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *on, name));
    let painter = ui.painter();
    let hovered = response.hovered();
    let (fill, text, stroke) = if *on {
        (accent(), kit::pal::on_fill(), accent())
    } else if hovered {
        (accent().gamma_multiply(0.10), kit::pal::text(), accent())
    } else {
        (Color32::TRANSPARENT, kit::pal::muted(), accent().gamma_multiply(0.4))
    };
    painter.rect_filled(rect, 0, fill);
    painter.rect_stroke(rect, 0, Stroke::new(1.0, stroke), StrokeKind::Inside);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, letter, mono_bold(12.0), text);
    let response = response.on_hover_cursor(CursorIcon::PointingHand).tip(name);
    if response.clicked() {
        *on = !*on;
        return true;
    }
    false
}
