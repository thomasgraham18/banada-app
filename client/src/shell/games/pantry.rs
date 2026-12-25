//! The Pantry: feed the buddy, fill the treat jar, learn tricks. It is never
//! hungry and never minds waiting; treats are only ever a bit of fun.
//!
//! One stall of neon blocks on a `Fit` sheet (`stall`): Nana Moss, the buddy
//! and the jar on the counter, the tricks and the week on a board beside them,
//! and under the line the treats in the counter's bays (`shelf`). In a small
//! window the tricks and the week come after the treats.

use banada_core::open_games::{shelved, Game};
use banada_core::shells::Shells;
use banada_ui::{
    fit::{self, Arrangement, Button, Part, Sheet, Tail},
    sprite::{Play, Pose},
};
use eframe::egui::{layers::ShapeIdx, Align, Id, LayerId, Order};

use super::*;
use crate::{
    games::economy::{Fed, Trick, TREATS_A_WEEK},
    services::voices::{self, Line},
    shell::buddy::{talk::Dice, tale, tricks},
};

mod shelf;
mod stall;
mod week;
#[cfg(test)]
mod tests;

/// How long it eats, and how long it is glad afterwards, in seconds.
const EATING: f32 = 1.1;
const GLAD: f32 = 2.4;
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
    stall: stall::Stall,
    /// The figures' size, of their usual one.
    grown: f32,
    /// Nana Moss's middle, the buddy's and the jar's, along the counter.
    nana: f32,
    buddy: f32,
    jar: f32,
    /// The board's left edge and width; nothing in a small window.
    board: Option<(f32, f32)>,
}

/// Over Nana Moss's head, for what she says.
const BUBBLE: f32 = 172.0;
/// Between Nana Moss's middle and the buddy's there must be this much, at the
/// usual size, or a long tail lies across her.
const ROOM: f32 = 510.0;
/// A figure's height at its usual size.
const FIGURE: f32 = 450.0;

impl Kitchen {
    fn of(sheet: &Sheet) -> Kitchen {
        let (size, small) = (sheet.size, sheet.arrangement == Arrangement::Small);
        let width = size.x;
        if small {
            let stall = stall::Stall { small, width, line: 610.0, sign: (98.0, 108.0) };
            let grown = ((stall.line - stall.roof() - BUBBLE) / FIGURE).min(width * 0.36 / ROOM).min(0.75);
            return Kitchen { stall, grown, nana: width * 0.17, buddy: width * 0.53, jar: width * 0.84, board: None };
        }
        // Room under the line for the counter and the words under it.
        let line = size.y - 340.0;
        // The stall is only as tall as what is in it: a tall window has more sky.
        let top = (line - 1000.0).max(112.0);
        let stall = stall::Stall { small, width, line, sign: (top, 176.0) };
        let wide = (width * 0.23).min(600.0);
        let board = width - stall.post() - 24.0 - wide;
        let grown = ((line - stall.roof() - BUBBLE) / FIGURE).min(board * 0.39 / ROOM).clamp(0.55, 1.2);
        Kitchen { stall, grown, nana: board * 0.16, buddy: board * 0.55, jar: board * 0.85, board: Some((board, wide)) }
    }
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
        let at = Kitchen::of(sheet);
        let (stall, grown) = (at.stall, at.grown);
        let (width, line, small) = (stall.width, stall.line, stall.small);
        let painter = ui.painter().clone();

        painter.extend(stall.frame(fit));
        // The title on the sign, and what it has to say.
        let (sign, high) = stall.sign;
        let (title, words_at, size, said) = if small { (sign + 38.0, sign + 88.0, 48.0, 22.0) } else { (sign + 66.0, sign + 142.0, 82.0, 29.0) };
        debug_assert!(words_at < sign + high);
        title_of(ui, fit, width / 2.0, title, size, width - 40.0, "What's for dinner?");
        let words = self.says.clone().unwrap_or_else(|| format!("{} watches your hands.", desk.name()));
        fit.words(&painter, width / 2.0, words_at, Align::Center, text, said, 0.0, kit::pal::warm_white(), width - 40.0, &words);
        let roof = stall.roof();
        if !small {
            stall::lantern(&painter, fit, width * 0.62, roof, roof + 56.0, 1.0);
        }
        // The counter is filled in once the treats say how far down they reach.
        let counter = painter.add(egui::Shape::Noop);
        fit.neon_line(&painter, 0.0, width, line, 4.0, kit::pal::amber());

