//! "Cleaned out" (Thomas's yes to the sketch, December 25): when the purse
//! can't cover the smallest chip, Mr. Walrus has a line of his own for it,
//! each empty chip says when it comes back, and one key opens Brick by Brick.
//!
//! His lines are text only: no clip is made or played for them.

use banada_core::shells::Shells;
use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Rect, Stroke};

use super::{ink, keys, rack, Places};

/// The moment: from going broke until a chip goes down again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) struct Cleaned {
    /// Still not even the smallest chip.
    pub broke: bool,
}

/// Is this that moment? `betting`: the chips may go down; `total`: every shell
/// there is; `smallest`: the smallest bet; `down`: chips lie on a place.
pub(in crate::shell::games) fn look(ctx: &egui::Context, betting: bool, total: Shells, smallest: u32, down: bool) -> Option<Cleaned> {
    let id = Id::unique("cleaned-out");
    // While a hand is played nothing changes and nothing is said.
    if !betting {
        return None;
    }
    let was = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let broke = total < Shells::from(smallest);
    let on = !down && (broke || was);
    ctx.data_mut(|d| d.insert_temp(id, on));
    on.then_some(Cleaned { broke })
}

/// What Mr. Walrus says. `gift`: he has shells to give today; `earns`: the
/// village is making some.
pub(in crate::shell::games) fn line(cleaned: Cleaned, gift: bool, earns: bool) -> &'static str {
    match () {
        _ if !cleaned.broke => "There we are. A few shells and a clean slate. Off you go.",
        _ if gift => "Cleaned out, old bean? Happens to the very best of us. Have a few on the house.",
        _ if earns => "Cleaned out, old bean? Happens to the very best of us. Sit tight, the village is sending a few shells over.",
        _ => "Cleaned out, old bean? Happens to the very best of us. Lay a few bricks and you’ll be back.",
    }
}

/// Seconds until a village making `rate` shells a minute has brought `need`.
fn seconds(need: u64, rate: u32) -> Option<u64> {
    (rate > 0).then(|| (need * 60).div_ceil(u64::from(rate)))
}

/// "21 s", "4 min", "3 h": never shorter than it is.
fn said(seconds: u64) -> String {
    match seconds {
        ..60 => format!("{} s", seconds.max(1)),
        60..3600 => format!("{} min", seconds.div_ceil(60)),
        _ => format!("{} h", seconds.div_ceil(3600)),
    }
}

/// Under the number on each chip that is out of reach: how long the village
/// needs to bring it.
pub(in crate::shell::games) fn times(ui: &mut egui::Ui, places: &Places, prices: &[u32], total: Shells, rate: Shells) {
    let total = u64::from(total.up_to_u32());
    let rate = rate.up_to_u32();
    let mut counting = false;
    for (i, &price) in prices.iter().enumerate() {
        let Some(wait) = u64::from(price).checked_sub(total).filter(|&n| n > 0).and_then(|n| seconds(n, rate)) else { continue };
        counting = true;
        let d = places.len(places.rack_d);
        let at = places.at(places.rack_chip(i)) + vec2(0.0, d * 0.26);
        let words = said(wait);
        let font = kit::mono_bold(places.label(places.pick(11.0, 9.0)));
        ui.painter().text(at, Align2::CENTER_CENTER, &words, font, ink::BODY);
        let response = ui.interact(Rect::from_center_size(at, vec2(d * 0.6, d * 0.2)), ui.scope_id().with(("chip-back", i)), egui::Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("The {price} chip is back in {words}")));
    }
    if counting {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
    }
}

/// Where the key stands (units): beside the one call to action.
fn at(places: &Places) -> Rect {
    let coral = places.coral();
    let wide = places.pick(196.0, 140.0);
    Rect::from_min_size(pos2(coral.right() + places.pick(28.0, 16.0), coral.top()), vec2(wide, coral.height()))
}

/// The key to Brick by Brick, which B presses too. True when pressed.
pub(in crate::shell::games) fn key(ui: &mut egui::Ui, places: &Places) -> bool {
    let area = places.area(at(places));
    let name = "Lay some bricks meanwhile";
    let response = rack::press(ui, Id::unique("cleaned-bricks"), area, name, true);
    let cyan = kit::pal::cyan();
    let cap = keys::Key {
        rect: area,
        round: places.len(places.pick(13.0, 11.0)),
        depth: places.len(5.0),
        edge: places.len(2.0).max(1.0),
        color: cyan,
        lit: keys::Lit::None,
        enabled: true,
        dead: None,
        fill: [kit::look().field, kit::look().selected],
    }
    .paint(ui, places.s, &response, response.id);
    let painter = ui.painter();
    let big = kit::mono_bold(places.label(places.pick(15.0, 12.0)));
    let small = kit::text_medium(places.label(places.pick(12.5, 10.5)));
    let room = cap.width() - places.len(12.0);
    let first = kit::fit::line(painter, room, kit::fit::LEAST_TEXT, big, 0.08, kit::pal::warm_white(), "LAY BRICKS");
    let second = kit::fit::line(painter, room, kit::fit::LEAST_TEXT, small, 0.0, ink::BODY, "meanwhile");
    let top = cap.center().y - (first.size().y + second.size().y) / 2.0;
    let under = top + first.size().y;
    painter.galley(pos2(cap.center().x - first.size().x / 2.0, top), first, kit::pal::warm_white());
    painter.galley(pos2(cap.center().x - second.size().x / 2.0, under), second, ink::BODY);
    if response.has_focus() {
        painter.rect_stroke(cap.expand(places.len(3.0)), places.len(13.0), Stroke::new(places.len(2.0), Color32::WHITE), egui::StrokeKind::Outside);
    }
    rack::kbd(ui.painter(), places, cap.min, "B", ink::BODY, ink::GROUND);
    let typed = rack::typed(ui, egui::Key::B);
    response.clicked() || typed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_moment_lasts_until_a_chip_goes_down() {
        let ctx = egui::Context::default();
        let at = |betting, total: u32, down| look(&ctx, betting, total.into(), 5, down);
        assert_eq!(at(true, 40, false), None);
        assert_eq!(at(true, 3, false), Some(Cleaned { broke: true }));
        assert_eq!(at(false, 3, false), None);
        assert_eq!(at(true, 7, false), Some(Cleaned { broke: false }));
        assert_eq!(at(true, 7, true), None);
        assert_eq!(at(true, 7, false), None);
    }

    #[test]
    fn a_chip_never_says_less_than_the_wait() {
        // 13 shells a minute, 5 to go.
        assert_eq!(seconds(5, 13), Some(24));
        assert_eq!(seconds(5, 0), None);
        assert_eq!((said(24), said(60), said(61), said(3601)), ("24 s".into(), "1 min".into(), "2 min".into(), "2 h".into()));
    }

    #[test]
    fn he_says_what_is_true() {
        let broke = Cleaned { broke: true };
        assert!(line(broke, true, true).contains("on the house"));
        assert!(line(broke, false, true).contains("village"));
        assert!(line(broke, false, false).contains("bricks"));
        assert!(line(Cleaned { broke: false }, false, true).starts_with("There we are"));
    }
}
