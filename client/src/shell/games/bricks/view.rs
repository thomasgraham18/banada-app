//! Brick by Brick's page: the crew, the village with the button under it, and
//! what there is to build and buy. Everything is measured in the units of the
//! approved drawing and scaled to the window, and every line of words is given
//! a room it can't leave. Buttons and lettering are the card tables' own
//! (`tabletop`), so they look and behave the same everywhere.

use super::*;
use crate::shell::games::tabletop::{action_button, named, paragraph, words, Action, Stage, Type};
use banada_ui::fit::{Arrangement, Fit, Sheet};
use eframe::egui::Align;

/// Lettering, in drawing units of the page's sheet: the brick drawing is set a
/// little larger than the other pages', so it is taken down to match them.
const LETTERING: f32 = 0.85;
/// Points to a unit of the island, at most, for each of the page's.
const MOST_ISLAND: f32 = 1.15;
/// The side columns and the gap between them on sheets 1600, 2200 and 3400
/// units wide: what is left is the island's.
const CREW_WIDE: [f32; 3] = [640.0, 780.0, 900.0];
const BUILD_WIDE: [f32; 3] = [500.0, 620.0, 720.0];
const GAP: [f32; 3] = [30.0, 40.0, 64.0];
/// The island needs this many points between the side columns; with less, the
/// lists share one column beside it.
const LEAST_ISLAND: f32 = 390.0;
/// Two columns from this many points, else one.
const TWO: f32 = 900.0;

/// What is bought on a tab, where the columns are shared.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Tab {
    #[default]
    Crew,
    Build,
    Walrus,
    Tools,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Crew, Tab::Build, Tab::Walrus, Tab::Tools];

    pub(super) fn of(aim: Aim) -> Tab {
        match aim {
            Aim::Crew(_) => Tab::Crew,
            Aim::Landmark(_) => Tab::Build,
            Aim::Page => Tab::Walrus,
            Aim::Tool(_) => Tab::Tools,
        }
    }
}

/// Lettering and buttons at `u` points a drawing unit.
fn units(rect: Rect, u: f32) -> Stage {
    Stage { frame: rect, small: false, u, w: rect.width() / u, h: rect.height() / u }
}

/// Room for something `tall` units high, across the column.
fn block(ui: &mut egui::Ui, s: &Stage, tall: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), s.len(tall)), Sense::hover()).0
}

fn space_of(ui: &mut egui::Ui, s: &Stage, tall: f32) {
    ui.add_space(s.len(tall));
}

/// A line of words, on the left of `rect` at `y` (points from its top).
#[allow(clippy::too_many_arguments)]
fn left(ui: &egui::Ui, rect: Rect, x: f32, y: f32, room: f32, text: &str, style: &Type, color: Color32) -> Rect {
    words(ui.painter(), rect.min + vec2(x, y), Align2::LEFT_CENTER, room, text, style, color)
}

/// A bar, `full` from 0 to 1.
fn bar(painter: &Painter, from: Pos2, width: f32, thick: f32, full: f32, color: Color32) {
    painter.line_segment([from, from + vec2(width, 0.0)], Stroke::new(thick, kit::look().track));
    if full > 0.0 {
        kit::paint::neon_line(painter, vec![from, from + vec2(width * full.min(1.0), 0.0)], thick, color);
    }
}

/// "in 37 min", "in 1 h 26 min", "in 3 days".
pub(super) fn wait_words(minutes: u64) -> String {
    match minutes {
        0..=1 => "in a minute".to_owned(),
        2..60 => format!("in {minutes} min"),
        60..1_440 if minutes.is_multiple_of(60) => format!("in {} h", minutes / 60),
        60..1_440 => format!("in {} h {} min", minutes / 60, minutes % 60),
        1_440..2_880 => format!("in 1 day {} h", (minutes - 1_440) / 60),
        2_880..525_600 => format!("in {} days", minutes.div_ceil(1_440)),
        _ => "in over a year".to_owned(),
    }
}

/// A price and the button to pay it: lit and pressable, or how long until it
/// can be, with a line for how much of it the purse holds. True: pressed.
struct Offer<'a> {
    /// For screen readers and tests: "Hire 10 Snowman".
    name: &'a str,
    /// On its face when it can be had: "Hire 10".
    verb: &'a str,
    price: Shells,
}

impl Offer<'_> {
    fn show(&self, ui: &mut egui::Ui, s: &Stage, rect: Rect, save: &IglooSave, visitors: usize, moves: bool) -> bool {
        if self.price == Shells::MAX {
            action_button(ui, s, rect, &Action::new(self.name, "", kit::pal::muted()).shows("Too many").sizes(30.0, 22.0).cant(""), moves);
            return false;
        }
        let cost = fits(self.price);
        if save.shells >= self.price {
            let line = format!("{cost} shells");
            return action_button(ui, s, rect, &Action::new(self.name, &line, kit::pal::mint()).shows(self.verb).sizes(34.0, 26.0), moves);
        }
        let when = match rules::wait(save, self.price, visitors) {
            Some(minutes) => format!("{} {}", self.verb.to_lowercase(), wait_words(minutes)),
            None => "tap to earn it".to_owned(),
        };
        action_button(ui, s, rect, &Action::new(self.name, "", kit::pal::amber()).shows(&cost).sizes(28.0, 22.0).cant(&when), moves);
        let held = save.shells.ratio(self.price);
        let from = pos2(rect.left() + s.len(12.0), rect.bottom() - 3.0);
        bar(ui.painter(), from, rect.width() - s.len(24.0), 3.0, held, kit::pal::amber());
        false
    }
}

