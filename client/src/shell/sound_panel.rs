//! The volume of all of Banada: the small neon panel that drops out of a
//! table's "Sound" key, and the same bar lying down in Settings. Thomas's own
//! design (approved/sound-panel): a neck, then a square with round corners, one
//! line of light round the key and the panel.
//!
//! A page only tells where its key is (`key`) and that it was pressed
//! (`pressed`); the shell draws the panel over whatever page that was.

use banada_ui::{self as kit, mono_bold, text};
use eframe::egui::{
    self, pos2, vec2, Align2, Area, Color32, CornerRadius, CursorIcon, EventFilter, Id, Key, Mesh, Modifiers, Order, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

use crate::services::{
    place_sounds,
    settings::{Settings, SettingsStore, VOLUME_STOPS},
};

/// What the key says, everywhere.
pub(super) const KEY: &str = "Sound";

/// The square, and what it is without the room's line.
const WIDE: f32 = 160.0;
const HIGH: f32 = 184.0;
const HIGH_ALONE: f32 = 152.0;
/// The neck: how far down it goes, and half its width.
const NECK: f32 = 13.0;
const HALF_NECK: f32 = 15.0;
const ROUND: f32 = 18.0;
/// In a window narrower than this it is a little smaller and hangs further to
/// the right, clear of the last hand of four and of poker's fifth card.
const NARROW: f32 = 1100.0;
const ASIDE: f32 = 40.0;
/// How long it takes to open and to shut.
const OPENS: f32 = 0.3;
const SHUTS: f32 = 0.19;
/// The bar, standing here and lying in Settings, and the mute key.
const BAR: Vec2 = vec2(54.0, 124.0);
const BAR_FLAT: f32 = 44.0;
pub(super) const MUTE: f32 = 44.0;

/// The key's place, in which frame it was drawn there, and whether the panel
/// is open.
#[derive(Clone, Copy, Default)]
struct Kept {
    key: Option<(Rect, u64)>,
    open: bool,
    /// Where the panel is, while there is any of it.
    panel: Option<Rect>,
}

fn id() -> Id {
    Id::unique("sound-panel")
}

fn kept(ctx: &egui::Context) -> Kept {
    ctx.data(|d| d.get_temp(id())).unwrap_or_default()
}

fn keep(ctx: &egui::Context, change: impl FnOnce(&mut Kept)) {
    ctx.data_mut(|d| change(d.get_temp_mut_or_default::<Kept>(id())));
}

/// A page has drawn its "Sound" key at `rect`.
pub(super) fn key(ctx: &egui::Context, rect: Rect) {
    let frame = ctx.cumulative_frame_nr();
    keep(ctx, |k| k.key = Some((rect, frame)));
}

/// It was pressed: the panel opens, or shuts.
pub(super) fn pressed(ctx: &egui::Context) {
    keep(ctx, |k| k.open = !k.open);
    ctx.request_repaint();
}

/// Is `rect` under the panel? A bubble that would only stick out from behind
/// it is not drawn.
pub(super) fn covers(ctx: &egui::Context, rect: Rect) -> bool {
    kept(ctx).panel.is_some_and(|panel| panel.expand(6.0).intersects(rect))
}

/// Before the page is drawn: Escape shuts the panel, and nothing else hears it.
pub(super) fn before(ctx: &egui::Context) {
    if kept(ctx).open && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        keep(ctx, |k| k.open = false);
    }
}

