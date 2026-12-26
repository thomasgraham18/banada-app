use super::*;

const PAGE: &str = include_str!("page.txt");
/// Bands the loudness is compared in, in Hz: the body of a thock, the tune,
/// what is above it, and the click.
const BANDS: [f32; 3] = [170.0, 700.0, 2_500.0];

#[test]
fn a_crowd_leaves_room_between_pegs_but_never_hides_the_slot() {
    let mut ear = Ear { crowd: 10, ..Ear::default() };
    let mut taps = Vec::new();
    let mut notes = Vec::new();
    for ms in 0..1000 {
        let now = ms as f64 / 1000.0;
        for sound in ear.hears(Cue::Block { row: 2, steps: 1, side: -0.75 }, now) {
            match sound.what {
                What::Thock(..) => { assert_eq!(sound.how.pan, 0.0); taps.push(ms); }
                What::Sing(_) => { assert_eq!(sound.how.pan, -0.6); notes.push(ms); }
                _ => panic!("unexpected slot cue"),
            }
        }
    }
    assert!((28..=29).contains(&taps.len()) && taps.windows(4).all(|w| w[3] - w[0] >= 105));
    assert!((14..=15).contains(&notes.len()) && notes.windows(2).all(|w| w[1] - w[0] >= 71));
    let slot = ear.hears(Cue::Land { tenths: 1000, side: 0.5 }, 1.0);
    assert_eq!(slot.iter().filter(|s| matches!(s.what, What::Tone(_))).count(), 13);
}

#[test]
fn a_tune_goes_up_to_the_right() {
    assert!((-10..15).all(|s| pitch(s) < pitch(s + 1)));
}

/// The same falls `scripts/plinko_page_sound.js` drops on the page, each in
/// frames of 1/60 s: (what is heard, chips in the air) by frame.
fn falls(name: &str) -> (usize, Vec<Vec<Cue>>, Vec<usize>) {
    let (chips, apart, long) = match name {
        "one" => (1, 1, 240),
        "ten" => (10, 6, 270),
        "sixty" => (60, 3, 480),
        _ => (0, 1, 720),
    };
    let (mut cues, mut crowd) = (vec![Vec::new(); long], vec![0; long]);
    for i in 0..chips {
        let (from, mut right) = (12 + i * apart, 0i32);
        let side = |right: i32, row: i32| (2 * right - row) as f32 * 40.0 / 700.0;
        for row in 0..12i32 {
            let at = from + 18 + row as usize * 8 + (i * 7 + row as usize * 5) % 5;
            cues[at].push(Cue::Block { row: row as u8, steps: (2 * right - row) as i8, side: side(right, row) });
            right += (((i as i32 * 73 + 41) * (row * 31 + 17)) >> 4) & 1;
        }
        let lands = from + 18 + 12 * 8 + 8;
        cues[lands].push(Cue::Land { tenths: [1000, 100, 40, 20, 10, 4, 2, 4, 10, 20, 40, 100, 1000][right as usize], side: side(right, 12) });
        crowd[from..lands].iter_mut().for_each(|c| *c += 1);
    }
    match name {
        "sixty" => cues[12].push(Cue::Pour),
        "slots" => {
            for (at, tenths) in [(12, 20), (102, 40), (192, 100), (312, 1000)] {
                cues[at].push(Cue::Land { tenths, side: 0.3 });
            }
            cues[540].push(Cue::Close);
            (0..4).for_each(|i| cues[640 + 10 * i].push(Cue::Arch(5 + i as u32)));
        }
        _ => {}
    }
    (long, cues, crowd)
}

fn app(name: &str) -> Tape {
    let (long, cues, crowd) = falls(name);
    let mut tape = Tape::default();
    for frame in 0..long {
        let cues: Vec<_> = cues[frame].iter().map(|&c| (c, 0.0)).collect();
        tape.frame(frame as f64 / 60.0, crowd[frame], &cues);
    }
    tape.frame(long as f64 / 60.0, 0, &[]);
    tape
}

fn named(what: What) -> String {
    match what {
        // Which of the four keys is up to the dice.
        What::Thock(_, lifts, weight) => format!("k{lifts}/{weight}"),
        What::Sing(step) => format!("n{step}"),
        What::Tone(step) => format!("t{step}"),
        What::Thump(size) => format!("b{size}"),
    }
}

/// How loud each band is, in dB, every quarter of a second.
fn loudness(pcm: &[f32]) -> Vec<[f32; 4]> {
    let mut low = [[0.0f32; 3]; 3];
    let keep = BANDS.map(|hz| 1.0 - (-TAU * hz / RATE as f32).exp());
    pcm.as_chunks::<{ RATE as usize / 4 * 2 }>().0.iter()
        .map(|part| {
            let mut power = [0.0f32; 4];
            for pair in part.as_chunks::<2>().0 {
                let (x, mut under) = ((pair[0] + pair[1]) / 2.0, 0.0);
                for band in 0..3 {
                    let mut y = x;
                    for stage in &mut low[band] {
                        *stage += (y - *stage) * keep[band];
                        y = *stage;
                    }
                    power[band] += (y - under) * (y - under);
                    under = y;
                }
                power[3] += (x - under) * (x - under);
            }
            power.map(|p| 10.0 * (p / (part.len() / 2) as f32).max(1e-9).log10())
        })
        .collect()
}

