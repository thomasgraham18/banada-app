//! The player's card on their own page: what it says, what its buttons do and
//! how the buddy on it lives.

use std::time::Duration;

use banada_core::buddy::Standing;
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::Fit,
    sprite::{Play, Pose},
};
use eframe::egui::{self, pos2, vec2, Painter, Pos2, Rect, Stroke, Vec2};

use super::{
    super::{face, jam, lineup::You, potter, profile, Act, *},
    Me,
};
use crate::shell::{Nav, Page};

/// The card's data: what friends get (`you`), dressed as the page knows it.
pub(super) fn data(buddy: &BuddyUi, me: &Me, settings: &Settings, you: Option<&You>) -> profile::CardData {
    let mut data = match you {
        Some(you) => {
            let friends = me.friends;
            let place = lineup::own_place(you, &me.igloo.village, &buddy.talk, (friends.crown(), friends.tusk(), friends.night_crown()));
            let others = friends.others().iter().map(|f| (f.standing, f.card.best));
            let people: Vec<(Option<Standing>, u32)> = std::iter::once((place.standing, place.card.best)).chain(others).collect();
            profile::CardData::of(&place, Some(you), &profile::best_in_group(&people, 0))
        }
        // Friends get no card at all: what this PC knows.
        None => {
            let mut data = profile::CardData::own(settings, me.igloo);
            data.holds = buddy.talk.holds.clone();
            data
        }
    };
    data.dressed = me.dressed;
    data.mine = Some(profile::Mine { asleep: buddy.asleep(), said: buddy.voice.now().map(str::to_owned), ..profile::Mine::of(settings) });
    // Levels show once they have thawed.
    if !me.opened.has(Page::Levels) {
        data.standing = None;
    }
    data
}

/// Its foot: Level up and buying many, once levels are open.
pub(super) fn foot(me: &Me) -> profile::Foot {
    if me.opened.has(Page::Levels) {
        profile::Foot::Own(profile::OwnFoot::of(me.igloo, me.dressed.buddy.species))
    } else {
        profile::Foot::None
    }
}

/// Draw the card at `at` (units), standing or `lying` down, and do what is
/// pressed on it.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(buddy: &mut BuddyUi, ui: &mut egui::Ui, fit: Fit, at: Rect, lying: bool, me: &Me, settings: &mut SettingsStore, you: Option<&You>) -> Option<Nav> {
    let data = data(buddy, me, settings.get(), you);
    let foot = foot(me);
    let moves = buddy.moves();
    let living: &BuddyUi = buddy;
    let mut paint = |ui: &mut egui::Ui, painter: &Painter, stands: &face::Stands, play: Option<(Play, f64)>| {
        live(living, ui, painter, stands, play, &me.dressed, moves);
    };
    let how = profile::How { moves, closes: false, buddy: Some(&mut paint) };
    face::show(ui, fit, at, lying, &data, &foot, how).and_then(|pressed| {
        // "All about" is a tab of this page.
        if pressed == profile::Pressed::About {
            buddy.tab = super::Tab::About;
            ui.ctx().request_repaint();
            return None;
        }
        buddy.do_on_card(pressed, &foot, settings, me.owner)
    })
}

/// Room to spare over the buttons for one on its side, of its size.
const SPARE: f32 = 0.04;

/// The buddy on the card, as it feels now: its moods and what they bring, its
/// habits and tricks, the jam, and the move "Say hi" asked for (`play`).
/// Whether `act` takes it far enough from where it stands to step back for it.
fn steps_back(act: &Act) -> bool {
    act.angle.abs() > 0.3 || act.lift > 0.0 || act.x != 0.0 || matches!(act.extra, Some(potter::Extra::Block { .. }))
}

