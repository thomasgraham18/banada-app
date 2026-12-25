//! The page, drawn: every game on one wall, each with its own shelf of crates,
//! and the picked mod in the one card beside them (pick.rs).
//!
//! It follows the approved drawing: its px are units here (`pieces::Size`).

use banada_ui::{
    self as kit,
    crate_art::{self, Crate, Stand},
    fit::{self, ask::{self, Answer, Asked}, parts, Fit},
    look, pal,
    pieces::{self, Plan, Shape, Size},
    spaced_job, text, text_medium, text_strong,
    tip::Tip as _,
};
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, FontId, Id, LayerId, Margin, Order, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    UiBuilder,
};

use super::{view::*, worker::{DirSource, PickProblem}, Action, GameList, Mods, Row, FILTER_ID};

/// The card's width and a crate's place on a shelf (its width and picture),
/// in units, for each arrangement of the page.
struct Measure {
    card: f32,
    item: f32,
    picture: f32,
}

fn measure(shape: Shape) -> Measure {
    match shape {
        Shape::Vast => Measure { card: 520.0, item: 230.0, picture: 178.0 },
        Shape::Usual => Measure { card: 410.0, item: 168.0, picture: 124.0 },
        Shape::Narrow | Shape::Tiny => Measure { card: 300.0, item: 132.0, picture: 76.0 },
    }
}

/// What the shelves and the card tell each other about a crate being dragged.
pub(super) struct Drag {
    /// Where a crate is let go to install it: the card's picture.
    pub(super) drop: Rect,
    /// The crate let go this frame, and where.
    released: Option<(String, Pos2)>,
}

/// The line the crates stand on.
fn shelf_blue() -> Color32 {
    pal::cyan().lerp_to_gamma(pal::violet(), 0.6)
}

