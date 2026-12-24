//! The two cards that lie over the page: "All the cards", with the rules, and
//! "This game", for what is seldom wanted during one.

use banada_core::games_cards::{Card, Face};
use banada_ui::{self as kit, tokens, whiteout_art};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind};

use super::{hand::button, lay, layout::Layout, words, Page, Panel, Whiteout};
use crate::shell::games::{
    full_table::labels,
    room::screens::Asked,
    tabletop::{self as top, Action, Type},
};

/// The rules, in the drawing's words and the few it leaves to the game.
pub(super) const RULES: [&str; 2] = [
    "Match the colour, the number or the picture. The four with every colour go on anything. First one out wins.",
    "Nothing fits? Draw a card. At 10 the storm arrives and the game ends: fewest points wins (a number its own, Slip, Windshift and Snowball 10, the others 20).",
];

/// A card `w` by `h` units in the middle of the page, its title at the top.
/// Returns its left and top edge. It keeps its own clicks.
fn sheet(ui: &mut egui::Ui, at: &Layout, w: f32, h: f32, title: &str) -> (f32, f32) {
    let places = &at.places;
    let (x, y) = (places.cx - w / 2.0, ((places.vh - h) / 2.0).max(0.0));
    let rect = places.area(Rect::from_min_size(pos2(x, y), vec2(w, h)));
    ui.interact(rect, ui.scope_id().with("whiteout-sheet"), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, places.len(18.0), tokens::GROUND);
    painter.rect_stroke(rect, places.len(18.0), Stroke::new(1.0, tokens::LINE), StrokeKind::Inside);
    let size = at.p(32.0, 28.0);
    let style = Type { font: kit::script(places.font(size)), ..labels::sans(places, size) };
    let spot = places.at(pos2(places.cx, y + at.p(26.0, 18.0)));
    let r = top::words(painter, spot, Align2::CENTER_TOP, rect.width() * 0.9, title, &style, tokens::TEXT);
    top::named(ui, r, title);
    (x, y)
}

/// Every card once, as a number of each colour in turn.
fn rows() -> [Vec<Card>; 2] {
    let numbers = (1..=8).map(|n| Card { colour: Some((n - 1) % 4), face: Face::Number(n) }).collect();
    let coloured = [Face::Slip, Face::Windshift, Face::Snowball].into_iter().zip(0..).map(|(face, c)| Card { colour: Some(c), face });
    let wild = [Face::Sky, Face::Blizzard, Face::SledSwap, Face::WalrusSays].into_iter().map(|face| Card { colour: None, face });
    [numbers, coloured.chain(wild).collect()]
}

/// "All the cards" and the rules under them.
fn all(ui: &mut egui::Ui, page: &Page) {
    let at = &page.at;
    let places = &at.places;
    let (number, action, gap) = (at.p(100.0, 66.0), at.p(100.0, 82.0), at.p(8.0, 5.0));
    let pad = at.p(32.0, 22.0);
    let [numbers, actions] = rows();
    let wide = |cards: &[Card], w: f32| cards.len() as f32 * (w + gap) - gap;
    let inner = wide(&numbers, number).max(wide(&actions, action));
    // Too small to say what they do on their faces: said under them.
    let under = places.len(action) < whiteout_art::SAYS_FROM;
    let says = if under { at.p(36.0, 34.0) } else { 0.0 };
    let head = at.p(76.0, 58.0);
    let row = at.p(12.0, 7.0);
    let rules = at.p(96.0, 82.0);
    let h = head + number * 1.5 + row + action * 1.5 + says + at.p(18.0, 10.0) + rules + at.p(14.0, 8.0);
    let (_, y) = sheet(ui, at, inner + 2.0 * pad, h, "All the cards");
    let mut y = y + head;
    for (cards, w) in [(&numbers, number), (&actions, action)] {
        let left = places.cx - wide(cards, w) / 2.0;
        for (i, &card) in cards.iter().enumerate() {
            let rect = Rect::from_min_size(pos2(left + i as f32 * (w + gap), y), vec2(w, w * 1.5));
            lay(ui.painter(), at, rect, card, false, false);
            top::named(ui, places.area(rect), &words::name(card));
            if under && !matches!(card.face, Face::Number(_)) {
                let said = whiteout_art::words(card.face).1;
                let style = labels::sans(places, at.p(13.0, 11.0));
                let spot = places.at(pos2(rect.center().x, rect.bottom() + 4.0));
                let r = top::paragraph(ui.painter(), spot, Align2::CENTER_TOP, places.len(w + gap - 2.0), 2, said, &style, tokens::MUTED);
                top::named(ui, r, said);
            }
        }
        y += w * 1.5 + row;
    }
    y += says + at.p(6.0, 3.0);
    let style = labels::sans(places, at.p(16.0, 13.0));
    for words in RULES {
        let r = top::paragraph(ui.painter(), places.at(pos2(places.cx, y)), Align2::CENTER_TOP, places.len(inner), 3, words, &style, tokens::TEXT);
        top::named(ui, r, words);
        y = (r.bottom() - places.rect.top()) / places.s + at.p(8.0, 5.0);
    }
}

