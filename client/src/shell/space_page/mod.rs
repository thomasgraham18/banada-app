//! "Disk space": how full the drives are and what of it is measured, what can
//! safely be cleared (nothing is ticked until the player does, and each says
//! what happens first), and how big the usual places are. Only clearing
//! changes anything.

mod drives;

use banada_ui::tip::Tip as _;
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, TryRecvError},
        Arc,
    },
};

use banada_core::{
    pc::Disk,
    space::{Cleared, Measure},
};
use banada_ui::{
    self as kit, round_size,
    pieces::{self, Glyph, Plan, Press, Size, Tick},
    plural,
    text, text_strong,
};
use eframe::egui::{self, vec2, Align, Color32, Layout, RichText, Sense, Ui};

use drives::{color_of, drives};

use super::{page_frame, pc_tools, Nav, Page};
use crate::services::{
    self,
    space::{Found, Junk, Place},
};

#[derive(Default)]
pub struct SpacePage {
    looking: Option<Receiver<Found>>,
    /// Looked at least once since Banada started.
    looked: bool,
    cancel: Arc<AtomicBool>,
    drives: Vec<Disk>,
    junk: [Option<Measure>; 4],
    places: Vec<Place>,
    /// The places opened up to their biggest things.
    open: HashSet<&'static str>,
    ticked: [bool; 4],
    /// Asking "are you sure?".
    asking: bool,
    /// Measuring the ticked things again, before asking.
    checking: Option<Receiver<Vec<(Junk, Measure)>>>,
    cleaning: Option<Receiver<Cleared>>,
    cleared: Option<Cleared>,
}

impl SpacePage {
    /// The page was left: nothing stays ticked behind the player's back.
    pub fn left(&mut self) {
        if self.cleaning.is_none() {
            self.ticked = Default::default();
            self.asking = false;
            self.checking = None;
            self.cleared = None;
        }
    }

    fn look(&mut self, ctx: &egui::Context, prism_exe: Option<std::path::PathBuf>) {
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::default();
        self.junk = Default::default();
        self.asking = false;
        self.checking = None;
        self.places.clear();
        self.looking = Some(services::space::look(ctx, prism_exe, self.cancel.clone()));
        self.looked = true;
    }

