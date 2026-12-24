//! The country: mountains, the sea and its ice, the main land with its cliff,
//! the far woods and the terraces things stand on.

use eframe::egui::{vec2, Color32};

use super::{fall, group};
use crate::{
    scene::{
        layout::{lerp, Group, Layout},
        palette::Palette,
        rng::Scatter,
    },
    sprite::hex,
};

pub(super) fn country(out: &mut String, layout: &Layout, p: &Palette) {
    let village = layout.offset(Group::Village);
    let shore = layout.offset(Group::Shore);
    let down = vec2(0.0, village.y);
    group(out, down, &mountains(layout, p));
    group(out, shore, &sea(layout, p));
    group(out, shore, &far_ice(layout, p));
    group(out, shore, &waves(layout, p));
    group(out, shore, &bergs(p));
    group(out, shore, &floes(p));
    group(out, shore, &mainland(layout, p));
    group(out, down, &woods(layout, p));
    let knoll = "M1010 700C1040 600 1120 560 1290 556C1420 552 1440 520 1560 512C1690 506 1720 560 1700 600C1680 650 1520 650 1440 670C1370 690 1360 735 1250 745C1120 752 1020 740 1010 700Z";
    let right = "M1890 610C1890 540 1990 510 2110 512C2260 516 2300 560 2400 590C2540 620 2650 660 2645 720C2640 790 2520 800 2420 790C2320 780 2300 720 2220 690C2100 660 1890 680 1890 610Z";
    // The friends' hills rise as they move in: the first plot is on the right
    // one, the second on the left, the fifth on the low one.
    let friends = layout.plots.len();
    if friends > 1 {
        group(out, village, &bank("t1", knoll, "", (540.0, 740.0), 20.0, p));
    }
    if friends > 0 {
        group(out, village, &bank("t2", right, "", (540.0, 780.0), 20.0, p));
    }
    let yours = "M-1300 900L-90 880C120 800 300 790 480 800C700 812 960 850 1080 930C1190 1000 1290 1080 1290 1170C1290 1250 1330 1330 1180 1460";
    group(out, layout.offset(Group::Yard), &bank("t3", yours, "V2200H-1300Z", (790.0, 1440.0), 22.0, p));
    let low = "M2290 1130C2300 1040 2420 1010 2560 1012C2720 1016 2800 1060 2800 1120C2800 1190 2680 1220 2540 1220C2400 1218 2280 1200 2290 1130Z";
    if friends > 4 {
        group(out, village, &bank("t4", low, "", (1010.0, 1220.0), 22.0, p));
    }
}

fn mountains(layout: &Layout, p: &Palette) -> String {
    #[rustfmt::skip]
    const PEAKS: [(f32, f32); 14] = [
        (120.0, 330.0), (300.0, 420.0), (520.0, 285.0), (760.0, 430.0), (900.0, 372.0), (1060.0, 440.0), (1330.0, 325.0),
        (1560.0, 430.0), (1790.0, 350.0), (1980.0, 440.0), (2190.0, 372.0), (2420.0, 470.0), (2560.0, 440.0), (2700.0, 490.0),
    ];
    const BASE: f32 = 520.0;
    // Left of the picture, behind the sidebar.
    const BESIDE: [(f32, f32); 6] = [(-1240.0, 350.0), (-1010.0, 440.0), (-770.0, 300.0), (-540.0, 425.0), (-300.0, 345.0), (-130.0, 450.0)];
    let end = layout.map.x.max(5600.0) + 20.0;
    let mut line = format!("M-1500 {BASE}");
    let mut caps = String::new();
    for (i, &(x, y)) in BESIDE.iter().enumerate() {
        line.push_str(&format!("L{x} {y}"));
        if i % 2 == 0 {
            let before = if i == 0 { (-1500.0, BASE) } else { BESIDE[i - 1] };
            caps.push_str(&cap((x, y), before, BASE, p));
        }
    }
    line.push_str(&format!("L-20 {BASE}"));
    for (i, &(x, y)) in PEAKS.iter().enumerate() {
        line.push_str(&format!("L{x} {y}"));
        if i % 2 == 0 {
            let before = if i == 0 { (x - 200.0, BASE) } else { PEAKS[i - 1] };
            caps.push_str(&cap((x, y), before, BASE, p));
        }
    }
    format!(
        r#"<path d="{line}L{end} {BASE}V620H-1500Z" fill="{}" stroke="{}" stroke-width="3" stroke-linejoin="round"/>{caps}"#,
        hex(p.mountain),
        hex(p.mountain_edge),
    )
}

