//! The five parts' lists. They are long (hundreds of apps and tweaks), so
//! only the rows in view are drawn; the others just keep their room.

use banada_ui::tip::Tip as _;
use banada_core::winutil::{App, Item, Kind, Lists, Undo};
use eframe::emath::GuiRounding;
use banada_ui::{
    self as kit, boxed,
    pieces::{self, Glyph, Press, Size, Tick},
    sticker::Sticker,
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo};

use super::{
    super::{plan, plan::UPDATE_MODES, Action, Part, WinUtil},
    say,
    side::named,
};

/// Does `search` (already in lower case) appear in any of these?
fn matches(search: &str, texts: &[&str]) -> bool {
    search.is_empty() || texts.iter().any(|t| t.to_lowercase().contains(search))
}

/// The groups of a list, in the order they first appear.
fn groups<T>(all: &[T], shown: impl Fn(&T) -> bool, group: impl Fn(&T) -> &str) -> Vec<(String, Vec<&T>)> {
    let mut out: Vec<(String, Vec<&T>)> = Vec::new();
    for item in all.iter().filter(|i| shown(i)) {
        let name = group(item);
        match out.iter_mut().find(|(n, _)| n == name) {
            Some((_, items)) => items.push(item),
            None => out.push((name.to_owned(), vec![item])),
        }
    }
    out
}

/// Is this row in view, or near enough that the keyboard can walk on to it?
fn seen(ui: &Ui, row: Rect) -> bool {
    ui.is_rect_visible(row.expand2(vec2(0.0, 3.0 * row.height())))
}

/// Bring what the keyboard has just reached into view.
fn follow(response: &egui::Response) {
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
}

/// How many columns at least `least` units wide fit, and how wide each is.
fn columns(ui: &Ui, size: Size, least: f32, gap: f32) -> (usize, f32) {
    let (width, gap) = (ui.available_width(), size.px(gap));
    let n = (((width + gap) / (size.px(least) + gap)) as usize).max(1);
    (n, (width - gap * (n - 1) as f32) / n as f32)
}

/// What an app is, shown while the mouse is on it.
fn app_tip(response: &egui::Response, size: Size, app: &App) {
    response.clone().tip_ui(|ui| {
        ui.set_max_width(size.px(308.0));
        ui.add(egui::Label::new(RichText::new(&app.name).font(size.font(text_strong, 17.5)).color(kit::pal::text())).wrap());
        if app.foss {
            pieces::tag(ui, size, "Open source", kit::pal::mint());
        }
        if !app.description.is_empty() {
            say(ui, size, &app.description, 16.0, kit::pal::muted());
        }
        if !app.installable {
            say(ui, size, "WinUtil can't install this one.", 16.0, kit::pal::amber());
        }
    });
}

/// One thing WinUtil offers, as a list draws it.
struct Line<'a> {
    name: &'a str,
    about: &'a str,
}

impl WinUtil {
    /// The chosen part's list. False when the search leaves nothing.
    pub(super) fn draw_part(&mut self, ui: &mut Ui, size: Size, lists: &Lists, search: &str, action: &mut Option<Action>) -> bool {
        match self.part {
            Part::Apps => self.draw_apps(ui, size, lists, search, action),
            Part::Tweaks => {
                if search.is_empty() {
                    presets(ui, size, lists, false, action);
                }
                self.draw_items(ui, size, lists, &lists.tweaks, search, action)
            }
            Part::Features => self.draw_items(ui, size, lists, &lists.features, search, action),
            Part::BuiltIn => {
                say(ui, size, "Tick the apps that came with Windows and that you want to remove.", 17.0, kit::pal::text());
                ui.add_space(size.px(16.0).round());
                if search.is_empty() {
                    presets(ui, size, lists, true, action);
                }
                self.draw_built_in(ui, size, lists, search, action)
            }
            Part::Updates => self.draw_updates(ui, size, lists, search, action),
        }
    }

