//! The friends in the village: a plot each with their little igloo, their
//! buddy while they are in, what they chose to show and their name over the
//! roof. A click opens their card.

use banada_ui::tip::Tip as _;
use banada_ui::{
    self as kit, boxed,
    buddy as art,
    scene::{self, Layout, Placed, Plate, Plot, Shown, Stage},
    sprite::Pose,
    wares,
};
use banada_core::village::Decor;
use eframe::egui::{self, pos2, vec2, Color32, CursorIcon, Painter, Pos2, Rect, RichText, Sense};

use super::super::{aura_time, lineup, standing, village_row};
use crate::shell::games::{levels, room::shelf};

/// The level's emblem on a plate, and between marks.
const EMBLEM: f32 = 19.0;
const GAP: f32 = 5.0;
/// The gavel's and the little crown's room.
const MARK: f32 = 18.0;
/// The most letters of a line under a name.
const LINE: usize = 30;

/// What is drawn around the name on a plate.
pub(super) struct Marks {
    tag: f32,
    rank: Option<levels::RankMark>,
    court: bool,
    crown: bool,
}

impl Marks {
    fn none() -> Marks {
        Marks { tag: 0.0, rank: None, court: false, crown: false }
    }

    fn of(painter: &Painter, place: &lineup::Place, font: egui::FontId) -> Marks {
        let standing = place.shown();
        let standing = standing.as_ref();
        Marks {
            tag: standing.map_or(0.0, |s| levels::rank_tag_width(painter, EMBLEM, s) + GAP),
            rank: standing.map(|s| levels::rank_mark(painter, place.dressed().branch(), s, font, kit::pal::warm_white())),
            court: place.court,
            // While they are in, their buddy wears it.
            crown: place.crown && !place.here,
        }
    }

    fn lead(&self) -> f32 {
        self.tag + self.rank.as_ref().map_or(0.0, levels::RankMark::width)
    }

    fn tail(&self) -> f32 {
        MARK * f32::from(u8::from(self.court) + u8::from(self.crown))
    }

    /// Paint them beside the name in `name`. Returns where a rank's words can
    /// be asked for.
    fn paint(self, painter: &Painter, place: &lineup::Place, name: Rect) -> Option<(Rect, &'static str)> {
        let left = pos2(name.left() - self.lead(), name.center().y);
        if let Some(standing) = place.shown().filter(|_| self.tag > 0.0) {
            levels::rank_tag(painter, left, EMBLEM, &standing, Some(place.dressed().branch()));
        }
        let bar = self.rank.and_then(|r| r.paint(painter, left + vec2(self.tag, 0.0)));
        let mut x = name.right() + MARK / 2.0;
        if self.court {
            lineup::gavel(painter, pos2(x, name.bottom() - 2.0), name.height() * 0.8);
            x += MARK;
        }
        if self.crown {
            let at = |dx: f32, dy: f32| pos2(x + dx, name.center().y + dy);
            let points = vec![at(-6.0, 4.0), at(-6.0, -4.0), at(-3.0, 0.0), at(0.0, -5.0), at(3.0, 0.0), at(6.0, -4.0), at(6.0, 4.0)];
            painter.add(egui::Shape::line(points, egui::Stroke::new(1.4, kit::pal::amber())));
        }
        bar
    }
}

/// Someone in the village, and where they were put.
pub(super) struct Person {
    /// Their place in `lineup::people`.
    pub who: usize,
    /// What is pointed at: their igloo and buddy.
    body: Option<Rect>,
    plate: usize,
    marks: Marks,
}

/// The line under a name.
fn line_of(place: &lineup::Place) -> Option<String> {
    let words = place
        .doing()
        .map(str::to_owned)
        .or_else(|| place.song.map(|s| format!("Listening to {}", s.title)))
        .or_else(|| place.news.map(|n| n.words()))
        .or_else(|| lineup::cocoa_line(&place.cocoa))?;
    Some(match words.char_indices().nth(LINE) {
        Some((cut, _)) => format!("{}…", words[..cut].trim_end()),
        None => words,
    })
}

fn font(layout: &Layout) -> egui::FontId {
    kit::text_strong((scene::PLATE_NAME * layout.words()).max(14.0))
}

fn glow(place: &lineup::Place) -> Color32 {
    art::glow_color(place.card.buddy.glow)
}

