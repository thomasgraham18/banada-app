//! "How we met": the four answers played back as traits, beside the buddy
//! that came of them. Shown when it hatches (or finds its aura), and later
//! from its menu. Only on this PC.

use banada_core::{buddy::Stage, quiz::Answers};
use banada_ui::{
    self as kit,
    buddy::{self as art, glow_color, Dressed},
    space,
    sprite::Pose,
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Layout, Rect, RichText, Sense, Stroke, Vec2};

/// The boards' screen: 880 wide with 48 on both sides.
const WIDTH: f32 = 784.0;
/// The buddy's side of it.
const LEFT: f32 = 300.0;
/// The buddy with its aura, twice the buddy.
const AURA: f32 = 230.0;

/// What `screen` shows.
pub struct Scene<'a> {
    pub eyebrow: &'a str,
    pub title: &'a str,
    pub dressed: &'a Dressed,
    pub answers: &'a Answers,
    /// What the buddy says.
    pub words: &'a str,
    /// It steps out: 0 (not there yet) to 1.
    pub grown: f32,
    /// For its aura; `None` keeps it still.
    pub time: Option<f64>,
    /// How much room there is under the line.
    pub foot: f32,
}

/// The buddy at the left, the card at the right, `foot` under a line.
pub fn screen<R>(ui: &mut egui::Ui, scene: &Scene, foot: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(kit::look().ground))
        .show(ui, |ui| {
            let page = ui.max_rect();
            let width = WIDTH.min(page.width() - 96.0);
            let (top, bottom) = if page.height() < 700.0 {
                (24.0, 16.0)
            } else {
                (44.0, 32.0)
            };
            let area = Rect::from_min_max(
                pos2(page.center().x - width / 2.0, page.top() + top),
                pos2(page.center().x + width / 2.0, page.bottom() - bottom),
            );
            let mut head = part(ui, area, Layout::top_down(Align::Min));
            kit::eyebrow(&mut head, scene.eyebrow);
            head.add_space(space::XS);
            let title = kit::script_title(&mut head, scene.title, 46.0).rect;

            let line = area.bottom() - scene.foot;
            let middle = Rect::from_min_max(
                pos2(area.left(), title.bottom()),
                pos2(area.right(), line - space::S),
            );
            who(ui, middle.with_max_x(area.left() + LEFT), scene);

            // Its height is only known once drawn: last frame's places it.
            let id = ui.scope_id().with("how-we-met");
            let tall: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(290.0);
            let at = pos2(
                area.left() + LEFT + 40.0,
                (middle.center().y - tall / 2.0).max(middle.top()),
            );
            let mut right = part(
                ui,
                Rect::from_min_size(at, vec2(area.right() - at.x, tall)),
                Layout::top_down(Align::Min),
            );
            right.set_opacity(scene.grown);
            let drawn = card(&mut right, scene.answers).height();
            if (drawn - tall).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(id, drawn));
                ui.ctx().request_repaint();
            }

            ui.painter()
                .hline(area.x_range(), line, Stroke::new(1.0, kit::look().line));
            let under = Rect::from_min_max(pos2(area.left(), line + space::M), area.max);
            foot(&mut part(ui, under, Layout::top_down(Align::Min)))
        })
        .inner
}

fn who(ui: &mut egui::Ui, room: Rect, scene: &Scene) {
    // Two rows of tags and two lines of words under it.
    let words = 118.0;
    let side = (room.height() - words).clamp(150.0, AURA);
    let top = (room.center().y - (side + words) / 2.0).max(room.top());
    let picture = Rect::from_min_size(pos2(room.center().x - side / 2.0, top), Vec2::splat(side));
    // On the board the buddy is half as wide as its aura, and stands on 192 of 240.
    let foot = pos2(picture.center().x, picture.top() + side * 0.8);
    let pose = Pose {
        scale: Vec2::splat(scene.grown.max(0.05)),
        alpha: scene.grown.max(0.2),
        ..Pose::default()
    };
    let d = Dressed {
        stage: Stage::Grown,
        ..*scene.dressed
    };
    art::paint_stage(ui.painter(), &d, foot, side / 2.0, pose, scene.time);

    let under = Rect::from_min_size(
        pos2(room.left(), picture.bottom() + space::S),
        vec2(room.width(), words),
    );
    let mut ui = part(ui, under, Layout::top_down(Align::Center));
    ui.spacing_mut().item_spacing.y = 8.0;
    let b = &d.buddy;
    centred_row(&mut ui, "who", |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        kit::tag(ui, d.animal(), kit::accent());
        kit::tag(ui, b.glow.label(), glow_color(b.glow));
        kit::tag(ui, b.temper.label(), kit::pal::amber());
    });
    if let Some(aura) = &b.aura {
        kit::tag(
            &mut ui,
            &format!("Aura · {}", aura.shape.label()),
            kit::pal::mint(),
        );
    }
    let words = RichText::new(scene.words)
        .font(text(15.0))
        .color(kit::pal::text());
    ui.label(if scene.words.starts_with('"') {
        words.italics()
    } else {
        words
    });
}

/// The mint card itself. Returns where it is.
fn card(ui: &mut egui::Ui, answers: &Answers) -> Rect {
    let rect = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(22, 20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            kit::mono_label(ui, "How we met", 12.0, kit::pal::mint(), 0.3);
            ui.add_space(6.0);
            ui.label(
                RichText::new("It was paying attention.")
                    .font(text(14.0))
                    .color(kit::pal::muted()),
            );
            ui.add_space(4.0);
            for (what, word) in answers.how_we_met() {
                let (row, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
                ui.painter().hline(
                    row.x_range(),
                    row.bottom() - 0.5,
                    Stroke::new(1.0, kit::look().line),
                );
                ui.painter().text(
                    row.left_center(),
                    egui::Align2::LEFT_CENTER,
                    what,
                    text(15.0),
                    kit::pal::text(),
                );
                kit::tag(
                    &mut part(ui, row, Layout::right_to_left(Align::Center)),
                    word,
                    kit::pal::mint(),
                );
            }
        })
        .response
        .rect;
    kit::paint::neon_rect(
        ui.painter(),
        rect,
        1.0,
        kit::pal::mint().gamma_multiply(0.75),
        0.4,
    );
    rect
}

/// The card on its own, over Home. False once it was closed.
pub fn window(ctx: &egui::Context, name: &str, answers: &Answers) -> bool {
    let frame = egui::Frame::new()
        .fill(kit::look().ground)
        .stroke(Stroke::new(1.0, kit::look().line))
        .inner_margin(24);
    let modal = egui::Modal::new(egui::Id::unique("how-we-met"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(
                RichText::new(format!("You and {name}"))
                    .font(text_strong(17.0))
                    .color(kit::pal::warm_white()),
            );
            ui.add_space(space::S);
            card(ui, answers);
            ui.add_space(space::M);
            ui.horizontal(|ui| {
                let close = kit::small_button(ui, "Close", true);
                ui.label(RichText::new("Only you can see this.").color(kit::pal::muted()));
                close
            })
            .inner
        });
    !(modal.inner || modal.should_close())
}

/// A child of `ui` that fills `rect`.
pub fn part(ui: &mut egui::Ui, rect: Rect, layout: Layout) -> egui::Ui {
    ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout))
}

/// A row in the middle of the page. Its width is only known once drawn, so
/// the one from the last frame places it.
pub fn centred_row(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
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
