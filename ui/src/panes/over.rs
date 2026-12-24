//! What stands over a page or between it and the title bar: the warn strip, the
//! one pop-up and the line that says what was done.

use std::time::{Duration, Instant};

use eframe::egui::{self, pos2, Color32, Sense, Stroke, StrokeKind};

use super::{
    bar::script_words,
    input::{button, Size},
    list::{at_right, dot, read_out, wrapped},
    style::{faint, Btn, K},
    BACK, ER, MI, TX,
};
use crate::{fit::soft, text_medium};

/// An outlined strip in `color`: what is going on, and buttons at its right
/// (give those `Btn::Line(color)`).
pub fn warn<R>(ui: &mut egui::Ui, k: K, color: Color32, words: &str, acts: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let room = ui.available_width();
    let origin = ui.cursor().min;
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(2);
    let was: egui::Vec2 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let pad = k.v(16.0, 12.0);
    let taken = if was.x > 0.0 { was.x + k.l(16.0) } else { 0.0 };
    let galley = wrapped(ui, k, text_medium, 15.0, TX, room - 2.0 * pad.x - k.l(25.0) - taken, words);
    let high = galley.size().y.max(was.y) + 2.0 * pad.y;
    let rect = egui::Rect::from_min_size(origin, egui::vec2(room, high));
    let radius = k.l(12.0);
    soft(ui.painter(), rect, radius, faint(color, 0.28), k.l(14.0), false);
    ui.painter().rect_filled(rect, radius, BACK);
    ui.painter().rect_stroke(rect, radius, Stroke::new(k.l(1.5).max(1.0), color), StrokeKind::Inside);
    dot(ui.painter(), k, pos2(rect.left() + pad.x + k.l(4.5), rect.center().y), color);
    let response = ui.interact(rect, id.with("words"), Sense::hover());
    read_out(&response, words);
    ui.painter().galley(pos2(rect.left() + pad.x + k.l(25.0), rect.center().y - galley.size().y / 2.0), galley, TX);
    let (_, out) = at_right(ui, id, rect.shrink2(pad), room * 0.6, |ui| {
        ui.spacing_mut().item_spacing = k.v(10.0, 0.0);
        acts(ui)
    });
    ui.allocate_rect(rect, Sense::hover());
    out
}

/// Set while a pop-up's inside is drawn.
pub(super) fn in_pop() -> egui::Id {
    egui::Id::unique("panes-in-pop")
}

const VEIL: Color32 = Color32::from_rgba_premultiplied(0x02, 0x05, 0x10, 0xcc);

/// The pop-up over the page, one at a time: a script title over `body` (words,
/// fields, and `acts` with the buttons). The keyboard stays in it. Returns true
/// when Esc or a click outside closes it, which cancels.
///
/// `wide`: for a list or two columns.
pub fn ask(ctx: &egui::Context, k: K, title: &str, color: Color32, wide: bool, body: impl FnOnce(&mut egui::Ui)) -> bool {
    let screen = ctx.content_rect().size();
    let width = k.l(if wide { 920.0 } else { 560.0 }).min(screen.x - 40.0);
    let frame = egui::Frame::new()
        .fill(BACK)
        .stroke(Stroke::new(k.l(2.5).max(1.0), color))
        .corner_radius(k.l(24.0))
        .inner_margin(k.l(30.0))
        .shadow(egui::Shadow { offset: [0, 0], blur: k.l(40.0).min(255.0) as u8, spread: 0, color: faint(color, 0.35) });
    // Each pop-up its own, so that one never takes the size the last one had.
    let modal = egui::Modal::new(egui::Id::unique(("panes-ask", title))).frame(frame).backdrop_color(VEIL).show(ctx, |ui| {
        let inside = width - 2.0 * k.l(30.0);
        ui.set_width(inside);
        let id = ui.unique_id();
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(egui::accesskit::Role::Dialog);
            node.set_label(title);
        });
        // Both heights: a pop-up whose body grows after it opened (a list that
        // arrives) would otherwise stay as low as it first was, and scroll.
        let high = screen.y - 40.0 - 2.0 * k.l(30.0);
        egui::ScrollArea::vertical().max_height(high).min_scrolled_height(high).show(ui, |ui| {
            // The buttons stay in view while the rest scrolls (`acts`).
            ui.data_mut(|d| d.insert_temp(in_pop(), true));
            ui.set_width(inside);
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            script_words(ui, k, 46.0, inside, false, title);
            ui.add_space(k.l(12.0));
            body(ui);
            ui.data_mut(|d| d.remove_temp::<bool>(in_pop()));
        });
    });
    modal.should_close()
}

/// How long good news at the foot stays.
const TOAST: Duration = Duration::from_millis(4200);

/// The line at the foot of the window that says what was done. Good news
/// fades; an error stays until it is dismissed or the next news replaces it.
#[derive(Default)]
pub struct Toast {
    now: Option<(String, bool, Instant)>,
}

impl Toast {
    pub fn say(&mut self, words: impl Into<String>, bad: bool) {
        self.now = Some((words.into(), bad, Instant::now()));
    }

    /// The words showing, and whether they are an error.
    pub fn showing(&self) -> Option<(&str, bool)> {
        self.now.as_ref().map(|(words, bad, _)| (words.as_str(), *bad))
    }

    /// Once a frame.
    pub fn show(&mut self, ctx: &egui::Context, k: K) {
        let Some((words, bad, since)) = &self.now else { return };
        if !bad {
            let left = TOAST.saturating_sub(since.elapsed());
            if left.is_zero() {
                self.now = None;
                return;
            }
            ctx.request_repaint_after(left);
        }
        let color = if *bad { ER } else { MI };
        let screen = ctx.content_rect();
        let mut dismissed = false;
        egui::Area::new(egui::Id::unique("panes-toast"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(screen.center().x, screen.bottom() - k.l(28.0)))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(BACK)
                    .stroke(Stroke::new(k.l(1.5).max(1.0), color))
                    .corner_radius(k.l(12.0))
                    .inner_margin(k.v(20.0, 12.0))
                    .shadow(egui::Shadow { offset: [0, 0], blur: k.l(20.0) as u8, spread: 0, color: faint(color, 0.33) })
                    .show(ui, |ui| {
                        let most = (screen.width() * 0.9 - k.l(40.0)).min(k.l(900.0));
                        let room = if *bad { most - k.l(70.0) } else { most };
                        let galley = wrapped(ui, k, text_medium, 15.0, color, room, words);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = k.v(16.0, 0.0);
                            let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
                            read_out(&response, words);
                            ui.painter().galley(rect.min, galley, color);
                            if *bad {
                                let ok = button(ui, k, Btn::Line(ER), Size::Usual, "OK", "Dismiss the message");
                                dismissed = ok.clicked();
                            }
                        });
                    });
            });
        if dismissed {
            self.now = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_stays_and_good_news_fades() {
        let ctx = egui::Context::default();
        let long_ago = Instant::now().checked_sub(TOAST * 3).unwrap_or_else(Instant::now);
        let mut toast = Toast::default();
        for (bad, stays) in [(true, true), (false, false)] {
            toast.say("Something happened.", bad);
            toast.now = Some(("Something happened.".to_owned(), bad, long_ago));
            ctx.run_ui(Default::default(), |ui| toast.show(ui.ctx(), K(1.0))).textures_delta.clear();
            assert_eq!(toast.showing().is_some(), stays);
        }
        // The next news replaces an error.
        toast.say("It failed.", true);
        toast.say("Saved.", false);
        assert_eq!(toast.showing(), Some(("Saved.", false)));
    }
}
