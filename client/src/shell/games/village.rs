//! The Snow Market's Village tab: the decorations for the village on Home.
//! Your spot, sky and path are bought and set out here, the use-once things
//! used and the village's pots chipped into (`services::village` asks the
//! site). A pot shows what is in it and first names, never who gave what. A
//! built wishing hole takes a toss, which stays on this PC.

use banada_core::shells::Shells;
use banada_core::village::{Decor, Goal, GoalNews, Once, Place, Pot, Project, SHARES_EACH};
use banada_ui::village_art::{self, Piece};

use super::*;
use crate::{
    games::{
        finishes::Thing,
        village::{self as rules, WISHES, WISH_PRICE},
    },
    services::village::Note,
    shell::buddy::{goal_bar, village_row},
};

pub struct VillageTab {
    looking_at: Piece,
}

impl Default for VillageTab {
    fn default() -> Self {
        VillageTab {
            looking_at: Piece::Decor(Decor::Flag),
        }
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
                let scrolled =
                    (ui.clip_rect().top() + space::S - top).clamp(0.0, (tall - 520.0).max(0.0));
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

        if desk.village.goal().is_some() || !desk.igloo.get().village.raised.is_empty() {
            section(ui, "Raising together");
            self.raising(ui, desk);
            gap(ui);
        }

        for (label, spot) in [("Your spot", true), ("Sky and path", false)] {
            section(ui, label);
            let things: Vec<Decor> = rules::section(spot).collect();
            grid(ui, &things, 150.0, 2, 178.0, |ui, rect, _, thing| {
                if stall(
                    ui,
                    rect,
                    *thing,
                    self.looking_at == Piece::Decor(*thing),
                    week,
                    desk,
                ) {
                    self.looking_at = Piece::Decor(*thing);
                }
            });
            gap(ui);
        }

        section(ui, "Village projects");
        if let Some(words) = desk.village.closed_words() {
            ui.label(RichText::new(words).color(kit::pal::muted()));
            ui.add_space(space::S);
        }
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

    /// The goal being raised, with its button; and what already stands.
    fn raising(&mut self, ui: &mut egui::Ui, desk: &mut Desk) {
        let current = desk.village.goal().map(|(goal, news)| (goal, news.clone()));
        if let Some((goal, news)) = current {
            let on = self.looking_at == Piece::Goal(goal);
            if goal_card(ui, goal, &news, on, desk) {
                self.looking_at = Piece::Goal(goal);
            }
        }
        for goal in desk.igloo.get().village.raised.clone() {
            let words = format!("{} stands in your village.", goal.label());
            if kit::link(ui, &words, kit::pal::mint(), true) {
                self.looking_at = Piece::Goal(goal);
            }
        }
    }

    /// The thing being looked at: in place, its words and what can be done.
    fn closer(&mut self, ui: &mut egui::Ui, desk: &mut Desk, week: u64) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 200.0), Sense::hover());
        kit::paint::neon_rect(
            ui.painter(),
            rect,
            1.0,
            kit::accent().gamma_multiply(0.5),
            0.2,
        );
        let painter = ui
            .painter()
            .with_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect()));
        let time = shimmer(ui, desk);
        village_row::preview(
            &painter,
            rect,
            self.looking_at,
            &desk.dressed(),
            &desk.igloo.get().finishes,
            time,
        );
        ui.add_space(space::M);
        let (name, words) = match self.looking_at {
            Piece::Decor(d) => (d.label(), rules::about(d)),
            Piece::Project(p) => (p.label(), rules::about_project(p)),
            Piece::Once(o) => (o.label(), rules::about_once(o)),
            Piece::Goal(g) => (g.label(), rules::about_goal(g)),
            _ => ("", ""),
        };
        ui.label(
            RichText::new(name)
                .font(text_strong(18.0))
                .color(kit::pal::warm_white()),
        );
        ui.label(
            RichText::new(words)
                .font(text(14.0))
                .color(kit::pal::text()),
        );
        ui.add_space(space::S);
        match self.looking_at {
            Piece::Decor(thing) => {
                decor_action(ui, thing, desk, week);
                finish_row(ui, desk, Thing::Decor(thing));
            }
            Piece::Project(project) => project_action(ui, project, desk),
            Piece::Once(once) => once_action(ui, once, desk),
            _ => {}
        }
    }
}

