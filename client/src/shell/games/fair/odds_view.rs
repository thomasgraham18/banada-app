//! The odds: a hundred hands as chips, and beside them the math, the simulation
//! and this PC's own count on a line each.

use banada_ui::tip::Tip as _;
use super::*;

/// The share a full track stands for; more for what is near a whole.
const TRACK: f64 = 0.47;
/// A line of the table, and the gap before what stands apart.
const LINE: f32 = 65.0;
const LINE_HOLDEM: f32 = 61.0;
const APART: f32 = 24.0;
/// The chips pop in this far after one another, each this long.
const AFTER: f64 = 0.007;
const POP: f64 = 0.3;

/// How a kind of chip looks: its shape says it as much as its colour.
#[derive(Clone, Copy, PartialEq)]
enum Chip {
    /// Filled: won.
    Won,
    /// A ring: tied.
    Tied,
    /// A ring with a cross: the Walrus's.
    Lost,
    /// A dotted ring: given up.
    Gave,
}

const CHIPS: [Chip; 4] = [Chip::Won, Chip::Tied, Chip::Lost, Chip::Gave];

fn chip(painter: &Painter, center: Pos2, radius: f32, kind: Chip) {
    let line = radius * 0.3;
    let inner = radius - line / 2.0;
    match kind {
        Chip::Won => {
            painter.circle_filled(center, radius, pal::mint());
        }
        Chip::Tied => {
            painter.circle_stroke(center, inner, Stroke::new(line, pal::violet()));
        }
        Chip::Lost => {
            let ink = Stroke::new(line, pal::coral());
            painter.circle_stroke(center, inner, ink);
            let d = radius * 0.34;
            painter.line_segment([center - vec2(d, d), center + vec2(d, d)], ink);
            painter.line_segment([center + vec2(-d, d), center + vec2(d, -d)], ink);
        }
        Chip::Gave => {
            for i in 0..10 {
                let angle = i as f32 / 10.0 * std::f32::consts::TAU;
                painter.circle_filled(center + egui::Vec2::angled(angle) * inner, line * 0.42, pal::muted());
            }
        }
    }
}

/// Whole chips out of 100 for these shares of one whole: rounded so that they
/// still come to 100.
fn of_hundred(shares: [f64; 4]) -> [usize; 4] {
    let whole: f64 = shares.iter().sum();
    let exact = shares.map(|s| s / whole * 100.0);
    let mut chips = exact.map(|e| e.floor() as usize);
    let mut by_rest = [0, 1, 2, 3];
    by_rest.sort_by(|&a, &b| exact[b].fract().total_cmp(&exact[a].fract()));
    let left = 100 - chips.iter().sum::<usize>();
    for &i in by_rest.iter().take(left) {
        chips[i] += 1;
    }
    chips
}

/// One line of the table.
struct Line {
    name: &'static str,
    chip: Option<Chip>,
    /// What the track shows, as parts of one; `yours` only with a count.
    math: f64,
    yours: Option<f64>,
    most: f64,
    /// The math, the simulation and this PC's, as written.
    said: [String; 3],
}

/// Where the columns of a table are, in units across it.
struct Columns {
    name: f32,
    math: f32,
    simulated: f32,
    yours: f32,
    gap: f32,
    size: f32,
}

impl Columns {
    fn of(small: bool, holdem: bool) -> Columns {
        if small {
            Columns { name: if holdem { 290.0 } else { 300.0 }, math: 110.0, simulated: 130.0, yours: 110.0, gap: 14.0, size: 22.0 }
        } else {
            Columns { name: if holdem { 400.0 } else { 330.0 }, math: 130.0, simulated: 170.0, yours: 120.0, gap: 20.0, size: 26.0 }
        }
    }

    /// The column heads, their foot at `y + 40`.
    fn heads(&self, fit: Fit, painter: &Painter, x: f32, y: f32, wide: f32) {
        let right = x + wide;
        for (end, words, ink) in [(right - self.yours - self.simulated, "The math", kit::accent()), (right - self.yours, "Simulated", pal::muted()), (right, "You", pal::amber())] {
            fit.label(painter, end, y + 22.0, Align::Max, 16.0, ink, words);
        }
    }

