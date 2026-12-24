//! Today: the village (how things stand, each thing a way to its page), what
//! needs the owner, things to do, and telling everyone.

mod needs;
pub(crate) mod people;
mod popups;
mod tell;
mod village;

use std::time::{Duration, Instant};

use banada_admin::{discord, health, private};
use banada_ui::panes::{self, Btn, Cell, Page, Track::Fr, Tracks};
use eframe::egui;

use crate::{
    app::{App, Screen},
    pages::{bot::BotTab, friends::FriendsTab, release::ReleaseTab, Tab},
    server_page::{self, Change},
    usage_page,
};
use people::Person;

/// How often the friends and the files are read again while the page is open.
const READ_EVERY: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct TodayUi {
    pub(crate) people: Vec<Person>,
    read_at: Option<Instant>,
    pub(crate) facts: Facts,
    pop: Option<popups::Pop>,
    tell: tell::Tell,
}

/// What Today reads from files, at `READ_EVERY`.
#[derive(Default)]
pub(crate) struct Facts {
    /// What everyone has.
    pub(crate) public: Option<String>,
    /// What only the owner's PCs have on top of it.
    pub(crate) private: Option<String>,
    /// A Minecraft server on this world that another program runs.
    elsewhere: bool,
    discord: bool,
}

/// Something pressed, done after the page is drawn.
enum Press {
    Go(Screen, Tab),
    /// Open a friend's card, by one of their PCs.
    Friend(String),
    Pop(popups::Pop),
    Help(Box<crate::help::Do>),
    Approve(String),
    /// Approve these PCs (install ids).
    LetIn(Vec<String>),
    CopyInvite,
    CallOffRestart,
    Pretend,
}

const SITE: Press = Press::Go(Screen::Setup, Tab::Setup(crate::pages::setup::SetupTab::Site));

fn friends(tab: FriendsTab) -> Press {
    Press::Go(Screen::Friends, Tab::Friends(tab))
}

fn release() -> Press {
    Press::Go(Screen::Release, Tab::Release(ReleaseTab::Release))
}

fn server() -> Press {
    Press::Go(Screen::McServer, Tab::None)
}

fn music() -> Press {
    Press::Go(Screen::Bot, Tab::Bot(BotTab::Music))
}

fn read(app: &mut App) {
    usage_page::load(app);
    if app.site.is_none() {
        app.site = Some(server_page::SiteUi::load(app));
    }
    let people = people::read(app);
    let mut facts = Facts::default();
    if let Some(ws) = &app.ws {
        let site = ws.site();
        facts.public = health::latest_released(&site);
        facts.private = private::pending(&site).map(|v| v.to_string());
        facts.discord = discord::load(&ws.root).is_set_up();
    }
    let folder = app.config.mc.server.as_deref().filter(|_| !app.mcserver.alive());
    facts.elsewhere = folder.is_some_and(mccp_core::mcserver::running_elsewhere);
    app.today.people = people;
    app.today.facts = facts;
    app.today.read_at = Some(Instant::now());
}

