//! The Movies & shows page: the drive-in while signed out, then the posters,
//! the picked title's card, what waits for a yes and the player's requests.

use banada_core::seerr::{Kind, List, Stage, Status, Title};
use banada_ui::{
    self as kit, mono_bold,
    pieces::{self, Glyph, Plan, Press, Shape, Size},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use super::{
    grid::grid,
    parts::{capital, chip, close, kind_line, mini_row, poster, seasons, status_words, words},
    worker::Posters,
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
    Pick,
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
        pieces::page(ui, "movies", |ui, size| {
            let name = self.me.as_ref().map(|m| m.display_name.clone());
            let out = pieces::top(
                ui,
                size,
                |ui| drop(pieces::title(ui, size, "Movies & shows")),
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
            self.signed_in(ui, size, action);
        });
    }

    // ------------------------------------------------------- signed out ---

    /// The drive-in: its screen says what to do.
    fn drive(&self, ui: &mut egui::Ui, size: Size, settings: &Settings, action: &mut Option<Action>) {
        pieces::middle(ui, size, "drive", 900.0, |ui| {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let wide = ui.available_width().min(size.px(872.0));
                ui.allocate_ui_with_layout(vec2(wide, 0.0), Layout::top_down(Align::Center), |ui| {
                    ui.set_width(wide);
                    pieces::glow_card(ui, size, kit::accent(), |ui| {
                        ui.vertical_centered(|ui| self.screen(ui, size, action));
                    });
                });
                under_the_screen(ui, size, settings, wide);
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
            if self.signing_in.is_none() && ui.add_enabled_ui(self.busy == 0, |ui| Press::new("Try again").show(ui, size)).inner {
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
                    if Press::new("Open the page again").show(ui, size) {
                        *action = Some(Action::Show(page.clone()));
                    }
                }
                if Press::new("Cancel").quiet().show(ui, size) {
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
        if pieces::call(ui, size, "Sign in with Plex", self.busy == 0) {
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
    fn shown(&self) -> Option<&Title> {
        self.open.as_ref().map(|o| &o.title).or(self.opening.as_ref())
    }

    fn signed_in(&mut self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        let pick = self.shown().is_some() && self.titles.as_ref().is_none_or(|t| !t.is_empty());
        let lists = !self.waiting.is_empty() || !self.mine.is_empty();
        let room = ui.available_width() / size.u;
        let narrow = size.narrow();
        let (columns, weights): (Vec<Vec<Part>>, Vec<f32>) = if narrow {
            (vec![vec![Part::Pick, Part::Waiting, Part::Grid, Part::Mine]], vec![1.0])
        } else if size.shape == Shape::Vast {
            let mut columns = vec![vec![Part::Grid]];
            let mut weights = vec![0.0];
            if pick {
                columns.push(vec![Part::Pick]);
                weights.push(620.0);
            }
            if lists {
                columns.push(vec![Part::Waiting, Part::Mine]);
                weights.push(if pick { 480.0 } else { 520.0 });
            }
            weights[0] = (room - weights.iter().sum::<f32>() - 72.0 * (columns.len() - 1) as f32).max(400.0);
            (columns, weights)
        } else if pick || lists {
            (vec![vec![Part::Grid], vec![Part::Pick, Part::Waiting, Part::Mine]], vec![(room - 608.0).max(500.0), 560.0])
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
                    Part::Pick => pick,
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
                    Part::Pick => self.card_of(ui, size, action),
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
                pieces::nothing(ui, size, Sticker::IconCheck, "Nothing by that name", "Check the spelling, or try the original title.");
                ui.add_space(size.px(60.0));
            }
            Some(titles) => {
                let picked = self.open.as_ref().map(|o| &o.title).or(self.opening.as_ref()).map(|t| (t.kind, t.id));
                // Pressing the lit one again closes its card, where it is beside.
                grid(ui, size, titles, picked, self.posters.as_mut(), |title| {
                    *action = Some(if picked == Some((title.kind, title.id)) && !size.narrow() { Action::Back } else { Action::Open(title.clone()) });
                });
            }
        }
        words(ui, size, TMDB, 15.5, kit::pal::muted());
    }

    /// The search field and the three lists.
    fn search_row(&mut self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        let chosen = LISTS.iter().position(|l| Some(l.0) == self.list).unwrap_or(usize::MAX);
        let names = LISTS.map(|l| l.1);
        let pad = if size.narrow() { 12.0 } else { 18.0 };
        let spacing = if size.narrow() { 0.02 } else { 0.07 };
        let strip: f32 = names
            .iter()
            .map(|name| {
                let job = kit::spaced_job(&name.to_uppercase(), size.font(mono_bold, 15.0), Color32::PLACEHOLDER, spacing);
                size.px(2.0 * pad) + ui.painter().layout_job(job).size().x
            })
            .sum::<f32>()
            + 2.0;
        // What is typed and not looked for yet has a button.
        let typed = self.query.trim() != self.searched;
        let find = if typed { size.px(110.0) } else { 0.0 };
        let gap = size.px(24.0);
        let width = ui.available_width();
        let beside = width - strip - gap - find >= size.px(230.0);
        let field = if beside { width - strip - gap - find } else { width - find };
        let mut picked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let response = ui
                .allocate_ui_with_layout(vec2(field, size.px(48.0)), Layout::top_down(Align::Min), |ui| {
                    pieces::search(ui, size, &mut self.query, "Find a movie or show")
                })
                .inner;
            if self.query.chars().count() > 100 {
                self.query = self.query.chars().take(100).collect();
            }
            let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            // Emptied by its cross: back to what was there before.
            let emptied = self.query.is_empty() && self.list.is_none();
            let pressed = typed && Press::new("Find").small().show(ui, size);
            if entered || emptied || pressed {
                *action = Some(Action::Search);
            }
            if beside {
                picked = pieces::choice(ui, size, &names, chosen);
            }
        });
        if !beside {
            picked = pieces::choice(ui, size, &names, chosen);
        }
        if let Some(i) = picked {
            *action = Some(Action::Browse(LISTS[i].0));
        }
    }

    /// The picked title: what it is, which seasons, and asking for it.
    fn card_of(&mut self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        let Some(title) = self.shown().cloned() else { return };
        let open = self.open.as_deref();
        let quota = match title.kind {
            Kind::Movie => self.quota.movie,
            Kind::Show => self.quota.show,
        };
        let posters = &mut self.posters;
        let picked = &mut self.picked;
        let (busy, note) = (self.busy, self.note.as_deref());
        let top = ui.cursor().min;
        ui.push_id((title.kind == Kind::Show, title.id), |ui| {
            pieces::glow_card(ui, size, kit::accent(), |ui| {
                let art = |ui: &mut egui::Ui, posters: &mut Option<Posters>| {
                    let wide = size.px(if size.narrow() { 130.0 } else { 172.0 }).min(ui.available_width());
                    let (rect, _) = ui.allocate_exact_size(vec2(wide, wide * 1.5), Sense::hover());
                    let radius = size.px(13.0);
                    poster(ui.painter(), size, posters.as_mut(), title.poster.as_deref(), &title.name, rect, radius);
                    ui.painter().rect_stroke(rect, radius, Stroke::new(size.px(2.0).max(1.0), kit::look().line), StrokeKind::Inside);
                };
                let what = |ui: &mut egui::Ui, action: &mut Option<Action>| {
                    ui.spacing_mut().item_spacing.y = size.px(10.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if close(ui, size) {
                                *action = Some(Action::Back);
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                pieces::label(ui, size, &kind_line(&title));
                            });
                        });
                    });
                    ui.add(egui::Label::new(RichText::new(&title.name).font(size.font(text_strong, 27.0))).wrap());
                    words(ui, size, &title.overview, 17.0, kit::pal::text());
                    if let Some((say, color)) = status_words(title.status) {
                        pieces::tag(ui, size, say, color);
                    }
                };
                if size.shape == Shape::Tiny {
                    art(ui, posters);
                    what(ui, action);
                } else {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = size.px(20.0);
                        art(ui, posters);
                        ui.vertical(|ui| what(ui, action));
                    });
                }
                let Some(open) = open else {
                    if busy > 0 {
                        ui.spinner();
                    }
                    return;
                };
                let free = match title.kind {
                    Kind::Movie => title.status == Status::NotAsked,
                    Kind::Show => open.seasons.iter().any(|s| s.can_request()),
                };
                if !open.seasons.is_empty() {
                    words(ui, size, if free { "Which seasons?" } else { "Seasons" }, 17.0, kit::pal::muted());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(size.px(9.0));
                        for season in &open.seasons {
                            let name = format!("Season {}", season.number);
                            if season.can_request() {
                                let on = picked.contains(&season.number);
                                let under = kit::plural(season.episodes as usize, "episode");
                                if chip(ui, size, &name, (&under, None), Some(on)) {
                                    if on {
                                        picked.remove(&season.number);
                                    } else {
                                        picked.insert(season.number);
                                    }
                                }
                            } else {
                                let (say, color) = status_words(season.status).unwrap_or(("", kit::pal::muted()));
                                chip(ui, size, &name, (say, Some(color)), None);
                            }
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    if free {
                        let ready = busy == 0 && (title.kind == Kind::Movie || !picked.is_empty());
                        if pieces::call(ui, size, "Request", ready) {
                            *action = Some(Action::Ask);
                        }
                        if let Some(left) = quota {
                            pieces::muted(ui, size, &format!("{} of {} used in {} days", left.used, left.limit, left.days));
                        }
                    }
                    if let Some(url) = &title.plex {
                        if Press::new("Open in Plex").icon(Glyph::Out).show(ui, size) {
                            *action = Some(Action::Show(url.clone()));
                        }
                    }
                });
                if let Some(note) = note {
                    words(ui, size, note, 17.0, kit::pal::mint());
                }
            });
        });
        // A narrow page scrolls up to the card just opened.
        if std::mem::take(&mut self.show_card) && size.narrow() {
            ui.scroll_to_rect(Rect::from_min_size(top, vec2(1.0, size.px(400.0))), Some(Align::TOP));
        }
    }

    fn waiting_list(&mut self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        let count = self.waiting.len().to_string();
        pieces::head(ui, size, "Waiting for you", |ui| drop(pieces::tag(ui, size, &count, kit::pal::amber())));
        let today = services::local_date();
        let posters = &mut self.posters;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for named in &self.waiting {
                let r = &named.request;
                let mut said = format!("{} asked, {}", r.by, files::date_words(&r.date, &today));
                if !r.seasons.is_empty() {
                    said = format!("{said} · {}", seasons(&r.seasons));
                }
                ui.push_id(r.id, |ui| {
                    mini_row(ui, size, posters.as_mut(), named, &said, |ui| {
                        // From the right: Approve is the outer one.
                        if Press::new("Approve").small().show(ui, size) {
                            *action = Some(Action::Decide(r.id, true));
                        }
                        if pieces::link("Decline").quiet().show(ui, size) {
                            *action = Some(Action::Decide(r.id, false));
                        }
                    });
                });
            }
        });
    }

    fn mine_list(&mut self, ui: &mut egui::Ui, size: Size, action: &mut Option<Action>) {
        pieces::label(ui, size, "Your requests");
        let owner = self.owner_name();
        let today = services::local_date();
        let posters = &mut self.posters;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for named in &self.mine {
                let r = &named.request;
                let date = files::date_words(&r.date, &today);
                let said = if r.seasons.is_empty() { date } else { format!("{} · {date}", capital(&seasons(&r.seasons))) };
                ui.push_id(r.id, |ui| {
                    mini_row(ui, size, posters.as_mut(), named, &said, |ui| {
                        let tag = |ui: &mut egui::Ui, say: &str, color| drop(pieces::tag(ui, size, say, color));
                        match r.stage {
                            Stage::Waiting => tag(ui, &format!("Waiting for {owner}"), kit::pal::amber()),
                            Stage::Approved => tag(ui, "Approved", kit::accent()),
                            Stage::Downloading { percent } => {
                                let wide = size.px(150.0);
                                ui.allocate_ui_with_layout(vec2(wide, size.px(44.0)), Layout::top_down(Align::Max), |ui| {
                                    ui.set_width(wide);
                                    let say = RichText::new(format!("Downloading {percent}%")).font(size.font(text, 17.0)).color(kit::accent());
                                    ui.add(egui::Label::new(say).extend());
                                    pieces::bar(ui, size, f32::from(percent) / 100.0, kit::accent());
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
                });
            }
        });
    }
}

/// The screen's two legs, the crowd watching and the lit ground they sit on.
fn under_the_screen(ui: &mut egui::Ui, size: Size, settings: &Settings, screen: f32) {
    let line = kit::look().line;
    let narrow = size.narrow();
    let (legs, _) = ui.allocate_exact_size(vec2(screen.min(size.px(632.0)) * 0.98, size.px(if narrow { 22.0 } else { 46.0 })), Sense::hover());
    for x in [legs.left() + size.px(2.5), legs.right() - size.px(2.5)] {
        ui.painter().vline(x, legs.y_range(), Stroke::new(size.px(5.0).max(2.0), line));
    }
    let (low, big, gap) = if narrow { (70.0, 104.0, 46.0) } else { (104.0, 150.0, 46.0) };
    let (crowd, _) = ui.allocate_exact_size(vec2(screen, size.px(big)), Sense::hover());
    let painter = ui.painter();
    let mine = buddy::has_buddy(settings).then(|| buddy::of(settings));
    let seats = [Some(Sticker::Spruce), Some(Sticker::DeckChair), None, Some(Sticker::Cocoa), Some(Sticker::CampfireA)];
    let wide = |seat: &Option<Sticker>| match seat {
        Some(what) => size.px(low) * what.size().x / what.size().y,
        None => size.px(big),
    };
    let gap = size.px(gap).min((screen - seats.iter().map(&wide).sum::<f32>()).max(0.0) / 4.0);
    let all: f32 = seats.iter().map(&wide).sum::<f32>() + 4.0 * gap;
    let mut x = crowd.center().x - all / 2.0;
    for seat in &seats {
        let w = wide(seat);
        match (seat, &mine) {
            (Some(what), _) => {
                let at = Rect::from_min_size(pos2(x, crowd.bottom() - size.px(low)), vec2(w, size.px(low)));
                sticker::paint_in(painter, at, *what, Default::default());
            }
            (None, Some(d)) => kit::buddy::paint_buddy(painter, d, pos2(x + w / 2.0, crowd.bottom()), w, Default::default()),
            (None, None) => {}
        }
        x += w + gap;
    }
    ui.add_space(size.px(4.0));
    let wide = ui.available_width().min(size.px(1000.0));
    ui.allocate_ui_with_layout(vec2(wide, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(wide);
        pieces::shelf(ui, size);
    });
}

#[cfg(test)]
mod tests {
    use std::sync::{atomic::AtomicBool, Arc};

    use banada_core::seerr::{Details, Left, Me, Quota, Request, Season};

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
        for (name, mut page) in [
            ("Movies & shows", signed_in()),
            ("Movies & shows, nothing found", none),
            ("Movies & shows, signed out", out),
            ("Movies & shows, over to Plex", waiting_for_plex),
        ] {
            crate::shell::sizes::fits(name, |ui| page.draw(ui, &settings, &mut None));
        }
    }
}
