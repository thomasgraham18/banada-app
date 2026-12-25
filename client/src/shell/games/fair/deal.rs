//! "Deal them yourself": the controls, the line settling on the math and what
//! the run has counted.

use banada_ui::tip::Tip as _;
use super::*;

/// The chart reaches this far above and below the math.
const HALF: f64 = 0.15;

fn note(fit: Fit, painter: &Painter, x: f32, y: f32, wide: f32, ink: Color32, words: &str) -> f32 {
    let galley = painter.layout(words.to_owned(), fit.font(text, 23.0), ink, fit.len(wide));
    let tall = galley.size().y / fit.k;
    painter.galley(fit.pos(x, y), galley, ink);
    y + tall
}

impl Fair {
    /// The simulator in `area` (units). Returns where it ends.
    pub(super) fn deal(&mut self, ui: &mut egui::Ui, fit: Fit, area: Rect, small: bool) -> f32 {
        let wide = area.width().min(2500.0);
        let x = (area.width() - wide) / 2.0;
        let (left, right_x, right) = if small { (wide, x, wide) } else { (520.0, x + 610.0, wide - 610.0) };
        // The chart, its labels and the figures under it.
        let chart = if small { 380.0 } else { (right * 0.36).clamp(380.0, (area.height() - 320.0).max(380.0)) };
        let figures = self.figure_rows(small) as f32 * 96.0;
        let right_tall = 46.0 + chart + 40.0 + figures;
        let (controls_y, right_y) = if small {
            (area.top(), area.top() + 600.0)
        } else {
            (area.top() + ((area.height() - 520.0) / 2.0).max(0.0), area.top() + ((area.height() - right_tall) / 2.0).max(0.0))
        };
        let controls_end = self.controls(ui, fit, x, controls_y, left);
        let right_y = if small { controls_end + 40.0 } else { right_y };
        let end = self.settling(ui, fit, right_x, right_y, right, chart);
        let end = self.figures(ui, fit, right_x, end + 40.0, right, small);
        end.max(controls_end) + 20.0
    }

    fn controls(&mut self, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32) -> f32 {
        let painter = ui.painter().clone();
        let running = self.run.as_ref().is_some_and(|r| !r.over);
        fit.label(&painter, x, y + 8.0, Align::Min, 16.0, kit::accent(), "Simulate it yourself");
        let drops = self.game == Game::Plinko;
        let mut sizes = SIZES.map(|(_, name, shown)| (name, shown, None));
        if drops {
            sizes.iter_mut().zip(DROPS).for_each(|(size, name)| size.0 = name);
        }
        if let Some(i) = tabs(ui, fit, fit.rect(x, y + 36.0, wide.min(520.0), 52.0), &sizes, self.size, !running) {
            self.size = i;
        }
        let label = fit.label(&painter, x, y + 122.0, Align::Min, 16.0, pal::muted(), "Start number");
        let label = ui.interact(label, ui.scope_id().with("seed-label"), Sense::hover());
        label.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Start number"));
        let field = fit.rect(x, y + 142.0, wide.min(520.0), 48.0);
        let font = fit.font(mono_bold, 30.0);
        let edit = egui::TextEdit::singleline(&mut self.seed).char_limit(19).hint_text("a new one").font(font).frame(egui::Frame::new()).desired_width(field.width());
        let edit = ui.put(field, |ui: &mut egui::Ui| ui.add_enabled(!running, edit)).labelled_by(label.id);
        let under = if edit.has_focus() { kit::accent() } else { kit::look().line };
        painter.hline(field.x_range(), field.bottom(), Stroke::new(fit.len(2.0).max(1.0), under));
        self.seed.retain(|c| c.is_ascii_digit());

        let mut y = y + 208.0;
        if self.run.is_none() {
            y = note(fit, &painter, x, y, wide, pal::muted(), if drops { "Type a number to get the same drops as somebody else, or leave it empty." } else { "Type a number to get the same cards as somebody else, or leave it empty." }) + 16.0;
        }
        let word = if running { "Stop" } else { "Start" };
        let parts = [Part::Words(word)];
        if fit.button(ui, fit.rect(x, y, wide, 74.0), &Button::lit(word, &parts)).clicked() {
            if running {
                if let Some(run) = &self.run {
                    run.stop.store(true, Ordering::Relaxed);
                }
            } else {
                // Short enough to read out to a friend.
                let seed = self.seed.parse().unwrap_or_else(|_| fresh_seed() % 1_000_000_000);
                let wake = ui.ctx().clone();
                self.run = Run::start(self.game, seed, SIZES[self.size].0, move || wake.request_repaint());
                ui.ctx().request_repaint();
            }
        }
        y += 92.0;
        let done = self.run.as_ref().map_or(0.0, |r| part(r.tally.hands(), r.target) as f32);
        fit.progress(&painter, fit.rect(x, y, wide, 6.0), done, kit::accent());
        y += 26.0;
        y = note(fit, &painter, x, y, wide, pal::text(), if drops { "Your PC drops the chips itself, with play money. Your shells and your arch stay as they are." } else { "Your PC deals the hands itself, with play money. Your shells and your numbers stay as they are." });
        if let Some(run) = &self.run {
            let words = format!("Start number {}: same number, same {}.", run.seed, if drops { "drops" } else { "cards" });
            y = note(fit, &painter, x, y + 16.0, wide, pal::warm_white(), &words);
        }
        y
    }

