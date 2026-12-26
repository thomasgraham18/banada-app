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
    PAGE_MARGIN_TOP, TITLE_BAR_HEIGHT,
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
const BUBBLE: f32 = 206.0;
/// Between what she says and her horns.
const OVER_HORNS: f32 = 48.0;
/// Units Nana stands further in, so that her horn never crosses the post.
const CLEAR_OF_POST: f32 = 22.0;
/// How far down a small page goes under the line.
const UNDER_LINE: f32 = 660.0;
/// Between Nana Moss's middle and the buddy's there must be this much, at the
/// usual size, or a long tail lies across her.
const ROOM: f32 = 570.0;
/// A figure's height at its usual size.
const FIGURE: f32 = 450.0;

impl Kitchen {
    fn of(sheet: &Sheet, window: Rect, foot: f32) -> Kitchen {
        let (size, small) = (sheet.size, sheet.arrangement == Arrangement::Small);
        let width = size.x;
        if small {
            // A tall window has a taller stall, not an empty foot.
            let spare = (sheet.shown - 610.0 - UNDER_LINE).clamp(0.0, 460.0);
            let stall = stall::Stall { small, width, line: 610.0 + spare, sign: (98.0, 108.0 + spare * 0.12), counter: 0.0 };
            let grown = ((stall.line - stall.roof() - BUBBLE) / FIGURE).min(width * 0.36 / ROOM).min(1.0);
            return Kitchen { stall, grown, nana: width * 0.17, buddy: width * 0.53, jar: width * 0.84, board: None };
        }
        // The line and the sign stand where the approved drawing has them. It
        // is measured in its own units (`u` points) from the window's top, not
        // from the sheet's.
        let (wide_room, high_room) = (window.width(), foot - window.top());
        let side = if wide_room >= 2600.0 && high_room >= 1200.0 { 272.0 } else { 240.0 };
        let u = ((wide_room - side) / 1600.0).min((high_room - 36.0) / 1000.0).clamp(0.78, 1.3);
        let high = (high_room - 36.0) / u;
        // A tall window has more sky.
        let sky = (high - 1000.0).max(0.0) * 0.45;
        let drawn_line = if sky > 0.0 { 718.0 + sky } else { high - 282.0 };
        let short = high < 960.0;
        let drawn_sign = if short { 96.0 } else { 108.0 } + sky * 0.6;
        // From the drawing's units to this sheet's.
        let top_of_page = window.top() + TITLE_BAR_HEIGHT + PAGE_MARGIN_TOP;
        let here = |y: f32| (window.top() + 36.0 + y * u - top_of_page) / sheet.fit.k;
        let line = here(drawn_line);
        let sign = (here(drawn_sign).max(112.0), (if short { 96.0 } else { 112.0 }) * u / sheet.fit.k);
        let stall = stall::Stall { small, width, line, sign, counter: 232.0 * u / sheet.fit.k };
        let wide = (width * 0.23).min(600.0);
        let board = width - stall.post() - 24.0 - wide;
        let grown = ((line - stall.roof() - BUBBLE) / FIGURE).min(board * 0.39 / ROOM).clamp(0.55, 1.2);
        Kitchen { stall, grown, nana: board * 0.16 + CLEAR_OF_POST, buddy: board * 0.55, jar: board * 0.85, board: Some((board, wide)) }
    }
}

/// The board's margin round the tricks and the week.
const PAD: f32 = 22.0;

