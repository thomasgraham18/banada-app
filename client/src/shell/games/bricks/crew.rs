//! The crew: how many a press hires, and a row for each kind.

use banada_ui::{
    self as kit,
    fit::{Fit, LEAST_TEXT},
    mono_bold,
    sprite::Pose,
    text_medium,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::{
    art::Art,
    deals::{Buy, Many, View},
    layout::Layout,
    moments::{Moment, Moments},
    parts::{self, Price},
    tips, words, Press,
};
use crate::games::bricks::{self as rules, Crew};

/// Each kind's colour: its key, its bar and the bricks it slides in.
pub(super) fn color(crew: Crew) -> Color32 {
    match crew {
        Crew::Snowman => kit::pal::cyan(),
        Crew::Lemmings => kit::pal::mint(),
        Crew::Sled => kit::pal::amber(),
        Crew::Saw => kit::pal::run(),
        Crew::Walrus => kit::pal::violet(),
        Crew::Kiln => kit::pal::coral(),
    }
}

/// 1, 10, Double, Max in a box of `rect` (units); `wide`: they share its width.
fn choice(ui: &mut egui::Ui, fit: Fit, rect: Rect, many: Many, wide: bool, out: &mut Vec<Press>) {
    let font = fit.font(mono_bold, 13.0);
    let galleys = Many::ALL.map(|m| ui.painter().layout_job(kit::spaced_job(m.label(), font.clone(), Color32::PLACEHOLDER, 0.04)));
    let each = galleys.each_ref().map(|g| g.size().x + fit.len(24.0));
    let inner = fit.len(3.0);
    let right = fit.pos(rect.right(), rect.top());
    let total = if wide { fit.len(rect.width()) } else { each.iter().sum::<f32>() + 2.0 * inner };
    let frame = Rect::from_min_size(pos2(right.x - total, right.y), vec2(total, fit.len(rect.height())));
    ui.painter().rect_stroke(frame, fit.len(11.0), Stroke::new(1.0, kit::look().line), StrokeKind::Inside);
    let mut x = frame.left() + inner;
    for ((m, galley), own) in Many::ALL.into_iter().zip(galleys).zip(each) {
        let width = if wide { (total - 2.0 * inner) / 4.0 } else { own };
        let side = Rect::from_min_size(pos2(x, frame.top() + inner), vec2(width, frame.height() - 2.0 * inner));
        x += width;
        let response = ui.interact(side, ui.scope_id().with(("many", m.label())), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, m == many, m.label()));
        let color = match () {
            _ if m == many => kit::accent(),
            _ if response.hovered() => kit::pal::warm_white(),
            _ => kit::pal::text_body(),
        };
        if m == many {
            ui.painter().rect_filled(side, fit.len(8.0), parts::chosen());
        }
        ui.painter().galley_with_override_text_color(side.center() - galley.size() / 2.0, galley, color);
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            out.push(Press::Many(m));
        }
    }
    let all = ui.interact(frame, ui.scope_id().with("many"), Sense::hover());
    tips::show(all, "How many to hire".to_owned(), "Double fills the bar: that kind then earns twice as much. Q switches.".to_owned(), Vec::new());
}

/// How tall a row is, in units.
fn row_height(column: Rect) -> f32 {
    ((column.height() - 44.0) / 6.0).clamp(78.0, 124.0)
}

/// The middle of a kind's key, in points.
pub(super) fn key_middle(lay: &Layout, crew: Crew) -> egui::Pos2 {
    let col = lay.crew;
    let row = row_height(col);
    lay.fit.pos(col.right() - 68.0, col.top() + 44.0 + row * (crew as usize as f32 + 0.5))
}

/// Hunter's paw, beside what he would hire.
fn paw(painter: &egui::Painter, rect: Rect) {
    let (c, r) = (rect.center(), rect.width() / 2.0);
    let color = kit::pal::amber();
    painter.add(egui::Shape::ellipse_filled(c + vec2(0.0, 0.38 * r), vec2(0.52, 0.42) * r, color));
    for (x, y) in [(-0.72, -0.05), (-0.27, -0.5), (0.27, -0.5), (0.72, -0.05)] {
        painter.add(egui::Shape::ellipse_filled(c + vec2(x, y) * r, vec2(0.19, 0.26) * r, color));
    }
}

