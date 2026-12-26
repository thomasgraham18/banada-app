//! The six tabs standing on the village, and the two rows of slots under it.

use banada_ui::{camos::{self, Camo}, paint, pieces, sprite::Pose, tag_frame::Tag, tip::Tip as _, wares};
use eframe::egui::{CornerRadius, FontId, StrokeKind};

use super::{
    pick::{Has, Row},
    *,
};

/// The least slots a row has, taken or not.
const LEAST: usize = 12;

/// A quiet edge: a slot's, or that of a tab behind.
fn edge() -> Color32 {
    kit::look().line.lerp_to_gamma(kit::look().ground, 0.5)
}

// ------------------------------------------------------------------ Tabs ---

fn picture(tab: Tab) -> Sticker {
    match tab {
        Tab::New => Sticker::PaperStar,
        Tab::Wear => Sticker::AuroraScarf,
        Tab::Corner => Sticker::IconHome,
        // A card in a camo is painted instead.
        Tab::Games | Tab::Camos => Sticker::IconGames,
        Tab::Village => Sticker::FlagMint,
        Tab::Together => Sticker::Bandstand,
    }
}

/// The tabs along the foot of `rect`, the chosen one open to what is under it.
/// The one pressed.
pub(super) fn tabs(ui: &mut egui::Ui, size: Size, rect: Rect, chosen: Tab, desk: &Desk) -> Option<Tab> {
    let narrow = size.narrow();
    let px = |units: f32| size.px(units);
    let (left, gap, before, after, between, units) = if narrow { (10.0, 5.0, 8.0, 13.0, 7.0, 16.0) } else { (18.0, 8.0, 14.0, 24.0, 12.0, 18.0) };
    let art = |on: bool| match (narrow, on) {
        (false, true) => size.fit(Pos2::ZERO).vec(54.0, 50.0),
        (false, false) => size.fit(Pos2::ZERO).vec(46.0, 42.0),
        (true, true) => size.fit(Pos2::ZERO).vec(40.0, 38.0),
        (true, false) => size.fit(Pos2::ZERO).vec(36.0, 34.0),
    };
    let glow = desk.dressed().buddy.glow;
    type Laid = (Tab, Option<std::sync::Arc<egui::Galley>>, f32);
    let lay = |all: bool| -> (Vec<Laid>, f32) {
        let tabs: Vec<_> = Tab::ALL
            .into_iter()
            .map(|tab| {
                let on = tab == chosen;
                let words = (all || on).then(|| ui.painter().layout_no_wrap(tab.label().to_owned(), size.font(text_strong, units), Color32::PLACEHOLDER));
                let wide = px(before) + art(on).x + words.as_ref().map_or(px(before), |w| px(between) + w.size().x + px(after));
                (tab, words, wide)
            })
            .collect();
        let wide = px(left) + tabs.iter().map(|t| t.2).sum::<f32>() + px(gap) * (tabs.len() - 1) as f32;
        (tabs, wide)
    };
    let mut laid = lay(true);
    if laid.1 > rect.width() {
        laid = lay(false);
    }
    let border = px(2.0).max(1.5);
    let round = px(9.0).round() as u8;
    let round = CornerRadius { nw: round, ne: round, sw: 0, se: 0 };
    let mut x = rect.left() + px(left);
    let mut pressed = None;
    for (tab, words, wide) in laid.0 {
        let on = tab == chosen;
        let top = rect.top() + if on { 0.0 } else { px(10.0) };
        let place = Rect::from_min_max(pos2(x, top), pos2(x + wide, rect.bottom()));
        x = place.right() + px(gap);
        let response = ui.interact(place, ui.scope_id().with(("market-tab", tab.label())), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tab.label()));
        let hot = response.hovered();
        // The chosen one goes over the village's own edge; the others end on it.
        let foot = rect.bottom() + if on { border } else { 0.0 };
        let painter = ui.painter().with_clip_rect(Rect::from_min_max(pos2(place.left() - 2.0, top - 2.0), pos2(place.right() + 2.0, foot)).intersect(ui.clip_rect()));
        let (fill, line, ink) = match (on, hot) {
            (true, _) => (kit::backdrop::MARKET_SKY, kit::accent(), kit::backdrop::INK),
            (false, true) => (kit::look().surface, kit::look().line, kit::pal::text()),
            (false, false) => (kit::look().surface, edge(), kit::pal::muted()),
        };
        let shape = Rect::from_min_max(place.min, pos2(place.right(), foot + px(12.0)));
        painter.rect_filled(shape, round, fill);
        painter.rect_stroke(shape, round, Stroke::new(border, line), StrokeKind::Inside);
        let box_ = art(on);
        let square = Rect::from_min_size(pos2(place.left() + px(before), place.center().y - box_.y / 2.0), box_);
        let what = if tab == Tab::Village { wares::decor(banada_core::village::Decor::Flag, glow) } else { picture(tab) };
        if tab == Tab::Camos {
            let tall = square.height();
            let card = Rect::from_center_size(square.center(), vec2(tall * 84.0 / 118.0, tall));
            let best = Camo::ALL.into_iter().rfind(|c| crate::games::camos::earned(desk.igloo.get(), *c)).unwrap_or(Camo::Yeti);
            camos::paint_back(ui.painter(), card, best, Pose::default());
        } else {
            kit::sticker::paint(ui.painter(), square, what);
        }
        if let Some(words) = &words {
            let at = pos2(square.right() + px(between), place.center().y - words.size().y / 2.0);
            ui.painter().galley_with_override_text_color(at, words.clone(), ink);
        }
        pieces::focus_ring(ui.painter(), size, place, &response);
        let response = if words.is_none() { response.tip(tab.label()) } else { response };
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
            pressed = Some(tab);
        }
    }
    pressed
}

