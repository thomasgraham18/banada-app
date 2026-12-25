//! The Movies & shows page: the screen and popcorn while signed out; then the
//! posters beside what waits for a yes and the player's requests. A title
//! pressed gets the whole page (`movie.rs`).

use banada_core::seerr::{Kind, List, Stage, Title};
use banada_ui::{
    self as kit,
    blocks::{self, Cap, CUBE_HIGH},
    fit,
    pieces::{self, Glyph, Plan, Shape, Size},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind};

use super::{
    grid::grid,
    parts::{capital, mini_art, seasons, words},
    Action, Requests,
};
use crate::{
    features::files,
    services::{self, settings::Settings},
    shell::buddy,
};

/// A column's content.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Grid,
    Waiting,
    Mine,
}

const TMDB: &str = "Pictures and details come from TMDB. Banada isn't endorsed or certified by TMDB.";
const LISTS: [(List, &str); 3] = [(List::Trending, "Popular now"), (List::Movies, "Movies"), (List::Shows, "Shows")];

impl Requests {
    fn owner_name(&self) -> String {
        self.owner().to_owned()
    }

    pub(super) fn draw(&mut self, ui: &mut egui::Ui, settings: &Settings, action: &mut Option<Action>) {
        // Each title's view is a page of its own, so it starts at the top.
        let viewing = if self.me.is_some() { self.shown().map(|t| (t.kind == Kind::Show, t.id)) } else { None };
        let salt = viewing.map_or("movies".to_owned(), |(show, id)| format!("movie-{show}-{id}"));
        pieces::page(ui, &salt, |ui, size| {
            let name = self.me.as_ref().map(|m| m.display_name.clone());
            let out = pieces::top(
                ui,
                size,
                |ui| {
                    if viewing.is_some() {
                        if blocks::key(ui, size, "All movies", Cap::Quiet, false, Some(Glyph::Back)) {
                            *action = Some(Action::Back);
                        }
                    } else {
                        let side = size.px(if size.narrow() { 50.0 } else { 66.0 });
                        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), Sense::hover());
                        sticker::paint(ui.painter(), rect, Sticker::SignMovies);
                    }
                    pieces::title(ui, size, "Movies & shows");
                },
                |ui| {
                    let Some(name) = &name else { return false };
                    pieces::muted(ui, size, &format!("Signed in as {name}"));
                    pieces::link("Sign out").quiet().show(ui, size)
                },
            );
            if out {
                *action = Some(Action::SignOut);
            }
            if self.me.is_none() {
                // A narrow page scrolls by itself already.
                if size.narrow() {
                    self.drive(ui, size, settings, action);
                } else {
                    egui::ScrollArea::vertical().id_salt("movies-out").auto_shrink([false, false]).show(ui, |ui| self.drive(ui, size, settings, action));
                }
                return;
            }
            if let Some(problem) = &self.problem {
                words(ui, size, problem, 17.0, kit::pal::amber());
            }
            if viewing.is_none() {
                self.signed_in(ui, size, action);
                return;
            }
            let mut view = |ui: &mut egui::Ui| {
                self.movie(ui, size, settings, action);
                ui.vertical_centered(|ui| words(ui, size, TMDB, 15.5, kit::pal::muted()));
            };
            if size.narrow() {
                view(ui);
            } else {
                egui::ScrollArea::vertical().id_salt(&salt).auto_shrink([false, false]).show(ui, view);
            }
        });
    }

    /// Whether the view shown right now draws the buddy itself.
    pub(super) fn seats_the_buddy(&self) -> bool {
        self.known && (self.me.is_none() || self.shown().is_some())
    }

    // ------------------------------------------------------- signed out ---

    /// The screen says what to do; the buddy waits under it with popcorn.
    fn drive(&self, ui: &mut egui::Ui, size: Size, settings: &Settings, action: &mut Option<Action>) {
        pieces::middle(ui, size, "drive", 900.0, |ui| {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let wide = ui.available_width().min(size.px(872.0));
                ui.allocate_ui_with_layout(vec2(wide, 0.0), Layout::top_down(Align::Center), |ui| {
                    ui.set_width(wide);
                    square_card(ui, size, |ui| {
                        ui.vertical_centered(|ui| self.screen(ui, size, action));
                    });
                });
                ui.add_space(size.px(30.0));
                under_the_screen(ui, size, settings);
                ui.add_space(size.px(16.0));
                words(ui, size, TMDB, 15.5, kit::pal::muted());
            });
        });
    }

    fn screen(&self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        let owner = self.owner_name();
        ui.spacing_mut().item_spacing.y = size.px(14.0);
        if let Some(problem) = &self.problem {
            words(ui, size, problem, 17.0, kit::pal::amber());
            // A saved sign-in that couldn't be checked.
            if self.signing_in.is_none() && ui.add_enabled_ui(self.busy == 0, |ui| blocks::key(ui, size, "Try again", Cap::Key(kit::accent()), false, None)).inner {
                *action = Some(Action::Retry);
            }
        }
        if !self.known {
            ui.spinner();
            words(ui, size, "Checking your sign-in…", 20.0, kit::pal::text());
            return;
        }
        if self.signing_in.is_some() {
            pieces::title(ui, size, "Over to Plex");
            words(ui, size, "Say yes on the Plex page in your browser, then come back here.", 20.0, kit::pal::text());
            ui.spinner();
            let page = self.page.as_ref();
            // Side by side, in the middle.
            let id = ui.scope_id().with("over-to-plex");
            let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
            let row = ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - last) / 2.0).max(0.0));
                let start = ui.cursor().left();
                if let Some(page) = page {
                    if blocks::key(ui, size, "Open the page again", Cap::Key(kit::accent()), false, None) {
                        *action = Some(Action::Show(page.clone()));
                    }
                }
                if blocks::key(ui, size, "Cancel", Cap::Quiet, false, None) {
                    *action = Some(Action::CancelSignIn);
                }
                ui.min_rect().right() - start
            });
            if (row.inner - last).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(id, row.inner));
                ui.ctx().request_repaint();
            }
            return;
        }
        pieces::title(ui, size, "What are we watching?");
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(size.px(680.0)));
            words(ui, size, "Ask for something to watch, and see when it lands on Plex. Sign in with the Plex account you watch with.", 20.0, kit::pal::text());
        });
        if ui.add_enabled_ui(self.busy == 0, |ui| blocks::key(ui, size, "Sign in with Plex", Cap::Call, false, None)).inner {
            *action = Some(Action::SignIn);
        }
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(size.px(690.0)));
            let say = format!(
                "Your browser opens Plex's own page, so Banada never sees your password. Your sign-in is then kept by {owner}'s request \
                 server, the same as when you use its website. Not on {owner}'s Plex yet? Ask {owner} to share it with you first."
            );
            words(ui, size, &say, 15.5, kit::pal::muted());
        });
    }

    // -------------------------------------------------------- signed in ---

    /// The title whose card shows: with its details, or on their way.
    pub(super) fn shown(&self) -> Option<&Title> {
        self.open.as_ref().map(|o| &o.title).or(self.opening.as_ref())
    }

    fn signed_in(&mut self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        let lists = !self.waiting.is_empty() || !self.mine.is_empty();
        let room = ui.available_width() / size.u;
        let (columns, weights): (Vec<Vec<Part>>, Vec<f32>) = if size.narrow() {
            (vec![vec![Part::Waiting, Part::Grid, Part::Mine]], vec![1.0])
        } else if lists {
            let side = if size.shape == Shape::Vast { 520.0 } else { 560.0 };
            let between = if size.shape == Shape::Vast { 72.0 } else { 48.0 };
            (vec![vec![Part::Grid], vec![Part::Waiting, Part::Mine]], vec![(room - side - between).max(500.0), side])
        } else {
            (vec![vec![Part::Grid]], vec![1.0])
        };
        let row: Vec<(usize, f32)> = vec![(0, 1.0)];
        let rows = [row.as_slice()];
        let plan = Plan { usual: &weights, vast: &weights, narrow: &rows };
        pieces::columns(ui, size, "movies", &plan, |ui, column| {
            let mut first = true;
            for &part in &columns[column] {
                let there = match part {
                    Part::Grid => true,
                    Part::Waiting => !self.waiting.is_empty(),
                    Part::Mine => !self.mine.is_empty(),
                };
                if !there {
                    continue;
                }
                if !std::mem::take(&mut first) {
                    pieces::gap(ui, size);
                }
                match part {
                    Part::Grid => self.browse(ui, size, action),
                    Part::Waiting => self.waiting_list(ui, size, action),
                    Part::Mine => self.mine_list(ui, size, action),
                }
            }
        });
    }

    fn browse(&mut self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        self.search_row(ui, size, action);
        ui.add_space(size.px(8.0));
        match &self.titles {
            None if self.busy > 0 => {
                ui.vertical_centered(|ui| ui.spinner());
            }
            None => {}
            Some(titles) if titles.is_empty() => {
                ui.add_space(size.px(36.0));
                pieces::nothing(ui, size, Sticker::SignMovies, "Nothing by that name", "Check the spelling, or try the original title.");
                ui.add_space(size.px(60.0));
            }
            Some(titles) => {
                grid(ui, size, titles, self.posters.as_mut(), |title| *action = Some(Action::Open(title.clone())));
            }
        }
        words(ui, size, TMDB, 15.5, kit::pal::muted());
    }

    /// The search field and the three lists.
    fn search_row(&mut self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        let chosen = LISTS.iter().position(|l| Some(l.0) == self.list);
        let names = LISTS.map(|l| l.1);
        let colors = [kit::pal::amber(), kit::pal::cards(), kit::pal::violet()];
        let items: Vec<(&str, Color32)> = names.iter().copied().zip(colors).collect();
        let strip = blocks::tabs_width(ui, size, &names) + 2.0;
        // What is typed and not looked for yet has a button.
        let typed = self.query.trim() != self.searched;
        let find = if typed { size.px(110.0) } else { 0.0 };
        let gap = size.px(24.0);
        let width = ui.available_width();
        let beside = width - strip - gap - find >= size.px(260.0);
        let field = if beside { width - strip - gap - find } else { width - find };
        let mut picked = None;
        // By their tops, so the box and the keys stand level.
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let response = ui
                .allocate_ui_with_layout(vec2(field, size.px(48.0)), Layout::top_down(Align::Min), |ui| {
                    pieces::search_square(ui, size, &mut self.query, "Find a movie or show")
                })
                .inner;
            if self.query.chars().count() > 100 {
                self.query = self.query.chars().take(100).collect();
            }
            let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            // Emptied by its cross: back to what was there before.
            let emptied = self.query.is_empty() && self.list.is_none();
            let pressed = typed && blocks::key(ui, size, "Find", Cap::Key(kit::accent()), true, None);
            if entered || emptied || pressed {
                *action = Some(Action::Search);
            }
            if beside {
                picked = blocks::tabs(ui, size, &items, chosen);
            }
        });
        if !beside {
            ui.add_space(size.px(8.0));
            picked = blocks::tabs(ui, size, &items, chosen);
        }
        if let Some(i) = picked {
            *action = Some(Action::Browse(LISTS[i].0));
        }
    }

    fn waiting_list(&mut self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        let count = self.waiting.len().to_string();
        pieces::head(ui, size, "Waiting for you", |ui| drop(pieces::tag_square(ui, size, &count, kit::pal::amber())));
        let today = services::local_date();
        let posters = &mut self.posters;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = size.px(2.0);
            for named in &self.waiting {
                let r = &named.request;
                let mut said = format!("{} asked, {}", r.by, files::date_words(&r.date, &today));
                if !r.seasons.is_empty() {
                    said = format!("{said} · {}", seasons(&r.seasons));
                }
                ui.push_id(r.id, |ui| {
                    request_line(
                        ui,
                        size,
                        |ui| mini_art(ui, size, posters.as_mut(), named),
                        named.name.as_deref().unwrap_or("…"),
                        &said,
                        |ui| {
                            // From the right: Approve is the outer one.
                            if blocks::key(ui, size, "Approve", Cap::Key(kit::pal::mint()), true, None) {
                                *action = Some(Action::Decide(r.id, true));
                            }
                            if pieces::link("Decline").quiet().show(ui, size) {
                                *action = Some(Action::Decide(r.id, false));
                            }
                        },
                    );
                });
            }
        });
    }

    fn mine_list(&mut self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        pieces::label(ui, size, "Your requests");
        let owner = self.owner_name();
        let posters = &mut self.posters;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = size.px(2.0);
            for named in &self.mine {
                let r = &named.request;
                let said = if r.seasons.is_empty() { String::new() } else { capital(&seasons(&r.seasons)) };
                let name = named.name.as_deref().unwrap_or("…");
                ui.push_id(r.id, |ui| {
                    let pressed = request_line(ui, size, |ui| mini_art(ui, size, posters.as_mut(), named), name, &said, |ui| {
                        // From the right: its cube is the outer one.
                        let (color, lit) = match r.stage {
                            Stage::Waiting => (kit::pal::amber(), 1.0),
                            Stage::Approved => (kit::pal::violet(), 1.0),
                            Stage::Downloading { percent } => (kit::accent(), (f32::from(percent) / 100.0).max(0.12)),
                            Stage::Ready => (kit::pal::mint(), 1.0),
                            Stage::Declined | Stage::Failed => (kit::pal::coral(), 1.0),
                        };
                        let side = size.px(30.0);
                        let (rect, _) = ui.allocate_exact_size(vec2(side, side * CUBE_HIGH), Sense::hover());
                        blocks::cube(ui.painter(), rect, color, lit);
                        let tag = |ui: &mut egui::Ui, say: &str, color| drop(pieces::tag_square(ui, size, say, color));
                        match r.stage {
                            Stage::Waiting => tag(ui, &format!("Waiting for {owner}"), kit::pal::amber()),
                            Stage::Approved => tag(ui, "Approved", kit::accent()),
                            Stage::Downloading { percent } => {
                                let wide = size.px(150.0);
                                ui.allocate_ui_with_layout(vec2(wide, size.px(44.0)), Layout::top_down(Align::Max), |ui| {
                                    ui.set_width(wide);
                                    let say = RichText::new(format!("Downloading {percent}%")).font(size.font(text, 17.0)).color(kit::accent());
                                    ui.add(egui::Label::new(say).extend());
                                    blocks::squares(ui, size, 10, (usize::from(percent) + 5) / 10, kit::accent());
                                });
                            }
                            Stage::Ready => match &r.plex {
                                Some(url) => {
                                    if pieces::link("Open in Plex").icon(Glyph::Out).show(ui, size) {
                                        *action = Some(Action::Show(url.clone()));
                                    }
                                }
                                None => tag(ui, "Ready to watch", kit::pal::mint()),
                            },
                            Stage::Declined => tag(ui, "Declined", kit::pal::amber()),
                            Stage::Failed => tag(ui, "Didn't work", kit::pal::amber()),
                        }
                    });
                    if pressed {
                        *action = Some(Action::Open(Title {
                            kind: r.kind,
                            id: r.tmdb,
                            name: name.to_owned(),
                            year: None,
                            poster: named.poster.clone(),
                            overview: String::new(),
                            status: Default::default(),
                            plex: None,
                        }));
                    }
                });
            }
        });
    }
}

