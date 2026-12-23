//! The few shapes egui doesn't draw by itself: soft ellipses, ribbons with a
//! colour at each point, and flattened quadratics.

use eframe::egui::{
    epaint::{Mesh, Vertex, WHITE_UV},
    pos2, Color32, Pos2, Shape, Vec2,
};

fn vertex(pos: Pos2, color: Color32) -> Vertex {
    Vertex { pos, uv: WHITE_UV, color }
}

/// Between two lines of as many points, each with its own colour.
pub fn ribbon(a: &[(Pos2, Color32)], b: &[(Pos2, Color32)]) -> Shape {
    let mut mesh = Mesh::default();
    for (&(p, c), &(q, d)) in a.iter().zip(b) {
        mesh.vertices.push(vertex(p, c));
        mesh.vertices.push(vertex(q, d));
    }
    for i in 0..(a.len().min(b.len()).saturating_sub(1)) as u32 {
        let k = 2 * i;
        mesh.indices.extend([k, k + 1, k + 2, k + 2, k + 1, k + 3]);
    }
    Shape::mesh(mesh)
}

/// An ellipse solid to `solid` of its size and faded out at `soft` of it.
pub fn soft_ellipse(middle: Pos2, radius: Vec2, color: Color32, solid: f32, soft: f32) -> Shape {
    const AROUND: u32 = 36;
    let mut mesh = Mesh::default();
    mesh.vertices.push(vertex(middle, color));
    for i in 0..AROUND {
        let (s, c) = (i as f32 / AROUND as f32 * std::f32::consts::TAU).sin_cos();
        let out = Vec2::new(c * radius.x, s * radius.y);
        mesh.vertices.push(vertex(middle + out * solid, color));
        mesh.vertices.push(vertex(middle + out * soft, Color32::TRANSPARENT));
    }
    for i in 0..AROUND {
        let (a, b) = (1 + 2 * i, 1 + 2 * ((i + 1) % AROUND));
        mesh.indices.extend([0, a, b, a, a + 1, b, b, a + 1, b + 1]);
    }
    Shape::mesh(mesh)
}

/// Points along a quadratic from `from`, `to` included.
pub fn quadratic(from: Pos2, handle: Pos2, to: Pos2) -> Vec<Pos2> {
    const STEPS: u32 = 10;
    (0..=STEPS)
        .map(|i| {
            let t = i as f32 / STEPS as f32;
            let u = 1.0 - t;
            pos2(u * u * from.x + 2.0 * u * t * handle.x + t * t * to.x, u * u * from.y + 2.0 * u * t * handle.y + t * t * to.y)
        })
        .collect()
}

/// A chain of quadratics: the start, then each one's handle and end.
pub fn chain(from: Pos2, rest: &[(Pos2, Pos2)]) -> Vec<Pos2> {
    let mut points = vec![from];
    for &(handle, to) in rest {
        let at = points[points.len() - 1];
        points.extend(quadratic(at, handle, to).into_iter().skip(1));
    }
    points
}
