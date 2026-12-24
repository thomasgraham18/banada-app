//! The many-sizes test: a page is drawn as the app would draw it at about
//! thirty window sizes, with the sidebar open and folded, and nothing may run
//! off it, lie on something else, be out of reach or be too small to read.
//!
//! A page's test is one line:
//! `sizes::fits("Game hours", |ui| hours_page::show(ui, &mut page, &mut settings))`.
//! The closure is called every frame with the ui a page gets in the app: the
//! window less the sidebar and the title bar. A modal opens over `ui.ctx()`.

use std::collections::BTreeMap;

use super::player::HEIGHT as PLAYER;
use super::signpost;
use banada_ui::{self as kit, TITLE_BAR_HEIGHT};
use eframe::egui::{
    self, pos2, vec2, Event, LayerId, MouseWheelSource, MouseWheelUnit, Pos2, Rect, Shape,
    TouchPhase, Vec2, ViewportId,
};

/// Window sizes in points, each with its display scale: from the smallest
/// window to an ultrawide, odd shapes, and common screens at 125% and 150%.
/// (A screen at a scale gives its pixels divided by it.)
const WINDOWS: [(f32, f32, f32); 30] = [
    (960.0, 660.0, 1.0),
    (1024.0, 700.0, 1.0),
    (960.0, 1300.0, 1.0),
    (1100.0, 1300.0, 1.0),
    (1152.0, 864.0, 1.0),
    (1280.0, 720.0, 1.0),
    (1280.0, 800.0, 1.0),
    (1280.0, 1024.0, 1.0),
    (1366.0, 700.0, 1.0),
    (1440.0, 900.0, 1.0),
    (1600.0, 960.0, 1.0),
    (1680.0, 1050.0, 1.0),
    (1720.0, 1300.0, 1.0),
    (1920.0, 1080.0, 1.0),
    (1920.0, 1200.0, 1.0),
    (2560.0, 1080.0, 1.0),
    (2560.0, 1440.0, 1.0),
    (3000.0, 700.0, 1.0),
    (3440.0, 1440.0, 1.0),
    // 1920 by 1080, 1920 by 1200, 2560 by 1440 and 3440 by 1440, scaled.
    (1536.0, 864.0, 1.25),
    (1280.0, 720.0, 1.5),
    (1536.0, 960.0, 1.25),
    (1280.0, 800.0, 1.5),
    (2048.0, 1152.0, 1.25),
    (1706.7, 960.0, 1.5),
    (2752.0, 1152.0, 1.25),
    (2293.3, 960.0, 1.5),
    // 2560 by 1600 and 2256 by 1504 laptops.
    (1706.7, 1066.7, 1.5),
    (1504.0, 1002.7, 1.5),
    (2048.0, 864.0, 1.25),
];
/// The same with Banada's own zoom, and with the music player along the foot:
/// width, height, display scale, zoom, player.
const ZOOMED: [(f32, f32, f32, f32, bool); 12] = [
    (1920.0, 1080.0, 1.0, 0.8, false),
    (1920.0, 1080.0, 1.0, 1.1, false),
    (1920.0, 1080.0, 1.0, 1.25, true),
    (1920.0, 1080.0, 1.0, 1.5, false),
    (1536.0, 864.0, 1.25, 1.25, false),
    (1600.0, 960.0, 1.0, 1.25, false),
    (2560.0, 1440.0, 1.0, 1.75, false),
    (3440.0, 1440.0, 1.0, 1.25, false),
    (1280.0, 800.0, 1.0, 0.9, false),
    (1280.0, 720.0, 1.5, 1.0, true),
    (1920.0, 1080.0, 1.0, 1.0, true),
    (5120.0, 1440.0, 1.0, 1.0, true),
];
/// Text is at least this many points.
const LEAST_TEXT: f32 = 9.0;
/// Closer than this is touching, not wrong.
const HAIR: f32 = 1.5;

/// Draw `page` at every size and fail with everything that is wrong.
#[track_caller]
pub(crate) fn fits(name: &str, page: impl FnMut(&mut egui::Ui)) {
    let wrong = check(page);
    assert!(
        wrong.is_empty(),
        "{name} does not fit:\n{}",
        wrong.join("\n")
    );
}

