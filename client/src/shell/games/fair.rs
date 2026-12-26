//! "Fair games": a hundred hands to deal and the few facts that matter (`top`),
//! behind it the odds worked out, what 20 million hands gave and what this PC
//! has counted (`odds`), a simulator to run here (`deal`), and how the cards
//! are dealt and checked (`how`). Plinko's numbers are in `plinko`; its tab
//! goes when the owner closes it (`Fair::plinko`). It reads the counters and
//! the kept proofs, nothing else: the page has no access to the igloo, its shells or the save.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    blackjack::{fresh_seed, Card},
    fair,
    odds::{self, Holdem, Plinko, Twentyone, TwentyoneMath, HOLDEM_MADE, HOLDEM_TOTAL, SIM_HOLDEM, SIM_TWENTYONE},
    stats::{self, Stats},
};
use banada_ui::{self as kit, igloo_art, fit::{Arrangement, Button, Fit, Part}, mono, mono_bold, pal, sticker::{self, Sticker}, text, text_strong};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};

use super::{top_bar, Purse, Who, ALL_GAMES};
use crate::{games::save::{IglooSave, Kept}, services::settings::Settings, shell::{Nav, Page}};

mod deal;
mod how;
mod odds_view;
mod plinko;
mod top;

/// How many hands (or drops), its name, and what its tab says.
const SIZES: [(u64, &str, &str); 3] = [(100, "100 hands", "100"), (10_000, "10,000 hands", "10,000"), (1_000_000, "1 million hands", "1 million")];
/// The worker tells the page no more often than this.
const TELL: Duration = Duration::from_millis(50);
/// Hands between two looks at Stop, and two yields.
const BATCH: u64 = 500;
/// The all-in meter waits for this many.
const ALL_INS: u64 = 30;
/// The chart starts here; fewer hands jump about too much to mean anything.
const CHART_FROM: u64 = 10;
/// The names of the same sizes for Plinko.
const DROPS: [&str; 3] = ["100 drops", "10,000 drops", "1 million drops"];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Game {
    #[default]
    Twentyone,
    Holdem,
    Plinko,
}

#[derive(Clone, Copy)]
enum Tally {
    Twentyone(Twentyone),
    Holdem(Holdem),
    Plinko(Plinko),
}

impl Tally {
    fn empty(game: Game) -> Tally {
        match game {
            Game::Twentyone => Tally::Twentyone(Twentyone::default()),
            Game::Holdem => Tally::Holdem(Holdem::default()),
            Game::Plinko => Tally::Plinko(Plinko::default()),
        }
    }

    fn hands(&self) -> u64 {
        match self {
            Tally::Twentyone(t) => t.hands,
            Tally::Holdem(h) => h.hands,
            Tally::Plinko(p) => p.drops,
        }
    }

    /// The one number the chart follows: hands won, hands ending as a pair,
    /// or drops in the middle slot.
    fn followed(&self) -> f64 {
        match self {
            Tally::Twentyone(t) => part(t.won, t.played),
            Tally::Holdem(h) => part(h.made[1], h.hands),
            Tally::Plinko(p) => part(p.slots[6], p.drops),
        }
    }
}

fn part(n: u64, of: u64) -> f64 {
    n as f64 / of.max(1) as f64
}

struct Update {
    tally: Tally,
    /// (hands, the followed share) since the last one.
    points: Vec<(u64, f64)>,
}

/// One simulation, running or finished. Dropping it stops it.
struct Run {
    seed: u64,
    target: u64,
    stop: Arc<AtomicBool>,
    heard: Receiver<Update>,
    tally: Tally,
    points: Vec<(u64, f64)>,
    over: bool,
}

impl Run {
    fn start(game: Game, seed: u64, target: u64, wake: impl Fn() + Send + 'static) -> Option<Run> {
        let (tx, heard) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let asked = stop.clone();
        thread::Builder::new()
            .name("fair-games".into())
            .spawn(move || {
                work(game, seed, target, &asked, |update| {
                    let there = tx.send(update).is_ok();
                    wake();
                    there
                });
                // The page sees the channel close.
                drop(tx);
                wake();
            })
            .ok()?;
        Some(Run { seed, target, stop, heard, tally: Tally::empty(game), points: Vec::new(), over: false })
    }

