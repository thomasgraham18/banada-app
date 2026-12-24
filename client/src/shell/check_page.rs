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
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    pieces::{self, Glyph, Plan, Press, Shape, Size},
    plural,
    sprite::{Play, Pose},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense, Ui, Vec2, WidgetInfo};

use super::{buddy, page_frame, pc_tools, settings_page::ReportForm, Nav, Page};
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
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let info = pc::gather();
            let found = info.check(now, pc::needs_java());
            let checkup = info.checkup(&found);
            let _ = tx.send((found, checkup));
            ctx.request_repaint();
        });
        self.checking = Some(rx);
        self.fresh = true;
    }

    fn hear(&mut self) {
        let Some(rx) = &self.checking else { return };
        match rx.try_recv() {
            Ok((found, checkup)) => {
                self.found = found;
                self.checkup = checkup;
                self.ended = true;
                self.checking = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.checking = None,
        }
    }
}

/// The label of a fix's button, and what it opens.
fn fix_link(fix: Fix) -> (&'static str, &'static str) {
    match fix {
        Fix::NvidiaDriver => ("Get the NVIDIA driver", "https://www.nvidia.com/en-us/drivers/"),
        Fix::AmdDriver => ("Get the AMD driver", "https://www.amd.com/en/support/download/drivers.html"),
        Fix::IntelDriver => ("Get the Intel driver", "https://www.intel.com/content/www/us/en/support/detect.html"),
        Fix::WindowsUpdate => ("Open Windows Update", "ms-settings:windowsupdate"),
        Fix::Security => ("Open Windows Security", "windowsdefender:"),
        Fix::Display => ("Open display settings", "ms-settings:display-advanced"),
        // Banada's own page (`show`), not a link.
        Fix::FreeSpace => ("See what takes up space", ""),
    }
}

/// What the page is drawn with: the PC tools' bar (`None`: the simple Banada
/// has its own way round) with WinUtil's page where there is one, and the
/// player's buddy, if there is one, and whether it may move.
#[derive(Default)]
pub struct Around {
    pub bar: Option<Option<Page>>,
    pub buddy: Option<(Dressed, bool)>,
}

/// `report` draws the note to the owner (`note`), for when this didn't help.
pub fn show(ui: &mut Ui, check: &mut PcCheck, around: Around, report: impl FnOnce(&mut Ui, Size)) -> Option<Nav> {
    check.hear();
    if !check.fresh && check.checking.is_none() {
        check.start(ui.ctx());
    }
    egui::CentralPanel::default()
        .frame(page_frame())
        .show(ui, |ui| {
            pieces::page(ui, "check", |ui, size| {
                let mut nav = None;
                if let Some(winutil) = around.bar {
                    pieces::top(ui, size, |ui| nav = pc_tools::bar(ui, size, Page::CheckPc, winutil), |_| {});
                }
                let vast = size.shape == Shape::Vast;
                let plan = Plan {
                    usual: &[470.0, 1026.0],
                    vast: &[560.0, 1090.0, 520.0],
                    narrow: &[&[(0, 350.0), (1, 528.0)]],
                };
                let mut report = Some(report);
                pieces::columns(ui, size, "check", &plan, |ui, column| match column {
                    0 => {
                        verdict(ui, size, check, around.buddy);
                        if !vast {
                            if let Some(report) = report.take() {
                                pieces::gap(ui, size);
                                report(ui, size);
                            }
                        }
                    }
                    1 => {
                        if findings(ui, size, check) {
                            nav = Some(Nav::Go(Page::Space));
                        }
                    }
                    _ => {
                        if let Some(report) = report.take() {
                            report(ui, size);
                        }
                    }
                });
                nav
            })
        })
        .inner
}

/// What the page is for, on hover over the verdict.
const ABOUT: &str = "The usual reasons a game crashes, an install fails or a PC acts up.";