/// One line of words with its left, middle or right at `at.x` (by `align`) and
/// its middle at `at.y`, no wider than `most` units. Returns where it went.
#[allow(clippy::too_many_arguments)]
pub(super) fn words(painter: &Painter, size: Size, at: Pos2, align: Align, of: fn(f32) -> FontId, units: f32, color: Color32, most: f32, words: &str) -> Rect {
    let galley = fit::line(painter, size.px(most), fit::LEAST_TEXT, size.font(of, units), 0.0, color, words);
    let rect = egui::Align2([align, Align::Center]).anchor_size(at, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

/// How wide `link` will be, in points.
pub(super) fn link_width(painter: &Painter, size: Size, glyph: bool, words: &str) -> f32 {
    let icon = if glyph { size.px(29.0) } else { 0.0 };
    painter.layout_job(spaced_job(words, size.font(text_medium, 17.0), pal::text(), 0.0)).size().x + icon
}

/// Words that act like a link, a drawing before them if given; `at` is their
/// left, middle or right by `align`, and their middle.
#[allow(clippy::too_many_arguments)]
pub(super) fn link(ui: &mut Ui, size: Size, at: Pos2, align: Align, glyph: Option<parts::Glyph>, words: &str, color: Color32, enabled: bool) -> Response {
    let painter = ui.painter().clone();
    let wide = link_width(&painter, size, glyph.is_some(), words);
    let rect = egui::Align2([align, Align::Center]).anchor_size(at, vec2(wide, size.px(34.0)));
    let enabled = enabled && ui.is_enabled();
    let response = ui.interact(rect, ui.scope_id().with(("mods-link", words, at.x.to_bits(), at.y.to_bits())), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, enabled, words));
    let over = enabled && (response.hovered() || response.has_focus());
    let color = match () {
        _ if !enabled => color.gamma_multiply(0.4),
        _ if over => pal::text(),
        _ => color,
    };
    let mut left = rect.left();
    if let Some(glyph) = glyph {
        glyph.paint(&painter, size.fit(Pos2::ZERO), pos2(left + size.px(10.5), at.y), 21.0, color);
        left += size.px(29.0);
    }
    let shown = self::words(&painter, size, pos2(left, at.y), Align::Min, text_medium, 17.0, color, f32::INFINITY, words);
    if over {
        painter.hline(shown.x_range(), shown.bottom() + size.px(1.0), Stroke::new(1.0, color));
    }
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

pub(super) fn show(mods: &mut Mods, ui: &mut Ui) -> Option<Action> {
    let sheet = Fit::page(ui).fit;
    let mut action = None;
    pieces::page_roomy(ui, "mods-page", |ui, size| page(mods, ui, size, &mut action));
    question(mods, ui.ctx(), sheet, &mut action);
    action
}

fn page(mods: &mut Mods, ui: &mut Ui, size: Size, action: &mut Option<Action>) {
    // Taken out while drawn: the find field writes to `mods` over the rows.
    let games = std::mem::replace(&mut mods.games, GameList::Loading);
    header(mods, ui, size, &games, action);
    match &games {
        GameList::Loaded(rows) if !rows.is_empty() => wall(mods, ui, size, rows, action),
        _ => nothing(ui, size, &games),
    }
    mods.games = games;
}

fn header(mods: &mut Mods, ui: &mut Ui, size: Size, games: &GameList, action: &mut Option<Action>) {
    let rows = match games {
        GameList::Loaded(rows) if !rows.is_empty() => Some(rows),
        _ => None,
    };
    let checked = mods.checked;
    let idle = mods.busy.is_none();
    let mut pressed = false;
    pieces::top(
        ui,
        size,
        |ui| {
            pieces::title(ui, size, "Mods");
            let Some(rows) = rows else { return };
            let updates = rows.iter().filter(|r| has_update(r)).count();
            let (color, said) = if updates > 0 { (pal::amber(), format!("{updates} to update")) } else { (pal::mint(), "All up to date".to_owned()) };
            let (rect, _) = ui.allocate_exact_size(vec2(size.px(170.0), size.px(34.0)), Sense::hover());
            state(ui.painter(), size, pos2(rect.left(), rect.center().y), Align::Min, 17.0, color, 170.0, &said);
            if checked {
                let (rect, _) = ui.allocate_exact_size(vec2(size.px(140.0), size.px(34.0)), Sense::hover());
                words(ui.painter(), size, rect.left_center(), Align::Min, text_medium, 17.0, kit::accent(), 140.0, "Checked just now");
            }
        },
        |ui| {
            if rows.is_some() {
                let (rect, _) = ui.allocate_exact_size(vec2(size.px(270.0), size.px(44.0)), Sense::hover());
                find(mods, ui, size, rect);
                ui.add_space(size.px(14.0));
            }
            let wide = link_width(ui.painter(), size, true, "Check for updates");
            let (rect, _) = ui.allocate_exact_size(vec2(wide, size.px(44.0)), Sense::hover());
            pressed = link(ui, size, rect.left_center(), Align::Min, Some(parts::Glyph::Again), "Check for updates", kit::accent(), idle).clicked();
        },
    );
    if pressed {
        *action = Some(Action::Refresh);
    }
}

/// A glowing dot and its words (`parts::state`), placed in points.
#[allow(clippy::too_many_arguments)]
pub(super) fn state(painter: &Painter, size: Size, at: Pos2, align: Align, units: f32, color: Color32, most: f32, said: &str) -> Rect {
    parts::state(painter, size.fit(Pos2::ZERO), at.x / size.u, at.y / size.u, align, units, color, most, said)
}

/// What stands where the wall would: the list is on its way, couldn't be had,
/// or is empty.
fn nothing(ui: &mut Ui, size: Size, games: &GameList) {
    ui.vertical_centered(|ui| {
        // In the middle of what the window shows.
        let room = ui.clip_rect().bottom() - ui.cursor().top();
        ui.add_space(((room - size.px(300.0)) / 2.0).max(size.px(30.0)));
        let (rect, _) = ui.allocate_exact_size(vec2(size.px(150.0), size.px(150.0)), Sense::hover());
        crate_art::paint_crate(ui.painter(), Stand::in_rect(rect), "", Crate::Shut);
        ui.add_space(size.px(14.0));
        let say = |ui: &mut Ui, words: &str, of: fn(f32) -> FontId, units: f32, color: Color32| {
            ui.add(egui::Label::new(egui::RichText::new(words).font(size.font(of, units)).color(color)).wrap());
        };
        match games {
            GameList::Loading => {
                say(ui, "Loading the mod list\u{2026}", text, 18.0, pal::muted());
                ui.add(egui::Spinner::new().color(kit::accent()).size(size.px(28.0)));
            }
            GameList::Failed(message) => say(ui, message, text, 18.0, pal::error()),
            GameList::Loaded(_) => {
                say(ui, "No mods yet", text_strong, 28.0, pal::text());
                say(ui, "They turn up here by themselves.", text, 17.0, pal::text_body());
            }
        }
    });
}

/// The shelves and the card: side by side, each with its own scroll in a big
/// window; in a narrow one the page scrolls and the card stays in sight; in a
/// tiny one the card comes first.
fn wall(mods: &mut Mods, ui: &mut Ui, size: Size, rows: &[Row], action: &mut Option<Action>) {
    let mut drag = Drag { drop: Rect::NOTHING, released: None };
    let card = measure(size.shape).card;
    match size.shape {
        Shape::Usual | Shape::Vast => {
            let gap = if size.shape == Shape::Vast { 72.0 } else { 48.0 };
            let left = (ui.available_width() / size.u - gap - card).max(card);
            let weights = [left, card];
            let plan = Plan { usual: &weights, vast: &weights, narrow: &[] };
            pieces::columns(ui, size, "mods-columns", &plan, |ui, i| match i {
                0 => shelves(mods, ui, size, rows, &mut drag, action),
                _ => super::pick::show(mods, ui, size, rows, &mut drag, action),
            });
        }
        Shape::Narrow => {
            let gap = size.px(36.0);
            let (top, room) = (ui.cursor().min, ui.available_width());
            let card = size.px(card).min(room * 0.45);
            let left = room - gap - card;
            let at = Rect::from_min_size(top, vec2(left, f32::INFINITY));
            let mut shelf = ui.new_child(UiBuilder::new().id_salt("mods-shelves").max_rect(at));
            shelf.set_width(left);
            shelves(mods, &mut shelf, size, rows, &mut drag, action);
            // The card goes down the page with the window.
            let height = Id::unique("mods-card-height");
            let last: f32 = ui.data(|d| d.get_temp(height)).unwrap_or(0.0);
            let foot = shelf.min_rect().bottom().max(top.y + last);
            let y = ui.clip_rect().top().max(top.y).min((foot - last).max(top.y));
            let at = Rect::from_min_size(pos2(top.x + left + gap, y), vec2(card, f32::INFINITY));
            let mut side = ui.new_child(UiBuilder::new().id_salt("mods-card").max_rect(at));
            side.set_width(card);
            super::pick::show(mods, &mut side, size, rows, &mut drag, action);
            let tall = side.min_rect().height();
            ui.data_mut(|d| d.insert_temp(height, tall));
            let bottom = shelf.min_rect().bottom().max(top.y + tall);
            ui.allocate_rect(Rect::from_min_max(top, pos2(top.x + room, bottom)), Sense::hover());
        }
        Shape::Tiny => {
            super::pick::show(mods, ui, size, rows, &mut drag, action);
            ui.add_space(size.px(26.0));
            shelves(mods, ui, size, rows, &mut drag, action);
        }
    }
    if let Some((id, at)) = drag.released {
        if drag.drop.contains(at) {
            if let Some(row) = rows.iter().find(|r| r.view.entry.id == id) {
                *action = primary_action(row).map(|(_, a)| a);
            }
        }
    }
}

/// The find field, filling `rect`.
fn find(mods: &mut Mods, ui: &mut Ui, size: Size, rect: Rect) {
    let id = Id::unique(FILTER_ID);
    let focused = ui.memory(|m| m.has_focus(id));
    let line = if focused { kit::accent() } else { look().line };
    ui.painter().rect_stroke(rect, size.px(12.0), Stroke::new(size.px(1.5).max(1.0), line), StrokeKind::Inside);
    parts::Glyph::Find.paint(ui.painter(), size.fit(Pos2::ZERO), pos2(rect.left() + size.px(24.0), rect.center().y), 21.0, pal::muted());
    let font = size.font(text, 17.0);
    let room = Rect::from_min_max(rect.min + vec2(size.px(44.0), size.px(3.0)), rect.max - vec2(size.px(12.0), size.px(3.0)));
    let hint = fit::line(ui.painter(), room.width(), fit::LEAST_TEXT, font.clone(), 0.0, pal::muted(), "Find a game or mod");
    let field = egui::TextEdit::singleline(&mut mods.filter)
        .id(id)
        .font(font)
        .frame(egui::Frame::NONE)
        .margin(Margin::ZERO)
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(room.width())
        .min_size(room.size());
    let response = ui.put(room, field);
    if mods.filter.is_empty() {
        ui.painter().galley(pos2(room.left(), room.center().y - hint.size().y / 2.0), hint, pal::muted());
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Find a game or mod"));
    if std::mem::take(&mut mods.focus_filter) {
        response.request_focus();
    }
}

/// A game's shelf after another, each under its name.
fn shelves(mods: &mut Mods, ui: &mut Ui, size: Size, rows: &[Row], drag: &mut Drag, action: &mut Option<Action>) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let games = groups(rows, &mods.filter);
    if games.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(size.px(40.0));
            ui.add(egui::Label::new(egui::RichText::new("Nothing by that name").font(size.font(text_strong, 28.0)).color(pal::text())).wrap());
            ui.add_space(size.px(10.0));
            let wide = link_width(ui.painter(), size, false, "Show all");
            let (rect, _) = ui.allocate_exact_size(vec2(wide, size.px(34.0)), Sense::hover());
            if link(ui, size, rect.left_center(), Align::Min, None, "Show all", kit::accent(), true).clicked() {
                *action = Some(Action::ShowAll);
            }
        });
    }
    for (i, game) in games.iter().enumerate() {
        if i > 0 {
            ui.add_space(size.px(38.0));
        }
        game_head(mods, ui, size, rows, &game.id, &game.name, action);
        ui.add_space(size.px(6.0));
        let packs = visible_packs(rows, &game.id, &mods.filter);
        rack(mods, ui, size, &packs, drag, action);
    }
    // A crate that left the shelf while held is let go of.
    if !ui.input(|i| i.pointer.any_down()) {
        mods.dragging = None;
    }
}

