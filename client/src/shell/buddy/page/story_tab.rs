//! The Story tab: one heard chapter as four pictures, one for each line, and
//! the chapters on a lit line under them. The next one is only a block of ice,
//! and nothing unheard is on the page.

use banada_ui::{
    self as kit,
    backdrop,
    buddy::{self as art, Dressed},
    fit::{Arrangement, Button, Fit, Part, Sheet},
    sprite::{Play, Pose},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, CursorIcon, Rect, Sense, Stroke};

use super::{
    super::{story, tale, BuddyUi},
    standing,
    story_art::{self, Age},
    Me,
};

/// What of the story is open: nothing of it is saved.
#[derive(Default)]
pub struct StoryView {
    /// The chapter chosen; `None`: the newest heard.
    part: Option<usize>,
    /// The lit picture.
    beat: usize,
    /// "Play this part" began at this time.
    pub(super) play: Option<f64>,
    /// The picture whose buddy moves, and since when.
    moved: Option<(usize, f64)>,
}

/// How long "Play this part" stays on a picture, and how long a buddy moves.
const EACH: f64 = 3.6;
const MOVE: f64 = 2.0;

/// The most the pictures and the chapters take, and the gap between pictures.
const GAP: f32 = 26.0;
const STOPS: f32 = 1700.0;
/// Under the pictures: from the last line of words to the foot of the page.
const CHAPTERS: f32 = 300.0;