/// The big card: the buddy, how it went, and "Check again".
fn verdict(ui: &mut Ui, size: Size, check: &mut PcCheck, face: Option<(Dressed, bool)>) {
    let looking = check.found.is_empty() || check.checking.is_some();
    let wrong = check.found.iter().filter(|f| f.level > Level::Fine).count();
    // One colour for all three, as in the approved drawing.
    let color = kit::accent();
    let (title, words) = if looking {
        ("Looking…".to_owned(), "This takes a few seconds.")
    } else if wrong > 0 {
        (format!("{} to look at", plural(wrong, "thing")), "Start at the top.")
    } else {
        ("Your PC looks fine".to_owned(), "Nothing here would make a game crash or an install fail.")
    };
    // "Nothing is broken" only where nothing was found broken.
    let words = if !looking && wrong > 0 && !check.found.iter().any(|f| f.level == Level::Problem) {
        "Nothing is broken. Start at the top."
    } else {
        words
    };
    let again = pieces::glow_card(ui, size, color, |ui| {
        ui.vertical_centered(|ui| {
            pictures(ui, size, face, wrong > 0 && !looking);
            let centred = |ui: &mut Ui, words: &str, font, color: Color32| {
                ui.add(egui::Label::new(egui::RichText::new(words).font(font).color(color)).wrap().selectable(false))
            };
            centred(ui, &title, size.font(text_strong, 30.0), color).on_hover_text(ABOUT);
            centred(ui, words, size.font(text, 17.0), kit::pal::muted());
            // Centred: a button takes only its own width.
            let id = ui.scope_id().with("again-width");
            let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
            let mut pressed = false;
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - last) / 2.0).max(0.0).round());
                let at = ui.cursor().left();
                pressed = Press::new("Check again").icon(Glyph::Again).enabled(check.checking.is_none()).show(ui, size);
                let width = ui.min_rect().right() - at;
                if (width - last).abs() > 0.5 {
                    ui.data_mut(|d| d.insert_temp(id, width));
                    ui.ctx().request_discard("the button changed width");
                    ui.ctx().request_repaint();
                }
            });
            centred(ui, "It only looks. Nothing on your PC is changed.", size.font(text, 15.5), kit::pal::muted());
            pressed
        })
        .inner
    });
    if again {
        check.start(ui.ctx());
    }
}

/// The spyglass, the buddy and (when something is up) the goggles, side by
/// side on one floor.
fn pictures(ui: &mut Ui, size: Size, face: Option<(Dressed, bool)>, bad: bool) {
    let high = size.px(if size.narrow() { 140.0 } else { 250.0 });
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    let gap = size.px(4.0);
    let small = |what: Sticker| what.size() * (0.42 * high / what.size().y);
    let (glass, goggles) = (small(Sticker::Spyglass), bad.then(|| small(Sticker::HatGoggles)));
    let side = face.map_or(0.0, |_| 0.8 * high);
    let all = glass.x + goggles.map_or(0.0, |g| g.x + gap) + if side > 0.0 { side + gap } else { 0.0 };
    // All smaller together where they don't fit side by side.
    let k = (rect.width() / all).min(1.0);
    let (glass, goggles, side, all) = (glass * k, goggles.map(|g| g * k), side * k, all * k);
    let mut x = rect.center().x - all / 2.0;
    let on_floor = |x: f32, s: Vec2| Rect::from_min_size(pos2(x, rect.bottom() - s.y), s);
    let painter = ui.painter();
    sticker::paint_in(painter, on_floor(x, glass), Sticker::Spyglass, Default::default());
    x += glass.x + gap;
    if let Some((dressed, moves)) = face {
        let time = buddy::alive(ui, &dressed, moves);
        let foot = pos2(x + side / 2.0, rect.bottom());
        let pose = Pose { play: time.map(|t| (Play::Idle, t)), ..Pose::default() };
        art::paint_buddy(painter, &dressed, foot, side, pose);
        x += side + gap;
    }
    if let Some(goggles) = goggles {
        sticker::paint_in(painter, on_floor(x, goggles), Sticker::HatGoggles, Default::default());
    }
}

/// "Worth a look" and "All fine". True when a button asks for Disk space.
fn findings(ui: &mut Ui, size: Size, check: &PcCheck) -> bool {
    if check.found.is_empty() || check.checking.is_some() {
        pieces::nothing(ui, size, Sticker::IceBlock2, "Reading your PC", "Windows, drivers, drives, memory, heat and crashes.");
        return false;
    }
    let (worth, fine): (Vec<&Finding>, Vec<&Finding>) = check.found.iter().partition(|f| f.level > Level::Fine);
    let mut space = false;
    if !worth.is_empty() {
        pieces::label(ui, size, "Worth a look");
        for finding in &worth {
            space |= worth_a_look(ui, size, finding);
        }
        pieces::gap(ui, size);
    }
    pieces::head(ui, size, "All fine", |ui| {
        let count = fine.len().to_string();
        ui.add(egui::Label::new(egui::RichText::new(count).font(size.font(text, 17.0)).color(kit::pal::mint())).selectable(false));
    });
    ui.scope(|ui| all_fine(ui, size, &fine));
    space
}

fn color_of(level: Level) -> Color32 {
    match level {
        Level::Fine => kit::pal::mint(),
        Level::Warning => kit::pal::amber(),
        Level::Problem => kit::pal::error(),
    }
}

