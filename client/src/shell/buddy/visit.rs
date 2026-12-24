//! A friend's buddy by the igloo (`games::visits` keeps who and how long):
//! what the two do together, by their tempers, and how the visitor is drawn.
//! The player's own buddy never leaves home.

use std::time::{Duration, Instant};

use banada_core::buddy::Temper;
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    buddy3d,
    sprite::{Play, Pose},
};
use eframe::egui::{self, pos2, Rect, Sense};

use super::{alive, jam, standing, Act, Mood};
use crate::games::{
    save::{Igloo, IglooSave},
    visits::{self, Guest},
};
use crate::services::friends::Sent;

const MINUTE: Duration = Duration::from_secs(60);
/// A grown visitor's size: a little smaller than the one at home.
pub const SIZE: f32 = 80.0;
/// The wave button's middle, under the ground line.
pub const WAVE_DOWN: f32 = 46.0;

/// What host and visitor do together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pair {
    Nap,
    Watch,
    QuietSit,
    DoubleTrouble,
    Mischief,
    Talkers,
    Stories,
    Inspecting,
    Snowballs,
    Staring,
}

impl Pair {
    /// Picked from the two tempers, whoever is at home.
    pub fn of(a: Temper, b: Temper) -> Pair {
        use Temper::*;
        let either = |t| a == t || b == t;
        match (a, b) {
            (Sleepy, Sleepy) => Pair::Nap,
            (Gremlin, Gremlin) => Pair::DoubleTrouble,
            _ if either(Gremlin) => Pair::Mischief,
            (Sleepy, Brave) | (Brave, Sleepy) => Pair::Watch,
            _ if either(Sleepy) => Pair::QuietSit,
            (Chatty, Chatty) => Pair::Talkers,
            _ if either(Chatty) => Pair::Stories,
            (Nosy, Nosy) => Pair::Inspecting,
            _ if either(Nosy) => Pair::Snowballs,
            _ => Pair::Staring,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Pair::Nap => "Napping side by side",
            Pair::Watch => "One dozes, one keeps watch",
            Pair::QuietSit => "Having a quiet sit",
            Pair::DoubleTrouble => "Double trouble",
            Pair::Mischief => "Up to something",
            Pair::Talkers => "Both talking at once",
            Pair::Stories => "Swapping stories",
            Pair::Inspecting => "Inspecting everything",
            Pair::Snowballs => "Comparing snowballs",
            Pair::Staring => "Having a staring contest",
        }
    }

    /// What the visitor does at this time.
    fn act(self, time: f64, d: &Dressed) -> Act {
        // A move, once every `every` seconds.
        let once = |play: Play, every: f64| {
            Some((play, time % every)).filter(|(_, at)| *at < buddy3d::length(d, play))
        };
        let play = match self {
            Pair::Nap => Some((Play::Sleep, time)),
            Pair::Watch | Pair::QuietSit | Pair::Staring => None,
            Pair::DoubleTrouble | Pair::Mischief => once(Play::Happy, 5.0),
            Pair::Talkers | Pair::Stories => once(Play::Wave, 5.0),
            Pair::Inspecting | Pair::Snowballs => once(Play::Special, 8.0),
        };
        Act {
            play,
            ..Act::default()
        }
    }

    /// What they did, told afterwards.
    pub fn after(self) -> &'static str {
        match self {
            Pair::Nap => "They napped side by side",
            Pair::Watch => "One dozed while the other kept watch",
            Pair::QuietSit => "They had a quiet sit",
            Pair::DoubleTrouble => "It was double trouble",
            Pair::Mischief => "They were up to something",
            Pair::Talkers => "They both talked at once",
            Pair::Stories => "They swapped stories",
            Pair::Inspecting => "They inspected everything",
            Pair::Snowballs => "They compared snowballs",
            Pair::Staring => "They had a staring contest",
        }
    }

    fn asleep(self) -> bool {
        self == Pair::Nap
    }
}

