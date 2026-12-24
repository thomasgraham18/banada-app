//! The Minecraft sign hanging at the top right of Home, with its one Play
//! button. With nothing ready to play it leads to the next step instead.

use banada_ui::{self as kit, scene::Layout};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind,
};

use super::{Do, Section};
use crate::{
    features::{Feature, Playable},
    shell::{Nav, Page},
};

const PINK: Color32 = Color32::from_rgb(0xff, 0x7f, 0xc4);
const HANGER: Color32 = Color32::from_rgb(0x56, 0x60, 0x9a);
/// The pack's name goes on the sign while it fits at this share of the size.
const SMALLEST: f32 = 0.64;

/// What the sign says.
struct Face {
    name: String,
    hover: String,
    button: &'static str,
    enabled: bool,
    go: Nav,
    /// The line under it, and whether it is a problem.
    state: Option<(String, bool)>,
    /// How many more packs there are.
    more: usize,
}

fn face(
    features: &[Box<dyn Feature>],
    playables: &[(usize, Playable)],
    fits: impl Fn(&str) -> bool,
) -> Option<Face> {
    let Some((i, play)) = playables.first() else {
        let Some((i, steps)) = features
            .iter()
            .enumerate()
            .find_map(|(i, f)| f.guide().map(|g| (i, g)))
        else {
            // No steps to show either: the sign still leads to the game's page.
            let (i, feature) = features
                .iter()
                .enumerate()
                .find(|(_, f)| f.id() == "minecraft")?;
            let status = feature.card().status;
            return Some(Face {
                name: feature.title().to_owned(),
                hover: status.clone(),
                button: "Open",
                enabled: true,
                go: Nav::Go(Page::Feature(i)),
                state: Some((status, false)),
                more: 0,
            });
        };
        let next = steps.iter().find(|s| !s.done);
        return Some(Face {
            name: features[i].title().to_owned(),
            hover: next.map_or_else(String::new, |s| s.detail.clone()),
            button: "Get started",
            enabled: true,
            go: Nav::Go(Page::Feature(i)),
            state: next.map(|s| (s.title.clone(), false)),
            more: 0,
        });
    };
    let state = match &play.status {
        Some((words, problem)) => Some((words.clone(), *problem)),
        None if !play.ready => Some(("Not ready yet".to_owned(), false)),
        None => None,
    };
    Some(Face {
        name: if fits(&play.name) {
            play.name.clone()
        } else {
            features[*i].title().to_owned()
        },
        hover: format!("{}\n{}", play.name, play.detail),
        button: if play.update {
            "Update and play"
        } else {
            "Play"
        },
        enabled: play.ready,
        go: Nav::Play(*i, play.entry_id.clone()),
        state,
        more: playables.len() - 1,
    })
}

