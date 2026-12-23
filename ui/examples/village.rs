//! The village as a picture, without a window:
//! `cargo run --release -p banada-ui --example village -- out.png [width height] [start|half|full] [friends] [theme]`
//!
//! The size is the page's: the window less the sidebar and the title bar
//! (3180 x 1404 for the approved drawings). Friends and what is built are made
//! up to match those drawings.

use std::time::{Duration, Instant};

use banada_core::{
    buddy::{Buddy, Glow, Species, Stage as Age},
    village::{Goal, Project},
};
use banada_ui::{
    buddy::{Dressed, Hat},
    gpu,
    scene::{self, spots::Spot, Backdrop, Built, Growth, Layout, Neighbour, SecondIgloo, Shown, Stage},
    sticker::Sticker,
    Item, Theme,
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Stroke, StrokeKind};

#[path = "village/raster.rs"]
mod raster;

/// Name, line, glow, buddy, away, live, and what they show with its width.
type Friend = (&'static str, &'static str, Glow, &'static str, bool, bool, Option<(Sticker, f32)>);

#[rustfmt::skip]
const FRIENDS: [Friend; 16] = [
    ("Jo", "Playing Minecraft", Glow::Amber, "bear", false, true, Some((Sticker::SnowLantern, 110.0))),
    ("Kim", "Watching a film", Glow::Violet, "owl", false, false, Some((Sticker::Spruce, 120.0))),
    ("Alex", "Listening to One Dance", Glow::Mint, "hare", false, false, None),
    ("Sam", "Playing Minecraft", Glow::Cyan, "fox", false, true, Some((Sticker::DeckChair, 120.0))),
    ("Max", "Away since Tuesday", Glow::Mint, "penguin", true, false, Some((Sticker::StoneStack, 120.0))),
    ("Ben", "In Banada", Glow::Cyan, "otter", false, false, None),
    ("Chris", "Away today", Glow::Amber, "seal", true, false, None),
    ("Dana", "In Snow Run", Glow::Violet, "reindeer", false, false, None),
    ("Eli", "Away since Monday", Glow::Mint, "yeti", true, false, None),
    ("Finn", "In Banada", Glow::Amber, "puffin", false, false, None),
    ("Gus", "Away today", Glow::Cyan, "mammoth", true, false, None),
    ("Hal", "Playing Hades", Glow::Violet, "narwhal", false, false, None),
    ("Ian", "Away since Friday", Glow::Mint, "sloth", true, false, None),
    ("Kai", "In Banada", Glow::Cyan, "dragon", false, false, None),
    ("Leo", "Away today", Glow::Amber, "lynx", true, false, None),
    ("Mo", "In Banada", Glow::Violet, "griffin", false, false, None),
];

/// The yard in the order the drawings fill it; `None` is one of the path's lamps.
#[rustfmt::skip]
const YARD: [(Option<Spot>, Sticker); 17] = [
    (Some(Spot::Spruce), Sticker::Spruce), (Some(Spot::Sled), Sticker::Sled), (Some(Spot::Snowman), Sticker::Snowman),
    (Some(Spot::FishingHole), Sticker::FishingHole), (Some(Spot::FishRack), Sticker::FishRack), (Some(Spot::Flag), Sticker::FlagCyan),
    (None, Sticker::Lantern), (Some(Spot::Fort), Sticker::SnowFort), (Some(Spot::Stones), Sticker::StoneStack),
    (Some(Spot::Mailbox), Sticker::Mailbox), (Some(Spot::SnowLantern), Sticker::SnowLantern), (Some(Spot::Snowdrops), Sticker::Snowdrops),
    (Some(Spot::Campfire), Sticker::CampfireA), (Some(Spot::Chair), Sticker::DeckChair), (None, Sticker::Lantern),
    (Some(Spot::IceRink), Sticker::IceRink), (Some(Spot::Free1), Sticker::Spyglass),
];

struct Want {
    growth: Growth,
    friends: usize,
}

fn buddy(species: &str) -> Dressed {
    let species = *Species::ALL.iter().find(|s| s.word() == species).expect("a species");
    let mut d = Dressed::plain(Buddy { species, ..Buddy::of(species.word()) });
    d.stage = Age::Grown;
    d
}

fn dress(stage: &mut Stage, want: &Want) {
    let full = want.growth == Growth::Full;
    let mut waffles = buddy("griffin");
    (waffles.stage, waffles.hat) = (Age::Elder, Some(Hat::Toque));
    let line = match want.growth {
        Growth::Start => "Waffles just moved in",
        Growth::Half => "Waffles is home",
        Growth::Full => "Waffles has the fire going",
    };
    stage.home(true);
    stage.buddy(waffles, scene::PAL);
    if full {
        stage.dome_lights(Item::StringLights, 0);
        stage.paper_star(0);
    }
    let name = stage.home_name(full);
    stage.plate(name, scene::Plate::new("Your place", line, banada_ui::look().cyan));
    let yard = match want.growth {
        Growth::Start => 0,
        Growth::Half => 7,
        Growth::Full => YARD.len(),
    };
    let mut lamps = scene::PATH_LAMPS.iter().rev();
    for &(spot, what) in &YARD[..yard] {
        match spot {
            Some(spot) => stage.thing(what, scene::spot(spot), Shown::default()),
            None => stage.thing(what, *lamps.next().expect("two lamps"), Shown::default()),
        }
    }
    if full {
        stage.second_igloo(SecondIgloo { chimney: Some(0), vane: Some((0, false)), window: None });
        stage.buddy(buddy("lynx"), scene::OLDER_BUDDY);
        stage.kite(0);
        stage.balloon(0.0, 0.0, 0);
        stage.terns(0.0, 0);
    }
    let plots = stage.layout.plots.clone();
    for (n, (plot, friend)) in plots.into_iter().zip(FRIENDS).enumerate() {
        let (name, line, glow, species, away, live, keepsake) = friend;
        let keepsake = keepsake.filter(|_| want.growth != Growth::Start && n < 5);
        let buddy = (!away).then(|| buddy(species));
        stage.neighbour(plot, Neighbour { name: name.to_owned(), line: line.to_owned(), glow, away, live, buddy, keepsake });
    }
    match want.growth {
        Growth::Start => {
            let spruce = scene::project(Project::GreatSpruce);
            stage.raising(Sticker::GreatSpruce, spruce, 0.08, "The great spruce", "320 of 4,000 shells");
            stage.offer(Sticker::Snowman, Spot::Snowman, "Tiny snowman", "Yours for 350 shells");
        }
        Growth::Half => {
            for project in [Project::GreatSpruce, Project::Wish, Project::Arch] {
                stage.project(project, "Banada", Default::default());
            }
            stage.raising(Sticker::Lighthouse, scene::goal(Goal::Lighthouse), 0.62, "Isla\u{2019}s lighthouse", "62% raised together");
            stage.raising(Sticker::Bandstand, scene::project(Project::Bandstand), 0.30, "Bandstand", "1,050 of 3,500 shells");
        }
        Growth::Full => {
            for project in Project::ALL {
                stage.project(*project, "Banada", Default::default());
            }
            for goal in Goal::ALL {
                stage.goal(*goal);
            }
            stage.square_lamps();
        }
    }
}

/// The sign, the greeting and the strip, roughly: the page's own, not the
/// scene's.
fn page(painter: &egui::Painter, layout: &Layout) {
    let (z, sign, look) = (layout.sign_scale, layout.sign(), banada_ui::look());
    let pink = Color32::from_rgb(0xff, 0x7f, 0xc4);
    painter.rect(sign, 26.0 * z, look.surface.gamma_multiply(0.92), Stroke::new(4.0 * z, pink), StrokeKind::Inside);
    painter.text(sign.center_top() + vec2(0.0, 84.0 * z), Align2::CENTER_CENTER, "Minecraft", banada_ui::script(108.0 * z), look.warm_white);
    let play = Rect::from_min_max(sign.left_bottom() + vec2(30.0, -96.0) * z, sign.right_bottom() - vec2(30.0, 22.0) * z);
    painter.rect_filled(play, 16.0 * z, look.coral);
    painter.text(play.center(), Align2::CENTER_CENTER, "Play", banada_ui::text_strong(38.0 * z), look.on_fill);
    let corner = layout.area.min + vec2(46.0 * z + 4.0, 26.0 * z);
    painter.text(corner, Align2::LEFT_TOP, "Good evening", banada_ui::script(82.0 * z), look.warm_white);
    if layout.strip.height > 0.0 {
        let band = Rect::from_min_max(pos2(layout.area.left(), layout.scene.bottom()), layout.area.max);
        painter.rect_filled(band, 0, look.ground);
        painter.hline(band.x_range(), band.top(), Stroke::new(2.0, look.accent.gamma_multiply(0.5)));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().expect("where to write the picture");
    let number = |i: usize, or: usize| args.get(i).map_or(or, |v| v.parse().expect("a number"));
    let size = [number(1, 3180), number(2, 1404)];
    let want = Want {
        growth: match args.get(3).map(String::as_str) {
            Some("start") => Growth::Start,
            Some("half") => Growth::Half,
            _ => Growth::Full,
        },
        friends: number(4, 5),
    };
    let theme = args.get(5).map_or(Theme::Igloo, |word| {
        *Theme::ALL.iter().find(|t| t.label().eq_ignore_ascii_case(word)).expect("a theme")
    });
    // No window, so no graphics card either.
    gpu::switch_off(true);
    let ctx = egui::Context::default();
    banada_ui::set_theme(theme);
    banada_ui::setup(&ctx);
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(size[0] as f32, size[1] as f32));
    let layout = Layout::new(area, want.friends);
    let full = want.growth == Growth::Full;
    let built = Built { growth: want.growth, pond: want.growth != Growth::Start, moon: full, harbour_path: full };
    let mut backdrop = Backdrop::default();
    let mut screen = raster::Screen::default();
    let began = Instant::now();
    let mut waited = None;
    loop {
        let input = egui::RawInput { screen_rect: Some(area), max_texture_side: Some(8192), ..Default::default() };
        let mut frame = ctx.run_ui(input, |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            backdrop.paint(&painter, &layout, built, 1.0);
            let mut stage = Stage::new(&layout);
            dress(&mut stage, &want);
            stage.paint(&painter);
            page(&painter, &layout);
        });
        screen.upload(&frame.textures_delta);
        frame.textures_delta.clear();
        if backdrop.ready() {
            // One more frame, so that everything uploaded is in place.
            if let Some(since) = waited {
                println!("ground ready after {since:?}");
                let primitives = ctx.tessellate(frame.shapes, frame.pixels_per_point);
                let pixels = screen.paint(size, banada_ui::look().ground, &primitives);
                let size = resvg::tiny_skia::IntSize::from_wh(size[0] as u32, size[1] as u32).expect("a size");
                resvg::tiny_skia::Pixmap::from_vec(pixels, size).expect("pixels").save_png(out).expect("written");
                return;
            }
            waited = Some(began.elapsed());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
