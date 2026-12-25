//! The third column: each section's live card. A village in the theme's
//! colours, the desktop as opening and closing leave it, what a friend sees,
//! the newest Banada, and the note to the owner.

mod pictures;

use banada_ui::tip::Tip as _;
use banada_ui::{
    self as kit, mono_bold,
    pieces::{self, Press, Size},
    script,
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Sense, Stroke};

use super::{draw::Desk, parts, report, Ask, ReportForm, Tab};
use crate::services::{
    cuts::{cut, Cut},
    updates::{self, Status},
};

/// The card of `tab`, if it has one.
pub(super) fn show(ui: &mut egui::Ui, size: Size, desk: &mut Desk, form: &mut ReportForm, tab: Tab) {
    ui.spacing_mut().item_spacing.y = 0.0;
    // On a very wide screen the card stops growing while all of it, picture and
    // words, is still in view: its height follows its width.
    let tallest = ui.ctx().content_rect().height() - size.px(200.0);
    let widest = ui.available_width().min((tallest * 1.45).max(size.px(300.0)));
    // (A column of its own: the one it is in already has its width.)
    ui.vertical(|ui| {
        ui.set_max_width(widest);
        card(ui, size, desk, form, tab);
    });
}

fn card(ui: &mut egui::Ui, size: Size, desk: &mut Desk, form: &mut ReportForm, tab: Tab) {
    pieces::glow_card(ui, size, kit::accent(), |ui| {
        ui.spacing_mut().item_spacing.y = size.px(12.0);
        match tab {
            Tab::Look => {
                head(ui, size, "How it looks");
                pictures::village(ui, size, desk);
                parts::centred(ui, size, "Pick a theme and all of Banada changes at once.", text, 17.0, kit::pal::muted());
            }
            Tab::Open => {
                head(ui, size, "On your screen");
                pictures::desktop(ui, size, desk, false);
                let s = desk.cx.settings.get();
                let words = if !s.quit_on_close { "Closed, Banada waits by the clock." } else { "Closed, Banada is really off." };
                parts::centred(ui, size, words, text, 17.0, kit::pal::muted());
            }
            Tab::Buddy => {
                let name = desk.cx.settings.get().buddy.name.clone();
                head(ui, size, &format!("{name} now"));
                pictures::desktop(ui, size, desk, true);
                let s = desk.cx.settings.get();
                let out = s.desk_buddy && s.may_disturb() && desk.around.desk_away.is_none();
                let words = if out { "Out for a stroll on your desktop." } else { "At home, in Banada." };
                parts::centred(ui, size, words, text, 17.0, kit::pal::muted());
            }
            Tab::Friends => seen_by(ui, size, desk),
            Tab::Updates => newest(ui, size, desk),
            Tab::Help => note(ui, size, desk, form),
            Tab::Pc | Tab::Credits | Tab::Sound => {}
        }
    });
}

fn head(ui: &mut egui::Ui, size: Size, words: &str) {
    ui.vertical_centered(|ui| drop(pieces::label(ui, size, words)));
}

/// A line of the friend's view: greyed and struck through when not shown.
fn seen(ui: &mut egui::Ui, size: Size, shown: bool, what: Sticker, title: &str, words: &str) {
    let width = ui.available_width();
    let art = vec2(size.px(50.0), size.px(46.0));
    let gap = size.px(16.0);
    let room = (width - art.x - gap).max(1.0);
    let fade = if shown { 1.0 } else { 0.38 };
    let lay = |ui: &egui::Ui, words: &str, of: fn(f32) -> egui::FontId, units: f32, color: egui::Color32| {
        let mut job = egui::text::LayoutJob::simple(words.to_owned(), size.font(of, units), color.gamma_multiply(fade), room);
        if !shown {
            job.sections.iter_mut().for_each(|s| s.format.strikethrough = Stroke::new(1.0, color.gamma_multiply(fade)));
        }
        ui.painter().layout_job(job)
    };
    let head = lay(ui, title, text_strong, 17.0, kit::pal::text());
    let under = lay(ui, words, text, 15.5, kit::pal::muted());
    let tall = head.size().y + under.size().y;
    let high = tall.max(art.y) + 2.0 * size.px(9.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
    response.widget_info(|| {
        let not = if shown { "" } else { ", not shown" };
        egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{title}{not}"))
    });
    let painter = ui.painter();
    let square = egui::Rect::from_min_size(pos2(rect.left(), rect.center().y - art.y / 2.0), art);
    sticker::paint_in(painter, sticker::fitted(square, what, 0.5), what, kit::sprite::Pose { alpha: fade, ..Default::default() });
    let x = rect.left() + art.x + gap;
    let y = rect.center().y - tall / 2.0;
    let h = head.size().y;
    painter.galley(pos2(x, y), head, kit::pal::text());
    painter.galley(pos2(x, y + h), under, kit::pal::muted());
    painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, kit::look().line_soft));
}

