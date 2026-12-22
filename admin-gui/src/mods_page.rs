//! The Mods page: games on the left, the chosen game's mod packs on the
//! right. A game is just a name; everything about where files go is set per
//! pack in the builder (under "Advanced options").

use banada_admin::{
    prune, unpublish,
    workspace::{delete_game, delete_pack, load_games, save_game, save_pack, GameDoc, PackDoc, DOWNLOADS_FOLDER},
    LocationConfig, LocationKind, PackConfig, PackState,
};
use banada_core::manifest::is_safe_id;
use banada_ui as kit;
use eframe::egui::{self, Align, Id, Key, Layout, Margin, RichText, Vec2};

use crate::{
    app::{chrome, App, Screen},
    builder,
    theme::*,
};

/// The editable copy of the chosen game's name. Compared against the saved
/// copy to know whether there are unsaved changes.
#[derive(Clone, PartialEq, Default)]
pub struct GameForm {
    pub slug: String,
    pub name: String,
}

impl GameForm {
    pub fn from_doc(doc: &GameDoc) -> Self {
        GameForm {
            slug: doc.slug.clone(),
            name: doc.config.name.clone(),
        }
    }
}

/// "Skyrim Special Edition" -> "skyrim-special-edition": the folder name
/// (and id) made from a name.
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(64).collect()
}

/// Something the owner asked to delete, waiting for "Yes, delete".
#[derive(Clone, PartialEq, Debug)]
pub enum DeleteTarget {
    /// (folder it is in, pack id)
    Pack(String, String),
    Game(String),
}

/// Which page a new pack is made from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Mods,
    Download,
}

/// What the owner did this frame.
pub enum Act {
    SelectGame(String),
    StartNewGame,
    CreateGame(String),
    CancelNew,
    SaveName,
    StartNewPack,
    /// (kind, folder to create it in, name)
    CreatePack(Kind, String, String),
    Open(String, String),
    AskDelete(DeleteTarget),
    CancelDelete,
    ConfirmDelete,
}

/// One pack as a row in a list, copied out so drawing doesn't borrow the app.
pub struct PackRow {
    pub game: String,
    pub id: String,
    pub name: String,
    pub detail: String,
    pub status: (&'static str, kit::Tone),
}

/// The status words for a pack, from what publishing would do.
fn status_of(app: &App, pack: &PackDoc) -> (&'static str, kit::Tone) {
    match app.plan_for(&pack.id).map(|p| &p.state) {
        Some(PackState::Live { .. }) => ("Live", kit::Tone::Ok),
        Some(PackState::Modified { .. }) => ("Changed, not published", kit::Tone::Warn),
        _ if pack.config.draft => ("Draft", kit::Tone::Neutral),
        _ => ("Not published yet", kit::Tone::Accent),
    }
}

pub fn row_of(app: &App, game: &str, pack: &PackDoc) -> PackRow {
    let plan = app.plan_for(&pack.id);
    let detail = match plan {
        Some(p) => format!("Version {} · {} · {}", p.manifest.version, plural(p.files, "file"), human_size(p.bytes)),
        None => "Empty".to_owned(),
    };
    PackRow {
        game: game.to_owned(),
        id: pack.id.clone(),
        name: pack.config.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| pack.id.clone()),
        detail,
        status: status_of(app, pack),
    }
}

/// A card listing packs, each with Open and Delete. Returns what was clicked.
pub fn pack_list(ui: &mut egui::Ui, rows: &[PackRow], empty: &str, enabled: bool) -> Option<Act> {
    let mut act = None;
    kit::card(ui, |ui| {
        if rows.is_empty() {
            ui.label(RichText::new(empty).color(kit::pal::muted()));
        }
        for (i, row) in rows.iter().enumerate() {
            if i > 0 {
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
            }
            // In a narrow window the name and status wrap rather than push
            // the buttons out.
            kit::split_row(
                ui,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&row.name).font(bold(15.0)).color(kit::pal::text()));
                        kit::badge(ui, row.status.0, row.status.1);
                    });
                    ui.label(RichText::new(&row.detail).color(kit::pal::muted()));
                },
                |ui| {
                    // A row of their own, so the link sits level with the button.
                    ui.allocate_ui_with_layout(Vec2::new(140.0, 40.0), Layout::right_to_left(Align::Center), |ui| {
                        if outline_button(ui, "Open", enabled) {
                            act = Some(Act::Open(row.game.clone(), row.id.clone()));
                        }
                        if link(ui, "Delete", kit::pal::muted(), enabled) {
                            act = Some(Act::AskDelete(DeleteTarget::Pack(row.game.clone(), row.id.clone())));
                        }
                    });
                },
            );
        }
    });
    act
}