/// Where it lies in the snow, its middle, and how large it is then: between
/// the buttons in the middle of the floor.
fn in_the_snow(d: &Dressed, stands: &face::Stands) -> (Pos2, f32) {
    /// It is not flat: this much of it is seen higher than the ground it is on.
    const THICK: f32 = 0.15;
    let (ground, size) = stands.back();
    let (angle, back) = potter::LAID;
    let large = buddy3d::lying(d, angle, back).size().max(potter::ANGEL) + Vec2::splat(2.0 * SPARE);
    let room = stands.room();
    let clear = room.keys.map_or(room.walls, |(clear, _)| clear);
    let floor = stands.floor();
    let size = size.min(clear.span() / large.x).min(floor.span() / (1.0 - THICK) / large.y);
    (pos2(ground.x, floor.center().min(floor.max - large.y / 2.0 * size)), size)
}

/// Where its feet are in the middle of `act`, from `ground`: clear of the
/// walls, the words and the buttons. And its size: turned over it can be too
/// large to fit between them.
fn placed(d: &Dressed, act: &Act, stands: &face::Stands, ground: Pos2, size: f32) -> (Pos2, f32) {
    if act.lies > 0.0 {
        let (middle, small) = in_the_snow(d, stands);
        let (angle, back) = potter::LAID;
        let own = egui::lerp(size..=small, act.down());
        let to = middle - buddy3d::lying(d, angle, back).center().to_vec2() * small;
        // It comes down between the buttons once it is narrow enough for that.
        let down = act.down();
        return (pos2(egui::lerp(ground.x..=to.x, down), egui::lerp(ground.y..=to.y, down * down)), own);
    }
    let still = act.angle == 0.0 && act.lift == 0.0 && act.x == 0.0 && act.scale == Vec2::splat(1.0);
    let outline = buddy3d::outline(d);
    // How far it is from standing upright. Leaning a little is nothing.
    let far = (act.angle / 2.0).sin().abs();
    let turned = if act.over { far / 0.35 } else { (far - 0.05) / 0.08 }.clamp(0.0, 1.0);
    let size = if turned > 0.0 {
        let fits = |angle: f32| {
            let act = Act { angle, turned: act.turned, scale: act.scale, ..Act::default() };
            let all: Vec<Pos2> = outline.iter().map(|part| part_at(d, &act, Pos2::ZERO, size, *part)).collect();
            // And the room its ears and its hat sway in, below.
            stands.fits(Rect::from_points(&all).size() + vec2(0.0, SPARE * size))
        };
        // All the way round it keeps the same size.
        let fits = if act.over { (0..16).map(|i| fits(i as f32 * std::f32::consts::TAU / 16.0)).fold(1.0, f32::min) } else { fits(act.angle) };
        size * egui::lerp(1.0..=fits, turned * turned * (3.0 - 2.0 * turned))
    } else {
        size
    };
    // It goes as far as it does at its full size, but less: the walls and the
    // buttons are right beside it. Turning over, it swings around its middle.
    let k = size / stands.rest().1;
    let over = if act.over { -act.angle.sin() * 0.45 * size } else { 0.0 };
    let x = over + (act.x * k - over).clamp(-0.03 * size, 0.03 * size);
    let foot = ground + vec2(x, -act.lift * k);
    if still {
        return (foot, size);
    }
    let parts: Vec<Pos2> = outline.iter().map(|part| part_at(d, act, foot, size, *part)).collect();
    let mut by = Vec2::ZERO;
    by.x = parts.iter().map(|p| stands.off_the_wall(*p)).fold(0.0, |a: f32, b| if b.abs() > a.abs() { b } else { a });
    by.y = parts.iter().map(|p| stands.top() - p.y).fold(0.0, f32::max);
    // With some room to spare on its side, where its ears and its hat still sway.
    let spare = vec2(0.0, SPARE * size * if act.over { turned } else { 0.0 });
    by.y -= parts.iter().map(|p| stands.under(*p + by + spare, 0.05 * size)).fold(0.0, f32::max);
    (foot + by, size)
}

