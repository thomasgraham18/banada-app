//! Movies & shows: ask the owner for something to watch, see how far it is,
//! and (for him) say yes or no. Banada's own screens over his Seerr
//! (`banada_core::seerr`); the player signs in there with Plex.

mod grid;
mod parts;
mod view;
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
    seerr::{self, Details, List, Me, Quota, Title},
};
use banada_ui::{self as kit, Tone};
use eframe::egui;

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

enum Action {
    SignIn,
    CancelSignIn,
    SignOut,
    Search,
    Browse(List),
    Open(Title),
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
    /// The title pressed, while its details are on their way.
    opening: Option<Title>,
    /// The card was just opened: a narrow page scrolls up to it.
    show_card: bool,
    /// What the list on screen was searched for.
    searched: String,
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
            opening: None,
            show_card: false,
            searched: String::new(),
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
        let sites = Sites { seerr: SEERR_URL, plex: PLEX_URL, pictures: PICTURES_URL };
        self.posters = Some(Posters::start(sites.pictures, ctx.clone()));
        self.worker = Some(Worker::start(sites, crate::services::dirs::data_dir().ok(), ctx.clone()));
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
        self.opening = None;
        self.searched.clear();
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
            Event::Name { kind, tmdb, name, poster } => {
                for named in self.mine.iter_mut().chain(&mut self.waiting) {
                    if named.request.kind == kind && named.request.tmdb == tmdb {
                        named.name = Some(name.clone());
                        named.poster.clone_from(&poster);
                    }
                }
            }
            Event::Details { view, details } => {
                if view != self.view_no {
                    return;
                }
                // The one already open keeps its ticks.
                let same = self.open.as_ref().is_some_and(|o| o.title.kind == details.title.kind && o.title.id == details.title.id);
                if !same {
                    self.picked = details.seasons.iter().filter(|s| s.can_request()).map(|s| s.number).collect();
                    self.note = None;
                }
                self.picked.retain(|n| details.seasons.iter().any(|s| s.number == *n && s.can_request()));
                // The lists show where it stands now.
                if let Some(t) = self.titles.iter_mut().flatten().find(|t| t.kind == details.title.kind && t.id == details.title.id) {
                    t.status = details.title.status;
                }
                self.open = Some(details);
                self.opening = None;
            }
            Event::Mine(mine) => self.mine = mine,
            Event::Waiting(waiting) => self.waiting = waiting,
            Event::Quota(quota) => self.quota = quota,
            Event::Asked { view } if view != self.view_no => {}
            Event::Asked { .. } => self.note = Some(format!("Asked. It's with {} now.", self.owner())),
            Event::Problem(problem) => {
                self.signing_in = None;
                self.opening = None;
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
                self.send(Command::SignIn { client_id: cx.settings.get().plex_client_id.clone(), cancel });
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
                self.searched.clone_from(&query);
                self.titles = None;
                self.list_no += 1;
                let list = self.list_no;
                if query.is_empty() {
                    self.list = Some(List::Trending);
                    self.send(Command::Browse { list, which: List::Trending });
                } else {
                    self.list = None;
                    self.send(Command::Search { list, query });
                }
            }
            Action::Browse(which) => {
                self.list = Some(which);
                self.query.clear();
                self.searched.clear();
                self.titles = None;
                self.list_no += 1;
                self.send(Command::Browse { list: self.list_no, which });
            }
            Action::Open(title) => {
                let (kind, id) = (title.kind, title.id);
                self.open = None;
                self.opening = Some(title);
                self.show_card = true;
                self.note = None;
                self.view_no += 1;
                self.send(Command::Open { view: self.view_no, kind, id });
            }
            Action::Back => {
                self.open = None;
                self.opening = None;
                self.note = None;
                self.view_no += 1;
            }
            Action::Ask => {
                if let Some(open) = &self.open {
                    let (kind, id) = (open.title.kind, open.title.id);
                    let seasons = self.picked.iter().copied().collect();
                    self.note = None;
                    self.send(Command::Ask { view: self.view_no, kind, id, seasons });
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
        self.draw(ui, cx.settings.get(), &mut action);
        if let Some(action) = action {
            self.perform(cx, action);
        }
    }
}
