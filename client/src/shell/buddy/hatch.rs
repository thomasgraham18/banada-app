//! The drop: the first time Banada opens, a block of ice waits at the door.
//! Three taps crack it, the buddy steps out, and the player names it. Once.

use banada_core::{buddy::Buddy, identity::clean_name};
use banada_ui::{
    self as kit,
    buddy::{self as art, glow_color, Dressed},
    space, text,
    sprite::Pose,
};
use eframe::egui::{self, pos2, vec2, Align, CursorIcon, Key, Layout, Rect, RichText, Sense, Stroke, Vec2};

use super::{lines, NAME_CHARS};
use crate::services::settings::Settings;

/// Taps it takes to get through the ice.
const TAPS: u8 = 3;
/// Seconds the wobble after a tap, and the stepping out, take.
const WOBBLE: f64 = 0.35;
const STEP_OUT: f64 = 0.6;
/// The column with the three steps.
const STEPS_WIDTH: f32 = 420.0;

#[derive(Default)]
pub struct Hatch {
    taps: u8,
    /// When the last tap was (egui time).
    tapped: f64,
    /// The name in the field; `None` until it is out.
    name: Option<String>,
}

impl Hatch {
    pub fn out(&self) -> bool {
        self.taps >= TAPS
    }

    /// 1 to 3, as on the board.
    fn step(&self) -> usize {
        match self.taps {
            0 => 1,
            1..TAPS => 2,
            _ => 3,
        }
    }

    #[cfg(debug_assertions)]
    pub fn skip_to(&mut self, step: &str) {
        self.taps = match step {
            "out" => TAPS,
            "cracked" => 2,
            _ => 0,
        };
        // Long enough ago that nothing is still moving.
        self.tapped = -10.0;
    }

    /// Draw it. Returns the name once "Keep" is pressed.
    pub fn show(&mut self, ui: &mut egui::Ui, settings: &Settings, moves: bool) -> Option<String> {
        let dressed = Dressed::plain(super::of(settings).buddy);
        // The steps are company for a wide window; a narrow one does without.
        if ui.available_width() >= 1040.0 {
            egui::Panel::left("buddy-steps")
                .exact_size(STEPS_WIDTH)
                .resizable(false)
                .frame(egui::Frame::new().fill(kit::look().ground).inner_margin(egui::Margin { left: 40, right: 40, top: 24, bottom: 0 }))
                .show(ui, |ui| self.steps(ui, &dressed));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(kit::look().ground))
            .show(ui, |ui| {
                let room = ui.available_height();
                kit::page_scroll(ui, |ui| ui.vertical_centered(|ui| self.stage(ui, settings, &dressed, room, moves)).inner)
            })
            .inner
    }

