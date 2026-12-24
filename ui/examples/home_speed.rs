//! What a full Home costs on this PC's graphics card: milliseconds a frame at
//! each Graphics setting, with the village's weather, shadows and ice, and
//! without them. Everything shown is made up here: it reads no one's Banada.
//!
//! `cargo run --release -p banada-ui --example home_speed -- <results.txt> [label]`
//!
//! `scripts/time_home.ps1` runs it, and runs it again on 0.100.0 with the lines
//! marked "new since 0.100" left out.

use std::{fs::OpenOptions, io::Write as _, path::PathBuf, time::Instant};

use banada_core::{
    buddy::{Buddy, Glow, Species, Stage as Age},
    village::{Goal, Project},
};
use banada_ui::{
    buddy::{Dressed, Hat},
    scene::{self, spots::Spot, Backdrop, Built, Growth, Layout, Neighbour, SecondIgloo, Shown, Stage},
    smooth::{self, Graphics},
    sticker::Sticker,
    Item,
};
use eframe::egui::{self, vec2};

const SIZE: [f32; 2] = [1600.0, 900.0];
/// Seconds left to settle, then seconds counted.
const SETTLE: f32 = 4.0;
const COUNT: f32 = 10.0;

/// Name, glow, buddy, and what they show with its width.
type Friend = (&'static str, Glow, &'static str, Option<(Sticker, f32)>);

const FRIENDS: [Friend; 7] = [
    ("Jo", Glow::Amber, "bear", Some((Sticker::SnowLantern, 110.0))),
    ("Kim", Glow::Violet, "owl", Some((Sticker::Spruce, 120.0))),
    ("Alex", Glow::Mint, "hare", None),
    ("Sam", Glow::Cyan, "fox", Some((Sticker::DeckChair, 120.0))),
    ("Max", Glow::Mint, "penguin", Some((Sticker::StoneStack, 120.0))),
    ("Ben", Glow::Cyan, "otter", None),
    ("Chris", Glow::Amber, "seal", None),
];

const YARD: [(Spot, Sticker); 10] = [
    (Spot::Spruce, Sticker::Spruce),
    (Spot::Sled, Sticker::Sled),
    (Spot::Snowman, Sticker::Snowman),
    (Spot::FishingHole, Sticker::FishingHole),
    (Spot::Flag, Sticker::FlagCyan),
    (Spot::Fort, Sticker::SnowFort),
    (Spot::Mailbox, Sticker::Mailbox),
    (Spot::Campfire, Sticker::CampfireA),
    (Spot::Chair, Sticker::DeckChair),
    (Spot::IceRink, Sticker::IceRink),
];

fn buddy(species: &str) -> Dressed {
    let species = *Species::ALL.iter().find(|s| s.word() == species).expect("a species");
    let mut d = Dressed::plain(Buddy { species, ..Buddy::of(species.word()) });
    d.stage = Age::Grown;
    d
}

/// A village with everything built, seven friends at home and a full yard.
fn dress(stage: &mut Stage) {
    let mut own = buddy("fox");
    (own.stage, own.hat) = (Age::Elder, Some(Hat::Toque));
    stage.home(true);
    stage.buddy(own, scene::PAL);
    stage.dome_lights(Item::StringLights, 0);
    stage.paper_star(0);
    for (spot, what) in YARD {
        stage.thing(what, scene::spot(spot), Shown::default());
    }
    stage.second_igloo(SecondIgloo { chimney: Some(0), vane: Some((0, false)), window: None });
    stage.buddy(buddy("lynx"), scene::OLDER_BUDDY);
    let plots = stage.layout.plots.clone();
    for (plot, (name, glow, species, keepsake)) in plots.into_iter().zip(FRIENDS) {
        let line = "In Banada".to_owned();
        stage.neighbour(plot, Neighbour { name: name.to_owned(), line, glow, away: false, live: false, buddy: Some(buddy(species)), keepsake });
    }
    for project in Project::ALL {
        stage.project(*project, "Banada", Default::default());
    }
    for goal in Goal::ALL {
        stage.goal(*goal);
    }
    stage.square_lamps();
}

