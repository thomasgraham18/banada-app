//! The calm Igloo 21 table's places and pieces, the same for solo, the hands
//! of the day and the friends' table: where the cards and totals lie, the
//! betting screen, the one coral button, the bet at the right and the thin
//! clock. A small stage has the same design, arranged for 700 by 624.

use super::*;
use banada_core::blackjack::SideKind;
use crate::shell::games::tabletop::{self as top, action_button, Action, Stage, Type};

/// How wide the line across a solo table is, in units.
const SOLO_LINE: f32 = 940.0;

/// The walrus on his line, narrower than at a table of several.
pub(in crate::shell::games) fn solo_ledge(stage: &Stage) -> Ledge {
    let ledge = Ledge::across(stage);
    match stage.small {
        true => ledge,
        false => Ledge { line: (stage.cx() - SOLO_LINE / 2.0, stage.cx() + SOLO_LINE / 2.0), ..ledge },
    }
}

/// `n` cards of `wide` from `from` (units from the middle), `step` apart and
/// closer when they would pass `limit`.
fn row(stage: &Stage, n: usize, i: usize, (from, y, wide, step, limit): (f32, f32, f32, f32, f32)) -> Rect {
    let step = step.min((limit - from - wide) / n.saturating_sub(1).max(1) as f32);
    stage.mid_area(from + step * i as f32, y, wide, wide * top::CARD_TALL)
}

/// Where card `i` of the walrus's `n` lies. `several`: friends stand beside.
pub(in crate::shell::games) fn walrus_card(stage: &Stage, n: usize, i: usize, several: bool) -> Rect {
    let places = match (stage.small, several) {
        (false, false) => (-74.0, 228.0, 72.0, 80.0, 310.0),
        (false, true) => (-74.0, 228.0, 72.0, 80.0, 170.0),
        (true, false) => (-52.0, 160.0, 48.0, 56.0, 160.0),
        // Between the friends, with the total under them.
        (true, true) => (-39.0, 150.0, 36.0, 42.0, 74.0),
    };
    row(stage, n.max(2), i, places)
}

/// What his cards come to, at their left (under them between friends).
pub(in crate::shell::games) fn walrus_total(ui: &egui::Ui, stage: &Stage, says: &str, total: &str, several: bool) {
    let painter = ui.painter();
    let muted = kit::pal::muted();
    if stage.small && several {
        let words = format!("{says} {total}");
        let r = top::words(painter, stage.mid(0.0, 204.0), Align2::CENTER_TOP, stage.len(130.0), &words, &Type::strong(stage, 13.0), kit::pal::text());
        top::named(ui, r, &words);
        return;
    }
    let (right, label_y, number_y, size) = stage.pick((-98.0, 240.0, 258.0, 48.0), (-62.0, 164.0, 180.0, 30.0));
    // Between friends a soft total ("1/11") is set smaller, clear of their cards.
    let size = if several && total.len() > 2 { size * 0.75 } else { size };
    let room = stage.len(stage.pick(170.0, 120.0));
    let label = top::words(painter, stage.mid(right, label_y), Align2::RIGHT_TOP, room, says, &Type::label(stage, stage.pick(13.0, 11.0)), muted);
    let number = top::words(painter, stage.mid(right, number_y), Align2::RIGHT_TOP, room, total, &Type::number(stage, size), kit::pal::text());
    top::named(ui, label.union(number), &format!("{says} {total}"));
}

/// Where card `i` of your one hand of `n` lies.
pub(in crate::shell::games) fn my_card(stage: &Stage, n: usize, i: usize) -> Rect {
    row(stage, n.max(2), i, stage.pick((-122.0, 456.0, 116.0, 128.0, 310.0), (-86.0, 300.0, 80.0, 92.0, 180.0)))
}

