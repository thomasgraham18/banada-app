//! The buddy's own page: who it is, its numbers, how it grows (with a sneak
//! peek of what comes next), what helps it today, its achievements, hats
//! and moods. The timeline and the moods are the boards "Growing up" and
//! "One buddy, six moods" with the player's own buddy in them.

use super::*;
use crate::games::visits::{self, FRIENDS_FOR_A_HAT};
use crate::services::friends::Sent;
use crate::shell::wrapped::Shelf;
use banada_ui::format::thousands;
use growth::{helps, progress, Help};
use banada_core::village::Goal;
use banada_ui::village_art::{self, Piece};
use kit::sealed::{self, Signal};

/// A grown buddy's size on the timeline.
const ON_LINE: f32 = 76.0;
/// The portrait at the top of the page, and the level beside the traits.
const PORTRAIT: f32 = 224.0;
const LEVEL_WIDE: f32 = 196.0;
const TRAITS_WIDE: f32 = 540.0;
/// The level as a strip, where there is no room beside the traits.
const LEVEL_LOW: f32 = 84.0;
/// Narrower than this and the level goes under, and what was side by side
/// is one under another.
const NARROW_PAGE: f32 = 760.0;
/// Wider than this (a big or ultrawide window) and the day and the guestbook
/// are a column of their own on the right.
const WIDE_PAGE: f32 = 1100.0;
/// How many of the guestbook's lines are out until the rest are asked for.
const GUESTS_SHOWN: usize = 3;
const GAP: f32 = 16.0;
/// Under the last node, which only a Starborn buddy has.
const STARBORN_BRINGS: &str = "Four Elders, one evening. The sky kept a copy.";

/// The stops on the growth line.
fn growth_nodes(d: &Dressed) -> usize {
    Stage::ALL.len() + usize::from(d.night)
}
/// The ice around a stage nobody has seen yet, and how long it takes to
/// break: it strains, then bursts.
const ICE: f32 = 100.0;
const STRAIN: f32 = 1.1;
const BURST: f32 = 0.9;

/// The parts of the page.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Today,
    Story,
    Collection,
    About,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Today, Tab::Story, Tab::Collection, Tab::About];

    fn label(self) -> &'static str {
        match self {
            Tab::Today => "Today",
            Tab::Story => "Story",
            Tab::Collection => "Collection",
            Tab::About => "About",
        }
    }
}

/// The newest snow globes from Brick by Brick, if any Night has melted.
fn globes(ui: &mut egui::Ui, igloo: &IglooSave) -> Option<Nav> {
    let globes = &igloo.bricks.globes;
    if globes.is_empty() {
        return None;
    }
    ui.add_space(space::L);
    kit::section_label(ui, "Snow globes");
    ui.add_space(space::S);
    let fits = ((ui.available_width() / 64.0) as usize).max(1);
    let mut nav = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for globe in globes.iter().rev().take(fits) {
            let (rect, response) = ui.allocate_exact_size(vec2(56.0, 64.0), Sense::click());
            kit::brick_art::paint_globe(ui.painter(), rect);
            let with = if globe.friends.is_empty() { String::new() } else { format!(", with {}", globe.friends.join(", ")) };
            let words = format!("Winter {}: {}{with}", globe.night, kit::plural(globe.landmarks as usize, "landmark"));
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
            if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(words).clicked() {
                nav = Some(Nav::Go(Page::Bricks));
            }
        }
    });
    nav
}

impl BuddyUi {
    /// The page was left: a name not yet chosen is forgotten.
    pub fn left_page(&mut self) {
        self.all_guests = false;
        self.tab = Tab::Today;
        self.rename = None;
        self.thaw = None;
        self.rerolling = false;
    }

