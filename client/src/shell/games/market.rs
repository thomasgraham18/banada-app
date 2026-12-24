//! The Snow Market: look at things, try them on, buy them with shells.

use banada_core::shells::Shells;
use banada_core::{buddy::Glow, pc::days_since_1970};

use super::{village, *};
use crate::{
    games::{
        finishes::Thing,
        market::{self as rules, about, just_in, on_the_stall, price, Tab},
    },
    services::stall::Shelf,
    shell::buddy::{tale, talk::Dice},
};

#[derive(Default)]
pub struct Market {
    tab: Tab,
    looking_at: Option<Item>,
    /// The fourth tab, which sells no `Item`s, and what is looked at there.
    on_village: bool,
    village: village::VillageTab,
    /// Pip's line, kept while the page is open.
    pip: Option<String>,
    /// Debug builds: a month ("2027-03") the market takes it to be.
    #[cfg(debug_assertions)]
    month: Option<String>,
}

impl Market {
    /// Open at the Village tab.
    pub fn show_village(&mut self) {
        (self.on_village, self.village) = (true, Default::default());
    }

    pub fn left(&mut self) {
        (self.looking_at, self.pip) = (None, None);
    }

    /// Today, for what has arrived and what rests.
    pub(super) fn today(&self) -> String {
        let today = crate::services::local_date();
        #[cfg(debug_assertions)]
        if let Some(month) = &self.month {
            return format!("{month}-{}", today.get(8..).unwrap_or("01").min("28"));
        }
        today
    }

    /// Debug builds: preview word `month-2027-03`, ui_test `do month 2027-03`.
    #[cfg(debug_assertions)]
    pub fn pretend(&mut self, month: &str) -> bool {
        let ok = month.len() == 7
            && month.as_bytes()[4] == b'-'
            && month.bytes().filter(u8::is_ascii_digit).count() == 6;
        if ok {
            self.month = Some(month.to_owned());
        }
        ok
    }

    #[cfg(debug_assertions)]
    pub fn look_at(&mut self, item: Item) {
        (self.tab, self.looking_at) = (rules::tab(item), Some(item));
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, shelf: &Shelf) -> Option<Nav> {
        let mut nav = None;
        let today = self.today();
        let week = rules::week_of(&today);
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                nav = header(ui, Page::SnowMarket, "Open all night", "Snow Market", desk.igloo.get(), &Who::of(desk.settings.get()));
                let line = self.pip.get_or_insert_with(|| tale::pip(&desk.name(), &mut Dice::default()));
                villager_says(ui, igloo_art::paint_pip_face, "Pip", line);
                if Opened::of(&desk.settings.get().buddy).has(Page::SnowMarket) {
                    month_card(ui, week, &today, desk);
                }
                super::stall::section(ui, desk, shelf, &today);
                let labels: Vec<&str> = Tab::ALL.iter().map(|t| t.label()).chain(["Village"]).collect();
                let chosen = Tab::ALL.iter().position(|&t| !self.on_village && t == self.tab).unwrap_or(Tab::ALL.len());
                if let Some(i) = kit::tabs(ui, &labels, chosen) {
                    match Tab::ALL.get(i) {
                        Some(&tab) => (self.tab, self.looking_at, self.on_village) = (tab, None, false),
                        None => (self.on_village, self.village) = (true, Default::default()),
                    }
                }
                if self.tab == Tab::Corner && !self.on_village {
                    ui.add_space(space::S);
                    ui.label(RichText::new("Everything you put out stands in your yard. Arrange, on Home, moves it around.").font(text(13.0)).color(kit::pal::muted()));
                }
                ui.add_space(space::M);
                if self.on_village {
                    self.village.show(ui, desk, week);
                    ui.add_space(space::L);
                    weekly_note(ui, &today, "Some items for sale change");
                    return;
                }
                let width = ui.available_width();
                let right = 300.0_f32.min(width * 0.42);
                let items = self.tab.listed(desk.igloo.get(), &today);
                let item = self.looking_at.filter(|i| items.contains(i)).unwrap_or(items[0]);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let top = ui.cursor().top();
                    let mut tall = 0.0;
                    ui.vertical(|ui| {
                        ui.set_width(width - right - space::L);
                        // A big window has room for four abreast, and so for fewer rows.
                        let most = if ui.available_width() > 800.0 { 4 } else { 2 };
                        grid(ui, &items, 150.0, most, 160.0, |ui, rect, _, i| {
                            if stall(ui, rect, *i, *i == item, week, &today, desk) {
                                self.looking_at = Some(*i);
                            }
                        });
                        tall = ui.min_rect().height();
                    });
                    ui.add_space(space::L);
                    ui.vertical(|ui| {
                        ui.set_width(right);
                        // The corner's list is long: the thing looked at stays in sight.
                        ui.add_space((ui.clip_rect().top() - top).min(tall - CLOSER).max(0.0));
                        closer(ui, item, week, &today, desk);
                    });
                });
                ui.add_space(space::L);
                weekly_note(ui, &today, "Some items for sale change");
            });
        });
        nav
    }
}

