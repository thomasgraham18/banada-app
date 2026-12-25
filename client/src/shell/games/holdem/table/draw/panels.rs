//! The list of the nine hands over the table, with yours marked. A click
//! anywhere, Escape, Space or H puts it away.

use banada_core::holdem::Card;
use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Key, Order, Rect, Sense, Stroke, StrokeKind};

use super::{Input, Phase, Pressed, Table};
use crate::shell::games::{
    full_table::{ink, labels, places::Places, poker::small_card, rack},
    holdem::words,
    tabletop as tt,
};

/// Rank (1 is the ace) and suit, five of them, and how many of them count;
/// with what makes the hand, in the order of `words::HANDS`.
type Row = (&'static str, [(u8, u8); 5], usize);
const ROWS: [Row; 9] = [
    ("five in a row, one suit", [(9, 0), (10, 0), (11, 0), (12, 0), (13, 0)], 5),
    ("four of one rank", [(8, 0), (8, 1), (8, 2), (8, 3), (4, 0)], 4),
    ("three and a pair", [(12, 0), (12, 1), (12, 3), (5, 0), (5, 2)], 5),
    ("five of one suit", [(2, 1), (5, 1), (8, 1), (11, 1), (13, 1)], 5),
    ("five in a row", [(5, 0), (6, 3), (7, 1), (8, 2), (9, 0)], 5),
    ("three of one rank", [(7, 0), (7, 1), (7, 3), (13, 0), (2, 2)], 3),
    ("two pairs", [(13, 0), (13, 2), (9, 1), (9, 3), (8, 3)], 4),
    ("two of one rank", [(10, 1), (10, 3), (12, 0), (6, 2), (3, 1)], 2),
    ("the highest card counts", [(1, 0), (11, 2), (8, 1), (6, 3), (3, 0)], 1),
];

/// The cards of an example row.
fn example(cards: [(u8, u8); 5]) -> [Card; 5] {
    cards.map(|(rank, suit)| Card(suit * 13 + rank - 1))
}

impl Table {
    /// The reactions, three by two under their key. A click elsewhere or
    /// Escape puts them away.
    pub(super) fn picker(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input) -> Option<Pressed> {
        let (names, ready) = input.picker?;
        let key = places.ask();
        let (w, h, g) = (places.pick(132.0, 118.0), places.pick(32.0, 27.0), places.pick(6.0, 4.0));
        let at = pos2(key.left(), key.bottom() + g);
        let rows = names.len().div_ceil(3) as f32;
        let panel = places.area(Rect::from_min_size(at, vec2(3.0 * w + 4.0 * g, rows * (h + g) + g)));
        let mut pressed = None;
        egui::Area::new(Id::unique("poker-reactions")).order(Order::Foreground).fixed_pos(panel.min).show(ui.ctx(), |ui| {
            ui.allocate_rect(panel, Sense::click());
            ui.painter().rect(panel, places.len(12.0), ink::GROUND, Stroke::new(places.len(1.5).max(1.0), ink::CYAN), StrokeKind::Inside);
            for (i, name) in names.iter().enumerate() {
                let (col, row) = ((i % 3) as f32, (i / 3) as f32);
                let rect = Rect::from_min_size(at + vec2(g + col * (w + g), g + row * (h + g)), vec2(w, h));
                if rack::out_button(ui, places, rect, name, name, ready) {
                    pressed = Some(Pressed::Pick(i));
                }
            }
        });
        let outside = |i: &egui::InputState| i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| !panel.contains(p) && !places.area(key).contains(p));
        if pressed.is_none() && (ui.input(outside) || rack::typed(ui, Key::Escape)) {
            pressed = Some(Pressed::ShutPicker);
        }
        pressed
    }

    pub(super) fn panels(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input) {
        if !self.list {
            return;
        }
        // Nothing else listens while it is open.
        rack::keys_off(ui.ctx(), false);
        let away = [Key::Escape, Key::Space, Key::H].into_iter().any(|k| rack::typed(ui, k));
        rack::keys_off(ui.ctx(), true);
        let held = self.show.mine();
        let cards = [held, self.show.board()].concat();
        let own = (matches!(input.phase, Phase::Hand) && held.len() == 2).then(|| words::category(&banada_core::holdem::words_so_far(&cards))).flatten();
        let page = places.rect;
        let mut clicked = false;
        egui::Area::new(Id::unique("poker-hands")).order(Order::Foreground).fixed_pos(page.min).show(ui.ctx(), |ui| {
            let behind = ui.allocate_rect(page, Sense::click());
            clicked = behind.clicked();
            let painter = ui.painter();
            painter.rect_filled(page, 0, Color32::from_rgba_unmultiplied(7, 11, 31, 160));
            // The drawing's panel, smaller if the window has no room for it.
            let (row, card, name_w, what_w, gap, pad, head) = places.pick((46.0, vec2(27.0, 36.0), 150.0, 180.0, 18.0, vec2(26.0, 20.0), 44.0), (34.0, vec2(21.0, 28.0), 108.0, 140.0, 12.0, vec2(16.0, 12.0), 36.0));
            let wide = 5.0 * card.x + 4.0 * 4.0 + gap + name_w + gap + what_w + 20.0;
            let size = vec2(wide, head + row * 9.0) + 2.0 * pad;
            let s = places.s.min(page.width() * 0.96 / size.x).min(page.height() * 0.96 / size.y);
            let area = Rect::from_center_size(page.center(), size * s);
            painter.rect(area, 14.0 * s, ink::GROUND, Stroke::new(2.0 * s, ink::CYAN), StrokeKind::Inside);
            let at = |x: f32, y: f32| area.min + vec2(pad.x + x, pad.y + y) * s;
            let title = painter.layout_no_wrap("Hands, best to worst".to_owned(), kit::script(places.pick(32.0, 24.0) * s), ink::WARM);
            let title_at = Rect::from_min_size(at(0.0, 0.0), title.size());
            painter.galley(title_at.min, title, ink::WARM);
            tt::named(ui, title_at, "Hands, best to worst");
            for (i, (what, shown, count)) in ROWS.iter().enumerate() {
                let y = head + row * i as f32;
                let yours = own == Some(i);
                let line = Rect::from_min_max(at(0.0, y + 1.0), at(wide, y + row - 1.0));
                if yours {
                    ui.painter().rect(line, 9.0 * s, Color32::from_rgb(0x12, 0x30, 0x63), Stroke::new(1.5 * s, ink::VIOLET), StrokeKind::Inside);
                }
                for (k, c) in example(*shown).into_iter().enumerate() {
                    let min = at(10.0 + k as f32 * (card.x + 4.0), y + (row - card.y) / 2.0);
                    small_card(ui.painter(), places, Rect::from_min_size(min, card * s), c, k >= *count);
                }
                let x = 10.0 + 5.0 * card.x + 16.0 + gap;
                let name = words::HANDS[i];
                let what = if yours { "you have this" } else { *what };
                let mut style = labels::sans(places, places.pick(15.0, 12.0));
                style.font = kit::text_strong((places.pick(15.0, 12.0) * s).max(tt::LEAST_WORDS));
                let mid = y + row / 2.0;
                let a = tt::words(ui.painter(), at(x, mid), Align2::LEFT_CENTER, name_w * s, name, &style, ink::CYAN);
                style.font = kit::text_medium((places.pick(15.0, 12.0) * s).max(tt::LEAST_WORDS));
                let b = tt::words(ui.painter(), pos2(at(x + name_w + gap, mid).x, at(x, mid).y), Align2::LEFT_CENTER, what_w * s, what, &style, ink::TEXT);
                tt::named(ui, a.union(b), &format!("{name}: {what}"));
            }
        });
        if away || clicked {
            self.list = false;
            ui.ctx().request_repaint();
        }
    }
}
