//! Every tip on the page, in one style.

use banada_core::shells::Shells;
use banada_ui::{self as kit, mono_bold, text_medium, text_strong, tip::Tip as _};
use eframe::egui::{self, Response, RichText};

use crate::games::{
    bricks::{self as rules, Crew, Landmark, Tool},
    save::IglooSave,
};

/// A name over what it does, and figures beside their names.
pub(super) fn show(response: Response, title: String, words: String, rows: Vec<(String, String)>) {
    response.tip_ui(move |ui| {
        ui.set_max_width(270.0);
        ui.label(RichText::new(title).font(text_strong(16.0)).color(kit::pal::warm_white()));
        if !words.is_empty() {
            ui.label(RichText::new(words).font(text_medium(15.0)).color(kit::pal::text_body()));
        }
        if !rows.is_empty() {
            egui::Grid::new("brick-tip").num_columns(2).spacing([22.0, 5.0]).show(ui, |ui| {
                for (name, figure) in rows {
                    ui.label(RichText::new(name).font(text_medium(15.0)).color(kit::pal::text_body()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(figure).font(mono_bold(15.0)).color(kit::pal::mint()));
                    });
                    ui.end_row();
                }
            });
        }
    });
}

pub(super) fn rate(response: Response, save: &IglooSave, visitors: usize) {
    let b = &save.bricks;
    let crew: Shells = Crew::ALL.iter().map(|c| rules::crew_rate(b, *c)).sum();
    let mut rows = vec![("Crew".to_owned(), crew.words())];
    if b.pages > 0 {
        let doubled = (0..b.pages.min(rules::PAGES)).fold(Shells::from(1u32), |n, _| n.times(2));
        rows.push(("Mr. Walrus\u{2019}s book".to_owned(), format!("\u{d7}{}", doubled.words())));
    }
    let built = b.boosts().saturating_sub(u64::from(b.stars));
    if built > 0 {
        rows.push((format!("{} built", b.standing()), format!("+{}%", rules::STAR_PERCENT * built)));
    }
    if b.stars > 0 {
        rows.push(("Earlier Winters".to_owned(), format!("+{}%", rules::STAR_PERCENT * u64::from(b.stars))));
    }
    if visitors > 0 {
        rows.push(("Friends here now".to_owned(), format!("+{}%", rules::VISITOR_PERCENT * visitors as u64)));
    }
    show(response, format!("{} a minute", rules::rate(save, visitors, false).words()), String::new(), rows);
}

pub(super) fn crew(response: Response, save: &IglooSave, crew: Crew, visitors: usize, flurry: bool) {
    let n = save.bricks.count(crew);
    let more = rules::to_next_doubling(&save.bricks, crew);
    let mut alone = save.clone();
    alone.bricks.crew = [0; 6];
    alone.bricks.crew[crew as usize] = n;
    let rows = vec![
        ("Earns now".to_owned(), rules::rate(&alone, visitors, flurry).words()),
        (format!("Doubles at {}", n.saturating_add(more)), format!("{more} more")),
    ];
    show(response, crew.label().to_owned(), format!("{}.", crew.about()), rows);
}

pub(super) fn tool(response: Response, save: &IglooSave, tool: Tool) {
    let level = save.bricks.level(tool);
    let words = match tool {
        Tool::Mittens => format!("Each pair makes every tap cut half as much again. Level {level} of {}.", rules::TOOL_LEVELS),
        Tool::IcePick => format!(
            "{} taps break the cube open and the crew earns double for a while. Each pick makes that {} seconds longer. Level {level} of {}.",
            rules::FLURRY_TAPS,
            rules::PICK_MS / 1000,
            rules::TOOL_LEVELS
        ),
    };
    show(response, tool.label().to_owned(), words, Vec::new());
}

pub(super) fn book(response: Response, save: &IglooSave) {
    let words = format!(
        "Each page he signs doubles all you earn, forever. He wants to see the crew work first, also while Banada is closed (up to {} hours).",
        rules::away_cap(&save.bricks) / 3600
    );
    show(response, "Mr. Walrus\u{2019}s book".to_owned(), words, Vec::new());
}

/// Who lives in the Guest igloo, and what that brings.
fn guests(n: usize) -> String {
    let percent = rules::VISITOR_PERCENT;
    if n == 1 {
        format!(" One friend lives here, {percent}% more while they\u{2019}re in Banada.")
    } else {
        format!(" {n} friends live here, {percent}% more while each one is in Banada.")
    }
}

pub(super) fn block(response: Response, save: &IglooSave, landmark: Landmark) {
    let built = save.bricks.has(landmark);
    let mut words = format!("{} {}% more.", if built { "Earns" } else { "Will earn" }, rules::STAR_PERCENT);
    match landmark {
        Landmark::Hut => words.push_str(" And up to 3 sardines a week."),
        Landmark::Tower => words.push_str(" It opens a new Winter."),
        Landmark::Guests if built => {
            words.push_str(&guests(save.bricks.guests.len()));
        }
        _ => {}
    }
    show(response, landmark.label().to_owned(), words, Vec::new());
}
