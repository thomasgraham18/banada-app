//! "While you were out" (Thomas's yes to the sketch, December 25): on Home,
//! what Brick by Brick's crew brought counts up, each job says what it
//! brought, and on Collect the shells fly into a purse.
//!
//! Only a showing. The shells were paid when Banada came back
//! (`games::bricks::back`), so nothing here adds any: the purse starts short
//! of the haul and counts up to what it really holds.

use banada_core::shells::Shells;
use banada_ui::{
    self as kit,
    fit::{soft, Fit},
    keycap::{Key, Lit},
    mono_bold,
    sticker::{self, Sticker},
    text_medium,
};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind};

use crate::games::bricks::Haul;

/// The card, in its own units.
const WIDE: f32 = 760.0;
const HIGH: f32 = 470.0;
/// When the number starts to climb, and how long it takes.
const START: f64 = 0.35;
const COUNT: f64 = 1.5;
/// When the first job says its piece, and each one after it.
const FIRST_JOB: f64 = 0.3;
const NEXT_JOB: f64 = 0.2;
/// The shells that fly: how many, one after another, and how long each is in
/// the air. The card stays a moment after the last has landed.
const SHELLS: u32 = 24;
const APART: f64 = 0.055;
const FLY: f64 = 0.62;
const STAY: f64 = 0.7;
/// How long it then takes to fade away, at the end of that.
const FADE: f64 = 0.2;

/// What is on screen, kept from frame to frame.
#[derive(Clone, Default)]
struct State {
    haul: Haul,
    opened: f64,
    collected: Option<f64>,
    /// Put away without Collect: Home's line still has it.
    later: bool,
}

/// `k` of the way through, fast first.
fn eased(k: f64) -> f64 {
    1.0 - (1.0 - k.clamp(0.0, 1.0)).powi(3)
}

/// `k` of `total`: all of it, exactly, once `k` is one.
fn part(total: Shells, k: f64) -> Shells {
    if k >= 1.0 {
        total
    } else {
        total.part((k.max(0.0) * 1e6) as u64, 1_000_000)
    }
}

/// The big number, `since` seconds after the card came.
fn counted(total: Shells, since: f64) -> Shells {
    part(total, eased((since - START) / COUNT))
}

/// How many shells are in the purse, `since` seconds after Collect.
fn landed(since: f64) -> u32 {
    if since < FLY {
        0
    } else {
        (((since - FLY) / APART) as u32 + 1).min(SHELLS)
    }
}

/// What the purse says: short of `holds` by what hasn't landed yet.
fn purse(holds: Shells, total: Shells, collected: Option<f64>) -> Shells {
    let arrived = collected.map_or(Shells::ZERO, |since| part(total, f64::from(landed(since)) / f64::from(SHELLS)));
    holds.saturating_sub(total.saturating_sub(arrived))
}

/// The longest things a purse ending on `holds` says on the way: past a
/// billion it takes its short name, after nine digits written in full.
fn longest(holds: Shells) -> [String; 2] {
    [written(holds), written(holds.min(Shells::from(999_999_999u32)))]
}

/// When a collected card is done with.
fn over() -> f64 {
    f64::from(SHELLS - 1) * APART + FLY + STAY
}

/// How much of the card is still there, `since` seconds after Collect.
fn there(collected: Option<f64>) -> f32 {
    collected.map_or(1.0, |since| ((over() - since) / FADE).clamp(0.0, 1.0) as f32)
}

/// Every digit while that can be read, then its name.
fn written(n: Shells) -> String {
    if n < Shells::from(1_000_000_000u32) {
        kit::roll::digits(n)
    } else {
        n.short()
    }
}

/// The page tests look at Home itself, so they put the card away.
#[cfg(test)]
pub(super) fn put_away(ctx: &egui::Context, haul: &Haul) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("home-haul"), State { haul: haul.clone(), later: true, ..State::default() }));
}

