//! The drives as bars of bricks: only what has really been measured has a
//! brick of its own, the rest in use is "Everything else".

use banada_ui::tip::Tip as _;
use std::path::{Component, Path, Prefix};

use banada_core::pc::Disk;
use banada_ui::{
    self as kit, round_size,
    pieces::{self, Size},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, Layout, Rect, RichText, Sense, Ui, WidgetInfo};

use super::{SpacePage, LISTED};
use crate::services::space::Place;

/// The drive a path is on, as the drives are named ("C:").
fn drive_of(path: &Path) -> Option<String> {
    let Component::Prefix(prefix) = path.components().next()? else { return None };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else { return None };
    Some(format!("{}:", char::from(letter.to_ascii_uppercase())))
}

/// Something measured: what it is, on which drive, and its bytes.
type Measured = (String, String, u64);

/// What of each drive has really been measured: the places that are one
/// folder, and the Steam games listed (each game has a folder of its own).
fn measured(places: &[Place]) -> Vec<Measured> {
    let mut out: Vec<Measured> = Vec::new();
    let mut add = |name: &str, drive: Option<String>, bytes: u64| {
        let Some(drive) = drive else { return };
        match out.iter_mut().find(|m| m.0 == name && m.1 == drive) {
            Some(m) => m.2 += bytes,
            None => out.push((name.to_owned(), drive, bytes)),
        }
    };
    for place in places {
        match &place.folder {
            Some(folder) => add(place.name, drive_of(folder), place.bytes),
            None => {
                // Only the biggest games are listed: say so when the list is full.
                let cut = place.biggest.len() >= LISTED;
                let name = if cut { "Biggest Steam games" } else { place.name };
                for game in &place.biggest {
                    add(name, drive_of(&game.folder), game.bytes);
                }
            }
        }
    }
    out
}

pub(super) fn color_of(name: &str) -> Color32 {
    match name {
        "Videos" => kit::pal::coral(),
        "Downloads" => kit::pal::amber(),
        "Documents" => kit::pal::violet(),
        n if n.starts_with("Minecraft") => kit::pal::mint(),
        n if n.ends_with("games") => kit::accent(),
        _ => kit::look().line,
    }
}

/// One drive's bricks: what was measured on it and is big enough to see, then
/// everything else in use.
fn bricks(disk: &Disk, measured: &[Measured]) -> Vec<(String, u64)> {
    let total = disk.total_mb << 20;
    let mut left = disk.total_mb.saturating_sub(disk.free_mb) << 20;
    let mut on_it: Vec<&Measured> = measured.iter().filter(|m| m.1.eq_ignore_ascii_case(&disk.name)).collect();
    on_it.sort_by_key(|m| std::cmp::Reverse(m.2));
    let mut out = Vec::new();
    for (name, _, bytes) in on_it {
        // Never more than is in use (a folder may be inside another).
        let bytes = (*bytes).min(left);
        if bytes >= total / 100 && bytes > 0 {
            out.push((name.clone(), bytes));
            left -= bytes;
        }
    }
    if left > 0 {
        out.push(("Everything else".to_owned(), left));
    }
    out
}

pub(super) fn drives(ui: &mut Ui, size: Size, page: &SpacePage) {
    if page.drives.is_empty() {
        return;
    }
    let measured = measured(&page.places);
    for disk in &page.drives {
        drive(ui, size, disk, &bricks(disk, &measured));
        ui.add_space(size.px(20.0).round());
    }
    ui.add_space((size.px(10.0) - ui.spacing().item_spacing.y).round());
}

