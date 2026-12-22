//! The village decorations on Home, around the friends' lineup: the sky over
//! the first row, the path, what stands at a spot and on a little igloo, and
//! the village's projects. Also the market's small preview of each.
//!
//! What moves does so only by the time given: with movement off, or the window
//! in the background, everything stands as a still drawing.

use std::{f32::consts::TAU, time::Instant};

use banada_core::{
    buddy::Friend,
    village::{Decor, Goal, Once, Place, Project},
};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    sprite::Pose,
    village_art::{self, Inks, Piece},
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::{
    games::{
        finishes::{self, Finishes, Thing},
        village::VillageSave,
    },
    services::{
        media::Media,
        village::{Burst, Site, BURST_SECS},
    },
};

/// Room for one thing on the ground beside a little igloo.
pub const THING: f32 = 44.0;
/// A little igloo (as in the lineup).
const IGLOO: Vec2 = vec2(84.0, 44.0);
/// How long the bell swings for a friend who came in.
const SWING: f32 = 2.0;
/// How often what moves is drawn again.
pub const FRAME: f64 = 1.0 / 15.0;

/// What the village needs besides the lineup.
pub struct Scene<'a> {
    pub save: &'a VillageSave,
    /// The player's own finishes (nobody else's are known).
    pub finishes: &'a Finishes,
    /// Somebody is playing music (`anybody_playing`).
    pub playing: bool,
    /// When a friend last went from away to here.
    pub came: Option<Instant>,
    /// The village as the site has it: the use-once things out.
    pub site: &'a Site,
    /// A firework going off.
    pub burst: Option<Burst>,
}

/// Is anybody playing music? The one question the bandstand asks: the player's
/// own, or the song of a friend who is here and shares it (a paused song isn't
/// sent, and the site keeps it from someone appearing offline).
pub fn anybody_playing(media: &Media, friends: &[Friend]) -> bool {
    media.track().is_some_and(|t| t.playing) || media.playing().is_some() || friends.iter().any(|f| f.here && f.song.is_some())
}

/// The time for what moves; `None` draws it still.
pub fn clock(ui: &egui::Ui, moves: bool) -> Option<f64> {
    (moves && kit::smooth::watched(ui.ctx())).then(|| ui.input(|i| i.time))
}

// -------------------------------------------------------------- Finishes ---

/// Draw `thing` in the finish that is on it.
pub fn finished<R>(painter: &Painter, finishes: &Finishes, thing: Decor, time: Option<f64>, draw: impl FnOnce(&Painter) -> R) -> R {
    kit::finish::paint(painter, finishes::shown(finishes, Thing::Decor(thing)), time, draw)
}

// ----------------------------------------------------------------- Spots ---

/// How large a thing is drawn beside the dome of radius 40, and where its
/// middle is across the 96 box.
fn thing_size(thing: Decor) -> (f32, f32) {
    match thing {
        Decor::Flag => (0.8, 46.0),
        Decor::Spruce => (0.8, 48.0),
        Decor::SnowLantern | Decor::Stones => (0.5, 48.0),
        Decor::Chair => (0.72, 46.0),
        Decor::FishRack => (0.66, 48.0),
        _ => (0.58, 48.0),
    }
}

/// A thing on the ground, its middle at `x`.
pub fn paint_thing(painter: &Painter, thing: Decor, x: f32, ground: f32, size: f32, glow: Color32) {
    let (k, middle) = thing_size(thing);
    let k = k * size;
    village_art::paint_at(painter, Piece::Decor(thing), pos2(x + (48.0 - middle) * k, ground), k, glow, Pose::default());
}

/// What of a spot is drawn on the little igloo, over `igloo`. `lit`: its owner
/// is here. True if something of it moves.
pub fn paint_mounted(painter: &Painter, spot: &[Decor], igloo: Rect, lit: bool, time: Option<f64>, finishes: &Finishes) -> bool {
    let k = igloo.width() / IGLOO.x;
    let mut moving = false;
    for &thing in spot {
        finished(painter, finishes, thing, time, |painter| {
            let draw = |piece, pose| village_art::paint_mounted(painter, piece, igloo, pose);
            match thing {
                Decor::Chimney => {
                    draw(Piece::Pipe, Pose::default());
                    // A puff that rises a little and thins, over and over.
                    let (rise, alpha) = time.map_or((0.0, 1.0), |t| {
                        let p = ((t * 0.3) % 1.0) as f32;
                        (4.0 * p, 0.3 + 0.7 * (p * std::f32::consts::PI).sin())
                    });
                    village_art::paint_mounted(painter, Piece::Smoke, igloo.translate(vec2(0.0, -rise * k)), Pose { alpha, ..Pose::default() });
                    moving = true;
                }
                Decor::Vane => {
                    draw(Piece::VanePost, Pose::default());
                    // The wind changes now and then.
                    let flip = time.is_some_and(|t| (t / 6.5) as u64 % 3 == 1);
                    draw(Piece::Fish, Pose { flip, ..Pose::default() });
                    moving = true;
                }
                Decor::Window => draw(Piece::Window { lit }, Pose::default()),
                _ => {}
            }
        });
    }
    moving
}