    /// Take in what has arrived, without waiting.
    fn hear(&mut self) {
        loop {
            match self.heard.try_recv() {
                Ok(update) => {
                    self.tally = update.tally;
                    self.points.extend(update.points);
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.over = true;
                    return;
                }
            }
        }
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The worker: batches with a yield between them, so the rest of the PC goes
/// first. `tell` says false once nobody is listening.
fn work(game: Game, seed: u64, target: u64, stop: &AtomicBool, tell: impl Fn(Update) -> bool) {
    let mut twentyone = odds::twentyone(seed);
    let mut holdem = odds::holdem(seed);
    let mut drops = odds::plinko(seed);
    let (mut done, mut next_point) = (0u64, 1u64);
    let mut points = Vec::new();
    let mut told = Instant::now();
    loop {
        let stopped = stop.load(Ordering::Relaxed);
        if !stopped {
            let n = (next_point.min(target) - done).min(BATCH);
            match game {
                Game::Twentyone => twentyone.run(n as u32),
                Game::Holdem => holdem.run(n as u32),
                Game::Plinko => drops.run(n as u32),
            }
            done += n;
        }
        let tally = match game {
            Game::Twentyone => Tally::Twentyone(*twentyone.tally()),
            Game::Holdem => Tally::Holdem(*holdem.tally()),
            Game::Plinko => Tally::Plinko(*drops.tally()),
        };
        if !stopped && (done >= next_point || done == target) {
            points.push((done, tally.followed()));
            // Evenly spread along a log scale.
            next_point = done + done / 12 + 1;
        }
        let last = stopped || done >= target;
        if last || told.elapsed() >= TELL {
            if !tell(Update { tally, points: std::mem::take(&mut points) }) {
                return;
            }
            told = Instant::now();
        }
        if last {
            return;
        }
        thread::yield_now();
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum View {
    #[default]
    Top,
    Odds,
    Deal,
    How,
}

#[derive(Default)]
pub struct Fair {
    /// Plinko is open to this player (`Games::show` says each frame).
    pub plinko: bool,
    game: Game,
    view: View,
    /// When the chips came up: they pop in, one after another.
    shown: Option<f64>,
    size: usize,
    /// The start number typed in; empty for a new one each time.
    seed: String,
    run: Option<Run>,
    /// The last hundred dealt on the front; `None`: the usual hundred shows.
    hundred: Option<top::Hundred>,
    /// What checking the kept rounds again said.
    again: Vec<String>,
}

fn math() -> &'static TwentyoneMath {
    static MATH: OnceLock<TwentyoneMath> = OnceLock::new();
    MATH.get_or_init(odds::twentyone_math)
}

/// "43.31%", with another digit for the rare ones.
fn percent(share: f64) -> String {
    let p = share * 100.0;
    match () {
        _ if p == 0.0 => "0%".to_owned(),
        _ if p >= 0.1 => format!("{p:.2}%"),
        _ => format!("{p:.3}%"),
    }
}

/// A count with commas.
fn count(n: u64) -> String {
    banada_ui::format::thousands(u32::try_from(n).unwrap_or(u32::MAX))
}

/// "22 December 2026" (UTC) from seconds since 1970.
fn date(secs: u64) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    // Howard Hinnant's civil_from_days, on days since 0000-03-01.
    let z = secs / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{day} {} {year}", MONTHS[month as usize - 1])
}

/// "2026-12-22" as `date` writes it.
fn date_of(day: &str) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let mut parts = day.split('-').map(|p| p.parse::<usize>().unwrap_or(0));
    let (year, month, day) = (parts.next().unwrap_or(0), parts.next().unwrap_or(1), parts.next().unwrap_or(1));
    format!("{day} {} {year}", MONTHS[month.clamp(1, 12) - 1])
}

/// One line of a table of numbers: its name, then a number to a column.
type Row = (&'static str, Vec<String>);

const NONE: &str = "-";

/// The rows of Igloo 21, each with a number from every column that has one.
fn rows21(columns: &[&dyn Fn(usize) -> Option<String>]) -> Vec<Row> {
    ["Hands you win", "Hands tied", "Hands you lose", "Hands given up (surrender)", "Blackjack that pays", "Mr. Walrus busts", "Shells back per 100 put down"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| (name, columns.iter().map(|column| column(i).unwrap_or_else(|| NONE.to_owned())).collect()))
        .collect()
}

fn math21(i: usize) -> Option<String> {
    let m = math();
    Some(match i {
        6 => format!("{:.2}", m.back * 100.0),
        _ => percent([m.won, m.pushed, m.lost, m.surrendered, m.naturals_paid, m.walrus_busts][i]),
    })
}

fn sim21(t: &Twentyone, i: usize) -> Option<String> {
    if t.hands == 0 {
        return None;
    }
    Some(match i {
        0 => percent(part(t.won, t.played)),
        1 => percent(part(t.pushed, t.played)),
        2 => percent(part(t.lost, t.played)),
        3 => percent(part(t.surrendered, t.played)),
        4 => percent(part(t.naturals_paid, t.hands)),
        5 => percent(part(t.dealer_busts, t.hands)),
        _ => format!("{:.2}", part(t.back, t.put) * 100.0),
    })
}

fn yours21(t: &stats::Twentyone, i: usize) -> Option<String> {
    if t.rounds == 0 {
        return None;
    }
    Some(match i {
        0 => percent(part(t.won, t.hands)),
        1 => percent(part(t.pushed, t.hands)),
        2 => percent(part(t.lost, t.hands)),
        3 => percent(part(t.surrendered, t.hands)),
        4 => percent(part(t.blackjacks, t.rounds)),
        5 => percent(part(t.walrus_busts, t.rounds)),
        _ if t.put.is_zero() => return None,
        _ => format!("{:.2}", f64::from(t.back.ratio(t.put)) * 100.0),
    })
}

/// Hold'em's rows: the nine hands, then the pocket pair.
fn rows_holdem(columns: &[&dyn Fn(usize) -> Option<String>]) -> Vec<Row> {
    ["High card", "One pair", "Two pair", "Three of a kind", "Straight", "Flush", "Full house", "Four of a kind", "Straight flush (royal too)", "Dealt a pair"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| (name, columns.iter().map(|column| column(i).unwrap_or_else(|| NONE.to_owned())).collect()))
        .collect()
}

fn math_holdem(i: usize) -> Option<String> {
    Some(percent(HOLDEM_MADE.get(i).map_or(1.0 / 17.0, |n| part(*n, HOLDEM_TOTAL))))
}

fn sim_holdem(h: &Holdem, i: usize) -> Option<String> {
    (h.hands > 0).then(|| percent(part(h.made.get(i).copied().unwrap_or(h.pocket_pairs), h.hands)))
}

fn yours_holdem(h: &stats::Holdem, i: usize) -> Option<String> {
    let (n, of) = match h.made.get(i) {
        Some(n) => (*n, h.made.iter().sum()),
        None => (h.pairs, h.hands),
    };
    (of > 0).then(|| percent(part(n, of)))
}

/// Where the views start under the bar, the title and the tabs; and where the
/// room's own page is.
const BODY: f32 = 330.0;
const BODY_SMALL: f32 = 300.0;
/// How much lower a narrow page starts when the games have a row of their own.
const LOWER: f32 = 90.0;

impl Fair {
    /// Hold'em's own link opens Hold'em's side.
    pub fn about_holdem(&mut self) {
        self.game = Game::Holdem;
    }

    /// `moves`: Windows wants things to move. `save`: the purse in the bar.
    pub fn show(&mut self, ui: &mut egui::Ui, settings: &Settings, save: &IglooSave, moves: bool) -> Option<Nav> {
        let mut nav = None;
        if !self.plinko && self.game == Game::Plinko {
            (self.game, self.run, self.hundred) = (Game::Twentyone, None, None);
        }
        if let Some(run) = &mut self.run {
            run.hear();
        }
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            kit::fit::bar_in_margin(ui);
            kit::page_scroll(ui, |ui| {
                let sheet = Fit::page(ui);
                sheet.walls(ui);
                let (fit, width) = (sheet.fit, sheet.size.x);
                let small = sheet.arrangement == Arrangement::Small;
                let who = Who::of(settings);
                nav = top_bar(ui, fit, width, Page::Fair, &who, Some(&Purse { save, change: None }));
                let (back, lower) = self.head(ui, fit, width, small);
                nav = back.or(nav.take());
                let top = if !small { BODY } else if lower { BODY_SMALL + LOWER } else { BODY_SMALL };
                let area = Rect::from_min_max(pos2(0.0, top), pos2(width, sheet.size.y - 20.0));
                let moves = moves && ui.style().animation_time > 0.0;
                // The front has no tabs under the title, so it starts higher.
                let area = match self.view {
                    View::Top => area.with_min_y(area.top() - 90.0),
                    // Nor does "How it's dealt" have a button there.
                    View::How if !small => area.with_min_y(area.top() - 50.0),
                    _ => area,
                };
                let tall = match self.view {
                    View::Top => self.top(ui, fit, area, small, moves),
                    View::Odds => self.odds(ui, fit, area, small, &save.stats),
                    View::Deal => self.deal(ui, fit, area, small),
                    View::How => self.how(ui, fit, area, small, &save.stats, &save.proofs),
                };
                let reach = vec2(ui.available_width(), (fit.len(tall) - kit::space::XL).max(0.0));
                ui.allocate_rect(Rect::from_min_size(fit.origin, reach), Sense::hover());
            });
        });
        nav
    }

