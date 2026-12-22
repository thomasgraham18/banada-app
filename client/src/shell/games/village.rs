//! The Snow Market's Village tab: the decorations for the village on Home.
//! Your spot, sky and path are bought and set out here, and the use-once
//! things used (`services::village` asks the site). The village's projects
//! need the site's part, which isn't there yet: they are shown, and take no
//! shells. Only a built wishing hole takes a toss.

use banada_core::village::{Decor, Once, Place, Project};
use banada_ui::village_art::{self, Piece};

use super::*;
use crate::{
    games::village::{self as rules, WISHES, WISH_PRICE},
    services::village::{Note, OLD_SITE},
    shell::buddy::village_row,
};

pub struct VillageTab {
    looking_at: Piece,
}

impl Default for VillageTab {
    fn default() -> Self {
        VillageTab { looking_at: Piece::Decor(Decor::Flag) }
    }
}

impl VillageTab {
    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, week: u64) {
        let width = ui.available_width();
        let right = 300.0_f32.min(width * 0.42);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let left = ui.vertical(|ui| {
                ui.set_width(width - right - space::L);
                self.sections(ui, desk, week);
            });
            ui.add_space(space::L);
            let tall = left.response.rect.height();
            ui.vertical(|ui| {
                ui.set_width(right);
                // The list is long: the picture and its button stay in sight.
                let top = ui.cursor().top();
                let scrolled = (ui.clip_rect().top() + space::S - top).clamp(0.0, (tall - 420.0).max(0.0));
                ui.add_space(scrolled);
                self.closer(ui, desk, week);
            });
        });
    }

    fn sections(&mut self, ui: &mut egui::Ui, desk: &mut Desk, week: u64) {
        let section = |ui: &mut egui::Ui, label: &str| {
            kit::section_label(ui, label);
            ui.add_space(space::S);
        };
        let gap = |ui: &mut egui::Ui| ui.add_space(space::XL);

        for (label, spot) in [("Your spot", true), ("Sky and path", false)] {
            section(ui, label);
            let things: Vec<Decor> = rules::section(spot).collect();
            grid(ui, &things, 150.0, 2, 178.0, |ui, rect, _, thing| {
                if stall(ui, rect, *thing, self.looking_at == Piece::Decor(*thing), week, desk) {
                    self.looking_at = Piece::Decor(*thing);
                }
            });
            gap(ui);
        }

        section(ui, "Village projects");
        ui.label(RichText::new(OLD_SITE).color(kit::MUTED));
        ui.add_space(space::S);
        for project in Project::ALL {
            let on = self.looking_at == Piece::Project(*project);
            if project_card(ui, *project, on, desk) {
                self.looking_at = Piece::Project(*project);
            }
            ui.add_space(space::M);
        }
        ui.add_space(space::XL - space::M);

        section(ui, "Use once");
        status_line(ui, desk);
        grid(ui, Once::ALL, 150.0, 2, 214.0, |ui, rect, _, once| {
            if once_card(ui, rect, *once, self.looking_at == Piece::Once(*once), desk) {
                self.looking_at = Piece::Once(*once);
            }
        });
    }

    /// The thing being looked at: in place, its words and what can be done.
    fn closer(&mut self, ui: &mut egui::Ui, desk: &mut Desk, week: u64) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 200.0), Sense::hover());
        kit::paint::neon_rect(ui.painter(), rect, 1.0, kit::accent().gamma_multiply(0.5), 0.2);
        let painter = ui.painter().with_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect()));
        village_row::preview(&painter, rect, self.looking_at, &desk.dressed());
        ui.add_space(space::M);
        let (name, words) = match self.looking_at {
            Piece::Decor(d) => (d.label(), rules::about(d)),
            Piece::Project(p) => (p.label(), rules::about_project(p)),
            Piece::Once(o) => (o.label(), rules::about_once(o)),
            _ => ("", ""),
        };
        ui.label(RichText::new(name).font(text_strong(18.0)).color(kit::WARM_WHITE));
        ui.label(RichText::new(words).font(text(14.0)).color(kit::TEXT));
        ui.add_space(space::S);
        match self.looking_at {
            Piece::Decor(thing) => decor_action(ui, thing, desk, week),
            Piece::Project(project) => project_action(ui, project, desk),
            Piece::Once(once) => once_action(ui, once, desk),
            _ => {}
        }
    }
}

