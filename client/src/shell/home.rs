//! Home: a greeting, a card per feature, updates, then recent activity.

use banada_ui::{self as kit, human_size, paint, space, text, text_strong, Icon, Tone};
use eframe::egui::{self, RichText, Vec2};

use super::{activity::notification_row, page_frame, Nav, Page};
use crate::{
    features::{ContentUpdate, Cx, Feature},
    services::content::ContentChecks,
};

/// Feature cards are at least this wide; as many fit in a row as can.
const CARD_MIN_WIDTH: f32 = 260.0;
const CARD_HEIGHT: f32 = 168.0;
/// How many notifications Home shows.
const RECENT: usize = 5;

pub fn show(ui: &mut egui::Ui, features: &[Box<dyn Feature>], cx: &Cx, content: &ContentChecks) -> Option<Nav> {
    let mut nav = None;
    egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        kit::page_scroll(ui, |ui| {
            hero(ui, features, cx);
            ui.add_space(space::XL);

            if let Some(go) = feature_cards(ui, features) {
                nav = Some(go);
            }

            ui.add_space(space::XXL);
            if let Some(go) = updates_section(ui, features, content) {
                nav = Some(go);
            }

            ui.add_space(space::XXL);
            let ((), see_all) = kit::split_row(
                ui,
                |ui| kit::section_label(ui, "Recent activity"),
                |ui| !cx.notes.is_empty() && kit::link(ui, "See all", kit::ACCENT, true),
            );
            if see_all {
                nav = Some(Nav::Go(Page::Activity));
            }
            ui.add_space(space::S);
            if cx.notes.is_empty() {
                ui.label(
                    RichText::new("Nothing yet. Installs and other work will show up here.").color(kit::MUTED),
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
        });
    });
    nav
}

/// "Good evening" or the like, by the hour of the day.
pub fn greeting(hour: u16) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

/// The banner at the top: a greeting over a soft brand-coloured glow, and
/// how things stand (updates, work in progress).
fn hero(ui: &mut egui::Ui, features: &[Box<dyn Feature>], cx: &Cx) {
    let updates: usize = features.iter().map(|f| f.updates().len()).sum();
    let running = cx.tasks.running().count();
    let summary = match (updates, running) {
        (0, 0) => "Everything Banada can do for you, in one place. You're all set.".to_owned(),
        (0, n) => format!("{} working in the background.", kit::plural(n, "task")),
        (n, 0) => format!("{} waiting for you below.", kit::plural(n, "update")),
        (u, r) => format!("{} waiting below, {} working.", kit::plural(u, "update"), kit::plural(r, "task")),
    };

    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 132.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.add(
        egui::Shadow {
            offset: [0, 8],
            blur: 28,
            spread: 0,
            color: kit::ACCENT.gamma_multiply(0.10),
        }
        .as_shape(rect, kit::radius::CARD),
    );
    paint::gradient_rect(painter, rect, kit::radius::CARD as f32, false, |t| {
        kit::SELECTED_BG.lerp_to_gamma(kit::SURFACE, t)
    });
    // Light from the top right, kept inside the banner.
    let inside = painter.with_clip_rect(rect.shrink(1.0).intersect(painter.clip_rect()));
    paint::glow(&inside, rect.right_top() + egui::vec2(-80.0, 10.0), 260.0, kit::ACCENT_2.gamma_multiply(0.18));
    paint::glow(&inside, rect.left_bottom() + egui::vec2(120.0, 40.0), 220.0, kit::ACCENT.gamma_multiply(0.14));
    painter.rect_stroke(
        rect,
        kit::radius::CARD,
        egui::Stroke::new(1.0, kit::ACCENT.gamma_multiply(0.30)),
        egui::StrokeKind::Inside,
    );

    let inner = rect.shrink2(Vec2::new(space::XL, space::L));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.add_space(space::XS);
    let hello = greeting(crate::services::local_hour());
    child.label(RichText::new(hello).font(text_strong(30.0)).color(kit::TEXT));
    child.add_space(space::XS);
    child.label(RichText::new(summary).font(text(15.0)).color(kit::TEXT_BODY));
}

