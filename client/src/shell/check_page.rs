//! "Check my PC": the usual reasons a game won't run or a PC acts up (a full
//! or failing disk, an old driver, waiting updates, heat, crashes, ...),
//! checked in the background, each with what to do about it; what needs
//! attention comes first. The rules are `banada_core::pc`, shared with the
//! owner's Inbox. Nothing is changed here: the buttons open Windows' own
//! settings or the card maker's driver page.

use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use banada_core::pc::{Checkup, Finding, Fix, Level};
use banada_ui::{self as kit, plural, space};
use eframe::egui::{self, RichText};

use super::{page_frame, Nav, Page};
use crate::services::pc;

#[derive(Default)]
pub struct PcCheck {
    found: Vec<Finding>,
    checking: Option<Receiver<(Vec<Finding>, Checkup)>>,
    /// What the last check means for the achievements.
    checkup: Checkup,
    /// Checked since this page was opened.
    fresh: bool,
    /// A check ended (`just_checked`).
    ended: bool,
}

impl PcCheck {
    /// Did a check end since the last look?
    pub fn just_checked(&mut self) -> bool {
        std::mem::take(&mut self.ended)
    }

    pub fn found(&self) -> &[Finding] {
        &self.found
    }

    pub fn checkup(&self) -> &Checkup {
        &self.checkup
    }

    /// The page was left: check again next time.
    pub fn left(&mut self) {
        self.fresh = false;
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let info = pc::gather();
            let found = info.check(now, pc::needs_java());
            let checkup = info.checkup(&found);
            let _ = tx.send((found, checkup));
            ctx.request_repaint();
        });
        self.checking = Some(rx);
        self.fresh = true;
    }
}

/// The label of a fix's button, and what it opens.
fn fix_link(fix: Fix) -> (&'static str, &'static str) {
    match fix {
        Fix::NvidiaDriver => (
            "Get the NVIDIA driver",
            "https://www.nvidia.com/en-us/drivers/",
        ),
        Fix::AmdDriver => (
            "Get the AMD driver",
            "https://www.amd.com/en/support/download/drivers.html",
        ),
        Fix::IntelDriver => (
            "Get the Intel driver",
            "https://www.intel.com/content/www/us/en/support/detect.html",
        ),
        Fix::WindowsUpdate => ("Open Windows Update", "ms-settings:windowsupdate"),
        Fix::Security => ("Open Windows Security", "windowsdefender:"),
        Fix::Display => ("Open display settings", "ms-settings:display-advanced"),
        // Banada's own page (`show`), not a link.
        Fix::FreeSpace => ("See what takes up space", ""),
    }
}

/// `report` draws the "Something wrong?" card, for when this didn't help.
pub fn show(
    ui: &mut egui::Ui,
    check: &mut PcCheck,
    report: impl FnOnce(&mut egui::Ui),
) -> Option<Nav> {
    let mut nav = None;
    if let Some(rx) = &check.checking {
        match rx.try_recv() {
            Ok((found, checkup)) => {
                check.found = found;
                check.checkup = checkup;
                check.ended = true;
                check.checking = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => check.checking = None,
        }
    }
    if !check.fresh && check.checking.is_none() {
        check.start(ui.ctx());
    }
    egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        kit::page_scroll(ui, |ui| {
            let subtitle = "The usual reasons a game crashes, an install fails or a PC acts up. Nothing on your PC is changed.";
            let busy = check.checking.is_some();
            if kit::page_header(ui, "Check my PC", Some(subtitle), |ui| kit::secondary_button(ui, "Check again", !busy)) {
                check.start(ui.ctx());
            }
            if check.found.is_empty() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Looking… this takes a few seconds.").color(kit::pal::muted()));
                });
                return;
            }
            let wrong = check.found.iter().filter(|f| f.level > Level::Fine).count();
            if wrong == 0 {
                ui.label(RichText::new("Your PC looks fine.").font(kit::text_strong(18.0)).color(kit::pal::mint()));
            } else {
                ui.label(RichText::new(format!("{} to look at.", plural(wrong, "thing"))).font(kit::text_strong(18.0)).color(kit::pal::amber()));
            }
            ui.add_space(space::M);
            let mut report = Some(report);
            kit::split_wide(ui, 1100.0, 0.6, |ui, side| {
                if side == kit::Side::Right {
                    if let Some(report) = report.take() {
                        report(ui);
                    }
                    return;
                }
                kit::card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (n, finding) in check.found.iter().enumerate() {
                        if n > 0 {
                            ui.add_space(space::S);
                            kit::divider(ui);
                            ui.add_space(space::S);
                        }
                        if draw_finding(ui, finding) {
                            nav = Some(Nav::Go(Page::Space));
                        }
                    }
                });
            });
        });
    });
    nav
}

/// True when its button asks for the Disk space page.
fn draw_finding(ui: &mut egui::Ui, finding: &Finding) -> bool {
    let color = match finding.level {
        Level::Fine => kit::pal::mint(),
        Level::Warning => kit::pal::amber(),
        Level::Problem => kit::pal::error(),
    };
    let fix = finding.fix.map(fix_link);
    let ((), pressed) = kit::split_row(
        ui,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                kit::dot(ui, color, 8.0);
                ui.label(
                    RichText::new(&finding.what)
                        .font(kit::text_medium(16.0))
                        .color(kit::pal::text()),
                );
                ui.label(RichText::new(&finding.have).color(kit::pal::text_body()));
            });
            if !finding.advice.is_empty() {
                let color = if finding.level == Level::Fine {
                    kit::pal::muted()
                } else {
                    color
                };
                ui.label(RichText::new(&finding.advice).color(color));
            }
        },
        |ui| fix.is_some_and(|(label, _)| kit::secondary_button(ui, label, true)),
    );
    if finding.fix == Some(Fix::FreeSpace) {
        return pressed;
    }
    if let (true, Some((_, target))) = (pressed, fix) {
        crate::services::open_link(target);
    }
    false
}
