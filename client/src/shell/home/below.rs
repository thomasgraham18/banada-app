//! What both Homes show under their top: the welcome back, Wrapped's parcel,
//! the owner's message, the packs to play or the first-run guide, updates and
//! recent activity.

use banada_ui::{self as kit, human_size, space, text, text_strong, Tone};
use eframe::egui::{self, RichText, Vec2};

use super::super::{activity::notification_row, Nav};
use crate::{
    features::{ContentUpdate, Cx, Feature, GuideStep, Playable},
    services::content::ContentChecks,
};

/// How many notifications Home shows.
const RECENT: usize = 5;

/// What waited, in one place, for someone back after a long while. True: put
/// it away. It says nothing about how long it was.
pub(super) fn welcome_card(ui: &mut egui::Ui, name: &str, cx: &Cx) -> bool {
    let mut done = false;
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Welcome back")
                .font(text_strong(18.0))
                .color(kit::pal::amber()),
        );
        ui.label(
            RichText::new(format!("{name} is glad to see you."))
                .font(text(14.0))
                .color(kit::pal::text()),
        );
        for note in cx.notes.newest_first().take(RECENT) {
            ui.label(
                RichText::new(format!("\u{2022} {}", note.title))
                    .font(text(14.0))
                    .color(kit::pal::text()),
            );
        }
        ui.add_space(space::S);
        done = kit::secondary_button(ui, "Okay", true);
    });
    ui.add_space(space::M);
    done
}

/// The wrapped parcel, while it is the season. True: unwrap it. In a short
/// window it is one low row, and the rest of its words are its tip.
pub(super) fn wrapped_card(ui: &mut egui::Ui, buddy: &str, cards: usize, short: bool) -> bool {
    let inside = match cards {
        1 => "One card".to_owned(),
        2 => "Two cards".to_owned(),
        3 => "Three cards".to_owned(),
        4 => "Four cards".to_owned(),
        n => format!("{n} cards"),
    };
    let words = format!(
        "{buddy} kept a little of this first winter. {inside}, under a minute, and nothing in it leaves this PC unless \
         you choose to show it."
    );
    let mut open = false;
    if short {
        kit::card_frame()
            .inner_margin(egui::Margin::symmetric(space::M as i8, space::S as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
                    kit::buddy::paint_gift(ui.painter(), rect.shrink(2.0));
                    ui.add_space(space::S);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        kit::mono_label(
                            ui,
                            "Banada Wrapped \u{b7} until January 31",
                            10.0,
                            kit::pal::amber(),
                            0.18,
                        );
                        kit::script_title(ui, "Something came for you", 24.0).on_hover_text(&words);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        open = kit::primary_button(ui, "Unwrap \u{2192}", true);
                    });
                });
            });
        return open;
    }
    kit::card(ui, |ui| {
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(84.0), egui::Sense::hover());
            kit::buddy::paint_gift(ui.painter(), rect.shrink(4.0));
            ui.add_space(space::M);
            ui.vertical(|ui| {
                kit::mono_label(
                    ui,
                    "Banada Wrapped \u{b7} 2026",
                    12.0,
                    kit::pal::amber(),
                    0.25,
                );
                kit::script_title(ui, "Something came for you", 34.0);
                ui.label(
                    RichText::new(words)
                        .font(text(15.0))
                        .color(kit::pal::text()),
                );
                ui.add_space(space::S);
                ui.horizontal(|ui| {
                    open = kit::primary_button(ui, "Unwrap \u{2192}", true);
                    ui.add_space(space::M);
                    kit::mono_label(ui, "Here until January 31", 11.0, kit::pal::muted(), 0.14);
                });
            });
        });
    });
    open
}

/// The owner's message to everyone ("Server restarts Friday 8pm"), from
/// the signed pack list.
pub(super) fn owner_message(ui: &mut egui::Ui, message: &str, owner: Option<&str>) {
    let label = match owner {
        Some(name) => format!("A message from {name}"),
        None => "A message from the server".to_owned(),
    };
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        kit::mono_label(ui, &label, 12.0, kit::accent(), 0.15);
        ui.add_space(space::XS);
        ui.label(
            RichText::new(message)
                .font(text(15.0))
                .color(kit::pal::text()),
        );
    });
}