    /// The share this game's chart follows, and what the math makes it.
    fn followed(&self) -> (&'static str, f64) {
        match self.game {
            Game::Twentyone => ("Share of hands won, as more hands are played", math().won),
            Game::Holdem => ("Share of hands that end as one pair, as more hands are played", part(HOLDEM_MADE[1], HOLDEM_TOTAL)),
            Game::Plinko => ("Share of drops in the middle slot, as more chips are dropped", part(odds::plinko_ways(6), 4096)),
        }
    }

    /// A line of the followed share against hands played (log), settling onto
    /// the dashed line of the math. Returns where it ends.
    fn settling(&self, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, tall: f32) -> f32 {
        let painter = ui.painter().clone();
        let (what, math) = self.followed();
        let target = self.run.as_ref().map_or(SIZES[self.size].0, |r| r.target);
        let mut top = y + 10.0;
        fit.words(&painter, x, top, Align::Min, mono_bold, 16.0, 0.1, kit::accent(), wide * 0.62, &what.to_uppercase());
        if let Some(run) = &self.run {
            let done = run.tally.hands();
            let state = match () {
                _ if !run.over => "Dealing",
                _ if done >= run.target => "Done",
                _ => "Stopped",
            };
            let unit = if self.game == Game::Plinko { "drops" } else { "hands" };
            let words = format!("{state} · {} of {} {unit}", count(done), count(run.target));
            fit.words(&painter, x + wide, top, Align::Max, mono_bold, 17.0, 0.0, pal::warm_white(), wide * 0.36, &words);
        }
        top += 36.0;

        let points: &[(u64, f64)] = self.run.as_ref().map_or(&[], |r| &r.points);
        let whole = fit.rect(x, top, wide, tall);
        let response = ui.interact(whole, ui.scope_id().with("fair-chart"), Sense::hover());
        let now = points.last().map_or_else(String::new, |p| format!(", now {}", percent(p.1)));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Chart: the math says {}{now}", percent(math))));
        let plot = Rect::from_min_max(whole.min + fit.vec(80.0, 34.0), whole.max - fit.vec(10.0, 40.0));
        let (from, to) = ((CHART_FROM as f64).log10(), (target as f64).log10());
        let at_x = |hands: u64| plot.left() + ((hands as f64).log10() - from) as f32 / (to - from) as f32 * plot.width();
        let at_y = |share: f64| plot.center().y - ((share - math) / HALF).clamp(-1.0, 1.0) as f32 * plot.height() / 2.0;
        let font = fit.font(mono, 20.0);
        let grid = Stroke::new(1.0, kit::look().line_soft);
        for off in [-HALF, -HALF / 2.0, HALF / 2.0, HALF] {
            painter.hline(plot.x_range(), at_y(math + off), grid);
            painter.text(pos2(plot.left() - fit.len(14.0), at_y(math + off)), egui::Align2::RIGHT_CENTER, format!("{:.0}%", (math + off) * 100.0), font.clone(), pal::muted());
        }
        let mut tick = CHART_FROM;
        while tick <= target {
            let words = match tick {
                1_000_000 => "1 million".to_owned(),
                n => count(n),
            };
            let align = if tick * 10 > target { egui::Align2::RIGHT_CENTER } else { egui::Align2::CENTER_CENTER };
            painter.text(pos2(at_x(tick), plot.bottom() + fit.len(26.0)), align, words, font.clone(), pal::muted());
            tick *= 10;
        }
        painter.extend(Shape::dashed_line(&[pos2(plot.left(), at_y(math)), pos2(plot.right(), at_y(math))], Stroke::new(fit.len(2.5).max(1.0), kit::accent()), fit.len(10.0).max(4.0), fit.len(10.0).max(4.0)));
        fit.words(&painter, x + wide - 10.0, top + 14.0, Align::Max, mono_bold, 21.0, 0.0, pal::warm_white(), wide, &format!("The math: {}", percent(math)));

        let shown: Vec<(u64, f64)> = points.iter().copied().filter(|p| p.0 >= CHART_FROM).collect();
        let line: Vec<Pos2> = shown.iter().map(|p| pos2(at_x(p.0), at_y(p.1))).collect();
        let end = line.last().copied();
        painter.add(Shape::line(line, Stroke::new(fit.len(4.0).max(1.5), pal::coral())));
        if let Some(end) = end {
            painter.circle(end, fit.len(8.0).max(3.0), pal::coral(), Stroke::new(fit.len(3.0).max(1.0), kit::look().ground));
        }
        // The pointer says the figures at its place.
        if let Some(pointer) = response.hover_pos() {
            if let Some(&(hands, share)) = shown.iter().min_by(|a, b| (at_x(a.0) - pointer.x).abs().total_cmp(&(at_x(b.0) - pointer.x).abs())) {
                painter.circle_stroke(pos2(at_x(hands), at_y(share)), fit.len(10.0).max(4.0), Stroke::new(1.5, pal::warm_white()));
                let unit = if self.game == Game::Plinko { "drops" } else { "hands" };
                response.tip_at_pointer(format!("{} {unit}: {}. The math: {}.", count(hands), percent(share), percent(math)));
            }
        }
        top + tall
    }

