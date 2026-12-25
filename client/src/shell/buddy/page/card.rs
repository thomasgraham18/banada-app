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

/// How far from its feet its middle is when it lies on its back, of its size.
const LIES: f32 = 0.45;

/// The buddy on the card, as it feels now: its moods and what they bring, its
/// habits and tricks, the jam, and the move "Say hi" asked for (`play`).
/// Whether `act` takes it far enough from where it stands to step back for it.
fn steps_back(act: &Act) -> bool {
    act.angle.abs() > 0.3 || act.lift > 0.0 || act.x != 0.0 || matches!(act.extra, Some(potter::Extra::Block { .. }))
}

/// Where its feet are in the middle of `act`, from `ground`: clear of the
/// walls, the words and the buttons. And its size: turned over it can be too
/// large to fit between them.
fn placed(d: &Dressed, act: &Act, stands: &face::Stands, ground: Pos2, size: f32) -> (Pos2, f32) {
    let still = act.angle == 0.0 && act.lift == 0.0 && act.x == 0.0 && act.scale == Vec2::splat(1.0);
    let outline = buddy3d::outline(d);
    // How far it is from standing upright. Leaning a little is nothing.
    let far = (act.angle / 2.0).sin().abs();
    let turned = if act.over { far / 0.35 } else { (far - 0.05) / 0.08 }.clamp(0.0, 1.0);
    let size = if turned > 0.0 {
        let fits = |angle: f32| {
            let act = Act { angle, turned: act.turned, scale: act.scale, ..Act::default() };
            let all: Vec<Pos2> = outline.iter().map(|part| part_at(d, &act, Pos2::ZERO, size, *part)).collect();
            stands.fits(Rect::from_points(&all).size())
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
    // On its back it lies to one side of its feet: it keeps to the middle.
    let down = act.angle.sin().max(0.0).powi(2);
    let foot = ground + vec2(x, -act.lift * k) - vec2(LIES, 0.06) * size * down;
    if still {
        return (foot, size);
    }
    let parts: Vec<Pos2> = outline.iter().map(|part| part_at(d, act, foot, size, *part)).collect();
    let mut by = Vec2::ZERO;
    by.x = parts.iter().map(|p| stands.off_the_wall(*p)).fold(0.0, |a: f32, b| if b.abs() > a.abs() { b } else { a });
    by.y = parts.iter().map(|p| stands.top() - p.y).fold(0.0, f32::max);
    // With some room to spare on its side, where its ears and its hat still sway.
    let spare = vec2(0.0, 0.04 * size * if act.over { turned } else { down });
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
        act = buddy.act(time, d, size);
        (pose.angle, pose.scale, pose.flip, pose.play) = (act.angle, act.scale, act.turned, act.play);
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
    // What it made keeps clear of the wall and the buttons, too: it lies
    // where the buddy steps back to, and stays there.
    let (behind, made) = stands.back();
    let home = match act.extra {
        Some(potter::Extra::Angel(_)) => behind - vec2(LIES, 0.06) * made,
        Some(potter::Extra::Snowball { .. }) => behind - vec2(0.2 * made, 0.0),
        Some(potter::Extra::Block { .. }) => behind,
        _ => stood,
    };
    let made = if home == stood { size } else { made };
    let extra = |under: bool| {
        if let Some(extra) = act.extra.filter(|e| matches!(e, potter::Extra::Angel(_)) == under) {
            potter::paint(painter, extra, home, pos2(foot.x, ground.y), made, act.turned);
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

    /// All it does by itself on the card, for the 28 at each age.
    #[test]
    fn no_habit_and_no_trick_takes_it_behind_a_button() {
        let rooms = [(vec2(600.0, 548.0), false, 172.0), (vec2(600.0, 767.0), false, 330.0), (vec2(390.0, 390.0), true, 118.0)];
        for &species in Species::ALL {
            for stage in Stage::ALL {
                let d = Dressed { stage, ..Dressed::plain(Buddy { species, ..Buddy::of("x") }) };
                let outline = buddy3d::outline(&d);
                for (size, lying, line_y) in rooms {
                    let stands = face::Stands::new(size, lying, true, line_y, &d);
                    let full = stands.rest().1;
                    let of = |(shift, pose, extra): (Vec2, Pose, Option<potter::Extra>)| Act { x: shift.x * full, lift: -shift.y * full, angle: pose.angle, scale: pose.scale, turned: pose.flip, extra, ..Act::default() };
                    type At = Box<dyn Fn(f32) -> (Vec2, Pose, Option<potter::Extra>)>;
                    let habits = (1..=9u8).map(|h| (format!("habit {h}"), Box::new(move |t| potter::at(h, t)) as At));
                    let tricks = Trick::ALL.into_iter().map(|trick| {
                        let at = move |t| {
                            let (shift, pose) = tricks::at(trick, t);
                            (shift, pose, None)
                        };
                        (format!("{trick:?}"), Box::new(at) as At)
                    });
                    for (name, at) in habits.chain(tricks) {
                        let mut before: Option<(Pos2, f32)> = None;
                        for i in 0..=60 {
                            let t = i as f32 / 60.0;
                            let act = Act { over: name == "Backflip", ..of(at(t)) };
                            let (ground, own) = if steps_back(&act) { stands.back() } else { stands.rest() };
                            let (foot, own) = placed(&d, &act, &stands, ground, own);
                            let said = format!("{species:?} {stage:?} {name} {t:.2} in {size}");
                            for part in outline.iter() {
                                let p = part_at(&d, &act, foot, own, *part);
                                assert!(stands.under(p, 0.0) < 0.5, "button: {said}: {p}");
                                assert!(stands.off_the_wall(p).abs() < 6.0, "wall: {said}: {p}");
                                assert!(stands.top() - p.y < 6.0, "words: {said}: {p}");
                            }
                            // Where its middle goes, without the step back.
                            let middle = part_at(&d, &act, foot, own, vec2(0.0, -0.45));
                            if let Some((was, large)) = before.filter(|_| i > 1 && i < 60) {
                                let (far, more) = (was.distance(middle) / own, (own - large).abs() / own);
                                assert!(far < 0.1 && more < 0.13, "a jerk: {said}: {far:.3} {more:.3}");
                            }
                            before = Some((middle, own));
                        }
                    }
                }
            }
        }
    }
}