    /// `taken`: the animals other friends hold, once the site has said.
    /// `waving`: how a wave at a visit stands.
    #[allow(clippy::too_many_arguments)]
    pub fn page(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut SettingsStore,
        friends: &[Friend],
        taken: Option<&[Species]>,
        igloo: &IglooSave,
        shelf: Shelf,
        waving: &dyn Fn(&str) -> Option<Sent>,
    ) -> Option<Nav> {
        let mut nav = None;
        let dressed = of(settings.get());
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            kit::page_scroll(ui, |ui| {
                let save = settings.get().buddy.clone();
                let subtitle = format!("{} {}", lines::nature(&dressed.buddy), together(save.days));
                nav = games::header_with(ui, Page::Buddy, "Your buddy", &save.name, igloo, &games::Who::of(settings.get()), None);
                ui.horizontal_wrapped(|ui| {
                    let chosen = self.tab as usize;
                    if let Some(i) = kit::segmented(ui, Tab::ALL.map(Tab::label), chosen, [kit::accent(); 4], true) {
                        self.tab = Tab::ALL[i];
                        ui.ctx().request_repaint();
                    }
                    ui.add_space(space::M);
                    // Whole on a line of its own rather than broken across two.
                    ui.add(egui::Label::new(RichText::new(subtitle).font(text(15.0)).color(kit::pal::text_body())).wrap_mode(egui::TextWrapMode::Extend));
                });
                ui.add_space(space::M);
                match self.tab {
                    Tab::Today => {
                        let hidden = settings.get().appear_offline;
                        let alone = friends.is_empty() && settings.get().skip_usage_id;
                        let mut all = self.all_guests;
                        let mut visitors = |ui: &mut egui::Ui| {
                            let wave = guestbook(ui, &save.name, igloo, hidden, waving, &mut all);
                            if alone {
                                ui.add_space(space::M);
                                ui.label(RichText::new("Friends can't see your buddy. To change that, turn on \"Who uses Banada\" in Settings.").color(kit::pal::muted()));
                            }
                            wave
                        };
                        let width = ui.available_width();
                        if width >= WIDE_PAGE {
                            let right = (width * 0.3).clamp(340.0, 520.0);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = space::XL;
                                ui.vertical(|ui| {
                                    ui.set_width(width - right - space::XL);
                                    nav = self.who(ui, &dressed, settings, igloo, taken).or(nav.take());
                                    ui.add_space(space::M);
                                    self.growing_up(ui, &dressed, settings);
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(right);
                                    today(ui, &save);
                                    ui.add_space(space::L);
                                    nav = visitors(ui).or(nav.take());
                                });
                            });
                        } else {
                            nav = self.who(ui, &dressed, settings, igloo, taken).or(nav.take());
                            ui.add_space(space::M);
                            self.growing_up(ui, &dressed, settings);
                            ui.add_space(space::M);
                            if width < NARROW_PAGE {
                                today(ui, &save);
                                ui.add_space(space::L);
                                nav = visitors(ui).or(nav.take());
                            } else {
                                ui.columns(2, |columns| {
                                    today(&mut columns[0], &save);
                                    nav = visitors(&mut columns[1]).or(nav.take());
                                });
                            }
                        }
                        self.all_guests = all;
                    }
                    Tab::Story => its_story(ui, &save.name, dressed.buddy.species, &save.memories),
                    Tab::Collection => {
                        crate::shell::games::room::shelf::row(ui, &self.talk.holds);
                        nav = keepsakes(ui, shelf, &dressed, &settings.get().buddy, igloo.bricks.book_closed.as_deref()).or(nav.take());
                        goal_keepsakes(ui, igloo, &dressed);
                        hats(ui, &dressed, settings);
                        ui.add_space(space::XXL);
                        achievements(ui, &save, igloo);
                        nav = globes(ui, igloo).or(nav.take());
                    }
                    Tab::About => {
                        self.moods(ui, &dressed);
                        ui.add_space(space::XXL);
                        let found = format!(
                            "{0}'s face is by the Windows clock. An amber dot on it means an update is waiting.\n\
                             Can't see it? Click the ^ arrow by the clock, then drag {0} out.",
                            save.name
                        );
                        kit::dashed_note(ui, "Icon by the clock", &found);
                    }
                }
            });
        });
        nav
    }

    /// The one reroll: another free animal, and the player keeps either one.
    /// Gone for good once chosen.
    fn reroll(&mut self, ui: &mut egui::Ui, d: &Dressed, settings: &mut SettingsStore, taken: Option<&[Species]>) {
        let save = &settings.get().buddy;
        // Somebody who picked from three shapes has had their say.
        if save.chosen {
            return;
        }
        let name = save.name.clone();
        match save.reroll {
            Some(Reroll { done: true, .. }) => {}
            Some(Reroll { offer, .. }) => {
                ui.add_space(space::XL);
                kit::section_label(ui, "Which one is yours?");
                ui.add_space(space::XS);
                let words = format!("Keep either one as {name}. The other goes back for somebody else, and this can't be done again.");
                ui.label(RichText::new(words).font(text(15.0)).color(kit::pal::text()));
                ui.add_space(space::S);
                let new = Dressed { buddy: Buddy { species: offer, ..d.buddy }, ..*d };
                let mut choice = None;
                ui.horizontal_wrapped(|ui| {
                    for (who, is_new) in [(d, false), (&new, true)] {
                        ui.vertical(|ui| {
                            ui.set_width(200.0);
                            let (rect, _) = ui.allocate_exact_size(vec2(200.0, 130.0), Sense::hover());
                            let size = 110.0 * (0.4 + 0.6 * who.relative_size().min(1.0));
                            art::paint_buddy(ui.painter(), who, rect.center_bottom() - vec2(0.0, 6.0), size, Pose::default());
                            let animal = who.buddy.species.label();
                            let line = if is_new { format!("New: {animal}") } else { format!("Now: {animal}") };
                            ui.label(RichText::new(line).color(kit::pal::muted()));
                            if kit::secondary_button(ui, &format!("Keep the {}", animal.to_lowercase()), true) {
                                choice = Some(is_new);
                            }
                        });
                        ui.add_space(space::L);
                    }
                });
                if let Some(is_new) = choice {
                    settings.update(|s| {
                        let save = &mut s.buddy;
                        save.reroll = Some(Reroll { offer, done: true });
                        if is_new {
                            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                            save.made = Made { at: now.max(save.made.at + 1), buddy: Some(new.buddy), ..save.made };
                        }
                    });
                    ui.ctx().request_repaint();
                }
            }
            None => {
                // Only with the site's word on what is free, and only when it
                // will hear of it (usage on).
                let Some(taken) = taken.filter(|_| !settings.get().skip_usage_id) else { return };
                let offer = Species::reroll(&seed(settings.get()), d.buddy.species, taken);
                ui.add_space(space::M);
                let Some(offer) = offer else {
                    ui.label(RichText::new("No other animal is free to try right now.").color(kit::pal::muted()));
                    return;
                };
                if !self.rerolling {
                    if kit::small_button(ui, "Not your animal? Try another", true) {
                        self.rerolling = true;
                    }
                    return;
                }
                let words = format!(
                    "You get this once, ever. You'll see one other animal next to {name} and keep whichever you like."
                );
                ui.label(RichText::new(words).font(text(15.0)).color(kit::pal::text()));
                ui.add_space(space::XS);
                ui.horizontal(|ui| {
                    if kit::secondary_button(ui, "Show me", true) {
                        settings.update(|s| s.buddy.reroll = Some(Reroll { offer, done: false }));
                        self.rerolling = false;
                        ui.ctx().request_repaint();
                    }
                    if kit::small_button(ui, "Not now", true) {
                        self.rerolling = false;
                    }
                });
            }
        }
    }

    /// Its portrait, as it feels now, beside its traits and numbers.
    fn who(&mut self, ui: &mut egui::Ui, d: &Dressed, settings: &mut SettingsStore, igloo: &IglooSave, taken: Option<&[Species]>) -> Option<Nav> {
        let save = settings.get().buddy.clone();
        let width = ui.available_width();
        let left = 250.0_f32.min(width * 0.4);
        // The level is beside the traits, or under them where that is tight.
        let beside = width >= NARROW_PAGE;
        let level = games::Who::of(settings.get()).opened.has(Page::Levels);
        // Never so wide that the level strays from the traits it stands beside.
        let middle = (width - left - space::L - if beside && level { LEVEL_WIDE + space::L } else { 0.0 }).min(TRAITS_WIDE);
        let moves = self.moves();
        let mut press = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (rect, _) = ui.allocate_exact_size(vec2(left, PORTRAIT), Sense::hover());
            let ground = rect.bottom() - 52.0;
            // Smaller while young, but never lost in its frame.
            let size = 126.0 * (0.4 + 0.6 * d.relative_size().min(1.0));
            let full = size / d.relative_size();
            let asleep = self.asleep();
            let line = [pos2(rect.left() + 20.0, ground + 1.5), pos2(rect.right() - 20.0, ground + 1.5)];
            if let Mood::Installing(done) = self.mood {
                ui.painter().line_segment(line, Stroke::new(3.0, kit::look().track));
                let end = line[0].lerp(line[1], done.unwrap_or(0.0).clamp(0.0, 1.0));
                if end.x > line[0].x {
                    kit::paint::neon_line(ui.painter(), vec![line[0], end], 3.0, kit::pal::cyan());
                }
            } else {
                kit::paint::neon_line(ui.painter(), line.to_vec(), 3.0, kit::pal::violet());
            }
            let x = rect.center().x - 12.0;
            let mut pose = Pose { alpha: if asleep { 0.85 } else { 1.0 }, ..Pose::default() };
            let time = ui.input(|i| i.time);
            let moves = self.moves() && kit::smooth::watched(ui.ctx());
            #[cfg(debug_assertions)]
            let moves = moves || self.preview_jam || self.preview_habit.is_some();
            let mut act = Act::default();
            if moves && self.jams() {
                act = jam::act(time, d, size);
                (pose.angle, pose.scale, pose.flip) = (act.angle, act.scale, act.away);
                ui.ctx().request_repaint_after(Duration::from_secs_f64(act.next));
            } else if moves && self.mood == Mood::UpToDate && !asleep {
                act = self.act(time, d, size);
                (pose.angle, pose.scale, pose.flip, pose.play) = (act.angle, act.scale, act.turned, act.play);
                ui.ctx().request_repaint_after(Duration::from_secs_f64(act.next));
            } else if moves {
                // On the spot: the line under it is too short for a walk.
                pose.play = self.act(time, d, size).play;
            }
            // Inside its frame, and off the words under the line.
            let inside = ui.painter().with_clip_rect(rect.shrink(1.0).with_max_y(ground + 3.0).intersect(ui.clip_rect()));
            let extra = |under: bool| {
                if let Some(extra) = act.extra.filter(|e| matches!(e, potter::Extra::Angel(_)) == under) {
                    potter::paint(&inside, extra, pos2(x, ground), pos2(x + act.x, ground), size, act.turned);
                }
            };
            extra(true);
            art::paint_stage(&inside, d, standing(d, pos2(x + act.x, ground - act.lift), size), full, pose, alive(ui, d, moves));
            extra(false);
            if self.jams() {
                jam::paint_notes(&inside, d, pos2(x, ground), size, moves.then_some(time));
            }
            paint_prop(ui.painter(), self.mood, self.visitor.as_ref(), pos2(x, ground), size, 1.0, asleep);
            let (mood, color) = self.mood.on_the_board();
            centred(ui.painter(), pos2(rect.center().x, ground + 19.0), mood, 12.0, color, 0.18);
            let age = format!("{} · day {}", d.age_name(), save.days.max(1));
            centred(ui.painter(), pos2(rect.center().x, ground + 37.0), &age, 11.0, kit::pal::muted(), 0.14);

            ui.add_space(space::L);
            ui.vertical(|ui| {
                ui.set_width(middle);
                kit::section_label(ui, "Traits");
                ui.add_space(space::XS);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    let b = &d.buddy;
                    let (glow, accent) = (art::glow_color(b.glow), art::glow_color(b.accent));
                    kit::tag(ui, b.species.label(), kit::pal::cyan());
                    kit::tag(ui, &format!("{} glow", b.glow.label()), glow);
                    if d.stage == Stage::Hatchling {
                        kit::tag(ui, "Second colour: not yet", kit::pal::muted());
                    } else {
                        kit::tag(ui, &format!("{} accent", b.accent.label()), accent);
                    }
                    kit::tag(ui, b.temper.label(), kit::pal::violet());
                    if let Some(aura) = &b.aura {
                        kit::tag(ui, &format!("Aura · {}", aura.shape.label()), kit::pal::mint());
                    }
                });
                ui.add_space(space::M);
                self.name_picker(ui, settings, 5);
                self.reroll(ui, d, settings, taken);
                ui.add_space(space::M);
                numbers(ui, &save);
            });
            if beside && level {
                ui.add_space(space::L);
                let (rect, _) = ui.allocate_exact_size(vec2(LEVEL_WIDE, PORTRAIT), Sense::hover());
                press = games::level_card(ui, rect, igloo, moves);
            }
        });
        if !beside && level {
            ui.add_space(space::M);
            let (rect, _) = ui.allocate_exact_size(vec2(width, LEVEL_LOW), Sense::hover());
            press = games::level_card(ui, rect, igloo, moves);
        }
        press.map(|press| match press {
            games::LevelPress::Buy => Nav::LevelUp,
            games::LevelPress::Open => Nav::Go(Page::Levels),
        })
    }

    /// The "Growing up" board: its four stages on a line, lit as far as it
    /// is. What comes after the next one is sealed in ice (`kit::sealed`).
    fn growing_up(&mut self, ui: &mut egui::Ui, d: &Dressed, settings: &mut SettingsStore) {
        let save = &settings.get().buddy.clone();
        let points = growth::total(save);
        // A Starborn one has grown all the way, and has one node more.
        let d = &Dressed { stage: if d.night { Stage::Elder } else { d.stage }, ..*d };
        let nodes = growth_nodes(d);
        let next = d.stage.next();
        let words = match next {
            // The last stage is days alone: nothing makes it come sooner.
            Some(next) if next == Stage::Elder => format!(
                "{} is growing into it: {} to go. This one only takes time.",
                next.name(d.buddy.species),
                kit::plural(lineup::days_until(next, save.days, points), "day")
            ),
            Some(next) => format!(
                "{} of {} points to {}. That takes {} at most, less if you do things together.",
                thousands(points),
                thousands(next.from_points().max(points)),
                next.name(d.buddy.species),
                kit::plural(lineup::days_until(next, save.days, points), "day")
            ),
            None => format!("{} points, and as grown up as a buddy gets.", thousands(points)),
        };
        ui.horizontal_wrapped(|ui| {
            kit::section_label(ui, "Growing up");
            ui.add_space(space::M);
            ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::text()));
        });
        ui.add_space(space::XS);

        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 134.0), Sense::hover());
        let column = rect.width() / nodes as f32;
        let middle = |i: usize| rect.left() + column * (i as f32 + 0.5);
        let ground = rect.bottom() - 30.0;
        let line = rect.bottom() - 10.0;
        let painter = ui.painter();
        painter.hline(rect.x_range(), line, Stroke::new(2.0, kit::look().track));
        let here = Stage::ALL.iter().position(|s| *s == d.stage).unwrap_or(0);
        // A Starborn one has no ice left.
        let seen = if d.night { here } else { usize::from(save.seen_stage).min(here) };
        let moves = self.moves();
        if seen < here && self.thaw.is_none() && ui.is_rect_visible(rect.shrink2(vec2(0.0, 60.0))) {
            // Once only, and only when it can be seen.
            settings.update(|s| s.buddy.seen_stage = here as u8);
            self.thaw = moves.then(|| (seen, Instant::now()));
        }
        let (from, since) = self.thaw.map_or((seen, 0.0), |(from, at)| (from, at.elapsed().as_secs_f32()));
        // Debug builds: `strain`, `burst` and `crack` hold a moment for a picture.
        #[cfg(debug_assertions)]
        let (from, since) = match () {
            _ if previews("strain") => (0, STRAIN * 0.95),
            _ if previews("burst") => (0, STRAIN + BURST * 0.25),
            _ => (from, since),
        };
        // Animations off: it is simply open.
        let from = if moves { from } else { here };
        let ices: [Ice; 4] = std::array::from_fn(|i| ice(i, here, from, since));
        let time = ui.input(|i| i.time);
        let alive = moves && kit::smooth::watched(ui.ctx());
        let signals: [Signal; 4] = std::array::from_fn(|i| if alive { Signal::at(i as u32, time) } else { Signal::still(i as u32) });
        if ui.is_rect_visible(rect) {
            if ices.iter().any(|i| matches!(i, Ice::Burst(_)) || matches!(i, Ice::Sealed(s) if *s > 0.0)) {
                ui.ctx().request_repaint();
            } else if alive && ices.iter().any(|i| *i != Ice::Open) {
                let next = signals.iter().map(|s| s.next()).fold(1.0, f64::min);
                ui.ctx().request_repaint_after(Duration::from_secs_f64(next));
            }
        }
        let lit = match next {
            Some(next) => {
                let (from, to) = (d.stage.from_points(), next.from_points());
                // As far as whichever is further behind: the points or the days.
                let by_points = points.saturating_sub(from) as f32 / (to - from) as f32;
                let (from_day, to_day) = (d.stage.least_days(), next.least_days());
                let by_days = if to_day > from_day {
                    save.days.saturating_sub(from_day) as f32 / (to_day - from_day) as f32
                } else {
                    1.0
                };
                let along = by_points.min(by_days).clamp(0.0, 1.0);
                egui::lerp(middle(here)..=middle(here + 1), along)
            }
            None => rect.right(),
        };
        kit::paint::neon_line(painter, vec![pos2(rect.left(), line), pos2(lit, line)], 2.0, kit::accent());
        moment_marks(ui, save.days, points, line, middle);
        // The hat it will wear once it can.
        let hat = save.wearing.filter(|h| save.hats.contains(h));
        for (i, stage) in Stage::ALL.into_iter().enumerate() {
            let block = Rect::from_center_size(pos2(middle(i), ground - ICE * 0.42), Vec2::splat(ICE));
            let (now, alpha) = match ices[i] {
                Ice::Sealed(strain) => {
                    let hover = ui.interact(block, ui.scope_id().with(("ice", i)), Sense::hover());
                    let crack = ui.ctx().animate_bool_with_time(hover.id, hover.hovered(), 0.35);
                    #[cfg(debug_assertions)]
                    let crack = if previews("crack") { 1.0 } else { crack };
                    sealed::paint_frozen(painter, d.buddy, block, signals[i], crack, strain);
                    hover.on_hover_text(if i == here + 2 {
                        format!("The ice breaks when {} grows up", save.name)
                    } else {
                        "Frozen solid. Something is moving in there.".to_owned()
                    });
                    (false, 0.0)
                }
                Ice::Burst(t) => {
                    sealed::paint_burst(painter, block, t);
                    (true, t)
                }
                Ice::Open => (true, 1.0),
            };
            if now {
                let then = Dressed { stage, hat: hat.filter(|_| stage > Stage::Hatchling), night: false, ..*d };
                let alpha = alpha * if i <= here { 1.0 } else { 0.75 };
                let size = ON_LINE * then.relative_size();
                let pose = Pose { alpha, ..Pose::default() };
                art::paint_stage(painter, &then, standing(&then, pos2(middle(i), ground), size), ON_LINE, pose, None);
            }
            let color = if i <= here { kit::pal::mint() } else if i == here + 1 { kit::pal::amber() } else { kit::pal::muted() };
            painter.circle_filled(pos2(middle(i), line), 7.0, kit::look().ground);
            kit::paint::neon_circle(painter, pos2(middle(i), line), 7.0, 2.0, color);
            if i == here && !d.night {
                painter.circle_filled(pos2(middle(i), line), 3.5, color);
            }
        }
        if d.night {
            let at = pos2(middle(4), line);
            let size = ON_LINE * d.relative_size();
            let hatted = Dressed { hat: hat.or(d.hat), ..*d };
            art::paint_stage(painter, &hatted, standing(&hatted, pos2(at.x, ground), size), ON_LINE, Pose::default(), None);
            painter.circle_filled(at, 7.0, kit::look().ground);
            kit::paint::neon_circle(painter, at, 7.0, 2.0, kit::pal::mint());
            painter.circle_filled(at, 3.5, kit::pal::mint());
        }
        ui.add_space(space::S);
        ui.columns(nodes, |columns| {
            if let Some(ui) = columns.get_mut(4) {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(RichText::new("Starborn").font(text_strong(17.0)).color(kit::pal::warm_white()));
                    kit::mono_label(ui, "Now", 11.0, kit::pal::mint(), 0.18);
                    ui.label(RichText::new(STARBORN_BRINGS).font(text(13.0)).color(kit::pal::text()));
                });
            }
            for (i, (ui, stage)) in columns.iter_mut().zip(Stage::ALL).enumerate() {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    if matches!(ices[i], Ice::Sealed(_)) {
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
                        sealed::paint_name(ui.painter(), rect.center(), 16.0, signals[i]);
                        kit::mono_label(ui, &format!("{} points", thousands(stage.from_points())), 11.0, kit::pal::muted(), 0.18);
                        ui.label(RichText::new("No signal.").font(text(13.0)).color(kit::pal::muted()));
                        return;
                    }
                    ui.label(RichText::new(stage.name(d.buddy.species)).font(text_strong(17.0)).color(kit::pal::warm_white()));
                    let (when, color) = if i < here || d.night {
                        ("Been there".to_owned(), kit::pal::mint())
                    } else if i == here {
                        ("Now".to_owned(), kit::pal::mint())
                    } else {
                        ("Sneak peek".to_owned(), kit::pal::amber())
                    };
                    kit::mono_label(ui, &when, 11.0, color, 0.18);
                    ui.label(RichText::new(stage.brings()).font(text(13.0)).color(kit::pal::text()));
                });
            }
        });
    }

    /// The moods board, with this buddy. The one it is in now is lit.
    fn moods(&self, ui: &mut egui::Ui, d: &Dressed) {
        kit::section_label(ui, "One buddy, six moods");
        ui.add_space(space::S);
        let all = [Mood::UpToDate, Mood::Update(1), Mood::Installing(Some(0.43)), Mood::ServerAsleep, Mood::FriendIn, Mood::Broke];
        // Its words need the grown-up look: a hatchling's props would cover it.
        let grown = Dressed { stage: d.stage.max(Stage::Fledgling), ..*d };
        let size = 88.0;
        tiles(ui, &all, 170.0, 186.0, |ui, rect, mood| {
            let now = std::mem::discriminant(mood) == std::mem::discriminant(&self.mood);
            let (name, color) = mood.on_the_board();
            let painter = ui.painter();
            if now {
                kit::paint::neon_rect(painter, rect, 1.0, color, 0.4);
            } else {
                painter.rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
            }
            let ground = rect.top() + 112.0;
            let x = rect.left() + rect.width() * 0.42;
            let play = match mood {
                Mood::Installing(_) => kit::sprite::Play::Walk,
                Mood::FriendIn => kit::sprite::Play::Wave,
                Mood::Broke => kit::sprite::Play::Shiver,
                Mood::Update(_) => kit::sprite::Play::Happy,
                _ => kit::sprite::Play::Idle,
            };
            art::paint_buddy(painter, &grown, standing(&grown, pos2(x, ground), size), size, Pose { play: Some((play, 0.4)), ..Pose::default() });
            paint_prop(painter, *mood, self.visitor.as_ref(), pos2(x, ground), size, 0.75, false);
            if let Mood::Installing(Some(done)) = mood {
                let (from, to) = (pos2(rect.left() + 18.0, ground + 8.0), pos2(rect.right() - 18.0, ground + 8.0));
                painter.line_segment([from, to], Stroke::new(3.0, kit::look().track));
                kit::paint::neon_line(painter, vec![from, from.lerp(to, *done)], 3.0, kit::pal::cyan());
            }
            let at = pos2(rect.left() + 14.0, rect.top() + 130.0);
            let galley = painter.layout_job(kit::spaced_job(&name.to_uppercase(), kit::mono(11.0), color, 0.12));
            painter.galley(at, galley, color);
            let what = painter.layout(mood.explained().to_owned(), text(13.0), kit::pal::text(), rect.width() - 24.0);
            painter.galley(at + vec2(0.0, 20.0), what, kit::pal::text());
        });
        ui.add_space(space::XS);
        ui.label(RichText::new("It sleeps when it's late, or when you've been away from the window a while.").color(kit::pal::muted()));
    }
}