/// Where a part of it is on the screen, `part` from its feet in squares while
/// it stands, with its feet at `foot`: as its picture is turned.
fn part_at(d: &Dressed, act: &Act, foot: Pos2, size: f32, part: Vec2) -> Pos2 {
    let pivot = standing(d, foot, size);
    let part = vec2(if act.turned { -part.x } else { part.x }, part.y) * size + (foot - pivot);
    pivot + egui::emath::Rot2::from_angle(act.angle) * (part * act.scale)
}

/// `stands`: where, and how large.
#[allow(clippy::too_many_arguments)]
fn live(buddy: &BuddyUi, ui: &mut egui::Ui, painter: &Painter, stands: &face::Stands, play: Option<(Play, f64)>, d: &Dressed, moves: bool) {
    let (ground, size) = stands.rest();
    let asleep = buddy.asleep();
    if let Mood::Installing(done) = buddy.mood {
        let line = [ground - vec2(size * 0.45, -8.0), ground + vec2(size * 0.45, 8.0)];
        painter.line_segment(line, Stroke::new(3.0, kit::look().track));
        let end = line[0].lerp(line[1], done.unwrap_or(0.0).clamp(0.0, 1.0));
        if end.x > line[0].x {
            kit::paint::neon_line(painter, vec![line[0], end], 3.0, kit::pal::cyan());
        }
    }
    let mut pose = Pose { alpha: if asleep { 0.85 } else { 1.0 }, ..Pose::default() };
    let time = ui.input(|i| i.time);
    let moves = moves && kit::smooth::watched(ui.ctx());
    #[cfg(debug_assertions)]
    let moves = moves || buddy.preview_jam || buddy.preview_habit.is_some();
    let mut act = Act::default();
    if moves && buddy.jams() {
        act = buddy.act(time, d, size);
        (pose.play, pose.dance) = (act.play, act.dance.filter(|_| play.is_none()));
        kit::smooth::next(ui.ctx());
    } else if moves && buddy.mood == Mood::UpToDate && !asleep {
        act = buddy.act(time, d, size).on_card();
        (pose.angle, pose.lies, pose.scale, pose.flip, pose.play) = (act.angle, act.lies, act.scale, act.turned, act.play);
        ui.ctx().request_repaint_after(Duration::from_secs_f64(act.next));
    } else if moves {
        // It stays on the spot.
        pose.play = buddy.act(time, d, size).play;
    }
    pose.play = play.or(pose.play);
    // What it holds stays where it is; the buddy steps back for a big move.
    let (stood, full_size) = (ground, size);
    let reach = match face::reach(ui, d, pose.play) {
        _ if pose.dance.is_some() => face::Reach::Jumps(buddy3d::tall(d) + 0.25),
        face::Reach::Stands if steps_back(&act) => face::Reach::Out,
        reach => reach,
    };
    let (ground, size) = stands.now(ui, reach);
    // A move that takes it past the parcel or the lantern beside it: it goes
    // to the other side first, as far as the wall lets it.
    let holds = matches!(buddy.mood, Mood::Update(_) | Mood::ServerAsleep) && !asleep;
    let aside = pose.play.filter(|(play, _)| holds && *play == Play::Special).map_or(0.0, |(play, _)| {
        let kit::buddy3d::Sweep { left, right, .. } = buddy3d::sweep(d, play);
        let prop = stood.x + full_size * 0.33 - ground.x;
        let wall = ground.x - painter.clip_rect().left() - left * size - 0.02 * size;
        (right * size - prop).min(wall).max(0.0)
    });
    let aside = ui.ctx().animate_value_with_time(ui.scope_id().with("aside"), aside / size, 0.25) * size;
    let ground = ground - vec2(aside, 0.0);
    let (foot, size) = placed(d, &act, stands, ground, size);
    // Picked up by the mouse.
    let foot = foot + stands.held.0;
    pose.lifted = stands.held.1;
    (pose.room, pose.busy) = (Some(stands.room()), act.habit.is_some());
    // The ring of its aura stays on the snow.
    pose.up = (ground.y - foot.y).max(0.0);
    // What it made keeps clear of the wall and the buttons, too: it lies
    // where the buddy steps back to, and stays there.
    let (behind, made) = stands.back();
    let (home, made) = match act.extra {
        Some(potter::Extra::Angel(_)) => in_the_snow(d, stands),
        Some(potter::Extra::Snowball { .. }) => (behind - vec2(0.2 * made, 0.0), made),
        Some(potter::Extra::Block { .. }) => (behind, made),
        _ => (stood, size),
    };
    // The snow it pokes stays off the button in front of it.
    let clear = stands.room().keys.map_or(f32::MAX, |(clear, _)| clear.max) - 0.02 * size;
    let before = match act.extra {
        Some(potter::Extra::Spray(_)) => (foot.x + potter::SPRAY * size - clear).max(0.0),
        _ => 0.0,
    };
    let extra = |under: bool| {
        if let Some(extra) = act.extra.filter(|e| matches!(e, potter::Extra::Angel(_)) == under) {
            potter::paint(painter, extra, home, pos2(foot.x - before, ground.y), made, !act.turned, buddy3d::eyes(d));
        }
    };
    extra(true);
    // A parcel and the lantern stand further back in the room, clear of the
    // buttons at its front.
    let back = matches!(buddy.mood, Mood::Update(_) | Mood::ServerAsleep);
    let prop = |up: f32| paint_prop(painter, buddy.mood, buddy.visitor.as_ref(), stood - vec2(0.0, up), full_size, (full_size / 126.0).max(0.8), false);
    if back && !asleep {
        prop((full_size * 0.17).max(30.0));
    }
    banada_ui::buddy3d::paint_contact(painter, pos2(foot.x, ground.y), size, pose.up);
    art::paint_stage(painter, d, standing(d, foot, size), size / d.relative_size(), pose, alive(ui, d, moves));
    extra(false);
    if buddy.jams() {
        jam::paint_notes(painter, d, ground, size, moves.then_some(time));
    }
    // Asleep, the card itself draws the Zs.
    if !asleep && !back {
        prop(0.0);
    }
}

