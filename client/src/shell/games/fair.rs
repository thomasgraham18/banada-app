//! "Fair games": the odds worked out, what 20 million hands gave, what this PC
//! has counted, and a simulator to run here. It reads the counters and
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
    odds::{
        self, Holdem, Twentyone, TwentyoneMath, HOLDEM_MADE, HOLDEM_TOTAL, SIM_HOLDEM,
        SIM_TWENTYONE,
    },
    stats::{self, Stats},
};
use banada_ui::{self as kit, mono, space, text, text_strong};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke};

use super::{menu, title_row, Who};
use crate::{
    games::save::Kept,
    services::settings::Settings,
    shell::{page_frame, Nav, Page},
};

const SIZES: [(u64, &str); 3] = [
    (100, "100 hands"),
    (10_000, "10,000 hands"),
    (1_000_000, "1 million hands"),
];
/// The worker tells the page no more often than this.
const TELL: Duration = Duration::from_millis(50);
/// Hands between two looks at Stop, and two yields.
const BATCH: u64 = 500;
/// The all-in meter waits for this many.
const ALL_INS: u64 = 30;
/// The chart starts here; fewer hands jump about too much to mean anything.
const CHART_FROM: u64 = 10;
const SOURCE: &str = "https://github.com/thomasgraham18/banada-app/blob/main/core/src/";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Game {
    #[default]
    Twentyone,
    Holdem,
}

#[derive(Clone, Copy)]
enum Tally {
    Twentyone(Twentyone),
    Holdem(Holdem),
}

impl Tally {
    fn empty(game: Game) -> Tally {
        match game {
            Game::Twentyone => Tally::Twentyone(Twentyone::default()),
            Game::Holdem => Tally::Holdem(Holdem::default()),
        }
    }

    fn hands(&self) -> u64 {
        match self {
            Tally::Twentyone(t) => t.hands,
            Tally::Holdem(h) => h.hands,
        }
    }