/// The card, over Home. `pending`: a haul not looked at yet; `holds`: what
/// the purse really holds; `waits`: something else has the floor. True once,
/// when Collect is pressed.
pub(super) fn show(ctx: &egui::Context, pending: Option<&Haul>, holds: Shells, waits: bool) -> bool {
    let id = Id::unique("home-haul");
    let now = ctx.input(|i| i.time);
    let mut state: Option<State> = ctx.data(|d| d.get_temp(id));
    match (&mut state, pending) {
        // Collected somewhere else, or never there.
        (Some(s), None) if s.collected.is_none() => state = None,
        (Some(s), Some(haul)) if s.collected.is_none() => s.haul = haul.clone(),
        (None, Some(haul)) if !waits => state = Some(State { haul: haul.clone(), opened: now, ..State::default() }),
        _ => {}
    }
    if state.as_ref().is_some_and(|s| s.collected.is_some_and(|at| now - at >= over())) {
        state = None;
    }
    let pressed = match &mut state {
        Some(s) if !s.later && (!waits || s.collected.is_some()) => card(ctx, s, holds, now),
        _ => false,
    };
    ctx.data_mut(|d| {
        if let Some(state) = state {
            d.insert_temp(id, state);
        } else {
            d.remove::<State>(id);
        }
    });
    pressed
}

fn card(ctx: &egui::Context, state: &mut State, holds: Shells, now: f64) -> bool {
    let screen = ctx.content_rect();
    let k = kit::fit::comfort(ctx).min((screen.width() - 32.0) / WIDE).min((screen.height() - 48.0) / HIGH);
    let moves = kit::smooth::watched(ctx) && ctx.style_of(ctx.theme()).animation_time > 0.0;
    // Still: everything is there at once.
    if !moves {
        state.opened = state.opened.min(now - 60.0);
    }
    let since = now - state.opened;
    let alpha = if moves { there(state.collected.map(|at| now - at)) } else { 1.0 };
    let shade = kit::look().ground.gamma_multiply(0.82 * alpha);
    let mut pressed = false;
    let modal = egui::Modal::new(Id::unique("home-haul-card")).frame(egui::Frame::new()).backdrop_color(shade).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(WIDE, HIGH) * k, Sense::hover());
        ui.multiply_opacity(alpha);
        pressed = draw(ui, Fit::new(rect.min, k), rect, state, holds, since, moves, now);
    });
    let going = state.collected.is_some() || since < START + COUNT;
    if moves && going {
        kit::smooth::next(ctx);
    } else if state.collected.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    // Esc, or a click beside it: later.
    if modal.should_close() && state.collected.is_none() {
        state.later = true;
        ctx.request_repaint();
    }
    pressed
}

