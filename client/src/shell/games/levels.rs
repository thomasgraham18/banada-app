//! Levels: the page, and the emblem that stands for one beside a name. The
//! rules are in `crate::games::levels`.

use banada_core::{
    buddy::{Species, Standing},
    ranks::{self, Branch, Envelope},
    shells::Shells,
};
use banada_ui::{badge, fit::LEAST_TEXT};
use eframe::egui::{FontId, Galley};
use std::{sync::Arc, time::Duration};

mod scene;

use super::*;
use crate::games::levels::{self as rules, Rank, PRESTIGES, TOP};

/// What `standing` is ranked as.
pub(in crate::shell) fn rank_of(standing: &Standing) -> Rank {
    Rank { level: standing.level, prestige: standing.prestige, master: standing.master }
}

/// The number said beside the emblem: after the last prestige, the levels
/// counted since.
fn number(rank: &Rank) -> u32 {
    if rank.is_master() { rank.master } else { rank.level() }
}

/// "Level 23", "Prestige 4 · Level 23", "Prestige Master, 187 levels".
pub(in crate::shell) fn words(standing: &Standing) -> String {
    let r = rank_of(standing);
    match () {
        _ if r.is_master() => format!("Prestige Master, {}", kit::plural(r.master as usize, "level")),
        _ if r.prestige() > 0 => format!("Prestige {} · Level {}", r.prestige(), r.level()),
        _ => format!("Level {}", r.level()),
    }
}

/// The badge of `rank`, as large as fits `rect`: the beast of its prestige in
/// the frame of its level (`banada_ui::badge`). From `badge::SMALL` it has
/// the number in its foot.
pub(in crate::shell) fn emblem(painter: &Painter, rect: Rect, rank: &Rank) {
    moving_emblem(painter, rect, rank, None);
}

/// `emblem`, with the Master's head turning at `time`.
fn moving_emblem(painter: &Painter, rect: Rect, rank: &Rank, time: Option<f64>) {
    let size = rect.width().min(rect.height());
    let master = rank.is_master();
    let tier = badge::tier(rank.level(), master);
    let beast = badge::beast(rank.prestige());
    badge::paint(painter, rect, beast, tier, time.filter(|_| master));
    if size >= badge::SMALL {
        // The Master's number can be long: it shrinks to fit the foot, and
        // is left off where that would be too small to read.
        let unit = size / 200.0;
        let n = number(rank).to_string();
        let color = badge::number_color(tier);
        let tall = (badge::NUMBER_TALL * unit).max(LEAST_TEXT);
        let wide = badge::NUMBER_WIDE * unit;
        let galley = painter.layout_no_wrap(n.clone(), kit::mono_bold(tall), color);
        let tall = tall * (wide / galley.size().x).min(1.0);
        if tall < LEAST_TEXT {
            return;
        }
        let galley = painter.layout_no_wrap(n, kit::mono_bold(tall), color);
        let middle = rect.center() + vec2(0.0, badge::NUMBER_AT * unit);
        painter.galley(middle - galley.size() / 2.0, galley, color);
    }
}

/// The space between a rank and the name it stands before.
const GAP: f32 = 5.0;

/// What stands before a friend's buddy's name: the rank as it is said, or,
/// once an envelope is opened, a black bar. Ask `width` first: a name is
/// never cut to make room for its rank.
pub(in crate::shell) struct RankMark {
    word: Arc<Galley>,
    /// Classified: the unit its bar tells of.
    unit: Option<&'static str>,
    color: Color32,
}

pub(in crate::shell) fn rank_mark(painter: &Painter, species: Species, standing: &Standing, font: FontId, color: Color32) -> RankMark {
    let branch = Branch::of(species);
    let unit = standing.envelope.filter(|_| rank_of(standing).is_master()).map(|e| e.unit(branch));
    // The bar is about five letters long.
    let word = if unit.is_some() { "nnnnn" } else { branch.spoken(ranks::level_of(standing)) };
    RankMark { word: painter.layout_no_wrap(word.to_owned(), font, color), unit, color }
}

