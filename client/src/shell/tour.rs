//! Mr. Walrus's tour for a new friend: a bar under the page, on whichever page
//! they are. Four steps, each done when the player has done the thing, and
//! "Skip the tour" on every one. Where they are is kept in `BuddySave::tour`,
//! so closing Banada halfway carries on; finishing pays once for each buddy.

use crate::services::voices::{self, Line};
use std::time::{Duration, Instant};

use banada_ui::guide::Side;
use banada_ui::{self as kit, mono, space, text_strong};
use eframe::egui::{self, pos2, vec2, Align, Layout, Margin, RichText, Sense, Stroke};
use serde::{Deserialize, Serialize};

use super::{games::Practice, Page};
use crate::games::save::IglooSave;
use crate::services::settings::BuddySave;

/// Bricks the second step asks for.
const BRICKS: u64 = 10;
/// What finishing pays.
pub const GIFT: u32 = 100;
/// A round's cards and the bricks get to be seen before he speaks.
const LET_IT_LAND: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Step {
    #[default]
    Welcome,
    Treat,
    Bricks,
    Cards,
    Useful,
    End,
    /// He says where to find it again.
    Skipped,
}

impl Step {
    pub fn next(self) -> Option<Step> {
        match self {
            Step::Welcome => Some(Step::Treat),
            Step::Treat => Some(Step::Bricks),
            Step::Bricks => Some(Step::Cards),
            Step::Cards => Some(Step::Useful),
            Step::Useful => Some(Step::End),
            Step::End | Step::Skipped => None,
        }
    }

    /// Where the thing to do is.
    pub fn page(self) -> Option<Page> {
        match self {
            Step::Treat => Some(Page::Pantry),
            Step::Bricks => Some(Page::Bricks),
            Step::Cards => Some(Page::Igloo21),
            _ => None,
        }
    }

    fn number(self) -> Option<u8> {
        match self {
            Step::Treat => Some(1),
            Step::Bricks => Some(2),
            Step::Cards => Some(3),
            Step::Useful => Some(4),
            _ => None,
        }
    }
}

/// A tour under way.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tour {
    pub step: Step,
    /// What the step counts, as it was when the step began.
    pub base: u64,
    /// The last step, and he paid just now.
    pub gift: bool,
}

/// The count that a step waits to see grow.
fn counted(step: Step, igloo: &IglooSave) -> u64 {
    match step {
        Step::Treat => u64::from(igloo.jar),
        Step::Bricks => igloo.bricks.laid,
        // Any hand against him: a friends' table is one too.
        Step::Cards => {
            let t = &igloo.stats.twentyone;
            [&t.solo, &t.friends, &t.daily, &t.pot].iter().map(|t| t.hands).sum()
        }
        _ => 0,
    }
}

/// The step, begun now.
pub fn begin(step: Step, igloo: &IglooSave) -> Tour {
    Tour { step, base: counted(step, igloo), gift: false }
}

/// The first treat is free: true while the step needs one handed over.
pub fn owes_a_treat(tour: Tour, buddy: &BuddySave, igloo: &IglooSave) -> bool {
    tour.step == Step::Treat && !buddy.tour_treat && no_treats(igloo)
}

fn no_treats(igloo: &IglooSave) -> bool {
    igloo.sardines == 0 && igloo.salmon == 0 && igloo.jellies == 0
}

/// Has the player done the step's thing? With no treat to give and the free
/// one already had, the first step lets them past, so nobody is stuck.
pub fn done(tour: Tour, buddy: &BuddySave, igloo: &IglooSave) -> bool {
    match tour.step {
        Step::Treat => counted(tour.step, igloo) > tour.base || buddy.tour_treat && no_treats(igloo),
        Step::Bricks => laid(tour, igloo) >= BRICKS,
        Step::Cards => counted(tour.step, igloo) > tour.base,
        _ => false,
    }
}

