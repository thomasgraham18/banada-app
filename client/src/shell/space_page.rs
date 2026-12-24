//! "Disk space": how full the drives are, what can safely be cleared (nothing
//! is ticked until the player does, and each says what happens first), and how
//! big the usual places are. Only clearing changes anything.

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
use banada_ui::{self as kit, human_size, plural, space, text_medium, text_strong};
use eframe::egui::{self, RichText};

use super::page_frame;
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
    let picked: Vec<Junk> = Junk::ALL
        .into_iter()
        .filter(|j| page.ticked[*j as usize])
        .collect();
    let bytes = picked
        .iter()
        .filter_map(|j| page.junk[*j as usize])
        .map(|m| m.bytes)
        .sum();
    (picked, bytes)
}

pub fn show(ui: &mut egui::Ui, page: &mut SpacePage, prism_exe: Option<std::path::PathBuf>) {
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
    egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        kit::page_scroll(ui, |ui| {
            let subtitle = "What's filling your drives, and what you can clear. Nothing is deleted unless you tick it.";
            let free = page.looking.is_none() && page.cleaning.is_none() && page.checking.is_none();
            if kit::page_header(ui, "Disk space", Some(subtitle), |ui| kit::secondary_button(ui, "Look again", free)) {
                page.cleared = None;
                page.look(ui.ctx(), prism_exe.clone());
            }
            drives(ui, &page.drives);
            ui.add_space(space::M);
            kit::split_wide(ui, 1100.0, 0.55, |ui, side| {
                if side == kit::Side::Left {
                    kit::section_label(ui, "THINGS YOU CAN CLEAR");
                    ui.add_space(space::S);
                    cleaner(ui, page);
                } else {
                    kit::section_label(ui, "WHERE YOUR SPACE GOES");
                    ui.add_space(space::S);
                    places(ui, page);
                }
            });
        });
    });
}

fn drives(ui: &mut egui::Ui, drives: &[Disk]) {
    if drives.is_empty() {
        return;
    }
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        for disk in drives {
            let used =
                disk.total_mb.saturating_sub(disk.free_mb) as f32 / disk.total_mb.max(1) as f32;
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&disk.name)
                        .font(text_medium(16.0))
                        .color(kit::pal::text()),
                );
                let free = format!(
                    "{} free of {}",
                    human_size(disk.free_mb << 20),
                    human_size(disk.total_mb << 20)
                );
                ui.label(RichText::new(free).color(kit::pal::text_body()));
            });
            kit::progress_bar(ui, used, ui.available_width());
            ui.add_space(space::S);
        }
    });
}

