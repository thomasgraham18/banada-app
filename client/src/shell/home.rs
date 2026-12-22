//! Home: the Sleepy Bear igloo with the buddy beside it and a greeting, the owner's message, Play (or the
//! first-run guide), a card per feature, updates, then recent activity.

use banada_core::song::Song;
use banada_ui::{self as kit, human_size, paint, space, text, text_strong, Icon, Tone};
use eframe::egui::{self, RichText, Vec2};

use super::{activity::notification_row, buddy::{self, lineup, village_row, BuddyUi}, page_frame, sign_in, Nav, Page};
use crate::{
    features::{ContentUpdate, Cx, Feature, GuideStep, Playable},
    games::{save::IglooSave, visits},
    services::{account::Account, content::ContentChecks, friends::Friends, pc, village::Burst},
};

/// Feature cards are at least this wide; as many fit in a row as can.
const CARD_MIN_WIDTH: f32 = 260.0;
const CARD_HEIGHT: f32 = 168.0;
/// How many notifications Home shows.
const RECENT: usize = 5;
/// A window lower than this has Home drawn tighter, so that the first thing to
/// do is in sight without scrolling.
const SHORT: f32 = 760.0;

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    features: &[Box<dyn Feature>],
    cx: &mut Cx,
    content: &ContentChecks,
    buddy: &mut BuddyUi,
    igloo: &IglooSave,
    friends: &Friends,
    // What plays here, for the player's own card in the village.
    song: Option<Song>,
    // This PC is sharing a Jam.
    hosting: bool,
    account: &mut Account,
    // Banada Wrapped is waiting, with this many cards. Its button is then the
    // screen's one coral thing.
    parcel: Option<usize>,
    // Somebody is playing music: the village's bandstand.
    playing: bool,
    // A firework going off over the village.
    burst: Option<Burst>,
) -> Option<Nav> {
    let mut nav = None;
    let has_buddy = buddy::has_buddy(cx.settings.get());
    egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        #[cfg(debug_assertions)]
        let parcel = parcel.filter(|_| !preview_word("no-parcel"));
        let height = ui.ctx().content_rect().height();
        let (short, k) = (height < SHORT, buddy::scene_scale(height));
        kit::page_scroll(ui, |ui| {
            if has_buddy {
                let awake = lineup::anyone_here(friends.others());
                nav = buddy.home_scene(ui, cx.settings, igloo, content.owner().unwrap_or("the owner"), awake, k, &|visit| friends.waving(visit), &|key| friends.crowned(key));
            } else {
                buddy::empty_scene(ui, k);
            }
            // A Jam doesn't wait: above the village.
            if has_buddy {
                if let Some(go) = jams(ui, friends, hosting) {
                    nav = Some(go);
                }
            }
            if let Some(ruling) = buddy.talk.home.as_ref().filter(|_| has_buddy) {
                if crate::shell::games::room::talk::home_line(ui, ruling) {
                    nav = Some(Nav::Rulings);
                }
            }
            // The village, right under the bear.
            if has_buddy && !friends.others().is_empty() {
                let now = super::now_secs();
                let wake = ui.ctx().clone();
                let settings = cx.settings.get();
                let you = lineup::you(settings, || pc::card(move || wake.request_repaint()), song, now);
                let how = |key: &str| friends.outing(key);
                let outing = lineup::Outing { name: &settings.buddy.name, hidden: settings.appear_offline, how: &how, shells: igloo.shells.up_to_u32(), treats_left: visits::treats_left(igloo, now) };
                let village = village_row::Scene { save: &igloo.village, playing, came: friends.came_at(), site: friends.site(), burst };
                let moves = buddy.moves();
                if let Some((key, treat)) = lineup::show(ui, you.as_ref(), friends.others(), &village, moves, now, &outing, short, (friends.crown(), friends.tusk(), friends.night_crown()), &buddy.talk) {
                    nav = Some(Nav::SendVisit(key, treat));
                }
                ui.add_space(if short { 0.0 } else { space::S });
            }
            if let Some(cards) = parcel {
                ui.add_space(if short { space::S } else { space::M });
                if wrapped_card(ui, &cx.settings.get().buddy.name, cards, short) {
                    nav = Some(Nav::Unwrap);
                }
            }
            hero(ui, short);
            ui.add_space(if short { space::S } else { space::XL });
            if let Some(message) = content.message() {
                owner_message(ui, message, content.owner());
                ui.add_space(space::XL);
            }

            // A returning player wants to start the game; a new one needs the way there.
            #[allow(unused_mut)]
            let mut playables: Vec<(usize, Playable)> = features
                .iter()
                .enumerate()
                .flat_map(|(i, f)| f.playables().into_iter().map(move |p| (i, p)))
                .collect();
            #[cfg(debug_assertions)]
            playables.extend(preview_play(features));
            if !playables.is_empty() {
                if let Some(go) = play_section(ui, &playables, parcel.is_none(), short) {
                    nav = Some(go);
                }
                ui.add_space(space::XXL);
            } else if let Some((i, steps)) = features.iter().enumerate().find_map(|(i, f)| f.guide().map(|g| (i, g))) {
                if guide_section(ui, features[i].title(), &steps, parcel.is_none()) {
                    nav = Some(Nav::Go(Page::Feature(i)));
                }
                ui.add_space(space::XXL);
            }

            if !has_buddy {
                sign_in::home_card(ui, account);
                ui.add_space(space::XXL);
            } else if sign_in::offered(cx.settings.get()) && cx.settings.get().account.is_none() {
                sign_in::nudge(ui, account, &cx.settings.get().buddy.name);
                ui.add_space(space::XXL);
            }
            if let Some(go) = feature_cards(ui, features) {
                nav = Some(go);
            }

            ui.add_space(space::XXL);
            let updates = ui.scope(|ui| updates_section(ui, features, content));
            if let Some(go) = updates.inner {
                nav = Some(go);
            }
            if std::mem::take(&mut buddy.show_updates) {
                updates.response.scroll_to_me(Some(egui::Align::Center));
            }

            ui.add_space(space::XXL);
            let ((), see_all) = kit::split_row(
                ui,
                |ui| kit::section_label(ui, "Recent activity"),
                |ui| !cx.notes.is_empty() && kit::link(ui, "See all", kit::accent(), true),
            );
            if see_all {
                nav = Some(Nav::Go(Page::Activity));
            }
            ui.add_space(space::S);
            if cx.notes.is_empty() {
                ui.label(
                    RichText::new("Nothing yet. Installs and other work will show up here.").color(kit::pal::muted()),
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

/// Debug builds: is this word in `BANADA_BUDDY_PREVIEW`?
#[cfg(debug_assertions)]
fn preview_word(word: &str) -> bool {
    std::env::var("BANADA_BUDDY_PREVIEW").is_ok_and(|v| v.split_whitespace().any(|w| w == word))
}

/// Debug builds: `play` in `BANADA_BUDDY_PREVIEW` shows a made-up pack that is
/// ready to play (and `no-parcel` puts Wrapped's parcel away).
#[cfg(debug_assertions)]
fn preview_play(features: &[Box<dyn Feature>]) -> Option<(usize, Playable)> {
    if !preview_word("play") {
        return None;
    }
    let i = features.iter().position(|f| f.id() == "minecraft")?;
    let pack = Playable {
        entry_id: "preview".into(),
        name: "Banada SMP".into(),
        detail: "Minecraft 1.21.1 · Fabric · joins play.example.net".into(),
        update: false,
        ready: true,
        status: None,
    };
    Some((i, pack))
}

/// The wrapped parcel, while it is the season. True: unwrap it. In a short
/// window it is one low row, and the rest of its words are its tip.
fn wrapped_card(ui: &mut egui::Ui, buddy: &str, cards: usize, short: bool) -> bool {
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
        kit::card_frame().inner_margin(egui::Margin::symmetric(space::M as i8, space::S as i8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
                kit::buddy::paint_gift(ui.painter(), rect.shrink(2.0));
                ui.add_space(space::S);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    kit::mono_label(ui, "Banada Wrapped \u{b7} until January 31", 10.0, kit::pal::amber(), 0.18);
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
                kit::mono_label(ui, "Banada Wrapped \u{b7} 2026", 12.0, kit::pal::amber(), 0.25);
                kit::script_title(ui, "Something came for you", 34.0);
                ui.label(RichText::new(words).font(text(15.0)).color(kit::pal::text()));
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

/// "Good evening" or the like, by the hour of the day.
pub fn greeting(hour: u16) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

/// The greeting in the script under the igloo; in a short window with its
/// line beside it.
fn hero(ui: &mut egui::Ui, short: bool) {
    const TAGLINE: &str = "Everything Banada can do for you, in one place.";
    if short {
        ui.add_space(space::XS);
        let hello = greeting(crate::services::local_hour());
        let wide = |font| ui.painter().layout_no_wrap(hello.to_owned(), font, kit::pal::text()).size().x;
        let line = ui.painter().layout_no_wrap(TAGLINE.to_owned(), text(15.0), kit::pal::text()).size().x;
        let both = wide(kit::script(30.0)) + 30.0 * 0.2 + space::M + line;
        let before = ((ui.available_width() - both) / 2.0).max(0.0).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(before);
            kit::script_title(ui, hello, 30.0);
            ui.add_space(space::M);
            ui.label(RichText::new(TAGLINE).font(text(15.0)).color(kit::pal::text()));
        });
        return;
    }
    ui.add_space(space::M);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        kit::script_title(ui, greeting(crate::services::local_hour()), 46.0);
        ui.add_space(space::XS);
        ui.label(RichText::new(TAGLINE).font(text(15.0)).color(kit::pal::text()));
    });
}

/// The owner's message to everyone ("Server restarts Friday 8pm"), from
/// the signed pack list.
fn owner_message(ui: &mut egui::Ui, message: &str, owner: Option<&str>) {
    let label = match owner {
        Some(name) => format!("A message from {name}"),
        None => "A message from the server".to_owned(),
    };
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        kit::mono_label(ui, &label, 12.0, kit::accent(), 0.15);
        ui.add_space(space::XS);
        ui.label(RichText::new(message).font(text(15.0)).color(kit::pal::text()));
    });
}

/// The Spotify Jams going on: a friend's with "Join", and our own with "Stop".
fn jams(ui: &mut egui::Ui, friends: &Friends, hosting: bool) -> Option<Nav> {
    let hosts = super::hosts(friends.others());
    if hosts.is_empty() && !hosting {
        return None;
    }
    let mut nav = None;
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        let row = |ui: &mut egui::Ui, words: String, button: &str| {
            let ((), pressed) = kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new(words).font(text(15.0)).color(kit::pal::text()));
                },
                |ui| kit::small_button(ui, button, true),
            );
            pressed
        };
        if hosting && row(ui, "Friends can join your Spotify Jam.".into(), "Stop sharing") {
            nav = Some(Nav::StopJam);
        }
        for (_, who, link) in hosts {
            if row(ui, format!("{who} is hosting a Spotify Jam. Do you want to join?"), "Join") {
                nav = Some(Nav::JoinJam(link));
            }
        }
    });
    ui.add_space(space::M);
    nav
}

