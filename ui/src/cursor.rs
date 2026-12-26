//! The mouse pointer: Banada's mitten, or the one Windows has.
//!
//! Screens say what they mean and nothing more: `PointingHand` over something
//! to press, `Grab` over something you can pick up, `Grabbing` while you hold
//! it, `NotAllowed` over a key that is off. What is shown for it is decided
//! here, for every app and every screen.
//!
//! The mitten is a real system pointer made from a picture, so it is as quick
//! as any other and never leaves the window. It is drawn in blocks for the
//! screen's own scale (never the app's zoom), each a whole number of pixels.
//!
//! Without the mitten: Windows has no open or closed hand. winit answers all
//! four "take hold of it" pointers with the four-arrow move one, which looks
//! like a broken window over a chip, so the hand is shown instead.

use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
};

use eframe::egui::{
    pos2, vec2, Color32, ColorImage, Context, CursorIcon, CustomCursorImage, FullOutput, Id, LayerId, Order, Plugin, Pos2, Rect, Response, TextureHandle, TextureOptions,
};

static MITTEN: AtomicBool = AtomicBool::new(false);

/// Show the mitten from the next frame on, or Windows' own pointer.
pub fn use_mitten(on: bool) {
    MITTEN.store(on, Ordering::Relaxed);
}

/// The pointer over a key: something to press, or one that is off.
pub fn over_key(response: Response, enabled: bool) -> Response {
    if enabled {
        return response.on_hover_cursor(CursorIcon::PointingHand);
    }
    // egui calls nothing hovered that senses no click while something under it
    // does, as the felt does. A key that is off still lies over that.
    if response.contains_pointer() && !response.ctx.input(|i| i.pointer.any_down()) {
        response.ctx.set_cursor_icon(CursorIcon::NotAllowed);
    }
    response
}

/// The holding mitten drawn at `at`, for a frame in which the real pointer has
/// run past what it holds and is being put back: it is hidden and this stands
/// on the thing. With Windows' own pointer nothing is drawn.
pub fn held_at(ctx: &Context, at: Pos2) {
    if !MITTEN.load(Ordering::Relaxed) {
        return;
    }
    let scale = ctx.native_pixels_per_point().unwrap_or(1.0);
    let block = block(scale);
    let id = Id::unique(("held mitten", block));
    let picture = Mitten::Hold.picture(block);
    let texture: TextureHandle = ctx.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| {
        let size = picture.size.map(usize::from);
        let made = ctx.load_texture("held mitten", ColorImage::from_rgba_unmultiplied(size, &picture.rgba), TextureOptions::NEAREST);
        ctx.data_mut(|d| d.insert_temp(id, made.clone()));
        made
    });
    // In screen pixels, whatever the app's zoom.
    let px = ctx.pixels_per_point();
    let from = at - vec2(f32::from(picture.hotspot[0]), f32::from(picture.hotspot[1])) / px;
    let area = Rect::from_min_size(from, vec2(f32::from(picture.size[0]), f32::from(picture.size[1])) / px);
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("held mitten")));
    painter.image(texture.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    ctx.set_cursor_icon(CursorIcon::None);
}

#[derive(Default)]
struct Pointer {
    /// Kept, so that the system gets each picture once.
    made: HashMap<(Mitten, u16), CustomCursorImage>,
}

impl Plugin for Pointer {
    fn debug_name(&self) -> &'static str {
        "banada cursor"
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        let out = &mut output.platform_output;
        let down = ctx.input(|i| i.pointer.primary_down());
        let state = MITTEN.load(Ordering::Relaxed).then(|| Mitten::of(out.cursor_icon, down)).flatten();
        out.cursor_image = state.map(|state| {
            let block = block(ctx.native_pixels_per_point().unwrap_or(1.0));
            self.made.entry((state, block)).or_insert_with(|| state.picture(block)).clone()
        });
        out.cursor_icon = shown(out.cursor_icon);
    }
}

/// What Windows is asked for when it isn't the mitten.
fn shown(asked: CursorIcon) -> CursorIcon {
    match asked {
        CursorIcon::Grab | CursorIcon::Grabbing | CursorIcon::Move | CursorIcon::AllScroll => CursorIcon::PointingHand,
        // Its no-entry sign is too loud for a key that is only resting.
        CursorIcon::NotAllowed => CursorIcon::Default,
        other => other,
    }
}

