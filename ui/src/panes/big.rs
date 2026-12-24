//! The larger pieces single pages are built round: the three stops of an
//! update, Today's village, tiles that do something, the console, Discord as it
//! will look, the drop zone and the backups' timeline.

use eframe::egui::{
    self, pos2, vec2, Color32, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, UiBuilder,
};

use super::{
    art,
    list::{focus_ring, read_out, wrapped},
    style::{faint, K},
    Page, AM, CY, EDGE, MI, MUT, TX, VI,
};
use crate::{
    buddy::{paint_stage, Dressed},
    fit::{dashed, soft},
    mono_bold,
    sprite::Pose,
    sticker::Sticker,
    text_medium, text_strong,
};

fn clickable(ui: &mut egui::Ui, id: egui::Id, rect: Rect, name: &str) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response
}

pub(super) fn next_id(ui: &mut egui::Ui) -> egui::Id {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    id
}

/// One of three stops something passes through.
pub struct Stop<'a> {
    pub color: Color32,
    /// The small label ("Server").
    pub label: &'a str,
    /// The large word ("Behind").
    pub head: &'a str,
    pub line: &'a str,
    pub picture: Sticker,
}

/// Stops side by side with arrows between; `lit[i]`: the arrow after stop i is
/// passed. `acts` draws a stop's buttons.
pub fn stops(ui: &mut egui::Ui, p: Page, all: &[Stop<'_>], lit: &[bool], mut acts: impl FnMut(&mut egui::Ui, usize)) {
    let k = p.k;
    let n = all.len().max(1);
    let arrow = k.l(if p.small { 30.0 } else { 60.0 });
    let room = ui.available_width();
    let wide = (room - arrow * (n - 1) as f32) / n as f32;
    let origin = ui.cursor().min;
    let id = next_id(ui);
    let was: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(k.l(120.0));
    let pad = if p.small { k.v(15.0, 14.0) } else { k.v(26.0, 24.0) };
    let mut high: f32 = 0.0;
    for (i, stop) in all.iter().enumerate() {
        let x = origin.x + i as f32 * (wide + arrow);
        let rect = Rect::from_min_size(pos2(x, origin.y), vec2(wide, was));
        let painter = ui.painter();
        let radius = k.l(20.0);
        soft(painter, rect, radius, faint(stop.color, 0.4), k.l(16.0), false);
        soft(painter, rect, radius, faint(stop.color, 0.09), k.l(20.0), true);
        painter.rect_stroke(rect, radius, Stroke::new(k.l(2.0).max(1.0), stop.color), StrokeKind::Inside);

        let inner = rect.shrink2(pad);
        let (pic_wide, pic_high) = match () {
            _ if p.tight => (0.0, 0.0),
            _ if p.small => (k.l(80.0).min(wide * 0.32), k.l(64.0)),
            _ => (k.l(210.0).min(wide * 0.42), k.l(170.0)),
        };
        if pic_wide > 0.0 {
            art::thing(painter, stop.picture, Rect::from_min_size(pos2(inner.right() - pic_wide, inner.top()), vec2(pic_wide, pic_high)), 1.0);
        }
        let text = Rect::from_min_size(inner.min, vec2(inner.width() - pic_wide, inner.height()));
        let mut child = ui.new_child(UiBuilder::new().scope_id(id.with(i)).max_rect(text));
        {
            let ui = &mut child;
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.set_width(text.width());
            let label = ui.painter().layout_job(crate::spaced_job(&stop.label.to_uppercase(), k.font(mono_bold, 12.5), MUT, 0.15));
            let head = wrapped(ui, k, text_strong, if p.small { 21.0 } else { 34.0 }, stop.color, text.width(), stop.head);
            let line = wrapped(ui, k, text_medium, if p.small { 13.5 } else { 15.0 }, TX, text.width(), stop.line);
            let tall = label.size().y + k.l(10.0) + head.size().y + k.l(8.0) + line.size().y;
            let (at, response) = ui.allocate_exact_size(vec2(text.width(), tall), Sense::hover());
            read_out(&response, &format!("{}: {}. {}", stop.label, stop.head, stop.line));
            let painter = ui.painter();
            let mut y = at.top();
            painter.galley(pos2(at.left(), y), label.clone(), MUT);
            y += label.size().y + k.l(10.0);
            painter.galley(pos2(at.left(), y), head.clone(), stop.color);
            y += head.size().y + k.l(8.0);
            painter.galley(pos2(at.left(), y), line, TX);
        }
        let words_high = child.min_rect().height().max(pic_high);
        let under = Rect::from_min_size(pos2(inner.left(), inner.top() + words_high + k.l(16.0)), vec2(inner.width(), k.l(120.0)));
        let mut buttons = ui.new_child(UiBuilder::new().scope_id(id.with(("acts", i))).max_rect(under));
        buttons.spacing_mut().item_spacing = k.v(10.0, 8.0);
        buttons.horizontal_wrapped(|ui| acts(ui, i));
        let took = buttons.min_rect().height();
        let took = if buttons.min_rect().width() > 1.0 && took > 1.0 { k.l(16.0) + took } else { 0.0 };
        high = high.max(words_high + took + 2.0 * pad.y);

        if i + 1 < n {
            let color = if lit.get(i).copied().unwrap_or(false) { MI } else { EDGE };
            let y = origin.y + was / 2.0;
            let (a, b) = (rect.right() + arrow * 0.14, rect.right() + arrow * 0.86);
            let stroke = Stroke::new(k.l(2.0).max(1.0), color);
            ui.painter().extend(egui::Shape::dashed_line(&[pos2(a, y), pos2(b, y)], stroke, k.l(6.0), k.l(4.0)));
            let head = k.l(8.0);
            ui.painter().add(egui::Shape::line(vec![pos2(b - head, y - head), pos2(b, y), pos2(b - head, y + head)], stroke));
        }
    }
    if (high - was).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, high));
        ui.ctx().request_discard("the stops changed their height");
    }
    ui.allocate_exact_size(vec2(room, high), Sense::hover());
    ui.add_space(k.l(6.0));
}