    /// The left column: what happens, step by step.
    fn steps(&self, ui: &mut egui::Ui, dressed: &Dressed) {
        kit::eyebrow(ui, "First run · the drop");
        ui.add_space(space::XS);
        ui.label(RichText::new("It happens once, the first time Banada opens.").color(kit::MUTED));
        ui.add_space(space::M);
        let steps = [
            ("A parcel at the door", "A block of ice is waiting."),
            ("Tap to crack it", "Three taps. It glows warmer each time."),
            ("Out it comes", "Your buddy steps out and looks around."),
        ];
        for (i, (title, body)) in steps.into_iter().enumerate() {
            let now = self.step() == i + 1;
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 132.0), Sense::hover());
            let painter = ui.painter();
            let picture = Rect::from_min_size(pos2(row.left(), row.center().y - 48.0), Vec2::splat(96.0));
            match i {
                0 => art::paint_ice(painter, picture, 0, Pose::default()),
                1 => art::paint_ice(painter, picture, 2, Pose::default()),
                // Not given away before it is out.
                _ if self.out() => art::paint_buddy(painter, dressed, picture.center_bottom(), 96.0, Pose::default(), 0.0),
                _ => {
                    painter.text(picture.center(), egui::Align2::CENTER_CENTER, "?", kit::mono(40.0), kit::MUTED.gamma_multiply(0.6));
                }
            }
            let words = Rect::from_min_max(pos2(picture.right() + 18.0, row.top() + 34.0), row.right_bottom());
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(words).layout(Layout::top_down(Align::Min)));
            ui.spacing_mut().item_spacing.y = 6.0;
            kit::mono_label(&mut ui, &format!("{:02} · {title}", i + 1), 12.0, if now { kit::MINT } else { kit::MUTED }, 0.12);
            ui.label(RichText::new(body).font(text(14.0)).color(kit::TEXT));
            ui.painter().hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, kit::look().line));
        }
    }

    /// The middle: the ice, then the buddy with its tags and its name.
    fn stage(&mut self, ui: &mut egui::Ui, settings: &Settings, dressed: &Dressed, room: f32, moves: bool) -> Option<String> {
        let time = ui.input(|i| i.time);
        let since = time - self.tapped;
        let b = &dressed.buddy;
        kit::eyebrow(ui, &format!("Welcome · step {} of 3", self.step()));
        ui.add_space(space::S);
        let title = match self.step() {
            1 => "A parcel at the door",
            2 => "Tap to crack it",
            _ => "Somebody followed you in",
        };
        kit::script_title(ui, title, 54.0);
        ui.add_space(space::S);

        // 300 on the board; smaller so everything fits a small window.
        let side = (room - 390.0).clamp(170.0, 300.0);
        let k = side / 300.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), if self.out() { Sense::hover() } else { Sense::click() });
        if !self.out() {
            let shake = if moves && self.taps > 0 && since < WOBBLE {
                ui.ctx().request_repaint();
                let t = (since / WOBBLE) as f32;
                (t * 25.0).sin() * 0.09 * (1.0 - t)
            } else {
                0.0
            };
            let block = Rect::from_center_size(rect.center(), Vec2::splat(190.0 * k));
            art::paint_rays(ui.painter(), rect, kit::AMBER, f32::from(self.taps) * 0.33);
            art::paint_ice(ui.painter(), block, self.taps, Pose { angle: shake, ..Pose::default() });
            let key = ui.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() || key {
                self.taps += 1;
                self.tapped = time;
                ui.ctx().request_repaint();
            }
            ui.add_space(space::M);
            let line = match TAPS.saturating_sub(self.taps) {
                TAPS => "Something's inside. Tap the ice.",
                2 => "It's getting warmer. Two more.",
                _ => "One more.",
            };
            ui.label(RichText::new(line).font(text(16.0)).color(kit::TEXT));
            return None;
        }

        // Out it comes: it grows to its size with a small bounce.
        let t = if moves { (since / STEP_OUT).clamp(0.0, 1.0) as f32 } else { 1.0 };
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        let grow = 1.0 - (1.0 - t).powi(3) * (1.0 + 2.0 * t);
        art::paint_rays(ui.painter(), rect, glow_color(b.glow), t);
        let foot = rect.center() + vec2(0.0, 95.0 * k);
        let pose = Pose { scale: Vec2::splat(grow.max(0.05)), alpha: t.max(0.2), ..Pose::default() };
        let shimmer = if b.aurora && moves {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
            ((time * 0.9).sin() * 0.5 + 0.5) as f32
        } else {
            0.0
        };
        art::paint_buddy(ui.painter(), dressed, foot, 190.0 * k, pose, shimmer);

        ui.add_space(space::S);
        let mut tags = vec![
            (b.species.label().to_owned(), kit::CYAN),
            (format!("{} glow", b.glow.label()), glow_color(b.glow)),
            (b.temper.label().to_owned(), kit::AMBER),
        ];
        if b.aurora {
            tags.push(("Aurora".to_owned(), kit::MINT));
        }
        centred_row(ui, "buddy-tags", |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (label, color) in &tags {
                kit::tag(ui, label, *color);
            }
        });
        ui.add_space(space::S);
        ui.label(RichText::new(lines::first_impression(b)).font(text(16.0)).color(kit::TEXT));
        ui.add_space(space::M);

        let first_look = self.name.is_none();
        let name = self.name.get_or_insert_with(|| match &settings.account {
            Some(me) if !me.suggested_name.is_empty() => me.suggested_name.clone(),
            _ => Buddy::suggested_name(&settings.install_id).to_owned(),
        });
        let mut kept = false;
        centred_row(ui, "buddy-name", |ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            ui.vertical(|ui| {
                ui.set_width(270.0);
                kit::mono_label(ui, "Name your buddy", 11.0, kit::MUTED, 0.2);
                let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
                    let edit = egui::TextEdit::singleline(name)
                        .frame(egui::Frame::NONE)
                        .font(kit::text_medium(16.0))
                        .text_color(kit::WARM_WHITE)
                        .char_limit(NAME_CHARS)
                        .desired_width(f32::INFINITY);
                    ui.add(edit)
                });
                kit::paint::neon_rect(ui.painter(), frame.response.rect, 1.0, kit::accent().gamma_multiply(0.5), 0.6);
                if first_look {
                    frame.inner.request_focus();
                }
                // Not right away: somebody tapping the ice with Enter would name it unseen.
                kept |= since > STEP_OUT * 2.0 && ui.input(|i| i.key_pressed(Key::Enter));
            });
            ui.vertical(|ui| {
                // Level with the field, below its label.
                ui.add_space(22.0);
                let label = clean_name(name).map_or("Keep it →".to_owned(), |n| format!("Keep {n} →"));
                kept |= kit::primary_button(ui, &label, clean_name(name).is_some());
            });
        });
        let named = clean_name(name);
        ui.add_space(space::S);
        kit::mono_label(ui, "No swaps. This one picked you.", 11.0, kit::MUTED, 0.2);
        kept.then_some(named).flatten()
    }
}

