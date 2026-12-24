//! Console: what the server says, a box to send it commands, and the usual
//! ones as buttons.

use banada_ui::panes::{self, Btn, Page, Size};
use eframe::egui::{self, Color32};
use mccp_core::{
    mcask,
    mcprocess::{Line, Source},
};

use super::{pops::Pop, words, Cx};
use crate::{players::PlayerDo, Do};

#[derive(Default)]
pub(super) struct Look {
    /// 0 everything, 1 chat, 2 trouble.
    only: usize,
    /// How many times "Show older lines" was pressed.
    older: usize,
}

/// Lines drawn at once: a long log drawn whole would slow the window.
const AT_ONCE: usize = 400;

/// The colour of a server line.
pub(super) fn color_of(text: &str) -> Color32 {
    if text.contains("/ERROR]") || text.contains("/FATAL]") {
        panes::ER
    } else if text.contains("/WARN]") {
        panes::AM
    } else if text.contains("joined the game") || text.contains("left the game") {
        panes::MI
    } else if words::line(text).1.starts_with(['<', '[']) {
        panes::CY
    } else {
        panes::LOG_TEXT
    }
}

fn line_color(line: &Line) -> Color32 {
    match line.source {
        Source::Input => panes::CY,
        Source::Panel => panes::VI,
        Source::Err => panes::AM,
        Source::Out => color_of(&line.text),
    }
}

/// Is the line what `only` asks for?
fn wanted(line: &Line, only: usize) -> bool {
    let color = line_color(line);
    match only {
        1 => color == panes::CY || color == panes::MI,
        2 => color == panes::ER || color == panes::AM,
        _ => true,
    }
}

/// The lines to show, oldest first.
fn lines(cx: &Cx) -> Vec<Line> {
    let needle = cx.page.console_filter.trim().to_lowercase();
    let only = cx.page.page.console.only;
    let Some(p) = &cx.page.process else { return Vec::new() };
    p.with_console(|c| {
        c.lines()
            .filter(|l| !l.quiet && wanted(l, only) && (needle.is_empty() || l.text.to_lowercase().contains(&needle)))
            .cloned()
            .collect()
    })
}

pub(super) fn draw(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let lines = lines(cx);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = k.v(12.0, 8.0);
        let only = cx.page.page.console.only;
        if let Some(i) = panes::seg(ui, k, &["All", "Chat", "Trouble"], only) {
            cx.page.page.console.only = i;
        }
    });
    panes::gap(ui, k, 10.0);
    panes::srch(ui, k, &mut cx.page.console_filter, "Show only lines with\u{2026}", |ui| {
        if panes::button(ui, k, Btn::Quiet, Size::Usual, "Copy shown", "Copy the lines shown").clicked() {
            let text: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
            ui.ctx().copy_text(text.join("\n"));
        }
    });

    // The command box and the buttons stay at the foot.
    let high = (ui.available_height() - k.l(if p.small { 170.0 } else { 260.0 })).max(k.l(220.0));
    let shown = AT_ONCE * (cx.page.page.console.older + 1);
    let mut older = false;
    panes::log(ui, k, "console", high, true, |ui| {
        if lines.len() > shown {
            older = panes::lk(ui, k, "Show older lines").clicked();
        }
        if lines.is_empty() {
            panes::note(
                ui,
                k,
                if cx.page.process.is_none() { "Nothing yet. Start the server and its output shows here." } else { "No lines match." },
            );
        }
        for line in &lines[lines.len().saturating_sub(shown)..] {
            let (time, words) = if line.source == Source::Out { words::line(&line.text) } else { ("", line.text.as_str()) };
            panes::log_line(ui, k, time, words, line_color(line));
        }
    });
    if older {
        cx.page.page.console.older += 1;
    }
    command(ui, p, cx);
    handy(ui, p, cx);
}

fn command(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let alive = cx.page.alive();
    panes::gap(ui, k, 12.0);
    if !alive {
        let how = panes::Field { hint: "Start the server to type commands", disabled: true, ..Default::default() };
        panes::input(ui, k, &mut cx.page.command, how);
        // The row with the Send button keeps this room under itself.
        panes::gap(ui, k, 12.0);
        return;
    }
    let mut command = std::mem::take(&mut cx.page.command);
    let ready = !command.trim().is_empty();
    let mut pressed = false;
    let response = panes::srch(ui, k, &mut command, "Type a command, like list or say hello", |ui| {
        pressed = super::button(ui, k, ready, Btn::Line(panes::CY), "Send");
    });
    cx.page.command = command;
    crate::console::history_keys(ui, cx.page, &response);
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if (pressed || entered) && !cx.page.command.trim().is_empty() {
        cx.todo = Some(Do::Send(std::mem::take(&mut cx.page.command)));
        cx.page.history_pos = None;
        response.request_focus();
    }
}

/// The commands most used, and the server's whole list.
fn handy(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let alive = cx.page.alive();
    let version = cx.page.info().and_then(|i| i.minecraft_version.clone());
    let all = mcask::handy(crate::loader_of(cx.page), version.as_deref());
    panes::sec(ui, k, "Handy ones", "", |ui| {
        panes::bt(ui, k, |ui| {
            for (label, command) in all {
                if super::button(ui, k, alive, Btn::Line(panes::CY), label) {
                    cx.todo = Some(Do::Send(command));
                }
            }
        });
        panes::bt(ui, k, |ui| {
            let n = cx.page.players.help.len();
            if n == 0 {
                if super::button(ui, k, alive, Btn::Quiet, "Show everything the server can do") {
                    cx.todo = Some(Do::Players(PlayerDo::Help));
                }
            } else if panes::btn(ui, k, Btn::Quiet, &format!("Browse all {}", banada_ui::plural(n, "command"))).clicked() {
                cx.page.page.pop = Some(Pop::Commands);
            }
        });
    });
}
