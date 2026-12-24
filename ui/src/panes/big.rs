//! The larger pieces single pages are built round: the three stops of an
//! update, Today's village, tiles that do something, the console, Discord as it
//! will look, the drop zone and the backups' timeline.

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, UiBuilder,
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

fn next_id(ui: &mut egui::Ui) -> egui::Id {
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

/// The console's colours.
pub const LOG_TEXT: Color32 = Color32::from_rgb(0xcf, 0xd6, 0xf5);
pub const LOG_TIME: Color32 = Color32::from_rgb(0x7e, 0x88, 0xb8);

/// A scrolling box of log lines that stays at its foot, `high` points high.
/// `boxed`: with the outline (else bare, as a few latest lines).
pub fn log(ui: &mut egui::Ui, k: K, id: &str, high: f32, boxed: bool, body: impl FnOnce(&mut egui::Ui)) {
    let room = ui.available_width();
    let id = next_id(ui).with(id);
    if !boxed {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            body(ui);
        });
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(room, high.max(k.l(140.0))), Sense::hover());
    ui.painter().rect_stroke(rect, k.l(14.0), Stroke::new(k.l(1.5).max(1.0), EDGE), StrokeKind::Inside);
    let inner = rect.shrink2(k.v(16.0, 12.0));
    let mut child = ui.new_child(UiBuilder::new().scope_id(id).max_rect(inner));
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    super::page::thin_bars(&mut child, k);
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        body(ui);
    });
}

/// One line of a log: an optional time, then words in `color` (`LOG_TEXT`,
/// `AM` a warning, `ER` an error, `MI` joins, `CY` chat). They can be selected.
pub fn log_line(ui: &mut egui::Ui, k: K, time: &str, words: &str, color: Color32) {
    let font = k.font(mono_bold, 13.0);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    job.wrap.break_anywhere = true;
    let format = |color| egui::TextFormat { font_id: font.clone(), color, line_height: Some(font.size * 1.7), ..Default::default() };
    if !time.is_empty() {
        job.append(&format!("{time} "), 0.0, format(LOG_TIME));
    }
    job.append(words, 0.0, format(color));
    ui.add(egui::Label::new(job).wrap());
}

/// A message as Discord will show it: a violet bar, a face and a name, then
/// `body`.
pub fn chat(ui: &mut egui::Ui, k: K, face: Sticker, name: &str, tag: &str, time: &str, body: impl FnOnce(&mut egui::Ui)) {
    let room = ui.available_width();
    let origin = ui.cursor().min;
    let inner = Rect::from_min_size(origin + k.v(20.0, 3.0), vec2(room - k.l(20.0), ui.available_height()));
    let id = next_id(ui);
    let mut child = ui.new_child(UiBuilder::new().scope_id(id).max_rect(inner));
    {
        let ui = &mut child;
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.set_width(inner.width());
        let (head, response) = ui.allocate_exact_size(vec2(inner.width(), k.l(36.0)), Sense::hover());
        read_out(&response, name);
        let painter = ui.painter();
        art::thing(painter, face, Rect::from_min_size(head.min, k.v(36.0, 36.0)), 1.0);
        let y = head.center().y;
        let mut x = k.line(painter, pos2(head.left() + k.l(44.0), y), Align::Min, text_strong, 16.0, 0.0, TX, 0.0, name).right() + k.l(8.0);
        if !tag.is_empty() {
            let at = k.line(painter, pos2(x + k.l(6.0), y), Align::Min, mono_bold, 10.5, 0.08, VI, 0.0, &tag.to_uppercase());
            painter.rect_stroke(at.expand2(k.v(6.0, 3.0)), k.l(6.0), Stroke::new(1.0, VI), StrokeKind::Inside);
            x = at.right() + k.l(14.0);
        }
        if !time.is_empty() {
            k.line(painter, pos2(x, y), Align::Min, text_medium, 13.0, 0.0, MUT, head.right() - x, time);
        }
        ui.add_space(k.l(6.0));
        body(ui);
    }
    let low = child.min_rect().bottom() + k.l(3.0);
    ui.painter().vline(origin.x + k.l(1.0), origin.y..=low, Stroke::new(k.l(2.0).max(1.0), VI));
    ui.allocate_rect(Rect::from_min_max(origin, pos2(origin.x + room, low)), Sense::hover());
}