/// The goal as a card: how far it is, who gave, and the share to give. True
/// when clicked.
fn goal_card(ui: &mut egui::Ui, goal: Goal, news: &GoalNews, on: bool, desk: &mut Desk) -> bool {
    const ART: f32 = 112.0;
    let width = ui.available_width();
    let price = rules::share_price(desk.igloo.get());
    let mut clicked = false;
    let card = egui::Frame::new().inner_margin(14).show(ui, |ui| {
        ui.set_width(width - 28.0);
        ui.horizontal_top(|ui| {
            let (art, response) = ui.allocate_exact_size(Vec2::splat(ART - 16.0), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, goal.label()));
            clicked |= response.clicked();
            village_art::paint_fit(ui.painter(), Piece::Goal(goal), art, glow(desk));
            ui.vertical(|ui| {
                ui.label(RichText::new(goal.label()).font(text_strong(15.0)).color(kit::pal::warm_white()));
                kit::mono_label(ui, &goal_bar::count_words(news), 12.0, kit::pal::text(), 0.08);
                kit::progress_bar(ui, goal_bar::fraction(news), ui.available_width().min(260.0));
                ui.label(RichText::new(goal_bar::names_words(news)).font(text(12.0)).color(kit::pal::muted()));
                ui.add_space(space::S);
                let can = desk.village.can_share(desk.igloo.get(), price);
                let words = format!("Give a share · {}", price.short());
                if outlined(ui, &words, &format!("Give a share to {}, {} shells", goal.label(), price.words()), can) && desk.village.share(desk.igloo) {
                    ui.ctx().request_repaint();
                }
                muted(ui, &format!("A share is 24 hours of your village's work. You've given {} of {SHARES_EACH}.", news.mine.min(SHARES_EACH)));
                let save = desk.igloo.get();
                if let Some(words) = desk.village.share_status(save) {
                    let color = if words == Note::Shared.words() { kit::pal::mint() } else { kit::pal::muted() };
                    ui.label(RichText::new(words).color(color));
                } else if save.shells < price && news.mine < SHARES_EACH {
                    muted(ui, &format!("{} more to go.", price.saturating_sub(save.shells).count()));
                }
            });
        });
    });
    let edge = if on {
        kit::accent()
    } else {
        kit::accent().gamma_multiply(0.5)
    };
    kit::paint::neon_rect(ui.painter(), card.response.rect, 1.0, edge, 0.2);
    clicked
}

fn muted(ui: &mut egui::Ui, words: &str) {
    ui.label(RichText::new(words).color(kit::pal::muted()));
}

/// Where a use-once asking stands, or why none can be made.
fn status_line(ui: &mut egui::Ui, desk: &Desk) {
    let offline = desk.settings.get().appear_offline;
    if let Some(words) = desk.village.status(desk.igloo.get(), offline) {
        let color = if words == Note::Done.words() {
            kit::pal::mint()
        } else {
            kit::pal::muted()
        };
        ui.label(RichText::new(words).color(color));
        ui.add_space(space::S);
    }
}

/// The USE button for `once`: pressed, its price is set aside and the site
/// asked.
fn use_button(ui: &mut egui::Ui, once: Once, desk: &mut Desk) -> bool {
    let offline = desk.settings.get().appear_offline;
    let can = desk.village.can_use(desk.igloo.get(), once, offline);
    let used = outlined(
        ui,
        &format!("Use · {}", Shells::from(once.price()).short()),
        &format!(
            "Use {}, {} shells",
            once.label(),
            Shells::from(once.price()).words()
        ),
        can,
    );
    if used && desk.village.use_it(desk.igloo, once, offline) {
        ui.ctx().request_repaint();
    }
    used
}