/// A game's cartridge and name, and at the far end where it is on this PC.
fn game_head(mods: &Mods, ui: &mut Ui, size: Size, rows: &[Row], id: &str, name: &str, action: &mut Option<Action>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(44.0)), Sense::hover());
    let painter = ui.painter().clone();
    let y = rect.center().y;
    let cart = Rect::from_min_size(rect.min, vec2(size.px(44.0), size.px(44.0)));
    crate_art::paint_cartridge(&painter, Stand::in_rect(cart), id, name.chars().next().unwrap_or(' '), true);

    let in_game: Vec<&Row> = rows.iter().filter(|r| r.view.entry.game_id() == id).collect();
    let end = pos2(rect.right(), y);
    let idle = mods.busy.is_none();
    // Unknown (the manifest didn't load) counts as needing the game.
    let needs = in_game.iter().any(|r| r.view.info.as_ref().is_none_or(|i| i.needs_game));
    // The picked pack's own folder first; packs of one game share theirs.
    let found = in_game
        .iter()
        .find(|r| r.view.entry.id == mods.selected_pack)
        .and_then(|r| r.view.game_dir())
        .or_else(|| known_game_dir(rows, id));
    let dir = match (mods.chosen_dirs.get(id), found) {
        (Some(dir), _) => Some((dir.display().to_string(), "You picked it")),
        (None, Some(found)) => {
            let how = match found.source {
                DirSource::Auto => "Found by itself",
                DirSource::Saved => "Saved",
                DirSource::Manual => "You picked it",
            };
            Some((found.path.display().to_string(), how))
        }
        (None, None) => None,
    };
    let right = match (needs, dir) {
        (false, _) => {
            let shown = words(&painter, size, end, Align::Max, text, 16.0, pal::muted(), 220.0, "No game folder needed");
            if let Some(info) = in_game.iter().find_map(|r| r.view.info.as_ref()) {
                ui.interact(shown, ui.scope_id().with(("mods-nofolder", id)), Sense::hover()).tip(format!("Installs to {}", info.installs_to));
            }
            shown.width()
        }
        (true, Some((path, how))) => {
            let words = "Folder";
            let response = link(ui, size, end, Align::Max, Some(parts::Glyph::Folder), words, pal::muted(), idle);
            let wide = response.rect.width();
            if response.tip_titled(kit::accent(), "Change the game folder", format!("{path} ({how})")).clicked() {
                *action = Some(Action::ChooseGameFolder(id.to_owned()));
            }
            wide
        }
        (true, None) => {
            let response = link(ui, size, end, Align::Max, None, "Find the game", pal::amber(), idle);
            let wide = response.rect.width();
            if response.tip("Banada couldn\u{2019}t find it on this PC").clicked() {
                *action = Some(Action::ChooseGameFolder(id.to_owned()));
            }
            wide
        }
    };
    let room = (rect.width() - size.px(44.0 + 12.0 + 14.0) - right) / size.u;
    words(&painter, size, pos2(cart.right() + size.px(12.0), y), Align::Min, text_strong, 22.0, pal::text(), room.max(1.0), name);
}

