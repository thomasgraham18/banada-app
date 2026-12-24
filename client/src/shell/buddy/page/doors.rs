//! "Came to the door": the guestbook, newest first, with a wave back. The
//! whole of it opens over the page.

use banada_core::visit::Treat;
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::{Button, Fit, Part},
    sprite::Pose,
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Rect, Sense, Stroke};

use super::{super::visit::Wave, alone, heading, link, Me};
use crate::{
    games::visits::{self, Entry},
    services::friends::Sent,
    shell::Nav,
};

/// A row is at least this tall, in units.
const ROW: f32 = 112.0;
/// The heading's line.
const HEAD: f32 = 34.0;

/// What a visit left, in a line.
pub(super) fn what_they_left(entry: &Entry) -> String {
    let left = visits::left_words(entry);
    let wandered = entry.wander;
    let line = match (entry.treat, left) {
        (Some(treat), Some(left)) => format!("{} and {left}", treat.words()),
        (Some(treat), None) => treat.words().to_owned(),
        (None, Some(left)) => format!("Left {left}"),
        (None, None) if wandered => "Wandered over, footprints in the snow".to_owned(),
        (None, None) => "Footprints in the snow".to_owned(),
    };
    let mut chars = line.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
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

/// The height of a block of `rows` rows of their own size.
pub(super) fn height(rows: usize) -> f32 {
    HEAD + rows as f32 * ROW
}

/// One visitor in `rect` (units): their buddy, what they left, and the wave.
fn row(
    ui: &mut egui::Ui,
    fit: Fit,
    rect: Rect,
    entry: &Entry,
    me: &Me,
    hidden: bool,
    now: u64,
) -> Option<Nav> {
    let (x, y, w, h) = (rect.left(), rect.top(), rect.width(), rect.height());
    let painter = ui.painter().clone();
    let wide = w >= 560.0;
    let face = if wide { 110.0 } else { 92.0 };
    let size = fit.len((h - 14.0).min(face - 4.0));
    let foot = fit.pos(x + face / 2.0, y + h - 8.0);
    // Their buddy as it is now, or a stranger's footprints.
    if let Some(friend) = me.pal(&entry.pal) {
        let dressed = Dressed::from_card(&friend.card);
        alone(&painter, &dressed, foot, size, Pose::default());
    } else {
        art::paint_little_igloo(
            &painter,
            Rect::from_center_size(foot - vec2(0.0, size / 3.0), vec2(size, size * 0.55)),
            kit::accent(),
        );
    }
    let button = wave_for(entry, now, hidden, me.friends.waving(&entry.id)).button();
    let room = w - face - 12.0 - if button.is_some() { 160.0 } else { 0.0 };
    let tx = x + face + if wide { 18.0 } else { 12.0 };
    let mid = y + h / 2.0;
    let name = format!("{}'s {}", entry.who, entry.pal);
    let left = what_they_left(entry);
    fit.words(
        &painter,
        tx,
        mid - 24.0,
        Align::Min,
        text_strong,
        20.0,
        0.0,
        kit::pal::text(),
        room,
        &name,
    );
    fit.words(
        &painter,
        tx,
        mid + 3.0,
        Align::Min,
        text,
        17.0,
        0.0,
        kit::pal::muted(),
        room,
        &left,
    );
    let day = when(entry.made, now).to_uppercase();
    fit.words(
        &painter,
        tx,
        mid + 28.0,
        Align::Min,
        banada_ui::mono,
        15.5,
        0.0,
        kit::pal::muted(),
        room,
        &day,
    );
    let response = ui.interact(
        fit.rect(x, y, w - 170.0, h),
        ui.scope_id().with(("visit", &entry.id, entry.made)),
        Sense::hover(),
    );
    let how = if entry.wander {
        "wandered over"
    } else {
        "came over"
    };
    let with = entry.treat.map_or("", |t| {
        if t == Treat::Sardine {
            " with a sardine"
        } else {
            " with a salmon"
        }
    });
    let said = format!("{name} {how}{with}. {left}. {}", when(entry.made, now));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));

    let (label, can) = button?;
    let shown = if !wide && label == "Wave back" {
        "Wave"
    } else {
        label
    };
    let parts = [Part::Words(shown)];
    let mut wave = Button::outline("Wave back", &parts, kit::accent());
    // The other words say how it went.
    wave.name = label;
    (wave.enabled, wave.size) = (can, 15.0);
    let width = if wide {
        128.0
    } else if shown == "Wave" {
        92.0
    } else {
        150.0
    };
    let pressed = ui
        .push_id((&entry.id, entry.made), |ui| {
            fit.button(ui, fit.rect(x + w - width, mid - 21.0, width, 42.0), &wave)
                .clicked()
        })
        .inner;
    pressed.then(|| Nav::Wave(entry.id.clone()))
}

