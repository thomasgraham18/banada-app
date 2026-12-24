//! Movies & shows: ask the owner for something to watch, see how far it is,
//! and (for him) say yes or no. Banada's own screens over his Seerr
//! (`banada_core::seerr`); the player signs in there with Plex.

mod worker;

use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use banada_core::{
    catalog::Catalog,
    seerr::{self, Details, Kind, List, Me, Quota, Stage, Status, Title},
};
use banada_ui::{self as kit, space, text, text_medium, Tone};
use eframe::egui::{self, vec2, RichText};

use crate::features::{Card, Cx, Feature};
use worker::{Command, Event, Named, Posters, Sites, Worker};

/// The owner's request server. Only a debug build can be pointed elsewhere
/// (to a test server on this PC).
#[cfg(debug_assertions)]
pub const SEERR_URL: &str = match option_env!("BANADA_SEERR_URL") {
    Some(url) => url,
    None => "https://pr.thomasg.ca",
};
#[cfg(not(debug_assertions))]
pub const SEERR_URL: &str = "https://pr.thomasg.ca";
#[cfg(debug_assertions)]
pub const PLEX_URL: &str = match option_env!("BANADA_PLEX_URL") {
    Some(url) => url,
    None => seerr::PLEX_API,
};
#[cfg(not(debug_assertions))]
pub const PLEX_URL: &str = seerr::PLEX_API;
#[cfg(debug_assertions)]
pub const PICTURES_URL: &str = match option_env!("BANADA_PICTURES_URL") {
    Some(url) => url,
    None => seerr::PICTURES,
};
#[cfg(not(debug_assertions))]
pub const PICTURES_URL: &str = seerr::PICTURES;

/// How often the open page asks how the requests are doing.
const FRESH: Duration = Duration::from_secs(60);
const CARD_WIDTH: f32 = 144.0;
const POSTER: egui::Vec2 = vec2(144.0, 216.0);

enum Action {
    SignIn,
    CancelSignIn,
    SignOut,
    Search,
    Browse(List),
    Open(Kind, u64),
    Back,
    Ask,
    Decide(u64, bool),
    Show(String),
    Refresh,
    Retry,
}

pub struct Requests {
    worker: Option<Worker>,
    posters: Option<Posters>,
    owner: Option<String>,
    /// Unknown until the saved session was looked at.
    known: bool,
    me: Option<Me>,
    signing_in: Option<Arc<AtomicBool>>,
    /// Plex's page for the sign-in under way.
    page: Option<String>,
    query: String,
    /// `None`: what `titles` holds is a search.
    list: Option<List>,
    titles: Option<Vec<Title>>,
    open: Option<Box<Details>>,
    /// The number of the list and of the title page asked for last.
    list_no: u64,
    view_no: u64,
    picked: BTreeSet<u32>,
    mine: Vec<Named>,
    waiting: Vec<Named>,
    quota: Quota,
    problem: Option<String>,
    note: Option<String>,
    busy: usize,
    fresh: Instant,
}

impl Requests {
    pub fn new() -> Self {
        Requests {
            worker: None,
            posters: None,
            owner: None,
            known: false,
            me: None,
            signing_in: None,
            page: None,
            query: String::new(),
            list: Some(List::Trending),
            titles: None,
            open: None,
            list_no: 0,
            view_no: 0,
            picked: BTreeSet::new(),
            mine: Vec::new(),
            waiting: Vec::new(),
            quota: Quota::default(),
            problem: None,
            note: None,
            busy: 0,
            fresh: Instant::now(),
        }
    }

    fn owner(&self) -> &str {
        self.owner.as_deref().unwrap_or("the owner")
    }

    fn send(&mut self, command: Command) {
        if let Some(worker) = &self.worker {
            worker.send(command, self.owner.as_deref().unwrap_or("the owner"));
            self.busy += 1;
        }
    }

