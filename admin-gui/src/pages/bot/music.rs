//! Bot > Music: what's playing and waiting, how it plays, and the bot itself.

use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Cta, Page, Row, Track::*, Tracks, CY, MI, MUT, TX, VI},
    sticker::Sticker,
};
use eframe::egui::{self, Rect};
use serde_json::{json, Value};

use super::{choose, song};
use crate::{
    app::App,
    bot_page::{text, Tag},
};

/// One press for the bot: (the action, what goes with it).
type Act = Option<(&'static str, Value)>;

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    let playing: Vec<Value> = app
        .bot
        .status
        .as_ref()
        .and_then(|s| s["guilds"].as_array())
        .map(|list| list.iter().filter(|g| g["queue"].is_object()).cloned().collect())
        .unwrap_or_default();
    // With music on several servers, one is shown at a time.
    let shown = playing.iter().find(|g| text(&g["id"]) == app.bot.overview.music).or_else(|| playing.first()).cloned();
    let id = shown.as_ref().map(|g| text(&g["id"])).unwrap_or_default();
    let idle = !app.bot.busy(&Tag::Music);
    let mut act: Act = None;
    let tracks = Tracks::new(&[Fr(1.0), Fix(470.0), Fr(1.0)]).wide(&[Fr(1.0), Fix(580.0), Fr(1.2)]);
    panes::grid(ui, p, "bot-music-cols", &tracks, &[Cell::scroll(), Cell::full(), Cell::span()], |ui, column| match column {
        0 => {
            if playing.len() > 1 {
                let choices: Vec<_> = playing.iter().map(|g| (text(&g["id"]), text(&g["name"]))).collect();
                let mut now = id.clone();
                if choose(ui, k, "Server", &mut now, &choices) {
                    app.bot.overview.music = now;
                }
                panes::gap(ui, k, 14.0);
            }
            song::draw(app, ui, k);
            panes::gap(ui, k, 18.0);
            up_next(ui, k, shown.as_ref(), idle, &mut act);
        }
        1 => card(ui, p, shown.as_ref(), idle, &mut act),
        _ => plays(app, ui, k, shown.as_ref(), idle, &mut act),
    });
    if let Some((action, body)) = act {
        let egui = ui.ctx().clone();
        app.bot.ask(&egui, Tag::Music, "POST", format!("/api/music/{id}/{action}"), Some(body));
    }
}

fn up_next(ui: &mut egui::Ui, k: panes::K, guild: Option<&Value>, idle: bool, act: &mut Act) {
    let songs = guild.and_then(|g| g["queue"]["upcoming"].as_array()).cloned().unwrap_or_default();
    let title = if songs.is_empty() { "Up next".to_owned() } else { format!("Up next, {}", songs.len()) };
    panes::sec(ui, k, &title, "", |ui| {
        if songs.is_empty() {
            panes::fade(ui, k, "Nothing waiting.");
        }
        for (i, song) in songs.iter().enumerate() {
            let name = text(&song["name"]);
            let who = text(&song["user"]);
            let time = text(&song["duration"]);
            let sub = if who.is_empty() { time } else { format!("Asked for by {who} \u{b7} {time}") };
            let n = (i + 1).to_string();
            ui.push_id(i, |ui| {
                Row::new(&name).sub(&sub).number(&n, MUT, 14.0).show_with(ui, k, |ui| {
                    if panes::btn(ui, k, if idle { Btn::Quiet } else { Btn::Off }, "Remove").clicked() {
                        *act = Some(("remove", json!({ "index": i + 1 })));
                    }
                });
            });
        }
    });
}

/// "1:02:03" or "4:02" as seconds.
fn seconds(words: &str) -> Option<u32> {
    words.split(':').try_fold(0u32, |all, part| all.checked_mul(60)?.checked_add(part.trim().parse().ok()?))
}