/// Bricks laid since the step began, up to what it asks for.
pub fn laid(tour: Tour, igloo: &IglooSave) -> u64 {
    igloo.bricks.laid.saturating_sub(tour.base).min(BRICKS)
}

/// What to glow and point at: the bar's own button when it has one, and the
/// thing on the page until it is done. See `kit::guide`.
pub fn targets(step: Step, done: bool) -> &'static [&'static str] {
    match (step, done) {
        (Step::Treat, false) => &[BAR, FEED],
        (Step::Bricks, false) => &[BAR, CARD, CUBE],
        (Step::Cards, false) => &[BAR, CARDS],
        (Step::Useful, _) => &[BAR, MINECRAFT, HELP],
        _ => &[BAR],
    }
}

/// The same while his practice hand is out: nothing on the table once he has
/// taken it.
pub fn practice_targets(practice: Option<Practice>) -> Option<&'static [&'static str]> {
    Some(match practice? {
        Practice::Bet | Practice::Twenty => &[BAR, CARDS],
        Practice::Taken | Practice::Rigged => &[BAR],
    })
}

pub const BAR: &str = "tour-bar";
pub const FEED: &str = "tour-feed";
pub const CUBE: &str = "tour-cube";
/// The button on a card that stands where the village would.
pub const CARD: &str = "tour-card";
pub const CARDS: &str = "tour-cards";
pub const MINECRAFT: &str = "tour-minecraft";
pub const HELP: &str = "tour-help";

/// What he says and what there is to do.
struct Words {
    said: String,
    task: Vec<String>,
}

fn words(step: Step, done: bool, name: &str, owner: &str, paid_before: bool, laid: u64) -> Words {
    let said = |said: &str| Words { said: said.to_owned(), task: Vec::new() };
    let task = |said: String, task: String| Words { said, task: vec![task] };
    match (step, done) {
        (Step::Welcome, _) => said("I'm Mr. Walrus. I run this place. Four things, two minutes, then I leave you alone."),
        (Step::Treat, false) => task(format!("That's {name}. It's hungry. They always are."), format!("Give {name} a treat")),
        (Step::Treat, true) => said("Good. Feed it and it grows."),
        (Step::Bricks, false) => task(
            "This is the village. Lay some bricks. It keeps earning while you're gone.".to_owned(),
            format!("Lay {BRICKS} bricks: {laid} so far"),
        ),
        (Step::Bricks, true) => said("That's Hunter on the wall. He's the foreman. He says very little. It means you're doing fine."),
        (Step::Cards, false) => task(
            "This is my game room. When your friends are on, they sit here. Tonight you get me.".to_owned(),
            "Play one hand of Igloo 21 with Mr. Walrus".to_owned(),
        ),
        (Step::Cards, true) => said("You'll do. Bring friends next time. I take their shells too."),
        (Step::Useful, _) => Words {
            said: "Last thing. The boring part that actually matters.".to_owned(),
            task: vec!["Minecraft: get the server's mods with one button.".to_owned(), format!("Help: ask {owner} to fix your PC.")],
        },
        (Step::End, _) if paid_before => said("That's the lot. Your village is earning. Come count it tomorrow."),
        (Step::End, _) => said("That's the lot. Here's 100 shells. Your village is earning. Come count it tomorrow."),
        (Step::Skipped, _) => said("Fine. Settings, 'Show me around', if you change your mind."),
    }
}

/// What he says over his practice hand.
fn practice_words(at: Practice) -> Words {
    let (said, task) = match at {
        Practice::Bet => ("This is my game room. When your friends are on, they sit here. Tonight you get me.", Some("First a practice hand, on my shells: press Deal")),
        Practice::Twenty => ("Twenty. Lovely hand.", Some("Press Stand")),
        Practice::Taken => ("Blackjack. And I'll have my shells back, thank you.", None),
        Practice::Rigged => ("All right, I rigged that one. Real hands never are. The shuffle doesn't know your bet or your luck.", None),
    };
    Words { said: said.to_owned(), task: task.map(str::to_owned).into_iter().collect() }
}

