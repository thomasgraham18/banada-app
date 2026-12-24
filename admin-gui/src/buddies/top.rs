//! The places along the top, the picked friend's purse, and everyone.

use banada_ui::{buddy::paint_ice, fit::soft, mono_bold, sprite::Pose, sticker::Sticker, text_strong};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::{
    animal::drawn,
    art,
    draft::{words, Draft},
    style::{self, faint, K},
    Place, Shown,
};

const PLACES: [(Place, &str, Color32, Sticker); 3] = [
    (Place::Buddies, "Buddies", style::CY, Sticker::IglooAwake),
    (Place::Village, "Village", style::AM, Sticker::SnowLantern),
    (Place::Market, "Snow Market", style::MI, Sticker::MarketStall),
];

/// The strip of places. Returns where it ends.
pub fn places(ui: &mut egui::Ui, k: K, small: bool, bar: Rect, now: Place) -> (Option<Place>, f32) {
    let painter = ui.painter().clone();
    let font = k.font(mono_bold, 13.5);
    let text = |words: &str| painter.layout_job(banada_ui::spaced_job(&words.to_uppercase(), font.clone(), style::MUT, 0.12));
    let widths: Vec<f32> = PLACES
        .iter()
        .map(|(place, words, ..)| {
            if small && *place != now {
                k.l(66.0)
            } else {
                text(words).size().x + k.l(if small { 16.0 + 46.0 + 11.0 + 16.0 } else { 14.0 + 46.0 + 11.0 + 20.0 })
            }
        })
        .collect();
    let all = Rect::from_min_size(bar.min, vec2(widths.iter().sum(), bar.height()));
    painter.rect_stroke(all, k.l(16.0), Stroke::new(k.l(1.5).max(1.0), style::EDGE), StrokeKind::Inside);
    let mut x = all.left();
    let mut picked = None;
    for ((place, name, color, picture), wide) in PLACES.into_iter().zip(widths) {
        let rect = Rect::from_min_size(pos2(x, all.top()), vec2(wide, all.height()));
        x += wide;
        let response = ui.interact(rect, ui.scope_id().with(("place", name)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, place == now, name));
        let chosen = place == now;
        let ink = if chosen { color } else if response.hovered() || response.has_focus() { style::TX } else { style::MUT };
        if chosen {
            soft(&painter, rect, k.l(15.0), faint(color, 0.45), k.l(16.0), false);
            soft(&painter, rect, k.l(15.0), faint(color, 0.18), k.l(13.0), true);
            painter.rect_stroke(rect, k.l(15.0), Stroke::new(k.l(2.0).max(1.0), color), StrokeKind::Inside);
        }
        let shown_words = !small || chosen;
        let art_x = if shown_words { rect.left() + k.l(if small { 16.0 } else { 14.0 }) } else { rect.center().x - k.l(23.0) };
        art::thing(&painter, picture, Rect::from_min_size(pos2(art_x, rect.center().y - k.l(20.0)), k.v(46.0, if small { 36.0 } else { 40.0 })), 1.0);
        if shown_words {
            let galley = text(name);
            let at = pos2(art_x + k.l(57.0), rect.center().y - galley.size().y / 2.0);
            painter.galley_with_override_text_color(at, galley, ink);
        }
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            picked = Some(place);
        }
    }
    (picked, all.right())
}

