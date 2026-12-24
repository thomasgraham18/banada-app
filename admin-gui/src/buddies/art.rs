//! The page's pictures: a buddy fitted to a box, the things the Snow Market
//! sells and the classified envelopes.

use banada_ui::{
    buddy::{feet, paint_buddy, paint_stage, Dressed},
    buddy3d, igloo_art, sprite,
    sprite::Pose,
    sticker::{self, Sticker},
    Item,
};
use eframe::egui::{pos2, Painter, Rect, Vec2};

/// As large as `rect` lets it be, standing on its bottom edge; `part` of
/// that (the younger ages are smaller).
pub fn buddy(painter: &Painter, d: &Dressed, rect: Rect, alpha: f32, part: f32) {
    if !painter.clip_rect().intersects(rect) {
        return;
    }
    // `paint_buddy` draws its square smaller where the buddy would reach out.
    let tall = buddy3d::tall(d).clamp(0.3, 0.92);
    let size = (rect.height() / tall).min(rect.width() * 1.1) * part;
    paint_buddy(painter, d, pos2(rect.center().x, rect.bottom() + feet(size)), size, Pose { alpha, ..Pose::default() });
}

/// It in its aura, standing still.
pub fn in_aura(painter: &Painter, d: &Dressed, rect: Rect) {
    if !painter.clip_rect().intersects(rect) {
        return;
    }
    let own = (rect.height() * 0.74).min(rect.width() * 0.66);
    let foot = pos2(rect.center().x, rect.bottom() - rect.height() * 0.08 + feet(own));
    paint_stage(painter, d, foot, own / d.relative_size(), Pose::default(), None);
}

pub fn thing(painter: &Painter, what: Sticker, rect: Rect, alpha: f32) {
    sticker::paint_in(painter, sticker::fitted(rect, what, 0.5), what, Pose { alpha, ..Pose::default() });
}

/// A drawing of `view`'s shape, as large as `rect` lets it be.
fn svg(painter: &Painter, key: &str, view: [f32; 2], rect: Rect, alpha: f32, body: impl FnOnce() -> String) {
    let k = (rect.width() / view[0]).min(rect.height() / view[1]);
    let rect = Rect::from_center_size(rect.center(), Vec2::new(view[0], view[1]) * k);
    sprite::paint_fixed(painter, key, [0.0, 0.0, view[0], view[1]], 2.0, rect, Pose { alpha, ..Pose::default() }, |_| body());
}

const CY: &str = "#7ff0ff";
const MI: &str = "#5ef2c2";
const AM: &str = "#ffb36b";
const VI: &str = "#b49cff";
const CO: &str = "#ff8a73";