/// "You have 14", left of your cards.
pub(in crate::shell::games) fn my_total(ui: &egui::Ui, stage: &Stage, total: &str, label: Color32, color: Color32) {
    let painter = ui.painter();
    let (right, label_y, number_y, size) = stage.pick((-146.0, 474.0, 494.0, 92.0), (-98.0, 318.0, 334.0, 56.0));
    let room = stage.len(stage.pick(190.0, 112.0));
    let have = top::words(painter, stage.mid(right, label_y), Align2::RIGHT_TOP, room, "You have", &Type::label(stage, stage.pick(14.0, 12.0)), label);
    let number = top::words(painter, stage.mid(right, number_y), Align2::RIGHT_TOP, room, total, &Type::number(stage, size), color);
    top::named(ui, have.union(number), &format!("You have {total}"));
}

/// Where your buddy stands (from the middle, its foot) and how high it is:
/// the same in every state of the table.
pub(in crate::shell::games) fn buddy_place(stage: &Stage) -> (f32, f32, f32) {
    stage.pick((-404.0, 613.0, 136.0), (-274.0, 415.0, 96.0))
}

/// The bet of the hand on the table, at the right of your cards and level with
/// their middle. `cards`: how many lie in your one hand; `None` after a split,
/// when the hands take the middle and it stands further out.
pub(in crate::shell::games) fn bet_column(ui: &egui::Ui, stage: &Stage, amount: &str, under: &[(String, Color32)], cards: Option<usize>) {
    let painter = ui.painter();
    let far: f32 = stage.pick(400.0, 262.0);
    let x = cards.map_or(far, |n| {
        let last = my_card(stage, n, n.max(2) - 1);
        let edge = (last.right() - stage.mid(0.0, 0.0).x) / stage.u;
        (edge + stage.pick(114.0, 84.0)).min(far)
    });
    let room = stage.len(stage.pick(180.0, 136.0));
    let card = my_card(stage, 2, 0);
    let middle = (card.center().y - stage.frame.top()) / stage.u;
    let (amount_down, lines_down, step) = stage.pick((20.0, 68.0, 23.0), (16.0, 54.0, 17.0));
    let label_y = middle - (lines_down + step * under.len() as f32) / 2.0;
    let label = top::words(painter, stage.mid(x, label_y), Align2::CENTER_TOP, room, "Your bet", &Type::label(stage, stage.pick(13.0, 11.0)), kit::pal::muted());
    let number = top::words(painter, stage.mid(x, label_y + amount_down), Align2::CENTER_TOP, room, amount, &Type::number(stage, stage.pick(36.0, 26.0)), kit::pal::warm_white());
    top::named(ui, label.union(number), &format!("Your bet {amount}"));
    let mut y = label_y + lines_down;
    for (words, color) in under {
        let r = top::words(painter, stage.mid(x, y), Align2::CENTER_TOP, room, words, &Type::body(stage, stage.pick(16.0, 12.0)), *color);
        top::named(ui, r, words);
        y += step;
    }
}

/// Where the moves stand: Double, Hit, Stand, Split, Surrender. A move that
/// can't be made leaves its place empty, so the others never move.
pub(in crate::shell::games) fn move_places(stage: &Stage) -> [Rect; 5] {
    let at = |x: f32, y: f32, w: f32, h: f32| stage.mid_area(x, y, w, h);
    if stage.small {
        [at(-250.0, 560.0, 162.0, 48.0), at(-250.0, 486.0, 244.0, 64.0), at(6.0, 486.0, 244.0, 64.0), at(-81.0, 560.0, 162.0, 48.0), at(88.0, 560.0, 162.0, 48.0)]
    } else {
        [at(-470.0, 732.0, 180.0, 68.0), at(-274.0, 720.0, 266.0, 92.0), at(8.0, 720.0, 266.0, 92.0), at(-120.0, 644.0, 240.0, 60.0), at(290.0, 732.0, 180.0, 68.0)]
    }
}