/// A request's line: its small poster, its name (which opens it) over what
/// was asked, and at the far end `right`, laid from the right. True when the
/// poster's name was pressed.
fn request_line(ui: &mut egui::Ui, size: Size, art: impl FnOnce(&mut egui::Ui), name: &str, said: &str, right: impl FnOnce(&mut egui::Ui)) -> bool {
    let mut pressed = false;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), size.px(78.0)), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(size.px(78.0));
        ui.spacing_mut().item_spacing.x = size.px(18.0);
        art(ui);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = size.px(14.0);
            right(ui);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = size.px(2.0);
                let high = size.px(if said.is_empty() { 22.0 } else { 46.0 });
                ui.add_space(((size.px(78.0) - high) / 2.0).max(0.0));
                let title = RichText::new(name).font(size.font(text_strong, 18.0)).color(kit::pal::text());
                let response = ui.add(egui::Label::new(title).truncate().sense(Sense::click()).selectable(false));
                pieces::focus_ring(ui.painter(), size, response.rect, &response);
                pressed = response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                if !said.is_empty() {
                    let under = RichText::new(said).font(size.font(text, 15.5)).color(kit::pal::muted());
                    ui.add(egui::Label::new(under).truncate());
                }
            });
        });
    });
    pressed
}

/// The signed-out screen: a square neon box on its own lower edge.
fn square_card(ui: &mut egui::Ui, size: Size, body: impl FnOnce(&mut egui::Ui)) {
    let (x, y) = if size.narrow() { (22.0, 20.0) } else { (36.0, 32.0) };
    let inside = egui::Margin::symmetric(size.px(x).round() as i8, size.px(y).round() as i8);
    let shown = egui::Frame::new().inner_margin(inside).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = size.px(14.0);
        body(ui);
    });
    let rect = shown.response.rect;
    let radius = size.px(8.0);
    let color = kit::accent();
    let painter = ui.painter();
    let glow = kit::look().glow;
    if glow > 0.0 {
        fit::soft(painter, rect, radius, color.gamma_multiply(0.3 * glow), size.px(18.0), false);
    }
    // The lower edge, only where it shows under the box.
    let under = Rect::from_min_max(pos2(rect.left(), rect.bottom() - radius), pos2(rect.right(), rect.bottom() + size.px(7.0)));
    painter.rect_filled(under, radius, blocks::on_ground(color, 0.45));
    painter.rect_stroke(rect, radius, Stroke::new(size.px(2.0).max(1.0), color), StrokeKind::Inside);
    ui.add_space(size.px(7.0));
}

