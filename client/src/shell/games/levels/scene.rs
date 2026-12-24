//! The Master's two envelopes: Mr. Walrus says his piece a line at a time,
//! the envelopes are the buttons, and what is opened is saved at the yes,
//! before he says another word. His words are in `buddy/story/walrus.rs`.
//! Nothing of where the scene is gets saved: left half way, it starts again.

use banada_core::ranks::{Branch, Envelope};
use banada_ui::igloo_art::Walrus;
use eframe::egui::StrokeKind;

use super::*;
use crate::shell::buddy::{story::walrus, tale};

/// Where the scene is.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum At {
    /// Not begun.
    #[default]
    Door,
    /// A line before the envelopes.
    Before(usize),
    /// The two of them, and the one asked about.
    Choice(Option<Envelope>),
    /// A line after one was opened.
    After(Envelope, usize),
}

#[derive(Default)]
pub(super) struct Envelopes {
    at: At,
    /// When the line came up.
    since: Option<f64>,
}

/// Between the two envelopes, and the size of one.
const APART: f32 = 72.0;
const ENVELOPE: Vec2 = Vec2::new(176.0, 116.0);

/// What he says once `pick` is open, to a buddy of `branch`.
fn after(pick: Envelope, branch: Branch) -> Vec<&'static str> {
    let unit = match pick {
        Envelope::Maple => walrus::MAPLE,
        Envelope::Eagle => walrus::eagle(branch),
    };
    unit.iter().chain(walrus::CLOSE).copied().collect()
}

impl Envelopes {
    /// Is there a scene to show? Begins it for a Master who hasn't picked,
    /// and drops it when the save no longer fits it.
    pub fn plays(&mut self, ui: &egui::Ui, desk: &Desk) -> bool {
        let save = desk.igloo.get();
        let master = save.rank.is_master();
        let fits = match self.at {
            At::Door => false,
            At::Before(_) | At::Choice(_) => master && save.envelope.is_none(),
            At::After(pick, _) => master && save.envelope == Some(pick),
        };
        if !fits {
            let begin = master && save.envelope.is_none();
            self.go(if begin { At::Before(0) } else { At::Door }, ui);
        }
        self.at != At::Door
    }

    fn go(&mut self, at: At, ui: &egui::Ui) {
        self.at = at;
        self.since = None;
        ui.ctx().request_repaint();
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk) {
        let name = desk.name();
        let branch = Branch::of(desk.dressed().buddy.species);
        match self.at {
            At::Door => {}
            At::Before(n) => {
                let lines = walrus::ENVELOPES;
                let next = if n + 1 < lines.len() {
                    At::Before(n + 1)
                } else {
                    At::Choice(None)
                };
                if self.says(
                    ui,
                    desk,
                    &lines[n].replace("{name}", &name),
                    Walrus::Calm,
                    true,
                ) {
                    self.go(next, ui);
                }
                ui.add_space(space::XS);
                if kit::small_button(ui, "Skip", true) {
                    self.go(At::Choice(None), ui);
                }
            }
            At::Choice(pick) => {
                let last = walrus::ENVELOPES.last().copied().unwrap_or_default();
                self.says(
                    ui,
                    desk,
                    &last.replace("{name}", &name),
                    Walrus::Thinking,
                    false,
                );
                ui.add_space(space::M);
                self.choice(ui, desk, pick);
            }
            At::After(pick, n) => {
                let lines = after(pick, branch);
                let line = lines
                    .get(n)
                    .map(|l| l.replace("{name}", &name))
                    .unwrap_or_default();
                let next = if n + 1 < lines.len() {
                    At::After(pick, n + 1)
                } else {
                    At::Door
                };
                let face = if next == At::Door {
                    Walrus::Winking
                } else {
                    Walrus::Pleased
                };
                if self.says(ui, desk, &line, face, true) {
                    self.go(next, ui);
                }
            }
        }
    }