/// The crates of one game, side by side on their ledges, going on to more rows.
fn rack(mods: &mut Mods, ui: &mut Ui, size: Size, packs: &[&Row], drag: &mut Drag, action: &mut Option<Action>) {
    let measure = measure(size.shape);
    let room = ui.available_width();
    let mut each = size.px(measure.item).min(room);
    // A shelf that all but fits stands a little closer rather than leave one
    // crate on a row of its own.
    let all = room / packs.len().max(1) as f32;
    if all < each && all >= each * 0.86 {
        each = all;
    }
    let picture = size.px(measure.picture).min(each - size.px(12.0));
    let across = ((room / each + 0.01) as usize).max(1);
    for (n, line) in packs.chunks(across).enumerate() {
        if n > 0 {
            ui.add_space(size.px(22.0));
        }
        // Two lines of a name at most; the row is as tall as its longest.
        let names: Vec<_> = line
            .iter()
            .map(|row| {
                let mut job = spaced_job(&row.view.entry.name, size.font(text_strong, 16.5), pal::text(), 0.0);
                job.halign = Align::Center;
                job.wrap.max_width = (each - size.px(22.0)).max(1.0);
                job.wrap.max_rows = 2;
                ui.painter().layout_job(job)
            })
            .collect();
        let tallest = names.iter().map(|g| g.size().y).fold(0.0, f32::max);
        let tall = size.px(6.0 + 4.0 + 3.0 + 10.0 + 4.0 + 22.0 + 10.0) + picture + tallest;
        let (strip, _) = ui.allocate_exact_size(vec2(room, tall), Sense::hover());
        for (i, (row, name)) in line.iter().zip(names).enumerate() {
            let cell = Rect::from_min_size(pos2(strip.left() + i as f32 * each, strip.top()), vec2(each, tall));
            thing(mods, ui, size, row, cell, picture, name, drag, action);
        }
    }
}