/// After the page: the panel over it, while it is open. `moves`: animations.
pub(super) fn show(ctx: &egui::Context, settings: &mut SettingsStore, moves: bool) {
    let now = kept(ctx);
    let Some((key, _)) = now.key.filter(|k| k.1 == ctx.cumulative_frame_nr()) else {
        // The page with the key is gone, and the panel with it.
        if now.open || now.panel.is_some() {
            keep(ctx, |k| *k = Kept::default());
        }
        ctx.animate_bool_with_time(id(), false, 0.0);
        return;
    };
    let time = if !moves { 0.0 } else if now.open { OPENS } else { SHUTS };
    let t = ctx.animate_bool_with_time(id(), now.open, time);
    if t <= 0.0 {
        if now.panel.is_some() {
            keep(ctx, |k| k.panel = None);
        }
        return;
    }
    // The key grows on a large screen, and what hangs from it as well.
    let page = ctx.content_rect();
    let narrow = page.width() < NARROW;
    let by = if narrow { 0.9 } else { (key.height() / 32.0).clamp(1.0, 1.6) };
    let room = place_sounds::has_room();
    let whole = vec2(WIDE, if room { HIGH } else { HIGH_ALONE }) * by;
    let aside = if narrow { ASIDE * by } else { 0.0 };
    let middle = (key.center().x + aside).clamp(page.left() + whole.x / 2.0 + 6.0, (page.right() - whole.x / 2.0 - 6.0).max(page.left() + whole.x / 2.0 + 6.0));
    let panel = Rect::from_min_size(pos2(middle - whole.x / 2.0, key.bottom() + NECK * by), whole);
    keep(ctx, |k| k.panel = Some(panel));

    Area::new(id()).order(Order::Foreground).fixed_pos(panel.min).constrain(false).show(ctx, |ui| {
        ui.set_clip_rect(page);
        // Nothing under it is pressed through it.
        ui.allocate_rect(panel, Sense::click_and_drag());
        outline(ui.painter(), key, panel, by, t);
        let shown = ((t - 0.7) / 0.3).clamp(0.0, 1.0);
        if shown > 0.0 {
            ui.set_opacity(shown);
            inside(ui, panel, by, settings, room);
        }
    });

    // A press anywhere else shuts it. (The key does so itself.)
    let away = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
    if away.is_some_and(|at| now.open && !panel.contains(at) && !key.contains(at)) {
        keep(ctx, |k| k.open = false);
        ctx.request_repaint();
    }
}

/// A quarter turn from `a` to `b` round the corner `c`, without its ends.
fn bend(points: &mut Vec<Pos2>, a: Pos2, c: Pos2, b: Pos2) {
    points.extend((0..=8).map(|i| {
        let t = i as f32 / 8.0;
        a + (c - a) * 2.0 * t * (1.0 - t) + (b - a) * t * t
    }));
}

/// The key, the neck and the square as one shape with one line of light round
/// it. `t`: 0 is shut, 1 is open; the neck comes first, then the square.
fn outline(painter: &Painter, key: Rect, panel: Rect, by: f32, t: f32) {
    let key = key.shrink(0.75);
    let (cx, foot) = (key.center().x, key.bottom());
    let neck = (panel.top() - foot) * (t / 0.25).min(1.0);
    let grown = 1.0 - (1.0 - ((t - 0.2) / 0.8).clamp(0.0, 1.0)).powi(3);
    let half = HALF_NECK * by;
    let top = foot + neck;
    // The square grows out of the end of the neck.
    let square = Rect::from_min_max(
        pos2(egui::lerp(cx - half..=panel.left(), grown), top),
        pos2(egui::lerp(cx + half..=panel.right(), grown), top + panel.height() * grown),
    );
    let side = (cx - half - square.left()).min(square.right() - cx - half).max(0.0);
    let round = (ROUND * by).min(square.height() / 2.0).min(side);
    let fillet = (5.0 * by).min(neck / 2.0).min(side - round);
    let corner = (9.0 * by).min(key.height() / 2.0);

    let mut line = Vec::new();
    let (l, r, a, b) = (key.left(), key.right(), key.top(), key.bottom());
    bend(&mut line, pos2(l, a + corner), pos2(l, a), pos2(l + corner, a));
    bend(&mut line, pos2(r - corner, a), pos2(r, a), pos2(r, a + corner));
    bend(&mut line, pos2(r, b - corner), pos2(r, b), pos2(r - corner, b));
    line.push(pos2(cx + half, b));
    line.push(pos2(cx + half, top - fillet));
    if square.height() > 1.0 {
        let (l, r, a, b) = (square.left(), square.right(), square.top(), square.bottom());
        bend(&mut line, pos2(cx + half, a - fillet), pos2(cx + half, a), pos2(cx + half + fillet, a));
        bend(&mut line, pos2(r - round, a), pos2(r, a), pos2(r, a + round));
        bend(&mut line, pos2(r, b - round), pos2(r, b), pos2(r - round, b));
        bend(&mut line, pos2(l + round, b), pos2(l, b), pos2(l, b - round));
        bend(&mut line, pos2(l, a + round), pos2(l, a), pos2(l + round, a));
        bend(&mut line, pos2(cx - half - fillet, a), pos2(cx - half, a), pos2(cx - half, a - fillet));
    } else {
        line.push(pos2(cx - half, top));
    }
    line.push(pos2(cx - half, b));
    bend(&mut line, pos2(l + corner, b), pos2(l, b), pos2(l, b - corner));
    line.dedup_by(|a, b| a.distance(*b) < 0.05);

    // The key keeps its own words; the neck and the square are filled.
    let ground = ground();
    painter.rect_filled(square, round, ground);
    let mut neck = Mesh::default();
    for (i, y) in [b - 1.5, top - fillet, top - fillet * 0.45, top + 1.0].into_iter().enumerate() {
        let wide = half + [0.0, 0.0, fillet * 0.2, fillet][i];
        neck.colored_vertex(pos2(cx - wide, y), ground);
        neck.colored_vertex(pos2(cx + wide, y), ground);
        if i > 0 {
            let n = 2 * i as u32;
            neck.add_triangle(n - 2, n - 1, n);
            neck.add_triangle(n - 1, n, n + 1);
        }
    }
    painter.add(Shape::mesh(neck));
    kit::paint::neon_closed(painter, line, 2.0, kit::pal::cyan());
}