fn muted(ui: &mut egui::Ui, words: &str) {
    ui.label(RichText::new(words).color(kit::MUTED));
}

/// Where a use-once asking stands, or why none can be made.
fn status_line(ui: &mut egui::Ui, desk: &Desk) {
    let offline = desk.settings.get().appear_offline;
    if let Some(words) = desk.village.status(desk.igloo.get(), offline) {
        let color = if words == Note::Done.words() { kit::MINT } else { kit::MUTED };
        ui.label(RichText::new(words).color(color));
        ui.add_space(space::S);
    }
}

/// The USE button for `once`: pressed, its price is set aside and the site
/// asked.
fn use_button(ui: &mut egui::Ui, once: Once, desk: &mut Desk) -> bool {
    let offline = desk.settings.get().appear_offline;
    let can = desk.village.can_use(desk.igloo.get(), once, offline);
    let used = outlined(ui, &format!("Use · {}", once.price()), &format!("Use {}, {} shells", once.label(), once.price()), can);
    if used && desk.village.use_it(desk.igloo, once, offline) {
        ui.ctx().request_repaint();
    }
    used
}

fn once_action(ui: &mut egui::Ui, once: Once, desk: &mut Desk) {
    use_button(ui, once, desk);
    let save = desk.igloo.get();
    let left = desk.village.left_today(save, once);
    let short = once.price().saturating_sub(save.shells);
    muted(ui, &format!("{left} left today"));
    status_line(ui, desk);
    if short > 0 && left > 0 && desk.igloo.get().village.pending.is_none() {
        muted(ui, &format!("{} more to go.", kit::plural(short as usize, "shell")));
    }
}

/// The art's flag flies in the buddy's own glow.
fn glow(desk: &Desk) -> Color32 {
    art::glow_color(desk.dressed().buddy.glow)
}

fn decor_action(ui: &mut egui::Ui, thing: Decor, desk: &mut Desk, week: u64) {
    let save = desk.igloo.get();
    if !save.village.owned.contains(&thing) {
        let short = rules::price(thing).saturating_sub(save.shells);
        if !rules::on_the_stall(thing, week) {
            muted(ui, "Resting this week. Back on Monday.");
        } else if kit::primary_button(ui, &format!("Buy · {} shells", rules::price(thing)), short == 0) {
            desk.igloo.update(|s| rules::buy(s, thing, week));
        } else if short > 0 {
            muted(ui, &format!("{} more to go.", kit::plural(short as usize, "shell")));
        }
        return;
    }
    let on = save.village.uses(thing);
    let full = !on && thing.place() == Place::Spot && save.village.spot().len() >= banada_core::village::SPOT_MOST;
    if kit::secondary_button(ui, if on { "Put it away" } else { "Set it out" }, !full) {
        desk.igloo.update(|s| rules::toggle(s, thing));
    }
    if full {
        muted(ui, "Two are out already. Put one away first.");
    } else if thing.place() == Place::Spot {
        muted(ui, "Two can be out at a time.");
    }
}

fn project_action(ui: &mut egui::Ui, project: Project, desk: &mut Desk) {
    let save = desk.igloo.get();
    if !save.village.built(project) {
        pot_line(ui, project);
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(space::S, space::S);
            for (words, how) in [("10", "10"), ("50", "50"), ("100", "100"), ("The rest", "the rest")] {
                outlined(ui, words, &format!("Chip in {how} for {}", project.label()), false);
            }
        });
        muted(ui, OLD_SITE);
        return;
    }
    kit::mono_label(ui, "Built", 12.0, kit::MINT, 0.14);
    if project != Project::Wish {
        return;
    }
    let (wished, last, shells) = (save.today.wished, save.village.last_wish, save.shells);
    ui.add_space(space::S);
    let short = WISH_PRICE.saturating_sub(shells);
    if outlined(ui, &format!("Toss a shell · {WISH_PRICE}"), &format!("Toss a shell, {WISH_PRICE} shells"), !wished && short == 0) {
        // Any number will do for which line.
        let roll = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64 / 1000);
        desk.igloo.update(|s| rules::wish(s, roll));
    }
    if wished {
        if let Some(line) = last.and_then(|i| WISHES.get(usize::from(i))) {
            ui.label(RichText::new(*line).font(text(15.0)).color(kit::WARM_WHITE));
        }
        muted(ui, "One wish a day.");
    } else if short > 0 {
        muted(ui, &format!("{} more to go.", kit::plural(short as usize, "shell")));
    }
}