fn card(ui: &mut egui::Ui, p: Page, guild: Option<&Value>, idle: bool, act: &mut Act) {
    let k = p.k;
    let Some(g) = guild else {
        Card::new("All quiet", VI).centred().art(Art::Sticker(Sticker::Bandstand)).show(ui, p, |ui| {
            panes::says(ui, k, "Nothing playing.", "Start a song in Discord and it shows here.");
        });
        return;
    };
    let q = &g["queue"];
    let song = text(&q["current"]["name"]);
    let who = text(&q["current"]["user"]);
    let mut line = format!("{} \u{b7} in {}", text(&g["name"]), text(&q["voiceChannel"]));
    if !who.is_empty() {
        line = format!("Asked for by {who} \u{b7} {line}");
    }
    let disc = |ui: &mut egui::Ui, rect: Rect| panes::disc(ui, k, rect, VI, Sticker::IglooAwake, "The record playing");
    let paused = q["paused"] == true;
    let (at, of) = (text(&q["currentTime"]), text(&q["current"]["duration"]));
    let part = match (seconds(&at), seconds(&of)) {
        (Some(a), Some(b)) if b > 0 => a as f32 / b as f32,
        _ => 0.0,
    };
    Card::new(&song, VI).centred().title_size(50.0).sub(&line).art(Art::Paint(&disc)).show(ui, p, |ui| {
        panes::trk(ui, k, part, VI);
        ui.horizontal(|ui| {
            panes::value(ui, k, &at, TX);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| panes::value(ui, k, &of, TX));
        });
        panes::gap(ui, k, 14.0);
        let id = ui.scope_id().with("play-row");
        // Centred by the width it had last frame.
        let was: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
        let used = ui
            .horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = k.v(10.0, 8.0);
                // Not before the width is known: the buttons would wrap.
                if was > 0.0 {
                    ui.add_space(((ui.available_width() - was) / 2.0).max(0.0));
                }
                let start = ui.cursor().left();
                let look = if idle { Btn::Quiet } else { Btn::Off };
                if panes::btn_big(ui, k, look, "Back").clicked() {
                    *act = Some(("previous", json!({})));
                }
                if panes::cta(ui, k, Cta::Small, if paused { "Play" } else { "Pause" }, idle).clicked() {
                    *act = Some(("toggle", json!({})));
                }
                if panes::btn_big(ui, k, look, "Skip").clicked() {
                    *act = Some(("skip", json!({})));
                }
                if panes::btn_big(ui, k, look, "Stop").clicked() {
                    *act = Some(("stop", json!({})));
                }
                ui.cursor().left() - start - k.l(10.0)
            })
            .inner;
        if (used - was).abs() > 0.5 && used > 0.0 {
            ui.data_mut(|d| d.insert_temp(id, used));
            ui.ctx().request_discard("the player's buttons found their width");
        }
    });
}

fn plays(app: &mut App, ui: &mut egui::Ui, k: panes::K, guild: Option<&Value>, idle: bool, act: &mut Act) {
    panes::sec(ui, k, "How it plays", "", |ui| {
        let Some(g) = guild else {
            panes::fade(ui, k, "These show while a song plays.");
            return;
        };
        let (id, q) = (text(&g["id"]), &g["queue"]);
        let mut volume = match &app.bot.overview.volume {
            Some((g, v)) if *g == id => *v,
            _ => q["volume"].as_f64().unwrap_or(100.0),
        };
        let slider = panes::slide(ui, k, "Loudness", &mut volume, 0.0..=200.0, 5.0, "%");
        if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
            *act = Some(("volume", json!({ "volume": volume })));
            app.bot.overview.volume = None;
        } else if slider.dragged() {
            app.bot.overview.volume = Some((id.clone(), volume));
        }
        Row::new("Shuffle the list").show_with(ui, k, |ui| {
            if panes::btn(ui, k, if idle { Btn::Quiet } else { Btn::Off }, "Shuffle").clicked() {
                *act = Some(("shuffle", json!({})));
            }
        });
        let mut auto = q["autoplay"] == true;
        if panes::sw(ui, k, &mut auto, "Keep going when the list runs out", "Picks songs that fit").clicked() && idle {
            *act = Some(("autoplay", json!({})));
        }
        let modes = ["off", "song", "queue"];
        let now = modes.iter().position(|m| q["repeatMode"] == *m).unwrap_or(0);
        Row::new("Play again").show_with(ui, k, |ui| {
            if let Some(i) = panes::seg(ui, k, &["Off", "This song", "The list"], now) {
                if idle {
                    *act = Some(("loop", json!({ "mode": modes[i] })));
                }
            }
        });
    });
    let status = app.bot.status.clone().unwrap_or_default();
    let servers = status["guilds"].as_array().map_or(0, Vec::len);
    let name = format!("Answers in {} ms", text(&status["ping"]));
    let sub = format!("Using {} MB of memory \u{b7} {}", text(&status["memoryMb"]), banada_ui::plural(servers, "server"));
    panes::sec(ui, k, "The bot itself", "", |ui| {
        let mut pressed = false;
        Row::new(&name).sub(&sub).dot(if status["ready"] == true { MI } else { CY }).show_with(ui, k, |ui| {
            pressed = panes::btn(ui, k, Btn::Quiet, "Disconnect").clicked();
        });
        if app.bot.sure("forget-panel", pressed, "Disconnect the bot?", "The password is removed from this PC. You would paste the panel link again.", "Disconnect") {
            app.bot.disconnect();
        }
    });
}