impl Mood {
    /// Its name on the moods board, and its colour there.
    fn on_the_board(self) -> (&'static str, Color32) {
        match self {
            Mood::UpToDate => ("All up to date", kit::pal::mint()),
            Mood::Update(_) => ("Update waiting", kit::pal::amber()),
            Mood::Installing(_) => ("Installing", kit::pal::cyan()),
            Mood::ServerAsleep => ("Server is off", kit::pal::amber()),
            Mood::FriendIn => ("Friend came in", kit::pal::violet()),
            Mood::Broke => ("Something broke", kit::pal::amber()),
        }
    }

    fn explained(self) -> &'static str {
        match self {
            Mood::UpToDate => "Pottering by the door. Nothing needs you.",
            Mood::Update(_) => "Turns up with a parcel and waits politely.",
            Mood::Installing(_) => "Paces the progress line until it is done.",
            Mood::ServerAsleep => "Holds a lantern and carries on as ever.",
            Mood::FriendIn => "Waves when someone else opens Banada.",
            Mood::Broke => "Looks worried and offers to send a report.",
        }
    }
}

/// A small diamond on the growing-up line for each moment: filled once
/// reached (its name on hover), else a "?" that tells nothing. `middle`:
/// where a stage is.
fn moment_marks(ui: &egui::Ui, days: u32, points: u32, line: f32, middle: impl Fn(usize) -> f32) {
    let painter = ui.painter();
    for (n, moment) in Moment::ALL.into_iter().enumerate() {
        let at = moment.from_points();
        let stage = Stage::at(at);
        let Some(next) = stage.next() else { continue };
        let along = (at - stage.from_points()) as f32 / (next.from_points() - stage.from_points()) as f32;
        let i = Stage::ALL.iter().position(|s| *s == stage).unwrap_or(0);
        let at = pos2(egui::lerp(middle(i)..=middle(i + 1), along), line);
        let reached = moment.is_reached(days, points);
        let r = if reached { 6.0 } else { 9.0 };
        let corners = vec![at - vec2(r, 0.0), at - vec2(0.0, r), at + vec2(r, 0.0), at + vec2(0.0, r)];
        if reached {
            painter.add(egui::Shape::convex_polygon(corners, kit::accent(), Stroke::NONE));
        } else {
            painter.add(egui::Shape::convex_polygon(corners, kit::look().ground, Stroke::new(1.0, kit::pal::muted())));
            painter.text(at, Align2::CENTER_CENTER, "?", kit::mono(10.0), kit::pal::muted());
        }
        let words = if reached { moment.label() } else { "Something small, later." };
        let response = ui.interact(Rect::from_center_size(at, Vec2::splat(20.0)), ui.scope_id().with(("moment", n)), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
        response.on_hover_text(words);
    }
}

/// "22 Dec 2026", from "2026-12-22".
pub(in crate::shell) fn day_words(day: &str) -> Option<String> {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut parts = day.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?.parse::<usize>().ok()?, parts.next()?.parse::<u32>().ok()?);
    Some(format!("{day} {} {year}", MONTHS.get(month.checked_sub(1)?)?))
}