/// What a friend sees of you, as the switches beside it stand.
fn seen_by(ui: &mut egui::Ui, size: Size, desk: &mut Desk) {
    let s = desk.cx.settings.get().clone();
    let has = crate::shell::buddy::has_buddy(&s);
    let friend = desk.around.friend.clone().unwrap_or_else(|| "a friend".to_owned());
    head(ui, size, &format!("What {friend} sees of you"));
    if !has {
        pieces::nothing(ui, size, Sticker::IglooAsleep, "Nothing at all", "You have no buddy showing yet, so friends see nothing of you for now.");
    } else if s.skip_usage_id {
        pieces::nothing(ui, size, Sticker::IglooAsleep, "Nothing at all", "The switch in Help, \u{201c}Send Banada's activity log\u{201d}, is off.");
        ui.vertical_centered(|ui| {
            if Press::new("Go to it").small().show(ui, size) {
                desk.nav = Some(crate::shell::Nav::Go(super::Page::Settings));
                *desk.ask = Some(Ask::GoHelp);
            }
        });
    } else {
        let offline = s.appear_offline;
        let who = s.account.as_ref().map_or_else(|| s.buddy.name.clone(), |a| a.name.clone());
        let me = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size.px(18.0);
            pictures::own_buddy(ui, size, desk, vec2(size.px(120.0), size.px(120.0)), !offline);
            ui.vertical(|ui| {
                ui.add_space(size.px(24.0));
                ui.spacing_mut().item_spacing.y = 0.0;
                let units = if size.narrow() { 36.0 } else { 46.0 };
                let room = ui.available_width();
                let name = kit::fit::line(ui.painter(), room, kit::fit::LEAST_TEXT, size.font(script, units), 0.0, kit::pal::warm_white(), &who);
                let (rect, response) = ui.allocate_exact_size(name.size(), Sense::hover());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &who));
                kit::paint::glow_galley(ui.painter(), rect.min, &name, kit::pal::coral_glow());
                ui.painter().galley(rect.min, name, kit::pal::warm_white());
                let (words, color) = if offline { ("Offline", kit::pal::muted()) } else { ("Here in Banada", kit::pal::mint()) };
                parts::para(ui, size, words, text, 17.0, color);
            });
        });
        // What the app says in full.
        me.response.tip(
            "Friends see your buddy and what Banada is busy with. While Banada runs, also in the tray, friends see your buddy \
             lit up on their Home, with a line under it while you install or update a pack, play it or get help.",
        );
        ui.spacing_mut().item_spacing.y = 0.0;
        let (title, artist) = desk.around.song.clone().unwrap_or_else(|| ("Night Swim".to_owned(), "Low Lights".to_owned()));
        seen(ui, size, s.share_song && !offline, Sticker::Earmuffs, &title, &artist);
        if !cut(Cut::PackActivity) {
            seen(ui, size, s.share_pack_activity, Sticker::IconUpdates, "Updated Banada SMP to 2.0.3", "2 days ago");
        }
        if !cut(Cut::PcCard) {
            seen(ui, size, s.share_pc_card, Sticker::IconPc, "842 out of 1000", "Ryzen 7, RTX 4070, 32 GB, SSD");
        }
        if !cut(Cut::Thaw) {
            seen(ui, size, !s.skip_games_talk, Sticker::SnowWalrus, "Lost four hands in a row to Kim", "Mr. Walrus, in Thaw & Order");
        }
        ui.spacing_mut().item_spacing.y = size.px(12.0);
    }
    ui.add_space(size.px(20.0) - ui.spacing().item_spacing.y);
    head(ui, size, "On your Discord profile");
    ui.add_space(size.px(8.0));
    ui.spacing_mut().item_spacing.y = 0.0;
    seen(ui, size, !s.hide_from_discord, Sticker::IconHome, "Playing Banada", "your game and how it's going");
    seen(ui, size, s.discord_show_game && !s.hide_from_discord, Sticker::Igloo21, "Playing Balatro", "from Steam");
}

