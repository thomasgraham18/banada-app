//! "Who they are", the pretend friend's last tab: their name and role, what
//! has happened to them already, and whether they hatch their own buddy.

use banada_admin::accounts::ChosenRole;
use eframe::egui::{self, pos2, vec2, Align, Rect, Sense, Stroke, StrokeKind};

use super::{
    pretend::{ready_made, Pretend, AGES},
    style::{self, Btn, K},
    Shown,
};

/// A row with a line under it; `draw` gets its rect.
fn row(ui: &mut egui::Ui, k: K, high: f32, draw: impl FnOnce(&mut egui::Ui, Rect)) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), k.l(high)), Sense::hover());
    style::rule(ui.painter(), rect.x_range(), rect.bottom());
    draw(ui, rect);
}

/// A box that opens a list, at the right of its row.
fn pick(ui: &mut egui::Ui, k: K, row: Rect, name: &str, shown: &str, list: impl FnOnce(&mut egui::Ui)) {
    k.text(ui.painter(), pos2(row.left(), row.center().y), Align::Min, 15.0, style::TX, name);
    let wide = k.l(240.0).min(row.width() * 0.6);
    let rect = Rect::from_min_size(pos2(row.right() - wide, row.center().y - k.l(19.0)), vec2(wide, k.l(38.0)));
    let response = ui.interact(rect, ui.scope_id().with(("pick", name)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("{name}: {shown}")));
    let painter = ui.painter();
    let edge = if response.hovered() || response.has_focus() { style::CY } else { style::EDGE };
    painter.rect_stroke(rect, k.l(10.0), Stroke::new(k.l(1.5).max(1.0), edge), StrokeKind::Inside);
    k.line(painter, pos2(rect.left() + k.l(12.0), rect.center().y), Align::Min, banada_ui::mono_bold, 16.0, 0.0, style::TX, wide - k.l(40.0), shown);
    let tip = pos2(rect.right() - k.l(16.0), rect.center().y + k.l(3.0));
    painter.line(vec![tip + k.v(-5.0, -5.0), tip, tip + k.v(5.0, -5.0)], Stroke::new(k.l(2.0).max(1.0), style::TX));
    egui::Popup::menu(&response).width(wide).show(list);
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

pub fn draw(ui: &mut egui::Ui, s: &Shown, p: &mut Pretend) {
    let k = s.k;
    style::head(ui, k, "Who they are", "A pretend site on this PC. Friends and Discord hear nothing of it");
    row(ui, k, 60.0, |ui, rect| {
        k.text(ui.painter(), pos2(rect.left(), rect.center().y), Align::Min, 15.0, style::TX, "Name");
        let wide = k.l(240.0).min(rect.width() * 0.6);
        let at = Rect::from_min_size(pos2(rect.right() - wide, rect.center().y - k.l(19.0)), vec2(wide, k.l(38.0)));
        let id = ui.scope_id().with("pretend-name");
        style::field(ui, k, at, id, &mut p.persona.name, "Name", "", false, 32);
    });
    let roles: Vec<ChosenRole> = p.roles.clone();
    row(ui, k, 60.0, |ui, rect| {
        let shown = p.persona.role.as_ref().map_or_else(|| "No role".to_owned(), |r| r.name.clone());
        pick(ui, k, rect, "Discord role", &shown, |ui| {
            ui.selectable_value(&mut p.persona.role, None, "No role");
            for role in &roles {
                ui.selectable_value(&mut p.persona.role, Some(role.clone()), &role.name);
            }
        });
    });
    let switch = |ui: &mut egui::Ui, on: &mut bool, words: &str| {
        row(ui, k, 50.0, |ui, rect| {
            if style::switch(ui, k, rect, *on, words, words) {
                *on = !*on;
            }
        });
    };
    switch(ui, &mut p.persona.signed_in, "Already signed in when Banada opens");
    switch(ui, &mut p.persona.let_in, "You have already let them in");
    switch(ui, &mut p.persona.access_control, "Only people you let in get packs");
    switch(ui, &mut p.hatch, "They hatch a buddy themselves");
    if p.hatch {
        row(ui, k, 60.0, |ui, rect| {
            let age = AGES.iter().find(|(_, n)| *n == p.persona.points).map_or(AGES[0].0, |(name, _)| name);
            pick(ui, k, rect, "Their buddy, once hatched", age, |ui| {
                for (name, points) in AGES {
                    ui.selectable_value(&mut p.persona.points, points, name);
                }
            });
        });
    }
    style::after(ui, k);

    style::head(ui, k, "Ready-made friends", "");
    let all = ready_made(&p.roles);
    let how = style::SMALL_BUTTON;
    let top = ui.cursor().min;
    let (mut x, mut y) = (top.x, top.y);
    let right = top.x + ui.available_width();
    for (label, persona) in all {
        let wide = style::button_width(ui.painter(), k, how, &label);
        if x + wide > right && x > top.x {
            (x, y) = (top.x, y + k.l(44.0));
        }
        let at = Rect::from_min_size(pos2(x, y), vec2(wide, k.l(36.0)));
        if style::button(ui, k, at, Btn::Quiet, how, &label, &label).clicked() {
            p.persona = persona;
        }
        x += wide + k.l(10.0);
    }
    ui.allocate_rect(Rect::from_min_max(top, pos2(right, y + k.l(36.0))), Sense::hover());

    if p.waiting() {
        ui.add_space(k.l(14.0));
        let (rect, _) = ui.allocate_exact_size(vec2(style::button_width(ui.painter(), k, how, "Let them in now"), k.l(36.0)), Sense::hover());
        if style::button(ui, k, rect, Btn::Line(style::CY), how, "Let them in now", "Let them in now").clicked() {
            p.let_in();
        }
    }
    if let Some((note, bad)) = p.note.clone() {
        ui.add_space(k.l(14.0));
        let at = ui.cursor().min;
        let high = k.say(ui, at, ui.available_width(), 15.0, if bad { style::AM } else { style::MI }, &note);
        ui.allocate_space(vec2(1.0, high));
    }
}
