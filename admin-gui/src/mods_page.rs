//! Other games' and downloads' packs and games: making, renaming and deleting
//! them (`pages::packs` draws them), and the old pages' message line, which a
//! few other pages still use.

use crate::pages::packs::builder;
use banada_admin::{
    prune, unpublish,
    workspace::{delete_game, delete_pack, load_games, save_game, save_pack, GameDoc, DOWNLOADS_FOLDER},
    LocationConfig, LocationKind, PackConfig, PackState,
};
use banada_core::manifest::is_safe_id;
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::{app::App, theme::*};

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
    AskDelete(DeleteTarget),
    CancelDelete,
    ConfirmDelete,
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
        // News fades in, so that something finishing is seen.
        let shown = crate::layout::arrival(ui, "status", &text, 0.35);
        ui.horizontal(|ui| {
            ui.multiply_opacity(shown);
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

/// What a delete asks, saying what will be lost.
pub fn confirm_words(app: &App, target: &DeleteTarget) -> String {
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
    format!("{text}{live} Your original files are not touched.")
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