/// The button under a visitor: whether it can be waved at, and how that went.
pub enum Wave {
    No,
    Yes(Option<Sent>),
    /// Appear Offline: a wave would give the player away.
    Hidden,
}

impl Wave {
    /// The button's words and whether it can be pressed.
    pub fn button(&self) -> Option<(&'static str, bool)> {
        match self {
            Wave::No => None,
            Wave::Hidden => Some(("Wave back", false)),
            Wave::Yes(None) => Some(("Wave back", true)),
            Wave::Yes(Some(Sent::Sending)) => Some(("Waving…", false)),
            Wave::Yes(Some(Sent::Ok)) => Some(("Waved", false)),
            Wave::Yes(Some(Sent::Failed)) => Some(("Try again", true)),
            Wave::Yes(Some(_)) => Some(("Can't wave now", false)),
        }
    }
}

/// Draw the visitor beside the buddy at home. `ground`: the line they stand
/// on, at the scene's left edge; `x`: how far along it the visitor stands;
/// `jams`: there is music; `k`: how large the scene is drawn. True when the
/// wave button was pressed.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    ui: &mut egui::Ui,
    guest: &Guest,
    crown: bool,
    host: &Dressed,
    mood: Mood,
    ground: egui::Pos2,
    x: f32,
    moves: bool,
    jams: bool,
    k: f32,
    wave: &Wave,
) -> bool {
    let dressed = Dressed {
        crown,
        ..Dressed::from_card(&guest.card)
    };
    let size = SIZE * dressed.relative_size() * k;
    // It looks at the one at home (which paces its line while installing).
    let faces_left = !matches!(mood, Mood::Installing(_) | Mood::FriendIn);
    let x = ground.x + x;
    let pair = Pair::of(host.buddy.temper, dressed.buddy.temper);
    let time = ui.input(|i| i.time);
    let moves = moves && kit::smooth::watched(ui.ctx());
    let act = match () {
        _ if !moves => Act::default(),
        _ if jams => jam::act(time, &dressed, size),
        _ => pair.act(time, &dressed),
    };
    if moves {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(act.next));
    }
    let pose = Pose {
        flip: faces_left != act.away,
        alpha: if pair.asleep() && !jams { 0.85 } else { 1.0 },
        angle: act.angle,
        scale: act.scale,
        play: act.play,
    };
    let foot = standing(&dressed, pos2(x + act.x * k, ground.y - act.lift * k), size);
    art::paint_stage(
        ui.painter(),
        &dressed,
        foot,
        SIZE * k,
        pose,
        alive(ui, &dressed, moves),
    );
    if jams {
        jam::paint_notes(
            ui.painter(),
            &dressed,
            pos2(x, ground.y),
            size,
            moves.then_some(time),
        );
    }
    let words = format!("{}'s {}", guest.who, guest.card.name);
    let caption = if jams {
        "Dancing together"
    } else {
        pair.words()
    };
    // Readable over the snow.
    let said = ui
        .painter()
        .layout_no_wrap(caption.to_owned(), kit::text(12.0), kit::pal::text());
    let pill = Rect::from_center_size(
        pos2(x - 30.0, ground.y + 20.0),
        said.size() + egui::vec2(16.0, 6.0),
    );
    ui.painter()
        .rect_filled(pill, 10.0, kit::look().surface.gamma_multiply(0.85));
    ui.painter()
        .galley(pill.min + egui::vec2(8.0, 3.0), said, kit::pal::text());
    let hit = Rect::from_min_max(
        pos2(x - size * 0.45, ground.y - size * 0.9),
        pos2(x + size * 0.45, ground.y),
    );
    ui.interact(hit, ui.scope_id().with("visitor"), Sense::hover())
        .on_hover_ui(|ui| {
            ui.label(
                egui::RichText::new(words)
                    .font(kit::text_strong(14.0))
                    .color(kit::pal::warm_white()),
            );
            ui.label(
                egui::RichText::new(format!(
                    "Visiting for about {} more",
                    kit::plural(guest.minutes_left as usize, "minute")
                ))
                .color(kit::pal::muted()),
            );
        });
    let Some((label, can)) = wave.button() else {
        return false;
    };
    let rect = Rect::from_center_size(pos2(x - 30.0, ground.y + WAVE_DOWN), egui::vec2(0.0, 30.0));
    let layout = egui::Layout::top_down(egui::Align::Center);
    // Backed like the words above it, as things in the yard may stand behind.
    // No width to start from, so that the backing is the button's own size.
    let back = egui::Frame::new()
        .fill(kit::look().surface.gamma_multiply(0.85))
        .corner_radius(kit::neon::RADIUS);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(layout), |ui| {
        back.show(ui, |ui| kit::small_button(ui, label, can)).inner
    })
    .inner
}