/// A question in the gap, quiet: the buttons under the cards are what glows.
pub(in crate::shell::games) fn question(ui: &egui::Ui, stage: &Stage, title: &str, sentence: &str) {
    let painter = ui.painter();
    let (y, sentence_y) = stage.pick((336.0, 376.0), (232.0, 256.0));
    let room = stage.len(stage.pick(560.0, 400.0));
    let mut style = Type::label(stage, stage.pick(28.0, 20.0));
    style.spacing = 0.12;
    let r = top::words(painter, stage.mid(0.0, y), Align2::CENTER_TOP, room, title, &style, kit::pal::cyan());
    top::named(ui, r, title);
    let r = top::paragraph(painter, stage.mid(0.0, sentence_y), Align2::CENTER_TOP, room, 2, sentence, &Type::body(stage, stage.pick(17.0, 13.0)), kit::pal::text());
    top::named(ui, r, sentence);
}

/// How it ended, glowing in the gap.
pub(in crate::shell::games) fn result_words(ui: &egui::Ui, stage: &Stage, title: &str, sentence: &str, color: Color32, shown: f32) {
    let room = stage.pick(620.0, 400.0);
    top::headline(ui, stage, 0.0, stage.pick(350.0, 232.0), room, title, sentence, color, shown);
}

/// The clock: a thin mint line with the seconds beside it, its top at `y`.
/// `said` is its name for a screen reader.
pub(in crate::shell::games) fn clock(ui: &egui::Ui, stage: &Stage, y: f32, part: f32, seconds: u64, said: &str) {
    let painter = ui.painter();
    let (wide, high) = stage.pick((380.0, 6.0), (260.0, 5.0));
    let track = stage.centred(0.0, y, wide, high);
    let round = track.height() / 2.0;
    painter.rect_filled(track, round, kit::look().line.gamma_multiply(0.5));
    let lit = Rect::from_min_size(track.min, vec2(track.width() * part.clamp(0.0, 1.0), track.height()));
    painter.rect_filled(lit, round, kit::pal::mint());
    let words = format!("{seconds} s");
    let at = pos2(track.right() + stage.len(16.0), track.center().y);
    let r = top::words(painter, at, Align2::LEFT_CENTER, stage.len(90.0), &words, &Type::number(stage, stage.pick(22.0, 16.0)), kit::pal::mint());
    top::named(ui, track.union(r), said);
}

/// Where the one coral button stands.
pub(in crate::shell::games) fn coral_place(stage: &Stage) -> Rect {
    stage.pick(stage.centred(0.0, 664.0, 320.0, 88.0), stage.centred(0.0, 442.0, 260.0, 72.0))
}

/// The one coral button. `cant`: why it can't be pressed.
pub(in crate::shell::games) fn coral(ui: &mut egui::Ui, stage: &Stage, name: &str, line: &str, cant: Option<&str>, moves: bool) -> bool {
    coral_at(ui, stage, coral_place(stage), name, line, cant, moves)
}

fn coral_at(ui: &mut egui::Ui, stage: &Stage, rect: Rect, name: &str, line: &str, cant: Option<&str>, moves: bool) -> bool {
    let mut action = Action::new(name, line, kit::pal::coral()).lit();
    if let Some(why) = cant {
        action = action.cant(why);
    }
    action_button(ui, stage, rect, &action, moves)
}

/// One of the three chips.
pub(in crate::shell::games) struct Chip {
    pub value: u32,
    /// What is written on it.
    pub face: String,
    pub name: String,
    pub fits: bool,
}

pub(in crate::shell::games) struct Chips {
    pub list: [Chip; 3],
    /// What Max puts on, and whether it would change anything.
    pub max: String,
    pub max_on: bool,
    pub undo: bool,
    pub clear: bool,
}

/// The betting screen between the walrus's line and the coral button.
pub(in crate::shell::games) struct Board<'a> {
    /// The friends' table: the clock goes under the title.
    pub several: bool,
    pub title: &'a str,
    pub amount: &'a str,
    pub line: &'a str,
    /// None once the bet is in.
    pub chips: Option<Chips>,
    /// Pairs, 21+3 and King's Bounty, where the table takes them.
    pub sides: Option<[Pill; 3]>,
}

/// One side bet's small button under the chips.
pub(in crate::shell::games) struct Pill {
    pub kind: SideKind,
    /// What is on it, in shells; empty: off.
    pub on: String,
    /// A press would change something.
    pub enabled: bool,
}

