//! The one thread that talks to Seerr, so the window never waits, and the one
//! that fetches posters. Every command ends with exactly one `Event::Done`.

use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::seerr::{
    self, Details, Error, Kind, List, Me, Quota, Request, Seerr, Session, Title,
};
use eframe::egui;

use crate::services::account;

/// The session, locked for this Windows user (as `signin.dat` is).
const FILE: &str = "seerr.dat";
/// Before a name or a poster that didn't come is asked for again.
const RETRY: Duration = Duration::from_secs(60);
/// How long the browser gets.
const PATIENCE: Duration = Duration::from_secs(5 * 60);

pub enum Command {
    /// Take up the saved session, if there is one.
    Start,
    SignIn {
        client_id: String,
        cancel: Arc<AtomicBool>,
    },
    SignOut,
    /// `list` and `view` number what the page is waiting for, so an answer
    /// that comes after the player moved on is dropped.
    Browse {
        list: u64,
        which: List,
    },
    Search {
        list: u64,
        query: String,
    },
    Open {
        view: u64,
        kind: Kind,
        id: u64,
    },
    Ask {
        view: u64,
        kind: Kind,
        id: u64,
        seasons: Vec<u32>,
    },
    Decide {
        request: u64,
        approve: bool,
    },
    Refresh,
}

/// A request, with the name of what was asked for once it is known.
pub struct Named {
    pub request: Request,
    pub name: Option<String>,
}

pub enum Event {
    /// `None`: signed out.
    Me(Option<Me>),
    /// Plex's page for this sign-in (to open it again).
    Page(String),
    Titles {
        list: u64,
        titles: Vec<Title>,
    },
    Details {
        view: u64,
        details: Box<Details>,
    },
    /// A name looked up after its request was listed.
    Name {
        kind: Kind,
        tmdb: u64,
        name: String,
    },
    Mine(Vec<Named>),
    Waiting(Vec<Named>),
    Quota(Quota),
    /// The request went in.
    Asked {
        view: u64,
    },
    Problem(String),
    Done,
}

/// Where the two services are.
#[derive(Clone)]
pub struct Sites {
    pub seerr: &'static str,
    pub plex: &'static str,
    pub pictures: &'static str,
}

pub struct Worker {
    commands: Sender<(Command, String)>,
    events: Receiver<Event>,
}

impl Worker {
    pub fn start(sites: Sites, folder: Option<PathBuf>, ctx: egui::Context) -> Worker {
        let (commands, inbox) = mpsc::channel::<(Command, String)>();
        let (tell, events) = mpsc::channel();
        thread::spawn(move || {
            let file = folder.map(|f| f.join(FILE));
            let mut state: Option<State> = Seerr::new(sites.seerr, file.as_deref().and_then(load))
                .ok()
                .map(|seerr| State {
                    seerr,
                    sites,
                    file,
                    names: HashMap::new(),
                    failed: HashMap::new(),
                    wanted: VecDeque::new(),
                    me: None,
                });
            let send = |event| {
                let _ = tell.send(event);
                ctx.request_repaint();
            };
            loop {
                // Names are looked up one at a time, and only while nothing
                // else is wanted: a slow one never holds up a press.
                let next = match &mut state {
                    Some(state) if !state.wanted.is_empty() => match inbox.try_recv() {
                        Ok(next) => next,
                        Err(TryRecvError::Empty) => {
                            state.look_up(&send);
                            continue;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    },
                    _ => match inbox.recv() {
                        Ok(next) => next,
                        Err(_) => break,
                    },
                };
                let (command, owner) = next;
                if let Some(state) = &mut state {
                    if let Err(e) = state.run(command, &send) {
                        if e == Error::SignedOut {
                            state.signed_out();
                            send(Event::Me(None));
                        }
                        send(Event::Problem(e.message(&owner)));
                    }
                }
                send(Event::Done);
            }
        });
        Worker { commands, events }
    }

    /// `owner`: his first name, for what went wrong.
    pub fn send(&self, command: Command, owner: &str) {
        let _ = self.commands.send((command, owner.to_owned()));
    }

    pub fn next(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }
}

struct State {
    seerr: Seerr,
    sites: Sites,
    file: Option<PathBuf>,
    /// Requests only say a number, so the names are looked up once.
    names: HashMap<(Kind, u64), String>,
    /// Ones that couldn't be looked up, and when, so they aren't tried on
    /// every refresh.
    failed: HashMap<(Kind, u64), Instant>,
    wanted: VecDeque<(Kind, u64)>,
    me: Option<Me>,
}

impl State {
    fn save(&self) {
        if let Some(file) = &self.file {
            store(file, self.seerr.session());
        }
    }