/// One crate: its picture on the ledge, its name and how it stands.
#[allow(clippy::too_many_arguments)]
fn thing(mods: &mut Mods, ui: &mut Ui, size: Size, row: &Row, cell: Rect, picture: f32, name: std::sync::Arc<egui::Galley>, drag: &mut Drag, action: &mut Option<Action>) {
    let id = &row.view.entry.id;
    let on = *id == mods.selected_pack;
    let can_drag = mods.busy.is_none() && primary_action(row).is_some();
    let sense = if can_drag { Sense::click_and_drag() } else { Sense::click() };
    let response = ui.interact(cell, ui.scope_id().with(("mods-crate", id)), sense);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &row.view.entry.name));
    let painter = ui.painter().clone();
    let over = response.hovered() || response.has_focus();
    if on {
        size.fit(Pos2::ZERO).card(&painter, cell, 18.0, 2.0, kit::accent(), 0.8);
    }
    let ledge = cell.top() + size.px(6.0) + picture + size.px(4.0);
    let color = if on { kit::accent() } else { shelf_blue() };
    let line = Rect::from_min_max(pos2(cell.left() + size.px(2.0), ledge), pos2(cell.right() - size.px(2.0), ledge + size.px(3.0).max(1.0)));
    fit::soft(&painter, line, size.px(1.5), color.gamma_multiply(0.45 * look().glow), size.px(8.0), false);
    painter.rect_filled(line, 0, color);

    let art = Rect::from_min_size(pos2(cell.center().x - picture / 2.0, cell.top() + size.px(6.0)), vec2(picture, picture));
    let mut stand = Stand::in_rect(art);
    if over && ui.style().animation_time > 0.0 {
        stand.center.y -= size.px(7.0);
        stand.turn = -0.05;
    }
    crate_art::paint_crate(&painter, stand, id, crate_of(row));

    let under = line.bottom() + size.px(10.0);
    let cut = name.elided;
    let tall = name.size().y;
    painter.galley(pos2(cell.center().x, under), name, pal::text());
    if cut {
        response.clone().tip(&row.view.entry.name);
    }
    let installing = mods.job.as_ref().is_some_and(|j| j.running() && j.pack_id == *id);
    let (color, said) = match mods.busy.as_ref().filter(|b| b.game_id == *id) {
        Some(_) if installing => (kit::accent(), "Installing"),
        Some(b) => (kit::accent(), b.what),
        None => status_words(&status_of(&row.view)),
    };
    state(&painter, size, pos2(cell.center().x, under + tall + size.px(15.0)), Align::Center, 15.5, color, (cell.width() - size.px(22.0)) / size.u, said);

    if response.drag_started() {
        mods.dragging = Some(id.clone());
    }
    if mods.dragging.as_ref() == Some(id) {
        let pointer = ui.input(|i| i.pointer.latest_pos());
        if let Some(pointer) = pointer {
            let ghost = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("mods-ghost")));
            let mut stand = Stand::in_rect(Rect::from_center_size(pointer, vec2(size.px(110.0), size.px(110.0))));
            stand.turn = -0.1;
            crate_art::paint_crate(&ghost, stand, id, crate_of(row));
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        if response.drag_stopped() {
            mods.dragging = None;
            drag.released = pointer.map(|p| (id.clone(), p));
        }
    }
    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        *action = Some(Action::SelectPack(id.clone()));
    }
}

