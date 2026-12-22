//! The goal the group is raising, as one line on Home under the village:
//! what, how far, and who gave, in the order they gave. Never how much.

use banada_core::village::{Goal, GoalNews};
use banada_ui::{self as kit, space};
use eframe::egui::{self, pos2, vec2, CursorIcon, RichText, Sense};

/// "12 of 30 shares".
pub fn count_words(news: &GoalNews) -> String {
    format!("{} of {} shares", news.given.min(news.needed), news.needed)
}

/// "Given by Sam, Jo".
pub fn names_words(news: &GoalNews) -> String {
    if news.names.is_empty() {
        "Nobody has given yet. Be the first.".to_owned()
    } else {
        format!("Given by {}", news.names.join(", "))
    }
}

/// How far it is, 0 to 1.
pub fn fraction(news: &GoalNews) -> f32 {
    (news.given.min(news.needed) as f32 / news.needed.max(1) as f32).clamp(0.0, 1.0)
}

/// True when the player wants to go and give (`can_go`: the village page is
/// theirs to open).
pub fn show(ui: &mut egui::Ui, goal: Goal, news: &GoalNews, can_go: bool) -> bool {
    let mut go = false;
    ui.vertical_centered(|ui| {
        let title = format!("Raising {} · {}", goal.label(), count_words(news));
        kit::mono_label(ui, &title, 12.0, kit::accent(), 0.12);
        let wide = ui.available_width().min(320.0);
        let (line, _) = ui.allocate_exact_size(vec2(wide, 3.0), Sense::hover());
        ui.painter().rect_filled(line, 0, kit::look().track);
        let filled = line.width() * fraction(news);
        if filled > 0.0 {
            let y = line.center().y;
            kit::paint::neon_line(ui.painter(), vec![pos2(line.left(), y), pos2(line.left() + filled, y)], 3.0, kit::accent());
        }
        ui.add_space(space::XS);
        ui.label(RichText::new(names_words(news)).font(kit::text(12.0)).color(kit::pal::muted()));
        if can_go {
            go = kit::link(ui, "Give a share", kit::accent(), true);
        }
    });
    if go {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    go
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_how_far_and_who_and_never_more_than_it_takes() {
        let news = GoalNews { goal: "harbour".into(), given: 12, needed: 10, names: vec!["Sam".into(), "Jo".into()], mine: 1 };
        assert_eq!(count_words(&news), "10 of 10 shares");
        assert_eq!(names_words(&news), "Given by Sam, Jo");
        assert_eq!(fraction(&news), 1.0);
        assert_eq!(names_words(&GoalNews::default()), "Nobody has given yet. Be the first.");
        assert_eq!(fraction(&GoalNews::default()), 0.0);
    }
}
