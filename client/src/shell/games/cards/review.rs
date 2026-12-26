//! "Review": after a round, each choice you made in it against the book, green
//! where you were with it and red where you left it.

use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Rect, RichText, Sense};

use super::tonight::Judged;
use crate::shell::games::full_table::{self as ft, insure, rack, Places};

/// The choices of the last round dealt.
#[derive(Default)]
pub(in crate::shell::games) struct Review {
    /// Each with the beat it was made in, where it may still be changed.
    moves: Vec<(Option<u64>, Judged)>,
    open: bool,
    /// The button was drawn this frame: without it the sheet goes.
    offered: bool,
}

impl Review {
    /// A new round is dealt.
    pub fn clear(&mut self) {
        *self = Review::default();
    }

    /// A choice the table took. One made again in the same `beat` replaces it.
    pub fn note(&mut self, beat: Option<u64>, judged: Judged) {
        match self.moves.iter_mut().find(|(b, _)| beat.is_some() && *b == beat) {
            Some(made) => made.1 = judged,
            None => self.moves.push((beat, judged)),
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The key under your recent results, while a bet is being laid.
    pub fn button(&mut self, ui: &mut egui::Ui, places: &Places) {
        if self.moves.is_empty() {
            return;
        }
        self.offered = true;
        let log = places.area(places.log());
        let size = vec2(places.len(places.pick(96.0, 76.0)), places.len(places.pick(30.0, 24.0)));
        let area = Rect::from_min_size(pos2(log.right() - size.x, log.bottom() + places.len(6.0)), size);
        if rack::pill_button(ui, places, area, "Review") {
            self.open = !self.open;
        }
    }

    /// The sheet over the page, while it is open.
    pub fn sheet(&mut self, ui: &mut egui::Ui, page: Rect) {
        if !std::mem::take(&mut self.offered) {
            self.open = false;
        }
        if !self.open {
            return;
        }
        let skips = insure::get(ui.ctx()).skip;
        let lines: Vec<(bool, String)> = self.moves.iter().map(|m| m.1.line()).filter(|l| !(skips && l.1.starts_with("You said no"))).collect();
        let wrong = lines.iter().filter(|l| !l.0).count();
        let title = match wrong {
            0 => "All by the book",
            1 => "One against the book",
            _ => "Where you went wrong",
        };
        let size = Places::long(page).len(15.0).max(12.5);
        super::super::rules_sheet::pop_up(ui, page, title, false, &mut self.open, |ui| {
            for (right, words) in &lines {
                let color = if *right { ft::ink::MINT } else { ft::ink::CORAL };
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = size * 0.7;
                    let (dot, _) = ui.allocate_exact_size(vec2(size, size * 1.3), Sense::hover());
                    ui.painter().circle_filled(dot.center(), size * 0.32, color);
                    ui.add(egui::Label::new(RichText::new(words).font(kit::text(size)).color(color)).wrap());
                });
            }
        });
    }
}
