//! The window's own frame. Banada opens without the Windows title bar
//! (`with_decorations(false)`), so it draws its own: a bar you can drag
//! (double-click to maximize), minimize / maximize / close buttons, and
//! invisible edges to resize from.
//!
//! The close button sends the same close request as Alt+F4, so the app's
//! "a task is running" guard still applies.

use eframe::egui::{
    self, vec2, Align, Color32, CursorIcon, Layout, Rect, ResizeDirection, Sense, Ui, ViewportCommand,
};

use crate::{paint, tokens::*};

/// Width of each window button (the Windows size).
const BUTTON_WIDTH: f32 = 46.0;
/// How far in from the window's edge a drag resizes it.
const GRIP: f32 = 6.0;

fn maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// The title bar: call inside a top panel `TITLE_BAR_HEIGHT` high. `left`
/// draws what sits beside the app's cube. The rest of the bar moves
/// the window.
pub fn title_bar(ui: &mut Ui, app: Mark, left: impl FnOnce(&mut Ui)) {
    title_bar_with(ui, app, left, |_| {});
}

/// `title_bar` with something of the app's left of the window's buttons
/// (`right`, laid out from the right).
pub fn title_bar_with(ui: &mut Ui, app: Mark, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    let rect = ui.max_rect();
    // Registered first, so the buttons drawn later get their own clicks.
    let bar = ui.interact(rect, ui.scope_id().with("title-bar"), Sense::click_and_drag());
    bar.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TitleBar, true, "Title bar"));
    if bar.double_clicked() {
        let ctx = ui.ctx();
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized(ctx)));
    } else if bar.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }

    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)), |ui| {
        mark(ui, app);
        left(ui);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let ctx = ui.ctx().clone();
            if window_button(ui, paint::Icon::Close, true, "Close").clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            let max = maximized(&ctx);
            let icon = if max { paint::Icon::Restore } else { paint::Icon::Maximize };
            if window_button(ui, icon, false, if max { "Restore" } else { "Maximize" }).clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
            }
            if window_button(ui, paint::Icon::Minimize, false, "Minimize").clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            ui.add_space(8.0);
            right(ui);
        });
    });
}

/// Which app the title bar belongs to: its own neon cube stands at the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    Banada,
    Admin,
    Panel,
}

/// The app's small cube (64 x 64 RGBA, `scripts/icons.py`) at the left end of
/// the title bar. Its dark edge keeps it clear on a light theme too.
fn mark(ui: &mut Ui, app: Mark) {
    let id = egui::Id::unique(("title-bar-mark", app));
    let texture = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let pixels: &[u8] = match app {
            Mark::Banada => include_bytes!("../../assets/icon/banada-tray-64.rgba"),
            Mark::Admin => include_bytes!("../../assets/icon/banada-admin-mark-64.rgba"),
            Mark::Panel => include_bytes!("../../assets/icon/banada-panel-mark-64.rgba"),
        };
        let image = egui::ColorImage::from_rgba_unmultiplied([64, 64], pixels);
        let texture = ui.ctx().load_texture("title-bar-mark", image, egui::TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    ui.add_space(10.0);
    ui.add(egui::Image::new(&texture).fit_to_exact_size(vec2(24.0, 24.0)));
}

/// One of the three buttons at the right of the title bar.
fn window_button(ui: &mut Ui, icon: paint::Icon, close: bool, name: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON_WIDTH, ui.available_height()), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    // The keyboard lights it like the pointer, so that Enter isn't a guess.
    let lit = response.hovered() || response.has_focus();
    let t = ui.ctx().animate_bool_with_time(response.id, lit, 0.1);
    let hover = if close { CLOSE_HOVER } else { Color32::from_white_alpha(18) };
    if t > 0.0 {
        ui.painter().rect_filled(rect, 0.0, hover.gamma_multiply(t));
    }
    let color = if close && lit { Color32::WHITE } else { crate::pal::text_body().lerp_to_gamma(crate::pal::text(), t) };
    paint::icon(ui.painter(), Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), icon, color);
    response
}

/// Lets the window be resized from its edges and corners. Call at the end
/// of the frame, so the edges sit on top of everything else.
pub fn resize_edges(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    if maximized(&ctx) || ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let r = ctx.content_rect();
    let corner = GRIP * 2.0;
    use ResizeDirection::*;
    let zones = [
        (North, Rect::from_min_max(r.min + vec2(corner, 0.0), egui::pos2(r.max.x - corner, r.min.y + GRIP))),
        (South, Rect::from_min_max(egui::pos2(r.min.x + corner, r.max.y - GRIP), r.max - vec2(corner, 0.0))),
        (West, Rect::from_min_max(r.min + vec2(0.0, corner), egui::pos2(r.min.x + GRIP, r.max.y - corner))),
        (East, Rect::from_min_max(egui::pos2(r.max.x - GRIP, r.min.y + corner), r.max - vec2(0.0, corner))),
        (NorthWest, Rect::from_min_size(r.min, vec2(corner, corner))),
        (NorthEast, Rect::from_min_size(egui::pos2(r.max.x - corner, r.min.y), vec2(corner, corner))),
        (SouthWest, Rect::from_min_size(egui::pos2(r.min.x, r.max.y - corner), vec2(corner, corner))),
        (SouthEast, Rect::from_min_size(r.max - vec2(corner, corner), vec2(corner, corner))),
    ];
    for (direction, rect) in zones {
        let id = egui::Id::unique("window-resize").with(format!("{direction:?}"));
        let response = ui.interact(rect, id, Sense::drag());
        if response.hovered() || response.dragged() {
            ctx.set_cursor_icon(match direction {
                North | South => CursorIcon::ResizeVertical,
                East | West => CursorIcon::ResizeHorizontal,
                NorthWest | SouthEast => CursorIcon::ResizeNwSe,
                NorthEast | SouthWest => CursorIcon::ResizeNeSw,
            });
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}