/// A string of five lights, `dot` drawing each.
fn string(dot: impl Fn(u32, u32, &str) -> String) -> String {
    let dots: String = [(10, 18, AM), (21, 23, MI), (32, 25, CY), (43, 23, VI), (54, 18, CO)].iter().map(|(x, y, c)| dot(*x, *y, c)).collect();
    format!(r##"<path d="M4 14Q32 34 60 14" stroke="#a3acd6"/>{dots}"##)
}

/// The things the drawing draws as lines; the others are stickers.
fn lines(item: Item) -> Option<String> {
    Some(match item {
        Item::StringLights => string(|x, y, c| format!(r#"<circle cx="{x}" cy="{}" r="4.5" fill="{c}" stroke="none"/>"#, y + 7)),
        Item::LanternRow => string(|x, y, c| {
            format!(r#"<rect x="{}" y="{}" width="9" height="13" rx="4" fill="{c}" stroke="none"/>"#, f64::from(x) - 4.5, y + 3)
        }),
        Item::AuroraLights => format!(
            r#"<path d="M6 40C16 8 26 46 36 18S52 34 58 12" stroke="{MI}" stroke-width="6"/><path d="M6 48C16 16 26 54 36 26S52 42 58 20" stroke="{VI}" stroke-width="4"/>"#
        ),
        Item::IcicleLights => {
            let icicles: String = [10, 21, 32, 43, 54]
                .iter()
                .enumerate()
                .map(|(i, x)| format!(r#"<path d="M{} 16h8l-4 {}z" fill="{CY}" stroke="none"/>"#, x - 4, 16 + (i % 2) * 10))
                .collect();
            format!(r##"<path d="M4 14H60" stroke="#a3acd6"/>{icicles}"##)
        }
        Item::PathLamps => [14, 32, 50]
            .iter()
            .map(|x| format!(r##"<path d="M{x} 48V28" stroke="#a3acd6"/><circle cx="{x}" cy="21" r="6" fill="{AM}" stroke="none"/>"##))
            .collect(),
        Item::FloeColours => format!(
            r#"<path d="M8 40l8-10h32l8 10-8 8H16z" fill="{VI}" fill-opacity=".33" stroke="{VI}"/><path d="M14 20l6-8h24l6 8-6 6H20z" fill="{MI}" fill-opacity=".33" stroke="{MI}"/>"#
        ),
        Item::CardBacks => format!(
            r##"<rect x="12" y="10" width="24" height="36" rx="4" stroke="{CY}" transform="rotate(-9 24 28)" fill="#12224f"/><rect x="28" y="10" width="24" height="36" rx="4" stroke="{VI}" transform="rotate(8 40 28)" fill="#1c1a4f"/>"##
        ),
        Item::RunTrail => format!(
            r#"<path d="M4 20C20 8 34 30 60 18" stroke="{MI}"/><path d="M4 30C20 18 34 40 60 28" stroke="{CY}"/><path d="M4 40C20 28 34 50 60 38" stroke="{VI}"/>"#
        ),
        Item::TagFrame => format!(
            r#"<rect x="5" y="16" width="54" height="25" rx="5" stroke="{VI}"/><rect x="10" y="21" width="44" height="15" rx="2" stroke="{MI}" stroke-width="1.5"/>"#
        ),
        _ => return None,
    })
}

pub fn item(painter: &Painter, item: Item, rect: Rect, alpha: f32) {
    if let Some(body) = lines(item) {
        svg(painter, &format!("buddies-{item:?}"), [64.0, 56.0], rect, alpha, || {
            format!(r#"<g fill="none" stroke-width="3" stroke-linecap="round" stroke-linejoin="round">{body}</g>"#)
        });
    } else if alpha < 1.0 {
        // The stickers have one strength each: dim them with a painter.
        let mut dim = painter.clone();
        dim.multiply_opacity(alpha);
        igloo_art::paint_item(&dim, rect, item);
    } else {
        igloo_art::paint_item(painter, rect, item);
    }
}

/// An envelope: the maple leaf's or the eagle's.
pub fn envelope(painter: &Painter, rect: Rect, eagle: bool) {
    let (color, mark) = if eagle {
        ("#ffb468", "M35 36q6 0 10 4q4-4 10-4q-3 7-8 7l-2 4-2-4q-5 0-8-7z")
    } else {
        ("#ff8a73", "M45 31l2 4 3-1-1 5 3 0-3 4-3 0v4h-2v-4l-3 0-3-4 3 0-1-5 3 1z")
    };
    svg(painter, if eagle { "buddies-eagle" } else { "buddies-maple" }, [90.0, 64.0], rect, 1.0, || {
        format!(
            r##"<g fill="#14204a" stroke="{color}" stroke-width="2.5" stroke-linejoin="round"><rect x="6" y="8" width="78" height="50" rx="5"/><path d="M7 11l38 27 38-27" fill="none"/><circle cx="45" cy="39" r="11" fill="{color}"/><path d="{mark}" fill="#060a1d" stroke="none"/></g>"##
        )
    });
}

/// "Not classified": a plain line.
pub fn no_envelope(painter: &Painter, rect: Rect) {
    svg(painter, "buddies-no-envelope", [90.0, 64.0], rect, 1.0, || {
        r##"<path d="M22 32h46" stroke="#3d4674" stroke-width="4" stroke-linecap="round" fill="none"/>"##.to_owned()
    });
}