    /// Take in what the threads have found.
    fn hear(&mut self) {
        while let Some(rx) = &self.looking {
            match rx.try_recv() {
                Ok(Found::Drives(drives)) => self.drives = drives,
                Ok(Found::Junk(junk, size)) => self.junk[junk as usize] = Some(size),
                Ok(Found::Place(place)) => {
                    // Biggest first.
                    let at = self.places.partition_point(|p| p.bytes >= place.bytes);
                    self.places.insert(at, place);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.looking = None,
            }
        }
    }
}

/// The ticked things and how much they hold together.
fn picked(page: &SpacePage) -> (Vec<Junk>, u64) {
    let picked: Vec<Junk> = Junk::ALL.into_iter().filter(|j| page.ticked[*j as usize]).collect();
    let bytes = picked.iter().filter_map(|j| page.junk[*j as usize]).map(|m| m.bytes).sum();
    (picked, bytes)
}

/// Hear the threads out: the sizes checked again, the clearing and the look.
fn follow(ui: &Ui, page: &mut SpacePage, prism_exe: &Option<std::path::PathBuf>) {
    page.hear();
    if let Some(rx) = &page.checking {
        match rx.try_recv() {
            Ok(sizes) => {
                for (junk, size) in sizes {
                    page.junk[junk as usize] = Some(size);
                }
                page.checking = None;
                page.asking = true;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => page.checking = None,
        }
    }
    if let Some(rx) = &page.cleaning {
        match rx.try_recv() {
            Ok(done) => {
                page.cleaning = None;
                page.cleared = Some(done);
                page.ticked = Default::default();
                page.look(ui.ctx(), prism_exe.clone());
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => page.cleaning = None,
        }
    }
    if !page.looked {
        page.look(ui.ctx(), prism_exe.clone());
    }
}

/// How many Steam games a place lists at most (`services::space`).
const LISTED: usize = 8;

/// `bar`: the PC tools' bar at the top (`None`: the simple Banada has its own
/// way round), with WinUtil's page where there is one.
pub fn show(ui: &mut Ui, page: &mut SpacePage, prism_exe: Option<std::path::PathBuf>, bar: Option<Option<Page>>) -> Option<Nav> {
    follow(ui, page, &prism_exe);
    egui::CentralPanel::default()
        .frame(page_frame())
        .show(ui, |ui| {
            pieces::page_roomy(ui, "space", |ui, size| {
                let mut nav = None;
                let free = page.looking.is_none() && page.cleaning.is_none() && page.checking.is_none();
                let mut again = false;
                pieces::top(
                    ui,
                    size,
                    |ui| {
                        if let Some(winutil) = bar {
                            nav = pc_tools::bar(ui, size, Page::Space, winutil);
                        }
                    },
                    |ui| again = Press::new("Look again").quiet().icon(Glyph::Again).enabled(free).show(ui, size),
                );
                if again {
                    page.cleared = None;
                    page.look(ui.ctx(), prism_exe.clone());
                }
                let plan = Plan { usual: &[1.15, 1.0], vast: &[1.2, 1.0], narrow: &[&[(0, 1.0), (1, 1.0)]] };
                pieces::columns(ui, size, "space", &plan, |ui, column| {
                    if column == 0 {
                        drives(ui, size, page);
                        places(ui, size, page);
                    } else {
                        cleaner(ui, size, page);
                    }
                });
                question(ui, size, page);
                nav
            })
        })
        .inner
}

/// A spot, a name and (at the right) words and a link, over a thin line.
fn line(ui: &mut Ui, size: Size, color: Option<Color32>, name: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(size.px(30.0));
        if let Some(color) = color {
            let (rect, _) = ui.allocate_exact_size(vec2(size.px(10.0), size.px(20.0)), Sense::hover());
            pieces::dot(ui.painter(), size, rect.center(), color);
        }
        // The right side first, so a long name is cut short and never it.
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            right(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(name).font(size.font(text_strong, 18.0)).color(kit::pal::text())).truncate());
            });
        });
    });
}

fn places(ui: &mut Ui, size: Size, page: &mut SpacePage) {
    let looking = page.looking.is_some();
    pieces::head(ui, size, "Where your space goes", |ui| {
        if looking {
            pieces::muted(ui, size, "Adding up your folders…").tip("Adding up your folders. A full drive can take a few minutes.");
        }
    });
    let most = page.places.iter().map(|p| p.bytes).max().unwrap_or(0).max(1);
    for place in &page.places {
        let color = color_of(place.name);
        ui.push_id(place.name, |ui| {
            ui.add_space(size.px(10.0).round());
            line(ui, size, Some(color), place.name, |ui| {
                ui.label(RichText::new(round_size(place.bytes)).font(size.font(text_strong, 18.0)).color(kit::pal::text()));
            });
            pieces::bar(ui, size, (place.bytes as f32 / most as f32).max(0.015), color);
            let open = page.open.contains(place.name);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = size.px(20.0);
                if !place.biggest.is_empty() && pieces::link(if open { "Hide the biggest" } else { "Show the biggest" }).show(ui, size) && !page.open.remove(place.name) {
                    page.open.insert(place.name);
                }
                if let Some(folder) = &place.folder {
                    if pieces::link("Open").icon(Glyph::Folder).quiet().show(ui, size) {
                        services::open_folder(folder);
                    }
                }
            });
            if open {
                for (n, item) in place.biggest.iter().enumerate() {
                    ui.push_id(n, |ui| {
                        egui::Frame::new().inner_margin(egui::Margin { left: size.px(26.0).round() as i8, ..Default::default() }).show(ui, |ui| {
                            ui.add_space(size.px(8.0).round());
                            line(ui, size, None, &item.name, |ui| {
                                if pieces::link("Open").quiet().show(ui, size) {
                                    services::open_folder(&item.folder);
                                }
                                ui.label(RichText::new(round_size(item.bytes)).color(kit::pal::muted()));
                            });
                            ui.add_space(size.px(6.0).round());
                            pieces::rule(ui);
                        });
                    });
                }
                ui.allocate_space(vec2(1.0, size.px(4.0).round()));
            }
        });
    }
    if !looking && page.places.is_empty() {
        pieces::muted(ui, size, "Nothing to show.");
    }
    ui.add_space(size.px(10.0).round());
    ui.horizontal(|ui| {
        ui.set_min_height(size.px(44.0));
        // The button first, from the right, and the words wrap in the rest.
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if Press::new("Installed apps").small().show(ui, size) {
                services::open_link("ms-settings:appsfeatures");
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let words = "Programs you no longer use are removed in Windows' own list.";
                ui.add(egui::Label::new(RichText::new(words).color(kit::pal::muted())).wrap());
            });
        });
    });
    pieces::rule(ui);
}

