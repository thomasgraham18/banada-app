//! Spring: the cube melts from the top and the village goes dark, over about
//! seven seconds. A click or a key skips it.

use banada_ui::{self as kit, script};
use eframe::egui::{self, pos2, Rect, Sense};

use super::{
    layout::{self, Arr, Layout},
    Bricks, Showing,
};
use crate::services::brick_sounds::{self as sounds, Cue};

const LINES: [&str; 3] = ["Spring comes to the village.", "Drip. Drop. The crew takes off its scarves.", "Only the good parts stay."];
/// Each line stays this long, and has this many drips, in seconds.
const LINE: f64 = 2.3;
const DRIPS: u32 = 6;
const DRIP: f64 = 0.3;

impl Bricks {
    /// The words over the ice and the drips under them. Drawn last: the whole
    /// page is a way to skip it.
    pub(super) fn spring(&mut self, ui: &mut egui::Ui, lay: &Layout, page: Rect, time: f64, moves: bool) {
        let Showing::Spring { since, drips } = self.showing else { return };
        let since = since.unwrap_or(time);
        let passed = time - since;
        let mut done = drips;
        let all = DRIPS * LINES.len() as u32;
        while done < all && passed >= f64::from(done / DRIPS) * LINE + f64::from(done % DRIPS) * DRIP {
            sounds::play(Cue::Drip((done % DRIPS) as u8));
            done += 1;
        }
        // Every frame: the ice is whole again as soon as nobody says so.
        self.ice.thaw(done as f32 / all as f32);
        self.showing = Showing::Spring { since: Some(since), drips: done };

        let skip = ui.interact(page, ui.scope_id().with("spring"), Sense::click());
        skip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Skip"));
        let key = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, repeat: false, .. })));
        if skip.clicked() || key || passed >= LINE * LINES.len() as f64 {
            self.ice.thaw(1.0);
            self.showing = Showing::Memory;
            ui.ctx().request_repaint();
            return;
        }
        let at = ((passed / LINE) as usize).min(LINES.len() - 1);
        let fit = lay.fit;
        let area = lay.points(lay.stage);
        let crown = layout::arch_top(area.size(), fit.len(82.0), fit.k);
        let size = if lay.arr == Arr::Mid { 30.0 } else { 36.0 };
        let shown = if moves { ((passed % LINE) / 0.7).min(1.0) as f32 } else { 1.0 };
        let mut job = kit::spaced_job(LINES[at], script(fit.size(size)), kit::pal::warm_white().gamma_multiply(shown), 0.0);
        (job.wrap.max_width, job.wrap.max_rows) = (page.width().min(fit.len(900.0)) - fit.len(40.0), 3);
        job.halign = egui::Align::Center;
        let galley = ui.painter().layout_job(job);
        // A second line goes above the first's place, never into the arch.
        let top = (area.top() + crown - fit.len(26.0) - galley.size().y).max(page.top() + fit.len(12.0));
        let half = galley.size().x / 2.0;
        let x = area.center().x.clamp(page.left() + half, (page.right() - half).max(page.left() + half));
        ui.painter().galley(pos2(x, top), galley, kit::pal::warm_white());
        ui.ctx().request_repaint();
    }
}