/// The snow on the peak at `(x, y)`, down the side towards `before`.
fn cap((x, y): (f32, f32), before: (f32, f32), base: f32, p: &Palette) -> String {
    let high = base - y;
    format!(
        r#"<path d="M{x} {y}L{} {}L{} {}L{} {}L{} {}Z" fill="{}"/>"#,
        lerp(x, before.0, 0.42),
        lerp(y, before.1, 0.42),
        lerp(x, before.0, 0.18),
        lerp(y, before.1, 0.42) + high * 0.03,
        x - high * 0.05,
        y + high * 0.5,
        x + high * 0.07,
        y + high * 0.25,
        hex(p.mountain_cap),
    )
}

/// How far right the sea goes, in the shore's units.
fn sea_end(layout: &Layout) -> f32 {
    (layout.map.x - layout.offset(Group::Shore).x + 100.0).max(4600.0)
}

fn sea(layout: &Layout, p: &Palette) -> String {
    let end = sea_end(layout);
    fall("sea", 478.0, 2200.0, &[(0.0, p.sea_top), (0.35, p.sea_mid), (1.0, p.sea_low)])
        + &format!(
            r#"<path d="M2300 478H{end}V2200H2300Z" fill="url(#sea)"/><path d="M2300 478H{end}" stroke="{}" stroke-width="2.5" opacity=".7"/>"#,
            hex(p.sea_edge),
        )
}

/// The ice shelf on the horizon across the water, in two rows of low peaks.
fn far_ice(layout: &Layout, p: &Palette) -> String {
    let end = sea_end(layout);
    let mut scatter = Scatter::new(1207);
    [(56.0, 0.3), (30.0, 0.6)]
        .into_iter()
        .map(|(high, share): (f32, f32)| {
            let mut line = "M2300 480".to_owned();
            let mut x = 2300.0;
            while x < end {
                // A flat top now and then, as shelves have.
                let (up, over) = (scatter.between(0.35, 1.0) * high, scatter.between(20.0, 90.0));
                x += scatter.between(50.0, 120.0);
                line.push_str(&format!("L{x:.0} {:.0}", 478.0 - up));
                x += over;
                line.push_str(&format!("L{x:.0} {:.0}", 478.0 - up * scatter.between(0.7, 1.0)));
                x += scatter.between(40.0, 110.0);
                line.push_str(&format!("L{x:.0} {:.0}", 478.0 - scatter.between(0.0, 0.3) * high));
            }
            let fill = p.sea_top.lerp_to_gamma(p.mountain, share);
            format!(
                r#"<path d="{line}V480H2300Z" fill="{}" stroke="{}" stroke-width="2" stroke-linejoin="round" stroke-opacity=".5"/>"#,
                hex(fill),
                hex(p.mountain_edge),
            )
        })
        .collect()
}

/// Icebergs out on the water, clear of where the lighthouse and the harbour
/// go: quiet, as the floes are.
fn bergs(p: &Palette) -> String {
    [(3420.0, 742.0, 1.0), (3700.0, 905.0, 1.5), (4080.0, 660.0, 0.8), (3560.0, 560.0, 0.5), (4420.0, 860.0, 1.4), (4950.0, 720.0, 1.1)]
        .iter()
        .map(|&(x, y, k): &(f32, f32, f32)| {
            format!(
                r#"<g transform="translate({x} {y}) scale({k})"><path d="M-120 0L-96 -58L-58 -74L-30 -132L6 -150L40 -96L78 -84L118 0Q0 20 -120 0Z" fill="{}" stroke="{}" stroke-width="3" stroke-linejoin="round"/><path d="M6 -150L40 -96L78 -84L118 0Q70 10 20 11L-6 -60Z" fill="{}" opacity=".8"/><path d="M-100 16Q0 34 104 14M-60 30Q0 40 66 28" fill="none" stroke="{}" stroke-width="3" stroke-linecap="round" opacity=".5"/></g>"#,
                hex(p.snow(y - 160.0)),
                hex(p.floe_edge),
                hex(p.floe_side),
                hex(p.wave_glint),
            )
        })
        .collect()
}