    /// The one number the chart follows: hands won, or hands ending as a pair.
    fn followed(&self) -> f64 {
        match self {
            Tally::Twentyone(t) => part(t.won, t.played),
            Tally::Holdem(h) => part(h.made[1], h.hands),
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
        Some(Run {
            seed,
            target,
            stop,
            heard,
            tally: Tally::empty(game),
            points: Vec::new(),
            over: false,
        })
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
            }
            done += n;
        }
        let tally = match game {
            Game::Twentyone => Tally::Twentyone(*twentyone.tally()),
            Game::Holdem => Tally::Holdem(*holdem.tally()),
        };
        if !stopped && (done >= next_point || done == target) {
            points.push((done, tally.followed()));
            // Evenly spread along a log scale.
            next_point = done + done / 12 + 1;
        }
        let last = stopped || done >= target;
        if last || told.elapsed() >= TELL {
            if !tell(Update {
                tally,
                points: std::mem::take(&mut points),
            }) {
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

#[derive(Default)]
pub struct Fair {
    game: Game,
    size: usize,
    /// The start number typed in; empty for a new one each time.
    seed: String,
    run: Option<Run>,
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
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    // Howard Hinnant's civil_from_days, on days since 0000-03-01.
    let z = secs / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{day} {} {year}", MONTHS[month as usize - 1])
}

/// "2026-12-22" as `date` writes it.
fn date_of(day: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut parts = day.split('-').map(|p| p.parse::<usize>().unwrap_or(0));
    let (year, month, day) = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(1),
        parts.next().unwrap_or(1),
    );
    format!("{day} {} {year}", MONTHS[month.clamp(1, 12) - 1])
}

/// One line of a table of numbers: its name, then a number to a column.
type Row = (&'static str, Vec<String>);

const NONE: &str = "-";

fn table(ui: &mut egui::Ui, salt: &str, heads: &[&str], rows: &[Row]) {
    let wide = ui.available_width();
    let gap = space::L;
    let each = ((wide * 0.55 - gap * heads.len() as f32) / heads.len() as f32).clamp(80.0, 150.0);
    let first = (wide - (each + gap) * heads.len() as f32 - 36.0).clamp(150.0, 300.0);
    egui::Grid::new(salt)
        .num_columns(heads.len() + 1)
        .spacing(vec2(gap, 7.0))
        .striped(false)
        .show(ui, |ui| {
            ui.allocate_space(vec2(first, 1.0));
            for head in heads {
                ui.allocate_ui_with_layout(
                    vec2(each, 14.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(each);
                        kit::mono_label(ui, head, 10.5, kit::accent(), 0.12);
                    },
                );
            }
            ui.end_row();
            for (name, numbers) in rows {
                ui.label(
                    RichText::new(*name)
                        .font(text(14.0))
                        .color(kit::pal::text()),
                );
                for number in numbers {
                    ui.allocate_ui_with_layout(
                        vec2(each, 18.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(each);
                            ui.label(
                                RichText::new(number)
                                    .font(mono(13.5))
                                    .color(kit::pal::warm_white()),
                            );
                        },
                    );
                }
                ui.end_row();
            }
        });
}

/// The rows of Igloo 21, each with a number from every column that has one.
fn rows21(columns: &[&dyn Fn(usize) -> Option<String>]) -> Vec<Row> {
    [
        "Hands you win",
        "Hands tied",
        "Hands you lose",
        "Hands given up (surrender)",
        "Blackjack that pays",
        "Mr. Walrus busts",
        "Shells back per 100 put down",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| {
        (
            name,
            columns
                .iter()
                .map(|column| column(i).unwrap_or_else(|| NONE.to_owned()))
                .collect(),
        )
    })
    .collect()
}

fn math21(i: usize) -> Option<String> {
    let m = math();
    Some(match i {
        6 => format!("{:.2}", m.back * 100.0),
        _ => percent(
            [
                m.won,
                m.pushed,
                m.lost,
                m.surrendered,
                m.naturals_paid,
                m.walrus_busts,
            ][i],
        ),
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
    [
        "High card",
        "One pair",
        "Two pair",
        "Three of a kind",
        "Straight",
        "Flush",
        "Full house",
        "Four of a kind",
        "Straight flush (royal too)",
        "Dealt a pair",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| {
        (
            name,
            columns
                .iter()
                .map(|column| column(i).unwrap_or_else(|| NONE.to_owned()))
                .collect(),
        )
    })
    .collect()
}

fn math_holdem(i: usize) -> Option<String> {
    Some(percent(
        HOLDEM_MADE
            .get(i)
            .map_or(1.0 / 17.0, |n| part(*n, HOLDEM_TOTAL)),
    ))
}

fn sim_holdem(h: &Holdem, i: usize) -> Option<String> {
    (h.hands > 0).then(|| {
        percent(part(
            h.made.get(i).copied().unwrap_or(h.pocket_pairs),
            h.hands,
        ))
    })
}

fn yours_holdem(h: &stats::Holdem, i: usize) -> Option<String> {
    let (n, of) = match h.made.get(i) {
        Some(n) => (*n, h.made.iter().sum()),
        None => (h.pairs, h.hands),
    };
    (of > 0).then(|| percent(part(n, of)))
}

fn note(ui: &mut egui::Ui, words: &str) {
    ui.label(
        RichText::new(words)
            .font(text(13.0))
            .color(kit::pal::muted()),
    );
}

impl Fair {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        settings: &Settings,
        counted: &Stats,
        proofs: &[Kept],
    ) -> Option<Nav> {
        let mut nav = None;
        if let Some(run) = &mut self.run {
            run.hear();
        }
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                nav = menu(ui, Page::Fair, &Who::of(settings), None);
                ui.add_space(space::S);
                title_row(ui, "Nothing up his sleeve", "Fair games", |_| {});
                ui.add_space(space::L);
                ui.label(RichText::new("The real odds, what millions of hands gave, and what you got yourself.").font(text(15.0)).color(kit::pal::text()));
                ui.add_space(space::S);
                let chosen = usize::from(self.game == Game::Holdem);
                if let Some(i) = kit::segmented(ui, ["Igloo 21", "Hold'em"], chosen, [kit::pal::cards(), kit::pal::holdem()], true) {
                    self.game = if i == 0 { Game::Twentyone } else { Game::Holdem };
                    self.run = None;
                }
                ui.add_space(space::M);
                if ui.available_width() >= 1100.0 {
                    kit::split_wide(ui, 1100.0, 0.55, |ui, side| {
                        if side == kit::Side::Left {
                            self.numbers(ui, counted);
                            ui.add_space(space::M);
                            self.how(ui);
                        } else {
                            self.simulator(ui);
                            ui.add_space(space::M);
                            if self.game == Game::Twentyone {
                                self.checked(ui, counted, proofs);
                            }
                        }
                    });
                } else {
                    self.numbers(ui, counted);
                    ui.add_space(space::L);
                    self.simulator(ui);
                    ui.add_space(space::L);
                    if self.game == Game::Twentyone {
                        self.checked(ui, counted, proofs);
                    }
                    self.how(ui);
                }
            });
        });
        nav
    }