    /// Mr. Walrus and his bubble. `goes_on`: a click or the time it takes to
    /// read moves on; true once it has.
    fn says(
        &mut self,
        ui: &mut egui::Ui,
        desk: &Desk,
        line: &str,
        face: Walrus,
        goes_on: bool,
    ) -> bool {
        let sense = if goes_on {
            Sense::click()
        } else {
            Sense::hover()
        };
        let wide = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(wide, 180.0), sense);
        let edge = rect.bottom() - 6.0;
        let middle = rect.left() + (wide * 0.27).min(136.0);
        let pose = crate::shell::games::at_the_table(ui, desk.moves);
        let painter = ui.painter();
        igloo_art::paint_walrus(painter, pos2(middle, edge), 196.0, face, pose);
        kit::paint::neon_line(
            painter,
            vec![
                pos2(rect.left() + 8.0, edge),
                pos2(rect.right() - 8.0, edge),
            ],
            3.0,
            kit::pal::violet(),
        );
        let left = middle + 92.0;
        let galley = painter.layout(
            line.to_owned(),
            text(15.0),
            kit::pal::text(),
            rect.right() - left - 32.0,
        );
        let bubble =
            Rect::from_min_size(pos2(left, edge - 140.0), galley.size() + vec2(24.0, 18.0));
        let faint = Stroke::new(1.0, kit::pal::violet().gamma_multiply(0.7));
        painter.rect_stroke(bubble, 0, faint, StrokeKind::Inside);
        // The tail ends just off his cheek.
        let y = (edge - 100.0).clamp(bubble.top() + 8.0, bubble.bottom() - 8.0);
        painter.add(egui::Shape::line(
            vec![
                pos2(left, y - 7.0),
                pos2(middle + 60.0, edge - 84.0),
                pos2(left, y + 7.0),
            ],
            faint,
        ));
        painter.galley(bubble.min + vec2(12.0, 9.0), galley, kit::pal::text());
        let said = line.to_owned();
        let role = if goes_on {
            egui::Role::Button
        } else {
            egui::Role::Label
        };
        response.widget_info(|| egui::WidgetInfo::labeled(role, true, said.clone()));
        if !goes_on {
            return false;
        }
        let now = ui.input(|i| i.time);
        let since = *self.since.get_or_insert(now);
        let left = tale::reading(line) - (now - since);
        if left > 0.0 {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(left));
        }
        response.on_hover_cursor(CursorIcon::PointingHand).clicked() || left <= 0.0
    }

    /// The two envelopes, then the asking once more.
    fn choice(&mut self, ui: &mut egui::Ui, desk: &mut Desk, pick: Option<Envelope>) {
        let say = |ui: &mut egui::Ui, words: &str| {
            ui.label(
                RichText::new(words)
                    .font(text(15.0))
                    .color(kit::pal::text()),
            );
        };
        if pick.is_none() {
            say(ui, "Two envelopes from Mr. Walrus. Open one.");
        }
        ui.add_space(space::S);
        kit::centred_row(ui, "envelopes", |ui| {
            ui.spacing_mut().item_spacing.x = APART;
            for (envelope, label) in [
                (Envelope::Maple, "The maple leaf"),
                (Envelope::Eagle, "The eagle"),
            ] {
                let (rect, response) = ui.allocate_exact_size(ENVELOPE, Sense::click());
                let chosen = pick == Some(envelope);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, chosen, label)
                });
                let lit = chosen || response.hovered() || response.has_focus();
                paint_envelope(ui.painter(), rect.shrink(4.0), envelope, lit);
                if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.go(At::Choice(Some(envelope)), ui);
                }
            }
        });
        let Some(pick) = pick else { return };
        ui.add_space(space::S);
        say(ui, "Open this one? You can't swap it.");
        ui.add_space(space::XS);
        kit::centred_row(ui, "open-envelope", |ui| {
            if kit::primary_button(ui, "Yes, open it", true)
                && desk.igloo.update(|s| rules::open_envelope(s, pick))
            {
                self.go(At::After(pick, 0), ui);
            }
            if kit::secondary_button(ui, "Not yet", true) {
                self.go(At::Choice(None), ui);
            }
        });
    }

    /// The words of `BANADA_BUDDY_PREVIEW` that skip ahead.
    #[cfg(debug_assertions)]
    pub fn preview(words: &[&str]) -> Envelopes {
        let at = match () {
            _ if words.contains(&"envelope-ask") => At::Choice(Some(Envelope::Maple)),
            _ if words.contains(&"envelopes") => At::Choice(None),
            _ => At::Door,
        };
        Envelopes { at, since: None }
    }
}

