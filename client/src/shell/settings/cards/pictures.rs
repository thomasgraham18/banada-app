//! The two drawn pictures: the village in the theme's colours, and the little
//! desktop. Shapes and stickers only, so they cost next to nothing.

use banada_core::buddy::{Buddy, Glow, Species, Temper};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    mono,
    pieces::Size,
    script,
    sprite::Pose,
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};

use crate::shell::{buddy, settings::draw::Desk};

/// A gentle breath, 3.2 seconds round (`fast`: the little hop of a dance).
fn bob(ui: &egui::Ui, moves: bool, fast: bool) -> Pose {
    if !moves || !kit::smooth::watched(ui.ctx()) {
        return Pose::default();
    }
    kit::smooth::next(ui.ctx());
    let time = ui.input(|i| i.time);
    let s = (0.5 - 0.5 * (time * std::f64::consts::TAU / if fast { 0.7 } else { 3.2 }).cos()) as f32;
    let by = if fast { 2.0 } else { 1.0 };
    Pose { scale: vec2(1.0 + 0.025 * by * s, 1.0 - 0.035 * by * s), ..Pose::default() }
}

/// The player's buddy standing with its foot at `foot`, `high` tall.
fn stand(painter: &egui::Painter, d: &Dressed, foot: Pos2, high: f32, pose: Pose) {
    // Turned to look left, as in the drawings.
    art::paint_buddy(painter, d, foot, high, Pose { flip: true, ..pose });
}

/// The player's own buddy in a square of `room`, breathing when `lively`.
pub(super) fn own_buddy(ui: &mut egui::Ui, size: Size, desk: &Desk, room: egui::Vec2, lively: bool) {
    let d = buddy::of(desk.cx.settings.get());
    let (rect, _) = ui.allocate_exact_size(room, Sense::hover());
    let pose = bob(ui, desk.around.moves && lively, false);
    stand(ui.painter(), &d, rect.center_bottom() - vec2(0.0, size.px(4.0)), rect.height(), pose);
}

/// The frame both pictures sit in: 16 by 10.5.
fn frame(ui: &mut egui::Ui, name: &str) -> (Rect, egui::Painter) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, width * 10.5 / 16.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name));
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    (rect, painter)
}

/// The frame's outline, over what is in it: it also rounds off the corners.
fn edge(ui: &egui::Ui, size: Size, rect: Rect) {
    let round = size.px(16.0);
    ui.painter().rect_stroke(rect, round, Stroke::new(size.px(6.0), kit::look().ground), StrokeKind::Outside);
    ui.painter().rect_stroke(rect, round, Stroke::new(size.px(1.5).max(1.0), kit::look().line), StrokeKind::Inside);
}

/// Points along a curve with one handle.
fn curve(from: Pos2, handle: Pos2, to: Pos2) -> impl Iterator<Item = Pos2> {
    (0..=16).map(move |i| {
        let t = i as f32 / 16.0;
        let (a, b) = (from.lerp(handle, t), handle.lerp(to, t));
        a.lerp(b, t)
    })
}