/// What its moments left it: a drawing each, its name and the day it came.
fn moment_keepsakes(ui: &mut egui::Ui, d: &Dressed, save: &crate::services::settings::BuddySave, reached: &[Moment]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        for &moment in reached {
            let (rect, response) = ui.allocate_exact_size(vec2(120.0, 84.0), Sense::hover());
            let painter = ui.painter();
            igloo_art::paint_moment(painter, Rect::from_center_size(rect.center_top() + vec2(0.0, 22.0), vec2(60.0, 44.0)), moment, d);
            painter.text(rect.center_top() + vec2(0.0, 56.0), Align2::CENTER_CENTER, moment.label(), text_strong(13.0), kit::pal::warm_white());
            let day = save.memories.moments.iter().find(|m| m.kind == "moment" && m.detail == moment.word()).and_then(|m| day_words(&m.day));
            if let Some(day) = &day {
                painter.text(rect.center_top() + vec2(0.0, 74.0), Align2::CENTER_CENTER, day, text(12.0), kit::pal::muted());
            }
            let words = day.map_or_else(|| moment.label().to_owned(), |day| format!("{}, {day}", moment.label()));
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        }
    });
}

/// The "Founding friend" stamp, a tile for each year kept, and what its
/// moments left it.
fn keepsakes(ui: &mut egui::Ui, shelf: Shelf, d: &Dressed, save: &crate::services::settings::BuddySave, ledger: Option<&str>) -> Option<Nav> {
    let reached: Vec<Moment> = Moment::reached(save.days, growth::total(save)).collect();
    let years = shelf.founding || shelf.winter || shelf.running.is_some();
    if !years && reached.is_empty() && ledger.is_none() {
        return None;
    }
    let mut nav = None;
    kit::section_label(ui, "Keepsakes");
    ui.add_space(space::S);
    if years {
        ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        if shelf.founding {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(120.0), Sense::hover());
            art::paint_stamp(ui.painter(), rect);
            response.on_hover_text("Founding friend, winter 2026: for everyone who was here before 2027.");
        }
        let running = shelf.running.map(|(year, days)| {
            let words = format!("Still being written: {} so far", kit::plural(days as usize, "day"));
            (year, words)
        });
        let count = usize::from(shelf.winter) + usize::from(running.is_some());
        if count == 0 {
            return;
        }
        let width = ((ui.available_width() - GAP * (count - 1) as f32) / count as f32).min(300.0);
        if shelf.winter && tile(ui, width, "2026", "The First Winter", true) {
            nav = Some(Nav::Keepsake);
        }
        if let Some((year, words)) = running {
            tile(ui, width, &year.to_string(), &words, false);
        }
        });
    }
    if !reached.is_empty() {
        if years {
            ui.add_space(space::M);
        }
        moment_keepsakes(ui, d, save, &reached);
    }
    if let Some(day) = ledger {
        if years || !reached.is_empty() {
            ui.add_space(space::M);
        }
        let (rect, response) = ui.allocate_exact_size(vec2(120.0, 84.0), Sense::hover());
        games::paint_ledger(ui.painter(), Rect::from_center_size(rect.center_top() + vec2(0.0, 22.0), vec2(60.0, 44.0)));
        ui.painter().text(rect.center_top() + vec2(0.0, 56.0), Align2::CENTER_CENTER, "Mr. Walrus's ledger", text_strong(13.0), kit::pal::warm_white());
        let day = day_words(day).unwrap_or_default();
        ui.painter().text(rect.center_top() + vec2(0.0, 74.0), Align2::CENTER_CENTER, &day, text(12.0), kit::pal::muted());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Mr. Walrus's ledger, {day}")));
    }
    ui.add_space(space::XL);
    nav
}