pub(crate) fn install(ctx: &Context) {
    ctx.add_plugin(Pointer::default());
}

/// A picture is so many blocks wide and high, with the outline.
const SIDE: u16 = 16;

/// How many pixels a block is wide on a screen of this scale: 2 at 100%, 4 at 200%.
fn block(scale: f32) -> u16 {
    (2.0 * scale).round().clamp(2.0, 8.0) as u16
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Mitten {
    Rest,
    Over,
    Press,
    Open,
    Hold,
    Text,
    Off,
}

impl Mitten {
    /// `None`: the system's own, as at the window's edges.
    fn of(asked: CursorIcon, down: bool) -> Option<Self> {
        Some(match asked {
            CursorIcon::Default => Self::Rest,
            CursorIcon::PointingHand if down => Self::Press,
            CursorIcon::PointingHand => Self::Over,
            CursorIcon::Grab if !down => Self::Open,
            CursorIcon::Grab | CursorIcon::Grabbing | CursorIcon::Move | CursorIcon::AllScroll => Self::Hold,
            CursorIcon::Text => Self::Text,
            CursorIcon::NotAllowed => Self::Off,
            _ => return None,
        })
    }

    /// One letter is one block: i ice, m mitten, t its thumb and folds, h the
    /// mitten lit, c its cuff, d dull, x the bar of "not now".
    fn blocks(self) -> &'static [&'static str] {
        match self {
            Self::Rest => &["i", "ii", "iii", "iiii", "iiiii", "iiiiii", "iiiiiii", "iiiiiiii", "iiiii", "ii.ii", "i..ii", "....ii", "....ii"],
            Self::Over => &["..mm", "..mm", "..mm", "..mm", "..mmmmmm", "m.mmtmmmm", "mmmmtmmmm", "mmmmmmmmm", ".mmmmmmmm", "..mmmmmm", ".cccccccc", ".cccccccc"],
            Self::Press => &["", "..hh", "..hh", "..hh", "..hhhhhh", "h.hhthhhh", "hhhhthhhh", "hhhhhhhhh", ".hhhhhhhh", "..hhhhhh", ".cccccccc", ".cccccccc"],
            // Both hang under the point, so that a chip's number can be read.
            Self::Open => &["", "", "", "", "...mmmmm", "..mmmmmmm", "..mmmmmmm", "m.mmmmmmm", "mmmmmmmmm", "mmtmmmmmm", ".mmmmmmmm", "..mmmmmm", ".cccccccc", ".cccccccc"],
            Self::Hold => &["", "", "", "", "..mmmmmm", ".mmmmmmmm", ".mmmmmmmm", "mmmmmtmmm", "mmmmmtmmm", ".ttttmmm", ".cccccccc", ".cccccccc"],
            Self::Text => &["ii.ii", ".iii", "..i", "..i", "..i", "..i", "..i", "..i", "..i", "..i", ".iii", "ii.ii"],
            Self::Off => &["d", "dd", "ddd", "dddd", "ddddd", "dddddd", "ddddddd", "dddddddd", "ddddd", "dd.dd.xxxxx", "d..dd.xxxxx", "....dd", "....dd"],
        }
    }

    /// Where it points, in half blocks from the first letter.
    fn point(self) -> [u16; 2] {
        match self {
            Self::Rest | Self::Off => [0, 0],
            Self::Over | Self::Press => [6, 0],
            Self::Open | Self::Hold => [10, 0],
            Self::Text => [5, 12],
        }
    }

    fn at(self, x: i32, y: i32) -> u8 {
        let row = usize::try_from(y).ok().and_then(|y| self.blocks().get(y));
        row.zip(usize::try_from(x).ok()).and_then(|(row, x)| row.as_bytes().get(x)).copied().unwrap_or(b'.')
    }

    fn color(self, x: i32, y: i32) -> Option<[u8; 3]> {
        let there = |dx, dy| self.at(x + dx, y + dy) != b'.';
        let letter = self.at(x, y);
        let [light, side, low] = match letter {
            b'i' => [[0xf4, 0xfd, 0xff], [0x7f, 0xf0, 0xff], [0x3f, 0x9f, 0xd0]],
            b'm' | b't' => [[0xf3, 0xf1, 0xff], [0xc3, 0xbb, 0xf2], [0x8f, 0x84, 0xd0]],
            b'h' => [[0xff, 0xff, 0xff], [0xdd, 0xd8, 0xff], [0xa8, 0x9e, 0xea]],
            b'c' => [[0xff, 0xb3, 0x6b], [0xf0, 0x8a, 0x4b], [0xb8, 0x5c, 0x3a]],
            b'd' => [[0x7d, 0x88, 0xb8], [0x5d, 0x67, 0x92], [0x43, 0x4c, 0x75]],
            b'x' => [[0xff, 0x8a, 0x7a], [0xff, 0x8a, 0x7a], [0xc9, 0x58, 0x4f]],
            // The dark line round it, so that it shows on bright things too.
            _ => {
                let near = (-1..=1).any(|dx| (-1..=1).any(|dy| there(dx, dy)));
                return near.then_some([0x05, 0x08, 0x17]);
            }
        };
        Some(match () {
            _ if letter == b't' => side,
            _ if !there(0, 1) && there(0, -1) => low,
            _ if !there(1, 0) => side,
            _ => light,
        })
    }

    fn picture(self, block: u16) -> CustomCursorImage {
        let side = SIDE * block;
        let mut rgba = Vec::with_capacity(usize::from(side) * usize::from(side) * 4);
        for y in 0..side {
            for x in 0..side {
                match self.color(i32::from(x / block) - 1, i32::from(y / block) - 1) {
                    Some([r, g, b]) => rgba.extend([r, g, b, 255]),
                    None => rgba.extend([0; 4]),
                }
            }
        }
        let [x, y] = self.point();
        CustomCursorImage { rgba: rgba.into(), size: [side; 2], hotspot: [block + x * block / 2, block + y * block / 2] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, Sense};

    /// What reaches the window after a frame that asked for `icon`.
    fn after(ctx: &Context, icon: CursorIcon) -> CursorIcon {
        sent(ctx.run_ui(Default::default(), |ui| ui.ctx().set_cursor_icon(icon)))
    }

    fn sent(mut output: FullOutput) -> CursorIcon {
        // Nothing is painted here, and egui wants to be told so.
        output.textures_delta.clear();
        output.platform_output.cursor_icon
    }

    #[test]
    fn no_screen_gets_the_four_arrow_pointer() {
        let ctx = Context::default();
        crate::setup(&ctx);
        for icon in CursorIcon::ALL {
            let got = after(&ctx, icon);
            assert!(
                !matches!(got, CursorIcon::Grab | CursorIcon::Grabbing | CursorIcon::Move | CursorIcon::AllScroll),
                "{icon:?} still becomes Windows' four arrows ({got:?})"
            );
        }
        // Everything else is passed on as asked.
        for icon in [CursorIcon::Default, CursorIcon::Text, CursorIcon::Crosshair, CursorIcon::ResizeVertical] {
            assert_eq!(after(&ctx, icon), icon);
        }
    }

    /// The way a chip does it: a thing that asks for the open hand under the
    /// mouse, then for the closed one while it is held.
    #[test]
    fn picking_something_up_shows_the_hand() {
        let ctx = Context::default();
        crate::setup(&ctx);
        let frame = |events: Vec<Event>| {
            let input = eframe::egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 200.0))),
                events,
                ..Default::default()
            };
            sent(ctx.run_ui(input, |ui| {
                let chip = Rect::from_min_size(pos2(50.0, 50.0), vec2(40.0, 40.0));
                let response = ui.interact(chip, Id::unique("chip"), Sense::drag()).on_hover_cursor(CursorIcon::Grab);
                if response.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                }
            }))
        };
        let press = |pressed| Event::PointerButton {
            pos: pos2(70.0, 70.0),
            button: eframe::egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(vec![]);
        frame(vec![Event::PointerMoved(pos2(70.0, 70.0))]);
        assert_eq!(frame(vec![]), CursorIcon::PointingHand);
        frame(vec![press(true)]);
        assert_eq!(frame(vec![Event::PointerMoved(pos2(80.0, 75.0))]), CursorIcon::PointingHand);
        frame(vec![press(false)]);
        assert_eq!(frame(vec![Event::PointerMoved(pos2(5.0, 5.0))]), CursorIcon::Default);
    }

    /// The switch is one for the whole app, so what depends on it is one test.
    #[test]
    fn the_mitten_is_a_picture_and_the_windows_edges_are_not() {
        let ctx = Context::default();
        crate::setup(&ctx);
        let picture = |icon| {
            let mut output = ctx.run_ui(Default::default(), |ui| ui.ctx().set_cursor_icon(icon));
            output.textures_delta.clear();
            output.platform_output.cursor_image
        };
        assert!(picture(CursorIcon::Grab).is_none());
        use_mitten(true);
        let open = picture(CursorIcon::Grab).expect("a mitten over a chip");
        let again = picture(CursorIcon::Grab).expect("a mitten over a chip");
        assert!(std::sync::Arc::ptr_eq(&open.rgba, &again.rgba), "the system would get the picture anew every frame");
        assert!(picture(CursorIcon::ResizeVertical).is_none());
        use_mitten(false);
        assert!(picture(CursorIcon::Grab).is_none(), "the last mitten stayed after the switch");
    }

    /// A key that is off, over something that can be clicked, as on the felt.
    #[test]
    fn a_key_that_is_off_says_so_over_the_felt() {
        let ctx = Context::default();
        let asked = std::cell::Cell::new(CursorIcon::Default);
        for _ in 0..3 {
            let input = eframe::egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 200.0))),
                events: vec![Event::PointerMoved(pos2(70.0, 70.0))],
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                ui.interact(Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 200.0)), Id::unique("felt"), Sense::click());
                let key = ui.interact(Rect::from_min_size(pos2(50.0, 50.0), vec2(40.0, 40.0)), Id::unique("key"), Sense::hover());
                over_key(key, false);
                asked.set(ui.ctx().output(|o| o.cursor_icon));
            });
            sent(output);
        }
        assert_eq!(asked.get(), CursorIcon::NotAllowed);
    }

    const ALL: [Mitten; 7] = [Mitten::Rest, Mitten::Over, Mitten::Press, Mitten::Open, Mitten::Hold, Mitten::Text, Mitten::Off];

    #[test]
    fn every_mitten_fits_its_picture_at_every_scale() {
        for (scale, side) in [(1.0, 32), (1.25, 48), (1.5, 48), (1.75, 64), (2.0, 64), (3.0, 96)] {
            for state in ALL {
                let p = state.picture(block(scale));
                assert_eq!(p.size, [side; 2]);
                assert_eq!(p.rgba.len(), usize::from(side) * usize::from(side) * 4);
                assert!(p.hotspot.iter().all(|&h| h < side), "{state:?} points outside its picture");
            }
        }
        for state in ALL {
            let rows = state.blocks();
            // A block of room on every side for the dark line.
            assert!(rows.len() <= usize::from(SIDE) - 2 && rows.iter().all(|r| r.len() <= usize::from(SIDE) - 2), "{state:?} is cut off");
        }
    }

    /// Closing the hand must not move the point, nor may the hand lie on it: a
    /// chip's number is read there.
    #[test]
    fn a_chips_number_stays_free_under_the_mitten() {
        assert_eq!(Mitten::Open.point(), Mitten::Hold.point());
        assert_eq!(Mitten::Over.point(), Mitten::Press.point());
        for state in [Mitten::Open, Mitten::Hold] {
            assert!(state.blocks()[..4].iter().all(|r| r.is_empty()), "{state:?} covers the number");
        }
    }

    /// The pictures at 200%, side by side, to look at:
    /// `MITTEN_OUT=<file.rgba> cargo test -p banada-ui mitten_sheet -- --ignored`
    #[test]
    #[ignore = "writes a picture to look at"]
    fn mitten_sheet() {
        let out = std::env::var("MITTEN_OUT").expect("MITTEN_OUT");
        std::fs::write(out, ALL.iter().flat_map(|s| s.picture(4).rgba.to_vec()).collect::<Vec<_>>()).unwrap();
    }
}