/// Darker than the felt, and nothing shows through.
fn ground() -> Color32 {
    Color32::from_rgb(0x0b, 0x11, 0x2b)
}

/// The bar, how full it is, mute, and the room's own switch.
fn inside(ui: &mut Ui, panel: Rect, by: f32, settings: &mut SettingsStore, room: bool) {
    let mut now = Control::of(settings.get());
    let gap = 14.0 * by;
    let bar = BAR * by;
    let left = panel.center().x - (bar.x + gap + MUTE * by) / 2.0;
    let bar = Rect::from_min_size(pos2(left, panel.top() + 14.0 * by), bar);
    now.bar(ui, bar, by, true);
    let side = bar.right() + gap + MUTE * by / 2.0;
    now.percent(ui, pos2(side, bar.top() + 21.0 * by), Align2::CENTER_CENTER, 19.0 * by);
    now.mute(ui, Rect::from_center_size(pos2(side, bar.bottom() - (MUTE / 2.0 + 2.0) * by), Vec2::splat(MUTE * by)), by);
    now.save(settings);
    let heard = !settings.get().skip_room_sound && !settings.get().mute_fire;
    if room && room_switch(ui, Rect::from_center_size(pos2(panel.center().x, panel.bottom() - 23.0 * by), vec2(WIDE - 24.0, 28.0) * by), by, heard) {
        // Asked for here it is heard, also where fire and wind were muted.
        settings.update(|s| {
            s.skip_room_sound = heard;
            s.mute_fire &= heard;
        });
        ui.ctx().request_repaint();
    }
}

/// The same bar in Settings, lying down as long as there is room for it, with
/// mute and the number after it.
pub(super) fn lying(ui: &mut Ui, by: f32, settings: &mut SettingsStore) {
    let mut now = Control::of(settings.get());
    let after = (18.0 + MUTE + 18.0 + 52.0) * by;
    let wide = (ui.available_width() - after).max(80.0);
    let (rect, _) = ui.allocate_exact_size(vec2(wide + after, BAR_FLAT * by), Sense::hover());
    let bar = Rect::from_min_size(rect.min, vec2(wide, rect.height()));
    now.bar(ui, bar, by, false);
    let mute = Rect::from_min_size(pos2(bar.right() + 18.0 * by, rect.top()), Vec2::splat(MUTE * by));
    now.mute(ui, mute, by);
    now.percent(ui, pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, 19.0 * by);
    now.save(settings);
}

/// The volume while its pieces are drawn and pressed.
struct Control {
    stop: usize,
    muted: bool,
    /// Moved to another stop, or mute was pressed.
    moved: bool,
    turned: bool,
}

impl Control {
    fn of(s: &Settings) -> Control {
        Control { stop: s.volume_stop(), muted: s.app_muted, moved: false, turned: false }
    }

    fn save(self, settings: &mut SettingsStore) {
        if self.moved {
            settings.update(|s| s.set_volume_stop(self.stop));
        } else if self.turned {
            settings.update(|s| s.app_muted = !s.app_muted);
        }
    }

    fn share(&self) -> f32 {
        self.stop as f32 / (VOLUME_STOPS - 1) as f32
    }

    fn percent(&self, ui: &Ui, at: Pos2, align: Align2, size: f32) {
        let color = if self.muted { kit::pal::muted() } else { kit::pal::text() };
        ui.painter().text(at, align, format!("{:.0}%", self.share() * 100.0), mono_bold(size), color);
    }

