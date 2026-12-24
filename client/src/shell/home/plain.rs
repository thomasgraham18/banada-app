//! Home while the player has no buddy yet: the sleeping bear, the bar to play
//! from, a greeting, the steps or packs, a card per feature.

use banada_ui::{self as kit, paint, space, text, text_strong, Icon};
use eframe::egui::{self, RichText, Vec2};

use super::{below, greeting, Home};
use crate::{
    features::{Feature, Playable},
    shell::{buddy, page_frame, sign_in, Nav, Page},
};

/// Feature cards are at least this wide; as many fit in a row as can.
const CARD_MIN_WIDTH: f32 = 260.0;
const CARD_HEIGHT: f32 = 168.0;
/// A window lower than this has Home drawn tighter, so that the first thing to
/// do is in sight without scrolling.
const SHORT: f32 = 760.0;

pub(super) fn show(ui: &mut egui::Ui, home: &mut Home) -> Option<Nav> {
    let mut nav = None;
    let Home {
        features,
        cx,
        content,
        buddy,
        account,
        parcel,
        playables,
        ..
    } = home;
    let (features, content, parcel) = (*features, *content, *parcel);
    egui::CentralPanel::default()
        .frame(page_frame())
        .show(ui, |ui| {
            let height = ui.ctx().content_rect().height();
            let (short, k) = (height < SHORT, buddy::scene_scale(height));
            kit::page_scroll(ui, |ui| {
                buddy::empty_scene(ui, k);
                // Play is right under the bear, in sight without scrolling.
                let mut to_the_rest = false;
                if let Some((i, play)) = playables.first() {
                    match play_bar(ui, play, playables.len() - 1, parcel.is_none(), short) {
                        Some(Bar::Play) => nav = Some(Nav::Play(*i, play.entry_id.clone())),
                        Some(Bar::More) => to_the_rest = true,
                        None => {}
                    }
                }
                if buddy.welcome && below::welcome_card(ui, &cx.settings.get().buddy.name, cx) {
                    buddy.welcome = false;
                }
                if let Some(cards) = parcel {
                    ui.add_space(if short { space::S } else { space::M });
                    if below::wrapped_card(ui, &cx.settings.get().buddy.name, cards, short) {
                        nav = Some(Nav::Unwrap);
                    }
                }
                hero(ui, short);
                ui.add_space(if short { space::S } else { space::XL });
                if let Some(message) = content.message() {
                    below::owner_message(ui, message, content.owner());
                    ui.add_space(space::XL);
                }

                // A returning player wants to start the game; a new one needs the way there.
                // One pack is all in the bar; more are listed here.
                if playables.len() > 1 {
                    let section = ui.scope(|ui| below::play_section(ui, playables, false, short));
                    if let Some(go) = section.inner {
                        nav = Some(go);
                    }
                    if to_the_rest {
                        section.response.scroll_to_me(Some(egui::Align::Center));
                    }
                    ui.add_space(space::XXL);
                } else if !playables.is_empty() {
                    // The bar is the whole of it.
                } else if let Some((i, steps)) = features
                    .iter()
                    .enumerate()
                    .find_map(|(i, f)| f.guide().map(|g| (i, g)))
                {
                    if below::guide_section(ui, features[i].title(), &steps, parcel.is_none()) {
                        nav = Some(Nav::Go(Page::Feature(i)));
                    }
                    ui.add_space(space::XXL);
                }

                sign_in::home_card(ui, account);
                ui.add_space(space::XXL);
                if let Some(go) = feature_cards(ui, features) {
                    nav = Some(go);
                }

                ui.add_space(space::XL);
                let show_updates = std::mem::take(&mut buddy.show_updates);
                if let Some(go) = below::updates_and_recent(ui, features, content, cx, show_updates)
                {
                    nav = Some(go);
                }
            });
        });
    nav
}

/// The greeting in the script under the igloo; in a short window with its
/// line beside it.
fn hero(ui: &mut egui::Ui, short: bool) {
    const TAGLINE: &str = "Everything Banada can do for you, in one place.";
    if short {
        ui.add_space(space::XS);
        let hello = greeting(crate::services::local_hour());
        let wide = |font| {
            ui.painter()
                .layout_no_wrap(hello.to_owned(), font, kit::pal::text())
                .size()
                .x
        };
        let line = ui
            .painter()
            .layout_no_wrap(TAGLINE.to_owned(), text(15.0), kit::pal::text())
            .size()
            .x;
        let both = wide(kit::script(30.0)) + 30.0 * 0.2 + space::M + line;
        let before = ((ui.available_width() - both) / 2.0).max(0.0).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(before);
            kit::script_title(ui, hello, 30.0);
            ui.add_space(space::M);
            ui.label(
                RichText::new(TAGLINE)
                    .font(text(15.0))
                    .color(kit::pal::text()),
            );
        });
        return;
    }
    ui.add_space(space::M);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        kit::script_title(ui, greeting(crate::services::local_hour()), 46.0);
        ui.add_space(space::XS);
        ui.label(
            RichText::new(TAGLINE)
                .font(text(15.0))
                .color(kit::pal::text()),
        );
    });
}

/// How tall the bar under the bear is.
const BAR_HEIGHT: f32 = 50.0;

/// What was pressed on the bar.
enum Bar {
    Play,
    More,
}

