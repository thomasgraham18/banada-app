//! While the server runs: how hard it works (memory and CPU every 2 seconds,
//! a TPS check), and the daily restart (warns players 5 and 1 minutes
//! before, optionally backs up first).

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use mccp_core::{
    mcplayers,
    mcprocess::{format_duration, State},
    mcstats::{self, Sample},
};
use banada_ui::{self as kit, neon};
use eframe::egui::{self, RichText, Sense};

use super::{backups, Do, McServerUi};
use crate::{theme::*, Settings};

const SAMPLE_EVERY: Duration = Duration::from_secs(2);
const HISTORY: usize = 150;

#[derive(Default)]
pub(super) struct LiveUi {
    /// The java process being watched.
    java_pid: Option<u32>,
    last: Option<(Instant, Sample)>,
    /// (CPU %, memory bytes), oldest first.
    history: VecDeque<(f32, u64)>,
    /// Console lines after this one answer the TPS check.
    tps_since: Option<u64>,
    /// When the next scheduled restart is due.
    next_restart: Option<Instant>,
    warned_5: bool,
    warned_1: bool,
    /// The scheduled restart is waiting for its backup to finish.
    pub(super) restart_after_backup: bool,
    /// The schedule setting being typed.
    schedule_text: Option<String>,
}

impl LiveUi {
    /// A new process: start the watching over.
    pub(super) fn reset(&mut self) {
        *self = LiveUi { schedule_text: self.schedule_text.take(), ..LiveUi::default() };
    }
}

/// Each frame while the server runs.
pub(super) fn tick(page: &mut McServerUi, s: &mut Settings) {
    let at = mcstats::parse_clock(&s.restart_at);
    let backup_first = s.restart_backup;
    let Some(p) = &page.process else { return };
    let state = p.state();
    if !state.is_alive() {
        return;
    }
    let live = &mut page.live;

    // Memory and CPU.
    let due = live.last.as_ref().is_none_or(|(t, _)| t.elapsed() >= SAMPLE_EVERY);
    if due {
        let pid = *live.java_pid.get_or_insert_with(|| mcstats::java_pid(p.pid()));
        match mcstats::sample(pid) {
            Some(now) => {
                if let Some((t, before)) = &live.last {
                    let cpu = mcstats::cpu_percent(before, &now, t.elapsed());
                    live.history.push_back((cpu, now.memory));
                    while live.history.len() > HISTORY {
                        live.history.pop_front();
                    }
                }
                live.last = Some((Instant::now(), now));
            }
            None => {
                // A script's java may only just have started: look again next time.
                live.java_pid = None;
                live.last = Some((Instant::now(), Sample { memory: 0, cpu_time: Duration::ZERO }));
            }
        }
    }

    // The daily restart (not while the app is changing the mods).
    if page.hold.is_some() {
        page.live.next_restart = None;
        return;
    }
    let live = &mut page.live;
    let Some(at) = at else {
        live.next_restart = None;
        return;
    };
    if state != State::Running {
        return;
    }
    let next = *live.next_restart.get_or_insert_with(|| Instant::now() + mcstats::until(mcstats::local_time(), at));
    let left = next.saturating_duration_since(Instant::now());
    if left <= Duration::from_secs(300) && !live.warned_5 && left > Duration::from_secs(60) {
        live.warned_5 = true;
        let _ = p.send(&mcplayers::say("The server restarts in 5 minutes."));
    }
    if left <= Duration::from_secs(60) && !live.warned_1 {
        live.warned_1 = true;
        let _ = p.send(&mcplayers::say("The server restarts in 1 minute."));
    }
    if !left.is_zero() {
        return;
    }
    live.next_restart = None;
    live.warned_5 = false;
    live.warned_1 = false;
    p.note("Scheduled restart.");
    crate::log::info("scheduled restart of the Minecraft server");
    let _ = p.send(&mcplayers::say("Restarting now. Back in a minute!"));
    if page.backups.busy() {
        // Never stop the server under a zip: restart when it's done.
        page.live.restart_after_backup = true;
    } else if backup_first {
        page.live.restart_after_backup = true;
        backups::start(page, s, true);
        if !page.backups.busy() {
            // The backup couldn't start: restart anyway.
            page.live.restart_after_backup = false;
            super::perform(page, s, Do::Restart);
        }
    } else {
        super::perform(page, s, Do::Restart);
    }
}