/// Where the betting screen's things stand, top to bottom: the amount at the
/// top, then the chips in the middle with the side bets under them, and the
/// button at the foot. The friends' numbers are for its lowered stage.
struct Rows {
    amount: f32,
    amount_size: f32,
    line: f32,
    title: f32,
    clock: f32,
    chips: f32,
    chip: f32,
    pills: f32,
    button: f32,
    button_h: f32,
}

fn rows(stage: &Stage, several: bool) -> Rows {
    let r = |[amount, amount_size, line, title, clock, chips, chip, pills, button, button_h]: [f32; 10]| Rows { amount, amount_size, line, title, clock, chips, chip, pills, button, button_h };
    r(match (stage.small, several) {
        (false, false) => [272.0, 92.0, 390.0, 496.0, 0.0, 548.0, 104.0, 688.0, 868.0, 88.0],
        (false, true) => [276.0, 76.0, 368.0, 452.0, 498.0, 532.0, 100.0, 668.0, 844.0, 84.0],
        (true, false) => [168.0, 54.0, 238.0, 300.0, 0.0, 332.0, 64.0, 416.0, 536.0, 66.0],
        (true, true) => [188.0, 42.0, 240.0, 286.0, 314.0, 332.0, 62.0, 410.0, 536.0, 64.0],
    })
}

/// Where the betting screen's button stands: at the foot, and never past the
/// page's.
pub(in crate::shell::games) fn low_place(ui: &egui::Ui, stage: &Stage, several: bool) -> Rect {
    let rows = rows(stage, several);
    // (What may be drawn on: a page that has grown past the window says more.)
    let foot = (ui.max_rect().bottom().min(ui.clip_rect().bottom()) - stage.frame.top()) / stage.u;
    let y = rows.button.min(foot - rows.button_h - 10.0);
    stage.centred(0.0, y, stage.pick(320.0, 260.0), rows.button_h)
}

/// The betting screen's one coral button.
pub(in crate::shell::games) fn low_coral(ui: &mut egui::Ui, stage: &Stage, several: bool, name: &str, line: &str, cant: Option<&str>, moves: bool) -> bool {
    let rect = low_place(ui, stage, several);
    coral_at(ui, stage, rect, name, line, cant, moves)
}

/// Where the clock runs while bets go down.
pub(in crate::shell::games) fn bet_clock_y(stage: &Stage) -> f32 {
    rows(stage, true).clock
}

/// Where the clock runs for someone who only looks on.
pub(in crate::shell::games) fn watch_clock_y(stage: &Stage) -> f32 {
    stage.pick(335.0, 216.0)
}

/// Your buddy left of the chips while bets go down: from the middle, its foot
/// and how high it is.
pub(in crate::shell::games) fn buddy_bet_place(stage: &Stage, several: bool) -> (f32, f32, f32) {
    let rows = rows(stage, several);
    let foot = rows.chips + rows.chip / 2.0 + stage.pick(79.0, 62.0);
    stage.pick((-420.0, foot, 136.0), (-296.0, foot, 96.0))
}

