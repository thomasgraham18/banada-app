//! Drawing the library: the games list, the pack table, the selected-pack
//! panel and small helpers. Looks come from `banada_ui` (see
//! `reference/DESIGN.md`).

use std::{collections::HashMap, path::PathBuf};

use banada_ui::{self as kit, radius, space, text, text_strong, Tone};
use eframe::egui::{self, Align2, Color32, Margin, RichText, Sense, Stroke, Vec2};

use super::{
    theme::*,
    worker::{self, DirSource, GameView, PickProblem},
    Action, Busy, NoteKind, Row, Tab,
};

// ---------------------------------------------------------------- Helpers ---

/// The server's host name for the footer, e.g. "banadaapp.thomasg.ca".
pub(super) fn server_host() -> &'static str {
    let url = worker::SERVER_URL;
    let url = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    url.trim_end_matches('/')
}

pub(super) use banada_ui::{human_size, plural};

/// A piece of text that acts like a link.
pub(super) fn link(ui: &mut egui::Ui, label: &str, color: Color32, enabled: bool) -> bool {
    kit::link(ui, label, color, enabled)
}

pub(super) struct Group {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) count: usize,
}

/// The games in the sidebar, in server order, that match the filter.
pub(super) fn groups(rows: &[Row], filter: &str) -> Vec<Group> {
    let needle = filter.trim().to_lowercase();
    let mut out: Vec<Group> = Vec::new();
    for row in rows {
        let e = &row.view.entry;
        let matches = needle.is_empty()
            || e.game_name().to_lowercase().contains(&needle)
            || e.name.to_lowercase().contains(&needle)
            || e.id.to_lowercase().contains(&needle);
        if !matches {
            continue;
        }
        match out.iter_mut().find(|g| g.id == e.game_id()) {
            Some(g) => g.count += 1,
            None => out.push(Group {
                id: e.game_id().to_owned(),
                name: e.game_name().to_owned(),
                count: 1,
            }),
        }
    }
    out
}

