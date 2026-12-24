//! Drawing the WinUtil page.

use banada_core::winutil::{App, Item, Kind, Lists, Undo, PROJECT_URL};
use banada_ui::{self as kit, plural, space, text_medium, text_strong, Tone};
use eframe::egui::{self, RichText};

use super::{
    plan::{self, Plan, UPDATE_MODES},
    Action, Part, WinUtil,
};
use crate::{features::Cx, services::tasks::Ended};

/// Does `search` (already in lower case) appear in any of these?
fn matches(search: &str, texts: &[&str]) -> bool {
    search.is_empty() || texts.iter().any(|t| t.to_lowercase().contains(search))
}

/// The groups of a list, in the order they first appear.
fn groups<T>(
    all: &[T],
    shown: impl Fn(&T) -> bool,
    group: impl Fn(&T) -> &str,
) -> Vec<(String, Vec<&T>)> {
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

fn description(ui: &mut egui::Ui, text: &str) {
    if !text.is_empty() {
        ui.label(RichText::new(text).color(kit::pal::muted()));
    }
}

/// The narrowest an app's cell in the grid may be, and how tall it is.
const APP_CELL: f32 = 230.0;
const APP_ROW: f32 = 30.0;
const APP_ICON: f32 = 20.0;

/// What an app is, shown while the mouse is on its icon or name.
fn app_tip(response: egui::Response, app: &App) {
    let show = |ui: &mut egui::Ui| {
        ui.set_max_width(320.0);
        ui.label(
            RichText::new(&app.name)
                .font(text_medium(14.0))
                .color(kit::pal::text()),
        );
        if app.foss {
            kit::badge(ui, "Open source", Tone::Ok);
        }
        description(ui, &app.description);
        if !app.installable {
            ui.label(RichText::new("WinUtil can't install this one.").color(kit::pal::amber()));
        }
    };
    // A box that can't be ticked has its own kind of hover.
    response.on_hover_ui(show).on_disabled_hover_ui(show);
}

/// The last look before anything runs.
fn draw_plan(ui: &mut egui::Ui, plan: &Plan, action: &mut Option<Action>) {
    kit::card(ui, |ui| {
        ui.label(
            RichText::new(&plan.title)
                .font(text_strong(17.0))
                .color(kit::pal::text()),
        );
        for (heading, names) in &plan.groups {
            ui.add_space(space::S);
            kit::mono_label(
                ui,
                &format!("{heading} ({})", names.len()),
                11.0,
                kit::accent(),
                0.2,
            );
            ui.label(RichText::new(names.join(", ")).color(kit::pal::text_body()));
        }
        ui.add_space(space::S);
        for warning in &plan.warnings {
            ui.label(RichText::new(warning).color(kit::pal::amber()));
        }
        if let Some(mut on) = plan.restore_point {
            if ui
                .checkbox(
                    &mut on,
                    "Make a restore point first, so Windows can go back",
                )
                .changed()
            {
                *action = Some(Action::RestorePoint(on));
            }
        }
        ui.label(
            RichText::new(
                "Windows will ask for permission. WinUtil then does the work in the background.",
            )
            .color(kit::pal::muted()),
        );
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            if kit::primary_button(ui, &plan.go, true) {
                *action = Some(Action::Go);
            }
            if kit::secondary_button(ui, "Back", true) {
                *action = Some(Action::Review(None));
            }
        });
    });
}

