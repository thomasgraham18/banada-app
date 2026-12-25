//! The line its life runs along: the ages behind it on one side of its card,
//! and on the other the moments still to come and the next stage, neither named
//! before it comes. The stage breaks out of the ice when it first shows.

use banada_ui::tip::Tip as _;
use std::time::{Duration, Instant};

use banada_core::buddy::{Moment, Stage, DAY_POINTS};
use banada_ui::{
    self as kit,
    buddy::Dressed,
    fit::Fit,
    format::thousands,
    sealed::{self, Signal},
    sprite::Pose,
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, Align, Sense, Vec2};

use super::{super::*, alone, heading, Me};

/// The ice round the stage to come: how long it strains when the buddy has
/// just grown, and how long it takes to burst.
const STRAIN: f32 = 1.1;
const BURST: f32 = 0.9;
/// Under a Starborn's name, which only a Starborn buddy has.
const STARBORN_BRINGS: &str = "Four Elders, one evening. The sky kept a copy.";

/// The next stage's ice (0 to 1: straining), or the pieces of the last one's
/// (0 to 1) round the stage it has just reached.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ice {
    Sealed(f32),
    Burst(f32),
}

/// `since` seconds after the buddy was first seen grown.
pub(super) fn ice(since: f32) -> Ice {
    if since < STRAIN {
        Ice::Sealed(since / STRAIN)
    } else if since < STRAIN + BURST {
        Ice::Burst((since - STRAIN) / BURST)
    } else {
        Ice::Sealed(0.0)
    }
}

/// The stages it has left behind.
pub(super) fn behind_it(stage: Stage) -> Vec<Stage> {
    Stage::ALL.into_iter().filter(|s| *s < stage).collect()
}

/// How many days, at the soonest, until the next moment it hasn't come to.
/// Which one it is stays a surprise.
pub(super) fn next_moment(days: u32, points: u32) -> Option<u32> {
    let left = |moment: &Moment| {
        let by_points = moment.from_points().saturating_sub(points).div_ceil(DAY_POINTS);
        by_points.max(moment.least_days().saturating_sub(days)).max(1)
    };
    Moment::ALL.iter().find(|m| !m.is_reached(days, points)).map(left)
}

fn days_to_go(n: u32) -> String {
    format!("In {}", kit::plural(n as usize, "day"))
}

/// How far the next stage is: Elder only takes time, the ones before it count
/// points.
pub(super) fn away(next: Stage, days: u32, points: u32) -> String {
    let short = next.from_points().saturating_sub(points);
    if next == Stage::Elder || short == 0 {
        days_to_go(lineup::days_until(next, days, points).max(1) as u32)
    } else {
        format!("{} points to go", thousands(short))
    }
}

/// The walk's title. What the next age is called is a surprise until then.
pub(super) fn walk_words(stage: Stage) -> &'static str {
    match stage.next() {
        Some(_) => "The walk so far",
        None => "All grown up",
    }
}

/// How far the next stage is, and that it is a surprise: over each other under
/// its ice, and what is said of both under the pointer.
pub(super) fn to_come(next: Stage, days: u32, points: u32) -> [String; 3] {
    let far = away(next, days, points);
    let how = if next == Stage::Elder { "This one only takes time." } else { "Doing things together gets there sooner." };
    let said = format!("A surprise, {}. {how}", far.to_lowercase());
    [far, "A surprise".to_owned(), said]
}

/// What the walk says of the whole way.
pub(super) fn way(stage: Stage, name: &str, points: u32) -> String {
    match stage.next() {
        Some(Stage::Elder) => format!("{name} is still growing. The next surprise only takes time."),
        Some(next) => format!("{} of {} points to the next surprise. Doing things together gets there sooner.", thousands(points), thousands(next.from_points().max(points))),
        None => format!("{} points together.", thousands(points)),
    }
}

/// The room between two buddies on the line, their outlines too, in units.
const APART: f32 = 16.0;

/// How much smaller those on the line are, `each` apart, so that none touches
/// the next: how far each reaches to its sides, and its size.
pub(super) fn apart(all: &[((f32, f32), f32)], each: f32) -> f32 {
    all.windows(2).map(|two| (each - APART) / (two[0].0 .1 * two[0].1 + two[1].0 .0 * two[1].1)).fold(1.0, f32::min)
}

/// A hover place over (x, y) units, `w` by `h`, that says `words`.
fn told(ui: &mut egui::Ui, fit: Fit, middle: (f32, f32), size: (f32, f32), id: impl std::hash::Hash + std::fmt::Debug, words: &str) {
    let rect = fit.rect(middle.0 - size.0 / 2.0, middle.1 - size.1 / 2.0, size.0, size.1);
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    response.tip(words);
}