    fn numbers(&self, ui: &mut egui::Ui, counted: &Stats) {
        let since = |ui: &mut egui::Ui, hands: u64, what: &str| {
            if hands == 0 {
                note(
                    ui,
                    "You: play a few hands first. They are counted on this PC only.",
                );
            } else {
                note(
                    ui,
                    &format!(
                        "You: {} {what} since {}, counted on this PC only.",
                        count(hands),
                        date(counted.since)
                    ),
                );
            }
        };
        let simulated = format!(
            "Simulated: 20 million hands of each, played on {} with the game's own dealing code.",
            date_of(odds::SIM_DATE)
        );
        kit::card(ui, |ui| {
            ui.set_width(ui.available_width());
            match self.game {
                Game::Twentyone => {
                    let mut mine = stats::Twentyone::default();
                    for t in [
                        &counted.twentyone.solo,
                        &counted.twentyone.daily,
                        &counted.twentyone.friends,
                        &counted.twentyone.pot,
                    ] {
                        mine.add(t);
                    }
                    let rows = rows21(&[&math21, &|i| sim21(&SIM_TWENTYONE, i), &|i| {
                        yours21(&mine, i)
                    }]);
                    table(ui, "fair-21", &["The math", "Simulated", "You"], &rows);
                    ui.add_space(space::S);
                    since(ui, mine.rounds, "rounds");
                    note(
                        ui,
                        &format!(
                            "About {:.1} of every 100 shells come back with perfect play.",
                            math().back * 100.0
                        ),
                    );
                    note(ui, "The math and the simulation play every hand by the book. Your own numbers depend on how you play.");
                    note(ui, "The math is for a deck that never runs low. With eight real decks, ties come out a touch rarer.");
                    note(ui, &simulated);
                    if mine.rounds > 0 {
                        ui.add_space(space::M);
                        open_cards(ui, &mine.up);
                    }
                }
                Game::Holdem => {
                    let mut mine = counted.holdem.solo.clone();
                    mine.add(&counted.holdem.friends);
                    let rows =
                        rows_holdem(&[&math_holdem, &|i| sim_holdem(&SIM_HOLDEM, i), &|i| {
                            yours_holdem(&mine, i)
                        }]);
                    table(ui, "fair-holdem", &["The math", "Simulated", "You"], &rows);
                    ui.add_space(space::S);
                    since(ui, mine.hands, "hands");
                    note(
                        ui,
                        "The hand names are your two cards and all five on the table.",
                    );
                    note(ui, "Your hand names count only hands you kept to the last card, so they lean to the better ones.");
                    note(ui, &simulated);
                    if mine.all_ins >= ALL_INS {
                        ui.add_space(space::M);
                        luck(ui, &mine);
                    }
                }
            }
        });
    }