/// "0 / 3,000" over a thin line: what is in the pot.
fn pot_line(ui: &mut egui::Ui, project: Project) {
    kit::mono_label(ui, &format!("0 / {}", thousands(project.pot())), 12.0, kit::TEXT, 0.08);
    kit::progress_bar(ui, 0.0, ui.available_width().min(260.0));
}

/// An outlined button whose words are shorter than its name.
fn outlined(ui: &mut egui::Ui, words: &str, name: &str, enabled: bool) -> bool {
    let color = if enabled { kit::accent() } else { kit::MUTED.gamma_multiply(0.7) };
    let galley = ui.painter().layout_job(kit::spaced_job(&words.to_uppercase(), kit::mono_bold(12.0), color, 0.12));
    let text_width = galley.size().x - galley.job.sections[0].format.extra_letter_spacing;
    let (rect, response) = ui.allocate_exact_size(vec2(text_width + 24.0, 30.0), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    let painter = ui.painter();
    if enabled {
        let hover = if response.hovered() { 1.0 } else { 0.0 };
        kit::paint::neon_rect(painter, rect, 1.0, color.gamma_multiply(0.55 + 0.45 * hover), 0.6 * hover);
    } else {
        painter.rect_stroke(rect, 0, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
    }
    painter.galley(pos2(rect.center().x - text_width / 2.0, rect.center().y - galley.size().y / 2.0), galley, color);
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn small_caps(painter: &Painter, at: Pos2, words: &str, color: Color32) {
    let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), mono(11.0), color, 0.12));
    painter.galley(at - vec2(0.0, galley.size().y / 2.0), galley, color);
}

/// One thing for the spot, sky or path. True when clicked.
fn stall(ui: &mut egui::Ui, rect: Rect, thing: Decor, on: bool, week: u64, desk: &Desk) -> bool {
    let clicked = pick_box(ui, rect, thing.word(), thing.label(), on, true).clicked();
    let save = desk.igloo.get();
    let owned = save.village.owned.contains(&thing);
    let here = owned || rules::on_the_stall(thing, week);
    let painter = ui.painter();
    let picture = Rect::from_center_size(pos2(rect.center().x, rect.top() + 62.0), vec2(96.0, 96.0));
    village_art::paint_fit(painter, Piece::Decor(thing), picture, glow(desk));
    if !here {
        painter.rect_filled(picture.expand(6.0), 0, kit::look().ground.gamma_multiply(0.6));
    }
    let left = rect.left() + 14.0;
    kit::paint::text_elided(painter, pos2(left, rect.bottom() - 44.0), thing.label(), text_strong(15.0), if here { kit::WARM_WHITE } else { kit::MUTED }, rect.width() - 24.0);
    let y = rect.bottom() - 20.0;
    if save.village.uses(thing) {
        small_caps(painter, pos2(left, y), "In use", kit::MINT);
    } else if owned {
        small_caps(painter, pos2(left, y), "Yours", kit::TEXT_BODY);
    } else if !here {
        small_caps(painter, pos2(left, y), "Back on Monday", kit::MUTED);
    } else {
        let price = rules::price(thing);
        let color = if save.shells >= price { kit::WARM_WHITE } else { kit::MUTED };
        let w = amount(painter, pos2(left, y), 18.0, igloo_art::paint_shell, &thousands(price), color);
        if rules::just_in(thing, week) {
            let galley = painter.layout_job(kit::spaced_job("BACK AGAIN", mono(10.0), kit::AMBER, 0.12));
            if w + galley.size().x + 40.0 < rect.width() {
                painter.galley(pos2(rect.right() - 12.0 - galley.size().x, y - galley.size().y / 2.0), galley, kit::AMBER);
            }
        }
    }
    clicked
}

