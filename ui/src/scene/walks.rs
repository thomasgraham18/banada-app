//! The trodden paths: every door leads to the square, the square to the way in.

use eframe::egui::pos2;

use super::{
    layout::{Group, Layout},
    plots::Plot,
};

/// One path: its cubics in map units, and its width.
pub struct Walk {
    pub points: Vec<f32>,
    pub width: f32,
}

/// From the first friends' doors to the square: each with its plot's number.
#[rustfmt::skip]
const TO_SQUARE: [(usize, &[f32], f32); 5] = [
    (1, &[1175., 715., 1190., 800., 1200., 900., 1420., 930., 1560., 945., 1640., 930., 1720., 910.], 80.0),
    (2, &[1500., 615., 1540., 690., 1570., 780., 1700., 870.], 80.0),
    (0, &[2090., 618., 2070., 700., 1990., 780., 1880., 870.], 80.0),
    (3, &[2480., 755., 2400., 860., 2160., 900., 1880., 915.], 90.0),
    (4, &[2580., 1185., 2450., 1230., 2250., 1210., 2130., 1165., 2000., 1110., 1930., 1020., 1850., 950.], 110.0),
];

/// Down to the harbour.
const TO_HARBOUR: [f32; 14] = [2790., 985., 2600., 1040., 2400., 1040., 2220., 1000., 2080., 960., 1960., 930., 1870., 920.];

/// The further friends' own short paths, by plot number.
#[rustfmt::skip]
const NEARBY: [(usize, [f32; 8]); 10] = [
    (5, [900., 575., 940., 640., 1040., 690., 1170., 725.]),
    (7, [430., 566., 560., 620., 740., 600., 900., 590.]),
    (10, [170., 570., 280., 600., 360., 590., 440., 580.]),
    (12, [670., 562., 740., 590., 830., 590., 900., 590.]),
    (8, [2655., 930., 2600., 960., 2520., 990., 2420., 1010.]),
    (6, [2230., 1355., 2120., 1330., 1960., 1330., 1800., 1330.]),
    (11, [2620., 1395., 2480., 1410., 2330., 1380., 2230., 1365.]),
    (9, [1480., 1395., 1600., 1400., 1700., 1380., 1790., 1360.]),
    (14, [1345., 650., 1330., 700., 1290., 730., 1230., 760.]),
    (15, [2830., 1262., 2760., 1260., 2680., 1230., 2600., 1200.]),
];

/// From a door in front of the village to the nearest point of the way in.
fn to_way_in(layout: &Layout, plot: &Plot) -> Vec<f32> {
    let village = layout.offset(Group::Village);
    let door = plot.foot();
    let map = door + village;
    // Nearest of the way in's first seven points, depth counting double.
    let far = |p: &[f32; 2]| (p[0] - map.x).hypot((p[1] - map.y) * 2.0);
    let near = layout.way_in[..14].as_chunks::<2>().0.iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(&[0.0; 2]);
    let (x, y) = (near[0], near[1]);
    let across = x - map.x;
    vec![
        door.x, door.y + 10.0,
        door.x + across * 0.25, door.y + 45.0,
        door.x + across * 0.7, y - village.y + 20.0,
        x - village.x, y - village.y,
    ]
}

/// Every path there is, the two that lead through first. `harbour`: the one
/// down to it, once it is begun.
pub fn walks(layout: &Layout, harbour: bool) -> Vec<Walk> {
    let village = layout.offset(Group::Village);
    let moved = |points: &[f32]| -> Vec<f32> {
        points.as_chunks::<2>().0.iter().flat_map(|p| <[f32; 2]>::from(pos2(p[0], p[1]) + village)).collect()
    };
    let mut walks = vec![
        Walk { points: layout.way_in.to_vec(), width: 190.0 },
        Walk { points: layout.yard_path.to_vec(), width: 105.0 },
    ];
    if harbour {
        walks.push(Walk { points: moved(&TO_HARBOUR), width: 95.0 });
    }
    for (n, plot) in layout.plots.iter().enumerate() {
        if plot.front {
            walks.push(Walk { points: moved(&to_way_in(layout, plot)), width: 80.0 });
        } else if let Some((_, points, width)) = TO_SQUARE.iter().find(|w| w.0 == n) {
            walks.push(Walk { points: moved(points), width: *width });
        } else if let Some((_, points)) = NEARBY.iter().find(|w| w.0 == n) {
            // In the far corner of a narrow space the yard's path is near enough.
            let cornered = layout.aspect < 2.1 && [7, 10, 12].contains(&n);
            if !cornered {
                walks.push(Walk { points: moved(points), width: 80.0 });
            }
        }
    }
    walks
}
