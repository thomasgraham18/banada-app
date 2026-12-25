//! The Levels page: the badge and what buys the next level on the left, the
//! mountain of ranks beside it (under it in a small window), and the row of
//! prestiges along the foot.

use std::time::Duration;

use banada_core::{
    buddy::{Species, Standing},
    ranks::{self, Branch},
};
use banada_ui::{
    fit::{self, Arrangement, Button, Fit, Part},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{Align, Key, StrokeKind};

use super::*;

/// How long the slider and a camp show another level, in seconds.
const PEEK: f64 = 5.0;
/// The top of the page under the bar, and the room of the prestige row.
const TOP_Y: f32 = 96.0;
const ROW_TALL: f32 = 128.0;
/// The price in the button for many levels.
const UNDER: f32 = 22.0;

impl Levels {
    pub(in crate::shell::games) fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk) -> Option<Nav> {
        let mut nav = None;
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            fit::bar_in_margin(ui);
            kit::page_scroll(ui, |ui| {
                let sheet = Fit::page(ui);
                sheet.walls(ui);
                let fit = sheet.fit;
                let width = sheet.size.x;
                let who = Who::of(desk.settings.get());
                let purse = Purse { save: desk.igloo.get(), change: None };
                nav = top_bar(ui, fit, width, Page::Levels, &who, Some(&purse));
                let mut top = TOP_Y;
                // The Master's envelopes come before everything.
                if self.scene.plays(ui, desk) {
                    top = self.envelopes(ui, fit, width, desk) + 24.0;
                }
                let tall = self.drawn(ui, &sheet, desk, &who, top);
                let reach = vec2(ui.available_width(), (fit.len(tall) - space::XL).max(0.0));
                ui.allocate_rect(Rect::from_min_size(fit.origin, reach), Sense::hover());
            });
        });
        nav
    }

    /// Mr. Walrus's scene, in a card under the bar. Returns its foot in units.
    fn envelopes(&mut self, ui: &mut egui::Ui, fit: Fit, width: f32, desk: &mut Desk) -> f32 {
        let wide = width.min(1400.0);
        let column = Rect::from_min_size(fit.pos((width - wide) / 2.0, TOP_Y), vec2(fit.len(wide), f32::INFINITY));
        let mut card = ui.new_child(egui::UiBuilder::new().max_rect(column));
        kit::card(&mut card, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| self.scene.show(ui, desk));
        });
        (card.min_rect().bottom() - fit.origin.y) / fit.k
    }

    /// The page from `top` down. Returns where it ends, in units.
    fn drawn(&mut self, ui: &mut egui::Ui, sheet: &fit::Sheet, desk: &mut Desk, who: &Who, top: f32) -> f32 {
        let fit = sheet.fit;
        let width = sheet.size.x;
        let small = sheet.arrangement == Arrangement::Small;
        let now = ui.input(|i| i.time);
        if self.peek.is_some_and(|(_, at)| now - at >= PEEK) {
            self.peek = None;
        }
        if let Some((_, at)) = self.peek {
            ui.ctx().request_repaint_after(Duration::from_secs_f64((PEEK - (now - at)).max(0.05)));
        }

        let column = if small { width } else { sheet.wide([580.0, 620.0, 740.0]) };
        let left = self.column(ui, fit, column, top, small, desk, who);

        let save = desk.igloo.get().clone();
        let standing = rules::standing(&save);
        let species = who.dressed.buddy.species;
        let scene = mountain::Scene { level: ranks::level_of(&standing), branch: Branch::of(species), dressed: &who.dressed, moves: desk.moves };
        let (climb_x, climb_top) = if small { (0.0, left + 50.0) } else { (column + 60.0, top) };
        let climb_wide = width - climb_x;
        self.way_up(ui, fit, climb_x + 12.0, climb_top + 46.0, climb_wide - 12.0, &scene);

        let row = if small { left.max(climb_top) } else { (sheet.size.y - ROW_TALL).max(left + 16.0).max(top + 900.0) };
        let area = if small {
            let tall = (climb_wide / 1300.0 * mountain::HIGH).max(440.0);
            Rect::from_min_size(pos2(climb_x, climb_top + 120.0), vec2(climb_wide, tall))
        } else {
            Rect::from_min_max(pos2(climb_x, top + 120.0), pos2(width, row - 16.0))
        };
        if let Some(level) = mountain::show(ui, fit, area, &scene, &mut self.climb) {
            self.look_at(ui, level, &save);
        }
        let row = if small { area.bottom() + 24.0 } else { row };
        self.prestiges(ui, fit, width, row, small, &save.rank)
    }

    /// Show the badge and rank of another level for a moment.
    fn look_at(&mut self, ui: &egui::Ui, level: u32, save: &IglooSave) {
        let now = ui.input(|i| i.time);
        self.peek = (!save.rank.is_master() && level != save.rank.level()).then_some((level, now));
        ui.ctx().request_repaint();
    }

    /// The badge and everything under it. Returns its foot.
    #[allow(clippy::too_many_arguments)]
    fn column(&mut self, ui: &mut egui::Ui, fit: Fit, wide: f32, top: f32, small: bool, desk: &mut Desk, who: &Who) -> f32 {
        let save = desk.igloo.get().clone();
        let rank = save.rank;
        let painter = ui.painter().clone();
        let middle = wide / 2.0;
        let seen = self.peek.map(|p| p.0);
        let (label, ink) = if seen.is_some() { ("A look ahead", kit::pal::amber()) } else { ("Your badge", kit::accent()) };
        fit.label(&painter, middle, top + 20.0, Align::Center, 16.0, ink, label);
        let side = if small { 360.0 } else { 460.0 };
        let shown = Rank { level: seen.unwrap_or(rank.level()), ..rank };
        let art = fit.rect(middle - side / 2.0, top + 48.0, side, side);
        let response = ui.interact(art, ui.scope_id().with("emblem"), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Your emblem"));
        let standing = Standing { level: shown.level(), ..rules::standing(&save) };
        emblem(&painter, art, &standing, who.dressed.branch(), true);

        let mut y = top + 48.0 + side + 62.0;
        let title = if rank.is_master() { words(&standing) } else { format!("Level {}", shown.level()) };
        fit.title(&painter, middle, y, Align::Center, 78.0, wide - 16.0, &title);
        y = self.service(ui, fit, middle, y + 74.0, wide - 16.0, &standing, who.dressed.buddy.species);

        if !rank.is_master() {
            y += 16.0;
            let track = fit.rect(middle - wide * 0.43, y, wide * 0.86, 28.0);
            if let Some(level) = slider(ui, fit, track, shown.level()) {
                self.look_at(ui, level, &save);
            }
            y += 44.0;
            let (from, to) = (middle - wide * 0.43, middle + wide * 0.43);
            for (i, n) in ["1", "10", "25", "50"].into_iter().enumerate() {
                let align = [Align::Min, Align::Center, Align::Center, Align::Max][i];
                fit.words(&painter, from + (to - from) * i as f32 / 3.0, y, align, mono, 19.0, 0.0, kit::pal::muted(), 60.0, n);
            }
            y += 34.0;
        } else {
            y += 16.0;
        }
        y = if rules::can_prestige(&save) {
            self.prestige(ui, fit, wide, y, desk)
        } else {
            self.confirming = false;
            self.buys(ui, fit, wide, y, small, desk)
        };
        let more = fit.two_lines(&painter, middle, y + 24.0, Align::Center, text, 20.0, kit::pal::muted(), wide, "Levels are only for showing off.");
        y + 48.0 + more
    }

    /// Branch, rank and what else the buddy's service says, centred. Returns
    /// the next line's place.
    #[allow(clippy::too_many_arguments)]
    fn service(&self, ui: &mut egui::Ui, fit: Fit, middle: f32, mut y: f32, wide: f32, standing: &Standing, species: Species) -> f32 {
        let painter = ui.painter().clone();
        let branch = Branch::of(species);
        let rank = rank_of(standing);
        match standing.envelope {
            None => {
                let words = branch.rank(ranks::level_of(standing));
                fit.words(&painter, middle, y, Align::Center, text_strong, 28.0, 0.0, kit::pal::warm_white(), wide, words);
            }
            // The rank is classified.
            Some(_) => {
                let mark = rank_mark(&painter, branch, standing, fit.font(text_strong, 28.0), kit::pal::warm_white());
                let bar = mark.paint(&painter, fit.pos(middle, y) - vec2((mark.width() - GAP) / 2.0, 0.0));
                classified_hover(ui, bar);
            }
        }
        y += 40.0;
        fit.words(&painter, middle, y, Align::Center, text, 28.0, 0.0, kit::pal::muted(), wide, branch.label());
        let mut line = |words: &str, color: Color32| {
            y += 38.0;
            fit.words(&painter, middle, y, Align::Center, text_strong, 24.0, 0.0, color, wide, words);
        };
        if let Some(envelope) = standing.envelope {
            line(envelope.unit(branch), kit::pal::mint());
        }
        if !rank.is_master() && rank.prestige() > 0 {
            line(&format!("Prestige {}", rank.prestige()), kit::pal::amber());
        }
        if rank.prestige() >= ranks::TITLE_FROM {
            line(branch.title(), kit::pal::amber());
        }
        y + 30.0
    }

    /// Buy one level, or as many as the purse affords. Returns their foot.
    fn buys(&mut self, ui: &mut egui::Ui, fit: Fit, wide: f32, y: f32, small: bool, desk: &mut Desk) -> f32 {
        let save = desk.igloo.get().clone();
        let one = rules::next_price(&save).unwrap_or(Shells::MAX);
        let most = rules::most(&save);
        let one_name = format!("Buy one level · {} shells", one.words());
        let price = rules::price_for(&save, most).filter(|_| most > 0);
        let most_name = match price {
            Some(price) => format!("Buy as many as I can ({most}) · {} shells", price.words()),
            None => "Buy as many as I can (0)".to_owned(),
        };
        let price_words = one.words();
        let one_parts = [Part::Words("Buy one level"), Part::Picture(Sticker::Shell, 34.0), Part::Words(&price_words)];
        let mut one_button = Button::lit(&one_name, &one_parts);
        one_button.enabled = save.shells >= one;
        let shown = format!("Buy as many as I can ({most})");
        let most_parts = [Part::Words(&shown)];
        let mut most_button = Button::outline(&most_name, &most_parts, kit::accent());
        most_button.enabled = most > 0;
        most_button.under_size = UNDER;
        most_button.under = price.map(|p| fit::Under::Figures(format!("{} shells", p.words())));

        let (first, second, mut y) = if small {
            let each = (wide - 14.0) / 2.0;
            (fit.rect(0.0, y, each, 80.0), fit.rect(each + 14.0, y, each, 80.0), y + 80.0)
        } else {
            let each = (wide - 60.0).min(500.0);
            let x = (wide - each) / 2.0;
            (fit.rect(x, y, each, 78.0), fit.rect(x, y + 92.0, each, 82.0), y + 174.0)
        };
        // Either buy asks first when it takes most of the shells.
        let left = rules::left_after_most(&save);
        self.buying = self.buying.filter(|_| left.is_some());
        if let (Some(by_one), Some(left), Some(price)) = (self.buying, left, price) {
            let levels = if most == 1 { "level" } else { "levels" };
            let (name, shown) = (format!("Buy {most} {levels} · {} shells", price.words()), format!("Buy {most} {levels}"));
            // "Not now" takes the place that was pressed: pressed twice,
            // nothing is bought.
            let (agree, refuse) = if by_one { (second, first) } else { (first, second) };
            let parts = [Part::Words(&shown)];
            let mut yes = Button::lit(&name, &parts);
            yes.under_size = UNDER;
            yes.under = Some(fit::Under::Figures(format!("{} shells", price.words())));
            if fit.button(ui, agree, &yes).clicked() {
                self.buying = None;
                desk.igloo.update(|s| rules::buy(s, most));
                self.peek = None;
            }
            if fit.button(ui, refuse, &Button::outline("Not now", &[Part::Words("Not now")], kit::accent())).clicked() {
                self.buying = None;
                ui.ctx().request_repaint();
            }
            let painter = ui.painter().clone();
            let words = format!("That leaves you {} shells.", left.words());
            y += 34.0;
            y += fit.two_lines(&painter, wide / 2.0, y, Align::Center, text_strong, 22.0, kit::pal::amber(), wide, &words);
            return y + 12.0;
        }
        if fit.button(ui, first, &one_button).clicked() {
            // With more than one to be had, one never takes most.
            if most == 1 && left.is_some() {
                self.buying = Some(true);
            } else {
                desk.igloo.update(|s| rules::buy(s, 1));
            }
            self.peek = None;
            ui.ctx().request_repaint();
        }
        if fit.button(ui, second, &most_button).clicked() {
            self.buying = left.map(|_| false);
            if self.buying.is_none() {
                desk.igloo.update(|s| rules::buy(s, most));
            }
            self.peek = None;
            ui.ctx().request_repaint();
        }
        if most == 0 {
            let painter = ui.painter().clone();
            y += 34.0;
            y += fit.two_lines(&painter, wide / 2.0, y, Align::Center, text, 22.0, kit::pal::muted(), wide, "A few more shells and the next level is yours.");
            y += 12.0;
        }
        y
    }

    /// At the top of a climb: the button, then "really?" in its place.
    fn prestige(&mut self, ui: &mut egui::Ui, fit: Fit, wide: f32, mut y: f32, desk: &mut Desk) -> f32 {
        let now = desk.igloo.get().rank.prestige();
        let middle = wide / 2.0;
        if !self.confirming {
            let parts = [Part::Words("Prestige")];
            if fit.button(ui, fit.rect(middle - 180.0, y, 360.0, 74.0), &Button::lit("Prestige", &parts)).clicked() {
                self.confirming = true;
                ui.ctx().request_repaint();
            }
            return y + 74.0;
        }
        let prices = if now + 1 < PRESTIGES {
            "Levels will cost ten million times more than before."
        } else {
            "This is the last prestige. After it every level costs the same."
        };
        let painter = ui.painter().clone();
        for words in [
            format!("Prestige {}: back to level 1, with a new emblem.", now + 1),
            format!("Your village earns 10% more for good (now +{}%).", now * 10),
            prices.to_owned(),
            "Your shells, your village and your Snow Market things stay as they are.".to_owned(),
        ] {
            painter.circle_filled(fit.pos(14.0, y + 14.0), fit.len(4.5), kit::pal::amber());
            let more = fit.two_lines(&painter, 34.0, y + 14.0, Align::Min, text, 23.0, kit::pal::text(), wide - 40.0, &words);
            y += 38.0 + more;
        }
        y += 6.0;
        let each = ((wide - 14.0) / 2.0).min(300.0);
        let yes = [Part::Words("Yes, prestige")];
        if fit.button(ui, fit.rect(middle - each - 7.0, y, each, 74.0), &Button::lit("Yes, prestige", &yes)).clicked() {
            desk.igloo.update(rules::prestige);
            self.confirming = false;
            self.peek = None;
        }
        let no = [Part::Words("Not yet")];
        if fit.button(ui, fit.rect(middle + 7.0, y, each, 74.0), &Button::outline("Not yet", &no, kit::accent())).clicked() {
            self.confirming = false;
            ui.ctx().request_repaint();
        }
        y + 74.0
    }

    /// The mountain's title and the rank that comes next.
    #[allow(clippy::too_many_arguments)]
    fn way_up(&self, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, scene: &mountain::Scene) {
        let painter = ui.painter().clone();
        fit.title(&painter, x, y, Align::Min, 80.0, wide, "The way up");
        let y = y + 74.0;
        match scene.branch.next(scene.level) {
            Some((name, at)) => {
                let font = fit.font(text, 28.0);
                let lay = |words: &str, font: egui::FontId, color: Color32| fit::line(&painter, fit.len(wide), fit::LEAST_TEXT, font, 0.0, color, words);
                let before = lay("Next rank: ", font.clone(), kit::pal::text());
                let name = lay(name, fit.font(text_strong, 28.0), kit::accent());
                let after = lay(&format!(" at level {at}"), font, kit::pal::text());
                let mut at = fit.pos(x, y) - vec2(0.0, before.size().y / 2.0);
                // In one line where it goes, the level under it where not.
                let one = before.size().x + name.size().x + after.size().x <= fit.len(wide);
                for (i, galley) in [before, name, after].into_iter().enumerate() {
                    if i == 2 && !one {
                        at = pos2(fit.pos(x, y).x, at.y + galley.size().y);
                    }
                    let step = galley.size().x;
                    painter.galley(at, galley, kit::pal::text());
                    at.x += step;
                }
            }
            None => {
                fit.words(&painter, x, y, Align::Min, text_strong, 28.0, 0.0, kit::accent(), wide, "The top of the mountain");
            }
        }
    }

    /// The ten prestiges: an emblem for each one had, ice for those to come.
    fn prestiges(&self, ui: &mut egui::Ui, fit: Fit, width: f32, y: f32, small: bool, rank: &Rank) -> f32 {
        let painter = ui.painter().clone();
        painter.hline(fit.pos(0.0, y).x..=fit.pos(width, y).x, fit.pos(0.0, y).y, Stroke::new(fit.len(1.5).max(1.0), kit::look().line_soft));
        let middle = y + 68.0;
        fit.label(&painter, 0.0, middle, Align::Min, 16.0, kit::accent(), "Prestige");
        const STEP: f32 = 78.0;
        const FROM: f32 = 150.0;
        let had = rank.prestige();
        for i in 0..PRESTIGES {
            let x = FROM + i as f32 * STEP;
            let slot = fit.rect(x, middle - 44.0, STEP - 4.0, 88.0);
            let earned = i < had;
            let said = if earned { format!("Prestige {}, earned", i + 1) } else { format!("Prestige {}", i + 1) };
            let response = ui.interact(slot, ui.scope_id().with(("prestige", i)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, said.clone()));
            if earned {
                badge::paint(&painter, Rect::from_center_size(slot.center(), Vec2::splat(fit.len(64.0))), Badge::new(i + 1, TOP), None);
            } else {
                let next = i == had;
                let art = Rect::from_center_size(slot.center(), Vec2::splat(fit.len(if next { 80.0 } else { 66.0 })));
                let pose = sprite::Pose { alpha: if next { 1.0 } else { 0.45 }, ..Default::default() };
                sticker::paint_in(&painter, sticker::fitted(art, Sticker::IceBlock0, 0.5), Sticker::IceBlock0, pose);
                response.tip(format!("Prestige {}", i + 1));
            }
        }
        let words = if had == 0 {
            "Reach level 50 and start again with a new emblem. Your village earns 10% more for good, each time.".to_owned()
        } else {
            format!("Your village earns {}% more for good.", had * 10)
        };
        let after = FROM + PRESTIGES as f32 * STEP + 30.0;
        if small || width - after < 420.0 {
            let more = fit.two_lines(&painter, 0.0, middle + 70.0, Align::Min, text, 23.0, kit::pal::text(), width, &words);
            middle + 100.0 + more
        } else {
            let room = width - after;
            let up = fit.second_line(&painter, text, 23.0, room, &words) / 2.0;
            fit.two_lines(&painter, after, middle - up, Align::Min, text, 23.0, kit::pal::text(), room, &words);
            y + ROW_TALL
        }
    }
}