impl Bricks {
    /// The page when no card is over it: the same page in every window, sized
    /// to it (`sheet`), from the cursor down.
    pub(super) fn game(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], sheet: &Sheet) {
        let time = ui.input(|i| i.time);
        if self.lit.is_some_and(|(_, since, _)| time - since > LIT) {
            self.lit = None;
        }
        let k = sheet.fit.k;
        let u = k * LETTERING;
        let top = ui.cursor().top() + 24.0 * k;
        let width = sheet.size.x * k;
        let height = (sheet.fit.origin.y + sheet.size.y * k - top).max(0.0);
        let body = Rect::from_min_size(pos2(sheet.fit.origin.x, top), vec2(width, height));
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let [crew, build, gap] = [CREW_WIDE, BUILD_WIDE, GAP].map(|of| sheet.wide(of) * k);
            let middle = width - crew - build - 2.0 * gap;
            match sheet.arrangement {
                // Three columns while the island between them has the room to
                // be read.
                Arrangement::Full if middle >= LEAST_ISLAND => {
                    ui.horizontal_top(|ui| {
                        column(ui, crew, |ui| self.crew_column(ui, desk, friends, u, height));
                        ui.add_space(gap);
                        column(ui, middle, |ui| self.village_column(ui, desk, friends, u, Some(height)));
                        ui.add_space(gap);
                        column(ui, build, |ui| {
                            let s = units(ui.max_rect(), u);
                            self.build_card(ui, desk, friends, &s);
                            space_of(ui, &s, 26.0);
                            self.walrus_card(ui, desk, friends, &s);
                            space_of(ui, &s, 26.0);
                            self.tools(ui, desk, friends, &s);
                            space_of(ui, &s, 22.0);
                            daily(ui, desk, friends, &s);
                            space_of(ui, &s, 22.0);
                            self.winter(ui, desk, &s);
                        });
                    });
                }
                _ if width >= TWO => {
                    let gap = GAP[1] * k;
                    let list = (width * 0.5).min(900.0 * k);
                    let scene = width - list - gap;
                    ui.horizontal_top(|ui| {
                        column(ui, scene, |ui| self.village_column(ui, desk, friends, u, Some(height.max(900.0 * u))));
                        ui.add_space(gap);
                        column(ui, list, |ui| self.shop(ui, desk, friends, u));
                    });
                }
                _ => {
                    self.village_column(ui, desk, friends, u, None);
                    space_of(ui, &units(ui.max_rect(), u), 24.0);
                    self.shop(ui, desk, friends, u);
                }
            }
        });
    }

    /// The tabbed lists, where the three columns don't fit.
    fn shop(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], u: f32) {
        let s = units(ui.max_rect(), u);
        let chosen = Tab::ALL.iter().position(|t| *t == self.tab).unwrap_or(0);
        if let Some(i) = switch(ui, &s, &["Crew", "Build", "Mr. Walrus", "Tools"], chosen, 880.0) {
            self.tab = Tab::ALL[i];
        }
        ui.add_space(space::M);
        match self.tab {
            Tab::Crew => {
                self.many_switch(ui, &s);
                ui.add_space(space::S);
                self.crew_rows(ui, desk, friends, &s, 112.0);
            }
            Tab::Build => {
                self.build_card(ui, desk, friends, &s);
                space_of(ui, &s, 18.0);
                self.winter(ui, desk, &s);
            }
            Tab::Walrus => self.walrus_card(ui, desk, friends, &s),
            Tab::Tools => self.tools(ui, desk, friends, &s),
        }
        space_of(ui, &s, 22.0);
        daily(ui, desk, friends, &s);
    }

    // -------------------------------------------------------------- Crew ---

    fn many_switch(&mut self, ui: &mut egui::Ui, s: &Stage) {
        let chosen = Many::ALL.iter().position(|m| *m == self.many).unwrap_or(0);
        if let Some(i) = switch(ui, s, &["1", "10", "To double", "Max"], chosen, 620.0) {
            self.many = Many::ALL[i];
        }
    }

    fn crew_column(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], u: f32, height: f32) {
        let s = units(ui.max_rect(), u);
        let top = ui.cursor().top();
        let head = block(ui, &s, 80.0);
        left(ui, head, 0.0, head.height() / 2.0, head.width(), "Hire a crew", &Type::script(&s, 72.0), kit::pal::warm_white());
        self.many_switch(ui, &s);
        space_of(ui, &s, 12.0);
        let hours = rules::away_cap(&desk.igloo.get().bricks) / 3600;
        let note = format!("They earn every minute, also while Banada is closed (up to {hours} hours).");
        let line = block(ui, &s, 50.0);
        paragraph(ui.painter(), line.left_top(), Align2::LEFT_TOP, line.width(), 2, &note, &Type::body(&s, 25.0), kit::pal::muted());
        // Six kinds share what height is left, within reason.
        let left_over = height - (ui.cursor().top() - top);
        let each = (left_over / s.len(6.0)).clamp(108.0, 205.0);
        self.crew_rows(ui, desk, friends, &s, each);
    }

    fn crew_rows(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], s: &Stage, tall: f32) {
        let save = desk.igloo.get().clone();
        let visitors = rules::visitors(&save, friends).len();
        let kinds: Vec<(Crew, Icon)> = Crew::ALL
            .into_iter()
            .zip([Icon::Snowman, Icon::Lemmings, Icon::Sled, Icon::Saw, Icon::Walrus, Icon::Kiln])
            .filter(|(crew, _)| rules::crew_shows(&save, *crew))
            .collect();
        // Hunter's pick: of those the purse can pay now, the one that has
        // earned its price back soonest.
        let pick = kinds
            .iter()
            .filter_map(|&(crew, _)| {
                let (k, price) = self.many.batch(&save, crew);
                let gain = rules::gain_of(&save, crew, k, visitors);
                (price <= save.shells && !gain.is_zero()).then(|| (price.roughly() / gain.roughly(), crew))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, crew)| crew);
        // Never lower than the lettering needs.
        let tall = tall.max(84.0 / s.u);
        for (crew, icon) in kinds {
            let row = block(ui, s, tall);
            let response = ui.interact(row, ui.scope_id().with(("crew", crew.label())), Sense::hover());
            response.on_hover_text(crew.about());
            if let Some(scroll) = self.lit_now(Aim::Crew(crew)) {
                light(ui, row, scroll);
            }
            let painter = ui.painter();
            painter.hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, kit::look().line_soft));
            let (w, h) = (row.width(), row.height());
            let (k, price) = self.many.batch(&save, crew);
            let n = save.bricks.count(crew);
            let can = price <= save.shells;

            let side = s.len(70.0).min(w * 0.09).max(18.0);
            let tint = if can { kit::pal::mint() } else { kit::accent() };
            brick_art::paint_icon(painter, Rect::from_center_size(pos2(row.left() + side / 2.0, row.center().y), Vec2::splat(side)), icon, tint);
            let x = side + s.len(24.0);
            let button = Rect::from_min_max(pos2(row.right() - w * 0.31, row.center().y - (h * 0.34).max(22.0)), pos2(row.right(), row.center().y + (h * 0.34).max(22.0)));
            let get = w * 0.21;
            let text = button.left() - row.left() - x - get - s.len(20.0);

            let picked = pick == Some(crew);
            let lift = if picked { h * 0.08 } else { 0.0 };
            if picked {
                let face = s.len(30.0).max(14.0);
                let at = pos2(row.left() + x, row.top() + h * 0.11);
                pictures::foreman(painter, Rect::from_min_size(at - vec2(0.0, face / 2.0), Vec2::splat(face)), 1.0);
                left(ui, row, x + face + 4.0, h * 0.11, button.left() - row.left() - x - face - 8.0, "Hunter's pick \u{b7} pays back fastest", &Type::label(s, 17.0), kit::pal::amber());
            }
            left(ui, row, x, h * 0.28 + lift, text, crew.label(), &Type::strong(s, 38.0), kit::pal::warm_white());
            let to_double = rules::to_next_doubling(&save.bricks, crew);
            let hired = if n > 0 { format!("{} hired", Shells::from(n).words()) } else { "none yet".to_owned() };
            left(ui, row, x, h * 0.55 + lift, text, &format!("{hired} \u{b7} {to_double} more to double"), &Type::body(s, 23.0), kit::accent());
            let full = n as f32 / (n as f32 + to_double as f32).max(1.0);
            bar(ui.painter(), pos2(row.left() + x, row.top() + h * 0.76 + lift), text.max(0.0), s.len(8.0).max(3.0), full, kit::accent());

            let gx = x + text + s.len(20.0);
            let gain = rules::gain_of(&save, crew, k, visitors);
            left(ui, row, gx, h * 0.24 + lift, get, "You get", &Type::label(s, 17.0), kit::pal::mint());
            left(ui, row, gx, h * 0.50 + lift, get, &format!("+{}", fits(gain)), &Type::number(s, 46.0), kit::pal::mint());
            left(ui, row, gx, h * 0.76 + lift, get, "a minute", &Type::body(s, 22.0), kit::pal::text());

            let verb = match self.many {
                Many::Next => format!("Hire {k}"),
                Many::Max if !can => "Hire 1".to_owned(),
                _ => format!("Hire {k}"),
            };
            let name = format!("{verb} {}", crew.label());
            if (Offer { name: &name, verb: &verb, price }).show(ui, s, button, &save, visitors, desk.moves) {
                desk.igloo.update(|s| rules::hire(s, crew, k, now_secs()));
            }
        }
    }

    // ------------------------------------------------------------- Build ---

    /// The next landmark: what it gives, what it costs and when.
    fn build_card(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], s: &Stage) {
        let head = block(ui, s, 80.0);
        left(ui, head, 0.0, head.height() / 2.0, head.width(), "Build next", &Type::script(s, 72.0), kit::pal::warm_white());
        let save = desk.igloo.get().clone();
        let visitors = rules::visitors(&save, friends).len();
        let next = rules::next(&save.bricks, friends);
        if next.is_none() {
            let line = block(ui, s, 40.0);
            left(ui, line, 0.0, line.height() / 2.0, line.width(), "Everything is built.", &Type::body(s, 26.0), kit::pal::muted());
            return;
        }
        let card = block(ui, s, 210.0);
        if let Some(scroll) = next.and_then(|(l, _)| self.lit_now(Aim::Landmark(l))) {
            light(ui, card, scroll);
        }
        ui.painter().rect_stroke(card, kit::radius::CARD, Stroke::new(1.0, kit::pal::amber()), egui::StrokeKind::Inside);
        let inner = card.shrink(s.len(20.0).max(8.0));
        let Some((landmark, price)) = next else { return };
        let (w, h) = (inner.width(), inner.height());
        let picture = Rect::from_min_size(inner.min, vec2(w * 0.2, h));
        paint_landmark(ui.painter(), picture, landmark, save.bricks.night());
        let x = w * 0.22;
        let button = Rect::from_min_max(pos2(inner.right() - w * 0.36, inner.center().y - (h * 0.32).max(22.0)), pos2(inner.right(), inner.center().y + (h * 0.32).max(22.0)));
        let room = button.left() - inner.left() - x - s.len(16.0);
        // A guest igloo after the first brings its friend, not another percentage.
        let another = landmark == Landmark::Guests && !save.bricks.guests.is_empty();
        let gives = if another { rules::VISITOR_PERCENT } else { rules::STAR_PERCENT };
        let about = match landmark {
            Landmark::Guests if another => "while they're in Banada",
            Landmark::Hut => "more shells, forever, and up to 3 sardines a week",
            Landmark::Tower => "more shells, forever, and opens a new Winter",
            _ => "more shells, forever",
        };
        left(ui, inner, x, h * 0.14, room, landmark.label(), &Type::strong(s, 38.0), kit::pal::warm_white());
        left(ui, inner, x, h * 0.36, room, "You get", &Type::label(s, 17.0), kit::pal::mint());
        left(ui, inner, x, h * 0.57, room, &format!("+{gives}%"), &Type::number(s, 46.0), kit::pal::mint());
        paragraph(ui.painter(), pos2(inner.left() + x, inner.top() + h * 0.73), Align2::LEFT_TOP, room, 2, about, &Type::body(s, 22.0), kit::pal::text());
        let name = format!("Build {}", landmark.label());
        if (Offer { name: &name, verb: "Build", price }).show(ui, s, button, &save, visitors, desk.moves) {
            let time = ui.input(|i| i.time);
            self.build(desk, friends, time);
        }
    }

    // ------------------------------------------------------- Mr. Walrus ---

    fn walrus_card(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], s: &Stage) {
        let save = desk.igloo.get().clone();
        let visitors = rules::visitors(&save, friends).len();
        let bought = save.bricks.pages.min(rules::PAGES);
        let ready = rules::page_ready(&save);
        let price = rules::page_price(&save.bricks);
        let card = block(ui, s, 405.0);
        if let Some(scroll) = self.lit_now(Aim::Page) {
            light(ui, card, scroll);
        }
        ui.painter().rect_stroke(card, kit::radius::CARD, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
        let inner = card.shrink(s.len(22.0).max(8.0));
        let (w, h) = (inner.width(), inner.height());
        let face = Rect::from_min_size(inner.min, Vec2::splat((h * 0.3).min(w * 0.18)));
        igloo_art::paint_walrus(ui.painter(), face.center_bottom(), face.height(), igloo_art::Walrus::Calm, Pose::default());
        // The picture is a little wider than its box.
        let x = face.width() + s.len(40.0);
        left(ui, inner, x, h * 0.04, w - x, &format!("Mr. Walrus's upgrade \u{b7} {bought} bought"), &Type::label(s, 17.0), kit::pal::amber());
        paragraph(ui.painter(), pos2(inner.left() + x, inner.top() + h * 0.09), Align2::LEFT_TOP, w - x, 2, "Double everything you earn, forever", &Type::strong(s, 34.0), kit::pal::warm_white());
        if ready == rules::Ready::Full {
            paragraph(ui.painter(), pos2(inner.left(), inner.top() + h * 0.5), Align2::LEFT_TOP, w, 3, "The book is full. The village keeps earning.", &Type::body(s, 26.0), kit::pal::text());
            return;
        }
        let now = rules::base_rate(&save);
        if !now.is_zero() {
            left(ui, inner, 0.0, h * 0.39, w, &format!("{} \u{2192} {} a minute", fits(now), fits(now.times(2))), &Type::body(s, 26.0), kit::pal::mint());
        }
        let ms_left = match ready {
            rules::Ready::No { ms_left, .. } => ms_left,
            _ => 0,
        };
        let hours = rules::away_cap(&save.bricks) / 3600;
        let waiting = match ready {
            _ if !save.bricks.has_crew() => "hire crew to start".to_owned(),
            rules::Ready::No { hours_left, .. } => format!("{}, also while closed (up to {hours} h)", kit::plural(hours_left as usize, "hour")),
            _ => "done".to_owned(),
        };
        left(ui, inner, 0.0, h * 0.50, w * 0.2, "1 Wait", &Type::label(s, 20.0), kit::pal::amber());
        paragraph(ui.painter(), pos2(inner.left() + w * 0.22, inner.top() + h * 0.46), Align2::LEFT_TOP, w * 0.78, 2, &waiting, &Type::body(s, 23.0), if ms_left == 0 { kit::pal::mint() } else { kit::pal::text() });
        left(ui, inner, 0.0, h * 0.65, w * 0.2, "2 Pay", &Type::label(s, 20.0), kit::pal::amber());
        let held = (save.shells.ratio(price) * 100.0) as u32;
        let pay = if save.shells >= price { format!("{} shells", fits(price)) } else { format!("{} shells \u{b7} you have {held}%", fits(price)) };
        left(ui, inner, w * 0.22, h * 0.65, w * 0.78, &pay, &Type::body(s, 24.0), kit::pal::text());
        let button = Rect::from_min_max(pos2(inner.left(), inner.bottom() - (h * 0.2).max(34.0)), inner.max);
        if ready == rules::Ready::Yes {
            if action_button(ui, s, button, &Action::new("Buy Mr. Walrus's upgrade", "", kit::pal::mint()).shows("Buy").sizes(34.0, 0.0), desk.moves) {
                desk.igloo.update(rules::sign_page);
            }
        } else {
            // Both steps have to be through: the longer of the two.
            let when = match rules::wait(&save, price, visitors) {
                Some(minutes) => format!("buy it {}", wait_words(minutes.max(ms_left.div_ceil(60_000)))),
                None => "tap to earn it".to_owned(),
            };
            action_button(ui, s, button, &Action::new("Buy Mr. Walrus's upgrade", "", kit::pal::muted()).shows(&when).sizes(26.0, 0.0).cant(""), desk.moves);
        }
    }

    // ------------------------------------------------------------- Tools ---

    fn tools(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], s: &Stage) {
        let head = block(ui, s, 40.0);
        left(ui, head, 0.0, head.height() / 2.0, head.width(), "Tools \u{b7} stronger taps", &Type::label(s, 20.0), kit::accent());
        for (tool, icon) in Tool::ALL.into_iter().zip([Icon::Mitten, Icon::Pick]) {
            let save = desk.igloo.get().clone();
            let visitors = rules::visitors(&save, friends).len();
            let level = save.bricks.level(tool);
            let price = rules::tool_price(&save, tool);
            let mut after = save.clone();
            after.bricks.tools[tool as usize] = (level + 1).min(rules::TOOL_LEVELS);
            let stage = desk.dressed().stage as u32;
            let (title, change) = match tool {
                Tool::Mittens => {
                    let (now, next) = (rules::tap_power(&save, stage), rules::tap_power(&after, stage));
                    let change = if price.is_some() { format!("{} \u{2192} {} a tap", fits(now), fits(next)) } else { format!("{} a tap", fits(now)) };
                    (format!("Taps +{}%", rules::MITTEN_PERCENT * u64::from(if price.is_some() { 1 } else { level })), change)
                }
                Tool::IcePick => {
                    let (now, next) = (rules::flurry_ms(&save.bricks) / 1000, rules::flurry_ms(&after.bricks) / 1000);
                    let change = if price.is_some() { format!("{now} \u{2192} {next} seconds") } else { format!("{now} seconds") };
                    (format!("Flurry +{} s", rules::PICK_MS / 1000 * u64::from(if price.is_some() { 1 } else { level })), change)
                }
            };
            let row = block(ui, s, 104.0_f32.max(52.0 / s.u));
            if let Some(scroll) = self.lit_now(Aim::Tool(tool)) {
                light(ui, row, scroll);
            }
            let painter = ui.painter();
            painter.hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, kit::look().line_soft));
            let (w, h) = (row.width(), row.height());
            let side = s.len(52.0).min(w * 0.08).max(18.0);
            brick_art::paint_icon(painter, Rect::from_center_size(pos2(row.left() + side / 2.0, row.center().y), Vec2::splat(side)), icon, kit::accent());
            let x = side + s.len(20.0);
            left(ui, row, x, h * 0.32, w * 0.33, tool.label(), &Type::strong(s, 32.0), kit::pal::warm_white());
            left(ui, row, x, h * 0.70, w * 0.33, &format!("level {level} of {}", rules::TOOL_LEVELS), &Type::body(s, 22.0), kit::pal::muted());
            let mid = w * 0.45;
            left(ui, row, mid, h * 0.32, w * 0.24, &title, &Type::number(s, 30.0), kit::pal::mint());
            left(ui, row, mid, h * 0.70, w * 0.24, &change, &Type::body(s, 22.0), kit::pal::text());
            let button = Rect::from_min_max(pos2(row.right() - w * 0.29, row.top() + h * 0.1), pos2(row.right(), row.bottom() - h * 0.1));
            match price {
                Some(price) => {
                    let name = format!("Buy {}", tool.label());
                    if (Offer { name: &name, verb: "Buy", price }).show(ui, s, button, &save, visitors, desk.moves) {
                        desk.igloo.update(|s| rules::buy_tool(s, tool));
                    }
                }
                None => {
                    words(ui.painter(), button.center(), Align2::CENTER_CENTER, button.width(), "All yours", &Type::label(s, 20.0), kit::pal::mint());
                }
            }
        }
    }

    // ------------------------------------------------------------ Winter ---

    /// The Thaw once the tower stands, and the snow globes of Winters gone.
    fn winter(&mut self, ui: &mut egui::Ui, desk: &mut Desk, s: &Stage) {
        let save = desk.igloo.get().bricks.clone();
        if rules::can_thaw(&save) {
            let row = block(ui, s, 90.0_f32.max(40.0 / s.u));
            if action_button(ui, s, row, &Action::new("The Thaw", "a new Winter \u{b7} you keep every +10%", kit::pal::amber()).sizes(30.0, 22.0), desk.moves) {
                self.showing = Showing::Confirm;
            }
        } else {
            let line = block(ui, s, 60.0);
            let text = format!("A new Winter opens with the Aurora tower. You keep every +{}%.", rules::STAR_PERCENT);
            paragraph(ui.painter(), line.left_top(), Align2::LEFT_TOP, line.width(), 2, &text, &Type::body(s, 24.0), kit::pal::muted());
        }
        if !save.globes.is_empty() {
            space_of(ui, s, 10.0);
            if kit::link(ui, &format!("Snow globes \u{b7} {}", save.globes.len()), kit::accent(), true) {
                self.showing = Showing::Globes;
            }
        }
        if !save.names.is_empty() {
            let reached: Vec<String> = save
                .names
                .iter()
                .filter_map(|n| {
                    let word = Shells::pow10(3 * (n.step + 1)).name()?.1;
                    Some(format!("{word} {}", crate::shell::buddy::day_words(&n.day).unwrap_or_default()))
                })
                .collect();
            space_of(ui, s, 10.0);
            let line = block(ui, s, 70.0);
            let text = format!("Numbers reached: {}", reached.join(" \u{b7} "));
            paragraph(ui.painter(), line.left_top(), Align2::LEFT_TOP, line.width(), 3, &text, &Type::body(s, 20.0), kit::pal::muted());
        }
    }

    // ----------------------------------------------------------- Village ---

    /// The village, and under it the button. `height`: the column's, where the
    /// village takes what the button leaves.
    fn village_column(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], u: f32, height: Option<f32>) {
        let s = units(ui.max_rect(), u);
        let save = desk.igloo.get().bricks.clone();
        let all = Landmark::ALL.into_iter().filter(|l| l.opens_in() <= save.night()).count();
        let sign = block(ui, &s, 104.0);
        Fit::new(sign.min, s.u).title(ui.painter(), sign.width() / s.u / 2.0, 52.0, Align::Center, 84.0, sign.width() / s.u, "Brick by Brick");
        let head = block(ui, &s, 44.0);
        let built = format!("Winter {} \u{b7} {} of {all} built \u{b7} each +{}%", save.night(), save.standing(), rules::STAR_PERCENT);
        words(ui.painter(), head.center(), Align2::CENTER_CENTER, head.width(), &built, &Type::label(&s, 22.0), kit::pal::muted());

        let tap = s.len(350.0).max(160.0);
        match height {
            Some(height) => {
                let room = (height - tap - sign.height() - head.height() - space::M - s.len(30.0)).max(160.0);
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), room), Sense::hover());
                // Things on the island stop growing where the lettering does.
                self.village(ui, desk, friends, rect, s.u * MOST_ISLAND);
                ui.add_space(space::M);
            }
            // One column: the village is a strip, so the button stays in sight.
            None => {
                self.strip(ui, desk, friends);
                ui.add_space(space::M);
            }
        }
        self.tapping(ui, desk, friends, &s, tap);
    }

    /// The village in one low row: what stands, what is built next, and Hunter.
    fn strip(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) {
        const TALL: f32 = 72.0;
        let save = desk.igloo.get().bricks.clone();
        let next = rules::next(&save, friends).map(|(l, _)| l);
        let shown: Vec<Landmark> = Landmark::ALL.into_iter().filter(|l| save.has(*l) || next == Some(*l)).collect();
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), TALL), Sense::hover());
        let ground = rect.bottom() - 4.0;
        kit::paint::neon_line(ui.painter(), vec![pos2(rect.left(), ground), pos2(rect.right(), ground)], 2.0, kit::pal::violet());
        let each = ((rect.width() - 80.0) / shown.len().max(1) as f32).min(96.0);
        for (i, landmark) in shown.into_iter().enumerate() {
            let cell = Rect::from_min_size(pos2(rect.left() + i as f32 * each, rect.top()), vec2(each, TALL - 4.0));
            paint_landmark(ui.painter(), cell, landmark, save.night());
            let built = save.has(landmark);
            if !built {
                // Not built yet: dimmed, and dashed round.
                ui.painter().rect_filled(cell, 4.0, kit::look().ground.gamma_multiply(0.55));
                ui.painter().rect_stroke(cell.shrink(2.0), 4.0, Stroke::new(1.0, kit::pal::amber()), egui::StrokeKind::Inside);
            }
            let words = if built { landmark.label().to_owned() } else { format!("{}: build next", landmark.label()) };
            ui.interact(cell, ui.scope_id().with(("strip", i)), Sense::hover()).on_hover_text(words);
        }
        self.foreman(ui, pos2(rect.right() - 36.0, ground), desk.moves, 0.8);
    }

    /// The buddy, the one coral button, the flurry, and what the village earns.
    fn tapping(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], s: &Stage, tall: f32) {
        let dressed = desk.dressed();
        let stage = dressed.stage as u32;
        let time = ui.input(|i| i.time);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
        let (w, h) = (area.width(), area.height());
        let save = desk.igloo.get().clone();
        let visitors = rules::visitors(&save, friends).len();
        let power = rules::tap_power(&save, stage);

        let buddy_room = w * 0.19;
        let earns_room = if w >= 560.0 { w * 0.29 } else { 0.0 };
        let gap = s.len(20.0).max(6.0);
        let share = if earns_room > 0.0 { 0.64 } else { 0.54 };
        let button = Rect::from_min_max(pos2(area.left() + buddy_room, area.top()), pos2(area.right() - earns_room - gap, area.top() + h * share));
        let line = format!("+{} shells a tap \u{b7} or press Space", fits(power));
        let pressed = action_button(ui, s, button, &Action::new("Cut a brick", &line, kit::pal::coral()).lit().sizes(56.0, 27.0), desk.moves);
        // Space is for this button wherever the focus is on the page.
        let space = ui.input_mut(|i| {
            let pressed = i.focused && i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Space, pressed: true, repeat: false, .. }));
            i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
            pressed
        });
        if pressed || space {
            let started = *self.started.get_or_insert_with(Instant::now);
            self.pass();
            if self.flurry.tap(started.elapsed().as_millis() as u64, rules::flurry_ms(&save.bricks)) {
                let was = desk.igloo.get().today.brick_first;
                desk.igloo.update(|s| rules::tap(s, stage));
                (self.taps, self.last_tap) = (self.taps.saturating_add(1), time);
                if self.taps.is_multiple_of(STREAK) || (!was && self.taps == 1) {
                    self.say(BrickNews::Streak, desk, time);
                }
            }
        }

        // The buddy beside the button, hopping as it cuts.
        let since = time - self.last_tap;
        let hopping = desk.moves && self.taps > 0 && since < HOP;
        let mut pose = Pose::default();
        let size = (button.height() * 0.95).min(buddy_room * 0.8) * (0.55 + 0.45 * dressed.relative_size().min(1.0));
        let mut foot = pos2(area.left() + buddy_room * 0.5, button.bottom() - 4.0);
        if hopping {
            let lift = (since / HOP * std::f64::consts::PI).sin() as f32;
            foot.y -= 9.0 * lift;
            pose.scale = vec2(1.0 - 0.06 * lift, 1.0 + 0.08 * lift);
            ui.ctx().request_repaint();
        }
        let aura = buddy::alive(ui, &dressed, desk.moves);
        let own = ui.painter().with_clip_rect(area.expand2(vec2(8.0, 40.0)).intersect(ui.clip_rect()));
        art::paint_stage(&own, &dressed, buddy::standing(&dressed, foot, size), size / dressed.relative_size(), pose, aura);
        if desk.moves && self.taps > 0 && since < 0.5 {
            // A chip that rises from the button.
            let k = (since / 0.5) as f32;
            let at = pos2(button.right() - 20.0, button.top() - 2.0 - 14.0 * k);
            words(ui.painter(), at, Align2::RIGHT_CENTER, button.width(), &format!("+{}", fits(power)), &Type::number(s, 34.0), kit::pal::warm_white().gamma_multiply(1.0 - k));
            ui.ctx().request_repaint();
        }

        // The flurry, directly under the button.
        let full = if self.flurry.on() { self.flurry.left as f32 / rules::flurry_ms(&save.bricks) as f32 } else { self.flurry.meter as f32 / rules::FLURRY_TAPS as f32 };
        let row = Rect::from_min_max(pos2(button.left(), button.bottom() + h * 0.07), pos2(button.right(), button.bottom() + h * 0.19));
        let n = rules::FLURRY_TAPS;
        let step = row.width() / n as f32;
        let lit = (full * n as f32).round() as u32;
        for i in 0..n {
            let cell = Rect::from_min_size(row.min + vec2(i as f32 * step, 0.0), vec2((step - 3.0).max(2.0), row.height()));
            if i < lit {
                ui.painter().rect_filled(cell, 3.0, kit::pal::amber());
            } else {
                ui.painter().rect_stroke(cell, 3.0, Stroke::new(1.0, kit::pal::amber().gamma_multiply(0.45)), egui::StrokeKind::Inside);
            }
        }
        let flurry = if self.flurry.on() {
            format!("Flurry! Crew earns double for {} s", self.flurry.left.div_ceil(1000))
        } else {
            format!("{} more taps: crew earns double for {} s", n.saturating_sub(self.flurry.meter), rules::flurry_ms(&save.bricks) / 1000)
        };
        let under = pos2(button.center().x, row.bottom() + h * 0.08);
        let said = words(ui.painter(), under, Align2::CENTER_CENTER, button.width(), &flurry, &Type::strong(s, 27.0), kit::pal::amber());
        named(ui, said, &flurry);

        // What the village earns, and what that is made of.
        let rate = rules::rate(&save, visitors, self.flurry.on());
        let village = rules::STAR_PERCENT * save.bricks.boosts();
        let parts = [format!("crew {}", fits(rules::crew_made(&save))), format!("village +{village}%"), format!("friends here +{}%", rules::VISITOR_PERCENT * visitors as u64)];
        if earns_room > 0.0 {
            let block = Rect::from_min_max(pos2(area.right() - earns_room, area.top()), area.max);
            let room = block.width();
            left(ui, block, 0.0, h * 0.10, room, "Your village earns", &Type::label(s, 18.0), kit::pal::muted());
            let total = left(ui, block, 0.0, h * 0.34, room, &format!("+{}", fits(rate)), &Type::number(s, 80.0).glowing(), kit::pal::mint());
            named(ui, total, &format!("{} shells a minute", rate.words()));
            left(ui, block, 0.0, h * 0.55, room, "shells a minute", &Type::body(s, 27.0), kit::pal::text());
            left(ui, block, 0.0, h * 0.70, room, &parts[0], &Type::body(s, 20.0), kit::pal::muted());
            left(ui, block, 0.0, h * 0.83, room, &format!("{} \u{b7} {}", parts[1], parts[2]), &Type::body(s, 20.0), kit::pal::muted());
        } else {
            let at = pos2(area.center().x, area.bottom() - h * 0.04);
            words(ui.painter(), at, Align2::CENTER_CENTER, w, &format!("+{} shells a minute \u{b7} village +{village}%", fits(rate)), &Type::body(s, 26.0), kit::pal::mint());
        }
    }
}