/// A one-line name box with Create and Cancel. Returns what was pressed.
pub fn name_box(ui: &mut egui::Ui, id: &str, label: &str, hint: &str, text: &mut String) -> Option<bool> {
    let mut result = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(label).color(kit::pal::muted()));
        let response = ui.add(
            egui::TextEdit::singleline(text)
                .id(Id::unique(id))
                .desired_width(280.0)
                .hint_text(hint)
                .margin(Margin::symmetric(14, 11)),
        );
        // Grab focus when the box appears, but not again once it loses it (Enter).
        if !response.has_focus() && !response.lost_focus() {
            response.request_focus();
        }
        let enter = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if primary_button(ui, "Create", !text.trim().is_empty()) || (enter && !text.trim().is_empty()) {
            result = Some(true);
        }
        if link(ui, "Cancel", kit::pal::muted(), true) || ui.input(|i| i.key_pressed(Key::Escape)) {
            result = Some(false);
        }
    });
    result
}

/// The message line: progress, the last result, or what is running.
pub fn message_line(ui: &mut egui::Ui, app: &App) {
    status_line(ui, &app.progress, &app.status, &app.busy);
}

/// `message_line` for a page that has parts of the app borrowed.
pub fn status_line(ui: &mut egui::Ui, progress: &Option<String>, status: &Option<(String, bool)>, busy: &Option<String>) {
    let message = match (progress, status, busy) {
        (Some(p), _, _) => Some((p.clone(), false)),
        (None, Some(s), _) => Some(s.clone()),
        (None, None, Some(b)) => Some((format!("{}…", capitalise(b)), false)),
        _ => None,
    };
    if let Some((text, is_error)) = message {
        ui.horizontal(|ui| {
            if busy.is_some() {
                ui.spinner();
            }
            ui.add(egui::Label::new(RichText::new(text).color(if is_error { kit::pal::error() } else { kit::pal::text_body() })).wrap());
        });
        ui.add_space(12.0);
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// "Delete …? Yes, delete / Keep", saying what will be lost.
pub fn confirm_box(ui: &mut egui::Ui, app: &App, target: &DeleteTarget) -> Option<Act> {
    let is_live = |ids: &[String]| {
        ids.iter().any(|id| app.plan_for(id).is_some_and(|p| matches!(p.state, PackState::Live { .. } | PackState::Modified { .. })))
    };
    let (text, ids) = match target {
        DeleteTarget::Pack(_, id) => (format!("Delete the pack {id} and its files?"), vec![id.clone()]),
        DeleteTarget::Game(slug) => {
            let ids: Vec<String> =
                app.games.iter().find(|g| &g.slug == slug).map(|g| g.packs.iter().map(|p| p.id.clone()).collect()).unwrap_or_default();
            (format!("Delete this game with its {} and their files?", plural(ids.len(), "pack")), ids)
        }
    };
    let live = if is_live(&ids) {
        " Friends will no longer see it (anything they already have stays on their PC)."
    } else {
        ""
    };
    let mut act = None;
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, kit::pal::error()))
        .corner_radius(kit::radius::CARD)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{text}{live} Your original files are not touched.")).color(kit::pal::text()));
                if link(ui, "Yes, delete", kit::pal::error(), true) {
                    act = Some(Act::ConfirmDelete);
                }
                if link(ui, "Keep", kit::pal::muted(), true) || ui.input(|i| i.key_pressed(Key::Escape)) {
                    act = Some(Act::CancelDelete);
                }
            });
        });
    ui.add_space(12.0);
    act
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Mods);
    let mut act: Option<Act> = None;
    let busy = app.busy.is_some();
    let games: Vec<(String, String, usize)> =
        app.mod_games().iter().map(|g| (g.slug.clone(), g.config.name.clone(), g.packs.len())).collect();
    // Download packs are listed on Downloads, even in an old game folder.
    let rows: Vec<PackRow> = app
        .games
        .iter()
        .find(|g| g.slug == app.selected_game)
        .map(|g| {
            g.packs
                .iter()
                .filter(|p| p.config.experience != banada_admin::Experience::Files)
                .map(|p| row_of(app, &g.slug, p))
                .collect()
        })
        .unwrap_or_default();
    // The downloads folder holds every download pack: it is never deleted as a game.
    let deletable = !app.selected_game.eq_ignore_ascii_case(DOWNLOADS_FOLDER);

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 32, right: 32, top: 28, bottom: 16 }))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 18.0);
                kit::heading(ui, "Mods");
                ui.label(RichText::new("Mod packs install into a game's folder on your friends' PCs.").color(kit::pal::text_body()));
                ui.add_space(20.0);
                message_line(ui, app);
                if let Some(target) = app.confirm_delete.clone() {
                    if let Some(a) = confirm_box(ui, app, &target) {
                        act = Some(a);
                    }
                }

                ui.horizontal_top(|ui| {
                    // ---- games
                    ui.vertical(|ui| {
                        ui.set_width(220.0);
                        kit::section_label(ui, "Games");
                        ui.add_space(8.0);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for (slug, name, count) in &games {
                            let label = format!("{name}  ({count})");
                            if kit::nav_item(ui, &label, *slug == app.selected_game, false).clicked() {
                                act = Some(Act::SelectGame(slug.clone()));
                            }
                        }
                        ui.add_space(10.0);
                        if app.new_game.is_none() && link(ui, "+ New game", ACCENT, !busy) {
                            act = Some(Act::StartNewGame);
                        }
                    });
                    ui.add_space(24.0);

                    // ---- the chosen game
                    ui.vertical(|ui| {
                        if let Some(text) = &mut app.new_game {
                            if let Some(ok) = name_box(ui, "new-game", "Game name", "e.g. Skyrim", text) {
                                act = Some(if ok { Act::CreateGame(text.trim().to_owned()) } else { Act::CancelNew });
                            }
                            ui.add_space(16.0);
                        }
                        if app.selected_game.is_empty() {
                            ui.label(RichText::new("Add a game to start making mod packs for it.").color(kit::pal::muted()));
                            return;
                        }
                        kit::card(ui, |ui| {
                            field_label(ui, "Game name");
                            // Too narrow for one row: the buttons go under
                            // the name box.
                            let wide = ui.available_width() >= 560.0;
                            let dirty = app.form != app.saved_form;
                            let name_field = |ui: &mut egui::Ui, name: &mut String, width: f32| {
                                ui.add(egui::TextEdit::singleline(name).desired_width(width).margin(Margin::symmetric(14, 11)));
                            };
                            let selected = &app.selected_game;
                            let mut buttons = |ui: &mut egui::Ui| {
                                if primary_button(ui, "Save", dirty && !busy) {
                                    act = Some(Act::SaveName);
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if deletable && link(ui, "Delete game", kit::pal::muted(), !busy) {
                                        act = Some(Act::AskDelete(DeleteTarget::Game(selected.clone())));
                                    }
                                });
                            };
                            if wide {
                                ui.horizontal(|ui| {
                                    name_field(ui, &mut app.form.name, 320.0);
                                    buttons(ui);
                                });
                            } else {
                                name_field(ui, &mut app.form.name, f32::INFINITY);
                                ui.horizontal(|ui| buttons(ui));
                            }
                        });
                        ui.add_space(20.0);
                        ui.horizontal(|ui| {
                            kit::section_label(ui, "Packs");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if app.new_pack.is_none() && link(ui, "+ New pack", ACCENT, !busy) {
                                    act = Some(Act::StartNewPack);
                                }
                            });
                        });
                        ui.add_space(8.0);
                        if let Some(text) = &mut app.new_pack {
                            if let Some(ok) = name_box(ui, "new-pack", "Pack name", "e.g. Survival playthrough", text) {
                                act = Some(if ok {
                                    Act::CreatePack(Kind::Mods, app.selected_game.clone(), text.trim().to_owned())
                                } else {
                                    Act::CancelNew
                                });
                            }
                            ui.add_space(10.0);
                        }
                        if let Some(a) = pack_list(ui, &rows, "No packs yet. Use + New pack.", !busy) {
                            act = Some(a);
                        }
                        ui.add_space(Vec2::splat(8.0).y);
                    });
                });
            });
        });

    if let Some(act) = act {
        perform(app, act);
    }
}

