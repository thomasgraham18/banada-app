//! What a player really hears, page by page, worst moments included. Every
//! sound goes through its own service's `tick`, just as in the app, on a clock
//! of 60 frames a second.

use std::collections::BTreeMap;

use banada_ui::island::{Heard, Kind};
use eframe::egui;

use super::{
    super::{
        brick_sounds, card_sounds,
        card_sounds::Cue,
        chip_sounds::{self, Handling},
        clicks, igloo_sound,
        igloo_sound::Hit,
        island_sounds, mixer, place_sounds, plinko_sounds, table_music, tape,
        voices::{self, Line},
    },
    meter::Frames,
};

/// The sounds of a page, each group apart.
pub type Page = BTreeMap<&'static str, Frames>;

/// Something that happens at a second of the scene.
pub enum Do {
    Card(Cue),
    Chips(Handling, usize, f32),
    Knock,
    Click,
    Say(&'static str, Line),
    Brick(brick_sounds::Cue),
    Plinko(plinko_sounds::Cue),
    Block(Heard),
    Hit(Hit),
    Bed(f32, f32),
    Stakes(usize),
    Burn(bool),
}

/// What sounds all the while.
#[derive(Clone, Copy, PartialEq)]
pub enum Under {
    /// A page's music, from its loudest stretch: (track, second).
    Music(usize, f64),
    /// A game in the igloo: a track, and the fire.
    Game(usize, f64),
    /// Home: the music, wind and fire, and steps in the snow.
    Home(usize, f64),
    /// Brick by Brick: its own music, and the fire.
    Bricks,
    /// Igloo 21's own band.
    Igloo,
}

pub struct Scene {
    pub name: &'static str,
    pub secs: f64,
    pub under: Under,
    pub plan: Vec<(f64, Do)>,
    /// Plinko's chips in the air.
    pub crowd: usize,
}

fn buttons(ctx: &egui::Context) {
    ctx.output_mut(|o| o.events.push(egui::output::OutputEvent::Clicked(egui::WidgetInfo::labeled(egui::Role::Button, true, "x"))));
}

/// Plays `scene` with every volume at `notch`.
pub fn play(scene: Scene, notch: u8) -> Page {
    let Scene { secs, under, mut plan, crowd, .. } = scene;
    plan.sort_by(|a, b| b.0.total_cmp(&a.0));
    let busy = !plan.is_empty();
    let ctx = egui::Context::default();
    let igloo = under == Under::Igloo;
    let fire = matches!(under, Under::Game(..) | Under::Bricks);
    let mut band = (igloo || fire).then(igloo_sound::rehearsal).flatten();
    let share = card_sounds::level(notch) / card_sounds::level(card_sounds::USUAL_NOTCH);
    let mut mixed: Frames = Vec::new();
    if let Some(band) = &mut band {
        let own = igloo.then_some(share);
        band.set(mixer::Levels { song: own, room: Some(share), hits: own, cards: own });
        // The song's loudest stretch comes some way in.
        band.render(&mut vec![0.0; 2 * mixer::frames(9.0) as usize]);
    }
    let mut talking = Vec::new();
    let mut plinko = plinko_sounds::Tape::at(notch);
    tape::start();
    for frame in 0..(secs * 60.0) as usize {
        let now = frame as f64 / 60.0;
        let mut falls = Vec::new();
        let input = egui::RawInput { time: Some(now), focused: true, ..Default::default() };
        let mut drawn = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx();
            while plan.last().is_some_and(|p| p.0 <= now) {
                let Some((_, what)) = plan.pop() else { break };
                match what {
                    Do::Card(cue) => card_sounds::play(cue, now),
                    Do::Chips(what, count, force) => chip_sounds::handled(what, count, force),
                    Do::Knock => card_sounds::knock(2, true, 1.0),
                    Do::Click => buttons(ctx),
                    Do::Say(who, line) => voices::say(who, line, now),
                    Do::Brick(cue) => brick_sounds::play(cue),
                    Do::Plinko(cue) => falls.push((cue, 0.0)),
                    Do::Block(heard) => island_sounds::play(heard, now),
                    Do::Hit(hit) => band.iter_mut().for_each(|b| b.hit(hit, b.now())),
                    Do::Bed(level, secs) => band.iter_mut().for_each(|b| b.bed(level, secs)),
                    Do::Stakes(n) => band.iter_mut().for_each(|b| b.stakes(n)),
                    Do::Burn(on) => band.iter_mut().for_each(|b| b.burn(on)),
                }
            }
            if matches!(under, Under::Home(..)) {
                // Walking about, where anything happens at all.
                let along = if busy { now * 9.0 } else { 0.0 };
                place_sounds::home(ctx, true, along as f32, 0.0);
            }
            let notch = Some(notch);
            tape::at(now, "clicks");
            clicks::heard(ctx, notch);
            tape::at(now, "cards");
            card_sounds::tick(ctx, notch, notch, igloo);
            tape::at(now, "bricks");
            brick_sounds::tick(ctx, notch);
            tape::at(now, "island");
            island_sounds::tick(ctx, notch);
            tape::at(now, "place");
            // Its steps; the wind and the fire are added below.
            place_sounds::tick(ctx, notch, voices::talking(now));
            tape::at(now, "voice");
            voices::tick(ctx, notch, true);
        });
        drawn.textures_delta.clear();
        if crowd > 0 {
            plinko.frame(now, crowd, &falls);
        }
        talking.push(voices::talking(now));
        if let Some(band) = &mut band {
            band.talk(voices::talking(now));
            let mut block = vec![0.0; 2 * tape::RATE as usize / 60];
            band.render(&mut block);
            mixed.extend(block.as_chunks::<2>().0);
        }
    }
    tape::at(secs, "end");
    let mut heard = tape::take().buses;
    if crowd > 0 {
        heard.insert("plinko", plinko.out.as_chunks::<2>().0.to_vec());
    }
    if band.is_some() {
        heard.insert(if igloo { "igloo" } else { "fire" }, mixed);
    }
    if let Under::Music(n, from) | Under::Home(n, from) | Under::Game(n, from) = under {
        let lift = if crowd > 0 { table_music::AT_PLINKO } else { 1.0 };
        if let Some(music) = table_music::heard(n, from, &talking, notch, lift, matches!(under, Under::Home(..))) {
            heard.insert("music", music.as_chunks::<2>().0.iter().map(|f| f.map(|s| f32::from(s) / 32768.0)).collect());
        }
    }
    if matches!(under, Under::Home(..)) && place_sounds::HAVE {
        heard.insert("village", place_sounds::heard(&talking, notch).as_chunks::<2>().0.iter().map(|f| f.map(|s| f32::from(s) / 32768.0)).collect());
    }
    if under == Under::Bricks {
        // Well into its full part.
        if let Some(music) = table_music::heard_bricks(40.0, &talking, notch) {
            heard.insert("music", music.as_chunks::<2>().0.iter().map(|f| f.map(|s| f32::from(s) / 32768.0)).collect());
        }
    }
    let long = (secs * f64::from(tape::RATE)) as usize;
    heard.values_mut().for_each(|bus| bus.resize(long, [0.0; 2]));
    heard
}

