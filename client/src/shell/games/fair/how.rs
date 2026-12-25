//! "How it's dealt": the Walrus's open cards, the check of the friends' tables
//! and the four things a deal does.

use banada_ui::tip::Tip as _;
use super::*;

/// The open cards as they stand in the chart; counted from the ace.
const FACES: [(usize, &str); 13] = [(1, "2"), (2, "3"), (3, "4"), (4, "5"), (5, "6"), (6, "7"), (7, "8"), (8, "9"), (9, "10"), (10, "J"), (11, "Q"), (12, "K"), (0, "A")];
/// The bars' room, without their faces.
const BARS: f32 = 270.0;

#[allow(clippy::too_many_arguments)]
fn paragraph(fit: Fit, painter: &Painter, x: f32, y: f32, wide: f32, size: f32, ink: Color32, words: &str) -> f32 {
    let galley = painter.layout(words.to_owned(), fit.font(text, size), ink, fit.len(wide));
    let tall = galley.size().y / fit.k;
    painter.galley(fit.pos(x, y), galley, ink);
    y + tall
}

impl Fair {
    /// In `area` (units). Returns where it ends.
    pub(super) fn how(&mut self, ui: &mut egui::Ui, fit: Fit, area: Rect, small: bool, counted: &Stats, proofs: &[Kept]) -> f32 {
        let wide = area.width().min(2300.0);
        let x = (area.width() - wide) / 2.0;
        let mut top = area.top() + 10.0;
        if self.game == Game::Twentyone {
            let (left, right_x, right) = if small { (wide, x, wide) } else { ((wide - 100.0) * 0.52, x + (wide - 100.0) * 0.52 + 100.0, (wide - 100.0) * 0.48) };
            let bars = open_cards(ui, fit, x, top, left, counted);
            let checked = self.checked(ui, fit, right_x, if small { bars + 50.0 } else { top }, right, small, counted, proofs);
            top = bars.max(checked) + 60.0;
        }
        self.steps(ui, fit, x, top, wide, small) + 20.0
    }

    /// The friends' table: the rounds this PC checked, and the last ones to
    /// check again.
    #[allow(clippy::too_many_arguments)]
    fn checked(&mut self, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, small: bool, counted: &Stats, proofs: &[Kept]) -> f32 {
        let painter = ui.painter().clone();
        fit.label(&painter, x, y + 8.0, Align::Min, 16.0, kit::accent(), "The friends' table, checked");
        let proven = &counted.proven;
        let (head, ink) = match (proven.rounds, proven.broken) {
            (0, _) => ("No rounds checked yet. It happens by itself when you play Igloo 21 with friends.".to_owned(), pal::text()),
            (n, 0) => (format!("{} of {} rounds matched.", count(n.into()), count(n.into())), pal::mint()),
            (n, bad) => (format!("{} of {} rounds did NOT match their shuffle.", count(bad.into()), count(n.into())), pal::error()),
        };
        let art = if small { 110.0 } else { 130.0 };
        let top = y + 40.0;
        let picture = fit.rect(x, top, art, art);
        sticker::paint_in(&painter, sticker::fitted(picture, Sticker::Igloo21Pot, 0.5), Sticker::Igloo21Pot, Default::default());
        let (from, room) = (x + art + 26.0, wide - art - 26.0);
        let galley = painter.layout(head, fit.font(text_strong, 28.0), ink, fit.len(room));
        let mut at = top + galley.size().y / fit.k;
        painter.galley(fit.pos(from, top), galley, ink);
        if proven.unchecked > 0 {
            let words = format!("{} more couldn't be checked, for example when the answer never came. That is no sign of cheating.", count(proven.unchecked.into()));
            at = paragraph(fit, &painter, from, at + 6.0, room, 22.0, pal::muted(), &words);
        }
        at = paragraph(fit, &painter, from, at + 6.0, room, 24.0, pal::text(), "Mr. Walrus's part of the shuffle is locked in before anyone bets, and every player's PC adds its own. Then your PC checks that the cards dealt are exactly that shuffle's.");
        let mut y = at.max(top + art) + 20.0;
        if proofs.is_empty() {
            return y;
        }
        let parts = [Part::Words("Check the last ones again")];
        let button = Button::outline("Check the last ones again", &parts, kit::accent());
        if fit.button(ui, fit.rect(x, y, wide.min(380.0), 52.0), &button).clicked() {
            self.again = proofs.iter().rev().map(again).collect();
            ui.ctx().request_repaint();
        }
        y += 70.0;
        for line in &self.again {
            let galley = painter.layout(line.clone(), fit.font(mono, 19.0), pal::text(), fit.len(wide));
            let tall = galley.size().y / fit.k;
            painter.galley(fit.pos(x, y), galley, pal::text());
            y += tall + 4.0;
        }
        y
    }

