//! The room and the table (`drawWall` and `drawTable` in the drawing): courses
//! of ice blocks, the doorway with its aurora and stars, the table with its rim
//! of snow blocks, and the words printed on the felt. The shoe is `shoe`.
//!
//! The wall, the doorway and the table are laid out once for each
//! size and kept as meshes; a frame only adds them again. Mr. Walrus stands
//! between the doorway (`wall`) and the table (`table`).

use banada_ui::{
    self as kit,
    felt::{self, Cloth},
};
use std::{
    f32::consts::PI,
    sync::{Arc, Mutex},
};

use eframe::egui::{self, epaint::Vertex, pos2, vec2, Color32, ColorImage, Id, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureId, TextureOptions};

use super::{
    draw::{self, ink, mix, rgb, rgba},
    places::Places,
};

/// The meshes of one size: behind Mr. Walrus, and in front of him.
struct Built {
    places: Places,
    pixels: f32,
    behind: Vec<Arc<Mesh>>,
    front: Vec<Arc<Mesh>>,
}

fn built(painter: &Painter, places: &Places) -> Arc<Built> {
    let id = Id::unique("full-table-ice");
    let pixels = painter.ctx().pixels_per_point();
    // The doorway too: Kings of the Ice stands a smaller one in the same room.
    let shape = |p: &Places| (p.rect, p.yb, p.arch, p.long, p.poker.is_some());
    let same = |b: &Built| shape(&b.places) == shape(places) && b.pixels == pixels;
    if let Some(built) = painter.ctx().data(|d| d.get_temp::<Arc<Built>>(id)).filter(|b| same(b)) {
        return built;
    }
    let meshes = |shapes| draw::tessellate(painter, shapes).into_iter().map(Arc::new).collect();
    let table = if places.long { long_front(places) } else { front(places, None) };
    let built = Arc::new(Built { places: *places, pixels, behind: meshes(behind(places)), front: meshes(table) });
    painter.ctx().data_mut(|d| d.insert_temp(id, built.clone()));
    built
}

fn add(painter: &Painter, places: &Places, meshes: &[Arc<Mesh>]) {
    let painter = painter.with_clip_rect(places.rect.intersect(painter.clip_rect()));
    painter.extend(meshes.iter().map(|m| Shape::Mesh(m.clone())));
}

/// The wall and the doorway.
pub(in crate::shell::games) fn wall(painter: &Painter, places: &Places) {
    add(painter, places, &built(painter, places).behind);
}

/// The table and the shoe.
pub(in crate::shell::games) fn table(painter: &Painter, places: &Places) {
    add(painter, places, &built(painter, places).front);
    if places.long {
        surface(painter, places);
    }
}

/// How long a size stands still before the felt is painted for it.
const SETTLED: f64 = 0.15;

/// A size asked for in pixels, with the cloth it shows.
type Painted<T> = Option<([u32; 2], Cloth, T)>;

#[derive(Default)]
struct Surface {
    /// The size asked for last, and since when.
    wants: Painted<f64>,
    painting: Painted<std::sync::mpsc::Receiver<Option<Vec<u8>>>>,
    have: Painted<Option<TextureHandle>>,
}

