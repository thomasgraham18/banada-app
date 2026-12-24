//! "Tell everyone": one message, to Banada's Home, the Discord updates channel
//! and the Minecraft server's chat, and an honest word on where it arrived.

use banada_ui::tip::Tip as _;
use banada_admin::{discord, site_settings::SiteSettings, AdminError};
use banada_ui::panes::{self, Btn, Field, Page};
use eframe::egui;

use crate::{app::App, server_page};

/// The longest message the site keeps (and the bot posts).
const LIMIT: usize = banada_admin::site_settings::MAX_TEXT;
/// The room left is said once it is this little.
const NEARLY: usize = 100;

/// The message itself is the site's (`app.site.form.message`): what friends
/// have on their Home.
pub struct Tell {
    banada: bool,
    discord: bool,
    minecraft: bool,
    /// Where the last one got to.
    said: Option<String>,
}

impl Default for Tell {
    fn default() -> Self {
        Tell { banada: true, discord: false, minecraft: false, said: None }
    }
}

fn words(text: &Option<String>) -> &str {
    text.as_deref().unwrap_or_default().trim()
}

/// True when "Send it" was pressed.
pub(super) fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) -> bool {
    let k = p.k;
    let busy = app.busy.is_some();
    let server_on = app.mcserver.panel.state() == Some(mccp_core::mcprocess::State::Running);
    let linked = app.today.facts.discord;
    let mut send = false;
    panes::sec(ui, k, "Tell everyone", "", |ui| {
        let Some(site) = app.site.as_mut() else {
            panes::fade(ui, k, "Open a workspace first.");
            return;
        };
        let edited = words(&site.form.message) != words(&site.saved.message);
        let unsent = site.unpublished();
        let tell = &mut app.today.tell;
        let mut message = site.form.message.clone().unwrap_or_default();
        let field = Field { label: "What it says", hint: "Leave it empty for no message", rows: 3, limit: LIMIT, disabled: busy, ..Field::default() };
        if panes::input(ui, k, &mut message, field).changed() {
            tell.said = None;
        }
        let left = LIMIT.saturating_sub(message.chars().count());
        if left <= NEARLY {
            panes::fade(ui, k, &format!("{} left", banada_ui::plural(left, "character")));
        }
        site.form.message = Some(message);
        let mut note = String::new();
        panes::bt(ui, k, |ui| {
            if panes::toggle(ui, k, tell.banada, "In Banada") {
                tell.banada = !tell.banada;
            }
            if !linked {
                panes::btn(ui, k, Btn::Off, "In Discord").tip("The bot isn\u{2019}t linked: Bot > Discord.");
            } else if panes::toggle(ui, k, tell.discord, "In Discord") {
                tell.discord = !tell.discord;
            }
            if !server_on {
                panes::btn(ui, k, Btn::Off, "In Minecraft").tip("The Minecraft server isn\u{2019}t running.");
            } else if panes::toggle(ui, k, tell.minecraft, "In Minecraft") {
                tell.minecraft = !tell.minecraft;
            }
            // Beside the places when there is room, else on the next line, with
            // what became of the message after it.
            let empty = words(&site.form.message).is_empty();
            // Banada alone can be emptied: that takes the message away.
            let elsewhere = (tell.discord && linked) || (tell.minecraft && server_on);
            let ready = !busy && ((tell.banada && (edited || unsent)) || (elsewhere && !empty));
            let pressed = panes::btn_big(ui, k, if ready { Btn::Line(panes::CY) } else { Btn::Off }, "Send it");
            send = pressed.clicked() && ready;
            note = match () {
                _ if elsewhere && empty => "Discord and Minecraft need words.".to_owned(),
                // Before "not sent": the words may stay unsaved after they went
                // to Discord or Minecraft alone. Typing clears it.
                _ if tell.said.is_some() => tell.said.clone().unwrap_or_default(),
                _ if edited => "Not sent yet".to_owned(),
                _ if unsent => "Saved, but friends don\u{2019}t have it yet.".to_owned(),
                _ if empty => "No message".to_owned(),
                _ => "Friends have this".to_owned(),
            };
            let wide = ui.painter().layout_no_wrap(note.clone(), k.font(banada_ui::text_medium, 14.0), panes::MUT).size().x + k.l(2.0);
            if wide <= ui.available_size_before_wrap().x {
                let room = egui::vec2(wide, pressed.rect.height());
                ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), |ui| panes::say(ui, k, 14.0, panes::MUT, &note));
                note.clear();
            }
        });
        if tell.discord && linked {
            panes::fade(ui, k, "In your updates channel, without a ping.");
        }
        if !note.is_empty() {
            panes::fade(ui, k, &note);
        }
    });
    send
}

/// "Banada and Discord".
fn and(all: &[&str]) -> String {
    match all {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [all @ .., last] => format!("{} and {last}", all.join(", ")),
    }
}

/// What was reached and what wasn't, in one line.
fn report(reached: &[&str], failed: &[String]) -> String {
    let mut line = if reached.is_empty() { "It reached nowhere.".to_owned() } else { format!("Reached {}.", and(reached)) };
    for why in failed {
        line.push(' ');
        line.push_str(why);
    }
    line
}

pub(super) fn send(app: &mut App) {
    let (Some(site), Some(ws)) = (app.site.as_mut(), &app.ws) else { return };
    let message = words(&site.form.message).to_owned();
    let tell = &app.today.tell;
    let server_on = app.mcserver.panel.state() == Some(mccp_core::mcprocess::State::Running);
    let banada = tell.banada && (words(&site.form.message) != words(&site.saved.message) || site.unpublished());
    let to_discord = tell.discord && app.today.facts.discord && !message.is_empty();
    let to_minecraft = tell.minecraft && server_on && !message.is_empty();

    let mut reached: Vec<&'static str> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    // Saved first, so that what is sent is what is on disk. What is half typed
    // elsewhere (the owner's name) stays unsaved.
    let mut publish = false;
    if banada {
        let next = SiteSettings { message: site.form.message.clone(), ..site.saved.clone() };
        match next.save(&ws.mock()) {
            Ok(()) => {
                site.saved = next.cleaned();
                publish = true;
            }
            Err(e) => failed.push(format!("Banada: couldn\u{2019}t save it ({e}).")),
        }
    }
    if to_minecraft {
        match app.mcserver.panel.say(&message) {
            Ok(()) => reached.push("Minecraft"),
            Err(why) => failed.push(format!("Minecraft: {why}")),
        }
    }
    if !publish && !to_discord {
        let line = report(&reached, &failed);
        app.status = Some((line.clone(), !failed.is_empty()));
        app.today.tell.said = Some(line);
        return;
    }
    app.today.tell.said = None;
    app.job("telling everyone", move |ctx| {
        let mut reached = reached;
        let mut failed = failed;
        if publish {
            match server_page::publish_list(ctx) {
                Ok(()) => reached.insert(0, "Banada"),
                Err(e) => failed.push(format!("Banada: {e}.")),
            }
        }
        if to_discord {
            match discord::load(&ctx.ws.root).night(&message, None) {
                Ok(_) => reached.push("Discord"),
                Err(why) => failed.push(format!("Discord: {why}.")),
            }
        }
        if publish {
            ctx.reload()?;
        }
        let line = report(&reached, &failed);
        if failed.is_empty() {
            Ok(line)
        } else {
            Err(AdminError::Invalid(line))
        }
    });
}
