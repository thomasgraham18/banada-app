//! "<friend> wants help": a bar under the title bar on every page, with
//! Connect, which opens the owner's RustDesk on the friend's PC with the
//! one-time password filled in. The requests are small files the site server
//! writes (`banada_admin::help`). The Inbox shows the same friends as cards.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use banada_admin::{
    accounts::{same_names, Accounts},
    help::{self, Request},
    usage,
};
use banada_core::remote_help;
use banada_ui::{self as kit, panes};
use eframe::egui::{self, RichText, UserAttentionType, ViewportCommand};

use crate::app::App;

/// How often to look for new requests.
const LOOK_EVERY: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct HelpDesk {
    looked: Option<Instant>,
    /// The request, who it is, and what their sign-in says about the name.
    waiting: Vec<(Request, String, SignedIn)>,
    /// Sessions already announced by flashing the taskbar.
    announced: BTreeSet<String>,
    /// Passwords of sessions connected to, by session: only here, never on
    /// disk again, so "Connect again" works until this window closes.
    passwords: BTreeMap<String, String>,
    /// The session being connected to, and how that went.
    connecting: Option<(String, mpsc::Receiver<Result<(), String>>)>,
    error: Option<(String, String)>,
}

fn folder(app: &App) -> Option<PathBuf> {
    app.ws.as_ref().map(|ws| usage::dir_for_site(&ws.site()))
}

