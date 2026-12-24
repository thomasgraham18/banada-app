//! The page, drawn: the games on the left, the picked game's mods as crates on
//! shelves, and the picked mod beside the toolbox (pick.rs).
//!
//! It is laid out in the px of the approved drawing (`Canvas::px`); the shared
//! page parts take drawing units (`Canvas::parts`).

use banada_ui::tip::Tip as _;
use banada_ui::{
    self as kit,
    crate_art::{self, Crate, Stand},
    fit::{self, ask::{self, Answer, Asked}, parts, Arrangement, Fit},
    mono_bold, pal, spaced_job, text, text_medium, text_strong,
};
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, FontId, Id, LayerId, Margin, Order, Painter, Rect, Sense, Stroke, StrokeKind,
};

use super::{view::*, worker::{DirSource, PickProblem}, Action, GameList, Mods, Row, Tab, FILTER_ID};

/// Drawing units to a px of the drawing, on a full and on a small page.
const FULL: f32 = 1.5;
const SMALL: f32 = 1.3;
/// Narrower than this (px) a small page is one column.
const TINY: f32 = 720.0;

#[derive(Clone, Copy)]
pub(super) struct Canvas {
    pub(super) px: Fit,
    pub(super) parts: Fit,
    /// How many units of `parts` are a px.
    pub(super) unit: f32,
    pub(super) small: bool,
}

/// The line the crates and the games stand on.
fn shelf_blue() -> Color32 {
    pal::cyan().lerp_to_gamma(pal::violet(), 0.6)
}

/// Words that wrap, their top left at `x`, `y`. Returns how tall they are.
#[allow(clippy::too_many_arguments)]
pub(super) fn para(painter: &Painter, c: Canvas, x: f32, y: f32, width: f32, of: fn(f32) -> FontId, size: f32, color: Color32, words: &str) -> f32 {
    let mut job = spaced_job(words, c.px.font(of, size), color, 0.0);
    job.wrap.max_width = c.px.len(width);
    job.wrap.max_rows = 12;
    let galley = painter.layout_job(job);
    let tall = galley.size().y / c.px.k;
    painter.galley(c.px.pos(x, y), galley, color);
    tall
}

pub(super) fn words_wide(painter: &Painter, c: Canvas, of: fn(f32) -> FontId, size: f32, words: &str) -> f32 {
    painter.layout_job(spaced_job(words, c.px.font(of, size), pal::text(), 0.0)).size().x / c.px.k
}

/// Words that act like a link, a drawing before them if given; `x` is their
/// left, middle or right by `align`, `y` their middle. Returns whether it was
/// clicked and its width.
#[allow(clippy::too_many_arguments)]
pub(super) fn link(ui: &mut egui::Ui, c: Canvas, x: f32, y: f32, align: Align, glyph: Option<parts::Glyph>, words: &str, enabled: bool) -> (bool, f32) {
    let painter = ui.painter().clone();
    let icon = if glyph.is_some() { 29.0 } else { 0.0 };
    let wide = words_wide(&painter, c, text_medium, 17.0, words) + icon;
    let left = match align {
        Align::Min => x,
        Align::Center => x - wide / 2.0,
        Align::Max => x - wide,
    };
    let rect = c.px.rect(left, y - 16.0, wide, 32.0);
    let response = ui.interact(rect, ui.scope_id().with(("mods-link", words)), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, enabled, words));
    let over = enabled && (response.hovered() || response.has_focus());
    let color = if !enabled {
        kit::accent().gamma_multiply(0.4)
    } else if over {
        pal::text()
    } else {
        kit::accent()
    };
    if let Some(glyph) = glyph {
        glyph.paint(&painter, c.px, c.px.pos(left + 10.5, y), 21.0, color);
    }
    let shown = c.px.words(&painter, left + icon, y, Align::Min, text_medium, 17.0, 0.0, color, 0.0, words);
    if over {
        painter.hline(shown.x_range(), shown.bottom() + c.px.len(1.0), Stroke::new(1.0, color));
    }
    let clicked = enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked();
    (clicked, wide)
}