fn drive(ui: &mut Ui, size: Size, disk: &Disk, parts: &[(String, u64)]) {
    let free = disk.free_mb << 20;
    let total = disk.total_mb << 20;
    let color = if disk.free_mb * 10 < disk.total_mb { kit::pal::error() } else { kit::pal::mint() };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size.px(7.0);
        ui.label(RichText::new(&disk.name).font(size.font(text_strong, 21.0)).color(kit::pal::text()));
        ui.label(RichText::new(format!("{} free", round_size(free))).font(size.font(text_strong, 18.0)).color(color));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("of {}", round_size(total))).font(size.font(text, 15.5)).color(kit::pal::muted()));
        });
    });
    ui.add_space((size.px(9.0) - ui.spacing().item_spacing.y).round());
    let id = ui.scope_id().with(("bricks", &disk.name));
    let lit: Option<usize> = ui.data(|d| d.get_temp(id));
    let mut hot = None;
    // Each brick's share of forty, as in the drawing; the free one last.
    let share = |bytes: u64| (bytes as f32 / total.max(1) as f32 * 40.0).round().max(1.0);
    let shares: Vec<f32> = parts.iter().map(|p| share(p.1)).chain([(free as f32 / total.max(1) as f32 * 40.0).max(1.0)]).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(44.0)), Sense::hover());
    let gap = size.px(4.0);
    let least = size.px(7.0);
    let room = rect.width() - gap * (shares.len() - 1) as f32 - least * shares.len() as f32;
    let all: f32 = shares.iter().sum();
    let mut x = rect.left();
    for (i, s) in shares.iter().enumerate() {
        let wide = least + room.max(0.0) * s / all;
        let brick = Rect::from_min_size(pos2(x, rect.top()), vec2(wide, rect.height()));
        x += wide + gap;
        let part = parts.get(i);
        let name = part.map_or_else(|| format!("Free, {}", round_size(free)), |(n, b)| format!("{n}, {}", round_size(*b)));
        let response = ui.interact(brick, id.with(i), Sense::click());
        let said = format!("{} {name}", disk.name);
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, &said));
        let painter = ui.painter();
        let radius = size.px(8.0);
        let on = response.hovered() || response.has_focus();
        if on {
            hot = Some(i);
        }
        match part {
            Some((what, _)) => {
                let color = color_of(what);
                let glow = kit::look().glow;
                if glow > 0.0 {
                    kit::fit::soft(painter, brick, radius, color.gamma_multiply(0.45 * glow), size.px(9.0), false);
                    kit::fit::soft(painter, brick, radius, color.gamma_multiply(0.55 * glow), size.px(12.0), true);
                }
                if on || lit == Some(i) {
                    painter.rect_filled(brick, radius, color.gamma_multiply(0.45));
                }
                painter.rect_stroke(brick, radius, egui::Stroke::new(size.px(2.0).max(1.0), color), egui::StrokeKind::Inside);
            }
            None => dashed(painter, brick, size, if on { kit::pal::text() } else { kit::look().line }),
        }
        pieces::focus_ring(painter, size, brick, &response);
        response.tip(name);
    }
    ui.add_space((size.px(9.0) - ui.spacing().item_spacing.y).round());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(size.px(20.0), size.px(4.0));
        for (i, (name, bytes)) in parts.iter().enumerate() {
            let words = format!("{name}, {}", round_size(*bytes));
            let galley = kit::fit::line(ui.painter(), ui.max_rect().width() - size.px(18.0), kit::fit::LEAST_TEXT, size.font(text, 15.5), 0.0, Color32::PLACEHOLDER, &words);
            let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(size.px(17.0), 0.0), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, &words));
            if response.hovered() {
                hot = Some(i);
            }
            let painter = ui.painter();
            pieces::dot(painter, size, pos2(rect.left() + size.px(5.0), rect.center().y), color_of(name));
            let color = if response.hovered() || lit == Some(i) { kit::pal::text() } else { kit::pal::muted() };
            painter.galley(pos2(rect.left() + size.px(17.0), rect.top()), galley, color);
        }
    });
    if hot != lit {
        ui.data_mut(|d| {
            if let Some(i) = hot {
                d.insert_temp(id, i);
            } else {
                d.remove::<usize>(id);
            }
        });
        ui.ctx().request_repaint();
    }
}

/// The free brick: a broken line.
fn dashed(painter: &egui::Painter, rect: Rect, size: Size, color: Color32) {
    let stroke = egui::Stroke::new(size.px(2.0).max(1.0), color);
    let r = size.px(8.0).min(rect.width() / 2.0);
    let rect = rect.shrink(stroke.width / 2.0);
    let corner = |x: f32, y: f32, from: f32| {
        (0..=6).map(move |i| pos2(x, y) + egui::Vec2::angled((from + i as f32 / 6.0) * std::f32::consts::FRAC_PI_2) * r)
    };
    let mut points: Vec<egui::Pos2> = corner(rect.left() + r, rect.top() + r, 2.0).collect();
    points.extend(corner(rect.right() - r, rect.top() + r, 3.0));
    points.extend(corner(rect.right() - r, rect.bottom() - r, 0.0));
    points.extend(corner(rect.left() + r, rect.bottom() - r, 1.0));
    points.push(points[0]);
    painter.extend(egui::Shape::dashed_line(&points, stroke, size.px(6.0), size.px(4.0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bricks_are_only_what_was_measured() {
        let gb = 1u64 << 30;
        let disk = Disk { name: "C:".into(), free_mb: 500 << 10, total_mb: 1000 << 10, ..Disk::default() };
        let m = |name: &str, drive: &str, g: u64| (name.to_owned(), drive.to_owned(), g * gb);
        let got = bricks(&disk, &[m("Videos", "c:", 100), m("Desktop", "C:", 1), m("Music", "D:", 50)]);
        assert_eq!(got, [("Videos".to_owned(), 100 * gb), ("Everything else".to_owned(), 400 * gb)]);
        // Never more than the drive has in use.
        assert_eq!(bricks(&disk, &[m("Videos", "C:", 900)]), [("Videos".to_owned(), 500 * gb)]);
    }

    #[test]
    #[cfg(windows)] // Windows paths
    fn a_path_says_its_drive() {
        assert_eq!(drive_of(Path::new(r"c:\Users")), Some("C:".into()));
        assert_eq!(drive_of(Path::new(r"\\server\share")), None);
    }
}
