//! The layout's promises, over the shapes a window can have and any number of
//! friends.

use banada_core::village::{Goal, Project};
use eframe::egui::{pos2, vec2, Rect};

use super::{
    dressing::{goal_sticker, project_sticker},
    plots::{tests::rooms, MOST_PLOTS},
    *,
};
use crate::sticker::Sticker;

/// The sizes a window is likely to have, and the shapes between the keyframes.
fn sizes() -> impl Iterator<Item = (f32, f32)> {
    let widths = (0..=27).map(|i| 700.0 + 100.0 * i as f32).chain([4860.0]);
    let heights = [560.0, 624.0, 720.0, 844.0, 1044.0, 1264.0, 1400.0, 1700.0];
    widths.flat_map(move |w| heights.map(|h| (w, h)))
}

fn every_layout(check: impl Fn(&Layout, String)) {
    for (w, h) in sizes() {
        for friends in 0..=MOST_PLOTS {
            for comfort in [1.0, 1.2, 1.6] {
                let layout = Layout::at_comfort(Rect::from_min_size(pos2(260.0, 36.0), vec2(w, h)), friends, comfort);
                check(&layout, format!("{w} x {h}, {friends} friends, comfort {comfort}"));
            }
        }
    }
}

/// Where something stands on the ground: its width, and a little to each side
/// of its foot, in map units.
fn footprint(layout: &Layout, at: Place) -> Rect {
    let width = at.width * depth(at.y);
    Rect::from_center_size(layout.in_map(at.group, at.x, at.y), vec2(width * 0.8, width * 0.16))
}

fn covered(a: Rect, by: Rect) -> f32 {
    let both = a.intersect(by);
    both.width().max(0.0) * both.height().max(0.0) / a.area()
}

#[test]
fn nothing_leaves_the_scene() {
    every_layout(|layout, case| {
        assert!(layout.area.expand(1.0).contains_rect(layout.scene), "{case}");
        let inside = |what: &str, rect: Rect| {
            assert!(layout.scene.expand(1.0).contains_rect(rect), "{case}: {what} {rect:?} out of {:?}", layout.scene);
        };
        let standing = |what: &str, at: Place, sticker: Sticker| inside(what, layout.rect(at, sticker.size()));
        for p in Project::ALL {
            standing(p.word(), project(*p), project_sticker(*p));
        }
        for g in Goal::ALL {
            standing(g.word(), goal(*g), goal_sticker(*g));
        }
        standing("home", HOME, Sticker::IglooAwake);
        standing("second igloo", SECOND_IGLOO, Sticker::LittleCyan);
        for at in spots::Spot::ALL {
            // Its foot: what stands there may be anything of its size. The
            // rink's is drawn a few units under the narrowest picture's edge.
            let foot = layout.to_screen(Group::Yard, at.at().0, at.at().1);
            assert!(layout.scene.expand(8.0 * layout.scale + 1.0).contains(foot), "{case}: {at:?} at {foot:?}");
        }
        let view = Rect::from_min_size(pos2(0.0, 0.0), layout.scene.size() / layout.scale).expand(1.0);
        for plot in &layout.plots {
            let (igloo, buddy) = rooms(layout, plot);
            assert!(view.contains_rect(igloo), "{case}: igloo {igloo:?} out of {view:?}");
            assert!(view.contains_rect(buddy), "{case}: buddy {buddy:?} out of {view:?}");
        }
        inside("sign", layout.sign());
    });
}

#[test]
fn plots_keep_to_themselves_and_off_the_yard() {
    every_layout(|layout, case| {
        let plots: Vec<Rect> = layout.plots.iter().map(|p| footprint(layout, p.igloo)).collect();
        let yard: Vec<Rect> = [HOME, PAL, SECOND_IGLOO]
            .into_iter()
            .chain(spots::Spot::ALL.iter().map(|s| spot(*s)))
            .map(|at| footprint(layout, at))
            .collect();
        for (i, a) in plots.iter().enumerate() {
            for (j, b) in plots.iter().enumerate().skip(i + 1) {
                assert!(!a.intersects(*b), "{case}: plots {i} and {j}");
            }
            for (j, b) in yard.iter().enumerate() {
                assert!(!a.intersects(*b), "{case}: plot {i} and yard thing {j}");
            }
        }
    });
}

#[test]
fn no_buddy_hides_a_neighbours_igloo() {
    every_layout(|layout, case| {
        for (i, a) in layout.plots.iter().enumerate() {
            let buddy = rooms(layout, a).1;
            for (j, b) in layout.plots.iter().enumerate().filter(|(j, _)| *j != i) {
                let part = covered(rooms(layout, b).0, buddy);
                assert!(part < 0.1, "{case}: buddy {i} covers {:.0} % of igloo {j}", part * 100.0);
            }
        }
    });
}

#[test]
fn the_sign_never_covers_the_lighthouse() {
    every_layout(|layout, case| {
        let lighthouse = layout.rect(goal(Goal::Lighthouse), Sticker::Lighthouse.size());
        assert!(!layout.sign().intersects(lighthouse), "{case}: {:?} {lighthouse:?}", layout.sign());
    });
}

#[test]
fn friends_past_the_plots_are_counted_on_the_last() {
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1660.0, 1044.0));
    assert!(Layout::new(area, 16).plots.iter().all(|p| p.more.is_none()));
    let many = Layout::new(area, 40).plots;
    assert_eq!((many.len(), many[15].more, many[14].more), (16, Some(25), None));
}
