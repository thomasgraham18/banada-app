//! Everything to press: the chips at the side, which wake, hop and burn as the
//! arch fills, the keys under the board and the two numbers beside them.

use banada_core::shells::Shells;
use banada_ui::{self as kit, chip_sets::ChipSet, tip::Tip as _};
use eframe::egui::{self, pos2, vec2, Color32, Id, Pos2, Rect, Response, Sense, Shape, Stroke};

use super::{
    board::Board,
    brush::{faded, hex, mono, Brush, BG, BODY, CAP, CORAL, CYAN, LINE, MINT, MUTED, TEXT, VIOLET},
    layout::{Layout, Step, CHIP},
    logic,
};
use crate::shell::games::full_table::{
    chips,
    keys::{Key, Lit},
};

/// A number's steppers: where, its label, its name, what less and more are
/// called, and whether each can.
type Row = (Step, &'static str, &'static str, &'static str, &'static str, [bool; 2]);

/// Where the chips at the side are in their hops. It adds up frame by frame:
/// worked out from the clock, the least change of pace would throw them to
/// another part of the hop, further the longer the page is open.
#[derive(Default)]
struct Dance {
    /// Hops since the page was opened, going round every two.
    beat: f32,
    swell: f32,
    /// How awake each chip is: a chip that can be paid again wakes, not jumps.
    awake: [f32; 5],
}

#[derive(Default)]
pub struct Rack {
    pub heat: [f32; 5],
    dance: Dance,
    /// How far each is off its place (units) and tilted (radians).
    pub lift: [(f32, f32); 5],
    pub arcs: Vec<(f64, [Pos2; 8])>,
    /// What is being typed: at once, and the floor.
    many: Option<String>,
    floor: Option<String>,
    wheeled: f64,
    /// The pointer is holding Drop.
    pointed: bool,
}

/// What was pressed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Pick(usize),
    /// Drop went down, and came up.
    Down,
    Up,
    Line,
    Auto,
    Many(u64),
    Floor(Shells),
    /// The wheel over something: up or down.
    NudgeMany(bool),
    NudgeChip(bool),
    NudgeFloor(bool),
}