/// `coral`: Play is the screen's one coral thing (not while the parcel waits).
pub(super) fn show(
    ui: &mut egui::Ui,
    layout: &Layout,
    features: &[Box<dyn Feature>],
    playables: &[(usize, Playable)],
    coral: bool,
) -> Option<Do> {
    let (z, sign, look) = (layout.sign_scale, layout.sign(), kit::look());
    let painter = ui.painter().clone();
    // The script's letters reach out of their box.
    let wide = sign.width() - 76.0 * z;
    let fits = |name: &str| {
        painter
            .layout_no_wrap(
                name.to_owned(),
                kit::script(108.0 * z * SMALLEST),
                look.warm_white,
            )
            .size()
            .x
            <= wide
    };
    let face = face(features, playables, fits)?;
    for x in [0.2, 0.8] {
        let x = sign.left() + sign.width() * x;
        painter.line_segment(
            [pos2(x, layout.area.top()), pos2(x, sign.top() + 2.0)],
            Stroke::new(3.0, HANGER),
        );
    }
    let radius = 26.0 * z;
    if look.glow > 0.0 {
        for (grow, strength) in [(3.0, 0.2), (8.0, 0.1)] {
            painter.rect_stroke(
                sign.expand(grow * z),
                radius + grow * z,
                Stroke::new(grow * z, PINK.gamma_multiply(strength)),
                StrokeKind::Middle,
            );
        }
    }
    painter.rect(
        sign,
        radius,
        look.surface.gamma_multiply(0.94),
        Stroke::new((4.0 * z).max(2.0), PINK),
        StrokeKind::Inside,
    );

    let mut size = 108.0 * z;
    let mut name =
        painter.layout_no_wrap(face.name.clone(), kit::script(size), kit::pal::warm_white());
    if name.size().x > wide {
        size *= wide / name.size().x;
        name = painter.layout_no_wrap(face.name.clone(), kit::script(size), kit::pal::warm_white());
    }
    let at = pos2(
        sign.center().x - name.size().x / 2.0,
        sign.top() + 80.0 * z - name.size().y / 2.0,
    );
    kit::paint::glow_galley(&painter, at, &name, kit::pal::coral_glow());
    painter.galley(at, name, kit::pal::warm_white());
    ui.interact(sign, ui.scope_id().with("home-sign"), Sense::hover())
        .on_hover_text(&face.hover);

    let button = Rect::from_min_max(
        pos2(sign.left() + 30.0 * z, sign.bottom() - 96.0 * z),
        pos2(sign.right() - 30.0 * z, sign.bottom() - 22.0 * z),
    );
    let sense = if face.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(button, ui.scope_id().with("home-play"), sense);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, face.enabled, face.button));
    let lit = if response.hovered() && face.enabled {
        1.0
    } else {
        0.9
    };
    let ink = if coral {
        painter.rect_filled(
            button,
            16.0 * z,
            look.coral
                .gamma_multiply(if face.enabled { lit } else { 0.35 }),
        );
        look.on_fill
    } else {
        painter.rect_stroke(
            button,
            16.0 * z,
            Stroke::new(1.5, kit::accent().gamma_multiply(lit)),
            StrokeKind::Inside,
        );
        kit::accent()
    };
    painter.text(
        button.center(),
        Align2::CENTER_CENTER,
        face.button,
        kit::text_strong((38.0 * z).max(15.0)),
        ink,
    );
    let response = if face.enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    };
    let pressed = face.enabled && response.clicked();
    let mut asked = None;

    // Its state, and how many more there are, in a pill under it.
    let more = (face.more > 0).then(|| format!("{} more", face.more));
    let area = Rect::from_min_max(
        pos2(sign.left(), sign.bottom() + 6.0),
        pos2(sign.right(), sign.bottom() + 80.0),
    );
    let mut y = area.top();
    if let Some((words, problem)) = &face.state {
        let color = if *problem {
            kit::pal::error()
        } else {
            kit::pal::text()
        };
        let galley = painter.layout(words.clone(), kit::text(13.0), color, sign.width() - 20.0);
        let pill = Rect::from_center_size(
            pos2(sign.center().x, y + galley.size().y / 2.0 + 4.0),
            galley.size() + vec2(20.0, 8.0),
        );
        painter.rect_filled(pill, 10.0, look.surface.gamma_multiply(0.9));
        painter.galley(pill.min + vec2(10.0, 4.0), galley, color);
        ui.interact(pill, ui.scope_id().with("home-state"), Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
        y = pill.bottom() + 4.0;
    }
    if let Some(words) = more {
        let galley = painter.layout_no_wrap(words.clone(), kit::text_strong(13.0), kit::accent());
        let pill = Rect::from_center_size(
            pos2(sign.center().x, y + galley.size().y / 2.0 + 4.0),
            galley.size() + vec2(20.0, 8.0),
        );
        painter.rect_filled(pill, 10.0, look.surface.gamma_multiply(0.9));
        painter.galley(pill.min + vec2(10.0, 4.0), galley, kit::accent());
        let link = ui
            .interact(pill, ui.scope_id().with("home-more"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &words));
        if link.clicked() {
            asked = Some(Do::Below(Section::Play));
        }
    }
    if pressed {
        asked = Some(Do::Nav(face.go));
    }
    asked
}