    /// The button back, the title and the games; behind the front, what the
    /// view is for. True: the games took a row of their own, so what is under
    /// them starts `LOWER`.
    fn head(&mut self, ui: &mut egui::Ui, fit: Fit, width: f32, small: bool) -> (Option<Nav>, bool) {
        let mut nav = None;
        let front = self.view == View::Top;
        let name = if front { "All games" } else { "Back" };
        let back = [Part::Words(if front { "‹ All games" } else { "‹ Back" })];
        if fit.button(ui, fit.rect(0.0, 116.0, 200.0, 48.0), &Button::outline(name, &back, kit::accent())).clicked() {
            if front {
                ui.data_mut(|d| d.insert_temp(egui::Id::unique(ALL_GAMES), true));
                nav = Some(Nav::Go(Page::GameNight));
            } else {
                (self.view, self.shown) = (View::Top, None);
                ui.ctx().request_repaint();
            }
        }
        let painter = ui.painter().clone();
        let title = fit.title(&painter, 230.0, 140.0, Align::Min, 72.0, width - 240.0, "Fair games");
        let mut games = vec![("Igloo 21", "Igloo 21", Some(Sticker::Igloo21)), ("Hold'em", "Hold'em", Some(Sticker::Holdem))];
        if self.plinko {
            games.push(("Plinko", "Plinko", Some(Sticker::IceBlock0)));
        }
        let all = [Game::Twentyone, Game::Holdem, Game::Plinko];
        let games_wide = if self.plinko { 540.0_f32 } else { 420.0 }.min(width);
        let two = title.right() > fit.pos(width - games_wide - 24.0, 0.0).x;
        let (x, y) = if two { (0.0, 180.0) } else { (width - games_wide, 114.0) };
        let chosen = all.iter().position(|g| *g == self.game).unwrap_or(0);
        if let Some(i) = tabs(ui, fit, fit.rect(x, y, games_wide, 54.0), &games, chosen, true) {
            self.game = all[i];
            (self.run, self.shown, self.hundred) = (None, None, None);
        }
        if front {
            return (nav, two);
        }
        let plinko = self.game == Game::Plinko;
        let intro = match (self.view, self.game) {
            (View::How, Game::Twentyone) => "How the cards are shuffled and dealt, and how your PC checks them.",
            (View::How, Game::Holdem) => "How every hand gets its deck, step by step.",
            (View::How, Game::Plinko) => "How a chip finds its way down, step by step.",
            (_, Game::Plinko) => "The real odds of every slot, and chips your own PC drops to try them.",
            _ => "The real odds, what millions of hands gave, and what you got yourself.",
        };
        let at = if two { 262.0 } else { 210.0 };
        if !small {
            fit.words(&painter, 0.0, at, Align::Min, text, 26.0, 0.0, pal::text(), width, intro);
        }
        let wide = 660.0_f32.min(width);
        // In a narrow window the sentence comes after the button, on two lines if need be.
        let y = if small { if two { 250.0 } else { 196.0 } } else { 256.0 };
        if small {
            fit.two_lines(&painter, 0.0, y + 76.0, Align::Min, text, 24.0, pal::text(), width, intro);
        }
        if self.view == View::Odds {
            let deal = if plinko { "Drop them yourself" } else { "Deal them yourself" };
            let parts = [Part::Words(deal)];
            if fit.button(ui, fit.rect((width - wide) / 2.0, y, wide, 52.0), &Button::outline(deal, &parts, kit::accent())).clicked() {
                (self.view, self.shown) = (View::Deal, None);
                ui.ctx().request_repaint();
            }
        }
        (nav, two)
    }
}

