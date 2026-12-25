//! What never moves: the night inside the arch and the slab of ice. Built once
//! for a size and added again each frame.

use eframe::egui::{epaint::Vertex, pos2, vec2, Color32, Mesh, Pos2, Shape, Stroke, Vec2};

use super::{camera::Camera, ink};

/// A grid of coloured points, row by row, as one mesh.
fn grid(rows: &[Vec<(Pos2, Color32)>]) -> Shape {
    let mut mesh = Mesh::default();
    let wide = rows.first().map_or(0, Vec::len) as u32;
    for row in rows {
        mesh.vertices.extend(row.iter().map(|&(p, c)| Vertex::untextured(p, c)));
    }
    for r in 0..(rows.len() as u32).saturating_sub(1) {
        for c in 0..wide.saturating_sub(1) {
            let a = r * wide + c;
            mesh.indices.extend([a, a + 1, a + wide, a + 1, a + wide + 1, a + wide]);
        }
    }
    Shape::mesh(mesh)
}

/// A convex shape whose colour changes from point to point.
pub(super) fn fan(points: &[Pos2], color: impl Fn(Pos2) -> Color32) -> Shape {
    let middle = centre(points);
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex::untextured(middle, color(middle)));
    mesh.vertices.extend(points.iter().map(|&p| Vertex::untextured(p, color(p))));
    let n = points.len() as u32;
    for i in 0..n {
        mesh.indices.extend([0, i + 1, (i + 1) % n + 1]);
    }
    Shape::mesh(mesh)
}

fn centre(points: &[Pos2]) -> Pos2 {
    let sum = points.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2());
    (sum / points.len().max(1) as f32).to_pos2()
}

/// A number from a number, the same every time.
fn hash(n: f64) -> f32 {
    let v = n.sin() * 9999.0;
    (v - v.floor()) as f32
}

/// The bezier through four points, as heights at `x` (its x only goes on).
fn curve(p: [Pos2; 4], x: f32) -> f32 {
    let at = |t: f32| {
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        let sum = (0..4).fold(Vec2::ZERO, |s, i| s + p[i].to_vec2() * w[i]);
        sum.to_pos2()
    };
    let (mut low, mut high) = (0.0, 1.0);
    let forward = p[3].x > p[0].x;
    for _ in 0..20 {
        let mid = (low + high) / 2.0;
        if (at(mid).x < x) == forward {
            low = mid;
        } else {
            high = mid;
        }
    }
    at(low).y
}

/// The night in the arch: sky, three bands of aurora and a few stars.
fn sky(cam: &Camera, out: &mut Vec<Shape>) {
    let (d, k) = (cam.door, cam.k);
    let (r, x0, y0) = (d.r, d.at.x, d.at.y);
    let columns: Vec<f32> = (0..=48).map(|i| -r * (i as f32 / 48.0 * std::f32::consts::PI).cos()).collect();
    let ceiling = |dx: f32| y0 - (r * r - dx * dx).max(0.0).sqrt();
    let floor = y0 + d.leg;
    let night = |y: f32| ink::mix(ink::rgb(0x000a_1233), ink::rgb(0x0010_264a), (y - (y0 - r)) / (r + d.leg));
    let ends = [columns.iter().map(|&dx| ceiling(dx)).collect::<Vec<_>>(), vec![floor; columns.len()]];
    let rows: Vec<Vec<_>> = ends.iter().map(|ys| columns.iter().zip(ys).map(|(&dx, &y)| (pos2(x0 + dx, y), night(y))).collect()).collect();
    out.push(grid(&rows));

    let tall = r + d.leg;
    for (color, strength, down) in [(0x005e_f2c2, 0.16, 0.02), (0x007f_f0ff, 0.12, 0.2), (0x00b4_9cff, 0.15, 0.34)] {
        let y = y0 - r + tall * down;
        let p = |x: f32, dy: f32| pos2(x, y + dy);
        let upper = [p(-r, 30.0 * k), p(-r / 2.0, -40.0 * k), p(r / 3.0, 70.0 * k), p(r, -10.0 * k)];
        let lower = [p(-r, tall * 0.6), p(-r / 2.0, tall * 0.35), p(r / 3.0, tall * 0.75), p(r, tall * 0.5)];
        let light = |at: f32| {
            let t = (at - y) / (tall * 0.55);
            let a = if t < 0.7 { t / 0.7 } else { (1.0 - t) / 0.3 };
            ink::faded(ink::rgb(color), strength * a.clamp(0.0, 1.0))
        };
        let rows: Vec<Vec<_>> = (0..=12)
            .map(|row| {
                columns
                    .iter()
                    .map(|&dx| {
                        let (top, bottom) = (curve(upper, dx), curve(lower, dx));
                        let at = (top + (bottom - top) * row as f32 / 12.0).clamp(ceiling(dx), floor);
                        (pos2(x0 + dx, at), light(at))
                    })
                    .collect()
            })
            .collect();
        out.push(grid(&rows));
    }

    for i in 0..46 {
        let i = f64::from(i);
        let dx = (hash(i * 12.9) - 0.5) * 2.0 * r;
        let y = y0 - r + hash(i * 78.2) * tall * 0.85;
        if y > ceiling(dx) + 3.0 * k {
            let color = ink::faded(ink::rgb(0x00df_e8ff), 0.25 + hash(i * 7.1) * 0.5);
            out.push(Shape::circle_filled(pos2(x0 + dx, y), (0.7 + hash(i * 3.3)) * k, color));
        }
    }
}