fn weekly_note(ui: &mut egui::Ui, today: &str, what: &str) {
    // Weeks turn on Mondays; 1970 began on a Thursday.
    let left = days_since_1970(today).map_or(7, |d| 7 - (d + 3) % 7);
    let when = if left == 1 {
        "tomorrow".to_owned()
    } else {
        format!("in {left} days")
    };
    kit::dashed_note(
        ui,
        "Every Monday",
        &format!("{what} ({when}). Nothing is ever gone for good, and shells can't be bought with real money."),
    );
}

/// About how tall `closer` is.
const CLOSER: f32 = 480.0;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The thing that arrived this month, drawn large, and whether another is on
/// its way (never what it is).
fn month_card(ui: &mut egui::Ui, week: u64, today: &str, desk: &mut Desk) {
    let here = rules::this_month(today);
    if let Some(item) = here {
        let card = egui::Frame::new()
            .inner_margin(space::M as i8)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::L;
                    let (rect, _) = ui.allocate_exact_size(vec2(180.0, 120.0), Sense::hover());
                    finished(ui.painter(), desk, Thing::Item(item), None, |p| {
                        igloo_art::paint_item(p, rect.shrink(8.0), item)
                    });
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        let month = item
                            .arrives()
                            .and_then(|(_, m)| MONTHS.get(usize::from(m).wrapping_sub(1)))
                            .copied()
                            .unwrap_or_default();
                        kit::tag(ui, &format!("New · {month}"), kit::pal::amber());
                        ui.label(
                            RichText::new(item.label())
                                .font(text_strong(22.0))
                                .color(kit::pal::warm_white()),
                        );
                        ui.label(
                            RichText::new(about(item))
                                .font(text(14.0))
                                .color(kit::pal::text()),
                        );
                        month_buy(ui, item, week, today, desk);
                    });
                });
            });
        kit::paint::neon_rect(
            ui.painter(),
            card.response.rect,
            1.0,
            kit::pal::amber().gamma_multiply(0.6),
            0.25,
        );
        ui.add_space(space::S);
    }
    if rules::next_month(today) {
        ui.label(
            RichText::new("Next month: Mr. Walrus is carving something.")
                .font(text(13.0))
                .color(kit::pal::muted()),
        );
        ui.add_space(space::S);
    }
    if here.is_some() || rules::next_month(today) {
        ui.add_space(space::S);
    }
}

/// Buy it, or since when it has been out.
fn month_buy(ui: &mut egui::Ui, item: Item, week: u64, today: &str, desk: &mut Desk) {
    let save = desk.igloo.get();
    if !save.owned.contains(&item) {
        let short = Shells::from(price(item)).saturating_sub(save.shells);
        ui.horizontal(|ui| {
            if kit::secondary_button(
                ui,
                &format!("Buy · {} shells", Shells::from(price(item)).short()),
                short == 0,
            ) {
                desk.igloo.update(|s| rules::buy(s, item, week, today));
            }
            if short > 0 {
                ui.label(
                    RichText::new(format!("{} more to go.", short.count()))
                        .color(kit::pal::muted()),
                );
            }
        });
    } else if !save.uses(item) {
        // Put away, or a gift still indoors.
        if kit::secondary_button(ui, "Put it out", true) {
            desk.igloo.update(|s| rules::toggle(s, item));
        }
    } else {
        let day = save
            .got_on
            .iter()
            .find(|(i, _)| *i == item)
            .and_then(|(_, day)| buddy::day_words(day));
        let words = day.map_or_else(
            || "By your igloo.".to_owned(),
            |day| format!("By your igloo since {day}."),
        );
        ui.label(
            RichText::new(words)
                .font(text(14.0))
                .color(kit::pal::mint()),
        );
    }
}