/// The modal for the row that asks something.
fn question(mods: &Mods, ctx: &egui::Context, fit: Fit, action: &mut Option<Action>) {
    let GameList::Loaded(rows) = &mods.games else { return };
    let Some(row) = super::question(rows) else { return };
    let view = &row.view;
    let (id, name) = (&view.entry.id, &view.entry.name);
    // Each answer, and what it does.
    let (title, body, answers): (String, Vec<String>, Vec<(&str, Action)>) = if row.confirm_uninstall {
        (
            format!("Uninstall {name}?"),
            vec!["Your original files are put back.".into()],
            vec![("Yes, uninstall", Action::Uninstall(view.clone())), ("Keep it", Action::KeepMod(id.clone()))],
        )
    } else if row.confirm_repair {
        (
            format!("Repair {name}?"),
            vec!["Banada checks every file and puts back what\u{2019}s missing or changed. If you edited some yourself, it keeps a copy.".into()],
            vec![("Repair", Action::CheckFiles(view.clone())), ("Not now", Action::CancelRepair(id.clone()))],
        )
    } else if let Some(prompt) = &row.prompt {
        let later = ("Not now", Action::DismissPrompt(id.clone()));
        let another = ("Pick another folder", Action::PickFolder(view.clone()));
        let pick = ("Pick the folder", Action::PickFolder(view.clone()));
        let (title, message, answers) = match &prompt.problem {
            Some(PickProblem::NotAFolder) => (
                "That doesn\u{2019}t look right".to_owned(),
                "That folder doesn\u{2019}t look like the right one, so nothing was changed.".to_owned(),
                vec![another, later],
            ),
            Some(PickProblem::MissingFile { file, .. }) => (
                "That doesn\u{2019}t look right".to_owned(),
                format!("There\u{2019}s no {file} in that folder. Nothing was changed."),
                vec![another, ("Use it anyway", Action::UseAnyway(view.clone())), later],
            ),
            None if prompt.is_game => (
                format!("Where is {}?", view.entry.game_name()),
                "Banada couldn\u{2019}t find it by itself.".to_owned(),
                vec![pick, later],
            ),
            None => (
                format!("Where does \u{201c}{}\u{201d} go?", prompt.label),
                format!("This mod needs you to pick a folder for \u{201c}{}\u{201d}.", prompt.label),
                vec![pick, later],
            ),
        };
        (title, vec![message, prompt.hint.clone()], answers)
    } else {
        return;
    };
    let body: Vec<&str> = body.iter().map(String::as_str).collect();
    let buttons: Vec<Answer> = answers.iter().enumerate().map(|(i, a)| Answer { words: a.0, lit: i == 0 }).collect();
    let chosen = match ask::ask(ctx, fit, &title, &body, &buttons, mods.busy.is_none()) {
        Asked::Pressed(i) => answers.into_iter().nth(i),
        // Escape is the way out: the last answer of every question.
        Asked::Left => answers.into_iter().last(),
        Asked::Nothing => None,
    };
    if let Some((_, chosen)) = chosen {
        *action = Some(chosen);
    }
}
