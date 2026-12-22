//! A picker wheel, like the ones on old iPhones: names on a drum that turns
//! under the mouse wheel, a drag (it keeps rolling when let go), a click on
//! another name, the arrow keys, or a typed first letter. It has no end: the
//! last name is followed by the first. It always comes to rest on a name.

use eframe::egui::{
    emath::TSTransform, epaint::TextShape, pos2, vec2, Color32, CursorIcon, Event, EventFilter, Key, MouseWheelUnit,
    Response, Sense, Ui, WidgetInfo, Role,
};

use crate::{fonts::text_medium, paint, tokens::*};

/// Height of the row in the middle, and the angle between two rows on the drum.
const ROW: f32 = 34.0;
const ANGLE: f32 = 0.36;
/// How quickly it reaches where it is going (per second), and how long a
/// scroll may pause between two names before it settles on one.
const EASE: f64 = 7.0;
const SETTLE: f64 = 0.12;
/// It never rolls past more names than this in one go: a far one is brought closer.
const FAR: f64 = 24.0;

pub struct Wheel {
    names: Vec<String>,
    /// The name in the middle and the one it is rolling to, counted on
    /// without wrapping. In between two names while it moves.
    at: f64,
    aim: f64,
    /// When it was last scrolled (egui time).
    scrolled: f64,
}

impl Wheel {
    /// `names` must not be empty. Starts on `start`, or on the first one.
    pub fn new(names: Vec<String>, start: &str) -> Self {
        assert!(!names.is_empty(), "a wheel needs names");
        let at = names.iter().position(|n| n == start).unwrap_or(0) as f64;
        Wheel { names, at, aim: at, scrolled: 0.0 }
    }

    /// The name it is on, or rolling to.
    pub fn chosen(&self) -> &str {
        self.name(self.aim.round() as i64)
    }

    fn name(&self, i: i64) -> &str {
        &self.names[i.rem_euclid(self.names.len() as i64) as usize]
    }

    /// Roll on by this many names.
    pub fn roll(&mut self, by: i64) {
        self.aim = self.aim.round() + by as f64;
    }

    /// Roll on to the next name that starts with `letter`, if there is one.
    fn roll_to(&mut self, letter: char) {
        let from = self.aim.round() as i64;
        let starts = |i: &i64| self.name(from + i).chars().next().is_some_and(|c| c.to_lowercase().eq(letter.to_lowercase()));
        if let Some(by) = (1..=self.names.len() as i64).find(starts) {
            self.roll(by);
        }
    }