/// Something to press at `rect` with its accessible name.
fn press(ui: &egui::Ui, id: &str, rect: Rect, name: &str, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, Id::unique(("plinko", id)), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// How large Dropped, Best and Tonight are written, and the name under a
/// large one.
pub fn stat_size(lay: &Layout) -> f32 {
    if lay.wide { 34.0 } else { 26.0 }
}
pub const STAT_NAME: f32 = 17.0;

impl Rack {
    /// The chips at the side wake up as the room darkens, the one being
    /// dropped first.
    pub fn wake(&mut self, board: &mut Board, lay: &Layout, picked: usize, off: [bool; 5], wild: f32, dt: f32) {
        use std::f32::consts::{PI, TAU};
        let at = lay.chips();
        // The pace picks up most in the last blocks.
        self.dance.beat = (self.dance.beat + dt * (1.5 + wild * wild * 1.6)) % 2.0;
        self.dance.swell = (self.dance.swell + dt * 2.2) % TAU;
        for i in 0..5 {
            let mine = i == picked;
            let want = match () {
                _ if off[i] => 0.0,
                _ if mine => (wild - 0.12).max(0.0) * 3.75,
                _ => (wild - 0.38 - (i as f32 - picked as f32).abs() * 0.05).max(0.0) * 3.6,
            };
            self.heat[i] += (want - self.heat[i]) * (1.0 - (-dt * 2.2).exp());
            self.dance.awake[i] += (if off[i] { 0.0 } else { wild } - self.dance.awake[i]) * (1.0 - (-dt * 5.0).exp());
            let v = self.dance.awake[i];
            // First a slow swell down the row, then hops, one after another.
            let beat = self.dance.beat - i as f32 * 0.16;
            let hop = (beat * TAU).sin().max(0.0).powi(2) * 13.0 * ((v - 0.3).max(0.0) / 0.7).powf(1.4);
            let sway = (self.dance.swell - i as f32 * 0.7).sin() * 3.0 * (v * 2.5).min(1.0);
            let tilt = (beat * PI).sin() * 9.0 * (v - 0.45).max(0.0);
            self.lift[i] = (sway - hop, tilt.to_radians());
            let h = self.heat[i];
            if h > 0.8 && board.rand.roll() < dt * h * 5.0 {
                let x = at[i].x + (board.rand.roll() - 0.5) * 70.0;
                let (vx, vy) = ((board.rand.roll() - 0.5) * 40.0, -60.0 - board.rand.roll() * 110.0);
                board.ember(x, at[i].y - 30.0, vx, vy, -30.0, h);
            }
        }
        // Near the top, a spark jumps from one chip to the next now and then.
        if wild > 0.62 && board.rand.roll() < dt * 2.6 * wild {
            let i = ((board.rand.roll() * 4.0) as usize).min(3);
            let (a, b) = (at[i], at[i + 1]);
            if !off[i] && !off[i + 1] {
                let line = std::array::from_fn(|k| {
                    let q = k as f32 / 7.0;
                    let side: f32 = if board.rand.roll() < 0.5 { -46.0 } else { 46.0 };
                    let jag = |r: f32| if k % 7 != 0 { (r - 0.5) * 18.0 } else { 0.0 };
                    let x = a.x + (b.x - a.x) * q + (q * std::f32::consts::PI).sin() * side * 0.9 + jag(board.rand.roll());
                    let y = a.y + (b.y - a.y) * q + jag(board.rand.roll()) * 14.0 / 18.0;
                    pos2(x, y)
                });
                self.arcs.push((board.time, line));
            }
        }
        self.arcs.retain(|a| board.time - a.0 < 0.3);
    }

    /// The page is left: cold and still.
    pub fn rest(&mut self) {
        (self.arcs, self.heat, self.dance) = (Vec::new(), [0.0; 5], Dance::default());
    }

    /// The five chips, as at Igloo 21.
    #[allow(clippy::too_many_arguments)]
    pub fn chips(&self, ui: &egui::Ui, brush: &Brush, set: Option<ChipSet>, amounts: [Shells; 5], picked: usize, off: [bool; 5], acts: &mut Vec<Act>) {
        let lay = &brush.lay;
        for (i, at) in lay.chips().into_iter().enumerate() {
            let rect = brush.rect(at.x - CHIP / 2.0, at.y - CHIP / 2.0, CHIP, CHIP);
            let name = format!("{} shells", logic::commas(amounts[i]));
            let response = press(ui, &format!("chip-{i}"), rect, &name, !off[i]);
            if response.clicked() {
                acts.push(Act::Pick(i));
            }
            self.wheel(ui, &response, acts, Act::NudgeChip);
            let held = !off[i] && response.is_pointer_button_down_on();
            let over = !off[i] && response.hovered();
            let grow = if held { 0.95 } else { 1.0 };
            let (dy, tilt) = self.lift[i];
            let up = brush.len(if over && !held { 3.0 } else { 0.0 } - dy);
            let c = rect.center();
            let painter = brush.painter.clone();
            let mut faint = painter.clone();
            faint.multiply_opacity(if off[i] { 0.3 } else { 1.0 });
            let mut shapes = Vec::new();
            if i == picked {
                let middle = c - vec2(0.0, up);
                let r = brush.len(46.0) * grow;
                for (wide, a) in [(13.0, 0.10), (8.0, 0.2)] {
                    shapes.push(Shape::circle_stroke(middle, r, Stroke::new(brush.len(wide), faded(CYAN, a))));
                }
                shapes.push(Shape::circle_stroke(middle, r, Stroke::new(brush.len(3.0), hex(CYAN))));
                faint.extend(std::mem::take(&mut shapes));
            }
            let d = rect.width() * grow * 100.0 / 97.2;
            let mut face = Shape::Vec(chips::face(&faint, set, c, d, i, &amounts[i].short()));
            super::brush::hopped(&mut face, c, tilt, up);
            faint.add(face);
        }
    }

    /// The wheel over `response` turns into nudges, one a notch.
    fn wheel(&self, ui: &egui::Ui, response: &Response, acts: &mut Vec<Act>, act: fn(bool) -> Act) {
        // Also over the number and the keys that lie on it.
        if !ui.rect_contains_pointer(response.rect) {
            return;
        }
        let turned = ui.input(|i| i.events.iter().find_map(|e| match e {
            egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => Some(delta.y > 0.0),
            _ => None,
        }));
        if let Some(up) = turned {
            acts.push(act(up));
        }
    }

    /// Turns come too fast from some wheels and pads: one in 90 ms counts.
    pub fn counts(&mut self, now: f64) -> bool {
        let counts = now - self.wheeled >= 0.09;
        if counts {
            self.wheeled = now;
        }
        counts
    }

    /// A key of the keyboard with its letter in the corner.
    #[allow(clippy::too_many_arguments)]
    fn key(&self, ui: &egui::Ui, brush: &Brush, rect: Rect, grown: f32, letter: &str, words: &str, color: u32, on: bool, acts: &mut Vec<Act>, act: Act) {
        let u = brush.lay.u * grown;
        let response = press(ui, letter, rect, words, true);
        if response.clicked() {
            acts.push(act);
        }
        if act == Act::Line {
            self.wheel(ui, &response, acts, Act::NudgeMany);
        }
        let fill = if on { [hex(0x17_3054); 2] } else { [CAP, hex(0x14_2150)] };
        let key = Key { rect, round: 13.0 * u, depth: 5.0 * u, edge: 2.0 * u, color: hex(color), lit: Lit::None, enabled: true, dead: None, fill };
        let cap = key.paint(ui, u, &response, Id::unique(("plinko-key", letter)));
        let ink = if on { Color32::WHITE } else { hex(color) };
        let size = super::brush::font_size(&brush.lay, 15.0 * grown);
        let galley = brush.painter.layout_job(kit::spaced_job(&logic::capitals(words), mono(size), ink, 0.07));
        brush.painter.galley(cap.center() - galley.size() / 2.0, galley, ink);
        // On the key's corner, a little outside it.
        self.letter(brush, cap.min + vec2(7.0, 1.0) * u, letter, ink, u);
    }

    /// Its letter in a little box with its middle at `at`.
    fn letter(&self, brush: &Brush, at: Pos2, letter: &str, ink: Color32, u: f32) {
        // Too small a window to read it in: the key still works.
        if 10.0 * u < 6.0 {
            return;
        }
        let galley = brush.painter.layout_no_wrap(letter.to_owned(), mono((10.0 * u).max(9.2)), ink);
        let size = vec2((galley.size().x + 8.0 * u).max(18.0 * u), 18.0 * u);
        let rect = Rect::from_center_size(at, size);
        brush.painter.rect(rect, 5.0 * u, BG, Stroke::new((1.4 * u).max(1.0), ink), egui::StrokeKind::Inside);
        brush.painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
    }

    /// The row of keys: the line, Drop and Auto.
    #[allow(clippy::too_many_arguments)]
    pub fn keys(&mut self, ui: &egui::Ui, brush: &Brush, keys: &super::layout::Keys, line: &str, auto: &str, on: bool, stop: bool, down: bool, acts: &mut Vec<Act>) {
        let lay = &brush.lay;
        let u = lay.u * keys.grown;
        self.key(ui, brush, lay.rect(keys.line), keys.grown, "T", line, VIOLET, false, acts, Act::Line);
        self.key(ui, brush, lay.rect(keys.auto), keys.grown, "A", auto, if stop { CORAL } else { CYAN }, on, acts, Act::Auto);

        // The one main button: filled coral, and it sinks when held.
        let rect = lay.rect(keys.drop);
        let response = press(ui, "drop", rect, "Drop", true);
        // egui stops counting a press as held once it's too long for a click, so
        // from there the button itself says whether it's still down.
        let (went, stays) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        let pointer = response.is_pointer_button_down_on() || self.pointed && stays;
        if pointer && !self.pointed && went {
            self.pointed = true;
            acts.push(Act::Down);
        } else if !pointer && self.pointed {
            self.pointed = false;
            acts.push(Act::Up);
        } else if !pointer && response.clicked() {
            // Pressed by a screen reader, or Enter: one chip.
            acts.extend([Act::Down, Act::Up]);
        }
        let sunk = if pointer || down { 6.0 * u } else { 0.0 };
        let cap = rect.translate(vec2(0.0, sunk));
        let round = 15.0 * u;
        if sunk == 0.0 {
            let glow = egui::epaint::Shadow { offset: [0, 0], blur: (26.0 * u).min(255.0) as u8, spread: 0, color: Color32::from_rgba_unmultiplied(0xff, 0x6a, 0x5c, 0x80) };
            brush.add(glow.as_shape(cap, round));
            brush.painter.rect_filled(rect.translate(vec2(0.0, 6.0 * u)), round, hex(0xa9_4d4d));
        }
        brush.painter.rect_filled(cap, round, if response.hovered() { hex(0xff_968a) } else { hex(CORAL) });
        let size = super::brush::font_size(lay, 27.0 * keys.grown);
        let galley = brush.painter.layout_job(kit::spaced_job("DROP", mono(size), BG, 0.08));
        let small = brush.painter.layout_no_wrap("SPACE".into(), mono((10.0 * u).max(9.2)), BG);
        let chip = vec2(small.size().x + 8.0 * u, 15.0 * u);
        let wide = galley.size().x + 14.0 * u + chip.x;
        let left = cap.center().x - wide / 2.0;
        brush.painter.galley(pos2(left, cap.center().y - galley.size().y / 2.0), galley.clone(), BG);
        let tag = Rect::from_min_size(pos2(left + galley.size().x + 14.0 * u, cap.center().y - chip.y / 2.0), chip);
        brush.painter.rect_stroke(tag, 4.0 * u, Stroke::new(1.0, BG.gamma_multiply(0.75)), egui::StrokeKind::Inside);
        brush.painter.galley(tag.center() - small.size() / 2.0, small, BG);
    }

    /// The two numbers, each typed or stepped.
    #[allow(clippy::too_many_arguments)]
    pub fn steps(&mut self, ui: &mut egui::Ui, brush: &Brush, keys: &super::layout::Keys, many: u64, floor: Shells, can: [bool; 4], acts: &mut Vec<Act>) {
        let many_words = logic::field_words(Shells::from(many));
        let floor_words = logic::floor_words(floor);
        let exact = if floor.is_zero() { String::new() } else { floor.to_string() };
        let tip = "Scroll, or use the up and down arrows.";
        let rows: [Row; 2] = [
            (keys.many, "At once", "Chips at once", "Fewer", "More", [can[0], can[1]]),
            (keys.floor, "Floor", "Floor", "Lower", "Higher", [can[2], can[3]]),
        ];
        for (i, (step, label, name, less, more, can)) in rows.into_iter().enumerate() {
            let lay = brush.lay;
            let nudge: fn(bool) -> Act = if i == 0 { Act::NudgeMany } else { Act::NudgeFloor };
            // What the field can't show in full, the tooltip does.
            let (about, amount, shown) = if i == 0 { (tip, Shells::from(many), &many_words) } else { ("Auto never takes you below this.", floor, &floor_words) };
            let whole = logic::commas(amount);
            let about = if amount.is_zero() || *shown == whole { about.to_owned() } else { format!("{whole}. {about}") };
            let all = press(ui, name, lay.rect(step.all()), "", false);
            for (rect, sign, name, can, up) in [(step.less, "\u{2212}", less, can[0], false), (step.more, "+", more, can[1], true)] {
                let rect = lay.rect(rect);
                let response = press(ui, name, rect, name, can);
                if response.clicked() {
                    acts.push(nudge(up));
                }
                let edge = if can && response.hovered() { hex(CYAN) } else { hex(LINE) };
                let alpha = if can { 1.0 } else { 0.3 };
                let k = lay.u * keys.grown;
                brush.painter.rect_stroke(rect, 9.0 * k, Stroke::new(1.0, edge.gamma_multiply(alpha)), egui::StrokeKind::Inside);
                brush.painter.text(rect.center(), egui::Align2::CENTER_CENTER, sign, mono((19.0 * k).max(9.2)), hex(BODY).gamma_multiply(alpha));
                response.tip(&about);
            }
            self.wheel(ui, &all, acts, nudge);
            all.tip(&about);
            let size = super::brush::font_size(&lay, 15.0 * keys.grown);
            let words = brush.painter.layout_job(kit::spaced_job(&label.to_uppercase(), mono(size), hex(CYAN), 0.12));
            brush.painter.galley(lay.rect(step.label).center() - words.size() / 2.0, words, hex(CYAN));

            let rect = lay.rect(step.value);
            let id = Id::unique(("plinko-field", i));
            let editing = ui.memory(|m| m.has_focus(id));
            let held = if i == 0 { &mut self.many } else { &mut self.floor };
            let mut text = match held {
                // Also in the frame that takes the focus away: it's read below.
                Some(text) => text.clone(),
                _ if i == 0 => many_words.clone(),
                _ => floor_words.clone(),
            };
            let size = super::brush::font_size(&lay, 18.0 * keys.grown);
            // A long floor is written smaller, never cut.
            let needs = brush.painter.layout_no_wrap(text.clone(), mono(size), Color32::WHITE).size().x;
            let size = (size * ((rect.width() - 2.0) / needs.max(1.0)).min(1.0)).max(7.0);
            let edit = egui::TextEdit::singleline(&mut text)
                .id(id)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .font(mono(size))
                .text_color(hex(0xff_f3e0))
                .align(egui::Align2::CENTER_CENTER)
                .char_limit(if i == 0 { 21 } else { 100 })
                .desired_width(rect.width());
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("plinko-step", i)).max_rect(rect));
            let response = child.put(rect, edit);
            response.widget_info(|| egui::WidgetInfo::text_edit(true, &text, &text, name));
            // The field lies over the box that has the tip.
            let response = if editing { response } else { response.tip(&about) };
            let line = if response.hovered() || response.has_focus() { hex(CYAN) } else { hex(LINE) };
            let mut x = rect.left();
            while x < rect.right() {
                brush.add(Shape::line_segment([pos2(x, rect.bottom()), pos2((x + 5.0).min(rect.right()), rect.bottom())], Stroke::new(brush.len(1.5), line)));
                x += 8.0;
            }
            if response.gained_focus() {
                // As the page: the plain digits, ready to be typed over.
                text = if i == 0 { many.to_string() } else { exact.clone() };
                if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                    let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()));
                    state.cursor.set_char_range(Some(all));
                    state.store(ui.ctx(), id);
                }
            }
            if response.lost_focus() {
                // Escape puts the old one back. Only what was typed counts: the
                // short words of a large number aren't all of it.
                if held.is_some() && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    let typed = logic::typed(&text);
                    match (i, typed) {
                        (0, Some(n)) => acts.push(Act::Many(u64::try_from(n).unwrap_or(u64::MAX))),
                        (_, Some(n)) if i == 1 => acts.push(Act::Floor(n)),
                        _ if i == 1 && (text.trim().is_empty() || text.trim().eq_ignore_ascii_case("none")) => acts.push(Act::Floor(Shells::ZERO)),
                        _ => {}
                    }
                }
                *held = None;
            } else {
                *held = response.has_focus().then_some(text);
            }
        }
    }

    /// Dropped, Best and Tonight.
    #[allow(clippy::too_many_arguments)]
    pub fn stats(&self, ui: &egui::Ui, brush: &Brush, dropped: u64, best: Shells, won: Shells, lost: Shells, alpha: f32) {
        let lay = &brush.lay;
        let big = stat_size(lay);
        let (net, ink) = match won.cmp(&lost) {
            std::cmp::Ordering::Greater => (format!("+{}", won.saturating_sub(lost).words()), MINT),
            std::cmp::Ordering::Less => (format!("\u{2212}{}", lost.saturating_sub(won).words()), CORAL),
            std::cmp::Ordering::Equal => ("0".to_owned(), 0xfff3e0),
        };
        let all = [("Dropped", Shells::from(dropped).words(), 0xfff3e0), ("Best", best.words(), 0xfff3e0), ("Tonight", net, ink)];
        for (rect, (name, value, ink)) in lay.stats().into_iter().zip(all) {
            let label = brush.painter.layout_job(kit::spaced_job(&name.to_uppercase(), mono(brush.font(15.0)), faded(MUTED, alpha), 0.12));
            let top = brush.at(rect.center().x, rect.top());
            let under = top.y + brush.len(19.5 + 7.0);
            brush.painter.galley(top - vec2(label.size().x / 2.0, 0.0), label, faded(MUTED, alpha));
            let mut place = Rect::from_min_size(pos2(top.x, under), vec2(0.0, 0.0));
            for (part, size) in value.split(' ').zip([big, STAT_NAME]) {
                let part = brush.painter.layout_no_wrap(part.to_owned(), mono(brush.font(size)), faded(ink, alpha));
                let at = pos2(top.x - part.size().x / 2.0, place.bottom());
                place = place.union(Rect::from_min_size(at, part.size()));
                brush.painter.galley(at, part, faded(ink, alpha));
            }
            crate::shell::games::tabletop::named(ui, place, &format!("{name}: {value}"));
        }
    }

    /// What Mr. Walrus says, beside him. `alpha`: 0 to 1, as it comes and goes.
    pub fn says(&self, ui: &egui::Ui, brush: &Brush, words: &str, alpha: f32) {
        if alpha <= 0.0 {
            return;
        }
        let lay = &brush.lay;
        let size = brush.font(kit::walrus::units(words, 17.0));
        let galley = brush.painter.layout_no_wrap(words.to_owned(), kit::walrus::font(size), kit::walrus::ink().gamma_multiply(alpha));
        let at = brush.at(lay.cx + 178.0, lay.top - 130.0);
        let rect = Rect::from_min_size(at, galley.size() + vec2(brush.len(30.0), brush.len(16.0)));
        brush.painter.rect_filled(rect, brush.len(12.0), faded(0x070b1f, 0.9 * alpha));
        brush.painter.rect_stroke(rect, brush.len(12.0), Stroke::new(1.0, faded(LINE, alpha)), egui::StrokeKind::Inside);
        brush.painter.galley(rect.center() - galley.size() / 2.0, galley, hex(TEXT).gamma_multiply(alpha));
        crate::shell::games::tabletop::named(ui, rect, words);
    }

    /// The arch tells what it is for.
    pub fn arch_tip(&self, ui: &egui::Ui, brush: &Brush) {
        let rect = brush.lay.rect(brush.lay.arch());
        let response = ui.interact(rect, Id::unique("plinko-arch"), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Mr. Walrus's arch"));
        response.tip("Every drop fills it. When it is full, it pours 90 free chips.");
    }
}