/// The room's outline at height `y`, `more` wider all round, corners rounded.
pub(super) fn rounded(cam: &Camera, more: f32, y: f32) -> Vec<Pos2> {
    let r = 1.1 + more;
    let (x, z0, z1) = (cam.hw + more, cam.d0 - more, cam.d1 + more);
    let corners = [(x - r, z1 - r, 0.0), (r - x, z1 - r, 90.0), (r - x, z0 + r, 180.0), (x - r, z0 + r, 270.0_f32)];
    let mut points = Vec::with_capacity(36);
    for (cx, cz, from) in corners {
        for i in 0..=8 {
            let a = (from + i as f32 * 11.25).to_radians();
            points.push(cam.see(cx + a.cos() * r, y, cz + a.sin() * r).at);
        }
    }
    points
}

/// The soft dark under the slab.
fn shadow(cam: &Camera, deep: f32, out: &mut Vec<Shape>) {
    let k = cam.k;
    let shape: Vec<Pos2> = rounded(cam, 0.5, deep).into_iter().map(|p| p + vec2(0.0, 18.0 * k)).collect();
    let middle = centre(&shape);
    let grown = |by: f32| shape.iter().map(move |&p| p + (p - middle).normalized() * by);
    let color = ink::faded(ink::rgb(0x0000_0308), 0.85);
    let ring = |by: f32, color: Color32| {
        let mut row: Vec<_> = grown(by).map(|p| (p, color)).collect();
        row.push(row[0]);
        row
    };
    out.push(fan(&grown(-22.0 * k).collect::<Vec<_>>(), |_| color));
    out.push(grid(&[ring(-22.0 * k, color), ring(0.0, ink::faded(color, 0.5)), ring(30.0 * k, Color32::TRANSPARENT)]));
}

