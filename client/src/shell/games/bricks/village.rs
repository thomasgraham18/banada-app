//! The village's column: what is built next, Mr. Walrus's book, the tools and
//! the day's bonus; and the tabs where it shares its place with the crew.

use banada_ui::{
    self as kit,
    fit::Fit,
    mono_bold,
    sprite::Pose,
    sticker::Sticker,
    text_medium,
};
use eframe::egui::{self, lerp, pos2, vec2, Align, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::{
    art::Art,
    deals::{Buy, View},
    layout::Layout,
    moments::{Moment, Moments},
    parts::{self, Price},
    tips, walrus, words, Press, Tab,
};
use crate::games::{
    bricks::{self as rules, Landmark, Tool},
    economy,
};

/// How far the column is opened up, from a low one to a high one.
pub(super) struct Air(f32);

impl Air {
    fn of(height: f32) -> Air {
        Air(((height - 540.0) / 220.0).clamp(0.0, 1.6))
    }

    pub fn between(&self, low: f32, high: f32) -> f32 {
        lerp(low..=high, self.0)
    }
}

/// Crew or Village, where they share a place. `ready`: something in the
/// village can be had.
pub(super) fn tabs(ui: &mut egui::Ui, lay: &Layout, chosen: Tab, ready: bool, out: &mut Vec<Press>) {
    let Some(rect) = lay.tabs else { return };
    let fit = lay.fit;
    let frame = lay.points(rect);
    ui.painter().rect_stroke(frame, fit.len(13.0), Stroke::new(1.0, kit::look().line), StrokeKind::Inside);
    let inner = frame.shrink(fit.len(4.0));
    let gap = fit.len(6.0);
    let wide = (inner.width() - gap) / 2.0;
    for (i, (tab, name)) in [(Tab::Crew, "Crew"), (Tab::Village, "Village")].into_iter().enumerate() {
        let side = Rect::from_min_size(pos2(inner.left() + i as f32 * (wide + gap), inner.top()), vec2(wide, inner.height()));
        let response = ui.interact(side, ui.scope_id().with(("brick-tab", name)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, tab == chosen, name));
        let on = tab == chosen;
        if on {
            ui.painter().rect_filled(side, fit.len(9.0), parts::chosen());
        }
        let color = if on { kit::accent() } else { kit::pal::text_body() };
        let galley = ui.painter().layout_job(kit::spaced_job(&name.to_uppercase(), fit.font(mono_bold, 14.0), color, 0.08));
        let dot = tab == Tab::Village && ready;
        let extra = if dot { fit.len(16.0) } else { 0.0 };
        let at = side.center() - (galley.size() + vec2(extra, 0.0)) / 2.0;
        let end = at.x + galley.size().x;
        ui.painter().galley(at, galley, color);
        if dot {
            ui.painter().circle_filled(pos2(end + fit.len(12.0), side.center().y), fit.len(4.0), kit::pal::mint());
        }
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            out.push(Press::Tab(tab));
        }
    }
}

/// The column in `lay.village`. Returns where the day's bonus stands, for the
/// number that floats from it.
pub(super) fn show(ui: &mut egui::Ui, lay: &Layout, view: &View, moments: &Moments, book: &mut walrus::Book, out: &mut Vec<Press>) -> Rect {
    let fit = lay.fit;
    let col = lay.village;
    let (x, w) = (col.left(), col.width());
    let air = Air::of(col.height());
    let mut y = col.top();
    if lay.both() {
        parts::label(ui.painter(), fit, x, y + 18.0, Align::Min, kit::accent(), "Build next");
        let all = Landmark::ALL.into_iter().filter(|l| l.opens_in() <= view.save.bricks.night()).count();
        let built = format!("{} of {all} built", view.save.bricks.standing());
        parts::label(ui.painter(), fit, x + w, y + 18.0, Align::Max, kit::pal::muted(), &built);
        y += 36.0;
    }
    let tall = air.between(100.0, 136.0);
    next(ui, fit, Rect::from_min_size(pos2(x, y), vec2(w, tall)), view, moments, out);
    y += tall;
    parts::rule(ui.painter(), fit, x, x + w, y);
    y = walrus::show(ui, fit, pos2(x, y), w, &air, view, moments, book, out);
    parts::rule(ui.painter(), fit, x, x + w, y);
    y += air.between(0.0, 8.0);
    let row = air.between(68.0, 86.0);
    for (i, tool) in Tool::ALL.into_iter().enumerate() {
        if i > 0 {
            parts::rule(ui.painter(), fit, x, x + w, y);
        }
        one_tool(ui, fit, pos2(x, y + row / 2.0), w, view, moments, tool, out);
        y += row;
    }
    y += air.between(0.0, 8.0);
    parts::rule(ui.painter(), fit, x, x + w, y);
    y += air.between(8.0, 22.0);
    daily(ui, fit, Rect::from_min_size(pos2(x, y), vec2(w, 34.0)), view)
}

