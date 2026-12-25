//! How each option is drawn: the same in its section and in the search.

use banada_ui::tip::Tip as _;
use crate::services::{card_sounds, place_sounds, voices};
use banada_ui::{
    self as kit, fit, mono, mono_bold,
    pieces::{self, Glyph, Press, Size},
    smooth::Graphics,
    text, text_strong,
    zoom::{Change, Zoom},
    Theme,
};
use eframe::egui::{self, pos2, vec2, Sense, Stroke, StrokeKind};

use super::{
    options::{Id, Opt},
    parts, report, Around, Ask, Page,
};
use crate::{
    features::Cx,
    services::{
        account::{Account, Step},
        content::ContentChecks,
        settings::{Settings, StartPage},
        updates::{Status, Updates},
        weather::{self, Search},
    },
    shell::{buddy, sign_in, sound_panel, Nav},
};

/// What the options read and change.
pub(super) struct Desk<'a, 'b> {
    pub cx: &'a mut Cx<'b>,
    pub around: &'a Around,
    pub updates: &'a mut Updates,
    pub content: &'a mut ContentChecks,
    pub account: &'a mut Account,
    /// Hours played this year, if any were counted.
    pub hours: Option<u32>,
    pub ask: &'a mut Option<Ask>,
    pub nav: Option<Nav>,
}

pub(super) fn option(ui: &mut egui::Ui, size: Size, desk: &mut Desk, o: &Opt) {
    ui.push_id(("setting", o.title.as_str()), |ui| one(ui, size, desk, o));
}