pub(super) fn sidebar_item(ui: &mut egui::Ui, g: &Group, selected: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &g.name));
    let painter = ui.painter();
    // The chosen game: cyan words and a glowing cyan line at its left.
    if selected {
        painter.rect_filled(rect, radius::BUTTON, sel_bg().gamma_multiply(0.6));
        let x = rect.left() + 1.0;
        kit::paint::neon_line(
            painter,
            vec![
                egui::pos2(x, rect.top() + 6.0),
                egui::pos2(x, rect.bottom() - 6.0),
            ],
            2.0,
            accent(),
        );
    } else if response.hovered() {
        painter.rect_filled(rect, radius::BUTTON, hover_bg());
    }
    let y = rect.center().y;
    painter.text(
        egui::pos2(rect.left() + space::M, y),
        Align2::LEFT_CENTER,
        &g.name,
        kit::text_medium(15.0),
        if selected {
            accent()
        } else {
            kit::pal::text_body()
        },
    );
    painter.text(
        egui::pos2(rect.right() - space::M, y),
        Align2::RIGHT_CENTER,
        g.count.to_string(),
        regular(12.0),
        kit::pal::muted(),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

pub(super) enum Status {
    Unavailable,
    NotInstalled,
    Unfinished,
    /// The install record is unreadable; offer Repair.
    Damaged,
    Installed(String),
    UpdateAvailable {
        installed: String,
        latest: String,
    },
}

pub(super) fn status_of(view: &GameView) -> Status {
    match (&view.installed, &view.latest) {
        (Some(i), _) if i.damaged => Status::Damaged,
        (Some(i), _) if !i.complete => Status::Unfinished,
        (Some(i), Some(latest)) if crate::features::is_newer(latest, &i.version) => {
            Status::UpdateAvailable {
                installed: i.version.clone(),
                latest: latest.clone(),
            }
        }
        (Some(i), _) => Status::Installed(i.version.clone()),
        (None, Some(_)) => Status::NotInstalled,
        (None, None) => Status::Unavailable,
    }
}

/// How a status is shown in the table: a word and its colour.
fn status_label(status: &Status) -> (&'static str, Tone) {
    match status {
        Status::Installed(_) => ("Installed", Tone::Ok),
        Status::UpdateAvailable { .. } => ("Update", Tone::Accent),
        Status::Unfinished => ("Unfinished", Tone::Warn),
        Status::Damaged => ("Needs repair", Tone::Error),
        Status::NotInstalled => ("Not installed", Tone::Neutral),
        Status::Unavailable => ("Unavailable", Tone::Neutral),
    }
}

/// The main thing a pack's row/panel offers right now: (label, what it does).
pub(super) fn primary_action(row: &Row) -> Option<(&'static str, Action)> {
    let view = row.view.clone();
    match status_of(&row.view) {
        Status::NotInstalled => Some(("Install", Action::Install(view))),
        Status::UpdateAvailable { .. } => Some(("Update", Action::Install(view))),
        Status::Unfinished => Some(("Finish", Action::Install(view))),
        Status::Damaged => Some(("Repair", Action::Repair(view))),
        Status::Installed(_) | Status::Unavailable => None,
    }
}

pub(super) fn is_installed(row: &Row) -> bool {
    row.view.installed.is_some()
}

pub(super) fn has_update(row: &Row) -> bool {
    matches!(status_of(&row.view), Status::UpdateAvailable { .. })
}

/// The packs shown in the table for the selected game (tab and filter applied).
pub(super) fn visible_packs<'a>(
    rows: &'a [Row],
    game: &str,
    tab: Tab,
    filter: &str,
) -> Vec<&'a Row> {
    let needle = filter.trim().to_lowercase();
    rows.iter()
        .filter(|r| r.view.entry.game_id() == game)
        .filter(|r| match tab {
            Tab::All => true,
            Tab::Installed => is_installed(r),
            Tab::Updates => has_update(r),
        })
        .filter(|r| {
            needle.is_empty()
                || r.view.entry.id.to_lowercase().contains(&needle)
                || r.view.entry.name.to_lowercase().contains(&needle)
                || r.view.entry.game_name().to_lowercase().contains(&needle)
        })
        .collect()
}

// ------------------------------------------------------------- Main panel ---

pub(super) struct MainView<'a> {
    pub(super) rows: &'a [Row],
    pub(super) busy: Option<&'a Busy>,
    pub(super) chosen_dirs: &'a HashMap<String, PathBuf>,
    pub(super) game: &'a str,
    pub(super) pack: &'a str,
    pub(super) tab: Tab,
    pub(super) filter: &'a str,
}

/// The game folder any pack of `game` knows about, if one does.
pub(super) fn known_game_dir<'a>(rows: &'a [Row], game: &str) -> Option<&'a worker::FoundFolder> {
    rows.iter()
        .filter(|r| r.view.entry.game_id() == game)
        .find_map(|r| r.view.game_dir())
}

