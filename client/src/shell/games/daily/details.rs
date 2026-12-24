//! The hand clicked on the board, laid out again: what you all got, what Mr.
//! Walrus had, and what each did with it.

use banada_core::{
    blackjack::Card,
    hands::{Row, HANDS},
};
use banada_ui::{self as kit, buddy::Dressed};
use eframe::egui::{self, pos2, text::LayoutJob, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, TextFormat, UiBuilder};

use super::{
    board::script,
    pieces::{self, Face},
    words::did,
    Daily,
};
use crate::shell::games::{
    cards,
    full_table::{ink, labels, Places},
    tabletop,
};

/// The cards everyone was dealt: a split moved the second to the last hand.
fn dealt(rows: &[(Row, Face)], i: usize) -> Option<Vec<Card>> {
    let played = rows.iter().find_map(|(row, _)| row.hands.get(i))?;
    let hands = &played.round.hands;
    let second = if hands.len() > 1 { hands.last().and_then(|h| h.cards.first()) } else { hands.first().and_then(|h| h.cards.get(1)) };
    Some(hands.first().and_then(|h| h.cards.first()).into_iter().chain(second).copied().collect())
}

/// Won, lost and even as they are written.
fn gained(gain: i64) -> (String, Color32) {
    match gain {
        1.. => (format!("+{gain}"), ink::MINT),
        0 => ("0".to_owned(), ink::CYAN),
        _ => (gain.to_string(), ink::MUTED),
    }
}

impl Daily {
    /// The picked hand in `column` (units).
    pub(super) fn details(&mut self, ui: &mut egui::Ui, places: &Places, column: Rect, rows: &[(Row, Face)]) {
        let i = self.picked.min(HANDS - 1);
        let (x, y, wide) = (column.left(), column.top(), column.width());
        script(ui, places, x, y, wide, &format!("Hand {}", i + 1), ink::CYAN);
        // He drew furthest where somebody stayed in.
        let walrus = rows.iter().filter_map(|(row, _)| row.hands.get(i)).map(|p| &p.round.dealer).max_by_key(|d| d.len());
        let (Some(start), Some(walrus)) = (dealt(rows, i), walrus) else { return };

        let w = places.pick(78.0, 50.0);
        let heading = y + places.pick(58.0, 36.0);
        let size = places.pick(14.5, 12.0);
        let label = labels::mono(places, size, 0.08, true);
        let got = format!("You all got {}", cards::total_words(&start));
        let had = format!("Walrus had {}", cards::total_words(walrus));
        for (words, at, align) in [(got, x, Align2::LEFT_CENTER), (had, column.right(), Align2::RIGHT_CENTER)] {
            let r = labels::line(ui.painter(), places, at, heading + size / 2.0, align, wide / 2.0, &words, &label, ink::MUTED);
            tabletop::named(ui, r, &words);
        }

        let top = heading + places.pick(26.0, 18.0);
        let card = |scene: &mut crate::shell::games::full_table::Scene, ui: &egui::Ui, id: (usize, u8, usize), left: f32, face: Card| {
            scene.card(ui.painter(), places, id, Rect::from_min_size(pos2(left, top), vec2(w, w * 1.4)), Some(face), false);
        };
        for (n, c) in start.iter().enumerate() {
            card(&mut self.felt.scene, ui, (i, 0, n), x + n as f32 * w * 1.08, *c);
        }
        // His lie over each other if he drew many.
        let room = wide - 2.08 * w - places.pick(40.0, 20.0) - w;
        let gaps = walrus.len().saturating_sub(1).max(1) as f32;
        let step = (w * 1.08).min(room / gaps);
        for (n, c) in walrus.iter().enumerate() {
            let left = column.right() - w - step * (walrus.len() - 1 - n) as f32;
            card(&mut self.felt.scene, ui, (i, 1, n), left, *c);
        }

        // Everybody, the best of this hand first.
        let mut order: Vec<&(Row, Face)> = rows.iter().collect();
        order.sort_by_key(|(row, _)| std::cmp::Reverse(row.hands.get(i).map_or(i64::MIN, |p| p.gain)));
        let from = top + w * 1.4 + places.pick(18.0, 10.0);
        let list = places.area(Rect::from_min_max(pos2(x, from), pos2(column.right(), column.bottom().max(from + 40.0))));
        let mut child = ui.new_child(UiBuilder::new().id_salt("daily-did").max_rect(list));
        child.set_clip_rect(list.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt(("daily-did", i)).auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            for (row, face) in order {
                let mine = row.key == self.who;
                let played = row.hands.get(i);
                let line = played.map_or_else(|| "was out of chips".to_owned(), did);
                entry(ui, places, face, mine, &line, played.map(|p| gained(p.gain)));
            }
        });
    }
}

/// Buddy, "Kim hit, got a 4 for 20", and what it came to.
fn entry(ui: &mut egui::Ui, places: &Places, face: &Face, mine: bool, line: &str, gain: Option<(String, Color32)>) {
    let size = places.font(places.pick(17.0, 14.0));
    let buddy = places.len(places.pick(52.0, 36.0));
    let number = places.len(places.pick(64.0, 48.0));
    let gap = places.len(places.pick(14.0, 9.0));
    let pad = places.len(places.pick(6.0, 3.0));
    let width = ui.available_width();
    let format = |font: FontId, color| TextFormat { font_id: font, color, line_height: Some(size * 1.25), ..Default::default() };
    let mut job = LayoutJob::default();
    job.append(&face.owner, 0.0, format(kit::text_strong(size), if mine { ink::CYAN } else { ink::WARM }));
    job.append(&format!(" {line}"), 0.0, format(kit::text_medium(size), ink::TEXT));
    job.wrap.max_width = (width - buddy - number - 2.0 * gap).max(1.0);
    let galley = ui.painter().layout_job(job);
    let (rect, _) = ui.allocate_exact_size(vec2(width, galley.size().y.max(buddy) + 2.0 * pad), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    let foot = pos2(rect.left() + buddy / 2.0, rect.center().y + buddy * 0.41);
    pieces::stand(painter, &Dressed { crown: false, ..face.buddy }, foot, buddy, false);
    painter.galley(pos2(rect.left() + buddy + gap, rect.center().y - galley.size().y / 2.0), galley, ink::TEXT);
    let mut said = format!("{} {line}", face.owner);
    if let Some((words, color)) = gain {
        let style = labels::mono(places, places.pick(20.0, 16.0), 0.0, false);
        tabletop::words(painter, pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, number, &words, &style, color);
        said = format!("{said}, {words}");
    }
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, Color32::from_rgba_premultiplied(31, 34, 49, 85)));
    tabletop::named(ui, rect, &said);
}