/// A small drawing of each thing the group raised with this player's help.
fn goal_keepsakes(ui: &mut egui::Ui, igloo: &IglooSave, d: &Dressed) {
    let kept = &igloo.village.keepsakes;
    if kept.is_empty() {
        return;
    }
    kit::section_label(ui, "Raised together");
    ui.add_space(space::S);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        for goal in kept {
            let (rect, response) = ui.allocate_exact_size(vec2(150.0, 120.0), Sense::hover());
            painter_tile(ui.painter(), rect, *goal, d);
            response.on_hover_text(format!("You helped raise {}.", goal.label()));
        }
    });
    ui.add_space(space::XL);
}

fn painter_tile(painter: &egui::Painter, rect: Rect, goal: Goal, d: &Dressed) {
    painter.rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
    let picture = Rect::from_center_size(pos2(rect.center().x, rect.top() + 50.0), Vec2::splat(88.0));
    village_art::paint_fit(painter, Piece::Goal(goal), picture, art::glow_color(d.buddy.glow));
    centred(painter, pos2(rect.center().x, rect.bottom() - 16.0), goal.label(), 10.0, kit::pal::text_body(), 0.1);
}

/// One year on the shelf. `open`: it has a postcard to look at. True when clicked.
fn tile(ui: &mut egui::Ui, width: f32, year: &str, words: &str, open: bool) -> bool {
    let sense = if open { Sense::click() } else { Sense::hover() };
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, 76.0), sense);
    if open {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    }
    let painter = ui.painter();
    let color = if open { kit::pal::amber() } else { kit::pal::muted() };
    let lit = response.hovered() || response.has_focus();
    if open {
        kit::paint::neon_rect(painter, rect, 1.0, color.gamma_multiply(if lit { 1.0 } else { 0.6 }), 0.3);
    } else {
        painter.rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
    }
    let at = rect.min + vec2(14.0, 14.0);
    let galley = painter.layout_job(kit::spaced_job(year, kit::mono(11.0), color, 0.2));
    painter.galley(at, galley, color);
    let color = if open { kit::pal::warm_white() } else { kit::pal::text_body() };
    let galley = painter.layout(words.to_owned(), text_strong(14.0), color, rect.width() - 28.0);
    painter.galley(at + vec2(0.0, 20.0), galley, color);
    response.clicked()
}