pub(super) fn draw_main(ui: &mut egui::Ui, v: &MainView) -> Option<Action> {
    let mut action = None;
    let game_rows: Vec<&Row> = v
        .rows
        .iter()
        .filter(|r| r.view.entry.game_id() == v.game)
        .collect();
    let Some(first) = game_rows.first() else {
        ui.label(RichText::new("No games match the filter.").color(kit::pal::muted()));
        return None;
    };

    // Title
    ui.label(
        RichText::new(first.view.entry.game_name())
            .font(text_strong(22.0))
            .color(kit::pal::text()),
    );
    ui.add_space(space::XS);

    // Path line, for the selected pack: where the game is and how we know,
    // or where the pack installs if it doesn't touch the game folder.
    let selected = game_rows
        .iter()
        .find(|r| r.view.entry.id == v.pack)
        .unwrap_or(first);
    let info = selected.view.info.as_ref();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::S;
        // Unknown (manifest didn't load) counts as needing the game, as before.
        if let Some(info) = info.filter(|i| !i.needs_game) {
            ui.label(RichText::new("Installs to").color(kit::pal::muted()));
            ui.label(
                RichText::new(&info.installs_to)
                    .font(regular(13.0))
                    .color(kit::pal::text_body()),
            );
            ui.label(RichText::new("(no game folder needed)").color(kit::pal::muted()));
            return;
        }
        ui.label(RichText::new("Game folder").color(kit::pal::muted()));
        let chosen = v.chosen_dirs.get(v.game);
        // Packs of one game share its folder: if this pack hasn't found it
        // (e.g. another pack was just installed there), use theirs.
        let found = selected
            .view
            .game_dir()
            .or_else(|| known_game_dir(v.rows, v.game));
        match (chosen, found) {
            (Some(dir), _) => {
                ui.label(
                    RichText::new(dir.display().to_string())
                        .font(regular(13.0))
                        .color(kit::pal::text()),
                );
                kit::badge(ui, "Chosen by you", Tone::Ok);
            }
            (None, Some(found)) => {
                ui.label(
                    RichText::new(found.path.display().to_string())
                        .font(regular(13.0))
                        .color(kit::pal::text()),
                );
                let tag = match found.source {
                    DirSource::Auto => "Found on this PC",
                    DirSource::Saved => "Saved",
                    DirSource::Manual => "Chosen by you",
                };
                kit::badge(ui, tag, Tone::Ok);
            }
            (None, None) => {
                kit::badge(ui, "Not found", Tone::Warn);
            }
        }
        // Other places the pack writes to (e.g. "steam workshop\480\123"),
        // found on their own: say so, so the game folder isn't the whole story.
        if let Some(rest) = info.and_then(|i| i.installs_to.strip_prefix("game folder + ")) {
            ui.label(
                RichText::new(format!("+ {rest}"))
                    .font(regular(13.0))
                    .color(kit::pal::muted()),
            );
        }
        if link(ui, "Change", accent(), v.busy.is_none()) {
            action = Some(Action::ChooseGameFolder(v.game.to_owned()));
        }
    });
    ui.add_space(space::L);

    // Tabs
    let updates = game_rows.iter().filter(|r| has_update(r)).count();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        for (tab, label) in [
            (Tab::All, "All".to_string()),
            (Tab::Installed, "Installed".to_string()),
            (Tab::Updates, format!("Updates ({updates})")),
        ] {
            if tab_pill(ui, &label, v.tab == tab) {
                action = Some(Action::SetTab(tab));
            }
        }
    });
    ui.add_space(space::M);

    // Table
    let visible = visible_packs(v.rows, v.game, v.tab, v.filter);
    if let Some(a) = draw_table(ui, v, &visible) {
        action = Some(a);
    }
    ui.add_space(space::M);

    // Selected pack
    if let Some(row) = visible.iter().find(|r| r.view.entry.id == v.pack) {
        if let Some(a) = draw_selected(ui, v, row) {
            action = Some(a);
        }
    }
    action
}

