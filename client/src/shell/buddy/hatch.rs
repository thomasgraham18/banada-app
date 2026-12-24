//! The drop: the first time Banada opens, three shapes wait in the ice. The
//! player presses and holds one until it thaws, and names who steps out. One
//! the owner picked by hand has a single block instead, cracked in three taps.

use banada_core::{
    buddy::{Buddy, Species, Stage},
    hatch::{pick, SHAPES},
    quiz::Answers,
};
use banada_ui::{
    self as kit,
    buddy::{self as art, glow_color, Dressed},
    buddy3d, space,
    sprite::Pose,
    text,
    wheel::Wheel,
};
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, Key, Layout, Rect, RichText, Sense, Stroke, Vec2,
};

use super::{
    lines,
    met::{self, centred_row},
    names,
};
use crate::services::{hatch::Asking, settings::Settings};

/// Taps it takes to get through the ice.
const TAPS: u8 = 3;
/// Seconds the wobble after a tap, and the stepping out, take.
const WOBBLE: f64 = 0.35;
const STEP_OUT: f64 = 0.6;
/// The column with the three steps.
const STEPS_WIDTH: f32 = 420.0;
/// Seconds a block is held before it thaws.
const HOLD: f64 = 1.2;

/// What the player just did.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// Held one of the three until it thawed: that is who they have.
    Thawed(Species),
    Named(String),
}

/// Every animal this Banada can draw, the best match for the player first:
/// the answers' order in the north, an order of the roll's own elsewhere.
fn ranked(settings: &Settings, roll: &str) -> Vec<Species> {
    let shuffled = |mut all: Vec<Species>| {
        all.sort_by_key(|s| {
            Species::reroll(&format!("{roll}:{}", s.word()), Species::Puffin, &[])
                .map(|r| (r.word(), s.word()))
        });
        all
    };
    let north = match settings.buddy.met.as_ref().and_then(|m| m.answers) {
        Some(answers) => answers.ranked(roll),
        None => shuffled(Species::BASIC.to_vec()),
    };
    let ice = shuffled(Species::ICE.to_vec());
    north.into_iter().chain(ice).collect()
}

/// What Mr. Walrus says about a block. No names.
fn hint(species: Species) -> &'static str {
    match species.word() {
        "puffin" => "This one has been rehearsing a speech.",
        "fox" => "I turned my back and it moved. I'm sure of it.",
        "seal" => "It has not lifted a flipper all week.",
        "owl" => "This one saw you coming an hour ago.",
        "narwhal" => "Mind the pointy end.",
        "penguin" => "Very well dressed for somewhere this cold.",
        "bear" => "Big feet. Bigger naps.",
        "hare" => "It can't sit still, even frozen.",
        "reindeer" => "I hear bells. You didn't hear it from me.",
        "lynx" => "It pretends not to care which one you pick.",
        "otter" => "It's holding a pebble and won't say why.",
        "crab" => "This one only goes sideways about things.",
        "dragon" => "Stand back a little when it yawns.",
        "trex" => "Small arms. Enormous opinions.",
        "kraken" => "I counted the arms twice and got two answers.",
        "yeti" => "People keep saying this one isn't real.",
        "phoenix" => "Odd. The ice around it keeps melting.",
        "sabertooth" => "That smile is mostly teeth.",
        "mammoth" => "Remembers everything. Be polite.",
        "fenrir" => "A good boy, whatever the old stories say.",
        "cerberus" => "This one has been arguing with itself all morning.",
        "megalodon" => "It hasn't blinked. I don't think it can.",
        "minotaur" => "Lost, but too proud to ask the way.",
        "griffin" => "Couldn't decide what to be, so it's both.",
        "mothman" => "It keeps staring at my lamp.",
        "gremlin" => "Whatever you do, hide your tools.",
        "nessie" => "I have three blurry photographs of this one.",
        "sloth" => "It started waving at you on Tuesday.",
        _ => "I don't remember this one at all.",
    }
}