/// Home's wind and fire, and the music there, with nobody about.
pub fn beds(notch: u8) -> Option<(Frames, Frames)> {
    let mut page = play(Scene { name: "", secs: 14.0, under: Under::Home(0, 20.0), plan: Vec::new(), crowd: 0 }, notch);
    Some((page.remove("village")?, page.remove("music")?))
}

/// All of it together, as Windows adds it up.
pub fn together(heard: &Page) -> Frames {
    let mut sum: Frames = Vec::new();
    for bus in heard.values() {
        sum.resize(sum.len().max(bus.len()), [0.0; 2]);
        sum.iter_mut().zip(bus).for_each(|(s, b)| *s = [s[0] + b[0], s[1] + b[1]]);
    }
    sum
}

fn every(from: f64, apart: f64, n: usize, mut what: impl FnMut(usize) -> Do) -> Vec<(f64, Do)> {
    (0..n).map(|i| (from + apart * i as f64, what(i))).collect()
}

fn block(dug: bool, kind: Kind) -> Do {
    Do::Block(Heard { dug, kind, after: 0.0, high: 3, pan: 0.3 })
}

/// The loudest stretch of each track.
const LOUD: [f64; 3] = [58.0, 102.0, 181.0];

pub fn all() -> Vec<Scene> {
    use brick_sounds::Cue as B;
    use plinko_sounds::Cue as P;
    let kinds = [Kind::Snow, Kind::Earth, Kind::Stone, Kind::Wood, Kind::Ice, Kind::Lamp];
    let page = |mut plan: Vec<(f64, Do)>, name, who, under| {
        plan.extend(every(2.0, 0.6, 6, |_| Do::Click));
        plan.push((8.0, Do::Say(who, Line::Hello)));
        Scene { name, secs: 14.0, under, plan, crowd: 0 }
    };
    let mut scenes = vec![
        page(Vec::new(), "Home", "mick", Under::Home(0, LOUD[0])),
        page(Vec::new(), "An ordinary page", "laura", Under::Music(2, LOUD[2])),
        page(every(10.0, 0.35, 11, |i| block(i > 5, kinds[i % 6])), "Minecraft", "josh", Under::Music(1, LOUD[1])),
    ];

    // Hold'em: a deal, bets, everything in, the pot.
    let mut plan = vec![(0.3, Do::Card(Cue::Shuffle)), (12.0, Do::Card(Cue::Win)), (12.1, Do::Card(Cue::Sweep)), (12.1, Do::Say(voices::WALRUS, Line::BigPot))];
    plan.extend(every(3.5, 0.14, 12, |_| Do::Card(Cue::Deal)));
    plan.extend(every(6.0, 0.3, 6, |_| Do::Card(Cue::Bet)));
    plan.extend(every(8.5, 0.2, 5, |_| Do::Card(Cue::Turn)));
    scenes.push(Scene { name: "Hold'em", secs: 16.0, under: Under::Game(0, LOUD[0]), plan, crowd: 0 });

    // Igloo 21, a calm round: betting, dealing, chips to play with, his voice.
    let mut plan = vec![(8.0, Do::Say(voices::WALRUS, Line::TipAsk)), (7.6, Do::Card(Cue::Win)), (7.8, Do::Card(Cue::Land)), (12.0, Do::Chips(Handling::Spill, 20, 1.0)), (13.5, Do::Knock)];
    plan.extend(every(0.5, 0.25, 6, |_| Do::Card(Cue::Bet)));
    plan.extend(every(2.5, 0.25, 6, |_| Do::Card(Cue::Deal)));
    plan.extend(every(5.0, 0.7, 3, |_| Do::Card(Cue::Turn)));
    scenes.push(Scene { name: "Igloo 21, a round", secs: 16.0, under: Under::Igloo, plan, crowd: 0 });
    // Playing with your chips while he waits: calmly, then as wild as it goes.
    use Handling as H;
    let mut plan: Vec<(f64, Do)> = [(H::Pick, 1, 0.3), (H::Stack, 1, 0.3), (H::Pick, 5, 0.5), (H::Stack, 5, 0.5), (H::Toss, 1, 0.5), (H::Land, 1, 0.5)].into_iter().enumerate().map(|(i, (what, n, force))| (0.8 + 0.7 * i as f64, Do::Chips(what, n, force))).collect();
    plan.extend(every(5.5, 0.3, 12, |i| Do::Chips(H::Hit, i + 1, 1.0)));
    plan.extend(every(5.65, 0.6, 6, |_| Do::Chips(H::Toss, 3, 1.0)));
    plan.extend(every(9.5, 0.9, 3, |_| Do::Chips(H::Spill, 40, 1.0)));
    plan.extend(every(9.7, 0.15, 14, |_| Do::Chips(H::Land, 1, 1.0)));
    scenes.push(Scene { name: "Igloo 21, playing with chips", secs: 13.0, under: Under::Igloo, plan, crowd: 0 });
    scenes.push(big_win());

    // Brick by Brick: calm taps, a flurry, the burst, a landmark, bricks about.
    let mut plan = vec![(13.0, Do::Brick(B::Burst)), (13.05, Do::Brick(B::Double)), (15.0, Do::Brick(B::Slam)), (16.0, Do::Brick(B::Build)), (15.2, Do::Say("mick", Line::Chatter))];
    plan.extend(every(1.0, 0.3, 12, |i| Do::Brick(B::Tap(i as u8 + 1))));
    plan.extend(every(6.0, 0.11, 50, |i| Do::Brick(B::Tap(i as u8 % 20))));
    plan.extend(every(17.5, 0.03, 40, |i| Do::Brick(B::Clack(2.0 + (i % 7) as f32))));
    scenes.push(Scene { name: "Brick by Brick", secs: 20.0, under: Under::Bricks, plan, crowd: 0 });

    // Plinko: one chip, and then a great many with the best slots among them.
    let chip = |from: f64| {
        let mut plan = every(from, 0.16, 12, |i| Do::Plinko(P::Block { row: i as u8, steps: i as i8 / 2, side: 0.1 }));
        plan.push((from + 2.0, Do::Plinko(P::Land { tenths: 20, side: 0.2 })));
        plan
    };
    scenes.push(Scene { name: "Plinko, chip by chip", secs: 12.0, under: Under::Game(0, LOUD[0]), plan: (0..4).flat_map(|i| chip(1.0 + 2.5 * f64::from(i))).collect(), crowd: 1 });
    let mut plan = every(1.0, 0.017, 600, |i| Do::Plinko(P::Block { row: (i % 12) as u8, steps: (i % 15) as i8 - 7, side: (i % 9) as f32 / 5.0 - 0.8 }));
    plan.extend(every(3.0, 0.05, 160, |i| Do::Plinko(P::Land { tenths: [2, 5, 10, 20, 40][i % 5], side: 0.3 })));
    plan.extend([(6.0, Do::Plinko(P::Land { tenths: 1000, side: 0.9 })), (6.1, Do::Plinko(P::Land { tenths: 200, side: -0.9 })), (8.0, Do::Plinko(P::Pour))]);
    scenes.push(Scene { name: "Plinko, a hundred chips", secs: 14.0, under: Under::Game(0, LOUD[0]), plan, crowd: 100 });
    scenes
}