fn together(days: u32) -> String {
    match days {
        0 | 1 => "This is your first day together.".to_owned(),
        n => format!("{n} days together so far."),
    }
}

/// Small mono capitals around a point.
fn centred(painter: &egui::Painter, at: Pos2, words: &str, size: f32, color: Color32, spacing: f32) {
    let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), kit::mono(size), color, spacing));
    painter.galley(at - galley.size() / 2.0, galley, color);
}

/// Equal boxes, as many in a row as fit.
fn tiles<T>(ui: &mut egui::Ui, items: &[T], min: f32, height: f32, mut draw: impl FnMut(&mut egui::Ui, Rect, &T)) {
    let width = ui.available_width();
    let fit = (((width + GAP) / (min + GAP)) as usize).clamp(1, items.len().max(1));
    // No lonely last box: 6 go in rows of 6, 3, 2.
    let per_row = (1..=fit).rev().find(|n| items.len().is_multiple_of(*n)).unwrap_or(fit);
    let each = (width - GAP * (per_row - 1) as f32) / per_row as f32;
    let rows = items.len().div_ceil(per_row);
    let (all, _) = ui.allocate_exact_size(vec2(width, rows as f32 * (height + GAP) - GAP), Sense::hover());
    for (i, item) in items.iter().enumerate() {
        let at = all.min + vec2((i % per_row) as f32 * (each + GAP), (i / per_row) as f32 * (height + GAP));
        draw(ui, Rect::from_min_size(at, vec2(each, height)), item);
    }
}

