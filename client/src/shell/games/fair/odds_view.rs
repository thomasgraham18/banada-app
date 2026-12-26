//! All the numbers: the math, the simulation and this PC's own count on a line
//! each.

use banada_ui::tip::Tip as _;
use super::*;

/// The share a full track stands for; more for what is near a whole.
const TRACK: f64 = 0.47;
/// A line of the table, and the gap before what stands apart.
const LINE: f32 = 65.0;
const LINE_HOLDEM: f32 = 61.0;
const APART: f32 = 24.0;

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
    pub(super) fn odds(&mut self, ui: &mut egui::Ui, fit: Fit, area: Rect, small: bool, counted: &Stats) -> f32 {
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
                twentyone(ui, fit, area, small, &mine, &foot)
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
}

fn twentyone(ui: &mut egui::Ui, fit: Fit, area: Rect, small: bool, mine: &stats::Twentyone, foot: &str) -> f32 {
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

    let wide = area.width().min(1900.0);
    let x = (area.width() - wide) / 2.0;
    let columns = Columns::of(small, false);
    let painter = ui.painter().clone();
    let foot_tall = painter.layout(foot.to_owned(), fit.font(text, 21.0), pal::text(), fit.len(wide)).size().y / fit.k + 22.0;
    // The lines open up to take the room there is.
    let each = ((area.height() - 76.0 - APART - foot_tall) / lines.len() as f32).clamp(LINE, LINE * 1.5);
    let y = area.top();
    columns.heads(fit, &painter, x, y, wide);
    let mut row = y + 46.0;
    for (i, line) in lines.iter().enumerate() {
        if i == CHIPS.len() {
            row += APART;
        }
        columns.line(ui, fit, x, row, wide, each, line);
        row += each;
    }
    paragraph(fit, &painter, x, row + 18.0, wide, foot) + 20.0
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
    let under = APART + 56.0 + 90.0 + if all_ins { 70.0 } else { 0.0 };
    let each = ((area.height() - under) / 10.0).clamp(LINE_HOLDEM, LINE_HOLDEM * 1.4);
    let top = area.top();
    columns.heads(fit, &painter, x, top, wide);
    let head_room = wide - columns.math - columns.simulated - columns.yours - 20.0;
    fit.words(&painter, x, top + 22.0, Align::Min, mono_bold, 16.0, 0.08, pal::muted(), head_room - 100.0, &"Your best hand from all seven cards".to_uppercase());
    let mut y = top + 46.0;
    for line in &lines {
        columns.line(ui, fit, x, y, wide, each, line);
        y += each;
    }
    if let Some(pair) = &pair {
        y += APART;
        columns.line(ui, fit, x, y, wide, each, pair);
        y += each;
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