/// Stand a friend on `plot`. `away`: what to say of them while they are away.
/// `waits`: the village's lantern is at their plot.
#[allow(clippy::too_many_arguments)]
pub(super) fn add<'a>(ui: &egui::Ui, stage: &mut Stage<'a>, painter: &Painter, who: usize, place: &'a lineup::Place<'a>, plot: Plot, away: &str, waits: bool, moves: bool) -> Person {
    let layout = stage.layout;
    let dressed = place.dressed();
    // Toward the outside of the plot, and away from their buddy.
    let out = (plot.keepsake.x - plot.igloo.x).signum();
    // Among many, the front plots stand too close for things on the ground.
    let roomy = !(layout.crowded() && plot.front);
    let mut things = place.spot.iter().filter(|d| roomy && !d.on_igloo()).filter_map(|d| scene::keepsake_of(*d, place.card.buddy.glow));
    let shown = Shown { away: !place.here, finish: 0 };
    if let Some((what, width)) = things.next() {
        stage.thing(what, scene::Place { width, ..plot.keepsake }, shown);
    }
    if let Some((what, width)) = things.next() {
        stage.thing(what, scene::Place { width: width * 0.9, ..plot.keepsake.moved(out * 90.0, 34.0) }, shown);
    }
    let house = stage.neighbour_house(plot, place.card.buddy.glow, !place.here);
    let vane = vane(layout, plot);
    mounted(stage, plot, house, vane, place);
    let mut body = house;
    // Theirs waits under the lantern while they are away, and stays there the
    // whole day they are back.
    if place.here || waits {
        // Waiting, they stand right under its lamp.
        let lamp = (plot.buddy.x - plot.igloo.x).signum() * 0.42 * plot.buddy.width * scene::depth(plot.buddy.y);
        let at = if waits { plot.buddy.moved(lamp, 0.0) } else { plot.buddy };
        let high = at.width * layout.per_unit(at.y);
        let size = high / 0.92;
        let drawn = size * dressed.relative_size();
        let foot = layout.to_screen(at.group, at.x, at.y);
        body = body.union(Rect::from_min_max(foot - vec2(drawn * 0.45, drawn * 0.9), foot + vec2(drawn * 0.45, 0.0)));
        // The aura of somebody who isn't here keeps still.
        let time = aura_time(ui, &dressed, moves);
        let clock = stage.time;
        let (holds, tusk, court, sparkler) = (place.holds, place.tusk, place.court, place.sparkler);
        let dust = stage.dust(&dressed);
        stage.stand_buddy(dressed, at, drawn, dust, true, move |painter, ground| {
            art::paint_stage(painter, &dressed, standing(&dressed, ground, drawn), size, Pose::default(), time);
            // The newest trophy that moves stands beside whoever holds it.
            shelf::paint_in_hand(painter, ground + vec2(size * 0.46, 0.0), size * 0.36, holds, tusk);
            if court {
                lineup::gavel(painter, ground - vec2(size * 0.46, 0.0), size * 0.28);
            }
            if sparkler {
                village_row::paint_sparkler(painter, ground, size / 72.0, clock);
            }
        });
    }
    // Their cocoa by the door.
    if !place.cocoa.is_empty() {
        let at = plot.igloo.moved(plot.igloo.width * 0.16, 14.0);
        let foot = layout.to_screen(at.group, at.x, at.y);
        let k = house.width() / 84.0;
        stage.add(at, move |painter| village_row::paint_mug(painter, foot.x, foot.y, k));
    }
    // Where friends are many or small, a plate is the name alone.
    let marks = if layout.small() || layout.crowded() { Marks::none() } else { Marks::of(painter, place, font(layout)) };
    let line = if place.here { line_of(place).unwrap_or_else(|| "In Banada".to_owned()) } else { away.to_owned() };
    let mut plate = Plate::new(lineup::told_apart(place.owner), line, glow(place));
    plate.away = !place.here;
    plate.live = place.here && place.doing().is_some();
    (plate.lead, plate.tail) = (marks.lead(), marks.tail());
    let plate = stage.plate(name_at(stage.roof(plot), house, vane, &place.spot), plate);
    Person { who, body: Some(body), plate, marks }
}

/// The vane's share of the igloo's width. Among many, a big igloo near by has
/// a small one, or it would cover the buddy behind it.
fn vane(layout: &Layout, plot: Plot) -> f32 {
    let big = plot.igloo.width > 400.0 && plot.igloo.y > 1000.0;
    if layout.crowded() && big { 0.17 } else { wares::VANE }
}