    /// Rows of figures under the chart.
    fn figure_rows(&self, small: bool) -> usize {
        match (self.game, small) {
            (Game::Twentyone, false) => 2,
            (Game::Holdem | Game::Plinko, false) => 3,
            (Game::Twentyone, true) => 3,
            (Game::Holdem | Game::Plinko, true) => 4,
        }
    }

    /// Every figure of the run beside the math's: the one that counts large,
    /// the others in a grid. Returns where they end.
    fn figures(&self, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, small: bool) -> f32 {
        let painter = ui.painter().clone();
        let rows = match self.run.as_ref().map(|r| r.tally) {
            Some(Tally::Twentyone(t)) => rows21(&[&math21, &|i| sim21(&t, i)]),
            Some(Tally::Holdem(h)) => rows_holdem(&[&math_holdem, &|i| sim_holdem(&h, i)]),
            Some(Tally::Plinko(p)) => plinko::rows(&[&plinko::math, &|i| plinko::sim(&p, i)]),
            None => match self.game {
                Game::Twentyone => rows21(&[&math21, &|_| None]),
                Game::Holdem => rows_holdem(&[&math_holdem, &|_| None]),
                Game::Plinko => plinko::rows(&[&plinko::math, &|_| None]),
            },
        };
        // Shells back per 100, or the share that ends as one pair.
        // Plinko: shells back per 100 of one drop.
        let large = match self.game {
            Game::Twentyone => rows.len() - 1,
            Game::Holdem => 1,
            Game::Plinko => plinko::LARGE,
        };
        let columns = if small { 3 } else { 4 };
        let gap = 24.0;
        let each = (wide - gap * (columns - 1) as f32) / columns as f32;
        let others: Vec<usize> = (0..rows.len()).filter(|&i| i != large).collect();
        // The large one takes two rows of the first column.
        let places = (0..).map(|n| (n % columns, n / columns)).filter(|&(column, row)| column > 0 || row >= 2);
        let cell = |ui: &mut egui::Ui, column: usize, row: usize, tall: f32, size: f32, ink: Color32, i: usize| {
            let (name, said) = &rows[i];
            let (left, top) = (x + column as f32 * (each + gap), y + row as f32 * 96.0);
            let rect = fit.rect(left, top, each, tall);
            painter.hline(rect.x_range(), rect.top(), Stroke::new(fit.len(1.5).max(1.0), kit::look().line_soft));
            let run = said.get(1).map_or(NONE, String::as_str);
            let told = format!("{name}: this run {run}, the math {}", said[0]);
            let response = ui.interact(rect, ui.scope_id().with(("fair-figure", i)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, told.clone()));
            fit.words(&painter, left, top + 14.0 + size / 2.0, Align::Min, mono_bold, size, 0.0, ink, each, run);
            let under = top + 14.0 + size + 16.0;
            fit.words(&painter, left, under, Align::Min, text, 19.0, 0.0, pal::muted(), each, name);
            fit.words(&painter, left, under + 24.0, Align::Min, mono, 18.0, 0.0, pal::muted(), each, &format!("The math {}", said[0]));
            response.tip(told);
        };
        cell(ui, 0, 0, 188.0, 60.0, kit::accent(), large);
        let mut last = 1;
        for (i, (column, row)) in others.into_iter().zip(places) {
            cell(ui, column, row, 92.0, 28.0, pal::warm_white(), i);
            last = last.max(row);
        }
        y + (last + 1) as f32 * 96.0
    }
}