fn once_action(ui: &mut egui::Ui, once: Once, desk: &mut Desk) {
    use_button(ui, once, desk);
    let save = desk.igloo.get();
    let left = desk.village.left_today(save, once);
    let short = Shells::from(once.price()).saturating_sub(save.shells);
    muted(ui, &format!("{left} left today"));
    status_line(ui, desk);
    if short > 0 && left > 0 && desk.igloo.get().village.pending.is_none() {
        muted(ui, &format!("{} more to go.", short.count()));
    }
}

/// The art's flag flies in the buddy's own glow.
fn glow(desk: &Desk) -> Color32 {
    art::glow_color(desk.dressed().buddy.glow)
}

fn decor_action(ui: &mut egui::Ui, thing: Decor, desk: &mut Desk, week: u64) {
    let save = desk.igloo.get();
    if !save.village.owned.contains(&thing) {
        let short = Shells::from(rules::price(thing)).saturating_sub(save.shells);
        if !rules::on_the_stall(thing, week) {
            muted(ui, "Not for sale this week. Back Monday.");
        } else if kit::primary_button(
            ui,
            &format!("Buy · {} shells", Shells::from(rules::price(thing)).short()),
            short == 0,
        ) {
            desk.igloo.update(|s| rules::buy(s, thing, week));
        } else if short > 0 {
            muted(ui, &format!("{} more to go.", short.count()));
        }
        return;
    }
    let on = save.village.uses(thing);
    if kit::secondary_button(ui, if on { "Put it away" } else { "Put it out" }, true) {
        desk.igloo.update(|s| rules::toggle(s, thing));
    }
    if thing.place() == Place::Spot {
        muted(ui, "Friends see the two you put out last.");
    }
}

/// The picked project: its pot, or what a built one does. Chipping in is on
/// its card.
fn project_action(ui: &mut egui::Ui, project: Project, desk: &mut Desk) {
    let pot = desk.village.pot(project);
    let save = desk.igloo.get();
    if !save.village.built(project) {
        pot_line(ui, project, pot.as_ref());
        let names = names_line(pot.as_ref());
        if !names.is_empty() {
            muted(ui, &names);
        }
        return;
    }
    kit::tag(ui, "Built", kit::pal::mint());
    if project != Project::Wish {
        return;
    }
    let (wished, last, shells) = (save.today.wished, save.village.last_wish, save.shells);
    ui.add_space(space::S);
    let short = Shells::from(WISH_PRICE).saturating_sub(shells);
    if outlined(
        ui,
        &format!("Toss a shell · {}", Shells::from(WISH_PRICE).short()),
        &format!("Toss a shell, {} shells", Shells::from(WISH_PRICE).words()),
        !wished && short == 0,
    ) {
        // Any number will do for which line.
        let roll = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64 / 1000);
        desk.igloo.update(|s| rules::wish(s, roll));
    }
    if wished {
        if let Some(line) = last.and_then(|i| WISHES.get(usize::from(i))) {
            ui.label(
                RichText::new(*line)
                    .font(text(15.0))
                    .color(kit::pal::warm_white()),
            );
        }
        muted(ui, "One wish a day.");
    } else if short > 0 {
        muted(ui, &format!("{} more to go.", short.count()));
    }
}

/// "1,240 / 2,000", or only what it takes while the site can't say what is in
/// it.
fn pot_words(project: Project, pot: Option<&Pot>) -> String {
    let goal = Shells::from(project.pot()).words();
    match pot {
        Some(pot) => format!(
            "{} / {goal}",
            Shells::from(pot.put.min(project.pot())).words()
        ),
        None => format!("Pot of {goal}"),
    }
}

