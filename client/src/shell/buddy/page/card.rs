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
use eframe::egui::{self, pos2, vec2, Painter, Rect, Stroke};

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
    // The walls and the buttons are right beside it.
    act.x = act.x.clamp(-0.03 * size, 0.03 * size);
    // What it holds stays where it is; the buddy steps back for a big move.
    let (stood, full_size) = (ground, size);
    let reach = match face::reach(ui, d, pose.play) {
        _ if pose.dance.is_some() => face::Reach::Jumps(buddy3d::tall(d) + 0.25),
        face::Reach::Stands if act.angle.abs() > 0.3 || act.lift > 0.0 => face::Reach::Out,
        reach => reach,
    };
    let (ground, size) = stands.now(ui, reach);
    // A trick stays under the words above it, too.
    // On its side it is lower, and it needs that lift to clear the buttons.
    let high = buddy3d::tall(d) * act.angle.cos().max(0.0) + 0.5 * act.angle.sin().abs();
    let act = Act { lift: act.lift.min((ground.y - stands.top() - size * high).max(0.0)), ..act };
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
    // On its back it lies to one side of its feet: it keeps to the middle.
    let lies = vec2(LIES, 0.06);
    let ground = ground - lies * size * act.angle.sin().max(0.0).powi(2);
    // What it made keeps clear of the wall and the buttons, too: it lies
    // where the buddy steps back to, and stays there.
    let (behind, made) = stands.back();
    let home = match act.extra {
        Some(potter::Extra::Angel(_)) => behind - lies * made,
        Some(potter::Extra::Snowball { .. }) => behind - vec2(0.2 * made, 0.0),
        Some(potter::Extra::Block { .. }) => behind,
        _ => stood,
    };
    let made = if home == stood { size } else { made };
    let extra = |under: bool| {
        if let Some(extra) = act.extra.filter(|e| matches!(e, potter::Extra::Angel(_)) == under) {
            potter::paint(painter, extra, home, pos2(ground.x + act.x, ground.y), made, act.turned);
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
    art::paint_stage(painter, d, standing(d, pos2(ground.x + act.x, ground.y - act.lift), size), size / d.relative_size(), pose, alive(ui, d, moves));
    extra(false);
    if buddy.jams() {
        jam::paint_notes(painter, d, ground, size, moves.then_some(time));
    }
    // Asleep, the card itself draws the Zs.
    if !asleep && !back {
        prop(0.0);
    }
}