#[allow(clippy::too_many_arguments)]
fn draw(ui: &mut egui::Ui, fit: Fit, rect: Rect, state: &mut State, holds: Shells, since: f64, moves: bool, now: f64) -> bool {
    let painter = ui.painter().clone();
    let total = state.haul.total;
    let gone = state.collected.map(|at| if moves { now - at } else { over() - STAY });
    painter.rect_filled(rect, fit.len(22.0), kit::look().ground);
    fit.card(&painter, rect, 22.0, 2.0, kit::pal::cyan(), 0.7);

    // The purse, at the top right.
    let in_purse = purse(holds, total, gone);
    let words = written(in_purse);
    let font = fit.font(mono_bold, 22.0);
    // Room for where it ends, so that it doesn't grow as it counts.
    let room = longest(holds).into_iter().map(|w| painter.layout_no_wrap(w, font.clone(), Color32::WHITE).size().x).fold(0.0, f32::max);
    let pill = Rect::from_min_max(pos2(rect.right() - fit.len(24.0 + 70.0) - room, rect.top() + fit.len(22.0)), pos2(rect.right() - fit.len(24.0), rect.top() + fit.len(68.0)));
    let hit = gone.is_some_and(|t| moves && landed(t) > 0 && landed(t) < SHELLS);
    let line = if hit { kit::pal::cyan() } else { kit::look().line };
    painter.rect(pill, pill.height() / 2.0, kit::look().field, Stroke::new(fit.len(1.5).max(1.0), line), StrokeKind::Inside);
    let shell = Rect::from_center_size(pos2(pill.left() + fit.len(28.0), pill.center().y), vec2(fit.len(30.0), fit.len(30.0)));
    sticker::paint_in(&painter, sticker::fitted(shell, Sticker::Shell, 0.5), Sticker::Shell, Default::default());
    painter.text(pos2(pill.right() - fit.len(18.0), pill.center().y), Align2::RIGHT_CENTER, &words, font, kit::pal::warm_white());
    label(ui, pill, format!("Purse: {words} shells"));

    let mid = WIDE / 2.0;
    fit.words(&painter, mid, 108.0, Align::Center, mono_bold, 16.0, 0.16, kit::pal::muted(), WIDE - 60.0, "WHILE YOU WERE OUT");

    // What is left to count in.
    let number = match gone {
        None => counted(total, since),
        Some(t) => total.saturating_sub(part(total, eased(t / COUNT))),
    };
    let big = written(number);
    fit.words(&painter, mid, 188.0, Align::Center, mono_bold, 84.0, 0.0, Color32::WHITE, WIDE - 80.0, &big);
    label(ui, Rect::from_center_size(fit.pos(mid, 188.0), fit.vec(400.0, 100.0)), format!("{} shells while you were out", written(total)));

    jobs(ui, fit, &state.haul, since, moves);

    // Collect, with its key outside the corner.
    let ready = state.collected.is_none() && since >= START + COUNT;
    let cap = fit.rect(mid - 105.0, 370.0, 210.0, 58.0);
    let response = ui.interact(cap, ui.scope_id().with("haul-collect"), if state.collected.is_none() { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, state.collected.is_none(), "Collect"));
    let key = Key {
        rect: cap,
        round: fit.len(15.0),
        depth: fit.len(5.0),
        edge: fit.len(2.0).max(1.0),
        color: kit::pal::cyan(),
        lit: if ready { Lit::Comes } else { Lit::None },
        enabled: state.collected.is_none(),
        dead: None,
        fill: [kit::look().field, kit::look().selected],
    };
    let face = key.paint(ui, fit.k, &response, response.id);
    let alpha = if state.collected.is_none() { 1.0 } else { 0.34 };
    fit.words(&painter, mid, (face.center().y - fit.origin.y) / fit.k, Align::Center, mono_bold, 22.0, 0.07, kit::pal::warm_white().gamma_multiply(alpha), 190.0, "COLLECT");
    let tag = Rect::from_min_size(face.min - fit.vec(24.0, 13.0), fit.vec(62.0, 24.0));
    painter.rect(tag, fit.len(7.0), kit::look().field, Stroke::new(fit.len(1.5).max(1.0), kit::pal::cyan().gamma_multiply(alpha)), StrokeKind::Inside);
    fit.words(&painter, mid - 105.0 - 24.0 + 31.0, (tag.center().y - fit.origin.y) / fit.k, Align::Center, mono_bold, 13.0, 0.0, kit::pal::cyan().gamma_multiply(alpha), 56.0, "Space");

    if let Some(t) = gone.filter(|_| moves) {
        fly(&painter, fit, t, fit.pos(mid, 188.0), shell.center());
    }

    let keyed = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space) | i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    let asked = response.on_hover_cursor(CursorIcon::PointingHand).clicked() || keyed;
    if !asked || state.collected.is_some() {
        return false;
    }
    // Pressed early, it finishes counting first.
    if since < START + COUNT {
        state.opened = now - START - COUNT;
        ui.ctx().request_repaint();
        return false;
    }
    state.collected = Some(now);
    ui.ctx().request_repaint();
    true
}

