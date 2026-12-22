//! Bot > Overview: what's playing, where Banada's posts go, and the link the
//! site server uses (the card that used to be on Health).

use banada_admin::botpanel;
use banada_ui::{self as kit, Side};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};

use super::{channel_choices, pick, role_choices, text, BotUi, Tag};
use crate::{app::App, config, theme::*};

#[derive(Default)]
pub struct State {
    /// The updates channel and ping role, as the bot has them.
    saved: Option<(String, String)>,
    channel: String,
    role: String,
    /// The volume being dragged, per server.
    volume: Option<(String, f32)>,
}

pub(super) fn answered(bot: &mut BotUi, tag: Tag, answer: Value) {
    let saved = (text(&answer["channelId"]), text(&answer["roleId"]));
    let o = &mut bot.overview;
    o.channel = saved.0.clone();
    o.role = saved.1.clone();
    o.saved = Some(saved);
    if tag == Tag::SetUpdates {
        bot.said = Some((true, "Saved. Banada posts there from now on.".into()));
    }
}

pub(super) fn draw(app: &mut App, ui: &mut egui::Ui) {
    #[derive(Clone, Copy)]
    enum Card {
        Music,
        Posts,
        Discord,
        Footer,
    }
    let cards = [(Card::Music, Side::Left), (Card::Posts, Side::Right), (Card::Discord, Side::Left), (Card::Footer, Side::Right)];
    kit::board(ui, 0.5, &cards, |ui, card| match card {
        Card::Music => music(&mut app.bot, ui),
        Card::Posts => posts(&mut app.bot, ui),
        Card::Discord => crate::discord_card::draw(app, ui),
        Card::Footer => footer(&mut app.bot, ui),
    });
}

fn music(bot: &mut BotUi, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    let guilds = bot.status.as_ref().and_then(|s| s["guilds"].as_array()).cloned().unwrap_or_default();
    let idle = !bot.busy(&Tag::Music);
    let mut act: Option<(String, &str, Value)> = None;
    kit::card(ui, |ui| {
        ui.label(RichText::new("Music").font(bold(16.0)).color(kit::pal::text()));
        let playing: Vec<_> = guilds.iter().filter(|g| g["queue"].is_object()).collect();
        if playing.is_empty() {
            ui.label(RichText::new("Nothing playing.").color(kit::pal::muted()));
        }
        for g in playing {
            let (id, q) = (text(&g["id"]), &g["queue"]);
            let paused = q["paused"] == true;
            ui.add_space(6.0);
            ui.label(RichText::new(format!("{} · {}", text(&g["name"]), text(&q["voiceChannel"]))).color(kit::pal::muted()));
            ui.label(RichText::new(text(&q["current"]["name"])).font(bold(17.0)).color(kit::pal::text()));
            let who = text(&q["current"]["user"]);
            let time = format!("{} / {}", text(&q["currentTime"]), text(&q["current"]["duration"]));
            let line = if who.is_empty() { time } else { format!("Asked for by {who} · {time}") };
            ui.label(RichText::new(line).color(kit::pal::muted()));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let mut button = |ui: &mut egui::Ui, label: &str, action: &'static str| {
                    if kit::small_button(ui, label, idle) {
                        act = Some((id.clone(), action, json!({})));
                    }
                };
                button(ui, "Previous", "previous");
                button(ui, if paused { "Play" } else { "Pause" }, "toggle");
                button(ui, "Skip", "skip");
                button(ui, "Stop", "stop");
                button(ui, "Shuffle", "shuffle");
                button(ui, &format!("Loop: {}", text(&q["repeatMode"])), "loop");
                button(ui, if q["autoplay"] == true { "Autoplay: on" } else { "Autoplay: off" }, "autoplay");
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Volume").color(kit::pal::muted()));
                let mut volume = match &bot.overview.volume {
                    Some((g, v)) if *g == id => *v,
                    _ => q["volume"].as_f64().unwrap_or(100.0) as f32,
                };
                let slider = ui.add(egui::Slider::new(&mut volume, 0.0..=200.0).step_by(5.0).suffix(" %"));
                if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                    act = Some((id.clone(), "volume", json!({ "volume": volume })));
                    bot.overview.volume = None;
                } else if slider.dragged() {
                    bot.overview.volume = Some((id.clone(), volume));
                }
            });
            let upcoming = q["upcoming"].as_array().cloned().unwrap_or_default();
            if !upcoming.is_empty() {
                ui.add_space(6.0);
                kit::section_label(ui, "Up next");
                for (i, song) in upcoming.iter().enumerate() {
                    kit::split_row(
                        ui,
                        |ui| ui.label(RichText::new(text(&song["name"])).color(kit::pal::text_body())),
                        |ui| {
                            if kit::small_button(ui, "Remove", idle) {
                                act = Some((id.clone(), "remove", json!({ "index": i + 1 })));
                            }
                            ui.label(RichText::new(text(&song["duration"])).color(kit::pal::muted()));
                        },
                    );
                    kit::divider(ui);
                }
            }
        }
    });
    if let Some((g, action, body)) = act {
        bot.ask(&egui, Tag::Music, "POST", format!("/api/music/{g}/{action}"), Some(body));
    }
}

