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
        // Mr. Walrus stands beside the steps where there is room.
        let side = if small { 0.0 } else { (wide * 0.235).clamp(380.0, 600.0) };
        let (from, room) = if small { (x, wide) } else { (x + side + 36.0, wide - side - 36.0) };
        // How tall the page came out last time, to stand it in the middle.
        let id = egui::Id::unique(("fair-how", self.game as u8, small));
        let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
        let top = area.top() + 10.0 + ((area.height() - last - 20.0) / 2.0).max(0.0);
        // What is under the steps takes this much; the cards grow into the rest.
        let under = if self.game == Game::Twentyone { 300.0 } else { 0.0 };
        let mut foot = self.steps(ui, fit, from, top, room, area.height() - under - 30.0, small);
        if self.game == Game::Twentyone {
            foot += 30.0;
            // The open cards show once there are hands to count.
            let played = open_card(counted).rounds > 0;
            let (left, right_x, right) = if small || !played { (room, from, room) } else { ((room - 80.0) * 0.52, from + (room - 80.0) * 0.52 + 80.0, (room - 80.0) * 0.48) };
            let bars = if played { open_cards(ui, fit, from, foot, left, counted) } else { foot };
            let at = if small && played { bars + 40.0 } else { foot };
            foot = bars.max(self.checked(ui, fit, right_x, at, right, small, counted, proofs));
        }
        let tall = foot - top;
        if (tall - last).abs() > 1.0 {
            ui.data_mut(|d| d.insert_temp(id, tall));
            ui.ctx().request_repaint();
        }
        if !small {
            let line = match self.game {
                Game::Twentyone => "Nothing up my sleeve, old bean.",
                Game::Holdem => "I shuffle. I never peek.",
                Game::Plinko => "No nudging the chip. Not once.",
            };
            top::walrus(ui, fit, x, side, foot, line);
        }
        foot + 20.0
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

    /// The deal in four steps.
    #[allow(clippy::too_many_arguments)]
    fn steps(&self, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, room: f32, small: bool) -> f32 {
        let lines: &[&str; 4] = match self.game {
            Game::Twentyone => &[
                    "Eight decks are shuffled together (a Fisher-Yates shuffle) from a random number that Windows gives.",
                    "On your own, the shoe is dealt in order until three quarters are gone, and only then shuffled again.",
                    "At the friends' table every round gets a new shuffle, and in the hands of the day every hand has its own.",
                    "The shuffle is never told your bet, your shells or how your luck has been.",
                ],
            Game::Holdem => &[
                    "Every hand gets its own deck of 52 and a Fisher-Yates shuffle.",
                    "On your own, the decks come from one random number that Windows gives when the game starts, so each is set before you bet.",
                    "At the friends' table the site shuffles with Windows' random numbers before any betting.",
                    "The shuffle is never told the bets, the chips or who has been lucky.",
                ],
            Game::Plinko => &[
                    "The path is drawn before the chip falls, and the fall is drawn to match.",
                    "At each of the 12 rows it goes left or right, an even chance each way.",
                    "Every path comes from one random number that Windows gave your PC at your first drop, and from how many you have dropped. Closing Banada draws no other.",
                    "The draw is never told your chip, your shells or how your luck has been.",
                ],
        };
        let drops = self.game == Game::Plinko;
        let painter = ui.painter().clone();
        fit.label(&painter, x, y + 8.0, Align::Min, 16.0, kit::accent(), if drops { "How the chip falls" } else { "How the cards are dealt" });
        // Four cards, two by two.
        let (gap, pad, head) = (24.0, 30.0, 104.0);
        let each = (wide - gap) / 2.0;
        let size = if small { 27.0 } else { 37.0 };
        let tall_of = |words: &str| painter.layout((*words).to_owned(), fit.font(text, size), pal::text(), fit.len(each - pad * 2.0)).size().y / fit.k;
        let rows: Vec<f32> = lines.chunks(2).map(|row| row.iter().map(|words| tall_of(words)).fold(0.0, f32::max) + head + pad).collect();
        let grown = ((room - 40.0 - gap - rows.iter().sum::<f32>()) / 2.0).clamp(0.0, 70.0);
        let mut top = y + 40.0;
        for (r, (row, least)) in lines.chunks(2).zip(&rows).enumerate() {
            let tall = least + grown;
            for (i, words) in row.iter().enumerate() {
                let left = x + i as f32 * (each + gap);
                painter.rect_stroke(fit.rect(left, top, each, tall), fit.len(18.0), Stroke::new(fit.len(1.5).max(1.0), kit::look().line), StrokeKind::Inside);
                fit.title(&painter, left + pad, top + 56.0, Align::Min, 74.0, each, &(r * 2 + i + 1).to_string());
                paragraph(fit, &painter, left + pad, top + head, each - pad * 2.0, size, pal::text(), words);
            }
            top += tall + gap;
        }
        top - gap
    }
}

/// Mr. Walrus's open cards as this PC has counted them, at every table.
fn open_card(counted: &Stats) -> stats::Twentyone {
    let mut mine = stats::Twentyone::default();
    for t in [&counted.twentyone.solo, &counted.twentyone.daily, &counted.twentyone.friends, &counted.twentyone.pot] {
        mine.add(t);
    }
    mine
}

/// The Walrus's open card by rank, as bars, with the line every bar should
/// come to. Returns where it ends.
fn open_cards(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, counted: &Stats) -> f32 {
    let mine = open_card(counted);
    let painter = ui.painter().clone();
    fit.label(&painter, x, y + 8.0, Align::Min, 16.0, kit::accent(), "Mr. Walrus's open card");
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