/// What of their spot is on their little igloo.
fn mounted<'a>(stage: &mut Stage<'a>, plot: Plot, house: Rect, vane: f32, place: &'a lineup::Place<'a>) {
    if !place.spot.iter().any(|d| d.on_igloo()) {
        return;
    }
    let time = stage.time.filter(|_| place.here);
    stage.add(plot.igloo.moved(0.0, 1.0), move |painter| {
        // A friend's finishes aren't known: theirs are plain.
        village_row::paint_mounted(painter, &place.spot, house, vane, place.here, time, &Default::default());
    });
}

/// Where a friend's name goes: `roof`, or higher, over all of what stands on
/// their roof.
fn name_at(roof: Pos2, house: Rect, vane: f32, spot: &[Decor]) -> Pos2 {
    let top = spot.iter().filter_map(|&d| wares::mounted_top(d, house, vane)).fold(f32::INFINITY, f32::min);
    pos2(roof.x, roof.y.min(top - house.width() * 0.05))
}

/// The player's own name over their igloo, `at`.
pub(super) fn add_you(stage: &mut Stage, painter: &Painter, who: usize, place: &lineup::Place, at: Pos2, line: String) -> Person {
    let layout = stage.layout;
    // The badge alone: it is a place's name, so no rank goes before it.
    let marks = if layout.small() || layout.crowded() { Marks::none() } else { Marks { rank: None, ..Marks::of(painter, place, font(layout)) } };
    let mut plate = Plate::new("Your place", line, kit::pal::cyan());
    (plate.lead, plate.tail) = (marks.lead(), marks.tail());
    // Among many, the player's own line stays.
    plate.keep_line = !layout.small();
    let plate = stage.plate(at, plate);
    Person { who, body: None, plate, marks }
}

/// The last plot when more share it: "+N", with the list of them on a click.
pub(super) fn add_more(stage: &mut Stage, plot: Plot, many: usize) -> (Rect, usize) {
    let house = stage.neighbour_house(plot, banada_core::buddy::Glow::Violet, true);
    let mut plate = Plate::new(format!("+{many}"), "more friends", kit::pal::violet());
    plate.away = true;
    (house, stage.plate(stage.roof(plot), plate))
}

fn name(place: &lineup::Place) -> String {
    format!("{}, {}", place.card.name, place.owner)
}