/// Every frame, also while the window is minimized: look for requests, and
/// flash the taskbar for a new one.
pub fn tick(app: &mut App, ctx: &egui::Context) {
    ctx.request_repaint_after(LOOK_EVERY);
    let Some(dir) = folder(app) else { return };
    let desk = &mut app.help;
    if let Some((session, rx)) = &desk.connecting {
        match rx.try_recv() {
            Ok(result) => {
                if let Err(why) = result {
                    crate::log::error(format!("couldn't connect to help a friend: {why}"));
                    desk.error = Some((session.clone(), why));
                }
                desk.connecting = None;
                desk.looked = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => desk.connecting = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
    if desk.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
        return;
    }
    desk.looked = Some(Instant::now());
    let requests = help::waiting(&dir);
    let current = |session: &String| requests.iter().any(|r| r.session == *session);
    desk.passwords.retain(|s, _| current(s));
    desk.announced.retain(|s| current(s));
    if requests.is_empty() {
        desk.waiting.clear();
        return;
    }
    let labels = help::names(&dir);
    let accounts = Accounts::read(&dir).unwrap_or_default();
    for request in &requests {
        if request.password.is_some() && desk.announced.insert(request.session.clone()) {
            crate::log::info(format!("{} wants help", help::name(&labels, request)));
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(UserAttentionType::Informational));
        }
    }
    let alike = same_names(&dir, &accounts, &usage::load_labels(&dir));
    let named = |r: Request| {
        let signed = signed_in_as(&accounts, &alike, &r.id);
        let name = format!("{}{}", help::name(&labels, &r), signed.discord);
        (r, name, signed)
    };
    desk.waiting = requests.into_iter().map(named).collect();
}

/// What to say beside the name of whoever is signed in on a PC.
#[derive(Clone, Default)]
pub struct SignedIn {
    /// " (@username)", to put after the name.
    pub discord: String,
    /// The owner never named them: the name is their own choice, from Discord.
    pub unnamed: bool,
    /// And it looks like someone else's (`accounts::same_names`, in `alike`).
    pub same_name: bool,
}

pub fn signed_in_as(accounts: &Accounts, alike: &BTreeSet<String>, install_id: &str) -> SignedIn {
    let Some(id) = accounts.of_device(install_id) else { return SignedIn::default() };
    let account = &accounts.accounts[id];
    let discord = if account.username.is_empty() { String::new() } else { format!(" (@{})", account.username) };
    SignedIn { discord, unnamed: account.label.is_none(), same_name: alike.contains(id) }
}

/// The notes under or beside a name.
pub fn name_notes(ui: &mut egui::Ui, signed: &SignedIn) {
    if signed.unnamed {
        ui.label(RichText::new("not named by you").size(12.0).color(kit::pal::muted()));
    }
    if signed.same_name {
        kit::badge(ui, SAME_NAME, kit::Tone::Warn);
    }
}

pub const SAME_NAME: &str = "same name as another friend";

fn ago(asked: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(asked, |d| d.as_secs());
    match now.saturating_sub(asked) / 60 {
        0 => "just now".into(),
        minutes => format!("{} ago", kit::plural(minutes as usize, "minute")),
    }
}

/// What was pressed for a friend who is asking.
pub enum Do {
    Connect(Request, String),
    Remove(Request),
}

/// One friend asking, as a page's own row shows it.
pub struct Asking {
    /// The PC that asks.
    pub pc: String,
    pub name: String,
    pub words: String,
    /// Connecting didn't work.
    pub bad: bool,
    /// The button's words, what it does, and whether it can be pressed now.
    pub connect: Option<(&'static str, Do, bool)>,
    pub remove: (&'static str, Do, bool),
}

impl HelpDesk {
    /// Who is asking, in the words the banner uses.
    pub fn asking(&self) -> Vec<Asking> {
        self.waiting
            .iter()
            .map(|(request, name, signed)| {
                let asked = Asked::of(self, request);
                let mut words = asked.words(request, name);
                if signed.unnamed {
                    words.push_str(" (not named by you)");
                }
                if signed.same_name {
                    words = format!("{words} ({SAME_NAME})");
                }
                let free = self.connecting.is_none();
                let connect = asked.password.map(|p| (asked.connect_label(), Do::Connect(request.clone(), p.clone()), free));
                let remove = (asked.remove_label(), Do::Remove(request.clone()), !asked.connecting);
                Asking { pc: request.id.clone(), name: name.clone(), words, bad: asked.error.is_some(), connect, remove }
            })
            .collect()
    }

    /// How many friends are asking, or being helped, right now.
    pub fn len(&self) -> usize {
        self.waiting.len()
    }
}

/// The bar, one line per friend. Nothing while nobody asks, and on the
/// Inbox, which has the same friends at the top.
pub fn banner(app: &mut App, ui: &mut egui::Ui) {
    let on_inbox = app.screen == crate::app::Screen::Friends && app.friends_tab == crate::pages::friends::FriendsTab::Inbox;
    // Today has a row for each of them, in "Needs you".
    if app.help.waiting.is_empty() || on_inbox || app.screen == crate::app::Screen::Today {
        return;
    }
    let desk = &app.help;
    let mut todo = None;
    let k = panes::window_scale(ui.ctx());
    crate::pages::strip(ui, "admin-help", |ui| {
        for (request, name, signed) in &desk.waiting {
            let asked = Asked::of(desk, request);
            let mut words = asked.words(request, name);
            if signed.unnamed {
                words.push_str(" (not named by you)");
            }
            if signed.same_name {
                words = format!("{words} ({SAME_NAME})");
            }
            let color = if asked.error.is_some() { panes::ER } else { panes::AM };
            panes::warn(ui, k, color, &words, |ui| {
                let button = |ui: &mut egui::Ui, on: bool, words: &str| {
                    ui.add_enabled_ui(on, |ui| panes::btn(ui, k, panes::Btn::Line(color), words).clicked()).inner
                };
                if asked.password.is_some() && button(ui, desk.connecting.is_none(), asked.connect_label()) {
                    todo = asked.password.map(|p| Do::Connect(request.clone(), p.clone()));
                }
                if button(ui, !asked.connecting, asked.remove_label()) {
                    todo = Some(Do::Remove(request.clone()));
                }
            });
        }
    });
    if let Some(todo) = todo {
        perform(app, ui.ctx(), todo);
    }
}

/// The same friends as cards, with what their PC looks like (`about`).
pub fn cards(desk: &HelpDesk, ui: &mut egui::Ui, about: impl Fn(&mut egui::Ui, &Request)) -> Option<Do> {
    let mut todo = None;
    for (request, name, signed) in &desk.waiting {
        kit::card(ui, |ui| {
            row(ui, desk, request, name, signed, &mut todo);
            about(ui, request);
        });
        ui.add_space(12.0);
    }
    todo
}

/// Where one friend's request stands: the banner and the Inbox's cards say the
/// same.
struct Asked<'a> {
    connecting: bool,
    error: Option<&'a String>,
    new: bool,
    password: Option<&'a String>,
}

impl<'a> Asked<'a> {
    fn of(desk: &'a HelpDesk, request: &'a Request) -> Self {
        Asked {
            connecting: desk.connecting.as_ref().is_some_and(|(s, _)| *s == request.session),
            error: desk.error.as_ref().filter(|(s, _)| *s == request.session).map(|(_, why)| why),
            new: request.password.is_some(),
            password: request.password.as_ref().or_else(|| desk.passwords.get(&request.session)),
        }
    }

    fn words(&self, request: &Request, name: &str) -> String {
        match (self.error, self.new) {
            (Some(why), _) => format!("That didn't work for {name}: {why}"),
            _ if self.connecting => format!("Connecting to {name}…"),
            (None, true) => format!("{name} wants help (asked {}).", ago(request.t)),
            (None, false) => format!("Helping {name}. Close the RustDesk window when you're done."),
        }
    }

    fn connect_label(&self) -> &'static str {
        if self.new { "Connect" } else { "Connect again" }
    }

    fn remove_label(&self) -> &'static str {
        if self.new { "Dismiss" } else { "End" }
    }
}

