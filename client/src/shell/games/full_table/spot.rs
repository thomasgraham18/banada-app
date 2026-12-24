//! A place to bet: its ring and the three tabs round it, with their names
//! outside or in them, and the quiet ring of a place not yet taken. A press
//! counts only on the shape that is drawn.

use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Shape};

use super::{
    draw::{self, ink, mix, rgb, rgba, EASE, EASE_IN_OUT},
    labels::{line, mono},
    motion,
    places::{Place, Places, FLAT},
    rack::{press, FOCUS},
    Nudge, Scene,
};
use crate::shell::games::tabletop as top;

/// One of the three side bets' tabs.
#[derive(Clone, Copy)]
pub(in crate::shell::games) struct TabLook<'a> {
    /// "Pairs", written in the tab when the names stand inside.
    pub name: &'a str,
    /// Its accessible name: the whole rule.
    pub says: &'a str,
    /// It has a bet.
    pub on: bool,
}

/// A place as it is to be drawn.
#[derive(Clone, Copy)]
pub(in crate::shell::games) struct PlaceLook<'a> {
    /// The ring's accessible name ("Your bet").
    pub name: &'a str,
    /// No bet on it: it says so and breathes.
    pub empty: bool,
    /// `None`: no tabs (an outer place without a bet of its own yet).
    pub tabs: Option<[TabLook<'a>; 3]>,
    /// The tabs' names stand in them, not outside.
    pub names_inside: bool,
    pub enabled: bool,
}

/// What was clicked at a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum At {
    Ring,
    /// 0 Pairs, 1 21+3, 2 Bounty.
    Tab(u8),
}

/// A tab's outline in units: its outer edge, then its inner one, both from the
/// same side.
fn tab_edges(places: &Places, place: Place, i: usize) -> (Vec<Pos2>, Vec<Pos2>) {
    let c = places.ring(place);
    let a = (-150.0 + 60.0 * i as f32).to_radians();
    let q = |t: f32, r: f32| {
        c + vec2(
            places.r * r * (a + t).cos(),
            places.r * r * FLAT * (a + t).sin(),
        )
    };
    let outer = (0..=16)
        .map(|j| q(-0.475 + 0.95 * j as f32 / 16.0, 2.2))
        .collect();
    let inner = (0..=16)
        .map(|j| q(-0.455 + 0.91 * j as f32 / 16.0, 1.24))
        .collect();
    (outer, inner)
}

fn tab_outline(places: &Places, place: Place, i: usize) -> Vec<Pos2> {
    let (mut outer, inner) = tab_edges(places, place, i);
    outer.extend(inner.into_iter().rev());
    outer
}