#[cfg(test)]
mod tests {
    use banada_core::buddy::{Buddy, Species, Stage};

    use super::*;
    use crate::shell::buddy::tricks;
    use crate::games::economy::Trick;

    /// On its card it rests looking right. It looks at what it does.
    #[test]
    fn it_faces_what_it_does() {
        for habit in 1..=9u8 {
            for i in 1..100 {
                let act = BuddyUi::habit(habit, i as f32 / 100.0 * potter::length(habit), 100.0, 1.0).on_card();
                match act.extra {
                    // The snowball: only while it rolls it out.
                    Some(potter::Extra::Snowball { .. }) => assert_eq!(act.turned, i >= 65, "{habit} at {i}"),
                    Some(potter::Extra::Block { .. } | potter::Extra::Spyglass(_) | potter::Extra::Spray(_)) => assert!(!act.turned, "{habit} at {i}: its back to it"),
                    _ => {}
                }
                // It pokes and taps leaning forward.
                if matches!(habit, 2 | 9) {
                    assert!(act.angle >= 0.0, "{habit} at {i} leans back");
                }
            }
        }
        let walk = |t: f32| BuddyUi::habit(4, t * potter::length(4), 100.0, 1.0).on_card();
        assert!(!walk(0.2).turned && walk(0.8).turned, "it walks backwards");
    }

