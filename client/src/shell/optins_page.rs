//! The sharing choices, asked once: shown instead of every page while there
//! is an opt-in (`services::optins`) the player wasn't asked about, after the
//! sign-in door and the first meeting. Nothing is ticked for them.

use banada_ui::{self as kit, space, text, text_strong};
use eframe::egui::{self, vec2, RichText};

use crate::services::{
    optins::{self, OptIn},
    settings::SettingsStore,
};

/// Widest the column of choices gets.
const WIDTH: f32 = 620.0;

/// The ticks, until they are saved.
#[derive(Default)]
pub struct Choices {
    ticked: Vec<&'static str>,
}

impl Choices {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut SettingsStore,
        asked: &[&'static OptIn],
    ) {
        let mut save = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(kit::look().ground)).show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                let side = ((ui.available_width() - WIDTH) / 2.0).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width().min(WIDTH));
                        kit::eyebrow(ui, "Your choice");
                        kit::script_title(ui, "What do you want to share?", 46.0);
                        ui.add_space(space::S);
                        ui.label(
                            RichText::new("These are all off. Tick only the ones you want, or none.")
                                .font(text(16.0))
                                .color(kit::pal::text_body()),
                        );
                        ui.add_space(space::L);
                        for o in asked {
                            self.choice(ui, settings, o);
                            ui.add_space(space::M);
                        }
                        ui.add_space(space::S);
                        ui.spacing_mut().item_spacing = vec2(space::M, space::M);
                        save = kit::primary_button(ui, "Save my choices", true);
                        ui.label(
                            RichText::new("You can change these any time in Settings > What friends can see.").color(kit::pal::muted()),
                        );
                    });
                });
            });
        });
        if save {
            settings.update(|s| {
                for o in asked {
                    (o.set)(s, self.ticked.contains(&o.id));
                }
                optins::mark_seen(s, asked);
            });
            self.ticked.clear();
            ui.ctx().request_repaint();
        }
    }

    fn choice(&mut self, ui: &mut egui::Ui, settings: &SettingsStore, o: &OptIn) {
        kit::card(ui, |ui| {
            let mut ticked = self.ticked.contains(&o.id);
            if ui
                .checkbox(
                    &mut ticked,
                    RichText::new(o.title)
                        .font(text_strong(15.0))
                        .color(kit::pal::text()),
                )
                .changed()
            {
                if ticked {
                    self.ticked.push(o.id);
                } else {
                    self.ticked.retain(|id| *id != o.id);
                }
            }
            ui.label(RichText::new(o.words).color(kit::pal::text_body()));
            if let Some(why) = (o.blocked)(settings.get()) {
                ui.label(RichText::new(why).color(kit::pal::muted()));
            }
        });
    }
}