fn one(ui: &mut egui::Ui, size: Size, desk: &mut Desk, o: &Opt) {
    let s = desk.cx.settings.get().clone();
    match o.id {
        Id::Theme => theme(ui, size, desk, o),
        Id::Size => zoom(ui, size, desk, o),
        Id::Graphics => {
            let words = s.graphics.about();
            block(ui, size, &o.title, words, &o.tip, |ui| {
                let chosen = Graphics::ALL.iter().position(|g| *g == s.graphics).unwrap_or(1);
                if let Some(i) = pieces::choice(ui, size, &Graphics::ALL.map(Graphics::label), chosen) {
                    desk.cx.settings.update(|s| s.graphics = Graphics::ALL[i]);
                }
            });
        }
        Id::Rest => {
            if switch(ui, size, o, s.rest_when_away, None, "") {
                desk.cx.settings.update(|s| s.rest_when_away = !s.rest_when_away);
            }
        }
        Id::Fire => {
            if switch(ui, size, o, !s.plain_chips, None, "") {
                desk.cx.settings.update(|s| s.plain_chips = !s.plain_chips);
            }
        }
        Id::Town => block(ui, size, &o.title, &o.words, &o.tip, |ui| town(ui, size, desk, s.weather_town.as_ref())),
        Id::Start => block(ui, size, &o.title, &o.words, &o.tip, |ui| {
            let chosen = usize::from(s.start_page == StartPage::LastUsed);
            if let Some(i) = pieces::choice(ui, size, &["Home", "The page I had open"], chosen) {
                desk.cx.settings.update(|s| s.start_page = if i == 0 { StartPage::Home } else { StartPage::LastUsed });
            }
        }),
        Id::Boot => {
            let on = crate::services::background::starts_with_windows();
            if switch(ui, size, o, on, None, "") {
                if let Err(why) = crate::services::background::set_start_with_windows(!on) {
                    desk.cx.notes.push(crate::services::notify::Level::Error, "Couldn't change the start-up setting", why);
                }
            }
        }
        Id::Tray => flag(ui, size, desk, o, !s.quit_on_close, |s, on| s.quit_on_close = !on),
        Id::Dnd => flag(ui, size, desk, o, s.do_not_disturb, |s, on| s.do_not_disturb = on),
        Id::Table => flag(ui, size, desk, o, !s.skip_table_news, |s, on| s.skip_table_news = !on),
        Id::Player => flag(ui, size, desk, o, s.show_player, |s, on| s.show_player = on),
        Id::Tour => {
            let on = s.buddy.tour.is_some();
            line(ui, size, &o.title, &o.words, &o.tip, |ui| {
                if Press::new("Start the tour").small().enabled(!on).show(ui, size) {
                    desk.cx.settings.update(|s| s.buddy.tour = Some(Default::default()));
                }
            });
        }
        Id::Useful => {
            let has = buddy::has_buddy(&s);
            line(ui, size, &o.title, &o.words, &o.tip, |ui| {
                if has {
                    if Press::new("Switch to it").small().quiet().show(ui, size) {
                        *desk.ask = Some(Ask::Useful);
                    }
                } else if Press::new("Bring back").small().show(ui, size) {
                    crate::shell::simple::bring_back(desk.cx.settings);
                }
            });
        }
        Id::Dance => flag(ui, size, desk, o, !s.skip_buddy_dance, |s, on| s.skip_buddy_dance = !on),
        Id::Rude => flag(ui, size, desk, o, !s.skip_unhinged, |s, on| s.skip_unhinged = !on),
        Id::AppVolume => block(ui, size, &o.title, &o.words, &o.tip, |ui| sound_panel::lying(ui, size.px(1.0), desk.cx.settings)),
        Id::CardSounds => flag(ui, size, desk, o, !s.skip_card_sounds, |s, on| s.skip_card_sounds = !on),
        Id::CardVolume => card_volume(ui, size, desk, o),
        Id::RoomSound => flag(ui, size, desk, o, !s.skip_room_sound, |s, on| s.skip_room_sound = !on),
        Id::TableMusic => flag(ui, size, desk, o, !s.skip_table_music, |s, on| s.skip_table_music = !on),
        Id::Music => flag(ui, size, desk, o, !s.pause_music, |s, on| s.pause_music = !on),
        Id::MusicVolume => {
            if let Some(at) = volume(ui, size, o, s.skip_table_music && (s.pause_music || !crate::services::table_music::HAVE), s.music_volume) {
                desk.cx.settings.update(|s| s.music_volume = Some(at));
            }
        }
        Id::Mitten => flag(ui, size, desk, o, !s.skip_mitten, |s, on| s.skip_mitten = !on),
        Id::Clicks => flag(ui, size, desk, o, !s.skip_clicks, |s, on| s.skip_clicks = !on),
        Id::Voices => flag(ui, size, desk, o, !s.skip_voices, |s, on| s.skip_voices = !on),
        Id::VoiceVolume => {
            if let Some(at) = volume(ui, size, o, s.skip_voices, s.voice_volume) {
                desk.cx.settings.update(|s| s.voice_volume = Some(at));
                voices::sample(voices::of(crate::shell::buddy::of(desk.cx.settings.get()).buddy.species), ui.input(|i| i.time));
            }
        }
        Id::RudeSurprise => flag(ui, size, desk, o, !s.skip_rude_surprise, |s, on| s.skip_rude_surprise = !on),
        Id::PlaceSounds => flag(ui, size, desk, o, !s.skip_place_sounds, |s, on| s.skip_place_sounds = !on),
        Id::PlaceVolume => {
            if let Some(at) = volume(ui, size, o, s.skip_place_sounds, s.place_volume) {
                desk.cx.settings.update(|s| s.place_volume = Some(at));
                place_sounds::sample();
            }
        }
        Id::Visits => flag(ui, size, desk, o, !s.skip_visits, |s, on| s.skip_visits = !on),
        Id::Desk => {
            let staying = if s.may_disturb() { desk.around.desk_away.map(|r| r.words()) } else { Some("Do Not Disturb is on") };
            let note = staying.filter(|_| s.desk_buddy).map(|why| format!("Staying in for now: {why}."));
            if switch(ui, size, o, s.desk_buddy, note.as_deref(), "") {
                desk.cx.settings.update(|s| s.desk_buddy = !s.desk_buddy);
            }
        }
        Id::Account => account(ui, size, desk, o),
        Id::Minecraft => minecraft(ui, size, desk, o),
        Id::Offline => flag(ui, size, desk, o, s.appear_offline, |s, on| s.appear_offline = on),
        Id::Sharing(choice) => {
            let why = (choice.blocked)(&s);
            let on = (choice.get)(&s);
            // Said in this page's words for the switch above it.
            let said = why.map(|why| if choice.id == "discord-game" { "Turn on \u{201c}Show Banada\u{201d} first." } else { why });
            if switch(ui, size, o, on, said, "") && why.is_none() {
                desk.cx.settings.update(|s| (choice.set)(s, !on));
            }
        }
        Id::Talk => flag(ui, size, desk, o, !s.skip_games_talk, |s, on| s.skip_games_talk = !on),
        Id::Discord => flag(ui, size, desk, o, !s.hide_from_discord, |s, on| s.hide_from_discord = !on),
        Id::Doors => super::doors::doors(ui, size, desk, None),
        Id::Daily => {
            if pieces::row(ui, size, Some(kit::sticker::Sticker::SkyLantern), &o.title, &o.words, |ui| {
                let button = Press::new("Check now").small().show(ui, size);
                ui.interact(ui.min_rect(), ui.scope_id().with("tip"), Sense::hover()).tip(&o.tip);
                button
            }) {
                desk.nav = Some(Nav::Go(Page::CheckPc));
            }
        }
        Id::Hours => flag(ui, size, desk, o, !s.skip_game_hours, |s, on| s.skip_game_hours = !on),
        Id::NewApp => {
            let busy = desk.updates.busy() || matches!(desk.updates.status(), Status::Checking);
            let bad = matches!(desk.updates.status(), Status::Failed(_));
            line_in(ui, size, &o.title, &o.words, bad.then(kit::pal::error), &o.tip, |ui| {
                if Press::new("Check now").small().enabled(!busy).show(ui, size) {
                    let ctx = desk.cx.egui.clone();
                    desk.updates.check_now(move || ctx.request_repaint());
                }
            });
        }
        Id::AutoApp => flag(ui, size, desk, o, !s.skip_update_checks, |s, on| s.skip_update_checks = !on),
        Id::NewPacks => {
            let busy = desk.content.checking();
            line(ui, size, &o.title, &o.words, &o.tip, |ui| {
                if Press::new("Check now").small().enabled(!busy).show(ui, size) {
                    let ctx = desk.cx.egui.clone();
                    desk.content.check_now(move || ctx.request_repaint());
                }
            });
        }
        Id::AutoPacks => flag(ui, size, desk, o, !s.skip_content_checks, |s, on| s.skip_content_checks = !on),
        Id::Code => {
            // Never the install id itself: that one stays on this PC.
            let code = banada_core::identity::public_code(&s.install_id);
            line(ui, size, &o.title, &o.words, &o.tip, |ui| {
                // From the right: the button, then the code left of it.
                if Press::new("Copy").small().icon(Glyph::Copy).show(ui, size) {
                    ui.ctx().copy_text(code.clone());
                }
                ui.add_space(size.px(6.0));
                let galley = ui.painter().layout_no_wrap(code.clone(), size.font(mono, 15.5), kit::pal::text());
                // As high as the button, so the two sit level.
                let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x, size.px(38.0)), Sense::hover());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &code));
                ui.painter().galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, kit::pal::text());
            });
        }
        Id::Usage => {
            let on = !s.skip_usage_id;
            if switch(ui, size, o, on, None, "") {
                desk.cx.settings.update(|s| s.skip_usage_id = on);
                crate::services::apply_usage_setting(desk.cx.settings);
            }
            ui.add_space(size.px(6.0));
            if pieces::link("Everything that's sent").show(ui, size) {
                *desk.ask = Some(Ask::Sent);
            }
        }
        Id::About => about(ui, size, desk, o),
        Id::RustDesk => line(ui, size, &o.title, &o.words, &o.tip, |ui| {
            if pieces::link("Its source code").icon(Glyph::Out).show(ui, size) {
                crate::services::open_link(banada_core::remote_help::SOURCE_URL);
            }
        }),
    }
}

