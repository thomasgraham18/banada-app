use std::collections::HashSet;

use super::{
    level::{nights, Ground, Night, Thing},
    world::{replay, Run, World, CELL, ON_BEAT},
};

fn play(night: &Night, presses: &[u32]) -> World {
    replay(night, &Run { version: night.version, wings: false, presses: presses.to_vec() }).unwrap()
}

fn place(night: &Night, w: &World) -> String {
    let cell = w.tick / CELL;
    format!("{}: bar {} cell {}, y {:.0}, {:?}", night.name, cell / 8 + 1, cell % 8 + 1, w.y, night.ground_at(w.tick))
}

/// Small made-up numbers, the same every time.
struct Dice(u64);

impl Dice {
    /// -n to n.
    fn off(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % (2 * n as u64 + 1)) as i32 - n
    }
}

fn ms(night: &Night, ms: f64) -> i32 {
    (ms / 1000.0 * night.ticks_a_second()).round() as i32
}

/// Go on from `w` like a person: hops come up to `sloppy` ms early or late,
/// and in water and air it makes up its mind only every `slow` ms, about a
/// line it sees a little wrong.
fn person(night: &Night, mut w: World, sloppy: f64, slow: f64, seed: u64) -> World {
    let mut dice = Dice(seed);
    let wrong = (slow / 7.0) as i32;
    let (sloppy, slow) = (ms(night, sloppy), ms(night, slow).max(1) as u32);
    let hops: Vec<u32> = night.cues.iter().filter(|c| matches!(night.ground_at(**c), Ground::Ice(_))).map(|c| c.saturating_add_signed(dice.off(sloppy))).collect();
    let (mut held, mut let_go) = (false, 0);
    while !w.crashed && !w.home {
        let line = |n: u32| night.path[((w.tick + n) as usize).min(night.path.len() - 1)];
        match night.ground_at(w.tick) {
            Ground::Ice(_) => held = hops.iter().any(|h| (*h..h + 4).contains(&w.tick)),
            Ground::Water if w.tick.is_multiple_of(slow) => {
                let ahead = slow + 6;
                held = w.y + w.v * (ahead as f32) < line(ahead) + dice.off(wrong) as f32;
            }
            Ground::Air if held => held = w.tick < let_go,
            Ground::Air if w.tick.is_multiple_of(slow) => {
                let soon = slow / 2;
                // Not before it would sink under the lowest bit coming up.
                let low = (0..CELL).map(line).fold(f32::MAX, f32::min);
                held = w.v < 1.0 && w.y + w.v * (soon as f32) <= low + 4.0 + dice.off(wrong) as f32;
                let_go = w.tick + 4;
            }
            _ => {}
        }
        w.step(night, held);
    }
    w
}

#[test]
fn each_night_has_a_way_through_on_the_beat() {
    for n in nights() {
        let w = play(n, &n.way);
        assert!(w.home, "{}", place(n, &w));
        assert!(w.aurora(n) && w.flawless(), "{}", n.name);
        assert!(w.best_streak as usize >= n.cues.len());
        assert_eq!(w.pearls, [false; 3], "{}: a pearl lies on the way", n.name);
        assert_eq!(w.percent(n), 100);
    }
}

#[test]
fn a_run_plays_back_exactly() {
    for n in nights() {
        for seed in 0..5 {
            let w = person(n, World::new(false), 90.0, 90.0, seed);
            let again = replay(n, &w.run(n)).unwrap();
            assert_eq!(again, w, "{}", n.name);
        }
        let old = Run { version: 1, ..Run::default() };
        assert!(replay(n, &old).is_none());
    }
}

#[test]
fn nobody_needs_to_be_perfect() {
    // How many of 60 tries a steady player gets home at least.
    let at_least = [57, 55, 55, 52, 50, 38];
    for (n, at_least) in nights().iter().zip(at_least) {
        let clears = |sloppy, slow| (0..60).filter(|s| person(n, World::new(false), sloppy, slow, *s).home).count();
        // A steady player gets through, and one all over the place doesn't.
        let steady = clears(40.0, 70.0);
        println!("{}: {steady} of 60 at 40 ms, {} at 60, {} at 160", n.name, clears(60.0, 100.0), clears(160.0, 200.0));
        assert!(steady >= at_least, "{}: only {steady} of 60; {}", n.name, place(n, &person(n, World::new(false), 40.0, 70.0, 1)));
        assert!(clears(160.0, 200.0) < 30, "{}", n.name);
    }
}

#[test]
fn nights_get_harder() {
    let hops: Vec<f64> = nights().iter().map(|n| n.cues.len() as f64 / f64::from(n.len()) * n.ticks_a_second()).collect();
    println!("{hops:.2?}");
    assert!(hops.last() > hops.first());
    assert!(nights().windows(2).all(|n| n[0].bpm < n[1].bpm));
    let has = |i: usize, g: Ground| nights()[i].ground.contains(&g);
    // Water comes with the third Night, open air with the fourth.
    assert_eq!([0, 1, 2, 3, 4, 5].map(|i| has(i, Ground::Water)), [false, false, true, true, true, true]);
    assert_eq!([0, 1, 2, 3, 4, 5].map(|i| has(i, Ground::Air)), [false, false, false, true, true, true]);
    for n in nights() {
        let seconds = f64::from(n.len()) / n.ticks_a_second();
        assert!((60.0..95.0).contains(&seconds), "{}: {seconds}", n.name);
        // A bar to settle in, and one to come home.
        assert!(n.cues[0] >= 8 * CELL && n.cues[n.cues.len() - 1] + 8 * CELL <= n.len(), "{}", n.name);
    }
}

