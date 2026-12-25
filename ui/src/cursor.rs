//! Which mouse pointer Windows is asked for.
//!
//! Windows has no open or closed hand. winit answers all four "take hold of
//! it" pointers with the four-arrow move one, which looks like a broken
//! window over a chip. Screens keep saying what they mean (`Grab` over
//! something you can pick up, `Grabbing` while you hold it) and the hand is
//! shown instead, here, for every app and every screen.

use eframe::egui::{Context, CursorIcon, FullOutput, Plugin};

struct NoMoveArrows;

impl Plugin for NoMoveArrows {
    fn debug_name(&self) -> &'static str {
        "banada cursor"
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut FullOutput) {
        let icon = &mut output.platform_output.cursor_icon;
        *icon = shown(*icon);
    }
}

fn shown(asked: CursorIcon) -> CursorIcon {
    match asked {
        CursorIcon::Grab | CursorIcon::Grabbing | CursorIcon::Move | CursorIcon::AllScroll => CursorIcon::PointingHand,
        other => other,
    }
}

pub(crate) fn install(ctx: &Context) {
    ctx.add_plugin(NoMoveArrows);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2, Event, Id, Rect, Sense};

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
        for icon in [CursorIcon::Default, CursorIcon::Text, CursorIcon::NotAllowed, CursorIcon::ResizeVertical] {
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
}