/// The next landmark, or the new Winter once the tower stands.
fn next(ui: &mut egui::Ui, fit: Fit, rect: Rect, view: &View, moments: &Moments, out: &mut Vec<Press>) {
    let (x, w, cy) = (rect.left(), rect.width(), rect.center().y);
    let save = &view.save.bricks;
    let landmark = rules::next(save, view.friends).map(|(l, _)| l);
    let thaw = view.thaws();
    let (art, name, under) = if thaw {
        let keep = format!("Keep +{}% for good", rules::STAR_PERCENT * u64::from(save.standing()));
        (Art::Sticker(Sticker::SnowGlobe), "A new Winter", keep)
    } else {
        let Some(landmark) = landmark else {
            fit.words(ui.painter(), x, cy, Align::Min, text_medium, 15.0, 0.0, kit::pal::muted(), w, "Everything is built.");
            return;
        };
        // A guest igloo after the first brings its friend, not another share.
        let another = landmark == Landmark::Guests && !save.guests.is_empty();
        let under = if another { format!("Earns {}% more while they\u{2019}re in Banada", rules::VISITOR_PERCENT) } else { format!("Earns {}% more", rules::STAR_PERCENT) };
        (Art::of_landmark(landmark), landmark.label(), under)
    };
    let side = 92.0_f32.min(rect.height() - 4.0);
    art.paint(ui.painter(), fit.rect(x, cy - side / 2.0, side, side), Pose::default());
    let room = w - 108.0 - 156.0 - 16.0;
    // A long line goes on to a second one, and the pair moves up to stay level.
    let up = fit.second_line(ui.painter(), text_medium, 15.0, room, &under) / 2.0;
    fit.words(ui.painter(), x + 108.0, cy - 13.0 - up, Align::Min, text_medium, 21.0, 0.0, kit::pal::warm_white(), room, name);
    fit.two_lines(ui.painter(), x + 108.0, cy + 15.0 - up, Align::Min, text_medium, 15.0, kit::pal::mint(), room, &under);

    let Some(deal) = view.deal(Buy::Build) else { return };
    let spoken = match landmark {
        _ if thaw => "The Thaw".to_owned(),
        Some(l) => format!("Build {}", l.label()),
        None => return,
    };
    let price = Price {
        name: &spoken,
        face: &deal.face,
        shell: deal.shell,
        under: deal.under.as_deref(),
        letter: Buy::Build.letter(),
        color: kit::pal::mint(),
        can: deal.can,
        lit: view.lit() == Some(Buy::Build),
        shake: moments.of(Moment::Shake(Buy::Build)),
    };
    if price.show(ui, fit, Rect::from_min_size(pos2(x + w - 156.0, cy - 30.0), vec2(156.0, 60.0))) {
        out.push(Press::Buy(Buy::Build));
    }
}

