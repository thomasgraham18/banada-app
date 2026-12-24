//! A screen drawn at many window sizes: every word and button inside the page,
//! no words over other words, and none cut short.

use super::*;

/// The sizes of page: from narrower than the smallest window leaves to wider
/// than a 21:9 screen, high and narrow and low and wide among them.
const WIDTHS: [f32; 7] = [700.0, 830.0, 1000.0, 1300.0, 1920.0, 2560.0, 3300.0];
/// Real pages too: the default window's, full screen at 1920x1080, 2560x1440
/// and 3440x1440.
const PAGES: [(f32, f32); 4] = [
    (1010.0, 764.0),
    (1660.0, 1044.0),
    (2300.0, 1404.0),
    (3180.0, 1404.0),
];
const HEIGHTS: [f32; 5] = [560.0, 660.0, 850.0, 1100.0, 1400.0];
/// How far two lines' ink may reach into each other, or out of the page.
const TOLERANCE: f32 = 1.5;

fn texts(shape: &egui::Shape, all: &mut Vec<(String, Rect, bool, bool)>) {
    match shape {
        egui::Shape::Text(t) if !t.galley.text().trim().is_empty() => {
            let ink = t.galley.mesh_bounds.translate(t.pos.to_vec2());
            all.push((
                t.galley.text().to_owned(),
                ink,
                t.override_text_color.is_some(),
                t.galley.elided,
            ));
        }
        egui::Shape::Vec(more) => more.iter().for_each(|s| texts(s, all)),
        _ => {}
    }
}

/// The words of a frame, a glow's copies left out.
fn words_of(out: &egui::FullOutput) -> Vec<(String, Rect, bool)> {
    let mut all = Vec::new();
    // (What is clipped to nothing was only measured.)
    out.shapes
        .iter()
        .filter(|s| s.clip_rect.is_positive())
        .for_each(|s| texts(&s.shape, &mut all));
    // The real line after its copies: keep the last of those that lie on
    // each other, preferring one in its own colour.
    let mut kept: Vec<(String, Rect, bool, bool)> = Vec::new();
    for t in all {
        match kept.iter_mut().find(|k| {
            k.0 == t.0 && k.1.center().distance(t.1.center()) < 0.2 * t.1.size().max_elem() + 2.0
        }) {
            Some(same) => {
                if !t.2 || same.2 {
                    *same = t;
                }
            }
            None => kept.push(t),
        }
    }
    kept.into_iter()
        .map(|(words, rect, _, cut)| (words, rect, cut))
        .collect()
}

fn buttons_of(out: &egui::FullOutput) -> Vec<(String, Rect)> {
    let Some(update) = &out.platform_output.accesskit_update else {
        return Vec::new();
    };
    update
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == egui::accesskit::Role::Button)
        .filter_map(|(_, n)| {
            let b = n.bounds()?;
            Some((
                n.label().unwrap_or_default().to_owned(),
                Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                ),
            ))
        })
        .collect()
}

/// Draw with `draw` at many sizes and say what is wrong. `scrolls`: the page
/// may go on below. `draw` gets the frame's input. A buddy takes a while to
/// draw at a new size, so each call takes every fourth size; `turn` says
/// which, so that four states one after another cover them all between them.
pub(in crate::shell) fn sweep(
    ctx: &egui::Context,
    what: &str,
    turn: usize,
    scrolls: bool,
    mut draw: impl FnMut(egui::RawInput) -> egui::FullOutput,
) {
    ctx.enable_accesskit();
    let mut time = 1000.0;
    let mut wrong = Vec::new();
    let grid = WIDTHS.into_iter().enumerate().flat_map(|(i, w)| {
        HEIGHTS
            .into_iter()
            .skip((turn + 4 - i % 4) % 4)
            .step_by(4)
            .map(move |h| (w, h))
    });
    for (w, h) in grid.chain(PAGES) {
        let page = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        let mut frame = || {
            // Long enough between frames for anything said to be over.
            time += 5.0;
            let mut out = draw(egui::RawInput {
                screen_rect: Some(page),
                time: Some(time),
                ..Default::default()
            });
            out.textures_delta.clear();
            out
        };
        frame();
        let before = words_of(&frame());
        let out = frame();
        let mut now = words_of(&out);
        // Only what stands still.
        now.retain(|(words, rect, _)| {
            before
                .iter()
                .any(|(w, r, _)| w == words && r.min.distance(rect.min) < 0.5)
        });
        let buttons = buttons_of(&out);
        assert!(
            !now.is_empty() && !buttons.is_empty(),
            "{what} {w}x{h}: nothing was looked at ({} lines, {} buttons)",
            now.len(),
            buttons.len()
        );
        let inside = page.expand(TOLERANCE);
        let out_of = |r: Rect| {
            r.left() < inside.left()
                || r.right() > inside.right()
                || r.top() < inside.top()
                || !scrolls && r.bottom() > inside.bottom()
        };
        let mut say = |fault: String| wrong.push(format!("{what} {w}x{h}: {fault}"));
        for (i, (words, rect, cut)) in now.iter().enumerate() {
            if out_of(*rect) {
                say(format!("{words:?} leaves the page {rect:?}"));
            }
            if *cut {
                say(format!("{words:?} is cut short"));
            }
            for (other, r, _) in &now[i + 1..] {
                let both = rect.intersect(*r);
                if both.width() > TOLERANCE && both.height() > TOLERANCE {
                    say(format!(
                        "{words:?} and {other:?} overlap by {:.0}x{:.0}",
                        both.width(),
                        both.height()
                    ));
                }
            }
        }
        for (name, rect) in buttons {
            if out_of(rect) {
                say(format!("button {name:?} leaves the page {rect:?}"));
            }
        }
    }
    let n = wrong.len();
    // Each kind of fault once, with the first size it was seen at.
    let mut seen = std::collections::BTreeMap::new();
    for fault in wrong {
        let key: String = fault.split_once(": ").map_or(String::new(), |(_, f)| {
            f.chars()
                .filter(|c| !c.is_ascii_digit() && *c != '.')
                .collect()
        });
        let entry = seen.entry((what.to_owned(), key)).or_insert((fault, 0));
        entry.1 += 1;
    }
    assert!(
        n == 0,
        "{n} faults:\n{}",
        seen.values()
            .take(40)
            .map(|(f, n)| format!("{f} (x{n})"))
            .collect::<Vec<_>>()
            .join("\n")
    );
}