/// The town set, with a way to forget it; or a place to type one.
fn town(ui: &mut egui::Ui, size: Size, desk: &mut Desk, set: Option<&banada_core::weather::Town>) {
    let found = weather::search();
    if let Search::Found(town) = &found {
        desk.cx.settings.update(|s| s.weather_town = Some(town.clone()));
    }
    if let Some(town) = set {
        pieces::row(ui, size, None, &town.name, "", |ui| {
            if Press::new("Forget it").small().quiet().show(ui, size) {
                desk.cx.settings.update(|s| s.weather_town = None);
            }
        });
        return;
    }
    let id = ui.make_persistent_id("settings-town");
    let mut words: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let looking = found == Search::Looking;
    let wide = ui.available_width().min(size.px(360.0));
    let entered = parts::field(ui, size, &mut words, "Your town", "Your town", 1, 80, wide, !looking).lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    ui.data_mut(|d| d.insert_temp(id, words.clone()));
    ui.add_space(size.px(8.0));
    let typed = words.trim().chars().count() >= 2;
    let pressed = Press::new(if looking { "Looking\u{2026}" } else { "Use this town" }).small().enabled(typed && !looking).show(ui, size);
    if (pressed || entered) && typed && !looking {
        weather::look_up(ui.ctx(), words.trim().to_owned());
    }
    if let Search::Failed(why) = &found {
        ui.add_space(size.px(8.0));
        parts::para(ui, size, why, text, 15.5, kit::pal::amber());
    }
}