// -------------------------------------------------------------- Use once ---

/// A mug of cocoa on the ground, its middle at `x`.
pub fn paint_mug(painter: &Painter, x: f32, ground: f32, size: f32) {
    let k = 0.5 * size;
    village_art::paint_at(painter, Piece::Once(Once::Cocoa), pos2(x + k, ground), k, Color32::TRANSPARENT, Pose::default());
}

/// A sparkler held beside the buddy who stands at `foot`. It flickers.
pub fn paint_sparkler(painter: &Painter, foot: Pos2, size: f32, time: Option<f64>) {
    let k = 0.45 * size;
    let alpha = time.map_or(1.0, |t| 0.75 + 0.25 * (t * 11.0).sin() as f32 * (t * 7.0).cos() as f32);
    // The drawing's middle is at 52 of the box.
    let at = foot + vec2(32.0 * size - 4.0 * k, -6.0 * size);
    village_art::paint_at(painter, Piece::Once(Once::Sparkler), at, k, Color32::TRANSPARENT, Pose { alpha, ..Pose::default() });
}

/// A sky lantern in the `room` over the place whose buddy stands at `x`.
pub fn paint_lantern(painter: &Painter, x: f32, top: f32, room: f32, time: Option<f64>) {
    // The drawing runs from 14 to 80 of its box.
    let k = room / 68.0;
    let bob = time.map_or(0.0, |t| (t * 0.9 + f64::from(x) * 0.05).sin() as f32 * 1.5);
    let foot = pos2(x, top + room - 1.0 + 4.0 * k + bob);
    village_art::paint_at(painter, Piece::Once(Once::SkyLantern), foot, k, Color32::TRANSPARENT, Pose::default());
}

/// The firework over the middle of `area`: it opens, hangs and fades. Without
/// `time` it is the still drawing.
pub fn paint_burst(painter: &Painter, area: Rect, since: f32, time: Option<f64>) {
    let (grow, alpha) = match time {
        Some(_) => {
            let open = (since / 0.8).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - open) * (1.0 - open);
            (0.4 + 0.6 * ease, ((BURST_SECS - since) / 1.5).clamp(0.0, 1.0))
        }
        None => (1.0, 1.0),
    };
    let k = area.height() / 60.0 * grow;
    // The rays' middle is at 34 of the box.
    let middle = pos2(area.center().x, area.top() + area.height() * 0.5);
    village_art::paint_at(painter, Piece::Once(Once::Firework), middle + vec2(0.0, 50.0 * k), k, Color32::TRANSPARENT, Pose { alpha, ..Pose::default() });
}

// ------------------------------------------------------------------- Sky ---

/// The extra room over the first row while something is in the sky.
pub fn sky_room(save: &VillageSave, short: bool) -> f32 {
    let any = Decor::ALL.iter().any(|d| d.place() == Place::Sky && save.uses(*d));
    match (any, short) {
        (false, _) => 0.0,
        (true, false) => 56.0,
        (true, true) => 36.0,
    }
}

/// Something that crosses for `lasts` seconds of every `period`, `ahead` of
/// its time: how far across it is, or how long until it starts.
pub fn crossing(t: f64, period: f64, lasts: f64, ahead: f64) -> Result<f32, f64> {
    let at = (t + ahead) % period;
    if at < lasts { Ok((at / lasts) as f32) } else { Err(period - at) }
}