/// One tab: a mono tag in an outline, cyan and glowing when active.
/// Returns true when clicked.
fn tab_pill(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let color = if active { accent() } else { kit::pal::muted() };
    let galley = ui.painter().layout_job(kit::spaced_job(
        &label.to_uppercase(),
        kit::mono(12.0),
        color,
        0.12,
    ));
    let size = galley.size() + Vec2::new(2.0 * 10.0, 10.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
    let line = if active {
        accent()
    } else if response.hovered() {
        accent().gamma_multiply(0.6)
    } else {
        line()
    };
    kit::paint::neon_rect(
        ui.painter(),
        rect,
        1.0,
        line,
        if active { 0.5 } else { 0.0 },
    );
    let shift = galley.job.sections[0].format.extra_letter_spacing / 2.0;
    ui.painter().galley(
        rect.center() - galley.size() / 2.0 + Vec2::new(shift, 0.0),
        galley,
        color,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}

fn draw_table(ui: &mut egui::Ui, v: &MainView, visible: &[&Row]) -> Option<Action> {
    let mut action = None;
    let width = ui.available_width();
    let inner = width - 2.0;
    let cols = Columns::fit(inner);
    let right_pad = space::M;

    // A list, not a box: a header and rows split by thin lines.
    egui::Frame::new().inner_margin(0).show(ui, |ui| {
        ui.set_width(inner);
        ui.spacing_mut().item_spacing.y = 0.0;

        // Header
        let (hdr, _) = ui.allocate_exact_size(Vec2::new(inner, 40.0), Sense::hover());
        let p = ui.painter();
        let y = hdr.center().y;
        for (x, label) in [
            (Some(cols.status), "Status"),
            (Some(cols.pack), "Pack"),
            (cols.version, "Version"),
            (cols.files, "Files"),
            (cols.size, "Size"),
        ] {
            if let Some(x) = x {
                p.text(
                    egui::pos2(hdr.left() + x, y),
                    Align2::LEFT_CENTER,
                    label.to_uppercase(),
                    regular(11.0),
                    kit::pal::muted(),
                );
            }
        }
        p.hline(hdr.x_range(), hdr.bottom(), Stroke::new(1.0, line()));

        if visible.is_empty() {
            let (empty, _) = ui.allocate_exact_size(Vec2::new(inner, ROW_HEIGHT), Sense::hover());
            ui.painter().text(
                egui::pos2(empty.left() + space::M, empty.center().y),
                Align2::LEFT_CENTER,
                "Nothing to show here.",
                text(13.0),
                kit::pal::muted(),
            );
        }

        for row in visible.iter() {
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(inner, ROW_HEIGHT), Sense::click());
            let selected = row.view.entry.id == v.pack;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, true, selected, &row.view.entry.name)
            });
            let this_busy = v.busy.filter(|b| b.game_id == row.view.entry.id);
            let status = status_of(&row.view);
            let y = rect.center().y;
            let p = ui.painter();
            let highlight = rect.shrink2(Vec2::new(4.0, 3.0));
            if selected {
                p.rect_filled(highlight, radius::BUTTON, sel_bg());
            } else if response.hovered() {
                p.rect_filled(highlight, radius::BUTTON, hover_bg());
            }
            p.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, row_line()));

            // Each cell is cut with "…" rather than run into the next.
            let cell = |x: f32, width: f32, label: &str, font, color| {
                kit::paint::text_elided(
                    p,
                    egui::pos2(rect.left() + x, y),
                    label,
                    font,
                    color,
                    width - space::S,
                );
            };
            // Status: a glowing dot and a word in mono capitals.
            let (word, tone) = status_label(&status);
            let dot = egui::pos2(rect.left() + cols.status + 4.0, y);
            p.circle_filled(dot, 7.0, tone.color().gamma_multiply(0.15));
            p.circle_filled(dot, 3.5, tone.color());
            let color = if tone == Tone::Neutral {
                kit::pal::muted()
            } else {
                tone.color()
            };
            cell(
                cols.status + 16.0,
                cols.pack - cols.status - 16.0,
                &word.to_uppercase(),
                regular(11.0),
                color,
            );
            // Pack
            cell(
                cols.pack,
                cols.pack_width,
                &row.view.entry.name,
                kit::text_medium(15.0),
                kit::pal::text(),
            );
            // Version
            let latest = row.view.latest.as_deref();
            let ver = match &status {
                Status::UpdateAvailable { installed, latest } => format!("{installed} → {latest}"),
                Status::Installed(v) => v.clone(),
                _ => latest.map_or("-".to_string(), str::to_owned),
            };
            if let Some(x) = cols.version {
                cell(
                    x,
                    Columns::VERSION,
                    &ver,
                    regular(13.0),
                    kit::pal::text_body(),
                );
            }
            // Files + size
            let (mods, size) = row
                .view
                .info
                .as_ref()
                .map_or(("-".to_string(), "-".to_string()), |i| {
                    (i.file_count.to_string(), human_size(i.size))
                });
            if let Some(x) = cols.files {
                cell(
                    x,
                    Columns::FILES,
                    &mods,
                    regular(13.0),
                    kit::pal::text_body(),
                );
            }
            if let Some(x) = cols.size {
                cell(
                    x,
                    Columns::SIZE,
                    &size,
                    regular(13.0),
                    kit::pal::text_body(),
                );
            }

            // Action cell
            let right = egui::pos2(rect.right() - right_pad, y);
            if let Some(b) = this_busy {
                p.text(
                    right,
                    Align2::RIGHT_CENTER,
                    busy_label(b),
                    text(13.0),
                    accent(),
                );
            } else if let Some((label, act)) = primary_action(row) {
                let enabled = v.busy.is_none();
                let id = ui.scope_id().with(("act", &row.view.entry.id));
                if row_button(ui, id, right, label, enabled) {
                    action = Some(act);
                }
            }

            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            // A click on the action button (handled above) wins over selecting the row.
            if response.clicked() && action.is_none() {
                action = Some(Action::SelectPack(row.view.entry.id.clone()));
            }
        }
    });
    action
}