    /// The first time the page is shown: nothing is asked of anyone before.
    fn start(&mut self, ctx: &egui::Context) {
        if self.worker.is_some() {
            return;
        }
        let sites = Sites {
            seerr: SEERR_URL,
            plex: PLEX_URL,
            pictures: PICTURES_URL,
        };
        self.posters = Some(Posters::start(sites.pictures, ctx.clone()));
        self.worker = Some(Worker::start(
            sites,
            crate::services::dirs::data_dir().ok(),
            ctx.clone(),
        ));
        self.send(Command::Start);
    }

    fn signed_out(&mut self) {
        self.me = None;
        self.query.clear();
        self.list = Some(List::Trending);
        self.list_no = 0;
        self.view_no += 1;
        self.picked.clear();
        self.note = None;
        self.page = None;
        self.titles = None;
        self.open = None;
        self.mine.clear();
        self.waiting.clear();
        self.quota = Quota::default();
    }

    fn hear(&mut self, event: Event) {
        match event {
            Event::Me(me) => {
                self.known = true;
                self.signing_in = None;
                self.page = None;
                match me {
                    Some(me) => {
                        self.me = Some(me);
                        self.problem = None;
                    }
                    None => self.signed_out(),
                }
            }
            Event::Page(page) => self.page = Some(page),
            Event::Titles { list, titles } => {
                if list == self.list_no {
                    self.titles = Some(titles);
                }
            }
            Event::Name { kind, tmdb, name } => {
                for named in self.mine.iter_mut().chain(&mut self.waiting) {
                    if named.request.kind == kind && named.request.tmdb == tmdb {
                        named.name = Some(name.clone());
                    }
                }
            }
            Event::Details { view, details } => {
                if view != self.view_no {
                    return;
                }
                // The one already open keeps its ticks.
                let same = self.open.as_ref().is_some_and(|o| {
                    o.title.kind == details.title.kind && o.title.id == details.title.id
                });
                if !same {
                    self.picked = details
                        .seasons
                        .iter()
                        .filter(|s| s.can_request())
                        .map(|s| s.number)
                        .collect();
                    self.note = None;
                }
                self.picked.retain(|n| {
                    details
                        .seasons
                        .iter()
                        .any(|s| s.number == *n && s.can_request())
                });
                // The lists show where it stands now.
                if let Some(t) = self
                    .titles
                    .iter_mut()
                    .flatten()
                    .find(|t| t.kind == details.title.kind && t.id == details.title.id)
                {
                    t.status = details.title.status;
                }
                self.open = Some(details);
            }
            Event::Mine(mine) => self.mine = mine,
            Event::Waiting(waiting) => self.waiting = waiting,
            Event::Quota(quota) => self.quota = quota,
            Event::Asked { view } if view != self.view_no => {}
            Event::Asked { .. } => {
                self.note = Some(format!("Asked. It's with {} now.", self.owner()))
            }
            Event::Problem(problem) => {
                self.signing_in = None;
                self.problem = Some(problem);
                // Signed out or not, the page must not stay on "checking".
                self.known = true;
            }
            Event::Done => self.busy = self.busy.saturating_sub(1),
        }
    }