/// Is `p` inside this closed line?
pub(super) fn inside(line: &[Pos2], p: Pos2) -> bool {
    let mut hit = false;
    for i in 0..line.len() {
        let (a, b) = (line[i], line[(i + 1) % line.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            hit = !hit;
        }
    }
    hit
}

/// The shape of the ring or a tab, in points.
pub(super) fn shape_of(places: &Places, place: Place, at: At) -> Vec<Pos2> {
    match at {
        At::Ring => draw::ellipse(
            places.at(places.ring(place)),
            places.len(places.r),
            places.len(places.r * FLAT),
        ),
        At::Tab(i) => tab_outline(places, place, usize::from(i))
            .into_iter()
            .map(|p| places.at(p))
            .collect(),
    }
}

/// How far a hover's colours have come in (0 to 1), in 150 ms.
fn warmth(scene: &mut Scene, id: egui::Id, on: bool) -> f32 {
    scene
        .motion
        .glide(id, pos2(f32::from(u8::from(on)), 0.0), 0.15, EASE)
        .x
}

/// Draw a place and say what was clicked on it.
pub(in crate::shell::games) fn place(
    ui: &mut egui::Ui,
    places: &Places,
    scene: &mut Scene,
    at: Place,
    look: &PlaceLook,
) -> Option<At> {
    let mut parts: Vec<At> = look.tabs.iter().flat_map(|_| (0..3).map(At::Tab)).collect();
    parts.push(At::Ring);
    let shapes: Vec<Vec<Pos2>> = parts.iter().map(|&p| shape_of(places, at, p)).collect();
    // What the pointer is on is asked last, so that it wins where the boxes
    // round the shapes lie over each other.
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let under = pointer.and_then(|p| shapes.iter().position(|s| inside(s, p)));
    let mut order: Vec<usize> = (0..parts.len()).filter(|&i| Some(i) != under).collect();
    order.extend(under);
    let mut responses = vec![None; parts.len()];
    for i in order {
        let name = match parts[i] {
            At::Ring => look.name,
            At::Tab(t) => look.tabs.map_or("", |tabs| tabs[usize::from(t)].says),
        };
        let response = press(
            ui,
            motion::key("place", (at, i)),
            Rect::from_points(&shapes[i]),
            name,
            look.enabled,
        );
        responses[i] = Some(match parts[i] {
            At::Ring => response,
            At::Tab(_) if Some(i) == under => response.on_hover_text(name),
            At::Tab(_) => response,
        });
    }
    let mut clicked = None;
    for (i, part) in parts.iter().enumerate() {
        let Some(response) = &responses[i] else {
            continue;
        };
        let on_it = |p: Option<Pos2>| p.is_none_or(|p| inside(&shapes[i], p));
        let hot = look.enabled
            && (response.hovered() && on_it(response.hover_pos()) || response.has_focus());
        match part {
            At::Tab(t) => {
                let tab = look.tabs.map(|tabs| tabs[usize::from(*t)]);
                let Some(tab) = tab else { continue };
                tab_face(
                    ui.painter(),
                    places,
                    scene,
                    at,
                    *t,
                    &tab,
                    hot,
                    look.names_inside,
                );
            }
            At::Ring => ring(ui, places, scene, at, look.empty, hot, response.has_focus()),
        }
        if response.clicked() && look.enabled && on_it(response.interact_pointer_pos()) {
            clicked = Some(*part);
        }
    }
    clicked
}

#[allow(clippy::too_many_arguments)]
fn tab_face(
    painter: &Painter,
    places: &Places,
    scene: &mut Scene,
    at: Place,
    i: u8,
    tab: &TabLook,
    hot: bool,
    names_inside: bool,
) {
    let warm = warmth(scene, motion::key("tab", (at, i)), hot);
    let fill = mix(rgb(0x0a1433), rgb(0x102750), warm);
    let rest = if tab.on { rgb(0x4f9db1) } else { ink::LINE };
    let edge = mix(rest, ink::CYAN, warm);
    let (outer, inner) = tab_edges(places, at, usize::from(i));
    let screen = |line: &[Pos2]| line.iter().map(|p| places.at(*p)).collect::<Vec<_>>();
    let (outer, inner) = (screen(&outer), screen(&inner));
    for j in 1..outer.len() {
        painter.add(draw::filled(
            vec![outer[j - 1], outer[j], inner[j], inner[j - 1]],
            fill,
        ));
    }
    painter.add(draw::closed(
        screen(&tab_outline(places, at, usize::from(i))),
        places.len(1.6),
        edge,
    ));
    let middle = places.tab(at, usize::from(i));
    let color = if tab.on { ink::CYAN } else { ink::BODY };
    // (A chip on a tab covers its plus, or its name.)
    if tab.on {
        return;
    }
    if names_inside {
        // Small, a side tab is widest a little up and in from its middle, and
        // its name is set tighter: "Bounty" has to fit.
        let (spacing, at_name) = if places.small && i != 1 {
            let dx = places.r * 1.39 * (f32::from(i) - 1.0);
            (
                -0.04,
                pos2(places.ring(at).x + dx, places.ring(at).y - places.r * 0.775),
            )
        } else {
            (0.0, middle)
        };
        let style = mono(places, places.pick(13.0, 10.5), spacing, true);
        line(
            painter,
            places,
            at_name.x,
            at_name.y,
            Align2::CENTER_CENTER,
            places.r * 1.5,
            tab.name,
            &style,
            color,
        );
    } else if !tab.on {
        // (Chips lie over it once there is a bet.)
        // As SVG sets it: its baseline 5 under the tab's middle.
        let size = places.pick(20.0, 16.0);
        line(
            painter,
            places,
            middle.x,
            middle.y + 5.0 - 0.341 * size,
            Align2::CENTER_CENTER,
            places.r,
            "+",
            &mono(places, size, 0.0, false),
            color,
        );
    }
}

/// The colour of an empty ring's edge at `now`: cyan, going dim and back every
/// 1.8 seconds.
fn breath(now: f64) -> Color32 {
    let u = (now / 1.8).fract() as f32;
    let e = if u < 0.5 {
        draw::bezier(EASE_IN_OUT, u * 2.0)
    } else {
        1.0 - draw::bezier(EASE_IN_OUT, u * 2.0 - 1.0)
    };
    mix(ink::CYAN, rgb(0x3f7f98), e)
}

fn ring(
    ui: &egui::Ui,
    places: &Places,
    scene: &mut Scene,
    at: Place,
    empty: bool,
    hot: bool,
    focused: bool,
) {
    let shake = scene.motion.shake(Nudge::Ring(at).key());
    let c = places.at(places.ring(at) + vec2(shake, 0.0));
    // The drawing's box of 100 by 78, as wide as the ring.
    let k = places.len(places.r) / 50.0;
    let edge = if empty {
        scene.breathes = true;
        if scene.moves() {
            breath(scene.now())
        } else {
            ink::CYAN
        }
    } else {
        mix(
            ink::LINE,
            ink::CYAN,
            warmth(scene, motion::key("ring", at), hot),
        )
    };
    let painter = ui.painter();
    let outer = draw::ellipse(c, 49.0 * k, 38.0 * k);
    painter.add(draw::filled(outer.clone(), rgb(0x0a1433)));
    painter.add(draw::closed(outer, 2.0 * k, edge));
    painter.add(draw::closed(
        draw::ellipse(c, 42.0 * k, 32.0 * k),
        k,
        rgba(0x5d67_9270),
    ));
    if empty {
        let style = mono(
            places,
            places.pick(12.0, 13.0) * places.r / 50.0,
            0.06,
            true,
        );
        top::words(
            painter,
            c + vec2(0.0, k),
            Align2::CENTER_CENTER,
            80.0 * k,
            "Your bet",
            &style,
            ink::MUTED,
        );
    }
    if focused {
        let off = places.len(4.0);
        painter.add(draw::closed(
            draw::ellipse(c, 50.0 * k + off, 39.0 * k + off),
            places.len(2.0),
            FOCUS,
        ));
    }
}

/// A place not yet taken: a thin, quiet, smaller ring with "+ hand" in it. It
/// never glows. True: clicked.
pub(in crate::shell::games) fn add_hand(
    ui: &mut egui::Ui,
    places: &Places,
    at: Place,
    name: &str,
    enabled: bool,
) -> bool {
    let c = places.at(places.ring(at));
    let (rx, ry) = (
        places.len(places.r * 0.8),
        places.len(places.r * 0.8 * FLAT),
    );
    let points = draw::ellipse(c, rx, ry);
    let response = press(
        ui,
        motion::key("add-hand", at),
        Rect::from_center_size(c, vec2(rx, ry) * 2.0),
        name,
        enabled,
    );
    let on_it = |p: Option<Pos2>| p.is_none_or(|p| inside(&points, p));
    let hot =
        enabled && (response.has_focus() || response.hovered() && on_it(response.hover_pos()));
    let painter = ui.painter();
    let edge = if hot { ink::CYAN } else { ink::LINE };
    painter.extend(draw::dashed(
        &points,
        places.len(6.0),
        places.len(5.0),
        places.len(1.2),
        edge,
    ));
    let style = mono(places, places.pick(13.0, 11.5), 0.06, true);
    top::words(
        painter,
        c,
        Align2::CENTER_CENTER,
        rx * 1.8,
        "+ hand",
        &style,
        if hot { ink::CYAN } else { ink::MUTED },
    );
    if response.has_focus() {
        painter.add(draw::closed(
            draw::ellipse(c, rx + places.len(3.0), ry + places.len(3.0)),
            places.len(2.0),
            FOCUS,
        ));
    }
    response.clicked() && enabled && on_it(response.interact_pointer_pos())
}

/// A side bet's name and odds, outside its tab.
#[derive(Clone, Copy)]
pub(in crate::shell::games) struct SideLabel<'a> {
    pub name: &'a str,
    /// "8 or 25 to 1".
    pub pays: &'a str,
    pub on: bool,
    /// No more goes on it: "300M is the most".
    pub most: Option<&'a str>,
}