    fn simulator(&mut self, ui: &mut egui::Ui) {
        let color = match self.game {
            Game::Twentyone => kit::pal::cards(),
            Game::Holdem => kit::pal::holdem(),
        };
        kit::section_label(ui, "Simulate it yourself");
        ui.add_space(space::S);
        kit::card(ui, |ui| {
            ui.set_width(ui.available_width());
            note(ui, "Your PC deals the hands itself, with play money. Your shells and your numbers stay as they are.");
            ui.add_space(space::S);
            let running = self.run.as_ref().is_some_and(|r| !r.over);
            if let Some(i) = kit::segmented(ui, SIZES.map(|s| s.1), self.size, [color; 3], !running)
            {
                self.size = i;
            }
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                let label = ui.label(
                    RichText::new("Start number")
                        .font(text(14.0))
                        .color(kit::pal::text()),
                );
                let edit = egui::TextEdit::singleline(&mut self.seed)
                    .char_limit(19)
                    .hint_text("a new one")
                    .desired_width(170.0);
                ui.add_enabled(!running, edit).labelled_by(label.id);
                self.seed.retain(|c| c.is_ascii_digit());
                if running {
                    if kit::secondary_button(ui, "Stop", true) {
                        if let Some(run) = &self.run {
                            run.stop.store(true, Ordering::Relaxed);
                        }
                    }
                } else if kit::primary_button(ui, "Start", true) {
                    // Short enough to read out to a friend.
                    let seed = self
                        .seed
                        .parse()
                        .unwrap_or_else(|_| fresh_seed() % 1_000_000_000);
                    let wake = ui.ctx().clone();
                    self.run = Run::start(self.game, seed, SIZES[self.size].0, move || {
                        wake.request_repaint()
                    });
                }
            });
            let Some(run) = &self.run else {
                note(
                    ui,
                    "Type a number to get the same cards as somebody else, or leave it empty.",
                );
                return;
            };
            ui.add_space(space::S);
            ui.label(
                RichText::new(format!(
                    "Start number {}: same number, same cards.",
                    run.seed
                ))
                .font(text_strong(14.0))
                .color(kit::pal::warm_white()),
            );
            let done = run.tally.hands();
            let state = match () {
                _ if !run.over => "Dealing",
                _ if done >= run.target => "Done",
                _ => "Stopped",
            };
            let wide = ui.available_width();
            kit::progress_line(
                ui,
                state,
                &format!("{} of {} hands", count(done), count(run.target)),
                part(done, run.target) as f32,
                wide,
                !run.over,
            );
            ui.add_space(space::M);
            let rows = match &run.tally {
                Tally::Twentyone(t) => rows21(&[&math21, &|i| sim21(t, i)]),
                Tally::Holdem(h) => rows_holdem(&[&math_holdem, &|i| sim_holdem(h, i)]),
            };
            table(ui, "fair-run", &["The math", "This run"], &rows);
            ui.add_space(space::M);
            let (what, line) = match self.game {
                Game::Twentyone => ("Share of hands won, as more hands are played", math().won),
                Game::Holdem => (
                    "Share of hands that end as one pair, as more hands are played",
                    part(HOLDEM_MADE[1], HOLDEM_TOTAL),
                ),
            };
            ui.label(
                RichText::new(what)
                    .font(text_strong(14.0))
                    .color(kit::pal::text()),
            );
            settling(ui, &run.points, run.target, line, color);
        });
    }

    /// The friends' table: the rounds this PC checked, and the last ones to
    /// check again.
    fn checked(&mut self, ui: &mut egui::Ui, counted: &Stats, proofs: &[Kept]) {
        kit::section_label(ui, "The friends' table, checked");
        ui.add_space(space::S);
        let proven = &counted.proven;
        kit::card(ui, |ui| {
            ui.set_width(ui.available_width());
            let head = match (proven.rounds, proven.broken) {
                (0, _) => "No rounds checked yet. It happens by itself when you play Igloo 21 with friends.".to_owned(),
                (n, 0) => format!("{} of {} rounds matched.", count(n.into()), count(n.into())),
                (n, bad) => format!("{} of {} rounds did NOT match their shuffle.", count(bad.into()), count(n.into())),
            };
            ui.label(
                RichText::new(head)
                    .font(text_strong(15.0))
                    .color(if proven.broken > 0 {
                        kit::pal::error()
                    } else {
                        kit::pal::text()
                    }),
            );
            if proven.unchecked > 0 {
                note(ui, &format!("{} more couldn't be checked, for example when the answer never came. That is no sign of cheating.", count(proven.unchecked.into())));
            }
            note(ui, "Mr. Walrus's part of the shuffle is locked in before anyone bets, and every player's PC adds its own. Then your PC checks that the cards dealt are exactly that shuffle's.");
            if proofs.is_empty() {
                return;
            }
            ui.add_space(space::S);
            if kit::secondary_button(ui, "Check the last ones again", true) {
                self.again = proofs.iter().rev().map(again).collect();
            }
            for line in &self.again {
                ui.label(RichText::new(line).font(mono(12.0)).color(kit::pal::text()));
            }
        });
        ui.add_space(space::L);
    }

    fn how(&self, ui: &mut egui::Ui) {
        kit::section_label(ui, "How the cards are dealt");
        ui.add_space(space::S);
        let (lines, file): (&[&str], &str) = match self.game {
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
        };
        for line in lines {
            ui.label(
                RichText::new(*line)
                    .font(text(14.0))
                    .color(kit::pal::text()),
            );
        }
        ui.add_space(space::S);
        ui.hyperlink_to("Read the dealing code on GitHub", format!("{SOURCE}{file}"));
        ui.add_space(space::L);
    }
}