impl RankMark {
    /// With the space after it.
    pub fn width(&self) -> f32 {
        self.word.size().x + GAP
    }

    /// Returns the bar, if it is one, for `classified_hover`.
    pub fn paint(&self, painter: &Painter, left_middle: Pos2) -> Option<(Rect, &'static str)> {
        let size = self.word.size();
        let Some(unit) = self.unit else {
            painter.galley(left_middle - vec2(0.0, size.y / 2.0), self.word.clone(), self.color);
            return None;
        };
        let bar = Rect::from_min_size(left_middle - vec2(0.0, size.y * 0.36), vec2(size.x, size.y * 0.72));
        classified_bar(painter, bar);
        Some((bar, unit))
    }
}

/// Black, with a faint edge so that it shows on a dark ground too.
fn classified_bar(painter: &Painter, bar: Rect) {
    painter.rect_filled(bar, 0, Color32::BLACK);
    painter.rect_stroke(bar, 0, Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.6)), egui::StrokeKind::Inside);
}

/// What pointing at a black bar says. Call it after whatever lies under it.
pub(in crate::shell) fn classified_hover(ui: &egui::Ui, bar: Option<(Rect, &'static str)>) {
    let Some((rect, unit)) = bar else { return };
    let words = format!("Rank: classified. {unit}");
    let response = ui.interact(rect, ui.scope_id().with(("classified", rect.left() as i32, rect.top() as i32)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words.clone()));
    response.on_hover_text(words);
}

/// The page's lines about the buddy's service: branch and rank, the title
/// kept from prestige 5, the unit, and, with `next`, what comes next.
pub(in crate::shell) fn service(ui: &mut egui::Ui, standing: &Standing, species: Species, next: bool) {
    let branch = Branch::of(species);
    let rank = rank_of(standing);
    let level = ranks::level_of(standing);
    let strong = |words: &str, color: Color32| RichText::new(words).font(text_strong(15.0)).color(color);
    match standing.envelope {
        None => {
            ui.label(strong(&format!("{} · {}", branch.label(), branch.rank(level)), kit::pal::warm_white()));
        }
        Some(envelope) => {
            let font = text_strong(15.0);
            let words = ui.painter().layout_no_wrap(format!("{} · ", branch.label()), font.clone(), kit::pal::warm_white());
            let mark = rank_mark(ui.painter(), species, standing, font, kit::pal::warm_white());
            let (row, _) = ui.allocate_exact_size(vec2(words.size().x + mark.width() - GAP, words.size().y), Sense::hover());
            ui.painter().galley(row.min, words.clone(), kit::pal::warm_white());
            let bar = mark.paint(ui.painter(), row.left_center() + vec2(words.size().x, 0.0));
            classified_hover(ui, bar);
            ui.label(strong(envelope.unit(branch), kit::pal::mint()));
        }
    }
    if rank.prestige() >= ranks::TITLE_FROM {
        ui.label(strong(branch.title(), kit::pal::amber()));
    }
    if let Some((name, at)) = branch.next(level).filter(|_| next && !rank.is_master()) {
        ui.label(RichText::new(format!("Next rank: {name} at level {at}")).font(text(14.0)).color(kit::pal::muted()));
    }
}

/// The emblem (`size` across) and the level beside a name. Returns how wide
/// it is; `rank_tag_width` says so beforehand.
pub(in crate::shell) fn rank_tag(painter: &Painter, left_middle: Pos2, size: f32, standing: &Standing) -> f32 {
    let rank = rank_of(standing);
    emblem(painter, Rect::from_min_size(left_middle - vec2(0.0, size / 2.0), Vec2::splat(size)), &rank);
    let galley = painter.layout_no_wrap(number(&rank).to_string(), mono(size * 0.55), kit::pal::text());
    let wide = size + 3.0 + galley.size().x;
    painter.galley(pos2(left_middle.x + size + 3.0, left_middle.y - galley.size().y / 2.0), galley, kit::pal::text());
    wide
}

pub(in crate::shell) fn rank_tag_width(painter: &Painter, size: f32, standing: &Standing) -> f32 {
    let galley = painter.layout_no_wrap(number(&rank_of(standing)).to_string(), mono(size * 0.55), kit::pal::text());
    size + 3.0 + galley.size().x
}

/// What was pressed on the small card on the buddy's page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press {
    /// Buy one level, right there.
    Buy,
    /// The whole Levels page.
    Open,
}