pub(super) fn village(ui: &mut egui::Ui, size: Size, desk: &Desk) {
    let (rect, painter) = frame(ui, "A little village in this theme");
    let look = kit::look();
    let k = rect.width() / 800.0;
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * k;
    for i in 0..34u32 {
        let (x, y) = ((i * 211 % 800) as f32, (i * 97 % 260) as f32 + 6.0);
        painter.circle_filled(at(x, y), if i % 4 == 0 { 2.8 } else { 1.6 } * k, look.accent.gamma_multiply(0.6));
    }
    let hills = [(0.0, 330.0), (130.0, 200.0), (200.0, 260.0), (310.0, 140.0), (440.0, 290.0), (530.0, 220.0), (650.0, 330.0), (710.0, 280.0), (800.0, 360.0)];
    painter.add(Shape::line(hills.iter().map(|&(x, y)| at(x, y)).collect(), Stroke::new(2.5 * k, look.accent.gamma_multiply(0.45))));
    let ground: Vec<Pos2> = curve(at(0.0, 408.0), at(200.0, 372.0), at(400.0, 394.0)).chain(curve(at(400.0, 394.0), at(600.0, 416.0), at(800.0, 384.0))).collect();
    if look.glow > 0.0 {
        for (wide, faint) in [(16.0, 0.10), (9.0, 0.22)] {
            painter.add(Shape::line(ground.clone(), Stroke::new(wide * k, look.accent.gamma_multiply(faint * look.glow))));
        }
    }
    painter.add(Shape::line(ground, Stroke::new((4.0 * k).max(1.0), look.accent)));
    for (from, to, y) in [(60.0, 180.0, 460.0), (300.0, 500.0, 480.0), (600.0, 740.0, 450.0)] {
        painter.line_segment([at(from, y), at(to, y)], Stroke::new(3.0 * k, look.accent.gamma_multiply(0.35)));
    }
    // The northern lights, not by day.
    if !look.light {
        let ribbon: Vec<Pos2> = curve(at(120.0, 90.0), at(280.0, 30.0), at(420.0, 90.0)).chain(curve(at(420.0, 90.0), at(560.0, 150.0), at(750.0, 70.0))).collect();
        painter.add(Shape::line(ribbon, Stroke::new(16.0 * k, look.coral.gamma_multiply(0.16))));
    }
    // (left, height, bottom), shares of the picture.
    let place = |left: f32, high: f32, bottom: f32, what: Sticker| {
        let high = high * rect.height();
        let at = pos2(rect.left() + left * rect.width(), rect.bottom() - bottom * rect.height() - high);
        Rect::from_min_size(at, vec2(high * what.size().x / what.size().y, high))
    };
    for (left, high, bottom, what) in [(0.08, 0.46, 0.19, Sticker::IglooAwake), (0.70, 0.27, 0.19, Sticker::Lantern), (0.78, 0.24, 0.21, Sticker::LittleViolet)] {
        sticker::paint_in(&painter, place(left, high, bottom, what), what, Pose::default());
    }
    let s = desk.cx.settings.get();
    if buddy::has_buddy(s) {
        let high = 0.42 * rect.height();
        let foot = pos2(rect.left() + 0.45 * rect.width() + high / 2.0, rect.bottom() - 0.12 * rect.height());
        stand(&painter, &buddy::of(s), foot, high, bob(ui, desk.around.moves, false));
    }
    edge(ui, size, rect);
}

/// A friend's buddy, for the one who came to visit.
fn visitor() -> Dressed {
    Dressed::plain(Buddy { species: Species::Otter, glow: Glow::Violet, accent: Glow::Mint, temper: Temper::Chatty, aura: None })
}