    fn signed_out(&mut self) {
        self.me = None;
        self.wanted.clear();
        self.save();
    }

    fn look_up(&mut self, send: &dyn Fn(Event)) {
        let Some((kind, tmdb)) = self.wanted.pop_front() else {
            return;
        };
        match self.seerr.details(kind, tmdb) {
            Ok(details) => {
                let name = details.title.name;
                self.names.insert((kind, tmdb), name.clone());
                send(Event::Name { kind, tmdb, name });
            }
            Err(e) => {
                self.failed.insert((kind, tmdb), Instant::now());
                if e == Error::SignedOut {
                    self.signed_out();
                    send(Event::Me(None));
                }
            }
        }
    }

    fn run(&mut self, command: Command, send: &dyn Fn(Event)) -> Result<(), Error> {
        match command {
            Command::Start => {
                if self.seerr.session().is_empty() {
                    send(Event::Me(None));
                    return Ok(());
                }
                let me = self.seerr.me()?;
                self.save();
                self.me = Some(me.clone());
                send(Event::Me(Some(me)));
                send(Event::Titles {
                    list: 0,
                    titles: self.seerr.list(List::Trending)?,
                });
                self.refresh(send)?;
            }
            Command::SignIn { client_id, cancel } => {
                let Some(me) = self.sign_in(&client_id, &cancel, send)? else {
                    send(Event::Me(None));
                    return Ok(());
                };
                self.save();
                self.me = Some(me.clone());
                send(Event::Me(Some(me)));
                send(Event::Titles {
                    list: 0,
                    titles: self.seerr.list(List::Trending)?,
                });
                self.refresh(send)?;
            }
            Command::SignOut => {
                self.seerr.sign_out();
                self.signed_out();
                send(Event::Me(None));
            }
            Command::Browse { list, which } => send(Event::Titles {
                list,
                titles: self.seerr.list(which)?,
            }),
            Command::Search { list, query } => send(Event::Titles {
                list,
                titles: self.seerr.search(&query)?,
            }),
            Command::Open { view, kind, id } => send(Event::Details {
                view,
                details: Box::new(self.seerr.details(kind, id)?),
            }),
            Command::Ask {
                view,
                kind,
                id,
                seasons,
            } => {
                self.seerr.request(kind, id, &seasons)?;
                send(Event::Asked { view });
                send(Event::Details {
                    view,
                    details: Box::new(self.seerr.details(kind, id)?),
                });
                self.refresh(send)?;
            }
            Command::Decide { request, approve } => {
                let decided = self.seerr.decide(request, approve);
                // Whatever happened, show where things stand now; what went
                // wrong with the answer itself is the thing to say.
                let refreshed = self.refresh(send);
                decided?;
                refreshed?;
            }
            Command::Refresh => self.refresh(send)?,
        }
        Ok(())
    }

    /// `None`: the player stopped it, or never came back.
    fn sign_in(
        &mut self,
        client_id: &str,
        cancel: &AtomicBool,
        send: &dyn Fn(Event),
    ) -> Result<Option<Me>, Error> {
        let pin = seerr::start_pin(self.sites.plex, client_id)?;
        let stopped = || cancel.load(Ordering::Relaxed);
        if stopped() {
            return Ok(None);
        }
        send(Event::Page(pin.page.clone()));
        if !account::open_browser(&pin.page) && !cfg!(feature = "ui-testing") {
            send(Event::Problem("Couldn't open your web browser.".into()));
            return Ok(None);
        }
        let until = Instant::now() + PATIENCE;
        let mut missed = 0;
        while Instant::now() < until {
            for _ in 0..20 {
                if stopped() {
                    return Ok(None);
                }
                thread::sleep(Duration::from_millis(100));
            }
            match pin.check() {
                Ok(Some(token)) => {
                    // Cancel may have been pressed while Plex was answering.
                    if stopped() {
                        return Ok(None);
                    }
                    let me = self.seerr.sign_in(token)?;
                    if stopped() {
                        self.seerr.sign_out();
                        return Ok(None);
                    }
                    return Ok(Some(me));
                }
                Ok(None) => missed = 0,
                // A blip while waiting is nothing; a run of them isn't.
                Err(e) => {
                    missed += 1;
                    if missed >= 5 {
                        return Err(e);
                    }
                }
            }
        }
        send(Event::Problem(
            "Nothing came back from Plex's page. Try once more.".into(),
        ));
        Ok(None)
    }

