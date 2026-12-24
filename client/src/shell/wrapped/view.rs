//! The full-window pages: the cards one at a time, then the postcard.

use std::{sync::mpsc, sync::Arc, thread};

use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    space,
    sprite::Pose,
    text, text_strong,
};
use eframe::egui::{
    self, pos2, text::LayoutJob, vec2, Align, Color32, ColorImage, CursorIcon, Key, Layout,
    Modifiers, Pos2, Rect, RichText, Sense, Stroke, TextFormat, TextureOptions,
};

use super::{postcard, Card, Picture, Wrapped};
use crate::{
    services::settings::{Settings, SettingsStore},
    shell::buddy,
};

const CARD: egui::Vec2 = vec2(600.0, 430.0);

impl Wrapped {
    /// Draw whichever page it is on. `moves`: may things move.
    pub fn show(&mut self, ui: &mut egui::Ui, settings: &SettingsStore, moves: bool) {
        let cards = self.cards(settings.get());
        if cards.is_empty() {
            self.close();
            return;
        }
        self.place = self.place.min(cards.len());
        let key = |ui: &mut egui::Ui, key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if key(ui, Key::Escape) {
            self.close();
            ui.ctx().request_repaint();
            return;
        }
        let back = key(ui, Key::ArrowLeft) && self.place > 0;
        // On the postcard, Space and Enter belong to its buttons.
        let on = self.place < cards.len()
            && [Key::Space, Key::Enter, Key::ArrowRight]
                .into_iter()
                .filter(|k| key(ui, *k))
                .count()
                > 0;
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                if self.place < cards.len() {
                    if self.card_page(ui, settings.get(), &cards, moves) || on {
                        self.place += 1;
                        self.note = None;
                        ui.ctx().request_repaint();
                    }
                } else {
                    self.postcard_page(ui, settings.get());
                }
            });
        if back {
            self.place -= 1;
            ui.ctx().request_repaint();
        }
    }

    /// One card. True: on to the next.
    fn card_page(
        &mut self,
        ui: &mut egui::Ui,
        settings: &Settings,
        cards: &[Card],
        moves: bool,
    ) -> bool {
        let area = ui.available_rect_before_wrap();
        // Below everything else, so the buttons keep their own clicks.
        let anywhere = ui.interact(area, ui.scope_id().with("next-card"), Sense::click());
        anywhere.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Next card"));
        let mut next = anywhere.clicked();
        let card = &cards[self.place];
        let last = self.place + 1 == cards.len();

        // The title over the card, the pair of them in the middle.
        let head = 104.0;
        let top = area.top() + ((area.height() - head - CARD.y) / 2.0).max(8.0);
        let painter = ui.painter();
        spaced(
            painter,
            pos2(area.center().x, top + 14.0),
            "Banada Wrapped \u{b7} 2026",
            12.0,
            kit::pal::amber(),
            true,
        );
        let title = painter.layout_no_wrap(
            "The First Winter".to_owned(),
            kit::script(48.0),
            kit::pal::warm_white(),
        );
        let at = pos2(area.center().x - title.size().x / 2.0, top + 28.0);
        kit::paint::glow_galley(painter, at, &title, kit::pal::coral_glow());
        painter.galley(at, title, kit::pal::warm_white());

        let rect = Rect::from_min_size(pos2(area.center().x - CARD.x / 2.0, top + head), CARD);
        kit::paint::neon_rect(painter, rect, 1.0, card.color.gamma_multiply(0.6), 0.3);
        let (left, right) = (rect.left() + 30.0, rect.right() - 30.0);
        let eyebrow = format!("{:02} \u{b7} {}", self.place + 1, card.eyebrow);
        spaced(
            painter,
            pos2(left, rect.top() + 32.0),
            &eyebrow,
            12.0,
            card.color,
            false,
        );
        for i in 0..cards.len() {
            let x = right - 22.0 * (cards.len() - i) as f32 + 4.0;
            let lit = i <= self.place;
            let color = if lit {
                card.color
            } else {
                kit::pal::muted().gamma_multiply(0.35)
            };
            painter.hline(x..=x + 18.0, rect.top() + 32.0, Stroke::new(2.0, color));
        }
        let big = painter.layout_no_wrap(card.big.clone(), kit::mono_bold(64.0), card.color);
        let at = pos2(left, rect.top() + 62.0);
        kit::paint::glow_galley(painter, at, &big, card.color.gamma_multiply(0.6));
        painter.galley(at, big, card.color);
        let mut label = kit::spaced_job(
            &card.label.to_uppercase(),
            kit::mono(14.0),
            kit::pal::text(),
            0.1,
        );
        label.wrap.max_width = right - left;
        let label = painter.layout_job(label);
        painter.galley(pos2(left, rect.top() + 150.0), label, kit::pal::text());

        let dressed = buddy::of(settings);
        let ground = rect.bottom() - 62.0;
        // Far enough in that its aura stays on the card.
        let foot = pos2(left + 96.0, ground);
        paint_pal(ui, &dressed, foot, moves);
        let mut line = LayoutJob::default();
        let italic = TextFormat {
            font_id: text(17.0),
            color: kit::pal::text(),
            italics: true,
            ..Default::default()
        };
        line.append(&format!("\u{201c}{}\u{201d}", card.says), 0.0, italic);
        line.wrap.max_width = right - left - 228.0;
        let painter = ui.painter();
        let line = painter.layout_job(line);
        painter.galley(
            pos2(left + 228.0, ground - 36.0 - line.size().y / 2.0),
            line,
            kit::pal::text(),
        );

        let corner = Rect::from_min_max(
            pos2(right - 220.0, rect.bottom() - 66.0),
            pos2(right, rect.bottom() - 18.0),
        );
        let mut footer = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(corner)
                .layout(Layout::right_to_left(Align::Center)),
        );
        if last {
            next |= kit::primary_button(&mut footer, "Keep it \u{2192}", true);
        } else {
            next |= kit::link(&mut footer, "SPACE \u{2192}", kit::accent(), true);
        }

        let under =
            Rect::from_min_size(pos2(rect.left(), rect.bottom() + 10.0), vec2(CARD.x, 30.0));
        let mut under = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(under)
                .layout(Layout::left_to_right(Align::Center)),
        );
        if self.place > 0 && kit::small_button(&mut under, "\u{2190} Back", true) {
            self.place -= 1;
            under.ctx().request_repaint();
            next = false;
        }
        under.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if kit::small_button(ui, "Esc \u{b7} Close", true) {
                self.close();
                next = false;
            }
        });
        next
    }

    fn postcard_page(&mut self, ui: &mut egui::Ui, settings: &Settings) {
        let Some(data) = self.postcard_data(settings, buddy::of(settings)) else {
            self.close();
            return;
        };
        self.hear_saving();
        let wanted = (data.clone(), self.lines);
        if self.picture.as_ref().is_none_or(|p| p.of != wanted) {
            self.picture = postcard::render(&wanted.0, wanted.1).map(|rgba| {
                let size = [postcard::SIZE[0] as usize, postcard::SIZE[1] as usize];
                let image = Arc::new(ColorImage::from_rgba_premultiplied(size, &rgba));
                let texture = ui.ctx().load_texture(
                    "wrapped-postcard",
                    image.clone(),
                    TextureOptions::LINEAR,
                );
                Picture {
                    of: wanted,
                    image,
                    rgba: Arc::new(rgba),
                    texture,
                }
            });
        }
        kit::page_scroll(ui, |ui| {
            let close = |ui: &mut egui::Ui| kit::secondary_button(ui, "Close", true);
            if kit::page_header_with(
                ui,
                Some("The last card \u{b7} yours to keep"),
                "One postcard from the winter",
                None,
                close,
            ) {
                self.close();
                return;
            }
            let width = ui.available_width();
            const SIDE: f32 = 280.0;
            let beside = width >= 800.0;
            let wide = if beside {
                (width - SIDE - space::L).min(640.0)
            } else {
                width.min(640.0)
            };
            let preview = |ui: &mut egui::Ui, picture: Option<&Picture>| {
                let (rect, _) = ui.allocate_exact_size(vec2(wide, wide * 0.625), Sense::hover());
                if let Some(p) = picture {
                    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
                    ui.painter()
                        .image(p.texture.id(), rect, whole, Color32::WHITE);
                }
            };
            if beside {
                ui.horizontal_top(|ui| {
                    preview(ui, self.picture.as_ref());
                    ui.add_space(space::L - ui.spacing().item_spacing.x);
                    ui.vertical(|ui| {
                        ui.set_width(SIDE);
                        self.choices(ui, &data);
                    });
                });
            } else {
                preview(ui, self.picture.as_ref());
                ui.add_space(space::L);
                self.choices(ui, &data);
            }
        });
    }

    /// Beside the picture: what goes on it, and keeping it.
    fn choices(&mut self, ui: &mut egui::Ui, data: &postcard::Data) {
        kit::section_label(ui, "What goes on it is your call");
        ui.add_space(space::XS);
        let lines = &mut self.lines;
        let pets = format!("Times you petted {}", data.buddy_name);
        // Only what there is something to put on the card for.
        for (words, there, on) in [
            ("Your first name", data.player.is_some(), &mut lines.name),
            ("Days at the igloo", data.days > 0, &mut lines.days),
            (
                "Hours played and top pack",
                data.played > 0 || data.top_pack.is_some(),
                &mut lines.played,
            ),
            (
                "Game bests",
                data.best > 0 || data.nights > 0,
                &mut lines.games,
            ),
            (pets.as_str(), data.pets > 0, &mut lines.pets),
            (
                "Friends\u{2019} names",
                !data.friends.is_empty(),
                &mut lines.friends,
            ),
        ] {
            if there && toggle(ui, words, *on) {
                *on = !*on;
                self.note = None;
                ui.ctx().request_repaint();
            }
        }
        ui.add_space(space::M);
        let note = "Nothing has left this PC. Copy or save makes a picture only you have.";
        ui.label(RichText::new(note).font(text(14.0)).color(kit::pal::text()));
        ui.add_space(space::S);
        let ready = self.picture.is_some() && self.saving.is_none();
        ui.horizontal_wrapped(|ui| {
            if kit::secondary_button(ui, "Copy picture", ready) {
                if let Some(p) = &self.picture {
                    ui.ctx().copy_image((*p.image).clone());
                    self.note = Some("Copied. Paste it wherever you like.".to_owned());
                }
            }
            if kit::secondary_button(ui, "Save picture", ready) {
                self.save(ui.ctx());
            }
        });
        match &self.note {
            Some(note) => {
                ui.label(RichText::new(note).color(kit::pal::mint()));
            }
            None if self.picture.is_none() => {
                ui.label(RichText::new("The picture couldn't be drawn.").color(kit::pal::error()));
            }
            None => {}
        }
        ui.add_space(space::S);
        if kit::link(ui, "\u{2190} Back to the cards", kit::accent(), true) {
            self.place = self.place.saturating_sub(1);
            ui.ctx().request_repaint();
        }
    }

    /// Ask where to, and write it there, off the UI thread.
    fn save(&mut self, ctx: &egui::Context) {
        let Some(rgba) = self.picture.as_ref().map(|p| p.rgba.clone()) else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.saving = Some(rx);
        self.note = None;
        let ctx = ctx.clone();
        thread::spawn(move || {
            let dialog = rfd::FileDialog::new()
                .set_title("Save your postcard")
                .set_file_name("Banada Wrapped 2026.png")
                .add_filter("Picture", &["png"]);
            let said = dialog.save_file().map(|to| {
                match postcard::png(&rgba).map(|png| std::fs::write(&to, png)) {
                    Some(Ok(())) => "Saved.".to_owned(),
                    _ => "Couldn't save it there. Try another folder.".to_owned(),
                }
            });
            let _ = tx.send(said);
            ctx.request_repaint();
        });
    }

    fn hear_saving(&mut self) {
        let Some(rx) = &self.saving else { return };
        match rx.try_recv() {
            Ok(said) => (self.note, self.saving) = (said, None),
            Err(mpsc::TryRecvError::Disconnected) => self.saving = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
}

/// The buddy, standing on `foot`, with its aura.
fn paint_pal(ui: &egui::Ui, d: &Dressed, foot: Pos2, moves: bool) {
    // Smaller while young, but never tiny.
    let size = 112.0 * (0.4 + 0.6 * d.relative_size().min(1.0));
    let full = size / d.relative_size();
    let time = buddy::alive(ui, d, moves);
    art::paint_stage(
        ui.painter(),
        d,
        buddy::standing(d, foot, size),
        full,
        Pose::default(),
        time,
    );
}

/// Spaced mono capitals, from the left or around the middle.
fn spaced(
    painter: &egui::Painter,
    at: Pos2,
    words: &str,
    size: f32,
    color: Color32,
    centred: bool,
) {
    let galley = painter.layout_job(kit::spaced_job(
        &words.to_uppercase(),
        kit::mono(size),
        color,
        0.25,
    ));
    let x = if centred {
        at.x - galley.size().x / 2.0
    } else {
        at.x
    };
    painter.galley(pos2(x, at.y - galley.size().y / 2.0), galley, color);
}

/// A line of the postcard, on it or left off. True when clicked.
fn toggle(ui: &mut egui::Ui, words: &str, on: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, words));
    let painter = ui.painter();
    let y = rect.center().y;
    let state = if on { "On card" } else { "Left off" };
    let color = if on {
        kit::pal::mint()
    } else {
        kit::pal::muted()
    };
    let state = painter.layout_job(kit::spaced_job(
        &state.to_uppercase(),
        kit::mono(10.0),
        color,
        0.12,
    ));
    let pill = Rect::from_center_size(
        pos2(rect.right() - state.size().x / 2.0 - 9.0, y),
        state.size() + vec2(16.0, 8.0),
    );
    let edge = if response.hovered() || response.has_focus() {
        2.0
    } else {
        1.0
    };
    painter.rect_stroke(pill, 0, Stroke::new(edge, color), egui::StrokeKind::Inside);
    painter.galley(pill.center() - state.size() / 2.0, state, color);
    let font = if on { text_strong(14.0) } else { text(14.0) };
    kit::paint::text_elided(
        painter,
        pos2(rect.left(), y),
        words,
        font,
        kit::pal::text(),
        pill.left() - rect.left() - 8.0,
    );
    painter.hline(
        rect.x_range(),
        rect.bottom(),
        Stroke::new(1.0, kit::look().line_soft),
    );
    response.clicked()
}