/// Neighbours stand close: where two would answer the same click, each gets
/// its half.
fn set_apart(hits: &mut [Rect]) {
    for i in 1..hits.len() {
        let (before, rest) = hits.split_at_mut(i);
        let b = &mut rest[0];
        for a in before {
            let both = a.intersect(*b);
            if !both.is_positive() {
                continue;
            }
            let middle = both.center();
            if both.width() <= both.height() {
                let (west, east) = if a.center().x <= b.center().x { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
                (west.max.x, east.min.x) = (middle.x, middle.x);
            } else {
                let (north, south) = if a.center().y <= b.center().y { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
                (north.max.y, south.min.y) = (middle.y, middle.y);
            }
        }
    }
}

/// Where the friends' names are.
pub(super) fn names(people: &[Person], placed: &[Placed]) -> Vec<Rect> {
    let theirs = people.iter().filter(|p| p.body.is_some());
    theirs.filter_map(|p| placed.get(p.plate)).map(|on| on.rect).filter(Rect::is_positive).collect()
}

/// Where they and their names are, for what must not lie on them.
pub(super) fn kept_clear(people: &[Person], placed: &[Placed]) -> Vec<Rect> {
    let bodies = people.iter().filter_map(|p| p.body);
    placed.iter().map(|on| on.rect).chain(bodies).filter(Rect::is_positive).collect()
}

/// Marks, and with `clicks` the clicks and what pointing tells. Returns the key
/// of whoever was clicked.
pub(super) fn after(ui: &mut egui::Ui, people: Vec<Person>, places: &[lineup::Place], placed: &[Placed], clicks: bool) -> Option<String> {
    let mut clicked = None;
    let mut hits: Vec<Rect> = people.iter().map(|p| placed.get(p.plate).map_or(Rect::NOTHING, |on| p.body.map_or(on.rect, |body| body.union(on.rect)))).collect();
    set_apart(&mut hits);
    for (person, hit) in people.into_iter().zip(hits) {
        let place = &places[person.who];
        // (A picture leaves some names out.)
        let Some(&Placed { name: words, .. }) = placed.get(person.plate).filter(|p| p.rect.is_positive()) else { continue };
        let bar = person.marks.paint(ui.painter(), place, words);
        if !clicks {
            continue;
        }
        let response = ui.interact(hit, ui.scope_id().with(("friend", person.who)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name(place)));
        if response.clicked() {
            clicked = Some(place.key.to_owned());
        }
        response.tip_ui(|ui| {
            lineup::progress(ui, place, &place.dressed());
            if let Some(line) = line_of(place) {
                ui.label(RichText::new(line).color(kit::pal::text()));
            }
            if let Some(news) = place.news {
                ui.label(RichText::new(news.words()).color(kit::accent()));
            }
            if let Some(cocoa) = lineup::cocoa_line(&place.cocoa) {
                ui.label(RichText::new(cocoa).color(kit::pal::amber()));
            }
            if place.court {
                ui.label(RichText::new("In court today. See Thaw & Order.").color(kit::pal::amber()));
            }
            ui.label(RichText::new("Click for the whole card").color(kit::accent()));
        });
        levels::classified_hover(ui, bar);
    }
    clicked
}

/// The "+N" plot's list. Returns the key picked from it.
pub(super) fn more(ui: &mut egui::Ui, (house, plate): (Rect, usize), rest: &[usize], places: &[lineup::Place], placed: &[Placed]) -> Option<String> {
    let hit = placed.get(plate).map_or(house, |p| p.rect.union(house));
    let response = ui.interact(hit, ui.scope_id().with("more-friends"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "More friends"));
    let mut picked = None;
    let color = kit::accent();
    let shown = egui::Popup::menu(&response)
        .frame(boxed::frame(color, boxed::ROUND).inner_margin(egui::Margin { left: 8, right: 8, top: 8, bottom: 13 }))
        .show(|ui| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                for (n, &i) in rest.iter().enumerate() {
                    let place = &places[i];
                    let here = if place.here { "" } else { " · away" };
                    let row = boxed::row(ui, &format!("{}{here}", name(place)), 190.0, false);
                    if n + 1 < rest.len() {
                        ui.painter().hline(row.rect.x_range().shrink(8.0), row.rect.bottom() + 0.5, egui::Stroke::new(1.0, kit::look().line.gamma_multiply(0.35)));
                    }
                    if row.clicked() {
                        picked = Some(place.key.to_owned());
                        ui.close();
                    }
                }
            });
        });
    if let Some(shown) = shown {
        boxed::lip(&ui.ctx().layer_painter(shown.response.layer_id), shown.response.rect, color, boxed::ROUND);
    }
    picked
}

/// Where friends' baubles hang on the great spruce, from one to the next.
const BAUBLES: [(f32, f32); 12] = [
    (48.0, 28.0),
    (40.0, 44.0),
    (56.0, 46.0),
    (34.0, 66.0),
    (50.0, 62.0),
    (64.0, 68.0),
    (44.0, 54.0),
    (54.0, 32.0),
    (34.0, 52.0),
    (62.0, 52.0),
    (28.0, 73.0),
    (57.0, 73.0),
];

/// A bauble for everyone on the great spruce, drawn in `tree`.
pub(super) fn baubles(painter: &Painter, tree: Rect, places: &[lineup::Place]) {
    let [left, top, right, bottom] = BAUBLES.into_iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, (x, y)| [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]);
    // Within the tree's own branches.
    let branches = Rect::from_min_max(tree.lerp_inside(vec2(0.28, 0.24)), tree.lerp_inside(vec2(0.72, 0.8)));
    for ((x, y), place) in BAUBLES.into_iter().zip(places) {
        let at = branches.lerp_inside(vec2((x - left) / (right - left), (y - top) / (bottom - top)));
        let k = tree.width() / 90.0;
        painter.circle_filled(at, 2.6 * k, glow(place).gamma_multiply(0.3));
        painter.circle_filled(at, 1.4 * k, glow(place));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At any size, the name is over everything that stands on the roof.
    #[test]
    fn a_name_is_over_what_is_on_the_roof() {
        for wide in [40.0, 90.0, 160.0, 400.0] {
            let house = Rect::from_min_size(pos2(100.0, 200.0), vec2(wide, wide * 0.6));
            // Where the name went before: just over the dome.
            let roof = pos2(house.center().x, house.top() - 8.0);
            assert_eq!(name_at(roof, house, wares::VANE, &[]), roof);
            for d in [Decor::Chimney, Decor::Vane, Decor::Window] {
                let name = name_at(roof, house, wares::VANE, &[d]);
                let top = wares::mounted_top(d, house, wares::VANE).unwrap();
                assert!(name.y < top, "{d:?} {wide}");
            }
        }
    }
}