/// Who chipped in, by first name. Never how much.
fn names_line(pot: Option<&Pot>) -> String {
    match pot.map(|p| p.names.as_slice()) {
        None => String::new(),
        Some([]) => "Nobody has chipped in yet.".to_owned(),
        Some(names) => format!("Chipped in: {}", names.join(", ")),
    }
}

fn share(project: Project, pot: Option<&Pot>) -> f32 {
    pot.map_or(0.0, |p| {
        p.put.min(project.pot()) as f32 / project.pot() as f32
    })
}

/// The pot in mono over a thin line.
fn pot_line(ui: &mut egui::Ui, project: Project, pot: Option<&Pot>) {
    kit::mono_label(ui, &pot_words(project, pot), 12.0, kit::pal::text(), 0.08);
    kit::progress_bar(ui, share(project, pot), ui.available_width().min(260.0));
}

/// The chips: what the button says, its name's middle, and the shells.
fn chips(project: Project, pot: Option<&Pot>) -> [(&'static str, &'static str, u32); 4] {
    let rest = project.pot().saturating_sub(pot.map_or(0, |p| p.put));
    [
        ("10", "10", 10),
        ("50", "50", 50),
        ("100", "100", 100),
        ("The rest", "the rest", rest),
    ]
}

/// Why some of the chips can't be pressed, if the purse is the reason.
fn purse_words(project: Project, pot: Option<&Pot>, shells: u32) -> Option<String> {
    let chips = chips(project, pot);
    let short: Vec<&str> = chips
        .iter()
        .filter(|(.., n)| *n > shells)
        .map(|(_, how, _)| *how)
        .collect();
    let (last, others) = short.split_last()?;
    let least = chips.iter().map(|(.., n)| *n).filter(|n| *n > 0).min()?;
    if least > shells {
        return Some(format!(
            "{} more to chip in.",
            Shells::from(least - shells).count()
        ));
    }
    let which = if others.is_empty() {
        (*last).to_owned()
    } else {
        format!("{} or {last}", others.join(", "))
    };
    Some(format!("Not enough shells for {which}."))
}

/// Around an outlined button's words.
const BUTTON_PAD: f32 = 24.0;

fn button_words(ui: &egui::Ui, words: &str, color: Color32) -> (std::sync::Arc<egui::Galley>, f32) {
    let galley = ui.painter().layout_job(kit::spaced_job(
        &words.to_uppercase(),
        kit::mono_bold(12.0),
        color,
        0.12,
    ));
    let width = galley.size().x - galley.job.sections[0].format.extra_letter_spacing;
    (galley, width)
}

