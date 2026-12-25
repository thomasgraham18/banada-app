//! Beside the thing: its name, its words, what can be picked, and one button
//! that keeps its place.

use std::sync::Arc;

use banada_ui::{pieces, tip::Tip as _};
use eframe::egui::{text::LayoutJob, Align, FontId, Galley, StrokeKind};

use super::{
    told::{Act, Deed, More, Told},
    *,
};
use crate::shell::games::full_table::keys::{Key, Lit};

/// What was pressed.
pub(super) enum Pressed {
    /// Show this finish, not bought yet, on the stage.
    Try(Option<u8>),
    Amount(usize),
    Do(Act),
}

/// The words laid out, so that its height is known before the stage is drawn.
pub(super) struct Panel {
    told: Told,
    size: Size,
    wide: f32,
    height: f32,
    name: Arc<Galley>,
    about: Arc<Galley>,
    who: Option<Arc<Galley>>,
    under: Option<Arc<Galley>>,
}

const GAP: f32 = 8.0;
const DOT: f32 = 30.0;
/// The button with the words under it.
const DEED: f32 = 102.0;

/// Words in the middle of `width`, on as many lines as they need.
fn centred(ui: &egui::Ui, font: FontId, color: Color32, width: f32, words: &str) -> Arc<Galley> {
    let mut job = LayoutJob::simple(words.to_owned(), font, color, width);
    job.halign = Align::Center;
    ui.painter().layout_job(job)
}

impl Panel {
    pub(super) fn lay(ui: &egui::Ui, size: Size, wide: f32, pick: &Pick, told: Told) -> Panel {
        let narrow = size.narrow();
        let px = |units: f32| size.px(units);
        let inner = wide - 2.0 * px(if narrow { 16.0 } else { 24.0 });
        let name = centred(ui, size.font(text_strong, 28.0), kit::pal::text(), inner, &told.name);
        let about = centred(ui, size.font(text, 17.0), kit::pal::text_body(), inner, &told.about);
        let who = (!told.who.is_empty()).then(|| centred(ui, size.font(text, 15.5), kit::pal::muted(), inner, &told.who));
        let (words, good) = &told.under;
        let color = if *good { kit::pal::mint() } else { kit::pal::text_body() };
        let under = (!words.is_empty()).then(|| centred(ui, size.font(text, 15.5), color, inner, words));

        let more = match &told.more {
            More::Nothing => 0.0,
            More::Finishes { .. } => 32.0 + GAP,
            More::Floe => 40.0 + GAP,
            More::Pot { chips: None, .. } => 24.0 + GAP,
            More::Pot { chips: Some(_), .. } => 24.0 + GAP + 44.0 + GAP,
        };
        let deed = px(DEED) + under.as_ref().map_or(0.0, |u| (u.size().y - px(24.0)).max(0.0));
        let words = name.size().y + px(GAP) + about.size().y + px(more) + who.as_ref().map_or(0.0, |w| w.size().y + px(GAP));
        let (top, foot) = if narrow { (18.0, 12.0) } else { (24.0, 18.0) };
        // The same height for all of a kind, so the button stays where it is.
        let usual = match pick {
            Pick::Project(_) | Pick::Goal(_) => 325.0,
            Pick::Item(item) if !item.is_worn() && !item.is_frame() => 158.0 + if narrow { 98.0 } else { 88.0 },
            Pick::Decor(_) => 158.0 + if narrow { 98.0 } else { 88.0 },
            _ => 120.0 + if narrow { 98.0 } else { 88.0 },
        } + if narrow { 50.0 } else { 66.0 };
        let height = (px(top + GAP * 2.0 + foot) + words + deed).max(px(usual));
        Panel { told, size, wide, height, name, about, who, under }
    }

    pub(super) fn height(&self) -> f32 {
        self.height
    }

    pub(super) fn width(&self) -> f32 {
        self.wide
    }