/// What was pressed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    /// Show me, Next or Got it.
    Next,
    /// Back to where the step is done.
    Go(Page),
    Skip,
    /// The last line was read.
    Close,
    /// Done with the practice hand, or skipping it.
    RealHand,
}

/// What the bar is drawn from.
pub struct Scene<'a> {
    pub tour: Tour,
    pub done: bool,
    pub page: Page,
    pub name: &'a str,
    pub owner: &'a str,
    /// The practice hand, while it is on the table.
    pub practice: Option<Practice>,
    /// The shells were already had, on an earlier tour.
    pub paid_before: bool,
    /// Bricks of the second step's ten.
    pub laid: u64,
    pub moves: bool,
}

/// What only lasts while Banada runs.
#[derive(Default)]
pub struct TourUi {
    /// The step shown and whether it was done, and since when (egui's clock).
    shown: Option<(Step, bool, f64)>,
    /// When the step's thing was first seen done.
    landed: Option<(Step, Instant)>,
}

impl TourUi {
    /// `done`, a moment late, so that what was done is seen first.
    pub fn settled(&mut self, ctx: &egui::Context, step: Step, done: bool) -> bool {
        if !done {
            self.landed = None;
            return false;
        }
        // Done already when Banada opened: said at once.
        if self.shown.is_none() {
            return true;
        }
        let at = match self.landed {
            Some((s, at)) if s == step => at,
            _ => {
                let now = Instant::now();
                self.landed = Some((step, now));
                now
            }
        };
        let left = LET_IT_LAND.saturating_sub(at.elapsed());
        if !left.is_zero() {
            ctx.request_repaint_after(left);
        }
        left.is_zero()
    }

    pub fn bar(&mut self, ui: &mut egui::Ui, scene: &Scene) -> Option<Press> {
        let step = scene.tour.step;
        let time = ui.input(|i| i.time);
        let since = match self.shown {
            Some((s, d, since)) if (s, d) == (step, scene.done) => since,
            _ => {
                self.shown = Some((step, scene.done, time));
                time
            }
        };
        let line: &'static [&'static str] = match (step, scene.done) {
            (Step::Cards, false) if scene.practice == Some(Practice::Twenty) => &["17"],
            (Step::Cards, false) if scene.practice == Some(Practice::Taken) => &["18"],
            (Step::Cards, false) if scene.practice == Some(Practice::Rigged) => &["19"],
            (Step::Welcome, _) => &["01"],
            (Step::Treat, false) => &["02"],
            (Step::Treat, true) => &["03"],
            (Step::Bricks, false) => &["04"],
            (Step::Bricks, true) => &["05"],
            (Step::Cards, false) => &["06"],
            (Step::Cards, true) => &["07"],
            (Step::Useful, _) => &["08"],
            (Step::End, _) if scene.paid_before => &["10"],
            (Step::End, _) => &["09"],
            (Step::Skipped, _) => &["11"],
        };
        voices::tag(voices::TOUR, &format!("{line:?}"), Line::Said(line), time);
        // What he does as he says it, then he stands.
        let clip = match (step, scene.done) {
            (Step::Welcome, _) => "wave",
            (Step::End, _) => "happy",
            (_, true) => "nod",
            (Step::Skipped, _) => "groan",
            _ => "idle",
        };
        let window = ui.ctx().content_rect().size();
        let short = window.y < 760.0;
        // The strip grows with a large window, as the pages over it do.
        let k = (window.x / 1366.0).min(window.y / 800.0).clamp(1.0, 1.8);
        // What the buttons need beside the words, with the arrow before the one
        // to press.
        let practising = scene.practice.filter(|_| step == Step::Cards && !scene.done);
        let elsewhere = step.page().is_some_and(|page| page != scene.page);
        let beside = k * match practising {
            Some(Practice::Rigged) => 480.0,
            Some(_) => 300.0,
            // "Go to the Pantry" is a long one.
            None if !scene.done && elsewhere => 405.0,
            // Only the link while there is something to do on the page.
            None if !scene.done && step.page().is_some() => 150.0,
            None => 330.0,
        };
        let mut press = None;
        egui::Panel::bottom("shell-tour")
            .frame(egui::Frame::new().fill(kit::look().ground).inner_margin(Margin::symmetric(space::L as i8, space::S as i8)))
            .show(ui, |ui| {
                let inner = egui::Frame::new()
                    .inner_margin(Margin::symmetric(16, if short { 8 } else { 12 }))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let side = if short { vec2(84.0, 76.0) } else { vec2(112.0, 100.0) * k };
                            let (walrus, _) = ui.allocate_exact_size(side, Sense::hover());
                            let foot = pos2(walrus.center().x, walrus.bottom() - 6.0 * k);
                            kit::igloo_art::paint_host(ui.painter(), clip, time - since, scene.moves, foot, side.y * 0.042);
                            if scene.moves && kit::smooth::watched(ui.ctx()) {
                                kit::smooth::next(ui.ctx());
                            }
                            ui.add_space(space::M);
                            // Buttons beside the words, or under them where
                            // there is no room for both.
                            if ui.available_width() > beside + 250.0 * k {
                                let words_room = ui.available_width() - beside;
                                ui.allocate_ui_with_layout(vec2(words_room, side.y), Layout::top_down(Align::Min), |ui| {
                                    ui.set_width(words_room);
                                    say(ui, scene, short, k);
                                });
                                ui.allocate_ui_with_layout(vec2(ui.available_width(), side.y), Layout::right_to_left(Align::Center), |ui| {
                                    buttons(ui, scene, true, k, &mut press);
                                });
                            } else {
                                ui.vertical(|ui| {
                                    say(ui, scene, short, k);
                                    ui.add_space(space::XS);
                                    ui.horizontal_wrapped(|ui| buttons(ui, scene, false, k, &mut press));
                                });
                            }
                        });
                    });
                kit::paint::neon_rect(ui.painter(), inner.response.rect, 1.0, kit::pal::violet(), 0.5);
            });
        press
    }
}

