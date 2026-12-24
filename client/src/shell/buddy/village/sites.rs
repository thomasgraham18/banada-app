//! What the group builds together: the finished projects and raised goals, and
//! those still being raised, each as a site with how far it is. A click on a
//! site goes to give to it.

use banada_core::{
    shells::Shells,
    village::{Goal, GoalNews, Project},
};
use banada_ui::{
    scene::{self, Lively, Placed, Stage},
    sticker::Sticker,
};
use eframe::egui::{self, vec2, CursorIcon, Painter, Rect, RichText, Sense};

use super::super::{goal_bar, lineup, village_row};
use crate::{games::village::VillageSave, services::village::Site, shell::Nav};

/// A site being raised, and where its plate is.
pub(super) struct Raising {
    ground: Rect,
    plate: usize,
    name: &'static str,
    words: String,
    go: Nav,
}

/// Everything of the group's on the stage. `swing`: the bell's angle; `goal`:
/// the one being raised; `can_go`: the Snow Market is open to the player.
pub(super) fn add(
    stage: &mut Stage,
    village: &VillageSave,
    site: &Site,
    swing: f32,
    goal: Option<(Goal, &GoalNews)>,
) -> Vec<Raising> {
    let layout = stage.layout;
    let mut raising = Vec::new();
    // The plate takes the number after the ones there are.
    let mut raise = |stage: &mut Stage,
                     what: Sticker,
                     at: scene::Place,
                     done: f32,
                     name: &'static str,
                     line: String,
                     words: String,
                     go: Nav| {
        let plate = stage.plate_count();
        stage.raising(what, at, done, name, &line);
        raising.push(Raising {
            ground: layout.rect(at, what.size()),
            plate,
            name,
            words,
            go,
        });
    };
    for &project in Project::ALL {
        if village.built(project) {
            stage.project(
                project,
                "Banada",
                Lively {
                    swing: if project == Project::Bell { swing } else { 0.0 },
                },
            );
        } else if let Some(pot) = site.pot(project).filter(|p| p.put > 0) {
            let line = format!(
                "{} of {} shells",
                Shells::from(pot.put.min(project.pot())).words(),
                Shells::from(project.pot()).words()
            );
            let words = format!("Chipped in: {}", pot.names.join(", "));
            let done = pot.put as f32 / project.pot() as f32;
            raise(
                stage,
                scene::project_sticker(project),
                scene::project(project),
                done.min(1.0),
                project.label(),
                line,
                words,
                Nav::GiveShare,
            );
        }
    }
    if [Project::GreatSpruce, Project::Bell, Project::Bandstand]
        .iter()
        .all(|p| village.built(*p))
    {
        stage.square_lamps();
    }
    for &raised in &village.raised {
        stage.goal(raised);
    }
    if let Some((goal, news)) = goal.filter(|(goal, _)| !village.raised.contains(goal)) {
        let (at, what) = (scene::goal(goal), scene::goal_sticker(goal));
        raise(
            stage,
            what,
            at,
            goal_bar::fraction(news),
            goal.label(),
            goal_bar::count_words(news),
            goal_bar::names_words(news),
            Nav::GiveShare,
        );
    }
    raising
}

/// The clicks on the sites.
pub(super) fn after(
    ui: &mut egui::Ui,
    raising: Vec<Raising>,
    placed: &[Placed],
    can_go: bool,
) -> Option<Nav> {
    let mut nav = None;
    for (n, site) in raising.into_iter().enumerate() {
        let hit = placed
            .get(site.plate)
            .map_or(site.ground, |p| p.rect.union(site.ground));
        let sense = if can_go {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(hit, ui.scope_id().with(("site", n)), sense);
        let role = if can_go {
            egui::Role::Button
        } else {
            egui::Role::Label
        };
        response.widget_info(|| egui::WidgetInfo::labeled(role, true, site.name));
        let response = if can_go {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        };
        if can_go && response.clicked() {
            nav = Some(site.go);
        }
        response.on_hover_ui(|ui| {
            ui.label(RichText::new(&site.words).color(banada_ui::pal::text()));
            if can_go {
                ui.label(RichText::new("Click to give").color(banada_ui::accent()));
            }
        });
    }
    nav
}

/// The notes over the bandstand while somebody plays music.
pub(super) fn bandstand_notes(painter: &Painter, layout: &scene::Layout, time: Option<f64>) {
    let stand = layout.rect(
        scene::project(Project::Bandstand),
        Sticker::Bandstand.size(),
    );
    for (n, (x, y)) in [(0.2, 0.12), (0.82, 0.02), (0.66, -0.14)]
        .into_iter()
        .enumerate()
    {
        let bob = time.map_or(0.0, |t| (t * 4.0 + n as f64 * 2.0).sin() as f32 * 2.0);
        lineup::note(
            painter,
            stand.lerp_inside(vec2(x, y)) + vec2(0.0, bob),
            banada_ui::pal::mint(),
        );
    }
}

/// The bell's angle, this long after a friend came in.
pub(super) fn bell(came: Option<std::time::Instant>) -> (f32, bool) {
    let since = came
        .map(|c| c.elapsed().as_secs_f32())
        .filter(|s| *s < village_row::SWING);
    (since.map_or(0.0, village_row::swing), since.is_some())
}
