//! The view of one movie or show: its poster on an ice slab with popcorn and
//! the player's buddy, where it stands as four cubes, its seasons as blocks,
//! and a row of others to go on to.

use std::f32::consts::TAU;

use banada_core::seerr::{Kind, List, Season, Stage, Status, Title};
use banada_ui::{
    self as kit,
    blocks::{self, Cap, CUBE_HIGH},
    fit, mono_bold,
    pieces::{self, Glyph, Shape, Size},
    smooth,
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use super::{
    parts::{kind_line, poster, words},
    Action, Requests,
};
use crate::{
    services::settings::Settings,
    shell::buddy,
};

/// Where the stage's things are, in units.
struct Stand {
    wide: f32,
    high: f32,
    /// The frame's left and width, and the room between its edge and the art.
    frame: (f32, f32, f32),
    /// The slab's top and height.
    slab: (f32, f32),
    popcorn: f32,
    /// The buddy's middle across, and how big.
    seat: (f32, f32),
}

const WIDE: Stand = Stand { wide: 600.0, high: 570.0, frame: (112.0, 340.0, 15.0), slab: (522.0, 32.0), popcorn: 92.0, seat: (541.0, 118.0) };
const NARROW: Stand = Stand { wide: 270.0, high: 318.0, frame: (42.0, 172.0, 10.0), slab: (272.0, 22.0), popcorn: 40.0, seat: (248.0, 48.0) };

/// How far a title has got.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Journey {
    /// How full each of the four cubes is: asked, approved, downloading, on Plex.
    lit: [f32; 4],
    /// The cube that moves.
    now: Option<usize>,
    /// The cube that says it went no further, and its word.
    stopped: Option<(usize, &'static str)>,
    percent: Option<u8>,
}

fn journey(status: Status, own: Option<Stage>) -> Journey {
    let steps = |n: usize| std::array::from_fn(|i| if i < n { 1.0 } else { 0.0 });
    let at = |n: usize| Journey { lit: steps(n), now: n.checked_sub(1), stopped: None, percent: None };
    if status == Status::Available {
        return at(4);
    }
    match own {
        Some(Stage::Waiting) => at(1),
        Some(Stage::Approved) => at(2),
        Some(Stage::Downloading { percent }) => {
            let mut j = at(2);
            j.lit[2] = (f32::from(percent) / 100.0).max(0.12);
            (j.now, j.percent) = (Some(2), Some(percent));
            j
        }
        Some(Stage::Ready) => at(4),
        Some(Stage::Declined) => Journey { lit: steps(2), now: Some(1), stopped: Some((1, "Declined")), percent: None },
        Some(Stage::Failed) => Journey { lit: steps(3), now: Some(2), stopped: Some((2, "Didn't work")), percent: None },
        None => match status {
            Status::Waiting => at(1),
            Status::Coming => at(2),
            _ => at(0),
        },
    }
}

impl Requests {
    /// The whole view, under the page's header.
    pub(super) fn movie(&mut self, ui: &mut egui::Ui, size: Size, settings: &Settings, action: &mut Option<Action>) {
        let Some(title) = self.shown().cloned() else { return };
        ui.spacing_mut().item_spacing.y = size.px(18.0);
        let stand = if size.narrow() { &NARROW } else { &WIDE };
        if size.shape == Shape::Tiny {
            ui.vertical_centered(|ui| self.stage(ui, size, settings, &title, stand));
            self.about(ui, size, &title, action);
        } else {
            let gap = size.px(match size.shape {
                Shape::Vast => 120.0,
                Shape::Narrow => 28.0,
                _ => 64.0,
            });
            let stage = size.px(stand.wide);
            let most = match size.shape {
                Shape::Vast => size.px(660.0),
                Shape::Narrow => f32::INFINITY,
                _ => size.px(720.0),
            };
            let room = ui.available_width();
            let info = (room - stage - gap).min(most).max(1.0);
            let left = ((room - stage - gap - info) / 2.0).max(0.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(left);
                self.stage(ui, size, settings, &title, stand);
                ui.add_space(gap);
                ui.allocate_ui_with_layout(vec2(info, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(info);
                    // Beside a wide stage the words stand level with its middle.
                    let id = ui.scope_id().with("movie-info");
                    let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
                    if !size.narrow() && last > 0.0 {
                        ui.add_space(((size.px(stand.high) - last) / 2.0).max(0.0));
                    }
                    let height = ui.scope(|ui| self.about(ui, size, &title, action)).response.rect.height();
                    if (height - last).abs() > 0.5 {
                        ui.data_mut(|d| d.insert_temp(id, height));
                        ui.ctx().request_repaint();
                    }
                });
            });
        }
        self.others(ui, size, &title, action);
    }

    fn stage(&mut self, ui: &mut egui::Ui, size: Size, settings: &Settings, title: &Title, stand: &Stand) {
        let (all, _) = ui.allocate_exact_size(vec2(size.px(stand.wide), size.px(stand.high)), Sense::hover());
        let at = |x: f32, y: f32| all.min + vec2(size.px(x), size.px(y));
        let painter = ui.painter();
        let radius = size.px(blocks::CORNER + 1.0);
        let glow = kit::look().glow;

        // The poster in its pink frame.
        let (left, wide, pad) = stand.frame;
        let art_wide = wide - 2.0 * pad;
        let frame = Rect::from_min_size(at(left, 8.0), vec2(size.px(wide), size.px(art_wide * 1.5 + 2.0 * pad)));
        let pink = kit::pal::cards();
        painter.rect_filled(frame.translate(vec2(size.px(10.0), size.px(9.0))), radius, blocks::on_ground(pink, 0.22));
        if glow > 0.0 {
            fit::soft(painter, frame, radius, pink.gamma_multiply(0.5 * glow), size.px(18.0), false);
        }
        painter.rect_filled(frame, radius, blocks::on_ground(kit::look().line, 0.12));
        painter.rect_stroke(frame, radius, Stroke::new(size.px(3.0).max(1.5), pink), StrokeKind::Inside);
        let art = frame.shrink(size.px(pad));
        poster(painter, size, self.posters.as_mut(), title.poster.as_deref(), &title.name, art, size.px(3.0));

        // The ice it all stands on.
        let (top, high) = stand.slab;
        let slab = Rect::from_min_size(at(0.0, top), vec2(all.width(), size.px(high)));
        // Ice blue, out of the theme's own cyan and violet.
        let ice = Color32::from_rgb(kit::accent().r(), kit::pal::violet().g(), kit::accent().b());
        painter.rect_filled(slab.translate(vec2(0.0, size.px(12.0))), radius, blocks::on_ground(ice, 0.18));
        if glow > 0.0 {
            fit::soft(painter, slab, radius, ice.gamma_multiply(0.4 * glow), size.px(18.0), false);
        }
        painter.rect_filled(slab, radius, blocks::on_ground(ice, 0.24));
        let mut x = slab.left() + size.px(46.0);
        while x < slab.right() - size.px(8.0) {
            painter.vline(x, slab.y_range().shrink(size.px(2.0)), Stroke::new(size.px(2.0).max(1.0), blocks::on_ground(ice, 0.45)));
            x += size.px(48.0);
        }
        painter.rect_stroke(slab, radius, Stroke::new(size.px(2.0).max(1.0), ice), StrokeKind::Inside);

        let side = size.px(stand.popcorn);
        sticker::paint(painter, Rect::from_min_size(at(4.0, top - stand.popcorn), Vec2::splat(side)), Sticker::SignMovies);
        if buddy::has_buddy(settings) {
            let d = buddy::of(settings);
            kit::buddy::paint_buddy(painter, &d, at(stand.seat.0, top), size.px(stand.seat.1), Default::default());
        }
    }

    /// The name, the words, the four cubes, the seasons and the buttons.
    fn about(&mut self, ui: &mut egui::Ui, size: Size, title: &Title, action: &mut Option<Action>) {
        ui.spacing_mut().item_spacing.y = size.px(10.0);
        let gap = size.px(if size.narrow() { 20.0 } else { 28.0 });
        pieces::label(ui, size, &kind_line(title));
        let name = RichText::new(&title.name).font(size.font(text_strong, if size.narrow() { 32.0 } else { 46.0 })).color(kit::pal::warm_white());
        ui.add(egui::Label::new(name).wrap());
        if !title.overview.is_empty() {
            words(ui, size, &title.overview, if size.narrow() { 17.0 } else { 21.0 }, kit::pal::text());
        }
        ui.add_space(gap - size.px(10.0));
        let own = self.mine.iter().find(|n| n.request.kind == title.kind && n.request.tmdb == title.id).map(|n| n.request.stage);
        cubes(ui, size, journey(title.status, own));
        if title.status == Status::Blocked {
            pieces::tag_square(ui, size, "Not offered", kit::pal::amber());
        }

        let Some(open) = self.open.as_deref() else {
            if self.busy > 0 {
                ui.spinner();
            }
            return;
        };
        let free = match title.kind {
            // A no stands, as drawn: the cubes say so and nothing calls.
            Kind::Movie => title.status == Status::NotAsked && own != Some(Stage::Declined),
            Kind::Show => open.seasons.iter().any(Season::can_request),
        };
        if !open.seasons.is_empty() {
            ui.add_space(gap - size.px(10.0));
            pieces::label(ui, size, if free { "Which seasons?" } else { "Seasons" });
            // All as tall as the longest, at most three rows of squares.
            let rows = open.seasons.iter().map(|s| (s.episodes.min(24) as usize).div_ceil(8)).max().unwrap_or(0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(size.px(14.0));
                for s in &open.seasons {
                    let on = self.picked.contains(&s.number);
                    if season(ui, size, s, on, rows) {
                        if on {
                            self.picked.remove(&s.number);
                        } else {
                            self.picked.insert(s.number);
                        }
                    }
                }
            });
        }
        let quota = match title.kind {
            Kind::Movie => self.quota.movie,
            Kind::Show => self.quota.show,
        };
        if free || title.plex.is_some() {
            ui.add_space(gap - size.px(10.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(size.px(20.0), size.px(14.0));
                if free {
                    let ready = self.busy == 0 && (title.kind == Kind::Movie || !self.picked.is_empty());
                    if ui.add_enabled_ui(ready, |ui| blocks::key(ui, size, "Request", Cap::Call, false, None)).inner {
                        *action = Some(Action::Ask);
                    }
                }
                if let Some(url) = &title.plex {
                    if blocks::key(ui, size, "Open in Plex", Cap::Key(kit::pal::mint()), false, Some(Glyph::Out)) {
                        *action = Some(Action::Show(url.clone()));
                    }
                }
                if let Some(q) = quota.filter(|_| free) {
                    let left = q.limit.saturating_sub(q.used) as usize;
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = size.px(6.0);
                        if q.limit <= 12 {
                            blocks::squares(ui, size, q.limit as usize, left, kit::pal::amber());
                        }
                        let span = if q.days == 7 { "this week".to_owned() } else { format!("in {} days", q.days) };
                        let asked = if left == 1 { "request" } else { "requests" };
                        pieces::muted(ui, size, &format!("{left} {asked} left {span}"));
                    });
                }
            });
        }
        if let Some(note) = &self.note {
            words(ui, size, note, 17.0, kit::pal::mint());
        }
    }

    /// The rest of the list it came from.
    fn others(&mut self, ui: &mut egui::Ui, size: Size, title: &Title, action: &mut Option<Action>) {
        let Some(titles) = &self.titles else { return };
        let others: Vec<&Title> = titles.iter().filter(|t| (t.kind, t.id) != (title.kind, title.id)).collect();
        if others.is_empty() {
            return;
        }
        let (wide, gap) = (size.px(92.0), size.px(14.0));
        let room = ui.available_width().min(size.px(if size.shape == Shape::Vast { 1380.0 } else { 1384.0 }));
        let across = (((room + gap) / (wide + gap)).floor() as usize).clamp(1, others.len());
        let left = ((ui.available_width() - room) / 2.0).max(0.0);
        let say = match self.list {
            Some(List::Trending) => "Also popular",
            Some(List::Movies) => "More movies",
            Some(List::Shows) => "More shows",
            None => "Also found",
        };
        let posters = &mut self.posters;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(left);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = size.px(10.0);
                pieces::label(ui, size, say);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for other in others.iter().take(across) {
                        let (rect, response) = ui.allocate_exact_size(vec2(wide, wide * 1.5), Sense::click());
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &other.name));
                        let painter = ui.painter();
                        let radius = size.px(4.0);
                        poster(painter, size, posters.as_mut(), other.poster.as_deref(), &other.name, rect, radius);
                        let line = if response.hovered() { kit::accent() } else { kit::look().line };
                        painter.rect_stroke(rect, radius, Stroke::new(size.px(2.0).max(1.0), line), StrokeKind::Inside);
                        pieces::focus_ring(painter, size, rect, &response);
                        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            *action = Some(Action::Open((*other).clone()));
                        }
                    }
                });
            });
        });
    }
}