/// The picked friend's treats and shells, at the right of the bar.
pub fn purse(ui: &mut egui::Ui, s: &Shown, bar: Rect, draft: &Draft) {
    let k = s.k;
    let Some(purse) = &draft.base.purse else { return };
    let painter = ui.painter();
    let y = bar.center().y;
    let whose = if s.own { "YOUR SHELLS".to_owned() } else { format!("{}\u{2019}S SHELLS", s.who.to_uppercase()) };
    let label = k.line(painter, pos2(bar.right(), y - k.l(13.0)), Align::Max, mono_bold, 11.0, 0.14, style::MUT, 0.0, &whose);
    let number = k.line(painter, pos2(bar.right(), y + k.l(9.0)), Align::Max, mono_bold, 24.0, 0.0, style::TX, 0.0, &words(purse.shells));
    let mut x = label.left().min(number.left()) - k.l(8.0);
    art::thing(painter, Sticker::Shell, Rect::from_min_max(pos2(x - k.l(46.0), y - k.l(17.0)), pos2(x, y + k.l(17.0))), 1.0);
    x -= k.l(46.0 + 16.0);
    if s.small {
        return;
    }
    for (n, what) in [(purse.jellies, Sticker::Jelly), (purse.salmon, Sticker::Salmon), (purse.sardines, Sticker::Sardine)] {
        let rect = k.line(painter, pos2(x, y), Align::Max, mono_bold, 17.0, 0.0, style::TX, 0.0, &n.to_string());
        x = rect.left() - k.l(5.0);
        art::thing(painter, what, Rect::from_min_max(pos2(x - k.l(30.0), y - k.l(11.0)), pos2(x, y + k.l(11.0))), 1.0);
        x -= k.l(30.0 + 16.0);
    }
}

/// One in the list.
pub struct Entry {
    pub key: String,
    pub who: String,
    pub under: String,
    pub tag: Option<(&'static str, Color32)>,
    pub pretend: bool,
}

/// Everyone, down the side, or along the top in a small window. Returns the
/// one clicked.
#[allow(clippy::too_many_arguments)]
pub fn people(ui: &mut egui::Ui, k: K, small: bool, rect: Rect, list: &[Entry], picked: &str, problem: Option<&str>, draft_of: impl Fn(&str) -> Option<Draft>) -> Option<String> {
    let mut clicked = None;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.expand2(k.v(10.0, 0.0))));
    let ui = &mut child;
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    if small {
        // A plain mouse wheel moves along the row too.
        ui.style_mut().always_scroll_the_only_direction = true;
        let row = egui::ScrollArea::horizontal().id_salt("everyone").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(k.l(10.0));
                // First, so that it isn't off the end of the row.
                if let Some(why) = problem {
                    let (at, _) = ui.allocate_exact_size(k.v(340.0, 62.0), Sense::hover());
                    k.say(ui, at.min + k.v(0.0, 4.0), at.width(), 12.5, style::AM, why);
                    ui.add_space(k.l(10.0));
                }
                for entry in list {
                    let font = |of: fn(f32) -> egui::FontId, units: f32| k.font(of, units);
                    let wide = |words: &str, font: egui::FontId| ui.painter().layout_no_wrap(words.to_owned(), font, style::TX).size().x;
                    let words = wide(&entry.who, font(text_strong, 14.5)).max(wide(&entry.under, font(banada_ui::text_medium, 13.0)));
                    let tag = entry.tag.map_or(0.0, |(t, _)| wide(&t.to_uppercase(), font(mono_bold, 10.5)) + k.l(24.0));
                    let size = vec2(k.l(5.0 + 44.0 + 8.0 + 10.0) + words + tag, k.l(54.0));
                    ui.add_space(k.l(2.0));
                    let (rect, _) = ui.allocate_exact_size(size + k.v(2.0, 8.0), Sense::hover());
                    let rect = Rect::from_min_size(rect.min + k.v(0.0, 4.0), size);
                    if one(ui, k, true, rect, entry, entry.key == picked, draft_of(&entry.key)) {
                        clicked = Some(entry.key.clone());
                    }
                }
            });
        });
        let (at, all) = (row.state.clamped_offset().x, row.content_size.x - row.inner_rect.width());
        style::goes_on(ui.painter(), k, row.inner_rect, at > 1.0, at < all - 1.0);
        return clicked;
    }
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), k.l(29.0)), Sense::hover());
    k.label(ui.painter(), pos2(head.left() + k.l(10.0), head.top() + k.l(8.0)), Align::Min, 12.5, style::CY, "Everyone");
    egui::ScrollArea::vertical().id_salt("everyone").auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(k.l(4.0));
        if let Some(why) = problem {
            let at = ui.cursor().min + k.v(10.0, 4.0);
            let high = k.say(ui, at, ui.available_width() - k.l(20.0), 13.5, style::AM, why);
            ui.allocate_exact_size(vec2(ui.available_width(), high + k.l(14.0)), Sense::hover());
        }
        for (i, entry) in list.iter().enumerate() {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), k.l(82.0)), Sense::hover());
            let rect = Rect::from_min_size(row.min + k.v(10.0, 0.0), vec2(row.width() - k.l(20.0), k.l(74.0)));
            let next_pretend = list.get(i + 1).is_some_and(|n| n.pretend);
            if entry.key != picked && !entry.pretend && !next_pretend {
                style::rule(ui.painter(), egui::Rangef::new(rect.left() + k.l(10.0), rect.right() - k.l(10.0)), rect.bottom() + k.l(5.0));
            }
            if ui.is_rect_visible(row) && one(ui, k, false, rect, entry, entry.key == picked, draft_of(&entry.key)) {
                clicked = Some(entry.key.clone());
            }
        }
        if list.len() == 1 && problem.is_none() {
            let at = ui.cursor().min + k.v(10.0, 8.0);
            let note = "No buddies yet. A friend\u{2019}s buddy shows up here once their Banada has written to the site.";
            k.say(ui, at, ui.available_width() - k.l(20.0), 13.5, style::MUT, note);
        }
    });
    clicked
}