/// The newest Banada there is, and the button that brings it.
fn newest(ui: &mut egui::Ui, size: Size, desk: &mut Desk) {
    let status = desk.updates.status().clone();
    ui.vertical_centered(|ui| {
        let what = Sticker::IconUpdates;
        let high = size.px(190.0).min(ui.available_width() * what.size().y / what.size().x);
        let (rect, _) = ui.allocate_exact_size(vec2(high * what.size().x / what.size().y, high), Sense::hover());
        sticker::paint_in(ui.painter(), rect, what, Default::default());
        let title = match &status {
            Status::Available(release) => format!("Banada {}", release.version),
            Status::UpToDate { .. } => "All up to date".to_owned(),
            _ => format!("Banada {}", updates::CURRENT),
        };
        big_script(ui, size, &title);
    });
    match status {
        Status::Available(release) => {
            for line in release.notes.lines().map(str::trim).filter(|l| !l.is_empty()) {
                let line = line.trim_start_matches(['-', '*', '\u{2022}']).trim_start();
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = size.px(10.0);
                    ui.add_space(size.px(6.0));
                    parts::para(ui, size, "\u{2022}", text, 17.0, kit::pal::text());
                    parts::para(ui, size, line, text, 17.0, kit::pal::text());
                });
            }
            if let Some(v) = desk.updates.ready_version() {
                let words = format!("Banada {v} is ready and will restart to update when the current task finishes.");
                parts::centred(ui, size, &words, text, 17.0, kit::pal::muted());
                return;
            }
            let loose = crate::services::dirs::is_loose();
            let portable = crate::services::dirs::is_portable();
            let label = match updates::action_label() {
                "Update" => "Update and restart",
                other => other,
            };
            let busy = desk.updates.busy();
            if ui.vertical_centered(|ui| pieces::call(ui, size, label, !busy)).inner {
                desk.updates.start(desk.cx.tasks);
            }
            let takes = if loose || portable { "" } else { " It takes about a minute." };
            parts::centred(ui, size, &format!("You have {}.{takes}", updates::CURRENT), text, 15.5, kit::pal::muted());
            if loose {
                let words = "This copy of Banada isn't installed. Installing it gives you a Start menu shortcut and automatic updates; \
                             afterwards you can delete this file and use the shortcut.";
                parts::centred(ui, size, words, text, 15.5, kit::pal::muted());
            }
            if portable {
                let words = "This is a portable copy, so it can't update itself. The new version is saved to your Downloads folder; \
                             unzip it over this one.";
                parts::centred(ui, size, words, text, 15.5, kit::pal::muted());
            }
        }
        other => {
            let (words, color) = match other {
                Status::NotChecked => ("Not checked yet.".to_owned(), kit::pal::muted()),
                Status::Checking => ("Checking for updates...".to_owned(), kit::pal::muted()),
                Status::Failed(message) => (message, kit::pal::error()),
                _ => (String::new(), kit::pal::muted()),
            };
            if !words.is_empty() {
                parts::centred(ui, size, &words, text, 17.0, color);
            }
            parts::centred(ui, size, &format!("You have Banada {}.", updates::CURRENT), text, 17.0, kit::pal::muted());
        }
    }
}

/// Words in the neon script, in the middle.
fn big_script(ui: &mut egui::Ui, size: Size, words: &str) {
    let units = if size.narrow() { 46.0 } else { 58.0 };
    let room = (ui.available_width() - size.px(16.0)).max(1.0);
    let galley = kit::fit::line(ui.painter(), room, kit::fit::LEAST_TEXT, size.font(script, units), 0.0, kit::pal::warm_white(), words);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    kit::paint::glow_galley(ui.painter(), rect.min, &galley, kit::pal::coral_glow());
    ui.painter().galley(rect.min, galley, kit::pal::warm_white());
}

/// "Something wrong?": the note to the owner.
fn note(ui: &mut egui::Ui, size: Size, desk: &mut Desk, form: &mut ReportForm) {
    form.heard(ui.ctx());
    let owner = desk.content.owner().unwrap_or("the person who runs the server").to_owned();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size.px(18.0);
        let what = Sticker::IconHelp;
        let high = size.px(if size.narrow() { 90.0 } else { 120.0 });
        let (rect, _) = ui.allocate_exact_size(vec2(high * what.size().x / what.size().y, high), Sense::hover());
        sticker::paint_in(ui.painter(), rect, what, Default::default());
        ui.vertical(|ui| {
            ui.add_space(size.px(22.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            parts::para(ui, size, "Something wrong?", text_strong, 27.0, kit::pal::text());
            parts::para(ui, size, &format!("Send {owner} a note. Details of this PC go with it."), text, 17.0, kit::pal::muted());
        });
    });
    let sending = form.sending();
    let wide = ui.available_width();
    parts::field(ui, size, &mut form.note, "What happened?", "What happened? (optional)", 4, 500, wide, !sending);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(size.px(14.0), size.px(12.0));
        ui.set_row_height(size.px(60.0));
        if pieces::call(ui, size, &report::send_label(desk.content), !sending) {
            form.send(desk.updates, desk.content);
        }
        if pieces::link("What goes with it").show(ui, size) {
            *desk.ask = Some(Ask::WithNote);
        }
        if sending {
            ui.spinner();
        }
    });
    if let Some((words, problem)) = &form.result {
        parts::para(ui, size, words, mono_bold, 15.0, if *problem { kit::pal::error() } else { kit::pal::mint() });
    }
}