pub fn perform(app: &mut App, act: Act) {
    match act {
        Act::SelectGame(slug) => {
            if let Some(doc) = app.games.iter().find(|g| g.slug == slug) {
                app.form = GameForm::from_doc(doc);
                app.saved_form = app.form.clone();
            }
            app.selected_game = slug;
            app.new_pack = None;
            app.confirm_delete = None;
            app.status = None;
        }
        Act::StartNewGame => {
            app.new_game = Some(String::new());
            app.status = None;
        }
        Act::CancelNew => {
            app.new_game = None;
            app.new_pack = None;
        }
        Act::CreateGame(name) => create_game(app, name),
        Act::SaveName => save_name(app),
        Act::StartNewPack => {
            app.new_pack = Some(String::new());
            app.status = None;
        }
        Act::CreatePack(kind, game, name) => create_pack(app, kind, game, name),
        Act::Open(game, pack) => builder::open(app, game, pack),
        Act::AskDelete(target) => {
            app.confirm_delete = Some(target);
            app.status = None;
        }
        Act::CancelDelete => app.confirm_delete = None,
        Act::ConfirmDelete => confirm_delete(app),
    }
}

/// A free folder name for something called `name`: made from the name, not
/// used by `taken` (ignoring case), and never `downloads` for a game.
pub fn free_id(name: &str, taken: &[String]) -> Option<String> {
    let base = slugify(name);
    if base.is_empty() {
        return None;
    }
    let free = |id: &str| {
        is_safe_id(id) && !id.eq_ignore_ascii_case(DOWNLOADS_FOLDER) && !taken.iter().any(|t| t.eq_ignore_ascii_case(id))
    };
    if free(&base) {
        return Some(base);
    }
    (2..1000).map(|n| format!("{base}-{n}")).find(|id| free(id))
}