/// A project as a card across the list: its name, its words and its pot.
/// True when clicked.
fn project_card(ui: &mut egui::Ui, project: Project, on: bool, desk: &Desk) -> bool {
    let width = ui.available_width();
    let words = ui.painter().layout(rules::about_project(project).to_owned(), text(13.0), kit::TEXT_BODY, (width - 126.0).max(80.0));
    let tall = (words.size().y + 88.0).max(104.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, tall), Sense::hover());
    let clicked = pick_box(ui, rect, project.word(), project.label(), on, true).clicked();
    let built = desk.igloo.get().village.built(project);
    let painter = ui.painter();
    village_art::paint_fit(painter, Piece::Project(project), Rect::from_center_size(pos2(rect.left() + 56.0, rect.center().y), vec2(88.0, 88.0)), glow(desk));
    let left = rect.left() + 112.0;
    let wide = rect.right() - left - 14.0;
    kit::paint::text_elided(painter, pos2(left, rect.top() + 24.0), project.label(), text_strong(15.0), kit::WARM_WHITE, wide);
    painter.galley(pos2(left, rect.top() + 38.0), words.clone(), kit::TEXT_BODY);
    let under = rect.top() + 38.0 + words.size().y;
    if built {
        small_caps(painter, pos2(left, under + 20.0), "Built", kit::MINT);
    } else {
        small_caps(painter, pos2(left, under + 18.0), &format!("0 / {}", thousands(project.pot())), kit::TEXT);
        // The pot's line, as `kit::progress_bar` draws an empty one.
        painter.rect_filled(Rect::from_min_size(pos2(left, under + 32.0), vec2(wide.min(260.0), 3.0)), 0, kit::look().track);
    }
    clicked
}

/// A use-once thing: its price on the button, and how many are left today.
/// True when clicked.
fn once_card(ui: &mut egui::Ui, rect: Rect, once: Once, on: bool, desk: &mut Desk) -> bool {
    let mut clicked = pick_box(ui, rect, once.word(), once.label(), on, true).clicked();
    let left_today = desk.village.left_today(desk.igloo.get(), once);
    let painter = ui.painter();
    village_art::paint_fit(painter, Piece::Once(once), Rect::from_center_size(pos2(rect.center().x, rect.top() + 60.0), vec2(92.0, 92.0)), glow(desk));
    let left = rect.left() + 14.0;
    kit::paint::text_elided(painter, pos2(left, rect.top() + 122.0), once.label(), text_strong(15.0), kit::WARM_WHITE, rect.width() - 24.0);
    small_caps(painter, pos2(left, rect.top() + 146.0), &format!("{left_today} left today"), kit::MUTED);
    let place = Rect::from_min_max(pos2(left, rect.bottom() - 44.0), rect.max - vec2(14.0, 14.0));
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(once.word()).max_rect(place));
    // Its name is not the card's, so both can be found.
    clicked |= use_button(&mut child, once, desk);
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::notify::Notifications;

    /// The tab with nothing, with everything and with each thing looked at, at
    /// the smallest and a large size.
    #[test]
    fn it_draws_with_nothing_and_with_everything() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut settings = crate::shell::games::tests::settings();
        let mut notes = Notifications::default();
        let mut igloo = Igloo::open(None, "0123456789abcdef0123456789abcdef");
        let looks: Vec<Piece> = Decor::ALL
            .iter()
            .map(|d| Piece::Decor(*d))
            .chain(Project::ALL.iter().map(|p| Piece::Project(*p)))
            .chain(Once::ALL.iter().map(|o| Piece::Once(*o)))
            .collect();
        for rich in [false, true] {
            if rich {
                igloo.update(|s| {
                    s.shells = 9000;
                    rules::test_everything(&mut s.village);
                    s.village.built = Project::ALL.to_vec();
                });
            }
            for size in [vec2(700.0, 600.0), vec2(1300.0, 900.0)] {
                let mut tab = VillageTab::default();
                for look in &looks {
                    tab.looking_at = *look;
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                    let mut out = ctx.run_ui(input, |ui| {
                        let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
                        tab.show(ui, &mut desk, 1);
                    });
                    out.textures_delta.clear();
                    assert!(out.shapes.len() > 10, "{look:?}");
                }
            }
        }
    }
}