/// "Play": one row per installed pack that can start from here, when there
/// are several (the first is also the bar under the bear).
pub(super) fn play_section(
    ui: &mut egui::Ui,
    playables: &[(usize, Playable)],
    coral: bool,
    short: bool,
) -> Option<Nav> {
    let mut nav = None;
    kit::section_label(ui, "Play");
    ui.add_space(if short { space::XS } else { space::S });
    // A thinner frame in a short window, so the button is higher up.
    let frame = kit::card_frame();
    let frame = if short {
        frame.inner_margin(egui::Margin::symmetric(space::L as i8, space::S as i8))
    } else {
        frame
    };
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = if short { space::XS } else { kit::CARD_LINE_GAP };
        for (n, (i, play)) in playables.iter().enumerate() {
            if n > 0 {
                ui.add_space(space::S);
                kit::divider(ui);
                ui.add_space(space::S);
            }
            let ((), pressed) = kit::split_row(
                ui,
                |ui| {
                    ui.label(
                        RichText::new(&play.name)
                            .font(text_strong(18.0))
                            .color(kit::pal::text()),
                    );
                    ui.add_space(space::XS);
                    ui.label(RichText::new(&play.detail).color(kit::pal::muted()));
                    if let Some((line, problem)) = &play.status {
                        let color = if *problem {
                            kit::pal::error()
                        } else {
                            kit::pal::text_body()
                        };
                        ui.label(RichText::new(line).color(color));
                    }
                },
                |ui| {
                    let label = if play.update {
                        "Update and play"
                    } else {
                        "Play"
                    };
                    if n == 0 && coral {
                        kit::primary_button(ui, label, play.ready)
                    } else {
                        kit::secondary_button(ui, label, play.ready)
                    }
                },
            );
            if pressed {
                nav = Some(Nav::Play(*i, play.entry_id.clone()));
            }
        }
    });
    nav
}

/// The first run: the few steps from nothing to playing, with what's done
/// ticked off. True when the button to the feature's page is pressed.
pub(super) fn guide_section(
    ui: &mut egui::Ui,
    feature: &str,
    steps: &[GuideStep],
    coral: bool,
) -> bool {
    kit::section_label(ui, "Get started");
    ui.add_space(space::S);
    let mut open = false;
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        for (n, step) in steps.iter().enumerate() {
            if n > 0 {
                ui.add_space(space::M);
            }
            ui.horizontal(|ui| {
                let (mark, color) = if step.done {
                    ("DONE".to_owned(), kit::pal::mint())
                } else {
                    (format!("{:02}", n + 1), kit::accent())
                };
                ui.add_sized(
                    [48.0, 18.0],
                    egui::Label::new(RichText::new(mark).font(kit::mono(12.0)).color(color)),
                );
                ui.vertical(|ui| {
                    let title_color = if step.done {
                        kit::pal::muted()
                    } else {
                        kit::pal::text()
                    };
                    ui.label(
                        RichText::new(&step.title)
                            .font(kit::text_medium(16.0))
                            .color(title_color),
                    );
                    ui.label(RichText::new(&step.detail).color(kit::pal::text_body()));
                });
            });
        }
        ui.add_space(space::L);
        let label = format!("Open {feature}");
        open = if coral {
            kit::primary_button(ui, &label, true)
        } else {
            kit::secondary_button(ui, &label, true)
        };
    });
    open
}