/// What is wrong, a line for each thing with the sizes it happens at.
pub(crate) fn check(mut page: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    let mut wrong: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // One context for every window: fonts are the slow part to make.
    let ctx = context();
    let plain = WINDOWS.iter().flat_map(|&(wide, high, scale)| {
        [false, true].map(|folded| (vec2(wide, high), scale, folded, 1.0, false))
    });
    let zoomed = ZOOMED
        .iter()
        .map(|&(wide, high, scale, zoom, player)| (vec2(wide, high), scale, false, zoom, player));
    for (size, scale, folded, zoom, player) in plain.chain(zoomed) {
        let mut name = format!("{}x{} at {}%", size.x, size.y, (scale * 100.0) as u32);
        for (said, words) in [(folded, ", sidebar folded"), (player, ", music player")] {
            name += if said { words } else { "" };
        }
        if zoom != 1.0 {
            name += &format!(", zoom {}%", (zoom * 100.0) as u32);
        }
        let mut window = Window::new(
            &ctx,
            size / zoom,
            scale,
            if folded {
                signpost::FOLDED
            } else {
                signpost::width(size / zoom)
            },
        );
        (window.zoom, window.player) = (zoom, player);
        for found in window.check(&mut page) {
            let at = wrong.entry(found).or_default();
            if at.last() != Some(&name) {
                at.push(name.clone());
            }
        }
    }
    wrong
        .into_iter()
        .map(|(what, at)| {
            let more = if at.len() > 4 {
                format!(" and {} more", at.len() - 4)
            } else {
                String::new()
            };
            format!("- {what} [{}{more}]", at[..at.len().min(4)].join("; "))
        })
        .collect()
}

/// A line of text as drawn.
struct Line {
    words: String,
    size: f32,
    /// Where its ink is, and what it is clipped to.
    ink: Rect,
    clip: Rect,
    layer: LayerId,
    /// Something solid was painted over it.
    covered: bool,
}

/// Something that can be clicked.
struct Click {
    /// Its accessible name, if it has one.
    name: Option<String>,
    rect: Rect,
    seen: Rect,
    layer: LayerId,
}

#[derive(Default)]
struct Frame {
    lines: Vec<Line>,
    clicks: Vec<Click>,
}

struct Window {
    ctx: egui::Context,
    size: Vec2,
    scale: f32,
    sidebar: f32,
    zoom: f32,
    player: bool,
    time: f64,
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    ctx.all_styles_mut(|s| {
        (s.animation_time, s.interaction.tooltip_delay) = (0.0, f32::MAX);
        // So that egui remembers the buttons' names.
        #[cfg(debug_assertions)]
        (s.debug.show_interactive_widgets = true);
    });
    ctx
}

impl Window {
    /// A window as if just opened: nothing is remembered from the last one.
    fn new(ctx: &egui::Context, size: Vec2, scale: f32, sidebar: f32) -> Window {
        ctx.memory_mut(|m| {
            m.data.clear();
            m.reset_areas();
        });
        kit::sprite::draw_no_pictures(ctx);
        Window {
            ctx: ctx.clone(),
            size,
            scale,
            sidebar,
            zoom: 1.0,
            player: false,
            time: 0.0,
        }
    }

