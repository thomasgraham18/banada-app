//! A page with no table on it (a lobby, how a game ended, an explainer, a
//! board): one column in the middle as large as the tables are. Sizes are given in units, a point each in a small window.

use eframe::egui::{Layout, UiBuilder};

use super::*;

/// The room a page is written for at its smallest, in points.
pub(in crate::shell) const PAGE: Vec2 = Vec2::new(760.0, 560.0);
/// How large a page is written in a 1080 high window (`fit::comfort`).
const PAGE_AT: f32 = 1.05;

impl Stage {
    /// The sheet of a page in `rect` that is written for `least` points.
    pub fn page(ctx: &egui::Context, rect: Rect, least: Vec2) -> Stage {
        let u = (rect.width() / least.x)
            .min(rect.height() / least.y)
            .min(PAGE_AT * fit::comfort(ctx))
            .max(1.0);
        Stage {
            frame: rect,
            small: false,
            u,
            w: rect.width() / u,
            h: rect.height() / u,
        }
    }
}

/// A scrolling page in `rect`, in the middle of it top to bottom while it fits.
pub(in crate::shell) fn on_page<R>(
    ui: &mut egui::Ui,
    rect: Rect,
    least: Vec2,
    salt: &str,
    add: impl FnOnce(&mut egui::Ui, &Stage) -> R,
) -> R {
    let page = Stage::page(ui.ctx(), rect, least);
    let mut child = ui.new_child(UiBuilder::new().id_salt(salt).max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    kit::page_scroll(&mut child, |ui| {
        let id = ui.scope_id().with("page-height");
        let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(rect.height());
        let spare = rect.height() - last - kit::PAGE_MARGIN_TOP - space::XL;
        ui.add_space((spare / 2.0).max(0.0));
        ui.spacing_mut().item_spacing = vec2(space::S, space::XS) * page.u;
        let inner = ui.vertical(|ui| add(ui, &page));
        let high = inner.response.rect.height();
        if (high - last).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, high));
            ui.ctx().request_discard("a page changed height");
            ui.ctx().request_repaint();
        }
        inner.inner
    })
}

/// A column `units` wide in the middle, everything in it centred.
pub(in crate::shell) fn column<R>(
    ui: &mut egui::Ui,
    page: &Stage,
    units: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let all = ui.available_rect_before_wrap();
    let wide = page.len(units).min(all.width());
    let room = Rect::from_min_size(
        pos2(all.center().x - wide / 2.0, all.top()),
        vec2(wide, f32::INFINITY),
    );
    let builder = UiBuilder::new()
        .id_salt("column")
        .max_rect(room)
        .layout(Layout::top_down(egui::Align::Center));
    ui.scope_builder(builder, |ui| {
        ui.set_width(wide);
        add(ui)
    })
    .inner
}

pub(in crate::shell) fn gap(ui: &mut egui::Ui, page: &Stage, units: f32) {
    ui.add_space(page.len(units));
}

/// A sentence, wrapped.
pub(in crate::shell) fn say(
    ui: &mut egui::Ui,
    page: &Stage,
    words: &str,
    units: f32,
    color: Color32,
) {
    ui.add(
        egui::Label::new(
            RichText::new(words)
                .font(text(page.len(units)))
                .color(color),
        )
        .wrap(),
    );
}

/// A sentence that matters.
pub(in crate::shell) fn say_strong(
    ui: &mut egui::Ui,
    page: &Stage,
    words: &str,
    units: f32,
    color: Color32,
) {
    ui.add(
        egui::Label::new(
            RichText::new(words)
                .font(text_strong(page.len(units)))
                .color(color),
        )
        .wrap(),
    );
}

/// Small mono capitals over what follows.
pub(in crate::shell) fn heading(ui: &mut egui::Ui, page: &Stage, words: &str, color: Color32) {
    kit::mono_label(ui, words, page.len(13.0), color, 0.18);
}

/// A heading in the neon script.
pub(in crate::shell) fn title(ui: &mut egui::Ui, page: &Stage, words: &str) {
    kit::script_title(ui, words, page.len(42.0));
}

/// How a page's button looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell) enum Weight {
    /// The one call to action: filled coral.
    Main,
    Other,
}

/// A button `wide` units wide. True: pressed.
#[allow(clippy::too_many_arguments)]
pub(in crate::shell) fn button(
    ui: &mut egui::Ui,
    page: &Stage,
    name: &str,
    line: &str,
    weight: Weight,
    enabled: bool,
    wide: f32,
    moves: bool,
) -> bool {
    let main = weight == Weight::Main;
    let tall = match (line.is_empty(), main) {
        (true, false) => 40.0,
        (true, true) => 54.0,
        _ => 70.0,
    };
    let size = vec2(page.len(wide).min(ui.available_width()), page.len(tall));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let color = if main {
        kit::pal::coral()
    } else {
        kit::pal::cyan()
    };
    let action = Action::new(name, line, color);
    let action = if main {
        action.lit().sizes(22.0, 14.0)
    } else {
        action.sizes(14.0, 13.0)
    };
    ui.add_enabled_ui(enabled, |ui| action_button(ui, page, rect, &action, moves))
        .inner
}

/// The top row's switch, as a row of a page. Returns a newly picked one.
pub(in crate::shell) fn choice_row(
    ui: &mut egui::Ui,
    page: &Stage,
    names: &[&str],
    chosen: usize,
) -> Option<usize> {
    let tall = switch_type(page).font.size * 2.3;
    let wide: f32 = switch_widths(ui.painter(), page, names).iter().sum();
    let (rect, _) = ui.allocate_exact_size(vec2(wide, tall), Sense::hover());
    switch(ui, page, rect.left_center(), names, names, chosen)
}

/// One line of a board: a buddy's head, a name and what it came to.
pub(in crate::shell) fn score_row(
    ui: &mut egui::Ui,
    page: &Stage,
    wide: f32,
    name: &str,
    buddy: &Dressed,
    score: &str,
    color: Color32,
) {
    let k = page.u;
    let (row, _) = ui.allocate_exact_size(
        vec2(page.len(wide).min(ui.available_width()), 46.0 * k),
        Sense::hover(),
    );
    let painter = ui.painter();
    kit::buddy3d::paint_head(
        painter,
        buddy,
        Rect::from_center_size(
            row.left_center() + vec2(18.0 * k, 0.0),
            Vec2::splat(34.0 * k),
        ),
        1.0,
    );
    let words = painter.layout_job(kit::spaced_job(
        &score.to_uppercase(),
        mono(13.0 * k),
        color,
        0.14,
    ));
    let size = words.size();
    kit::paint::text_elided(
        painter,
        row.left_center() + vec2(46.0 * k, 0.0),
        name,
        kit::text_medium(15.0 * k),
        kit::pal::text(),
        row.width() - size.x - 58.0 * k,
    );
    painter.galley(
        row.right_center() - vec2(size.x, size.y / 2.0),
        words,
        color,
    );
    painter.hline(
        row.x_range(),
        row.bottom() - 0.5,
        Stroke::new(1.0, kit::look().line),
    );
    named(ui, row, &format!("{name}: {score}"));
}