    fn refresh(&mut self, send: &dyn Fn(Event)) -> Result<(), Error> {
        let Some(me) = self.me.clone() else {
            return Ok(());
        };
        let mine = self.seerr.my_requests(me.id)?;
        let mine = self.named(mine);
        send(Event::Mine(mine));
        if me.manages() {
            let waiting = self.seerr.waiting()?;
            let waiting = self.named(waiting);
            send(Event::Waiting(waiting));
        }
        // Not every account may see it; that's no problem to tell.
        send(Event::Quota(self.seerr.quota(me.id).unwrap_or_default()));
        self.save();
        Ok(())
    }

    /// With the names already known; the others are queued for `look_up`.
    fn named(&mut self, requests: Vec<Request>) -> Vec<Named> {
        requests
            .into_iter()
            .map(|request| {
                let key = (request.kind, request.tmdb);
                let name = self.names.get(&key).cloned();
                let lately = self.failed.get(&key).is_some_and(|at| at.elapsed() < RETRY);
                if name.is_none() && !lately && !self.wanted.contains(&key) {
                    self.wanted.push_back(key);
                }
                Named { request, name }
            })
            .collect()
    }
}

fn load(file: &Path) -> Option<Session> {
    let locked = std::fs::read(file).ok()?;
    serde_json::from_slice(&account::unlock(&locked)?).ok()
}

/// Without Windows' encryption nothing is written: the sign-in then lasts
/// until Banada closes.
fn store(file: &Path, session: &Session) {
    if session.is_empty() {
        let _ = account::patiently(|| std::fs::remove_file(file));
        return;
    }
    let Some(locked) = serde_json::to_vec(session)
        .ok()
        .and_then(|plain| account::lock(&plain))
    else {
        return;
    };
    let tmp = file.with_extension("tmp");
    if account::patiently(|| std::fs::write(&tmp, &locked)).is_ok() {
        let _ = account::patiently(|| std::fs::rename(&tmp, file));
    }
}

// ------------------------------------------------------------- posters ---

/// Posters in memory. Cleared when there are too many to keep.
const KEPT: usize = 120;

enum Poster {
    Loading,
    Ready(egui::TextureHandle),
    Missing(Instant),
}

pub struct Posters {
    wanted: Sender<String>,
    got: Receiver<(String, Option<egui::ColorImage>)>,
    kept: HashMap<String, Poster>,
}

impl Posters {
    pub fn start(pictures: &'static str, ctx: egui::Context) -> Posters {
        let (wanted, inbox) = mpsc::channel::<String>();
        let (tell, got) = mpsc::channel();
        thread::spawn(move || {
            for path in inbox {
                let image = seerr::poster(pictures, &path)
                    .ok()
                    .and_then(|bytes| decode(&bytes));
                let _ = tell.send((path, image));
                ctx.request_repaint();
            }
        });
        Posters {
            wanted,
            got,
            kept: HashMap::new(),
        }
    }

    pub fn get(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        while let Ok((path, image)) = self.got.try_recv() {
            let poster = match image {
                Some(image) => Poster::Ready(ctx.load_texture(
                    format!("poster{path}"),
                    image,
                    egui::TextureOptions::LINEAR,
                )),
                None => Poster::Missing(Instant::now()),
            };
            self.kept.insert(path, poster);
        }
        if matches!(self.kept.get(path), Some(Poster::Missing(at)) if at.elapsed() >= RETRY) {
            self.kept.remove(path);
        }
        match self.kept.get(path) {
            Some(Poster::Ready(texture)) => Some(texture.clone()),
            Some(_) => None,
            None => {
                if self.kept.len() >= KEPT {
                    self.kept.retain(|_, p| matches!(p, Poster::Loading));
                }
                self.kept.insert(path.to_owned(), Poster::Loading);
                let _ = self.wanted.send(path.to_owned());
                None
            }
        }
    }
}

/// A JPEG or PNG of a sensible size, or nothing.
fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2000);
    limits.max_image_height = Some(3000);
    reader.limits(limits);
    let image = reader.decode().ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        image.as_raw(),
    ))
}