/// The four cubes with a bar between each two, their words under them.
fn cubes(ui: &mut egui::Ui, size: Size, j: Journey) {
    let cell = (ui.available_width() / 4.0).min(size.px(150.0));
    let cube = size.px(if size.narrow() { 52.0 } else { 76.0 }).min(cell * 0.7);
    let font = size.font(mono_bold, 14.0);
    let hop = size.px(5.0);
    let high = hop + cube * CUBE_HIGH + size.px(8.0) + font.size * 1.4;
    let (all, response) = ui.allocate_exact_size(vec2(cell * 4.0, high), Sense::hover());
    let mut said = Vec::new();
    let moving = j.now.is_some() && smooth::lively() && smooth::watched(ui.ctx());
    let time = ui.input(|i| i.time) as f32;
    let colors = [kit::pal::amber(), kit::pal::violet(), kit::accent(), kit::pal::mint()];
    let painter = ui.painter();
    for i in 0..4 {
        let stop = j.stopped.filter(|s| s.0 == i);
        let color = if stop.is_some() { kit::pal::coral() } else { colors[i] };
        let name = match (stop, i, j.percent) {
            (Some((_, word)), ..) => word.to_owned(),
            (None, 2, Some(percent)) => format!("Downloading {percent}%"),
            _ => ["Asked", "Approved", "Downloading", "On Plex"][i].to_owned(),
        };
        let middle = all.left() + cell * (i as f32 + 0.5);
        if i > 0 {
            // From one cube to the next, lit once both are.
            let y = all.top() + hop + cube * CUBE_HIGH / 2.0;
            let half = (((cell - cube) / 2.0 - size.px(8.0)) * 0.7).max(size.px(4.0));
            let bar = Rect::from_center_size(pos2(all.left() + cell * i as f32, y), vec2(half * 2.0, size.px(8.0)));
            let lit = j.lit[i] > 0.0 && j.lit[i - 1] > 0.0;
            painter.rect_filled(bar, size.px(2.0), if lit { color } else { blocks::on_ground(kit::look().line, 0.35) });
        }
        let lift = if moving && j.now == Some(i) { hop * (0.5 - 0.5 * (time * TAU / 2.4).cos()) } else { 0.0 };
        let at = Rect::from_min_size(pos2(middle - cube / 2.0, all.top() + hop - lift), vec2(cube, cube * CUBE_HIGH));
        blocks::cube(painter, at, color, j.lit[i]);
        let ink: Color32 = if j.lit[i] > 0.0 { color } else { kit::pal::muted() };
        let galley = fit::line(painter, cell - size.px(4.0), fit::LEAST_TEXT, font.clone(), 0.0, ink, &name.to_uppercase());
        painter.galley(pos2(middle - galley.size().x / 2.0, all.top() + hop + cube * CUBE_HIGH + size.px(8.0)), galley, ink);
        if j.lit[i] > 0.0 {
            said.push(name);
        }
    }
    let said = if said.is_empty() { "Not asked for yet".to_owned() } else { said.join(", ") };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    if moving {
        smooth::next(ui.ctx());
    }
}