    /// The apps as a grid: as many columns as fit, descriptions on hover.
    fn draw_apps(&mut self, ui: &mut Ui, size: Size, lists: &Lists, search: &str, action: &mut Option<Action>) -> bool {
        let groups = groups(&lists.apps, |a| matches(search, &[&a.name, &a.description]), |a| &a.category);
        let (n, cell) = columns(ui, size, 218.0, 16.0);
        for (name, apps) in &groups {
            pieces::head(ui, size, name, |ui| {
                pieces::muted(ui, size, &apps.len().to_string());
            });
            for row in apps.chunks(n) {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(42.0)), Sense::hover());
                ui.add_space((size.px(2.0) - ui.spacing().item_spacing.y).round());
                if !seen(ui, rect) {
                    continue;
                }
                for (i, app) in row.iter().enumerate() {
                    let at = pos2(rect.left() + i as f32 * (cell + size.px(16.0)), rect.top());
                    self.app_cell(ui, size, lists, app, Rect::from_min_size(at, vec2(cell, rect.height())).round_ui(), action);
                }
            }
            ui.add_space(size.px(28.0).round());
        }
        !groups.is_empty()
    }

    /// Icon and name, the whole cell ticked; on hover, a way to its website.
    fn app_cell(&mut self, ui: &mut Ui, size: Size, lists: &Lists, app: &App, rect: Rect, action: &mut Option<Action>) {
        let id = ui.scope_id().with(("app", &app.key));
        let on = self.picks.ticked.contains(&app.key);
        let response = ui.interact(rect, id, if app.installable { Sense::click() } else { Sense::hover() });
        response.widget_info(|| WidgetInfo::selected(egui::Role::CheckBox, app.installable, on, &app.name));
        follow(&response);
        let site = app.link.starts_with("https://").then(|| {
            let at = Rect::from_center_size(pos2(rect.right() - size.px(20.0), rect.center().y), egui::Vec2::splat(size.px(28.0))).round_ui();
            let link = ui.interact(at, id.with("site"), Sense::click());
            let label = format!("{} website", app.name);
            link.widget_info(|| WidgetInfo::labeled(egui::Role::Link, true, &label));
            follow(&link);
            (at, link)
        });
        let hot = response.hovered() || response.has_focus() || site.as_ref().is_some_and(|s| s.1.hovered() || s.1.has_focus());
        let painter = ui.painter();
        let radius = size.px(11.0);
        if on {
            let glow = kit::look().glow;
            if glow > 0.0 {
                kit::fit::soft(painter, rect, radius, kit::accent().gamma_multiply(0.35 * glow), size.px(10.0), false);
            }
            painter.rect_stroke(rect, radius, Stroke::new(size.px(1.5).max(1.0), kit::accent()), StrokeKind::Inside);
        } else if hot && app.installable {
            painter.rect_stroke(rect, radius, Stroke::new(size.px(1.5).max(1.0), kit::look().line), StrokeKind::Inside);
        }
        let fade = if app.installable { 1.0 } else { 0.42 };
        let side = size.px(28.0);
        let icon = Rect::from_min_size(pos2(rect.left() + size.px(8.0), rect.center().y - side / 2.0), egui::Vec2::splat(side));
        painter.rect_filled(icon, size.px(7.0), kit::pal::text().gamma_multiply(0.08 * fade));
        if let Some(t) = self.icons.get(ui.ctx(), &app.key, lists.icons.get(&app.key)) {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(t.id(), icon.shrink(size.px(3.0)), uv, Color32::WHITE.gamma_multiply(fade));
        }
        let painter = ui.painter();
        let color = if on { kit::accent() } else { kit::pal::text() }.gamma_multiply(fade);
        let left = icon.right() + size.px(11.0);
        let mut right = rect.right() - size.px(8.0);
        if site.is_some() && hot {
            right -= size.px(28.0);
        }
        if on {
            // Drawn, not written: the app's letters have no tick.
            right -= size.px(14.0);
            let at = |x: f32, y: f32| pos2(right + size.px(x), rect.center().y + size.px(y));
            painter.add(egui::Shape::line(vec![at(1.0, 0.5), at(5.0, 4.5), at(12.0, -4.5)], Stroke::new(size.px(2.4).max(1.5), color)));
            right -= size.px(8.0);
        }
        let mut job = egui::text::LayoutJob::simple_singleline(app.name.clone(), size.font(text, 17.0), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - left).max(1.0));
        let name = painter.layout_job(job);
        painter.galley(pos2(left, rect.center().y - name.size().y / 2.0), name, color);
        pieces::focus_ring(painter, size, rect, &response);
        if let Some((at, link)) = &site {
            if hot {
                let color = if link.hovered() || link.has_focus() { kit::accent() } else { kit::pal::muted() };
                pieces::glyph(painter, at.shrink(size.px(5.0)), Glyph::Out, color);
                pieces::focus_ring(painter, size, *at, link);
            }
            if link.clone().on_hover_cursor(CursorIcon::PointingHand).tip("Website").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&app.link));
            }
        }
        app_tip(&response, size, app);
        if app.installable && response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            *action = Some(Action::Tick(app.key.clone(), !on));
        }
    }

    /// Tweaks, features and fixes, by group.
    fn draw_items(&self, ui: &mut Ui, size: Size, lists: &Lists, items: &[Item], search: &str, action: &mut Option<Action>) -> bool {
        // "Install Features" is WinUtil's own Apply button.
        let shown = |i: &Item| i.key != "WPFFeatureInstall" && matches(search, &[&i.name, &i.description]);
        let mut groups = groups(items, shown, |i| &i.category);
        // The risky ones last, as in WinUtil.
        groups.sort_by_key(|(_, items)| items.iter().any(|i| i.caution));
        for (name, items) in &groups {
            if items.iter().any(|i| i.caution) {
                pieces::head(ui, size, name, |ui| {
                    pieces::tag(ui, size, "Caution, these can break things", kit::pal::amber());
                });
            } else {
                pieces::label(ui, size, name);
            }
            self.grid(ui, size, items, |i| Line { name: &i.name, about: &i.description }, |this, ui, cell, i| {
                this.item(ui, size, lists, i, cell, action)
            }, |this, ui, i| this.extra_height(ui, size, i));
            ui.add_space(size.px(28.0).round());
        }
        whole_points(ui);
        !groups.is_empty()
    }

    /// The items in as many columns as fit; each row as high as its highest,
    /// which `height` says, and drawn only when in view.
    fn grid<T>(
        &self,
        ui: &mut Ui,
        size: Size,
        items: &[&T],
        line: impl for<'a> Fn(&'a T) -> Line<'a>,
        mut draw: impl FnMut(&Self, &mut Ui, Rect, &T),
        height: impl Fn(&Self, &Ui, &T) -> Extra,
    ) {
        let (n, cell) = columns(ui, size, 430.0, 44.0);
        for row in items.chunks(n) {
            let high = row
                .iter()
                .map(|item| {
                    let Line { name, about, .. } = line(item);
                    let extra = height(self, ui, item);
                    let room = (cell - extra.beside).max(size.px(120.0));
                    let name = pieces::lay(ui, size, name, text_strong, 18.0, Color32::PLACEHOLDER, room - extra.before).size().y;
                    let about_room = if extra.full { cell } else { room };
                    let about = if about.is_empty() { 0.0 } else { pieces::lay(ui, size, about, text, 15.5, Color32::PLACEHOLDER, about_room).size().y };
                    (name.max(size.px(36.0)) + about + size.px(2.0) + extra.below + size.px(26.0)).max(size.px(62.0))
                })
                .fold(0.0, f32::max)
                // Whole points, or everything under the row sits between pixels.
                .ceil();
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
            ui.add_space(-ui.spacing().item_spacing.y);
            if !seen(ui, rect) {
                continue;
            }
            for (i, item) in row.iter().enumerate() {
                let at = Rect::from_min_size(pos2(rect.left() + i as f32 * (cell + size.px(44.0)), rect.top()), vec2(cell, high)).round_ui();
                ui.painter().hline(at.x_range(), at.bottom(), Stroke::new(1.0, kit::look().line_soft));
                draw(self, ui, at, item);
            }
        }
        ui.add_space(ui.spacing().item_spacing.y);
    }

    /// What a tweak needs beside and under its words.
    fn extra_height(&self, ui: &Ui, size: Size, item: &Item) -> Extra {
        match &item.kind {
            Kind::Tick => Extra { before: size.px(35.0), beside: note_of(item).map_or(0.0, |n| tag_width(ui, size, n)), full: true, below: 0.0 },
            Kind::Toggle => {
                let changes = self.picks.toggles.contains_key(&item.key);
                Extra { before: 0.0, beside: size.px(68.0), full: false, below: if changes { size.px(22.0) } else { 0.0 } }
            }
            Kind::Choice(_) => Extra { before: 0.0, beside: size.px(226.0), full: false, below: 0.0 },
            Kind::Button => Extra { before: 0.0, beside: size.px(110.0), full: false, below: 0.0 },
        }
    }

    /// One tweak, preference, feature or fix in its cell.
    fn item(&self, ui: &mut Ui, size: Size, lists: &Lists, item: &Item, cell: Rect, action: &mut Option<Action>) {
        let inner = cell.shrink2(vec2(0.0, size.px(13.0))).round_ui();
        let child = |ui: &mut Ui, rect: Rect| ui.new_child(UiBuilder::new().id_salt(("item", &item.key)).max_rect(rect.round_ui()));
        match &item.kind {
            Kind::Tick => {
                let note = note_of(item);
                let tag = note.map_or(0.0, |n| tag_width(ui, size, n));
                let mut top = child(ui, Rect::from_min_size(inner.min, vec2(cell.width() - tag, inner.height())));
                self.tick(&mut top, size, &item.key, &item.name, action);
                let under = pos2(cell.left(), top.min_rect().bottom() + size.px(2.0));
                if !item.description.is_empty() {
                    words(ui, size, pos2(cell.left(), under.y), cell.width(), &item.description, ("about", &item.key));
                }
                if let Some(note) = note {
                    let mut side = ui.new_child(UiBuilder::new().id_salt(("note", &item.key)).max_rect(Rect::from_min_size(pos2(cell.right() - tag + size.px(8.0), inner.top()), vec2(tag, size.px(30.0))).round_ui()));
                    side.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    pieces::tag(&mut side, size, note, kit::pal::muted());
                }
            }
            Kind::Toggle => {
                let now = self.on.get(&item.key).copied().unwrap_or(false);
                let wanted = self.picks.toggles.get(&item.key).copied();
                let shown = wanted.unwrap_or(now);
                let mut body = child(ui, inner);
                body.spacing_mut().item_spacing.y = 0.0;
                let pressed = pieces::switch(&mut body, size, shown, &item.name, &item.description, true, "", false);
                if wanted.is_some() {
                    body.label(RichText::new("Will change").font(size.font(text, 15.5)).color(kit::pal::amber()));
                }
                if pressed {
                    *action = Some(Action::Toggle(item.key.clone(), !shown));
                }
            }
            Kind::Choice(options) => {
                let width = size.px(210.0).min(cell.width() / 2.0);
                name_and_about(ui, size, inner, cell.width() - width - size.px(16.0), item);
                let at = Rect::from_min_size(pos2(cell.right() - width, cell.center().y - size.px(22.0)), vec2(width, size.px(44.0)));
                let mut side = child(ui, at);
                if let Some(choice) = dropdown(&mut side, size, item, options, self.picks.choices.get(&item.key)) {
                    *action = Some(Action::Choose(item.key.clone(), choice));
                }
            }
            Kind::Button => {
                name_and_about(ui, size, inner, cell.width() - size.px(110.0), item);
                let at = Rect::from_min_size(pos2(cell.right() - size.px(94.0), cell.center().y - size.px(19.0)), vec2(size.px(94.0), size.px(38.0)));
                let mut side = ui.new_child(UiBuilder::new().id_salt(("run", &item.key)).max_rect(at.round_ui()).layout(egui::Layout::right_to_left(egui::Align::Center)));
                if Press::new("Run").small().enabled(self.running.is_none()).show(&mut side, size) {
                    *action = Some(Action::Review(Some(plan::button(&item.key, &item.name, &item.description, lists))));
                }
            }
        }
    }

    fn tick(&self, ui: &mut Ui, size: Size, key: &str, name: &str, action: &mut Option<Action>) {
        let on = self.picks.ticked.contains(key);
        let state = if on { Tick::On } else { Tick::Off };
        if pieces::tick(ui, size, state, name, true, true) {
            *action = Some(Action::Tick(key.to_owned(), !on));
        }
    }

    fn draw_built_in(&self, ui: &mut Ui, size: Size, lists: &Lists, search: &str, action: &mut Option<Action>) -> bool {
        let groups = groups(&lists.built_in, |b| matches(search, &[&b.name, &b.description]), |b| &b.category);
        for (name, apps) in &groups {
            pieces::label(ui, size, name);
            self.grid(
                ui,
                size,
                apps,
                |b| Line { name: &b.name, about: &b.description },
                |this, ui, cell, b| {
                    let inner = cell.shrink2(vec2(0.0, size.px(13.0))).round_ui();
                    let mut top = ui.new_child(UiBuilder::new().id_salt(("built", &b.key)).max_rect(inner));
                    this.tick(&mut top, size, &b.key, &b.name, action);
                    let under = pos2(cell.left(), top.min_rect().bottom() + size.px(2.0));
                    if !b.description.is_empty() {
                        words(ui, size, pos2(cell.left(), under.y), cell.width(), &b.description, ("about", &b.key));
                    }
                },
                |_, _, _| Extra { before: size.px(35.0), beside: 0.0, full: true, below: 0.0 },
            );
            ui.add_space(size.px(28.0).round());
        }
        !groups.is_empty()
    }

    fn draw_updates(&self, ui: &mut Ui, size: Size, lists: &Lists, search: &str, action: &mut Option<Action>) -> bool {
        let mut any = false;
        let pictures = [Sticker::IceBlock0, Sticker::PlaceLighthouse, Sticker::IglooAsleep];
        for ((key, name, about), picture) in UPDATE_MODES.iter().zip(pictures).filter(|((_, n, d), _)| matches(search, &[n, d])) {
            any = true;
            ui.push_id(key, |ui| {
                pieces::row(ui, size, Some(picture), name, about, |ui| {
                    if Press::new("Run").small().enabled(self.running.is_none()).show(ui, size) {
                        *action = Some(Action::Review(Some(plan::button(key, name, about, lists))));
                    }
                });
            });
        }
        any
    }
}