struct Home {
    cases: Vec<(Graphics, bool)>,
    case: usize,
    began: Instant,
    /// When counting began, and the frames since.
    counting: Option<(Instant, u32)>,
    backdrop: Backdrop,
    alive: scene::Alive, // new since 0.100
    out: PathBuf,
    label: String,
}

impl Home {
    fn write(&self, line: &str) {
        println!("{line}");
        let mut file = OpenOptions::new().create(true).append(true).open(&self.out).expect("the results file");
        writeln!(file, "{line}").expect("written");
    }
}

impl eframe::App for Home {
    /// No mouse: every case sees the same village.
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        input.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_)));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // As fast as it can be drawn, whatever the setting would wait for.
        ctx.request_repaint();
        let (setting, new) = self.cases[self.case];
        smooth::set(setting);
        let layout = Layout::new(ctx.content_rect(), FRIENDS.len());
        let built = Built { growth: Growth::Full, pond: true, moon: true, harbour_path: true };
        let painter = ui.painter().clone();
        let mut stage = Stage::new(&layout);
        smooth::try_plain(!new); // new since 0.100
        let time = (new && setting != Graphics::Potato).then(|| ctx.input(|i| i.time)); // new since 0.100
        let air = scene::Air { weather: scene::Weather::Snow, ..Default::default() }; // new since 0.100
        let frame = time.map(|t| self.alive.frame(&layout, air, Some(t), None)); // new since 0.100
        if let Some(frame) = frame { // new since 0.100
            self.backdrop.paint_alive(&painter, &layout, built, 1.0, &frame); // new since 0.100
            stage.alive = frame; // new since 0.100
        } else { // new since 0.100
            self.backdrop.paint(&painter, &layout, built, 1.0);
        } // new since 0.100
        dress(&mut stage);
        stage.paint(&painter);

        // The ground is made on a thread: nothing counts before it is there.
        if !self.backdrop.ready() {
            self.began = Instant::now();
            return;
        }
        match &mut self.counting {
            None if self.began.elapsed().as_secs_f32() > SETTLE => self.counting = Some((Instant::now(), 0)),
            None => {}
            Some((since, frames)) => {
                *frames += 1;
                let seconds = since.elapsed().as_secs_f32();
                if seconds < COUNT {
                    return;
                }
                let ms = seconds * 1000.0 / *frames as f32;
                let what = if new { "with weather, shadows and ice" } else { "without them" };
                let line = format!("{:8} {:8} {what:30} {ms:7.2} ms a frame ({:.0} a second)", self.label, setting.label(), 1000.0 / ms);
                self.write(&line);
                self.case += 1;
                self.counting = None;
                self.began = Instant::now();
                if self.case == self.cases.len() {
                    self.case = 0;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(args.first().expect("where to write the results"));
    let label = args.get(1).cloned().unwrap_or_else(|| "now".to_owned());
    #[allow(unused_mut)] // Nothing is added to it on 0.100.0.
    let mut cases: Vec<(Graphics, bool)> = Graphics::ALL.iter().map(|&g| (g, false)).collect();
    cases.extend([Graphics::Potato, Graphics::Medium, Graphics::HighEnd].map(|g| (g, true))); // new since 0.100
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(vec2(SIZE[0], SIZE[1])).with_resizable(false).with_title("Timing Home, please leave me"),
        glow_options: eframe::egui_glow::GlowConfiguration { vsync: false, ..Default::default() },
        ..Default::default()
    };
    eframe::run_native("Home speed", options, Box::new(move |cc| {
        banada_ui::setup(&cc.egui_ctx);
        let gl = cc.gl.as_ref().map(|gl| {
            use eframe::glow::HasContext as _;
            // SAFETY: only reads the card's name from the window's own context.
            unsafe { gl.get_parameter_string(eframe::glow::RENDERER) }
        });
        let ppp = cc.egui_ctx.pixels_per_point();
        let home = Home { cases, case: 0, began: Instant::now(), counting: None, backdrop: Backdrop::default(), 
            alive: Default::default(), // new since 0.100
            out, label };
        home.write(&format!("-- {} on {}, window {}x{} at {ppp}x scale", home.label, gl.unwrap_or_default(), SIZE[0], SIZE[1]));
        Ok(Box::new(home))
    }))
}
