use std::collections::HashMap;

use banada_core::{
    buddy::{Buddy, Glow},
    chess::{Kind, Piece, Side},
};
use eframe::egui::{self, epaint::Primitive, pos2, vec2, Color32, Rect, TextureId};

use super::*;
use crate::Theme;

const KINDS: [Kind; 6] = [Kind::Pawn, Kind::Knight, Kind::Bishop, Kind::Rook, Kind::Queen, Kind::King];

fn light(c: Color32) -> f32 {
    let part = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b())
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn both_coats_stand_clear_on_both_squares_in_every_theme() {
    for theme in Theme::ALL {
        let squares = squares_in(theme.look());
        assert!(contrast(squares[0], squares[1]) >= 1.35, "{theme:?}: the board's squares look alike");
        assert!(light(squares[0]) > light(squares[1]), "{theme:?}");
        for square in squares {
            for coat in [&WHITE, &BLACK] {
                let best = contrast(coat.fill, square).max(contrast(coat.rim, square));
                assert!(best >= 3.0, "{theme:?} {square:?}: {best}");
            }
        }
    }
    // And the figurine on its plinth.
    for coat in [&WHITE, &BLACK] {
        assert!(contrast(coat.line, coat.fill) >= 7.0);
    }
}

#[test]
fn a_kings_hues_read_on_their_coat() {
    for &glow in Glow::ALL {
        assert!(contrast(hue(glow, Side::White), WHITE.fill) >= 3.0, "{glow:?}");
        assert!(contrast(hue(glow, Side::Black), BLACK.fill) >= 3.0, "{glow:?}");
    }
}

fn dressed(species: Species) -> Dressed {
    let mut d = Dressed::plain(Buddy::of("x"));
    d.buddy.species = species;
    d
}

/// Every piece, both sides, both ways, with every animal as king, is a
/// drawing the renderer can draw, with something in it.
#[test]
fn every_piece_draws() {
    let kings: Vec<Dressed> = Species::ALL.iter().map(|&s| dressed(s)).collect();
    let kings = kings.iter().map(King::Buddy).chain([King::Walrus]);
    for king in kings {
        for classic in [false, true] {
            let set = Set { kings: [king, king], classic, square: 64.0 };
            for kind in KINDS {
                for side in [Side::White, Side::Black] {
                    let piece = Piece { side, kind };
                    let rgba = sprite::render([0.0, 0.0, 100.0, 100.0], &drawing(&set, piece), [64, 64]).expect("valid SVG");
                    assert!(rgba.chunks(4).filter(|p| p[3] > 0).count() > 300, "{piece:?}");
                }
            }
        }
    }
}