    /// All it does by itself on the card, for the 28 at each age.
    #[test]
    fn no_habit_and_no_trick_takes_it_behind_a_button() {
        let rooms = face::ROOMS;
        for &species in Species::ALL {
            for stage in Stage::ALL {
                let d = Dressed { stage, ..Dressed::plain(Buddy { species, ..Buddy::of("x") }) };
                let outline = buddy3d::outline(&d);
                for (size, lying, line_y) in rooms {
                    let stands = face::Stands::new(size, lying, true, line_y, &d);
                    let full = stands.rest().1;
                    type At = Box<dyn Fn(f32) -> Act>;
                    let habits = (1..=9u8).map(|h| (format!("habit {h}"), Box::new(move |t: f32| BuddyUi::habit(h, t * potter::length(h) * 0.9999, full, 1.0).on_card()) as At));
                    let tricks = Trick::ALL.into_iter().map(|trick| (format!("{trick:?}"), Box::new(move |t| BuddyUi::does(trick, t, full).on_card()) as At));
                    for (name, at) in habits.chain(tricks) {
                        let mut before: Option<(Pos2, f32)> = None;
                        for i in 0..=60 {
                            let t = i as f32 / 60.0;
                            let act = at(t);
                            let (ground, own) = if steps_back(&act) { stands.back() } else { stands.rest() };
                            let (foot, own) = placed(&d, &act, &stands, ground, own);
                            let said = format!("{species:?} {stage:?} {name} {t:.2} in {size}");
                            // Lying down it is another shape: the next two tests.
                            if act.lies > 0.0 {
                                before = None;
                                continue;
                            }
                            for part in outline.iter() {
                                let p = part_at(&d, &act, foot, own, *part);
                                assert!(stands.under(p, 0.0) < 0.5, "button: {said}: {p}");
                                assert!(stands.off_the_wall(p).abs() < 1.0, "wall: {said}: {p}");
                                assert!(stands.top() - p.y < 6.0, "words: {said}: {p}");
                            }
                            // Where its middle goes, without the step back.
                            let middle = part_at(&d, &act, foot, own, vec2(0.0, -0.45));
                            if let Some((was, large)) = before.filter(|_| i > 1 && i < 60) {
                                let (far, more) = (was.distance(middle) / own, (own - large).abs() / own);
                                assert!(far < 0.12 && more < 0.13, "a jerk: {said}: {far:.3} {more:.3}");
                            }
                            before = Some((middle, own));
                        }
                    }
                }
            }
        }
    }

    /// In the snow it lies on the floor, in front of the wall, and on top of
    /// the angel it makes.
    #[test]
    fn it_lies_on_the_floor_on_its_own_angel() {
        for &species in Species::ALL {
            for stage in Stage::ALL {
                let d = Dressed { stage, ..Dressed::plain(Buddy { species, ..Buddy::of("x") }) };
                for (size, lying, line_y) in face::ROOMS {
                    let stands = face::Stands::new(size, lying, true, line_y, &d);
                    let act = BuddyUi::habit(8, potter::length(8) * 0.5, 100.0, 1.0).on_card();
                    let (ground, own) = stands.back();
                    let (foot, own) = placed(&d, &act, &stands, ground, own);
                    let body = buddy3d::lying(&d, act.angle, act.lies);
                    let body = Rect::from_min_max(foot + body.min.to_vec2() * own, foot + body.max.to_vec2() * own);
                    let (snow, made) = in_the_snow(&d, &stands);
                    let said = format!("{species:?} {stage:?} in {size}: {body} on {snow}, {made}");
                    // The wall ends and the floor begins there (`room::big`).
                    let wall = super::super::room::WALL * size.y;
                    assert!(body.bottom() < size.y - 8.0 && body.center().y > wall, "in the air: {said}");
                    let (clear, _) = stands.room().keys.unwrap();
                    let angel = egui::Rangef::point(snow.x).expand(potter::ANGEL.x / 2.0 * made);
                    assert!(clear.min + 2.0 < angel.min && angel.max < clear.max - 2.0, "its angel is behind a button: {said}");
                    assert!((body.center() - snow).length() < 0.06 * own && made == own, "beside its angel: {said}");
                }
            }
        }
    }

