//! Mr. Walrus at his book: the next page's two bars, its key, and the stamp.

use banada_ui::{
    fit::Fit,
    self as kit, igloo_art, mono_bold, text_medium,
};
use eframe::egui::{self, emath::Rot2, pos2, vec2, Align, Rect, Sense, Shape, Stroke};

use super::{
    deals::{Buy, View},
    moments::{Moment, Moments},
    parts::{self, Price},
    tips,
    village::Air,
    words, Press,
};
use crate::games::bricks::{self as rules, PAGES};

/// What he is doing, and since when.
#[derive(Default)]
pub(super) struct Book {
    doing: Option<(&'static str, f64)>,
}

impl Book {
    /// He plays one of his moves once.
    pub fn play(&mut self, clip: &'static str, now: f64) {
        self.doing = Some((clip, now));
    }

    fn paint(&mut self, ui: &egui::Ui, fit: Fit, foot: egui::Pos2, view: &View) {
        let lasts = |clip| match clip {
            "nod" => 2.3,
            _ => 1.5,
        };
        if self.doing.is_some_and(|(clip, since)| view.time - since > lasts(clip)) {
            self.doing = None;
        }
        let (clip, t) = self.doing.map_or(("idle", view.time), |(clip, since)| (clip, view.time - since));
        let moves = view.moves && kit::smooth::watched(ui.ctx());
        let at = fit.pos(foot.x, foot.y);
        igloo_art::paint_walrus_move(ui.painter(), at, fit.len(4.4), 0.0, clip, if moves { t } else { 0.0 }, moves);
        if moves {
            kit::smooth::next(ui.ctx());
        }
    }
}

const LAST: &str = "\u{201c}There\u{2019}s nothing left for me to add. The village keeps itself now. Here. It\u{2019}s yours.\u{201d}";

/// From `at` (units) down, `w` wide. Returns where it ends.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(ui: &mut egui::Ui, fit: Fit, at: egui::Pos2, w: f32, air: &Air, view: &View, moments: &Moments, book: &mut Book, out: &mut Vec<Press>) -> f32 {
    let save = &view.save;
    let pages = save.bricks.pages.min(PAGES);
    let full = pages >= PAGES;
    let x = at.x;
    let top = at.y + air.between(8.0, 24.0);
    book.paint(ui, fit, pos2(x + 62.0, top + 113.0), view);
    let title = if full { "The book is full" } else { "Doubles everything" };
    let under = match () {
        _ if full => format!("{PAGES} pages signed"),
        _ if pages > 0 => format!("Page {}", pages + 1),
        _ => "Mr. Walrus\u{2019}s book".to_owned(),
    };
    fit.words(ui.painter(), x + 120.0, top + 46.0, Align::Min, text_medium, 20.0, 0.0, kit::pal::warm_white(), w - 120.0, title);
    fit.words(ui.painter(), x + 120.0, top + 74.5, Align::Min, text_medium, 15.0, 0.0, kit::pal::text_body(), w - 120.0, &under);
    let head = ui.interact(fit.rect(x, top, w, 119.0), ui.scope_id().with("book"), Sense::hover());
    tips::book(head, save);

    let low = top + 127.0;
    if full {
        fit.two_lines(ui.painter(), x, low + 10.0, Align::Min, kit::walrus::font, 15.0, kit::walrus::ink(), w, LAST);
    } else {
        bars(ui, fit, pos2(x, low), w - 176.0, view);
        key(ui, fit, Rect::from_min_size(pos2(x + w - 156.0, low + 1.5), vec2(156.0, 60.0)), view, moments, out);
    }
    if let Some(t) = moments.of(Moment::Stamp) {
        stamp(ui, fit, pos2(x + 55.0, top + 34.0), t);
    }
    low + 63.0 + air.between(18.0, 32.0)
}

fn bars(ui: &mut egui::Ui, fit: Fit, at: egui::Pos2, w: f32, view: &View) {
    let save = &view.save;
    let price = rules::page_price(&save.bricks);
    let left = view.work_left();
    // The page's whole wait is what was worked plus what is left of it.
    let worked = save.bricks.read_ms as f64 / 60_000.0;
    let work = if left > 0.0 { (worked / (worked + left)) as f32 } else { 1.0 };
    let paid = save.shells.ratio(price).min(1.0);
    let rows = [
        ("Crew\u{2019}s work", if left > 0.0 { words::wait(left) } else { "done".to_owned() }, work),
        ("Shells", format!("{}%", (paid * 100.0) as u32), paid),
    ];
    for (i, (name, said, full)) in rows.into_iter().enumerate() {
        let y = at.y + 7.0 + 37.0 * i as f32;
        fit.words(ui.painter(), at.x, y, Align::Min, text_medium, 14.0, 0.0, kit::pal::text_body(), w * 0.55, name);
        fit.words(ui.painter(), at.x + w, y, Align::Max, mono_bold, 14.0, 0.0, kit::pal::text(), w * 0.45, &said);
        parts::thin(ui.painter(), fit, at.x, y + 14.0, w, full, kit::pal::violet());
    }
}

fn key(ui: &mut egui::Ui, fit: Fit, rect: Rect, view: &View, moments: &Moments, out: &mut Vec<Press>) {
    let Some(deal) = view.deal(Buy::Page) else { return };
    let price = Price {
        name: "Buy Mr. Walrus's upgrade",
        face: &deal.face,
        shell: deal.shell,
        under: deal.under.as_deref(),
        letter: Buy::Page.letter(),
        color: kit::pal::violet(),
        can: deal.can,
        lit: view.lit() == Some(Buy::Page),
        shake: moments.of(Moment::Shake(Buy::Page)),
    };
    if price.show(ui, fit, rect) {
        out.push(Press::Buy(Buy::Page));
    }
}

/// "×2" comes down on the book, stays a moment and fades.
fn stamp(ui: &egui::Ui, fit: Fit, middle: egui::Pos2, t: f32) {
    let alpha = (t / 0.14).min((1.0 - t) / 0.25).clamp(0.0, 1.0);
    let size = fit.size(40.0) * (1.0 + 1.4 * (1.0 - t / 0.14).max(0.0));
    let ink = kit::pal::mint().gamma_multiply(alpha);
    let galley = ui.painter().layout_no_wrap("\u{d7}2".to_owned(), mono_bold(size), ink);
    let centre = fit.pos(middle.x, middle.y);
    let turn = Rot2::from_angle(-12.0_f32.to_radians());
    let half = galley.size() / 2.0 + fit.vec(9.0, 5.0);
    let corners = [vec2(-half.x, -half.y), vec2(half.x, -half.y), half, vec2(-half.x, half.y)].map(|c| centre + turn * c);
    ui.painter().add(Shape::convex_polygon(corners.to_vec(), kit::look().ground.gamma_multiply(0.8 * alpha), Stroke::new(fit.len(4.0), ink)));
    let from = centre + turn * (-galley.size() / 2.0);
    ui.painter().add(egui::epaint::TextShape::new(from, galley, ink).with_angle(-12.0_f32.to_radians()));
}
