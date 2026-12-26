//! The page's front, as the owner approved it on December 26: a hundred hands
//! as blocks that fall into bins, Mr. Walrus beside them, three plain facts,
//! and the ways on to all the numbers and to how it's dealt.
//!
//! Before a press the bins hold the usual hundred, worked out from the odds.
//! "Deal 100" plays a hundred real hands with the game's own dealing code
//! (`odds`), so every block is a hand that was dealt.

use banada_core::plinko;

use super::*;

/// How far one block starts after the one before, and how long its fall takes.
const APART: f64 = 0.024;
const FALL: f64 = 0.52;
/// Plinko's chips go down the rows first, then drop into their bin.
const ROWS_TAKE: f64 = 1.1;
const DROP_TAKE: f64 = 0.22;
/// The blocks of one hundred.
const HUNDRED: usize = 100;

/// The hot run's figures, measured by `odds::hot_run` (its test holds them).
const DOUBLE_IN: u32 = 12;
const TEN_IN: u32 = 48;
/// Said under them, so a hot run isn't taken for the usual one.
const LONG_RUNS: &str = "Most long runs still end lower. The house keeps a little.";

/// A hundred of one game, dealt on this PC: the bin of each block in turn.
pub(super) struct Hundred {
    blocks: Vec<usize>,
    /// Plinko: the path each chip takes down the rows.
    paths: Vec<u16>,
    /// When it was dealt, set on the first frame that draws it.
    since: Option<f64>,
}

/// Play until there are a hundred hands (a split makes two) or drops.
pub(super) fn hundred(game: Game, seed: u64) -> Hundred {
    let mut blocks = Vec::with_capacity(HUNDRED + 4);
    let mut paths = Vec::new();
    match game {
        Game::Twentyone => {
            let mut run = odds::twentyone(seed);
            let mut before = *run.tally();
            while blocks.len() < HUNDRED {
                run.run(1);
                let now = *run.tally();
                for (bin, many) in [now.won - before.won, now.pushed - before.pushed, now.lost - before.lost, now.surrendered - before.surrendered].into_iter().enumerate() {
                    blocks.extend(std::iter::repeat_n(bin, many as usize));
                }
                before = now;
            }
        }
        Game::Holdem => {
            let mut run = odds::holdem(seed);
            let mut before = *run.tally();
            while blocks.len() < HUNDRED {
                run.run(1);
                let now = *run.tally();
                if let Some(made) = (0..now.made.len()).find(|&i| now.made[i] > before.made[i]) {
                    blocks.push(made.min(BETTER));
                }
                before = now;
            }
        }
        Game::Plinko => {
            // The very paths `odds::plinko` would take from this number.
            paths = (1..=HUNDRED as u64).map(|drawn| plinko::path(seed.max(1), drawn)).collect();
            blocks = paths.iter().map(|p| p.count_ones() as usize).collect();
        }
    }
    blocks.truncate(HUNDRED);
    Hundred { blocks, paths, since: None }
}

/// Four of a kind and the straight flush share Hold'em's last bin.
const BETTER: usize = 7;

/// Whole blocks out of 100 for these shares of one whole, rounded so that they
/// still come to 100.
pub(super) fn of_hundred(shares: &[f64]) -> Vec<usize> {
    let whole: f64 = shares.iter().sum();
    let exact: Vec<f64> = shares.iter().map(|s| s / whole * 100.0).collect();
    let mut blocks: Vec<usize> = exact.iter().map(|e| e.floor() as usize).collect();
    let mut by_rest: Vec<usize> = (0..shares.len()).collect();
    by_rest.sort_by(|&a, &b| exact[b].fract().total_cmp(&exact[a].fract()));
    let left = 100 - blocks.iter().sum::<usize>();
    for &i in by_rest.iter().take(left) {
        blocks[i] += 1;
    }
    blocks
}