/// The head of the column and the six rows in `lay.crew`.
pub(super) fn show(ui: &mut egui::Ui, lay: &Layout, view: &View, moments: &Moments, out: &mut Vec<Press>) {
    let fit = lay.fit;
    let col = lay.crew;
    let (x, y, w) = (col.left(), col.top(), col.width());
    if lay.both() {
        parts::label(ui.painter(), fit, x, y + 18.0, Align::Min, kit::accent(), "Crew");
    }
    choice(ui, fit, Rect::from_min_size(pos2(x, y), vec2(w, 36.0)), view.many, !lay.both(), out);
    let row = row_height(col);
    let hunter = view.hunters();
    for (i, crew) in Crew::ALL.into_iter().enumerate() {
        if !rules::crew_shows(&view.save, crew) {
            continue;
        }
        let top = y + 44.0 + row * i as f32;
        if i > 0 {
            parts::rule(ui.painter(), fit, x, x + w, top);
        }
        one(ui, fit, pos2(x, top + row / 2.0), w, view, moments, crew, out);
        if hunter == Some(crew) {
            let seat = fit.rect(x + w - 172.0, top + row / 2.0 - 13.0, 24.0, 24.0);
            paw(ui.painter(), seat);
            let tip = ui.interact(seat, ui.scope_id().with("hunter"), Sense::hover());
            tips::show(tip, "Hunter\u{2019}s pick".to_owned(), "Pays for itself fastest.".to_owned(), Vec::new());
        }
    }
}

/// One kind's row, its middle at `at` (units) from the column's left.
#[allow(clippy::too_many_arguments)]
fn one(ui: &mut egui::Ui, fit: Fit, at: egui::Pos2, w: f32, view: &View, moments: &Moments, crew: Crew, out: &mut Vec<Press>) {
    let (x, cy) = (at.x, at.y);
    let save = &view.save;
    let n = save.bricks.count(crew);
    let (k, _) = view.many.batch(save, crew);

    let hop = moments.of(Moment::Hop(Buy::Hire(crew))).map_or(0.0, |t| (t * std::f32::consts::PI).sin());
    let picture = fit.rect(x, cy - 28.0 - 10.0 * hop, 56.0, 56.0);
    Art::of_crew(crew).paint(ui.painter(), picture, Pose::default());

    let mid = x + 68.0;
    let room = w - 68.0 - 136.0 - 12.0;
    let flash = moments.of(Moment::Double(crew)).map_or(0.0, |t| (t * std::f32::consts::PI).sin() * 0.6);
    let lit = |c: Color32| c.lerp_to_gamma(Color32::WHITE, flash);
    let name = fit.words(ui.painter(), mid, cy - 20.5, Align::Min, text_medium, 17.0, 0.0, lit(kit::pal::warm_white()), room - 40.0, crew.label());
    if n > 0 {
        let painter = ui.painter();
        let galley = kit::fit::line(painter, fit.len(40.0).max(36.0), LEAST_TEXT, fit.font(mono_bold, 16.0), 0.0, lit(kit::accent()), &banada_core::shells::Shells::from(n).words());
        painter.galley(pos2(name.right() + fit.len(7.0), name.center().y - galley.size().y / 2.0), galley, kit::accent());
    }
    // "adds 1,344 a min", the number standing out of the words.
    let gain = words::brief(rules::gain_of(save, crew, k, view.visitors));
    let muted = kit::pal::muted();
    let mut line = fit.words(ui.painter(), mid, cy + 5.5, Align::Min, text_medium, 14.0, 0.0, muted, room, "adds");
    let after = |line: Rect| (line.right() - fit.origin.x) / fit.k + 6.0;
    line = fit.words(ui.painter(), after(line), cy + 5.5, Align::Min, mono_bold, 15.0, 0.0, lit(kit::pal::mint()), room - 68.0, &gain);
    fit.words(ui.painter(), after(line), cy + 5.5, Align::Min, text_medium, 14.0, 0.0, muted, 0.0, "a min");

    let next = n.saturating_add(rules::to_next_doubling(&save.bricks, crew));
    let last = match n {
        0..25 => 0,
        25..50 => 25,
        50..100 => 50,
        _ => n / 100 * 100,
    };
    let full = (n - last) as f32 / (next - last).max(1) as f32;
    parts::thin(ui.painter(), fit, mid, cy + 26.0, room, full, color(crew));

    let tip = ui.interact(fit.rect(x, cy - 31.0, 68.0 + room, 62.0), ui.scope_id().with(("crew", crew.label())), Sense::hover());
    tips::crew(tip, save, crew, view.visitors, view.flurry);

    let buy = Buy::Hire(crew);
    let Some(deal) = view.deal(buy) else { return };
    let price = Price {
        name: &format!("Hire {k} {}", crew.label()),
        face: &deal.face,
        shell: deal.shell,
        under: deal.under.as_deref(),
        letter: buy.letter(),
        color: color(crew),
        can: deal.can,
        lit: false,
        shake: moments.of(Moment::Shake(buy)),
    };
    if price.show(ui, fit, Rect::from_min_size(pos2(x + w - 136.0, cy - 27.0), vec2(136.0, 54.0))) {
        out.push(Press::Buy(buy));
    }
}