fn cleaner(ui: &mut egui::Ui, page: &mut SpacePage) {
    let busy = page.cleaning.is_some() || page.checking.is_some();
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        for junk in Junk::ALL {
            let i = junk as usize;
            let size = page.junk[i];
            let there = size.is_some_and(|m| m.files > 0);
            if !there {
                page.ticked[i] = false;
            }
            kit::split_row(
                ui,
                |ui| {
                    ui.add_enabled_ui(there && !page.asking && !busy, |ui| {
                        ui.checkbox(
                            &mut page.ticked[i],
                            RichText::new(junk.title())
                                .font(text_strong(15.0))
                                .color(kit::pal::text()),
                        );
                    });
                    ui.label(RichText::new(junk.consequence()).color(kit::pal::muted()));
                },
                |ui| {
                    let words = match size {
                        None => "Looking…".to_owned(),
                        Some(m) if m.files == 0 => "Nothing to clear".to_owned(),
                        Some(m) => human_size(m.bytes),
                    };
                    ui.label(
                        RichText::new(words)
                            .font(text_medium(15.0))
                            .color(if there {
                                kit::pal::text()
                            } else {
                                kit::pal::muted()
                            }),
                    );
                },
            );
            ui.add_space(space::S);
            kit::divider(ui);
            ui.add_space(space::S);
        }
        let (ticked, bytes) = picked(page);
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new(if page.cleaning.is_some() {
                        "Clearing…"
                    } else {
                        "Checking the sizes again…"
                    })
                    .color(kit::pal::muted()),
                );
            });
        } else if page.asking && !ticked.is_empty() {
            let names: Vec<_> = ticked.iter().map(|j| j.title().to_lowercase()).collect();
            let files = ticked
                .iter()
                .filter_map(|j| page.junk[*j as usize])
                .map(|m| m.files)
                .sum::<u64>();
            let question = format!(
                "Delete {} ({}, {})? This can't be undone.",
                names.join(", "),
                human_size(bytes),
                plural(files as usize, "file")
            );
            ui.label(
                RichText::new(question)
                    .font(text_medium(16.0))
                    .color(kit::pal::amber()),
            );
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                if kit::primary_button(ui, "Delete them", true) {
                    page.asking = false;
                    page.cleared = None;
                    page.cleaning = Some(services::space::clean(ui.ctx(), ticked));
                }
                if kit::secondary_button(ui, "Keep them", true) {
                    page.asking = false;
                }
            });
        } else {
            page.asking = false;
            let label = if ticked.is_empty() {
                "Clear ticked".to_owned()
            } else {
                format!("Clear {}…", human_size(bytes))
            };
            // Not while sizes are still coming in: the question must be right.
            if kit::primary_button(ui, &label, !ticked.is_empty() && page.looking.is_none()) {
                page.checking = Some(services::space::recheck(ui.ctx(), ticked));
            }
        }
        if let Some(done) = page.cleared {
            ui.add_space(space::S);
            let mut words = format!("Freed {}.", human_size(done.freed.bytes));
            if done.left > 0 {
                let was = if done.left == 1 { "was" } else { "were" };
                words.push_str(&format!(" {} couldn't be deleted and {was} left, usually because something is using it.", plural(done.left as usize, "file")));
            }
            ui.label(RichText::new(words).color(kit::pal::mint()));
        }
    });
}

fn places(ui: &mut egui::Ui, page: &mut SpacePage) {
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        for (n, place) in page.places.iter().enumerate() {
            if n > 0 {
                kit::divider(ui);
                ui.add_space(space::S);
            }
            let open = page.open.contains(place.name);
            let ((), toggle) = kit::split_row(
                ui,
                |ui| {
                    ui.label(
                        RichText::new(place.name)
                            .font(text_medium(16.0))
                            .color(kit::pal::text()),
                    );
                    ui.label(RichText::new(human_size(place.bytes)).color(kit::pal::text_body()));
                },
                |ui| {
                    let toggle = !place.biggest.is_empty()
                        && kit::small_button(ui, if open { "Hide" } else { "Biggest" }, true);
                    if let Some(folder) = &place.folder {
                        if kit::small_button(ui, "Open", true) {
                            services::open_folder(folder);
                        }
                    }
                    toggle
                },
            );
            if toggle && !page.open.remove(place.name) {
                page.open.insert(place.name);
            }
            if open {
                for item in &place.biggest {
                    kit::split_row(
                        ui,
                        |ui| {
                            ui.indent(("space-item", &item.name), |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{}  ·  {}",
                                        item.name,
                                        human_size(item.bytes)
                                    ))
                                    .color(kit::pal::text_body()),
                                );
                            });
                        },
                        |ui| {
                            if kit::small_button(ui, "Open", true) {
                                services::open_folder(&item.folder);
                            }
                        },
                    );
                }
            }
            ui.add_space(space::S);
        }
        if page.looking.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new("Adding up your folders. A full drive can take a few minutes.")
                        .color(kit::pal::muted()),
                );
            });
        } else if page.places.is_empty() {
            ui.label(RichText::new("Nothing to show.").color(kit::pal::muted()));
        }
    });
    ui.add_space(space::M);
    kit::split_row(
        ui,
        |ui| {
            ui.label(
                RichText::new("Programs you no longer use are removed in Windows' own list.")
                    .color(kit::pal::muted()),
            );
        },
        |ui| {
            if kit::secondary_button(ui, "Installed apps", true) {
                services::open_link("ms-settings:appsfeatures");
            }
        },
    );
}