/// How tall the board is at this width.
fn board_tall(ui: &egui::Ui, fit: Fit, desk: &Desk, wide: f32) -> f32 {
    week::tricks_tall(desk) + 24.0 + week::week_tall(ui, fit, desk, wide - 2.0 * PAD) + 2.0 * PAD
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
        let window = ui.ctx().content_rect();
        let mut at = Kitchen::of(sheet, window, window.bottom().min(ui.clip_rect().bottom()));
        // A board too tall for the drawn stall (a long name, a low window):
        // the sign goes up as far as it may, then the line goes down.
        if let Some((_, wide)) = at.board {
            let need = board_tall(ui, fit, desk, wide) + 46.0;
            let short = need - (at.stall.line - at.stall.roof());
            if short > 0.0 {
                let up = short.min(at.stall.sign.0 - 112.0).max(0.0);
                at.stall.sign.0 -= up;
                at.stall.line += short - up;
            }
            // The counter is taller by the tour's arrow over Feed: up with the
            // line, as far as the board can spare, or the page would scroll.
            let up = sheet.size.y - shelf::page_foot(ui, sheet) + shelf::arrow(ui, fit);
            if up > 0.0 {
                let line = at.stall.line;
                at.stall.line = (line - up).max(at.stall.roof() + need).min(line);
                at.grown = at.grown.min((at.stall.line - at.stall.roof() - BUBBLE) / FIGURE);
            }
        }
        let (stall, grown) = (at.stall, at.grown);
        let (width, line, small) = (stall.width, stall.line, stall.small);
        let painter = ui.painter().clone();

        painter.extend(stall.frame(fit));
        // The title on the sign, and what it has to say.
        let (sign, high) = stall.sign;
        // The words shrink with a sign that is lower than 176 units.
        let tight = (high / 176.0).min(1.0);
        let (title, words_at, size, said) = if small { (sign + high * 0.36, sign + high * 0.81, high * 0.44, 22.0) } else { (sign + 66.0 * tight, sign + 142.0 * tight, 82.0 * tight, 29.0 * tight) };
        debug_assert!(words_at < sign + high);
        title_of(ui, fit, width / 2.0, title, size, width - 40.0, "What's for dinner?");
        let words = self.says.clone().unwrap_or_else(|| format!("{} watches your hands.", desk.name()));
        fit.words(&painter, width / 2.0, words_at, Align::Center, text, said, 0.0, kit::pal::warm_white(), width - 40.0, &words);
        let roof = stall.roof();
        if !small {
            stall::lantern(&painter, fit, width * 0.62, roof, roof + 56.0, 1.0);
        } else if line - roof > 620.0 {
            // A tall stall has room for one on a long cord.
            stall::lantern(&painter, fit, width * 0.66, roof, roof + (line - roof) * 0.24, 1.6);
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
        // Its outline stands clear of the words on the counter.
        let foot = if small { line - 4.0 } else { line - 16.0 };
        // Her model reaches a little under its feet.
        let nana_foot = line - 20.0;
        let (bubble_w, words_size) = if small { ((width * 0.36).min(380.0), 19.0) } else { (540.0, 26.0) };
        let tall = fit.bubble_height(&painter, bubble_w, words_size, "Nana Moss", &nana);
        // A long line in a low stall: she stands a little smaller under it.
        let hers = grown.min((nana_foot - (roof + 8.0) - tall - OVER_HORNS) / FIGURE);
        igloo_art::paint_nana(&painter, time, moves, fit.pos(at.nana, nana_foot), fit.len(23.0 * hers));
        let top = (nana_foot - FIGURE * hers - OVER_HORNS - tall).max(roof + 8.0);
        let left = (at.nana - bubble_w * 0.44).max(stall.post() * 1.3 + 14.0);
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
        let inner = wide - 2.0 * PAD;
        let tricks = week::tricks_tall(desk);
        let high = board_tall(ui, fit, desk, wide);
        let top = (line - 30.0 - high).max(roof + 16.0);
        let board = fit.rect(x, top, wide, high);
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
        let time = buddy::alive(ui, &dressed, desk.moves);
        // The solid outline of the approved drawing, as Nana Moss has.
        banada_ui::buddy3d::solid_edge(ui.ctx(), || art::paint_stage(ui.painter(), &dressed, buddy::standing(&dressed, place, size), full, pose, time));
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
        let dressed = buddy::of(desk.settings.get());
        let voice = voices::mine(&dressed.buddy, dressed.stage, desk.settings.get().buddy.voice);
        voices::say(voice, Line::Fed, time);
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