/// The sky things that are out, within `area` (the room over the first row,
/// from where nothing is written to the village's end). Returns how soon to
/// draw again.
pub fn paint_sky(painter: &Painter, area: Rect, save: &VillageSave, time: Option<f64>, finishes: &Finishes) -> Option<f64> {
    let mut next: Option<f64> = None;
    let mut again = |secs: f64| next = Some(next.map_or(secs, |n| n.min(secs)));
    let (room, middle) = (area.height(), area.center().y);
    // Fading in and out at the two ends.
    let ends = |p: f32| (p * 8.0).min((1.0 - p) * 8.0).clamp(0.0, 1.0);
    let draw = |thing: Decor, x: f32, y: f32, k: f32, (mx, my): (f32, f32), alpha: f32| {
        let foot = pos2(x + (48.0 - mx) * k, y + (84.0 - my) * k);
        finished(painter, finishes, thing, time, |painter| {
            village_art::paint_at(painter, Piece::Decor(thing), foot, k, Color32::TRANSPARENT, Pose { alpha, ..Pose::default() });
        });
    };
    if save.uses(Decor::Moon) {
        draw(Decor::Moon, area.right() - 22.0, middle, (room - 8.0) / 60.0, (49.0, 46.0), 1.0);
    }
    if save.uses(Decor::Snowfall) {
        finished(painter, finishes, Decor::Snowfall, time, |painter| {
            for i in 0..12 {
                let n = i as f64;
                let fall = time.map_or(n * 0.618, |t| n * 0.618 + t * (0.05 + 0.01 * (i % 3) as f64)) % 1.0;
                let fall = fall as f32;
                let sway = time.map_or(0.0, |t| (t * 0.8 + n).sin() as f32 * 3.0);
                let x = area.left() + (i as f32 + 0.5 + 0.25 * (n * 2.3).sin() as f32) / 12.0 * area.width() + sway;
                let y = area.top() + 4.0 + fall * (room - 8.0);
                let size = 9.0 + 3.0 * (i % 3) as f32 * room / 56.0;
                village_art::paint_small(painter, Piece::Flake { violet: i % 2 == 1 }, pos2(x, y), size, Pose { alpha: ends(fall).max(0.15), ..Pose::default() });
            }
        });
        if time.is_some() {
            again(FRAME);
        }
    }
    // Movement off: each stands somewhere along its way.
    let mut fly = |period, lasts, ahead, still: f32| match time {
        Some(t) => match crossing(t, period, lasts, ahead) {
            Ok(p) => {
                again(FRAME);
                Some((p, ends(p)))
            }
            Err(wait) => {
                again(wait);
                None
            }
        },
        None => Some((still, 1.0)),
    };
    if save.uses(Decor::Terns) {
        if let Some((p, alpha)) = fly(90.0, 45.0, 20.0, 0.4) {
            let k = (room / 56.0) * 0.8;
            draw(Decor::Terns, area.left() + 40.0 * k + p * (area.width() - 80.0 * k), middle, k, (51.0, 47.0), alpha);
        }
    }
    if save.uses(Decor::Balloon) {
        if let Some((p, alpha)) = fly(240.0, 60.0, 20.0, 0.25) {
            let k = (room - 6.0) / 74.0;
            let bob = time.map_or(0.0, |t| (t * 0.7).sin() as f32 * 2.0);
            draw(Decor::Balloon, area.right() - 14.0 - p * (area.width() - 28.0), middle + bob, k, (48.0, 46.0), alpha);
        }
    }
    next
}

// ------------------------------------------------------------------ Path ---

/// The ground of a row from `from` to `to` at height `y`: the violet line, or
/// what was bought to go there.
pub fn paint_path(painter: &Painter, path: Option<Decor>, from: f32, to: f32, y: f32) {
    let inks = Inks::now();
    let line = |y: f32, width: f32| kit::paint::neon_line(painter, vec![pos2(from, y), pos2(to, y)], width, inks.violet);
    match path {
        Some(Decor::Boardwalk) => {
            line(y, 2.0);
            line(y + 6.0, 2.0);
            let mut x = from + 7.0;
            while x < to {
                painter.line_segment([pos2(x, y), pos2(x, y + 6.0)], Stroke::new(1.5, inks.violet));
                x += 14.0;
            }
        }
        path => {
            line(y, 3.0);
            if path == Some(Decor::Paws) {
                let mut x = from + 14.0;
                for i in 0.. {
                    if x > to - 8.0 {
                        break;
                    }
                    let up = if i % 2 == 0 { 7.0 } else { 14.0 };
                    village_art::paint_small(painter, Piece::Paw, pos2(x, y - up), 18.0, Pose::default());
                    x += 30.0;
                }
            }
        }
    }
}