/// An outlined button whose words are shorter than its name.
fn outlined(ui: &mut egui::Ui, words: &str, name: &str, enabled: bool) -> bool {
    let color = if enabled {
        kit::accent()
    } else {
        kit::pal::muted().gamma_multiply(0.7)
    };
    let (galley, text_width) = button_words(ui, words, color);
    let (rect, response) = ui.allocate_exact_size(
        vec2(text_width + BUTTON_PAD, 30.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    let painter = ui.painter();
    if enabled {
        let hover = if response.hovered() { 1.0 } else { 0.0 };
        kit::paint::neon_rect(
            painter,
            rect,
            1.0,
            color.gamma_multiply(0.55 + 0.45 * hover),
            0.6 * hover,
        );
    } else {
        painter.rect_stroke(
            rect,
            kit::radius::BUTTON,
            Stroke::new(1.0, kit::look().line),
            egui::StrokeKind::Inside,
        );
    }
    painter.galley(
        pos2(
            rect.center().x - text_width / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        color,
    );
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn small_caps(painter: &Painter, at: Pos2, words: &str, color: Color32) {
    let galley = painter.layout_job(kit::spaced_job(
        &words.to_uppercase(),
        mono(11.0),
        color,
        0.12,
    ));
    painter.galley(at - vec2(0.0, galley.size().y / 2.0), galley, color);
}

/// One thing for the spot, sky or path. True when clicked.
fn stall(ui: &mut egui::Ui, rect: Rect, thing: Decor, on: bool, week: u64, desk: &Desk) -> bool {
    let clicked = pick_box(ui, rect, thing.word(), thing.label(), on, true).clicked();
    let save = desk.igloo.get();
    let owned = save.village.owned.contains(&thing);
    let here = owned || rules::on_the_stall(thing, week);
    let painter = ui.painter();
    let picture =
        Rect::from_center_size(pos2(rect.center().x, rect.top() + 62.0), vec2(96.0, 96.0));
    finished(painter, desk, Thing::Decor(thing), None, |p| {
        village_art::paint_fit(p, Piece::Decor(thing), picture, glow(desk))
    });
    if !here {
        painter.rect_filled(
            picture.expand(6.0),
            0,
            kit::look().ground.gamma_multiply(0.6),
        );
    }
    let left = rect.left() + 14.0;
    kit::paint::text_elided(
        painter,
        pos2(left, rect.bottom() - 44.0),
        thing.label(),
        text_strong(15.0),
        if here {
            kit::pal::warm_white()
        } else {
            kit::pal::muted()
        },
        rect.width() - 24.0,
    );
    let y = rect.bottom() - 20.0;
    if save.village.uses(thing) {
        small_caps(painter, pos2(left, y), "In use", kit::pal::mint());
    } else if owned {
        small_caps(painter, pos2(left, y), "Yours", kit::pal::text_body());
    } else if !here {
        small_caps(painter, pos2(left, y), "Back on Monday", kit::pal::muted());
    } else {
        let price = rules::price(thing);
        let color = if save.shells >= price {
            kit::pal::warm_white()
        } else {
            kit::pal::muted()
        };
        let w = amount(
            painter,
            pos2(left, y),
            18.0,
            igloo_art::paint_shell,
            &Shells::from(price).short(),
            color,
        );
        if rules::just_in(thing, week) {
            let galley = painter.layout_job(kit::spaced_job(
                "BACK AGAIN",
                mono(10.0),
                kit::pal::amber(),
                0.12,
            ));
            if w + galley.size().x + 40.0 < rect.width() {
                painter.galley(
                    pos2(
                        rect.right() - 12.0 - galley.size().x,
                        y - galley.size().y / 2.0,
                    ),
                    galley,
                    kit::pal::amber(),
                );
            }
        }
    }
    clicked
}

/// A project as a card across the list: its name, its words, its pot, who
/// chipped in and the chips; or that it is built. True when clicked.
fn project_card(ui: &mut egui::Ui, project: Project, on: bool, desk: &mut Desk) -> bool {
    /// Where the words start, past the drawing.
    const ART: f32 = 112.0;
    const EDGE: f32 = 14.0;
    const BETWEEN: f32 = 6.0;
    let width = ui.available_width();
    let wide = (width - ART - EDGE).max(80.0);
    let built = desk.igloo.get().village.built(project);
    let pot = desk.village.pot(project);
    let shells = desk.igloo.get().shells.up_to_u32();
    let layout = |ui: &egui::Ui, words: String, size: f32, color: Color32, wrap: f32| {
        ui.painter().layout(words, text(size), color, wrap)
    };
    let about = layout(
        ui,
        rules::about_project(project).to_owned(),
        13.0,
        kit::pal::text_body(),
        wide,
    );
    // A built one with nobody to name says nothing about it.
    let names = names_line(pot.as_ref().filter(|p| !built || !p.names.is_empty()));
    let names = (!names.is_empty()).then(|| layout(ui, names, 12.0, kit::pal::muted(), wide));

    // Heights from the card's top. The pot's figures, its line and the names.
    let under = 38.0 + about.size().y;
    let mut bottom = under + if built { 28.0 } else { 40.0 };
    let names_at = bottom;
    bottom += names.as_ref().map_or(0.0, |g| g.size().y + 4.0);
    // The chips keep beside the drawing where they fit, else go under it.
    let chips = chips(project, pot.as_ref());
    let widths: f32 = chips
        .iter()
        .map(|(words, ..)| button_words(ui, words, kit::accent()).1 + BUTTON_PAD)
        .sum::<f32>()
        + BETWEEN * 3.0;
    let beside = widths <= wide;
    let (row_left, row_wide) = if beside {
        (ART, wide)
    } else {
        (EDGE, width - 2.0 * EDGE)
    };
    if !beside {
        bottom = bottom.max(108.0);
    }
    let row_at = bottom + 6.0;
    let mut note = None;
    if !built {
        bottom = row_at + if widths <= row_wide { 30.0 } else { 66.0 };
        // A closed site is said once, over the cards.
        let words = desk
            .village
            .chip_status(desk.igloo.get(), project)
            .or_else(|| {
                (desk.village.closed_words().is_none())
                    .then(|| purse_words(project, pot.as_ref(), shells))
                    .flatten()
            });
        note = words.map(|words| {
            let good = words == Note::Chipped.words() || words == Note::Topped.words();
            layout(
                ui,
                words,
                12.0,
                if good {
                    kit::pal::mint()
                } else {
                    kit::pal::muted()
                },
                row_wide,
            )
        });
    }
    let note_at = bottom + 8.0;
    bottom = note.as_ref().map_or(bottom, |g| note_at + g.size().y);
    let tall = (bottom + EDGE).max(104.0);

    let (rect, _) = ui.allocate_exact_size(vec2(width, tall), Sense::hover());
    let mut clicked = pick_box(ui, rect, project.word(), project.label(), on, true).clicked();
    let painter = ui.painter();
    let art = pos2(rect.left() + 56.0, rect.top() + tall.min(104.0) / 2.0);
    village_art::paint_fit(
        painter,
        Piece::Project(project),
        Rect::from_center_size(art, vec2(88.0, 88.0)),
        glow(desk),
    );
    let left = rect.left() + ART;
    kit::paint::text_elided(
        painter,
        pos2(left, rect.top() + 24.0),
        project.label(),
        text_strong(15.0),
        kit::pal::warm_white(),
        wide,
    );
    painter.galley(pos2(left, rect.top() + 38.0), about, kit::pal::text_body());
    if let Some(names) = names {
        painter.galley(pos2(left, rect.top() + names_at), names, kit::pal::muted());
    }
    if built {
        let tag = Rect::from_min_size(pos2(left, rect.top() + under + 4.0), vec2(wide, 22.0));
        kit::tag(
            &mut ui.new_child(
                egui::UiBuilder::new()
                    .id_salt((project.word(), "built"))
                    .max_rect(tag),
            ),
            "Built",
            kit::pal::mint(),
        );
        return clicked;
    }
    small_caps(
        painter,
        pos2(left, rect.top() + under + 16.0),
        &pot_words(project, pot.as_ref()),
        kit::pal::text(),
    );
    // The pot's line, as `kit::progress_bar` draws one.
    let line = Rect::from_min_size(
        pos2(left, rect.top() + under + 28.0),
        vec2(wide.min(260.0), 3.0),
    );
    painter.rect_filled(line, 0, kit::look().track);
    let filled = line.width() * share(project, pot.as_ref());
    if filled > 0.0 {
        let y = line.center().y;
        kit::paint::neon_line(
            painter,
            vec![pos2(line.left(), y), pos2(line.left() + filled, y)],
            3.0,
            kit::accent(),
        );
    }
    if let Some(note) = note {
        painter.galley(
            pos2(rect.left() + row_left, rect.top() + note_at),
            note,
            kit::pal::muted(),
        );
    }
    let row = Rect::from_min_size(
        pos2(rect.left() + row_left, rect.top() + row_at),
        vec2(row_wide, 66.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt((project.word(), "chips"))
            .max_rect(row),
    );
    child.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(BETWEEN, BETWEEN);
        for (words, how, shells) in chips {
            let can = desk.village.can_chip(desk.igloo.get(), project, shells);
            if outlined(
                ui,
                words,
                &format!("Chip in {how} for {}", project.label()),
                can,
            ) {
                clicked = true;
                if desk.village.chip(desk.igloo, project, shells) {
                    ui.ctx().request_repaint();
                }
            }
        }
    });
    clicked
}

/// A use-once thing: its price on the button, and how many are left today.
/// True when clicked.
fn once_card(ui: &mut egui::Ui, rect: Rect, once: Once, on: bool, desk: &mut Desk) -> bool {
    let mut clicked = pick_box(ui, rect, once.word(), once.label(), on, true).clicked();
    let left_today = desk.village.left_today(desk.igloo.get(), once);
    let painter = ui.painter();
    village_art::paint_fit(
        painter,
        Piece::Once(once),
        Rect::from_center_size(pos2(rect.center().x, rect.top() + 60.0), vec2(92.0, 92.0)),
        glow(desk),
    );
    let left = rect.left() + 14.0;
    kit::paint::text_elided(
        painter,
        pos2(left, rect.top() + 122.0),
        once.label(),
        text_strong(15.0),
        kit::pal::warm_white(),
        rect.width() - 24.0,
    );
    small_caps(
        painter,
        pos2(left, rect.top() + 146.0),
        &format!("{left_today} left today"),
        kit::pal::muted(),
    );
    let place = Rect::from_min_max(
        pos2(left, rect.bottom() - 44.0),
        rect.max - vec2(14.0, 14.0),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(once.word()).max_rect(place));
    // Its name is not the card's, so both can be found.
    clicked |= use_button(&mut child, once, desk);
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::notify::Notifications;

    #[test]
    fn a_pot_says_its_shells_and_names_and_why_a_chip_is_out_of_reach() {
        let pot = |put, names: &[&str]| Pot {
            put,
            names: names.iter().map(|n| (*n).to_owned()).collect(),
        };
        let some = pot(1240, &["Sam", "Jo"]);
        assert_eq!(pot_words(Project::Arch, Some(&some)), "1,240 / 2,000");
        assert_eq!(pot_words(Project::Arch, None), "Pot of 2,000");
        assert_eq!(names_line(Some(&some)), "Chipped in: Sam, Jo");
        assert_eq!(names_line(Some(&pot(0, &[]))), "Nobody has chipped in yet.");
        assert_eq!(names_line(None), "");
        assert_eq!(chips(Project::Arch, Some(&some))[3].2, 760);
        assert_eq!(purse_words(Project::Arch, Some(&some), 760), None);
        assert_eq!(
            purse_words(Project::Arch, Some(&some), 759).unwrap(),
            "Not enough shells for the rest."
        );
        assert_eq!(
            purse_words(Project::Arch, Some(&some), 60).unwrap(),
            "Not enough shells for 100 or the rest."
        );
        assert_eq!(
            purse_words(Project::Arch, Some(&some), 3).unwrap(),
            "7 shells more to chip in."
        );
        // Six left: the rest is the smallest.
        assert_eq!(
            purse_words(Project::Arch, Some(&pot(1994, &[])), 8).unwrap(),
            "Not enough shells for 10, 50 or 100."
        );
    }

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
                    s.shells = 9000u32.into();
                    rules::test_everything(&mut s.village);
                    s.village.built = Project::ALL.to_vec();
                });
            }
            for size in [vec2(700.0, 600.0), vec2(1300.0, 900.0)] {
                let mut tab = VillageTab::default();
                for look in &looks {
                    tab.looking_at = *look;
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let mut out = ctx.run_ui(input, |ui| {
                        let mut desk = Desk {
                            igloo: &mut igloo,
                            settings: &mut settings,
                            notes: &mut notes,
                            moves: true,
                            village: &mut Default::default(),
                        };
                        tab.show(ui, &mut desk, 1);
                    });
                    out.textures_delta.clear();
                    assert!(out.shapes.len() > 10, "{look:?}");
                }
            }
        }
    }
}