/// Run a kept round's check once more, and say what it dealt.
fn again(kept: &Kept) -> String {
    let when = date(kept.at);
    // What didn't match at the table is kept with it: this check sees only the proof.
    let (Ok(played), false) = (
        fair::verify(&kept.promise, &kept.proof),
        kept.broken.is_some_and(|b| b.accuses()),
    ) else {
        return format!("{when}: it does NOT match.");
    };
    let cards = |cards: &[Card]| cards.iter().map(|c| c.face()).collect::<Vec<_>>().join(" ");
    let mine = played
        .seats
        .get(usize::from(kept.promise.seat))
        .and_then(|s| s.as_ref());
    let mine = mine
        .map(|r| {
            r.hands
                .iter()
                .map(|h| cards(&h.cards))
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .unwrap_or_default();
    format!(
        "{when}: matches. You {mine}, Mr. Walrus {}",
        cards(&played.walrus)
    )
}

/// The Walrus's open card by rank, as bars, with the line every bar should
/// come to.
fn open_cards(ui: &mut egui::Ui, up: &[u64; 13]) {
    ui.label(
        RichText::new("Mr. Walrus's open card, in your rounds")
            .font(text_strong(14.0))
            .color(kit::pal::text()),
    );
    let total: u64 = up.iter().sum();
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width().min(640.0), 130.0), Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Label,
            true,
            "Bar chart of Mr. Walrus's open card",
        )
    });
    let painter = ui.painter();
    let plot = Rect::from_min_max(rect.min + vec2(0.0, 6.0), rect.max - vec2(90.0, 18.0));
    let expected = 1.0 / 13.0;
    let top = up
        .iter()
        .map(|n| part(*n, total))
        .fold(2.0 * expected, f64::max);
    let y = |share: f64| plot.bottom() - (share / top) as f32 * plot.height();
    let each = plot.width() / 13.0;
    for (i, (n, face)) in up
        .iter()
        .zip([
            "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
        ])
        .enumerate()
    {
        let x = plot.left() + i as f32 * each;
        let bar = Rect::from_min_max(
            pos2(x + 3.0, y(part(*n, total))),
            pos2(x + each - 3.0, plot.bottom()),
        );
        painter.rect_filled(bar, 0, kit::pal::cards().gamma_multiply(0.75));
        painter.text(
            pos2(x + each / 2.0, rect.bottom() - 7.0),
            Align2::CENTER_CENTER,
            face,
            mono(11.0),
            kit::pal::muted(),
        );
    }
    painter.hline(
        plot.x_range(),
        plot.bottom(),
        Stroke::new(1.0, kit::look().line),
    );
    dashed(painter, plot.x_range(), y(expected), kit::pal::warm_white());
    painter.text(
        pos2(plot.right() + 8.0, y(expected)),
        Align2::LEFT_CENTER,
        "1 in 13",
        mono(11.0),
        kit::pal::warm_white(),
    );
}

fn dashed(painter: &egui::Painter, x: egui::Rangef, y: f32, color: Color32) {
    painter.extend(Shape::dashed_line(
        &[pos2(x.min, y), pos2(x.max, y)],
        Stroke::new(2.0, color),
        6.0,
        5.0,
    ));
}