/// Little flags from each igloo of a row to the next, on short poles beside
/// them. Low, and drawn before the buddies, so it never crosses a head or hat.
pub fn paint_bunting(painter: &Painter, igloos: &[Rect], ground: f32, size: f32) {
    let inks = Inks::now();
    let top = ground - 34.0 * size;
    for pair in igloos.windows(2) {
        let (from, to) = (pos2(pair[0].right() + 3.0, top), pos2(pair[1].left() - 3.0, top));
        for pole in [from, to] {
            painter.line_segment([pole, pos2(pole.x, ground)], Stroke::new(1.5, inks.white));
        }
        // Sags to about halfway down its poles.
        let control = pos2((from.x + to.x) / 2.0, ground - 2.0 * size);
        let at = |t: f32| {
            let u = 1.0 - t;
            pos2(u * u * from.x + 2.0 * u * t * control.x + t * t * to.x, u * u * from.y + 2.0 * u * t * control.y + t * t * to.y)
        };
        painter.add(Shape::line((0..=24).map(|i| at(i as f32 / 24.0)).collect(), Stroke::new(1.2, inks.white)));
        let many = ((to.x - from.x) / 18.0).max(1.0) as usize;
        for i in 0..many {
            let p = at((i as f32 + 1.0) / (many as f32 + 1.0));
            let ink = [inks.mint, inks.amber, inks.accent, inks.violet][i % 4];
            let flag = vec![p + vec2(-3.5, 0.0), p + vec2(3.5, 0.0), p + vec2(0.0, 8.0 * size)];
            painter.add(Shape::convex_polygon(flag, ink.gamma_multiply(0.18), Stroke::new(1.5, ink)));
        }
    }
}

// -------------------------------------------------------------- Projects ---

/// The order they stand in after the last friend; the gate goes before the first.
pub const AFTER: [Project; 5] = [Project::GreatSpruce, Project::Bell, Project::Bandstand, Project::Walrus, Project::Wish];

/// Points to the unit of the 96 box, where the village is `size` large.
fn project_k(project: Project, size: f32) -> f32 {
    match project {
        Project::GreatSpruce => 1.3 * size,
        // Its board still has to hold the village's name.
        Project::Arch => size.max(0.85),
        _ => size,
    }
}

/// The room it takes in a row.
pub fn project_width(project: Project, size: f32) -> f32 {
    let units = match project {
        Project::Arch => 90.0,
        Project::GreatSpruce => 68.0,
        Project::Walrus => 68.0,
        _ => 84.0,
    };
    units * project_k(project, size)
}

/// How high it stands over the ground, with a little air.
pub fn project_height(project: Project, size: f32) -> f32 {
    let units = match project {
        Project::Arch => 68.0,
        Project::GreatSpruce => 79.0,
        Project::Bell => 75.0,
        Project::Bandstand => 70.0,
        Project::Walrus => 52.0,
        Project::Wish => 57.0,
    };
    units * project_k(project, size) + 6.0
}

/// The room a raised goal takes in a row, and how high it stands: in units
/// of its 96 box, which `size` points are one of.
pub fn goal_width(goal: Goal, size: f32) -> f32 {
    size * match goal {
        Goal::Lighthouse => 76.0,
        Goal::LongTable => 100.0,
        Goal::Harbour => 100.0,
    }
}

pub fn goal_height(goal: Goal, size: f32) -> f32 {
    6.0 + size * match goal {
        Goal::Lighthouse => 76.0,
        Goal::LongTable => 44.0,
        Goal::Harbour => 52.0,
    }
}

/// A goal the group raised, standing on `foot` (the middle of its place).
pub fn paint_goal(painter: &Painter, goal: Goal, foot: Pos2, size: f32) {
    village_art::paint_at(painter, Piece::Goal(goal), foot, size, Color32::TRANSPARENT, Pose::default());
}

/// The bell's angle, this long after a friend came in.
fn swing(since: f32) -> f32 {
    if since < SWING { 0.35 * (since * TAU * 1.25).sin() * (1.0 - since / SWING) } else { 0.0 }
}