/// A row in the middle of the page. Its width is only known once drawn, so
/// the one from the last frame places it.
fn centred_row(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    let id = ui.scope_id().with(id);
    let width: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let full = ui.available_width();
    let drawn = ui
        .allocate_ui_with_layout(vec2(full, 0.0), Layout::left_to_right(Align::Min), |ui| {
            ui.add_space(((full - width) / 2.0).max(0.0));
            let row = ui.horizontal(|ui| add(ui));
            row.response.rect.width()
        })
        .inner;
    if (drawn - width).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, drawn));
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole first meeting with only the keyboard, without a window.
    #[test]
    fn it_can_be_met_and_named() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let settings = Settings { install_id: "0123456789abcdef0123456789abcdef".into(), ..Settings::default() };
        let mut hatch = Hatch::default();
        let mut time = 0.0;
        let mut frame = |hatch: &mut Hatch, events: Vec<egui::Event>| {
            time += 0.5;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Default::default(), vec2(1280.0, 764.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut kept = None;
            ctx.run_ui(input, |ui| kept = hatch.show(ui, &settings, true)).textures_delta.clear();
            kept
        };
        let press = |key| {
            let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
            vec![event(true), event(false)]
        };
        frame(&mut hatch, vec![]);
        for _ in 0..TAPS {
            assert!(!hatch.out());
            assert_eq!(frame(&mut hatch, press(Key::Space)), None);
        }
        assert!(hatch.out());
        frame(&mut hatch, vec![]);
        assert_eq!(hatch.name.as_deref(), Some(Buddy::suggested_name(&settings.install_id)));
        // One tap too many doesn't name it.
        assert_eq!(frame(&mut hatch, press(Key::Enter)), None);
        frame(&mut hatch, vec![]);
        // Its suggested name can be typed over; an empty one can't be kept.
        hatch.name = Some(String::new());
        assert_eq!(frame(&mut hatch, press(Key::Enter)), None);
        frame(&mut hatch, vec![]);
        hatch.name = Some("  Moose ".into());
        let kept = frame(&mut hatch, press(Key::Enter));
        assert_eq!(kept.as_deref(), Some("Moose"));
    }

    #[test]
    fn three_taps_and_it_is_out() {
        let mut h = Hatch::default();
        assert_eq!((h.step(), h.out()), (1, false));
        h.taps = 1;
        assert_eq!(h.step(), 2);
        h.taps = 2;
        assert_eq!((h.step(), h.out()), (2, false));
        h.taps = 3;
        assert_eq!((h.step(), h.out()), (3, true));
    }
}