/// Our own maple leaf, right half from the tip to the stem, in -1 to 1.
const LEAF: [(f32, f32); 9] = [
    (0.0, -1.0),
    (0.22, -0.56),
    (0.46, -0.66),
    (0.38, -0.12),
    (0.72, -0.44),
    (0.98, -0.34),
    (0.82, 0.02),
    (0.92, 0.14),
    (0.38, 0.54),
];
const STEM: [(f32, f32); 3] = [(0.46, 0.7), (0.07, 0.6), (0.07, 1.0)];
/// And our own eagle, wings up.
const EAGLE: [(f32, f32); 16] = [
    (0.0, -0.66),
    (0.13, -0.54),
    (0.11, -0.3),
    (0.3, -0.34),
    (0.52, -0.72),
    (1.0, -0.9),
    (0.9, -0.62),
    (1.0, -0.56),
    (0.82, -0.34),
    (0.9, -0.24),
    (0.68, -0.08),
    (0.72, 0.06),
    (0.3, 0.16),
    (0.16, 0.42),
    (0.34, 0.84),
    (0.0, 0.66),
];

/// Both halves of a shape, as one closed line.
fn outline(half: impl Iterator<Item = (f32, f32)> + Clone, middle: Pos2, size: f32) -> Vec<Pos2> {
    let right: Vec<(f32, f32)> = half.collect();
    let left = right.iter().rev().map(|&(x, y)| (-x, y));
    let mut points: Vec<Pos2> = right
        .iter()
        .copied()
        .chain(left)
        .map(|(x, y)| middle + vec2(x, y) * size)
        .collect();
    points.dedup();
    points.push(points[0]);
    points
}

/// An envelope from the back: its flap, and the seal in outline below.
fn paint_envelope(painter: &Painter, rect: Rect, envelope: Envelope, lit: bool) {
    let paper = if lit {
        kit::accent()
    } else {
        kit::pal::violet()
    };
    let wide = if lit { 2.5 } else { 1.5 };
    let corners = vec![
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    painter.rect_filled(rect, 0, paper.gamma_multiply(if lit { 0.12 } else { 0.05 }));
    kit::paint::neon_line(painter, corners, wide, paper);
    let flap = pos2(rect.center().x, rect.top() + rect.height() * 0.34);
    kit::paint::neon_line(
        painter,
        vec![rect.left_top(), flap, rect.right_top()],
        wide,
        paper,
    );
    let middle = pos2(rect.center().x, rect.top() + rect.height() * 0.67);
    let size = rect.height() * 0.27;
    let (points, ink) = match envelope {
        Envelope::Maple => (
            outline(LEAF.into_iter().chain(STEM), middle, size),
            kit::pal::coral(),
        ),
        Envelope::Eagle => (
            outline(EAGLE.into_iter(), middle, size * 1.15),
            kit::pal::amber(),
        ),
    };
    painter.add(egui::Shape::line(points, Stroke::new(1.8, ink)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_he_says_after_each_envelope() {
        for branch in [
            Branch::Army,
            Branch::Marines,
            Branch::Navy,
            Branch::AirForce,
        ] {
            assert_eq!(after(Envelope::Maple, branch).len(), 6);
            let eagle = after(Envelope::Eagle, branch);
            assert_eq!(eagle.len(), if branch == Branch::AirForce { 5 } else { 4 });
            assert!(eagle.ends_with(walrus::CLOSE));
        }
    }

    #[test]
    fn it_begins_for_a_master_only_and_starts_over_when_left() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut settings = super::super::super::tests::settings();
        let mut notes = Notifications::default();
        let mut igloo = Igloo::open(None, "test");
        let mut scene = Envelopes::default();
        let mut at = |scene: &mut Envelopes, igloo: &mut Igloo, time: f64| {
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let mut desk = Desk {
                    igloo,
                    settings: &mut settings,
                    notes: &mut notes,
                    moves: false,
                    village: &mut Default::default(),
                };
                if scene.plays(ui, &desk) {
                    scene.show(ui, &mut desk);
                }
            });
            out.textures_delta.clear();
            scene.at
        };
        assert_eq!(at(&mut scene, &mut igloo, 0.0), At::Door);
        igloo.update(|s| s.rank.prestige = rules::PRESTIGES);
        assert_eq!(at(&mut scene, &mut igloo, 1.0), At::Before(0));
        // A line goes by itself once it was there long enough to read.
        at(&mut scene, &mut igloo, 100.0);
        assert_eq!(scene.at, At::Before(1));
        assert_eq!(
            at(&mut Envelopes::default(), &mut igloo, 101.0),
            At::Before(0)
        );
        // Opened elsewhere (a gift, another page): no scene.
        igloo.update(|s| rules::open_envelope(s, Envelope::Eagle));
        assert_eq!(at(&mut scene, &mut igloo, 102.0), At::Door);
    }
}