    /// The thick bar that fills: pressed, dragged, wheeled, or moved with the
    /// arrow keys once it has the focus.
    fn bar(&mut self, ui: &mut Ui, rect: Rect, by: f32, upright: bool) {
        let mut response = ui.interact(rect, ui.scope_id().with("volume"), Sense::click_and_drag());
        let last = VOLUME_STOPS - 1;
        let was = self.stop;
        let held = response.is_pointer_button_down_on() || response.clicked();
        if let (true, Some(p)) = (held, response.interact_pointer_pos()) {
            let along = if upright { (rect.bottom() - p.y) / rect.height() } else { (p.x - rect.left()) / rect.width() };
            self.stop = (along.clamp(0.0, 1.0) * last as f32).round() as usize;
        }
        // A press on it is meant to be heard, also where it already stood.
        self.moved |= held && self.muted;
        if response.hovered() {
            let turned = ui.input_mut(|i| {
                let by = i.events.iter().filter_map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => Some(delta.y.signum()),
                    _ => None,
                });
                let by = by.sum::<f32>();
                if by != 0.0 {
                    i.smooth_scroll_delta = Vec2::ZERO;
                }
                by as i32
            });
            self.stop = self.stop.saturating_add_signed(turned as isize).min(last);
        }
        if response.has_focus() {
            let arrows = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(response.id, arrows));
            let presses = |key| ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, key));
            let more = presses(Key::ArrowUp) + presses(Key::ArrowRight);
            let less = presses(Key::ArrowDown) + presses(Key::ArrowLeft);
            self.stop = (self.stop + more).saturating_sub(less).min(last);
            if presses(Key::Home) > 0 {
                self.stop = 0;
            }
            if presses(Key::End) > 0 {
                self.stop = last;
            }
        }
        if self.stop != was {
            self.moved = true;
            response.mark_changed();
            ui.ctx().request_repaint();
        }
        if self.moved {
            self.muted = false;
        }

        let painter = ui.painter();
        let round = 17.0 * by;
        painter.rect_filled(rect, round, Color32::from_rgb(0x05, 0x08, 0x17));
        let inner = rect.shrink(2.0);
        let mut full = inner;
        if upright {
            full.set_top(inner.bottom() - inner.height() * self.share());
        } else {
            full.set_right(inner.left() + inner.width() * self.share());
        }
        let color = if self.muted { Color32::from_rgb(0x46, 0x50, 0x78) } else { kit::pal::cyan() };
        if self.stop > 0 {
            let clip = painter.clip_rect().intersect(full);
            painter.with_clip_rect(clip).rect_filled(inner, round - 2.0, color);
        }
        painter.rect_stroke(rect, round, Stroke::new(2.0, kit::look().line), StrokeKind::Inside);
        ring(painter, rect, round, &response);
        let value = f64::from(self.share() * 100.0);
        response.widget_info(|| WidgetInfo::slider(true, value, "Banada's volume"));
        response.on_hover_cursor(CursorIcon::PointingHand);
    }

    fn mute(&mut self, ui: &mut Ui, rect: Rect, by: f32) {
        if mute_key(ui, rect, by, "Mute", self.muted) {
            self.turned = true;
            self.muted = !self.muted;
        }
    }
}

/// The square key with the speaker, coral while `muted`. `true`: pressed.
pub(super) fn mute_key(ui: &mut Ui, rect: Rect, by: f32, name: &str, muted: bool) -> bool {
    let response = ui.interact(rect, ui.scope_id().with("mute"), Sense::click());
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, muted, name));
    let (edge, ink) = match (muted, response.hovered()) {
        (true, _) => (kit::pal::coral(), kit::pal::coral()),
        (false, true) => (kit::pal::cyan(), kit::pal::text()),
        (false, false) => (kit::look().line, kit::pal::text()),
    };
    let painter = ui.painter();
    let round = 12.0 * by;
    painter.rect_filled(rect, round, Color32::from_rgb(0x0a, 0x11, 0x30));
    painter.rect_stroke(rect, round, Stroke::new(2.0, edge), StrokeKind::Inside);
    speaker(painter, rect.center(), by, ink, muted);
    ring(painter, rect, round, &response);
    let pressed = response.on_hover_cursor(CursorIcon::PointingHand).clicked();
    if pressed {
        ui.ctx().request_repaint();
    }
    pressed
}