#[allow(clippy::too_many_arguments)]
fn one_tool(ui: &mut egui::Ui, fit: Fit, at: egui::Pos2, w: f32, view: &View, moments: &Moments, tool: Tool, out: &mut Vec<Press>) {
    let (x, cy) = (at.x, at.y);
    let save = &view.save;
    let level = save.bricks.level(tool);
    let best = rules::tool_price(save, tool).is_none();
    let mut after = save.clone();
    after.bricks.tools[tool as usize] = (level + 1).min(rules::TOOL_LEVELS);
    let (now, then, of) = match tool {
        Tool::Mittens => {
            let cut = |s| format!("+{}", rules::tap_power(s, view.stage).short());
            (cut(save), cut(&after), "a tap")
        }
        Tool::IcePick => {
            let lasts = |b| format!("{} s", rules::flurry_ms(b) / 1000);
            (lasts(&save.bricks), lasts(&after.bricks), "a flurry")
        }
    };
    let buy = Buy::Tool(tool);
    let hop = moments.of(Moment::Hop(buy)).map_or(0.0, |t| (t * std::f32::consts::PI).sin());
    Art::of_tool(tool).paint(ui.painter(), fit.rect(x, cy - 28.0 - 10.0 * hop, 56.0, 56.0), Pose::default());
    let mid = x + 68.0;
    let room = w - 68.0 - 136.0 - 12.0;
    fit.words(ui.painter(), mid, cy - 13.0, Align::Min, text_medium, 17.0, 0.0, kit::pal::warm_white(), room, tool.label());
    let gain = if best { now } else { format!("{now} \u{203a} {then}") };
    let line = fit.words(ui.painter(), mid, cy + 13.0, Align::Min, mono_bold, 15.0, 0.0, kit::pal::mint(), room - 56.0, &gain);
    let after_gain = (line.right() - fit.origin.x) / fit.k;
    fit.words(ui.painter(), after_gain, cy + 13.0, Align::Min, text_medium, 14.0, 0.0, kit::pal::muted(), 0.0, &format!(" {of}"));
    let tip = ui.interact(fit.rect(x, cy - 28.0, 68.0 + room, 56.0), ui.scope_id().with(("tool", tool.label())), Sense::hover());
    tips::tool(tip, save, tool);

    let Some(deal) = view.deal(buy) else { return };
    let price = Price {
        name: &format!("Buy {}", tool.label()),
        face: &deal.face,
        shell: deal.shell,
        under: deal.under.as_deref(),
        letter: buy.letter(),
        color: kit::pal::amber(),
        can: deal.can,
        lit: false,
        shake: moments.of(Moment::Shake(buy)),
    };
    if price.show(ui, fit, Rect::from_min_size(pos2(x + w - 136.0, cy - 25.0), vec2(136.0, 50.0))) {
        out.push(Press::Buy(buy));
    }
}

/// The day's bonus, which fills by itself as the village works.
fn daily(ui: &mut egui::Ui, fit: Fit, rect: Rect, view: &View) -> Rect {
    let (x, w, cy) = (rect.left(), rect.width(), rect.center().y);
    let save = &view.save;
    let (_, part) = rules::order(save);
    let paid = save.today.brick_order;
    let bonus = economy::worth(save, economy::BRICKS_ORDER_MINUTES, economy::BRICKS_ORDER);
    let said = match rules::order_left(save, view.visitors) {
        _ if paid => "All paid".to_owned(),
        Some(minutes) => format!("+{} in {}", bonus.short(), words::wait(minutes as f64)),
        None => format!("+{}", bonus.short()),
    };
    let label = parts::label(ui.painter(), fit, x, cy, Align::Min, kit::accent(), "Daily bonus");
    let right = fit.words(ui.painter(), x + w, cy, Align::Max, mono_bold, 15.0, 0.0, kit::pal::amber(), w * 0.5, &said);
    let from = (label.right() - fit.origin.x) / fit.k + 14.0;
    let to = (right.left() - fit.origin.x) / fit.k - 14.0;
    parts::thin(ui.painter(), fit, from, cy - 2.5, to - from, if paid { 1.0 } else { part }, kit::pal::amber());
    let area = fit.rect(x, rect.top(), w, rect.height());
    let tip = ui.interact(area, ui.scope_id().with("daily"), Sense::hover());
    let left = if paid { "It has been paid today." } else { "Fills by itself, once a day." };
    tips::show(tip, "Daily bonus".to_owned(), left.to_owned(), Vec::new());
    area
}