/// Read the friends and the files again if they are old. The Release page
/// shows the same ones.
pub(crate) fn keep_read(app: &mut App) {
    if app.usage.is_none() || app.site.is_none() || app.today.read_at.is_none_or(|at| at.elapsed() >= READ_EVERY) {
        read(app);
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    keep_read(app);
    // Releases, help and publishing change while the page is open.
    ui.ctx().request_repaint_after(Duration::from_secs(5));
    let changes: Vec<Change> = server_page::changes(app);
    let mut presses = Vec::new();
    let mut check = false;
    let mut told = false;
    panes::page(ui, "today", |ui, p| {
        let k = p.k;
        let words = greeting(app);
        panes::bar(ui, p, |ui| panes::title(ui, p, &words), |ui| check = panes::lk(ui, k, "Check again").clicked());
        news(app, ui, p);
        village::draw(app, ui, p, &mut presses);
        let tracks = Tracks::new(&[Fr(1.15), Fr(1.1), Fr(0.9)]).wide(&[Fr(1.1), Fr(1.2), Fr(0.8), Fr(1.0)]);
        let wide = p.wide;
        let mut cells = vec![Cell::scroll(), Cell::scroll(), Cell::span()];
        if wide {
            cells = vec![Cell::scroll(); 4];
        }
        panes::grid(ui, p, "today", &tracks, &cells, |ui, column| match column {
            0 => needs::draw(app, ui, p, &changes, &mut presses),
            1 => do_something(app, ui, p, &mut presses),
            2 => {
                told |= tell::draw(app, ui, p);
                if !wide {
                    village::versions(app, ui, p, &mut presses);
                }
            }
            _ => village::versions(app, ui, p, &mut presses),
        });
    });
    popups::draw(app, ui.ctx(), &changes, &mut presses);
    crate::buddies::play_over(app, ui.ctx());
    if told {
        tell::send(app);
    }
    if check {
        app.health = None;
        app.usage = None;
        // The site's words and the packs ("only on your PC" is one of the
        // rows), unless words are typed and not sent: a new read loses them.
        if app.site.as_ref().is_none_or(|s| s.form == s.saved) {
            app.site = None;
            if app.busy.is_none() {
                app.reload();
            }
        }
    }
    for press in presses {
        act(app, ui.ctx(), press);
    }
}

fn act(app: &mut App, ctx: &egui::Context, press: Press) {
    match press {
        Press::Go(screen, tab) => app.go_to(screen, tab),
        Press::Friend(pc) => {
            app.go_to(Screen::Friends, Tab::Friends(FriendsTab::Everyone));
            app.usage_focus = Some(pc);
        }
        Press::Pop(pop) => app.today.pop = Some(pop),
        Press::Help(todo) => crate::help::perform(app, ctx, *todo),
        Press::Approve(id) => {
            if crate::accounts_card::apply(app, crate::accounts_card::Action::Approve(id)) {
                app.usage = None;
            }
        }
        Press::LetIn(pcs) => {
            for id in pcs {
                if !usage_page::approve(app, &id, true) {
                    break;
                }
            }
        }
        Press::CallOffRestart => {
            app.mcserver.panel.call_off_restart();
            app.toast.say("The restart is called off.", false);
        }
        Press::CopyInvite => {
            ctx.copy_text(server_page::invite_text());
            app.toast.say("Copied the invite. Paste it to a friend on Discord.", false);
        }
        Press::Pretend => crate::buddies::play_popup(app),
    }
}

fn greeting(app: &App) -> String {
    let part = match mccp_core::mcstats::local_time().0 {
        4..=11 => "Morning",
        12..=17 => "Afternoon",
        _ => "Evening",
    };
    let name = app.site.as_ref().and_then(|s| s.saved.owner.as_deref()).map(str::trim).filter(|n| !n.is_empty());
    name.map_or_else(|| part.to_owned(), |n| format!("{part}, {n}"))
}

/// What the app is doing, or just did: publishing from here says so here.
fn news(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    if let Some(busy) = &app.busy {
        let words = app.progress.clone().unwrap_or_else(|| format!("Busy {busy}\u{2026}"));
        panes::loading(ui, k, &words);
        panes::gap(ui, k, 10.0);
    } else if let Some((words, bad)) = app.status.clone() {
        if words.is_empty() {
            return;
        }
        let color = if bad { panes::ER } else { panes::MI };
        let done = panes::warn(ui, k, color, &words, |ui| panes::btn(ui, k, Btn::Line(color), "OK").clicked());
        if done {
            app.status = None;
        }
        panes::gap(ui, k, 14.0);
    }
}

fn test_words(app: &App) -> String {
    use crate::testing_run::{Outcome, ALL};
    let state = app.testing.runner.state();
    if state.running.is_some() {
        return "Running now".to_owned();
    }
    let failed = ALL.iter().filter(|c| state.done(**c).is_some_and(|d| matches!(d.outcome, Outcome::Failed(_)))).count();
    let passed = ALL.iter().filter(|c| state.done(**c).is_some_and(|d| d.outcome == Outcome::Passed)).count();
    match (failed, passed) {
        (0, 0) => "Five checks, not run yet".to_owned(),
        (0, n) => format!("{n} of {} checks passed", ALL.len()),
        (n, _) => format!("{n} of {} checks failed", ALL.len()),
    }
}

fn do_something(app: &mut App, ui: &mut egui::Ui, p: Page, presses: &mut Vec<Press>) {
    use banada_ui::sticker::Sticker;
    let k = p.k;
    let tests = test_words(app);
    let on = app.mcserver.panel.online().len();
    let restart = match () {
        _ if app.mcserver.panel.restart_due().is_some() => "A restart is coming".to_owned(),
        _ if app.config.mc.server.is_none() => "Not set up".to_owned(),
        _ if !app.mcserver.alive() => "The server is stopped".to_owned(),
        _ if on == 0 => "Nobody is on".to_owned(),
        _ if on == 1 => "1 player gets a warning".to_owned(),
        _ => format!("{on} players get a warning"),
    };
    let tiles = [
        panes::Do { picture: Sticker::Shell, title: "Give a gift", line: "Shells, treats, hats", color: panes::CY },
        panes::Do { picture: Sticker::Hut, title: "Play as a new friend", line: "See what they see first", color: panes::VI },
        panes::Do { picture: Sticker::SnowLantern, title: "Test Banada", line: &tests, color: panes::CY },
        panes::Do { picture: Sticker::Mailbox, title: "Copy the invite", line: "Paste it in Discord", color: panes::CY },
        panes::Do { picture: Sticker::SnowFort, title: "Restart Minecraft", line: &restart, color: panes::AM },
        panes::Do { picture: Sticker::Bandstand, title: "What\u{2019}s playing", line: "The bot, in Discord", color: panes::CY },
    ];
    panes::sec(ui, k, "Do something", "", |ui| match panes::doing(ui, k, &tiles) {
        Some(0) => presses.push(Press::Go(Screen::Buddies, Tab::None)),
        Some(1) => presses.push(Press::Pretend),
        Some(2) => presses.push(Press::Go(Screen::Release, Tab::Release(ReleaseTab::Testing))),
        Some(3) => presses.push(Press::CopyInvite),
        // A stopped server is started, not restarted: that is on its page.
        Some(4) if app.mcserver.panel.state() == Some(mccp_core::mcprocess::State::Running) => {
            presses.push(Press::Pop(popups::Pop::Restart { delay: 1, backup: true }));
        }
        Some(4) => presses.push(server()),
        Some(5) => presses.push(music()),
        _ => {}
    });
}