/// The usual hundred of a game. Plinko's board is even, so both sides are
/// rounded alike and the middle takes what is left.
fn usual(game: Game, bins: &[(String, Color32, f64)]) -> Vec<usize> {
    let shares: Vec<f64> = bins.iter().map(|b| b.2).collect();
    if game != Game::Plinko {
        return of_hundred(&shares);
    }
    let middle = plinko::ROWS / 2;
    let mut blocks: Vec<usize> = shares.iter().map(|s| (s * 100.0).round() as usize).collect();
    blocks[middle] = 0;
    blocks[middle] = 100 - blocks.iter().sum::<usize>();
    blocks
}

/// What the game's bins are called, with their colours and their usual shares.
fn bins(game: Game) -> Vec<(String, Color32, f64)> {
    match game {
        Game::Twentyone => {
            let m = math();
            [("Win", pal::mint(), m.won), ("Tie", pal::violet(), m.pushed), ("Lose", pal::coral(), m.lost), ("Give up", pal::muted(), m.surrendered)]
                .into_iter()
                .map(|(name, ink, share)| (name.to_owned(), ink, share))
                .collect()
        }
        Game::Holdem => {
            let names = ["High card", "Pair", "Two pair", "Three", "Straight", "Flush", "Full house", "Better"];
            let inks = [pal::muted(), kit::accent(), pal::mint(), pal::violet(), pal::amber(), pal::error(), pal::coral(), pal::warm_white()];
            names
                .into_iter()
                .zip(inks)
                .enumerate()
                .map(|(i, (name, ink))| {
                    let made = if i == BETTER { HOLDEM_MADE[BETTER] + HOLDEM_MADE[BETTER + 1] } else { HOLDEM_MADE[i] };
                    (name.to_owned(), ink, part(made, HOLDEM_TOTAL))
                })
                .collect()
        }
        Game::Plinko => {
            let inks = [pal::warm_white(), pal::error(), pal::amber(), pal::violet(), kit::accent(), pal::muted(), pal::coral()];
            (0..=plinko::ROWS)
                .map(|slot| (format!("{}x", plinko::PAYS[slot] as f64 / 10.0), inks[slot.min(plinko::ROWS - slot)], part(odds::plinko_ways(slot), 4096)))
                .collect()
        }
    }
}

fn headline(game: Game) -> String {
    match game {
        Game::Twentyone => format!("Play it by the book and about {:.1} of every 100 shells come back", math().back * 100.0),
        Game::Holdem => format!("A pair or better in about {:.0} of every 100 hands", 100.0 - part(HOLDEM_MADE[0], HOLDEM_TOTAL) * 100.0),
        Game::Plinko => format!("About {:.0} of every 100 shells come back, with the arch", odds::plinko_back_with_arch() * 100.0),
    }
}

fn under_headline(game: Game) -> String {
    match game {
        Game::Twentyone => "Each block is one hand. Deal 100 and see where yours land.".to_owned(),
        Game::Holdem => "Your best five from all seven cards.".to_owned(),
        Game::Plinko => format!(
            "Even odds left or right at {} rows. Every {} drops fill Mr. Walrus's arch, and {} free chips fall.",
            plinko::ROWS,
            odds::PLINKO_FULL,
            odds::PLINKO_POUR
        ),
    }
}

fn walrus_line(game: Game) -> &'static str {
    match game {
        Game::Twentyone => "Count them yourself, old bean.",
        Game::Holdem => "A fresh deck every hand. Quite proper.",
        Game::Plinko => "The path is drawn before the chip drops.",
    }
}

/// The facts at the right: a figure and what it is.
fn facts(game: Game) -> Vec<(String, &'static str)> {
    match game {
        Game::Twentyone => vec![
            (format!("{:.1}%", math().walrus_busts * 100.0), "of hands, Mr. Walrus busts"),
            (format!("{:.1}%", math().naturals_paid * 100.0), "of hands are a blackjack that pays"),
            ("Shuffled blind".to_owned(), "The shuffle never hears your bet or your shells"),
        ],
        Game::Holdem => {
            let better = part(HOLDEM_MADE[BETTER] + HOLDEM_MADE[BETTER + 1], HOLDEM_TOTAL);
            vec![
                ("1 in 17".to_owned(), "hands you are dealt a pair"),
                (format!("1 in {:.0}", (1.0 / better / 100.0).round() * 100.0), "is four of a kind or better"),
                ("Shuffled blind".to_owned(), "The shuffle never hears the bets or the chips"),
            ]
        }
        Game::Plinko => vec![
            (format!("1 in {DOUBLE_IN}"), "players double their shells at some point, starting with 20 of their biggest chip"),
            (format!("1 in {TEN_IN}"), "reach ten times what they started with"),
            ("One 100x".to_owned(), "pays 100 chips: five times that start. About 1 drop in 2,000"),
        ],
    }
}