/// The Performance card on Overview.
pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi, s: &mut Settings) -> Option<Do> {
    let mut todo = None;
    let alive = page.alive();
    let loader = super::loader_of(page);
    ui.scope(|ui| {
        let running = page.state() == Some(State::Running);
        let tps = neon::heading(ui, "Live", |ui| outline_button(ui, "Check TPS", running));
        match page.live.history.back() {
            Some((cpu, mem)) if alive => {
                let players = page.players.online.names.len();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 24.0;
                    for (name, value) in [("CPU", format!("{cpu:.0} %")), ("Memory", human_size(*mem)), ("Players", players.to_string())] {
                        ui.vertical(|ui| {
                            kit::mono_label(ui, name, 11.0, kit::pal::muted(), 0.12);
                            ui.label(RichText::new(value).font(bold(24.0)).color(kit::pal::text()));
                        });
                    }
                });
            }
            _ if alive => neon::note(ui, "Measuring…"),
            _ => neon::note(ui, "Shown while the server runs."),
        }
        if tps {
            let cmd = mcstats::tps_command(loader);
            if let Some(p) = &page.process {
                page.live.tps_since = Some(p.with_console(|c| c.last_seq()));
            }
            todo = Some(Do::Send(cmd.to_owned()));
        }
        if alive && page.live.history.len() > 1 {
            ui.add_space(8.0);
            sparkline(ui, &page.live.history, s.memory_max_mb);
        }
        if let (Some(since), Some(p)) = (page.live.tps_since, &page.process) {
            let lines: Vec<String> = p.with_console(|c| {
                c.since(since)
                    .into_iter()
                    .filter(|l| l.source != mccp_core::mcprocess::Source::Input)
                    .filter(|l| {
                        let t = l.text.to_lowercase();
                        t.contains("tps") || t.contains("tick") || t.contains(" ms")
                    })
                    .take(8)
                    .map(|l| l.text.rsplit("]: ").next().unwrap_or(&l.text).to_owned())
                    .collect()
            });
            if !lines.is_empty() {
                ui.add_space(6.0);
                for l in lines {
                    ui.add(egui::Label::new(RichText::new(l).font(mono(12.0)).color(kit::pal::text_body())).wrap());
                }
                ui.label(RichText::new("20 ticks per second is full speed.").color(kit::pal::muted()));
            }
        }
    });
    todo
}

/// The daily restart.
pub(super) fn schedule(ui: &mut egui::Ui, page: &mut McServerUi, s: &mut Settings) {
    let alive = page.alive();
    ui.scope(|ui| {
        ui.horizontal(|ui| {
            kit::mono_label(ui, "Restart daily at", 11.0, kit::pal::muted(), 0.12);
            ui.add_space(12.0);
            let text = page.live.schedule_text.get_or_insert_with(|| s.restart_at.clone());
            let r = ui.add(egui::TextEdit::singleline(text).desired_width(70.0).hint_text("05:00").margin(egui::Margin::symmetric(10, 8)));
            if r.lost_focus() || (r.changed() && (text.is_empty() || mcstats::parse_clock(text).is_some())) {
                let value = text.trim().to_owned();
                if (value.is_empty() || mcstats::parse_clock(&value).is_some()) && value != s.restart_at {
                    s.restart_at = value;
                    page.settings_changed = true;
                    page.live.next_restart = None;
                }
            }
            ui.label(RichText::new("this PC's time; empty for never").color(kit::pal::muted()));
        });
        let text = page.live.schedule_text.clone().unwrap_or_default();
        if !text.trim().is_empty() && mcstats::parse_clock(&text).is_none() {
            ui.label(RichText::new("Write the time as HH:MM, e.g. 05:00.").color(kit::pal::amber()));
        }
        if mcstats::parse_clock(&s.restart_at).is_some() {
            ui.horizontal(|ui| {
                kit::mono_label(ui, "Back up first", 11.0, kit::pal::muted(), 0.12);
                ui.add_space(12.0);
                let on = s.restart_backup;
                if let Some(side) = kit::segmented(ui, ["On", "Off"], if on { 0 } else { 1 }, [kit::pal::mint(), kit::pal::muted()], true) {
                    s.restart_backup = side == 0;
                    page.settings_changed = true;
                }
            });
            let when = match page.live.next_restart {
                Some(next) if alive => format!("Next restart in {}. Players are warned 5 and 1 minutes before.", format_duration(next.saturating_duration_since(Instant::now()))),
                _ => "Players are warned 5 and 1 minutes before.".to_owned(),
            };
            ui.label(RichText::new(when).color(kit::pal::muted()));
        }
    });
}

/// CPU and memory (against the memory limit) over the last few minutes.
fn sparkline(ui: &mut egui::Ui, history: &VecDeque<(f32, u64)>, max_mb: u32) {
    let n = history.len().max(2);
    let mem_max = if max_mb > 0 { max_mb as f32 * 1024.0 * 1024.0 } else { history.iter().map(|h| h.1).max().unwrap_or(1) as f32 };
    let cpu: Vec<f32> = history.iter().map(|h| h.0 / 100.0).collect();
    let mem: Vec<f32> = history.iter().map(|h| h.1 as f32 / mem_max).collect();
    for (name, values, color) in [("CPU, last 5 minutes", cpu, kit::pal::mint()), ("Memory, last 5 minutes", mem, kit::pal::cyan())] {
        neon::note(ui, name);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), Sense::hover());
        let x = |i: usize| rect.left() + rect.width() * i as f32 / (HISTORY.max(n) - 1) as f32;
        let line: Vec<egui::Pos2> = values.iter().enumerate().map(|(i, v)| egui::pos2(x(i), rect.bottom() - rect.height() * v.clamp(0.0, 1.0))).collect();
        ui.painter().hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, look().line_soft));
        ui.painter().add(egui::Shape::line(line, egui::Stroke::new(1.5, color)));
    }
}