/// One thing that needs attention, with its button. True when it asks for the
/// Disk space page.
fn worth_a_look(ui: &mut Ui, size: Size, finding: &Finding) -> bool {
    let color = color_of(finding.level);
    let fix = finding.fix.map(fix_link);
    let id = ui.next_auto_id().with(("check-row", &finding.what));
    // The line's height and the button's width, as last laid out.
    let (last, button): (f32, f32) = ui.data(|d| d.get_temp(id)).unwrap_or((size.px(84.0), 0.0));
    let width = ui.available_width();
    let (before, gap, pad) = (size.px(26.0), size.px(16.0), size.px(13.0));
    // The button beside the words, else under them.
    let under = fix.is_some() && width - before - button - gap < size.px(180.0);
    let room = width - before - if fix.is_some() && !under { button + gap } else { 0.0 };
    let lines = [
        pieces::lay(ui, size, &finding.what, text_strong, 18.0, kit::pal::text(), room),
        pieces::lay(ui, size, &finding.have, text, 17.0, kit::pal::text(), room),
        pieces::lay(ui, size, &finding.advice, text, 15.5, color, room),
    ];
    let lines = if finding.advice.is_empty() { &lines[..2] } else { &lines[..] };
    let texts: f32 = lines.iter().map(|g| g.size().y).sum();
    let below = if under { size.px(44.0) } else { 0.0 };
    let height = (texts + below + 2.0 * pad).max(size.px(62.0));
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let said = format!("{}: {}. {}", finding.what, finding.have, finding.advice);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, &said));
    let painter = ui.painter();
    pieces::dot(painter, size, pos2(rect.left() + size.px(5.0), rect.center().y), color);
    let mut y = rect.center().y - (texts + below) / 2.0;
    for line in lines {
        painter.galley(pos2(rect.left() + before, y), line.clone(), kit::pal::text());
        y += line.size().y;
    }
    painter.hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, kit::look().line_soft));
    let mut pressed = false;
    let mut taken = button;
    if let Some((label, _)) = fix {
        // At the right end, or under the words.
        let at = if under {
            Rect::from_min_size(pos2(rect.left() + before, y + size.px(6.0)), vec2(width - before, size.px(38.0)))
        } else {
            let wide = if button > 0.0 { button } else { width / 2.0 };
            Rect::from_min_size(pos2(rect.right() - wide, rect.center().y - size.px(19.0)), vec2(wide, size.px(38.0)))
        };
        let mut side = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Min)));
        side.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        // Laid out in the whole line's width, so it is never cut to its own.
        side.set_max_width(width - before);
        pressed = Press::new(label).small().show(&mut side, size);
        taken = side.min_rect().width();
    }
    if (height - last).abs() > 0.5 || (taken - button).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, (height, taken)));
        ui.ctx().request_discard("a line changed height");
        ui.ctx().request_repaint();
    }
    if finding.fix == Some(Fix::FreeSpace) {
        return pressed;
    }
    if let (true, Some((_, target))) = (pressed, fix) {
        crate::services::open_link(target);
    }
    false
}

/// What is in order, in as many columns as fit.
fn all_fine(ui: &mut Ui, size: Size, fine: &[&Finding]) {
    let width = ui.available_width();
    let gap = size.px(34.0);
    let columns = (((width + gap) / (size.px(270.0) + gap)) as usize).max(1);
    let cell = (width - gap * (columns - 1) as f32) / columns as f32;
    let (before, pad) = (size.px(24.0), size.px(10.0));
    // The lines touch.
    ui.spacing_mut().item_spacing.y = 0.0;
    for row in fine.chunks(columns) {
        let laid: Vec<_> = row
            .iter()
            .map(|f| {
                let room = cell - before;
                let mut lines = vec![
                    pieces::lay(ui, size, &f.what, text, 17.0, kit::pal::muted(), room),
                    pieces::lay(ui, size, &f.have, text, 17.0, kit::pal::text(), room),
                ];
                if !f.advice.is_empty() {
                    lines.push(pieces::lay(ui, size, &f.advice, text, 15.5, kit::pal::muted(), room));
                }
                lines
            })
            .collect();
        let tall = |lines: &[std::sync::Arc<egui::Galley>]| lines.iter().map(|g| g.size().y).sum::<f32>();
        let high = laid.iter().map(|l| tall(l)).fold(0.0, f32::max) + 2.0 * pad;
        let (rect, _) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
        for (n, (finding, lines)) in row.iter().zip(&laid).enumerate() {
            let at = Rect::from_min_size(pos2(rect.left() + n as f32 * (cell + gap), rect.top()), vec2(cell, high));
            let said = format!("{}: {}. {}", finding.what, finding.have, finding.advice);
            let response = ui.interact(at, ui.scope_id().with(("fine", &finding.what, n)), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, &said));
            let painter = ui.painter();
            pieces::dot(painter, size, pos2(at.left() + size.px(5.0), at.center().y), kit::pal::mint());
            let mut y = at.center().y - tall(lines) / 2.0;
            for line in lines {
                painter.galley(pos2(at.left() + before, y), line.clone(), kit::pal::text());
                y += line.size().y;
            }
            painter.hline(at.x_range(), at.bottom(), egui::Stroke::new(1.0, kit::look().line_soft));
        }
    }
}