/// Try everything near a pearl, at 6 ticks a decision, and see if somebody
/// who took it still gets home.
fn fetch(n: &Night, pearl: usize) -> bool {
    let at = n.pearls[pearl].0;
    let (start, end) = (at.saturating_sub(6 * CELL), at + 4 * CELL);
    let mut w = World::new(false);
    let mut presses = n.way.iter().peekable();
    let mut held = false;
    while w.tick < start {
        if presses.next_if(|t| **t == w.tick).is_some() {
            held = !held;
        }
        w.step(n, held);
    }
    let mut all = vec![w];
    let mut tick = start;
    while tick < end {
        let mut seen = HashSet::new();
        let mut next = vec![];
        for w in &all {
            for held in [false, true] {
                let mut w = w.clone();
                (0..6).for_each(|_| w.step(n, held));
                w.presses.clear();
                let key = ((w.y / 2.0) as i32, (w.v * 4.0) as i32, held, w.flaps, w.pearls[pearl], w.standing);
                if !w.crashed && (w.tick <= at + CELL || w.pearls[pearl]) && seen.insert(key) {
                    next.push(w);
                }
            }
        }
        all = next;
        tick += 6;
    }
    all.into_iter().any(|w| w.pearls[pearl] && person(n, w, 0.0, 0.0, 1).home)
}

#[test]
fn every_pearl_can_be_fetched() {
    let lost: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = nights().iter().flat_map(|n| (0..3).map(move |p| (n, p))).map(|(n, p)| (n, p, s.spawn(move || fetch(n, p)))).collect();
        all.into_iter().filter_map(|(n, p, found)| (!found.join().unwrap()).then(|| format!("{}: pearl {} at cell {}", n.name, p + 1, n.pearls[p].0 / CELL))).collect()
    });
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn doing_nothing_ends_soon() {
    for n in nights() {
        let w = play(n, &[]);
        assert!(w.crashed && w.percent(n) < 10, "{}", n.name);
    }
}

#[test]
fn on_the_beat_is_a_tight_window() {
    let n = &nights()[0];
    let cue = n.cues[0];
    for (late, on) in [(0, true), (ON_BEAT, true), (ON_BEAT + 1, false)] {
        let mut w = World::new(false);
        while w.tick <= cue + 10 {
            let held = w.tick >= cue + late && w.tick < cue + late + 3;
            w.step(n, held);
        }
        assert_eq!((w.last_press, w.streak > 0, w.flawless()), (Some((cue + late, on)), on, on), "{late}");
    }
}

#[test]
fn owls_and_puffins_have_a_flap_more() {
    let n = &nights()[3];
    let cliff = n.ground.iter().position(|g| *g == Ground::Air).unwrap() as u32 * CELL;
    let flaps = |wings| {
        let mut w = replay(n, &Run { version: n.version, wings, presses: n.way.iter().copied().filter(|t| *t < cliff).collect() }).unwrap();
        // It fell into the sea with every flap left.
        std::mem::take(&mut w.flaps)
    };
    assert_eq!(flaps(true), flaps(false) + 1);
}

#[test]
fn hazards_sit_on_the_grid() {
    for n in nights() {
        assert!(n.things.iter().all(|(t, _)| t % CELL == 0));
        assert!(n.cues.iter().all(|t| t % CELL == 0));
        // A gate leaves room for the buddy and some.
        assert!(n.things.iter().all(|(_, t)| !matches!(t, Thing::Gate(a, b) if b - a < 2.4 * World::TALL)));
    }
}

#[test]
fn a_broken_night_says_where() {
    let head = "night X\nbpm 100\nkey A minor\ntune A\nchords Am F C G\nA\n";
    let says = |lanes: &str| Night::parse(&format!("{head}{lanes}")).err().unwrap_or_default();
    assert!(says("ice .1......|........|........|.......").contains("needs 4 bars"));
    assert!(says("ice .1......|..1.....|.12.....|........").contains("no time to land"));
    assert!(says("ice .1......|........|........|........").contains("pearls"));
    assert!(says("ice g.......|...g....|........|........").contains("doesn't belong at bar 2, cell 4"));
}

/// What is played, exactly as it was before the music was redone. A change
/// to a lane, a tempo or the way through shows up here.
#[test]
fn the_music_never_changes_what_is_played() {
    let hashes: Vec<u64> = nights()
        .iter()
        .map(|n| {
            let played = format!("{:?}", (n.bpm, &n.ground, &n.things, &n.cues, &n.pearls, &n.way, &n.path));
            played.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
        })
        .collect();
    let as_before = [0x5382_5d5b_5e76_1e91, 0x6b08_4d21_9dfb_4834, 0x4cb3_2c73_e9d2_8d6a, 0x5168_6f60_8ed3_8887, 0x8c30_2884_9dd6_7f5c, 0x8eda_8f78_9c85_a638];
    assert_eq!(hashes, as_before, "{hashes:#x?}");
    // So the runs stored before still play back.
    let versions: Vec<u32> = nights().iter().map(|n| n.version).collect();
    assert_eq!(versions, [0x42b0_2499, 0x47f0_8e56, 0xbcbf_cea9, 0x133c_a6fd, 0x9e6c_a440, 0xa019_a9e2]);
}

#[test]
fn a_version_is_about_what_is_played() {
    let night = |music: &str, group: &str, lane: &str| {
        let text = format!("night X\nbpm 100\nkey A minor\ntune A\n{music}\n{group}\nice {lane}\nprl ...a....|...a....|...a....|........\n");
        Night::parse(&text).unwrap().version
    };
    let plain = night("chords Am F C G", "A", ".1......|........|........|........");
    assert_eq!(plain, night("chords F G Am Am", "A", ".1......|........|........|........"));
    assert_ne!(plain, night("chords Am F C G", "A", "..1.....|........|........|........"));
}