/// Where the parts of the page go, in px.
struct Columns {
    games: Rect,
    bench: Rect,
    pick: Rect,
}

pub(super) fn show(mods: &mut Mods, ui: &mut egui::Ui) -> Option<Action> {
    fit::bar_in_margin(ui);
    let margin = Margin { left: kit::PAGE_MARGIN_X as i8, right: kit::PAGE_MARGIN_X as i8, top: kit::PAGE_MARGIN_TOP as i8, bottom: 20 };
    egui::ScrollArea::vertical()
        .id_salt("mods-page")
        .auto_shrink([false, false])
        .show(ui, |ui| egui::Frame::new().inner_margin(margin).show(ui, |ui| page(mods, ui)).inner)
        .inner
}

fn page(mods: &mut Mods, ui: &mut egui::Ui) -> Option<Action> {
    let sheet = Fit::page(ui);
    let small = sheet.arrangement == Arrangement::Small;
    let unit = if small { SMALL } else { FULL };
    let px = Fit::new(sheet.fit.origin, sheet.fit.k * unit);
    let c = Canvas { px, parts: Fit::new(px.origin, px.k / unit), unit, small };
    let width = sheet.size.x / unit;
    ui.set_clip_rect(ui.clip_rect().expand2(vec2(px.len(20.0), 0.0)));

    let mut action = None;
    header(mods, ui, c, width, &mut action);
    let top = 80.0;
    // Taken out while drawn: the find field writes to `mods` over the rows.
    let games = std::mem::replace(&mut mods.games, GameList::Loading);
    let height = match &games {
        GameList::Loaded(rows) if !rows.is_empty() => {
            let tiny = small && width < TINY;
            let [games, pick, gap] = if small {
                [width, (width * 0.4).min(340.0), 26.0]
            } else {
                [[220.0, 270.0, 320.0], [320.0, 410.0, 470.0], [24.0, 40.0, 60.0]].map(|by| sheet.wide(by.map(|v| v * unit)) / unit)
            };
            let mut at = Columns {
                games: Rect::from_min_size(pos2(0.0, top), vec2(games, 0.0)),
                bench: Rect::from_min_size(pos2(games + gap, top), vec2(width - games - pick - 2.0 * gap, 0.0)),
                pick: Rect::from_min_size(pos2(width - pick, top), vec2(pick, 0.0)),
            };
            let mut drop = Rect::NOTHING;
            if tiny {
                // One column, the picked mod before the shelves.
                at.games.set_width(width);
                let y = games_strip(mods, ui, c, rows, at.games, true, &mut action) + 18.0;
                at.pick = Rect::from_min_size(pos2(0.0, y), vec2(width, 0.0));
                let y = super::pick::show(mods, ui, c, rows, at.pick, &mut drop, &mut action) + 18.0;
                at.bench = Rect::from_min_size(pos2(0.0, y), vec2(width, 0.0));
                bench(mods, ui, c, rows, at.bench, drop, &mut action)
            } else if small {
                let y = games_strip(mods, ui, c, rows, at.games, false, &mut action) + 18.0;
                at.bench = Rect::from_min_size(pos2(0.0, y), vec2(width - pick - gap, 0.0));
                at.pick.set_top(y);
                at.pick.set_height(0.0);
                let right = super::pick::show(mods, ui, c, rows, at.pick, &mut drop, &mut action);
                bench(mods, ui, c, rows, at.bench, drop, &mut action).max(right)
            } else {
                let right = super::pick::show(mods, ui, c, rows, at.pick, &mut drop, &mut action);
                let left = games_column(mods, ui, c, rows, at.games, &mut action);
                bench(mods, ui, c, rows, at.bench, drop, &mut action).max(right).max(left)
            }
        }
        _ => nothing(ui, c, &games, width, top),
    };
    mods.games = games;
    ui.allocate_rect(c.px.rect(0.0, 0.0, width, height), Sense::hover());
    question(mods, ui.ctx(), c, &mut action);
    action
}