impl WinUtil {
    pub(super) fn draw(&mut self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        let subtitle = "Chris Titus Tech's Windows Utility: install apps, tweak and fix Windows.";
        if kit::page_header(ui, "WinUtil", Some(subtitle), |ui| {
            kit::secondary_button(ui, "Refresh", self.loader.is_none())
        }) {
            *action = Some(Action::Refresh);
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(saved) = &self.saved {
                kit::mono_label(
                    ui,
                    &format!("Release {}, checked for Banada", saved.version),
                    11.0,
                    kit::pal::muted(),
                    0.12,
                );
            }
            if self.loader.is_some() {
                ui.spinner();
                ui.label(RichText::new("Getting WinUtil…").color(kit::pal::muted()));
            }
            ui.hyperlink_to("Made by Chris Titus Tech (MIT licence)", PROJECT_URL);
        });
        if let Some(problem) = &self.problem {
            ui.label(RichText::new(problem).color(kit::pal::amber()));
        }
        ui.add_space(space::M);
        self.draw_run(ui, cx, action);
        if let Some(plan) = &self.plan {
            draw_plan(ui, plan, action);
            return;
        }
        // Taken out while drawing: the icons need `&mut self` meanwhile.
        let Some(saved) = self.saved.take() else {
            return;
        };

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::L;
            for (part, name) in Part::ALL {
                let color = if part == self.part {
                    kit::accent()
                } else {
                    kit::pal::muted()
                };
                if kit::link(ui, name, color, true) && part != self.part {
                    *action = Some(Action::Show(part));
                }
            }
        });
        ui.add_space(space::S);
        kit::form::text_field_hint(ui, &mut self.search, true, "Search");
        ui.add_space(space::S);
        let idle = self.running.is_none();
        let ((), pressed) = kit::split_row(
            ui,
            |ui| {
                let chosen = match self.picks.len() {
                    0 => "Nothing chosen yet.".to_owned(),
                    n => format!("{} chosen.", plural(n, "item")),
                };
                ui.label(RichText::new(chosen).color(kit::pal::text_body()));
            },
            |ui| {
                if self.picks.len() == 0 {
                    return None;
                }
                // Right to left: the first button added is the rightmost.
                if kit::primary_button(ui, "Review", idle) {
                    return Some(Action::Review(plan::apply(&self.picks, &saved.lists)));
                }
                let undo = (self.part == Part::Tweaks)
                    .then(|| plan::undo(&self.picks, &saved.lists))
                    .flatten();
                if undo.is_some() && kit::secondary_button(ui, "Undo ticked", idle) {
                    return Some(Action::Review(undo));
                }
                let uninstall = (self.part == Part::Apps)
                    .then(|| plan::uninstall(&self.picks, &saved.lists))
                    .flatten();
                if uninstall.is_some() && kit::secondary_button(ui, "Uninstall ticked", idle) {
                    return Some(Action::Review(uninstall));
                }
                kit::secondary_button(ui, "Clear", true).then_some(Action::Clear)
            },
        );
        if pressed.is_some() {
            *action = pressed;
        }
        ui.add_space(space::M);

        let search = self.search.trim().to_lowercase();
        let any = match self.part {
            Part::Apps => self.draw_apps(ui, &saved.lists, &search, action),
            Part::Tweaks => {
                if search.is_empty() {
                    self.draw_presets(ui, &saved.lists, false, action);
                }
                self.draw_items(ui, &saved.lists, &saved.lists.tweaks, &search, action)
            }
            Part::Features => {
                self.draw_items(ui, &saved.lists, &saved.lists.features, &search, action)
            }
            Part::BuiltIn => {
                if search.is_empty() {
                    self.draw_presets(ui, &saved.lists, true, action);
                }
                self.draw_built_in(ui, &saved.lists, &search, action)
            }
            Part::Updates => self.draw_updates(ui, &saved.lists, &search, action),
        };
        if !any {
            ui.label(RichText::new("Nothing here matches your search.").color(kit::pal::muted()));
        }
        self.saved = Some(saved);
    }

    fn tick(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        name: &str,
        enabled: bool,
        action: &mut Option<Action>,
    ) -> egui::Response {
        let mut on = self.picks.ticked.contains(key);
        let label = RichText::new(name)
            .font(text_medium(15.0))
            .color(kit::pal::text());
        let response = ui.add_enabled(enabled, egui::Checkbox::new(&mut on, label));
        if response.changed() {
            *action = Some(Action::Tick(key.to_owned(), on));
        }
        response
    }

    fn draw_presets(
        &self,
        ui: &mut egui::Ui,
        lists: &Lists,
        built_in: bool,
        action: &mut Option<Action>,
    ) {
        ui.horizontal_wrapped(|ui| {
            kit::mono_label(ui, "Chris's picks", 11.0, kit::pal::muted(), 0.2);
            for (name, keys) in &lists.presets {
                if keys
                    .iter()
                    .any(|k| lists.built_in.iter().any(|b| &b.key == k))
                    == built_in
                {
                    let label = if built_in { "Suggested" } else { name };
                    if kit::small_button(ui, label, true) {
                        *action = Some(Action::Preset(name.clone()));
                    }
                }
            }
        });
        ui.add_space(space::M);
    }

    /// The apps as a grid: as many columns as fit, descriptions on hover.
    fn draw_apps(
        &mut self,
        ui: &mut egui::Ui,
        lists: &Lists,
        search: &str,
        action: &mut Option<Action>,
    ) -> bool {
        let groups = groups(
            &lists.apps,
            |a| matches(search, &[&a.name, &a.description]),
            |a| &a.category,
        );
        let width = ui.available_width();
        let columns = ((width / APP_CELL) as usize).max(2);
        let cell = (width - space::M * (columns - 1) as f32) / columns as f32;
        for (name, apps) in &groups {
            kit::section_label(ui, name);
            ui.add_space(space::XS);
            for row in apps.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::M;
                    for app in row {
                        let layout = egui::Layout::left_to_right(egui::Align::Center);
                        ui.allocate_ui_with_layout(egui::vec2(cell, APP_ROW), layout, |ui| {
                            ui.set_min_size(egui::vec2(cell, APP_ROW));
                            self.app_cell(ui, lists, app, action);
                        });
                    }
                });
            }
            ui.add_space(space::L);
        }
        !groups.is_empty()
    }

    /// Icon, tick box with the name, and an arrow to the app's website.
    fn app_cell(
        &mut self,
        ui: &mut egui::Ui,
        lists: &Lists,
        app: &App,
        action: &mut Option<Action>,
    ) {
        ui.spacing_mut().item_spacing.x = space::S;
        // What the icon and the arrow take, so a long name is cut short
        // instead of pushing into the next column.
        let name_width = ui.available_width() - 2.0 * (APP_ICON + space::S);
        let size = egui::vec2(APP_ICON, APP_ICON);
        let icon = match self
            .icons
            .get(ui.ctx(), &app.key, lists.icons.get(&app.key))
        {
            Some(t) => ui.add(egui::Image::new((t.id(), size)).sense(egui::Sense::hover())),
            None => ui.allocate_response(size, egui::Sense::hover()),
        };
        app_tip(icon, app);
        let ticked = ui
            .scope(|ui| {
                ui.set_max_width(name_width);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                self.tick(ui, &app.key, &app.name, app.installable, action)
            })
            .inner;
        app_tip(ticked, app);
        if app.link.starts_with("https://") {
            let link = ui.hyperlink_to("\u{2197}", &app.link);
            let label = format!("{} website", app.name);
            link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &label));
            link.on_hover_text("Website");
        }
    }

    fn draw_items(
        &self,
        ui: &mut egui::Ui,
        lists: &Lists,
        items: &[Item],
        search: &str,
        action: &mut Option<Action>,
    ) -> bool {
        // "Install Features" is WinUtil's own Apply button.
        let shown =
            |i: &Item| i.key != "WPFFeatureInstall" && matches(search, &[&i.name, &i.description]);
        let mut groups = groups(items, shown, |i| &i.category);
        // The risky ones last, as in WinUtil.
        groups.sort_by_key(|(_, items)| items.iter().any(|i| i.caution));
        for (name, items) in &groups {
            ui.horizontal(|ui| {
                kit::section_label(ui, name);
                if items.iter().any(|i| i.caution) {
                    kit::badge(ui, "Caution", Tone::Warn);
                }
            });
            for item in items {
                self.draw_item(ui, lists, item, action);
                kit::divider(ui);
            }
            ui.add_space(space::L);
        }
        !groups.is_empty()
    }

    fn draw_item(
        &self,
        ui: &mut egui::Ui,
        lists: &Lists,
        item: &Item,
        action: &mut Option<Action>,
    ) {
        match &item.kind {
            Kind::Tick => {
                ui.horizontal(|ui| {
                    self.tick(ui, &item.key, &item.name, true, action);
                    let note = match item.undo {
                        Undo::Yes => None,
                        Undo::Partly => Some("Partly undoable"),
                        Undo::No => Some("No undo"),
                    };
                    if let Some(note) = note {
                        kit::badge(ui, note, Tone::Neutral);
                    }
                });
                description(ui, &item.description);
            }
            Kind::Toggle => {
                let now = self.on.get(&item.key).copied().unwrap_or(false);
                let wanted = self.picks.toggles.get(&item.key).copied();
                let ((), side) = kit::split_row(
                    ui,
                    |ui| {
                        ui.label(
                            RichText::new(&item.name)
                                .font(text_medium(15.0))
                                .color(kit::pal::text()),
                        );
                        description(ui, &item.description);
                    },
                    |ui| {
                        let chosen = usize::from(wanted.unwrap_or(now));
                        // The switch names its halves by their label, so
                        // each row needs its own id.
                        let side = ui
                            .push_id(&item.key, |ui| {
                                kit::segmented(
                                    ui,
                                    ["Off", "On"],
                                    chosen,
                                    [kit::pal::muted(), kit::accent()],
                                    true,
                                )
                            })
                            .inner;
                        if wanted.is_some() {
                            kit::badge(ui, "Will change", Tone::Warn);
                        }
                        side
                    },
                );
                if let Some(side) = side {
                    *action = Some(Action::Toggle(item.key.clone(), side == 1));
                }
            }
            Kind::Choice(options) => {
                ui.label(
                    RichText::new(&item.name)
                        .font(text_medium(15.0))
                        .color(kit::pal::text()),
                );
                description(ui, &item.description);
                let mut current = self
                    .picks
                    .choices
                    .get(&item.key)
                    .cloned()
                    .unwrap_or_default();
                let nice = |o: &str| o.replace('_', " ");
                let label = if current.is_empty() {
                    "Leave as it is".to_owned()
                } else {
                    nice(&current)
                };
                let mut all = vec![(String::new(), "Leave as it is".to_owned())];
                // WinUtil's own "Default" means the same as leaving it.
                all.extend(
                    options
                        .iter()
                        .filter(|o| *o != "Default")
                        .map(|o| (o.clone(), nice(o))),
                );
                if kit::form::dropdown(ui, &item.key, &label, &all, &mut current) {
                    *action = Some(Action::Choose(item.key.clone(), current));
                }
            }
            Kind::Button => {
                if self.button_row(ui, &item.name, &item.description) {
                    *action = Some(Action::Review(Some(plan::button(
                        &item.key,
                        &item.name,
                        &item.description,
                        lists,
                    ))));
                }
            }
        }
    }

    /// Something WinUtil does with one press. True when pressed.
    fn button_row(&self, ui: &mut egui::Ui, name: &str, about: &str) -> bool {
        let ((), pressed) = kit::split_row(
            ui,
            |ui| {
                ui.label(
                    RichText::new(name)
                        .font(text_medium(15.0))
                        .color(kit::pal::text()),
                );
                description(ui, about);
            },
            |ui| {
                ui.push_id(name, |ui| {
                    kit::small_button(ui, "Run", self.running.is_none())
                })
                .inner
            },
        );
        pressed
    }

    fn draw_updates(
        &self,
        ui: &mut egui::Ui,
        lists: &Lists,
        search: &str,
        action: &mut Option<Action>,
    ) -> bool {
        let mut any = false;
        for (key, name, about) in UPDATE_MODES
            .iter()
            .filter(|(_, n, d)| matches(search, &[n, d]))
        {
            any = true;
            if self.button_row(ui, name, about) {
                *action = Some(Action::Review(Some(plan::button(key, name, about, lists))));
            }
            kit::divider(ui);
        }
        any
    }

    /// The run going on now, or how the last one went.
    fn draw_run(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        if let Some(task) = self.running.and_then(|id| cx.tasks.get(id)) {
            let ((), stop) = kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new(&task.status).color(kit::pal::text_body()));
                },
                |ui| task.cancellable && kit::small_button(ui, "Stop", true),
            );
            if stop {
                *action = Some(Action::Stop(task.id));
            }
            kit::progress_bar_live(ui, task.fraction.unwrap_or(0.0), ui.available_width());
            ui.add_space(space::M);
        } else if let Some(result) = &self.result {
            let (text, color) = match result {
                Ended::Finished(m) => (m, kit::pal::mint()),
                Ended::Failed(m) => (m, kit::pal::error()),
                Ended::Cancelled(m) => (m, kit::pal::amber()),
            };
            ui.label(RichText::new(text).color(color));
            ui.add_space(space::M);
        }
    }

    fn draw_built_in(
        &self,
        ui: &mut egui::Ui,
        lists: &Lists,
        search: &str,
        action: &mut Option<Action>,
    ) -> bool {
        ui.label(
            RichText::new("Tick the apps that came with Windows and that you want to remove.")
                .color(kit::pal::text_body()),
        );
        ui.add_space(space::M);
        let groups = groups(
            &lists.built_in,
            |b| matches(search, &[&b.name, &b.description]),
            |b| &b.category,
        );
        for (name, apps) in &groups {
            kit::section_label(ui, name);
            for app in apps {
                self.tick(ui, &app.key, &app.name, true, action);
                description(ui, &app.description);
                kit::divider(ui);
            }
            ui.add_space(space::L);
        }
        !groups.is_empty()
    }
}