/// Where the table's columns start (from its left edge). Status and pack
/// always show and the action button keeps its room at the right; version,
/// size and files show while there's space for them (in that order), and
/// the pack name gets the rest.
struct Columns {
    status: f32,
    pack: f32,
    pack_width: f32,
    version: Option<f32>,
    files: Option<f32>,
    size: Option<f32>,
}

impl Columns {
    const STATUS: f32 = 150.0;
    const PACK_MIN: f32 = 150.0;
    const VERSION: f32 = 128.0;
    const FILES: f32 = 60.0;
    const SIZE: f32 = 88.0;
    /// The action button ("Install", "Update", or a busy word) and padding.
    const ACTION: f32 = 128.0;

    fn fit(width: f32) -> Self {
        let status = space::M;
        // Too narrow for the pack name: the status and action columns give up
        // their spare room, so the name never runs into the button.
        let narrow = width < status + Self::STATUS + Self::PACK_MIN + Self::ACTION;
        let (status_width, action_width) = if narrow {
            (128.0, 104.0)
        } else {
            (Self::STATUS, Self::ACTION)
        };
        let pack = status + status_width;
        let mut room = width - pack - Self::PACK_MIN - action_width;
        let mut take = |w: f32| {
            let fits = room >= w;
            if fits {
                room -= w;
            }
            fits
        };
        let (show_version, show_size, show_files) =
            (take(Self::VERSION), take(Self::SIZE), take(Self::FILES));
        let pack_width = (Self::PACK_MIN + room).max(0.0);
        let mut x = pack + pack_width;
        let mut next = |show: bool, w: f32| {
            show.then(|| {
                let at = x;
                x += w;
                at
            })
        };
        let version = next(show_version, Self::VERSION);
        let files = next(show_files, Self::FILES);
        let size = next(show_size, Self::SIZE);
        Columns {
            status,
            pack,
            pack_width,
            version,
            files,
            size,
        }
    }
}

/// A small outlined button painted at the right end of a table row
/// (`right` is its right-centre point): mono capitals in a cyan outline
/// that glows under the mouse. Returns true when clicked.
fn row_button(
    ui: &mut egui::Ui,
    id: egui::Id,
    right: egui::Pos2,
    label: &str,
    enabled: bool,
) -> bool {
    let color = if enabled { accent() } else { kit::pal::muted() };
    let galley = ui.painter().layout_job(kit::spaced_job(
        &label.to_uppercase(),
        kit::mono_bold(11.0),
        color,
        0.12,
    ));
    let shift = galley.job.sections[0].format.extra_letter_spacing;
    let size = Vec2::new(galley.size().x - shift + 24.0, 28.0);
    let rect = Align2::RIGHT_CENTER.anchor_size(right, size);
    let r = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let hover = enabled && r.hovered();
    if hover {
        ui.painter()
            .rect_filled(rect, 0, accent().gamma_multiply(0.08));
    }
    kit::paint::neon_rect(
        ui.painter(),
        rect,
        1.0,
        color.gamma_multiply(if hover { 1.0 } else { 0.6 }),
        if hover { 0.8 } else { 0.0 },
    );
    ui.painter().galley(
        rect.center() - galley.size() / 2.0 + Vec2::new(shift / 2.0, 0.0),
        galley,
        color,
    );
    if hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r.clicked()
}

