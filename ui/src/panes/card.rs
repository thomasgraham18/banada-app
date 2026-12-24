//! The one big neon card of a page: a script title, a picture standing on its
//! glowing ellipse and whatever goes at its foot.

use eframe::egui::{self, pos2, vec2, Color32, Painter, Rect, Sense, Stroke, StrokeKind, UiBuilder};

use super::{
    art,
    bar::script_words,
    input::picture_says,
    style::{faint, K},
    Page, MUT,
};
use crate::{
    buddy::Dressed,
    fit::{pool, soft},
    sticker::Sticker,
};

/// The double ring and its glow, as on the Buddies card.
pub fn neon_card(painter: &Painter, k: K, rect: Rect, small: bool, color: Color32) {
    let radius = k.l(if small { 22.0 } else { 28.0 });
    pool(painter, pos2(rect.center().x, rect.top() + rect.height() * 0.4), vec2(rect.width() * 0.5, rect.height() * 0.28), faint(color, 0.15));
    soft(painter, rect, radius, faint(color, 0.3), k.l(34.0), false);
    soft(painter, rect, radius, faint(color, 0.8), k.l(11.0), false);
    soft(painter, rect, radius, faint(color, 0.16), k.l(36.0), true);
    painter.rect_stroke(rect, radius, Stroke::new(k.l(2.5).max(1.0), color), StrokeKind::Inside);
    let (inset, inner) = if small { (6.0, 16.0) } else { (8.0, 21.0) };
    painter.rect_stroke(rect.shrink(k.l(inset)), k.l(inner), Stroke::new(1.0, faint(color, 0.33)), StrokeKind::Inside);
}

/// The glowing ellipse a card's picture stands on, its middle at `at`.
pub fn ellipse(painter: &Painter, k: K, at: egui::Pos2, width: f32, color: Color32) {
    let radius = vec2(width / 2.0, k.l(13.0));
    let points: Vec<egui::Pos2> = (0..=64)
        .map(|n| {
            let a = n as f32 / 64.0 * std::f32::consts::TAU;
            at + vec2(a.cos() * radius.x, a.sin() * radius.y)
        })
        .collect();
    for (wide, strength) in [(14.0, 0.05), (8.0, 0.09), (4.0, 0.16)] {
        painter.add(egui::Shape::line(points.clone(), Stroke::new(k.l(wide), faint(color, strength))));
    }
    painter.add(egui::Shape::line(points, Stroke::new(k.l(2.0).max(1.0), faint(color, 0.55))));
}

/// What stands in the middle of a card.
pub enum Art<'a> {
    None,
    /// A sticker on the ellipse.
    Sticker(Sticker),
    /// A buddy, alive.
    Buddy(&'a Dressed),
    /// Anything else, painted into the room; no ellipse.
    Paint(&'a dyn Fn(&mut egui::Ui, Rect)),
}

pub struct Card<'a> {
    title: &'a str,
    color: Color32,
    art: Art<'a>,
    title_units: f32,
    centred: bool,
    sub: &'a str,
    art_high: Option<f32>,
}

impl<'a> Card<'a> {
    pub fn new(title: &'a str, color: Color32) -> Self {
        Card { title, color, art: Art::None, title_units: 64.0, centred: false, sub: "", art_high: None }
    }

    pub fn art(mut self, art: Art<'a>) -> Self {
        self.art = art;
        self
    }

    /// The title's size in units (64 unless said).
    pub fn title_size(mut self, units: f32) -> Self {
        self.title_units = units;
        self
    }

    /// Title and line in the middle.
    pub fn centred(mut self) -> Self {
        self.centred = true;
        self
    }

    /// A muted line under the title.
    #[allow(clippy::should_implement_trait)] // the drawing calls it sub
    pub fn sub(mut self, words: &'a str) -> Self {
        self.sub = words;
        self
    }

    /// The picture's room in units, for a card that doesn't fill its column.
    pub fn art_high(mut self, units: f32) -> Self {
        self.art_high = Some(units);
        self
    }

    /// Draw it; `foot` stands under the picture (`says`, `stats`, `cta`).
    pub fn show<R>(self, ui: &mut egui::Ui, p: Page, foot: impl FnOnce(&mut egui::Ui) -> R) -> R {
        self.show_with(ui, p, |_| (), foot)
    }

