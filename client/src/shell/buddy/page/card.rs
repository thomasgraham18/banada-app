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
use eframe::egui::{self, pos2, vec2, Painter, Pos2, Rect, Stroke};

use super::{
    super::shelved_page,
    super::{jam, lineup::You, potter, profile, Act, *},
    own_spot, Me,
};
use crate::shell::{Nav, Page};

/// The card's data: what friends get (`you`), dressed as the page knows it.
pub(super) fn data(
    buddy: &BuddyUi,
    me: &Me,
    settings: &Settings,
    you: Option<&You>,
) -> profile::CardData {
    let mut data = match you {
        Some(you) => {
            let friends = me.friends;
            let place = lineup::own_place(
                you,
                &me.igloo.village,
                &buddy.talk,
                (friends.crown(), friends.tusk(), friends.night_crown()),
            );
            let others = friends.others().iter().map(|f| (f.standing, f.card.best));
            let people: Vec<(Option<Standing>, u32)> =
                std::iter::once((place.standing, place.card.best))
                    .chain(others)
                    .collect();
            profile::CardData::of(&place, Some(you), &profile::best_in_group(&people, 0))
        }
        // Friends get no card at all: what this PC knows.
        None => {
            let mut data = profile::CardData::own(settings, me.igloo);
            (data.holds, data.spot) = (buddy.talk.holds.clone(), own_spot(me.igloo));
            data
        }
    };
    data.dressed = me.dressed;
    // What stands at its spot is on Home; here the card is over the page's line.
    data.spot.clear();
    // Levels show once they have thawed.
    if !me.opened.has(Page::Levels) {
        data.standing = None;
    }
    // What the card's face has no room for.
    let brought = match me.save.brought {
        1 => "1 pack or update".to_owned(),
        n => format!("{n} packs or updates"),
    };
    let slid = if shelved_page(Page::SnowRun) {
        String::new()
    } else {
        format!(
            ", {} in Snow Run",
            kit::plural(me.save.slides as usize, "slide")
        )
    };
    data.lately.push((
        format!("{brought} brought in{slid}."),
        kit::pal::text_body(),
    ));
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

/// Draw the card at `at` (units) and do what is pressed on it.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    buddy: &mut BuddyUi,
    ui: &mut egui::Ui,
    fit: Fit,
    at: Rect,
    shape: profile::Shape,
    me: &Me,
    settings: &mut SettingsStore,
    you: Option<&You>,
) -> Option<Nav> {
    let data = data(buddy, me, settings.get(), you);
    let foot = foot(me);
    let moves = buddy.moves();
    let living: &BuddyUi = buddy;
    let mut paint = |ui: &mut egui::Ui,
                     painter: &Painter,
                     ground: Pos2,
                     full: f32,
                     play: Option<(Play, f64)>| {
        live(living, ui, painter, ground, full, play, &me.dressed, moves);
    };
    let how = profile::How {
        moves,
        buddy: Some(&mut paint),
    };
    let drawn = profile::show(ui, fit, at, shape, &data, &foot, how);
    let nav = drawn.pressed.and_then(|pressed| match pressed {
        profile::Pressed::LevelUp => Some(Nav::LevelUp(1)),
        profile::Pressed::BuyMost => match &foot {
            profile::Foot::Own(own) => Some(Nav::LevelUp(own.most)),
            _ => None,
        },
        profile::Pressed::Levels => Some(Nav::Go(Page::Levels)),
        profile::Pressed::Rename => {
            buddy.open_rename(&me.save.name);
            ui.ctx().request_repaint();
            None
        }
        profile::Pressed::Send(_) | profile::Pressed::Open => None,
    });
    if buddy.renaming() {
        // A card lying down is too low for half of it to hold the wheel.
        let over = if shape == profile::Shape::Standing {
            drawn.lower
        } else {
            fit.rect(at.left(), at.top(), at.width(), at.height())
        };
        profile::rename_over(ui, over, buddy, settings);
    }
    nav
}

/// The buddy on the card, as it feels now: its moods and what they bring, its
/// habits and tricks, the jam, and the move "Say hi" asked for (`play`).
/// `ground`: where it stands; `full`: a grown one's size.
#[allow(clippy::too_many_arguments)]
fn live(
    buddy: &BuddyUi,
    ui: &mut egui::Ui,
    painter: &Painter,
    ground: Pos2,
    full: f32,
    play: Option<(Play, f64)>,
    d: &Dressed,
    moves: bool,
) {
    let size = full * d.relative_size();
    let asleep = buddy.asleep();
    if let Mood::Installing(done) = buddy.mood {
        let line = [
            ground - vec2(size * 0.45, -8.0),
            ground + vec2(size * 0.45, 8.0),
        ];
        painter.line_segment(line, Stroke::new(3.0, kit::look().track));
        let end = line[0].lerp(line[1], done.unwrap_or(0.0).clamp(0.0, 1.0));
        if end.x > line[0].x {
            kit::paint::neon_line(painter, vec![line[0], end], 3.0, kit::pal::cyan());
        }
    }
    let mut pose = Pose {
        alpha: if asleep { 0.85 } else { 1.0 },
        ..Pose::default()
    };
    let time = ui.input(|i| i.time);
    let moves = moves && kit::smooth::watched(ui.ctx());
    #[cfg(debug_assertions)]
    let moves = moves || buddy.preview_jam || buddy.preview_habit.is_some();
    let mut act = Act::default();
    if moves && buddy.jams() {
        act = jam::act(time, d, size);
        (pose.angle, pose.scale, pose.flip) = (act.angle, act.scale, act.away);
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(act.next));
    } else if moves && buddy.mood == Mood::UpToDate && !asleep {
        act = buddy.act(time, d, size);
        (pose.angle, pose.scale, pose.flip, pose.play) =
            (act.angle, act.scale, act.turned, act.play);
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(act.next));
    } else if moves {
        // It stays on the spot.
        pose.play = buddy.act(time, d, size).play;
    }
    pose.play = play.or(pose.play);
    let extra = |under: bool| {
        if let Some(extra) = act
            .extra
            .filter(|e| matches!(e, potter::Extra::Angel(_)) == under)
        {
            potter::paint(
                painter,
                extra,
                ground,
                pos2(ground.x + act.x, ground.y),
                size,
                act.turned,
            );
        }
    };
    extra(true);
    art::paint_stage(
        painter,
        d,
        standing(d, pos2(ground.x + act.x, ground.y - act.lift), size),
        full,
        pose,
        alive(ui, d, moves),
    );
    extra(false);
    if buddy.jams() {
        jam::paint_notes(painter, d, ground, size, moves.then_some(time));
    }
    paint_prop(
        painter,
        buddy.mood,
        buddy.visitor.as_ref(),
        ground,
        size,
        (size / 126.0).max(0.8),
        asleep,
    );
}
