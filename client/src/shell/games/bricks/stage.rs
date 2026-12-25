//! The middle of the page: the ice, the income over it and the buddy's words.

use banada_ui::{self as kit, mono_bold, text_medium};
use eframe::egui::{self, pos2, vec2, Rect, Sense, Stroke, StrokeKind};

use super::{
    deals::View,
    ice::{Block, Bud, Did, Now, Over},
    layout::{self, Layout},
    moments::Moment,
    tips, Bricks, Desk,
};
use crate::{
    games::bricks::{self as rules, Landmark},
    shell::buddy,
};

/// The landmarks of this Winter, in the arch's order.
pub(super) fn landmarks(night: u32) -> Vec<Landmark> {
    Landmark::ALL.into_iter().filter(|l| l.opens_in() <= night).collect()
}

/// The buddy's key on the ice.
pub(super) const YOU: &str = "you";
/// Room kept over the arch for the income, in units.
const HEAD: f32 = 82.0;

impl Bricks {
    /// The ice in its room. Returns what was done on it.
    pub(super) fn ice_show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, lay: &Layout, view: &View) -> Vec<Did> {
        let bricks = &view.save.bricks;
        let next = rules::next(bricks, view.friends).map(|(l, _)| l);
        let blocks: Vec<Block> = landmarks(bricks.night()).into_iter().map(|l| Block { landmark: l, built: bricks.has(l), next: next == Some(l) }).collect();
        // Hunter takes a corner of the ice where he has no room beside it.
        let most = if lay.wall.is_none() { 2 } else { 3 };
        let mut buds = vec![Bud { key: YOU.to_owned(), dressed: desk.dressed(), friend: false }];
        buds.extend(rules::visitors(&view.save, view.friends).into_iter().take(most).map(|f| Bud {
            key: f.key.clone(),
            dressed: banada_ui::buddy::Dressed::from_card(&f.card),
            friend: true,
        }));
        let lasts = rules::flurry_ms(bricks).max(1) as f32;
        let now = Now {
            blocks: &blocks,
            buds: &buds,
            meter: self.flurry.meter.min(rules::FLURRY_TAPS),
            flurry: self.flurry.on().then(|| (self.flurry.left as f32 / lasts).min(1.0)),
            unit: lay.fit.k,
            head: lay.fit.len(HEAD),
            hunter: lay.wall.map(|r| lay.points(r)),
            moves: view.moves,
            night: bricks.night(),
        };
        let area = lay.points(lay.stage);
        // The second step of the tour points at the cube.
        let side = area.width().min(area.height()) * 0.36;
        let cube = Rect::from_center_size(pos2(area.center().x, area.top() + area.height() * 0.62), egui::Vec2::splat(side));
        kit::guide::mark(ui, crate::shell::tour::CUBE, cube, kit::guide::Side::Above);
        self.ice.show(ui, area, &now)
    }

    /// The tip of whatever on the ice the pointer is over.
    pub(super) fn ice_tips(&self, ui: &mut egui::Ui, view: &View) {
        let Some(over) = self.ice.hovered() else { return };
        let response = ui.interact(self.ice.spot(&over), ui.scope_id().with("ice-tip"), Sense::hover());
        match &over {
            Over::Block(i) => {
                if let Some(landmark) = landmarks(view.save.bricks.night()).get(*i) {
                    tips::block(response, &view.save, *landmark);
                }
            }
            Over::Hunter => tips::show(response, "Hunter, the foreman".to_owned(), String::new(), Vec::new()),
            Over::Bud(key) => {
                if let Some(friend) = view.friends.iter().find(|f| &f.key == key) {
                    let can = !view.save.today.waved && !rules::base_rate(&view.save).is_zero();
                    let words = format!("In Banada now: earns {}% more.{}", rules::VISITOR_PERCENT, if can { " Click to wave (W)." } else { "" });
                    tips::show(response, friend.card.name.clone(), words, Vec::new());
                }
            }
        }
    }

    /// "+1.03 million a minute" over the arch, and the small line under it.
    pub(super) fn income(&mut self, ui: &mut egui::Ui, lay: &Layout, view: &View) {
        let fit = lay.fit;
        let area = lay.points(lay.stage);
        let crown = layout::arch_top(area.size(), fit.len(HEAD), fit.k);
        let top = area.top() + (crown - fit.len(80.0)).max(fit.len(4.0));
        let rate = view.rate();
        let pop = self.moments.of(Moment::Rate).map_or(0.0, |t| (t * std::f32::consts::PI).sin());
        let painter = ui.painter();
        let halo = kit::look().ground.gamma_multiply(0.6);
        let room = area.width() - fit.len(16.0);
        let number = kit::fit::line(painter, room * 0.75, kit::fit::LEAST_TEXT, mono_bold(fit.size(34.0) * (1.0 + 0.09 * pop)), 0.0, kit::pal::mint(), &format!("+{}", rate.words()));
        let unit = kit::fit::line(painter, room * 0.25, kit::fit::LEAST_TEXT, fit.font(text_medium, 19.0), 0.0, kit::pal::text_body(), "a minute");
        let wide = number.size().x + fit.len(9.0) + unit.size().x;
        let left = area.center().x - wide / 2.0;
        let middle = top + fit.len(17.0);
        let big = Rect::from_min_size(pos2(left, middle - number.size().y / 2.0), number.size());
        // Both stand on one line.
        let small = pos2(big.right() + fit.len(9.0), big.bottom() - unit.size().y - fit.len(3.0));
        for off in ring(fit.len(3.0)) {
            painter.galley_with_override_text_color(big.min + off, number.clone(), halo);
            painter.galley_with_override_text_color(small + off, unit.clone(), halo);
        }
        let all = big.union(Rect::from_min_size(small, unit.size()));
        painter.galley(big.min, number, kit::pal::mint());
        painter.galley(small, unit, kit::pal::text_body());

        let hot = self.flurry.on();
        let words = if hot {
            format!("Flurry \u{d7}2 \u{b7} {} s", self.flurry.left.div_ceil(1000))
        } else {
            let b = &view.save.bricks;
            let mut parts = Vec::new();
            if b.night() > 1 {
                parts.push(format!("Winter {}", b.night()));
            }
            if b.boosts() > 0 {
                parts.push(format!("Village +{}%", rules::STAR_PERCENT * b.boosts()));
            }
            if view.visitors > 0 {
                parts.push(format!("Friends +{}%", rules::VISITOR_PERCENT * view.visitors as u64));
            }
            parts.join(" \u{b7} ")
        };
        let at = pos2(area.center().x, top + fit.len(53.0));
        let (font, color) = if hot { (fit.font(mono_bold, 16.0), kit::pal::cards()) } else { (fit.font(text_medium, 15.0), kit::pal::text_body()) };
        let under = kit::fit::line(painter, room, kit::fit::LEAST_TEXT, font, 0.0, color, &words);
        let place = Rect::from_center_size(at, under.size());
        for off in ring(fit.len(2.0)) {
            painter.galley_with_override_text_color(place.min + off, under.clone(), halo);
        }
        painter.galley(place.min, under, color);

        let spoken = format!("{} shells a minute", rate.long());
        let response = ui.interact(all, ui.scope_id().with("rate"), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &spoken));
        tips::rate(response, &view.save, view.visitors);
        if !words.is_empty() {
            tips::rate(ui.interact(place, ui.scope_id().with("rate-under"), Sense::hover()), &view.save, view.visitors);
        }
    }

    /// What a buddy says, in a bubble over its head.
    pub(super) fn bubble(&mut self, ui: &mut egui::Ui, lay: &Layout, time: f64) {
        if self.says.as_ref().is_some_and(|s| time > s.until) {
            self.says = None;
        }
        let Some(says) = &self.says else { return };
        let fit = lay.fit;
        let area = lay.points(lay.stage);
        let Some(head) = self.ice.over(&says.who) else { return };
        let mut job = kit::spaced_job(&says.words, fit.font(text_medium, 14.0), kit::pal::text(), 0.0);
        (job.wrap.max_width, job.wrap.max_rows) = (fit.len(140.0).max(100.0), 4);
        job.halign = egui::Align::Center;
        let galley = ui.painter().layout_job(job);
        let size = galley.size() + fit.vec(24.0, 16.0);
        let half = size.x / 2.0 + fit.len(6.0);
        let x = head.x.clamp(area.left() + half, (area.right() - half).max(area.left() + half));
        let bottom = (head.y - fit.len(6.0)).max(area.top() + size.y);
        let bubble = Rect::from_min_size(pos2(x - size.x / 2.0, bottom - size.y), size);
        ui.painter().rect(bubble, fit.len(12.0), kit::look().ground.gamma_multiply(0.9), Stroke::new(1.0, kit::look().line), StrokeKind::Inside);
        let words = says.words.clone();
        ui.painter().galley(pos2(bubble.center().x, bubble.top() + fit.len(8.0)), galley, kit::pal::text());
        ui.interact(bubble, ui.scope_id().with("says"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
    }

    /// The buddy the player may not have said anything to yet.
    pub(super) fn say_own(&mut self, news: buddy::talk::BrickNews, desk: &mut Desk, time: f64) {
        if let Some(words) = buddy::talk::about_bricks(news, desk.settings, &mut self.dice) {
            self.say(YOU, words, time, 3.2);
        }
    }
}

/// Eight ways off a point, for a dark edge behind words.
fn ring(far: f32) -> [egui::Vec2; 8] {
    let d = far * 0.7;
    [vec2(-far, 0.0), vec2(far, 0.0), vec2(0.0, -far), vec2(0.0, far), vec2(-d, -d), vec2(d, -d), vec2(-d, d), vec2(d, d)]
}