fn say(ui: &mut egui::Ui, scene: &Scene, short: bool, k: f32) {
    ui.spacing_mut().item_spacing.y = if short { 2.0 } else { 5.0 * k };
    let step = scene.tour.step;
    let who = match step.number() {
        Some(n) => format!("Mr. Walrus · step {n} of 4"),
        None => "Mr. Walrus".to_owned(),
    };
    kit::mono_label(ui, &who, 11.0 * k, kit::pal::violet(), 0.22);
    let words = match scene.practice.filter(|_| step == Step::Cards && !scene.done) {
        Some(at) => practice_words(at),
        None => words(step, scene.done, scene.name, scene.owner, scene.paid_before, scene.laid),
    };
    // While somebody else is speaking his words wait with him.
    if voices::held(ui.input(|i| i.time)) {
        ui.set_opacity(0.0);
    }
    let size = kit::walrus::units(&words.said, if short { 13.5 } else { 15.0 * k });
    ui.add(egui::Label::new(kit::walrus::job(&words.said, size, f32::INFINITY)).wrap());
    for task in words.task {
        ui.add(egui::Label::new(RichText::new(task).font(text_strong(14.0 * k)).color(kit::pal::cyan())).wrap());
    }
}

/// Laid out right to left where they sit beside the words, so the thing to
/// press is added first and stands at the far end.
fn buttons(ui: &mut egui::Ui, scene: &Scene, from_right: bool, k: f32, press: &mut Option<Press>) {
    // Wide enough apart that a link never touches the glow round the button.
    ui.spacing_mut().item_spacing.x = 24.0 * k;
    let step = scene.tour.step;
    let main = match (step, scene.done) {
        (Step::Welcome, _) => Some(("Show me", Press::Next)),
        (Step::Useful, _) => Some(("Got it", Press::Next)),
        (Step::End, _) => Some(("Done", Press::Close)),
        (Step::Skipped, _) => Some(("OK", Press::Close)),
        (_, true) => Some(("Next", Press::Next)),
        (Step::Cards, false) if scene.practice == Some(Practice::Rigged) && scene.page == Page::Igloo21 => Some(("Deal me a real one", Press::RealHand)),
        (_, false) => step.page().filter(|page| *page != scene.page).map(|page| {
            let label = match page {
                Page::Pantry => "Go to the Pantry",
                Page::Bricks => "Go to the village",
                _ => "Go to Igloo 21",
            };
            (label, Press::Go(page))
        }),
    };
    if let Some((label, what)) = main {
        // The arrow stands inside the strip: from above it would cross its edge.
        let room = kit::guide::room(ui.ctx()) - space::M;
        if !from_right {
            ui.add_space(room);
        }
        if kit::guide::button(ui, BAR, Side::Left, |ui| kit::secondary_button_scaled(ui, label, true, k)) {
            *press = Some(what);
        }
        if from_right {
            ui.add_space(room);
        }
    }
    let practising = step == Step::Cards && !scene.done && scene.practice.is_some_and(|p| p != Practice::Rigged);
    if practising && quiet_link(ui, "Skip practice", k) {
        *press = Some(Press::RealHand);
    }
    if !matches!(step, Step::End | Step::Skipped) && quiet_link(ui, "Skip the tour", k) {
        *press = Some(Press::Skip);
    }
}