fn waves(layout: &Layout, p: &Palette) -> String {
    let mut scatter = Scatter::new(911);
    let wide = sea_end(layout) - 2380.0;
    let count = (120.0 * wide / 2100.0) as usize;
    (0..count)
        .map(|_| {
            let t = scatter.next().powf(1.4);
            let y = 492.0 + t * 900.0;
            let x = 2380.0 + scatter.next() * wide;
            let w = scatter.between(18.0, 78.0) * (0.4 + t * 1.6);
            let color = if scatter.next() > 0.7 { p.wave_glint } else { p.wave };
            format!(
                r#"<path d="M{x:.0} {y:.0}q{:.0} {:.0} {:.0} 0t{:.0} 0" stroke="{}" stroke-width="{:.1}" fill="none" stroke-linecap="round" opacity="{:.2}"/>"#,
                w / 4.0,
                -w * 0.06,
                w / 2.0,
                w / 2.0,
                hex(color),
                1.5 + t * 2.0,
                scatter.between(0.18, 0.58),
            )
        })
        .collect()
}

fn floes(p: &Palette) -> String {
    [(2790.0, 640.0, 60.0), (3310.0, 800.0, 85.0), (2890.0, 560.0, 34.0), (3250.0, 1080.0, 120.0), (2960.0, 1150.0, 60.0), (3370.0, 560.0, 40.0)]
        .iter()
        .map(|&(x, y, w): &(f32, f32, f32)| {
            format!(
                r#"<path d="M{} {y}l{} {}l{} {}l{} {}l{} {}l{} {}z" fill="{}" stroke="{}" stroke-width="2.5" stroke-linejoin="round"/><path d="M{} {y}l{} {}l{} {}l{} {}v{}l{} {}l{} {}z" fill="{}" opacity=".8"/>"#,
                x - w,
                w * 0.3, -w * 0.2,
                w * 0.8, -w * 0.05,
                w * 0.7, w * 0.17,
                -w * 0.3, w * 0.2,
                -w * 0.9, w * 0.04,
                hex(p.snow(y - 160.0)),
                hex(p.floe_edge),
                x - w,
                w * 0.6, w * 0.16,
                w * 0.9, -w * 0.04,
                w * 0.3, -w * 0.2,
                w * 0.09,
                -w * 0.3, w * 0.21,
                -w * 0.9, w * 0.04,
                hex(p.floe_side),
            )
        })
        .collect()
}

/// The main land, its cliff of ice above the water, and the lighthouse's rock.
fn mainland(layout: &Layout, p: &Palette) -> String {
    let top = "M-4000 505L-20 505C300 470 700 520 1000 500C1300 480 1600 470 1900 478C2100 482 2300 480 2400 488C2560 500 2700 560 2720 640C2740 720 2660 760 2670 830C2680 900 2800 930 2810 1010C2820 1080 2900 1110 2920 1190C2940 1290 3120 1320 3460 1330L4700 1345";
    let low = layout.map.y.max(super::view(layout).height()) + 200.0;
    let whole = format!("{top}V{low}H-4000V505Z");
    let rock = "M2925 632C2960 596 3060 580 3150 584C3260 588 3330 612 3335 640C3330 668 3220 684 3110 680C3010 678 2935 662 2925 632Z";
    let edge = hex(p.shore_edge);
    fall("land", 470.0 + layout.lift, layout.map.y, &[(0.0, p.land_far), (0.45, p.land_mid), (1.0, p.land_near)])
        + &format!(
            r#"<path d="{whole}" fill="{high}" transform="translate(10 26)"/><path d="{whole}" fill="{mid}" transform="translate(6 15)"/><path d="{whole}" fill="url(#land)"/><path d="{top}" fill="none" stroke="{edge}" stroke-width="4"/><path d="{rock}" fill="{high}" transform="translate(0 16)"/><path d="{rock}" fill="{lake}" stroke="{edge}" stroke-width="3.5"/>"#,
            high = hex(p.cliff_high),
            mid = hex(p.cliff_low),
            lake = hex(p.lake),
        )
}