/// All-ins: the pots the cards promised and the pots that came.
fn luck(ui: &mut egui::Ui, mine: &stats::Holdem) {
    ui.label(
        RichText::new(format!("Your luck over {} all-ins", count(mine.all_ins)))
            .font(text_strong(14.0))
            .color(kit::pal::text()),
    );
    let (expected, got) = (mine.expected as f64 / 1000.0, mine.got as f64 / 1000.0);
    for (words, pots) in [("The cards said", expected), ("You won", got)] {
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width().min(520.0), 22.0), Sense::hover());
        let painter = ui.painter();
        painter.text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            words,
            text(13.0),
            kit::pal::text(),
        );
        let track = Rect::from_min_max(
            pos2(rect.left() + 120.0, rect.top() + 6.0),
            pos2(rect.right() - 90.0, rect.bottom() - 6.0),
        );
        painter.rect_filled(track, 0, kit::look().line.gamma_multiply(0.5));
        let filled = track.width() * (pots / mine.all_ins.max(1) as f64).min(1.0) as f32;
        painter.rect_filled(
            Rect::from_min_size(track.min, vec2(filled, track.height())),
            0,
            kit::pal::holdem(),
        );
        painter.text(
            rect.right_center(),
            Align2::RIGHT_CENTER,
            format!("{pots:.1} pots"),
            mono(12.0),
            kit::pal::warm_white(),
        );
    }
}