fn one(ui: &mut egui::Ui, k: K, small: bool, rect: Rect, entry: &Entry, chosen: bool, draft: Option<Draft>) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("who", entry.key.as_str())), Sense::click());
    let name = match entry.tag {
        Some((tag, _)) => format!("{}, {}, {tag}", entry.who, entry.under),
        None => format!("{}, {}", entry.who, entry.under),
    };
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, &name));
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter();
    let color = draft.as_ref().map_or(style::CY, super::card::colour_of);
    let radius = k.l(16.0);
    if chosen {
        soft(painter, rect, radius, faint(color, 0.45), k.l(16.0), false);
        soft(painter, rect, radius, faint(color, 0.14), k.l(14.0), true);
        painter.rect_stroke(rect, radius, Stroke::new(k.l(1.5).max(1.0), color), StrokeKind::Inside);
    } else if entry.pretend {
        banada_ui::fit::dashed(painter, rect.shrink(1.0), radius, 1.0, style::EDGE);
    }
    let side = k.l(if small { 44.0 } else { 62.0 });
    let left = rect.left() + k.l(if small { 5.0 } else { 7.0 });
    let picture = Rect::from_min_size(pos2(left, rect.center().y - side / 2.0), vec2(side, side));
    match draft.as_ref().and_then(|d| d.look.as_ref().map(|l| drawn(l, d.base.natural))) {
        Some(d) => art::buddy(painter, &d, picture.shrink(k.l(2.0)), 1.0, 1.0),
        None => paint_ice(painter, picture.shrink(side * 0.18), 0, Pose::default()),
    }
    let x = picture.right() + k.l(if small { 8.0 } else { 12.0 });
    let mut right = rect.right() - k.l(if small { 10.0 } else { 11.0 });
    if let Some((tag, ink)) = entry.tag {
        let galley = painter.layout_job(banada_ui::spaced_job(&tag.to_uppercase(), k.font(mono_bold, 10.5), ink, 0.08));
        let at = Rect::from_min_size(pos2(right - galley.size().x - k.l(12.0), rect.center().y - k.l(10.0)), vec2(galley.size().x + k.l(12.0), k.l(20.0)));
        painter.rect_stroke(at, k.l(6.0), Stroke::new(1.0, ink), StrokeKind::Inside);
        painter.galley(at.center() - galley.size() / 2.0, galley, ink);
        right = at.left() - k.l(6.0);
    }
    let ink = if hot && !chosen { color } else { style::TX };
    let room = right - x + 1.0;
    k.line(painter, pos2(x, rect.center().y - k.l(9.0)), Align::Min, text_strong, if small { 14.5 } else { 16.0 }, 0.0, ink, room, &entry.who);
    k.line(painter, pos2(x, rect.center().y + k.l(11.0)), Align::Min, banada_ui::text_medium, 13.0, 0.0, style::MUT, room, &entry.under);
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
