//! "Came to the door": the guestbook in plain rows, newest first, with a wave
//! back. The whole of it opens over the page.

use banada_core::visit::Treat;
use banada_ui::tip::Tip as _;
use banada_ui::{
    self as kit, boxed,
    buddy::{self as art, Dressed},
    fit::{Button, Fit, Part},
    sprite::Pose,
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Rect, Sense, Stroke};

use super::{super::{lineup, visit::Wave}, alone, heading, link, Me};
use crate::{
    games::visits::{self, Entry},
    services::friends::Sent,
    shell::{Nav, Page},
};

/// A row's height, in units.
const ROW: f32 = 112.0;
/// The heading's line.
const HEAD: f32 = 34.0;
/// A row of the whole guestbook, in points.
const BOOK_ROW: f32 = 72.0;

/// Who came and what they left, in a line. `animal`: what their buddy is.
pub(super) fn what_they_left(entry: &Entry, animal: &str) -> String {
    let left = visits::left_words(entry);
    let things = match (entry.treat, left) {
        (Some(treat), Some(left)) => Some(format!("{} and {left}", treat.words())),
        (Some(treat), None) => Some(treat.words().to_owned()),
        (None, left) => left,
    };
    let did = match things {
        Some(things) => format!("brought {things}"),
        None if entry.wander => "wandered over".to_owned(),
        None => "left footprints".to_owned(),
    };
    format!("{}'s {animal} {did}", entry.who)
}

/// "Today", "Yesterday" or how many days ago.
pub(super) fn when(made: u64, now: u64) -> String {
    match now.saturating_sub(made) / 86_400 {
        0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        n => format!("{n} days ago"),
    }
}

/// How waving at this line stands. `hidden`: Appear Offline.
fn wave_for(entry: &Entry, now: u64, hidden: bool, sent: Option<Sent>) -> Wave {
    match () {
        _ if entry.waved => Wave::Yes(Some(Sent::Ok)),
        _ if !visits::waveable(entry, now) => Wave::No,
        _ if hidden => Wave::Hidden,
        _ => Wave::Yes(sent),
    }
}

/// How many rows `tall` units hold: three at least, more in a tall window.
pub(super) fn rows(tall: f32) -> usize {
    (((tall - HEAD) / 122.0) as usize).max(3)
}

/// The height of a block of `rows` rows.
pub(super) fn height(rows: usize) -> f32 {
    HEAD + rows as f32 * ROW
}

/// One visitor in `rect` (units): their buddy, what they left, the day, and
/// the wave under it.
fn row(ui: &mut egui::Ui, fit: Fit, rect: Rect, entry: &Entry, me: &Me, hidden: bool, now: u64) -> Option<Nav> {
    let (x, y, w, h) = (rect.left(), rect.top(), rect.width(), rect.height());
    let painter = ui.painter().clone();
    let face = 66.0;
    let size = fit.len((h - 30.0).min(face));
    let mid = y + h / 2.0;
    let foot = fit.pos(x + face / 2.0, mid) + vec2(0.0, size / 2.0);
    // Their buddy as it is now, or a stranger's footprints.
    let mut animal = "buddy".to_owned();
    if let Some(friend) = me.pal(&entry.pal) {
        let dressed = Dressed::from_card(&friend.card);
        animal = dressed.animal_in_words();
        alone(&painter, &dressed, foot, size, Pose::default());
        // Theirs opens their card. Somebody may have come more than once.
        ui.push_id((&entry.id, entry.made), |ui| lineup::opens_card(ui, Rect::from_center_size(foot - vec2(0.0, size / 2.0), vec2(size, size)), &friend.key, lineup::owner(friend)));
    } else {
        art::paint_little_igloo(&painter, Rect::from_center_size(foot - vec2(0.0, size / 3.0), vec2(size, size * 0.55)), kit::accent());
    }
    let button = wave_for(entry, now, hidden, me.friends.waving(&entry.id)).button();
    let right = if button.is_some() { 124.0 } else { 110.0 };
    let tx = x + face + 16.0;
    let room = w - face - 16.0 - right - 10.0;
    let left = what_they_left(entry, &animal);
    let more = fit.second_line(&painter, text, 20.0, room, &left);
    fit.words(&painter, tx, mid - 13.0 - more / 2.0, Align::Min, text_strong, 24.0, 0.0, kit::pal::text(), room, &entry.pal);
    fit.two_lines(&painter, tx, mid + 15.0 - more / 2.0, Align::Min, text, 20.0, kit::pal::text_body(), room, &left);
    let day = when(entry.made, now);
    let day_at = if button.is_some() { mid - 24.0 } else { mid };
    fit.words(&painter, x + w, day_at, Align::Max, banada_ui::mono, 20.0, 0.0, kit::pal::muted(), right, &day);
    let response = ui.interact(fit.rect(x, y, w - right, h), ui.scope_id().with(("visit", &entry.id, entry.made)), Sense::hover());
    let how = if entry.wander { "wandered over" } else { "came over" };
    let with = entry.treat.map_or("", |t| if t == Treat::Sardine { " with a sardine" } else { " with a salmon" });
    let said = format!("{}'s {} {how}{with}. {left}. {day}", entry.who, entry.pal);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));

    let (label, can) = button?;
    let shown = if label == "Wave back" { "Wave" } else { label };
    let parts = [Part::Words(shown)];
    let mut wave = Button::outline("Wave back", &parts, kit::accent());
    // The other words say how it went.
    wave.name = label;
    (wave.enabled, wave.size) = (can, 15.0);
    let pressed = ui.push_id((&entry.id, entry.made), |ui| fit.button(ui, fit.rect(x + w - right, mid - 4.0, right, 42.0), &wave).clicked()).inner;
    pressed.then(|| Nav::Wave(entry.id.clone()))
}

