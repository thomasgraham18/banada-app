//! Settings > Credits: who made Banada, and what it borrows.

use banada_core::buddy::{Buddy, Glow, Species, Temper};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed, Hat},
    buddy3d, space,
    sprite::{Play, Pose},
    text_strong,
};
use eframe::egui::{self, pos2, vec2, Rect, RichText, Sense};

use super::buddy::{alive, standing};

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
const FONT_LICENCES: [(&str, &str); 3] = [
    (
        "DM Sans (SIL Open Font License)",
        include_str!("../../../ui/assets/fonts/DMSans-OFL.txt"),
    ),
    (
        "DM Mono (SIL Open Font License)",
        include_str!("../../../ui/assets/fonts/DMMono-OFL.txt"),
    ),
    (
        "Yellowtail (Apache License 2.0)",
        include_str!("../../../ui/assets/fonts/Yellowtail-LICENSE.txt"),
    ),
];

/// A buddy's square, and the height of the picture it stands in.
const BUDDY: f32 = 112.0;
const STAGE: f32 = 150.0;
/// Narrower than this a person doesn't get their own quarter of the row.
const FOUR_ACROSS: f32 = 720.0;

pub fn show(ui: &mut egui::Ui) {
    kit::card(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Made by")
                    .font(kit::script(34.0))
                    .color(kit::accent()),
            );
        });
        ui.add_space(space::S);
        let across = if ui.available_width() < FOUR_ACROSS {
            2
        } else {
            4
        };
        for (row, people) in PEOPLE.chunks(across).enumerate() {
            if row > 0 {
                ui.add_space(space::L);
            }
            ui.columns(across, |sides| {
                for (side, p) in sides.iter_mut().zip(people) {
                    person(side, p);
                }
            });
        }
        ui.add_space(space::L);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(
                    "Rowan and Silas are Claude, Anthropic's AI. Not two guys you haven't met yet.",
                )
                .color(kit::pal::muted()),
            );
        });
    });
    ui.add_space(space::M);
    borrowed_card(ui);
}

/// One of them: their buddy (press it and it cheers), name and line.
fn person(ui: &mut egui::Ui, p: &Person) {
    let buddy = Buddy {
        species: p.species,
        glow: p.glow,
        accent: p.accent,
        temper: Temper::Chatty,
        aura: None,
    };
    let d = Dressed {
        hat: Some(p.hat),
        ..Dressed::plain(buddy)
    };
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), STAGE), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}'s buddy", p.name))
    });
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

    let now = ui.input(|i| i.time);
    let pressed = response.id.with("pressed");
    if response.clicked() {
        ui.data_mut(|m| m.insert_temp(pressed, now));
    }
    let since = ui.data(|m| m.get_temp::<f64>(pressed)).map(|at| now - at);
    let cheer = since
        .filter(|t| *t < buddy3d::length(&d, Play::Happy))
        .map(|t| (Play::Happy, t));
    let time = alive(ui, &d, true);

    let ground = pos2(rect.center().x, rect.bottom() - 10.0);
    let own = BUDDY * d.relative_size();
    art::paint_stage(
        ui.painter(),
        &d,
        standing(&d, ground, own),
        BUDDY,
        Pose {
            play: cheer,
            ..Pose::default()
        },
        time,
    );
    // Its own little patch of ice.
    ui.painter().hline(
        Rect::from_center_size(ground, vec2(96.0, 0.0)).x_range(),
        ground.y + 3.0,
        egui::Stroke::new(1.5, kit::accent().gamma_multiply(0.6)),
    );

    ui.vertical_centered(|ui| {
        ui.horizontal(|ui| {
            // Centre the name, with its tag when there is one.
            let name = ui
                .painter()
                .layout_no_wrap(p.name.to_owned(), text_strong(17.0), kit::pal::text())
                .size()
                .x;
            let tag = if p.ai {
                ui.spacing().item_spacing.x + 18.0
            } else {
                0.0
            };
            ui.add_space(((ui.available_width() - name - tag) / 2.0).max(0.0));
            ui.label(
                RichText::new(p.name)
                    .font(text_strong(17.0))
                    .color(kit::pal::text()),
            );
            if p.ai {
                ui.label(
                    RichText::new("AI")
                        .font(kit::mono(12.0))
                        .color(kit::pal::violet()),
                );
            }
        });
        ui.label(RichText::new(p.line).color(kit::pal::text_body()));
    });
}

/// Other people's work inside Banada, and the licences to go with it.
fn borrowed_card(ui: &mut egui::Ui) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new("Borrowed, with thanks")
                .font(text_strong(15.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        ui.label(
            RichText::new(
                "Fonts: DM Sans, DM Mono and Yellowtail. Built with Rust and egui. Minecraft play goes through Prism \
                 Launcher, PC tools are Chris Titus Tech's WinUtil, and Request help uses RustDesk.",
            )
            .color(kit::pal::text_body()),
        );
        let id = ui.make_persistent_id("font-licences");
        let mut open: bool = ui.data(|d| d.get_temp(id).unwrap_or(false));
        if kit::link(
            ui,
            if open {
                "Hide the font licences"
            } else {
                "Read the font licences"
            },
            kit::accent(),
            true,
        ) {
            open = !open;
            ui.data_mut(|d| d.insert_temp(id, open));
        }
        if open {
            for (font, text) in FONT_LICENCES {
                ui.add_space(space::S);
                ui.label(
                    RichText::new(font)
                        .font(text_strong(14.0))
                        .color(kit::pal::text()),
                );
                ui.label(
                    RichText::new(text)
                        .font(kit::mono(11.0))
                        .color(kit::pal::muted()),
                );
            }
        }
    });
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