/// The buddy and the popcorn under the screen.
fn under_the_screen(ui: &mut egui::Ui, size: Size, settings: &Settings) {
    let narrow = size.narrow();
    let (mine, corn, gap) = (if narrow { 104.0 } else { 150.0 }, if narrow { 84.0 } else { 120.0 }, 36.0);
    let (mine, corn, gap) = (size.px(mine), size.px(corn), size.px(gap));
    let buddy = buddy::has_buddy(settings).then(|| buddy::of(settings));
    let wide = corn + if buddy.is_some() { mine + gap } else { 0.0 };
    let (all, _) = ui.allocate_exact_size(vec2(wide, mine.max(corn)), Sense::hover());
    let painter = ui.painter();
    if let Some(d) = &buddy {
        kit::buddy::paint_buddy(painter, d, pos2(all.left() + mine / 2.0, all.bottom()), mine, Default::default());
    }
    sticker::paint(painter, Rect::from_min_size(pos2(all.right() - corn, all.bottom() - corn), egui::Vec2::splat(corn)), Sticker::SignMovies);
}

#[cfg(test)]
mod tests {
    use std::sync::{atomic::AtomicBool, Arc};

    use banada_core::seerr::{Details, Left, Me, Quota, Request, Season, Status};

    use super::super::worker::Named;
    use super::*;

