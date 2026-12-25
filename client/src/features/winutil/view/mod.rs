//! Drawing the WinUtil page: the header, the search and the five parts, and
//! beside them what is chosen (`side.rs`; the lists are `lists.rs`). A run, or
//! the last look before one, takes the whole page.

mod lists;
mod side;

use std::sync::atomic::Ordering;

use banada_core::winutil::{self, Saved};
use banada_ui::{
    self as kit,
    pieces::{self, Glyph, Plan as Columns, Press, Size},
    sticker::Sticker,
    text,
};
use eframe::{
    egui::{self, vec2, Color32, RichText, Ui},
    emath::GuiRounding,
};

use super::{Action, Part, WinUtil};
use crate::features::{Bar, Cx};

/// Words that wrap, `units` big.
fn say(ui: &mut Ui, size: Size, words: &str, units: f32, color: Color32) -> egui::Response {
    ui.add(egui::Label::new(RichText::new(words).font(size.font(text, units)).color(color)).wrap())
}

/// The one card a plan or a run is shown in, in the middle, scrolled where it
/// is taller than the window.
fn alone(ui: &mut Ui, size: Size, most: f32, body: impl FnOnce(&mut Ui)) {
    let inside = |ui: &mut Ui| {
        let width = ui.available_width().min(size.px(most));
        let side = (ui.available_width() - width) / 2.0;
        ui.add_space(size.px(20.0).round());
        ui.horizontal_top(|ui| {
            ui.add_space(side.round());
            ui.allocate_ui_with_layout(vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(width);
                body(ui);
            });
        });
        ui.allocate_space(vec2(1.0, size.px(22.0).round()));
    };
    if size.narrow() {
        inside(ui);
    } else {
        egui::ScrollArea::vertical().id_salt("winutil-alone").auto_shrink([false, false]).show(ui, inside);
    }
}

impl WinUtil {
    pub(super) fn draw(&mut self, ui: &mut Ui, cx: &Cx, bar: Option<&mut Bar>, action: &mut Option<Action>) {
        pieces::page_roomy(ui, "winutil", |ui, size| {
            self.header(ui, size, bar, action);
            if let Some(problem) = &self.problem {
                say(ui, size, problem, 17.0, kit::pal::amber());
            }
            // Taken out while drawing: the icons need `&mut self` meanwhile.
            let Some(saved) = self.saved.take() else { return self.not_here(ui, size) };
            if self.running.is_some() {
                alone(ui, size, 860.0, |ui| self.draw_run(ui, size, cx, action));
            } else if let Some(plan) = &self.plan {
                alone(ui, size, 920.0, |ui| side::review(ui, size, plan, action));
            } else {
                self.choosing(ui, size, &saved, action);
            }
            self.saved = Some(saved);
        });
    }

    /// The bar of the PC tools, which release this is, and "Refresh".
    fn header(&mut self, ui: &mut Ui, size: Size, bar: Option<&mut Bar>, action: &mut Option<Action>) {
        pieces::top(
            ui,
            size,
            |ui| {
                if let Some(bar) = bar {
                    bar(ui, size);
                }
            },
            |ui| {
                if self.loader.is_some() && self.saved.is_some() {
                    ui.spinner();
                    pieces::muted(ui, size, "Getting WinUtil…");
                } else if let Some(saved) = &self.saved {
                    let words = format!("Release {}, checked for Banada", saved.version);
                    ui.label(RichText::new(words).font(size.font(text, 15.5)).color(kit::pal::muted()));
                }
                if Press::new("Refresh").quiet().small().icon(Glyph::Again).enabled(self.loader.is_none()).show(ui, size) {
                    *action = Some(Action::Refresh);
                }
            },
        );
    }

    /// Before the release is here: on its way, or why it isn't.
    fn not_here(&self, ui: &mut Ui, size: Size) {
        let loading = self.loader.is_some();
        pieces::middle(ui, size, "winutil-not-here", 620.0, |ui| {
            if !loading {
                pieces::nothing(ui, size, Sticker::IconWinutil, "WinUtil isn't here", "Refresh tries to get it again.");
                return;
            }
            pieces::nothing(ui, size, Sticker::IconWinutil, "Getting WinUtil…", "The first time takes a moment.");
            let width = size.px(300.0).min(ui.available_width());
            let got = self.got.load(Ordering::Relaxed) as f32 / winutil::checked().size.max(1) as f32;
            ui.vertical_centered(|ui| {
                ui.allocate_ui(vec2(width, size.px(13.0)), |ui| pieces::bar(ui, size, got, kit::accent()));
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        });
    }

    /// The search, the five parts, and the lists beside what is chosen.
    fn choosing(&mut self, ui: &mut Ui, size: Size, saved: &Saved, action: &mut Option<Action>) {
        self.controls(ui, size, action);
        let plan = Columns { usual: &[1116.0, 380.0], vast: &[1710.0, 460.0], narrow: &[&[(1, 1.0)], &[(0, 1.0)]] };
        let search = self.search.trim().to_lowercase();
        pieces::columns(ui, size, "winutil", &plan, |ui, column| {
            if column == 1 {
                self.basket(ui, size, &saved.lists, action);
                return;
            }
            // Each part keeps its own ids, so nothing carries over.
            ui.push_id(self.part as u8, |ui| {
                if !self.draw_part(ui, size, &saved.lists, &search, action) {
                    pieces::nothing(ui, size, Sticker::IconCheck, "Nothing here matches", "Try another part, or another word.");
                }
            });
        });
    }

    /// The search and the parts, on one line where both fit.
    fn controls(&mut self, ui: &mut Ui, size: Size, action: &mut Option<Action>) {
        let names = Part::ALL.map(|p| p.1);
        let chosen = Part::ALL.iter().position(|p| p.0 == self.part).unwrap_or(0);
        let id = ui.scope_id().with("winutil-parts-width");
        let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
        let (room, gap) = (ui.available_width(), size.px(24.0));
        // Not until the parts have been measured.
        let beside = last > 0.0 && room - last - gap >= size.px(210.0);
        let mut picked = None;
        let mut parts = |ui: &mut Ui| {
            let width = ui.scope(|ui| picked = pieces::choice(ui, size, &names, chosen)).response.rect.width();
            if (width - last).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(id, width));
                ui.ctx().request_discard("the parts changed width");
                ui.ctx().request_repaint();
            }
        };
        if beside {
            let at = ui.cursor().min;
            let wide = (room - last - gap).floor();
            let left = egui::Rect::from_min_size(at, vec2(wide, size.px(48.0))).round_ui();
            let mut field = ui.new_child(egui::UiBuilder::new().id_salt("winutil-search").max_rect(left));
            pieces::search(&mut field, size, &mut self.search, "Search");
            // As wide as the page, so the parts are never wrapped to measure.
            let right = egui::Rect::from_min_size(egui::pos2(at.x + room - last, at.y + size.px(3.0)), vec2(room, size.px(42.0))).round_ui();
            let mut strip = ui.new_child(egui::UiBuilder::new().id_salt("winutil-parts").max_rect(right));
            parts(&mut strip);
            ui.allocate_rect(egui::Rect::from_min_size(at, vec2(room, size.px(48.0))), egui::Sense::hover());
        } else {
            pieces::search(ui, size, &mut self.search, "Search");
            ui.add_space(size.px(8.0).round());
            parts(ui);
        }
        if let Some(i) = picked {
            *action = Some(Action::Show(Part::ALL[i].0));
        }
        ui.add_space(size.px(14.0).round());
    }
}
