//! The Village place: what the group raises together, the six pots, and
//! starting everyone over.

use banada_admin::{
    usage,
    village::{GoalLine, PotLine},
};
use banada_core::village::{Goal, Project};
use banada_ui::{fit::soft, sticker::Sticker, text_strong};
use eframe::egui::{self, pos2, vec2, Align, Rect, Sense, Stroke, StrokeKind};

use super::{
    art,
    data::{now, Data},
    style::{self, faint, Btn, Tile, Tone, K},
    Act,
};

fn goal_picture(goal: Goal) -> Sticker {
    match goal {
        Goal::Lighthouse => Sticker::Lighthouse,
        Goal::LongTable => Sticker::LongTable,
        Goal::Harbour => Sticker::Harbour,
    }
}

fn pot_picture(project: Project) -> Sticker {
    match project {
        Project::Arch => Sticker::Gate,
        Project::GreatSpruce => Sticker::GreatSpruce,
        Project::Bell => Sticker::Bell,
        Project::Bandstand => Sticker::Bandstand,
        Project::Walrus => Sticker::SnowWalrus,
        Project::Wish => Sticker::WishingHole,
    }
}

pub fn draw(ui: &mut egui::Ui, k: K, data: &Data, wiping: &mut Option<bool>, toast: &mut Option<String>, acts: &mut Vec<Act>) {
    style::head(ui, k, "Raising together", "Pick what everybody gives to next");
    match &data.goal {
        Some(Ok(line)) => goals(ui, k, line, toast, acts),
        _ => warn(ui, k, "usage\\village.json can\u{2019}t be read, so nothing can be picked."),
    }
    style::after(ui, k);

    style::head(ui, k, "Village pots", "Friends chip in. Nothing to do here");
    match &data.pots {
        Some(Ok(pots)) => board(ui, k, pots),
        _ => warn(ui, k, "usage\\village.json can\u{2019}t be read, so the village is closed to friends and nothing is taken. The file is left as it is."),
    }
    style::after(ui, k);

    style::head(ui, k, "Start everyone over", "");
    let how = style::Written { size: 12.5, pad: 13.0, spacing: 0.1, radius: 10.0 };
    let button = style::button_width(ui.painter(), k, how, "Reset all buddies");
    let top = ui.cursor().min + k.v(0.0, 11.0);
    let room = ui.available_width();
    let note = "Every buddy goes and everyone hatches a new one: animal, name, aura, age and hats.";
    // The button stands just after the line, not out at the edge.
    let gap = k.l(56.0);
    let natural = ui.painter().layout_no_wrap(note.to_owned(), k.font(banada_ui::text_medium, 15.0), style::MUT).size().x;
    let wide = (natural + 1.0).min(room - button - gap);
    let mut high = k.say(ui, pos2(top.x, top.y + k.l(8.0)), wide, 15.0, style::MUT, note) + k.l(8.0);
    if data.wipe.number > 0 {
        let last = format!("Last reset {}", usage::format_ago(data.wipe.at, now()));
        high += k.say(ui, pos2(top.x, top.y + high), wide, 13.5, style::MUT, &last);
    }
    let at = Rect::from_min_size(pos2(top.x + wide + gap, top.y), vec2(button, k.l(36.0)));
    if style::button(ui, k, at, Btn::Line(style::ER), how, "Reset all buddies", "Reset all buddies").clicked() {
        *wiping = Some(false);
    }
    ui.allocate_rect(Rect::from_min_size(top, vec2(room, high.max(k.l(36.0)))), Sense::hover());
}

fn warn(ui: &mut egui::Ui, k: K, words: &str) {
    let at = ui.cursor().min;
    let high = k.say(ui, at, ui.available_width(), 15.0, style::AM, words);
    ui.allocate_space(vec2(1.0, high));
}

fn goals(ui: &mut egui::Ui, k: K, line: &GoalLine, toast: &mut Option<String>, acts: &mut Vec<Act>) {
    // Once shares are in, it is finished before the next.
    let started = line.raising.as_ref().is_some_and(|r| r.1 > 0);
    let words: Vec<(Goal, bool, String)> = Goal::ALL
        .iter()
        .map(|&goal| {
            let raising = line.raising.as_ref().filter(|r| r.0 == goal);
            let under = match raising {
                Some((_, given, needed, _)) => format!("Being raised, {given} of {needed} shares"),
                None if line.raised.contains(&goal) => "Stands".to_owned(),
                None => "Raise this one".to_owned(),
            };
            (goal, raising.is_some(), under)
        })
        .collect();
    let tiles: Vec<Tile> =
        words.iter().map(|(g, on, under)| Tile { name: g.label(), under, label: g.label().into(), on: *on, tone: Tone::Plain, picture: 150.0 }).collect();
    let mut hovered = None;
    style::grid(ui, k, 240.0, false, tiles.len(), |painter, i, wide| tiles[i].high(painter, k, wide), |ui, i, rect| {
        let paint = |p: &egui::Painter, r: Rect, a: f32| art::thing(p, goal_picture(words[i].0), r, a);
        let response = tiles[i].show(ui, k, rect, Some(&paint));
        if response.clicked() {
            hovered = Some(words[i].0);
        }
        if let Some((_, _, _, names)) = line.raising.as_ref().filter(|r| r.0 == words[i].0 && !r.3.is_empty()) {
            response.on_hover_text(format!("Given by {}", names.join(", ")));
        }
    });
    if let Some(goal) = hovered {
        let current = line.raising.as_ref().map(|r| r.0);
        if current == Some(goal) {
        } else if started || line.raised.contains(&goal) {
            *toast = Some("Shares are already in the one being raised, or that one stands already.".to_owned());
        } else {
            acts.push(Act::Raise(goal));
        }
    }
}