    fn title(id: u64, kind: Kind, status: Status) -> Title {
        Title {
            kind,
            id,
            name: if id.is_multiple_of(3) { "Overcharge: The Very Long Title of a Sequel".into() } else { "Harbour Nine".into() },
            year: Some(2025),
            poster: None,
            overview: "A night crew at a northern port finds that one container keeps coming back.".into(),
            status,
            plex: (status == Status::Partly).then(|| "https://app.plex.tv/made-up".to_owned()),
        }
    }

    fn named(id: u64, stage: Stage, seasons: Vec<u32>) -> Named {
        Named {
            request: Request { id, kind: Kind::Show, tmdb: id, stage, seasons, by: "Riley".into(), date: "2026-12-22".into(), plex: (stage == Stage::Ready).then(|| "https://app.plex.tv/made-up".to_owned()) },
            name: Some("A show with a rather long name".into()),
            poster: None,
        }
    }

    fn signed_in() -> Requests {
        let mut r = Requests::new();
        r.known = true;
        r.owner = Some("Thomas".into());
        r.me = Some(Me { id: 1, display_name: "Thomas".into(), permissions: 2 });
        r.titles = Some((1..=20).map(|i| title(i, Kind::Show, if i % 2 == 0 { Status::Available } else { Status::Partly })).collect());
        r.open = Some(Box::new(Details {
            title: title(1, Kind::Show, Status::Partly),
            seasons: vec![
                Season { number: 1, episodes: 8, status: Status::Available },
                Season { number: 2, episodes: 8, status: Status::NotAsked },
                Season { number: 3, episodes: 6, status: Status::NotAsked },
            ],
        }));
        r.picked.insert(2);
        r.quota = Quota { movie: None, show: Some(Left { used: 3, limit: 10, days: 7 }) };
        r.waiting = vec![named(1, Stage::Waiting, vec![3]), named(2, Stage::Waiting, Vec::new())];
        r.mine = vec![
            named(3, Stage::Downloading { percent: 64 }, vec![1]),
            named(4, Stage::Ready, Vec::new()),
            named(5, Stage::Waiting, vec![1, 2]),
            named(6, Stage::Failed, Vec::new()),
        ];
        r
    }

    #[test]
    fn movies_fits() {
        let settings = Settings::default();
        let mut waiting_for_plex = Requests::new();
        waiting_for_plex.known = true;
        waiting_for_plex.signing_in = Some(Arc::new(AtomicBool::new(false)));
        waiting_for_plex.page = Some("https://app.plex.tv/made-up".into());
        let mut out = Requests::new();
        out.known = true;
        out.problem = Some("Couldn't reach Thomas's request server.".into());
        let mut none = signed_in();
        none.titles = Some(Vec::new());
        none.query = "zzyzx".into();
        let mut browsing = signed_in();
        browsing.open = None;
        for (name, mut page) in [
            ("Movies & shows", browsing),
            ("Movies & shows, one show", signed_in()),
            ("Movies & shows, nothing found", none),
            ("Movies & shows, signed out", out),
            ("Movies & shows, over to Plex", waiting_for_plex),
        ] {
            crate::shell::sizes::fits(name, |ui| page.draw(ui, &settings, &mut None));
        }
    }
}