/// The newest `count` lines, each `h` tall, from `y` down.
#[allow(clippy::too_many_arguments)]
fn lines(
    ui: &mut egui::Ui,
    fit: Fit,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    count: usize,
    me: &Me,
    hidden: bool,
) -> Option<Nav> {
    let mut nav = None;
    let now = crate::shell::now_secs();
    for (i, entry) in me.igloo.guestbook.iter().rev().take(count).enumerate() {
        let top = y + i as f32 * h;
        nav = row(
            ui,
            fit,
            Rect::from_min_size(pos2(x, top), vec2(w, h)),
            entry,
            me,
            hidden,
            now,
        )
        .or(nav);
        if i + 1 < count.min(me.igloo.guestbook.len()) {
            let line = fit.pos(x, top + h);
            ui.painter().hline(
                line.x..=fit.pos(x + w, 0.0).x,
                line.y,
                Stroke::new(fit.len(1.5).max(1.0), kit::look().track),
            );
        }
    }
    nav
}

/// The block at (x, y): the heading, `count` rows of `h`, and the note about
/// friends not seeing the buddy. `open`: the whole guestbook is up.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &mut egui::Ui,
    fit: Fit,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    count: usize,
    me: &Me,
    hidden: bool,
    alone: bool,
    open: &mut bool,
) -> Option<Nav> {
    heading(ui, fit, x, y + 10.0, kit::accent(), "Came to the door");
    let all = me.igloo.guestbook.len();
    if all > count
        && link(
            ui,
            fit,
            x + w,
            y + 10.0,
            kit::pal::muted(),
            &format!("See all {all}"),
        )
    {
        *open = true;
    }
    let note = |ui: &mut egui::Ui, top: f32, height: f32, words: &str| {
        let rect = fit.rect(x, top, w, height);
        let font = fit.font(text, 18.0);
        let galley = ui
            .painter()
            .layout(words.to_owned(), font, kit::pal::muted(), rect.width());
        ui.painter().galley(rect.min, galley, kit::pal::muted());
        let response = ui.interact(
            rect,
            ui.scope_id().with(("door-note", height.to_bits())),
            Sense::hover(),
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    };
    const HIDDEN: &str =
        "Friends can't see your buddy. To change that, turn on \"Who uses Banada\" in Settings.";
    let mut nav = None;
    if all == 0 {
        let words = format!(
            "Nobody has been over yet. Click a friend's buddy on Home to send {} to theirs.",
            me.save.name
        );
        note(ui, y + HEAD + 8.0, 80.0, &words);
        if alone {
            note(ui, y + HEAD + 100.0, 80.0, HIDDEN);
        }
    } else {
        let count = if alone {
            count.saturating_sub(1).max(1)
        } else {
            count
        };
        nav = lines(ui, fit, x, y + HEAD, w, h, count, me, hidden);
        if alone {
            note(
                ui,
                y + HEAD + count.min(all) as f32 * h + 8.0,
                h - 8.0,
                HIDDEN,
            );
        }
    }
    if *open {
        nav = whole(ui.ctx(), fit.k.max(kit::fit::SMALL), me, hidden, open).or(nav);
    }
    nav
}

/// Every line there is, in a window over the page.
fn whole(ctx: &egui::Context, k: f32, me: &Me, hidden: bool, open: &mut bool) -> Option<Nav> {
    let screen = ctx.content_rect();
    let width = (640.0 * k).min(screen.width() - 80.0);
    let modal = egui::Modal::new(egui::Id::unique("guestbook")).show(ctx, |ui| {
        ui.set_width(width);
        kit::section_label(ui, "Guestbook");
        ui.add_space(kit::space::S);
        let tall = (screen.height() - 220.0).max(160.0);
        let nav = egui::ScrollArea::vertical()
            .max_height(tall)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let count = me.igloo.guestbook.len();
                let (rect, _) = ui.allocate_exact_size(
                    vec2(
                        ui.available_width() - kit::SCROLL_BAR_WIDTH,
                        count as f32 * ROW * k,
                    ),
                    Sense::hover(),
                );
                let fit = Fit::new(rect.min, k);
                lines(ui, fit, 0.0, 0.0, rect.width() / k, ROW, count, me, hidden)
            });
        ui.add_space(kit::space::S);
        let close = kit::small_button(ui, "Close", true);
        (nav.inner, close)
    });
    let done = modal.should_close();
    let (nav, close) = modal.inner;
    if close || done {
        *open = false;
    }
    nav
}