#[test]
fn bare_shapes_keep_open_lines_open() {
    let shapes = r##"<path d="M0 0" fill="none" stroke="ACC" stroke-width="2"/><circle r="1" fill="currentColor" stroke="none"/>"##;
    assert_eq!(bare(shapes), r#"<path d="M0 0" fill="none"/><circle r="1"/>"#);
}

#[test]
fn a_captured_piece_is_shoved_along_the_way() {
    let mut placed = signature::frame(Act::Shove, 0.0).taken;
    placed.push = 1.0;
    let at = placed_foot(pos2(0.0, 0.0), pos2(128.0, 0.0), &placed, 64.0);
    assert_eq!(at, pos2(192.0, 0.0));
}

// ---- Pictures --------------------------------------------------------------

/// A picture of what egui paints, without a window: its triangles and
/// textures put onto pixels.
struct Canvas {
    ctx: egui::Context,
    textures: HashMap<TextureId, egui::ColorImage>,
}

impl Canvas {
    fn new() -> Canvas {
        Canvas { ctx: egui::Context::default(), textures: HashMap::new() }
    }

    fn shoot(&mut self, width: usize, height: usize, mut draw: impl FnMut(&egui::Painter)) -> Vec<[f32; 3]> {
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(width as f32, height as f32));
        let input = egui::RawInput { screen_rect: Some(screen), max_texture_side: Some(8192), ..Default::default() };
        let mut out = self.ctx.run_ui(input, |ui| draw(&ui.ctx().layer_painter(egui::LayerId::background())));
        for (id, deltas) in out.textures_delta.set.clone() {
            for delta in deltas {
                let egui::ImageData::Color(image) = &delta.image;
                match delta.pos {
                    None => {
                        self.textures.insert(id, (**image).clone());
                    }
                    Some([x, y]) => {
                        let into = self.textures.get_mut(&id).unwrap();
                        for row in 0..image.size[1] {
                            let at = (y + row) * into.size[0] + x;
                            into.pixels[at..at + image.size[0]].copy_from_slice(&image.pixels[row * image.size[0]..(row + 1) * image.size[0]]);
                        }
                    }
                }
            }
        }
        out.textures_delta.clear();
        let mut pixels = vec![[0.0f32; 3]; width * height];
        for clipped in self.ctx.tessellate(out.shapes, 1.0) {
            let Primitive::Mesh(mesh) = clipped.primitive else { continue };
            let texture = &self.textures[&mesh.texture_id];
            let [tw, th] = texture.size;
            for t in mesh.indices.chunks(3) {
                let v = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize]);
                let edge = |a: egui::Pos2, b: egui::Pos2, p: egui::Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
                let area = edge(v[0].pos, v[1].pos, v[2].pos);
                if area.abs() < 1e-6 {
                    continue;
                }
                let bound = |f: fn(f32, f32) -> f32, g: fn(egui::Pos2) -> f32| f(f(g(v[0].pos), g(v[1].pos)), g(v[2].pos));
                let clip = clipped.clip_rect.intersect(screen);
                let (x0, x1) = (bound(f32::min, |p| p.x).max(clip.left()), bound(f32::max, |p| p.x).min(clip.right()));
                let (y0, y1) = (bound(f32::min, |p| p.y).max(clip.top()), bound(f32::max, |p| p.y).min(clip.bottom()));
                for y in y0.floor().max(0.0) as usize..(y1.ceil().max(0.0) as usize).min(height) {
                    for x in x0.floor().max(0.0) as usize..(x1.ceil().max(0.0) as usize).min(width) {
                        let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                        let w = [edge(v[1].pos, v[2].pos, p) / area, edge(v[2].pos, v[0].pos, p) / area, edge(v[0].pos, v[1].pos, p) / area];
                        if w.iter().any(|&w| w < -1e-5) {
                            continue;
                        }
                        let u = (0..3).map(|i| w[i] * v[i].uv.x).sum::<f32>() * tw as f32 - 0.5;
                        let vv = (0..3).map(|i| w[i] * v[i].uv.y).sum::<f32>() * th as f32 - 0.5;
                        let (fx, fy) = (u - u.floor(), vv - vv.floor());
                        let texel = |dx: f32, dy: f32| {
                            let x = (u.floor() + dx).clamp(0.0, tw as f32 - 1.0) as usize;
                            let y = (vv.floor() + dy).clamp(0.0, th as f32 - 1.0) as usize;
                            texture.pixels[y * tw + x].to_array().map(f32::from)
                        };
                        let (a, b, c, d) = (texel(0.0, 0.0), texel(1.0, 0.0), texel(0.0, 1.0), texel(1.0, 1.0));
                        let mut colour = [0.0f32; 4];
                        for k in 0..4 {
                            let tex = (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
                            let vert: f32 = (0..3).map(|i| w[i] * f32::from(v[i].color.to_array()[k])).sum();
                            colour[k] = tex * vert / 255.0;
                        }
                        let under = &mut pixels[y * width + x];
                        for k in 0..3 {
                            under[k] = colour[k] + under[k] * (1.0 - colour[3] / 255.0);
                        }
                    }
                }
            }
        }
        pixels
    }
}

fn write(name: &str, width: usize, height: usize, pixels: &[[f32; 3]]) {
    let dir = std::path::PathBuf::from(std::env::var("BANADA_CHESS_SHOTS").expect("BANADA_CHESS_SHOTS: a folder"));
    let file = std::fs::File::create(dir.join(name)).unwrap();
    let mut png = png::Encoder::new(file, width as u32, height as u32);
    png.set_color(png::ColorType::Rgb);
    let data: Vec<u8> = pixels.iter().flat_map(|p| p.map(|c| c.round().clamp(0.0, 255.0) as u8)).collect();
    png.write_header().unwrap().write_image_data(&data).unwrap();
}

fn square(painter: &egui::Painter, x: f32, y: f32, s: f32, dark: bool) -> egui::Pos2 {
    let rect = Rect::from_min_size(pos2(x, y), vec2(s, s));
    painter.rect_filled(rect, 0.0, squares()[usize::from(dark)]);
    rect.center_bottom()
}