/// Each job and what it brought, one after another, on as many lines as they
/// need.
fn jobs(ui: &mut egui::Ui, fit: Fit, haul: &Haul, since: f64, moves: bool) {
    let painter = ui.painter().clone();
    let (gap, most) = (fit.len(30.0), fit.len(WIDE - 60.0));
    let laid: Vec<_> = haul
        .rows
        .iter()
        .map(|(name, brought)| {
            let name_laid = painter.layout_no_wrap((*name).to_owned(), fit.font(text_medium, 17.0), kit::pal::muted());
            let number = painter.layout_no_wrap(written(*brought), fit.font(mono_bold, 17.0), kit::pal::warm_white());
            let wide = name_laid.size().x + fit.len(8.0) + number.size().x;
            (name_laid, number, wide, format!("{name} {}", written(*brought)))
        })
        .collect();
    // Lines of as many as fit.
    let mut lines: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = 0.0;
    for (i, one) in laid.iter().enumerate() {
        if used > 0.0 && used + gap + one.2 > most {
            lines.push(Vec::new());
            used = 0.0;
        }
        used += if used > 0.0 { gap } else { 0.0 } + one.2;
        if let Some(line) = lines.last_mut() {
            line.push(i);
        }
    }
    let high = 30.0;
    let top = 286.0 - (lines.len() as f32 - 1.0) * high / 2.0;
    for (row, line) in lines.iter().enumerate() {
        let wide: f32 = line.iter().map(|i| laid[*i].2).sum::<f32>() + gap * line.len().saturating_sub(1) as f32;
        let mut x = fit.pos(WIDE / 2.0, 0.0).x - wide / 2.0;
        let y = fit.pos(0.0, top + row as f32 * high).y;
        for &i in line {
            let (name, number, wide, spoken) = &laid[i];
            let due = FIRST_JOB + NEXT_JOB * i as f64;
            let shows = if moves { ((since - due) / 0.3).clamp(0.0, 1.0) as f32 } else { 1.0 };
            if shows < 1.0 && moves {
                kit::smooth::next(ui.ctx());
            }
            painter.galley_with_override_text_color(pos2(x, y - name.size().y / 2.0), name.clone(), kit::pal::muted().gamma_multiply(shows));
            let at = pos2(x + name.size().x + fit.len(8.0), y - number.size().y / 2.0);
            painter.galley_with_override_text_color(at, number.clone(), kit::pal::warm_white().gamma_multiply(shows));
            label(ui, Rect::from_min_size(pos2(x, y - name.size().y / 2.0), vec2(*wide, name.size().y)), spoken.clone());
            x += wide + gap;
        }
    }
}

/// The shells on their way, each on its own arc.
fn fly(painter: &egui::Painter, fit: Fit, since: f64, from: Pos2, to: Pos2) {
    for i in 0..SHELLS {
        let t = (since - f64::from(i) * APART) / FLY;
        if !(0.0..1.0).contains(&t) {
            continue;
        }
        // Scattered, but the same every frame.
        let spread = |seed: u32| ((i * seed) % 97) as f32 / 97.0 - 0.5;
        let start = from + fit.vec(spread(37) * 180.0, spread(59) * 50.0);
        let bend = pos2((start.x + to.x) / 2.0 + fit.len(spread(71) * 140.0), start.y.min(to.y) - fit.len(30.0 + (spread(83) + 0.5) * 50.0));
        let t = t as f32;
        let e = t * t * (3.0 - 2.0 * t);
        let u = 1.0 - e;
        let at = (u * u * start.to_vec2() + 2.0 * u * e * bend.to_vec2() + e * e * to.to_vec2()).to_pos2();
        let square = Rect::from_center_size(at, fit.vec(26.0, 26.0));
        soft(painter, square.shrink(fit.len(6.0)), fit.len(8.0), kit::pal::amber().gamma_multiply(0.5), fit.len(10.0), false);
        sticker::paint_in(painter, sticker::fitted(square, Sticker::Shell, 0.5), Sticker::Shell, Default::default());
    }
}