    fn perform(&mut self, cx: &mut Cx, action: Action) {
        if !matches!(action, Action::Refresh | Action::CancelSignIn) {
            self.problem = None;
        }
        match action {
            Action::SignIn => {
                // A random value for Plex alone (not the install id).
                if cx.settings.get().plex_client_id.len() < 32 {
                    let id = banada_core::identity::new_install_id();
                    cx.settings.update(|s| s.plex_client_id = id);
                }
                self.page = None;
                let cancel = Arc::new(AtomicBool::new(false));
                self.signing_in = Some(cancel.clone());
                self.send(Command::SignIn {
                    client_id: cx.settings.get().plex_client_id.clone(),
                    cancel,
                });
            }
            Action::CancelSignIn => {
                if let Some(cancel) = self.signing_in.take() {
                    cancel.store(true, Ordering::Relaxed);
                }
            }
            Action::SignOut => {
                self.send(Command::SignOut);
                self.signed_out();
            }
            Action::Search => {
                let query = self.query.trim().to_owned();
                self.open = None;
                self.titles = None;
                self.list_no += 1;
                let list = self.list_no;
                if query.is_empty() {
                    self.list = Some(List::Trending);
                    self.send(Command::Browse {
                        list,
                        which: List::Trending,
                    });
                } else {
                    self.list = None;
                    self.send(Command::Search { list, query });
                }
            }
            Action::Browse(which) => {
                self.list = Some(which);
                self.query.clear();
                self.titles = None;
                self.list_no += 1;
                self.send(Command::Browse {
                    list: self.list_no,
                    which,
                });
            }
            Action::Open(kind, id) => {
                self.open = None;
                self.note = None;
                self.view_no += 1;
                self.send(Command::Open {
                    view: self.view_no,
                    kind,
                    id,
                });
            }
            Action::Back => {
                self.open = None;
                self.note = None;
                self.view_no += 1;
            }
            Action::Ask => {
                if let Some(open) = &self.open {
                    let (kind, id) = (open.title.kind, open.title.id);
                    let seasons = self.picked.iter().copied().collect();
                    self.note = None;
                    self.send(Command::Ask {
                        view: self.view_no,
                        kind,
                        id,
                        seasons,
                    });
                }
            }
            Action::Decide(request, approve) => {
                self.waiting.retain(|n| n.request.id != request);
                self.send(Command::Decide { request, approve });
            }
            Action::Retry => self.send(Command::Start),
            Action::Show(url) => {
                crate::services::account::open_browser(&url);
            }
            Action::Refresh => {
                self.fresh = Instant::now();
                self.send(Command::Refresh);
            }
        }
    }
}

impl Feature for Requests {
    fn id(&self) -> &'static str {
        "requests"
    }

    fn title(&self) -> &str {
        "Movies & shows"
    }

    fn icon(&self) -> kit::Icon {
        kit::Icon::Play
    }

    fn news(&self) -> Option<String> {
        match self.waiting.len() {
            0 => None,
            1 => Some("1 movie or show request waits for you".into()),
            n => Some(format!("{n} movie and show requests wait for you")),
        }
    }

    fn card(&self) -> Card {
        Card {
            title: "Movies & shows".into(),
            status: match self.waiting.len() {
                0 => "Ask for something to watch.".into(),
                1 => "1 request waits for you.".into(),
                n => format!("{n} requests wait for you."),
            },
            badge: (!self.waiting.is_empty()).then(|| ("Waiting".to_owned(), Tone::Warn)),
            action: None,
        }
    }

    fn catalog_changed(&mut self, catalog: &Catalog, _cx: &mut Cx) {
        self.owner.clone_from(&catalog.owner);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        while let Some(event) = self.worker.as_ref().and_then(Worker::next) {
            self.hear(event);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        self.start(cx.egui);
        if self.me.is_some() && self.busy == 0 && self.fresh.elapsed() >= FRESH {
            self.perform(cx, Action::Refresh);
        }
        let mut action = None;
        kit::page_scroll(ui, |ui| self.draw(ui, &mut action));
        if let Some(action) = action {
            self.perform(cx, action);
        }
    }
}

// ----------------------------------------------------------------- Drawing ---

fn tag(ui: &mut egui::Ui, status: Status) -> bool {
    let (words, tone) = match status {
        Status::NotAsked => return false,
        Status::Waiting => ("Requested", Tone::Warn),
        Status::Coming => ("On the way", Tone::Accent),
        Status::Partly => ("Some seasons", Tone::Ok),
        Status::Available => ("On Plex", Tone::Ok),
        Status::Blocked => ("Not offered", Tone::Warn),
    };
    kit::badge(ui, words, tone);
    true
}

fn kind_line(title: &Title) -> String {
    let kind = match title.kind {
        Kind::Movie => "Movie",
        Kind::Show => "Show",
    };
    match title.year {
        Some(year) => format!("{kind} · {year}"),
        None => kind.to_owned(),
    }
}