pub(super) fn busy_label(b: &Busy) -> String {
    format!("{}…", b.what)
}

pub(super) fn draw_selected(ui: &mut egui::Ui, v: &MainView, row: &Row) -> Option<Action> {
    let mut action = None;
    let view = &row.view;
    let id = view.entry.id.clone();
    let this_busy = v.busy.filter(|b| b.game_id == id);
    let idle = v.busy.is_none();
    let status = status_of(view);

    let missing_file = row
        .prompt
        .as_ref()
        .is_some_and(|p| matches!(p.problem, Some(PickProblem::MissingFile { .. })));
    kit::card(ui, |ui| {
        // Left: text. Right: the buttons, laid out first so the text
        // wraps in the room they leave.
        let (quiet, pressed) = kit::split_row_or_stack(
            ui,
            "selected mod",
            |ui| {
                let mut quiet = None;
                ui.spacing_mut().item_spacing.y = space::S;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = space::S;
                    ui.label(
                        RichText::new(&view.entry.name)
                            .font(text_strong(17.0))
                            .color(kit::pal::text()),
                    );
                    if let Some(latest) = &view.latest {
                        // Moves to the next line as a whole, not across the name.
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("v{latest}"))
                                    .font(regular(13.0))
                                    .color(kit::pal::muted()),
                            )
                            .extend(),
                        );
                    }
                });

                if let Some(b) = this_busy {
                    draw_progress(ui, b);
                } else if row.confirm_uninstall {
                    ui.label(
                        RichText::new("Remove this mod? Your original files will be put back.")
                            .color(kit::pal::text_body()),
                    );
                } else if row.confirm_repair {
                    ui.label(
                        RichText::new(
                            "Banada checks every file of this mod and puts back the ones that are missing or changed. \
                             If you edited some yourself, it keeps a copy and puts it back if you uninstall.",
                        )
                        .color(kit::pal::text_body()),
                    );
                } else if let Some(prompt) = &row.prompt {
                    let (message, color) = match &prompt.problem {
                        Some(PickProblem::NotAFolder) => (
                            "That folder doesn't look like the right one, so nothing was changed."
                                .to_owned(),
                            kit::pal::error(),
                        ),
                        Some(PickProblem::MissingFile { file, .. }) => (
                            format!("That folder doesn't contain {file}."),
                            kit::pal::amber(),
                        ),
                        None if prompt.is_game => (
                            "The installer couldn't find the game on its own.".to_owned(),
                            kit::pal::text_body(),
                        ),
                        None => (
                            format!(
                                "This mod needs you to pick a folder for \"{}\".",
                                prompt.label
                            ),
                            kit::pal::text_body(),
                        ),
                    };
                    ui.label(RichText::new(message).color(color));
                    ui.label(RichText::new(&prompt.hint).color(kit::pal::text_body()));
                } else if let Some(info) = &view.info {
                    if !info.description.is_empty() {
                        ui.label(RichText::new(&info.description).color(kit::pal::text_body()));
                    }
                    if let (Status::UpdateAvailable { latest, .. }, Some(c)) =
                        (status_of(view), &view.changes)
                    {
                        ui.label(
                            RichText::new(format!(
                                "Version {latest}: {} · {} to download",
                                c.summary(),
                                human_size(c.bytes)
                            ))
                            .color(accent()),
                        );
                    }
                } else {
                    ui.label(
                        RichText::new("This pack isn't available right now.")
                            .color(kit::pal::amber()),
                    );
                }

                // Hidden while asking, not cleared: "Keep it" brings it back.
                if let Some((message, kind)) = row
                    .note
                    .as_ref()
                    .filter(|_| !row.confirm_uninstall && !row.confirm_repair)
                {
                    let color = match kind {
                        NoteKind::Success => kit::pal::mint(),
                        NoteKind::Error => kit::pal::error(),
                        NoteKind::Info => kit::pal::muted(),
                    };
                    ui.label(RichText::new(message).color(color));
                }

                // Quiet secondary actions.
                if this_busy.is_none()
                    && !row.confirm_uninstall
                    && !row.confirm_repair
                    && row.prompt.is_none()
                {
                    let removable = is_installed(row) && !matches!(status, Status::Damaged);
                    // Repair puts back the installed version, so only while that is the one on offer.
                    let whole =
                        matches!(&status, Status::Installed(v) if view.latest.as_ref() == Some(v));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = space::M;
                        if whole && link(ui, "Repair", kit::pal::muted(), idle) {
                            quiet = Some(Action::AskRepair(id.clone()));
                        }
                        if removable && link(ui, "Uninstall", kit::pal::muted(), idle) {
                            quiet = Some(Action::AskUninstall(id.clone()));
                        }
                    });
                }
                quiet
            },
            |ui| {
                let mut action = None;
                if this_busy.is_some() {
                    // Working (removing/repairing); nothing to click.
                } else if row.confirm_uninstall {
                    if kit::primary_button(ui, "Yes, remove", idle) {
                        action = Some(Action::Uninstall(view.clone()));
                    }
                    if kit::secondary_button(ui, "Keep it", idle) {
                        action = Some(Action::KeepMod(id.clone()));
                    }
                } else if row.confirm_repair {
                    if kit::primary_button(ui, "Repair", idle) {
                        action = Some(Action::CheckFiles(view.clone()));
                    }
                    if kit::secondary_button(ui, "Not now", idle) {
                        action = Some(Action::CancelRepair(id.clone()));
                    }
                } else if row.prompt.is_some() {
                    // Right to left: the first button added is the rightmost.
                    if missing_file {
                        if kit::primary_button(ui, "Pick another folder", idle) {
                            action = Some(Action::PickFolder(view.clone()));
                        }
                        if kit::secondary_button(ui, "Use it anyway", idle) {
                            action = Some(Action::UseAnyway(view.clone()));
                        }
                    } else if kit::primary_button(ui, "Choose…", idle) {
                        action = Some(Action::PickFolder(view.clone()));
                    }
                    if kit::secondary_button(ui, "Not now", idle) {
                        action = Some(Action::DismissPrompt(id.clone()));
                    }
                } else if let Some((label, act)) = primary_action(row) {
                    if kit::primary_button(ui, label, idle) {
                        action = Some(act);
                    }
                }
                action
            },
        );
        if pressed.is_some() {
            action = pressed;
        } else if quiet.is_some() {
            action = quiet;
        }
    });
    action
}

/// Shown in the library while removing or repairing (installs use the install page).
pub(super) fn draw_progress(ui: &mut egui::Ui, busy: &Busy) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(RichText::new(format!("{}…", busy.what)).color(kit::pal::text_body()));
    });
}

/// The panel frame used around the page header and footer: transparent,
/// so the window's backdrop shows through.
pub(super) fn bar_frame(margin: Margin) -> egui::Frame {
    egui::Frame::new().inner_margin(margin)
}

#[cfg(test)]
mod tests {
    use crate::features::is_newer;

    #[test]
    fn only_a_newer_version_is_an_update() {
        assert!(is_newer("1.1.0", "1.0.0"));
        assert!(is_newer("1.10.0", "1.9.0")); // not compared as text
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("1.0.0", "1.1.0")); // the server went back: not an update
                                              // Not semver: any difference counts.
        assert!(is_newer("v2", "v1"));
        assert!(!is_newer("v1", "v1"));
    }
}