    /// The tail and the ears swing on after every step and trick, further than
    /// any still picture shows. Nothing of it is ever cut off at the edge.
    #[test]
    fn nothing_that_swings_is_cut_off_at_the_edge() {
        use banada_ui::buddy::Hat;
        const FPS: f64 = 30.0;
        // What it does one after another, each for so many seconds, standing in between.
        type Does = Box<dyn Fn(f64, f32) -> Act>;
        let acts = || {
            let habits = (1..=9u8).map(|h| (format!("habit {h}"), f64::from(potter::length(h)), Box::new(move |t: f64, size| BuddyUi::habit(h, t as f32, size, 1.0).on_card()) as Does));
            let tricks = Trick::ALL.into_iter().map(|trick| (format!("{trick:?}"), f64::from(tricks::LENGTH), Box::new(move |t: f64, size| BuddyUi::does(trick, t as f32 / tricks::LENGTH, size).on_card()) as Does));
            let plays = [Play::Special, Play::Happy, Play::Wave].map(|play| (format!("{play:?}"), 1.2, Box::new(move |t, _| Act { play: Some((play, t)), ..Act::default() }) as Does));
            habits.chain(tricks).chain(plays).collect::<Vec<_>>()
        };
        let one = |species: Species| {
            let acts = acts();
            for (stage, hat) in [(Stage::Grown, Some(Hat::Toque)), (Stage::Elder, None)] {
                let d = Dressed { stage, hat, ..Dressed::plain(Buddy { species, ..Buddy::of("test") }) };
                for (size, lying, line_y) in face::ROOMS {
                    let stands = face::Stands::new(size, lying, true, line_y, &d);
                    let ctx = egui::Context::default();
                    let (mut time, mut before) = (10.0, None::<(Pos2, bool)>);
                    for (name, long, at) in &acts {
                        for frame in 0..((long + 1.0) * FPS) as u32 {
                            let t = f64::from(frame) / FPS;
                            time += 1.0 / FPS;
                            let act = if t < *long { at(t, stands.rest().1) } else { Act::default() };
                            let mut now = None;
                            let input = egui::RawInput { time: Some(time), ..Default::default() };
                            let mut drawn = ctx.run_ui(input, |ui| {
                                let reach = match face::reach(ui, &d, act.play) {
                                    face::Reach::Stands if steps_back(&act) => face::Reach::Out,
                                    reach => reach,
                                };
                                let (ground, own) = stands.now(ui, reach);
                                let (foot, own) = placed(&d, &act, &stands, ground, own);
                                let pose = Pose { angle: act.angle, lies: act.lies, scale: act.scale, flip: act.turned, play: act.play.or(Some((Play::Idle, time))), room: Some(stands.room()), busy: act.habit.is_some(), ..Pose::default() };
                                now = buddy3d::points_now(ui.ctx(), ui.layer_id(), &d, art::square(standing(&d, foot, own), own), pose);
                            });
                            drawn.textures_delta.clear();
                            let (points, border, by) = now.unwrap();
                            let (left, right) = points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x - border), b.max(p.x + border)));
                            let said = format!("{species:?} {stage:?} {name} at {t:.2} in {size}: {left:.1} {right:.1}, by {by:.1}");
                            // The picture ends 3 units from the room's sides.
                            assert!(left >= 3.0 && right <= size.x - 3.0, "cut off: {said}");
                            let (clear, key) = stands.room().keys.unwrap();
                            let deep = points.iter().filter(|p| p.x < clear.min || p.x > clear.max).map(|p| p.y - key).fold(0.0, f32::max);
                            assert!(deep < 0.5, "{deep:.1} behind a button: {said}");
                            // Turning round it is the other way round at once.
                            let at = (Pos2::ZERO + by, act.turned);
                            let quick = before.replace(at).filter(|b| b.1 == at.1).map_or(0.0, |b| at.0.distance(b.0));
                            assert!(quick < 40.0, "a jerk: {quick:.0} {said}");
                        }
                    }
                }
            }
        };
        std::thread::scope(|s| {
            for some in Species::ALL.chunks(7) {
                s.spawn(move || some.iter().copied().for_each(one));
            }
        });
    }
}
