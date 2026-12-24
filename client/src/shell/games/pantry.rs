//! The Pantry: feed the buddy, fill the treat jar, learn tricks. It is never
//! hungry and never minds waiting; treats are only ever a bit of fun.

use banada_core::open_games::{shelved, Game};
use banada_core::shells::Shells;

use super::*;
use crate::{
    games::economy::{Fed, Trick, TREATS_A_WEEK},
    shell::buddy::{tale, talk::Dice, tricks},
};

/// How long it eats, and how long it is glad afterwards, in seconds.
const EATING: f32 = 1.1;
const GLAD: f32 = 2.4;

#[derive(Clone, Copy)]
enum Doing {
    Eating(Treat),
    Trick(Trick),
}

#[derive(Default)]
pub struct Pantry {
    /// What it does, and since when (egui's clock).
    doing: Option<(Doing, f64)>,
    says: Option<String>,
    /// Nana Moss's line, kept while the page is open.
    nana: Option<String>,
}

impl Pantry {
    /// The second value: it was fed just now.
    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk) -> (Option<Nav>, bool) {
        let mut nav = None;
        let had = desk.igloo.get().jar;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                nav = header(ui, Page::Pantry, "What's for dinner?", "Pantry", desk.igloo.get(), &Who::of(desk.settings.get()));
                let line = self.nana.get_or_insert_with(|| tale::nana(desk.dressed().buddy.species, &desk.name(), &mut Dice::default()));
                villager_says(ui, igloo_art::paint_nana_face, "Nana Moss", line);
                let width = ui.available_width();
                let left = 300.0_f32.min(width * 0.42);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    self.stage(ui, vec2(left, 330.0), desk);
                    ui.add_space(space::L);
                    ui.vertical(|ui| {
                        ui.set_width(width - left - space::L);
                        for treat in Treat::ALL {
                            self.shelf(ui, treat, desk);
                        }
                        ui.add_space(space::M);
                        week(ui, desk);
                    });
                });
                ui.add_space(space::XL);
                self.jar(ui, desk);
                ui.add_space(space::L);
                kit::dashed_note(
                    ui,
                    "Never hungry",
                    &format!("{} doesn't need treats and never goes without. They fill the jar, teach it tricks, and it likes them.", desk.name()),
                );
            });
        });
        (nav, desk.igloo.get().jar > had)
    }

    /// The buddy at its bowl.
    fn stage(&mut self, ui: &mut egui::Ui, size: Vec2, desk: &Desk) {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        kit::paint::neon_rect(
            ui.painter(),
            rect,
            1.0,
            kit::accent().gamma_multiply(0.5),
            0.2,
        );
        let ground = rect.bottom() - 78.0;
        kit::paint::neon_line(
            &painter,
            vec![
                pos2(rect.left() + 20.0, ground + 1.5),
                pos2(rect.right() - 20.0, ground + 1.5),
            ],
            3.0,
            kit::pal::violet(),
        );

        let dressed = desk.dressed();
        // Smaller while young, but never lost in its frame.
        let size = 130.0 * (0.4 + 0.6 * dressed.relative_size().min(1.0));
        let full = size / dressed.relative_size();
        let time = ui.input(|i| i.time);
        let x = rect.center().x;
        let mut place = pos2(x, ground);
        let mut pose = kit::sprite::Pose::default();
        let mut treat_at = None;
        if let Some((doing, since)) = self.doing {
            let t = (time - since) as f32;
            let over = match doing {
                Doing::Eating(treat) => {
                    let (eyes, _) = art::eyes(&dressed);
                    if t < 0.45 {
                        // From the side into its mouth, just under the eyes.
                        let mouth = pos2(
                            x + (eyes.x - 0.5) * size + size * 0.1,
                            ground - (0.93 - eyes.y) * size,
                        );
                        let k = t / 0.45;
                        let from = pos2(rect.right() - 30.0, ground - 30.0);
                        let arc = vec2(0.0, -70.0 * (k * std::f32::consts::PI).sin());
                        treat_at = Some((treat, from.lerp(mouth, k) + arc));
                    } else if t < EATING {
                        // Chewing.
                        let chew = ((t - 0.45) * 22.0).sin() * 0.05;
                        pose.scale = vec2(1.0 - chew * 0.6, 1.0 + chew);
                    } else {
                        // Two glad hops.
                        let k = (t - EATING) / (GLAD - EATING);
                        place.y -= 16.0
                            * ((k * 2.0).fract() * std::f32::consts::PI).sin()
                            * (1.0 - k * 0.4);
                    }
                    t > GLAD
                }
                Doing::Trick(trick) => {
                    let (shift, trick) = tricks::at(trick, t / tricks::LENGTH);
                    place += shift * size;
                    pose = trick;
                    t > tricks::LENGTH
                }
            };
            if over || !desk.moves {
                self.doing = None;
            } else {
                ui.ctx().request_repaint();
            }
        } else if desk.moves && kit::smooth::watched(ui.ctx()) {
            pose.scale.y = 1.0 + 0.015 * (time as f32 * 1.6).sin();
        }
        art::paint_stage(
            &painter,
            &dressed,
            buddy::standing(&dressed, place, size),
            full,
            pose,
            buddy::alive(ui, &dressed, desk.moves),
        );
        if let Some((treat, at)) = treat_at {
            igloo_art::paint_food(
                &painter,
                Rect::from_center_size(at, Vec2::splat(38.0)),
                food(treat),
                true,
            );
        }

        let save = desk.igloo.get();
        let favourite = if save.favourite_known {
            format!("Favourite: {}", favourite(desk.settings.get()).label())
        } else {
            "Favourite: still a secret".to_owned()
        };
        let words = self
            .says
            .clone()
            .unwrap_or_else(|| format!("{} watches your hands.", desk.name()));
        let galley = painter.layout(words, text(14.0), kit::pal::text(), rect.width() - 28.0);
        painter.galley(
            pos2(x - galley.size().x / 2.0, ground + 14.0),
            galley,
            kit::pal::text(),
        );
        centred(
            &painter,
            pos2(x, rect.bottom() - 14.0),
            &favourite,
            10.5,
            kit::pal::muted(),
            0.14,
        );
    }

    /// One treat: how many there are, and what can be done with it.
    fn shelf(&mut self, ui: &mut egui::Ui, treat: Treat, desk: &mut Desk) {
        let have = treat.count(desk.igloo.get());
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::hover());
        let painter = ui.painter();
        painter.hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, kit::look().line_soft),
        );
        let icon =
            Rect::from_center_size(pos2(rect.left() + 26.0, rect.center().y), Vec2::splat(44.0));
        igloo_art::paint_food(painter, icon, food(treat), have > 0);

        let mut buttons = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        buttons.spacing_mut().item_spacing.x = space::S;
        // Not while it still chews.
        let ready = !matches!(self.doing, Some((Doing::Eating(..), since)) if buttons.input(|i| i.time) - since < f64::from(EATING));
        let feed = kit::small_button(&mut buttons, "Feed", have > 0 && ready);
        let mut buy = false;
        if let Some(price) = treat.price() {
            buy = kit::small_button(
                &mut buttons,
                &format!("Buy · {}", Shells::from(price).short()),
                desk.igloo.get().shells >= price,
            );
        }
        let room = buttons.min_rect().left() - rect.left() - 70.0;
        let painter = ui.painter();
        let name = format!("{} · {have}", treat.label());
        // Smaller before the count is cut off the end.
        let wide = painter
            .layout_no_wrap(name.clone(), text_strong(15.0), kit::pal::warm_white())
            .size()
            .x;
        let font = text_strong(if wide > room { 12.0 } else { 15.0 });
        kit::paint::text_elided(
            painter,
            pos2(rect.left() + 58.0, rect.center().y - 10.0),
            &name,
            font,
            kit::pal::warm_white(),
            room,
        );
        let about = match treat {
            // Zoomed in as far as it goes.
            Treat::Sardine if room < 120.0 => "+1 in the jar.",
            Treat::Salmon if room < 120.0 => "+3 in the jar.",
            // In the smallest window.
            Treat::Sardine if room < 260.0 => "+1 in the treat jar.",
            Treat::Salmon if room < 260.0 => "+3 in the treat jar.",
            Treat::Jelly if room < 330.0 => "+5. Never for sale.",
            Treat::Sardine if shelved(Game::SnowRun) => {
                "+1 in the jar. The village's fishing hut brings them."
            }
            Treat::Sardine => "+1 in the jar. Catch 25 fish in Snow Run to get one.",
            Treat::Salmon => "+3 in the treat jar.",
            Treat::Jelly if shelved(Game::PolarPulse) => {
                "+5 in the jar. Not sold: you get one for growing up."
            }
            Treat::Jelly => "+5 in the jar. Not sold: grow up or clear Polar Pulse perfectly.",
        };
        kit::paint::text_elided(
            painter,
            pos2(rect.left() + 58.0, rect.center().y + 10.0),
            about,
            text(12.5),
            kit::pal::muted(),
            room,
        );

        if buy {
            desk.igloo.update(|s| economy::buy_treat(s, treat));
        }
        if feed {
            self.feed(ui, treat, desk);
        }
    }

    fn feed(&mut self, ui: &egui::Ui, treat: Treat, desk: &mut Desk) {
        let favourite = favourite(desk.settings.get());
        let Some(mut fed) = desk.igloo.update(|s| economy::feed(s, treat, favourite)) else {
            return;
        };
        let name = desk.name();
        // Another PC may have given this week's.
        fed.bonus = fed.bonus && buddy::treated(desk.settings, desk.notes);
        if let Some(trick) = fed.learned {
            desk.notes.push(
                Level::Success,
                format!("{name} learned a trick: {}", trick.label()),
                "It shows it on Home now and then, or in the Pantry when you ask.",
            );
        }
        self.says = Some(match fed {
            Fed {
                learned: Some(trick),
                ..
            } => format!(
                "{name} learned something new: the {}!",
                trick.label().to_lowercase()
            ),
            Fed {
                found_favourite: true,
                ..
            } => format!("That's it! {} is {name}'s favourite.", treat.label()),
            Fed { bonus: true, .. } => format!("{name} feels a whole day older."),
            _ if treat == favourite => format!("{name}'s favourite. Gone before it hit the ice."),
            _ => match (treat, desk.igloo.get().jar % 3) {
                (Treat::Jelly, _) => format!("{name} glows a little for a moment."),
                (_, 0) => format!("{name} is very happy with that."),
                (_, 1) => "Crunch. Gone.".to_owned(),
                _ => format!("{name} looks at you, then at the shelf, then at you."),
            },
        });
        self.doing = Some((Doing::Eating(treat), ui.input(|i| i.time)));
        ui.ctx().request_repaint();
    }

    /// The treat jar and what it teaches.
    fn jar(&mut self, ui: &mut egui::Ui, desk: &Desk) {
        let jar = desk.igloo.get().jar;
        kit::section_label(ui, "Treat jar · fill it to teach tricks");
        ui.add_space(space::S);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 128.0), Sense::hover());
        let most = Trick::ALL[2].at();
        igloo_art::paint_jar(
            ui.painter(),
            Rect::from_min_size(rect.min + vec2(8.0, 4.0), vec2(78.0, 104.0)),
            jar as f32 / most as f32,
        );
        centred(
            ui.painter(),
            pos2(rect.left() + 47.0, rect.bottom() - 6.0),
            &format!("{jar} in it"),
            11.0,
            kit::pal::text(),
            0.12,
        );
        let row = Rect::from_min_max(pos2(rect.left() + 112.0, rect.top()), rect.max);
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(row));
        grid(
            &mut inner,
            &Trick::ALL,
            100.0,
            3,
            116.0,
            |ui, rect, _, trick| {
                let known = jar >= trick.at();
                let doing = matches!(self.doing, Some((Doing::Trick(_), _)));
                let color = if known {
                    kit::pal::mint()
                } else {
                    kit::look().line
                };
                ui.painter().rect_stroke(
                    rect,
                    kit::radius::BUTTON,
                    Stroke::new(1.0, color.gamma_multiply(0.7)),
                    egui::StrokeKind::Inside,
                );
                let painter = ui.painter();
                let name = if known {
                    kit::pal::warm_white()
                } else {
                    kit::pal::text_body()
                };
                kit::paint::text_elided(
                    painter,
                    rect.min + vec2(14.0, 22.0),
                    trick.label(),
                    text_strong(15.0),
                    name,
                    rect.width() - 20.0,
                );
                let state = if known {
                    "Learned".to_owned()
                } else {
                    format!("{} of {}", jar, trick.at())
                };
                let galley = painter.layout_job(kit::spaced_job(
                    &state.to_uppercase(),
                    mono(10.5),
                    if known {
                        kit::pal::mint()
                    } else {
                        kit::pal::muted()
                    },
                    0.12,
                ));
                painter.galley(rect.min + vec2(14.0, 38.0), galley, kit::pal::muted());
                if known {
                    let row =
                        Rect::from_min_max(rect.min + vec2(14.0, 68.0), rect.max - vec2(8.0, 8.0));
                    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row));
                    if kit::small_button(&mut ui, "Show me", desk.moves && !doing) {
                        self.doing = Some((Doing::Trick(*trick), ui.input(|i| i.time)));
                        self.says = Some(format!("{} has been practising.", desk.name()));
                    }
                    if !desk.moves {
                        ui.label(
                            RichText::new("Windows' animations are off.")
                                .font(text(11.0))
                                .color(kit::pal::muted()),
                        );
                    }
                } else {
                    let y = rect.bottom() - 18.0;
                    let (from, to) = (pos2(rect.left() + 14.0, y), pos2(rect.right() - 14.0, y));
                    painter.line_segment([from, to], Stroke::new(3.0, kit::look().track));
                    if jar > 0 {
                        kit::paint::neon_line(
                            painter,
                            vec![from, from.lerp(to, jar as f32 / trick.at() as f32)],
                            3.0,
                            kit::accent(),
                        );
                    }
                }
            },
        );
    }
}

