//! This PC: the four doors to its tools.

use banada_ui::{
    self as kit,
    pieces::{self, Shape, Size},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Sense, Stroke, StrokeKind};

use super::{draw::Desk, Page};
use crate::shell::Nav;

pub(super) struct Door {
    pub page: Page,
    pub name: &'static str,
    pub what: Sticker,
    pub words: &'static str,
    /// What is known about it without doing any work, and its colour.
    status: Option<(String, egui::Color32)>,
}

impl Door {
    pub fn found(&self, find: &str) -> bool {
        let all = format!("{} {} this pc tools windows disk storage clean health", self.name, self.words).to_lowercase();
        find.split_whitespace().all(|w| all.contains(w))
    }
}

/// The tools there are here, under the same conditions as ever.
pub(super) fn list(desk: &Desk) -> Vec<Door> {
    let watch = &desk.cx.settings.get().pc_watch;
    let check = match desk.around.pc_found {
        Some(0) => Some(("Your PC looks fine".to_owned(), kit::pal::mint())),
        Some(n) => Some((format!("{} to look at", kit::plural(n, "thing")), kit::pal::amber())),
        None => watch.line().filter(|l| !l.1).map(|l| (l.0, kit::pal::amber())),
    };
    let disk = watch.line().filter(|l| l.1).map(|l| (l.0, kit::pal::amber()));
    let hours = desk.hours.map(|minutes| {
        let words = match minutes {
            m @ 0..60 => format!("{m} min this year"),
            m => format!("{} h this year", m / 60),
        };
        (words, kit::pal::violet())
    });
    let mut doors = vec![Door { page: Page::CheckPc, name: "Check my PC", what: Sticker::Spyglass, words: "Why a game crashes or an install fails.", status: check }];
    // Disk space clears folders of this PC: not for a pretend friend.
    if !crate::services::pretend::on() {
        doors.push(Door { page: Page::Space, name: "Disk space", what: Sticker::IceBlock0, words: "What fills your drives, and what you can clear.", status: disk });
    }
    if let Some(page) = desk.around.winutil {
        doors.push(Door { page, name: "WinUtil", what: Sticker::HatGoggles, words: "Install apps, tweak and fix Windows.", status: None });
    }
    doors.push(Door { page: Page::Hours, name: "Game hours", what: Sticker::TrophyCupGold, words: "How long you've played each game.", status: hours });
    doors
}

/// The doors, two across where they fit. `only`: just the one of that name, as
/// a search result.
pub(super) fn doors(ui: &mut egui::Ui, size: Size, desk: &mut Desk, only: Option<&str>) {
    let doors: Vec<Door> = list(desk).into_iter().filter(|d| only.is_none_or(|name| d.name == name)).collect();
    let narrow = size.narrow();
    let gap = size.px(if narrow { 12.0 } else { 18.0 });
    let width = ui.available_width();
    let fits = |n: f32, least: f32| width >= n * size.px(least) + (n - 1.0) * gap;
    let across = match () {
        _ if only.is_some() => 1,
        _ if size.shape == Shape::Tiny => 1,
        _ if narrow => if fits(2.0, 210.0) { 2 } else { 1 },
        _ => if fits(2.0, 400.0) { 2 } else { 1 },
    };
    let wide = (width - gap * (across - 1) as f32) / across as f32;
    let (art, pad) = if narrow { (58.0, vec2(12.0, 11.0)) } else { (104.0, vec2(20.0, 18.0)) };
    let (art, pad) = (size.px(art), vec2(size.px(pad.x), size.px(pad.y)));
    let apart = size.px(if narrow { 12.0 } else { 18.0 });
    ui.add_space(size.px(10.0));
    for row in doors.chunks(across) {
        let room = (wide - 2.0 * pad.x - art - apart).max(1.0);
        let painter = ui.painter();
        let lay = |words: &str, of: fn(f32) -> egui::FontId, units: f32, color| painter.layout(words.to_owned(), size.font(of, units), color, room);
        let texts: Vec<_> = row
            .iter()
            .map(|d| {
                let name = lay(d.name, text_strong, if narrow { 18.0 } else { 21.0 }, kit::pal::text());
                let status = d.status.as_ref().map(|(words, color)| lay(words, text, 17.0, *color));
                (name, status, lay(d.words, text, 15.5, kit::pal::muted()))
            })
            .collect();
        let inside = texts.iter().map(|(a, b, c)| a.size().y + b.as_ref().map_or(0.0, |b| b.size().y + size.px(6.0)) + c.size().y).fold(art, f32::max);
        let high = (inside + 2.0 * pad.y).max(if narrow { 0.0 } else { size.px(140.0) });
        let (all, whole) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
        for (i, (door, (name, status, words))) in row.iter().zip(texts).enumerate() {
            let at = egui::Rect::from_min_size(all.min + vec2(i as f32 * (wide + gap), 0.0), vec2(wide, high));
            let response = ui.interact(at, whole.id.with(door.name), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, door.name));
            let hot = response.hovered();
            let at = at.translate(vec2(0.0, if hot { -size.px(3.0) } else { 0.0 }));
            let painter = ui.painter();
            if hot {
                pieces::shine(painter, size, at, 22.0, kit::accent(), (0.45, 18.0), (0.0, 0.0));
            }
            let edge = if hot { kit::accent() } else { kit::look().line };
            painter.rect_stroke(at, size.px(22.0), Stroke::new(size.px(2.0).max(1.0), edge), StrokeKind::Inside);
            let square = egui::Rect::from_min_size(pos2(at.left() + pad.x, at.center().y - art / 2.0), vec2(art, art));
            let square = if hot { square.expand(size.px(4.0)) } else { square };
            sticker::paint_in(painter, sticker::fitted(square, door.what, 0.5), door.what, Default::default());
            let tall = name.size().y + status.as_ref().map_or(0.0, |g| g.size().y + size.px(6.0)) + words.size().y;
            let x = at.left() + pad.x + art + apart;
            let mut y = at.center().y - tall / 2.0;
            let h = name.size().y;
            painter.galley(pos2(x, y), name, kit::pal::text());
            y += h;
            if let Some(status) = status {
                let h = status.size().y;
                painter.galley(pos2(x, y + size.px(3.0)), status, kit::pal::text());
                y += h + size.px(6.0);
            }
            painter.galley(pos2(x, y), words, kit::pal::muted());
            pieces::focus_ring(painter, size, at, &response);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                desk.nav = Some(Nav::Go(door.page));
            }
        }
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
}