/// How long the flash after a new level lasts, in seconds.
const FLASH: f64 = 0.9;

/// The level as a small card: the emblem with snow glinting around it, the
/// way to the top, and a button for the next one. Tall beside the traits, or
/// a low strip where the page is narrow. `moves`: things may move.
pub fn card(ui: &mut egui::Ui, rect: Rect, save: &IglooSave, moves: bool) -> Option<Press> {
    let rank = save.rank;
    let tall = rect.height() > 160.0;
    let id = ui.scope_id().with("level-card");
    let moves = moves && kit::smooth::watched(ui.ctx());
    let time = if moves { ui.input(|i| i.time) } else { 0.0 };
    // A new level flashes, once.
    let now = ui.input(|i| i.time);
    let (was, since) = ui.data(|d| d.get_temp::<(Rank, f64)>(id)).unwrap_or((rank, -FLASH));
    let since = if was == rank { since } else { now };
    ui.data_mut(|d| d.insert_temp(id, (rank, since)));
    let flash = if moves { (1.0 - (now - since) / FLASH).clamp(0.0, 1.0) as f32 } else { 0.0 };
    if moves {
        ui.ctx().request_repaint_after(Duration::from_secs_f64(if flash > 0.0 { 1.0 / 30.0 } else { 0.1 }));
    }

    let response = ui.interact(rect, id.with("open"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "All about levels"));
    let gold = kit::pal::amber();
    let painter = ui.painter();
    painter.rect_filled(rect, kit::radius::BUTTON, gold.gamma_multiply(0.05 + 0.18 * flash));
    let lit = if response.hovered() { 1.0 } else { 0.7 };
    kit::paint::neon_rect(painter, rect, 1.0 + flash, gold.gamma_multiply(lit), 0.3 + 0.7 * flash);

    let size = if tall { 72.0 } else { rect.height() - 16.0 };
    let centre = if tall { pos2(rect.center().x, rect.top() + 18.0 + size / 2.0) } else { pos2(rect.left() + 16.0 + size / 2.0, rect.center().y) };
    // Glints of snow around the emblem, turning slowly.
    let turn = (time * 0.35) as f32;
    for i in 0..6 {
        let at = centre + Vec2::angled(turn + i as f32 * std::f32::consts::TAU / 6.0) * (size * (0.6 + 0.12 * flash));
        let glint = 0.5 + 0.5 * ((time * 2.0) as f32 + i as f32 * 2.1).sin();
        let long = (size * 0.035 + 2.5 * glint) * (1.0 + flash);
        let stroke = Stroke::new(1.2, gold.gamma_multiply(0.35 + 0.65 * glint));
        painter.line_segment([at - vec2(long, 0.0), at + vec2(long, 0.0)], stroke);
        painter.line_segment([at - vec2(0.0, long), at + vec2(0.0, long)], stroke);
    }
    emblem(painter, Rect::from_center_size(centre, Vec2::splat(size * (1.0 + 0.08 * flash))), &rank);

    let title = if rank.is_master() { "Prestige Master".to_owned() } else { format!("Level {}", rank.level()) };
    // Where the words and the button go: under the emblem, or beside it.
    let words = if tall {
        Rect::from_min_max(pos2(rect.left() + 10.0, centre.y + size / 2.0 + 10.0), rect.max - vec2(10.0, 4.0))
    } else {
        Rect::from_min_max(pos2(centre.x + size / 2.0 + 24.0, rect.top() + 6.0), rect.max - vec2(12.0, 6.0))
    };
    let mut press = response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("All about levels").clicked().then_some(Press::Open);
    let layout = if tall { egui::Layout::top_down(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.scope_builder(egui::UiBuilder::new().max_rect(words).layout(layout), |ui| {
        ui.spacing_mut().item_spacing = vec2(space::M, 4.0);
        ui.label(RichText::new(title).font(text_strong(22.0)).color(kit::pal::warm_white()));
        if !rank.is_master() {
            let (bar, _) = ui.allocate_exact_size(vec2(if tall { words.width() - 16.0 } else { 90.0 }, 6.0), Sense::hover());
            ui.painter().line_segment([bar.left_center(), bar.right_center()], Stroke::new(3.0, kit::look().track));
            let full = rank.level() as f32 / TOP as f32;
            kit::paint::neon_line(ui.painter(), vec![bar.left_center(), bar.left_center() + vec2(bar.width() * full, 0.0)], 3.0, gold);
        }
        if rules::can_prestige(save) {
            if kit::primary_button(ui, "Prestige ready", true) {
                press = Some(Press::Open);
            }
            return;
        }
        let price = rules::next_price(save).unwrap_or(Shells::MAX);
        let can = save.shells >= price;
        if kit::secondary_button(ui, "Level up", can) {
            press = Some(Press::Buy);
        }
        let cost = if can { format!("Costs {} shells", price.short()) } else { format!("Need {} shells", price.short()) };
        ui.label(RichText::new(cost).font(text(13.0)).color(kit::pal::muted()));
    });
    press
}

#[derive(Default)]
pub struct Levels {
    /// The page asks "really?" before a prestige.
    confirming: bool,
    /// Mr. Walrus's two envelopes, while a Master is at them.
    scene: scene::Envelopes,
}

impl Levels {
    pub fn left(&mut self) {
        self.confirming = false;
        self.scene = Default::default();
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk) -> Option<Nav> {
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                let who = Who::of(desk.settings.get());
                nav = header(ui, Page::Levels, "For showing off", "Levels", desk.igloo.get(), &who);
                // Emblem beside the buttons where there is room, above them where not.
                let wide = ui.available_width() >= 900.0;
                let width = ui.available_width().min(if wide { 900.0 } else { 560.0 });
                let side = (ui.available_width() - width) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        if self.scene.plays(ui, desk) {
                            kit::card(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical_centered(|ui| self.scene.show(ui, desk));
                            });
                            ui.add_space(space::M);
                        }
                        kit::card(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if wide {
                                ui.horizontal(|ui| {
                                    let half = (ui.available_width() - space::XL) / 2.0;
                                    ui.spacing_mut().item_spacing.x = space::XL;
                                    ui.vertical(|ui| {
                                        ui.set_width(half);
                                        ui.vertical_centered(|ui| {
                                            ui.add_space(space::M);
                                            Levels::badge(ui, desk, 260.0);
                                        });
                                    });
                                    ui.vertical(|ui| {
                                        ui.set_width(half);
                                        ui.vertical_centered(|ui| self.words(ui, desk));
                                    });
                                });
                            } else {
                                ui.vertical_centered(|ui| {
                                    Levels::badge(ui, desk, if ui.ctx().content_rect().height() >= 760.0 { 240.0 } else { 160.0 });
                                    ui.add_space(space::S);
                                    self.words(ui, desk);
                                });
                            }
                        });
                    });
                });
            });
        });
        nav
    }

    fn badge(ui: &mut egui::Ui, desk: &Desk, size: f32) {
        let rank = desk.igloo.get().rank;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        // The Master's head turns, where the page may move.
        let time = (rank.is_master() && desk.moves && kit::smooth::watched(ui.ctx())).then(|| ui.input(|i| i.time));
        if time.is_some() && ui.is_rect_visible(rect) {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(1.0 / badge::FRAMES));
        }
        moving_emblem(ui.painter(), rect, &rank, time);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Your emblem"));
    }

    fn words(&mut self, ui: &mut egui::Ui, desk: &mut Desk) {
        let save = desk.igloo.get().clone();
        let rank = save.rank;
        let muted = |ui: &mut egui::Ui, words: &str| {
            ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::muted()));
        };
        let title = match () {
            _ if rank.is_master() => words(&rules::standing(&save)),
            _ => format!("Level {}", rank.level()),
        };
        ui.label(RichText::new(title).font(text_strong(24.0)).color(kit::pal::warm_white()));
        if !rank.is_master() {
            if rank.prestige() > 0 {
                ui.label(RichText::new(format!("Prestige {}", rank.prestige())).font(text_strong(15.0)).color(kit::pal::amber()));
            }
            ui.add_space(space::XS);
            let (bar, _) = ui.allocate_exact_size(vec2(280.0_f32.min(ui.available_width()), 6.0), Sense::hover());
            ui.painter().line_segment([bar.left_center(), bar.right_center()], Stroke::new(3.0, kit::look().track));
            let full = rank.level() as f32 / TOP as f32;
            kit::paint::neon_line(ui.painter(), vec![bar.left_center(), bar.left_center() + vec2(bar.width() * full, 0.0)], 3.0, kit::accent());
            muted(ui, &format!("{} of {TOP}", rank.level()));
        }
        ui.add_space(space::S);
        service(ui, &rules::standing(&save), Who::of(desk.settings.get()).dressed.buddy.species, true);
        ui.add_space(space::M);
        if rules::can_prestige(&save) {
            self.prestige(ui, desk);
        } else {
            self.confirming = false;
            let one = rules::next_price(&save).unwrap_or(Shells::MAX);
            let label = format!("Buy one level · {} shells", one.words());
            if kit::secondary_button(ui, &label, save.shells >= one) {
                desk.igloo.update(|s| rules::buy(s, 1));
            }
            ui.add_space(space::XS);
            let most = rules::most(&save);
            let label = match rules::price_for(&save, most).filter(|_| most > 0) {
                Some(price) => format!("Buy as many as I can ({most}) · {} shells", price.words()),
                None => "Buy as many as I can (0)".to_owned(),
            };
            if kit::primary_button(ui, &label, most > 0) {
                desk.igloo.update(|s| rules::buy(s, most));
            }
        }
        ui.add_space(space::M);
        muted(ui, "Levels are only for showing off.");
    }

    /// At the top of a climb: the button, then "really?" in its place.
    fn prestige(&mut self, ui: &mut egui::Ui, desk: &mut Desk) {
        let now = desk.igloo.get().rank.prestige();
        if !self.confirming {
            if kit::primary_button(ui, "Prestige", true) {
                self.confirming = true;
            }
            return;
        }
        let prices = if now + 1 < PRESTIGES {
            "Levels will cost ten million times more than before."
        } else {
            "This is the last prestige. After it every level costs the same."
        };
        for words in [
            format!("Prestige {}: back to level 1, with a new emblem.", now + 1),
            format!("Your village earns 10% more for good (now +{}%).", now * 10),
            prices.to_owned(),
            "Your shells, your village and your Snow Market things stay as they are.".to_owned(),
        ] {
            ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::text()));
        }
        ui.add_space(space::S);
        kit::centred_row(ui, "prestige", |ui| {
            if kit::primary_button(ui, "Yes, prestige", true) {
                desk.igloo.update(rules::prestige);
                self.confirming = false;
            }
            if kit::secondary_button(ui, "Not yet", true) {
                self.confirming = false;
            }
        });
    }
}