/// One block, lit from inside.
fn block(painter: &Painter, center: Pos2, side: f32, ink: Color32) {
    let rect = Rect::from_center_size(center, vec2(side, side));
    painter.rect_filled(rect, side * 0.16, ink.gamma_multiply(0.2));
    painter.rect_stroke(rect, side * 0.16, Stroke::new((side * 0.09).max(1.0), ink), StrokeKind::Inside);
    painter.rect_filled(Rect::from_center_size(center, vec2(side, side) * 0.16), 0.0, ink);
}

/// The bins' place (units): the columns' edges and the floor.
#[derive(Clone, Copy)]
struct Bins {
    x: f32,
    wide: f32,
    top: f32,
    floor: f32,
}

impl Fair {
    /// The front in `area` (units). Returns where it ends.
    pub(super) fn top(&mut self, ui: &mut egui::Ui, fit: Fit, area: Rect, small: bool, moves: bool) -> f32 {
        let painter = ui.painter().clone();
        let wide = area.width().min(2500.0);
        let x = (area.width() - wide) / 2.0;
        let middle = area.center().x;

        // The one thing to take away.
        let size = if small { 36.0 } else { 46.0 };
        let tall = centred(&painter, fit, headline(self.game), text_strong, size, pal::warm_white(), middle, area.top(), wide);
        let under = area.top() + tall + 10.0;
        let head_foot = under + centred(&painter, fit, under_headline(self.game), text, 25.0, pal::muted(), middle, under, wide);

        // The bins, with Mr. Walrus and the facts beside them where there is room.
        let side = if small { 0.0 } else { (wide * 0.235).clamp(380.0, 600.0) };
        // A short window scrolls a little rather than squeeze the bins.
        let buttons = (area.bottom() - 130.0).max(head_foot + if small { 450.0 } else { 658.0 });
        let bins = Bins { x: x + side + if small { 0.0 } else { 36.0 }, wide: wide - side * 2.0 - if small { 0.0 } else { 72.0 }, top: head_foot + if !small { 60.0 } else if self.game == Game::Plinko { 10.0 } else { 40.0 }, floor: buttons - if self.game == Game::Plinko { 144.0 } else { 162.0 } };
        self.bins(ui, fit, bins, moves);

        let buttons_end = self.ways_on(ui, fit, x, buttons, wide, small);
        if small {
            return self.facts(ui, fit, x, buttons_end + 30.0, wide) + 20.0;
        }
        let foot = bins.floor;
        walrus(ui, fit, x, side, foot, walrus_line(self.game));
        self.facts(ui, fit, x + wide - side, bins.top, side);
        buttons_end + 20.0
    }