/// How loud the tables are. Letting go of a new notch lets it be heard.
fn card_volume(ui: &mut egui::Ui, size: Size, desk: &mut Desk, o: &Opt) {
    let s = desk.cx.settings.get();
    if let Some(at) = volume(ui, size, o, s.skip_card_sounds, s.card_volume) {
        desk.cx.settings.update(|s| s.card_volume = Some(at));
        card_sounds::play(card_sounds::Cue::Bet, ui.input(|i| i.time));
    }
}

/// A volume's slider, greyed while `off`. The notch, when another was picked.
fn volume(ui: &mut egui::Ui, size: Size, o: &Opt, off: bool, kept: Option<u8>) -> Option<u8> {
    let was = usize::from(kept.unwrap_or(card_sounds::USUAL_NOTCH)).min(card_sounds::NOTCHES - 1);
    let mut at = was;
    block(ui, size, &o.title, &o.words, &o.tip, |ui| {
        ui.add_enabled_ui(!off, |ui| {
            let width = ui.available_width().min(size.px(320.0));
            kit::notch::slider(ui, &o.title, width, &mut at, card_sounds::NOTCHES, kit::smooth::watched(ui.ctx()));
        });
    });
    (at != was).then_some(at as u8)
}

/// A switch over the whole line, with `note` in amber under it (why it does
/// nothing right now, when `why` is given as a note).
fn switch(ui: &mut egui::Ui, size: Size, o: &Opt, on: bool, note: Option<&str>, extra: &str) -> bool {
    // A blocked choice can't be pressed: its switch reads as off.
    let blocked = matches!(o.id, Id::Sharing(c) if note.is_some() && c.seen == crate::services::optins::Seen::OnDiscord);
    let tip = if extra.is_empty() { o.tip.as_str() } else { extra };
    let pressed = pieces::switch(ui, size, on && !blocked, &o.title, &o.words, !blocked, tip, note.is_none());
    if let Some(note) = note {
        parts::para(ui, size, note, text, 15.5, kit::pal::amber());
        ui.add_space(size.px(10.0));
        pieces::rule(ui);
    }
    pressed
}

/// A switch for one of the settings.
fn flag(ui: &mut egui::Ui, size: Size, desk: &mut Desk, o: &Opt, on: bool, set: fn(&mut Settings, bool)) {
    if switch(ui, size, o, on, None, "") {
        desk.cx.settings.update(|s| set(s, !on));
    }
}

/// A title, its words, a control under them, and the line that ends it.
fn block(ui: &mut egui::Ui, size: Size, title: &str, words: &str, tip: &str, control: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(size.px(14.0));
    let head = ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        parts::para(ui, size, title, text_strong, 18.0, kit::pal::text());
        if !words.is_empty() {
            parts::para(ui, size, words, text, 15.5, kit::pal::muted());
        }
    });
    if !tip.is_empty() {
        head.response.tip(tip);
    }
    ui.add_space(size.px(12.0));
    control(ui);
    ui.add_space(size.px(16.0));
    pieces::rule(ui);
}

/// A title and words with a control at the right of them.
fn line(ui: &mut egui::Ui, size: Size, title: &str, words: &str, tip: &str, right: impl FnOnce(&mut egui::Ui)) {
    line_in(ui, size, title, words, None, tip, right);
}

fn line_in(ui: &mut egui::Ui, size: Size, title: &str, words: &str, color: Option<egui::Color32>, tip: &str, right: impl FnOnce(&mut egui::Ui)) {
    let shown = ui.scope(|ui| match color {
        Some(color) => {
            pieces::row(ui, size, None, title, "", right);
            parts::para(ui, size, words, text, 15.5, color);
        }
        None => pieces::row(ui, size, None, title, words, right),
    });
    if !tip.is_empty() {
        let rect = shown.response.rect;
        // Over the words only: the control keeps its own hover.
        let words = egui::Rect::from_min_max(rect.min, pos2(rect.left() + rect.width() * 0.55, rect.bottom()));
        ui.interact(words, ui.scope_id().with("tip"), Sense::hover()).tip(tip);
    }
}