fn quiet_link(ui: &mut egui::Ui, words: &str, k: f32) -> bool {
    let link = ui.add(
        egui::Label::new(RichText::new(words).font(mono(12.0 * k)).color(kit::pal::muted()))
            .selectable(false)
            .sense(Sense::click()),
    );
    if link.hovered() {
        ui.painter().hline(link.rect.x_range(), link.rect.bottom(), Stroke::new(1.0, kit::pal::muted()));
    }
    link.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saves() -> (BuddySave, IglooSave) {
        (BuddySave { name: "Biscuit".into(), ..BuddySave::default() }, IglooSave::default())
    }

    #[test]
    fn each_step_waits_for_its_own_thing() {
        let (buddy, mut igloo) = saves();
        igloo.sardines = 1;
        for step in [Step::Treat, Step::Bricks, Step::Cards] {
            let tour = begin(step, &igloo);
            assert!(!done(tour, &buddy, &igloo), "{step:?}");
            match step {
                Step::Treat => igloo.jar += 1,
                Step::Bricks => igloo.bricks.laid += BRICKS,
                _ => igloo.stats.twentyone.solo.hands += 1,
            }
            assert!(done(tour, &buddy, &igloo), "{step:?}");
        }
    }

    #[test]
    fn the_first_treat_is_free_once_and_nobody_is_stuck_without_one() {
        let (mut buddy, igloo) = saves();
        let tour = begin(Step::Treat, &igloo);
        assert!(owes_a_treat(tour, &buddy, &igloo));
        assert!(!done(tour, &buddy, &igloo));
        buddy.tour_treat = true;
        assert!(!owes_a_treat(tour, &buddy, &igloo));
        assert!(done(tour, &buddy, &igloo), "replayed with an empty shelf");
    }

    #[test]
    fn his_lines_fit_and_the_steps_run_in_order() {
        let name = "Sir Waddlesworth";
        let mut step = Step::Welcome;
        let mut seen = vec![step];
        while let Some(next) = step.next() {
            step = next;
            seen.push(step);
        }
        assert_eq!(seen, [Step::Welcome, Step::Treat, Step::Bricks, Step::Cards, Step::Useful, Step::End]);
        for step in seen.into_iter().chain([Step::Skipped]) {
            for done in [false, true] {
                let said = words(step, done, name, "Thomas", false, 3).said;
                // The line about Hunter is over the usual 88; it wraps.
                assert!(said.chars().count() <= 93, "{said}");
            }
        }
    }
}
