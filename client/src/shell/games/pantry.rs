//! The Pantry: feed the buddy, fill the treat jar, learn tricks. It is never
//! hungry and never minds waiting; treats are only ever a bit of fun.
//!
//! One kitchen on a `Fit` sheet: Nana Moss, the buddy, the jar with its tricks
//! and the week, and under the line the shelf of treats (`shelf`).

use banada_core::open_games::{shelved, Game};
use banada_core::shells::Shells;
use banada_ui::{
    fit::{self, Arrangement, Button, Part, Sheet, Tail},
    sprite::{Play, Pose},
};
use eframe::egui::{Align, Id, LayerId, Order};

use super::*;
use crate::{
    games::economy::{Fed, Trick, TREATS_A_WEEK},
    services::voices::{self, Line},
    shell::buddy::{talk::Dice, tale, tricks},
};

mod shelf;
mod week;
#[cfg(test)]
mod tests;

/// How long it eats, and how long it is glad afterwards, in seconds.
const EATING: f32 = 1.1;
const GLAD: f32 = 2.4;
/// The least room over the line for the buddy, in units, while the tour's
/// arrow needs some of it.
const LEAST_BUDDY: f32 = 380.0;
/// How long a wave hello takes.
const WAVE: f32 = 2.0;

#[derive(Clone, Copy)]
enum Doing {
    /// The treat, and where it set off from.
    Eating(Treat, Pos2),
    Trick(Trick),
    Waving,
}

#[derive(Default)]
pub struct Pantry {
    /// What it does, and since when (egui's clock).
    doing: Option<(Doing, f64)>,
    says: Option<String>,
    /// Nana Moss's line, kept while the page is open.
    nana: Option<String>,
    /// The treat held by the pointer.
    dragging: Option<Treat>,
}

/// Where everything stands, in units.
struct Kitchen {
    small: bool,
    /// Nana Moss's column, and the buddy's: left edge and width.
    nana: (f32, f32),
    middle: (f32, f32),
    /// Where the feet are and the treats' line runs.
    line: f32,
}

impl Kitchen {
    fn of(sheet: &Sheet) -> Kitchen {
        let (size, small) = (sheet.size, sheet.arrangement == Arrangement::Small);
        if small {
            let nana = (size.x * 0.29).min(330.0);
            return Kitchen { small, nana: (0.0, nana), middle: (nana + 24.0, size.x - nana - 24.0), line: 0.0 };
        }
        // .62 of a share, one share, .72 of a share.
        let share = (size.x - 80.0) / 2.34;
        Kitchen { small, nana: (0.0, share * 0.62), middle: (share * 0.62 + 40.0, share), line: size.y - 290.0 }
    }
}

/// The jar, the tricks and the week over each other, `wide` units wide.
fn side_tall(ui: &egui::Ui, fit: Fit, desk: &Desk, wide: f32) -> f32 {
    week::JAR + 36.0 + week::tricks_tall(desk) + 36.0 + week::week_tall(ui, fit, desk, wide)
}