/// The five themes, each as a little picture of itself.
fn theme(ui: &mut egui::Ui, size: Size, desk: &mut Desk, o: &Opt) {
    let chosen = desk.cx.settings.get().theme;
    let about = match chosen {
        Theme::Igloo => "Cyan lines on night blue.",
        Theme::Dark => "Violet lines on black.",
        Theme::Hearth => "Lamp light on warm dark brown.",
        Theme::Aurora => "Orchid lines on a spruce-green night.",
        Theme::Daylight => "Ink on snow, for a bright room.",
    };
    block(ui, size, &o.title, about, &o.tip, |ui| {
        let gap = size.px(12.0);
        let width = ui.available_width();
        let fit = |least: f32| (((width + gap) / (size.px(least) + gap)) as usize).clamp(1, Theme::ALL.len());
        let mut across = fit(104.0);
        // Never one theme alone on a row: a little smaller, or three and two.
        if across + 1 == Theme::ALL.len() {
            across = if fit(86.0) == Theme::ALL.len() { Theme::ALL.len() } else { 3 };
        }
        let wide = (width - gap * (across - 1) as f32) / across as f32;
        let art = vec2(wide - size.px(18.0), (wide - size.px(18.0)) * 76.0 / 120.0);
        let high = art.y + size.px(7.0 + 7.0 + 9.0 + 26.0);
        for (row, themes) in Theme::ALL.chunks(across).enumerate() {
            if row > 0 {
                ui.add_space(gap - ui.spacing().item_spacing.y);
            }
            let (all, whole) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
            for (i, &theme) in themes.iter().enumerate() {
                let card = egui::Rect::from_min_size(all.min + vec2(i as f32 * (wide + gap), 0.0), vec2(wide, high));
                let response = ui.interact(card, whole.id.with(theme.label()), Sense::click());
                let on = theme == chosen;
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, theme.label()));
                let hot = response.hovered();
                let card = card.translate(vec2(0.0, if hot { -size.px(3.0) } else { 0.0 }));
                let painter = ui.painter();
                if on {
                    pieces::shine(painter, size, card, 15.0, kit::accent(), (0.55, 16.0), (0.0, 0.0));
                }
                let edge = if on || hot { kit::accent() } else { kit::look().line };
                painter.rect_stroke(card, size.px(15.0), Stroke::new(size.px(2.0).max(1.0), edge), StrokeKind::Inside);
                let picture = egui::Rect::from_min_size(card.min + vec2(size.px(9.0), size.px(9.0)), art);
                little(painter, size, picture, theme);
                let (of, color): (fn(f32) -> egui::FontId, _) = if on { (text_strong, kit::accent()) } else { (text, kit::pal::text()) };
                let at = pos2(card.center().x, picture.bottom() + size.px(7.0 + 13.0));
                pieces::line(painter, size, at, egui::Align2::CENTER_CENTER, of, 16.0, color, wide - size.px(8.0), theme.label());
                pieces::focus_ring(painter, size, card, &response);
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
                    desk.cx.settings.update(|s| s.theme = theme);
                    kit::switch_theme(ui.ctx(), theme);
                }
            }
        }
    });
}

/// An igloo in a theme's own colours.
fn little(painter: &egui::Painter, size: Size, rect: egui::Rect, theme: Theme) {
    let look = theme.look();
    let k = rect.width() / 120.0;
    painter.rect_filled(rect, size.px(9.0), look.ground);
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * k;
    let ink = Stroke::new((2.4 * k).max(1.0), look.accent);
    let line = |points: Vec<egui::Pos2>| {
        painter.add(egui::Shape::line(points, ink));
    };
    let arc = |x: f32, y: f32, r: f32| {
        (0..=20).map(|i| at(x, y) + egui::Vec2::angled(std::f32::consts::PI * (1.0 + i as f32 / 20.0)) * r * k).collect::<Vec<_>>()
    };
    line(vec![at(6.0, 60.0), at(114.0, 60.0)]);
    line(arc(60.0, 60.0, 26.0));
    let mut door = vec![at(52.0, 60.0)];
    door.extend(arc(60.0, 53.0, 8.0));
    door.push(at(68.0, 60.0));
    line(door);
    for (from, to) in [((38.0, 46.0), (82.0, 46.0)), ((46.0, 38.0), (74.0, 38.0)), ((50.0, 46.0), (50.0, 38.0)), ((70.0, 46.0), (70.0, 38.0))] {
        line(vec![at(from.0, from.1), at(to.0, to.1)]);
    }
    painter.line_segment([at(12.0, 14.0), at(38.0, 14.0)], Stroke::new(5.0 * k, look.coral));
    painter.line_segment([at(96.0, 14.0), at(108.0, 14.0)], Stroke::new(3.0 * k, look.accent.gamma_multiply(0.6)));
}