    pub(super) fn show(self, ui: &mut egui::Ui, place: Rect, desk: &mut Desk) -> Option<Pressed> {
        let size = self.size;
        let narrow = size.narrow();
        let px = |units: f32| size.px(units);
        let painter = ui.painter().clone();
        let look = kit::look();
        painter.rect_filled(place, px(18.0), look.ground.gamma_multiply(if look.light { 0.96 } else { 0.9 }));
        painter.rect_stroke(place, px(18.0), Stroke::new(1.0, look.line), StrokeKind::Inside);
        let middle = place.center().x;
        let mut y = place.top() + px(if narrow { 18.0 } else { 24.0 });
        let write = |ui: &mut egui::Ui, y: &mut f32, galley: &Arc<Galley>, salt: &str| {
            painter.galley(pos2(middle, *y), galley.clone(), kit::pal::text());
            let rect = Rect::from_min_size(pos2(middle - galley.size().x / 2.0, *y), galley.size());
            named(ui, rect, salt, galley.text());
            *y += galley.size().y + px(GAP);
        };
        write(ui, &mut y, &self.name, "stage-name");
        write(ui, &mut y, &self.about, "stage-about");
        let mut mine = own(ui, "stage", place.shrink(px(if narrow { 16.0 } else { 24.0 })));
        let mut pressed = match &self.told.more {
            More::Nothing => None,
            More::Finishes { thing, best, on, next } => {
                let out = finishes_row(&mut mine, size, pos2(middle, y), desk, *thing, *best, *on, *next);
                y += px(32.0 + GAP);
                out
            }
            More::Floe => {
                floe_row(&mut mine, size, pos2(middle, y), desk);
                y += px(40.0 + GAP);
                None
            }
            More::Pot { full, words, tip, chips } => {
                let color = if chips.is_some() { kit::pal::mint() } else { kit::pal::amber() };
                self.pot(&mut mine, pos2(middle, y), *full, words, tip, color);
                y += px(24.0 + GAP);
                let mut out = None;
                if let Some(chosen) = chips {
                    out = amounts(&mut mine, size, pos2(middle, y), *chosen).map(Pressed::Amount);
                    y += px(44.0 + GAP);
                }
                out
            }
        };
        if let Some(who) = &self.who {
            write(ui, &mut y, who, "who");
        }

        // From the foot up: the words' line, then the button.
        let foot = place.bottom() - px(if narrow { 12.0 } else { 18.0 });
        let line = self.under.as_ref().map_or(px(24.0), |u| u.size().y.max(px(24.0)));
        if let Some(under) = &self.under {
            let at = pos2(middle, foot - line + (line - under.size().y) / 2.0);
            painter.galley(at, under.clone(), kit::pal::text_body());
            let rect = Rect::from_min_size(pos2(middle - under.size().x / 2.0, at.y), under.size());
            named(ui, rect, "stage-note", under.text());
        }
        let bottom = foot - line - px(8.0);
        let most = self.wide / size.u - if narrow { 24.0 } else { 40.0 };
        match self.told.deed {
            Deed::Nothing => {}
            Deed::Go { words, shells, name, enabled, act } => {
                let amount = shells.map(Shells::short);
                let go = pieces::Go { words, shells: amount.as_deref(), name: &name, enabled };
                if go.show(&mut mine, size, pos2(middle, bottom - px(pieces::Go::height(size))), 210.0, most) {
                    pressed = Some(Pressed::Do(act));
                }
            }
            Deed::Key { words, on, tip, act } => {
                let color = if on { kit::accent() } else { kit::pal::mint() };
                if key(&mut mine, size, pos2(middle, bottom), words, color, &tip) {
                    pressed = Some(Pressed::Do(act));
                }
            }
        }
        pressed
    }

    fn pot(&self, ui: &mut egui::Ui, top: Pos2, full: f32, words: &str, tip: &str, color: Color32) {
        let size = self.size;
        let px = |units: f32| size.px(units);
        let wide = px(360.0).min(self.wide - 2.0 * px(16.0));
        let galley = ui.painter().layout_no_wrap(words.to_owned(), size.font(mono_bold, 17.0), kit::pal::text());
        let line = Rect::from_min_size(pos2(top.x - wide / 2.0, top.y), vec2(wide, px(24.0)));
        let at = pos2(line.right() - galley.size().x, line.center().y - galley.size().y / 2.0);
        named(ui, Rect::from_min_size(at, galley.size()), "pot", words);
        let bar = Rect::from_min_max(pos2(line.left(), line.center().y - px(6.5)), pos2(at.x - px(14.0), line.center().y + px(6.5)));
        ui.painter().galley(at, galley, kit::pal::text());
        let mut inside = own(ui, "bar", bar);
        let response = pieces::bar(&mut inside, size, full, color);
        if !tip.is_empty() {
            response.tip(tip);
        }
    }
}

/// The amounts to chip in, in the middle under `top`. The one newly picked.
fn amounts(ui: &mut egui::Ui, size: Size, top: Pos2, chosen: usize) -> Option<usize> {
    let wide = pieces::choice_width(ui, size, &pots::AMOUNTS);
    let mut mine = own(ui, "amount", Rect::from_min_size(pos2(top.x - wide / 2.0, top.y), vec2(wide + 1.0, size.px(44.0))));
    pieces::choice(&mut mine, size, &pots::AMOUNTS, chosen)
}