fn header(mods: &Mods, ui: &mut egui::Ui, c: Canvas, width: f32, action: &mut Option<Action>) {
    let painter = ui.painter().clone();
    let title = c.px.title(&painter, 4.0, 36.0, Align::Min, 58.0, 0.0, "Mods");
    let mut x = (title.right() - c.px.origin.x) / c.px.k + 22.0;
    if let GameList::Loaded(rows) = &mods.games {
        if !rows.is_empty() {
            let updates = rows.iter().filter(|r| has_update(r)).count();
            let (color, words) = if updates > 0 { (pal::amber(), format!("{updates} to update")) } else { (pal::mint(), "All up to date".to_owned()) };
            let u = c.unit;
            let shown = parts::state(&painter, c.parts, x * u, 38.0 * u, Align::Min, 17.0 * u, color, 260.0 * u, &words);
            x += shown.width() / c.px.k + 22.0;
        }
    }
    if mods.checked {
        c.px.words(&painter, x, 38.0, Align::Min, text_medium, 17.0, 0.0, kit::accent(), width - x - 230.0, "Checked just now");
    }
    if link(ui, c, width, 38.0, Align::Max, Some(parts::Glyph::Again), "Check for updates", mods.busy.is_none()).0 {
        *action = Some(Action::Refresh);
    }
}

/// What stands where the shelves would: the list is on its way, couldn't be
/// had, or is empty.
fn nothing(ui: &mut egui::Ui, c: Canvas, games: &GameList, width: f32, top: f32) -> f32 {
    let painter = ui.painter().clone();
    let middle = width / 2.0;
    crate_art::paint_crate(&painter, Stand::in_rect(c.px.rect(middle - 65.0, top + 50.0, 130.0, 130.0)), "", Crate::Shut);
    let (words, color) = match games {
        GameList::Loading => ("Loading the mod list\u{2026}", pal::muted()),
        GameList::Failed(message) => (message.as_str(), pal::error()),
        GameList::Loaded(_) => ("There are no mods yet. They turn up here by themselves.", pal::text_body()),
    };
    let room = (width - 40.0).min(620.0);
    let mut job = spaced_job(words, c.px.font(text, 18.0), color, 0.0);
    (job.halign, job.wrap.max_width, job.wrap.max_rows) = (Align::Center, c.px.len(room), 8);
    let galley = painter.layout_job(job);
    let tall = galley.size().y / c.px.k;
    painter.galley(c.px.pos(middle, top + 200.0), galley, color);
    if matches!(games, GameList::Loading) {
        let spinner = Rect::from_center_size(c.px.pos(middle, top + 200.0 + tall + 30.0), c.px.vec(28.0, 28.0));
        egui::Spinner::new().color(kit::accent()).paint_at(ui, spinner);
    }
    top + 250.0 + tall
}