fn zoom(ui: &mut egui::Ui, size: Size, desk: &mut Desk, o: &Opt) {
    block(ui, size, &o.title, &o.words, &o.tip, |ui| {
        let chosen = desk.cx.settings.get().zoom;
        let mut change = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = size.px(14.0);
            if Press::new("Smaller").small().enabled(chosen.smaller() != chosen).show(ui, size) {
                change = Some(Change::Smaller);
            }
            let words = format!("{}%", chosen.percent());
            let (rect, response) = ui.allocate_exact_size(vec2(size.px(58.0), size.px(38.0)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
            pieces::line(ui.painter(), size, rect.center(), egui::Align2::CENTER_CENTER, text_strong, 17.0, kit::pal::text(), rect.width(), &words);
            if Press::new("Bigger").small().enabled(chosen.bigger() != chosen).show(ui, size) {
                change = Some(Change::Bigger);
            }
            if chosen != Zoom::default() && Press::new("Back to 100%").small().quiet().show(ui, size) {
                change = Some(Change::Reset);
            }
        });
        if let Some(change) = change {
            let shown = ui.ctx().zoom_factor();
            desk.cx.settings.update(|s| s.zoom = kit::zoom::changed(chosen, change, shown));
        }
    });
}

/// Who is signed in, or the way to sign in.
fn account(ui: &mut egui::Ui, size: Size, desk: &mut Desk, o: &Opt) {
    let Some(me) = desk.cx.settings.get().account.clone() else {
        let words = "Your buddy, your friends' buddies, Request help and Send files go with your Discord account. Packs and updates work without it.";
        block(ui, size, &o.title, &format!("{words} {}", sign_in::ASKS_FOR), &o.tip, |ui| sign_in_button(ui, size, desk.account));
        return;
    };
    ui.add_space(size.px(13.0));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size.px(16.0);
        desk.account.portraits.show(ui, me.avatar.as_deref(), &me.name, size.px(46.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if Press::new("Sign out").small().quiet().show(ui, size) {
                *desk.ask = Some(Ask::SignOut);
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = size.px(2.0);
                parts::para(ui, size, &me.name, text_strong, 18.0, kit::pal::text());
                if me.approved {
                    parts::para(ui, size, &o.words, text, 15.5, kit::pal::muted());
                } else {
                    parts::para(ui, size, "Waiting to be let in", text, 15.5, kit::pal::amber());
                }
            });
        });
    });
    if !me.approved {
        ui.add_space(size.px(8.0));
        let words = "The owner lets people in; some roles in the owner's Discord server get in by themselves. If nothing happens, ask the owner.";
        parts::para(ui, size, words, text, 15.5, kit::pal::muted());
    }
    ui.add_space(size.px(13.0));
    pieces::rule(ui);
}

/// The button, or how far it is, and what went wrong.
fn sign_in_button(ui: &mut egui::Ui, size: Size, account: &mut Account) {
    match account.step() {
        Step::Idle => {
            if Press::new("Sign in with Discord").show(ui, size) {
                account.sign_in(ui.ctx());
            }
        }
        Step::InBrowser => {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                parts::para(ui, size, "Go on in your web browser\u{2026}", text, 17.0, kit::pal::text());
                if Press::new("Cancel").small().quiet().show(ui, size) {
                    account.cancel();
                }
            });
        }
        Step::Finishing => {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                parts::para(ui, size, "Signing in\u{2026}", text, 17.0, kit::pal::text());
            });
        }
    }
    if let Some(why) = account.problem() {
        parts::para(ui, size, why, text, 15.5, kit::pal::error());
    }
}