    fn frame(&mut self, events: Vec<Event>, page: &mut impl FnMut(&mut egui::Ui)) -> Frame {
        self.time += 0.5;
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            predicted_dt: 0.5,
            events,
            ..Default::default()
        };
        input
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(self.scale);
        self.ctx.set_zoom_factor(self.zoom);
        let (sidebar, player) = (self.sidebar, self.player);
        let mut frame = Frame::default();
        let mut out = self.ctx.run_ui(input, |ui| {
            egui::Panel::top("sizes-title")
                .exact_size(TITLE_BAR_HEIGHT)
                .frame(egui::Frame::new())
                .show(ui, |_| {});
            egui::Panel::left("sizes-nav")
                .exact_size(sidebar)
                .resizable(false)
                .frame(egui::Frame::new())
                .show(ui, |_| {});
            if player {
                egui::Panel::bottom("sizes-player")
                    .exact_size(PLAYER)
                    .frame(egui::Frame::new())
                    .show(ui, |_| {});
            }
            page(ui);
            frame = read(ui.ctx());
        });
        out.textures_delta.clear();
        frame
    }

    /// Settle, then wheel to the end a screen at a time, looking each time.
    fn check(mut self, page: &mut impl FnMut(&mut egui::Ui)) -> Vec<String> {
        let mut wrong = Vec::new();
        let mut now = Frame::default();
        for _ in 0..3 {
            now = self.frame(Vec::new(), page);
        }
        let middle = pos2((self.sidebar + self.size.x) / 2.0, self.size.y / 2.0);
        for _ in 0..30 {
            self.look(&now, &mut wrong);
            let before = places(&now);
            let wheel = Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, -self.size.y * 0.75),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers: Default::default(),
            };
            self.frame(vec![Event::PointerMoved(middle), wheel], page);
            for _ in 0..3 {
                self.frame(Vec::new(), page);
            }
            now = self.frame(vec![Event::PointerGone], page);
            if places(&now) == before {
                break;
            }
        }
        self.look_below(&now, &mut wrong);
        wrong
    }

    /// The part of the window `layer` may use: the page's, or for a modal the
    /// whole of it under the title bar.
    fn bounds(&self, layer: LayerId) -> Rect {
        let left = if layer == LayerId::background() {
            self.sidebar
        } else {
            0.0
        };
        Rect::from_min_max(pos2(left, TITLE_BAR_HEIGHT), self.size.to_pos2())
    }

    /// Everything but what is out of reach at the bottom.
    fn look(&self, frame: &Frame, wrong: &mut Vec<String>) {
        let sideways = |rect: Rect, clip: Rect, page: Rect| {
            // A letter's box has a pixel of its own around the ink.
            if rect.left() < page.left() - HAIR {
                Some("is past the left edge")
            } else if rect.right() > page.right() + HAIR {
                Some("is past the right edge")
            } else if rect.left() < clip.left() - HAIR || rect.right() > clip.right() + HAIR {
                Some("is cut at the side")
            } else {
                None
            }
        };
        for (i, line) in frame.lines.iter().enumerate() {
            let said = &line.words;
            if let Some(how) = sideways(line.ink, line.clip, self.bounds(line.layer)) {
                wrong.push(format!("{said:?} {how}"));
            }
            if line.size < LEAST_TEXT {
                wrong.push(format!("{said:?} is under {LEAST_TEXT} points"));
            }
            let seen = line.ink.intersect(line.clip);
            for other in frame.lines[i + 1..]
                .iter()
                .filter(|o| o.layer == line.layer && o.words != *said)
            {
                let both = seen.intersect(other.ink.intersect(other.clip));
                if both.width() > HAIR && both.height() > HAIR {
                    wrong.push(format!("{said:?} overlaps {:?}", other.words));
                }
            }
        }
        for (i, click) in frame.clicks.iter().enumerate() {
            let page = self.bounds(click.layer);
            // Across only: scrolling cuts things above and below.
            let across = Rect::from_x_y_ranges(click.seen.x_range(), click.rect.y_range());
            if let Some(how) = sideways(click.rect, across, page) {
                wrong.push(format!("the button at {} {how}", self.named(click, frame)));
            }
            for other in frame.clicks[i + 1..]
                .iter()
                .filter(|o| o.layer == click.layer)
            {
                let both = click.seen.intersect(other.seen);
                let holds = |a: Rect, b: Rect| a.expand(0.5).contains_rect(b);
                if both.width() > HAIR
                    && both.height() > HAIR
                    && !holds(click.seen, other.seen)
                    && !holds(other.seen, click.seen)
                {
                    wrong.push(format!(
                        "the buttons at {} and {} overlap",
                        self.named(click, frame),
                        self.named(other, frame)
                    ));
                }
            }
        }
    }

    /// At the end of the scrolling: nothing may still be cut off by the
    /// window's bottom.
    fn look_below(&self, frame: &Frame, wrong: &mut Vec<String>) {
        // Cut by the window, not by a box of its own that scrolls inside it. A
        // modal may lie over the music player.
        let lost = |rect: Rect, clip: Rect, layer: LayerId| {
            let bottom = self.size.y
                - if self.player && layer == LayerId::background() {
                    PLAYER
                } else {
                    0.0
                };
            rect.bottom() > bottom + 0.5 && clip.bottom() >= bottom - 1.0
        };
        for line in frame.lines.iter().filter(|l| lost(l.ink, l.clip, l.layer)) {
            wrong.push(format!(
                "{:?} is under the bottom of the window",
                line.words
            ));
        }
        for click in frame
            .clicks
            .iter()
            .filter(|c| lost(c.rect, c.seen, c.layer))
        {
            wrong.push(format!(
                "the button at {} is under the bottom of the window",
                self.named(click, frame)
            ));
        }
    }

    /// A button by its name, else the words on it, else what stands nearest.
    fn named(&self, click: &Click, frame: &Frame) -> String {
        if let Some(name) = &click.name {
            return format!("{name:?}");
        }
        let on: Vec<&str> = frame
            .lines
            .iter()
            .filter(|l| l.layer == click.layer && click.rect.contains(l.ink.center()))
            .map(|l| l.words.as_str())
            .collect();
        if !on.is_empty() {
            return format!("{:?}", on.join(" "));
        }
        let near = frame.lines.iter().min_by(|a, b| {
            a.ink
                .distance_sq_to_pos(click.rect.center())
                .total_cmp(&b.ink.distance_sq_to_pos(click.rect.center()))
        });
        near.map_or_else(
            || "(no words)".to_owned(),
            |l| format!("(no words, by {:?})", l.words),
        )
    }
}