/// The desktop as these choices leave it. `out`: the buddy's section, with the
/// buddy strolling, saying something, and a visitor.
pub(super) fn desktop(ui: &mut egui::Ui, size: Size, desk: &Desk, out: bool) {
    let (rect, painter) = frame(ui, "A little drawing of your desktop");
    let s = desk.cx.settings.get().clone();
    let look = kit::look();
    let has = buddy::has_buddy(&s);
    let quiet = s.do_not_disturb;
    let walks = has && out && s.desk_buddy && !quiet;
    let tray = !s.quit_on_close || crate::services::background::starts_with_windows();
    let dances = has && !s.skip_buddy_dance;
    let moves = desk.around.moves;
    // The drawing is 390 wide: everything scales with the picture.
    let k = rect.width() / 390.0;
    let small = |units: f32| (units * k).max(kit::fit::LEAST_TEXT);
    let pct = |x: f32, y: f32| rect.min + vec2(x * rect.width(), y * rect.height());

    // The wallpaper: the theme's ground turning blue towards the foot.
    let (top, bottom) = (look.ground.lerp_to_gamma(look.run, 0.2), look.ground.lerp_to_gamma(look.run, 0.55));
    let mut mesh = egui::Mesh::default();
    let inner = rect.shrink(size.px(1.5));
    for (point, color) in [(inner.left_top(), top), (inner.right_top(), top), (inner.right_bottom(), bottom), (inner.left_bottom(), bottom)] {
        mesh.colored_vertex(point, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);

    let box_line = Stroke::new((2.0 * k).max(1.0), kit::accent());
    let window = Rect::from_min_size(pct(0.07, 0.08), vec2(0.58 * rect.width(), 0.56 * rect.height()));
    painter.rect_filled(window, 10.0 * k, look.ground);
    painter.rect_stroke(window, 10.0 * k, box_line, StrokeKind::Inside);
    let words = |p: &egui::Painter, at: Pos2, align: Align2, font: egui::FontId, color: Color32, what: &str| {
        p.text(at, align, what, font, color)
    };
    words(&painter, pos2(window.center().x, window.top() + 27.0 * k), Align2::CENTER_CENTER, script(small(30.0)), kit::pal::warm_white(), "Banada");
    if s.show_player {
        let strip = 27.0 * k;
        let y = window.bottom() - strip;
        painter.hline(window.x_range(), y, Stroke::new(1.0, look.line));
        let song = words(&painter, pos2(window.left() + 11.0 * k, y + strip / 2.0), Align2::LEFT_CENTER, text(small(14.5)), kit::pal::text(), "Night Swim");
        transport(&painter, pos2(song.right() + 9.0 * k, y + strip / 2.0), 9.0 * k, kit::pal::text());
    }
    if out && has && !s.skip_visits {
        let high = 0.40 * window.height();
        stand(&painter, &visitor(), pos2(window.right() - 0.12 * window.width() - high / 2.0, window.bottom() - 0.02 * window.height()), high, Pose::default());
    }
    if has && !walks {
        let high = 0.46 * window.height();
        let foot = pos2(window.left() + 0.14 * window.width() + high / 2.0, window.bottom() - if s.show_player { 0.20 } else { 0.02 } * window.height());
        stand(&painter, &buddy::of(&s), foot, high, bob(ui, moves, dances));
    }

    let bar = Rect::from_min_max(pct(0.0, 0.87), rect.max).intersect(inner);
    painter.rect_filled(bar, 0.0, look.ground);
    painter.hline(bar.x_range(), bar.top(), Stroke::new(size.px(1.5).max(1.0), look.line));
    let middle = bar.center().y;
    let mut x = bar.left() + 12.0 * k;
    for i in 0..3 {
        let square = Rect::from_min_size(pos2(x, middle - 5.0 * k), vec2(10.0 * k, 10.0 * k));
        painter.rect_stroke(square, 1.0, Stroke::new(1.0, kit::pal::text()), StrokeKind::Inside);
        if i == 0 {
            painter.vline(square.center().x, square.y_range(), Stroke::new(1.0, kit::pal::text()));
            painter.hline(square.x_range(), square.center().y, Stroke::new(1.0, kit::pal::text()));
        }
        x += 30.0 * k;
    }
    if s.show_player {
        transport(&painter, pos2(x + 2.0 * k, middle), 9.0 * k, kit::pal::text());
    }
    let clock = words(&painter, pos2(bar.right() - 12.0 * k, middle), Align2::RIGHT_CENTER, mono(small(15.0)), kit::pal::text(), "21:04");
    if tray && has {
        let side = bar.height() * 0.72;
        let head = Rect::from_min_size(pos2(clock.left() - side - 8.0 * k, middle - side / 2.0), vec2(side, side));
        kit::buddy3d::paint_head(&painter, &buddy::of(&s), head, 1.0);
    }
    if walks {
        let high = 0.31 * rect.height();
        // There and back in 22 seconds.
        let along = if moves && kit::smooth::watched(ui.ctx()) {
            kit::smooth::next(ui.ctx());
            let t = (ui.input(|i| i.time) / 11.0) % 2.0;
            (if t < 1.0 { t } else { 2.0 - t }) as f32
        } else {
            0.0
        };
        let x = rect.left() + egui::lerp(0.04..=0.62, along) * rect.width() + high / 2.0;
        stand(&painter, &buddy::of(&s), pos2(x, rect.bottom() - 0.124 * rect.height()), high, Pose::default());
    }

    if out {
        let said = if quiet {
            "zzz"
        } else if !s.skip_unhinged {
            "Your aim is a war crime."
        } else if dances {
            "Ooh, this one again!"
        } else {
            "Hello!"
        };
        let galley = painter.layout(said.to_owned(), text(small(15.5)), kit::pal::text(), 0.27 * rect.width());
        let pad = vec2(12.0, 6.0) * k;
        let bubble = Rect::from_min_size(pos2(rect.right() - 0.04 * rect.width() - galley.size().x - 2.0 * pad.x, rect.top() + 0.14 * rect.height()), galley.size() + 2.0 * pad);
        painter.rect_filled(bubble, 13.0 * k, look.ground);
        painter.rect_stroke(bubble, 13.0 * k, box_line, StrokeKind::Inside);
        painter.galley(bubble.min + pad, galley, kit::pal::text());
    } else if !s.skip_table_news && !quiet && has && crate::shell::sign_in::offered(&s) {
        let friend = desk.around.friend.clone().unwrap_or_else(|| "A friend".to_owned());
        let room = 0.45 * rect.width();
        let head = painter.layout(format!("{friend} opened a table"), text_strong(small(15.5)), kit::pal::text(), room);
        let under = painter.layout("Igloo 21 for the pot".to_owned(), text(small(15.5)), kit::pal::text(), room);
        let art = 40.0 * k;
        let pad = vec2(13.0, 8.0) * k;
        let wide = head.size().x.max(under.size().x) + art + 10.0 * k + 2.0 * pad.x;
        let high = (head.size().y + under.size().y).max(art) + 2.0 * pad.y;
        let toast = Rect::from_min_size(pos2(rect.right() - 12.0 * k - wide, rect.bottom() - 0.17 * rect.height() - high), vec2(wide, high));
        painter.rect_filled(toast, 12.0 * k, look.ground);
        painter.rect_stroke(toast, 12.0 * k, box_line, StrokeKind::Inside);
        let square = Rect::from_min_size(pos2(toast.left() + pad.x, toast.center().y - art / 2.0), vec2(art, art));
        stand(&painter, &visitor(), square.center_bottom(), art, Pose::default());
        let x = square.right() + 10.0 * k;
        let y = toast.center().y - (head.size().y + under.size().y) / 2.0;
        let h = head.size().y;
        painter.galley(pos2(x, y), head, kit::pal::text());
        painter.galley(pos2(x, y + h), under, kit::pal::text());
    }
    edge(ui, size, rect);
}

/// Previous, pause and next, drawn: the fonts have no such signs.
fn transport(painter: &egui::Painter, left: Pos2, side: f32, color: Color32) {
    let tri = |x: f32, towards: f32| {
        let (near, far) = if towards > 0.0 { (x, x + side * 0.55) } else { (x + side * 0.55, x) };
        painter.add(Shape::convex_polygon(vec![pos2(near, left.y - side / 2.0), pos2(far, left.y), pos2(near, left.y + side / 2.0)], color, Stroke::NONE));
    };
    let bar = |x: f32| painter.rect_filled(Rect::from_min_size(pos2(x, left.y - side / 2.0), vec2(side * 0.2, side)), 0.0, color);
    let mut x = left.x;
    bar(x);
    tri(x + side * 0.25, -1.0);
    x += side * 1.5;
    bar(x);
    bar(x + side * 0.4);
    x += side * 1.3;
    tri(x, 1.0);
    bar(x + side * 0.6);
}