/// Small outlined chips (reactions under a message).
pub fn reactions(ui: &mut egui::Ui, k: K, all: &[&str]) {
    ui.add_space(k.l(8.0));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = k.v(7.0, 7.0);
        for words in all {
            let galley = ui.painter().layout_no_wrap((*words).to_owned(), k.font(text_medium, 13.5), TX);
            let (rect, response) = ui.allocate_exact_size(galley.size() + k.v(18.0, 8.0), Sense::hover());
            read_out(&response, words);
            ui.painter().rect_stroke(rect, k.l(8.0), Stroke::new(1.0, EDGE), StrokeKind::Inside);
            ui.painter().galley(rect.center() - galley.size() / 2.0, galley, TX);
        }
    });
}

/// The server as Minecraft's own list shows it: its picture, two lines and a
/// count. The lines are (words, colour) runs.
pub fn motd(ui: &mut egui::Ui, k: K, picture: Sticker, lines: &[&[(&str, Color32)]], count: &str) {
    let room = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(room, k.l(76.0)), Sense::hover());
    let said: Vec<&str> = lines.iter().flat_map(|l| l.iter().map(|r| r.0)).collect();
    read_out(&response, &said.join(" "));
    let painter = ui.painter();
    painter.rect_stroke(rect, k.l(10.0), Stroke::new(k.l(1.5).max(1.0), EDGE), StrokeKind::Inside);
    art::thing(painter, picture, Rect::from_min_size(pos2(rect.left() + k.l(14.0), rect.center().y - k.l(27.0)), k.v(54.0, 54.0)), 1.0);
    let counted = k.line(painter, pos2(rect.right() - k.l(14.0), rect.center().y), Align::Max, mono_bold, 14.0, 0.0, MI, 0.0, count);
    let x = rect.left() + k.l(82.0);
    let font = k.font(mono_bold, 14.0);
    let mut y = rect.center().y - k.l(11.0 * lines.len() as f32);
    for line in lines {
        let mut job = egui::text::LayoutJob {
            wrap: egui::text::TextWrapping::truncate_at_width(counted.left() - k.l(8.0) - x),
            ..Default::default()
        };
        for (words, color) in *line {
            job.append(words, 0.0, egui::TextFormat { font_id: font.clone(), color: *color, ..Default::default() });
        }
        let galley = painter.layout_job(job);
        painter.galley(pos2(x, y), galley, TX);
        y += k.l(22.0);
    }
}

/// A record with a picture at its middle (what is playing).
pub fn disc(ui: &mut egui::Ui, k: K, rect: Rect, color: Color32, picture: Sticker, name: &str) {
    let r = (rect.width().min(rect.height()) / 2.0).min(k.l(170.0));
    let at = rect.center();
    let painter = ui.painter();
    let around = Rect::from_center_size(at, vec2(2.0 * r, 2.0 * r));
    soft(painter, around, r, faint(color, 0.4), k.l(30.0), false);
    painter.circle_stroke(at, r, Stroke::new(k.l(2.0).max(1.0), color));
    for inner in [0.82, 0.64] {
        painter.circle_stroke(at, r * inner, Stroke::new(1.0, super::EMPTY));
    }
    art::thing(painter, picture, Rect::from_center_size(at, vec2(r, r)), 1.0);
    super::input::picture_says(ui, around, name);
}