pub(in crate::shell::games) fn board(ui: &mut egui::Ui, stage: &Stage, board: &Board, moves: bool) -> Option<Press> {
    let at = rows(stage, board.several);
    let painter = ui.painter().clone();
    let r = top::words(&painter, stage.mid(0.0, at.amount), Align2::CENTER_TOP, stage.len(stage.pick(520.0, 340.0)), board.amount, &Type::number(stage, at.amount_size), kit::pal::warm_white());
    top::named(ui, r, &format!("Your bet {}", board.amount));
    let r = top::paragraph(&painter, stage.mid(0.0, at.line), Align2::CENTER_TOP, stage.len(stage.pick(540.0, 360.0)), 2, board.line, &Type::body(stage, stage.pick(17.0, 13.0)), kit::pal::muted());
    top::named(ui, r, board.line);
    let mut style = Type::label(stage, stage.pick(24.0, 17.0));
    style.spacing = 0.12;
    let r = top::words(&painter, stage.mid(0.0, at.title), Align2::CENTER_TOP, stage.len(560.0), board.title, &style, kit::pal::cyan());
    top::named(ui, r, board.title);

    let chips = board.chips.as_ref()?;
    let mut press = None;
    let (d, chips_y) = (at.chip, at.chips);
    let apart = stage.pick(122.0, 82.0);
    for (i, chip) in chips.list.iter().enumerate() {
        let c = stage.mid((i as f32 - 1.0) * apart, chips_y + d / 2.0);
        if top::chip_choice(ui, c, stage.len(d), chip_color(chip.value), &chip.face, &chip.name, chip.fits, moves) {
            press = Some(Press::Chip(chip.value));
        }
    }
    let cyan = kit::pal::cyan();
    let half = (d - 8.0) / 2.0;
    let [undo, clear, max] = if stage.small {
        [stage.mid_area(-204.0, chips_y, 68.0, 30.0), stage.mid_area(-204.0, chips_y + d - 30.0, 68.0, 30.0), stage.mid_area(136.0, chips_y, 72.0, d)]
    } else {
        [stage.mid_area(-290.0, chips_y + 2.0, 92.0, half), stage.mid_area(-290.0, chips_y + d - 2.0 - half, 92.0, half), stage.mid_area(198.0, chips_y + 2.0, 92.0, d - 4.0)]
    };
    for (rect, name, on, what) in [(undo, "Undo", chips.undo, Press::Undo), (clear, "Clear", chips.clear, Press::Clear)] {
        let action = Action::new(name, "", cyan).sizes(stage.pick(14.0, 12.0), 12.0);
        if ui.add_enabled_ui(on, |ui| action_button(ui, stage, rect, &action, moves)).inner {
            press = Some(what);
        }
    }
    let action = Action::new("Max", &chips.max, cyan).sizes(stage.pick(15.0, 13.0), stage.pick(16.0, 12.0));
    if ui.add_enabled_ui(chips.max_on, |ui| action_button(ui, stage, max, &action, moves)).inner {
        press = Some(Press::Max);
    }
    if let Some(sides) = &board.sides {
        let (wide, high, gap) = stage.pick((136.0, 42.0, 14.0), (104.0, 30.0, 10.0));
        for (i, side) in sides.iter().enumerate() {
            let rect = stage.centred((i as f32 - 1.0) * (wide + gap), at.pills, wide, high);
            if pill(ui, stage, rect, side) {
                press = Some(Press::Side(i));
            }
        }
    }
    press
}

/// The outline of a pill, for a dashed stroke.
fn pill_path(rect: Rect) -> Vec<Pos2> {
    let r = rect.height() / 2.0;
    let mut points = Vec::new();
    for (centre, from) in [(pos2(rect.right() - r, rect.center().y), -0.25), (pos2(rect.left() + r, rect.center().y), 0.25)] {
        points.extend((0..=12).map(|i| centre + egui::Vec2::angled((from + i as f32 / 24.0) * std::f32::consts::TAU) * r));
    }
    points.push(points[0]);
    points
}