/// Said to whoever can't see the drawing.
fn label(ui: &mut egui::Ui, at: Rect, words: String) {
    let response = ui.interact(at, ui.scope_id().with(("haul-label", &words)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn haul(total: u64) -> Haul {
        Haul { total: total.into(), rows: vec![("Snowman", total.into())] }
    }

    /// The count-up and the purse end on exactly what was paid, and never say
    /// more on the way.
    #[test]
    fn the_count_ends_on_what_was_paid() {
        for total in [1u64, 7, 480, 999_999, u64::MAX] {
            let total = Shells::from(total);
            let holds = total + Shells::from(1_204u32);
            assert_eq!(counted(total, 0.0), Shells::ZERO);
            assert_eq!(counted(total, START + COUNT), total);
            assert_eq!(purse(holds, total, None), Shells::from(1_204u32));
            assert_eq!(purse(holds, total, Some(over())), holds);
            let (mut before_count, mut before_purse) = (Shells::ZERO, Shells::ZERO);
            for frame in 0..200 {
                let t = f64::from(frame) / 60.0;
                let (count, in_purse) = (counted(total, t), purse(holds, total, Some(t)));
                assert!(count >= before_count && count <= total);
                assert!(in_purse >= before_purse && in_purse <= holds);
                (before_count, before_purse) = (count, in_purse);
            }
        }
        // Spent since the haul: the purse still ends on what it holds.
        assert_eq!(purse(5u32.into(), 480u32.into(), Some(over())), Shells::from(5u32));
        assert_eq!(landed(over() - STAY), SHELLS);
        // The pill has room for the nine digits under a short name.
        assert!(longest(1_200_000_000u32.into()).contains(&"999,999,999".to_owned()));
        // It fades only at the very end, after the last shell.
        assert_eq!(there(None), 1.0);
        assert_eq!(there(Some(over() - FADE)), 1.0);
        assert!(over() - FADE > over() - STAY);
        assert!(there(Some(over() - FADE / 2.0)) < 0.6);
        assert_eq!(there(Some(over())), 0.0);
    }

    fn frame(ctx: &egui::Context, time: f64, events: Vec<egui::Event>, pending: Option<&Haul>, waits: bool) -> bool {
        let input = egui::RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))), events, focused: true, ..Default::default() };
        let mut pressed = false;
        let mut out = ctx.run_ui(input, |ui| pressed = show(ui.ctx(), pending, 1_000u32.into(), waits));
        out.textures_delta.clear();
        pressed
    }

    fn space() -> Vec<egui::Event> {
        vec![egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]
    }

    /// The card with every job there is and long numbers, at every size.
    #[test]
    fn the_card_fits_at_every_size() {
        let jobs = ["Snowman", "Lemming crew", "Sled team", "Ice saw", "Walrus foreman", "Aurora kiln", "Daily bonus"];
        for each in [7u64, 987_654_321, 98_765_432_109_876] {
            let made = Haul { total: Shells::from(each).times(7), rows: jobs.iter().map(|j| (*j, each.into())).collect() };
            let holds = made.total.times(3);
            crate::shell::sizes::fits(&format!("the haul card, {each} a job"), |ui| {
                show(ui.ctx(), Some(&made), holds, false);
            });
        }
    }

    #[test]
    fn space_collects_once_and_it_waits_its_turn() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let made = haul(480);
        // Behind the welcome back: nothing, and Space is left alone.
        assert!(!frame(&ctx, 0.0, space(), Some(&made), true));
        assert!(!frame(&ctx, 1.0, Vec::new(), Some(&made), false));
        assert!(!frame(&ctx, 1.1, Vec::new(), Some(&made), false));
        assert!(frame(&ctx, 5.0, space(), Some(&made), false), "Space collects");
        // The crew's card is gone; a second press adds nothing.
        assert!(!frame(&ctx, 5.2, space(), None, false));
        assert!(!frame(&ctx, 30.0, space(), None, false));
    }
}