/// The round mark on the line.
fn dot(fit: Fit, painter: &egui::Painter, x: f32, ground: f32, color: egui::Color32) {
    let at = fit.pos(x, ground + 1.0);
    painter.circle_filled(at, fit.len(9.0), kit::look().ground);
    kit::paint::neon_circle(painter, at, fit.len(9.0), fit.len(4.0), color);
}

/// A name and a line under a mark on the line.
#[allow(clippy::too_many_arguments)]
fn caption(fit: Fit, painter: &egui::Painter, x: f32, ground: f32, width: f32, name: &str, under: &str, color: egui::Color32) {
    fit.words(painter, x, ground + 39.0, Align::Center, text_strong, 24.0, 0.0, kit::pal::text(), width, name);
    fit.words(painter, x, ground + 70.0, Align::Center, text, 20.0, 0.0, color, width, under);
}

/// The ages behind it, standing on the line from `x` over `width` units.
/// `tall`: how high the oldest of them may be.
pub(super) fn behind(ui: &mut egui::Ui, fit: Fit, x: f32, width: f32, ground: f32, tall: f32, me: &Me) {
    let painter = ui.painter().clone();
    let stages = behind_it(me.dressed.stage);
    if stages.is_empty() {
        fit.words(&painter, x + width / 2.0, ground - 30.0, Align::Center, text, 19.0, 0.0, kit::pal::muted(), width, "This is where it starts.");
        return;
    }
    let each = width / stages.len() as f32;
    // The hat it will wear once it can.
    let hat = me.save.wearing.filter(|h| me.save.hats.contains(h));
    let then: Vec<Dressed> = stages.iter().map(|&stage| Dressed { stage, hat: hat.filter(|_| stage > Stage::Hatchling), night: false, ..me.dressed }).collect();
    // Younger ones are smaller, and three have less room each.
    let mut highs: Vec<f32> = (0..then.len()).map(|i| (tall * [0.82, 1.0, 1.0][i.min(2)]).min(each * 1.15)).collect();
    let k = apart(&then.iter().zip(&highs).map(|(d, high)| (super::about::drawn_wide(d), *high)).collect::<Vec<_>>(), each);
    highs.iter_mut().for_each(|high| *high *= k);
    for (i, &stage) in stages.iter().enumerate() {
        let middle = x + each * (i as f32 + 0.5);
        let high = highs[i];
        alone(&painter, &then[i], fit.pos(middle, ground), fit.len(high), Pose::default());
        dot(fit, &painter, middle, ground, kit::pal::mint());
        let under = match stage {
            Stage::Hatchling => "Day 1",
            Stage::Fledgling => "First hat",
            _ => "Full size",
        };
        let name = me.dressed.stage_name(stage);
        caption(fit, &painter, middle, ground, each - 8.0, name, under, kit::pal::muted());
        told(ui, fit, (middle, ground - high / 2.0), (high, high), ("age", i), &format!("{name}: {}", stage.brings()));
    }
}

/// Where the walk ahead is drawn, in units.
pub(super) struct Ahead {
    /// From here (where it stands today) to the page's right edge.
    pub from: f32,
    pub to: f32,
    pub ground: f32,
    /// How large the next stage is drawn.
    pub tall: f32,
}