fn slab(cam: &Camera, out: &mut Vec<Shape>) {
    let k = cam.k;
    let deep = -0.62;
    shadow(cam, deep, out);
    out.push(Shape::convex_polygon(rounded(cam, 0.5, deep), ink::rgb(0x0008_0e26), Stroke::NONE));
    let (top, low) = (rounded(cam, 0.5, 0.0), rounded(cam, 0.5, deep));
    // The side towards the eye.
    let (from, to) = (top[0].y - 60.0 * k, low[4].y);
    let side = |p: Pos2| ink::mix(ink::rgb(0x0016_244e), ink::rgb(0x000a_1230), (p.y - from) / (to - from));
    let row = |of: &[Pos2]| of[..18].iter().map(|&p| (p, side(p))).collect::<Vec<_>>();
    out.push(grid(&[row(&top), row(&low)]));
    let line = ink::rgb(0x005d_6792);
    let rim: Vec<Pos2> = top[..18].iter().chain(low[..18].iter().rev()).copied().collect();
    out.push(Shape::closed_line(rim, Stroke::new(1.2 * k, line)));
    let n = (cam.hw * 1.5).round() as i32;
    for i in -n..=n {
        let x = i as f32 / n as f32 * (cam.hw - 0.7);
        let ends = [cam.see(x, 0.0, cam.d1 + 0.5).at, cam.see(x, deep, cam.d1 + 0.5).at];
        out.push(Shape::line_segment(ends, Stroke::new(1.2 * k, ink::faded(line, 0.7))));
    }
    let (near, far) = (top[4].y, top[20].y);
    out.push(fan(&top, |p| ink::mix(ink::rgb(0x000d_1737), ink::rgb(0x0016_244e), (p.y - far) / (near - far))));
    out.push(Shape::closed_line(top, Stroke::new(1.5 * k, ink::rgb(0x008b_97c6))));
}

/// The rink on the slab, lit from the middle, with a few skate marks.
fn rink(cam: &Camera, out: &mut Vec<Shape>) {
    let k = cam.k;
    let edge = rounded(cam, 0.12, 0.0);
    let middle = cam.see(0.0, 0.0, 0.0).at;
    let reach = cam.hw * cam.u * 1.15;
    let light = |p: Pos2| {
        let t = ((p.distance(middle) - 20.0 * k) / (reach - 20.0 * k)).clamp(0.0, 1.0);
        if t < 0.55 {
            ink::mix(ink::rgb(0x0014_306b), ink::rgb(0x000c_1f4a), t / 0.55)
        } else {
            ink::mix(ink::rgb(0x000c_1f4a), ink::rgb(0x0009_1634), (t - 0.55) / 0.45)
        }
    };
    let rings: Vec<Vec<_>> = [0.0, 0.15, 0.3, 0.45, 0.6, 0.75, 0.88, 1.0]
        .iter()
        .map(|&s| {
            let mut row: Vec<_> = edge.iter().map(|&p| middle + (p - middle) * s).map(|p| (p, light(p))).collect();
            row.push(row[0]);
            row
        })
        .collect();
    out.push(grid(&rings));
    let inside = |p: Pos2| {
        let turns = (0..edge.len()).map(|i| {
            let (a, b) = (edge[i], edge[(i + 1) % edge.len()]);
            (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
        });
        turns.clone().all(|t| t >= -0.5) || turns.clone().all(|t| t <= 0.5)
    };
    for i in 0..9 {
        let h = |n: f64| hash(f64::from(i) * n);
        let (x, z) = (h(3.1) * 2.0 * cam.hw - cam.hw, cam.d0 + h(9.7) * (cam.d1 - cam.d0));
        let turn = h(4.3) * 3.0;
        let i_ = i as f32;
        let mark: Vec<Pos2> = (0..=12)
            .map(|j| {
                let a = turn + j as f32 * 0.09;
                cam.see(x + a.cos() * (1.5 + i_ * 0.3) - 1.5, 0.0, z + a.sin() * (1.2 + i_ * 0.2) - 1.0).at
            })
            .collect();
        let color = ink::faded(ink::rgb(0x007f_f0ff), 0.05 + h(5.7) * 0.05);
        for pair in mark.windows(2).filter(|p| inside(p[0]) && inside(p[1])) {
            out.push(Shape::line_segment([pair[0], pair[1]], Stroke::new(1.2 * k, color)));
        }
    }
    out.push(Shape::closed_line(edge, Stroke::new(1.6 * k, ink::rgb(0x004f_9db1))));
}

pub(super) fn build(cam: &Camera) -> Vec<Shape> {
    let mut out = Vec::new();
    sky(cam, &mut out);
    slab(cam, &mut out);
    rink(cam, &mut out);
    out
}