/// A side bet: quiet, cyan round it when something is on it. Its odds are in
/// the hover and under Rules. True: pressed.
fn pill(ui: &mut egui::Ui, stage: &Stage, rect: Rect, side: &Pill) -> bool {
    let name = side.kind.name();
    let on = !side.on.is_empty();
    let enabled = side.enabled && ui.is_enabled();
    let response = ui.interact(rect, ui.scope_id().with(("side", name)), if enabled { Sense::click() } else { Sense::hover() });
    let said = if on { format!("{name} side bet, {}", side.on) } else { format!("{name} side bet, off") };
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, &said));
    let lit = enabled && response.hovered();
    let painter = ui.painter();
    if on {
        painter.rect_stroke(rect, rect.height() / 2.0, Stroke::new(1.5, kit::pal::cyan().gamma_multiply(if lit { 1.0 } else { 0.7 })), egui::StrokeKind::Inside);
    } else {
        let color = if lit { kit::pal::cyan() } else { kit::look().line };
        painter.extend(egui::Shape::dashed_line(&pill_path(rect.shrink(0.5)), Stroke::new(1.0, color), 4.0, 3.0));
    }
    if response.has_focus() {
        painter.rect_stroke(rect.expand(3.0), rect.height() / 2.0 + 3.0, Stroke::new(1.5, kit::look().accent_hover), egui::StrokeKind::Outside);
    }
    let ink = |c: Color32| if enabled || on { c } else { c.gamma_multiply(0.45) };
    let amount = if on { side.on.as_str() } else { "+" };
    let label = if on { kit::pal::cyan() } else if lit { kit::pal::text() } else { kit::pal::muted() };
    // One line, made smaller until it goes in.
    let mut k = 1.0;
    let galley = loop {
        let mut job = egui::text::LayoutJob::default();
        let part = |font: egui::FontId, color: Color32, spacing: f32| egui::TextFormat { extra_letter_spacing: font.size * spacing, font_id: font, color, valign: egui::Align::Center, ..Default::default() };
        job.append(&name.to_uppercase(), 0.0, part(kit::mono(stage.label(stage.pick(13.0, 10.0)) * k), ink(label), 0.08));
        job.append(amount, stage.len(9.0) * k, part(kit::mono(stage.font(stage.pick(16.0, 12.0)) * k), ink(if on { kit::pal::warm_white() } else { label }), 0.0));
        let galley = painter.layout_job(job);
        if galley.size().x <= rect.width() - stage.len(12.0) || k < 0.6 {
            break galley;
        }
        k *= 0.92;
    };
    painter.galley(rect.center() - galley.size() / 2.0, galley, kit::pal::text());
    let pays: Vec<String> = side.kind.table().iter().map(|(what, times)| format!("{what}: {times} to 1")).collect();
    let how = match side.kind {
        SideKind::Pairs => "Your first two cards are a pair.",
        SideKind::Poker => "Your two cards and the Walrus's open one, as a poker hand.",
        SideKind::Bounty => "Your first two cards make 20.",
    };
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    response.on_hover_text(format!("{name} side bet\n{how}\n\n{}\n\nA click raises it, then takes it off.", pays.join("\n"))).clicked() && enabled
}

/// A side bet that came in, under your total.
pub(in crate::shell::games) fn side_badge(ui: &egui::Ui, stage: &Stage, words: &str) {
    let painter = ui.painter();
    // Two short lines, clear of your buddy.
    let words = words.replace(" · ", "\n").to_uppercase();
    // Centred under your total.
    let (middle, y) = stage.pick((-206.0, 604.0), (-140.0, 402.0));
    let room = stage.len(stage.pick(170.0, 112.0));
    let r = top::paragraph(painter, stage.mid(middle, y), Align2::CENTER_TOP, room, 2, &words, &Type::strong(stage, stage.pick(14.0, 10.0)), kit::pal::mint());
    painter.rect_stroke(r.expand2(vec2(stage.len(8.0), stage.len(3.0))), stage.len(10.0), Stroke::new(1.2, kit::pal::mint().gamma_multiply(0.8)), egui::StrokeKind::Outside);
    top::named(ui, r, &words.replace('\n', " · "));
}