/// A season's block: a square for each episode. Pressed to pick it while it
/// can be asked for. True when pressed.
fn season(ui: &mut egui::Ui, size: Size, s: &Season, picked: bool, rows: usize) -> bool {
    let free = s.can_request();
    let on = free && picked;
    let (color, under) = match s.status {
        Status::NotAsked if on => (kit::accent(), kit::plural(s.episodes as usize, "episode")),
        Status::NotAsked => (kit::pal::muted(), kit::plural(s.episodes as usize, "episode")),
        Status::Waiting => (kit::pal::amber(), "Requested".to_owned()),
        Status::Coming => (kit::accent(), "On the way".to_owned()),
        Status::Partly => (kit::pal::mint(), "Some episodes".to_owned()),
        Status::Available => (kit::pal::mint(), "On Plex".to_owned()),
        Status::Blocked => (kit::pal::amber(), "Not offered".to_owned()),
    };
    let narrow = size.narrow();
    let (side, gap) = if narrow { (10.0, 3.0) } else { (12.0, 4.0) };
    let (side, gap) = (size.px(side), size.px(gap));
    let (pad, lip) = (size.px(14.0), size.px(5.0));
    let name_font = size.font(text_strong, 18.0);
    let small = size.font(text, 15.5);
    let (name_high, small_high) = ui.fonts_mut(|f| (f.row_height(&name_font), f.row_height(&small)));
    let squares = rows as f32 * (side + gap);
    let high = size.px(12.0) * 2.0 + name_high + size.px(8.0) + squares + size.px(4.0) + small_high;
    let wide = size.px(if narrow { 148.0 } else { 176.0 });
    let sense = if free { Sense::click() } else { Sense::hover() };
    let (all, response) = ui.allocate_exact_size(vec2(wide, high + lip), sense);
    let name = format!("Season {}", s.number);
    let said = format!("{name}, {under}");
    response.widget_info(|| {
        if free {
            egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &said)
        } else {
            egui::WidgetInfo::labeled(egui::Role::Label, true, &said)
        }
    });
    let face = Rect::from_min_size(all.min, vec2(wide, high));
    let painter = ui.painter();
    let radius = size.px(blocks::CORNER);
    let glow = kit::look().glow;
    if on && glow > 0.0 {
        fit::soft(painter, face, radius, kit::accent().gamma_multiply(0.45 * glow), size.px(14.0), false);
    }
    let (line, edge) = if on {
        (color, color)
    } else if free {
        let line = if response.hovered() { kit::accent() } else { kit::look().line };
        (line, blocks::on_ground(kit::look().line, 0.5))
    } else {
        (color, blocks::on_ground(color, 0.45))
    };
    painter.rect_filled(face.translate(vec2(0.0, lip)), radius, edge);
    painter.rect_filled(face, radius, blocks::on_ground(kit::look().line, 0.06));
    painter.rect_stroke(face, radius, Stroke::new(size.px(2.0).max(1.0), line), StrokeKind::Inside);
    let mut at: Pos2 = face.min + vec2(pad, size.px(12.0));
    painter.text(at, egui::Align2::LEFT_TOP, &name, name_font, kit::pal::text());
    at.y += name_high + size.px(8.0);
    for i in 0..s.episodes.min(24) as usize {
        let square = Rect::from_min_size(at + vec2((i % 8) as f32 * (side + gap), (i / 8) as f32 * (side + gap)), Vec2::splat(side));
        if on || !free {
            painter.rect_filled(square, size.px(2.0), color);
        } else {
            painter.rect_stroke(square, size.px(2.0), Stroke::new(1.0, kit::look().line), StrokeKind::Inside);
        }
    }
    at.y += squares + size.px(4.0);
    painter.text(at, egui::Align2::LEFT_TOP, &under, small, color);
    pieces::focus_ring(painter, size, face, &response);
    free && response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cubes_say_how_far_it_is() {
        assert_eq!(journey(Status::NotAsked, None).lit, [0.0; 4]);
        assert_eq!(journey(Status::Waiting, Some(Stage::Waiting)).lit, [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(journey(Status::Coming, Some(Stage::Downloading { percent: 64 })).lit, [1.0, 1.0, 0.64, 0.0]);
        assert_eq!(journey(Status::NotAsked, Some(Stage::Declined)).stopped, Some((1, "Declined")));
        // What is on Plex is there, whatever an old request said.
        assert_eq!(journey(Status::Available, Some(Stage::Declined)).lit, [1.0; 4]);
    }
}