/// Keep the original page as a reference for single drops and every payout.
/// In a crowd only the pegs have new spacing. Check those separately below.
#[test]
fn it_is_the_pages_own_sound() {
    for name in ["one", "ten", "sixty", "slots"] {
        let tape = app(name);
        let mut lines = PAGE.lines().skip_while(|l| *l != format!("== {name}")).skip(1);
        let said: Vec<Vec<&str>> = lines.by_ref().take_while(|l| *l != "-- loudness").map(|l| l.split(' ').collect()).collect();
        let mut mine: Vec<(i32, String, f32)> = tape.log.iter().map(|(at, what, how)| ((at * 100.0).round() as i32, named(*what), how.gain)).collect();
        let mut page: Vec<(i32, String, f32)> = said.iter().map(|l| (l[0].parse().unwrap(), l[1].to_owned(), l[2].parse().unwrap())).collect();
        for list in [&mut mine, &mut page] {
            if matches!(name, "ten" | "sixty") {
                list.retain(|(_, what, _)| !(what.starts_with('n') || what.ends_with("/100")));
            }
            list.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        }
        assert_eq!(mine.iter().map(|m| (m.0, &m.1)).collect::<Vec<_>>(), page.iter().map(|m| (m.0, &m.1)).collect::<Vec<_>>(), "{name}");
        // The dice are worth up to 30 %.
        for (m, p) in mine.iter().zip(&page) {
            assert!((0.72..1.4).contains(&(m.2 / p.2)), "{name}: {m:?} on the page {p:?}");
        }
        let page: Vec<[f32; 4]> = lines.take_while(|l| !l.starts_with("==")).map(|l| std::array::from_fn(|i| l.split(' ').nth(i).unwrap().parse().unwrap())).collect();
        let mine = loudness(&tape.out);
        assert_eq!(mine.len(), page.len());
        for band in 0..4 {
            let heard: Vec<(f32, f32)> = mine.iter().zip(&page).map(|(m, p)| (m[band], p[band])).filter(|(_, p)| *p > -55.0).collect();
            if heard.len() < 3 {
                continue;
            }
            let off = heard.iter().map(|(m, p)| m - p).sum::<f32>() / heard.len() as f32;
            println!("{name} band {band}: {off:+.1} dB");
            assert!(off.abs() < 1.5, "{name}: band {band} is {off} dB off the page's");
        }
    }
}

/// `node scripts/plinko_page_sound.js <sound.js> <folder>`, then
/// `BANADA_PAGE_SOUND=<folder> cargo test -p client --bin banada -- write_the_page_down --ignored`
#[test]
#[ignore = "writes page.txt from the approved page"]
fn write_the_page_down() {
    let folder = std::path::PathBuf::from(std::env::var("BANADA_PAGE_SOUND").unwrap());
    let mut out = String::new();
    for name in ["one", "ten", "sixty", "slots"] {
        let floats = |file: String| -> Vec<f32> { std::fs::read(folder.join(file)).unwrap().as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect() };
        out += &format!("== {name}\n{}-- loudness\n", std::fs::read_to_string(folder.join(format!("{name}.txt"))).unwrap());
        for l in loudness(&floats(format!("{name}.raw"))) {
            out += &format!("{:.1} {:.1} {:.1} {:.1}\n", l[0], l[1], l[2], l[3]);
        }
        let mine: Vec<u8> = app(name).out.iter().flat_map(|s| s.to_le_bytes()).collect();
        std::fs::write(folder.join(format!("{name}-app.raw")), mine).unwrap();
    }
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/services/plinko_sounds/page.txt"), out).unwrap();
}

/// A slow PC hears of several chips at once: each still has its own note.
#[test]
fn a_slow_pc_keeps_the_tune() {
    let sung = |fps: usize| {
        let (long, cues, crowd) = falls("ten");
        let mut tape = Tape::default();
        for frame in (0..long).step_by(60 / fps) {
            let part: Vec<_> = (0..60 / fps).filter_map(|back| Some((back, frame.checked_sub(back)?))).flat_map(|(back, at)| cues[at].iter().map(move |&c| (c, back as f32 / 60.0))).collect();
            tape.frame(frame as f64 / 60.0, crowd[frame], &part);
        }
        tape.log.iter().filter(|l| matches!(l.1, What::Sing(_))).count()
    };
    let (fast, slow) = (sung(60), sung(15));
    assert!(slow * 10 >= fast * 9, "{fast} notes at 60 frames a second, {slow} at 15");
}

#[test]
fn every_sound_is_on_the_shelf_and_ends_quietly() {
    let mut shelf = Shelf::default();
    while shelf.stock() {}
    let made = shelf.0.len();
    for name in ["ten", "sixty", "slots"] {
        for (_, what, _) in app(name).log {
            shelf.get(what);
        }
    }
    assert_eq!(shelf.0.len(), made);
    for (what, wave) in &shelf.0 {
        let loudest = wave.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!((0.3..=1.0).contains(&loudest), "{what:?}: {loudest}");
        assert!(wave.len() < 3 * RATE as usize && wave[wave.len() - 40..].iter().all(|s| s.abs() < 0.02), "{what:?}");
    }
}