fn board(ui: &mut egui::Ui, k: K, pots: &[PotLine]) {
    let high = k.l(9.0 + 90.0 + 4.0 + 20.0 + 27.0 + 18.0 + 10.0);
    style::grid(ui, k, 170.0, false, pots.len(), |_, _, _| high, |ui, i, rect| {
        let line = &pots[i];
        let pot = line.project.pot();
        let painter = ui.painter();
        painter.rect_stroke(rect, k.l(15.0), Stroke::new(k.l(1.5).max(1.0), style::EDGE), StrokeKind::Inside);
        let art_at = Rect::from_min_size(rect.min + k.v(7.0, 9.0), vec2(rect.width() - k.l(14.0), k.l(90.0)));
        art::thing(painter, pot_picture(line.project), art_at, if line.put == 0 && !line.built { 0.42 } else { 1.0 });
        let x = rect.center().x;
        let mut y = art_at.bottom() + k.l(14.0);
        k.line(painter, pos2(x, y), Align::Center, text_strong, 14.5, 0.0, style::TX, rect.width() - k.l(12.0), line.project.label());
        y += k.l(20.0);
        let bar = Rect::from_min_size(pos2(rect.left() + k.l(8.0), y - k.l(2.5)), vec2(rect.width() - k.l(16.0), k.l(5.0)));
        painter.rect_filled(bar, k.l(2.5), style::EMPTY);
        let part = (line.put as f32 / pot.max(1) as f32).min(1.0);
        if part > 0.0 {
            let done = Rect::from_min_size(bar.min, vec2(bar.width() * part, bar.height()));
            soft(painter, done, k.l(2.5), faint(style::AM, 0.8), k.l(10.0), false);
            painter.rect_filled(done, k.l(2.5), style::AM);
        }
        y += k.l(20.0);
        let amount = if line.built {
            "Built".to_owned()
        } else {
            format!("{} of {}", banada_ui::format::thousands(line.put), banada_ui::format::thousands(pot))
        };
        k.text(painter, pos2(x, y), Align::Center, 12.5, style::MUT, &amount);
        let response = ui.interact(rect, ui.scope_id().with(("pot", line.project.label())), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{}: {amount}", line.project.label())));
        if !line.names.is_empty() {
            response.on_hover_text(format!("Chipped in: {}", line.names.join(", ")));
        }
    });
}

/// "Reset everyone's buddy?": asked again, since there is no undo.
pub fn question(ctx: &egui::Context, k: K, wiping: &mut Option<bool>, acts: &mut Vec<Act>) {
    let Some(mut everything) = *wiping else { return };
    let frame = egui::Frame::new()
        .fill(style::BACK)
        .stroke(Stroke::new(k.l(2.5), style::ER))
        .corner_radius(k.l(24.0))
        .inner_margin(k.l(30.0))
        .shadow(egui::Shadow { offset: [0, 0], blur: k.l(40.0) as u8, spread: 0, color: faint(style::ER, 0.33) });
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("reset-buddies")).frame(frame).backdrop_color(egui::Color32::from_rgba_unmultiplied(3, 6, 20, 204)).show(ctx, |ui| {
        let wide = k.l(500.0).min(ctx.content_rect().width() - k.l(120.0));
        ui.set_width(wide);
        ui.spacing_mut().item_spacing.y = 0.0;
        let say = |ui: &mut egui::Ui, units: f32, color, words: &str| {
            let at = ui.cursor().min;
            let high = k.say(ui, at, wide, units, color, words);
            ui.allocate_space(vec2(wide, high + k.l(16.0)));
        };
        say(ui, 22.0, style::TX, "Reset everyone\u{2019}s buddy?");
        say(ui, 15.0, style::TX, "This can\u{2019}t be undone. Each friend hatches again the next time their Banada is open.");
        let (row, _) = ui.allocate_exact_size(vec2(wide, k.l(48.0)), Sense::hover());
        if style::switch(ui, k, row, everything, "Also clear shells, food, Snow Market things, village and scores", "Also clear shells, food, Snow Market things, village and scores") {
            everything = !everything;
        }
        style::rule(ui.painter(), row.x_range(), row.bottom());
        ui.add_space(k.l(16.0));
        let kept = if everything { "Nothing is kept but Wrapped." } else { "Shells, food, Snow Market things, village, scores and Wrapped are kept." };
        say(ui, 15.0, style::MUT, kept);
        let how = style::Written { size: 12.5, pad: 16.0, spacing: 0.1, radius: 10.0 };
        let yes = style::button_width(ui.painter(), k, how, "Yes, reset them all");
        let no = style::button_width(ui.painter(), k, how, "Cancel");
        let (row, _) = ui.allocate_exact_size(vec2(wide, k.l(42.0)), Sense::hover());
        let at = Rect::from_min_size(row.min, vec2(yes, row.height()));
        let response = style::button(ui, k, at, Btn::Line(style::ER), how, "Yes, reset them all", "Yes, reset them all");
        if response.on_hover_text("A friend on a Banada from before the wipe drops out of the lineup until they update.").clicked() {
            acts.push(Act::Wipe(everything));
            close = true;
        }
        let at = Rect::from_min_size(pos2(at.right() + k.l(10.0), row.top()), vec2(no, row.height()));
        if style::button(ui, k, at, Btn::Quiet, how, "Cancel", "Cancel").clicked() {
            close = true;
        }
    });
    *wiping = (!close && !modal.should_close()).then_some(everything);
}