/// The next surprise and, in its ice, the next stage.
pub(super) fn ahead(buddy: &mut BuddyUi, ui: &mut egui::Ui, fit: Fit, at: Ahead, me: &Me, settings: &mut SettingsStore) {
    let Ahead { from, to, ground, tall } = at;
    let painter = ui.painter().clone();
    let d = &me.dressed;
    let points = growth::total(&me.save);
    let days = me.save.days.max(1);
    let next = d.stage.next();
    let amber = kit::pal::amber();
    let starborn = d.night && d.look == 0;
    let still_to_come = next_moment(days, points);
    if let Some(left) = still_to_come {
        // Halfway to the next stage. A dim globe: something is in it.
        // A Starborn's own words keep the right half to themselves.
        let x = if starborn { from + (to - from) * 0.25 } else { (from + to - next.map_or(0.0, |_| tall * 0.55)) / 2.0 };
        let foot = fit.pos(x, ground - 14.0);
        sticker::stand(&painter, foot, fit.len(130.0), Sticker::KeepGlobe, Pose { alpha: 0.28, ..Pose::default() });
        fit.text(&painter, x, ground - 74.0, Align::Center, text_strong, 40.0, amber, "?");
        dot(fit, &painter, x, ground, amber);
        caption(fit, &painter, x, ground, 190.0, &days_to_go(left), "A surprise", kit::pal::muted());
        told(ui, fit, (x, ground), (40.0, 40.0), "moment", "Something small, later.");
    }

    let Some(next) = next else {
        if starborn {
            fit.words(&painter, to, ground - 34.0, Align::Max, text_strong, 21.0, 0.0, kit::pal::text(), to - from, "Starborn");
        }
        // Nothing is said of the end while a surprise is still to come.
        let words = match (starborn, still_to_come) {
            (true, _) => STARBORN_BRINGS,
            (false, None) => "As grown up as a buddy gets.",
            (false, Some(_)) => return,
        };
        fit.words(&painter, to, ground + 36.0, Align::Max, text, 19.0, 0.0, kit::pal::text_body(), (to - from) * 0.5, words);
        return;
    };
    buddy.next_stage(ui, fit, Vec2::new(to - tall / 2.0, ground), tall, me, settings);
    let painter = ui.painter().clone();
    // Under the middle of the ice.
    let x = to - tall * 0.55;
    dot(fit, &painter, x, ground, amber);
    let [far, surprise, said] = to_come(next, days, points);
    // Its words stay on the page.
    let middle = x.min(to - 90.0);
    caption(fit, &painter, middle, ground, 2.0 * (to - middle), &far, &surprise, kit::pal::muted());
    told(ui, fit, (middle, ground + 50.0), (180.0, 56.0), "next-words", &said);
}

/// What the walk says of the whole way, under its title's pointer.
pub(super) fn title(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, me: &Me) {
    heading(ui, fit, x, y, kit::accent(), walk_words(me.dressed.stage));
    let said = way(me.dressed.stage, &me.save.name, growth::total(&me.save));
    let rect = fit.rect(x, y - 12.0, 280.0, 24.0);
    ui.interact(rect, ui.scope_id().with("walk-words"), Sense::hover()).tip(said);
}

impl BuddyUi {
    /// The next stage in its ice, at `at` (units): what it looks like shows
    /// when the buddy gets there. When it has just grown, the ice bursts round
    /// what it became, once, when that can be seen, and the next one's stands.
    #[allow(clippy::too_many_arguments)]
    fn next_stage(&mut self, ui: &mut egui::Ui, fit: Fit, at: Vec2, tall: f32, me: &Me, settings: &mut SettingsStore) {
        let d = &me.dressed;
        let block = fit.rect(at.x - tall / 2.0, at.y - tall, tall, tall);
        let here = Stage::ALL.iter().position(|s| *s == d.stage).unwrap_or(0);
        let moves = self.moves();
        if usize::from(me.save.seen_stage) < here && ui.is_rect_visible(block) {
            settings.update(|s| s.buddy.seen_stage = here as u8);
            self.thaw = moves.then(Instant::now);
        }
        let since = self.thaw.map_or(STRAIN + BURST, |at| at.elapsed().as_secs_f32());
        // Debug builds: `strain` and `burst` hold a moment for a picture.
        #[cfg(debug_assertions)]
        let since = match () {
            _ if previews("strain") => STRAIN * 0.95,
            _ if previews("burst") => STRAIN + BURST * 0.25,
            _ => since,
        };
        let painter = ui.painter().clone();
        // The ice's own point is under its middle: it stands in the line, clear
        // of the page's edge.
        let ice_block = block.scale_from_center(0.9).translate(block.size() * Vec2::new(-0.05, 0.12));
        match ice(if moves { since } else { f32::INFINITY }) {
            Ice::Sealed(strain) => {
                let alive = moves && kit::smooth::watched(ui.ctx());
                let signal = if alive { Signal::at(0, ui.input(|i| i.time)) } else { Signal::still(0) };
                sealed::paint_frozen(&painter, d.buddy, ice_block, signal, 0.0, strain);
                if strain > 0.0 {
                    ui.ctx().request_repaint();
                } else if alive && ui.is_rect_visible(block) {
                    ui.ctx().request_repaint_after(Duration::from_secs_f64(signal.next()));
                }
            }
            Ice::Burst(t) => {
                alone(&painter, d, pos2(block.center().x, block.bottom()), block.height(), Pose { alpha: 1.0 - t, ..Pose::default() });
                sealed::paint_burst(&painter, ice_block, t);
                ui.ctx().request_repaint();
            }
        }
    }
}

#[cfg(debug_assertions)]
fn previews(word: &str) -> bool {
    std::env::var("BANADA_BUDDY_PREVIEW").is_ok_and(|v| v.split_whitespace().any(|w| w == word))
}