    fn bins(&mut self, ui: &mut egui::Ui, fit: Fit, place: Bins, moves: bool) {
        let painter = ui.painter().clone();
        let game = self.game;
        let pegs = game == Game::Plinko;
        let bins = bins(game);
        let n = bins.len();
        let each = place.wide / n as f32;
        let usual = usual(game, &bins);
        // Plinko's rows of blocks stand over its bins.
        // (A short window gives them more of it, or the rows close up into stripes.)
        let pegged = if place.floor - place.top < 330.0 { 0.68 } else { 0.55 };
        let open = if pegs { place.top + (place.floor - place.top) * pegged } else { place.top };

        // Blocks as large as the bins allow, so the fullest pile fills them.
        // How many stand side by side is whatever lets them be largest.
        let dealt_most = self.hundred.as_ref().map_or(0, |h| (0..n).map(|bin| h.blocks.iter().filter(|&&b| b == bin).count()).max().unwrap_or(0));
        let fullest = usual.iter().copied().max().unwrap_or(0).max(1);
        // A little air over the usual pile, more only if this hundred needs it.
        let room_for = (fullest * 8 / 7).max(dealt_most);
        let tall = place.floor - open - 8.0;
        let step_for = |across: usize| ((each - 18.0) / across as f32).min(tall / room_for.div_ceil(across) as f32);
        let across = (2..=if pegs { 3 } else { 8 }).max_by(|&a, &b| step_for(a).total_cmp(&step_for(b))).unwrap_or(3);
        let step = step_for(across);
        let side = step * 0.86;

        let now = ui.input(|i| i.time);
        let dealt = self.hundred.as_mut().map(|h| {
            let since = now - *h.since.get_or_insert(now);
            (h.blocks.clone(), h.paths.clone(), since)
        });

        for (i, (name, ink, _)) in bins.iter().enumerate() {
            let (left, right) = (place.x + each * i as f32 + 5.0, place.x + each * (i + 1) as f32 - 5.0);
            let stroke = Stroke::new(fit.len(2.0).max(1.0), ink.gamma_multiply(0.55));
            painter.add(Shape::line(vec![fit.pos(left, open), fit.pos(left, place.floor), fit.pos(right, place.floor), fit.pos(right, open)], stroke));
            let at = place.x + each * (i as f32 + 0.5);
            let label = if pegs { name.clone() } else { name.to_uppercase() };
            fit.words(&painter, at, place.floor + if pegs { 68.0 } else { 92.0 }, Align::Center, mono_bold, if n > 4 { 18.0 } else { 22.0 }, 0.06, *ink, each - 4.0, &label);
        }
        if pegs {
            for row in 0..plinko::ROWS {
                for k in 0..=row {
                    let at = fit.pos(place.x + place.wide / 2.0 + (k as f32 - row as f32 / 2.0) * each, peg_y(place.top, open, row));
                    let dot = if pegged > 0.6 { 6.0 } else { 8.0 };
                    painter.rect_filled(Rect::from_center_size(at, fit.vec(dot, dot)), 0.0, kit::look().line);
                }
            }
        }

        let mut counts = vec![0usize; n];
        let resting = |bin: usize, nth: usize| {
            let x = place.x + each * (bin as f32 + 0.5) + ((nth % across) as f32 - (across - 1) as f32 / 2.0) * step;
            let y = place.floor - side / 2.0 - 6.0 - (nth / across) as f32 * step;
            (x, y)
        };
        // Inside the bins' own height, so nothing falls across the words above.
        let top_middle = (place.x + place.wide / 2.0, place.top + side / 2.0);
        match &dealt {
            None => {
                for (bin, &many) in usual.iter().enumerate() {
                    for nth in 0..many {
                        let (x, y) = resting(bin, nth);
                        block(&painter, fit.pos(x, y), fit.len(side), bins[bin].1);
                    }
                }
                counts.clone_from(&usual);
            }
            Some((blocks, paths, since)) => {
                let mut nths = vec![0usize; n];
                let mut falling = false;
                for (i, &bin) in blocks.iter().enumerate() {
                    let nth = nths[bin];
                    nths[bin] += 1;
                    let t = if moves { since - i as f64 * APART } else { 60.0 };
                    let (x, y) = resting(bin, nth);
                    let lasts = if pegs { ROWS_TAKE + DROP_TAKE } else { FALL };
                    if t < lasts {
                        falling = true;
                    } else {
                        counts[bin] += 1;
                        block(&painter, fit.pos(x, y), fit.len(side), bins[bin].1);
                        continue;
                    }
                    if t < 0.0 {
                        continue;
                    }
                    if !pegs {
                        let along = (t / FALL) as f32;
                        let at = (
                            top_middle.0 + (x - top_middle.0) * along,
                            top_middle.1 + (y - top_middle.1) * along * along,
                        );
                        block(&painter, fit.pos(at.0, at.1), fit.len(side), bins[bin].1);
                    } else if t < ROWS_TAKE {
                        let through = (t / ROWS_TAKE) as f32 * plinko::ROWS as f32;
                        let row = (through as usize).min(plinko::ROWS - 1);
                        let into = through - row as f32;
                        let path = paths.get(i).copied().unwrap_or(0);
                        let right = |rows: usize| (path & ((1u16 << rows) - 1)).count_ones() as f32;
                        let at_row = |row: usize| place.x + place.wide / 2.0 + (right(row) - row as f32 / 2.0) * each;
                        let x = at_row(row) + (at_row(row + 1) - at_row(row)) * into;
                        let y = peg_y(place.top, open, row) - 16.0 + (peg_y(place.top, open, 1) - peg_y(place.top, open, 0)) * into - (into * std::f32::consts::PI).sin() * 8.0;
                        block(&painter, fit.pos(x, y), fit.len(16.0), kit::accent());
                    } else {
                        let along = ((t - ROWS_TAKE) / DROP_TAKE) as f32;
                        let from = (place.x + each * (bin as f32 + 0.5), open - 10.0);
                        block(&painter, fit.pos(from.0 + (x - from.0) * along, from.1 + (y - from.1) * along * along), fit.len(side), bins[bin].1);
                    }
                }
                if falling {
                    ui.ctx().request_repaint();
                }
            }
        }

        for (i, (name, _, _)) in bins.iter().enumerate() {
            let at = place.x + each * (i as f32 + 0.5);
            let (size, y) = match () {
                _ if pegs => (28.0, place.floor + 32.0),
                _ if n > 4 => (44.0, place.floor + 40.0),
                _ => (64.0, place.floor + 44.0),
            };
            fit.words(&painter, at, y, Align::Center, mono_bold, size, 0.0, pal::warm_white(), each - 4.0, &counts[i].to_string());
            if dealt.is_some() && !pegs {
                let usually = if usual[i] == 0 { "usually under 1".to_owned() } else { format!("usually {}", usual[i]) };
                fit.words(&painter, at, place.floor + 120.0, Align::Center, mono, 17.0, 0.0, pal::muted(), each - 4.0, &usually);
            }
            let told = format!("{name}: {} in 100", counts[i]);
            let column = fit.rect(place.x + each * i as f32, open, each, place.floor + 108.0 - open);
            ui.interact(column, ui.scope_id().with(("fair-bin", i)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, told.clone()));
        }
    }