#[allow(dead_code)]
/// The treats that can be bet instead, small, at the right. Returns the one
/// pressed.
pub(in crate::shell::games) fn treats(ui: &mut egui::Ui, stage: &Stage, chosen: Option<Treat>, have: [u32; 2], moves: bool) -> Option<Treat> {
    let x = stage.pick(386.0, 270.0);
    let top_y = rows(stage, false).amount + stage.pick(18.0, 6.0);
    let painter = ui.painter().clone();
    let label = Type::label(stage, stage.pick(13.0, 10.0));
    top::words(&painter, stage.mid(x, top_y), Align2::CENTER_TOP, stage.len(stage.pick(190.0, 150.0)), "Or bet a treat", &label, kit::pal::muted());
    let mut pressed = None;
    for (i, treat) in [Treat::Sardine, Treat::Salmon].into_iter().enumerate() {
        let (apart, w, down, h, picture) = stage.pick((88.0, 80.0, 26.0, 72.0, 44.0), (70.0, 66.0, 20.0, 52.0, 30.0));
        let y = top_y + down;
        let rect = stage.centred(x + apart * (i as f32 - 0.5), y, w, h);
        let name = treat.label();
        let (have, on) = (have[i], chosen == Some(treat));
        let enabled = have > 0 && ui.is_enabled();
        let response = ui.interact(rect, ui.scope_id().with(("treat", name)), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
        let rect = if moves { rect.translate(vec2(0.0, kit::bounce(ui, &response))) } else { rect };
        let icon = Rect::from_center_size(pos2(rect.center().x, rect.top() + stage.len(picture) / 2.0), Vec2::splat(stage.len(picture)));
        let painter = ui.painter();
        igloo_art::paint_food(painter, icon, food(treat), have > 0);
        let color = if on { kit::pal::cyan() } else if response.hovered() && enabled { kit::pal::text() } else { kit::pal::muted() };
        let words = format!("{name} {have}");
        let at = pos2(rect.center().x, icon.bottom() + stage.len(4.0));
        let r = top::words(painter, at, Align2::CENTER_TOP, rect.width(), &words, &Type::body(stage, stage.pick(15.0, 11.0)), color);
        // The one that is bet: underlined, like the way to play above.
        if on {
            painter.hline(r.x_range(), r.bottom() + 2.0, Stroke::new(2.0, color));
        }
        if response.has_focus() {
            painter.rect_stroke(rect.expand(3.0), kit::radius::BUTTON, Stroke::new(1.5, kit::look().accent_hover), egui::StrokeKind::Outside);
        }
        let hint = if have > 0 { format!("Bet one {}", name.to_lowercase()) } else { format!("No {} in the Pantry", name.to_lowercase()) };
        let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
        if response.on_hover_text(hint).clicked() && enabled {
            pressed = Some(treat);
        }
    }
    pressed
}

/// Split hands side by side, in units from the middle.
pub(in crate::shell::games) struct Split {
    pub left: f32,
    pub wide: f32,
    pub gap: f32,
    pub card_w: f32,
    pub label_y: f32,
    pub cards_y: f32,
    pub total_y: f32,
}

/// Where `n` hands go: between the buddy and the bet, or, on a small stage
/// with three or four, across it all.
pub(in crate::shell::games) fn split_places(stage: &Stage, n: usize) -> Split {
    let (from, to) = match (stage.small, n > 2) {
        (false, _) => (-320.0, 310.0),
        (true, false) => (-214.0, 184.0),
        (true, true) => (-334.0, 334.0),
    };
    let gap = stage.pick(20.0, 8.0);
    let wide = ((to - from - gap * (n - 1) as f32) / n as f32).min(stage.pick(260.0, 180.0));
    let left = (from + to - (wide * n as f32 + gap * (n - 1) as f32)) / 2.0;
    let card_w = match (stage.small, n > 2) {
        (false, false) => 84.0,
        (false, true) => 64.0,
        (true, false) => 54.0,
        (true, true) => 44.0,
    };
    let (label_y, cards_y) = stage.pick((438.0, 462.0), (290.0, 308.0));
    Split { left, wide, gap, card_w, label_y, cards_y, total_y: cards_y + card_w * top::CARD_TALL + stage.pick(6.0, 3.0) }
}

/// Where the clock runs while a hand is played, in the gap over your cards.
/// With split hands it runs higher, clear of the words over them.
pub(in crate::shell::games) fn hand_clock_y(stage: &Stage, split: bool) -> f32 {
    match split {
        true => stage.pick(406.0, 270.0),
        false => stage.pick(430.0, 284.0),
    }
}

/// Words where the buttons are.
pub(in crate::shell::games) fn waiting(ui: &egui::Ui, stage: &Stage, words: &str) {
    let r = top::paragraph(ui.painter(), stage.mid(0.0, stage.pick(752.0, 484.0)), Align2::CENTER_TOP, stage.len(stage.pick(900.0, 640.0)), 2, words, &Type::body(stage, stage.pick(20.0, 15.0)), kit::pal::text());
    top::named(ui, r, words);
}