/// Room an item's controls take from its words.
struct Extra {
    /// Before the name (its tick box).
    before: f32,
    /// At the right of the name (and of the description unless `full`).
    beside: f32,
    full: bool,
    /// Under the words.
    below: f32,
}

/// The tag a tweak that can't be fully undone carries.
fn note_of(item: &Item) -> Option<&'static str> {
    match item.undo {
        Undo::Yes => None,
        Undo::Partly => Some("Partly undoable"),
        Undo::No => Some("No undo"),
    }
}

fn tag_width(ui: &Ui, size: Size, words: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), size.font(kit::mono_bold, 14.5), Color32::PLACEHOLDER);
    galley.size().x + size.px(26.0)
}

/// A description at `at`, wrapped in `width`.
fn words(ui: &mut Ui, size: Size, at: egui::Pos2, width: f32, words: &str, salt: (&str, &str)) {
    let galley = pieces::lay(ui, size, words, text, 15.5, kit::pal::muted(), width);
    let rect = Align2::LEFT_TOP.anchor_size(at, galley.size());
    named(ui, rect, ui.scope_id().with(salt), words);
    ui.painter().galley(rect.min, galley, kit::pal::muted());
}

/// The name and description of an item whose control is at the right.
fn name_and_about(ui: &mut Ui, size: Size, inner: Rect, width: f32, item: &Item) {
    let width = width.max(size.px(120.0));
    let name = pieces::lay(ui, size, &item.name, text_strong, 18.0, kit::pal::text(), width);
    let about = (!item.description.is_empty()).then(|| pieces::lay(ui, size, &item.description, text, 15.5, kit::pal::muted(), width));
    let high = name.size().y + about.as_ref().map_or(0.0, |g| g.size().y + size.px(2.0));
    let top = pos2(inner.left(), inner.center().y - high / 2.0);
    named(ui, Rect::from_min_size(top, name.size()), ui.scope_id().with(("name", &item.key)), &item.name);
    let under = top + vec2(0.0, name.size().y + size.px(2.0));
    ui.painter().galley(top, name, kit::pal::text());
    if let Some(about) = about {
        named(ui, Rect::from_min_size(under, about.size()), ui.scope_id().with(("about", &item.key)), &item.description);
        ui.painter().galley(under, about, kit::pal::muted());
    }
}