/// The poster, or an outline with the name while there is none.
fn poster(
    ui: &mut egui::Ui,
    posters: Option<&mut Posters>,
    title: &Title,
    size: egui::Vec2,
    click: bool,
) -> egui::Response {
    let sense = if click {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if click {
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &title.name));
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let texture = posters
        .zip(title.poster.as_deref())
        .and_then(|(p, path)| p.get(ui.ctx(), path));
    match texture {
        Some(texture) => {
            let all = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter()
                .image(texture.id(), rect, all, egui::Color32::WHITE);
        }
        None => {
            let galley = ui.painter().layout(
                title.name.clone(),
                text(14.0),
                kit::pal::muted(),
                size.x - 2.0 * space::M,
            );
            ui.painter().galley(
                rect.center() - galley.size() / 2.0,
                galley,
                kit::pal::muted(),
            );
        }
    }
    let line = if click && (response.hovered() || response.has_focus()) {
        kit::accent()
    } else {
        kit::look().line
    };
    ui.painter().rect_stroke(
        rect,
        0,
        egui::Stroke::new(1.0, line),
        egui::StrokeKind::Outside,
    );
    if click && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

impl Requests {
    fn draw(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let subtitle = self
            .me
            .is_none()
            .then(|| "Ask for something to watch, and see when it lands on Plex.".to_owned());
        let name = self.me.as_ref().map(|m| m.display_name.clone());
        kit::page_header_with(
            ui,
            Some("PLEX REQUESTS"),
            "Movies & shows",
            subtitle.as_deref(),
            |ui| {
                if let Some(name) = &name {
                    if kit::link(ui, "Sign out", kit::accent(), true) {
                        *action = Some(Action::SignOut);
                    }
                    ui.label(
                        RichText::new(format!("Signed in as {name}")).color(kit::pal::muted()),
                    );
                }
            },
        );
        if let Some(problem) = &self.problem {
            ui.label(RichText::new(problem).color(kit::pal::amber()));
            // Signed out, or a saved sign-in that couldn't be checked.
            if self.me.is_none()
                && self.signing_in.is_none()
                && kit::link(ui, "Try again", kit::accent(), self.busy == 0)
            {
                *action = Some(Action::Retry);
            }
            ui.add_space(space::M);
        }
        if self.me.is_none() {
            self.draw_sign_in(ui, action);
        } else if self.open.is_some() {
            self.draw_title(ui, action);
        } else if ui.available_width() >= 1100.0
            && !(self.waiting.is_empty() && self.mine.is_empty())
        {
            kit::split_wide(ui, 1100.0, 0.66, |ui, side| {
                if side == kit::Side::Left {
                    self.draw_browse(ui, action);
                } else {
                    self.draw_waiting(ui, action);
                    self.draw_mine(ui, action);
                }
            });
        } else {
            self.draw_waiting(ui, action);
            self.draw_browse(ui, action);
            self.draw_mine(ui, action);
        }
        ui.add_space(space::XL);
        ui.label(
            RichText::new(
                "Pictures and details come from TMDB. Banada isn't endorsed or certified by TMDB.",
            )
            .font(text(12.0))
            .color(kit::pal::muted()),
        );
    }

    fn draw_sign_in(&self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        if !self.known {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Checking your sign-in…");
            });
            return;
        }
        let owner = self.owner().to_owned();
        kit::card(ui, |ui| {
            if self.signing_in.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Say yes on the Plex page in your browser, then come back here.");
                });
                ui.add_space(space::M);
                ui.horizontal(|ui| {
                    if kit::secondary_button(ui, "Cancel", true) {
                        *action = Some(Action::CancelSignIn);
                    }
                    if let Some(page) = &self.page {
                        if kit::link(ui, "Open the page again", kit::accent(), true) {
                            *action = Some(Action::Show(page.clone()));
                        }
                    }
                });
                return;
            }
            ui.label("Sign in with the Plex account you watch with. Your browser opens Plex's own page, so Banada never sees your password.");
            ui.add_space(space::M);
            if kit::primary_button(ui, "Sign in with Plex", self.busy == 0) {
                *action = Some(Action::SignIn);
            }
            ui.add_space(space::M);
            ui.label(
                RichText::new(format!("Your Plex sign-in is then kept by {owner}'s request server, the same as when you use its website."))
                    .color(kit::pal::muted()),
            );
        });
        ui.add_space(space::M);
        ui.label(
            RichText::new(format!(
                "Not on {owner}'s Plex yet? Ask {owner} to share it with you first."
            ))
            .color(kit::pal::muted()),
        );
    }

    fn draw_waiting(&self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        if self.waiting.is_empty() {
            return;
        }
        kit::section_label(ui, "WAITING FOR YOU");
        ui.add_space(space::S);
        for named in &self.waiting {
            let r = &named.request;
            kit::split_row(
                ui,
                |ui| {
                    ui.label(
                        RichText::new(named.name.as_deref().unwrap_or("…")).font(text_medium(15.0)),
                    );
                    let mut line = format!("{} asked, {}", r.by, r.date);
                    if !r.seasons.is_empty() {
                        line = format!("{line} · {}", seasons(&r.seasons));
                    }
                    ui.label(RichText::new(line).color(kit::pal::muted()));
                },
                |ui| {
                    // Right to left: Decline is the outer one.
                    if kit::link(ui, "Decline", kit::pal::muted(), true) {
                        *action = Some(Action::Decide(r.id, false));
                    }
                    ui.add_space(space::S);
                    if kit::small_button(ui, "Approve", true) {
                        *action = Some(Action::Decide(r.id, true));
                    }
                },
            );
            kit::divider(ui);
        }
        ui.add_space(space::L);
    }

    fn draw_browse(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        ui.horizontal(|ui| {
            let label = ui.label(RichText::new("Search").color(kit::pal::muted()));
            let width = (ui.available_width() - 140.0).max(160.0);
            let field = ui
                .add(
                    egui::TextEdit::singleline(&mut self.query)
                        .char_limit(100)
                        .desired_width(width)
                        .hint_text("A movie or show"),
                )
                .labelled_by(label.id);
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if kit::secondary_button(ui, "Find", true) || entered {
                *action = Some(Action::Search);
            }
        });
        ui.add_space(space::M);
        ui.horizontal(|ui| {
            if self.list.is_none() {
                kit::section_label(ui, "WHAT WAS FOUND");
                ui.add_space(space::M);
            }
            for (which, label) in [
                (List::Trending, "Popular now"),
                (List::Movies, "Movies"),
                (List::Shows, "Shows"),
            ] {
                let color = if self.list == Some(which) {
                    kit::accent()
                } else {
                    kit::pal::muted()
                };
                if kit::link(ui, label, color, true) {
                    *action = Some(Action::Browse(which));
                }
                ui.add_space(space::M);
            }
        });
        ui.add_space(space::S);
        match &self.titles {
            None if self.busy > 0 => {
                ui.spinner();
            }
            None => {}
            Some(titles) if titles.is_empty() => {
                ui.label(RichText::new("Nothing by that name.").color(kit::pal::muted()));
            }
            Some(titles) => {
                let posters = &mut self.posters;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(18.0, space::L);
                    for title in titles {
                        ui.allocate_ui_with_layout(
                            vec2(CARD_WIDTH, POSTER.y + 70.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(CARD_WIDTH);
                                ui.spacing_mut().item_spacing.y = 4.0;
                                if poster(ui, posters.as_mut(), title, POSTER, true).clicked() {
                                    *action = Some(Action::Open(title.kind, title.id));
                                }
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&title.name).font(text_medium(14.0)),
                                    )
                                    .truncate(),
                                );
                                ui.label(
                                    RichText::new(kind_line(title))
                                        .font(text(12.0))
                                        .color(kit::pal::muted()),
                                );
                                tag(ui, title.status);
                            },
                        );
                    }
                });
            }
        }
        ui.add_space(space::L);
    }

    fn draw_mine(&self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        if self.mine.is_empty() {
            return;
        }
        kit::section_label(ui, "YOUR REQUESTS");
        ui.add_space(space::S);
        let owner = self.owner();
        for named in &self.mine {
            let r = &named.request;
            kit::split_row(
                ui,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(named.name.as_deref().unwrap_or("…"))
                                .font(text_medium(15.0)),
                        );
                        if !r.seasons.is_empty() {
                            ui.label(RichText::new(seasons(&r.seasons)).color(kit::pal::muted()));
                        }
                        let (words, tone) = match r.stage {
                            Stage::Waiting => (format!("Waiting for {owner}"), Tone::Warn),
                            Stage::Approved => ("Approved".into(), Tone::Accent),
                            Stage::Downloading { percent } => {
                                (format!("Downloading {percent}%"), Tone::Accent)
                            }
                            Stage::Ready => ("Ready to watch".into(), Tone::Ok),
                            Stage::Declined => ("Declined".into(), Tone::Warn),
                            Stage::Failed => ("Didn't work".into(), Tone::Warn),
                        };
                        kit::badge(ui, &words, tone);
                    });
                },
                |ui| match &r.plex {
                    Some(url) if r.stage == Stage::Ready => {
                        if kit::link(ui, "Open in Plex", kit::accent(), true) {
                            *action = Some(Action::Show(url.clone()));
                        }
                    }
                    _ => {
                        ui.label(RichText::new(&r.date).color(kit::pal::muted()));
                    }
                },
            );
            kit::divider(ui);
        }
    }

    fn draw_title(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        if kit::link(ui, "← Back", kit::accent(), true) {
            *action = Some(Action::Back);
        }
        ui.add_space(space::M);
        let Some(open) = &self.open else { return };
        let title = &open.title;
        let quota = match title.kind {
            Kind::Movie => self.quota.movie,
            Kind::Show => self.quota.show,
        };
        let posters = &mut self.posters;
        let picked = &mut self.picked;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = space::XL;
            poster(ui, posters.as_mut(), title, POSTER, false);
            ui.vertical(|ui| {
                kit::section_label(ui, &kind_line(title).to_uppercase());
                ui.label(RichText::new(&title.name).font(text_medium(26.0)));
                ui.add_space(space::S);
                ui.label(RichText::new(&title.overview).color(kit::pal::text_body()));
                ui.add_space(space::M);
                tag(ui, title.status);
                if !open.seasons.is_empty() {
                    ui.add_space(space::S);
                    for season in &open.seasons {
                        ui.horizontal(|ui| {
                            let name = format!("Season {}", season.number);
                            if season.can_request() {
                                let mut on = picked.contains(&season.number);
                                if ui.checkbox(&mut on, name).changed() {
                                    if on {
                                        picked.insert(season.number);
                                    } else {
                                        picked.remove(&season.number);
                                    }
                                }
                                ui.label(
                                    RichText::new(kit::plural(season.episodes as usize, "episode"))
                                        .color(kit::pal::muted()),
                                );
                            } else {
                                ui.label(name);
                                tag(ui, season.status);
                            }
                        });
                    }
                }
                ui.add_space(space::M);
                let can = match title.kind {
                    Kind::Movie => title.status == Status::NotAsked,
                    Kind::Show => open.seasons.iter().any(|s| s.can_request()),
                };
                if can {
                    let ready = self.busy == 0 && (title.kind == Kind::Movie || !picked.is_empty());
                    if kit::primary_button(ui, "Request", ready) {
                        *action = Some(Action::Ask);
                    }
                    if let Some(left) = quota {
                        ui.label(
                            RichText::new(format!(
                                "{} of {} requests used in {} days.",
                                left.used, left.limit, left.days
                            ))
                            .color(kit::pal::muted()),
                        );
                    }
                }
                if let Some(url) = &title.plex {
                    if kit::link(ui, "Open in Plex", kit::accent(), true) {
                        *action = Some(Action::Show(url.clone()));
                    }
                }
                if let Some(note) = &self.note {
                    ui.label(RichText::new(note).color(kit::pal::mint()));
                }
            });
        });
    }
}

/// "season 2", "seasons 1, 3".
fn seasons(numbers: &[u32]) -> String {
    let list: Vec<String> = numbers.iter().map(u32::to_string).collect();
    let word = if numbers.len() == 1 {
        "season"
    } else {
        "seasons"
    };
    format!("{word} {}", list.join(", "))
}