fn create_game(app: &mut App, name: String) {
    let taken: Vec<String> = app.games.iter().map(|g| g.slug.clone()).collect();
    let Some(slug) = free_id(&name, &taken) else {
        app.status = Some(("The name needs at least one letter or digit.".into(), true));
        return;
    };
    app.new_game = None;
    app.selected_game = slug.clone();
    app.form = GameForm { slug: slug.clone(), name: name.clone() };
    app.saved_form = app.form.clone();
    app.job("creating the game", move |ctx| {
        save_game(&ctx.ws.mock(), &slug, &banada_admin::GameConfig { name, ..Default::default() })?;
        ctx.reload()?;
        Ok(String::new())
    });
}

fn save_name(app: &mut App) {
    let name = app.form.name.trim().to_owned();
    if name.is_empty() {
        app.status = Some(("The game needs a name.".into(), true));
        return;
    }
    let slug = app.form.slug.clone();
    app.saved_form = app.form.clone();
    app.job("saving", move |ctx| {
        // Re-read game.json and change only the name, so older settings in it are kept.
        let mock = ctx.ws.mock();
        let mut config = load_games(&mock)?.into_iter().find(|g| g.slug == slug).map(|g| g.config).unwrap_or_default();
        config.name = name;
        save_game(&mock, &slug, &config)?;
        // The game's name is in the pack list: send that straight out.
        let sent = crate::server_page::publish_list(ctx);
        ctx.reload()?;
        sent?;
        Ok("Saved and published: friends see the new name.".into())
    });
}