/// One of a few choices, the chosen one filled.
/// `(height, width)` of one choice, in units.
/// The page's strip of tabs, no wider than `wide` units.
fn switch(ui: &mut egui::Ui, s: &Stage, labels: &[&str], chosen: usize, wide: f32) -> Option<usize> {
    let row = block(ui, s, 54.0_f32.max(26.0 / s.u));
    let row = row.with_max_x(row.left() + row.width().min(s.len(wide)));
    Fit::new(row.min, s.u).segmented(ui, row, labels, chosen)
}

/// A column `width` wide that starts where the one before it ended.
fn column(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_width(width);
        add(ui);
    });
}

/// A landmark's picture, standing in `rect`.
fn paint_landmark(painter: &Painter, rect: Rect, landmark: Landmark, night: u32) {
    let foot = pos2(rect.center().x, rect.bottom() - rect.height() * 0.08);
    let tall = rect.height() * 0.84;
    let place = match landmark {
        Landmark::Igloo | Landmark::Guests => return brick_art::paint_hut(painter, foot, (rect.width() * 1.05).min(tall), None, 1.0),
        Landmark::Lanterns => {
            let lamp = lamp(night);
            return brick_art::paint_lantern(painter, foot, tall * 0.8, lamp, 1.0);
        }
        Landmark::Hut => Place::FishingHut,
        Landmark::Depot => Place::Depot,
        Landmark::Cocoa => Place::Cocoa,
        Landmark::Rink => Place::Rink,
        Landmark::Lighthouse => Place::Lighthouse,
        Landmark::HotSpring => Place::HotSpring,
        Landmark::Tower => Place::Tower,
    };
    let height = tall.min(rect.width() / place.shape());
    brick_art::paint_place(painter, foot, height, place, 1.0);
}