fn cleaner(ui: &mut Ui, size: Size, page: &mut SpacePage) {
    let busy = page.cleaning.is_some() || page.checking.is_some();
    pieces::glow_card(ui, size, kit::accent(), |ui| {
        pieces::label(ui, size, "Things you can clear");
        for junk in Junk::ALL {
            let i = junk as usize;
            let measure = page.junk[i];
            let there = measure.is_some_and(|m| m.files > 0);
            if !there {
                page.ticked[i] = false;
            }
            ui.horizontal(|ui| {
                // As high as the tick, so its size stands level with its name.
                ui.set_min_height(size.px(36.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let words = match measure {
                        None => "Looking…".to_owned(),
                        Some(m) if m.files == 0 => "Nothing to clear".to_owned(),
                        Some(m) => round_size(m.bytes),
                    };
                    let color = if there { kit::pal::text() } else { kit::pal::muted() };
                    ui.label(RichText::new(words).font(size.font(text_strong, 17.0)).color(color));
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let on = if page.ticked[i] { Tick::On } else { Tick::Off };
                        if pieces::tick(ui, size, on, junk.title(), true, there && !page.asking && !busy) {
                            page.ticked[i] = !page.ticked[i];
                        }
                    });
                });
            });
            ui.add_space((size.px(2.0) - ui.spacing().item_spacing.y).round());
            small(ui, size, junk.consequence(), kit::pal::muted());
            pieces::rule(ui);
        }
        let (ticked, bytes) = picked(page);
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                let words = if page.cleaning.is_some() { "Clearing…" } else { "Checking the sizes again…" };
                ui.label(RichText::new(words).color(kit::accent()));
            });
        } else {
            let label = if ticked.is_empty() { "Tick what to clear".to_owned() } else { format!("Clear {}", round_size(bytes)) };
            // Not while sizes are still coming in: the question must be right.
            if pieces::call_wide(ui, size, &label, !ticked.is_empty() && page.looking.is_none() && !page.asking) {
                page.checking = Some(services::space::recheck(ui.ctx(), ticked));
            }
        }
        match page.cleared {
            Some(done) => small(ui, size, &freed(done), kit::pal::mint()),
            None => small(ui, size, "Nothing is deleted unless you tick it.", kit::pal::muted()),
        }
    });
}

fn small(ui: &mut Ui, size: Size, words: &str, color: Color32) {
    ui.add(egui::Label::new(RichText::new(words).font(size.font(text, 15.5)).color(color)).wrap());
}

/// How clearing went.
fn freed(done: Cleared) -> String {
    let mut words = format!("Freed {}.", round_size(done.freed.bytes));
    if done.left > 0 {
        let was = if done.left == 1 { "was" } else { "were" };
        words.push_str(&format!(" {} couldn't be deleted and {was} left, usually because something is using it.", plural(done.left as usize, "file")));
    }
    words
}