/// The three names outside the middle place's tabs, when it is the only one.
pub(in crate::shell::games) fn tab_labels(
    ui: &egui::Ui,
    places: &Places,
    scene: &mut Scene,
    sides: &[SideLabel; 3],
) {
    let (cx, spot, r) = (places.cx, places.spot, places.r);
    let size = places.pick(13.0, 11.5);
    let tall = size * 1.25;
    for (i, side) in sides.iter().enumerate() {
        let dir = i as f32 - 1.0;
        let shake = scene.motion.shake(Nudge::Label(i as u8).key());
        let x = cx + dir * (r * 1.98 + places.pick(12.0, 7.0)) + shake;
        let y = if i == 1 {
            spot - r * 2.2 * FLAT - places.pick(21.0, 15.0)
        } else {
            spot - r * places.pick(1.02, 1.05)
        };
        let align = [
            Align2::RIGHT_CENTER,
            Align2::CENTER_CENTER,
            Align2::LEFT_CENTER,
        ][i];
        // The small table only says when no more goes there.
        let under = if places.small {
            side.most.map(|_| "max")
        } else {
            Some(side.most.unwrap_or(side.pays))
        };
        let name_color = if side.on { ink::CYAN } else { ink::TEXT };
        let name_style = mono(places, size, 0.0, true);
        let under_style = mono(places, size, if places.small { 0.0 } else { -0.02 }, false);
        let painter = ui.painter();
        let mut said = side.name.to_owned();
        match under {
            // Beside the top tab: one line.
            Some(under) if i == 1 => {
                let lay = |words: &str, spacing: f32, color: Color32| {
                    painter.layout_job(kit::spaced_job(
                        words,
                        name_style.font.clone(),
                        color,
                        spacing,
                    ))
                };
                let name = lay(&side.name.to_uppercase(), 0.0, name_color);
                let rest = lay(&format!(" {under}"), under_style.spacing, ink::MUTED);
                let wide = name.size().x + rest.size().x;
                let from =
                    places.at(pos2(x, y + tall / 2.0)) - vec2(wide / 2.0, name.size().y / 2.0);
                let all = Rect::from_min_size(from, vec2(wide, name.size().y));
                painter.add(Shape::galley(from, name.clone(), name_color));
                painter.add(Shape::galley(
                    from + vec2(name.size().x, 0.0),
                    rest,
                    ink::MUTED,
                ));
                said = format!("{} {under}", side.name);
                top::named(ui, all, &said);
            }
            under => {
                let mut all = line(
                    painter,
                    places,
                    x,
                    y + tall / 2.0,
                    align,
                    200.0,
                    side.name,
                    &name_style,
                    name_color,
                );
                if let Some(under) = under {
                    all = all.union(line(
                        painter,
                        places,
                        x,
                        y + tall * 1.5,
                        align,
                        200.0,
                        under,
                        &under_style,
                        ink::MUTED,
                    ));
                    said = format!("{} {under}", side.name);
                }
                top::named(ui, all, &said);
            }
        }
    }
}