fn ring(painter: &Painter, rect: Rect, round: f32, response: &Response) {
    // For whoever gets there by keys: the pointer needs no outline.
    if response.has_focus() && !response.hovered() {
        painter.rect_stroke(rect.expand(3.0), round + 3.0, Stroke::new(1.5, kit::pal::text()), StrokeKind::Middle);
    }
}

/// A speaker out of blocks, on a grid of 24: two waves, or a cross for mute.
fn speaker(painter: &Painter, middle: Pos2, by: f32, color: Color32, muted: bool) {
    const HORN: [[f32; 4]; 4] = [[2.0, 9.0, 2.0, 6.0], [4.0, 7.0, 2.0, 10.0], [6.0, 5.0, 2.0, 14.0], [8.0, 3.0, 2.0, 18.0]];
    const WAVES: [[f32; 4]; 2] = [[14.0, 9.0, 2.0, 6.0], [18.0, 6.0, 2.0, 12.0]];
    const CROSS: [[f32; 4]; 5] = [[14.0, 8.0, 2.0, 2.0], [18.0, 8.0, 2.0, 2.0], [16.0, 10.0, 2.0, 4.0], [14.0, 14.0, 2.0, 2.0], [18.0, 14.0, 2.0, 2.0]];
    let start = (middle - Vec2::splat(11.0) * by).round();
    let mut block = |[x, y, w, h]: [f32; 4]| {
        painter.rect_filled(Rect::from_min_size(start + (vec2(x, y) - vec2(0.0, 1.0)) * by, vec2(w, h) * by), CornerRadius::ZERO, color);
    };
    HORN.into_iter().for_each(&mut block);
    if muted {
        CROSS.into_iter().for_each(&mut block);
    } else {
        WAVES.into_iter().for_each(&mut block);
    }
}