#[derive(Default)]
pub struct Hatch {
    taps: u8,
    /// When the last tap was (egui time).
    tapped: f64,
    /// The names to pick from; `None` until it is out.
    name: Option<Wheel>,
    /// The three in the ice, once known, and the question while it is out.
    shapes: Option<Vec<Species>>,
    asking: Option<Asking>,
    /// The site didn't say who is in them.
    failed: bool,
    /// The block being held, and since when.
    held: Option<(usize, f64)>,
    /// UI-testing builds: `do thaw` holds the first block all the way.
    #[cfg(feature = "ui-testing")]
    pub thaw: bool,
}

impl Hatch {
    pub fn begun(&self) -> bool {
        self.taps > 0
    }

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

    /// Draw it. `roll` and `taken` (the animals other friends hold) say who is
    /// offered when the site isn't asked.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        settings: &Settings,
        roll: &str,
        taken: &[Species],
        moves: bool,
    ) -> Option<Step> {
        // The owner's pick is who it is: nothing to choose.
        let choose = settings.buddy.pick.is_none() && settings.buddy.made.buddy.is_none();
        if settings.buddy.chosen {
            // Also after a restart between thawing and naming.
            self.taps = TAPS;
        } else if choose && !self.out() {
            return self.three(ui, settings, roll, taken, moves);
        }
        let dressed = Dressed::plain(super::of(settings).buddy);
        // Who answered the questions comes from a whole screen, and gets one.
        let answers = settings.buddy.met.as_ref().and_then(|m| m.answers);
        if let (Some(answers), true) = (answers, self.out()) {
            return self
                .out_it_comes(ui, settings, &dressed, &answers, moves)
                .map(Step::Named);
        }
        // The steps are company for a wide window; a narrow one does without.
        if answers.is_none() && ui.available_width() >= 1040.0 {
            egui::Panel::left("buddy-steps")
                .exact_size(STEPS_WIDTH)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(kit::look().ground)
                        .inner_margin(egui::Margin {
                            left: 40,
                            right: 40,
                            top: 24,
                            bottom: 0,
                        }),
                )
                .show(ui, |ui| self.steps(ui, &dressed, settings.buddy.chosen));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(kit::look().ground))
            .show(ui, |ui| {
                let room = ui.available_height();
                kit::page_scroll(ui, |ui| {
                    ui.vertical_centered(|ui| self.stage(ui, settings, &dressed, room, moves))
                        .inner
                })
            })
            .inner
            .map(Step::Named)
    }

    /// Who is in the ice: the site's three, or this PC's own when nobody is
    /// signed in or the player won't wait.
    fn find_shapes(&mut self, ui: &egui::Ui, settings: &Settings, roll: &str, taken: &[Species]) {
        if self.shapes.is_some() || self.failed {
            return;
        }
        let local = || pick(&ranked(settings, roll), false, taken);
        if settings.skip_usage_id {
            self.shapes = Some(local());
            return;
        }
        match &self.asking {
            None => {
                let ctx = ui.ctx().clone();
                self.asking = Some(Asking::start(&ranked(settings, roll), move || {
                    ctx.request_repaint()
                }));
            }
            Some(asking) => match asking.poll() {
                Some(Some(shapes)) => (self.shapes, self.asking) = (Some(shapes), None),
                // Signed in, a guess could give a friend of the series the
                // wrong animals for good: say so instead.
                Some(None) if settings.account.is_some() => {
                    (self.failed, self.asking) = (true, None)
                }
                Some(None) => (self.shapes, self.asking) = (Some(local()), None),
                None => {}
            },
        }
    }

    /// The three blocks. Holding one long enough thaws it.
    fn three(
        &mut self,
        ui: &mut egui::Ui,
        settings: &Settings,
        roll: &str,
        taken: &[Species],
        moves: bool,
    ) -> Option<Step> {
        self.find_shapes(ui, settings, roll, taken);
        let glow = super::of(settings).buddy;
        let thawed = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(kit::look().ground))
            .show(ui, |ui| {
                kit::page_scroll(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        kit::eyebrow(ui, "Out of the ice");
                        ui.add_space(space::S);
                        kit::script_title(ui, "Three shapes in the ice", 54.0);
                        ui.add_space(space::S);
                        let Some(shapes) = self.shapes.clone() else {
                            if self.failed {
                                ui.label(RichText::new("Can't reach the village right now.").font(text(16.0)).color(kit::pal::text()));
                                ui.add_space(space::S);
                                if kit::primary_button(ui, "Try again", true) {
                                    self.failed = false;
                                }
                                ui.add_space(space::XS);
                                if kit::small_button(ui, "Choose from the northern animals", true) {
                                    self.shapes = Some(pick(&ranked(settings, roll), false, taken));
                                }
                            } else {
                                ui.label(RichText::new("Looking through the ice\u{2026}").font(text(16.0)).color(kit::pal::muted()));
                            }
                            return None;
                        };
                        ui.label(RichText::new("Press and hold one until it thaws. The others will wait for somebody else.").font(text(16.0)).color(kit::pal::text()));
                        ui.add_space(space::M);
                        self.blocks(ui, &shapes, glow, moves)
                    })
                    .inner
                })
            })
            .inner;
        let species = thawed?;
        (self.taps, self.tapped) = (TAPS, ui.input(|i| i.time));
        ui.ctx().request_repaint();
        Some(Step::Thawed(species))
    }

    fn blocks(
        &mut self,
        ui: &mut egui::Ui,
        shapes: &[Species],
        like: Buddy,
        moves: bool,
    ) -> Option<Species> {
        const GAP: f32 = 32.0;
        let time = ui.input(|i| i.time);
        let key = ui.input(|i| i.key_down(Key::Space) || i.key_down(Key::Enter));
        let width = ui.available_width();
        let side = ((width - GAP * (SHAPES as f32 - 1.0)) / SHAPES as f32).clamp(150.0, 260.0);
        let mut thawed = None;
        let mut holding = None;
        centred_row(ui, "hatch-shapes", |ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (i, &species) in shapes.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(side);
                    // Drag too: a press that only senses clicks stops counting
                    // as held before the ice has had time to thaw.
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
                    let label = format!("Thaw block {}", i + 1);
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, &label)
                    });
                    if i == 0 && ui.memory(|m| m.focused().is_none()) {
                        response.request_focus();
                    }
                    let held =
                        response.is_pointer_button_down_on() || (response.has_focus() && key);
                    let since = match self.held {
                        Some((block, since)) if block == i => since,
                        _ => time,
                    };
                    let progress = if held {
                        ((time - since) / HOLD).min(1.0) as f32
                    } else {
                        0.0
                    };
                    if held {
                        holding = Some((i, since));
                        ui.ctx().request_repaint();
                        if progress >= 1.0 {
                            thawed = Some(species);
                        }
                    }
                    #[cfg(feature = "ui-testing")]
                    if i == 0 && std::mem::take(&mut self.thaw) {
                        thawed = Some(species);
                    }
                    let cracked = (progress * 3.0) as u8;
                    let shake = if moves && held {
                        (time * 30.0).sin() as f32 * 0.04 * progress
                    } else {
                        0.0
                    };
                    let painter = ui.painter();
                    // A dim shape: enough to wonder about. Laid over the block in
                    // the ice's own shade, so that it shows as if inside.
                    let dim = Pose {
                        alpha: 0.3 + 0.5 * progress,
                        angle: shake,
                        ..Pose::default()
                    };
                    let shape = Dressed {
                        stage: Stage::Hatchling,
                        ..Dressed::plain(Buddy { species, ..like })
                    };
                    art::paint_ice(
                        painter,
                        rect.shrink(side * 0.08),
                        cracked.min(2),
                        Pose {
                            angle: shake,
                            ..Pose::default()
                        },
                    );
                    let inside = Color32::from_rgb(0x1f, 0x4d, 0x8a);
                    buddy3d::paint_shape(
                        painter,
                        &shape,
                        Rect::from_center_size(
                            rect.center() + vec2(0.0, side * 0.04),
                            Vec2::splat(side * 0.46),
                        ),
                        inside,
                        dim,
                    );
                    ui.add_space(space::S);
                    ui.label(
                        RichText::new(format!("\u{201c}{}\u{201d}", hint(species)))
                            .font(text(15.0))
                            .color(kit::pal::text()),
                    );
                    kit::mono_label(ui, "Mr. Walrus", 11.0, kit::pal::muted(), 0.2);
                });
            }
        });
        self.held = holding;
        thawed
    }

    /// It steps out in its aura, beside the answers it came from.
    fn out_it_comes(
        &mut self,
        ui: &mut egui::Ui,
        settings: &Settings,
        dressed: &Dressed,
        answers: &Answers,
        moves: bool,
    ) -> Option<String> {
        let scene = met::Scene {
            eyebrow: "First run · the drop",
            title: "Somebody followed you in",
            dressed,
            answers,
            words: &lines::first_words(&dressed.buddy, answers),
            grown: self.stepping_out(ui, moves),
            time: super::alive(ui, dressed, moves),
            foot: 172.0,
        };
        met::screen(ui, &scene, |ui| {
            let full = ui.available_width();
            let kept = self.naming(ui, settings, 3, moves, full);
            ui.add_space(space::S);
            kit::mono_label(ui, "This one picked you.", 11.0, kit::pal::muted(), 0.2);
            kept
        })
    }

    /// Out it comes: it grows to its size with a small bounce. 0 to 1.
    fn stepping_out(&self, ui: &egui::Ui, moves: bool) -> f32 {
        let t = ((ui.input(|i| i.time) - self.tapped) / STEP_OUT).max(0.0) as f32;
        if !moves || t >= 1.0 {
            return 1.0;
        }
        ui.ctx().request_repaint();
        1.0 - (1.0 - t).powi(3) * (1.0 + 2.0 * t)
    }

    /// The wheel of names, "Keep" and "Surprise me", spread over `width`.
    /// Returns the name once it is kept.
    fn naming(
        &mut self,
        ui: &mut egui::Ui,
        settings: &Settings,
        rows: usize,
        moves: bool,
        width: f32,
    ) -> Option<String> {
        const WHEEL: f32 = 250.0;
        // As wide as the longest name needs, so the wheel stays put while
        // the names go by.
        const BUTTONS: f32 = 270.0;
        const GAP: f32 = 24.0;
        let since = ui.input(|i| i.time) - self.tapped;
        let first_look = self.name.is_none();
        let wheel = self.name.get_or_insert_with(|| {
            names::wheel(match &settings.account {
                Some(me) if !me.suggested_name.is_empty() => &me.suggested_name,
                _ => Buddy::suggested_name(&settings.install_id),
            })
        });
        let mut kept = false;
        ui.spacing_mut().item_spacing.x = GAP;
        ui.horizontal_top(|ui| {
            let on_wheel = ui
                .vertical(|ui| {
                    ui.set_width(WHEEL);
                    kit::mono_label(ui, "Name your buddy", 11.0, kit::pal::muted(), 0.2);
                    wheel.show(ui, WHEEL, rows, moves)
                })
                .inner;
            if first_look {
                on_wheel.request_focus();
            }
            // Not right away: somebody tapping the ice with Enter would name it unseen.
            // A fresh press: the one still held from thawing doesn't count.
            let entered = |e: &egui::Event| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        repeat: false,
                        ..
                    }
                )
            };
            kept |= on_wheel.has_focus()
                && since > STEP_OUT * 2.0
                && ui.input(|i| i.events.iter().any(entered));
            ui.add_space((width - WHEEL - BUTTONS - 2.0 * GAP).max(0.0));
            // Against the right edge when there is a whole width to fill.
            let side = if width > 0.0 { Align::Max } else { Align::Min };
            ui.with_layout(Layout::top_down(side), |ui| {
                // Level with the wheel's middle, below its label.
                ui.set_width(BUTTONS);
                ui.add_space(22.0 + on_wheel.rect.height() / 2.0 - 42.0);
                kept |= kit::primary_button(ui, &format!("Keep {} →", wheel.chosen()), true);
                ui.add_space(space::XS);
                if kit::small_button(ui, "Surprise me", true) {
                    names::surprise(wheel);
                }
            });
        });
        kept.then(|| wheel.chosen().to_owned())
    }

    /// The left column: what happens, step by step.
    fn steps(&self, ui: &mut egui::Ui, dressed: &Dressed, chosen: bool) {
        kit::eyebrow(ui, "First run · the drop");
        ui.add_space(space::XS);
        ui.label(
            RichText::new("It happens once, the first time Banada opens.").color(kit::pal::muted()),
        );
        ui.add_space(space::M);
        // Picked from the three shapes, or the one block that was tapped.
        let (waiting, opening) = match chosen {
            true => (
                ("A parcel at the door", "Three shapes were waiting."),
                (
                    "Hold one to thaw it",
                    "You picked. The others wait for somebody else.",
                ),
            ),
            false => (
                ("A parcel at the door", "A block of ice is waiting."),
                ("Tap to crack it", "Three taps. It glows warmer each time."),
            ),
        };
        let steps = [
            waiting,
            opening,
            ("Out it comes", "Your buddy steps out and looks around."),
        ];
        for (i, (title, body)) in steps.into_iter().enumerate() {
            let now = self.step() == i + 1;
            let (row, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 132.0), Sense::hover());
            let painter = ui.painter();
            let picture =
                Rect::from_min_size(pos2(row.left(), row.center().y - 48.0), Vec2::splat(96.0));
            match i {
                0 => art::paint_ice(painter, picture, 0, Pose::default()),
                1 => art::paint_ice(painter, picture, 2, Pose::default()),
                // Not given away before it is out.
                _ if self.out() => art::paint_buddy(
                    painter,
                    dressed,
                    picture.center_bottom(),
                    96.0,
                    Pose::default(),
                ),
                _ => {
                    painter.text(
                        picture.center(),
                        egui::Align2::CENTER_CENTER,
                        "?",
                        kit::mono(40.0),
                        kit::pal::muted().gamma_multiply(0.6),
                    );
                }
            }
            let words = Rect::from_min_max(
                pos2(picture.right() + 18.0, row.top() + 34.0),
                row.right_bottom(),
            );
            let mut ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(words)
                    .layout(Layout::top_down(Align::Min)),
            );
            ui.spacing_mut().item_spacing.y = 6.0;
            kit::mono_label(
                &mut ui,
                &format!("{:02} · {title}", i + 1),
                12.0,
                if now {
                    kit::pal::mint()
                } else {
                    kit::pal::muted()
                },
                0.12,
            );
            ui.label(RichText::new(body).font(text(14.0)).color(kit::pal::text()));
            ui.painter().hline(
                row.x_range(),
                row.bottom() - 0.5,
                Stroke::new(1.0, kit::look().line),
            );
        }
    }

    /// The middle: the ice, then the buddy with its tags and its name.
    fn stage(
        &mut self,
        ui: &mut egui::Ui,
        settings: &Settings,
        dressed: &Dressed,
        room: f32,
        moves: bool,
    ) -> Option<String> {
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

        // 300 on the board; smaller so everything fits a small window, which
        // also gets a lower wheel.
        let tall = room > 660.0;
        let side = (room - if tall { 480.0 } else { 430.0 }).clamp(170.0, 300.0);
        let k = side / 300.0;
        let (rect, response) = ui.allocate_exact_size(
            Vec2::splat(side),
            if self.out() {
                Sense::hover()
            } else {
                Sense::click()
            },
        );
        if !self.out() {
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Tap the ice"));
            let shake = if moves && self.taps > 0 && since < WOBBLE {
                ui.ctx().request_repaint();
                let t = (since / WOBBLE) as f32;
                (t * 25.0).sin() * 0.09 * (1.0 - t)
            } else {
                0.0
            };
            let block = Rect::from_center_size(rect.center(), Vec2::splat(190.0 * k));
            art::paint_rays(
                ui.painter(),
                rect,
                kit::pal::amber(),
                f32::from(self.taps) * 0.33,
            );
            art::paint_ice(
                ui.painter(),
                block,
                self.taps,
                Pose {
                    angle: shake,
                    ..Pose::default()
                },
            );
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
            ui.label(RichText::new(line).font(text(16.0)).color(kit::pal::text()));
            return None;
        }

        let grown = self.stepping_out(ui, moves);
        art::paint_rays(ui.painter(), rect, glow_color(b.glow), grown);
        // Its aura reaches one and a half times its height.
        let foot = rect.center() + vec2(0.0, 82.0 * k);
        let pose = Pose {
            scale: Vec2::splat(grown.max(0.05)),
            alpha: grown.max(0.2),
            ..Pose::default()
        };
        art::paint_stage(
            ui.painter(),
            dressed,
            foot,
            150.0 * k,
            pose,
            super::alive(ui, dressed, moves),
        );

        ui.add_space(space::S);
        let mut tags = vec![
            (b.species.label().to_owned(), kit::pal::cyan()),
            (format!("{} glow", b.glow.label()), glow_color(b.glow)),
            (b.temper.label().to_owned(), kit::pal::amber()),
        ];
        if let Some(aura) = &b.aura {
            tags.push((format!("Aura · {}", aura.shape.label()), kit::pal::mint()));
        }
        centred_row(ui, "buddy-tags", |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (label, color) in &tags {
                kit::tag(ui, label, *color);
            }
        });
        ui.add_space(space::S);
        ui.label(
            RichText::new(lines::first_impression(b))
                .font(text(16.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::M);

        let mut named = None;
        centred_row(ui, "buddy-name", |ui| {
            named = self.naming(ui, settings, if tall { 5 } else { 3 }, moves, 0.0)
        });
        ui.add_space(space::S);
        kit::mono_label(ui, "This one picked you.", 11.0, kit::pal::muted(), 0.2);
        named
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
        let mut settings = Settings {
            install_id: "0123456789abcdef0123456789abcdef".into(),
            ..Settings::default()
        };
        settings.buddy.pick = Some(Buddy::of(&settings.install_id));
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
            ctx.run_ui(input, |ui| {
                kept = match hatch.show(ui, &settings, "roll", &[], true) {
                    Some(Step::Named(name)) => Some(name),
                    _ => None,
                }
            })
            .textures_delta
            .clear();
            kept
        };
        let press = |key| {
            let event = |pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            };
            vec![event(true), event(false)]
        };
        frame(&mut hatch, vec![]);
        for _ in 0..TAPS {
            assert!(!hatch.out());
            assert_eq!(frame(&mut hatch, press(Key::Space)), None);
        }
        assert!(hatch.out());
        frame(&mut hatch, vec![]);
        let suggested = Buddy::suggested_name(&settings.install_id);
        assert_eq!(hatch.name.as_ref().map(Wheel::chosen), Some(suggested));
        // One tap too many doesn't name it.
        assert_eq!(frame(&mut hatch, press(Key::Enter)), None);
        frame(&mut hatch, vec![]);
        // The arrow keys pick another, and Enter keeps it.
        frame(&mut hatch, press(Key::ArrowDown));
        let next = hatch.name.as_ref().unwrap().chosen().to_owned();
        assert_ne!(next, suggested);
        assert_eq!(frame(&mut hatch, press(Key::Enter)), Some(next));
    }

    #[test]
    fn holding_a_block_thaws_one_of_the_three() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        // Usage off: the site isn't asked.
        let settings = Settings {
            install_id: "0123456789abcdef0123456789abcdef".into(),
            skip_usage_id: true,
            ..Settings::default()
        };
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
            let mut step = None;
            ctx.run_ui(input, |ui| {
                step = hatch.show(ui, &settings, "roll", &[], true)
            })
            .textures_delta
            .clear();
            step
        };
        let down = egui::Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        assert_eq!(frame(&mut hatch, vec![]), None);
        frame(&mut hatch, vec![]);
        let shapes = hatch.shapes.clone().unwrap();
        assert_eq!(shapes.len(), SHAPES);
        assert_eq!(frame(&mut hatch, vec![down]), None, "a tap is not enough");
        let thawed = (0..4).find_map(|_| frame(&mut hatch, vec![]));
        assert_eq!(thawed, Some(Step::Thawed(shapes[0])));
        assert!(hatch.out());
    }

    /// The same with only the mouse, held still long enough and with the small
    /// wobble a hand makes, through to the Keep button.
    #[test]
    fn holding_with_the_mouse_thaws_and_the_buddy_can_be_named() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        ctx.enable_accesskit();
        let mut settings = Settings {
            install_id: "0123456789abcdef0123456789abcdef".into(),
            skip_usage_id: true,
            ..Settings::default()
        };
        let mut hatch = Hatch::default();
        let mut time = 0.0;
        // Where each labelled thing was drawn last.
        let mut places = std::collections::HashMap::new();
        let mut frame = |hatch: &mut Hatch,
                         settings: &Settings,
                         places: &mut std::collections::HashMap<String, Rect>,
                         events: Vec<egui::Event>| {
            time += 0.25;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Default::default(), vec2(1280.0, 764.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut step = None;
            let mut out = ctx.run_ui(input, |ui| {
                step = hatch.show(ui, settings, "roll", &[], true)
            });
            out.textures_delta.clear();
            if let Some(tree) = out.platform_output.accesskit_update {
                for (_, node) in tree.nodes {
                    if let (Some(label), Some(b)) = (node.label(), node.bounds()) {
                        places.insert(
                            label.to_owned(),
                            Rect::from_min_max(
                                pos2(b.x0 as f32, b.y0 as f32),
                                pos2(b.x1 as f32, b.y1 as f32),
                            ),
                        );
                    }
                }
            }
            step
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        for _ in 0..3 {
            frame(&mut hatch, &settings, &mut places, vec![]);
        }
        let shapes = hatch.shapes.clone().unwrap();
        let at = places["Thaw block 2"].center();
        frame(
            &mut hatch,
            &settings,
            &mut places,
            vec![egui::Event::PointerMoved(at)],
        );
        assert_eq!(
            frame(&mut hatch, &settings, &mut places, vec![button(at, true)]),
            None
        );
        let mut thawed = None;
        for n in 1..8 {
            let moved = egui::Event::PointerMoved(at + vec2(n as f32 * 3.0, n as f32 * 2.0));
            thawed = thawed.or_else(|| frame(&mut hatch, &settings, &mut places, vec![moved]));
        }
        assert_eq!(thawed, Some(Step::Thawed(shapes[1])));

        settings.buddy.chosen = true;
        frame(&mut hatch, &settings, &mut places, vec![button(at, false)]);
        for _ in 0..8 {
            frame(&mut hatch, &settings, &mut places, vec![]);
        }
        let name = hatch.name.as_ref().map(Wheel::chosen).unwrap().to_owned();
        let keep = places[&format!("Keep {name} →")].center();
        frame(
            &mut hatch,
            &settings,
            &mut places,
            vec![egui::Event::PointerMoved(keep)],
        );
        frame(&mut hatch, &settings, &mut places, vec![button(keep, true)]);
        assert_eq!(
            frame(
                &mut hatch,
                &settings,
                &mut places,
                vec![button(keep, false)]
            ),
            Some(Step::Named(name))
        );
    }

    #[test]
    fn everybody_is_ranked_once() {
        let all = ranked(&Settings::default(), "roll");
        assert_eq!(all.len(), Species::ALL.len());
        assert!(Species::ALL.iter().all(|s| all.contains(s)));
        assert!(Species::ALL.iter().all(|s| hint(*s) != hint_unknown()));
    }

    fn hint_unknown() -> &'static str {
        "I don't remember this one at all."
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