/// The find field, filling `rect` (px).
fn find(mods: &mut Mods, ui: &mut egui::Ui, c: Canvas, rect: Rect) {
    let id = Id::unique(FILTER_ID);
    let focused = ui.memory(|m| m.has_focus(id));
    let line = if focused { kit::accent() } else { kit::look().line };
    let place = c.px.rect(rect.left(), rect.top(), rect.width(), rect.height());
    ui.painter().rect_stroke(place, c.px.len(12.0), Stroke::new(c.px.len(1.5).max(1.0), line), StrokeKind::Inside);
    parts::Glyph::Find.paint(ui.painter(), c.px, c.px.pos(rect.left() + 25.0, rect.center().y), 21.0, pal::muted());
    let font = c.px.font(text, 17.0);
    let room = c.px.rect(rect.left() + 46.0, rect.top() + 3.0, rect.width() - 58.0, rect.height() - 6.0);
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

/// One game: its cartridge, its name and how it stands.
#[allow(clippy::too_many_arguments)]
fn game(mods: &Mods, ui: &mut egui::Ui, c: Canvas, rows: &[Row], group: &Group, rect: Rect, cart: f32, action: &mut Option<Action>) {
    let on = group.id == mods.selected_game;
    let place = c.px.rect(rect.left(), rect.top(), rect.width(), rect.height());
    let response = ui.interact(place, ui.scope_id().with(("mods-game", &group.id)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &group.name));
    let painter = ui.painter().clone();
    let color = crate_art::game_color(&group.id);
    let over = response.hovered() || response.has_focus();
    if on {
        c.px.card(&painter, place, 16.0, 2.0, color, 0.8);
    } else {
        if over {
            painter.rect_filled(place, c.px.len(16.0), kit::accent().gamma_multiply(0.05));
        }
        painter.rect_filled(c.px.rect(rect.left(), rect.bottom() - 3.0, rect.width(), 3.0), 0, shelf_blue());
    }
    let mut stand = Stand::in_rect(c.px.rect(rect.left() + 12.0, rect.center().y - cart / 2.0, cart, cart));
    if over && ui.style().animation_time > 0.0 {
        stand.center.y -= c.px.len(3.0);
        stand.turn = -0.09;
    }
    crate_art::paint_cartridge(&painter, stand, &group.id, group.name.chars().next().unwrap_or(' '), on);
    let x = rect.left() + 12.0 + cart + 14.0;
    let room = rect.right() - 8.0 - x;
    let updates = rows.iter().filter(|r| r.view.entry.game_id() == group.id && has_update(r)).count();
    let y = rect.center().y;
    c.px.words(&painter, x, y - 11.0, Align::Min, text_strong, 18.0, 0.0, pal::text(), room, &group.name);
    let (under, ink) = if updates > 0 { (format!("{updates} to update"), pal::amber()) } else { (plural(group.count, "mod"), pal::muted()) };
    c.px.words(&painter, x, y + 13.0, Align::Min, text, 16.0, 0.0, ink, room, &under);
    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        *action = Some(Action::SelectGame(group.id.clone()));
    }
}

/// The find field over the games. Returns the column's foot.
fn games_column(mods: &mut Mods, ui: &mut egui::Ui, c: Canvas, rows: &[Row], at: Rect, action: &mut Option<Action>) -> f32 {
    find(mods, ui, c, Rect::from_min_size(at.min, vec2(at.width(), 46.0)));
    let mut y = at.top() + 46.0 + 18.0;
    for group in groups(rows, &mods.filter) {
        game(mods, ui, c, rows, &group, Rect::from_min_size(pos2(at.left(), y), vec2(at.width(), 108.0)), 84.0, action);
        y += 108.0 + 14.0;
    }
    y
}

/// The games side by side, on a small page: beside the find field, or under it
/// where there is only one column. Returns the strip's foot.
fn games_strip(mods: &mut Mods, ui: &mut egui::Ui, c: Canvas, rows: &[Row], at: Rect, under: bool, action: &mut Option<Action>) -> f32 {
    const HIGH: f32 = 64.0;
    const GAP: f32 = 12.0;
    let field = if under { at.width() } else { 218.0 };
    find(mods, ui, c, Rect::from_min_size(pos2(at.left(), at.top() + if under { 0.0 } else { (HIGH - 46.0) / 2.0 }), vec2(field, 46.0)));
    let left = if under { at.left() } else { at.left() + field + GAP };
    let top = if under { at.top() + 46.0 + GAP } else { at.top() };
    let groups = groups(rows, &mods.filter);
    let room = at.right() - left;
    let across = (((room + GAP) / (190.0 + GAP)) as usize).clamp(1, groups.len().max(1));
    let each = (room - GAP * (across - 1) as f32) / across as f32;
    for (i, group) in groups.iter().enumerate() {
        let spot = pos2(left + (i % across) as f32 * (each + GAP), top + (i / across) as f32 * (HIGH + GAP));
        game(mods, ui, c, rows, group, Rect::from_min_size(spot, vec2(each, HIGH)), 52.0, action);
    }
    let lines = groups.len().div_ceil(across).max(1);
    (top + lines as f32 * (HIGH + GAP) - GAP).max(at.top() + 46.0)
}

