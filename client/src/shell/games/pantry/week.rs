//! The column beside the buddy: the treat jar, the three tricks and this
//! week's five steps to a bonus day.

use super::*;

/// How tall the jar and its number are, in units.
pub(super) const JAR: f32 = 188.0;
/// A trick's row.
const TRICK: f32 = 82.0;
/// Under it while Windows' animations are off.
const STILL_NOTE: f32 = 26.0;
/// The week's circles.
const CIRCLE: f32 = 92.0;
/// Under its words, which may take two lines: clear of the shelf's glow.
const UNDER_WEEK: f32 = 38.0;

/// The jar. Returns its height.
pub(super) fn jar(ui: &mut egui::Ui, fit: Fit, desk: &Desk, x: f32, y: f32) -> f32 {
    let painter = ui.painter().clone();
    let jar = desk.igloo.get().jar;
    let art = fit.rect(x, y, 140.0, JAR);
    igloo_art::paint_jar(&painter, art, jar as f32 / Trick::ALL[2].at() as f32);
    let left = x + 170.0;
    fit.label(&painter, left, y + 40.0, Align::Min, 19.0, kit::pal::amber(), "Treat jar");
    fit.text(&painter, left, y + 98.0, Align::Min, text_strong, 64.0, kit::pal::warm_white(), &jar.to_string());
    fit.text(&painter, left, y + 156.0, Align::Min, text, 23.0, kit::pal::muted(), "Fill it to teach tricks.");
    let named = ui.interact(art, ui.scope_id().with("jar"), Sense::hover());
    named.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Treat jar: {jar} in it")));
    JAR
}

pub(super) fn tricks_tall(desk: &Desk) -> f32 {
    let jar = desk.igloo.get().jar;
    let notes = Trick::ALL.iter().filter(|t| !desk.moves && jar >= t.at()).count();
    TRICK * 3.0 + STILL_NOTE * notes as f32
}

impl Pantry {
    /// The three tricks, each learned or on its way. Returns their height.
    pub(super) fn tricks(&mut self, ui: &mut egui::Ui, fit: Fit, desk: &Desk, x: f32, y: f32, width: f32) -> f32 {
        let painter = ui.painter().clone();
        let jar = desk.igloo.get().jar;
        let doing = matches!(self.doing, Some((Doing::Trick(_), _)));
        let mut top = y;
        for trick in Trick::ALL {
            let known = jar >= trick.at();
            let mut tall = TRICK;
            let name_y = if known { top + TRICK / 2.0 } else { top + 30.0 };
            fit.words(&painter, x, name_y, Align::Min, text_strong, 27.0, 0.0, kit::pal::warm_white(), width - 200.0, trick.label());
            if known {
                let mut ui = ui.new_child(egui::UiBuilder::new().id_salt(trick.label()).max_rect(ui.max_rect()));
                let parts = [Part::Words("Show me")];
                let mut button = Button::outline("Show me", &parts, kit::pal::mint());
                button.enabled = desk.moves && !doing;
                if fit.button(&mut ui, fit.rect(x + width - 160.0, top + 15.0, 160.0, 52.0), &button).clicked() {
                    self.doing = Some((Doing::Trick(trick), ui.input(|i| i.time)));
                    self.says = Some(format!("{} has been practising.", desk.name()));
                }
                if !desk.moves {
                    fit.words(&painter, x + width, top + TRICK + 4.0, Align::Max, text, 19.0, 0.0, kit::pal::muted(), width, "Windows' animations are off.");
                    tall += STILL_NOTE;
                }
            } else {
                let state = format!("{jar} of {}", trick.at());
                fit.text(&painter, x + width, name_y, Align::Max, mono, 26.0, kit::pal::muted(), &state);
                fit.progress(&painter, fit.rect(x, top + 58.0, width, 6.0), jar as f32 / trick.at() as f32, kit::pal::amber());
            }
            top += tall;
            painter.hline(fit.pos(x, 0.0).x..=fit.pos(x + width, 0.0).x, fit.pos(0.0, top - 1.0).y, Stroke::new(1.0, kit::look().line_soft));
        }
        top - y
    }
}

fn week_words(desk: &Desk) -> (String, Color32) {
    let save = desk.igloo.get();
    let fed = save.fed.min(TREATS_A_WEEK);
    if save.bonus {
        ("That was a bonus day of growing. The next one is next week.".to_owned(), kit::pal::mint())
    } else {
        (format!("{fed} of {TREATS_A_WEEK} fed. Feed 5 in a week and {} grows one extra day.", desk.name()), kit::pal::text())
    }
}

pub(super) fn week_tall(ui: &egui::Ui, fit: Fit, desk: &Desk, width: f32) -> f32 {
    40.0 + CIRCLE + 40.0 + fit.second_line(ui.painter(), text, 23.0, width, &week_words(desk).0) + UNDER_WEEK
}

/// This week's five steps to a bonus day. Returns their height.
pub(super) fn week(ui: &mut egui::Ui, fit: Fit, desk: &Desk, x: f32, y: f32, width: f32) -> f32 {
    let painter = ui.painter().clone();
    let fed = desk.igloo.get().fed.min(TREATS_A_WEEK);
    let title = fit.label(&painter, x, y + 12.0, Align::Min, 19.0, kit::accent(), "This week's treats");
    let named = ui.interact(title, ui.scope_id().with("week"), Sense::hover());
    named.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "This week's treats"));
    // Closer together and smaller in a narrow column.
    let circle = CIRCLE.min((width - 4.0 * 8.0) / 5.0);
    let step = circle + (width - 5.0 * circle).min(4.0 * 14.0) / 4.0;
    for i in 0..TREATS_A_WEEK {
        let at = fit.pos(x + i as f32 * step + circle / 2.0, y + 40.0 + circle / 2.0);
        let radius = fit.len(circle / 2.0);
        if i < fed {
            fit.card(&painter, Rect::from_center_size(at, Vec2::splat(radius * 2.0)), circle / 2.0, 2.5, kit::pal::mint(), 0.6);
            igloo_art::paint_food(&painter, Rect::from_center_size(at, Vec2::splat(radius * 1.35)), Food::Sardine, true);
        } else {
            let place = Rect::from_center_size(at, Vec2::splat(radius * 2.0 - 1.0));
            fit::dashed(&painter, place, radius, fit.len(2.5).max(1.0), kit::look().line);
            if i == TREATS_A_WEEK - 1 {
                let words = if circle < 80.0 { "+1" } else { "+1 day" };
                fit.words(&painter, x + i as f32 * step + circle / 2.0, y + 40.0 + circle / 2.0, Align::Center, mono, 18.0, 0.0, kit::pal::muted(), circle - 6.0, words);
            }
        }
    }
    let (words, color) = week_words(desk);
    let more = fit.two_lines(&painter, x, y + 40.0 + circle + 30.0, Align::Min, text, 23.0, color, width, &words);
    40.0 + circle + 40.0 + more + UNDER_WEEK
}