/// What the bar says under a pack's name. True: something is wrong, and the
/// status is written out under the bar.
fn state_line(play: &Playable) -> (String, bool) {
    match &play.status {
        Some((_, true)) => return ("There's a problem".to_owned(), true),
        Some((line, false)) => return (line.clone(), false),
        None => {}
    }
    let state = match () {
        _ if !play.ready => "Not ready yet",
        _ if play.update => "Update waiting",
        _ => "Ready",
    };
    (format!("{state} · {}", play.detail), false)
}

/// The first pack that can start, in one low row; `more` others are listed
/// further down. A problem is also written out in full under the row.
fn play_bar(
    ui: &mut egui::Ui,
    play: &Playable,
    more: usize,
    coral: bool,
    short: bool,
) -> Option<Bar> {
    let mut pressed = None;
    ui.add_space(if short { space::XS } else { space::S });
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), BAR_HEIGHT),
        egui::Sense::hover(),
    );
    paint::neon_rect(
        ui.painter(),
        rect,
        1.0,
        kit::accent().gamma_multiply(0.6),
        0.2,
    );
    let inside = rect.shrink2(egui::vec2(space::M, 4.0));
    let mut right = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inside)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let label = if play.update {
        "Update and play"
    } else {
        "Play"
    };
    let start = if coral {
        kit::primary_button(&mut right, label, play.ready)
    } else {
        kit::secondary_button(&mut right, label, play.ready)
    };
    if start {
        pressed = Some(Bar::Play);
    }
    if more > 0 {
        right.add_space(space::M);
        if kit::link(&mut right, &format!("{more} more"), kit::pal::muted(), true) {
            pressed = Some(Bar::More);
        }
    }
    let width = right.min_rect().left() - space::M - inside.left();
    let (line, problem) = state_line(play);
    let color = if problem {
        kit::pal::error()
    } else {
        kit::pal::muted()
    };
    paint::text_elided(
        ui.painter(),
        egui::pos2(inside.left(), rect.center().y - 10.0),
        &play.name,
        text_strong(16.0),
        kit::pal::text(),
        width,
    );
    paint::text_elided(
        ui.painter(),
        egui::pos2(inside.left(), rect.center().y + 11.0),
        &line,
        text(13.0),
        color,
        width,
    );
    if let Some((words, true)) = &play.status {
        ui.label(RichText::new(words).color(color));
    }
    ui.add_space(if short { space::XS } else { space::S });
    pressed
}

/// One card per feature, as many to a row as fit.
fn feature_cards(ui: &mut egui::Ui, features: &[Box<dyn Feature>]) -> Option<Nav> {
    let mut nav = None;
    let gap = space::M;
    let width = ui.available_width();
    let columns =
        (((width + gap) / (CARD_MIN_WIDTH + gap)).floor() as usize).clamp(1, features.len().max(1));
    let card_width = (width - gap * (columns - 1) as f32) / columns as f32;
    for row in features
        .iter()
        .enumerate()
        .collect::<Vec<_>>()
        .chunks(columns)
    {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, feature) in row {
                let card = feature.card();
                let mut pressed = false;
                let response =
                    kit::clickable_card(ui, Vec2::new(card_width, CARD_HEIGHT), |ui, hover| {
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
                                    let (rect, _) = ui.allocate_exact_size(
                                        Vec2::splat(24.0),
                                        egui::Sense::hover(),
                                    );
                                    if hover > 0.0 {
                                        let at =
                                            rect.translate(egui::vec2(-6.0 * (1.0 - hover), 10.0));
                                        paint::icon(
                                            ui.painter(),
                                            at,
                                            Icon::ChevronRight,
                                            kit::accent().gamma_multiply(hover),
                                        );
                                    }
                                    false
                                }
                            },
                        );
                        pressed = action;
                        ui.add_space(space::M);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&card.title)
                                    .font(text_strong(18.0))
                                    .color(kit::pal::text()),
                            );
                            if let Some((badge, tone)) = &card.badge {
                                kit::badge(ui, badge, *tone);
                            }
                        });
                        ui.add_space(2.0);
                        // Two rows: an owner's name or a narrow card mustn't cut it off.
                        let mut status = egui::text::LayoutJob::simple(
                            card.status.clone(),
                            egui::TextStyle::Body.resolve(ui.style()),
                            kit::pal::text_body(),
                            ui.available_width(),
                        );
                        status.wrap.max_rows = 2;
                        ui.label(status);
                    });
                // The whole card is a button, named by its title.
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, &card.title)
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

#[cfg(test)]
mod tests {
    #[test]
    fn homes_scene_is_full_size_from_the_usual_window_up() {
        use crate::shell::buddy::scene_scale;
        assert_eq!(scene_scale(800.0), 1.0);
        assert_eq!(scene_scale(2300.0), 1.0);
        assert!((0.6..0.65).contains(&scene_scale(660.0)));
        assert!(scene_scale(720.0) > scene_scale(660.0));
    }

    #[test]
    fn the_play_bar_says_the_state_of_its_pack() {
        let mut play = crate::features::Playable {
            entry_id: "a".into(),
            name: "SMP".into(),
            detail: "Fabric".into(),
            update: false,
            ready: true,
            status: None,
        };
        assert_eq!(
            super::state_line(&play),
            ("Ready · Fabric".to_owned(), false)
        );
        play.update = true;
        assert_eq!(super::state_line(&play).0, "Update waiting · Fabric");
        play.ready = false;
        assert_eq!(super::state_line(&play).0, "Not ready yet · Fabric");
        play.status = Some(("It didn't start.".into(), true));
        assert_eq!(
            super::state_line(&play),
            ("There's a problem".to_owned(), true)
        );
    }
}