/// `BANADA_CHESS_SHOTS=<folder> cargo test -p banada-ui chess_pictures --
/// --ignored`: every piece on both squares at 64 and 80 points, in colour and
/// grey, in Igloo and Daylight; other kings and Classic below; and the
/// captures, frame by frame.
#[test]
#[ignore = "writes pictures"]
fn chess_pictures() {
    let mut white = dressed(Species::Fox);
    let black = dressed(Species::Puffin);
    white.hat = Some(crate::buddy::Hat::Toque);
    let mine = [King::Buddy(&white), King::Buddy(&black)];

    for size in [64usize, 80] {
        let s = size as f32;
        // Six kinds and a gap; four rows a theme; grey beside colour; then
        // every animal as king, the Walrus and Classic.
        let (width, block) = (size * 13, size * 4 + 16);
        let height = block * 2 + size * 8 + 32;
        let mut all = vec![[60.0; 3]; width * height];
        for (n, theme) in [Theme::Igloo, Theme::Daylight].into_iter().enumerate() {
            crate::set_theme(theme);
            let mut canvas = Canvas::new();
            let shot = canvas.shoot(size * 6, size * 4, |p| {
                let set = Set { kings: mine, classic: false, square: s };
                for (row, side) in [Side::White, Side::White, Side::Black, Side::Black].into_iter().enumerate() {
                    for (col, kind) in KINDS.into_iter().enumerate() {
                        let foot = square(p, col as f32 * s, row as f32 * s, s, (row + col) % 2 == 1);
                        paint_piece(p, &set, Piece { side, kind }, foot, Moment::Stand);
                    }
                }
            });
            for y in 0..size * 4 {
                for x in 0..size * 6 {
                    let c = shot[y * size * 6 + x];
                    let grey = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                    all[(n * block + y) * width + x] = c;
                    all[(n * block + y) * width + size * 7 + x] = [grey; 3];
                }
            }
        }
        for (n, theme) in [Theme::Igloo, Theme::Daylight].into_iter().enumerate() {
            crate::set_theme(theme);
            let mut canvas = Canvas::new();
            let others: Vec<Dressed> = Species::ALL.iter().map(|&s| dressed(s)).collect();
            let shot = canvas.shoot(width, size * 4, |p| {
                for side in [Side::White, Side::Black] {
                    let row = usize::from(side == Side::Black) as f32;
                    for i in 0..13 {
                        let king = others.get(i).map_or(King::Walrus, King::Buddy);
                        let set = Set { kings: [king, king], classic: false, square: s };
                        let foot = square(p, i as f32 * s, row * s, s, (i + row as usize) % 2 == 1);
                        paint_piece(p, &set, Piece { side, kind: Kind::King }, foot, Moment::Stand);
                    }
                    let set = Set { kings: mine, classic: true, square: s };
                    for (col, kind) in KINDS.into_iter().enumerate() {
                        let foot = square(p, col as f32 * s, (row + 2.0) * s, s, (col + row as usize) % 2 == 1);
                        paint_piece(p, &set, Piece { side, kind }, foot, Moment::Stand);
                    }
                }
            });
            let top = block * 2 + n * (size * 4 + 16);
            all[top * width..(top + size * 4) * width].copy_from_slice(&shot);
        }
        write(&format!("pieces-{size}.png"), width, height, &all);
    }

    // Captures: one row an act, the taker two squares off and one up.
    crate::set_theme(Theme::Igloo);
    let s = 64.0;
    let times = [0.0, 0.18, 0.34, 0.48, 0.6, 0.72, 0.86, 1.0];
    let (cell_w, cell_h) = (4.0 * s + 12.0, 3.0 * s + 12.0);
    let (width, height) = ((cell_w * times.len() as f32) as usize, (cell_h * 7.0) as usize);
    let fox = dressed(Species::Fox);
    let set = Set { kings: [King::Buddy(&fox), King::Walrus], classic: false, square: s };
    let takers = [Kind::Queen, Kind::Rook, Kind::Bishop, Kind::Knight, Kind::Pawn, Kind::King];
    let shot = Canvas::new().shoot(width, height, |p| {
        for (row, kind) in takers.into_iter().enumerate() {
            for (col, t) in times.into_iter().enumerate() {
                let (x, y) = (col as f32 * cell_w, row as f32 * cell_h);
                for f in 0..4 {
                    for r in 0..3 {
                        square(p, x + f as f32 * s, y + r as f32 * s, s, (f + r) % 2 == 1);
                    }
                }
                let from = pos2(x + 0.5 * s, y + 3.0 * s);
                let to = pos2(x + 2.5 * s, y + 2.0 * s);
                let inside = p.with_clip_rect(Rect::from_min_size(pos2(x, y), vec2(4.0 * s, 3.0 * s)));
                paint_capture(&inside, &set, Piece { side: Side::White, kind }, Piece { side: Side::Black, kind: Kind::Knight }, from, to, t);
            }
        }
        // Last row, the moments that are no capture.
        let moments = [
            Moment::Held,
            Moment::Shiver(0.12),
            Moment::Happy(0.25),
            Moment::Wave(0.12),
            Moment::Sleep(0.3),
            Moment::Sleep(1.0),
            Moment::GrowUp(0.2),
            Moment::GrowUp(0.7),
        ];
        for (col, moment) in moments.into_iter().enumerate() {
            let (x, y) = (col as f32 * cell_w, 6.0 * cell_h);
            for f in 0..4 {
                for r in 0..3 {
                    square(p, x + f as f32 * s, y + r as f32 * s, s, (f + r) % 2 == 1);
                }
            }
            let kind = if col < 6 { Kind::King } else { Kind::Queen };
            paint_piece(p, &set, Piece { side: Side::White, kind }, pos2(x + 1.5 * s, y + 2.0 * s), moment);
        }
    });
    write("capture-motions.png", width, height, &shot);
    crate::set_theme(Theme::Igloo);
}