/// An outlined list to choose from. The newly chosen value (empty: as it is).
fn dropdown(ui: &mut Ui, size: Size, item: &Item, options: &[String], current: Option<&String>) -> Option<String> {
    let nice = |o: &str| o.replace('_', " ");
    let current = current.map_or("", String::as_str);
    let label = if current.is_empty() { "Leave as it is".to_owned() } else { nice(current) };
    let mut picked = None;
    let width = ui.available_width();
    let (field, response) = ui.allocate_exact_size(vec2(width, size.px(44.0)), Sense::click());
    let color = kit::accent();
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let edge = if open || response.hovered() || response.has_focus() { color } else { kit::look().line };
    let painter = ui.painter();
    painter.rect_stroke(field, size.px(13.0), Stroke::new(size.px(1.5).max(1.0), edge), egui::StrokeKind::Inside);
    let arrow = pos2(field.right() - size.px(22.0), field.center().y);
    let half = size.px(5.0).max(3.0);
    let down = vec![arrow + vec2(-half, -half * 0.6), arrow + vec2(half, -half * 0.6), arrow + vec2(0.0, half * 0.6)];
    painter.add(egui::Shape::convex_polygon(down, kit::pal::text(), Stroke::NONE));
    let mut job = egui::text::LayoutJob::simple_singleline(label.clone(), size.font(text, 17.0), kit::pal::text());
    job.wrap = egui::text::TextWrapping::truncate_at_width(width - size.px(56.0));
    let words = painter.layout_job(job);
    painter.galley(pos2(field.left() + size.px(14.0), field.center().y - words.size().y / 2.0), words, kit::pal::text());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::ComboBox, true, format!("{}: {label}", item.name)));
    let response = kit::cursor::over_key(response, true);

    // As wide as its field, edge to edge: the margins and outline come out of it.
    let wide = width - 21.0;
    // Under its field while there is room for a few rows there.
    let under = (ui.ctx().content_rect().bottom() - field.bottom() - 40.0).clamp(150.0, 420.0);
    let shown = egui::Popup::menu(&response)
        .gap(12.0)
        .width(wide)
        .frame(boxed::frame(color, boxed::ROUND).inner_margin(egui::Margin { left: 7, right: 7, top: 7, bottom: 12 }))
        .show(|ui| {
            egui::ScrollArea::vertical().max_height(under).show(ui, |ui| {
                // The rows leave the scroll bar its room inside the box.
                let row = wide - kit::SCROLL_BAR_WIDTH;
                ui.set_width(row);
                ui.spacing_mut().item_spacing.y = 1.0;
                // WinUtil's own "Default" means the same as leaving it.
                let all = std::iter::once(("", "Leave as it is".to_owned())).chain(options.iter().filter(|o| *o != "Default").map(|o| (o.as_str(), nice(o))));
                for (value, words) in all {
                    if boxed::row(ui, &words, row, current == value).clicked() && current != value {
                        picked = Some(value.to_owned());
                    }
                }
            });
        });
    if let Some(shown) = shown {
        let rect = shown.response.rect;
        let painter = ui.ctx().layer_painter(shown.response.layer_id);
        boxed::lip(&painter, rect, color, boxed::ROUND);
        // Above the field when there was no room under it.
        if rect.top() > field.bottom() {
            boxed::point(&painter, rect, field, color);
        }
    }
    picked
}