/// One outlined strip with the chosen tab filled, as `Fit::segmented`, each
/// with an accessible name, its words and maybe a picture before them.
fn tabs(ui: &mut egui::Ui, fit: Fit, rect: Rect, items: &[(&str, &str, Option<Sticker>)], chosen: usize, enabled: bool) -> Option<usize> {
    let painter = ui.painter().clone();
    let radius = fit.len(14.0);
    painter.rect_stroke(rect, radius, Stroke::new(fit.len(1.5).max(1.0), kit::look().line), StrokeKind::Inside);
    let picture = |p: Option<Sticker>| p.map_or(0.0, |_| fit.len(46.0));
    let lay = |room: f32, words: &str| kit::fit::line(&painter, room, kit::fit::LEAST_TEXT, fit.font(mono_bold, 17.0), 0.06, pal::muted(), &words.to_uppercase());
    let least: Vec<f32> = items.iter().map(|(_, words, p)| lay(f32::INFINITY, words).size().x + picture(*p) + fit.len(20.0)).collect();
    let all: f32 = least.iter().sum();
    let mut clicked = None;
    let mut x = rect.left();
    for (i, (&(name, words, art), least)) in items.iter().zip(&least).enumerate() {
        let wide = if all > rect.width() { least * rect.width() / all } else { least + (rect.width() - all) / items.len() as f32 };
        let side = Rect::from_min_size(pos2(x, rect.top()), vec2(wide, rect.height()));
        x += wide;
        let response = ui.interact(side, ui.scope_id().with(("fair-tab", name)), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, i == chosen, name));
        let alpha = if enabled { 1.0 } else { 0.4 };
        let ink = if i == chosen {
            painter.rect_filled(side, fit.len(12.0), kit::accent().gamma_multiply(0.1 * alpha));
            painter.rect_stroke(side, fit.len(12.0), Stroke::new(fit.len(3.0).max(1.0), kit::accent().gamma_multiply(alpha)), StrokeKind::Inside);
            kit::accent().gamma_multiply(alpha)
        } else {
            if enabled && response.hovered() {
                painter.rect_filled(side, fit.len(12.0), kit::accent().gamma_multiply(0.08));
            }
            pal::muted().gamma_multiply(alpha)
        };
        let galley = lay((wide - picture(art) - fit.len(8.0)).max(0.0), words);
        let mut left = side.center().x - (galley.size().x + picture(art)) / 2.0;
        if let Some(what) = art {
            let at = Rect::from_min_size(pos2(left, side.center().y - fit.len(18.0)), vec2(fit.len(38.0), fit.len(36.0)));
            sticker::paint_in(&painter, sticker::fitted(at, what, 0.5), what, Default::default());
            left += picture(art);
        }
        painter.galley_with_override_text_color(pos2(left, side.center().y - galley.size().y / 2.0), galley, ink);
        let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
        if response.clicked() && i != chosen {
            clicked = Some(i);
            ui.ctx().request_repaint();
        }
    }
    clicked
}

