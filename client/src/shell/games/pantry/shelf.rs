//! The counter under the line: a bay for each of the three treats, to pick up
//! and drag onto the buddy, to feed, and to buy.

use super::*;

/// A treat's picture, and the gap to its words.
const ART: (f32, f32) = (170.0, 160.0);
const ART_SMALL: (f32, f32) = (96.0, 92.0);
const GAP: f32 = 26.0;

/// Where the treat comes from and what it does.
fn about(treat: Treat) -> &'static str {
    match treat {
        Treat::Sardine if shelved(Game::SnowRun) => "+1 in the jar. The fishing hut brings them.",
        Treat::Sardine => "+1 in the jar. Catch 25 fish in Snow Run to get one.",
        Treat::Salmon => "+3 in the treat jar.",
        Treat::Jelly if shelved(Game::PolarPulse) => "+5 in the jar. Not sold: you get one for growing up.",
        Treat::Jelly => "+5 in the jar. Not sold: grow up or clear Polar Pulse perfectly.",
    }
}

/// Units between Feed and Buy: the tour's frame round Feed fits in it.
const KEYS_APART: f32 = 24.0;
/// Units between a treat's words and its keys.
const OVER_KEYS: f32 = 34.0;
/// Units a small bay gives the tour's ring round Feed, beside and below it.
const RING: f32 = 14.0;

/// 1 while the tour points at Feed, 0 otherwise. Fed, the shelf glides back to
/// its place instead of jumping there.
fn pointed(ui: &egui::Ui) -> f32 {
    let wanted = kit::guide::wanted(ui.ctx(), crate::shell::tour::FEED);
    ui.ctx().animate_bool_with_time(Id::unique("pantry-pointed"), wanted, 0.6)
}

/// Units the tour's arrow needs over Feed besides; 0 while it points elsewhere.
pub(super) fn arrow(ui: &egui::Ui, fit: Fit) -> f32 {
    pointed(ui) * (kit::guide::room(ui.ctx()) / fit.k - OVER_KEYS + 24.0).max(0.0)
}

/// How far down the page goes, in units: no further than the window shows
/// while the tour points at Feed.
pub(super) fn page_foot(ui: &egui::Ui, sheet: &Sheet) -> f32 {
    egui::lerp(sheet.size.y..=sheet.size.y.min(sheet.shown), pointed(ui))
}

impl Pantry {
    /// The treats in their bays and the words under the counter, whose shapes
    /// go in at `counter`. Returns how far down they reach.
    pub(super) fn treats(&mut self, ui: &mut egui::Ui, sheet: &Sheet, desk: &mut Desk, stall: &stall::Stall, stand: Rect, counter: ShapeIdx) -> f32 {
        let fit = sheet.fit;
        let (small, line) = (stall.small, stall.line);
        let gap = if small { 18.0 } else { 30.0 };
        let inset = if small { 16.0 } else { 26.0 };
        let each = (sheet.size.x - 14.0 - 2.0 * inset - 2.0 * gap) / 3.0;
        // The first there is one of is the page's one lit button.
        let lit = Treat::ALL.into_iter().find(|t| t.count(desk.igloo.get()) > 0);
        let mut end: f32 = 0.0;
        let mut bays = [(0.0, 0.0); 3];
        for (i, treat) in Treat::ALL.into_iter().enumerate() {
            let x = inset + i as f32 * (each + gap);
            bays[i] = (x - 10.0, each + 20.0);
            end = end.max(self.treat(ui, fit, desk, treat, Rect::from_min_size(pos2(x, line + 30.0), vec2(each, 0.0)), small, lit == Some(treat), stand));
        }
        let foot = (end + if small { 22.0 + RING * pointed(ui) } else { 32.0 }).max(line + stall.counter);
        ui.painter().set(counter, egui::Shape::Vec(stall.counter(fit, foot, bays)));

        let save = desk.igloo.get();
        let favourite = if save.favourite_known {
            format!("Favourite: {}.", favourite(desk.settings.get()).label())
        } else {
            "Favourite: still a secret.".to_owned()
        };
        let name = desk.name();
        let words = format!("{favourite} {name} doesn't need treats and never goes without. They fill the jar, teach it tricks, and it likes them.");
        let y = if small { foot + 34.0 } else { (foot + 30.0).max(page_foot(ui, sheet) - 34.0) };
        let mut painter = ui.painter().clone();
        // The tour's bar would cut the words in half: they wait until it moves on.
        let there = if !small && y + 16.0 > sheet.shown { 1.0 - pointed(ui) } else { 1.0 };
        painter.multiply_opacity(there);
        let more = fit.two_lines(&painter, sheet.size.x / 2.0, y, Align::Center, text, 23.0, kit::pal::muted(), sheet.size.x, &words);
        let rect = Rect::from_min_max(fit.pos(0.0, y - 16.0), fit.pos(sheet.size.x, y + 16.0 + more));
        let named = ui.interact(rect, ui.scope_id().with("never-hungry"), Sense::hover());
        named.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        y + (more + 30.0) * there
    }