    /// "All the numbers", the deal, "How it's dealt", and what the bins show.
    /// Returns where they end.
    fn ways_on(&mut self, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32, small: bool) -> f32 {
        let painter = ui.painter().clone();
        let pegs = self.game == Game::Plinko;
        let gap = 30.0;
        let beside = if small { (wide - 340.0 - gap * 2.0) / 2.0 } else { 340.0 };
        let left = x + (wide - (340.0 + 2.0 * (beside + gap))) / 2.0;
        let go = if pegs { "Drop 100" } else { "Deal 100" };
        let how = if pegs { "How it falls" } else { "How it's dealt" };
        let parts = [Part::Words("All the numbers")];
        if fit.button(ui, fit.rect(left, y + 8.0, beside, 62.0), &Button::outline("All the numbers", &parts, kit::accent())).clicked() {
            (self.view, self.shown) = (View::Odds, None);
            ui.ctx().request_repaint();
        }
        if go_key(ui, fit, fit.rect(left + beside + gap, y, 340.0, 72.0), go) {
            // A new number each press.
            self.hundred = Some(hundred(self.game, fresh_seed()));
            ui.ctx().request_repaint();
        }
        let parts = [Part::Words(how)];
        if fit.button(ui, fit.rect(left + beside + gap + 340.0 + gap, y + 8.0, beside, 62.0), &Button::outline(how, &parts, kit::accent())).clicked() {
            self.view = View::How;
            ui.ctx().request_repaint();
        }
        let note = if self.hundred.is_some() {
            if pegs { "These are your 100 drops." } else { "The big numbers are your 100. The small ones are the usual." }
        } else if pegs {
            "This is the usual 100 drops."
        } else {
            "This is the usual 100."
        };
        fit.words(&painter, x + wide / 2.0, y + 104.0, Align::Center, text, 20.0, 0.0, pal::muted(), wide, note);
        y + 120.0
    }