/// A line of the followed share against hands played (log), settling onto the
/// dashed line of the math.
fn settling(ui: &mut egui::Ui, points: &[(u64, f64)], target: u64, math: f64, color: Color32) {
    const HALF: f64 = 0.15;
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 210.0), Sense::hover());
    let now = points
        .last()
        .map_or_else(String::new, |p| format!(", now {}", percent(p.1)));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Label,
            true,
            format!("Chart: the math says {}{now}", percent(math)),
        )
    });
    let painter = ui.painter();
    let plot = Rect::from_min_max(rect.min + vec2(48.0, 10.0), rect.max - vec2(118.0, 22.0));
    let (from, to) = ((CHART_FROM as f64).log10(), (target as f64).log10());
    let x = |hands: u64| {
        plot.left() + ((hands as f64).log10() - from) as f32 / (to - from) as f32 * plot.width()
    };
    let y = |share: f64| {
        plot.center().y - ((share - math) / HALF).clamp(-1.0, 1.0) as f32 * plot.height() / 2.0
    };
    let grid = Stroke::new(1.0, kit::look().line.gamma_multiply(0.7));
    for off in [-HALF, -HALF / 2.0, HALF / 2.0, HALF] {
        painter.hline(plot.x_range(), y(math + off), grid);
        painter.text(
            pos2(plot.left() - 6.0, y(math + off)),
            Align2::RIGHT_CENTER,
            format!("{:.0}%", (math + off) * 100.0),
            mono(10.5),
            kit::pal::muted(),
        );
    }
    let mut tick = CHART_FROM;
    while tick <= target {
        painter.vline(x(tick), plot.y_range(), grid);
        let words = match tick {
            1_000_000 => "1 million".to_owned(),
            n => count(n),
        };
        painter.text(
            pos2(x(tick), plot.bottom() + 11.0),
            Align2::CENTER_CENTER,
            words,
            mono(10.5),
            kit::pal::muted(),
        );
        tick *= 10;
    }
    dashed(painter, plot.x_range(), y(math), kit::pal::warm_white());
    let line: Vec<Pos2> = points
        .iter()
        .filter(|p| p.0 >= CHART_FROM)
        .map(|p| pos2(x(p.0), y(p.1)))
        .collect();
    let end = line.last().copied();
    painter.add(Shape::line(line, Stroke::new(2.0, color)));
    painter.text(
        pos2(plot.right() + 8.0, y(math)),
        Align2::LEFT_CENTER,
        format!("the math {:.1}%", math * 100.0),
        mono(11.0),
        kit::pal::warm_white(),
    );
    if let (Some(end), Some(last)) = (end, points.last()) {
        painter.circle_filled(end, 3.0, color);
        // Clear of the math's own words.
        let mid = y(math);
        let at = match () {
            _ if end.y <= mid => (end.y).min(mid - 15.0),
            _ => (end.y).max(mid + 15.0),
        };
        painter.text(
            pos2(plot.right() + 8.0, at),
            Align2::LEFT_CENTER,
            format!("this run {:.1}%", last.1 * 100.0),
            mono(11.0),
            color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(run: &mut Run) {
        let began = Instant::now();
        while !run.over {
            run.hear();
            assert!(
                began.elapsed() < Duration::from_secs(120),
                "the run never ended"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_run_ends_at_its_size_with_the_same_cards_for_the_same_number() {
        for game in [Game::Twentyone, Game::Holdem] {
            let mut a = Run::start(game, 5, 100, || {}).unwrap();
            let mut b = Run::start(game, 5, 100, || {}).unwrap();
            wait(&mut a);
            wait(&mut b);
            assert_eq!(
                (a.tally.hands(), a.points.last().map(|p| p.0)),
                (100, Some(100))
            );
            assert_eq!(a.points, b.points);
        }
    }

    #[test]
    fn stop_and_dropping_end_the_worker() {
        let (tx, rx) = mpsc::channel();
        let run = Run::start(Game::Holdem, 1, u64::MAX, move || {
            tx.send(()).unwrap_or_default()
        })
        .unwrap();
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        drop(run);
        // The sender goes with the thread.
        let began = Instant::now();
        while rx.recv_timeout(Duration::from_secs(10)) != Err(mpsc::RecvTimeoutError::Disconnected)
        {
            assert!(began.elapsed() < Duration::from_secs(20), "still dealing");
        }

        let mut run = Run::start(Game::Twentyone, 1, u64::MAX, || {}).unwrap();
        run.stop.store(true, Ordering::Relaxed);
        wait(&mut run);
        assert!(run.tally.hands() < 1_000_000);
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
        use banada_core::{
            fair::{Played, Promise, Proof, Seated, Secret},
            hands::Play,
        };
        let secret = [7; 32];
        (1..200)
            .find_map(|round| {
                let (seal, salt) = (Secret::new(secret).seal(round), 9);
                let proof = Proof {
                    round,
                    seal,
                    secret: "07".repeat(32),
                    seats: vec![Seated {
                        seat: 2,
                        bet: 5,
                        salt: Some(salt),
                    }],
                    plays: vec![Played {
                        beat: 1,
                        seat: 2,
                        play: Play::Stand,
                    }],
                };
                let promise = Promise {
                    round,
                    seal,
                    seat: 2,
                    bet: 5,
                    salt,
                };
                fair::verify(&promise, &proof).ok().map(|_| Kept {
                    proof,
                    promise,
                    broken: None,
                    at: 1_800_000_000,
                })
            })
            .unwrap()
    }

    #[test]
    fn a_kept_round_is_checked_again() {
        let mut one = kept();
        assert!(
            again(&one).contains("matches. You ") && again(&one).contains("Mr. Walrus "),
            "{}",
            again(&one)
        );
        one.broken = Some(fair::Broken::Cards);
        assert!(again(&one).contains("NOT"), "what the table showed counts");
        (one.broken, one.promise.salt) = (None, 8);
        assert!(again(&one).contains("NOT"));
    }

    /// Both games, with nothing counted and with much, and with a run.
    #[test]
    fn it_draws() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let settings = super::super::tests::settings();
        let mut counted = Stats::default();
        let mut proofs = vec![];
        for round in 0..2 {
            for game in [Game::Twentyone, Game::Holdem] {
                let mut fair = Fair {
                    game,
                    run: Run::start(game, 1, 100, || {}),
                    ..Fair::default()
                };
                wait(fair.run.as_mut().unwrap());
                for size in [vec2(700.0, 600.0), vec2(1300.0, 900.0)] {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let mut out = ctx.run_ui(input, |ui| {
                        fair.show(ui, settings.get(), &counted, &proofs);
                    });
                    out.textures_delta.clear();
                    assert!(out.shapes.len() > 10, "{game:?} {round}");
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
            (
                counted.holdem.solo.all_ins,
                counted.holdem.solo.expected,
                counted.holdem.solo.got,
            ) = (40, 22_000, 19_000);
        }
    }
}
