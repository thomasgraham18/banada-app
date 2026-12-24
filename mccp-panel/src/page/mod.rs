//! Banada Admin's Server page, in the drawing's look. Banada Panel keeps the
//! page in `lib.rs`; what the two show and do is the same code.
//!
//! So far only the line at the top is new: the tabs, how the server stands and
//! the folder's actions. The status bar and the tabs under it are the old
//! ones, to be rebuilt here.

use banada_ui::{
    fit, neon,
    panes::{self, Btn, Page},
};
use eframe::egui::{self, Margin, RichText};

use crate::{act, look_at, start_question, status_panel, tab_body, create, ConfigTarget, Do, McServerUi, Settings, Tab};

impl McServerUi {
    /// Draw the page in the rest of the window.
    pub fn draw_page(&mut self, ui: &mut egui::Ui, s: &mut Settings, target: Option<&mut dyn ConfigTarget>) {
        self.egui = ui.ctx().clone();
        draw(self, ui, s, target);
    }
}

fn draw(page: &mut McServerUi, ui: &mut egui::Ui, s: &mut Settings, target: Option<&mut dyn ConfigTarget>) {
    let folder = look_at(page, s);
    let loading = page.loading.is_some();
    let mut todo = None;
    let mut anyway = None;
    let ctx = ui.ctx().clone();
    let area = ui.available_rect_before_wrap();
    let boost = neon::boost(ctx.content_rect().width() * ctx.zoom_factor());
    let p = Page::new(area, fit::unzoomed(&ctx, area.size()), boost);
    let k = p.k;
    let (side, top) = p.margins();
    let margin = Margin { left: side as i8, right: side as i8, top: top as i8, bottom: 12 };
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(panes::BACK).inner_margin(margin))
        .show(ui, |ui| {
            top_line(ui, p, page, folder.is_some(), &mut todo);
            if let Some((text, is_error)) = &page.message {
                let color = if *is_error { panes::ER } else { panes::TX };
                ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
                ui.add_space(12.0);
            }
            if page.create.is_some() {
                create::draw(ui, page, s);
                return;
            }
            let Some(folder) = &folder else {
                panes::fade(
                    ui,
                    k,
                    "No server yet. Make a new one, or choose the folder your Minecraft server already runs from \
                     (the one with its server jar or run.bat).",
                );
                return;
            };
            if loading && page.scan.is_none() {
                panes::loading(ui, k, "Reading the server folder\u{2026}");
                return;
            }
            if let Some(e) = page.scan.as_ref().and_then(|scan| scan.info.as_ref().err()) {
                let words = format!("Couldn't read this folder: {e}");
                panes::fade(ui, k, &folder.display().to_string());
                panes::say(ui, k, 15.0, panes::ER, &words);
                return;
            }
            if let Some(d) = status_panel(ui, page) {
                todo = Some(d);
            }
            ui.add_space(neon::section_gap().min(18.0));
            anyway = start_question(ui, page);
            if let Some(d) = tab_body(ui, page, s, folder, loading, target) {
                todo = Some(d);
            }
        });
    act(page, s, todo, anyway);
}

/// The tabs, with the folder's actions at the right.
fn top_line(ui: &mut egui::Ui, p: Page, page: &mut McServerUi, has_folder: bool, todo: &mut Option<Do>) {
    let k = p.k;
    let labels = Tab::ALL.map(Tab::label);
    let chosen = Tab::ALL.iter().position(|t| *t == page.tab).unwrap_or(0);
    let (alive, many, loading, creating) = (page.alive(), page.many, page.loading.is_some(), page.create.is_some());
    let mut picked = None;
    panes::bar(
        ui,
        p,
        |ui| {
            if has_folder && !creating {
                picked = panes::seg(ui, k, &labels, chosen);
            }
        },
        |ui| {
            if creating {
                return;
            }
            let button = |ui: &mut egui::Ui, on: bool, look: Btn, words: &str| {
                ui.add_enabled_ui(on, |ui| panes::btn(ui, k, look, words).clicked()).inner
            };
            if !has_folder {
                if button(ui, true, Btn::Line(panes::CO), "Choose server folder\u{2026}") {
                    *todo = Some(Do::Choose);
                }
                if button(ui, true, Btn::Quiet, "New server\u{2026}") {
                    *todo = Some(Do::NewServer);
                }
                return;
            }
            if !many && button(ui, !alive, Btn::Quiet, "New server\u{2026}") {
                *todo = Some(Do::NewServer);
            }
            if button(ui, !alive, Btn::Quiet, "Change folder\u{2026}") {
                *todo = Some(Do::Choose);
            }
            if button(ui, !loading, Btn::Quiet, "Refresh") {
                *todo = Some(Do::Refresh);
            }
        },
    );
    if let Some(i) = picked {
        page.tab = Tab::ALL[i];
    }
}