/// Where everything is, to see whether a turn of the wheel moved anything.
fn places(frame: &Frame) -> Vec<(i32, i32)> {
    frame
        .lines
        .iter()
        .map(|l| (l.ink.left() as i32, l.ink.top() as i32))
        .chain(
            frame
                .clicks
                .iter()
                .map(|c| (c.rect.left() as i32, c.rect.top() as i32)),
        )
        .collect()
}

/// This pass's text and buttons, layer by layer.
fn read(ctx: &egui::Context) -> Frame {
    let mut layers = vec![LayerId::background()];
    layers.extend(
        ctx.memory(|m| m.layer_ids().collect::<Vec<_>>())
            .into_iter()
            .filter(|l| *l != LayerId::background()),
    );
    let mut frame = Frame::default();
    for layer in layers {
        let shapes: Vec<egui::epaint::ClippedShape> = ctx.graphics(|g| {
            g.get(layer)
                .map(|p| p.all_entries().cloned().collect())
                .unwrap_or_default()
        });
        let first = frame.lines.len();
        for shape in &shapes {
            add(
                &mut frame.lines,
                first,
                layer,
                shape.clip_rect,
                &shape.shape,
            );
        }
        ctx.viewport(|v| {
            for w in v
                .this_pass
                .widgets
                .get_layer(layer)
                .filter(|w| w.sense.senses_click() && w.rect.is_positive())
            {
                let name = v
                    .this_pass
                    .widgets
                    .info(w.id)
                    .and_then(|i| i.label.clone())
                    .filter(|n| !n.is_empty());
                frame.clicks.push(Click {
                    name,
                    rect: w.rect,
                    seen: w.interact_rect,
                    layer,
                });
            }
        });
    }
    frame.lines.retain(|l| !l.covered);
    frame
}

fn add(lines: &mut Vec<Line>, first: usize, layer: LayerId, clip: Rect, shape: &Shape) {
    match shape {
        Shape::Vec(all) => all.iter().for_each(|s| add(lines, first, layer, clip, s)),
        // A solid box hides what was written under it.
        Shape::Rect(r) if r.fill.a() == 255 => {
            let over = r.rect.intersect(clip).expand(0.5);
            lines[first..]
                .iter_mut()
                .filter(|l| over.contains_rect(l.ink))
                .for_each(|l| l.covered = true);
        }
        Shape::Text(text) if text.opacity_factor > 0.0 && !text.galley.text().trim().is_empty() => {
            let words = text.galley.text().to_owned();
            let ink = shape.visual_bounding_rect();
            let size = text
                .galley
                .job
                .sections
                .iter()
                .map(|s| s.format.font_id.size)
                .fold(f32::INFINITY, f32::min);
            // A glow or a shadow draws the same words again, a little off.
            let near = ink.height().max(8.0) * 0.3;
            if !lines[first..]
                .iter()
                .any(|l| l.words == words && l.ink.center().distance(ink.center()) < near)
            {
                lines.push(Line {
                    words,
                    size,
                    ink,
                    clip,
                    layer,
                    covered: false,
                });
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_good_page_passes() {
        fits("a good page", |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("A title");
                    for i in 0..60 {
                        ui.label(format!("Line {i}"));
                    }
                    assert!(!ui.button("The last button").clicked());
                });
            });
        });
    }

    #[test]
    fn a_broken_page_is_caught() {
        let wrong = check(|ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let page = ui.max_rect();
                let painter = ui.painter().clone();
                let write = |at: Pos2, words: &str, size: f32| {
                    painter.text(
                        at,
                        egui::Align2::LEFT_TOP,
                        words,
                        egui::FontId::proportional(size),
                        egui::Color32::WHITE,
                    )
                };
                write(
                    pos2(page.right() - 20.0, page.top()),
                    "off to the right",
                    14.0,
                );
                write(page.center(), "written over", 14.0);
                write(page.center() + vec2(4.0, 3.0), "by another", 14.0);
                write(page.left_top(), "tiny", 7.0);
                ui.put(
                    Rect::from_min_size(pos2(page.left(), page.bottom() + 30.0), vec2(120.0, 30.0)),
                    egui::Button::new("out of reach"),
                );
                ui.put(
                    Rect::from_min_size(page.left_top() + vec2(0.0, 60.0), vec2(120.0, 30.0)),
                    egui::Button::new("one"),
                );
                ui.put(
                    Rect::from_min_size(page.left_top() + vec2(60.0, 75.0), vec2(120.0, 30.0)),
                    egui::Button::new("two"),
                );
            });
        });
        let all = wrong.join("\n");
        for expected in [
            "\"off to the right\" is past the right edge",
            "\"written over\" overlaps \"by another\"",
            "\"tiny\" is under 9 points",
            "the button at \"out of reach\" is under the bottom",
            "the buttons at \"one\" and \"two\" overlap",
        ] {
            assert!(all.contains(expected), "{expected} not in:\n{all}");
        }
    }
}