    /// With `top` at the title's right (a button, a time).
    pub fn show_with<R>(self, ui: &mut egui::Ui, p: Page, top: impl FnOnce(&mut egui::Ui), foot: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let k = p.k;
        let pad = if p.small { k.v(17.0, 14.0) } else { k.v(26.0, 24.0) };
        let room = ui.available_width();
        let origin = ui.cursor().min;
        // In a large window it takes its column's height.
        let fill = (!p.small && self.art_high.is_none()).then(|| ui.available_height());
        let id = ui.next_auto_id();
        ui.skip_ahead_auto_ids(2);
        // How high the head and the foot came last frame.
        let was: Option<(f32, f32)> = ui.data(|d| d.get_temp(id));
        let (head_was, foot_was) = was.unwrap_or((k.l(80.0), k.l(100.0)));
        let gap = k.l(if p.small { 14.0 } else { 26.0 });
        let art_high = match fill {
            Some(high) => (high - 2.0 * pad.y - head_was - foot_was - gap).max(k.l(120.0)),
            None => k.l(self.art_high.unwrap_or(230.0)),
        };
        let art_high = if matches!(self.art, Art::None) && fill.is_none() { 0.0 } else { art_high };
        let high = 2.0 * pad.y + head_was + art_high + gap + foot_was;
        let high = fill.map_or(high, |f| f.max(high));
        let rect = Rect::from_min_size(origin, vec2(room, high));
        neon_card(ui.painter(), k, rect, p.small, self.color);
        let inner = rect.shrink2(pad);

        // The head.
        let mut head = ui.new_child(UiBuilder::new().scope_id(id.with("head")).max_rect(inner));
        head.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let units = if p.small { (self.title_units * 0.72).min(46.0) } else { self.title_units };
        {
            let ui = &mut head;
            let right = id.with("top");
            let (used, ()) = super::list::at_right(ui, right, Rect::from_min_size(inner.min, vec2(inner.width(), k.l(40.0))), inner.width() / 2.0, top);
            let most = inner.width() - if used.width() > 0.5 { used.width() + k.l(10.0) } else { 0.0 };
            script_words(ui, k, units, most, self.centred, self.title);
            if !self.sub.is_empty() {
                ui.add_space(k.l(4.0));
                if self.centred {
                    super::says(ui, k, "", self.sub);
                } else {
                    super::say(ui, k, 15.0, MUT, self.sub);
                }
            }
        }
        let head_high = head.min_rect().height();

        // The picture.
        let art_rect = Rect::from_min_size(pos2(inner.left(), inner.top() + head_high), vec2(inner.width(), (high - 2.0 * pad.y - head_high - gap - foot_was).max(0.0)));
        if art_rect.height() > k.l(20.0) {
            let on_ellipse = matches!(self.art, Art::Sticker(_) | Art::Buddy(_));
            if on_ellipse {
                ellipse(ui.painter(), k, pos2(art_rect.center().x, art_rect.bottom()), art_rect.width() * 0.62, self.color);
            }
            // Never larger than the drawing has it.
            let most = vec2(art_rect.width(), art_rect.height().min(k.l(440.0)));
            let stands = Rect::from_min_size(pos2(art_rect.left(), art_rect.bottom() - most.y), most);
            match self.art {
                Art::None => {}
                Art::Sticker(what) => {
                    art::standing(ui.painter(), what, stands);
                    picture_says(ui, stands, self.title);
                }
                Art::Buddy(d) => {
                    art::live_buddy(ui, stands, d, "Say hello");
                }
                Art::Paint(paint) => paint(ui, art_rect),
            }
        }

        // The foot, from the card's lower edge.
        let foot_rect = Rect::from_min_size(pos2(inner.left(), inner.bottom() - foot_was), vec2(inner.width(), foot_was.max(1.0)));
        let mut under = ui.new_child(UiBuilder::new().scope_id(id.with("foot")).max_rect(foot_rect));
        under.spacing_mut().item_spacing = egui::Vec2::ZERO;
        under.set_width(inner.width());
        let out = foot(&mut under);
        let foot_high = under.min_rect().height();

        if was.is_none_or(|(h, f)| (h - head_high).abs() > 0.5 || (f - foot_high).abs() > 0.5) {
            ui.data_mut(|d| d.insert_temp(id, (head_high, foot_high)));
            ui.ctx().request_discard("a card's head or foot changed its height");
        }
        ui.allocate_rect(rect, Sense::hover());
        out
    }
}