/// This week's five steps to a bonus day.
fn week(ui: &mut egui::Ui, desk: &Desk) {
    let save = desk.igloo.get();
    let fed = save.fed.min(TREATS_A_WEEK);
    let (words, color) = if save.bonus {
        (
            "That was a bonus day of growing. The next one is next week.".to_owned(),
            kit::pal::mint(),
        )
    } else {
        (
            format!(
                "{fed} of {TREATS_A_WEEK} fed. Feed 5 in a week and {} grows one extra day.",
                desk.name()
            ),
            kit::pal::muted(),
        )
    };
    // Under the steps, on as many lines as it takes to be read.
    let said = ui
        .painter()
        .layout(words, text(13.0), color, ui.available_width());
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), 40.0 + said.size().y.max(18.0)),
        Sense::hover(),
    );
    let painter = ui.painter();
    let title = painter.layout_job(kit::spaced_job(
        "THIS WEEK'S TREATS",
        mono(11.0),
        kit::accent(),
        0.2,
    ));
    painter.galley(rect.min, title, kit::accent());
    let gap = 6.0;
    let each = (rect.width() - gap * (TREATS_A_WEEK - 1) as f32) / TREATS_A_WEEK as f32;
    for i in 0..TREATS_A_WEEK {
        let from = pos2(rect.left() + i as f32 * (each + gap), rect.top() + 27.0);
        let line = vec![from, from + vec2(each, 0.0)];
        if i < fed {
            kit::paint::neon_line(painter, line, 4.0, kit::pal::mint());
        } else {
            painter.add(egui::Shape::line(line, Stroke::new(4.0, kit::look().track)));
        }
    }
    painter.galley(pos2(rect.left(), rect.top() + 40.0), said, color);
}