#[cfg(debug_assertions)]
impl Levels {
    /// `level-<n>`, `prestige-<n>`, `master-<n>`, `level-confirm` and, for a
    /// Master, `envelopes` (past his words), `envelope-ask`, `envelope-maple`
    /// or `envelope-eagle` in
    /// `BANADA_BUDDY_PREVIEW`: a rank for a picture, with shells to spend.
    pub fn preview(&mut self, words: &[&str], igloo: &mut Igloo) -> bool {
        let number = |key: &str| words.iter().find_map(|w| w.strip_prefix(key)?.parse::<u32>().ok());
        let (level, prestige, master) = (number("level-"), number("prestige-"), number("master-"));
        let confirm = words.contains(&"level-confirm");
        if level.is_none() && prestige.is_none() && master.is_none() && !confirm {
            return false;
        }
        igloo.update(|s| {
            s.rank = Rank { level: if confirm { TOP } else { level.unwrap_or(1) }, prestige: prestige.unwrap_or(if master.is_some() { PRESTIGES } else { 0 }), master: master.unwrap_or(0) };
            s.shells = Shells::from(40_000u32).max(s.shells);
            s.envelope = [("envelope-maple", Envelope::Maple), ("envelope-eagle", Envelope::Eagle)].into_iter().find(|(word, _)| words.contains(word)).map(|(_, e)| e);
        });
        self.scene = scene::Envelopes::preview(words);
        self.confirming = confirm;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_for_a_rank() {
        let of = |level, prestige, master| words(&Standing { level, prestige, master, ..Standing::default() });
        assert_eq!([of(23, 0, 0), of(1, 4, 0), of(1, 10, 187)], ["Level 23", "Prestige 4 · Level 1", "Prestige Master, 187 levels"]);
    }

    #[test]
    fn what_stands_before_a_name() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let mark = |species, standing: Standing| rank_mark(ui.painter(), species, &standing, text_strong(14.0), Color32::WHITE);
            let at = |level, prestige, envelope| Standing { level, prestige, envelope, ..Standing::default() };
            let chief = mark(Species::Kraken, at(14, 0, None));
            assert_eq!((chief.word.text(), chief.unit), ("Chief", None));
            assert_eq!(mark(Species::Fox, at(1, 10, None)).word.text(), "General", "a Master");
            let secret = mark(Species::Owl, at(1, 10, Some(Envelope::Eagle)));
            assert_eq!(secret.unit, Some("160th SOAR"));
            // No envelope counts before Master.
            assert_eq!(mark(Species::Owl, at(5, 9, Some(Envelope::Eagle))).unit, None);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn every_emblem_and_the_page_draw() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut settings = super::super::tests::settings();
        let mut notes = Notifications::default();
        let mut igloo = Igloo::open(None, "test");
        for p in 0..=PRESTIGES {
            for size in [20.0, 160.0] {
                // The first drawing is on a thread of its own.
                let draw = || ctx.run_ui(Default::default(), |ui| {
                    emblem(ui.painter(), Rect::from_min_size(Pos2::ZERO, Vec2::splat(size)), &Rank { level: 50, prestige: p, master: 12_345 });
                });
                // The badge, and on a big one the number.
                let all = if size < badge::SMALL { 1 } else { 2 };
                let there = (0..600).any(|_| {
                    let mut out = draw();
                    out.textures_delta.clear();
                    let there = out.shapes.len() >= all;
                    if !there {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                    there
                });
                assert!(there, "{p} {size}");
            }
        }
        let mut page = Levels::default();
        for words in [vec!["level-1"], vec!["level-23", "prestige-4"], vec!["level-confirm", "prestige-9"], vec!["master-187"], vec!["master-3"], vec!["master-3", "envelopes"], vec!["master-3", "envelope-ask"], vec!["master-123456789", "envelope-eagle"]] {
            page.preview(&words, &mut igloo);
            for size in [vec2(700.0, 600.0), vec2(1280.0, 800.0)] {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
                    page.show(ui, &mut desk);
                });
                out.textures_delta.clear();
                assert!(out.shapes.len() > 10, "{words:?}");
            }
        }
    }
}