    /// A line `tall` high from `y`.
    #[allow(clippy::too_many_arguments)]
    fn line(&self, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, tall: f32, line: &Line) {
        let painter = ui.painter().clone();
        let middle = y + tall / 2.0;
        let rect = fit.rect(x, y, wide, tall);
        let [math, simulated, yours] = &line.said;
        let told = match line.yours {
            Some(_) => format!("{}: math {math}, simulated {simulated}, you {yours}", line.name),
            None => format!("{}: math {math}, simulated {simulated}", line.name),
        };
        let response = ui.interact(rect, ui.scope_id().with(("fair-line", line.name)), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, told.clone()));
        painter.hline(rect.x_range(), rect.bottom(), Stroke::new(fit.len(1.5).max(1.0), kit::look().line_soft));
        let mut name_x = x;
        if let Some(kind) = line.chip {
            chip(&painter, fit.pos(x + 10.0, middle), fit.len(10.0), kind);
            name_x += 32.0;
        }
        fit.words(&painter, name_x, middle, Align::Min, text, self.size, 0.0, pal::text(), self.name - (name_x - x), line.name);

        let from = x + self.name + self.gap;
        let numbers = self.math + self.simulated + self.yours;
        let track = fit.rect(from, middle - 4.0, (wide - numbers - self.name - self.gap * 2.0).max(10.0), 8.0);
        painter.rect_filled(track, track.height() / 2.0, kit::look().track);
        let along = |share: f64| (share / line.most).clamp(0.0, 1.0) as f32 * track.width();
        painter.rect_filled(track.with_max_x(track.left() + along(line.math)), track.height() / 2.0, kit::accent());
        if let Some(yours) = line.yours {
            let at = (track.left() + along(yours)).min(track.right() - fit.len(2.0));
            let mark = Rect::from_center_size(pos2(at, track.center().y), fit.vec(4.0, 26.0));
            painter.rect_filled(mark.expand(fit.len(2.0)), fit.len(4.0), kit::look().ground);
            painter.rect_filled(mark, fit.len(2.0), pal::amber());
        }
        let right = x + wide;
        for (end, room, words, ink) in [
            (right - self.yours - self.simulated, self.math, math, pal::warm_white()),
            (right - self.yours, self.simulated, simulated, pal::muted()),
            (right, self.yours, yours, pal::amber()),
        ] {
            fit.words(&painter, end, middle, Align::Max, mono, self.size + 1.0, 0.0, ink, room, words);
        }
        response.tip(told);
    }
}

/// A paragraph from `y` down. Returns its foot.
fn paragraph(fit: Fit, painter: &Painter, x: f32, y: f32, wide: f32, words: &str) -> f32 {
    let font = fit.font(text, 21.0);
    let galley = painter.layout(words.to_owned(), font, pal::text(), fit.len(wide));
    let tall = galley.size().y / fit.k;
    painter.galley(fit.pos(x, y), galley, pal::text());
    y + tall
}