/// Igloo 21 at its fullest: three top bets, the slow card, the count to a huge
/// win that burns, a rare hand, chips flying, and Mr. Walrus grumbling.
pub fn big_win() -> Scene {
    let mut plan = vec![(0.0, Do::Stakes(3)), (0.2, Do::Bed(0.1, 0.5)), (1.2, Do::Hit(Hit::Lift)), (2.2, Do::Hit(Hit::Snap)), (3.2, Do::Bed(0.45, 0.5))];
    // The count's steps, as the page spaces them.
    let weights: Vec<f64> = (0..20).map(|i| 1.0 - 0.62 * (f64::from(i) / 19.0).powf(0.8)).collect();
    let sum: f64 = weights.iter().sum();
    let mut at = 3.5;
    for i in 0..20u8 {
        plan.push((at, Do::Hit(Hit::Tick { step: i + 1, of: 20 })));
        if i == 14 {
            plan.extend([(at, Do::Bed(0.3, 0.4)), (at, Do::Burn(true))]);
        }
        if i < 19 {
            at += weights[usize::from(i)] / sum * 2.9;
        }
    }
    let land = at + 0.26;
    plan.extend([
        (land, Do::Hit(Hit::Land(3))),
        (land, Do::Bed(1.0, 2.2)),
        (land, Do::Card(Cue::Burst)),
        (land + 0.05, Do::Card(Cue::Win)),
        (land + 0.42, Do::Hit(Hit::Rare)),
        (land + 0.5, Do::Say(voices::WALRUS, Line::Grumble)),
        (land + 3.4, Do::Burn(false)),
    ]);
    plan.extend(every(land + 0.3, 0.12, 8, |_| Do::Card(Cue::Land)));
    Scene { name: "Igloo 21, a huge win", secs: 14.0, under: Under::Igloo, plan, crowd: 0 }
}