/// The day's bonus, which fills by itself.
fn daily(ui: &mut egui::Ui, desk: &Desk, friends: &[Friend], s: &Stage) {
    let save = desk.igloo.get();
    let visitors = rules::visitors(save, friends).len();
    let (_, part) = rules::order(save);
    let paid = save.today.brick_order;
    let block = block(ui, s, 100.0_f32.max(52.0 / s.u));
    let (w, h) = (block.width(), block.height());
    left(ui, block, 0.0, h * 0.2, w * 0.66, "Daily bonus \u{b7} fills by itself", &Type::label(s, 20.0), kit::accent());
    let shells = format!("+{}", fits(economy::worth(save, economy::BRICKS_ORDER_MINUTES, economy::BRICKS_ORDER)));
    words(ui.painter(), pos2(block.right(), block.top() + h * 0.2), Align2::RIGHT_CENTER, w * 0.32, &shells, &Type::number(s, 30.0), kit::pal::amber());
    bar(ui.painter(), pos2(block.left(), block.top() + h * 0.52), w, s.len(8.0).max(3.0), if paid { 1.0 } else { part }, kit::accent());
    let when = match rules::order_left(save, visitors) {
        _ if paid => "paid today".to_owned(),
        Some(minutes) => format!("{}% full \u{b7} pays {}", (part * 100.0) as u32, wait_words(minutes)),
        None => format!("{}% full", (part * 100.0) as u32),
    };
    left(ui, block, 0.0, h * 0.82, w, &when, &Type::body(s, 22.0), kit::pal::muted());
}
