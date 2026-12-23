//! The line its life runs along: the ages behind it on one side of its card,
//! and on the other the moments still to come (never named before they come)
//! and the next stage, which breaks out of the ice when it first shows.

use std::time::{Duration, Instant};

use banada_core::buddy::{Moment, Stage, DAY_POINTS};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::{self, Fit},
    format::thousands,
    sealed::{self, Signal},
    sprite::Pose,
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, Align, Pos2, Sense, Shape, Stroke, Vec2};

use super::{super::*, heading, Me};

/// The ice around a stage nobody has seen yet, how long it strains, and how
/// long it takes to burst.
const STRAIN: f32 = 1.1;
const BURST: f32 = 0.9;
/// Under a Starborn's name, which only a Starborn buddy has.
const STARBORN_BRINGS: &str = "Four Elders, one evening. The sky kept a copy.";

/// What the next stage looks like: seen, or its ice (0 to 1: straining) or
/// the pieces of it (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ice {
    Open,
    Sealed(f32),
    Burst(f32),
}

/// `since` seconds after it first showed.
pub(super) fn ice(since: f32) -> Ice {
    if since >= STRAIN + BURST {
        Ice::Open
    } else if since < STRAIN {
        Ice::Sealed(since / STRAIN)
    } else {
        Ice::Burst((since - STRAIN) / BURST)
    }
}

/// The stages it has left behind.
pub(super) fn behind_it(stage: Stage) -> Vec<Stage> {
    Stage::ALL.into_iter().filter(|s| *s < stage).collect()
}

/// A moment still to come.
#[derive(Debug, PartialEq)]
pub(super) struct Coming {
    /// The day together it comes on, at the soonest.
    pub day: u32,
    pub moment: Moment,
    pub title: String,
    pub under: Option<&'static str>,
}