    /// Draw it, `rows` names high (an odd number). `moves`: Windows wants animations.
    pub fn show(&mut self, ui: &mut Ui, width: f32, rows: usize, moves: bool) -> Response {
        let radius = ROW / ANGLE;
        let half = radius * (rows as f32 / 2.0 * ANGLE).sin();
        let (rect, response) = ui.allocate_exact_size(vec2(width, half * 2.0), Sense::click_and_drag());
        self.turn(ui, &response, moves);

        let lit = ui.ctx().animate_bool_with_time(response.id.with("lit"), response.hovered() || response.has_focus(), 0.12);
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect.expand(6.0)));
        paint::neon_rect(&painter, rect, 1.0, accent().gamma_multiply(0.35 + 0.35 * lit), 0.4 * lit);
        for y in [-0.5, 0.5] {
            let y = rect.center().y + y * ROW;
            let line = vec![pos2(rect.left() + 14.0, y), pos2(rect.right() - 14.0, y)];
            paint::neon_line(&painter, line, 1.0, accent().gamma_multiply(0.7));
        }
        let painter = painter.with_clip_rect(painter.clip_rect().intersect(rect.shrink(1.0)));
        let reach = rows as f32 / 2.0;
        let first = (self.at - f64::from(reach)).floor() as i64;
        for i in first..=first + rows as i64 + 1 {
            let away = (i as f64 - self.at) as f32;
            if away.abs() > reach + 0.5 {
                continue;
            }
            // Turned away from us: closer together, smaller and dimmer.
            let angle = away * ANGLE;
            let middle = (1.0 - away.abs()).clamp(0.0, 1.0);
            let alpha = 1.0 - 0.8 * (away.abs() / reach).min(1.0);
            let color = crate::pal::muted().lerp_to_gamma(crate::pal::warm_white(), middle).gamma_multiply(alpha);
            let galley = painter.layout_no_wrap(self.name(i).to_owned(), text_medium(21.0), Color32::PLACEHOLDER);
            // Scaled as a picture: laying the text out in every size on the
            // way would fill the font texture.
            let scale = 0.8 * angle.cos() + 0.2 * middle;
            let centre = rect.center() + vec2(0.0, radius * angle.sin());
            let corner = centre - galley.size() * scale / 2.0;
            let mut shape = TextShape::new(pos2(0.0, 0.0), galley, color);
            shape.transform(TSTransform::new(corner.to_vec2(), scale));
            painter.add(shape);
        }
        response.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, self.chosen()));
        response.on_hover_cursor(CursorIcon::ResizeVertical)
    }

    /// What the mouse and keys ask for, then one step closer to it.
    fn turn(&mut self, ui: &mut Ui, response: &Response, moves: bool) {
        let (time, dt) = ui.input(|i| (i.time, f64::from(i.stable_dt.min(0.05))));
        let row = f64::from(ROW);
        if response.dragged() {
            self.at -= f64::from(response.drag_delta().y) / row;
            self.aim = self.at;
        }
        if response.drag_stopped() && moves {
            // Eased, it starts out as fast as the hand let go.
            let speed = -f64::from(ui.input(|i| i.pointer.velocity().y)) / row;
            self.aim += (speed / EASE).clamp(-FAR, FAR);
        }
        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        if let (true, Some(p)) = (response.clicked(), response.interact_pointer_pos()) {
            let up = ((p.y - response.rect.center().y) * ANGLE / ROW).clamp(-1.0, 1.0);
            self.aim = (self.at + f64::from(up.asin() / ANGLE)).round();
        }
        if response.contains_pointer() {
            let scrolled: f64 = ui.input_mut(|i| {
                // Not the page underneath as well.
                i.smooth_scroll_delta.y = 0.0;
                let rows = |e: &Event| match e {
                    Event::MouseWheel { unit: MouseWheelUnit::Point, delta, .. } => f64::from(delta.y) / row,
                    Event::MouseWheel { delta, .. } => f64::from(delta.y),
                    _ => 0.0,
                };
                i.events.iter().map(rows).sum()
            });
            if scrolled != 0.0 {
                self.aim -= scrolled;
                self.scrolled = time;
            }
        }
        if response.has_focus() {
            let arrows = EventFilter { vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(response.id, arrows));
            let events = ui.input(|i| i.events.clone());
            for event in events {
                match event {
                    Event::Key { key: Key::ArrowDown, pressed: true, .. } => self.roll(1),
                    Event::Key { key: Key::ArrowUp, pressed: true, .. } => self.roll(-1),
                    Event::Key { key: Key::PageDown, pressed: true, .. } => self.roll(5),
                    Event::Key { key: Key::PageUp, pressed: true, .. } => self.roll(-5),
                    Event::Text(typed) => {
                        if let Some(letter) = typed.chars().next().filter(|c| c.is_alphabetic()) {
                            self.roll_to(letter);
                        }
                    }
                    _ => {}
                }
            }
        }

        if response.dragged() {
            return;
        }
        let paused = time - self.scrolled;
        if paused >= SETTLE {
            self.aim = self.aim.round();
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(SETTLE - paused));
        }
        self.at = self.at.clamp(self.aim - FAR, self.aim + FAR);
        let left = self.aim - self.at;
        if !moves || left.abs() < 0.003 {
            self.at = self.aim;
        } else {
            self.at += left * (1.0 - (-dt * EASE).exp());
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, Modifiers, MouseWheelSource, PointerButton, Pos2, RawInput, Rect, TouchPhase};

    /// A wheel in a window 300 x 400, and a clock.
    struct Rig {
        ctx: egui::Context,
        wheel: Wheel,
        time: f64,
        rect: Rect,
    }

    impl Rig {
        fn new() -> Self {
            let ctx = egui::Context::default();
            crate::setup(&ctx);
            let wheel = Wheel::new(["Biscuit", "Mochi", "Noodle", "Waffles"].map(String::from).to_vec(), "Mochi");
            let mut rig = Rig { ctx, wheel, time: 0.0, rect: Rect::NOTHING };
            rig.frame(vec![]);
            rig.frame(vec![]);
            rig
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 1.0 / 60.0;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 400.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let (wheel, rect) = (&mut self.wheel, &mut self.rect);
            self.ctx.run_ui(input, |ui| *rect = wheel.show(ui, 200.0, 5, true).rect).textures_delta.clear();
        }

        /// Let it come to rest; it must do so on a name.
        fn rest(&mut self) -> String {
            for _ in 0..240 {
                self.frame(vec![]);
            }
            assert_eq!(self.wheel.at, self.wheel.aim);
            assert_eq!(self.wheel.at.fract(), 0.0);
            self.wheel.chosen().to_owned()
        }

        fn scroll(&mut self, unit: MouseWheelUnit, y: f32) {
            let at = Event::PointerMoved(self.rect.center());
            let wheel = Event::MouseWheel {
                unit,
                delta: vec2(0.0, y),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![at]);
            self.frame(vec![wheel]);
        }

        fn button(&mut self, pos: Pos2, pressed: bool) {
            let button = Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![Event::PointerMoved(pos), button]);
        }
    }

    #[test]
    fn a_notch_is_a_name_and_it_goes_round() {
        let mut rig = Rig::new();
        rig.scroll(MouseWheelUnit::Line, -1.0);
        // It rolls there rather than jumping.
        assert!(rig.wheel.at > 1.0 && rig.wheel.at < 1.9, "{}", rig.wheel.at);
        assert_eq!(rig.rest(), "Noodle");
        rig.scroll(MouseWheelUnit::Line, -2.0);
        assert_eq!(rig.rest(), "Biscuit");
        rig.scroll(MouseWheelUnit::Line, 1.0);
        assert_eq!(rig.rest(), "Waffles");
    }

    #[test]
    fn a_trackpad_may_stop_between_names_but_the_wheel_does_not() {
        let mut rig = Rig::new();
        rig.scroll(MouseWheelUnit::Point, -ROW * 0.7);
        assert_eq!(rig.rest(), "Noodle");
    }

    #[test]
    fn dragging_and_clicking_turn_it() {
        let mut rig = Rig::new();
        let middle = rig.rect.center();
        rig.button(middle, true);
        for step in 1..=10 {
            rig.frame(vec![Event::PointerMoved(middle - vec2(0.0, step as f32 * ROW / 10.0))]);
        }
        // (egui lets the first bit pass, until it is sure this isn't a click.)
        assert!((rig.wheel.at - 2.0).abs() < 0.15, "{}", rig.wheel.at);
        // Held still first, so it isn't thrown.
        for _ in 0..30 {
            rig.frame(vec![]);
        }
        rig.button(middle - vec2(0.0, ROW), false);
        assert_eq!(rig.rest(), "Noodle");
        // The name under the middle one.
        rig.button(middle + vec2(0.0, ROW), true);
        rig.button(middle + vec2(0.0, ROW), false);
        assert_eq!(rig.rest(), "Waffles");
        // The click gave it the keyboard.
        rig.frame(vec![Event::Text("m".into())]);
        assert_eq!(rig.rest(), "Mochi");
        let up = Event::Key { key: Key::ArrowUp, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        rig.frame(vec![up]);
        assert_eq!(rig.rest(), "Biscuit");
    }

    #[test]
    fn a_throw_rolls_on() {
        let mut rig = Rig::new();
        let middle = rig.rect.center();
        rig.button(middle, true);
        for step in 1..=6 {
            rig.frame(vec![Event::PointerMoved(middle - vec2(0.0, step as f32 * 10.0))]);
        }
        rig.button(middle - vec2(0.0, 60.0), false);
        let let_go = rig.wheel.at;
        rig.rest();
        assert!(rig.wheel.at > let_go + 1.0, "{let_go} to {}", rig.wheel.at);
    }
}
