//! Ellie Mae on Home, the keeper of Banada. In the evening and at night she
//! walks her rounds by the lanterns; by day she sleeps. A click rolls her over
//! for a belly rub and she says one of her lines. Never a pop-up.

use banada_ui::tip::Tip as _;
use std::time::{Duration, Instant};

use banada_ui::{igloo_art, smooth};
use eframe::egui::{self, pos2, vec2, CursorIcon, Pos2, Rect, Sense};

use super::story::keeper::SAYS;
use crate::services::voices;

/// Points to a unit of her model, in a full-sized scene.
const SCALE: f32 = 3.6;
/// Where her rounds begin and end, across the scene.
const FROM: f32 = 40.0;
const TO: f32 = 95.0;
/// One way, and the look around at its end.
const WALK: f64 = 6.0;
const LOOK: f64 = 6.0;
/// The belly-rub roll, and how long her words stay.
const ROLL: f64 = 3.0;
const SPEAKS: Duration = Duration::from_secs(8);

#[derive(Default)]
pub struct Keeper {
    /// When she was last clicked, and where she was then.
    rubbed: Option<(Instant, f32, bool)>,
    /// The line she says next.
    next: usize,
    /// Where she was last drawn.
    seen: Option<Rect>,
}

/// What she is saying, and the top of her head.
pub struct Words {
    pub line: &'static str,
    pub head: Pos2,
}

/// Evening and night are when she does her rounds.
fn on_duty(hour: u16) -> bool {
    !(7..18).contains(&hour)
}

/// Where she is at `time` on her rounds: how far across, what she does, how
/// long she has done it, and whether she heads left.
fn rounds(time: f64) -> (f32, &'static str, f64, bool) {
    let leg = WALK + LOOK;
    let into = time.rem_euclid(2.0 * leg);
    let back = into >= leg;
    let into = into % leg;
    let (from, to) = if back { (TO, FROM) } else { (FROM, TO) };
    if into < WALK {
        (from + (to - from) * (into / WALK) as f32, "walk", into, back)
    } else {
        (to, "idle", into - WALK, back)
    }
}

impl Keeper {
    pub fn seen(&self) -> Option<Rect> {
        self.seen
    }

    /// Draw her on the ground of Home's scene, `left` its left edge and `k`
    /// its size; `aside` moves her past whoever lives there.
    pub fn show(&mut self, ui: &mut egui::Ui, left: f32, ground: f32, k: f32, aside: f32, moves: bool) -> Option<Words> {
        let moving = moves && smooth::watched(ui.ctx());
        let time = if moving { ui.input(|i| i.time) } else { 0.0 };
        let (mut x, mut clip, mut t, mut heads_left) = if on_duty(crate::services::local_hour()) {
            rounds(time)
        } else {
            (FROM, "sleep", time, false)
        };
        if !moving {
            (x, t) = (FROM, 0.0);
            if clip == "walk" {
                clip = "idle";
            }
        }
        let rub = self.rubbed.filter(|(at, ..)| at.elapsed() < SPEAKS);
        if let Some((at, where_, turned)) = rub {
            (x, heads_left) = (where_, turned);
            let since = at.elapsed().as_secs_f64();
            if since < ROLL && moves {
                (clip, t) = ("special", since);
            } else {
                (clip, t) = ("idle", time);
            }
        }
        let scale = SCALE * k;
        let foot = pos2(left + (x + aside) * k, ground);
        // She hops while she is the one speaking; her box stands still.
        let now = ui.input(|i| i.time);
        let hop = if moving && voices::speaking(voices::ELLIE, now) { voices::hop(now) * k } else { 0.0 };
        igloo_art::paint_keeper(ui.painter(), clip, t, moving, foot - vec2(0.0, hop), scale, !heads_left);
        if moving {
            smooth::next(ui.ctx());
        }
        let hit = Rect::from_min_max(foot - vec2(11.0, 20.0) * scale, foot + vec2(11.0 * scale, 4.0));
        self.seen = Some(hit);
        let response = ui.interact(hit, ui.scope_id().with("keeper"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Ellie Mae"));
        if response.clicked() {
            self.rubbed = Some((Instant::now(), x, heads_left));
            voices::belly_rub(ui.input(|i| i.time));
            self.next = (self.next + 1) % SAYS.len();
            ui.ctx().request_repaint();
        }
        response.tip("Ellie Mae, keeper of Banada");
        let speaking = self.rubbed.filter(|(at, ..)| at.elapsed() < SPEAKS)?;
        ui.ctx().request_repaint_after(SPEAKS.saturating_sub(speaking.0.elapsed()));
        // Her first words are the first line.
        let line = SAYS[(self.next + SAYS.len() - 1) % SAYS.len()];
        Some(Words { line, head: foot - vec2(0.0, 24.0 * scale) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn she_walks_there_and_back_in_the_evening_and_at_night() {
        assert!(on_duty(18) && on_duty(23) && on_duty(0) && on_duty(6));
        assert!(!on_duty(7) && !on_duty(12) && !on_duty(17));
        for step in 0..1000 {
            let (x, ..) = rounds(f64::from(step) * 0.1);
            assert!((FROM..=TO).contains(&x));
        }
        assert_eq!(rounds(0.0).1, "walk");
        assert_eq!(rounds(WALK + 1.0), (TO, "idle", 1.0, false));
        assert!(rounds(WALK + LOOK + 1.0).3, "on the way back she heads left");
    }

    #[test]
    fn her_lines_fit_a_bubble() {
        assert!(SAYS.iter().all(|l| l.chars().count() <= 88));
    }
}