/// The look-ahead slider: from level 1 to the top. Returns the level asked
/// for.
fn slider(ui: &mut egui::Ui, fit: Fit, rect: Rect, level: u32) -> Option<u32> {
    let response = ui.interact(rect, ui.scope_id().with("look-ahead"), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::slider(true, f64::from(level), "Look ahead at the badge"));
    let knob = fit.len(10.0).max(5.0);
    let (from, to) = (rect.left() + knob, rect.right() - knob);
    let y = rect.center().y;
    let x = from + (to - from) * (level - 1) as f32 / (TOP - 1) as f32;
    let tall = fit.len(8.0).max(3.0);
    let painter = ui.painter();
    let groove = Rect::from_min_max(pos2(rect.left(), y - tall / 2.0), pos2(rect.right(), y + tall / 2.0));
    painter.rect_filled(groove, tall / 2.0, kit::look().track);
    painter.rect_stroke(groove, tall / 2.0, Stroke::new(1.0, kit::look().line), StrokeKind::Outside);
    painter.rect_filled(groove.with_max_x(x), tall / 2.0, kit::accent());
    painter.circle_filled(pos2(x, y), knob, kit::accent());
    if response.has_focus() {
        painter.circle_stroke(pos2(x, y), knob + 3.0, Stroke::new(1.5, kit::look().accent_hover));
    }
    let mut asked = None;
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.clicked() || response.dragged()) {
        let part = ((at.x - from) / (to - from)).clamp(0.0, 1.0);
        asked = Some(1 + (part * (TOP - 1) as f32).round() as u32);
    }
    if response.has_focus() {
        let step = ui.input(|i| i32::from(i.key_pressed(Key::ArrowRight)) - i32::from(i.key_pressed(Key::ArrowLeft)));
        if step != 0 {
            asked = Some(level.saturating_add_signed(step).clamp(1, TOP));
        }
    }
    response.on_hover_cursor(CursorIcon::PointingHand);
    asked
}