/// New versions of what the player has, each with its own button, and how
/// the last check for new content went.
fn updates_section(
    ui: &mut egui::Ui,
    features: &[Box<dyn Feature>],
    content: &ContentChecks,
) -> Option<Nav> {
    let mut nav = None;
    let updates: Vec<(usize, ContentUpdate)> = features
        .iter()
        .enumerate()
        .flat_map(|(i, f)| f.updates().into_iter().map(move |u| (i, u)))
        .collect();
    let ((), check) = kit::split_row(
        ui,
        |ui| {
            ui.horizontal(|ui| {
                kit::section_label(ui, "Updates");
                if !updates.is_empty() {
                    kit::badge(ui, &updates.len().to_string(), Tone::Accent);
                }
            });
        },
        |ui| {
            let check = kit::link(ui, "Check now", kit::accent(), !content.checking());
            ui.label(RichText::new(content.line()).color(kit::pal::muted()));
            check
        },
    );
    if check {
        nav = Some(Nav::CheckContent);
    }
    ui.add_space(space::S);
    if updates.is_empty() {
        ui.label(RichText::new("Everything you have is up to date.").color(kit::pal::muted()));
        return nav;
    }
    kit::card(ui, |ui| {
        for (n, (i, update)) in updates.iter().enumerate() {
            if n > 0 {
                ui.add_space(space::S);
                kit::divider(ui);
                ui.add_space(space::S);
            }
            let ((), start) = kit::split_row(
                ui,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(&update.name)
                                .font(kit::text_medium(16.0))
                                .color(kit::pal::text()),
                        );
                        let versions = if update.installed_version.is_empty() {
                            update.available_version.clone()
                        } else {
                            format!(
                                "{} → {}",
                                update.installed_version, update.available_version
                            )
                        };
                        ui.label(
                            RichText::new(versions)
                                .font(kit::mono(12.0))
                                .color(kit::pal::muted()),
                        );
                    });
                    let mut line = update.summary.clone();
                    if let Some(bytes) = update.download_bytes {
                        if !line.is_empty() {
                            line.push_str(" · ");
                        }
                        line.push_str(&format!("{} to download", human_size(bytes)));
                    }
                    if !line.is_empty() {
                        ui.label(RichText::new(line).color(kit::pal::text_body()));
                    }
                    if let Some(notes) = &update.notes {
                        ui.label(
                            RichText::new(format!("What's new: {notes}")).color(kit::pal::text()),
                        );
                    }
                    if let Some(problem) = &update.problem {
                        ui.label(RichText::new(problem).color(kit::pal::error()));
                    }
                },
                |ui| match &update.busy {
                    Some(busy) => {
                        ui.label(RichText::new(busy).color(kit::pal::muted()));
                        false
                    }
                    None => {
                        // A row action, not the screen's one call to action.
                        let label = if update.problem.is_some() {
                            "Retry"
                        } else {
                            update.action.as_str()
                        };
                        kit::secondary_button(ui, label, true)
                    }
                },
            );
            if start {
                nav = Some(Nav::StartUpdate(*i, update.entry_id.clone()));
            }
        }
    });
    nav
}

/// The last few notifications. True: see them all.
fn recent(ui: &mut egui::Ui, cx: &Cx) -> bool {
    let ((), see_all) = kit::split_row(
        ui,
        |ui| kit::section_label(ui, "Recent activity"),
        |ui| !cx.notes.is_empty() && kit::link(ui, "See all", kit::accent(), true),
    );
    ui.add_space(space::S);
    if cx.notes.is_empty() {
        ui.label(
            RichText::new("Nothing yet. Installs and other work will show up here.")
                .color(kit::pal::muted()),
        );
    } else {
        kit::card(ui, |ui| {
            for (i, note) in cx.notes.newest_first().take(RECENT).enumerate() {
                if i > 0 {
                    ui.separator();
                }
                notification_row(ui, note);
            }
        });
    }
    see_all
}

/// Updates beside recent activity on a wide screen. `to_updates`: scroll to
/// the list.
pub(super) fn updates_and_recent(
    ui: &mut egui::Ui,
    features: &[Box<dyn Feature>],
    content: &ContentChecks,
    cx: &Cx,
    to_updates: bool,
) -> Option<Nav> {
    let mut nav = None;
    kit::split_wide(ui, 1100.0, 0.5, |ui, side| {
        if side == kit::Side::Left {
            let updates = ui.scope(|ui| updates_section(ui, features, content));
            if let Some(go) = updates.inner {
                nav = Some(go);
            }
            if to_updates {
                updates.response.scroll_to_me(Some(egui::Align::Center));
            }
        } else if recent(ui, cx) {
            nav = Some(Nav::Go(super::super::Page::Activity));
        }
    });
    nav
}