/// What goes with a note, behind "What goes with it".
const GOES: &str = "Banada adds its diagnostics (versions, folders, recent errors; paths to your own files are left out) \
                    and what Check my PC finds (Windows and its updates, hardware, temperatures, crashes, antivirus, Java).";

/// "Still something wrong?": a note to the owner, `send` when pressed.
pub fn note(ui: &mut Ui, size: Size, form: &mut ReportForm, owner: Option<&str>, send: impl FnOnce(&mut ReportForm)) {
    form.heard(ui.ctx());
    pieces::label(ui, size, "Still something wrong?");
    ui.add_space((size.px(10.0) - ui.spacing().item_spacing.y).round());
    let who = owner.unwrap_or("the person who runs the server");
    let words = format!("Send {who} a note. What was found here goes with it.");
    ui.add(egui::Label::new(egui::RichText::new(words).font(size.font(text, 17.0)).color(kit::pal::text())).wrap());
    ui.add_space((size.px(12.0) - ui.spacing().item_spacing.y).round());
    let (note, sending, _) = form.parts();
    pieces::text_area(ui, size, note, "What happened? (optional)", 500, !sending);
    ui.add_space((size.px(12.0) - ui.spacing().item_spacing.y).round());
    let label = match owner {
        Some(name) => format!("Send to {name}"),
        None => "Send report".to_owned(),
    };
    let asked = ui.scope_id().with("what-goes-with-it");
    let mut pressed = false;
    ui.horizontal_wrapped(|ui| {
        pressed = Press::new(&label).enabled(!sending).show(ui, size);
        if pieces::link("What goes with it").show(ui, size) {
            ui.data_mut(|d| d.insert_temp(asked, true));
        }
        if sending {
            ui.spinner();
        }
    });
    if let Some((words, problem)) = form.parts().2.filter(|_| !sending) {
        let color = if *problem { kit::pal::error() } else { kit::pal::mint() };
        ui.add(egui::Label::new(egui::RichText::new(words).font(size.font(text, 17.0)).color(color)).wrap());
    }
    if pressed {
        send(form);
    }
    if ui.data(|d| d.get_temp(asked)).unwrap_or(false) {
        let (okay, close) = pieces::ask(ui, size, "goes", kit::accent(), "What goes with your note", |ui| {
            ui.add(egui::Label::new(egui::RichText::new(GOES).font(size.font(text, 17.0)).color(kit::pal::text())).wrap());
            Press::new("Okay").show(ui, size)
        });
        if okay || close {
            ui.data_mut(|d| d.remove::<bool>(asked));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_every_window() {
        let finding = |level, what: &str, have: &str, advice: &str, fix| Finding { level, what: what.into(), have: have.into(), advice: advice.into(), fix };
        let fine = |what: &str, have: &str| finding(Level::Fine, what, have, "", None);
        let found = vec![
            finding(Level::Problem, "Disk C:", "SSD, 8 GB free of 931 GB", "This disk is almost full. Installs can fail and games can lose their saves. Free up some space first.", Some(Fix::FreeSpace)),
            finding(Level::Warning, "Graphics", "NVIDIA GeForce RTX 4070 Ti SUPER, driver from 2026-03-02", "The driver is 9 months old. A new one often fixes crashes and stutter.", Some(Fix::NvidiaDriver)),
            finding(Level::Warning, "Windows Update", "3 waiting", "Install them when you have a moment.", Some(Fix::WindowsUpdate)),
            fine("Windows", "Windows 11 Pro 25H2"),
            fine("Antivirus", "Windows Defender"),
            fine("Processor", "AMD Ryzen 7 7800X3D 8-Core Processor"),
            finding(Level::Fine, "Java", "Java 25", "Prism Launcher gets the right one by itself.", None),
        ];
        let mut form = ReportForm::default();
        for (found, what) in [(found, "Check my PC"), (vec![fine("Windows", "Windows 11")], "Check my PC, fine"), (Vec::new(), "Check my PC, looking")] {
            // Checked already, and nothing on its way.
            let mut check = PcCheck { found, fresh: true, ..PcCheck::default() };
            for bar in [Some(Some(Page::Feature(0))), None] {
                crate::shell::sizes::fits(what, |ui| {
                    let around = Around { bar, buddy: None };
                    show(ui, &mut check, around, |ui, size| note(ui, size, &mut form, Some("Thomas"), |_| {}));
                });
            }
        }
    }
}