impl Whiteout {
    /// Giving up the seat, asked twice where it costs shells.
    fn more(&mut self, ui: &mut egui::Ui, page: &Page) -> Option<Asked> {
        let at = &page.at;
        let places = &at.places;
        let leave = page.host.leave.as_ref()?;
        let (w, h) = (at.p(440.0, 360.0), if self.asking_leave { at.p(250.0, 210.0) } else { at.p(180.0, 150.0) });
        let (x, y) = sheet(ui, at, w, h, "This game");
        let pad = at.p(30.0, 20.0);
        let tall = at.p(52.0, 42.0);
        let foot = y + h - tall - pad * 0.8;
        let size = at.p(16.0, 13.0);
        let Some(sure) = leave.sure.as_ref().filter(|_| self.asking_leave) else {
            let rect = Rect::from_min_size(pos2(x + pad, foot), vec2(w - 2.0 * pad, tall));
            if button(ui, page, rect, &Action::new(leave.words, "", kit::pal::cyan()).sizes(size, size)) {
                if leave.sure.is_none() {
                    return Some(Asked::Leave);
                }
                self.asking_leave = true;
            }
            return None;
        };
        let style = labels::sans(places, size);
        let spot = places.at(pos2(places.cx, y + at.p(84.0, 64.0)));
        let r = top::paragraph(ui.painter(), spot, Align2::CENTER_TOP, places.len(w - 2.0 * pad), 4, sure, &style, Color32::from_rgb(0xdf, 0xe8, 0xff));
        top::named(ui, r, sure);
        let each = (w - 2.0 * pad - 12.0) / 2.0;
        for (i, name) in ["Leave", "Stay"].into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(x + pad + (each + 12.0) * i as f32, foot), vec2(each, tall));
            if button(ui, page, rect, &Action::new(name, "", kit::pal::cyan()).sizes(size, size)) {
                self.asking_leave = false;
                if i == 0 {
                    self.panel = None;
                    return Some(Asked::Leave);
                }
            }
        }
        None
    }

    /// The card that is open, if one is. A press beside it closes it.
    pub(super) fn panels(&mut self, ui: &mut egui::Ui, page: &Page) -> Option<Asked> {
        let panel = self.panel?;
        // Not over the top row's button, which closes it too.
        let rect = page.at.places.rect;
        let top = rect.top() + page.at.places.len(page.at.p(84.0, 50.0));
        let beside = Rect::from_min_max(pos2(rect.left(), top), rect.max);
        let behind = ui.interact(beside, ui.scope_id().with("whiteout-behind"), Sense::click_and_drag());
        if behind.clicked() {
            (self.panel, self.asking_leave) = (None, false);
            ui.ctx().request_repaint();
            return None;
        }
        ui.painter().rect_filled(rect, 0.0, tokens::GROUND.gamma_multiply(0.88));
        match panel {
            Panel::Cards => {
                all(ui, page);
                None
            }
            Panel::More => {
                let asked = self.more(ui, page);
                if asked.is_some() {
                    self.panel = None;
                }
                asked
            }
        }
    }
}