/// "Are you sure?", with the sizes just measured and what each does.
fn question(ui: &mut Ui, size: Size, page: &mut SpacePage) {
    if !page.asking {
        return;
    }
    let (ticked, bytes) = picked(page);
    if ticked.is_empty() {
        page.asking = false;
        return;
    }
    let names: Vec<_> = ticked.iter().map(|j| j.title()).collect();
    let files = ticked.iter().filter_map(|j| page.junk[*j as usize]).map(|m| m.files).sum::<u64>();
    let title = format!("Delete {}?", round_size(bytes));
    let (answer, close) = pieces::ask(ui, size, "clear", kit::accent(), &title, |ui| {
        let words = format!("{}: {}. This can't be undone.", names.join(", "), plural(files as usize, "file"));
        ui.add(egui::Label::new(RichText::new(words).color(kit::pal::text())).wrap());
        for junk in &ticked {
            small(ui, size, &format!("{}: {}", junk.title(), junk.consequence()), kit::pal::muted());
        }
        let mut answer = None;
        ui.horizontal_wrapped(|ui| {
            if pieces::call(ui, size, "Delete them", true) {
                answer = Some(true);
            }
            if Press::new("Keep them").quiet().show(ui, size) {
                answer = Some(false);
            }
        });
        answer
    });
    if answer == Some(true) {
        page.asking = false;
        page.cleared = None;
        page.cleaning = Some(services::space::clean(ui.ctx(), ticked));
    } else if answer == Some(false) || close {
        page.asking = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::space::Item;

    fn made_up() -> SpacePage {
        let gb = 1 << 30;
        let item = |name: &str, bytes: u64| Item { name: name.into(), folder: Default::default(), bytes: bytes * gb };
        let mut page = SpacePage { looked: true, ..SpacePage::default() };
        page.drives = vec![
            Disk { name: "C:".into(), free_mb: 61 << 10, total_mb: 931 << 10, ..Disk::default() },
            Disk { name: "D:".into(), free_mb: 1102 << 10, total_mb: 1863 << 10, ..Disk::default() },
        ];
        page.junk = [(4, 1840), (7, 12406), (0, 0), (18, 212)].map(|(g, files)| Some(Measure { bytes: g * gb, files }));
        page.places = vec![
            Place { name: "Steam games", bytes: 1000 * gb, folder: None, biggest: vec![item("The Elder Scrolls V: Skyrim Special Edition - Anniversary Upgrade", 148)] },
            Place { name: "Minecraft (Prism Launcher)", bytes: 38 * gb, folder: Some("x".into()), biggest: vec![item("Banada SMP", 14)] },
        ];
        page.open.insert("Steam games");
        page.ticked = [true, true, false, true];
        page
    }

    #[test]
    fn fits_every_window() {
        let mut page = made_up();
        for cleared in [None, Some(Cleared { freed: Measure { bytes: 1 << 30, files: 4 }, left: 3 })] {
            page.cleared = cleared;
            for bar in [Some(Some(Page::Feature(0))), None] {
                crate::shell::sizes::fits("Disk space", |ui| {
                    show(ui, &mut page, None, bar);
                });
            }
        }
        // The question, by itself: the page under it can't be reached then.
        page.asking = true;
        crate::shell::sizes::fits("Disk space, asking", |ui| {
            pieces::page(ui, "space-ask", |ui, size| question(ui, size, &mut page));
        });
        // Nothing was ticked or cleared by drawing it.
        assert!(page.cleaning.is_none() && page.checking.is_none());
    }

    #[test]
    fn nothing_is_ticked_at_first_or_after_leaving() {
        assert_eq!(SpacePage::default().ticked, [false; 4]);
        let mut page = made_up();
        page.asking = true;
        page.left();
        assert!(page.ticked == [false; 4] && !page.asking);
    }
}
