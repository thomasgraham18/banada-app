//! The drawings: a face in a box of 512, a side in a strip of 1440 by 64.

use banada_core::buddy::{Buddy, Glow, Species, Stage, Temper};

use super::{ChipSet, BIG, COLORS, DULL, RED};
use crate::{buddy::Dressed, decks::Who};

const FLAME: &str = "M12 2C13 8 19 10 18 16C17 23 7 23 6 16C5.6 12 8 11 8.5 8C10 10 10.5 11 11 12C13 9 12 5 12 2Z";
const PAW: &str = "M12 12.5C16 12.5 19 16 18 19C17 21.5 14.5 19.5 12 19.5C9.5 19.5 7 21.5 6 19C5 16 8 12.5 12 12.5ZM5.5 8.5a2.4 2.9 0 1 0 .1 0ZM9.5 4.5a2.4 2.9 0 1 0 .1 0ZM14.5 4.5a2.4 2.9 0 1 0 .1 0ZM18.5 8.5a2.4 2.9 0 1 0 .1 0Z";
const CROWN: &str = "M3 18L2 7L8 11L12 4L16 11L22 7L21 18Z";
const SIX: [f32; 6] = [30.0, 90.0, 150.0, 210.0, 270.0, 330.0];

/// A point `r` out from the middle at `a` degrees.
fn point(a: f32, r: f32) -> String {
    let (s, c) = a.to_radians().sin_cos();
    format!("{:.1} {:.1}", 256.0 + c * r, 256.0 + s * r)
}