/// Words in a row that goes on to the next line: where the game is.
#[allow(clippy::too_many_arguments)]
fn folder_line(mods: &Mods, ui: &mut egui::Ui, c: Canvas, rows: &[Row], selected: &Row, x: f32, y: f32, room: f32, action: &mut Option<Action>, draw: bool) -> (f32, f32) {
    enum Bit {
        Words(String, Color32),
        Missing,
        Link(&'static str),
    }
    let game = selected.view.entry.game_id();
    let info = selected.view.info.as_ref();
    // Unknown (the manifest didn't load) counts as needing the game.
    let bits = if let Some(info) = info.filter(|i| !i.needs_game) {
        vec![Bit::Words(format!("Installs to {}", info.installs_to), pal::text_body()), Bit::Words("(no game folder needed)".into(), pal::muted())]
    } else {
        // Packs of one game share its folder: if this one hasn't found it, use theirs.
        let found = selected.view.game_dir().or_else(|| known_game_dir(rows, game));
        let how = |words: &str| Bit::Words(words.into(), pal::mint());
        let path = |dir: &std::path::Path| Bit::Words(dir.display().to_string(), pal::text_body());
        match (mods.chosen_dirs.get(game), found) {
            (Some(dir), _) => vec![path(dir), how("You picked it"), Bit::Link("Change")],
            (None, Some(found)) => {
                let source = match found.source {
                    DirSource::Auto => "Found by itself",
                    DirSource::Saved => "Saved",
                    DirSource::Manual => "You picked it",
                };
                vec![path(&found.path), how(source), Bit::Link("Change")]
            }
            (None, None) => vec![Bit::Missing, Bit::Link("Show me where it is")],
        }
    };
    let painter = ui.painter().clone();
    let (mut at, mut line, mut widest) = (0.0, 0.0, 0.0_f32);
    for bit in bits {
        let wide = match &bit {
            Bit::Words(w, _) => words_wide(&painter, c, text, 16.0, w).min(room),
            Bit::Missing => words_wide(&painter, c, text_medium, 16.0, "Game not found on this PC") + 18.0,
            Bit::Link(w) => words_wide(&painter, c, text_medium, 17.0, w),
        };
        if at > 0.0 && at + wide > room {
            (at, line) = (0.0, line + 30.0);
        }
        if draw {
            let middle = y + line + 15.0;
            match bit {
                Bit::Words(w, color) => {
                    let shown = c.px.words(&painter, x + at, middle, Align::Min, text, 16.0, 0.0, color, room, &w);
                    if words_wide(&painter, c, text, 16.0, &w) > room {
                        ui.interact(shown, ui.scope_id().with(("mods-where", &w)), Sense::hover()).tip(w);
                    }
                }
                Bit::Missing => {
                    let u = c.unit;
                    parts::state(&painter, c.parts, (x + at) * u, middle * u, Align::Min, 16.0 * u, pal::amber(), room * u, "Game not found on this PC");
                }
                Bit::Link(w) => {
                    if link(ui, c, x + at, middle, Align::Min, None, w, mods.busy.is_none()).0 {
                        *action = Some(Action::ChooseGameFolder(game.to_owned()));
                    }
                }
            }
        }
        widest = widest.max(at + wide);
        at += wide + 14.0;
    }
    (widest, line + 30.0)
}

/// The sign, the tabs, where the game is and the shelves. Returns its foot.
fn bench(mods: &mut Mods, ui: &mut egui::Ui, c: Canvas, rows: &[Row], at: Rect, drop: Rect, action: &mut Option<Action>) -> f32 {
    let painter = ui.painter().clone();
    let (x, width) = (at.left(), at.width());
    let mut y = at.top();
    let in_game: Vec<&Row> = rows.iter().filter(|r| r.view.entry.game_id() == mods.selected_game).collect();
    if let Some(first) = in_game.first() {
        let name = first.view.entry.game_name();
        if !c.small {
            let u = c.unit;
            let sign = parts::Sign::new(name, crate_art::game_color(&mods.selected_game), 44.0 * u);
            let wide = (sign.width(&painter, c.parts) / u).min(width);
            sign.paint(&painter, c.parts, (x + (width - wide) / 2.0) * u, (y + 34.0) * u, wide * u, 80.0 * u, 34.0 * u);
            y += 34.0 + 80.0 + 16.0;
        }
        let updates = in_game.iter().filter(|r| has_update(r)).count();
        let counted = if updates > 0 { format!("Updates {updates}") } else { "Updates".to_owned() };
        let names = ["All", "Installed", counted.as_str()];
        let tabs = names.iter().map(|n| painter.layout_job(spaced_job(&n.to_uppercase(), c.px.font(mono_bold, 15.5), pal::text(), 0.06)).size().x / c.px.k + 36.0).sum::<f32>().min(width);
        // The tabs write at 16 units.
        let seg = Fit::new(c.px.origin, c.px.k * 15.5 / 16.0);
        let chosen = match mods.tab {
            Tab::All => 0,
            Tab::Installed => 1,
            Tab::Updates => 2,
        };
        if let Some(i) = seg.segmented(ui, c.px.rect(x, y, tabs, 45.0), &names, chosen) {
            *action = Some(Action::SetTab([Tab::All, Tab::Installed, Tab::Updates][i]));
        }
        let selected = in_game.iter().find(|r| r.view.entry.id == mods.selected_pack).unwrap_or(first);
        let beside = width - tabs - 24.0;
        let (wide, tall) = folder_line(mods, ui, c, rows, selected, 0.0, 0.0, width, action, false);
        if tall <= 30.0 && wide <= beside {
            folder_line(mods, ui, c, rows, selected, x + width - wide, y + 7.0, wide + 1.0, action, true);
            y += 45.0;
        } else {
            y += 45.0 + 10.0;
            folder_line(mods, ui, c, rows, selected, x, y, width, action, true);
            y += tall;
        }
        y += 16.0;
    }
    shelves(mods, ui, c, rows, Rect::from_min_size(pos2(x, y), vec2(width, 0.0)), drop, action)
}

fn shelves(mods: &mut Mods, ui: &mut egui::Ui, c: Canvas, rows: &[Row], at: Rect, drop: Rect, action: &mut Option<Action>) -> f32 {
    let painter = ui.painter().clone();
    let (x, top, width) = (at.left(), at.top(), at.width());
    let visible = visible_packs(rows, &mods.selected_game, mods.tab, &mods.filter);
    if visible.is_empty() {
        let middle = x + width / 2.0;
        crate_art::paint_crate(&painter, Stand::in_rect(c.px.rect(middle - 65.0, top + 30.0, 130.0, 130.0)), "", Crate::Shut);
        c.px.words(&painter, middle, top + 184.0, Align::Center, text, 18.0, 0.0, pal::text_body(), width, "Nothing to show here.");
        if link(ui, c, middle, top + 218.0, Align::Center, None, "Show all", true).0 {
            *action = Some(Action::ShowAll);
        }
        return top + 240.0;
    }
    let (least, size) = match () {
        _ if c.small => (160.0, 98.0),
        _ if width > 1100.0 => (240.0, 160.0),
        _ => (196.0, 132.0),
    };
    let across = ((width / least) as usize).max(1);
    let each = width / across as f32;
    let high = size + 80.0;
    let moving = ui.style().animation_time > 0.0;
    let idle = mods.busy.is_none();
    for (i, row) in visible.iter().enumerate() {
        let id = &row.view.entry.id;
        let cell = Rect::from_min_size(pos2(x + (i % across) as f32 * each, top + (i / across) as f32 * (high + 20.0)), vec2(each, high));
        let place = c.px.rect(cell.left(), cell.top(), cell.width(), cell.height());
        let on = *id == mods.selected_pack;
        let can_drag = idle && primary_action(row).is_some();
        let sense = if can_drag { Sense::click_and_drag() } else { Sense::click() };
        let response = ui.interact(place, ui.scope_id().with(("mods-crate", id)), sense);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &row.view.entry.name));
        let over = response.hovered() || response.has_focus();
        let shelf = cell.top() + 10.0 + size - 9.0;
        if on {
            c.px.card(&painter, place, 18.0, 2.0, kit::accent(), 1.0);
        }
        let inset = if on { 10.0 } else { 0.0 };
        let line = c.px.rect(cell.left() + inset, shelf, cell.width() - 2.0 * inset, 3.0);
        fit::soft(&painter, line, c.px.len(1.5), shelf_blue().gamma_multiply(0.45 * kit::look().glow), c.px.len(8.0), false);
        painter.rect_filled(line, 0, shelf_blue());

        let middle = cell.center().x;
        let mut stand = Stand::in_rect(c.px.rect(middle - size / 2.0, cell.top() + 10.0, size, size));
        if over && moving {
            stand.center.y -= c.px.len(9.0);
            stand.turn = -0.05;
        }
        crate_art::paint_crate(&painter, stand, id, crate_of(row));
        let name = c.px.words(&painter, middle, shelf + 27.0, Align::Center, text_strong, 18.0, 0.0, pal::text(), each - 12.0, &row.view.entry.name);
        if words_wide(&painter, c, text_strong, 18.0, &row.view.entry.name) * c.px.k > name.width() + 1.0 {
            response.clone().tip(&row.view.entry.name);
        }
        let installing = mods.job.as_ref().is_some_and(|j| j.running() && j.pack_id == *id);
        let (color, word) = match mods.busy.as_ref().filter(|b| b.game_id == *id) {
            Some(_) if installing => (kit::accent(), "Installing"),
            Some(b) => (kit::accent(), b.what),
            None => status_words(&status_of(&row.view)),
        };
        let u = c.unit;
        parts::state(&painter, c.parts, middle * u, (shelf + 52.0) * u, Align::Center, 17.0 * u, color, (each - 8.0) * u, word);

        if response.drag_started() {
            mods.dragging = Some(id.clone());
        }
        if mods.dragging.as_ref() == Some(id) {
            let pointer = ui.input(|i| i.pointer.latest_pos());
            if let Some(pointer) = pointer {
                let ghost = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("mods-ghost")));
                let mut stand = Stand::in_rect(Rect::from_center_size(pointer, c.px.vec(120.0, 120.0)));
                stand.turn = -0.1;
                crate_art::paint_crate(&ghost, stand, id, crate_of(row));
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            }
            if response.drag_stopped() {
                mods.dragging = None;
                if pointer.is_some_and(|p| drop.contains(p)) {
                    *action = primary_action(row).map(|(_, a)| a);
                }
            }
        }
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            *action = Some(Action::SelectPack(id.clone()));
        }
    }
    // A crate that left the shelf while held is let go of.
    if !ui.input(|i| i.pointer.any_down()) {
        mods.dragging = None;
    }
    top + visible.len().div_ceil(across) as f32 * (high + 20.0)
}

/// The modal for the row that asks something.
fn question(mods: &Mods, ctx: &egui::Context, c: Canvas, action: &mut Option<Action>) {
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
    let chosen = match ask::ask(ctx, c.parts, &title, &body, &buttons, mods.busy.is_none()) {
        Asked::Pressed(i) => answers.into_iter().nth(i),
        // Escape is the way out: the last answer of every question.
        Asked::Left => answers.into_iter().last(),
        Asked::Nothing => None,
    };
    if let Some((_, chosen)) = chosen {
        *action = Some(chosen);
    }
}