/// The rules card, under "Rules". True: a click beside it, so it closes.
pub fn rules(ui: &mut egui::Ui, lay: &Layout) -> bool {
    let page = Rect::from_min_size(lay.origin, vec2(lay.w, lay.h) * lay.u);
    let beside = ui.interact(page, Id::unique("plinko-rules-behind"), Sense::click());
    ui.painter().rect_filled(page, 0, Color32::from_rgba_unmultiplied(7, 11, 31, 128));
    let size = super::brush::font_size(lay, 17.0).max(11.0);
    let pays = "100\u{d7}  10\u{d7}  4\u{d7}  2\u{d7}  1\u{d7}  0.4\u{d7}  0.2\u{d7}  0.4\u{d7}  1\u{d7}  2\u{d7}  4\u{d7}  10\u{d7}  100\u{d7}";
    let lines = [
        ("Twelve rows", "An even chance left or right at each."),
        ("The slots", pays),
        ("The arch", "300 drops fill Mr. Walrus's arch, then 90 free chips share a tenth of everything dropped."),
        ("Paid back", "One drop pays back 89.3% on average, 98.2% with the arch."),
        ("Keys", "Space drops a chip, held down it keeps dropping. T drops them in a line, A is Auto and stops it."),
        ("", "1 to 5 pick the chip, left and right change it too, up and down change how many. Escape closes a card."),
    ];
    let wide = lay.len(640.0).max(440.0).min(page.width() - 24.0);
    let top = page.top() + lay.len(96.0).max(64.0);
    let left = (page.right() - lay.len(300.0) - wide).max(page.left() + 12.0);
    let room = Rect::from_min_max(pos2(left, top), pos2(left + wide, page.bottom() - 12.0));
    let mut over = ui.new_child(egui::UiBuilder::new().id_salt("plinko-rules").max_rect(room));
    let shown = egui::Frame::new().fill(BG).stroke(Stroke::new(2.0, hex(CYAN))).corner_radius(14).inner_margin(egui::Margin::symmetric(22, 18)).show(&mut over, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.label(egui::RichText::new("Plinko").font(kit::script(size * 2.0)).color(kit::pal::warm_white()));
        for (name, what) in lines {
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(size * 7.5, size * 1.3), Sense::hover());
                ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, name, kit::text_strong(size), hex(CYAN));
                ui.add(egui::Label::new(egui::RichText::new(what).font(kit::text(size)).color(hex(TEXT))).wrap());
            });
        }
    });
    let card = shown.response.rect;
    over.painter().hline(card.left() + 10.0..=card.right() - 10.0, card.bottom() - 2.5, Stroke::new(3.0, hex(CYAN)));
    let on_card = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| card.contains(p));
    beside.clicked() && !on_card
}