/// What stands in the village.
pub enum Figure<'a> {
    Sticker(Sticker),
    Buddy(&'a Dressed),
}

/// One thing on Today's ground, clickable.
pub struct Stand<'a> {
    pub figure: Figure<'a>,
    pub name: &'a str,
    pub line: &'a str,
    /// The name's colour and the hover's glow.
    pub color: Color32,
    /// How high it stands, in units, in a large window.
    pub high: f32,
    /// Neighbours with the same number stand together.
    pub group: u8,
}

/// The village on its glowing ground. Returns the one clicked.
pub fn scene(ui: &mut egui::Ui, p: Page, all: &[Stand<'_>]) -> Option<usize> {
    let k = p.k;
    let room = ui.available_width();
    let (tall, foot) = match () {
        _ if p.small => (0.0, if p.tight { 54.0 } else { 60.0 }),
        _ if p.wide => (440.0, 72.0),
        _ => (390.0, 72.0),
    };
    let size_of = |s: &Stand<'_>| {
        let high = match s.figure {
            _ if !p.small => s.high,
            Figure::Buddy(_) => 84.0,
            Figure::Sticker(_) => s.high.min(208.0) * 0.72,
        };
        let wide = match s.figure {
            Figure::Sticker(what) => high * what.size().x / what.size().y,
            Figure::Buddy(_) => high,
        };
        (k.l(wide), k.l(high))
    };
    let words: Vec<_> = all
        .iter()
        .map(|s| {
            let lay = |of, units, color, words: &str| ui.painter().layout_no_wrap(words.to_owned(), k.font(of, units), color);
            let (name_units, line_units) = if p.tight { (12.0, 11.5) } else if p.small { (13.5, 11.5) } else { (15.0, 13.0) };
            let ink = if matches!(s.figure, Figure::Buddy(_)) { TX } else { s.color };
            let line = (!s.line.is_empty() && !(p.tight && matches!(s.figure, Figure::Sticker(_)))).then(|| lay(text_medium, line_units, MUT, s.line));
            (lay(text_strong, name_units, ink, s.name), line)
        })
        .collect();
    let text_wide: Vec<f32> = words.iter().map(|(a, b)| a.size().x.max(b.as_ref().map_or(0.0, |g| g.size().x))).collect();
    let groups = all.windows(2).filter(|w| w[0].group != w[1].group).count();
    let within = k.l(if p.small { 6.0 } else { 14.0 });
    let side = k.l(10.0);
    // The pictures shrink until everything stands side by side.
    let mut shrink = 1.0_f32;
    let slot = |i: usize, shrink: f32| (size_of(&all[i]).0 * shrink).max(text_wide[i]);
    let need = |shrink: f32| {
        (0..all.len()).map(|i| slot(i, shrink)).sum::<f32>() + within * all.len().saturating_sub(1) as f32 + 2.0 * side
    };
    while need(shrink) > room && shrink > 0.45 {
        shrink -= 0.03;
    }
    // A small window has no height to spare: the village is only as high as
    // the tallest thing in it.
    let highest = all.iter().map(|s| size_of(s).1 * shrink).fold(0.0, f32::max);
    let high = if p.small { highest + k.l(foot + 8.0) } else { k.l(tall) };
    let (rect, _) = ui.allocate_exact_size(vec2(room, high), Sense::hover());
    let ground = rect.bottom() - k.l(foot);
    ground_line(ui.painter(), k, rect.x_range(), ground);
    let spare = (room - need(shrink)).max(0.0);
    let between = if groups > 0 { spare / groups as f32 } else { 0.0 };
    // Still too wide: every slot gives way alike.
    let squeeze = (room / need(shrink)).min(1.0);

    let mut clicked = None;
    let id = next_id(ui);
    let mut x = rect.left() + side + if groups == 0 { spare / 2.0 } else { 0.0 };
    for (i, stand) in all.iter().enumerate() {
        if i > 0 {
            x += within * squeeze + if all[i - 1].group != stand.group { between } else { 0.0 };
        }
        let wide = slot(i, shrink) * squeeze;
        let area = Rect::from_min_max(pos2(x, rect.top()), pos2(x + wide, rect.bottom()));
        x += wide;
        let (pw, ph) = size_of(stand);
        let pic = Rect::from_min_max(
            pos2(area.center().x - pw * shrink / 2.0, ground - ph * shrink),
            pos2(area.center().x + pw * shrink / 2.0, ground),
        );
        let words_name = if stand.line.is_empty() { stand.name.to_owned() } else { format!("{}, {}", stand.name, stand.line) };
        let response = clickable(ui, id.with(i), Rect::from_min_max(pos2(area.left(), pic.top()), area.max), &words_name);
        let hot = response.hovered() || response.has_focus();
        if hot {
            soft(ui.painter(), pic.shrink(pic.width() * 0.2), pic.width() * 0.3, faint(stand.color, 0.3), k.l(30.0), false);
        }
        match stand.figure {
            Figure::Sticker(what) => art::standing(ui.painter(), what, pic),
            Figure::Buddy(d) => {
                let moving = super::style::moving(ui.ctx());
                let time = ui.input(|i| i.time);
                let size = pic.height() * 1.05;
                let at = pos2(pic.center().x, pic.bottom());
                paint_stage(ui.painter(), d, at, size / d.relative_size().max(1.0), Pose::default(), moving.then_some(time + i as f64 * 0.7));
            }
        }
        let (name, line) = &words[i];
        let mut y = ground + k.l(if p.small { 7.0 } else { 10.0 });
        let clip = ui.painter().with_clip_rect(area.expand2(vec2(within / 2.0, 0.0)).intersect(ui.clip_rect()));
        for galley in [Some(name), line.as_ref()].into_iter().flatten() {
            clip.galley(pos2(area.center().x - galley.size().x / 2.0, y), galley.clone(), MUT);
            y += galley.size().y;
        }
        focus_ring(ui, k, &response, area, 8.0);
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// The line the village stands on, cyan running into amber.
pub fn ground_line(painter: &egui::Painter, k: K, x: egui::Rangef, y: f32) {
    let stops = [(0.0, CY), (0.35, MI), (0.7, VI), (1.0, AM)];
    let glow = Rect::from_x_y_ranges(x, y - k.l(1.0)..=y + k.l(1.0));
    soft(painter, glow, k.l(1.0), faint(CY, 0.6), k.l(14.0), false);
    let mut mesh = egui::Mesh::default();
    for (i, (at, color)) in stops.iter().enumerate() {
        let px = x.min + x.span() * at;
        mesh.colored_vertex(pos2(px, y - k.l(1.0)), *color);
        mesh.colored_vertex(pos2(px, y + k.l(1.0).max(1.0)), *color);
        if i > 0 {
            let b = (i as u32) * 2;
            mesh.add_triangle(b - 2, b - 1, b);
            mesh.add_triangle(b - 1, b + 1, b);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// A tile that does something.
pub struct Do<'a> {
    pub picture: Sticker,
    pub title: &'a str,
    pub line: &'a str,
    /// The hover's colour.
    pub color: Color32,
}

/// Tiles in as many columns as fit. Returns the one clicked.
pub fn doing(ui: &mut egui::Ui, k: K, all: &[Do<'_>]) -> Option<usize> {
    ui.add_space(k.l(8.0));
    let mut clicked = None;
    let id = next_id(ui);
    let gap = k.l(11.0);
    let room = ui.available_width();
    let n = (((room + gap) / (k.l(230.0) + gap)).floor() as usize).max(1);
    let wide = (room - gap * (n - 1) as f32) / n as f32;
    for (r, row) in all.chunks(n).enumerate() {
        let text = wide - k.l(12.0 + 54.0 + 11.0 + 10.0);
        let words: Vec<_> = row
            .iter()
            .map(|d| (wrapped(ui, k, text_strong, 15.0, TX, text, d.title), wrapped(ui, k, text_medium, 13.0, MUT, text, d.line)))
            .collect();
        let high = words.iter().map(|(a, b)| a.size().y + b.size().y + k.l(22.0)).fold(k.l(74.0), f32::max);
        let (line, _) = ui.allocate_exact_size(vec2(room, high), Sense::hover());
        for (c, (what, (title, under))) in row.iter().zip(words).enumerate() {
            let i = r * n + c;
            let cell = Rect::from_min_size(pos2(line.left() + c as f32 * (wide + gap), line.top()), vec2(wide, high));
            let response = clickable(ui, id.with(i), cell, &format!("{}, {}", what.title, what.line));
            let hot = response.hovered() || response.has_focus();
            let cell = if hot { cell.translate(vec2(0.0, -k.l(2.0))) } else { cell };
            let painter = ui.painter();
            if hot {
                soft(painter, cell, k.l(15.0), faint(what.color, 0.35), k.l(14.0), false);
            }
            painter.rect_stroke(cell, k.l(15.0), Stroke::new(k.l(1.5).max(1.0), if hot { what.color } else { EDGE }), StrokeKind::Inside);
            art::thing(painter, what.picture, Rect::from_min_size(pos2(cell.left() + k.l(12.0), cell.center().y - k.l(26.0)), k.v(54.0, 52.0)), 1.0);
            let x = cell.left() + k.l(12.0 + 54.0 + 11.0);
            let y = cell.center().y - (title.size().y + under.size().y) / 2.0;
            let below = y + title.size().y;
            painter.galley(pos2(x, y), title, TX);
            painter.galley(pos2(x, below), under, MUT);
            focus_ring(ui, k, &response, cell, 15.0);
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                clicked = Some(i);
            }
        }
        ui.add_space(gap);
    }
    clicked
}

/// A game in the game room.
pub struct Game<'a> {
    pub picture: Sticker,
    pub name: &'a str,
    pub line: &'a str,
    /// Open: lit mint. Closed: a dashed edge.
    pub open: bool,
    /// Can't be changed here.
    pub fixed: bool,
    /// Put away: its picture is dim.
    pub dim: bool,
}

/// The games as large tiles. Returns the one clicked.
pub fn games(ui: &mut egui::Ui, k: K, least: f32, all: &[Game<'_>]) -> Option<usize> {
    let mut clicked = None;
    let id = next_id(ui);
    let gap = k.l(14.0);
    let room = ui.available_width();
    let n = (((room + gap) / (k.l(least) + gap)).floor() as usize).max(1);
    let wide = (room - gap * (n - 1) as f32) / n as f32;
    let picture = k.l(if least < 180.0 { 70.0 } else { 110.0 });
    for (r, row) in all.chunks(n).enumerate() {
        let words: Vec<_> = row
            .iter()
            .map(|g| {
                let text = wide - k.l(24.0);
                let centred = |of, units, color, words: &str| k.centred(ui.painter(), of, units, color, text, words);
                (centred(text_strong, 16.5, TX, g.name), (!g.line.is_empty()).then(|| centred(text_medium, 13.0, if g.open && !g.fixed { MI } else { MUT }, g.line)))
            })
            .collect();
        let high = words.iter().map(|(a, b)| a.size().y + b.as_ref().map_or(0.0, |g| g.size().y)).fold(0.0, f32::max) + picture + k.l(16.0 + 9.0 + 14.0);
        let (line, _) = ui.allocate_exact_size(vec2(room, high), Sense::hover());
        for (c, (game, (name, under))) in row.iter().zip(words).enumerate() {
            let i = r * n + c;
            let cell = Rect::from_min_size(pos2(line.left() + c as f32 * (wide + gap), line.top()), vec2(wide, high));
            let sense = if game.fixed || game.dim { Sense::hover() } else { Sense::click() };
            let response = ui.interact(cell, id.with(i), sense);
            let said = format!("{}, {}", game.name, game.line);
            if game.fixed || game.dim {
                read_out(&response, &said);
            } else {
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, game.open, &said));
            }
            let painter = ui.painter();
            let radius = k.l(15.0);
            let hot = sense.senses_click() && (response.hovered() || response.has_focus());
            if game.open && !game.dim {
                soft(painter, cell, radius, faint(MI, 0.45), k.l(16.0), false);
                soft(painter, cell, radius, faint(MI, 0.14), k.l(14.0), true);
                painter.rect_stroke(cell, radius, Stroke::new(k.l(2.0).max(1.0), MI), StrokeKind::Inside);
            } else if game.dim {
                painter.rect_stroke(cell, radius, Stroke::new(k.l(1.5).max(1.0), EDGE), StrokeKind::Inside);
            } else {
                dashed(painter, cell.shrink(1.0), radius, k.l(1.5).max(1.0), if hot { CY } else { EDGE });
            }
            let art_at = Rect::from_min_size(pos2(cell.left() + k.l(12.0), cell.top() + k.l(16.0)), vec2(wide - k.l(24.0), picture));
            art::thing(painter, game.picture, art_at, if game.dim { 0.42 } else { 1.0 });
            let y = art_at.bottom() + k.l(9.0);
            let below = y + name.size().y;
            painter.galley(pos2(cell.center().x, y), name, TX);
            if let Some(under) = under {
                painter.galley(pos2(cell.center().x, below), under, MUT);
            }
            focus_ring(ui, k, &response, cell, 15.0);
            if sense.senses_click() && response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                clicked = Some(i);
            }
        }
        ui.add_space(gap);
    }
    clicked
}