/// The moments it hasn't come to, the first as a countdown. None is named.
pub(super) fn coming(days: u32, points: u32) -> Vec<Coming> {
    Moment::ALL
        .into_iter()
        .filter(|m| !m.is_reached(days, points))
        .enumerate()
        .map(|(i, moment)| {
            let by_points = moment.from_points().saturating_sub(points).div_ceil(DAY_POINTS);
            let left = by_points.max(moment.least_days().saturating_sub(days)).max(1);
            let (title, under) = if i == 0 { (days_to_go(left), Some("A surprise")) } else { (format!("Day {}", days + left), None) };
            Coming { day: days + left, moment, title, under }
        })
        .collect()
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

/// "The walk to elder", or where it has got to.
pub(super) fn walk_words(d: &Dressed) -> String {
    match d.stage.next() {
        Some(next) => format!("The walk to {}", next.label().to_lowercase()),
        None => "All grown up".to_owned(),
    }
}

/// A buddy standing on `foot`, about `tall` points high.
fn stand(painter: &egui::Painter, d: &Dressed, foot: Pos2, tall: f32, pose: Pose) {
    let own = tall / banada_ui::buddy3d::tall(d).max(0.92);
    art::paint_stage(painter, d, standing(d, foot, own), own / d.relative_size(), pose, None);
}

/// A hover place over (x, y) units, `w` by `h`, that says `words`.
fn told(ui: &mut egui::Ui, fit: Fit, middle: (f32, f32), size: (f32, f32), id: impl std::hash::Hash + std::fmt::Debug, words: &str) {
    let rect = fit.rect(middle.0 - size.0 / 2.0, middle.1 - size.1 / 2.0, size.0, size.1);
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    response.on_hover_text(words);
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
    fit.words(painter, x, ground + 36.0, Align::Center, text_strong, 21.0, 0.0, kit::pal::text(), width, name);
    fit.words(painter, x, ground + 63.0, Align::Center, text, 17.0, 0.0, color, width, under);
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
    for (i, &stage) in stages.iter().enumerate() {
        let then = Dressed { stage, hat: hat.filter(|_| stage > Stage::Hatchling), night: false, ..me.dressed };
        let middle = x + each * (i as f32 + 0.5);
        // Younger ones are smaller, and three have less room each.
        let high = (tall * [0.76, 1.0, 1.0][i.min(2)]).min(each * 1.15);
        stand(&painter, &then, fit.pos(middle, ground), fit.len(high), Pose::default());
        dot(fit, &painter, middle, ground, kit::pal::mint());
        let under = match stage {
            Stage::Hatchling => "Day 1",
            Stage::Fledgling => "First hat",
            _ => "Full size",
        };
        let name = stage.name(me.dressed.buddy.species);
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
    /// The wide form: more scenery along the way.
    pub big: bool,
}

/// The room a mark's words take on the line.
const MARK_ROOM: f32 = 120.0;

/// Marks as near to where they are `wanted` as they can stand between `from`
/// and `to` without their words meeting. In a short line they close up.
pub(super) fn spread(mut wanted: Vec<f32>, from: f32, to: f32) -> Vec<f32> {
    let apart = MARK_ROOM.min((to - from) / wanted.len().saturating_sub(1).max(1) as f32);
    let mut least = from;
    for x in &mut wanted {
        *x = x.max(least);
        least = *x + apart;
    }
    let mut most = to;
    for x in wanted.iter_mut().rev() {
        *x = x.min(most);
        most = *x - apart;
    }
    wanted
}

/// The moments to come and the next stage.
pub(super) fn ahead(buddy: &mut BuddyUi, ui: &mut egui::Ui, fit: Fit, at: Ahead, me: &Me, settings: &mut SettingsStore) {
    let Ahead { from, to, ground, tall, big } = at;
    let painter = ui.painter().clone();
    let d = &me.dressed;
    let points = growth::total(&me.save);
    let days = me.save.days.max(1);
    let next = d.stage.next();
    // The box the next stage stands in, at the far end.
    let room = next.map_or(40.0, |_| tall);
    let end = to - room * 0.55;
    let moments = coming(days, points);
    let last = moments.last().map_or(Stage::Elder.least_days(), |m| m.day.max(Stage::Elder.least_days()));
    let start = from + 20.0 + if big { 60.0 } else { 44.0 };
    let span = (end - start - 110.0).max(1.0);

    // Things of the village along the way.
    let way = end - from;
    if way > 500.0 {
        let scenery: &[(Sticker, f32, f32)] = if big {
            &[(Sticker::GreatSpruce, 0.41, 150.0), (Sticker::Snowman, 0.55, 112.0), (Sticker::Lantern, 0.62, 90.0), (Sticker::PlaceHotSpring, 0.79, 70.0)]
        } else {
            &[(Sticker::GreatSpruce, 0.51, 116.0), (Sticker::Snowman, 0.75, 90.0)]
        };
        for &(what, along, high) in scenery {
            let foot = fit.pos(from + way * along, ground + 6.0);
            sticker::stand(&painter, foot, fit.len(high), what, Pose { alpha: 0.6, ..Pose::default() });
        }
    }

    let amber = kit::pal::amber();
    let wanted = moments.iter().enumerate().map(|(n, coming)| {
        let along = (coming.day - days) as f32 / (last - days).max(1) as f32;
        start + span * along * if n == 0 { 0.5 } else { 1.0 }
    });
    let places = spread(wanted.collect(), start, end - 110.0);
    for (n, (coming, x)) in moments.iter().zip(places).enumerate() {
        if n == 0 {
            // A dark globe: something is in it.
            let foot = fit.pos(x, ground - 18.0);
            fit::pool(&painter, foot - Vec2::new(0.0, fit.len(50.0)), fit.vec(62.0, 62.0), amber.gamma_multiply(0.35));
            sticker::stand(&painter, foot, fit.len(100.0), Sticker::SnowGlobe, Pose { alpha: 0.25, ..Pose::default() });
            fit.text(&painter, x, ground - 76.0, Align::Center, text_strong, 32.0, amber, "?");
        }
        let line = if n == 0 { amber } else { amber.gamma_multiply(0.75) };
        let c = fit.pos(x, ground + 1.0);
        let r = fit.len(13.0);
        let corners = vec![c - Vec2::new(r, 0.0), c - Vec2::new(0.0, r), c + Vec2::new(r, 0.0), c + Vec2::new(0.0, r)];
        painter.add(Shape::convex_polygon(corners, kit::look().ground, Stroke::new(fit.len(2.5).max(1.0), line)));
        match coming.under {
            Some(under) => {
                fit.words(&painter, x, ground + 39.0, Align::Center, text_strong, 21.0, 0.0, amber, 180.0, &coming.title);
                fit.words(&painter, x, ground + 65.0, Align::Center, text, 17.0, 0.0, kit::pal::muted(), 180.0, under);
            }
            None => {
                fit.words(&painter, x, ground + 39.0, Align::Center, text, 17.0, 0.0, kit::pal::muted(), 115.0, &coming.title);
            }
        }
        told(ui, fit, (x, ground), (40.0, 40.0), ("moment", n), "Something small, later.");
    }

    let Some(next) = next else {
        let (name, words) = if d.night { ("Starborn", STARBORN_BRINGS) } else { ("", "As grown up as a buddy gets.") };
        if !name.is_empty() {
            fit.words(&painter, to, ground - 34.0, Align::Max, text_strong, 21.0, 0.0, kit::pal::text(), to - from, name);
        }
        fit.words(&painter, to, ground + 36.0, Align::Max, text, 19.0, 0.0, kit::pal::text_body(), (to - from) * 0.5, words);
        return;
    };
    buddy.next_stage(ui, fit, Vec2::new(to - tall / 2.0, ground), tall, next, me, settings);
    let painter = ui.painter().clone();
    let x = to - tall * 0.42;
    dot(fit, &painter, x, ground, amber);
    let name = next.name(d.buddy.species);
    let far = away(next, days, points);
    // Its words stay on the page.
    let middle = x.min(to - 90.0);
    caption(fit, &painter, middle, ground, 2.0 * (to - middle), name, &far, amber);
    told(ui, fit, (middle, ground + 50.0), (180.0, 56.0), "next-words", &format!("{name}, {}. {}", far.to_lowercase(), next.brings()));
}

/// What the walk says of the whole way, under its title's pointer.
pub(super) fn title(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, me: &Me) {
    let words = walk_words(&me.dressed);
    heading(ui, fit, x, y, kit::accent(), &words);
    let points = growth::total(&me.save);
    let said = match me.dressed.stage.next() {
        Some(Stage::Elder) => format!("{} is growing into it. This one only takes time.", me.save.name),
        Some(next) => format!(
            "{} of {} points to {}. Doing things together gets there sooner.",
            thousands(points),
            thousands(next.from_points().max(points)),
            next.name(me.dressed.buddy.species)
        ),
        None => format!("{} points together.", thousands(points)),
    };
    let rect = fit.rect(x, y - 12.0, 280.0, 24.0);
    ui.interact(rect, ui.scope_id().with("walk-words"), Sense::hover()).on_hover_text(said);
}

impl BuddyUi {
    /// The next stage, dimmed, standing at `at` (units). When the buddy has
    /// just grown it breaks out of the ice, once, when it can be seen.
    #[allow(clippy::too_many_arguments)]
    fn next_stage(&mut self, ui: &mut egui::Ui, fit: Fit, at: Vec2, tall: f32, next: Stage, me: &Me, settings: &mut SettingsStore) {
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
        let state = if moves { ice(since) } else { Ice::Open };
        let time = ui.input(|i| i.time);
        let alpha = match state {
            Ice::Sealed(strain) => {
                let alive = kit::smooth::watched(ui.ctx());
                let signal = if alive { Signal::at(0, time) } else { Signal::still(0) };
                sealed::paint_frozen(&painter, d.buddy, block, signal, 0.0, strain);
                ui.ctx().request_repaint_after(Duration::from_millis(16));
                return;
            }
            Ice::Burst(t) => {
                sealed::paint_burst(&painter, block, t);
                ui.ctx().request_repaint();
                t
            }
            Ice::Open => 1.0,
        };
        let hat = me.save.wearing.filter(|h| me.save.hats.contains(h));
        let then = Dressed { stage: next, hat, night: false, ..*d };
        fit::pool(&painter, block.center(), Vec2::splat(block.width() * 0.62), kit::pal::amber().gamma_multiply(0.22));
        stand(&painter, &then, pos2(block.center().x, block.bottom()), block.height() * 0.95, Pose { alpha: 0.6 * alpha, ..Pose::default() });
    }
}

#[cfg(debug_assertions)]
fn previews(word: &str) -> bool {
    std::env::var("BANADA_BUDDY_PREVIEW").is_ok_and(|v| v.split_whitespace().any(|w| w == word))
}