/// The felt over the cloth: one picture, painted off the frame once the
/// window has stopped changing size. Till then the last one is stretched.
fn surface(painter: &Painter, places: &Places) {
    let ctx = painter.ctx();
    let outline = long_outline(places, -1.0, 0.0);
    let cloth = Cloth {
        outline: outline.iter().map(|p| [p.x, p.y]).collect(),
        cx: places.cx,
        top: places.yb,
        bottom: places.vh - places.pick(12.0, 8.0) - places.rim - 1.0,
        half: places.rx - 1.0,
        q: places.r / 48.0,
        focus: places.spot,
    };
    let [x, y, w, h] = cloth.bounds();
    let area = places.area(Rect::from_min_size(pos2(x, y), vec2(w, h)));
    let ppp = ctx.pixels_per_point();
    let size = [(area.width() * ppp).round().max(1.0) as u32, (area.height() * ppp).round().max(1.0) as u32];
    let kept = ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Surface>>>(Id::unique("full-table-felt")).clone());
    let Ok(mut kept) = kept.lock() else { return };
    let now = ctx.input(|i| i.time);
    if let Some((size, cloth, painted)) = &kept.painting {
        if let Ok(pixels) = painted.try_recv() {
            let texture = pixels.map(|p| {
                let image = ColorImage::from_rgba_premultiplied([size[0] as usize, size[1] as usize], &p);
                ctx.load_texture("table-felt", image, TextureOptions::LINEAR)
            });
            kept.have = Some((*size, cloth.clone(), texture));
            kept.painting = None;
        }
    }
    let same = |a: &[u32; 2], c: &Cloth| *a == size && *c == cloth;
    if !kept.have.as_ref().is_some_and(|h| same(&h.0, &h.1)) {
        if !kept.wants.as_ref().is_some_and(|w| same(&w.0, &w.1)) {
            kept.wants = Some((size, cloth.clone(), now));
        }
        let since = kept.wants.as_ref().map_or(now, |w| w.2);
        // The first picture doesn't wait for the window to settle.
        if kept.painting.is_none() && (kept.have.is_none() || now - since >= SETTLED) {
            let (send, painted) = std::sync::mpsc::channel();
            let (job, repaint) = (cloth.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = send.send(felt::paint(&job, size));
                repaint.request_repaint();
            });
            kept.painting = Some((size, cloth.clone(), painted));
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(SETTLED));
        }
    }
    if let Some((_, _, Some(texture))) = &kept.have {
        let painter = painter.with_clip_rect(places.rect.intersect(painter.clip_rect()));
        painter.image(texture.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
}

/// The printed rules, a board on the right of Igloo 21's table. `friends`: it
/// sits over the far right seat. `alpha`: it folds away when a hand needs the
/// room.
pub(in crate::shell::games) fn board(ui: &egui::Ui, places: &Places, friends: bool, alpha: f32) {
    board_in(ui, places, places.board_rect(friends), alpha);
}

/// The same, standing at `stands` (units).
pub(in crate::shell::games) fn board_in(ui: &egui::Ui, places: &Places, stands: Rect, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let painter = ui.painter();
    let wide = stands.width();
    let (head, small) = places.board_type();
    let (head, small) = (kit::mono_bold(head), kit::mono_bold(small));
    let spacing = places.pick(0.1, 0.06);
    let lines = [
        ("Blackjack pays 3 to 2", &head, ink::BODY),
        ("The Walrus stands on 17", &small, rgb(0x8294c8)),
        ("Insurance pays 2 to 1", &small, rgb(0x8294c8)),
    ];
    // A margin at each side, however narrow the sign has to stand.
    let room = places.len(wide - places.pick(28.0, 18.0));
    let galleys: Vec<_> = lines
        .iter()
        .map(|&(words, font, color)| {
            let lay = |font: egui::FontId| {
                painter.layout_job(kit::spaced_job(&words.to_uppercase(), font, color.gamma_multiply(alpha), spacing))
            };
            let galley = lay(font.clone());
            if galley.size().x <= room {
                return galley;
            }
            lay(egui::FontId::new(font.size * room / galley.size().x, font.family.clone()))
        })
        .collect();
    let (pad, gap) = (places.len(places.pick(11.0, 7.0)), places.len(places.pick(7.0, 4.0)));
    let tall = galleys.iter().map(|g| g.size().y).sum::<f32>() + 2.0 * gap + 2.0 * pad;
    let area = places.area(stands);
    let round = places.len(12.0);
    painter.rect(area, round, rgba(0x0b17_3899).gamma_multiply(alpha), Stroke::new(places.len(1.0), rgb(0x4b567f).gamma_multiply(alpha)), egui::StrokeKind::Inside);
    let mut y = area.center().y - (tall - 2.0 * pad) / 2.0;
    for galley in galleys {
        let size = galley.size();
        painter.galley(pos2(area.center().x - size.x / 2.0, y), galley, ink::BODY);
        y += size.y + gap;
    }
    if alpha > 0.5 {
        crate::shell::games::tabletop::named(ui, area, "Blackjack pays 3 to 2. The Walrus stands on 17. Insurance pays 2 to 1.");
    }
}

// ----------------------------------------------------------------- Meshes ---

fn mesh(vertices: Vec<(Pos2, Color32)>, indices: Vec<u32>) -> Shape {
    let vertices = vertices.into_iter().map(|(pos, color)| Vertex { pos, uv: egui::epaint::WHITE_UV, color }).collect();
    Shape::mesh(Mesh { indices, vertices, texture_id: TextureId::default() })
}

/// Strips between lines of as many points each.
fn strips(columns: &[Vec<(Pos2, Color32)>]) -> Shape {
    let rows = columns.first().map_or(0, Vec::len) as u32;
    let mut indices = Vec::new();
    for i in 1..columns.len() as u32 {
        for j in 1..rows {
            let (a, b) = ((i - 1) * rows + j - 1, i * rows + j - 1);
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    mesh(columns.concat(), indices)
}

/// A gradient: the colour at `t` of the way through `stops`.
fn gradient(stops: &[(f32, Color32)], t: f32) -> Color32 {
    let next = stops.iter().position(|s| s.0 >= t).unwrap_or(stops.len() - 1);
    if next == 0 {
        return stops[0].1;
    }
    let ((a, from), (b, to)) = (stops[next - 1], stops[next]);
    mix(from, to, (t - a) / (b - a).max(1e-6))
}

// ------------------------------------------------------------------ Wall ---

fn behind(places: &Places) -> Vec<Shape> {
    let mut out = Vec::new();
    courses(places, &mut out);
    doorway(places, &mut out);
    out
}

/// The igloo's courses of blocks, faint, only beside the doorway.
fn courses(places: &Places, out: &mut Vec<Shape>) {
    let (cx, vh) = (places.cx, places.vh);
    let wide = (places.vw / vh).clamp(1.0, 3.0) * 0.62;
    let course = places.pick(125.0, 95.0);
    let foot = vh * 1.12;
    let on = |r: f32, a: f32| pos2(cx - a.cos() * r * wide, foot - a.sin() * r);
    let line = |a: Pos2, b: Pos2, out: &mut Vec<Shape>| {
        let k = 0.3 * (((a.x - cx).abs() - places.arch * 0.7) / 260.0).clamp(0.0, 1.0) * (a.y / 80.0 - 0.8).clamp(0.0, 1.0);
        let page = places.page().expand(8.0);
        if k > 0.01 && (page.contains(a) || page.contains(b)) {
            out.push(Shape::line_segment([places.at(a), places.at(b)], Stroke::new(places.len(1.0), ink::LINE.gamma_multiply(k))));
        }
    };
    let mut r = course * 2.0;
    let mut row = 0;
    while r < vh * 1.7 {
        for i in 0..72 {
            line(on(r, i as f32 / 72.0 * PI), on(r, (i + 1) as f32 / 72.0 * PI), out);
        }
        // Blocks of about one length, each course half a block on.
        let blocks = (r * PI / course / 2.1).round().max(3.0);
        for i in 0..=blocks as usize {
            let a = (i as f32 + 0.5 * (row % 2) as f32) / blocks * PI;
            if a <= PI {
                line(on(r, a), on(r + course, a), out);
            }
        }
        r += course;
        row += 1;
    }
}

/// The doorway's arch `r` half wide, from its left foot over to its right.
fn door(places: &Places, r: f32) -> Vec<Pos2> {
    let (cx, a) = (places.cx, places.arch);
    let spring = places.yb - places.arch_h + a * 0.8;
    let mut points = vec![pos2(cx - r, places.yb + 20.0)];
    for i in 0..=48 {
        let t = i as f32 / 48.0;
        let u = 1.0 - t;
        let x = r * (-u * u * u - 3.0 * u * u * t + 3.0 * u * t * t + t * t * t);
        points.push(pos2(cx + x, spring - r * 1.08 * 3.0 * u * t));
    }
    points.push(pos2(cx + r, places.yb + 20.0));
    points
}

/// The doorway's frame for a row of words whose middle is `y` and of keys
/// that reach down to `foot` (on the screen): where it first stands beside the
/// words, from the left, and where it last stands beside the keys. None of it
/// is there below the row.
pub(in crate::shell::games) fn door_sides(places: &Places, y: f32, foot: f32) -> [f32; 2] {
    let frame = door(places, places.arch + places.pick(24.0, 15.0));
    // Its two feet are left out: they are under the table's edge.
    let over = |low: f32| frame[1..frame.len() - 1].iter().map(|p| places.at(*p)).filter(move |p| p.y <= low);
    [
        over(y + 8.0).map(|p| p.x - 6.0).fold(f32::INFINITY, f32::min),
        over(foot + 2.0).map(|p| p.x + 6.0).fold(f32::NEG_INFINITY, f32::max),
    ]
}

/// How high up the doorway reaches `dx` from its middle.
fn door_top(places: &Places, dx: f32) -> f32 {
    let a = places.arch;
    let outline = door(places, a);
    let x = places.cx + dx.clamp(-a, a);
    let arch = &outline[1..outline.len() - 1];
    let i = arch.iter().position(|p| p.x >= x).unwrap_or(arch.len() - 1).max(1);
    let (p, q) = (arch[i - 1], arch[i]);
    p.y + (q.y - p.y) * ((x - p.x) / (q.x - p.x).max(1e-6)).clamp(0.0, 1.0)
}

/// Night, a quiet aurora, stars, and the frame of ice round them.
fn doorway(places: &Places, out: &mut Vec<Shape>) {
    let (cx, a, high) = (places.cx, places.arch, places.arch_h);
    let top = places.yb - high;
    let columns = |n: usize| (0..=n).map(move |i| -a * (i as f32 / n as f32 * PI).cos());
    let sky = [(0.0, rgb(0x0a1233)), (1.0, rgb(0x10264a))];
    let shade = |y: f32| gradient(&sky, (y - (top - 20.0)) / (places.yb - (top - 20.0)));
    let strip: Vec<Vec<(Pos2, Color32)>> = columns(64)
        .map(|dx| {
            let from = door_top(places, dx);
            [from, from.max(top - 20.0), places.yb, places.yb + 20.0].map(|y| (places.at(pos2(cx + dx, y)), shade(y))).to_vec()
        })
        .collect();
    out.push(strips(&strip));
    // The aurora: three bands, each a sheet between two curves.
    for (color, strength, down) in [(ink::MINT, 0.15, 0.0), (ink::CYAN, 0.12, 0.16), (ink::VIOLET, 0.13, 0.3)] {
        let y = top + high * down;
        let cubic = |p: [f32; 4], t: f32| {
            let u = 1.0 - t;
            u * u * u * p[0] + 3.0 * u * u * t * p[1] + 3.0 * u * t * t * p[2] + t * t * t * p[3]
        };
        let xs = [-a, -a / 2.0, a / 3.0, a];
        // The curve's height at `dx`: its x only ever grows.
        let height = |ys: [f32; 4], dx: f32| {
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..20 {
                let t = (lo + hi) / 2.0;
                if cubic(xs, t) < dx { lo = t } else { hi = t }
            }
            cubic(ys, (lo + hi) / 2.0)
        };
        let upper = [y + 40.0, y - 40.0, y + 70.0, y - 10.0];
        let lower = [y + high * 0.6, y + high * 0.35, y + high * 0.8, y + high * 0.5];
        let clear = color.gamma_multiply(0.0);
        let stops = [(0.0, clear), (0.7, color.gamma_multiply(strength)), (1.0, clear)];
        let long = high * 0.55;
        let strip: Vec<Vec<(Pos2, Color32)>> = columns(64)
            .map(|dx| {
                let from = height(upper, dx).max(door_top(places, dx));
                let to = height(lower, dx).clamp(from, places.yb + 20.0);
                [from, y, y + long * 0.35, y + long * 0.7, y + long * 0.85, y + long, to]
                    .map(|at| at.clamp(from, to))
                    .map(|at| (places.at(pos2(cx + dx, at)), gradient(&stops, (at - y) / long)))
                    .to_vec()
            })
            .collect();
        out.push(strips(&strip));
    }
    for i in 0..34 {
        let h = |n: f64| {
            let v = (f64::from(i) * n).sin() * 9999.0;
            (v - v.floor()) as f32
        };
        let at = pos2(cx + (h(12.9) - 0.5) * 2.0 * a, top - 20.0 + h(78.2) * high * 0.9);
        if (at.x - cx).abs() < a && at.y > door_top(places, at.x - cx) {
            let r = places.len(0.6 + h(3.3) * 0.9);
            out.push(draw::filled(draw::ellipse(places.at(at), r, r), rgb(0xdfe8ff).gamma_multiply(0.25 + h(7.1) * 0.5)));
        }
    }
    let to_points = |line: Vec<Pos2>| line.into_iter().map(|p| places.at(p)).collect::<Vec<_>>();
    let band = places.pick(24.0, 15.0);
    let faint = ink::LINE.gamma_multiply(0.6);
    out.push(Shape::line(to_points(door(places, a)), Stroke::new(places.len(1.4), ink::LINE)));
    out.push(Shape::line(to_points(door(places, a + band)), Stroke::new(places.len(1.4), faint)));
    for i in 1..10 {
        let t = i as f32 / 10.0 * PI;
        let at = |r: f32| places.at(pos2(cx - t.cos() * r, top + a * 0.8 - t.sin() * r * 0.81));
        out.push(Shape::line_segment([at(a), at(a + band)], Stroke::new(places.len(1.4), faint)));
    }
}

// ----------------------------------------------------------------- Table ---

/// The table's outline, `o` units wider all round and `dy` further down.
pub(super) fn outline(places: &Places, o: f32, dy: f32) -> Vec<Pos2> {
    let (cx, cy) = (places.cx, places.cy);
    let w = places.rx + o;
    let top = places.yb - o * 0.35 + dy;
    let r = (cy - places.yb).min(46.0);
    let corner = |from: Pos2, mid: Pos2, to: Pos2| (1..=12).map(move |i| {
        let t = i as f32 / 12.0;
        from.lerp(mid, t).lerp(mid.lerp(to, t), t)
    });
    let mut points: Vec<Pos2> = (0..=24).map(|i| pos2(cx - w + r + (2.0 * (w - r)) * i as f32 / 24.0, top)).collect();
    points.extend(corner(pos2(cx + w - r, top), pos2(cx + w, top), pos2(cx + w, cy + dy)));
    let mut round = draw::arc(pos2(cx, cy + dy), w, places.ry + o, 0.0, PI, 96);
    round.remove(0);
    points.extend(round);
    let mut left: Vec<Pos2> = corner(pos2(cx - w, cy + dy), pos2(cx - w, top), pos2(cx - w + r, top)).collect();
    left.pop();
    points.extend(left);
    points
}

/// A convex shape filled from the middle out in `rings` steps, each point
/// coloured by where it is.
fn shaded(places: &Places, outline: &[Pos2], middle: Pos2, rings: u32, color: impl Fn(Pos2) -> Color32) -> Shape {
    let n = outline.len() as u32;
    let mut vertices = vec![(places.at(middle), color(middle))];
    let mut indices = Vec::new();
    for ring in 1..=rings {
        let f = ring as f32 / rings as f32;
        vertices.extend(outline.iter().map(|p| {
            let at = middle + (*p - middle) * f;
            (places.at(at), color(at))
        }));
        for i in 0..n {
            let (a, b) = (1 + (ring - 1) * n + i, 1 + (ring - 1) * n + (i + 1) % n);
            if ring == 1 {
                indices.extend([0, a, b]);
            } else {
                indices.extend([a - n, a, b - n, b - n, a, b]);
            }
        }
    }
    mesh(vertices, indices)
}

/// The soft shadow the table throws: its outline drawn further and further out,
/// fainter as a blur would.
pub(in crate::shell::games) fn shadow(places: &Places, outline: &[Pos2]) -> Shape {
    // The drawing's blur of 50 and fall of 24 on a picture 1.25 times as fine
    // as the screen: a spread of 20 units, 19 down.
    const RINGS: [(f32, f32); 7] = [(-34.0, 0.955), (-18.0, 0.816), (-8.0, 0.655), (0.0, 0.5), (10.0, 0.309), (24.0, 0.115), (44.0, 0.0)];
    let n = outline.len();
    let points: Vec<Pos2> = outline.iter().map(|p| *p + vec2(0.0, 19.0)).collect();
    let dark = rgb(0x000308);
    let mut vertices = Vec::new();
    for (out, alpha) in RINGS {
        for i in 0..n {
            let along = points[(i + 1) % n] - points[(i + n - 1) % n];
            let normal = vec2(along.y, -along.x).normalized();
            vertices.push((places.at(points[i] + normal * out), dark.gamma_multiply(alpha)));
        }
    }
    let n = n as u32;
    let mut indices = Vec::new();
    for i in 1..n - 1 {
        indices.extend([0, i, i + 1]);
    }
    for ring in 1..RINGS.len() as u32 {
        for i in 0..n {
            let (a, b) = (ring * n + i, ring * n + (i + 1) % n);
            indices.extend([a - n, a, b - n, b - n, a, b]);
        }
    }
    mesh(vertices, indices)
}

/// The table with its edge in `color`, for a card game that is
/// not Igloo 21: Whiteout's edge takes the colour in play.
pub(in crate::shell::games) fn table_edged(painter: &Painter, places: &Places, color: Color32) {
    type Kept = Arc<((Places, f32, Color32), Vec<Arc<Mesh>>)>;
    let id = Id::unique("full-table-edged");
    let key = (*places, painter.ctx().pixels_per_point(), color);
    let kept = painter.ctx().data(|d| d.get_temp::<Kept>(id)).filter(|k| k.0 == key).unwrap_or_else(|| {
        let shapes = front(places, Some(color));
        let built = Arc::new((key, draw::tessellate(painter, shapes).into_iter().map(Arc::new).collect()));
        painter.ctx().data_mut(|d| d.insert_temp(id, Arc::clone(&built)));
        built
    });
    add(painter, places, &kept.1);
}

/// `edged`: a felt line of that colour.
fn front(places: &Places, edged: Option<Color32>) -> Vec<Shape> {
    let (cx, cy, yb, rx, ry, rim) = (places.cx, places.cy, places.yb, places.rx, places.ry, places.rim);
    let screen = |line: &[Pos2]| line.iter().map(|p| places.at(*p)).collect::<Vec<_>>();
    let edge = |line: &[Pos2], width: f32, color: Color32| draw::closed(screen(line), places.len(width), color);
    let deep = places.pick(22.0, 12.0);
    let side = outline(places, rim, deep);
    let mut out = vec![shadow(places, &side), draw::filled(screen(&side), rgb(0x080e26)), edge(&side, 1.2, rgba(0x5d67_9299))];
    // The rim is cut from snow blocks, like the wall.
    let top = outline(places, rim, 0.0);
    let down = [(0.0, rgb(0x0d1737)), (1.0, rgb(0x16244e))];
    out.push(shaded(places, &top, pos2(cx, cy), 6, |p| gradient(&down, (p.y - yb) / (cy + ry + rim - yb))));
    out.push(edge(&top, 1.5, rgb(0x8b97c6)));
    let blocks = places.pick(30, 22);
    let cut = Stroke::new(places.len(1.2), rgba(0x5d67_92b0));
    for i in 0..=blocks {
        let (s, c) = (i as f32 / blocks as f32 * PI).sin_cos();
        let outer = pos2(cx + (rx + rim) * c, cy + (ry + rim) * s);
        out.push(Shape::line_segment([places.at(pos2(cx + rx * c, cy + ry * s)), places.at(outer)], cut));
        if i % 2 == 1 {
            out.push(Shape::line_segment([places.at(outer), places.at(outer + vec2(0.0, deep))], cut));
        }
    }
    // The felt: deepest at its edges.
    let felt = outline(places, 0.0, 0.0);
    let light = pos2(cx, cy + ry * 0.35);
    let pool = [(0.0, rgb(0x10275a)), (0.6, rgb(0x0c1b43)), (1.0, rgb(0x091231))];
    out.push(shaded(places, &felt, light, 28, |p| gradient(&pool, (p.distance(light) - 20.0) / (rx - 20.0))));
    out.push(edge(&felt, 1.6, edged.unwrap_or_else(|| rgba(0x7ff0_ff70))));
    out.push(edge(&outline(places, -10.0, 0.0), 1.0, edged.map_or_else(|| rgba(0x7ff0_ff1c), |c| c.gamma_multiply(0.2))));
    out
}

/// The long table's outline: straight sides and round corners (`drawTable`),
/// `o` units wider all round and `dy` further down.
pub(super) fn long_outline(places: &Places, o: f32, dy: f32) -> Vec<Pos2> {
    let cx = places.cx;
    let w = places.rx + o;
    let top = places.yb - o * 0.35 + dy;
    let foot = places.vh - places.pick(12.0, 8.0) - places.rim + o + dy;
    let (r, c) = (40.0, places.pick(150.0, 96.0) + o);
    let quad = |from: Pos2, mid: Pos2, to: Pos2| (1..=12).map(move |i| {
        let t = i as f32 / 12.0;
        from.lerp(mid, t).lerp(mid.lerp(to, t), t)
    });
    let cubic = |p: [Pos2; 4]| (1..=20).map(move |i| {
        let t = i as f32 / 20.0;
        let (a, b, d) = (p[0].lerp(p[1], t), p[1].lerp(p[2], t), p[2].lerp(p[3], t));
        a.lerp(b, t).lerp(b.lerp(d, t), t)
    });
    let mut points: Vec<Pos2> = (0..=24).map(|i| pos2(cx - w + r + 2.0 * (w - r) * i as f32 / 24.0, top)).collect();
    points.extend(quad(pos2(cx + w - r, top), pos2(cx + w, top), pos2(cx + w, top + r)));
    points.push(pos2(cx + w, foot - c));
    points.extend(cubic([pos2(cx + w, foot - c), pos2(cx + w, foot - c * 0.45), pos2(cx + w - c * 0.45, foot), pos2(cx + w - c, foot)]));
    points.push(pos2(cx - w + c, foot));
    points.extend(cubic([pos2(cx - w + c, foot), pos2(cx - w + c * 0.45, foot), pos2(cx - w, foot - c * 0.45), pos2(cx - w, foot - c)]));
    points.push(pos2(cx - w, top + r));
    let mut last: Vec<Pos2> = quad(pos2(cx - w, top + r), pos2(cx - w, top), pos2(cx - w + r, top)).collect();
    last.pop();
    points.extend(last);
    points
}

fn long_front(places: &Places) -> Vec<Shape> {
    let (cx, yb, rx, rim) = (places.cx, places.yb, places.rx, places.rim);
    let bottom = places.vh - places.pick(12.0, 8.0);
    let screen = |line: &[Pos2]| line.iter().map(|p| places.at(*p)).collect::<Vec<_>>();
    let edge = |line: &[Pos2], width: f32, color: Color32| draw::closed(screen(line), places.len(width), color);
    let deep = places.pick(22.0, 12.0);
    let side = long_outline(places, rim, deep);
    let mut out = vec![shadow(places, &side), draw::filled(screen(&side), rgb(0x080e26)), edge(&side, 1.2, rgba(0x5d67_9299))];
    let low = bottom - rim;
    let top = long_outline(places, rim, 0.0);
    let down = [(0.0, rgb(0x0d1737)), (1.0, rgb(0x16244e))];
    out.push(shaded(places, &top, pos2(cx, (yb + low) / 2.0), 8, |p| gradient(&down, (p.y - yb) / (bottom - yb))));
    out.push(edge(&top, 1.5, rgb(0x8b97c6)));
    // The rim is cut from snow blocks, like the wall.
    let cut = Stroke::new(places.len(1.2), rgba(0x5d67_92b0));
    let (step, corner) = (places.pick(92.0, 62.0), places.pick(150.0, 96.0));
    let line = |a: Pos2, b: Pos2| Shape::line_segment([places.at(a), places.at(b)], cut);
    let mut y = yb + step;
    while y < low - corner {
        for d in [-1.0, 1.0] {
            out.push(line(pos2(cx + d * rx, y), pos2(cx + d * (rx + rim), y)));
        }
        y += step;
    }
    let mut at = step / 2.0;
    while at < rx - corner {
        for d in [-1.0, 1.0] {
            out.push(line(pos2(cx + d * at, low), pos2(cx + d * at, low + rim)));
        }
        at += step;
    }
    // The felt: deepest at its edges.
    let felt = long_outline(places, 0.0, 0.0);
    let light = pos2(cx, yb + (low - yb) * 0.55);
    let pool = [(0.0, rgb(0x10275a)), (0.6, rgb(0x0c1b43)), (1.0, rgb(0x091231))];
    out.push(shaded(places, &felt, light, 28, |p| gradient(&pool, (p.distance(light) - 20.0) / (rx - 20.0))));
    out.push(edge(&felt, 1.6, rgba(0x7ff0_ff70)));
    out.push(edge(&long_outline(places, -10.0, 0.0), 1.0, rgba(0x7ff0_ff1c)));
    out
}

/// Which layout of the ice is kept, for tests.
#[cfg(test)]
pub(super) fn kept(ctx: &egui::Context) -> Option<usize> {
    ctx.data(|d| d.get_temp::<Arc<Built>>(Id::unique("full-table-ice"))).map(|b| Arc::as_ptr(&b) as usize)
}