/// One line of the whole guestbook, in points: the buddy, what they left,
/// then the day and the wave on one line.
fn book_row(ui: &mut egui::Ui, rect: Rect, entry: &Entry, me: &Me, hidden: bool, now: u64) -> Option<Nav> {
    let painter = ui.painter().clone();
    let mid = rect.center().y;
    let face = 54.0;
    let foot = pos2(rect.left() + face / 2.0, mid + face / 2.0);
    let mut animal = "buddy".to_owned();
    if let Some(friend) = me.pal(&entry.pal) {
        let dressed = Dressed::from_card(&friend.card);
        animal = dressed.animal().to_lowercase();
        alone(&painter, &dressed, foot, face, Pose::default());
    } else {
        art::paint_little_igloo(&painter, Rect::from_center_size(foot - vec2(0.0, face / 3.0), vec2(face, face * 0.55)), kit::accent());
    }
    let button = wave_for(entry, now, hidden, me.friends.waving(&entry.id)).button();
    let wave_at = Rect::from_min_size(pos2(rect.right() - 92.0, mid - 19.0), vec2(92.0, 38.0));
    let day = when(entry.made, now);
    let day_at = if button.is_some() { wave_at.left() - 14.0 } else { rect.right() };
    let dated = painter.text(pos2(day_at, mid), egui::Align2::RIGHT_CENTER, &day, banada_ui::mono(13.0), kit::pal::muted());
    let tx = rect.left() + face + 16.0;
    let left = what_they_left(entry, &animal);
    let room = (dated.left() - tx - 14.0).max(60.0);
    let name = painter.layout(entry.pal.clone(), text_strong(17.0), kit::pal::text(), room);
    let words = painter.layout(left.clone(), text(14.5), kit::pal::text_body(), room);
    let top = mid - (name.size().y + 1.0 + words.size().y) / 2.0;
    let below = top + name.size().y + 1.0;
    painter.galley(pos2(tx, top), name, kit::pal::text());
    painter.galley(pos2(tx, below), words, kit::pal::text_body());
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, kit::look().line.gamma_multiply(0.35)));
    let response = ui.interact(Rect::from_min_max(rect.min, pos2(dated.right(), rect.bottom())), ui.scope_id().with(("visit", &entry.id, entry.made)), Sense::hover());
    let how = if entry.wander { "wandered over" } else { "came over" };
    let with = entry.treat.map_or("", |t| if t == Treat::Sardine { " with a sardine" } else { " with a salmon" });
    let said = format!("{}'s {} {how}{with}. {left}. {day}", entry.who, entry.pal);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));

    let (label, can) = button?;
    // The other words say how it went.
    let shown = if label == "Wave back" { "Wave" } else { label };
    boxed::quiet_in(ui, wave_at, ui.scope_id().with(("wave", &entry.id, entry.made)), shown, label, can).then(|| Nav::Wave(entry.id.clone()))
}