fn numbers(ui: &mut egui::Ui, save: &crate::services::settings::BuddySave) {
    let played = if save.played < 60 { format!("{} min", save.played) } else { format!("{} h", save.played / 60) };
    let all = [
        (save.days.max(1).to_string(), "Days together"),
        (thousands(save.brought), "Packs and updates"),
        (played, "Played"),
        (crate::shell::wrapped::metres(save.best), "Best slide"),
        (thousands(save.fish), "Fish caught"),
        (thousands(save.slides), "Slides"),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::L, space::XS);
        for (value, what) in all {
            // One piece, so that a number is never parted from its words.
            let mut job = egui::text::LayoutJob::default();
            job.append(&value, 0.0, egui::TextFormat::simple(text_strong(17.0), kit::pal::warm_white()));
            job.append(what, 6.0, egui::TextFormat::simple(text(13.0), kit::pal::muted()));
            ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
        }
    });
}

#[cfg(debug_assertions)]
fn previews(word: &str) -> bool {
    std::env::var("BANADA_BUDDY_PREVIEW").is_ok_and(|v| v.split_whitespace().any(|w| w == word))
}

/// What a stage on the timeline looks like: seen, or its ice (0 to 1:
/// straining) or the pieces of it (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ice {
    Open,
    Sealed(f32),
    Burst(f32),
}

/// Stage `i` for a buddy at stage `here` whose page was last seen at `seen`,
/// `since` seconds ago. The next stage is a sneak peek; what follows is sealed.
fn ice(i: usize, here: usize, seen: usize, since: f32) -> Ice {
    if i > here + 1 {
        Ice::Sealed(0.0)
    } else if i <= seen + 1 || since >= STRAIN + BURST {
        Ice::Open
    } else if since < STRAIN {
        Ice::Sealed(since / STRAIN)
    } else {
        Ice::Burst((since - STRAIN) / BURST)
    }
}

/// What helps it grow today, and what already did.
fn today(ui: &mut egui::Ui, save: &crate::services::settings::BuddySave) {
    use banada_core::buddy::{DAY_POINTS, EXTRA_A_DAY};
    ui.vertical(|ui| {
        let got = DAY_POINTS + save.today_extra;
        kit::progress_line(
            ui,
            "Growing today",
            &format!("{got} of {} points", DAY_POINTS + EXTRA_A_DAY),
            got as f32 / (DAY_POINTS + EXTRA_A_DAY) as f32,
            ui.available_width(),
            false,
        );
        for help in helps(save) {
            help_row(ui, &help);
        }
        ui.label(
            RichText::new(format!(
                "Each thing counts once a day, and doing things adds up to {EXTRA_A_DAY} points a day. {} never shrinks and has no streaks to lose.",
                save.name
            ))
            .color(kit::pal::muted()),
        );
    });
}

fn help_row(ui: &mut egui::Ui, help: &Help) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let painter = ui.painter();
    let full = help.of > 0 && help.done >= help.of;
    let y = rect.center().y;
    let points = painter.layout_job(kit::spaced_job(&format!("+{}", help.points), kit::mono(12.0), kit::pal::mint(), 0.1));
    painter.galley(pos2(rect.left(), y - points.size().y / 2.0), points, kit::pal::mint());
    let (state, color) = match (help.done, help.of) {
        (0, _) => ("Not yet", kit::pal::muted()),
        (_, _) if full => ("Done", kit::pal::mint()),
        _ => ("Counted", kit::pal::mint()),
    };
    let words = if help.done > 1 { format!("{state} {}x", help.done) } else { state.to_owned() };
    let state = painter.layout_job(kit::spaced_job(&words.to_uppercase(), kit::mono(11.0), color, 0.12));
    let width = state.size().x;
    painter.galley(pos2(rect.right() - width, y - state.size().y / 2.0), state, color);
    let color = if full { kit::pal::muted() } else { kit::pal::text() };
    kit::paint::text_elided(painter, pos2(rect.left() + 44.0, y), help.words, text(14.0), color, rect.width() - 60.0 - width);
}

/// The least width of a column of the story.
const STORY_COLUMN: f32 = 440.0;

/// The chapters of its story heard so far. The next one is only a closed row,
/// and nothing unheard is on the page.
fn its_story(ui: &mut egui::Ui, name: &str, species: Species, memories: &Memories) {
    kit::section_label(ui, &format!("{name}'s story"));
    ui.add_space(space::S);
    let Some(story) = story::of(species) else { return };
    let heard = tale::heard(memories, species).min(story.chapters.len());
    // Side by side, so that no line runs the width of a big screen.
    let columns = ((ui.available_width() / STORY_COLUMN) as usize).clamp(1, heard.max(1));
    ui.columns(columns, |sides| {
        for (i, chapter) in story.chapters[..heard].iter().enumerate() {
            let ui = &mut sides[i % columns];
            ui.label(RichText::new(chapter.title).font(text_strong(15.0)).color(kit::pal::warm_white()));
            for beat in chapter.beats {
                ui.label(RichText::new(beat.replace("{name}", name)).font(text(14.0)).color(kit::pal::text()));
            }
            ui.add_space(space::M);
        }
    });
    if heard < story.chapters.len() {
        let words = if heard == 0 { format!("{name} hasn't told it yet.") } else { "The next part isn't told yet.".to_owned() };
        ui.label(RichText::new(words).font(text(14.0)).color(kit::pal::muted()));
    }
}