impl Pantry {
    /// The second value: it was fed just now.
    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk) -> (Option<Nav>, bool) {
        let mut nav = None;
        let had = desk.igloo.get().jar;
        voices::pantry(ui.input(|i| i.time));
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            fit::bar_in_margin(ui);
            kit::page_scroll(ui, |ui| {
                let sheet = Fit::page(ui);
                sheet.walls(ui);
                let who = Who::of(desk.settings.get());
                let purse = Purse { save: desk.igloo.get(), change: None };
                nav = top_bar(ui, sheet.fit, sheet.size.x, Page::Pantry, &who, Some(&purse));
                let tall = self.kitchen(ui, &sheet, desk);
                let reach = vec2(ui.available_width(), (sheet.fit.len(tall) - space::XL).max(0.0));
                ui.allocate_rect(Rect::from_min_size(sheet.fit.origin, reach), Sense::hover());
            });
        });
        (nav, desk.igloo.get().jar > had)
    }

    /// The page under the bar. Returns how far down it reaches, in units.
    fn kitchen(&mut self, ui: &mut egui::Ui, sheet: &Sheet, desk: &mut Desk) -> f32 {
        let fit = sheet.fit;
        let mut at = Kitchen::of(sheet);
        let width = sheet.size.x;
        let painter = ui.painter().clone();
        let (mid_x, mid_w) = at.middle;
        let middle = mid_x + mid_w / 2.0;

        // The title and what it has to say.
        let (title, size) = if at.small { (128.0, 62.0) } else { (142.0, 80.0) };
        title_of(ui, fit, middle, title, size, mid_w - 10.0, "What's for dinner?");
        let words = self.says.clone().unwrap_or_else(|| format!("{} watches your hands.", desk.name()));
        let said = title + size * 0.9;
        let more = fit.two_lines(&painter, middle, said, Align::Center, text, 29.0, kit::pal::warm_white(), mid_w - 20.0, &words);
        let under_words = said + more + 30.0;

        if at.small {
            at.line = under_words + 560.0;
        } else {
            // The shelf is taller by the tour's arrow over Feed: up with it all,
            // as far as the buddy can spare, or the page would scroll.
            let side = 102.0 + side_tall(ui, fit, desk, (width - (mid_x + mid_w + 40.0)).min(760.0));
            let up = sheet.size.y - shelf::foot(ui, sheet) + shelf::arrow(ui, fit);
            at.line = (at.line - up).max(under_words + LEAST_BUDDY).max(side).min(at.line);
        }
        let line = at.line;
        let beside = sheet.beside;
        // The shelf's glow and line go first: feet stand on them.
        if !at.small {
            fit.ledge(&painter, -beside, width + beside, line, kit::pal::amber());
        }

        // Nana Moss.
        let (nana_x, nana_w) = at.nana;
        let nana = self.nana.get_or_insert_with(|| tale::nana(desk.dressed().buddy.species, &desk.name(), &mut Dice::default())).clone();
        let moves = desk.moves && kit::smooth::watched(ui.ctx());
        let time = ui.input(|i| i.time);
        if moves {
            kit::smooth::next(ui.ctx());
        }
        let foot = if at.small { line - 30.0 } else { line - 6.0 };
        let (scale, high) = if at.small { (12.5, 250.0) } else { (17.5, 345.0) };
        igloo_art::paint_nana(&painter, time, moves, fit.pos(nana_x + nana_w * 0.46, foot), fit.len(scale));
        let (bubble_w, words_size) = (nana_w.min(640.0), if at.small { 22.0 } else { 26.0 });
        let tall = fit.bubble_height(&painter, bubble_w, words_size, "Nana Moss", &nana);
        let top = (foot - high - 30.0 - tall).max(if at.small { 110.0 } else { 100.0 });
        let bubble = fit.bubble(&painter, nana_x, top, bubble_w, words_size, kit::pal::amber(), Tail::Down(0.44), "Nana Moss", &nana);
        let heard = ui.interact(bubble, ui.scope_id().with("nana-says"), Sense::hover());
        heard.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Nana Moss: {nana}")));

        // The buddy, big, at its place on the line.
        let stand = Rect::from_min_max(fit.pos(mid_x, under_words), fit.pos(mid_x + mid_w, line + 16.0));
        let big = ((line - under_words) * 0.76).min(if at.small { 440.0 } else { 600.0 });
        self.buddy(ui, fit, desk, stand, fit.pos(middle, line - 14.0), fit.len(big));

        // The jar, the tricks and the week.
        let shelf_at = if at.small {
            let each = (width - 40.0) / 2.0;
            let top = line + 40.0;
            let jar = week::jar(ui, fit, desk, 0.0, top);
            let week = week::week(ui, fit, desk, 0.0, top + jar + 36.0, each);
            let tricks = self.tricks(ui, fit, desk, each + 40.0, top, each);
            let under = (jar + 36.0 + week).max(tricks);
            let shelf_at = top + under + 70.0;
            fit.ledge(&painter, 0.0, width, shelf_at, kit::pal::amber());
            shelf_at
        } else {
            let x = mid_x + mid_w + 40.0;
            let wide = (width - x).min(760.0);
            let x = width - wide;
            // Down the middle of the room over the line.
            let content = side_tall(ui, fit, desk, wide);
            let top = (102.0 + (line - 102.0 - content) / 2.0).max(96.0);
            let jar = week::jar(ui, fit, desk, x, top);
            let tricks = self.tricks(ui, fit, desk, x, top + jar + 36.0, wide);
            week::week(ui, fit, desk, x, top + jar + 36.0 + tricks + 36.0, wide);
            line
        };
        let end = self.treats(ui, sheet, desk, shelf_at, stand);
        self.held(ui, fit);
        end
    }

    /// The buddy, and what it is doing: eating, a trick, a wave.
    fn buddy(&mut self, ui: &mut egui::Ui, fit: Fit, desk: &Desk, stand: Rect, ground: Pos2, big: f32) {
        let dressed = desk.dressed();
        // An aura hangs under the feet: up and smaller, clear of the shelf.
        let (ground, big) = if dressed.buddy.aura.is_some() { (ground - vec2(0.0, big * 0.14), big * 0.76) } else { (ground, big) };
        // Smaller while young, but never lost in its place.
        let size = big * (0.4 + 0.6 * dressed.relative_size().min(1.0));
        let full = size / dressed.relative_size();
        let time = ui.input(|i| i.time);
        let mut place = ground;
        let mut pose = Pose::default();
        let mut treat_at = None;

        let response = ui.interact(stand, ui.scope_id().with("pantry-buddy"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, desk.moves, format!("Pet {}", desk.name())));
        if desk.moves && self.doing.is_none() && response.on_hover_cursor(CursorIcon::Grab).clicked() {
            self.doing = Some((Doing::Waving, time));
        }
        // A treat held over it.
        let over = self.dragging.is_some() && ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| stand.contains(p));
        if over {
            fit::pool(ui.painter(), ground - vec2(0.0, size * 0.45), Vec2::splat(size * 0.6), kit::pal::amber().gamma_multiply(0.3));
        }

        if let Some((doing, since)) = self.doing {
            let t = (time - since) as f32;
            let over = match doing {
                Doing::Eating(treat, from) => {
                    let (eyes, _) = art::eyes(&dressed);
                    if t < 0.45 {
                        // From where it was let go into its mouth, just under the eyes.
                        let mouth = pos2(ground.x + (eyes.x - 0.5) * size + size * 0.1, ground.y - (0.93 - eyes.y) * size);
                        let k = t / 0.45;
                        let arc = vec2(0.0, -fit.len(110.0) * (k * std::f32::consts::PI).sin());
                        treat_at = Some((treat, from.lerp(mouth, k) + arc, 1.0 - k * 0.5));
                    } else if t < EATING {
                        // Chewing.
                        let chew = ((t - 0.45) * 22.0).sin() * 0.05;
                        pose.scale = vec2(1.0 - chew * 0.6, 1.0 + chew);
                    } else {
                        // Two glad hops.
                        let k = (t - EATING) / (GLAD - EATING);
                        place.y -= size * 0.07 * ((k * 2.0).fract() * std::f32::consts::PI).sin() * (1.0 - k * 0.4);
                    }
                    t > GLAD
                }
                Doing::Trick(trick) => {
                    let (shift, trick) = tricks::at(trick, t / tricks::LENGTH);
                    // Kept to its own column.
                    place += shift * size * 0.6;
                    pose = trick;
                    t > tricks::LENGTH
                }
                Doing::Waving => {
                    pose.play = Some((Play::Wave, f64::from(t)));
                    t > WAVE
                }
            };
            if over || !desk.moves {
                self.doing = None;
            } else {
                ui.ctx().request_repaint();
            }
        }
        art::paint_stage(ui.painter(), &dressed, buddy::standing(&dressed, place, size), full, pose, buddy::alive(ui, &dressed, desk.moves));
        if let Some((treat, at, shrunk)) = treat_at {
            let side = fit.len(120.0) * shrunk;
            igloo_art::paint_food(ui.painter(), Rect::from_center_size(at, Vec2::splat(side)), food(treat), true);
        }
    }

    /// The treat under the pointer while it is dragged.
    fn held(&self, ui: &egui::Ui, fit: Fit) {
        let Some(treat) = self.dragging else { return };
        let Some(at) = ui.input(|i| i.pointer.latest_pos()) else { return };
        let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("pantry-held")));
        igloo_art::paint_food(&painter, Rect::from_center_size(at, fit.vec(170.0, 160.0)), food(treat), true);
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    }

    /// `from`: where the treat sets off.
    fn feed(&mut self, ui: &egui::Ui, treat: Treat, from: Pos2, desk: &mut Desk) {
        let favourite = favourite(desk.settings.get());
        let Some(mut fed) = desk.igloo.update(|s| economy::feed(s, treat, favourite)) else { return };
        let name = desk.name();
        // Another PC may have given this week's.
        fed.bonus = fed.bonus && buddy::treated(desk.settings, desk.notes);
        if let Some(trick) = fed.learned {
            desk.notes.push(
                Level::Success,
                format!("{name} learned a trick: {}", trick.label()),
                "It shows it on Home now and then, or in the Pantry when you ask.",
            );
        }
        self.says = Some(match fed {
            Fed { learned: Some(trick), .. } => format!("{name} learned something new: the {}!", trick.label().to_lowercase()),
            Fed { found_favourite: true, .. } => format!("That's it! {} is {name}'s favourite.", treat.label()),
            Fed { bonus: true, .. } => format!("{name} feels a whole day older."),
            _ if treat == favourite => format!("{name}'s favourite. Gone before it hit the ice."),
            _ => match (treat, desk.igloo.get().jar % 3) {
                (Treat::Jelly, _) => format!("{name} glows a little for a moment."),
                (_, 0) => format!("{name} is very happy with that."),
                (_, 1) => "Crunch. Gone.".to_owned(),
                _ => format!("{name} looks at you, then at the shelf, then at you."),
            },
        });
        let time = ui.input(|i| i.time);
        // On the tour the buddy has its say first, in its own voice.
        if desk.settings.get().buddy.tour.is_none() {
            voices::hunter(Line::Gabagool, 6, time);
            voices::ellie(Line::Churu, 6, time);
        }
        voices::say(voices::of(buddy::of(desk.settings.get()).buddy.species), Line::Fed, time);
        self.doing = Some((Doing::Eating(treat, from), time));
        ui.ctx().request_repaint();
    }

    /// Not while it still chews.
    fn ready(&self, time: f64) -> bool {
        !matches!(self.doing, Some((Doing::Eating(..), since)) if time - since < f64::from(EATING))
    }
}

/// The page's title, named for screen readers and tests.
fn title_of(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, units: f32, most: f32, words: &str) {
    let rect = fit.title(ui.painter(), x, y, Align::Center, units, most, words);
    let response = ui.interact(rect, ui.scope_id().with("title"), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}