/// One built project standing on `foot` (the middle of its place). `glows`:
/// a bauble each for the lineup. True while something of it moves.
pub fn paint_project(painter: &Painter, project: Project, foot: Pos2, size: f32, glows: &[Color32], scene: &Scene, time: Option<f64>) -> bool {
    let k = project_k(project, size);
    // The wishing hole's drawing is not in the middle of its box.
    let foot = foot + vec2(if project == Project::Wish { 2.0 * k } else { 0.0 }, 0.0);
    let draw = |piece, at: Pos2, pose| village_art::paint_at(painter, piece, at, k, Color32::TRANSPARENT, pose);
    let at = |x: f32, y: f32| foot + vec2(x - 48.0, y - 84.0) * k;
    match project {
        Project::Arch => {
            draw(Piece::Gate, foot, Pose::default());
            let (x, y) = village_art::GATE_BOARD;
            painter.text(at(x, y), Align2::CENTER_CENTER, "Banada", kit::mono(8.6 * k), Inks::now().amber);
        }
        Project::GreatSpruce => {
            draw(Piece::Tree, foot, Pose::default());
            for ((x, y), glow) in village_art::BAUBLES.into_iter().zip(glows) {
                painter.circle_filled(at(x, y), 4.6 * k, glow.gamma_multiply(0.25));
                painter.circle_filled(at(x, y), 2.6 * k, *glow);
            }
        }
        Project::Bell => {
            draw(Piece::BellFrame, foot, Pose::default());
            let since = scene.came.map(|c| c.elapsed().as_secs_f32()).filter(|s| *s < SWING);
            let angle = since.filter(|_| time.is_some()).map_or(0.0, swing);
            draw(Piece::Bell, foot, Pose { angle, ..Pose::default() });
            return since.is_some();
        }
        Project::Bandstand => {
            draw(Piece::Stand, foot, Pose::default());
            if scene.playing {
                let bob = time.map_or(0.0, |t| (t * 4.0).sin() as f32 * 1.5 * k);
                draw(Piece::Notes, foot - vec2(0.0, bob), Pose::default());
                return true;
            }
        }
        _ => draw(Piece::Project(project), foot, Pose::default()),
    }
    false
}

// --------------------------------------------------------------- Preview ---