/// A dashed box files can be dropped on; clicking it picks them.
pub fn drop_zone(ui: &mut egui::Ui, k: K, picture: Sticker, title: &str, line: &str) -> Response {
    ui.add_space(k.l(14.0));
    let room = ui.available_width();
    let text = room - k.l(20.0 + 74.0 + 16.0 + 20.0);
    let a = wrapped(ui, k, text_strong, 15.0, TX, text, title);
    let b = wrapped(ui, k, text_medium, 14.0, MUT, text, line);
    let high = (a.size().y + b.size().y + k.l(40.0)).max(k.l(104.0));
    let (rect, response) = ui.allocate_exact_size(vec2(room, high), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let over = ui.input(|i| !i.raw.hovered_files.is_empty());
    let hot = over || response.hovered() || response.has_focus();
    let painter = ui.painter();
    dashed(painter, rect.shrink(1.0), k.l(16.0), k.l(2.0).max(1.0), if hot { CY } else { EDGE });
    art::thing(painter, picture, Rect::from_min_size(pos2(rect.left() + k.l(20.0), rect.center().y - k.l(32.0)), k.v(74.0, 64.0)), 1.0);
    let x = rect.left() + k.l(110.0);
    let y = rect.center().y - (a.size().y + b.size().y) / 2.0;
    let below = y + a.size().y;
    painter.galley(pos2(x, y), a, TX);
    painter.galley(pos2(x, below), b, MUT);
    focus_ring(ui, k, &response, rect, 16.0);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// One backup on the timeline.
pub struct Tick<'a> {
    /// Its height, 0 to 1 of the tallest (by size).
    pub part: f32,
    /// Made by hand: a mint edge.
    pub mine: bool,
    /// What a screen reader calls it.
    pub name: &'a str,
}

/// The backups as bars on a lit line, oldest first, with the two ends named.
/// Returns the one clicked.
pub fn tl(ui: &mut egui::Ui, k: K, all: &[Tick<'_>], chosen: usize, ends: (&str, &str)) -> Option<usize> {
    let room = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(room, k.l(130.0)), Sense::hover());
    let id = next_id(ui);
    let gap = k.l(7.0).min(room / (all.len().max(1) as f32 * 3.0));
    let wide = ((room - gap * all.len().saturating_sub(1) as f32) / all.len().max(1) as f32).max(1.0);
    let mut clicked = None;
    for (i, tick) in all.iter().enumerate() {
        let x = rect.left() + i as f32 * (wide + gap);
        let bar = Rect::from_min_max(pos2(x, rect.bottom() - rect.height() * tick.part.clamp(0.05, 1.0)), pos2(x + wide, rect.bottom()));
        let response = ui.interact(Rect::from_min_max(pos2(bar.left(), rect.top()), bar.max), id.with(i), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == chosen, tick.name));
        let lit = i == chosen || response.hovered() || response.has_focus();
        let radius = egui::CornerRadius { nw: k.l(7.0) as u8, ne: k.l(7.0) as u8, sw: 0, se: 0 };
        let painter = ui.painter();
        if lit {
            soft(painter, bar, k.l(7.0), faint(CY, 0.4), k.l(12.0), false);
        }
        let color = if lit { CY } else if tick.mine { MI } else { EDGE };
        painter.rect_stroke(bar, radius, Stroke::new(k.l(1.5).max(1.0), color), StrokeKind::Inside);
        if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tick.name).clicked() {
            clicked = Some(i);
        }
    }
    let line = Rect::from_x_y_ranges(rect.x_range(), rect.bottom() - k.l(1.0)..=rect.bottom() + k.l(1.0));
    soft(ui.painter(), line, k.l(1.0), faint(CY, 0.6), k.l(10.0), false);
    ui.painter().rect_filled(line, 0.0, CY);
    ui.add_space(k.l(10.0));
    let (under, response) = ui.allocate_exact_size(vec2(room, k.l(18.0)), Sense::hover());
    read_out(&response, &format!("{} to {}", ends.0, ends.1));
    k.line(ui.painter(), pos2(under.left(), under.center().y), Align::Min, text_medium, 13.0, 0.0, MUT, room / 2.0, ends.0);
    k.line(ui.painter(), pos2(under.right(), under.center().y), Align::Max, text_medium, 13.0, 0.0, MUT, room / 2.0, ends.1);
    ui.add_space(k.l(16.0));
    clicked
}