/// Who came over, newest first.
fn guestbook(ui: &mut egui::Ui, name: &str, igloo: &IglooSave, hidden: bool, waving: &dyn Fn(&str) -> Option<Sent>, all: &mut bool) -> Option<Nav> {
    kit::section_label(ui, "Guestbook");
    ui.add_space(space::S);
    if igloo.guestbook.is_empty() {
        let words = format!("Nobody has been over yet. Click a friend's buddy on Home to send {name} to theirs.");
        ui.label(RichText::new(words).color(kit::pal::muted()));
        return None;
    }
    let mut nav = None;
    let now = crate::shell::now_secs();
    ui.vertical(|ui| {
        ui.set_width(ui.available_width());
        for entry in igloo.guestbook.iter().rev().take(if *all { usize::MAX } else { GUESTS_SHOWN }) {
            let left = visits::left_words(entry).unwrap_or_else(|| "footprints".to_owned());
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
            let (painter, y) = (ui.painter(), row.center().y);
            let when = painter.layout_job(kit::spaced_job(&when(entry.made, now).to_uppercase(), kit::mono(11.0), kit::pal::muted(), 0.12));
            let width = when.size().x;
            painter.galley(pos2(row.right() - width, y - when.size().y / 2.0), when, kit::pal::muted());
            let how = if entry.wander { "wandered over" } else { "came over" };
            let words = match entry.treat {
                Some(treat) => format!("{}'s {} {how} with {} and left {left}", entry.who, entry.pal, treat.words()),
                None => format!("{}'s {} {how} and left {left}", entry.who, entry.pal),
            };
            // The wave, to the left of the day.
            let wave = match () {
                _ if entry.waved => visit::Wave::Yes(Some(Sent::Ok)),
                _ if !visits::waveable(entry, now) => visit::Wave::No,
                _ if hidden => visit::Wave::Hidden,
                _ => visit::Wave::Yes(waving(&entry.id)),
            };
            let button = wave.button();
            let room = row.width() - width - 16.0 - if button.is_some() { WAVE_ROOM } else { 0.0 };
            kit::paint::text_elided(painter, pos2(row.left(), y), &words, text(14.0), kit::pal::text(), room);
            if let Some((label, can)) = button {
                let rect = Rect::from_min_max(pos2(row.right() - width - WAVE_ROOM, row.top()), pos2(row.right() - width - 12.0, row.bottom()));
                let layout = egui::Layout::right_to_left(egui::Align::Center);
                let pressed = ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(layout), |ui| kit::link(ui, label, kit::accent(), can)).inner;
                if pressed {
                    nav = Some(Nav::Wave(entry.id.clone()));
                }
            }
        }
        let more = igloo.guestbook.len().saturating_sub(GUESTS_SHOWN);
        if more > 0 {
            let words = if *all { "Show fewer".to_owned() } else { format!("Show {more} more") };
            if kit::link(ui, &words, kit::accent(), true) {
                *all = !*all;
            }
        }
    });
    nav
}

/// Room a guestbook line keeps for its wave.
const WAVE_ROOM: f32 = 130.0;

/// "Today", "Yesterday" or how many days ago.
fn when(made: u64, now: u64) -> String {
    match now.saturating_sub(made) / 86_400 {
        0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        n => format!("{n} days ago"),
    }
}

fn achievements(ui: &mut egui::Ui, save: &crate::services::settings::BuddySave, igloo: &IglooSave) {
    // The visiting ones are counted in the igloo.
    let progress = |feat: Feat, save: &crate::services::settings::BuddySave| {
        let of = FRIENDS_FOR_A_HAT as u32;
        match feat {
            Feat::OpenDoor => Some(((igloo.hosted.len() as u32).min(of), of)),
            Feat::OutVisiting => Some(((igloo.visited.len() as u32).min(of), of)),
            _ => progress(feat, save),
        }
    };
    kit::section_label(ui, &format!("Achievements · {} of {}", save.feats.len(), Feat::ALL.len()));
    ui.add_space(space::S);
    tiles(ui, Feat::ALL, 210.0, 92.0, |ui, rect, feat| {
        let earned = save.feats.contains(feat);
        let painter = ui.painter();
        if earned {
            kit::paint::neon_rect(painter, rect, 1.0, kit::pal::amber().gamma_multiply(0.7), 0.2);
        } else {
            painter.rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
        }
        let icon = Rect::from_center_size(pos2(rect.left() + 34.0, rect.center().y), Vec2::splat(40.0));
        art::paint_feat(painter, icon, *feat, earned);
        let x = rect.left() + 66.0;
        let room = rect.right() - x - 10.0;
        let name = if earned { kit::pal::warm_white() } else { kit::pal::text_body() };
        kit::paint::text_elided(painter, pos2(x, rect.top() + 21.0), feat.label(), text_strong(14.0), name, room);
        let how = painter.layout(feat.how().to_owned(), text(12.5), kit::pal::muted(), room);
        painter.galley(pos2(x, rect.top() + 32.0), how, kit::pal::muted());
        if let (false, Some((have, need))) = (earned, progress(*feat, save)) {
            let (from, to) = (pos2(x, rect.bottom() - 10.0), pos2(rect.right() - 12.0, rect.bottom() - 10.0));
            painter.line_segment([from, to], Stroke::new(2.0, kit::look().track));
            if have > 0 {
                painter.line_segment([from, from.lerp(to, have as f32 / need as f32)], Stroke::new(2.0, kit::accent()));
            }
        }
        let hint = match (progress(*feat, save), Hat::of(*feat)) {
            (Some((have, need)), _) if !earned => format!("{have} of {need}"),
            (_, Some(hat)) => format!("Comes with a hat: {}", hat.label().to_lowercase()),
            _ => return,
        };
        ui.interact(rect, ui.scope_id().with(("feat", feat.word())), Sense::hover()).on_hover_text(hint);
    });
}

fn hats(ui: &mut egui::Ui, d: &Dressed, settings: &mut SettingsStore) {
    kit::section_label(ui, "Hats");
    let save = settings.get().buddy.clone();
    for hat in Hat::ALL {
        if hat_row(ui, hat, save.hats.contains(&hat), d.hat == Some(hat), d.stage) {
            games::swap_hat(settings, hat);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_starborn_buddy_has_one_node_more() {
        let d = Dressed::plain(Buddy::of("x"));
        assert_eq!(growth_nodes(&d), 4);
        assert_eq!(growth_nodes(&Dressed { night: true, ..d }), 5);
    }

    #[test]
    fn only_the_next_stage_can_be_seen() {
        let all = |here, seen, since| -> [Ice; 4] { std::array::from_fn(|i| ice(i, here, seen, since)) };
        let sealed = Ice::Sealed(0.0);
        assert_eq!(all(0, 0, 9.0), [Ice::Open, Ice::Open, sealed, sealed]);
        assert_eq!(all(2, 2, 0.0), [Ice::Open; 4]);
        // It just became a Fledgling: Grown's ice strains, bursts and is gone.
        assert_eq!(all(1, 0, 0.0), [Ice::Open, Ice::Open, sealed, sealed]);
        assert!(matches!(all(1, 0, STRAIN / 2.0)[2], Ice::Sealed(s) if s > 0.4));
        assert!(matches!(all(1, 0, STRAIN + 0.1)[2], Ice::Burst(_)));
        assert_eq!(all(1, 0, STRAIN + BURST), [Ice::Open, Ice::Open, Ice::Open, sealed]);
    }
}