/// "Room sound" and its switch, side by side in the middle. `true`: pressed.
fn room_switch(ui: &mut Ui, rect: Rect, by: f32, on: bool) -> bool {
    let response = ui.interact(rect, ui.scope_id().with("room"), Sense::click());
    response.widget_info(|| WidgetInfo::selected(egui::Role::Switch, true, on, "Room sound"));
    let painter = ui.painter();
    let ink = if response.hovered() { kit::pal::text() } else { Color32::from_rgb(0xb6, 0xc0, 0xea) };
    let words = painter.layout_no_wrap("Room sound".to_owned(), text(13.5 * by), ink);
    let size = vec2(34.0, 19.0) * by;
    let left = rect.center().x - (words.size().x + 12.0 * by + size.x) / 2.0;
    let knob = Rect::from_min_size(pos2(left + words.size().x + 12.0 * by, rect.center().y - size.y / 2.0), size);
    painter.galley(pos2(left, rect.center().y - words.size().y / 2.0), words, ink);
    let at = ui.ctx().animate_bool(response.id, on);
    let color = if on { kit::pal::mint() } else { kit::look().line };
    painter.rect_stroke(knob, size.y / 2.0, Stroke::new(1.5, color), StrokeKind::Inside);
    let x = egui::lerp(knob.left() + size.y / 2.0..=knob.right() - size.y / 2.0, at);
    painter.circle_filled(pos2(x, knob.center().y), 5.5 * by, if on { kit::pal::mint() } else { kit::pal::muted() });
    ring(painter, rect, 9.0, &response);
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::games::tabletop::{self, Stage, TopRow};
    use eframe::egui::{Context, Event, PointerButton, RawInput};

    struct Rig {
        ctx: Context,
        settings: SettingsStore,
        time: f64,
        page: Vec2,
        /// Is the page with the key the one that is drawn?
        here: bool,
    }

    impl Rig {
        fn new(page: Vec2) -> Rig {
            let ctx = Context::default();
            kit::setup(&ctx);
            Rig { ctx, settings: crate::shell::games::tests::settings(), time: 1.0, page, here: true }
        }

        /// Some frames, the first ones with one of `events` each. True when
        /// Escape was left for the page.
        fn run(&mut self, events: Vec<Event>) -> bool {
            let mut escaped = false;
            let mut events = events.into_iter();
            for _ in 0..8 {
                self.time += 0.1;
                let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.page)), time: Some(self.time), focused: true, events: events.next().into_iter().collect(), ..Default::default() };
                let (settings, here) = (&mut self.settings, self.here);
                let mut out = self.ctx.run_ui(input, |ui| {
                    before(ui.ctx());
                    escaped |= ui.input(|i| i.key_pressed(Key::Escape));
                    if here {
                        let stage = Stage::new(ui.ctx(), ui.max_rect());
                        let save = crate::games::save::IglooSave::default();
                        let row = TopRow { title: "Igloo 21", modes: &[], chosen: 0, right: Some("Rules"), also: tabletop::SOUND, extra: None, save: &save, note: None, short: false, book: Some(0) };
                        if let Some(tabletop::Top::Also(_)) = tabletop::top_row(ui, &stage, &row, false) {
                            pressed(ui.ctx());
                        }
                    }
                    show(ui.ctx(), settings, false);
                });
                out.textures_delta.clear();
            }
            escaped
        }

        fn click(&mut self, pos: Pos2) {
            let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.run(vec![Event::PointerMoved(pos), button(true), button(false)]);
        }

        fn key(&self) -> Rect {
            kept(&self.ctx).key.unwrap().0
        }

        fn panel(&self) -> Option<Rect> {
            kept(&self.ctx).panel
        }
    }

    const PAGES: [Vec2; 6] = [vec2(960.0, 660.0), vec2(1280.0, 800.0), vec2(1366.0, 768.0), vec2(1720.0, 1300.0), vec2(1920.0, 1080.0), vec2(3440.0, 1440.0)];

    #[test]
    fn it_drops_out_of_its_key_and_goes_away_again() {
        for page in PAGES {
            let mut rig = Rig::new(page);
            rig.run(vec![]);
            assert_eq!(rig.panel(), None);
            let key = rig.key().center();
            rig.click(key);
            let panel = rig.panel().expect("open");
            let aside = if page.x < NARROW { ASIDE * 0.9 } else { 0.0 };
            assert!((panel.center().x - key.x - aside).abs() < 1.0 && panel.top() > rig.key().bottom(), "{page}: {panel} under {}", rig.key());
            assert!(Rect::from_min_size(Pos2::ZERO, page).contains_rect(panel.expand(4.0)), "{page}: {panel}");
            // Small: never over the middle of the table.
            assert!(panel.left() > page.x / 2.0 + 60.0 && panel.bottom() < page.y * 0.45, "{page}: {panel}");
            rig.click(key);
            assert_eq!(rig.panel(), None);
            rig.click(key);
            rig.click(pos2(page.x * 0.3, page.y * 0.7));
            assert_eq!(rig.panel(), None);
            // Escape is the panel's while it is open, then the page's again.
            rig.click(key);
            let escape = || vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
            assert!(!rig.run(escape()) && rig.panel().is_none());
            assert!(rig.run(escape()));
            // Another page doesn't keep it, nor find it open later.
            rig.click(key);
            rig.here = false;
            rig.run(vec![]);
            assert_eq!(rig.panel(), None);
            rig.here = true;
            rig.run(vec![]);
            assert_eq!(rig.panel(), None);
        }
    }

    #[test]
    fn the_bar_mute_and_the_room_do_what_they_say() {
        let mut rig = Rig::new(PAGES[2]);
        rig.run(vec![]);
        rig.click(rig.key().center());
        let panel = rig.panel().unwrap();
        let bar = Rect::from_min_size(panel.min + vec2(24.0, 14.0), BAR);
        rig.click(pos2(bar.center().x, bar.bottom() - BAR.y * 0.4));
        assert_eq!(rig.settings.get().app_volume, Some(40));
        let mute = pos2(bar.right() + 36.0, bar.bottom() - 24.0);
        rig.click(mute);
        assert!(rig.settings.get().app_muted && rig.settings.get().app_volume == Some(40));
        rig.click(mute);
        assert!(!rig.settings.get().app_muted);
        // Touching the bar while muted is heard again.
        rig.click(mute);
        rig.click(pos2(bar.center().x, bar.top() + 1.0));
        assert!(!rig.settings.get().app_muted && rig.settings.get().app_volume == Some(100));
        if place_sounds::has_room() {
            let was = rig.settings.get().skip_room_sound;
            rig.click(pos2(panel.center().x, panel.bottom() - 23.0));
            assert_eq!(rig.settings.get().skip_room_sound, !was);
        }
        assert!(rig.panel().is_some(), "a press inside leaves it open");
        crate::services::sound::set_volume(1.0);
    }
}