// ----------------------------------------------------------------- Slots ---

/// How the two rows lie, in points.
pub(super) struct Grid {
    /// Room for a row's name: beside it, or over it where `over`.
    side: f32,
    over: bool,
    gap: f32,
    cell: Vec2,
    /// Slots to a line, and the lines of each row.
    per_line: usize,
    lines: [usize; 2],
}

impl Grid {
    pub(super) fn of(size: Size, width: f32, rows: &[Row; 2]) -> Grid {
        let px = |units: f32| size.px(units);
        let over = size.shape == Shape::Tiny;
        let (high, side, gap) = match size.shape {
            Shape::Vast => (104.0, 130.0, 8.0),
            Shape::Usual => (92.0, 130.0, 8.0),
            Shape::Narrow => (76.0, 84.0, 6.0),
            Shape::Tiny => (76.0, 0.0, 6.0),
        };
        let (side, gap, high) = (px(side), px(gap), px(high));
        let beside = if over { 0.0 } else { gap };
        let room = width - side - beside;
        let each = |n: usize| (room - gap * (n - 1) as f32) / n as f32;
        let longest = rows.iter().map(|r| r.picks.len()).max().unwrap_or(0).max(LEAST);
        // Room for a shell and "1,200". Below it the rows go on to more lines.
        let least = px(54.0).max(44.0);
        let per_line = (1..=longest).rev().find(|n| each(*n) >= least).unwrap_or(1);
        let cell = vec2(each(per_line).min(high * 1.9), high);
        let lines = [0, 1].map(|i| rows[i].picks.len().max(1).div_ceil(per_line));
        Grid { side: side + beside, over, gap, cell, per_line, lines }
    }

    fn label_tall(&self) -> f32 {
        if self.over { self.cell.y * 0.34 } else { 0.0 }
    }

    pub(super) fn tall(&self) -> f32 {
        let lines = (self.lines[0] + self.lines[1]) as f32;
        lines * self.cell.y + (lines - 1.0) * self.gap + 2.0 * self.label_tall()
    }

    /// The rows from `at` down. The thing pressed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(&self, ui: &mut egui::Ui, size: Size, at: Pos2, rows: &[Row; 2], picked: Option<&Pick>, desk: &Desk, shelf: &Shelf, now: Now) -> Option<Pick> {
        let mut pressed = None;
        let mut y = at.y;
        for (row, lines) in rows.iter().zip(self.lines) {
            let tall = lines as f32 * (self.cell.y + self.gap) - self.gap;
            let (place, top) = if self.over {
                (Rect::from_min_size(pos2(at.x, y), vec2(self.per_line as f32 * (self.cell.x + self.gap), self.label_tall())), y + self.label_tall())
            } else {
                (Rect::from_min_size(pos2(at.x, y), vec2(self.side - self.gap, tall)), y)
            };
            label(ui, size, place, row);
            for i in 0..lines * self.per_line {
                let (line, column) = (i / self.per_line, i % self.per_line);
                let corner = pos2(at.x + self.side + column as f32 * (self.cell.x + self.gap), top + line as f32 * (self.cell.y + self.gap));
                let place = Rect::from_min_size(corner, self.cell);
                match row.picks.get(i) {
                    Some(pick) => {
                        if slot(ui, size, place, pick, picked == Some(pick), desk, shelf, now) {
                            pressed = Some(pick.clone());
                        }
                    }
                    None => {
                        ui.painter().rect_stroke(place, size.px(7.0), Stroke::new(size.px(2.0).max(1.0), kit::look().line_soft), StrokeKind::Inside);
                    }
                }
            }
            y = top + tall + self.gap;
        }
        pressed
    }
}