/// Shown while the owner whitelists friends on his Minecraft server.
fn minecraft(ui: &mut egui::Ui, size: Size, desk: &mut Desk, o: &Opt) {
    let linked = desk.cx.settings.get().account.as_ref().and_then(|a| a.minecraft.as_ref()).and_then(|m| m.name.clone()).unwrap_or_default();
    block(ui, size, &o.title, &o.words, &o.tip, |ui| {
        let field = &mut desk.account.minecraft;
        let mut typed = field.typed.clone().unwrap_or_else(|| linked.clone());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = size.px(14.0);
            let wide = ui.available_width().min(size.px(300.0));
            if parts::field(ui, size, &mut typed, &o.title, "", 1, 16, wide, true).changed() {
                field.typed = Some(typed.clone());
                field.note = None;
            }
            let name = typed.trim();
            let new = !name.is_empty() && name != linked && !field.saving();
            if Press::new("Save").small().enabled(new).show(ui, size) {
                field.save(Some(name.to_owned()), ui.ctx());
            }
            if !linked.is_empty() && Press::new("Remove").small().quiet().enabled(!field.saving()).show(ui, size) {
                field.save(None, ui.ctx());
            }
            if field.saving() {
                ui.spinner();
            }
        });
        if let Some((note, error)) = &field.note {
            parts::para(ui, size, note, text, 15.5, if *error { kit::pal::coral() } else { kit::pal::mint() });
        }
    });
}

/// Version, the kind of copy, where the files are, and the two buttons.
fn about(ui: &mut egui::Ui, size: Size, desk: &mut Desk, o: &Opt) {
    let dirs = crate::services::dirs::get();
    ui.add_space(size.px(14.0));
    parts::para(ui, size, &o.title, text_strong, 18.0, kit::pal::text());
    ui.add_space(size.px(12.0));
    let folder = dirs.map_or_else(|| "not available".to_owned(), |d| d.data().display().to_string());
    fact(ui, size, "Version", env!("CARGO_PKG_VERSION"), mono);
    fact(ui, size, "Copy", report::copy_kind(), text);
    fact(ui, size, "Your files and settings", &folder, mono);
    ui.add_space(size.px(4.0));
    let id = egui::Id::unique("diagnostics-copied");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(size.px(14.0), size.px(12.0));
        if let Some(dirs) = dirs {
            if Press::new("Open log folder").small().show(ui, size) {
                let logs = dirs.logs();
                // It may not exist yet if nothing could be logged.
                let _ = std::fs::create_dir_all(&logs);
                crate::services::open_folder(&logs);
            }
        }
        if Press::new("Copy diagnostics").small().show(ui, size) {
            ui.ctx().copy_text(report::diagnostics_text(desk.updates, desk.content));
            let now = ui.input(|i| i.time);
            ui.ctx().data_mut(|d| d.insert_temp(id, now));
        }
    });
    let copied_at: Option<f64> = ui.ctx().data(|d| d.get_temp(id));
    if copied_at.is_some_and(|t| ui.input(|i| i.time) - t < 4.0) {
        let to = desk.content.owner().unwrap_or("the person who runs the server");
        parts::para(ui, size, &format!("Copied. Paste it to {to}."), mono_bold, 15.0, kit::pal::mint());
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }
    ui.add_space(size.px(4.0));
    parts::para(ui, size, "Copied diagnostics leave out paths to your own files.", text, 15.5, kit::pal::muted());
    ui.add_space(size.px(16.0));
    pieces::rule(ui);
}

/// A name at the left and what it is at the right, over a line.
fn fact(ui: &mut egui::Ui, size: Size, name: &str, value: &str, of: fn(f32) -> egui::FontId) {
    let width = ui.available_width();
    let gap = size.px(16.0);
    let painter = ui.painter();
    let name_galley = fit::line(painter, width * 0.5, fit::LEAST_TEXT, size.font(text, 17.0), 0.0, kit::pal::muted(), name);
    let units = if value.len() > 12 { 15.5 } else { 17.0 };
    let mut job = egui::text::LayoutJob::simple(value.to_owned(), size.font(of, units), kit::pal::text(), (width - name_galley.size().x - gap).max(1.0));
    job.wrap.break_anywhere = true;
    job.halign = egui::Align::RIGHT;
    let value_galley = painter.layout_job(job);
    let high = name_galley.size().y.max(value_galley.size().y) + 2.0 * size.px(10.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{name}: {value}")));
    let painter = ui.painter();
    painter.galley(pos2(rect.left(), rect.center().y - name_galley.size().y / 2.0), name_galley, kit::pal::muted());
    painter.galley(pos2(rect.right(), rect.center().y - value_galley.size().y / 2.0), value_galley, kit::pal::text());
    painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, kit::look().line_soft));
}