/// One card per feature, as many to a row as fit.
fn feature_cards(ui: &mut egui::Ui, features: &[Box<dyn Feature>]) -> Option<Nav> {
    let mut nav = None;
    let gap = space::M;
    let width = ui.available_width();
    let columns = (((width + gap) / (CARD_MIN_WIDTH + gap)).floor() as usize).clamp(1, features.len().max(1));
    let card_width = (width - gap * (columns - 1) as f32) / columns as f32;
    for row in features.iter().enumerate().collect::<Vec<_>>().chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, feature) in row {
                let card = feature.card();
                let mut pressed = false;
                let response = kit::clickable_card(ui, Vec2::new(card_width, CARD_HEIGHT), |ui, hover| {
                    // The icon, and at its right the card's own button, or an
                    // arrow that slides in on hover.
                    let ((), action) = kit::split_row(
                        ui,
                        |ui| {
                            kit::icon_tile(ui, feature.icon(), hover);
                        },
                        |ui| match &card.action {
                            Some(action) => kit::secondary_button(ui, action, true),
                            None => {
                                let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
                                if hover > 0.0 {
                                    let at = rect.translate(egui::vec2(-6.0 * (1.0 - hover), 10.0));
                                    paint::icon(ui.painter(), at, Icon::ChevronRight, kit::ACCENT.gamma_multiply(hover));
                                }
                                false
                            }
                        },
                    );
                    pressed = action;
                    ui.add_space(space::M);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&card.title).font(text_strong(18.0)).color(kit::TEXT));
                        if let Some((badge, tone)) = &card.badge {
                            kit::badge(ui, badge, *tone);
                        }
                    });
                    ui.add_space(2.0);
                    ui.add(egui::Label::new(RichText::new(&card.status).color(kit::TEXT_BODY)).truncate());
                });
                if pressed {
                    nav = Some(Nav::CardAction(*i));
                } else if response.clicked() {
                    nav = Some(Nav::Go(Page::Feature(*i)));
                }
            }
        });
        ui.add_space(gap);
    }
    nav
}

/// New versions of what the player has, each with its own button, and how
/// the last check for new content went.
fn updates_section(ui: &mut egui::Ui, features: &[Box<dyn Feature>], content: &ContentChecks) -> Option<Nav> {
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
            let check = kit::link(ui, "Check now", kit::ACCENT, !content.checking());
            ui.label(RichText::new(content.line()).color(kit::MUTED));
            check
        },
    );
    if check {
        nav = Some(Nav::CheckContent);
    }
    ui.add_space(space::S);
    if updates.is_empty() {
        ui.label(RichText::new("Everything you have is up to date.").color(kit::MUTED));
        return nav;
    }
    kit::card(ui, |ui| {
        for (n, (i, update)) in updates.iter().enumerate() {
            if n > 0 {
                ui.separator();
            }
            let ((), start) = kit::split_row(
                ui,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&update.name).font(text_strong(15.0)).color(kit::TEXT));
                        let versions = if update.installed_version.is_empty() {
                            update.available_version.clone()
                        } else {
                            format!("{} → {}", update.installed_version, update.available_version)
                        };
                        ui.label(RichText::new(versions).font(kit::mono(12.0)).color(kit::MUTED));
                    });
                    let mut line = update.summary.clone();
                    if let Some(bytes) = update.download_bytes {
                        if !line.is_empty() {
                            line.push_str(" · ");
                        }
                        line.push_str(&format!("{} to download", human_size(bytes)));
                    }
                    if !line.is_empty() {
                        ui.label(RichText::new(line).color(kit::TEXT_BODY));
                    }
                    if let Some(problem) = &update.problem {
                        ui.label(RichText::new(problem).color(kit::ERROR));
                    }
                },
                |ui| match &update.busy {
                    Some(busy) => {
                        ui.label(RichText::new(busy).color(kit::MUTED));
                        false
                    }
                    None => {
                        let label = if update.problem.is_some() { "Retry" } else { update.action.as_str() };
                        kit::primary_button(ui, label, true)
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

#[cfg(test)]
mod tests {
    #[test]
    fn the_greeting_follows_the_clock() {
        assert_eq!(super::greeting(4), "Good evening");
        assert_eq!(super::greeting(5), "Good morning");
        assert_eq!(super::greeting(12), "Good afternoon");
        assert_eq!(super::greeting(18), "Good evening");
    }
}