fn disc(r: f32, fill: &str) -> String {
    format!(r#"<circle cx="256" cy="256" r="{r}" fill="{fill}"/>"#)
}

fn ring(r: f32, color: &str, width: f32) -> String {
    format!(r#"<circle cx="256" cy="256" r="{r}" fill="none" stroke="{color}" stroke-width="{width}"/>"#)
}

/// A piece of a ring, `half` degrees each side of `a`, from `r0` out to `r1`.
fn wedge(a: f32, half: f32, r0: f32, r1: f32, fill: &str) -> String {
    format!(r#"<path d="M{}A{r1} {r1} 0 0 1 {}L{}A{r0} {r0} 0 0 0 {}Z" fill="{fill}"/>"#, point(a - half, r1), point(a + half, r1), point(a + half, r0), point(a - half, r0))
}

/// `inner`, drawn round the origin, set `r` out at `a` degrees with its top out.
fn out_at(a: f32, r: f32, inner: &str) -> String {
    format!(r#"<g transform="translate(256 256) rotate({}) translate(0 {})">{inner}</g>"#, a + 90.0, -r)
}

/// A path drawn in a box of 24, its middle at `(x, y)`, `s` times as large.
fn shape(d: &str, x: f32, y: f32, s: f32, paint: &str) -> String {
    format!(r#"<g transform="translate({x} {y}) scale({s}) translate(-12 -12)"><path d="{d}" {paint}/></g>"#)
}

fn rect(x: f32, y: f32, w: f32, h: f32, fill: &str) -> String {
    format!(r#"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" fill="{fill}"/>"#)
}

/// The same numbers every time.
fn seeded(seed: u64) -> impl FnMut() -> f32 {
    let mut s = seed;
    move || {
        s = s * 48_271 % 2_147_483_647;
        s as f32 / 2_147_483_647.0
    }
}

/// The big chip's black body and grain.
fn matte() -> String {
    let mut out = disc(254.0, "#191a1d") + &ring(250.0, "#43464d", 7.0);
    let mut r = seeded(7);
    for i in 0..1100 {
        let (a, d) = (i as f32 * 2.39996, ((i as f32 + 0.5) / 1100.0).sqrt() * 246.0);
        let fill = if i % 2 == 1 { r#"#fff" opacity=".11"# } else { r#"#000" opacity=".55"# };
        out += &rect(256.0 + a.cos() * d, 256.0 + a.sin() * d, 3.0 + r(), 3.0, fill);
    }
    out
}

/// Chevrons round the rim and an eight-sided field in the middle.
fn field(ink: &str) -> String {
    let mut out = String::new();
    for a in SIX {
        for k in [236.0, 208.0] {
            out += &format!(r#"<path d="M{}L{}L{}" fill="none" stroke="{ink}" stroke-width="10"/>"#, point(a - 9.0, k), point(a, k - 20.0), point(a + 9.0, k));
        }
    }
    let eight: Vec<String> = (0..8).map(|i| point(i as f32 * 45.0 + 22.5, 166.0)).collect();
    out + &format!(r##"<path d="M{}Z" fill="#0b0c0e" stroke="{ink}" stroke-width="7"/>"##, eight.join("L"))
}

/// The middle of a set's big chip.
fn patch(set: ChipSet) -> (String, Option<Who>) {
    let red = format!(r#"fill="{RED}""#);
    match set {
        ChipSet::Campfire => (shape(FLAME, 256.0, 172.0, 6.2, &red), None),
        ChipSet::EightBit => {
            let rows = ["#..#..#", "##.#.##", "#######", "#######"];
            let lit = rows.iter().enumerate().flat_map(|(j, row)| row.chars().enumerate().filter(|c| c.1 == '#').map(move |(i, _)| rect(203.5 + i as f32 * 15.0, 138.0 + j as f32 * 15.0, 15.5, 15.5, RED)));
            (lit.collect(), None)
        }
        ChipSet::NightDrive => {
            let slats: String = [176.0, 194.0, 212.0].iter().enumerate().map(|(i, &y)| rect(170.0, y, 172.0, 6.0 + i as f32 * 3.0, "#0b0c0e")).collect();
            (format!(r#"<clipPath id="sun"><rect x="160" y="110" width="192" height="120"/></clipPath><g clip-path="url(#sun)"><circle cx="256" cy="196" r="68" fill="{RED}"/>{slats}</g>"#), None)
        }
        ChipSet::DragonKeep => {
            let who = Dressed { stage: Stage::Elder, ..Dressed::plain(Buddy { species: Species::Dragon, glow: Glow::Cyan, accent: Glow::Amber, temper: Temper::Nosy, aura: None }) };
            (String::new(), Some(Who::Buddy(who)))
        }
        ChipSet::HighRoller => (format!(r#"<text x="256" y="228" text-anchor="middle" font-family="Yellowtail" font-size="150" fill="{RED}">B</text>"#), None),
        ChipSet::BuddyCourt => (String::new(), Some(Who::Walrus)),
        ChipSet::Tactical => (String::new(), None),
    }
}

/// The face as SVG, and the 3D figure to stand in its middle.
pub(super) fn face(set: Option<ChipSet>, chip: usize) -> (String, Option<Who>) {
    if chip >= BIG {
        let (middle, who) = set.map_or((String::new(), None), patch);
        return (matte() + &field(RED) + &middle, who);
    }
    let Some(set) = set else { return (String::new(), None) };
    let m = COLORS[chip];
    let body = match set {
        ChipSet::Campfire => {
            let mut r = seeded(11 + chip as u64);
            let bark: String = (0..26).map(|i| {
                let a = i as f32 * 360.0 / 26.0 + r() * 6.0;
                let half = 1.6 + r() * 1.6;
                wedge(a, half, 188.0 + r() * 24.0, 240.0, "#3a2015")
            }).collect();
            let rings: String = [160.0, 136.0, 108.0].iter().map(|&k| ring(k, r##"#ffbe78" stroke-opacity=".22"##, 6.0)).collect();
            format!(
                "{}{}{bark}{}{rings}{}{}",
                disc(254.0, "#2a1710"),
                disc(238.0, m),
                disc(178.0, "#4a2a18"),
                shape(FLAME, 256.0, 142.0, 4.6, r##"fill="#ff7a2a""##),
                shape(FLAME, 256.0, 156.0, 2.4, r##"fill="#ffd36b""##),
            )
        }
        ChipSet::EightBit => {
            // Sixteen blocks across, the outer ones lit, the rim's checked.
            let mut blocks = String::new();
            for y in 0..16 {
                for x in 0..16 {
                    let d = (x as f32 * 32.0 - 240.0).hypot(y as f32 * 32.0 - 240.0);
                    if d > 170.0 {
                        blocks += &rect(x as f32 * 32.0, y as f32 * 32.0, 32.5, 32.5, if (x + y) % 2 == 1 && d > 210.0 { "#05070d" } else { m });
                    }
                }
            }
            let dots: String = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().map(|&(x, y)| rect(244.0 + x * 100.0, 244.0 + y * 100.0, 24.0, 24.0, m)).collect();
            format!(r##"{}<clipPath id="chip"><circle cx="256" cy="256" r="248"/></clipPath><g clip-path="url(#chip)">{blocks}</g>{}{}{dots}"##, disc(254.0, "#05070d"), ring(250.0, m, 10.0), disc(164.0, "#05070d"))
        }
        ChipSet::NightDrive => {
            let gaps: String = [45.0, 135.0, 225.0, 315.0].iter().map(|&a| wedge(a, 7.0, 192.0, 254.0, "#12082a")).collect();
            let slats: String = [236.0, 262.0, 288.0].iter().enumerate().map(|(i, &y)| rect(100.0, y, 312.0, 7.0 + i as f32 * 4.0, "#1a0b33")).collect();
            let across: String = [342, 372, 410].iter().map(|y| format!("M60 {y}H452")).collect();
            let away: String = (-3..=3).map(|x| format!("M{} 342L{} 440", 256 + x * 26, 256 + x * 110)).collect();
            format!(
                r##"{}{}{}{gaps}{}<clipPath id="mid"><circle cx="256" cy="256" r="172"/></clipPath><g clip-path="url(#mid)">{}<linearGradient id="sun" x1="0" y1="112" x2="0" y2="336" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#ffd24a"/><stop offset="1" stop-color="#ff3d9a"/></linearGradient><circle cx="256" cy="224" r="112" fill="url(#sun)" opacity=".75"/>{slats}<path d="{across}{away}" stroke="#ff4fb0" stroke-width="4" fill="none"/></g>"##,
                disc(254.0, "#12082a"),
                ring(222.0, m, 52.0),
                ring(186.0, "#12082a", 12.0),
                ring(250.0, "#ff4fb0", 6.0),
                disc(172.0, "#1a0b33"),
            )
        }
        ChipSet::DragonKeep => {
            let mut scales = String::new();
            for (k, n, turn) in [(228.0, 22, 0.0), (196.0, 19, 9.0)] {
                for i in 0..n {
                    scales += &out_at(i as f32 * 360.0 / n as f32 + turn, k, r##"<path d="M29.85 -3A30 30 0 0 1 -29.85 -3" fill="none" stroke="#1d1a22" stroke-width="9"/>"##);
                }
            }
            let mut r = seeded(13 + chip as u64);
            let grit: String = (0..90).map(|_| {
                let (a, d) = (r() * std::f32::consts::TAU, r() * 160.0);
                rect(256.0 + a.cos() * d, 256.0 + a.sin() * d, 5.0, 5.0, r##"#6c6258" opacity=".45"##)
            }).collect();
            let studs: String = [0.0, 90.0, 180.0, 270.0].iter().map(|&a| out_at(a, 174.0, r##"<circle r="17" fill="#c9a15a"/><circle cx="-4" cy="-4" r="6" fill="#fff1c8"/>"##)).collect();
            format!("{}{}{scales}{}{}{grit}{studs}", disc(254.0, "#1d1a22"), disc(244.0, m), disc(176.0, "#cfc6b4"), ring(174.0, "#6c6258", 14.0))
        }
        ChipSet::HighRoller => {
            let around: String = SIX.iter().map(|&a| wedge(a, 10.0, 172.0, 238.0, "#f7efdd") + &out_at(a + 30.0, 204.0, r##"<path d="M0 -24L18 0L0 24L-18 0Z" fill="#f7efdd"/>"##)).collect();
            format!("{}{}{around}{}{}{}{}", disc(254.0, "#c99a2e"), disc(236.0, m), ring(240.0, "#7a5a12", 5.0), disc(172.0, "#f7efdd"), ring(170.0, "#c99a2e", 14.0), ring(148.0, "#c99a2e", 4.0))
        }
        ChipSet::BuddyCourt => {
            let paws: String = SIX.iter().map(|&a| out_at(a, 208.0, &shape(PAW, 0.0, 0.0, 3.1, r##"fill="#fbf6ec""##))).collect();
            format!("{}{}{paws}{}{}{}", disc(254.0, "#8d7bd6"), disc(242.0, m), disc(170.0, "#fbf6ec"), ring(168.0, "#2a2160", 9.0), shape(CROWN, 256.0, 156.0, 4.0, r##"fill="#f4a63c" stroke="#2a2160" stroke-width="1.4""##))
        }
        ChipSet::Tactical => matte() + &field(DULL[chip]),
    };
    (body, None)
}

/// The side as SVG, the part past either end of the strip drawn at the other.
pub(super) fn side(set: Option<ChipSet>, chip: usize) -> String {
    let base = |fill: &str| rect(0.0, 0.0, 1440.0, 64.0, fill);
    let wrapped = |x: f32, y: f32, w: f32, h: f32, fill: &str| [-1440.0, 0.0, 1440.0].iter().map(|d| rect(x + d, y, w, h, fill)).collect::<String>();
    // Where `n` even places fall, the first `off` degrees round.
    let every = |n: u32, off: f32| (0..n).map(move |i| (i as f32 * 360.0 / n as f32 + off) % 360.0 * 4.0);
    let slashes = |ink: &str, w: f32| {
        let knurl: String = (0..60).map(|i| format!(r##"<path d="M{x} 8V56" stroke="#2b2d31" stroke-width="7"/>"##, x = 6 + i * 24)).collect();
        let cuts: String = every(6, 30.0)
            .flat_map(|x| [-1440.0, 0.0, 1440.0].map(|d| format!(r#"<path d="M{} 0h{w}l30 64h{}Z" fill="{ink}"/>"#, x + d - w / 2.0 - 15.0, -w)))
            .collect();
        base("#111214") + &knurl + &cuts
    };
    if chip >= BIG {
        return slashes(RED, 38.0);
    }
    let Some(set) = set else { return String::new() };
    let m = COLORS[chip];
    match set {
        ChipSet::Campfire => {
            let mut r = seeded(31);
            let mut out = base(m);
            for i in 0..32 {
                let x = i as f32 * 46.0;
                out += &wrapped(x, 0.0, 12.0 + r() * 14.0, 10.0 + r() * 14.0, "#3a2015");
                let (y, w) = (54.0 - r() * 14.0, 10.0 + r() * 14.0);
                out += &wrapped(x + 22.0, y, w, 30.0, "#3a2015");
            }
            for _ in 0..40 {
                out += &wrapped(r() * 1440.0, 26.0 + r() * 14.0, 6.0, 5.0, r##"#fff0c8" opacity=".45"##);
            }
            out
        }
        ChipSet::EightBit => base(m) + &(0..24).map(|i| rect(i as f32 * 60.0, 0.0, 30.0, 20.0, "#05070d") + &rect(i as f32 * 60.0 + 30.0, 44.0, 30.0, 20.0, "#05070d")).collect::<String>(),
        ChipSet::NightDrive => base("#12082a") + &rect(0.0, 7.0, 1440.0, 21.0, m) + &rect(0.0, 36.0, 1440.0, 21.0, m) + &every(8, 22.0).map(|x| wrapped(x - 14.0, 0.0, 28.0, 64.0, "#12082a")).collect::<String>(),
        ChipSet::DragonKeep => {
            let studs: String = every(12, 15.0).map(|x| wrapped(x - 17.0, 0.0, 34.0, 64.0, "#342e3b") + &format!(r##"<circle cx="{x}" cy="32" r="10" fill="#c9a15a"/>"##)).collect();
            base(m) + &rect(0.0, 0.0, 1440.0, 9.0, "#342e3b") + &rect(0.0, 55.0, 1440.0, 9.0, "#342e3b") + &studs
        }
        ChipSet::HighRoller => base(m) + &every(6, 30.0).map(|x| wrapped(x - 34.0, 0.0, 68.0, 64.0, "#f7efdd")).collect::<String>() + &rect(0.0, 0.0, 1440.0, 11.0, "#d5a93c") + &rect(0.0, 53.0, 1440.0, 11.0, "#d5a93c"),
        ChipSet::BuddyCourt => base(m) + &every(6, 30.0).map(|x| wrapped(x - 30.0, 0.0, 60.0, 64.0, "#fbf6ec") + &shape(PAW, x, 33.0, 2.4, &format!(r#"fill="{m}""#))).collect::<String>(),
        ChipSet::Tactical => slashes(DULL[chip], 84.0),
    }
}