/// A row's name, on two lines where it is long.
fn label(ui: &mut egui::Ui, size: Size, place: Rect, row: &Row) {
    let mut job = kit::spaced_job(&row.label.to_uppercase(), size.font(mono_bold, 14.0), kit::accent(), if size.narrow() { 0.0 } else { 0.06 });
    job.wrap.max_width = place.width();
    job.wrap.max_rows = 3;
    let galley = ui.painter().layout_job(job);
    let rect = Rect::from_min_size(pos2(place.left(), place.center().y - galley.size().y / 2.0), galley.size());
    ui.painter().galley(rect.min, galley, kit::accent());
    let response = ui.interact(rect, ui.scope_id().with(("row", row.label)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, row.label));
    if !row.tip.is_empty() {
        response.tip(&row.tip);
    }
}

/// The small line under a thing.
enum Under {
    Price(String, bool),
    Good(&'static str),
    Quiet(String),
}

fn under(pick: &Pick, desk: &Desk, shelf: &Shelf, now: Now) -> Under {
    let save = desk.igloo.get();
    let percent = |full: Option<f32>| full.map_or(Under::Quiet("Waiting".into()), |f| Under::Quiet(format!("{}%", (f * 100.0 + 0.001).floor())));
    match pick {
        Pick::Once(once) => Under::Price(Shells::from(once.price()).short(), save.shells >= once.price()),
        Pick::Project(project) => {
            let pot = desk.village.pot(*project);
            if save.village.built(*project) || pot.as_ref().is_some_and(|p| p.put >= project.pot()) {
                return Under::Good("Built");
            }
            percent(pot.as_ref().map(|p| pots::share(*project, Some(p))))
        }
        Pick::Goal(goal) => {
            if save.village.raised.contains(goal) {
                return Under::Good("Built");
            }
            percent(desk.village.goal().map(|(_, news)| crate::shell::buddy::goal_bar::fraction(news)))
        }
        _ => match pick.has(desk, shelf, now) {
            Has::No if pick.camo().is_some() => Under::Quiet(pick.camo().map(Pick::opens).unwrap_or_default()),
            Has::Rests => Under::Quiet("Monday".into()),
            Has::Yours => Under::Quiet("Yours".into()),
            Has::InUse => Under::Good(match pick {
                Pick::Item(item) if item.is_worn() => "Wearing",
                Pick::Item(item) if item.is_frame() || rules::tab(*item) == rules::Tab::Games => "In use",
                Pick::Deck(_) | Pick::Chips(_) | Pick::CardCamo(_) | Pick::ChipCamo(_) => "In use",
                _ => "Out",
            }),
            Has::No => {
                let price = pick.price(shelf);
                Under::Price(price.short(), save.shells >= price)
            }
        },
    }
}

/// One thing in its slot. True: it was pressed.
#[allow(clippy::too_many_arguments)]
fn slot(ui: &mut egui::Ui, size: Size, rect: Rect, pick: &Pick, on: bool, desk: &Desk, shelf: &Shelf, now: Now) -> bool {
    let px = |units: f32| size.px(units);
    let name = pick.name(shelf);
    let response = ui.interact(rect, ui.scope_id().with(("slot", format!("{pick:?}"))), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    let painter = ui.painter().clone();
    let line = match () {
        _ if on => kit::accent(),
        _ if response.hovered() => kit::look().line,
        _ => edge(),
    };
    if on {
        pieces::shine(&painter, size, rect, 7.0, kit::accent(), (0.33, 14.0), (0.0, 0.0));
    }
    painter.rect_filled(rect, px(7.0), kit::look().surface);
    if on {
        pieces::shine(&painter, size, rect, 7.0, kit::accent(), (0.0, 0.0), (0.13, 12.0));
    }
    painter.rect_stroke(rect, px(7.0), Stroke::new(px(2.0).max(1.0), line), StrokeKind::Inside);

    // The words along the foot, the picture in what is left.
    let foot = rect.bottom() - px(7.0);
    let units = if size.narrow() { 14.0 } else { 15.0 };
    let words_tall = px(units * 1.25);
    let middle = foot - words_tall / 2.0;
    let room = rect.width() - px(8.0);
    let word = |of: fn(f32) -> FontId, color: Color32, words: &str| {
        let galley = kit::fit::line(&painter, room, kit::fit::LEAST_TEXT, size.font(of, units), 0.0, color, words);
        painter.galley(pos2(rect.center().x, middle) - galley.size() / 2.0, galley, color);
    };
    let mut rests = false;
    match under(pick, desk, shelf, now) {
        Under::Good(words) => word(text_strong, kit::pal::mint(), words),
        Under::Quiet(words) => {
            rests = words == "Monday";
            word(text, kit::pal::muted(), &words);
        }
        Under::Price(words, can) => {
            let color = if can { kit::pal::text_body() } else { kit::pal::muted() };
            let (icon, gap) = if size.narrow() { (vec2(px(20.0), px(15.0)), px(4.0)) } else { (vec2(px(26.0), px(19.0)), px(7.0)) };
            let galley = kit::fit::line(&painter, room - icon.x - gap, kit::fit::LEAST_TEXT, size.font(text, units), 0.0, color, &words);
            let x = rect.center().x - (icon.x + gap + galley.size().x) / 2.0;
            kit::sticker::paint(&painter, Rect::from_min_size(pos2(x, middle - icon.y / 2.0), icon), Sticker::Shell);
            painter.galley(pos2(x + icon.x + gap, middle - galley.size().y / 2.0), galley, color);
        }
    }
    let art = Rect::from_min_max(rect.min + vec2(rect.width() * 0.09, px(if size.narrow() { 5.0 } else { 9.0 })), pos2(rect.right() - rect.width() * 0.09, foot - words_tall - px(if size.narrow() { 2.0 } else { 4.0 })));
    let mut painter = painter;
    // One not reached yet stands back, so the worn and the earned are seen.
    if rests || pick.camo().is_some() && pick.has(desk, shelf, now) == Has::No {
        painter.multiply_opacity(0.35);
    }
    face(&painter, art, pick, desk, shelf);
    pieces::focus_ring(ui.painter(), size, rect, &response);
    response.tip(name).on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The thing's picture, as large as fits in `rect`.
fn face(painter: &Painter, rect: Rect, pick: &Pick, desk: &Desk, shelf: &Shelf) {
    let finishes = &desk.igloo.get().finishes;
    let coat = pick.thing().map_or(0, |t| finishes::shown(finishes, t));
    let sticker = |what: Sticker| kit::finish::paint(painter, coat, None, |p| kit::sticker::paint_in(p, kit::sticker::fitted(rect, what, 0.5), what, Pose::default()));
    match pick {
        Pick::Item(item) if item.is_frame() => Tag::small(painter, *item, &desk.name(), rect.size() * vec2(1.12, 1.0)).paint_in_middle(painter, rect.center(), None),
        Pick::Item(item) => match wares::item(*item) {
            Some(what) => sticker(what),
            None => igloo_art::paint_item(painter, rect, *item),
        },
        Pick::Decor(thing) => sticker(wares::decor(*thing, desk.dressed().buddy.glow)),
        Pick::Once(once) => sticker(wares::once(*once)),
        Pick::Project(project) => sticker(wares::project(*project)),
        Pick::Goal(goal) => sticker(wares::goal(*goal)),
        // A little over its room, so that the letter can be read in the smallest window.
        Pick::Deck(deck) => cards::fan(painter, rect.expand2(vec2(rect.width() * 0.1, 1.5)), &cards::look(desk, *deck), &[("K", 1)]),
        Pick::Chips(set) => cards::piles(painter, rect, *set, None, &[&[0, 0, 0], &[3, 3]]),
        Pick::CardCamo(camo) => cards::fan(painter, rect.expand2(vec2(rect.width() * 0.1, 1.5)), &cards::camo_look(desk, *camo), &[("K", 1)]),
        Pick::ChipCamo(camo) => cards::piles(painter, rect, desk.igloo.get().chip_set, *camo, &[&[1, 1, 1], &[5, 5]]),
        Pick::Stall(_) => {
            if let Some((entry, picture)) = pick.entry(shelf).and_then(|e| Some((e, e.picture.as_deref()?))) {
                let size = super::super::stall::fitted(picture, rect.height(), rect.width());
                super::super::stall::draw(painter, entry, picture, Rect::from_center_size(rect.center(), size), false);
            } else {
                paint::text_elided(painter, rect.left_center(), "…", text_strong(12.0), kit::pal::muted(), rect.width());
            }
        }
    }
}