    /// The deal in four steps, and where its code is.
    fn steps(&self, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, small: bool) -> f32 {
        let (lines, file): (&[&str; 4], &str) = match self.game {
            Game::Twentyone => (
                &[
                    "Eight decks are shuffled together (a Fisher-Yates shuffle) from a random number that Windows gives.",
                    "On your own, the shoe is dealt in order until three quarters are gone, and only then shuffled again.",
                    "At the friends' table every round gets a new shuffle, and in the hands of the day every hand has its own.",
                    "The shuffle is never told your bet, your shells or how your luck has been.",
                ],
                "blackjack.rs",
            ),
            Game::Holdem => (
                &[
                    "Every hand gets its own deck of 52 and a Fisher-Yates shuffle.",
                    "On your own, the decks come from one random number that Windows gives when the game starts, so each is set before you bet.",
                    "At the friends' table the site shuffles with Windows' random numbers before any betting.",
                    "The shuffle is never told the bets, the chips or who has been lucky.",
                ],
                "holdem/deck.rs",
            ),
            Game::Plinko => (
                &[
                    "The path is drawn before the chip falls, and the fall is drawn to match.",
                    "At each of the 12 rows it goes left or right, an even chance each way.",
                    "Every path comes from one random number that Windows gave your PC at your first drop, and from how many you have dropped. Closing Banada draws no other.",
                    "The draw is never told your chip, your shells or how your luck has been.",
                ],
                "plinko.rs",
            ),
        };
        let drops = self.game == Game::Plinko;
        let painter = ui.painter().clone();
        fit.label(&painter, x, y + 8.0, Align::Min, 16.0, kit::accent(), if drops { "How the chip falls" } else { "How the cards are dealt" });
        let columns = if small { 2 } else { 4 };
        let each = (wide - 40.0 * (columns - 1) as f32) / columns as f32;
        let mut top = y + 40.0;
        for (r, row) in lines.chunks(columns).enumerate() {
            let mut foot = top;
            for (i, words) in row.iter().enumerate() {
                let left = x + i as f32 * (each + 40.0);
                fit.title(&painter, left, top + 34.0, Align::Min, 74.0, each, &(r * columns + i + 1).to_string());
                foot = foot.max(paragraph(fit, &painter, left, top + 82.0, each, 24.0, pal::text(), words));
            }
            top = foot + 24.0;
        }
        let words = if drops { "Read the drawing code on GitHub" } else { "Read the dealing code on GitHub" };
        let rect = fit.words(&painter, x, top + 10.0, Align::Min, text, 24.0, 0.0, kit::accent(), wide, words);
        painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, kit::accent()));
        let response = ui.interact(rect.expand(fit.len(6.0)), ui.scope_id().with("dealing-code"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, words));
        let url = format!("{SOURCE}{file}");
        let response = response.on_hover_cursor(CursorIcon::PointingHand).tip(&url);
        if response.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        top + 34.0
    }
}

/// The Walrus's open card by rank, as bars, with the line every bar should
/// come to. Returns where it ends.
fn open_cards(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, counted: &Stats) -> f32 {
    let mut mine = stats::Twentyone::default();
    for t in [&counted.twentyone.solo, &counted.twentyone.daily, &counted.twentyone.friends, &counted.twentyone.pot] {
        mine.add(t);
    }
    let painter = ui.painter().clone();
    fit.label(&painter, x, y + 8.0, Align::Min, 16.0, kit::accent(), "Mr. Walrus's open card");
    if mine.rounds == 0 {
        return paragraph(fit, &painter, x, y + 36.0, wide, 24.0, pal::muted(), "You: play a few hands first. They are counted on this PC only.");
    }
    let words = format!("In your {} rounds. A fair deck shows each card 1 time in 13.", count(mine.rounds));
    let top = paragraph(fit, &painter, x, y + 36.0, wide, 24.0, pal::text(), &words) + 26.0;
    let total: u64 = mine.up.iter().sum();
    let expected = 1.0 / 13.0;
    let most = mine.up.iter().map(|n| part(*n, total)).fold(1.2 * expected, f64::max);
    let base = top + BARS;
    let height = |share: f64| (share / most) as f32 * BARS;
    let each = wide / 13.0;
    let chart = ui.interact(fit.rect(x, top, wide, BARS + 40.0), ui.scope_id().with("open-cards"), Sense::hover());
    chart.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Bar chart of Mr. Walrus's open card"));
    for (i, (card, face)) in FACES.into_iter().enumerate() {
        let n = mine.up[card];
        let left = x + i as f32 * each;
        let tall = height(part(n, total));
        painter.rect_filled(fit.rect(left + each * 0.19, base - tall, each * 0.62, tall), fit.len(3.0), kit::accent());
        fit.text(&painter, left + each / 2.0, base + 20.0, Align::Center, mono_bold, 22.0, pal::warm_white(), face);
        let column = ui.interact(fit.rect(left, top, each, BARS + 40.0), ui.scope_id().with(("open-card", i)), Sense::hover());
        column.tip(format!("{face}: {} times", count(n)));
    }
    let line = fit.pos(0.0, base - height(expected)).y;
    let (from, to) = (fit.pos(x, 0.0).x, fit.pos(x + wide, 0.0).x);
    painter.extend(Shape::dashed_line(&[pos2(from, line), pos2(to, line)], Stroke::new(fit.len(2.5).max(1.0), pal::amber()), fit.len(10.0).max(4.0), fit.len(8.0).max(3.0)));
    // Above the bars, whatever their heights.
    fit.words(&painter, x + wide, top - 14.0, Align::Max, text, 20.0, 0.0, pal::amber(), wide, "1 in 13");
    base + 40.0
}