/// Counts the time the visitor is watched: only with the window open.
#[derive(Default)]
pub struct Watch {
    /// When last looked, and what hasn't made a full minute yet.
    seen: Option<(Instant, Duration)>,
}

impl Watch {
    /// Every frame. Returns how soon to look again, while someone is over.
    pub fn tick(&mut self, now: Instant, open: bool, igloo: &mut Igloo) -> Option<Duration> {
        if !open || !over(igloo.get()) {
            self.seen = None;
            return None;
        }
        let (last, mut spent) = self.seen.unwrap_or((now, Duration::ZERO));
        // A PC that slept wasn't watching.
        spent += now.duration_since(last).min(MINUTE);
        if spent >= MINUTE {
            spent -= MINUTE;
            igloo.update(|i| visits::stayed(i, 1));
        }
        self.seen = Some((now, spent));
        Some(MINUTE.saturating_sub(spent))
    }
}

fn over(save: &IglooSave) -> bool {
    !save.guests.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::{
        buddy::{Buddy, Card},
        visit::Visit,
    };

    #[test]
    fn every_two_tempers_have_their_moment_whoever_is_home() {
        let mut seen = std::collections::HashSet::new();
        for a in Temper::ALL {
            for b in Temper::ALL {
                assert_eq!(Pair::of(*a, *b), Pair::of(*b, *a));
                seen.insert(Pair::of(*a, *b).words());
            }
        }
        assert_eq!(seen.len(), 10);
    }

    #[test]
    fn the_hour_only_runs_while_the_window_is_open() {
        let mut igloo = Igloo::open(None, "test");
        let card = Card {
            name: "Pixel".into(),
            buddy: Buddy::of("x"),
            days: 1,
            hat: None,
            best: 0,
            extra: 0,
            feats: vec![],
            grown: None,
            night: None,
            worn: None,
            pulse: vec![],
        };
        igloo.update(|i| {
            visits::apply(
                i,
                &Visit {
                    id: "v1".into(),
                    from: "a".into(),
                    ..Visit::default()
                },
                Some(("Sam", &card)),
            )
        });
        let mut watch = Watch::default();
        let start = Instant::now();
        let left = |i: &Igloo| i.get().guests.first().map(|g| g.minutes_left);
        for s in (0..=600).step_by(30) {
            watch.tick(start + Duration::from_secs(s), true, &mut igloo);
        }
        assert_eq!(left(&igloo), Some(visits::STAY_MINUTES - 10));
        // In the tray for a day: nothing goes by.
        assert_eq!(
            watch.tick(start + Duration::from_secs(90_000), false, &mut igloo),
            None
        );
        watch.tick(start + Duration::from_secs(90_001), true, &mut igloo);
        assert_eq!(left(&igloo), Some(visits::STAY_MINUTES - 10));
        // The PC slept with the window open: a minute at most.
        watch.tick(start + Duration::from_secs(180_000), true, &mut igloo);
        assert_eq!(left(&igloo), Some(visits::STAY_MINUTES - 11));
    }
}