    /// One treat in `place` (units; its height is its own). `small`: the words
    /// stand under the picture. Returns where it ends.
    #[allow(clippy::too_many_arguments)]
    fn treat(&mut self, ui: &mut egui::Ui, fit: Fit, desk: &mut Desk, treat: Treat, place: Rect, small: bool, lit: bool, stand: Rect) -> f32 {
        let painter = ui.painter().clone();
        let have = treat.count(desk.igloo.get());
        let (x, y) = (place.left(), place.top());
        let ready = self.ready(ui.input(|i| i.time));
        let size = if small { ART_SMALL } else { ART };
        let art = fit.rect(x, y, size.0, size.1);

        // Picked up, and let go over the buddy or anywhere else.
        let grab = ui.interact(art, ui.scope_id().with(("treat", treat.label())), if have > 0 && ready { Sense::drag() } else { Sense::hover() });
        grab.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, have > 0 && ready, format!("Pick up {}", treat.label())));
        if grab.drag_started() {
            self.dragging = Some(treat);
        }
        let held = self.dragging == Some(treat);
        let over = grab.hovered() && have > 0 && !held;
        let picture = art.shrink(fit.len(10.0)).translate(vec2(0.0, if over { -fit.len(8.0) } else { 0.0 }));
        let faint = have == 0 || held;
        if faint {
            let mut faded = painter.clone();
            faded.multiply_opacity(0.3);
            igloo_art::paint_food(&faded, picture, food(treat), true);
        } else {
            igloo_art::paint_food(&painter, picture, food(treat), true);
        }
        if have > 0 {
            grab.clone().on_hover_cursor(CursorIcon::Grab);
        }
        if held && grab.drag_stopped() {
            self.dragging = None;
            if let Some(at) = ui.input(|i| i.pointer.latest_pos()).filter(|p| stand.contains(*p)) {
                self.feed(ui, treat, at, desk);
            }
        }

        // How many there are.
        let count = painter.layout_no_wrap(have.to_string(), fit.font(mono, 27.0), kit::pal::warm_white());
        let badge = vec2((count.size().x + fit.len(30.0)).max(fit.len(46.0)), count.size().y + fit.len(4.0));
        let badge = Rect::from_min_size(art.right_bottom() - badge - vec2(0.0, fit.len(4.0)), badge);
        painter.rect_filled(badge, badge.height() / 2.0, kit::look().ground);
        painter.rect_stroke(badge, badge.height() / 2.0, Stroke::new(fit.len(2.0).max(1.0), kit::pal::amber()), egui::StrokeKind::Inside);
        painter.galley(badge.center() - count.size() / 2.0, count, kit::pal::warm_white());

        let gap = if small { 14.0 } else { GAP };
        let (left, top, wide) = (x + size.0 + gap, y + if small { 12.0 } else { 20.0 }, place.width() - size.0 - gap);
        let name = fit.words(&painter, left, top, Align::Min, text_strong, 32.0, 0.0, kit::pal::warm_white(), wide, treat.label());
        let known = desk.igloo.get().favourite_known && treat == favourite(desk.settings.get());
        if known {
            let after = (name.right() - fit.origin.x) / fit.k + 14.0;
            let room = left + wide - after;
            if room > 130.0 {
                fit.label(&painter, after, top, Align::Min, 17.0, kit::pal::mint(), "Favourite");
            }
        }
        let named = ui.interact(name, ui.scope_id().with(("treat-name", treat.label())), Sense::hover());
        named.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{} · {have}", treat.label())));
        let more = fit.two_lines(&painter, left, top + 42.0, Align::Min, text, 23.0, kit::pal::text_body(), wide, about(treat));

        // Level with each other where the words allow.
        // Small: the buttons take the bay's whole width, under the picture too,
        // and the words run to three lines in some bays, so all keep that room.
        // Room over the keys while the tour points at Feed.
        let over = if small { 32.0 } else { OVER_KEYS };
        let buttons = top + 42.0 + more.max(if small { 56.0 } else { 30.0 }) + over + arrow(ui, fit);
        let (left, wide) = if small { (x + RING * pointed(ui), place.width() - RING * pointed(ui)) } else { (left, wide) };
        let mut own = ui.new_child(egui::UiBuilder::new().id_salt(treat.label()).max_rect(ui.max_rect()));
        let tall = 58.0;
        let price = treat.price();
        let both = if price.is_some() { wide.min(300.0) } else { wide.min(130.0) };
        let feed_wide = if price.is_some() { (both - KEYS_APART) * 0.43 } else { both };
        let parts = [Part::Words("Feed")];
        let mut feed = if lit { Button::lit("Feed", &parts) } else { Button::outline("Feed", &parts, kit::accent()) };
        feed.enabled = have > 0 && ready;
        let rect = fit.rect(left, buttons, feed_wide, tall);
        if feed.enabled {
            kit::guide::mark(ui, crate::shell::tour::FEED, rect, kit::guide::Side::Above);
        }
        if fit.button(&mut own, rect, &feed).clicked() {
            self.feed(ui, treat, art.center(), desk);
            // So that the eating is seen.
            ui.scroll_to_rect(stand, None);
        }
        if let Some(price) = price {
            let words = Shells::from(price).short();
            let name = format!("Buy · {words}");
            let parts = [Part::Words("Buy"), Part::Picture(Sticker::Shell, 26.0), Part::Words(&words)];
            let mut buy = Button::outline(&name, &parts, kit::accent());
            buy.enabled = desk.igloo.get().shells >= price;
            buy.gap = 10.0;
            if fit.button(&mut own, fit.rect(left + feed_wide + KEYS_APART, buttons, both - feed_wide - KEYS_APART, tall), &buy).clicked() {
                desk.igloo.update(|s| economy::buy_treat(s, treat));
            }
        }
        buttons + tall
    }
}