/// The newest `count` lines, each `h` tall, from `y` down, a thin line under
/// each.
#[allow(clippy::too_many_arguments)]
fn lines(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, w: f32, h: f32, count: usize, me: &Me, hidden: bool) -> Option<Nav> {
    let mut nav = None;
    let now = crate::shell::now_secs();
    for (i, entry) in me.igloo.guestbook.iter().rev().take(count).enumerate() {
        let top = y + i as f32 * h;
        nav = row(ui, fit, Rect::from_min_size(pos2(x, top), vec2(w, h)), entry, me, hidden, now).or(nav);
        let line = fit.pos(x, top + h);
        ui.painter().hline(line.x..=fit.pos(x + w, 0.0).x, line.y, Stroke::new(fit.len(1.5).max(1.0), kit::look().track));
    }
    nav
}

/// The block at (x, y): the heading, `count` rows of `h`, and the note about
/// friends not seeing the buddy. `open`: the whole guestbook is up.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, w: f32, h: f32, count: usize, me: &Me, hidden: bool, alone: bool, open: &mut bool) -> Option<Nav> {
    heading(ui, fit, x, y + 10.0, kit::accent(), "Came to the door");
    let all = me.igloo.guestbook.len();
    if all > count && link(ui, fit, x + w, y + 10.0, kit::pal::muted(), &format!("See all {all}")) {
        *open = true;
    }
    let note = |ui: &mut egui::Ui, top: f32, height: f32, words: &str| {
        let rect = fit.rect(x, top, w, height);
        let font = fit.font(text, 18.0);
        let galley = ui.painter().layout(words.to_owned(), font, kit::pal::muted(), rect.width());
        ui.painter().galley(rect.min, galley, kit::pal::muted());
        let response = ui.interact(rect, ui.scope_id().with(("door-note", height.to_bits())), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    };
    const HIDDEN: &str = "Friends can't see your buddy. To change that, turn on \"Who uses Banada\" in Settings.";
    let mut nav = None;
    if all == 0 {
        note(ui, y + HEAD + 6.0, 30.0, "Nobody has been over yet.");
        let parts = [Part::Words("Go visiting")];
        let go = Button::quiet("Go visiting", &parts, kit::pal::text());
        let response = fit.button(ui, fit.rect(x, y + HEAD + 48.0, 200.0, 56.0), &go);
        if response.clicked() {
            nav = Some(Nav::Go(Page::Home));
        }
        response.tip(format!("Click a friend's buddy on Home to send {} to theirs.", me.save.name));
        if alone {
            note(ui, y + HEAD + 120.0, 80.0, HIDDEN);
        }
    } else {
        let count = if alone { count.saturating_sub(1).max(1) } else { count };
        nav = lines(ui, fit, x, y + HEAD, w, h, count, me, hidden);
        if alone {
            note(ui, y + HEAD + count.min(all) as f32 * h + 8.0, h - 8.0, HIDDEN);
        }
    }
    if *open {
        nav = whole(ui.ctx(), me, hidden, open).or(nav);
    }
    nav
}

/// Every line there is, in a window over the page.
fn whole(ctx: &egui::Context, me: &Me, hidden: bool, open: &mut bool) -> Option<Nav> {
    let screen = ctx.content_rect();
    let width = 572.0_f32.min(screen.width() - 148.0);
    let color = kit::accent();
    let modal = egui::Modal::new(egui::Id::unique("guestbook"))
        .frame(boxed::frame(color, boxed::ROUND_BIG).inner_margin(egui::Margin { left: 34, right: 34, top: 22, bottom: 30 }))
        .backdrop_color(kit::look().ground.gamma_multiply(0.75))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.vertical_centered(|ui| kit::script_title(ui, "Guestbook", 46.0));
            ui.add_space(kit::space::S);
            let tall = (screen.height() - 260.0).max(160.0);
            let nav = egui::ScrollArea::vertical().max_height(tall).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let now = crate::shell::now_secs();
                let wide = ui.available_width() - kit::SCROLL_BAR_WIDTH;
                let mut nav = None;
                for entry in me.igloo.guestbook.iter().rev() {
                    let (rect, _) = ui.allocate_exact_size(vec2(wide, BOOK_ROW), Sense::hover());
                    nav = book_row(ui, rect, entry, me, hidden, now).or(nav);
                }
                nav
            });
            ui.add_space(kit::space::M);
            let close = ui.vertical_centered(|ui| boxed::quiet(ui, "Close", true)).inner;
            (nav.inner, close)
        });
    boxed::lip(&ctx.layer_painter(modal.response.layer_id), modal.response.rect, color, boxed::ROUND_BIG);
    let done = modal.should_close();
    let (nav, close) = modal.inner;
    if close || done {
        *open = false;
    }
    nav
}