fn posts(bot: &mut BotUi, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    if bot.overview.saved.is_none() {
        bot.want(&egui, Tag::Updates, "/api/updates".into());
    }
    bot.want_refs(&egui);
    let mut save = false;
    kit::card(ui, |ui| {
        ui.label(RichText::new("Where Banada posts").font(bold(16.0)).color(kit::pal::text()));
        if bot.overview.saved.is_none() {
            let words = if bot.calls.failed.contains(&Tag::Updates) {
                "Update and restart the bot to pick the channel here. Until then, use /banada-updates in Discord."
            } else {
                "Asking the bot…"
            };
            ui.label(RichText::new(words).color(kit::pal::muted()));
            return;
        }
        // The channel can be on any server: its server's members are the
        // ones Banada's sign-in counts.
        let guilds = bot.guilds();
        if guilds.len() > 1 {
            field_label(ui, "Server");
            let choices: Vec<_> = guilds.iter().map(|g| (g.id.clone(), g.name.clone())).collect();
            if pick(ui, "bot-post-server", &mut bot.guild, &choices, 260.0) {
                bot.calls.failed.clear();
            }
        }
        let refs = bot.refs.get(&bot.guild);
        let mut channels = vec![(String::new(), "Off: post nothing".to_owned())];
        channels.extend(channel_choices(refs, "text"));
        let mut roles = vec![(String::new(), "Nobody".to_owned())];
        roles.extend(role_choices(refs));
        field_label(ui, "Updates channel");
        pick(ui, "bot-post-channel", &mut bot.overview.channel, &channels, 260.0);
        ui.add_space(6.0);
        field_label(ui, "Ping role");
        pick(ui, "bot-post-role", &mut bot.overview.role, &roles, 260.0);
        ui.add_space(8.0);
        let changed = bot.overview.saved.as_ref() != Some(&(bot.overview.channel.clone(), bot.overview.role.clone()));
        save = primary_button(ui, "Save channel", changed && !bot.busy(&Tag::SetUpdates));
        ui.label(
            RichText::new("Friends who are in this channel's server, with the role you picked on Setup, get in without asking.")
                .color(kit::pal::muted()),
        );
    });
    if save {
        let o = &bot.overview;
        let body = json!({ "channelId": o.channel, "roleId": if o.channel.is_empty() { "" } else { o.role.as_str() } });
        bot.ask(&egui, Tag::SetUpdates, "PUT", "/api/updates".into(), Some(body));
    }
}

fn footer(bot: &mut BotUi, ui: &mut egui::Ui) {
    let Some(panel) = bot.panel.clone() else { return };
    let status = bot.status.clone().unwrap_or_default();
    let mut forget = false;
    kit::card(ui, |ui| {
        kit::split_row(
            ui,
            |ui| {
                let servers = status["guilds"].as_array().map_or(0, Vec::len);
                ui.label(
                    RichText::new(format!(
                        "Ping {} ms · Memory {} MB · {}",
                        text(&status["ping"]),
                        text(&status["memoryMb"]),
                        plural(servers, "server")
                    ))
                    .color(kit::pal::text_body()),
                );
            },
            |ui| {
                forget = bot.sure(ui, "forget-panel", "Disconnect", true);
                if kit::link(ui, "Open the web panel", ACCENT, true) {
                    // Without the password: it must not reach a command line.
                    // The browser remembers it from the bot's own link.
                    let _ = std::process::Command::new("explorer.exe").arg(panel.web_url()).spawn();
                }
            },
        );
    });
    if forget {
        match config::dir().map(|d| botpanel::forget(&d)) {
            Some(Err(e)) => bot.said = Some((false, format!("Couldn't forget the password: {e}"))),
            _ => {
                bot.reset();
                bot.panel = None;
                bot.said = Some((true, "Disconnected. The password is gone from this PC's settings.".into()));
            }
        }
    }
}