/// Is it in use (worn, standing outside, or switched on)?
fn in_use(item: Item, desk: &Desk) -> bool {
    if item.is_worn() {
        desk.settings.get().buddy.wear == Some(item)
    } else {
        desk.igloo.get().uses(item)
    }
}

/// One thing on the stall. True when clicked.
fn stall(
    ui: &mut egui::Ui,
    rect: Rect,
    item: Item,
    on: bool,
    week: u64,
    today: &str,
    desk: &Desk,
) -> bool {
    let clicked = pick_box(ui, rect, item, item.label(), on, true).clicked();
    let owned = desk.igloo.get().owned.contains(&item);
    let here = owned || on_the_stall(item, week, today);
    let painter = ui.painter();
    let picture = Rect::from_center_size(
        pos2(rect.center().x, rect.top() + 62.0),
        vec2((rect.width() - 40.0).min(110.0), 78.0),
    );
    finished(painter, desk, Thing::Item(item), None, |p| {
        igloo_art::paint_item(p, picture, item)
    });
    if !here {
        painter.rect_filled(
            picture.expand(12.0),
            0,
            kit::look().ground.gamma_multiply(0.6),
        );
    }
    let left = rect.left() + 14.0;
    kit::paint::text_elided(
        painter,
        pos2(left, rect.bottom() - 44.0),
        item.label(),
        text_strong(15.0),
        if here {
            kit::pal::warm_white()
        } else {
            kit::pal::muted()
        },
        rect.width() - 24.0,
    );
    let y = rect.bottom() - 20.0;
    let small = |words: &str, color: Color32| {
        let galley = painter.layout_job(kit::spaced_job(
            &words.to_uppercase(),
            mono(11.0),
            color,
            0.12,
        ));
        painter.galley(pos2(left, y - galley.size().y / 2.0), galley, color);
    };
    if in_use(item, desk) {
        small(
            if item.is_worn() {
                "Wearing it"
            } else {
                "In use"
            },
            kit::pal::mint(),
        );
    } else if owned {
        small("Yours", kit::pal::text_body());
    } else if !here {
        small("Back on Monday", kit::pal::muted());
    } else {
        let color = if desk.igloo.get().shells >= price(item) {
            kit::pal::warm_white()
        } else {
            kit::pal::muted()
        };
        let w = amount(
            painter,
            pos2(left, y),
            18.0,
            igloo_art::paint_shell,
            &Shells::from(price(item)).short(),
            color,
        );
        if just_in(item, week, today) {
            let galley = painter.layout_job(kit::spaced_job(
                "BACK AGAIN",
                mono(10.0),
                kit::pal::amber(),
                0.12,
            ));
            if w + galley.size().x + 40.0 < rect.width() {
                painter.galley(
                    pos2(
                        rect.right() - 12.0 - galley.size().x,
                        y - galley.size().y / 2.0,
                    ),
                    galley,
                    kit::pal::amber(),
                );
            }
        }
    }
    clicked
}