/// One tree of a wood: three tiers, each with its lit side.
fn tree(x: f32, y: f32, high: f32, dark: Color32, light: Color32) -> String {
    (0..3)
        .map(|i| {
            let i = i as f32;
            let (a, w) = (y - high + high * i * 0.24, high * (0.17 + i * 0.07));
            let b = a + high * 0.46;
            format!(
                r#"<path d="M{x:.0} {a:.0}L{:.0} {b:.0}Q{x:.0} {:.0} {:.0} {b:.0}Z" fill="{}"/><path d="M{x:.0} {a:.0}L{:.0} {:.0}L{:.0} {:.0}Z" fill="{}"/>"#,
                x + w,
                b + high * 0.07,
                x - w,
                hex(dark),
                x - w * 0.55,
                a + (b - a) * 0.55,
                x - w * 0.1,
                a + (b - a) * 0.42,
                hex(light),
            )
        })
        .collect()
}

/// The far woods: dim, never to be taken for things somebody owns.
fn woods(layout: &Layout, p: &Palette) -> String {
    let (village, shore) = (layout.offset(Group::Village).x, layout.offset(Group::Shore).x);
    let wide = layout.aspect > 1.6;
    let mut trees: Vec<(f32, f32, f32)> = Vec::new();
    // Behind the sidebar, only as far as it is seen. They come from a scatter
    // of their own: the picture's trees stay where they are.
    let mut scatter = Scatter::new(77);
    let seen = -layout.beside_units() - 140.0;
    for (n, y, high) in [(54, 520.0, 118.0), (34, 500.0, 80.0), (9, 640.0, 190.0)] {
        for _ in 0..n {
            let tree = (-10.0 - scatter.next() * 1300.0, y + scatter.next() * 34.0, high * scatter.between(0.7, 1.3));
            if tree.0 > seen && layout.beside > 0.0 {
                trees.push(tree);
            }
        }
    }
    let mut scatter = Scatter::new(52);
    // From, to, the line they stand on, how many, how tall.
    let mut wood = |x0: f32, x1: f32, y: f32, n: usize, high: f32| {
        for _ in 0..n {
            trees.push((x0 + scatter.next() * (x1 - x0), y + scatter.next() * 34.0, high * scatter.between(0.7, 1.3)));
        }
    };
    wood(-10.0, 330.0, 520.0, 17, 120.0);
    if wide {
        wood(330.0, 930.0 + village, 515.0, 20, 86.0);
    }
    wood(20.0, 300.0, 500.0, 9, 80.0);
    wood(1330.0, 1440.0, 500.0, 5, 70.0);
    wood(1650.0 + village, 1960.0 + village, 494.0, 13, 70.0);
    wood(2210.0 + shore, 2400.0 + shore, 500.0, 9, 74.0);
    if wide {
        wood(-20.0, 80.0, 640.0, 5, 190.0);
    }
    trees.sort_by(|a, b| a.1.total_cmp(&b.1));
    trees
        .iter()
        .map(|&(x, y, high)| tree(x, y, high, p.wood_far.lerp_to_gamma(p.wood_near, ((y - 500.0) / 150.0).clamp(0.0, 1.0)), p.wood_light))
        .collect()
}

/// A raised piece of ground: `top` is its edge, `close` what shuts the shape,
/// `rows` from where to where its snow darkens, `face` how high it stands.
fn bank(id: &str, top: &str, close: &str, rows: (f32, f32), face: f32, p: &Palette) -> String {
    fall(id, rows.0, rows.1, &[(0.0, p.snow(rows.0 - 120.0)), (1.0, p.snow(rows.1))])
        + &format!(
            r#"<path d="{top}{close}" fill="{}" transform="translate(0 {face})"/><path d="{top}{close}" fill="url(#{id})"/><path d="{top}" fill="none" stroke="{}" stroke-width="3.5" stroke-linecap="round" opacity=".75"/>"#,
            hex(p.bank_face),
            hex(p.bank_edge),
        )
}