/// The nine finishes in a row, those not bought yet standing back.
#[allow(clippy::too_many_arguments)]
fn finishes_row(ui: &mut egui::Ui, size: Size, top: Pos2, desk: &mut Desk, thing: Thing, best: u8, on: u8, next: Option<(u8, Shells)>) -> Option<Pressed> {
    let px = |units: f32| size.px(units);
    let count = usize::from(kit::finish::MOST) + 1;
    let gap = if size.narrow() { 2.0 } else { 4.0 };
    let all = count as f32 * DOT + (count - 1) as f32 * gap;
    let mut pressed = None;
    for n in 0..=kit::finish::MOST {
        let name = kit::finish::name(n);
        let place = Rect::from_min_size(top + vec2(px(f32::from(n) * (DOT + gap) - all / 2.0), px(1.0)), Vec2::splat(px(DOT)));
        let response = ui.interact(place, ui.scope_id().with(("finish", n)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, n == on, name));
        let mut painter = ui.painter().clone();
        if n == on {
            painter.rect_stroke(place, px(9.0), Stroke::new(px(2.0).max(1.0), kit::accent()), StrokeKind::Inside);
        } else if response.hovered() {
            painter.rect_stroke(place, px(9.0), Stroke::new(1.0, kit::look().line), StrokeKind::Inside);
        }
        pieces::focus_ring(&painter, size, place, &response);
        if n > best {
            painter.multiply_opacity(0.4);
        }
        kit::finish::swatch(&painter, Rect::from_center_size(place.center(), Vec2::splat(px(19.0))), n);
        let tip = match next {
            Some((step, price)) if step == n => format!("{name}, {} shells", price.short()),
            _ => name.to_owned(),
        };
        if response.tip(tip).on_hover_cursor(CursorIcon::PointingHand).clicked() {
            pressed = Some(Pressed::Try((n > best).then_some(n)));
            if n <= best {
                desk.igloo.update(|s| finishes::show(s, thing, n));
            }
        }
    }
    pressed
}

/// The floe's four colours, for whoever bought them.
fn floe_row(ui: &mut egui::Ui, size: Size, top: Pos2, desk: &mut Desk) {
    let px = |units: f32| size.px(units);
    let now = floe_color(desk.igloo.get(), &desk.dressed());
    let all = banada_core::buddy::Glow::ALL.len() as f32 * 48.0 - 8.0;
    for (i, glow) in banada_core::buddy::Glow::ALL.iter().enumerate() {
        let color = art::glow_color(*glow);
        let place = Rect::from_min_size(top + vec2(px(i as f32 * 48.0 - all / 2.0), 0.0), Vec2::splat(px(40.0)));
        let response = ui.interact(place, ui.scope_id().with(("floe", i)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, color == now, glow.label()));
        ui.painter().rect_filled(place.shrink(px(9.0)), px(5.0), color);
        if color == now || response.hovered() {
            ui.painter().rect_stroke(place, px(10.0), Stroke::new(px(2.0).max(1.0), color), StrokeKind::Inside);
        }
        if response.tip(glow.label()).on_hover_cursor(CursorIcon::PointingHand).clicked() {
            desk.igloo.update(|s| s.floe = Some(*glow));
        }
    }
}

/// A key with its bottom middle at `foot`.
fn key(ui: &mut egui::Ui, size: Size, foot: Pos2, words: &str, color: Color32, tip: &str) -> bool {
    const DEPTH: f32 = 5.0;
    let px = |units: f32| size.px(units);
    let galley = ui.painter().layout_job(kit::spaced_job(&words.to_uppercase(), size.font(mono_bold, 15.0), color, 0.07));
    let wide = (galley.size().x + px(40.0)).max(px(210.0));
    let rect = Rect::from_min_size(pos2(foot.x - wide / 2.0, foot.y - px(50.0 + DEPTH)), vec2(wide, px(50.0)));
    let response = ui.interact(Rect::from_min_max(rect.min, pos2(rect.right(), foot.y)), ui.scope_id().with(("key", words)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    let look = kit::look();
    let key = Key { rect, round: px(13.0), depth: px(DEPTH), edge: px(2.0).max(1.0), color, lit: Lit::None, enabled: true, dead: None, fill: [look.surface, look.hover] };
    let cap = key.paint(ui, size.u, &response, response.id);
    ui.painter().galley(cap.center() - galley.size() / 2.0, galley, color);
    pieces::focus_ring(ui.painter(), size, rect, &response);
    let response = if tip.is_empty() { response } else { response.tip(tip) };
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