/// Make a pack in `game` (a game's folder, or `downloads`) and open it.
pub fn create_pack(app: &mut App, kind: Kind, game: String, name: String) {
    let taken: Vec<String> = app.games.iter().flat_map(|g| g.packs.iter().map(|p| p.id.clone())).collect();
    let Some(id) = free_id(&name, &taken) else {
        app.status = Some(("The name needs at least one letter or digit.".into(), true));
        return;
    };
    app.new_pack = None;
    let download = kind == Kind::Download;
    // A mod pack starts with the game's folder as its place to install to
    // (the game's older settings if it has them); a download pack with
    // Downloads, the only place a download has.
    let location = if download {
        ("DOWNLOADS".to_owned(), LocationConfig::new(LocationKind::Downloads))
    } else {
        let config = app
            .games
            .iter()
            .find(|g| g.slug == game)
            .and_then(|g| g.config.default_game_location())
            .unwrap_or_else(|| LocationConfig::new(LocationKind::Game));
        ("GAME".to_owned(), config)
    };
    let config = PackConfig {
        name: Some(name),
        // New packs stay drafts until published from the builder.
        draft: true,
        experience: if download { banada_admin::Experience::Files } else { banada_admin::Experience::Mods },
        locations: [location].into(),
        ..Default::default()
    };
    let (game2, id2) = (game.clone(), id.clone());
    app.job("creating the pack", move |ctx| {
        save_pack(&ctx.ws.mock(), &game2, &id2, &config)?;
        ctx.reload()?;
        Ok(String::new())
    });
    builder::open(app, game, id);
}

/// Delete the pack or game waiting for confirmation, and take its packs off
/// the site (the live one and the test build) so friends no longer see them.
fn confirm_delete(app: &mut App) {
    let Some(target) = app.confirm_delete.take() else { return };
    if matches!(&target, DeleteTarget::Game(slug) if slug.eq_ignore_ascii_case(DOWNLOADS_FOLDER)) {
        return;
    }
    let packs: Vec<String> = match &target {
        DeleteTarget::Pack(_, id) => vec![id.clone()],
        DeleteTarget::Game(slug) => {
            app.games.iter().find(|g| &g.slug == slug).map(|g| g.packs.iter().map(|p| p.id.clone()).collect()).unwrap_or_default()
        }
    };
    if let DeleteTarget::Game(_) = target {
        app.selected_game.clear();
        app.form = GameForm::default();
        app.saved_form = app.form.clone();
    }
    app.job("deleting", move |ctx| {
        let mock = ctx.ws.mock();
        let what = match &target {
            DeleteTarget::Pack(game, id) => {
                delete_pack(&mock, game, id)?;
                format!("Deleted the pack {id}")
            }
            DeleteTarget::Game(slug) => {
                delete_game(&mock, slug)?;
                format!("Deleted the game {slug}")
            }
        };
        // Check the site first: a catalog changed on the server must not be
        // rewritten and signed with its changes in it.
        if let Err(e) = ctx.sign(&[]) {
            ctx.reload()?;
            return Err(banada_admin::AdminError::Invalid(format!("{what}, but it is still on your server: {e}")));
        }
        let taken_off = unpublish(&ctx.ws.site(), &packs)?;
        if taken_off > 0 {
            ctx.sign(&[ctx.ws.site().join("catalog.json")])?;
        }
        let _ = unpublish(&ctx.ws.build(), &packs);
        // Their files are no longer used by anything on the site.
        let _ = prune(&ctx.ws.site(), true);
        ctx.reload()?;
        Ok(if taken_off > 0 { format!("{what} and took it off your server.") } else { format!("{what}.") })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_made_from_names_and_never_clash() {
        assert_eq!(slugify("Skyrim Special Edition"), "skyrim-special-edition");
        let taken = vec!["skyrim".to_owned(), "Skyrim-2".to_owned()];
        assert_eq!(free_id("Skyrim", &taken).as_deref(), Some("skyrim-3"));
        assert_eq!(free_id("Wallpapers!", &taken).as_deref(), Some("wallpapers"));
        // "downloads" is the download packs' own folder.
        assert_eq!(free_id("Downloads", &[]).as_deref(), Some("downloads-2"));
        assert_eq!(free_id("!!!", &[]), None);
    }
}
