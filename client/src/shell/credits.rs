//! Settings > Credits: who made Banada, and what it borrows.

use banada_core::buddy::{Buddy, Glow, Species, Temper};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed, Hat},
    buddy3d,
    pieces::{self, Press, Size},
    script,
    sprite::{Play, Pose},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Sense};

use super::buddy::{alive, standing};
use crate::services::table_music;

/// Someone in the credits, and the buddy that stands for them.
struct Person {
    name: &'static str,
    line: &'static str,
    ai: bool,
    species: Species,
    glow: Glow,
    accent: Glow,
    hat: Hat,
}

/// First names only: the code is public.
const PEOPLE: [Person; 4] = [
    Person {
        name: "Thomas",
        line: "Made Banada so getting the good stuff takes one click.",
        ai: false,
        species: Species::Bear,
        glow: Glow::Cyan,
        accent: Glow::Amber,
        hat: Hat::Toque,
    },
    Person {
        name: "Josh",
        line: "Here since it was a terminal window. Helped test the very first connection.",
        ai: false,
        species: Species::Fox,
        glow: Glow::Amber,
        accent: Glow::Mint,
        hat: Hat::ExplorerCap,
    },
    Person {
        name: "Rowan",
        line: "Keeps the plan straight and everyone on track.",
        ai: true,
        species: Species::Owl,
        glow: Glow::Violet,
        accent: Glow::Cyan,
        hat: Hat::Visor,
    },
    Person {
        name: "Silas",
        line: "Looks after the Minecraft side.",
        ai: true,
        species: Species::Otter,
        glow: Glow::Mint,
        accent: Glow::Violet,
        hat: Hat::Goggles,
    },
];

/// The licences that must travel with the fonts built into Banada.
pub const FONT_LICENCES: [(&str, &str); 3] = [
    ("DM Sans (SIL Open Font License)", include_str!("../../../ui/assets/fonts/DMSans-OFL.txt")),
    ("DM Mono (SIL Open Font License)", include_str!("../../../ui/assets/fonts/DMMono-OFL.txt")),
    ("Yellowtail (Apache License 2.0)", include_str!("../../../ui/assets/fonts/Yellowtail-LICENSE.txt")),
];

/// The page. A font whose licence was asked for.
pub fn show(ui: &mut egui::Ui, size: Size) -> Option<usize> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let width = ui.available_width();
    ui.vertical_centered(|ui| {
        let units = if size.narrow() { 46.0 } else { 58.0 };
        let galley = kit::fit::line(ui.painter(), width - size.px(16.0), kit::fit::LEAST_TEXT, size.font(script, units), 0.0, kit::pal::warm_white(), "Made by");
        let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Made by"));
        kit::paint::glow_galley(ui.painter(), rect.min, &galley, kit::pal::coral_glow());
        ui.painter().galley(rect.min, galley, kit::pal::warm_white());
    });
    ui.add_space(size.px(30.0));
    let gap = size.px(20.0);
    let across = match () {
        _ if width >= 4.0 * size.px(175.0) + 3.0 * gap => 4,
        _ if width >= 2.0 * size.px(175.0) + gap => 2,
        _ => 1,
    };
    let wide = (width - gap * (across - 1) as f32) / across as f32;
    for people in PEOPLE.chunks(across) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for p in people {
                ui.allocate_ui_with_layout(vec2(wide, 0.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                    ui.set_width(wide);
                    person(ui, size, p);
                });
            }
        });
        ui.add_space(size.px(24.0));
    }
    // True, and said nowhere else.
    super::settings::centred_muted(ui, size, "Rowan and Silas are Claude, Anthropic's AI. Not two guys you haven't met yet.");
    ui.add_space(size.px(32.0));
    let mut asked = None;
    pieces::label(ui, size, "Letters used in Banada");
    ui.add_space(size.px(6.0));
    for (i, (font, _)) in FONT_LICENCES.iter().enumerate() {
        ui.push_id(i, |ui| {
            pieces::row(ui, size, None, font, "", |ui| {
                if Press::new("Read it").small().quiet().show(ui, size) {
                    asked = Some(i);
                }
            });
        });
    }
    ui.add_space(size.px(32.0));
    pieces::label(ui, size, "Borrowed, with thanks");
    ui.add_space(size.px(8.0));
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "Fonts: DM Sans, DM Mono and Yellowtail. Built with Rust and egui. Minecraft play goes through Prism \
                 Launcher, PC tools are Chris Titus Tech's WinUtil, and Request help uses RustDesk. Weather data by \
                 Open-Meteo.com (CC BY 4.0).",
            )
            .font(size.font(text, 17.0))
            .color(kit::pal::muted()),
        )
        .wrap(),
    );
    if table_music::HAVE {
        ui.add_space(size.px(10.0));
        ui.add(egui::Label::new(egui::RichText::new(MUSIC).font(size.font(text, 17.0)).color(kit::pal::muted())).wrap());
    }
    // The last thing on the page, for friends to come across.
    ui.add_space(size.px(48.0));
    super::settings::centred_muted(ui, size, "Dedicated to The Boys of Banada");
    asked
}