/// The thing being looked at: tried on, or where it would go.
fn closer(ui: &mut egui::Ui, item: Item, week: u64, today: &str, desk: &mut Desk) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 220.0), Sense::hover());
    kit::paint::neon_rect(
        ui.painter(),
        rect,
        1.0,
        kit::accent().gamma_multiply(0.5),
        0.2,
    );
    let painter = ui
        .painter()
        .with_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect()));
    try_on(&painter, rect, item, desk, shimmer(ui, desk));
    ui.add_space(space::M);
    ui.label(
        RichText::new(item.label())
            .font(text_strong(18.0))
            .color(kit::pal::warm_white()),
    );
    ui.label(
        RichText::new(about(item))
            .font(text(14.0))
            .color(kit::pal::text()),
    );
    ui.add_space(space::S);

    let save = desk.igloo.get();
    if !save.owned.contains(&item) {
        let short = Shells::from(price(item)).saturating_sub(save.shells);
        if !on_the_stall(item, week, today) {
            ui.label(
                RichText::new("Not for sale this week. Back Monday.").color(kit::pal::muted()),
            );
        } else if kit::primary_button(
            ui,
            &format!("Buy · {} shells", Shells::from(price(item)).short()),
            short == 0,
        ) {
            if desk.igloo.update(|s| rules::buy(s, item, week, today)) && item.is_worn() {
                put_on(desk.settings, item);
            }
        } else if short > 0 {
            ui.label(
                RichText::new(format!("{} more to go.", short.count())).color(kit::pal::muted()),
            );
        }
        return;
    }
    let on = in_use(item, desk);
    let label = match (item.is_worn(), on) {
        (true, true) => "Take it off",
        (true, false) => "Put it on",
        (false, true) => "Put it away",
        (false, false) => "Put it out",
    };
    if kit::secondary_button(ui, label, true) {
        if !item.is_worn() {
            desk.igloo.update(|s| rules::toggle(s, item));
        } else if on {
            desk.settings.update(|s| s.buddy.wear = None);
        } else {
            put_on(desk.settings, item);
        }
    }
    finish_row(ui, desk, Thing::Item(item));
    if item == Item::FloeColours && on {
        ui.add_space(space::S);
        let now = floe_color(desk.igloo.get(), &desk.dressed());
        ui.horizontal(|ui| {
            for glow in Glow::ALL {
                let color = art::glow_color(*glow);
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, color == now, glow.label())
                });
                ui.painter().rect_filled(rect.shrink(9.0), 0, color);
                if color == now || response.hovered() {
                    kit::paint::neon_rect(ui.painter(), rect.shrink(3.0), 1.0, color, 0.4);
                }
                if response
                    .on_hover_text(glow.label())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    desk.igloo.update(|s| s.floe = Some(*glow));
                }
            }
        });
    }
}