    /// The three facts from `y` down. Returns where they end.
    fn facts(&self, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, wide: f32) -> f32 {
        let painter = ui.painter().clone();
        let mut y = y;
        if self.game == Game::Plinko {
            fit.label(&painter, x, y + 8.0, Align::Min, 16.0, kit::accent(), "A hot run");
            y += 28.0;
        }
        for (i, (figure, words)) in facts(self.game).into_iter().enumerate() {
            let blind = figure == "Shuffled blind";
            let (size, ink) = if blind { (32.0, pal::mint()) } else { (46.0, pal::warm_white()) };
            fit.words(&painter, x, y + 34.0, Align::Min, mono_bold, size, 0.0, ink, wide, &figure);
            let galley = painter.layout(words.to_owned(), fit.font(text, 23.0), pal::text(), fit.len(wide));
            let tall = galley.size().y / fit.k;
            painter.galley(fit.pos(x, y + 66.0), galley, pal::text());
            let foot = y + 66.0 + tall + 18.0;
            painter.hline(fit.pos(x, 0.0).x..=fit.pos(x + wide, 0.0).x, fit.pos(0.0, foot).y, Stroke::new(fit.len(1.5).max(1.0), kit::look().line_soft));
            let told = format!("{figure} {words}");
            ui.interact(fit.rect(x, y, wide, foot - y), ui.scope_id().with(("fair-fact", i)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, told.clone()));
            y = foot + 14.0;
        }
        if self.game == Game::Plinko {
            let galley = painter.layout(LONG_RUNS.to_owned(), fit.font(text, 21.0), pal::muted(), fit.len(wide));
            let tall = galley.size().y / fit.k;
            painter.galley(fit.pos(x, y), galley, pal::muted());
            y += tall;
        }
        y
    }
}