/// Returns how far down the page reaches, in units.
pub(super) fn show(buddy: &mut BuddyUi, ui: &mut egui::Ui, sheet: &Sheet, me: &Me, top: f32) -> f32 {
    let species = me.dressed.buddy.species;
    let Some(story) = story::of(species) else { return top };
    let heard = tale::heard(&me.save.memories, species).min(story.chapters.len());
    if heard == 0 {
        return untold(ui, sheet, me, top);
    }
    let fit = sheet.fit;
    let width = sheet.size.x;
    let small = sheet.arrangement == Arrangement::Small;
    let part = buddy.story.part.filter(|p| *p < heard).unwrap_or(heard - 1);
    let chapter = &story.chapters[part];
    let beats: Vec<String> = chapter.beats.iter().map(|b| b.replace("{name}", &me.save.name)).collect();
    let moves = buddy.moves() && kit::smooth::watched(ui.ctx());
    let time = ui.input(|i| i.time);

    let mut scroll = false;
    if let Some(from) = buddy.story.play {
        let at = ((time - from) / EACH) as usize;
        if at >= beats.len() {
            buddy.story.play = None;
        } else {
            if at != buddy.story.beat {
                (buddy.story.beat, buddy.story.moved, scroll) = (at, Some((at, time)), true);
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(EACH - (time - from) % EACH));
        }
    }

    let painter = ui.painter().clone();
    let number = format!("Part {}", part + 1);
    let label = fit.label(&painter, 0.0, top + 38.0, Align::Min, 19.0, kit::accent(), &number);
    let said = format!("{}'s story, part {}: {}", me.save.name, part + 1, chapter.title);
    let button_wide = 290.0;
    let title = fit.title(&painter, 0.0, top + 106.0, Align::Min, 84.0, width - button_wide - 30.0, chapter.title);
    ui.interact(label.union(title), ui.scope_id().with("story-title"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    let words = if buddy.story.play.is_some() { "Stop" } else { "Play this part" };
    let mut lit = Button::lit(words, &[]);
    let parts = [Part::Words(words)];
    lit.parts = &parts;
    lit.size = 22.0;
    if fit.button(ui, fit.rect(width - button_wide, top + 49.0, button_wide, 74.0), &lit).clicked() {
        if buddy.story.play.take().is_none() {
            (buddy.story.play, buddy.story.beat, buddy.story.moved) = (Some(time), 0, Some((0, time)));
        }
        ui.ctx().request_repaint();
    }

    let columns = if small { 2 } else { beats.len().min(4) };
    let each = (width - GAP * (columns - 1) as f32) / columns as f32;
    let font = text(fit.size(if small { 24.0 } else { 27.0 }));
    let galleys: Vec<_> = beats.iter().map(|b| painter.layout(b.clone(), font.clone(), kit::pal::text_body(), fit.len(each - 16.0))).collect();
    let rows = beats.len().div_ceil(columns);
    // The words of each row take what its longest one does.
    let words_tall: Vec<f32> = galleys.chunks(columns).map(|row| row.iter().map(|g| g.size().y / fit.k).fold(0.0, f32::max).max(110.0) + 26.0).collect();
    let first = top + 166.0;
    let tall = if small { 310.0 } else { (sheet.size.y - first - words_tall.iter().sum::<f32>() / rows as f32 - CHAPTERS).clamp(380.0, 580.0) };
    let mut y = first;
    for (i, (beat, galley)) in beats.iter().zip(galleys).enumerate() {
        if i > 0 && i % columns == 0 {
            y += tall + words_tall[i / columns - 1] + 8.0;
        }
        let x = (i % columns) as f32 * (each + GAP);
        let at = fit.rect(x, y, each, tall);
        let below = words_tall[i / columns];
        let response = ui.interact(fit.rect(x, y, each, tall + below), ui.scope_id().with(("beat", i)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == buddy.story.beat, beat));
        if scroll && i == buddy.story.beat {
            response.scroll_to_me(None);
        }
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        if response.clicked() {
            (buddy.story.play, buddy.story.beat, buddy.story.moved) = (None, i, Some((i, time)));
            ui.ctx().request_repaint();
        }
        let on = i == buddy.story.beat;
        let shot = story_art::of(species, part, i);
        let since = buddy.story.moved.filter(|(at, from)| moves && *at == i && time - from < MOVE).map(|(_, from)| time - from);
        picture(ui, fit, at, &shot, me, i, since);
        let edge = if on || response.hovered() { kit::pal::cyan() } else { kit::look().line };
        backdrop::frame(&painter, at, fit.len(22.0), kit::look().ground, Stroke::new(fit.len(2.0).max(1.0), edge));
        if on {
            fit.card(&painter, at, 22.0, 2.0, edge, 0.8);
        }
        let color = if on { kit::pal::warm_white() } else { kit::pal::text_body() };
        painter.galley_with_override_text_color(fit.pos(x + 8.0, y + tall + 16.0), galley, color);
    }
    let end = y + tall + words_tall[rows - 1];

    chapters(buddy, ui, sheet, me, story, heard, part, end)
}

/// One picture: the place, its things and the buddy. `since`: it has been
/// moving that long.
fn picture(ui: &mut egui::Ui, fit: Fit, at: Rect, shot: &story_art::Shot, me: &Me, beat: usize, since: Option<f64>) {
    let painter = ui.painter().with_clip_rect(at.intersect(ui.clip_rect()));
    backdrop::paint(&painter, at, shot.place);
    let species = me.dressed.buddy.species;
    story_art::things(&painter, at, shot, species);
    let d = story_art::at_age(&me.dressed, shot.age);
    let grown = (at.width() * 0.9).min(at.height() * 0.66).min(fit.len(400.0));
    let size = grown * d.relative_size().clamp(0.68, 1.1) * if shot.iced { 0.72 } else { 1.0 };
    let play = match since {
        // A click cheers it: every other picture with a wave.
        Some(t) => Some((if beat % 2 == 1 && shot.age != Age::Woke { Play::Wave } else { Play::Happy }, t)),
        None => Some((shot.pose, 0.5)),
    };
    if since.is_some() {
        kit::smooth::next(ui.ctx());
    }
    let ground = pos2(at.left() + shot.x * at.width(), at.top() + (backdrop::FEET - shot.up) * at.height());
    let pose = Pose { alpha: if shot.iced { 0.55 } else { 1.0 }, play, ..Pose::default() };
    art::paint_buddy(&painter, &d, standing(&d, ground, size), size, pose);
}

/// What stands for a chapter on the line.
enum Stop {
    Thing(story_art::Thing),
    Young,
}

fn stop(d: &Dressed, chapter: usize) -> Stop {
    use story_art::Thing;
    let species = d.buddy.species;
    let griffin = species == banada_core::buddy::Species::Griffin;
    match chapter {
        0 => Stop::Thing(Thing::Own),
        1 if griffin => Stop::Thing(Thing::Gold),
        1 => Stop::Thing(Thing::Is(Sticker::SnowGlobe)),
        2 => Stop::Young,
        3 => Stop::Thing(Thing::Is(Sticker::Lantern)),
        _ => Stop::Thing(Thing::Is(Sticker::IglooAwake)),
    }
}

/// The heard chapters on the lit line, and the block of ice where more is to
/// come.
#[allow(clippy::too_many_arguments)]
fn chapters(buddy: &mut BuddyUi, ui: &mut egui::Ui, sheet: &Sheet, me: &Me, story: &story::Story, heard: usize, part: usize, end: f32) -> f32 {
    let fit = sheet.fit;
    let width = sheet.size.x;
    let small = sheet.arrangement == Arrangement::Small;
    let painter = ui.painter().clone();
    let line = if small { end + 210.0 } else { (end + 210.0).max(sheet.size.y - 130.0) };
    fit.neon_line(&painter, width * 0.04, width * 0.96, line, 3.0, kit::accent());
    let more = heard < story.chapters.len();
    let count = heard + usize::from(more);
    let gap = if small { 16.0 } else { 40.0 };
    let each = ((width.min(STOPS) - gap * (count - 1) as f32) / count as f32).min(420.0);
    let left = (width - each * count as f32 - gap * (count - 1) as f32) / 2.0;
    let mut spill = 0.0_f32;
    let species = me.dressed.buddy.species;
    for (i, chapter) in story.chapters.iter().enumerate().take(count) {
        let x = left + i as f32 * (each + gap);
        let middle = x + each / 2.0;
        let pic = each.min(200.0);
        if i >= heard {
            let size = vec2(pic.min(112.0), 112.0);
            sticker::paint(&painter, fit.rect(middle - size.x / 2.0, line - 4.0 - size.y, size.x, size.y), Sticker::IceBlock0);
            // What the whole stop says to a screen reader is one label.
            let words = "The next part isn't told yet.";
            let small_words = format!("{} tells it on Home when it's time", me.save.name);
            // Each on one line, a little into the gaps, as drawn; on a small page
            // they wrap.
            let drop = if small {
                let drop = fit.two_lines(&painter, middle, line + 38.0, Align::Center, text_strong, 25.0, kit::pal::muted(), each, words);
                drop + fit.two_lines(&painter, middle, line + 74.0 + drop, Align::Center, text, 19.0, kit::pal::muted(), each, &small_words)
            } else {
                fit.words(&painter, middle, line + 38.0, Align::Center, text_strong, 25.0, 0.0, kit::pal::muted(), each + gap, words);
                fit.words(&painter, middle, line + 74.0, Align::Center, text, 19.0, 0.0, kit::pal::muted(), each + gap, &small_words);
                0.0
            };
            spill = spill.max(drop);
            let response = ui.interact(fit.rect(x, line - 150.0, each, 240.0 + drop), ui.scope_id().with("next-part"), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
            continue;
        }
        let title = chapter.title;
        let response = ui.interact(fit.rect(x, line - 150.0, each, 210.0), ui.scope_id().with(("part", i)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == part, title));
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        if response.clicked() && i != part {
            buddy.story = StoryView { part: Some(i), ..StoryView::default() };
            ui.ctx().request_repaint();
        }
        let on = i == part;
        match stop(&me.dressed, i) {
            Stop::Young => {
                let d = story_art::at_age(&me.dressed, Age::Woke);
                let size = fit.len(pic.min(160.0));
                art::paint_buddy(&painter, &d, standing(&d, fit.pos(middle, line - 2.0), size), size, Pose::default());
            }
            Stop::Thing(thing) => {
                let wide = match thing {
                    story_art::Thing::Gold => pic * 0.72,
                    _ => pic * 0.55,
                };
                let shape = match thing {
                    story_art::Thing::Gold => 200.0 / 90.0,
                    story_art::Thing::Own if species == banada_core::buddy::Species::Griffin => 100.0 / 70.0,
                    story_art::Thing::Own => ratio(story_art::keepsake(species)),
                    story_art::Thing::Is(what) => ratio(what),
                    _ => 1.0,
                };
                let tall = (wide / shape).min(120.0);
                let wide = tall * shape;
                story_art::thing(&painter, fit.rect(middle - wide / 2.0, line - 6.0 - tall, wide, tall), thing, species, 0.0);
            }
        }
        let color = if on { kit::pal::cyan() } else if response.hovered() { kit::pal::text() } else { kit::pal::text_body() };
        spill = spill.max(fit.two_lines(&painter, middle, line + 38.0, Align::Center, text_strong, 27.0, color, each, title));
    }
    line + 96.0 + spill
}

fn ratio(what: Sticker) -> f32 {
    what.size().x / what.size().y
}

/// Nothing told yet: the buddy and the ice on its line.
fn untold(ui: &mut egui::Ui, sheet: &Sheet, me: &Me, top: f32) -> f32 {
    let fit = sheet.fit;
    let width = sheet.size.x;
    let painter = ui.painter().clone();
    const ART: f32 = 400.0;
    let y = top + ((sheet.size.y - top - 640.0) / 2.0).max(20.0);
    let middle = width / 2.0;
    let line = y + ART;
    let d = &me.dressed;
    let size = fit.len(360.0 * d.relative_size().clamp(0.68, 1.1));
    art::paint_buddy(&painter, d, standing(d, fit.pos(middle - 100.0, line - 4.0), size), size, Pose::default());
    let ice = Sticker::IceBlock1;
    let wide = 190.0 * ratio(ice);
    sticker::paint(&painter, fit.rect(middle + 300.0 - wide, line - 196.0, wide, 190.0), ice);
    fit.neon_line(&painter, middle - 320.0, middle + 320.0, line, 3.0, kit::accent());
    let words = format!("{} hasn't told it yet.", me.save.name);
    let title = fit.title(&painter, middle, line + 76.0, Align::Center, 70.0, width, &words);
    ui.interact(title, ui.scope_id().with("untold"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
    let when = format!("{} tells the first part on Home, on your second day together. Every part you've heard is kept here.", me.save.name);
    let more = fit.two_lines(&painter, middle, line + 152.0, Align::Center, text, 26.0, kit::pal::text_body(), width.min(760.0), &when);
    line + 180.0 + more
}