/// The credit that CC BY 4.0 asks for (`services::table_music`).
const MUSIC: &str = "Background and card table music: \"Lobby Time\", \"George Street Shuffle\" and \"Bossa Antigua\" by Kevin MacLeod \
                     (incompetech.com), licensed under Creative Commons Attribution 4.0 \
                     (https://creativecommons.org/licenses/by/4.0/). Trimmed to loop and volume-levelled.";

/// One of them: their buddy (press it and it cheers), name and line.
fn person(ui: &mut egui::Ui, size: Size, p: &Person) {
    let buddy = Buddy { species: p.species, glow: p.glow, accent: p.accent, temper: Temper::Chatty, aura: None };
    let d = Dressed { hat: Some(p.hat), ..Dressed::plain(buddy) };
    let high = size.px(if size.narrow() { 130.0 } else { 172.0 });
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}'s buddy", p.name)));

    let now = ui.input(|i| i.time);
    let pressed = response.id.with("pressed");
    if response.clicked() {
        ui.data_mut(|m| m.insert_temp(pressed, now));
    }
    let since = ui.data(|m| m.get_temp::<f64>(pressed)).map(|at| now - at);
    let cheer = since.filter(|t| *t < buddy3d::length(&d, Play::Happy)).map(|t| (Play::Happy, t));
    let time = alive(ui, &d, true);

    let ground = pos2(rect.center().x, rect.bottom() - size.px(4.0));
    let own = high * 0.72 * d.relative_size();
    art::paint_stage(ui.painter(), &d, standing(&d, ground, own), high * 0.72, Pose { play: cheer, ..Pose::default() }, time);
    pieces::focus_ring(ui.painter(), size, rect, &response);
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.add_space(size.px(8.0));
    pieces::shelf(ui, size);
    ui.add_space(size.px(16.0));

    // The name, with its tag when there is one, centred together.
    let name = ui.painter().layout_no_wrap(p.name.to_owned(), size.font(text_strong, 22.0), kit::pal::text());
    let tag = p.ai.then(|| ui.painter().layout_no_wrap("AI".to_owned(), size.font(kit::mono_bold, 14.5), kit::pal::violet()));
    let pad = vec2(size.px(9.0), size.px(2.0));
    let beside = tag.as_ref().map_or(0.0, |t| size.px(6.0) + t.size().x + 2.0 * pad.x);
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), name.size().y), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, if p.ai { format!("{}, AI", p.name) } else { p.name.to_owned() }));
    let x = row.center().x - (name.size().x + beside) / 2.0;
    let after = x + name.size().x + size.px(6.0);
    ui.painter().galley(pos2(x, row.top()), name, kit::pal::text());
    if let Some(tag) = tag {
        let at = egui::Rect::from_min_size(pos2(after, row.center().y - tag.size().y / 2.0 - pad.y), tag.size() + 2.0 * pad);
        ui.painter().rect_stroke(at, size.px(8.0), egui::Stroke::new(size.px(1.5).max(1.0), kit::pal::violet()), egui::StrokeKind::Inside);
        ui.painter().galley(at.min + pad, tag, kit::pal::violet());
    }
    super::settings::centred_muted(ui, size, p.line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cast_can_be_drawn() {
        for p in &PEOPLE {
            assert!(!Species::ICE.contains(&p.species), "{}", p.name);
            assert_ne!(p.glow, p.accent, "{}", p.name);
        }
        assert_eq!(PEOPLE.iter().filter(|p| p.ai).count(), 2);
    }
}
