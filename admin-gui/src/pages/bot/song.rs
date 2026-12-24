//! Bot > Music: add a song as the owner, through the same route the app's
//! "Play in voice" uses. The bot plays it in the voice channel he is in, and
//! only searches: it never opens a link.

use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use banada_admin::discord::{self, BotLink};
use banada_core::voice::{VoiceAnswer, VoicePlay, VoiceResult};
use banada_ui::panes::{self, Btn, K};
use eframe::egui;

use crate::app::App;

#[derive(Default)]
pub struct Song {
    typed: String,
    /// The link to the bot, and when it was read.
    link: Option<(Instant, BotLink)>,
    /// Which account, with more than one signed in on the owner's PCs.
    account: Option<String>,
    asking: Option<mpsc::Receiver<Result<VoiceAnswer, String>>>,
    /// The last answer; true when the song was taken.
    said: Option<(bool, String)>,
}

/// The Discord accounts signed in on the owner's PCs, as (id, name), the one
/// on this PC first.
fn mine(app: &App) -> Vec<(String, String)> {
    let this = app.owner.this_pc();
    let pcs = app.owner.owner().and_then(Result::ok).map(|o| &o.pcs);
    let is_mine = |pc: &String| this == Some(pc.as_str()) || pcs.is_some_and(|p| p.contains(pc));
    let mut all: Vec<_> = app.accounts.all.accounts.iter().filter(|(_, a)| !a.blocked && a.devices.iter().any(is_mine)).collect();
    all.sort_by_key(|(_, a)| !a.devices.iter().any(|d| this == Some(d.as_str())));
    all.into_iter().map(|(id, a)| (id.clone(), a.name().to_owned())).collect()
}

fn answer(result: VoiceResult) -> (bool, &'static str) {
    match result {
        VoiceResult::Playing => (true, "Banada Bot is playing it in your channel."),
        VoiceResult::Queued => (true, "Added to Banada Bot\u{2019}s queue."),
        VoiceResult::NotInVoice => (false, "Join a Discord voice channel first."),
        VoiceResult::Busy => (false, "Banada Bot is busy in another channel."),
        VoiceResult::NoAccess => (false, "Banada Bot isn\u{2019}t allowed in your channel."),
    }
}

fn is_link(words: &str) -> bool {
    words.contains("://") || words.trim_start().starts_with("www.")
}

fn follow(app: &mut App, ctx: &egui::Context) {
    // What the owner's account is known from.
    if app.usage.is_none() {
        app.owner.forget();
        crate::usage_page::load(app);
    }
    if let Some((root, site)) = app.ws.as_ref().map(|ws| (ws.root.clone(), ws.site())) {
        crate::owner_card::load(app, &root, &site);
        let song = &mut app.bot.song;
        if song.link.as_ref().is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(2)) {
            song.link = Some((Instant::now(), discord::load(&root)));
        }
    }
    let song = &mut app.bot.song;
    let Some(rx) = &song.asking else { return };
    let got = match rx.try_recv() {
        Ok(got) => got,
        Err(mpsc::TryRecvError::Empty) => return ctx.request_repaint_after(Duration::from_millis(100)),
        Err(mpsc::TryRecvError::Disconnected) => Err("Couldn\u{2019}t ask the Discord bot.".to_owned()),
    };
    song.asking = None;
    song.said = Some(match got {
        Ok(a) => {
            let (taken, words) = answer(a.result);
            if taken {
                song.typed.clear();
            }
            (taken, words.to_owned())
        }
        Err(why) => (false, why),
    });
}

pub(super) fn draw(app: &mut App, ui: &mut egui::Ui, k: K) {
    follow(app, ui.ctx());
    let accounts = mine(app);
    let unreadable = app.accounts.error.clone();
    let song = &mut app.bot.song;
    panes::sec(ui, k, "Add a song", "", |ui| {
        let Some(link) = song.link.as_ref().map(|l| l.1.clone()).filter(BotLink::is_set_up) else {
            panes::fade(ui, k, "The bot isn\u{2019}t linked to Banada yet. Add its address and link token on the Posts tab.");
            return;
        };
        if let Some(why) = unreadable {
            panes::say(ui, k, 14.0, panes::ER, &format!("Can\u{2019}t tell which Discord account is yours: {why}"));
            return;
        }
        let Some(first) = accounts.first() else {
            panes::fade(ui, k, "Banada Admin doesn\u{2019}t know your Discord account yet. Sign in with Discord in Banada on one of your own PCs.");
            return;
        };
        let mut who = accounts.iter().position(|a| Some(&a.0) == song.account.as_ref()).unwrap_or(0);
        if accounts.len() > 1 {
            let names: Vec<&str> = accounts.iter().map(|a| a.1.as_str()).collect();
            if let Some(i) = panes::pick(ui, k, "Play as", &names, who) {
                who = i;
                song.account = accounts.get(i).map(|a| a.0.clone());
            }
        }
        let id = accounts.get(who).unwrap_or(first).0.clone();
        let field = panes::field(ui, k, "", &mut song.typed, "Name of a song");
        let link_typed = is_link(&song.typed);
        if link_typed {
            panes::say(ui, k, 14.0, panes::AM, "The bot can only search, not open links. Type the song\u{2019}s name.");
        }
        let ready = !song.typed.trim().is_empty() && !link_typed && song.asking.is_none();
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut pressed = false;
        panes::bt(ui, k, |ui| {
            let look = if ready { Btn::Line(panes::CY) } else { Btn::Off };
            pressed = panes::btn(ui, k, look, "Add to the queue").clicked();
        });
        if ready && (pressed || entered) {
            let play = VoicePlay { title: song.typed.trim().to_owned(), ..VoicePlay::default() };
            let (tx, rx) = mpsc::channel();
            song.asking = Some(rx);
            song.said = None;
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let _ = tx.send(link.play(&id, &play));
                ctx.request_repaint();
            });
        }
        if song.asking.is_some() {
            panes::loading(ui, k, "Asking the bot\u{2026}");
        } else if let Some((taken, words)) = song.said.as_ref().filter(|_| !link_typed) {
            panes::say(ui, k, 14.0, if *taken { panes::MI } else { panes::AM }, words);
        } else {
            panes::fade(ui, k, "Plays in the voice channel you are in.");
        }
    });
}