impl Fair {
    /// The odds in `area` (units). Returns where they end.
    pub(super) fn odds(&mut self, ui: &mut egui::Ui, fit: Fit, area: Rect, small: bool, counted: &Stats, moves: bool) -> f32 {
        let since = |hands: u64, what: &str| match hands {
            0 => "You: play a few hands first. They are counted on this PC only.".to_owned(),
            n => format!("You: {} {what} since {}, counted on this PC only.", count(n), date(counted.since)),
        };
        let simulated = format!("Simulated: 20 million hands of each, played on {} with the game's own dealing code.", date_of(odds::SIM_DATE));
        match self.game {
            Game::Plinko => plinko::odds_view(ui, fit, area, small),
            Game::Twentyone => {
                let mut mine = stats::Twentyone::default();
                for t in [&counted.twentyone.solo, &counted.twentyone.daily, &counted.twentyone.friends, &counted.twentyone.pot] {
                    mine.add(t);
                }
                let foot = [
                    format!("{} About {:.1} of every 100 shells come back with perfect play.", since(mine.rounds, "rounds"), math().back * 100.0),
                    "The math and the simulation play every hand by the book. Your own numbers depend on how you play.".to_owned(),
                    "The math is for a deck that never runs low. With eight real decks, ties come out a touch rarer.".to_owned(),
                    simulated,
                ]
                .join(" ");
                self.twentyone(ui, fit, area, small, &mine, &foot, moves)
            }
            Game::Holdem => {
                let mut mine = counted.holdem.solo.clone();
                mine.add(&counted.holdem.friends);
                let foot = [
                    since(mine.hands, "hands"),
                    "The hand names are your two cards and all five on the table.".to_owned(),
                    "Your hand names count only hands you kept to the last card, so they lean to the better ones.".to_owned(),
                    simulated,
                ]
                .join(" ");
                holdem(ui, fit, area, small, &mine, &foot)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn twentyone(&mut self, ui: &mut egui::Ui, fit: Fit, area: Rect, small: bool, mine: &stats::Twentyone, foot: &str, moves: bool) -> f32 {
        let m = math();
        let kept = |n: u64, of: u64| (of > 0).then(|| part(n, of));
        let yours = [
            kept(mine.won, mine.hands),
            kept(mine.pushed, mine.hands),
            kept(mine.lost, mine.hands),
            kept(mine.surrendered, mine.hands),
            kept(mine.blackjacks, mine.rounds),
            kept(mine.walrus_busts, mine.rounds),
            (mine.rounds > 0 && !mine.put.is_zero()).then(|| f64::from(mine.back.ratio(mine.put))),
        ];
        let shares = [m.won, m.pushed, m.lost, m.surrendered, m.naturals_paid, m.walrus_busts, m.back];
        let lines: Vec<Line> = rows21(&[&math21, &|i| sim21(&SIM_TWENTYONE, i), &|i| yours21(mine, i)])
            .into_iter()
            .enumerate()
            .map(|(i, (name, said))| Line {
                name,
                chip: CHIPS.get(i).copied(),
                math: shares[i],
                yours: yours[i],
                most: if shares[i] > 0.5 { 1.0 } else { TRACK },
                said: said.try_into().unwrap_or_default(),
            })
            .collect();

        // The chips on the left and the table beside them, or one under the
        // other.
        let (left, table_x, table_wide) = if small {
            (area.width(), 0.0, area.width())
        } else {
            let both = area.width().min(2700.0);
            let left = ((both - 100.0) * 0.41).min(840.0);
            let x = (area.width() - both) / 2.0;
            (left, x + left + 100.0, both - left - 100.0)
        };
        let chips_x = if small { 0.0 } else { (area.width() - area.width().min(2700.0)) / 2.0 };
        let columns = Columns::of(small, false);
        let painter = ui.painter().clone();
        let table_tall = 56.0 + lines.len() as f32 * LINE + APART;
        let foot_tall = painter.layout(foot.to_owned(), fit.font(text, 21.0), pal::text(), fit.len(table_wide)).size().y / fit.k + 22.0;
        let chip_side = 56.0;
        let gap = 17.0;
        let grid = 10.0 * chip_side + 9.0 * gap;
        let legend_rows = if left < 900.0 { 2.0 } else { 1.0 };
        let chips_tall = 46.0 + grid + 30.0 + legend_rows * 40.0;
        let room = area.height();
        let (chips_y, table_y) = if small {
            (area.top(), area.top() + chips_tall + 40.0)
        } else {
            (area.top() + ((room - chips_tall) / 2.0).max(0.0), area.top() + ((room - table_tall - foot_tall) / 2.0).max(0.0))
        };

        fit.label(&painter, chips_x, chips_y + 10.0, Align::Min, 16.0, kit::accent(), "Out of 100 hands");
        let chips = of_hundred([m.won, m.pushed, m.lost, m.surrendered]);
        let now = ui.input(|i| i.time);
        let since = now - *self.shown.get_or_insert(now);
        if moves && since < 100.0 * AFTER + POP {
            ui.ctx().request_repaint();
        }
        let grid_x = chips_x + if small { (left - grid) / 2.0 } else { 0.0 };
        let mut n = 0;
        for (i, (kind, many)) in CHIPS.into_iter().zip(chips).enumerate() {
            let told = format!("{}: {many} in 100", lines[i].name);
            for _ in 0..many {
                let at = fit.rect(grid_x + (n % 10) as f32 * (chip_side + gap), chips_y + 40.0 + (n / 10) as f32 * (chip_side + gap), chip_side, chip_side);
                let grown = if moves { ((since - n as f64 * AFTER) / POP).clamp(0.0, 1.0) as f32 } else { 1.0 };
                if grown > 0.0 {
                    chip(&painter, at.center(), at.width() / 2.0 * grown, kind);
                }
                ui.interact(at, ui.scope_id().with(("fair-chip", n)), Sense::hover()).tip(&told);
                n += 1;
            }
        }
        // What the chips are, with how many of each.
        let mut at = (chips_x, chips_y + 40.0 + grid + 40.0);
        for (i, (kind, many)) in CHIPS.into_iter().zip(chips).enumerate() {
            let words = format!("{} {many}", lines[i].name);
            let galley = painter.layout_no_wrap(words, fit.font(text, 24.0), pal::text());
            let wide = galley.size().x / fit.k + 32.0;
            if at.0 > chips_x && at.0 + wide > chips_x + left {
                at = (chips_x, at.1 + 40.0);
            }
            chip(&painter, fit.pos(at.0 + 10.0, at.1), fit.len(10.0), kind);
            painter.galley(fit.pos(at.0 + 30.0, at.1) - vec2(0.0, galley.size().y / 2.0), galley, pal::text());
            at.0 += wide + 28.0;
        }
        let chips_end = at.1 + 24.0;

        columns.heads(fit, &painter, table_x, table_y, table_wide);
        let mut y = table_y + 46.0;
        for (i, line) in lines.iter().enumerate() {
            if i == CHIPS.len() {
                y += APART;
            }
            columns.line(ui, fit, table_x, y, table_wide, LINE, line);
            y += LINE;
        }
        let end = paragraph(fit, &painter, table_x, y + 18.0, table_wide, foot);
        end.max(chips_end) + 20.0
    }
}

/// The nine hands from the best down, then the pocket pair, and the all-ins.
fn holdem(ui: &mut egui::Ui, fit: Fit, area: Rect, small: bool, mine: &stats::Holdem, foot: &str) -> f32 {
    let wide = area.width().min(1700.0);
    let x = (area.width() - wide) / 2.0;
    let columns = Columns::of(small, true);
    let painter = ui.painter().clone();
    let shown: u64 = mine.made.iter().sum();
    let mut lines: Vec<Line> = rows_holdem(&[&math_holdem, &|i| sim_holdem(&SIM_HOLDEM, i), &|i| yours_holdem(mine, i)])
        .into_iter()
        .enumerate()
        .map(|(i, (name, said))| {
            let (n, of) = mine.made.get(i).map_or((mine.pairs, mine.hands), |n| (*n, shown));
            let math = HOLDEM_MADE.get(i).map_or(1.0 / 17.0, |n| part(*n, HOLDEM_TOTAL));
            Line { name, chip: None, math, yours: (of > 0).then(|| part(n, of)), most: TRACK, said: said.try_into().unwrap_or_default() }
        })
        .collect();
    let pair = lines.pop();
    lines.reverse();

    let all_ins = mine.all_ins >= ALL_INS;
    let tall = 56.0 + 10.0 * LINE_HOLDEM + APART + 90.0 + if all_ins { 70.0 } else { 0.0 };
    let top = area.top() + ((area.height() - tall) / 2.0).max(0.0);
    columns.heads(fit, &painter, x, top, wide);
    let head_room = wide - columns.math - columns.simulated - columns.yours - 20.0;
    fit.words(&painter, x, top + 22.0, Align::Min, mono_bold, 16.0, 0.08, pal::muted(), head_room - 100.0, &"Your best hand from all seven cards".to_uppercase());
    let mut y = top + 46.0;
    for line in &lines {
        columns.line(ui, fit, x, y, wide, LINE_HOLDEM, line);
        y += LINE_HOLDEM;
    }
    if let Some(pair) = &pair {
        y += APART;
        columns.line(ui, fit, x, y, wide, LINE_HOLDEM, pair);
        y += LINE_HOLDEM;
    }
    y = paragraph(fit, &painter, x, y + 18.0, wide, foot);
    if all_ins {
        y = luck(ui, fit, x, y + 34.0, wide, small, mine);
    }
    y + 20.0
}

/// All-ins: the pots the cards promised and the pots that came, on a track
/// with your marker.
fn luck(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, small: bool, mine: &stats::Holdem) -> f32 {
    let painter = ui.painter().clone();
    let (expected, got) = (mine.expected as f64 / 1000.0, mine.got as f64 / 1000.0);
    let words = format!("Over {} all-ins the cards said {expected:.1} pots. You won {got:.1}.", count(mine.all_ins));
    fit.label(&painter, x, y, Align::Min, 16.0, kit::accent(), "Your luck");
    let (text_x, text_y, room) = if small { (x, y + 40.0, wide) } else { (x + 150.0, y, wide * 0.55) };
    fit.words(&painter, text_x, text_y, Align::Min, text_strong, 24.0, 0.0, pal::text(), room, &words);
    let (track_x, track_y, track_wide) = if small { (x, y + 80.0, wide) } else { (x + wide * 0.66, y, wide * 0.34) };
    let track = fit.rect(track_x, track_y - 4.0, track_wide, 8.0);
    painter.rect_filled(track, track.height() / 2.0, kit::look().track);
    let along = |pots: f64| (pots / mine.all_ins.max(1) as f64).clamp(0.0, 1.0) as f32 * track.width();
    painter.rect_filled(track.with_max_x(track.left() + along(expected)), track.height() / 2.0, kit::accent());
    let mark = Rect::from_center_size(pos2(track.left() + along(got), track.center().y), fit.vec(4.0, 28.0));
    painter.rect_filled(mark, fit.len(2.0), pal::amber());
    let told = format!("The cards said {expected:.1} pots, you won {got:.1} pots");
    let response = ui.interact(mark.union(track), ui.scope_id().with("fair-luck"), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, told.clone()));
    response.tip(told);
    track_y + 20.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hundred_chips_are_a_hundred() {
        let m = math();
        assert_eq!(of_hundred([m.won, m.pushed, m.lost, m.surrendered]), [43, 8, 45, 4]);
        assert_eq!(of_hundred([1.0, 1.0, 1.0, 0.0]), [34, 33, 33, 0]);
    }
}