/// "Play": one row per installed pack that can start from here. The first
/// row's button is the screen's one coral call to action.
fn play_section(ui: &mut egui::Ui, playables: &[(usize, Playable)], coral: bool, short: bool) -> Option<Nav> {
    let mut nav = None;
    kit::section_label(ui, "Play");
    ui.add_space(if short { space::XS } else { space::S });
    // A thinner frame in a short window, so the button is higher up.
    let frame = kit::card_frame();
    let frame = if short { frame.inner_margin(egui::Margin::symmetric(space::L as i8, space::S as i8)) } else { frame };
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
                    ui.label(RichText::new(&play.name).font(text_strong(18.0)).color(kit::pal::text()));
                    ui.add_space(space::XS);
                    ui.label(RichText::new(&play.detail).color(kit::pal::muted()));
                    if let Some((line, problem)) = &play.status {
                        let color = if *problem { kit::pal::error() } else { kit::pal::text_body() };
                        ui.label(RichText::new(line).color(color));
                    }
                },
                |ui| {
                    let label = if play.update { "Update and play" } else { "Play" };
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
fn guide_section(ui: &mut egui::Ui, feature: &str, steps: &[GuideStep], coral: bool) -> bool {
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
                let (mark, color) = if step.done { ("DONE".to_owned(), kit::pal::mint()) } else { (format!("{:02}", n + 1), kit::accent()) };
                ui.add_sized([48.0, 18.0], egui::Label::new(RichText::new(mark).font(kit::mono(12.0)).color(color)));
                ui.vertical(|ui| {
                    let title_color = if step.done { kit::pal::muted() } else { kit::pal::text() };
                    ui.label(RichText::new(&step.title).font(kit::text_medium(16.0)).color(title_color));
                    ui.label(RichText::new(&step.detail).color(kit::pal::text_body()));
                });
            });
        }
        ui.add_space(space::L);
        let label = format!("Open {feature}");
        open = if coral { kit::primary_button(ui, &label, true) } else { kit::secondary_button(ui, &label, true) };
    });
    open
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
                                    paint::icon(ui.painter(), at, Icon::ChevronRight, kit::accent().gamma_multiply(hover));
                                }
                                false
                            }
                        },
                    );
                    pressed = action;
                    ui.add_space(space::M);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&card.title).font(text_strong(18.0)).color(kit::pal::text()));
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
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &card.title));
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
                        ui.label(RichText::new(&update.name).font(kit::text_medium(16.0)).color(kit::pal::text()));
                        let versions = if update.installed_version.is_empty() {
                            update.available_version.clone()
                        } else {
                            format!("{} → {}", update.installed_version, update.available_version)
                        };
                        ui.label(RichText::new(versions).font(kit::mono(12.0)).color(kit::pal::muted()));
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
                        ui.label(RichText::new(format!("What's new: {notes}")).color(kit::pal::text()));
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
                        let label = if update.problem.is_some() { "Retry" } else { update.action.as_str() };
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

#[cfg(test)]
mod tests {
    #[test]
    fn homes_scene_is_full_size_from_the_usual_window_up() {
        use super::buddy::scene_scale;
        assert_eq!(scene_scale(800.0), 1.0);
        assert_eq!(scene_scale(2300.0), 1.0);
        assert!((0.6..0.65).contains(&scene_scale(660.0)));
        assert!(scene_scale(720.0) > scene_scale(660.0));
    }

    #[test]
    fn the_greeting_follows_the_clock() {
        assert_eq!(super::greeting(4), "Good evening");
        assert_eq!(super::greeting(5), "Good morning");
        assert_eq!(super::greeting(12), "Good afternoon");
        assert_eq!(super::greeting(18), "Good evening");
    }
}