/// The picked thing in place, small, with the player's buddy: the market's
/// right-hand picture.
pub fn preview(painter: &Painter, rect: Rect, what: Piece, d: &Dressed, finishes: &Finishes, time: Option<f64>) {
    let inks = Inks::now();
    let glow = art::glow_color(d.buddy.glow);
    let ground = rect.bottom() - 32.0;
    let middle = rect.center().x;
    let line = || paint_path(painter, None, rect.left() + 14.0, rect.right() - 14.0, ground);
    let buddy = |x: f32, full: f32| {
        art::paint_stage(painter, d, super::standing(d, pos2(x, ground), full * d.relative_size()), full, Pose::default(), None);
    };
    let igloo = |x: f32, k: f32| {
        let house = Rect::from_min_size(pos2(x - IGLOO.x * k / 2.0, ground - IGLOO.y * k), IGLOO * k);
        art::paint_little_igloo(painter, house, glow);
        house
    };
    match what {
        Piece::Decor(thing) if thing.on_igloo() => {
            line();
            let house = igloo(middle - 36.0, 1.3);
            paint_mounted(painter, &[thing], house, true, time, finishes);
            buddy(middle + 66.0, 76.0);
        }
        Piece::Decor(thing) if thing.place() == Place::Spot => {
            line();
            finished(painter, finishes, thing, time, |p| paint_thing(p, thing, middle - 46.0, ground, 1.5, glow));
            buddy(middle + 46.0, 76.0);
        }
        Piece::Decor(thing) => {
            let houses = [igloo(rect.left() + 56.0, 1.0), igloo(rect.right() - 56.0, 1.0)];
            let path = (thing.place() == Place::Path).then_some(thing);
            let (from, to) = (rect.left() + 14.0, rect.right() - 14.0);
            if thing == Decor::Bunting {
                paint_path(painter, path, from, to, ground);
                finished(painter, finishes, thing, time, |p| paint_bunting(p, &houses, ground, 1.0));
            } else if let Some(path) = path {
                finished(painter, finishes, path, time, |p| paint_path(p, Some(path), from, to, ground));
            } else {
                paint_path(painter, None, from, to, ground);
            }
            buddy(middle, 70.0);
            if thing.place() == Place::Sky {
                let save = VillageSave { owned: vec![thing], out: vec![thing], ..Default::default() };
                let sky = Rect::from_min_max(rect.min + vec2(14.0, 16.0), pos2(rect.right() - 14.0, rect.top() + 92.0));
                paint_sky(painter, sky, &save, None, finishes);
            }
        }
        Piece::Project(project) => {
            line();
            let size = 1.3;
            let save = VillageSave { built: vec![project], ..Default::default() };
            let scene = Scene { save: &save, finishes, playing: true, came: None, site: &Site::Unknown, burst: None };
            paint_project(painter, project, pos2(middle - 40.0, ground), size, &[glow], &scene, None);
            buddy(rect.right() - 48.0, 68.0);
        }
        Piece::Goal(goal) => {
            line();
            paint_goal(painter, goal, pos2(middle - 40.0, ground), 1.3);
            buddy(rect.right() - 48.0, 68.0);
        }
        _ => {
            line();
            buddy(middle - 50.0, 80.0);
            let place = Rect::from_center_size(pos2(middle + 50.0, ground - 66.0), Vec2::splat(120.0));
            village_art::paint_fit(painter, what, place, inks.accent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bandstand_hears_ones_own_music_and_friends_songs() {
        use crate::services::media::{Controls, Repeat, Track};
        use banada_core::{
            buddy::{Buddy, Card},
            song::Song,
        };

        let friend = |here: bool, song: bool| {
            let card = Card { name: "Moose".into(), buddy: Buddy::of("jo"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, pulse: vec![] };
            let song = song.then(|| Song { title: "One Dance".into(), artist: "Drake".into() });
            Friend { key: "jo".into(), owner: "Jo".into(), card, here, treats: false, status: None, standing: None, at_table: false, pc: None, news: None, song, jam: None, spot: vec![], crown: false, at_holdem: false, tusk: false, night_crown: false, holds: vec![], at: None }
        };
        let own = |playing: bool| {
            let mut media = Media::default();
            media.make_up(Track { title: "Night Drive".into(), artist: "The Floes".into(), art: None, playing, time: None, controls: Controls::default(), shuffle: false, repeat: Repeat::Off, volume: None });
            media
        };
        let quiet = Media::default();
        assert!(anybody_playing(&own(true), &[]));
        assert!(anybody_playing(&quiet, &[friend(true, false), friend(true, true)]));
        // Away, or here with nothing playing (a paused song isn't sent).
        assert!(!anybody_playing(&quiet, &[friend(false, true)]));
        assert!(!anybody_playing(&own(false), &[friend(true, false)]));
        assert!(!anybody_playing(&quiet, &[]));
    }

    #[test]
    fn what_crosses_the_sky_takes_its_turn() {
        assert_eq!(crossing(0.0, 240.0, 60.0, 20.0), Ok(1.0 / 3.0));
        assert_eq!(crossing(40.0, 240.0, 60.0, 20.0), Err(180.0));
        assert_eq!(crossing(220.0, 240.0, 60.0, 20.0), Ok(0.0));
    }

    #[test]
    fn the_bell_swings_for_two_seconds() {
        assert!(swing(0.2).abs() > 0.2);
        assert_eq!((swing(2.0), swing(60.0)), (0.0, 0.0));
    }

    #[test]
    fn the_sky_needs_room_only_with_something_in_it() {
        let mut save = VillageSave::default();
        assert_eq!(sky_room(&save, false), 0.0);
        (save.owned, save.out) = (vec![Decor::Paws, Decor::Flag], vec![Decor::Paws, Decor::Flag]);
        assert_eq!(sky_room(&save, false), 0.0);
        save.owned.push(Decor::Moon);
        save.out.push(Decor::Moon);
        assert_eq!((sky_room(&save, false), sky_room(&save, true)), (56.0, 36.0));
    }

    /// Ground things stay in their slot of `THING`.
    #[test]
    fn ground_things_keep_to_their_slots() {
        let extent = |d: Decor| match d {
            Decor::Flag => (24.0, 68.0),
            Decor::Spruce => (22.0, 74.0),
            Decor::SnowLantern => (14.0, 82.0),
            Decor::Stones => (26.0, 70.0),
            Decor::Chair => (20.0, 72.0),
            Decor::FishRack => (16.0, 80.0),
            _ => (12.0, 84.0),
        };
        for d in Decor::ALL.iter().filter(|d| d.place() == Place::Spot && !d.on_igloo()) {
            let ((k, middle), (from, to)) = (thing_size(*d), extent(*d));
            assert!((middle - from) * k <= THING / 2.0 && (to - middle) * k <= THING / 2.0, "{d:?}");
        }
    }
}
