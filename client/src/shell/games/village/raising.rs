//! The goal everyone raises together, with its share to give; and what
//! already stands.

use super::*;

pub(super) fn show(tab: &mut VillageTab, ui: &mut egui::Ui, fit: Fit, at: Columns, desk: &mut Desk, y: f32, lowest: f32) -> f32 {
    let painter = ui.painter().clone();
    let width = at.left;
    let current = desk.village.goal().map(|(goal, news)| (goal, news.clone()));
    let raised = desk.igloo.get().village.raised.clone();
    // The one in the big picture: one that stands, if it was clicked.
    let picked = match tab.looking_at {
        Some(Piece::Goal(g)) if raised.contains(&g) => Some(g),
        _ => None,
    };
    let Some(shown) = picked.or(current.as_ref().map(|c| c.0)).or_else(|| raised.first().copied()) else { return y };
    let current = current.filter(|c| c.0 == shown);

    let art = if at.small { 330.0 } else { 430.0 };
    let gap = if at.small { 30.0 } else { 80.0 };
    let wide = (width - art - gap).min(900.0);
    let x = (width - art - gap - wide) / 2.0 + art + gap;
    let words = rules::about_goal(shown);
    let price = rules::share_price(desk.igloo.get());

    let tall = 440.0 + lines(ui, fit, 26.0, wide, words) + raised.len() as f32 * 44.0;
    let top = y + ((lowest - y - tall) / 2.0).max(20.0);
    village_art::paint_fit(&painter, Piece::Goal(shown), fit.rect(x - gap - art, top, art, art), glow(desk));

    let mut at_y = top + 14.0;
    let label = fit.label(&painter, x, at_y, Align::Min, 19.0, kit::accent(), "Raising together");
    named(ui, label, "raise-label", "Raising together");
    at_y += 54.0;
    let title = fit.title(&painter, x, at_y, Align::Min, 60.0, wide, shown.label());
    named(ui, title, "raise-title", shown.label());
    at_y += 62.0;
    at_y += said(ui, fit, x, at_y, Align::Min, 26.0, kit::pal::warm_white(), wide, words) + 40.0;

    let mut mine = own(ui, "raise");
    if let Some((goal, news)) = &current {
        fit.progress(&painter, fit.rect(x, at_y, wide, 14.0), goal_bar::fraction(news), kit::pal::amber());
        at_y += 46.0;
        at_y += said(ui, fit, x, at_y, Align::Min, 26.0, kit::pal::warm_white(), wide, &goal_bar::count_words(news)) + 36.0;
        at_y += said(ui, fit, x, at_y, Align::Min, 23.0, kit::pal::muted(), wide, &goal_bar::names_words(news)) + 34.0;

        let accessible = format!("Give a share to {}, {} shells", goal.label(), price.words());
        let amount = price.short();
        let parts = [Part::Words("Give a share"), Part::Picture(Sticker::Shell, 30.0), Part::Words(&amount)];
        let mut button = Button::lit(&accessible, &parts);
        button.enabled = desk.village.can_share(desk.igloo.get(), price);
        if fit.button(&mut mine, fit.rect(x, at_y, 420.0_f32.min(wide), 74.0), &button).clicked() && desk.village.share(desk.igloo) {
            mine.ctx().request_repaint();
        }
        at_y += 74.0 + 34.0;
        let given = format!("A share is 24 hours of your village's work. You've given {} of {SHARES_EACH}.", news.mine.min(SHARES_EACH));
        at_y += said(ui, fit, x, at_y, Align::Min, 23.0, kit::pal::muted(), wide, &given) + 34.0;
        let save = desk.igloo.get();
        let status = match desk.village.share_status(save) {
            Some(words) => {
                let color = if words == Note::Shared.words() { kit::pal::mint() } else { kit::pal::muted() };
                Some((words, color))
            }
            None => (save.shells < price && news.mine < SHARES_EACH).then(|| (format!("{} more to go.", price.saturating_sub(save.shells).count()), kit::pal::muted())),
        };
        if let Some((words, color)) = status {
            at_y += said(ui, fit, x, at_y, Align::Min, 23.0, color, wide, &words) + 34.0;
        }
    }

    for goal in raised {
        let words = format!("{} stands in your village.", goal.label());
        let rect = fit.words(&painter, x, at_y, Align::Min, text, 23.0, 0.0, kit::pal::mint(), wide, &words);
        let response = mine.interact(rect.expand(fit.len(4.0)), mine.scope_id().with(("raised", words.as_str())), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
        if response.hovered() {
            painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, kit::pal::mint()));
        }
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            tab.looking_at = Some(Piece::Goal(goal));
            mine.ctx().request_repaint();
        }
        at_y += 46.0;
    }
    at_y.max(top + art)
}