/// Ends a list on a whole point: left between two, egui's test builds write
/// "Unaligned" over the page.
fn whole_points(ui: &mut Ui) {
    let end = ui.cursor().top().max(ui.min_rect().bottom()).ceil();
    ui.add_space(end - ui.cursor().top());
    ui.expand_to_include_y(end);
}

/// Chris's picks, for tweaks or for built-in apps.
fn presets(ui: &mut Ui, size: Size, lists: &Lists, built_in: bool, action: &mut Option<Action>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = size.px(14.0);
        ui.set_row_height(size.px(38.0));
        pieces::muted(ui, size, "Chris's picks");
        // From the lightest, then any a newer release adds.
        let mut presets: Vec<_> = lists.presets.iter().collect();
        presets.sort_by_key(|(name, _)| ["Standard", "Minimal", "Advanced"].iter().position(|n| n == name).unwrap_or(3));
        for (name, keys) in presets {
            if keys.iter().any(|k| lists.built_in.iter().any(|b| &b.key == k)) == built_in {
                let label = if built_in { "Suggested" } else { name };
                if Press::new(label).small().show(ui, size) {
                    *action = Some(Action::Preset(name.clone()));
                }
            }
        }
    });
    ui.allocate_space(vec2(1.0, size.px(16.0).round()));
}