        // Nana Moss.
        let nana = self.nana.get_or_insert_with(|| tale::nana(desk.dressed().buddy.species, &desk.name(), &mut Dice::default())).clone();
        let moves = desk.moves && kit::smooth::watched(ui.ctx());
        let time = ui.input(|i| i.time);
        if moves {
            kit::smooth::next(ui.ctx());
        }
        let foot = line - 4.0;
        // Her model reaches a little under its feet.
        let nana_foot = line - 20.0;
        igloo_art::paint_nana(&painter, time, moves, fit.pos(at.nana, nana_foot), fit.len(23.0 * grown));
        let (bubble_w, words_size) = if small { ((width * 0.36).min(380.0), 19.0) } else { (440.0, 26.0) };
        let tall = fit.bubble_height(&painter, bubble_w, words_size, "Nana Moss", &nana);
        let top = (nana_foot - FIGURE * grown - 30.0 - tall).max(roof - 4.0);
        let left = (at.nana - bubble_w * 0.44).max(stall.post());
        let bubble = fit.bubble(&painter, left, top, bubble_w, words_size, kit::pal::amber(), Tail::Down(((at.nana - left) / bubble_w).clamp(0.1, 0.9)), "Nana Moss", &nana);
        let heard = ui.interact(bubble, ui.scope_id().with("nana-says"), Sense::hover());
        heard.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Nana Moss: {nana}")));

        // The jar on the counter, its number over it.
        let jar = desk.igloo.get().jar;
        let k = grown * 1.05;
        let (place, shapes) = stall::jar(fit, at.jar, line - 2.0, k, jar);
        painter.extend(shapes);
        let over = line - stall::JAR_TALL * k - 16.0;
        fit.text(&painter, at.jar, over - 36.0, Align::Center, text_strong, if small { 44.0 } else { 64.0 }, kit::pal::warm_white(), &jar.to_string());
        fit.label(&painter, at.jar, over - if small { 72.0 } else { 88.0 }, Align::Center, 19.0, kit::pal::amber(), "Treat jar");
        let named = ui.interact(place, ui.scope_id().with("jar"), Sense::hover());
        named.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Treat jar: {jar} in it")));

        // The buddy, on its own feet on the counter.
        let half = width * 0.14;
        let stand = Rect::from_min_max(fit.pos(at.buddy - half, roof), fit.pos(at.buddy + half, line + 16.0));
        self.buddy(ui, fit, desk, stand, fit.pos(at.buddy, foot), fit.len(FIGURE * 1.22 * grown));

        // The board: the tricks and the week.
        if let Some((x, wide)) = at.board {
            self.board(ui, fit, desk, x, wide, roof, line);
        }

        let shelf = self.treats(ui, sheet, desk, &stall, stand, counter);
        let mut end = shelf;
        if small {
            // Side by side under everything.
            let each = (width - 40.0) / 2.0;
            let tricks = self.tricks(ui, fit, desk, 0.0, end, each);
            let week = week::week(ui, fit, desk, each + 40.0, end + 12.0, each);
            end += tricks.max(week + 12.0) + 30.0;
        }
        self.held(ui, fit);
        end
    }

    /// The tricks and the week on a block-edged board that hangs in the stall.
    #[allow(clippy::too_many_arguments)]
    fn board(&mut self, ui: &mut egui::Ui, fit: Fit, desk: &Desk, x: f32, wide: f32, roof: f32, line: f32) {
        const PAD: f32 = 22.0;
        let inner = wide - 2.0 * PAD;
        let tricks = week::tricks_tall(desk);
        let content = tricks + 24.0 + week::week_tall(ui, fit, desk, inner);
        let top = (line - 30.0 - content - 2.0 * PAD).max(roof + 16.0);
        let board = fit.rect(x, top, wide, content + 2.0 * PAD);
        let violet = kit::pal::violet();
        let painter = ui.painter();
        painter.rect_filled(board.translate(fit.vec(9.0, -8.0)), 0.0, violet.gamma_multiply(0.25));
        painter.rect_filled(board, 0.0, kit::look().ground);
        fit.card(painter, board, 0.0, 3.0, violet, 0.6);
        self.tricks(ui, fit, desk, x + PAD, top + PAD, inner);
        week::week(ui, fit, desk, x + PAD, top + PAD + tricks + 24.0, inner);
    }

    /// The buddy, and what it is doing: eating, a trick, a wave.
    fn buddy(&mut self, ui: &mut egui::Ui, fit: Fit, desk: &Desk, stand: Rect, ground: Pos2, big: f32) {
        let dressed = desk.dressed();
        // It stands on the line whatever it wears: an aura hangs over the edge.
        let big = if dressed.buddy.aura.is_some() { big * 0.86 } else { big };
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