/// One friend: what they want or how it goes, and the buttons.
fn row(ui: &mut egui::Ui, desk: &HelpDesk, request: &Request, name: &str, signed: &SignedIn, todo: &mut Option<Do>) {
    let asked = Asked::of(desk, request);
    let Asked { connecting, error, password, .. } = asked;
    let (_, (remove, connect)) = kit::split_row(
        ui,
        |ui| {
            // Level with the middle of the small buttons.
            ui.add_space(5.0);
            let words = asked.words(request, name);
            ui.label(RichText::new(words).color(if error.is_some() { kit::pal::error() } else { kit::pal::text() }));
            name_notes(ui, signed);
        },
        |ui| {
            // Right to left: the first button added is the rightmost.
            let remove = kit::small_button(ui, asked.remove_label(), !connecting);
            let label = asked.connect_label();
            let connect = password.is_some() && kit::small_button(ui, label, desk.connecting.is_none());
            (remove, connect)
        },
    );
    if remove {
        *todo = Some(Do::Remove(request.clone()));
    }
    if let (true, Some(password)) = (connect, password) {
        *todo = Some(Do::Connect(request.clone(), password.clone()));
    }
}

/// Do what was pressed.
pub fn perform(app: &mut App, ctx: &egui::Context, todo: Do) {
    let Some(dir) = folder(app) else { return };
    match todo {
        Do::Remove(request) => {
            // Their app hears it at its next "still here" and closes RustDesk.
            if let Err(e) = help::dismiss(&dir, &request) {
                app.help.error = Some((request.session.clone(), e.to_string()));
            }
            app.help.looked = None;
            ctx.request_repaint();
        }
        Do::Connect(request, password) => {
            let desk = &mut app.help;
            desk.error = None;
            desk.passwords.insert(request.session.clone(), password.clone());
            let (tx, rx) = mpsc::channel();
            desk.connecting = Some((request.session.clone(), rx));
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(connect(&dir, &request, &password));
                ctx.request_repaint();
            });
        }
    }
}

/// Open RustDesk on the friend's PC (on a background thread: it may have to
/// be downloaded first), then blank the stored password.
fn connect(dir: &Path, request: &Request, password: &str) -> Result<(), String> {
    let exe = match installed() {
        Some(exe) => exe,
        None => {
            let folder = crate::config::dir().ok_or("Windows didn't say where to keep files")?.join("remote-help");
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            remote_help::ensure(&folder, &Default::default(), &mut |_| ()).map_err(|e| e.user_message())?
        }
    };
    Command::new(&exe)
        .args(connect_args(request, password))
        // It prints its arguments, password included.
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("RustDesk didn't start ({e})"))?;
    // It has the password now; this PC's disk doesn't need it any more.
    help::take(dir, request).map_err(|e| format!("the used password couldn't be cleared ({e})"))
}

/// The server checked both when the request came in (`HelpPost::is_valid`):
/// digits, and letters and digits, so neither can pass for an option.
fn connect_args(request: &Request, password: &str) -> [String; 4] {
    ["--connect".into(), remote_help::connect_target(&request.remote_id), "--password".into(), password.into()]
}

/// The owner's own RustDesk, if it is installed.
fn installed() -> Option<PathBuf> {
    let exe = PathBuf::from(std::env::var_os("ProgramFiles")?).join("RustDesk").join("rustdesk.exe");
    exe.is_file().then_some(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connects_to_the_friends_pc_with_the_password() {
        let request = Request::new("a".repeat(32), "s".into(), "123456789".into(), None, 1);
        assert_eq!(connect_args(&request, "Pass"), ["--connect", "123456789", "--password", "Pass"]);
    }
}