/// How it would look: the player's own buddy with it.
fn try_on(painter: &Painter, rect: Rect, item: Item, desk: &Desk, time: Option<f64>) {
    let thing = Thing::Item(item);
    let mut d = desk.dressed();
    let ground = rect.bottom() - 36.0;
    let line = |color| {
        kit::paint::neon_line(
            painter,
            vec![
                pos2(rect.left() + 16.0, ground + 1.5),
                pos2(rect.right() - 16.0, ground + 1.5),
            ],
            3.0,
            color,
        )
    };
    let stand = |d: &Dressed, x: f32, full: f32| {
        let size = full * d.relative_size();
        art::paint_stage(
            painter,
            d,
            buddy::standing(d, pos2(x, ground), size),
            full,
            Default::default(),
            None,
        );
    };
    let middle = rect.center().x;
    let igloo = |x: f32, w: f32| {
        let rect = Rect::from_min_size(
            pos2(x, ground - w * 183.0 / 404.0),
            vec2(w, w * 190.0 / 404.0),
        );
        art::paint_igloo(painter, rect, false);
        rect
    };
    match item {
        _ if item.is_worn() => {
            line(kit::pal::violet());
            d.wear = Some(item);
            d.hat = d.hat.filter(|h| !same_spot(*h, item));
            // Close up, whatever its age.
            d.stage = d.stage.max(Stage::Fledgling);
            // An aura reaches far over its buddy: smaller, so all of it fits.
            let close = if d.buddy.aura.is_some() { 118.0 } else { 150.0 };
            stand(&d, middle, close / d.relative_size());
        }
        Item::StringLights
        | Item::LanternRow
        | Item::AuroraLights
        | Item::IcicleLights
        | Item::PathLamps => {
            let place = igloo(rect.left() + 14.0, rect.width() - 80.0);
            finished(painter, desk, thing, time, |p| {
                igloo_art::paint_lights(p, item, place)
            });
            stand(&d, rect.right() - 40.0, 54.0);
        }
        _ if item.on_the_ground() => {
            line(kit::pal::violet());
            let down = match item {
                Item::FishingHole => 8.0,
                Item::IceRink => 11.0,
                _ => 1.0,
            };
            finished(painter, desk, thing, time, |p| {
                igloo_art::paint_corner(p, item, pos2(middle - 46.0, ground + down), 1.25)
            });
            stand(&d, middle + 74.0, 84.0);
        }
        Item::PaperStar => {
            let place = igloo(rect.left() + 14.0, rect.width() - 80.0);
            finished(painter, desk, thing, time, |p| {
                igloo_art::paint_paper_star(p, place, 1.0)
            });
            stand(&d, rect.right() - 40.0, 54.0);
        }
        Item::Kite => {
            line(kit::pal::violet());
            finished(painter, desk, thing, time, |p| {
                igloo_art::paint_kite(p, pos2(middle - 80.0, ground), 0.75, 0.0)
            });
            stand(&d, middle + 74.0, 84.0);
        }
        Item::FloeColours => {
            for (i, glow) in Glow::ALL.iter().enumerate() {
                let at = pos2(
                    rect.left() + rect.width() * (0.3 + 0.4 * (i % 2) as f32),
                    rect.top() + 74.0 + 84.0 * (i / 2) as f32,
                );
                igloo_art::paint_floe(
                    painter,
                    at,
                    92.0,
                    art::glow_color(*glow),
                    Default::default(),
                );
                art::paint_buddy(
                    painter,
                    &d,
                    buddy::standing(&d, at + vec2(0.0, -1.0), 52.0),
                    52.0,
                    Default::default(),
                );
            }
        }
        Item::CardBacks => {
            for (i, x) in [-58.0, 0.0, 58.0].into_iter().enumerate() {
                let card = Rect::from_center_size(
                    rect.center() + vec2(x, 6.0 * (i as f32 - 1.0).abs()),
                    igloo_art::CARD * 1.1,
                );
                let pose = kit::sprite::Pose {
                    angle: (i as f32 - 1.0) * 0.16,
                    ..Default::default()
                };
                igloo_art::paint_card_back(painter, card, true, pose);
            }
        }
        Item::IceChips => {
            line(kit::pal::violet());
            let chips = Rect::from_min_max(
                pos2(middle - 105.0, ground - 88.0),
                pos2(middle + 15.0, ground),
            );
            igloo_art::paint_item(painter, chips, item);
            stand(&d, middle + 74.0, 84.0);
        }
        Item::RunTrail => {
            line(kit::pal::violet());
            let foot = pos2(rect.right() - 74.0, ground);
            trail(
                painter,
                (0..40).map(|i| {
                    foot + vec2(
                        -34.0 - 5.0 * i as f32,
                        -24.0 - 34.0 * (i as f32 * 0.16).sin().max(0.0),
                    )
                }),
                1.0,
            );
            stand(&d, foot.x, 84.0);
        }
        _ => {
            let ground = ground - 14.0;
            // Antlers under a tall hat still stay in the frame.
            let full = ((ground - rect.top() - 10.0)
                / (kit::buddy3d::tall(&d) * d.relative_size()))
            .min(100.0);
            art::paint_stage(
                painter,
                &d,
                buddy::standing(&d, pos2(middle, ground), full * d.relative_size()),
                full,
                Default::default(),
                None,
            );
            let galley =
                painter.layout_no_wrap(desk.name(), text_strong(16.0), kit::pal::warm_white());
            let at = pos2(middle - galley.size().x / 2.0, ground + 8.0);
            name_frame(painter, Rect::from_min_size(at, galley.size()));
            painter.galley(at, galley, kit::pal::warm_white());
        }
    }
}

/// The bought frame around a name.
pub fn name_frame(painter: &Painter, name: Rect) {
    let outer = name.expand2(vec2(9.0, 5.0));
    kit::paint::neon_rect(painter, outer, 1.0, kit::pal::violet(), 0.4);
    painter.rect_stroke(
        outer.shrink(3.0),
        kit::radius::BUTTON,
        Stroke::new(1.0, kit::pal::mint().gamma_multiply(0.55)),
        egui::StrokeKind::Inside,
    );
}

/// Three glowing lines after something that moves; the points go from it
/// backwards. `k`: how big a unit is.
pub fn trail(painter: &Painter, points: impl Iterator<Item = Pos2>, k: f32) {
    let points: Vec<Pos2> = points.collect();
    for (dy, color) in [
        (-8.0, kit::pal::mint()),
        (0.0, art::glow_color(Glow::Cyan)),
        (8.0, kit::pal::violet()),
    ] {
        for (i, two) in points.windows(2).enumerate() {
            let alpha = 0.75 * (1.0 - i as f32 / points.len() as f32);
            let two = [two[0] + vec2(0.0, dy * k), two[1] + vec2(0.0, dy * k)];
            painter.line_segment(
                two,
                Stroke::new(5.0 * k, color.gamma_multiply(alpha * 0.25)),
            );
            painter.line_segment(two, Stroke::new(1.8 * k, color.gamma_multiply(alpha)));
        }
    }
}