/// Run a kept round's check once more, and say what it dealt.
fn again(kept: &Kept) -> String {
    let when = date(kept.at);
    // What didn't match at the table is kept with it: this check sees only the proof.
    let (Ok(played), false) = (fair::verify(&kept.promise, &kept.proof), kept.broken.is_some_and(|b| b.accuses())) else {
        return format!("{when}: it does NOT match.");
    };
    let cards = |cards: &[Card]| cards.iter().map(|c| c.face()).collect::<Vec<_>>().join(" ");
    let mine = played.seats.get(usize::from(kept.promise.seat)).and_then(|s| s.as_ref());
    let mine = mine.map(|r| r.hands.iter().map(|h| cards(&h.cards)).collect::<Vec<_>>().join(" / ")).unwrap_or_default();
    format!("{when}: matches. You {mine}, Mr. Walrus {}", cards(&played.walrus))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(run: &mut Run) {
        let began = Instant::now();
        while !run.over {
            run.hear();
            assert!(began.elapsed() < Duration::from_secs(120), "the run never ended");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_run_ends_at_its_size_with_the_same_cards_for_the_same_number() {
        for game in [Game::Twentyone, Game::Holdem, Game::Plinko] {
            let mut a = Run::start(game, 5, 100, || {}).unwrap();
            let mut b = Run::start(game, 5, 100, || {}).unwrap();
            wait(&mut a);
            wait(&mut b);
            assert_eq!((a.tally.hands(), a.points.last().map(|p| p.0)), (100, Some(100)));
            assert_eq!(a.points, b.points);
        }
    }

    #[test]
    fn stop_and_dropping_end_the_worker() {
        let (tx, rx) = mpsc::channel();
        let run = Run::start(Game::Holdem, 1, u64::MAX, move || tx.send(()).unwrap_or_default()).unwrap();
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        drop(run);
        // The sender goes with the thread.
        let began = Instant::now();
        while rx.recv_timeout(Duration::from_secs(10)) != Err(mpsc::RecvTimeoutError::Disconnected) {
            assert!(began.elapsed() < Duration::from_secs(20), "still dealing");
        }

        let mut run = Run::start(Game::Twentyone, 1, u64::MAX, || {}).unwrap();
        run.stop.store(true, Ordering::Relaxed);
        wait(&mut run);
        assert!(run.tally.hands() < 1_000_000);
    }

    #[test]
    fn plinko_has_a_tab_only_once_opened() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let settings = super::super::tests::settings();
        let mut fair = Fair { game: Game::Plinko, ..Fair::default() };
        let draw = |fair: &mut Fair| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1300.0, 900.0))), ..Default::default() };
            ctx.run_ui(input, |ui| {
                fair.show(ui, settings.get(), &IglooSave::default(), false);
            })
            .textures_delta
            .clear();
        };
        draw(&mut fair);
        assert_eq!(fair.game, Game::Twentyone, "held back: no Plinko");
        (fair.plinko, fair.game) = (true, Game::Plinko);
        draw(&mut fair);
        assert_eq!(fair.game, Game::Plinko);
    }

    #[test]
    fn dates_read_as_words() {
        assert_eq!(date(0), "1 January 1970");
        assert_eq!(date(1_798_675_200), "31 December 2026");
        assert_eq!(date_of("2026-12-22"), "22 December 2026");
    }

    /// A round alone at the friends' table in which standing at once was all
    /// there was to do.
    fn kept() -> Kept {
        use banada_core::{fair::{Played, Promise, Proof, Seated, Secret}, hands::Play};
        let secret = [7; 32];
        (1..200)
            .find_map(|round| {
                let (seal, salt) = (Secret::new(secret).seal(round), 9);
                let proof = Proof { round, seal, secret: "07".repeat(32), seats: vec![Seated { seat: 2, bet: 5, salt: Some(salt), bust: false }], plays: vec![Played { beat: 1, seat: 2, play: Play::Stand }] };
                let promise = Promise { round, seal, seat: 2, bet: 5, salt };
                fair::verify(&promise, &proof).ok().map(|_| Kept { proof, promise, broken: None, at: 1_800_000_000 })
            })
            .unwrap()
    }

    #[test]
    fn a_kept_round_is_checked_again() {
        let mut one = kept();
        assert!(again(&one).contains("matches. You ") && again(&one).contains("Mr. Walrus "), "{}", again(&one));
        one.broken = Some(fair::Broken::Cards);
        assert!(again(&one).contains("NOT"), "what the table showed counts");
        (one.broken, one.promise.salt) = (None, 8);
        assert!(again(&one).contains("NOT"));
    }

    /// Every game, with nothing counted and with much, and with a run.
    #[test]
    fn it_draws() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let settings = super::super::tests::settings();
        let mut counted = Stats::default();
        let mut proofs = vec![];
        for round in 0..2 {
            for game in [Game::Twentyone, Game::Holdem, Game::Plinko] {
                let mut fair = Fair { plinko: true, game, run: Run::start(game, 1, 100, || {}), ..Fair::default() };
                wait(fair.run.as_mut().unwrap());
                let save = IglooSave { stats: counted.clone(), proofs: proofs.clone(), ..IglooSave::default() };
                for view in [View::Top, View::Odds, View::Deal, View::How] {
                    fair.view = view;
                    for size in [vec2(700.0, 600.0), vec2(1300.0, 900.0)] {
                        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                        let mut out = ctx.run_ui(input, |ui| {
                            fair.show(ui, settings.get(), &save, false);
                        });
                        out.textures_delta.clear();
                        assert!(out.shapes.len() > 10, "{game:?} {view:?} {round}");
                    }
                }
            }
            counted.since = 1_800_000_000;
            (counted.proven.rounds, counted.proven.unchecked) = (3, 1);
            proofs.push(kept());
            counted.twentyone.solo.rounds = 50;
            counted.twentyone.solo.hands = 52;
            counted.twentyone.solo.up[0] = 50;
            counted.holdem.solo.hands = 90;
            counted.holdem.solo.made[1] = 40;
            (counted.holdem.solo.all_ins, counted.holdem.solo.expected, counted.holdem.solo.got) = (40, 22_000, 19_000);
        }
    }

    /// Every view of every game, with nothing counted, with much, with rounds
    /// that didn't match, and with a run.
    #[test]
    fn fair_games_fits_every_window() {
        let settings = super::super::tests::settings();
        let mut save = IglooSave::default();
        for full in [false, true] {
            if full {
                let s = &mut save.stats;
                s.since = 1_800_000_000;
                (s.proven.rounds, s.proven.broken, s.proven.unchecked) = (1_000_000, 12, 3);
                s.twentyone.solo.rounds = 1_000_000;
                s.twentyone.solo.hands = 1_200_000;
                (s.twentyone.solo.won, s.twentyone.solo.pushed) = (500_000, 90_000);
                s.twentyone.solo.up = [80_000; 13];
                s.holdem.solo.hands = 90_000;
                s.holdem.solo.made = [20_000, 40_000, 20_000, 4_000, 3_000, 2_000, 900, 90, 10];
                (s.holdem.solo.all_ins, s.holdem.solo.expected, s.holdem.solo.got) = (4_000, 2_200_000, 1_900_000);
                save.proofs = vec![kept()];
            }
            for game in [Game::Twentyone, Game::Holdem, Game::Plinko] {
                for view in [View::Top, View::Odds, View::Deal, View::How] {
                    let run = (full && view == View::Deal).then(|| {
                        let mut run = Run::start(game, 999_999_999, 100, || {}).unwrap();
                        wait(&mut run);
                        run
                    });
                    let hundred = (full && view == View::Top).then(|| top::hundred(game, 3));
                    let mut fair = Fair { plinko: true, game, view, run, hundred, ..Fair::default() };
                    if full && view == View::How {
                        fair.again = save.proofs.iter().map(again).collect();
                    }
                    crate::shell::sizes::fits(&format!("Fair games, {game:?} {view:?}, counted {full}"), |ui| {
                        fair.show(ui, &settings.get().clone(), &save, false);
                    });
                }
            }
        }
    }

}
