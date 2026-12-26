use super::*;

const PARTS: [Part; 6] = [Part::Back, Part::Band, Part::Rim(1), Part::Side(3), Part::Black, Part::BlackSide];

/// The band reaches six units into a face and no further: whatever the deck
/// draws inside it is left alone.
#[test]
fn the_band_is_six_units_wide() {
    assert_eq!(BAND, 6.0);
    for camo in Camo::ALL {
        let (rgba, [w, h]) = picture(camo, Part::Band, 0.6, 336).unwrap();
        let unit = w as f32 / 84.0;
        let at = |x: f32, y: f32| rgba[(((y * unit) as u32 * w + (x * unit) as u32) * 4 + 3) as usize];
        // Solid in the band, clear from half a unit and the lit line's glow in.
        for (x, y) in [(2.0, 40.0), (42.0, 2.5), (82.0, 80.0), (30.0, 115.0)] {
            assert!(at(x, y) > 200, "{camo:?} {x} {y}: {}", at(x, y));
        }
        let inside = BAND + 3.0;
        for y in (0..h).filter(|y| (inside..118.0 - inside).contains(&(*y as f32 / unit))) {
            for x in (0..w).filter(|x| (inside..84.0 - inside).contains(&(*x as f32 / unit))) {
                assert_eq!(rgba[((y * w + x) * 4 + 3) as usize], 0, "{camo:?} {x} {y}");
            }
        }
    }
}

/// A chip's rim keeps its value's colour in every camo: on the whole it is
/// nearest to its own of the five, and the middle is left to the chip set.
#[test]
fn every_rim_keeps_its_value_s_colour() {
    let hue = |[r, g, b]: [f32; 3]| {
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let d = (max - min).max(1.0);
        let h = if max == r { (g - b) / d } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        (h * 60.0).rem_euclid(360.0)
    };
    let apart = |a: f32, b: f32| (a - b).rem_euclid(360.0).min((b - a).rem_euclid(360.0));
    let values = VALUES.map(|n| hue([(n >> 16) as f32, (n >> 8 & 255) as f32, (n & 255) as f32]));
    let mut wrong = Vec::new();
    for camo in Camo::ALL {
        for v in 0..5 {
            let (rgba, [w, _]) = picture(camo, Part::Side(v), 0.6, 0).unwrap();
            let (rim, [wide, _]) = picture(camo, Part::Rim(v), 0.6, 144).unwrap();
            let mut sum = [0.0; 3];
            for p in rgba.chunks(4).chain(rim.chunks(4).filter(|p| p[3] == 255)) {
                for k in 0..3 {
                    sum[k] += f32::from(p[k]);
                }
            }
            assert!(w > 0);
            let got = hue(sum);
            let nearest = (0..5).min_by(|&a, &b| apart(got, values[a]).total_cmp(&apart(got, values[b]))).unwrap();
            if nearest != v {
                wrong.push((camo, v, got));
            }
            let middle = ((wide / 2 * wide + wide / 2) * 4 + 3) as usize;
            assert_eq!(rim[middle], 0, "{camo:?} {v}: the middle is the set's");
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn every_camo_draws_every_part_at_every_size_and_moment() {
    for camo in Camo::ALL {
        for t in [0.0, 0.6, 3.4, 4.99, 12.0, 19.99] {
            for part in PARTS {
                for px in [1, 2, 72, 168] {
                    assert!(picture(camo, part, t, px).is_some(), "{camo:?} {part:?} {px}");
                }
            }
        }
        assert_eq!(Camo::from_word(camo.word()), Some(camo));
        assert!(camo.word().len() <= 16 && camo.word().bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
    }
    assert_eq!(Camo::ALL.map(Camo::prestige), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
}

/// `BANADA_CAMO_SHEET=<path.png>` draws all ten on one sheet; the time to draw
/// each part is printed with `--nocapture`.
#[test]
fn sheet_and_speed() {
    let Ok(path) = std::env::var("BANADA_CAMO_SHEET") else { return };
    let (cw, ch) = (336, 472);
    let mut sheet = Pixmap::new(5 * (2 * cw + 30), 2 * (ch + 200)).unwrap();
    sheet.fill(resvg::tiny_skia::Color::from_rgba8(14, 24, 60, 255));
    let t: f32 = std::env::var("BANADA_CAMO_T").ok().and_then(|v| v.parse().ok()).unwrap_or(0.6);
    for (i, camo) in Camo::ALL.into_iter().enumerate() {
        let (x, y) = ((i % 5) as i32 * (2 * cw as i32 + 30), (i / 5) as i32 * (ch as i32 + 200));
        let mut draw = |part, px: u32, x: i32, y: i32| {
            let (rgba, [w, h]) = picture(camo, part, t, px).unwrap();
            let p = Pixmap::from_vec(rgba, resvg::tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            sheet.draw_pixmap(x, y, p.as_ref(), &Default::default(), Default::default(), None);
        };
        draw(Part::Back, cw, x, y);
        draw(Part::Band, cw, x + cw as i32 + 6, y);
        for v in 0..3 {
            draw(Part::Rim(v), 144, x + v as i32 * 150, y + ch as i32 + 6);
            draw(Part::Side(v + 2), 0, x, y + ch as i32 + 154 + v as i32 * 14);
        }
        draw(Part::Black, 144, x + 450, y + ch as i32 + 6);
    }
    sheet.save_png(path).unwrap();
    for camo in Camo::ALL {
        let mut material = Material::default();
        let beast = beast::now(camo);
        material.at(camo, 0, 1.0);
        let time = |f: &mut dyn FnMut()| {
            let start = std::time::Instant::now();
            for _ in 0..20 {
                f();
            }
            start.elapsed().as_secs_f64() * 1000.0 / 20.0
        };
        let mut tick = 0;
        let field = time(&mut || {
            tick += 1;
            material.at(camo, tick, tick as f32 / 15.0);
        });
        let back = time(&mut || drop(material.draw(camo, Part::Back, 1.0, 168, beast)));
        let band = time(&mut || drop(material.draw(camo, Part::Band, 1.0, 168, None)));
        let mut chips = |px: u32| {
            time(&mut || {
                material.read.clear();
                for v in 0..5 {
                    drop(material.draw(camo, Part::Rim(v), 1.0, px, None));
                    drop(material.draw(camo, Part::Side(v), 1.0, 0, None));
                }
                drop(material.draw(camo, Part::Black, 1.0, px, None));
                drop(material.draw(camo, Part::BlackSide, 1.0, 0, None));
            })
        };
        let (small, large) = (chips(72), chips(144));
        println!("{camo:?}: field {field:.2} ms, back {back:.2}, band {band:.2}, all chips {small:.2} small, {large:.2} large");
    }
}