/// Mr. Walrus in a column `side` wide from `x`, what he says under him, the
/// column's foot at `foot`.
pub(super) fn walrus(ui: &mut egui::Ui, fit: Fit, x: f32, side: f32, foot: f32, words: &'static str) {
    let painter = ui.painter().clone();
    // He stands, and holds still: his idle lifts an arm now and then,
    // which the owner reads as a salute.
    let scale = fit.len(side) / 22.0;
    let stands = fit.pos(x + side / 2.0, foot - 130.0);
    igloo_art::paint_walrus_move(&painter, stands, scale, 0.0, "idle", 0.0, false);
    let mut job = kit::walrus::job(words, fit.size(28.0), fit.len(side.min(440.0) - 60.0));
    job.halign = Align::Center;
    let galley = painter.layout_job(job);
    let size = galley.size() + fit.vec(36.0, 28.0);
    let bubble = Rect::from_min_size(fit.pos(x + side / 2.0, foot - 96.0) - vec2(size.x / 2.0, 0.0), size);
    painter.rect_stroke(bubble, fit.len(14.0), Stroke::new(fit.len(1.5).max(1.0), kit::look().line), StrokeKind::Inside);
    painter.galley(pos2(bubble.center().x, bubble.top() + fit.len(14.0)), galley, kit::walrus::ink());
    ui.interact(bubble, ui.scope_id().with("fair-walrus"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

/// The page's one main key: coral, raised on a darker edge, sinking when held.
fn go_key(ui: &mut egui::Ui, fit: Fit, rect: Rect, words: &str) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("fair-go", words)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    let painter = ui.painter();
    let (edge, radius) = (fit.len(8.0), fit.len(16.0));
    let cap = rect.translate(vec2(0.0, if response.is_pointer_button_down_on() { edge * 0.7 } else { 0.0 }));
    painter.rect_filled(rect.translate(vec2(0.0, edge)), radius, pal::coral().lerp_to_gamma(kit::look().ground, 0.4));
    painter.rect_filled(cap, radius, pal::coral());
    if response.hovered() || response.has_focus() {
        painter.rect_stroke(cap, radius, Stroke::new(fit.len(2.5).max(1.0), pal::warm_white()), StrokeKind::Inside);
    }
    let galley = kit::fit::line(painter, cap.width() - fit.len(30.0), kit::fit::LEAST_TEXT, fit.font(mono_bold, 30.0), 0.12, pal::on_fill(), &words.to_uppercase());
    painter.galley(cap.center() - galley.size() / 2.0, galley, pal::on_fill());
    response.clicked()
}

/// Words centred on `middle` from `top` down. More than one line: of like
/// length, so no word is left alone. Returns their height (units).
#[allow(clippy::too_many_arguments)]
fn centred(painter: &Painter, fit: Fit, words: String, of: fn(f32) -> egui::FontId, size: f32, ink: Color32, middle: f32, top: f32, wide: f32) -> f32 {
    let font = fit.font(of, size);
    let whole = painter.layout_no_wrap(words.clone(), font.clone(), ink).size().x;
    let room = fit.len(wide);
    let wrap = if whole <= room { room } else { (whole / (whole / room).ceil() * 1.08).min(room) };
    let mut job = egui::text::LayoutJob::simple(words, font, ink, wrap);
    job.halign = Align::Center;
    let galley = painter.layout_job(job);
    let tall = galley.size().y / fit.k;
    painter.galley(fit.pos(middle, top), galley, ink);
    tall
}

/// How high the pegs of `row` stand, between the top and the bins' mouths.
fn peg_y(top: f32, open: f32, row: usize) -> f32 {
    top + (open - top - 24.0) * (row as f32 + 0.5) / plinko::ROWS as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_hundred_is_a_hundred() {
        for game in [Game::Twentyone, Game::Holdem, Game::Plinko] {
            let usual = of_hundred(&bins(game).iter().map(|b| b.2).collect::<Vec<_>>());
            assert_eq!(usual.iter().sum::<usize>(), 100, "{game:?}");
        }
        assert_eq!(of_hundred(&bins(Game::Twentyone).iter().map(|b| b.2).collect::<Vec<_>>()), [43, 8, 45, 4]);
        assert_eq!(of_hundred(&[1.0, 1.0, 1.0, 0.0]), [34, 33, 33, 0]);
    }

    #[test]
    fn plinkos_usual_hundred_is_even_on_both_sides() {
        let blocks = usual(Game::Plinko, &bins(Game::Plinko));
        assert_eq!(blocks, [0, 0, 2, 5, 12, 19, 24, 19, 12, 5, 2, 0, 0]);
    }

    #[test]
    fn a_hundred_dealt_is_a_hundred_of_the_games_own_hands() {
        for game in [Game::Twentyone, Game::Holdem, Game::Plinko] {
            let a = hundred(game, 9);
            assert_eq!(a.blocks.len(), 100, "{game:?}");
            assert!(a.blocks.iter().all(|&b| b < bins(game).len()));
            assert_eq!(a.blocks, hundred(game, 9).blocks);
        }
        let mut run = odds::plinko(9);
        run.run(100);
        let slots = hundred(Game::Plinko, 9).blocks;
        for slot in 0..13 {
            assert_eq!(run.tally().slots[slot], slots.iter().filter(|&&s| s == slot).count() as u64);
        }
    }

    #[test]
    fn the_headlines_say_the_games_own_numbers() {
        assert!(headline(Game::Twentyone).contains("99.6 of every 100"));
        assert!(headline(Game::Holdem).contains("about 83 of every 100"));
        assert!(headline(Game::Plinko).contains("About 98 of every 100"));
        assert_eq!(facts(Game::Holdem)[1].0, "1 in 500");
    }

    #[test]
    fn the_hot_run_figures_are_the_games_own() {
        let (double, ten) = odds::hot_run(20_000);
        assert!((double - f64::from(DOUBLE_IN)).abs() < 0.8, "1 in {double}");
        assert!((ten - f64::from(TEN_IN)).abs() < 5.0, "1 in {ten}");
    }
}
