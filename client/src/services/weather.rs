//! The weather for the village: asked for on a thread, kept, and asked for
//! again while Home is looked at. With no town set, or no word from the
//! service, the village keeps its own night and its few flakes.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use banada_core::weather::{self, Hour, Report, Sky, Town};
use banada_ui::scene::{Air, Daytime, Weather};
use eframe::egui;

/// How old a report is asked for again, and how soon after a failure.
const AGAIN: Duration = Duration::from_secs(30 * 60);
const RETRY: Duration = Duration::from_secs(5 * 60);
/// Older than this, it says nothing about today.
const STALE: Duration = Duration::from_secs(3 * 60 * 60);

struct Kept {
    town: Option<Town>,
    report: Option<(Report, Instant)>,
    /// When to ask next.
    next: Option<Instant>,
    asking: bool,
}

static KEPT: Mutex<Kept> = Mutex::new(Kept { town: None, report: None, next: None, asking: false });

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is in the air over the village of a player in `town`.
pub fn air(ctx: &egui::Context, town: Option<&Town>) -> Air {
    #[cfg(debug_assertions)]
    if let Some(air) = std::env::var("BANADA_AIR").ok().and_then(|words| forced(&words)) {
        return air;
    }
    let Some(town) = town else { return Air::default() };
    let mut kept = lock(&KEPT);
    if kept.town.as_ref() != Some(town) {
        *kept = Kept { town: Some(town.clone()), report: None, next: None, asking: false };
    }
    if !kept.asking && kept.next.is_none_or(|next| Instant::now() >= next) {
        kept.asking = true;
        let (town, ctx) = (town.clone(), ctx.clone());
        let asked = thread::Builder::new().name("weather".to_owned()).spawn(move || {
            let report = weather::report(&town);
            let mut kept = lock(&KEPT);
            // The town may have been changed meanwhile.
            if kept.town.as_ref() == Some(&town) {
                kept.asking = false;
                kept.next = Some(Instant::now() + if report.is_ok() { AGAIN } else { RETRY });
                if let Ok(report) = report {
                    kept.report = Some((report, Instant::now()));
                }
                ctx.request_repaint();
            }
        });
        if asked.is_err() {
            kept.asking = false;
            kept.next = Some(Instant::now() + RETRY);
        }
    }
    match kept.report {
        Some((report, at)) if at.elapsed() < STALE => of(report, crate::shell::now_secs() as i64),
        _ => Air::default(),
    }
}

fn of(report: Report, now: i64) -> Air {
    let day = match report.hour(now) {
        Hour::Night => Daytime::Night,
        Hour::Dawn => Daytime::Dawn,
        Hour::Day => Daytime::Day,
        Hour::Dusk => Daytime::Dusk,
    };
    let weather = match report.sky {
        Sky::Clear => Weather::Clear,
        Sky::Cloudy => Weather::Cloudy,
        Sky::Rain => Weather::Rain,
        Sky::Snow => Weather::Snow,
        Sky::Blizzard => Weather::Blizzard,
    };
    Air { day, weather }
}

/// For trying the looks in a test copy: `BANADA_AIR=day,rain`.
#[cfg(debug_assertions)]
fn forced(words: &str) -> Option<Air> {
    let mut air = Air::default();
    for word in words.split(',') {
        match word.trim() {
            "night" => air.day = Daytime::Night,
            "dawn" => air.day = Daytime::Dawn,
            "day" => air.day = Daytime::Day,
            "dusk" => air.day = Daytime::Dusk,
            "clear" => air.weather = Weather::Clear,
            "cloudy" => air.weather = Weather::Cloudy,
            "rain" => air.weather = Weather::Rain,
            "snow" => air.weather = Weather::Snow,
            "blizzard" => air.weather = Weather::Blizzard,
            _ => return None,
        }
    }
    Some(air)
}

/// Where looking a typed town up stands, for Settings.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Search {
    #[default]
    Idle,
    Looking,
    /// Found, to be saved.
    Found(Town),
    Failed(String),
}

static SEARCH: Mutex<Search> = Mutex::new(Search::Idle);

/// Look `words` up. This is the one time they leave the PC.
pub fn look_up(ctx: &egui::Context, words: String) {
    let mut search = lock(&SEARCH);
    if *search == Search::Looking {
        return;
    }
    *search = Search::Looking;
    let ctx = ctx.clone();
    let asked = thread::Builder::new().name("town".to_owned()).spawn(move || {
        let found = match weather::find_town(&words) {
            Ok(Some(town)) => Search::Found(town),
            Ok(None) => Search::Failed("No town of that name. Try it without the province or country.".to_owned()),
            Err(why) => Search::Failed(why),
        };
        *lock(&SEARCH) = found;
        ctx.request_repaint();
    });
    if asked.is_err() {
        *search = Search::Idle;
    }
}

/// Where the search stands; a town found is given once.
pub fn search() -> Search {
    let mut search = lock(&SEARCH);
    match &*search {
        Search::Found(_) => std::mem::take(&mut *search),
        other => other.clone(),
    }
}
