//! The buddy's card: its name, the live buddy in its aura, its moves, its
//! level, and what has been changed but not sent, with the one button that
//! sends it.

use banada_core::buddy::{Stage, Standing, NAME_CHARS};
use banada_ui::{
    badge,
    buddy::{paint_stage, Dressed},
    buddy3d,
    fit::{pool, soft},
    mono_bold, script,
    sprite::{Play, Pose},
    text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::{
    draft::Draft,
    style::{self, faint, Btn, K, Written},
    Act, Shown,
};

const NAME_INK: Color32 = Color32::from_rgb(0xff, 0xf3, 0xea);
const NAME_GLOW: Color32 = Color32::from_rgb(0xff, 0x6a, 0x50);

/// What the card keeps between frames.
#[derive(Default)]
pub struct CardState {
    /// The move asked of the big buddy, and when it began.
    pub play: Option<(Play, f64)>,
    /// "Hold to see before" is held down.
    pub before: bool,
}

/// Under the card's level: what differs between friends and the pretend one.
pub enum Foot<'a> {
    /// The changes not sent, and the button that sends them.
    Changes,
    /// The pretend friend: a line about them, and the button that opens them.
    Pretend { line: &'a str, color: Color32, button: &'a str, ready: bool },
    /// Nothing is shared: only what was picked on the other side.
    NotShared,
}

pub fn colour_of(draft: &Draft) -> Color32 {
    draft.look.as_ref().map_or(style::CY, |l| banada_ui::buddy::glow_color(l.glow))
}

/// The outlined card itself, in the buddy's glow.
fn outline(painter: &egui::Painter, k: K, rect: Rect, small: bool, color: Color32) {
    let radius = k.l(if small { 22.0 } else { 28.0 });
    pool(painter, pos2(rect.center().x, rect.top() + rect.height() * 0.4), vec2(rect.width() * 0.5, rect.height() * 0.28), faint(color, 0.15));
    soft(painter, rect, radius, faint(color, 0.3), k.l(34.0), false);
    soft(painter, rect, radius, faint(color, 0.8), k.l(11.0), false);
    soft(painter, rect, radius, faint(color, 0.16), k.l(36.0), true);
    painter.rect_stroke(rect, radius, Stroke::new(k.l(2.5).max(1.0), color), StrokeKind::Inside);
    let (inset, inner) = if small { (6.0, 16.0) } else { (8.0, 21.0) };
    painter.rect_stroke(rect.shrink(k.l(inset)), k.l(inner), Stroke::new(1.0, faint(color, 0.33)), StrokeKind::Inside);
}

#[allow(clippy::too_many_arguments)]
pub fn draw(ui: &mut egui::Ui, s: &Shown, rect: Rect, draft: &mut Draft, state: &mut CardState, foot: Foot<'_>, standing_known: bool, acts: &mut Vec<Act>) {
    let k = s.k;
    let color = colour_of(draft);
    outline(ui.painter(), k, rect, s.small, color);
    let short = s.small && ui.ctx().content_rect().height() <= 760.0;
    let pad = if s.small { k.v(17.0, 14.0) } else { k.v(26.0, 24.0) };
    let inner = Rect::from_min_max(rect.min + pad, rect.max - vec2(pad.x, k.l(if s.small { 16.0 } else { 24.0 })));

    // From the top: its name and badge.
    let top_high = k.l(match () {
        _ if short => 36.0,
        _ if s.small => 50.0,
        _ => 86.0,
    });
    let badge_side = k.l(if s.small { 50.0 } else { 84.0 });
    let badge_at = Rect::from_min_size(pos2(inner.right() - badge_side, inner.top()), vec2(badge_side, badge_side));
    let known = draft.look.is_some() && (standing_known || s.everything());

    // From the foot up.
    let foot_high = k.l(match () {
        _ if matches!(foot, Foot::Pretend { .. }) => 104.0,
        _ if short => 132.0,
        _ if s.small => 154.0,
        _ => 194.0,
    });
    let foot_at = Rect::from_min_max(pos2(inner.left(), inner.bottom() - foot_high), inner.max);
    let mut low = foot_at.top() - k.l(if s.small { 9.0 } else { 17.0 });

    let level_high = k.l(match () {
        _ if short => 40.0,
        _ if s.small => 44.0,
        _ => 63.0,
    });
    let level_at = Rect::from_min_max(pos2(inner.left(), low - level_high), pos2(inner.right(), low));
    low = level_at.top();

    let moves_high = k.l(if s.small { 27.0 } else { 36.0 });
    let moves_at = Rect::from_min_max(pos2(inner.left(), low - moves_high), pos2(inner.right(), low));
    low = moves_at.top();
    let says_high = k.l(if s.small { 0.0 } else { 42.0 });
    let says_at = Rect::from_min_max(pos2(inner.left(), low - says_high), pos2(inner.right(), low));
    low = says_at.top() - if s.small { k.l(8.0) } else { 0.0 };

    let stage = Rect::from_min_max(pos2(rect.left() + k.l(3.0), inner.top() + top_high), pos2(rect.right() - k.l(3.0), low));

    // The buddy first, so the name and the badge stand over its aura.
    let shown = if state.before { draft.base.look.as_ref() } else { draft.look.as_ref() };
    if let Some(look) = shown {
        let d = look.dressed(draft.base.natural);
        big_buddy(ui, stage, &d, state);
    } else {
        let note = "Usage is off in their Settings: their buddy isn\u{2019}t shared.";
        k.say(ui, pos2(inner.left(), stage.center().y), inner.width(), 16.5, style::MUT, note);
    }

    name(ui, s, Rect::from_min_max(inner.min, pos2(badge_at.left() - k.l(10.0), inner.top() + top_high)), draft);
    let Some(look) = draft.look.clone() else {
        if let Foot::NotShared = foot {
            changes(ui, s, foot_at, draft, state, acts);
        }
        return;
    };
    let rank = look.rank;
    if known {
        let master = rank.is_master();
        badge::paint(ui.painter(), badge_at, badge::beast(rank.prestige), badge::tier(rank.top_level(), master), None);
    }

    let dressed = look.dressed(draft.base.natural);
    if says_high > 0.0 {
        let age = match dressed.stage {
            // The alien's ages go by its own name, not the animal under it.
            _ if look.alien && look.starborn() => "starborn alien".to_owned(),
            Stage::Hatchling if look.alien => "little alien".to_owned(),
            Stage::Fledgling if look.alien => "young alien".to_owned(),
            Stage::Grown if look.alien => "grown alien".to_owned(),
            Stage::Elder if look.alien => "elder alien".to_owned(),
            _ => dressed.age_name().to_lowercase(),
        };
        let words = if s.pretend { format!("A pretend {age}.") } else { format!("{}\u{2019}s {age}. {} by nature.", s.who, look.temper.label()) };
        k.line(ui.painter(), pos2(says_at.center().x, says_at.top() + k.l(17.0)), Align::Center, banada_ui::text_medium, 16.5, 0.0, style::TX, says_at.width(), &words);
    }
    moves(ui, s, moves_at, state);
    if known {
        level(ui, s, level_at, &look, color);
    }

    style::rule(ui.painter(), foot_at.x_range(), foot_at.top());
    match foot {
        Foot::Changes | Foot::NotShared => changes(ui, s, foot_at, draft, state, acts),
        Foot::Pretend { line, color, button, ready } => {
            let top = pos2(foot_at.left(), foot_at.top() + k.l(if s.small { 8.0 } else { 15.0 }));
            let galley = ui.painter().layout(line.to_owned(), k.font(banada_ui::text_medium, 15.0), color, foot_at.width());
            ui.painter().galley(top, galley, color);
            let high = k.l(if s.small { 42.0 } else { 52.0 });
            let at = Rect::from_min_max(pos2(foot_at.left(), foot_at.bottom() - high), foot_at.max);
            let look = if ready { Btn::Lit } else { Btn::Off };
            if style::button(ui, k, at, look, send_written(s.small), button, button).clicked() {
                acts.push(Act::OpenPretend);
            }
        }
    }
}

fn send_written(small: bool) -> Written {
    Written { size: if small { 13.0 } else { 16.0 }, pad: 10.0, spacing: if small { 0.04 } else { 0.1 }, radius: 12.0 }
}

/// Its name in the neon script, to click and rename.
fn name(ui: &mut egui::Ui, s: &Shown, at: Rect, draft: &mut Draft) {
    let k = s.k;
    let units = if s.small { 42.0 } else { 66.0 };
    let editable = draft.look.is_some();
    let shown = draft.look.as_ref().map_or_else(|| s.who.to_owned(), |l| l.name.clone());
    let mut size = k.size(units);
    let wide = |size: f32| ui.painter().layout_no_wrap(shown.clone(), script(size), NAME_INK).size().x;
    let room = at.width() - k.l(8.0);
    if wide(size) > room {
        size = (size * room / wide(size)).floor().max(banada_ui::fit::LEAST_TEXT);
    }
    let font = script(size);
    let galley = ui.painter().layout_no_wrap(shown.clone(), font.clone(), NAME_INK);
    let high = galley.size().y;
    let y = at.top() + k.l(if s.small { 24.0 } else { 40.0 });
    let text_at = pos2(at.left(), y - high / 2.0);
    let id = ui.scope_id().with(("buddy-name", s.key));
    banada_ui::paint::glow_galley(ui.painter(), text_at, &galley, NAME_GLOW);
    // The field would cut off the letters' swings, so it only holds the cursor.
    ui.painter().galley(text_at, galley.clone(), NAME_INK);
    if !editable {
        return;
    }
    let Some(look) = &mut draft.look else { return };
    let field = Rect::from_min_size(text_at, vec2(room.max(galley.size().x + k.l(4.0)), high));
    let edit = egui::TextEdit::singleline(&mut look.name)
        .id(id)
        .font(font)
        .text_color(eframe::egui::Color32::TRANSPARENT)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .char_limit(NAME_CHARS)
        .desired_width(field.width());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field));
    let response = child.add(edit);
    style::name(ui, &response, "Its name, click to change");
    if response.has_focus() || response.hovered() {
        let line = if response.has_focus() { style::CO } else { faint(style::CO, 0.33) };
        ui.painter().hline(at.x_range(), at.top() + k.l(if s.small { 46.0 } else { 80.0 }), Stroke::new(1.5, line));
    }
    // Left empty: its name stays.
    if response.lost_focus() && look.name.trim().is_empty() {
        look.name = draft.base.look.as_ref().map(|l| l.name.clone()).unwrap_or_default();
    }
}

fn big_buddy(ui: &mut egui::Ui, stage: Rect, d: &Dressed, state: &mut CardState) {
    if !stage.is_positive() {
        return;
    }
    let response = ui.interact(stage, ui.scope_id().with("say-hello"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Say hello"));
    let time = ui.input(|i| i.time);
    if response.clicked() {
        state.play = Some((Play::Wave, time));
    }
    // A hello, a hop and a trick end by themselves; walking and sleep last.
    if state.play.is_some_and(|(p, at)| matches!(p, Play::Wave | Play::Happy | Play::Special) && time - at > buddy3d::length(d, p)) {
        state.play = None;
    }
    let moving = style::moving(ui.ctx());
    let rel = d.relative_size();
    let base = (stage.width() / 1.62).min(stage.height() / 1.42);
    // Big ones are drawn a little smaller, small ones a little larger.
    let size = base / if rel > 1.12 { rel } else { (1.12 * rel).sqrt() };
    let foot = pos2(stage.center().x, stage.top() + stage.height() * 0.95);
    let pose = Pose { play: state.play.map(|(p, at)| (p, time - at)), ..Pose::default() };
    paint_stage(ui.painter(), d, foot, size, pose, moving.then_some(time));
    response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Click it");
}

const MOVES: [(&str, Option<Play>); 6] = [
    ("Idle", None),
    ("Wave", Some(Play::Wave)),
    ("Happy", Some(Play::Happy)),
    ("Walk", Some(Play::Walk)),
    ("Sleep", Some(Play::Sleep)),
    ("Its trick", Some(Play::Special)),
];

fn moves(ui: &mut egui::Ui, s: &Shown, at: Rect, state: &mut CardState) {
    let k = s.k;
    let how = if s.small {
        Written { size: 10.5, pad: 4.0, spacing: 0.0, radius: 7.0 }
    } else {
        Written { size: 12.5, pad: 10.0, spacing: 0.03, radius: 10.0 }
    };
    let mut widths: Vec<f32> = MOVES.iter().map(|(w, _)| style::button_width(ui.painter(), k, how, w)).collect();
    let gap = k.l(if s.small { 4.0 } else { 6.0 });
    let spare = at.width() - gap * 5.0 - widths.iter().sum::<f32>();
    // Small: they fill the row. Too wide: all give way alike.
    if s.small || spare < 0.0 {
        for w in &mut widths {
            *w += spare / 6.0;
        }
    }
    let all: f32 = widths.iter().sum::<f32>() + gap * 5.0;
    let mut x = at.center().x - all / 2.0;
    let time = ui.input(|i| i.time);
    for ((words, play), wide) in MOVES.into_iter().zip(widths) {
        let rect = Rect::from_min_size(pos2(x, at.top()), vec2(wide, at.height()));
        x += wide + gap;
        if style::button(ui, k, rect, Btn::Quiet, how, words, words).clicked() {
            state.play = play.map(|p| (p, time));
        }
    }
}

fn level(ui: &mut egui::Ui, s: &Shown, at: Rect, look: &super::draft::Look, color: Color32) {
    let k = s.k;
    let rank = look.rank;
    let painter = ui.painter();
    let y = at.top() + k.l(if s.small { 20.0 } else { 32.0 });
    let level = match () {
        _ if rank.is_master() && rank.master > 0 => format!("Master {}", rank.master),
        _ if rank.is_master() => "Master".to_owned(),
        _ => format!("Level {}", rank.level),
    };
    let taken = k.line(painter, pos2(at.left(), y), Align::Min, text_strong, if s.small { 17.0 } else { 21.0 }, 0.0, style::TX, 0.0, &level).width();
    let small = if s.small { 13.0 } else { 15.0 };
    if rank.envelope.is_some() {
        let black = Align2::RIGHT_CENTER.anchor_size(pos2(at.right(), y), k.v(90.0, 16.0));
        painter.rect_filled(black, k.l(2.0), Color32::BLACK);
        painter.rect_stroke(black, k.l(2.0), Stroke::new(1.0, style::EDGE), StrokeKind::Inside);
        let unit = rank.envelope.map_or("", |e| e.unit(look.branch()));
        ui.interact(black, ui.scope_id().with("classified"), Sense::hover()).on_hover_text(unit);
    } else {
        let mut words = look.rank_name().to_owned();
        if rank.prestige >= banada_core::ranks::TITLE_FROM {
            words.push_str(&format!(" \u{b7} {}", look.branch().title()));
        }
        k.line(painter, pos2(at.right(), y), Align::Max, banada_ui::text_medium, small, 0.0, style::MUT, at.width() - taken - k.l(12.0), &words);
    }
    // The fifty steps.
    let painter = ui.painter();
    let high = k.l(if s.small { 7.0 } else { 10.0 });
    let pips = Rect::from_min_size(pos2(at.left(), at.bottom() - high), vec2(at.width(), high));
    let gap = k.l(2.8);
    let wide = (pips.width() - gap * 49.0) / 50.0;
    let full = rank.top_level();
    for i in 0..Standing::TOP {
        let pip = Rect::from_min_size(pos2(pips.left() + i as f32 * (wide + gap), pips.top()), vec2(wide, high));
        if i < full {
            soft(painter, pip, k.l(2.0), faint(color, 0.6), k.l(6.0), false);
        }
        painter.rect_filled(pip, k.l(2.0), if i < full { color } else { style::EMPTY });
    }
}

/// What has been changed, each to be undone, and the button that sends it.
fn changes(ui: &mut egui::Ui, s: &Shown, at: Rect, draft: &mut Draft, state: &mut CardState, acts: &mut Vec<Act>) {
    let k = s.k;
    let list = draft.changes();
    let top = at.top() + k.l(if s.small { 8.0 } else { 15.0 });
    let head = Rect::from_min_size(pos2(at.left(), top), vec2(at.width(), k.l(if list.is_empty() { 18.0 } else if s.small { 26.0 } else { 30.0 })));
    let words = match list.len() {
        0 => "Nothing changed".to_owned(),
        1 => "1 change, not sent".to_owned(),
        n => format!("{n} changes, not sent"),
    };
    let ink = if list.is_empty() { style::MUT } else { style::AM };
    let units = if s.small { 10.5 } else { 12.5 };
    k.line(ui.painter(), pos2(head.left(), head.center().y), Align::Min, mono_bold, units, if s.small { 0.06 } else { 0.15 }, ink, 0.0, &words.to_uppercase());
    let mut held = false;
    if !list.is_empty() && draft.look.is_some() {
        let how = if s.small {
            Written { size: 10.0, pad: 7.0, spacing: 0.02, radius: 10.0 }
        } else {
            style::SMALL_BUTTON
        };
        let wide = style::button_width(ui.painter(), k, how, "Hold to see before");
        let rect = Rect::from_min_max(pos2(head.right() - wide, head.top()), head.max);
        held = style::button(ui, k, rect, Btn::Quiet, how, "Hold to see before", "Hold to see before").is_pointer_button_down_on();
    }
    if held != state.before {
        state.before = held;
        ui.ctx().request_repaint();
    }

    let go_high = k.l(if s.small { 42.0 } else { 52.0 });
    let go = Rect::from_min_max(pos2(at.left(), at.bottom() - go_high), at.max);
    // Only the owner's own buddy wears things for show.
    let shows = draft.base.own && !s.pretend && draft.look.as_ref().is_some_and(|l| l.alien || l.look > 0 || l.rank != draft.base.real);
    let mut chips_low = go.top() - k.l(if s.small { 6.0 } else { 13.0 });
    if shows {
        let line = "Your friends will see this on you while you wear it.";
        let y = chips_low - k.l(8.0);
        k.line(ui.painter(), pos2(at.left(), y), Align::Min, banada_ui::text_medium, if s.small { 12.0 } else { 14.0 }, 0.0, style::VI, at.width(), line);
        chips_low = y - k.l(12.0);
    }
    let area = Rect::from_min_max(pos2(at.left(), head.bottom() + k.l(if s.small { 6.0 } else { 9.0 })), pos2(at.right(), chips_low.max(head.bottom() + k.l(30.0))));
    if list.is_empty() {
        let words = "Click anything to try it on. Nobody sees it until you send it.";
        k.say(ui, area.min, area.width(), if s.small { 13.0 } else { 15.0 }, style::MUT, words);
    } else {
        chips(ui, s, area, draft, list);
    }

    let gift = draft.gift();
    let ready = !draft.changes().is_empty() && gift.is_some();
    let undo_how = if s.small { Written { size: 11.0, pad: 9.0, spacing: 0.02, radius: 10.0 } } else { style::SMALL_BUTTON };
    let undo_wide = if draft.changes().is_empty() { 0.0 } else { style::button_width(ui.painter(), k, undo_how, "Undo all") + k.l(10.0) };
    let send = Rect::from_min_max(go.min, pos2(go.right() - undo_wide, go.bottom()));
    let words = if s.own { "Put it on".to_owned() } else { format!("Send to {}", s.who) };
    let look = if ready { Btn::Lit } else { Btn::Off };
    if style::button(ui, k, send, look, send_written(s.small), &words, &words).clicked() {
        acts.push(Act::Send(s.key.to_owned()));
    }
    if undo_wide > 0.0 {
        let rect = Rect::from_min_max(pos2(send.right() + k.l(10.0), go.top()), go.max);
        if style::button(ui, k, rect, Btn::Quiet, undo_how, "Undo all", "Undo all").clicked() {
            draft.clear();
        }
    }
}

/// The changes as chips: a click undoes one.
fn chips(ui: &mut egui::Ui, s: &Shown, area: Rect, draft: &mut Draft, list: Vec<(super::draft::Part, String)>) {
    let k = s.k;
    let font = k.font(banada_ui::text_medium, if s.small { 12.5 } else { 13.5 });
    let high = k.l(if s.small { 27.0 } else { 30.0 });
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    let mut undo = None;
    egui::ScrollArea::vertical().id_salt("chips").max_height(area.height()).show(&mut child, |ui| {
        let cross = ui.painter().layout_no_wrap("\u{d7}".to_owned(), font.clone(), faint(style::AM, 0.7));
        let room = ui.available_width();
        let mut placed = Vec::new();
        let (mut x, mut y) = (0.0, 0.0);
        for (part, words) in &list {
            let galley = ui.painter().layout_no_wrap(words.clone(), font.clone(), style::AM);
            let wide = (galley.size().x + cross.size().x + k.l(25.0)).min(room);
            if x > 0.0 && x + wide > room {
                (x, y) = (0.0, y + high + k.l(7.0));
            }
            placed.push((*part, words, galley, x, y, wide));
            x += wide + k.l(7.0);
        }
        let (all, _) = ui.allocate_exact_size(vec2(room, y + high), Sense::hover());
        for (part, words, galley, x, y, wide) in placed {
            let rect = Rect::from_min_size(all.min + vec2(x, y), vec2(wide, high));
            let name = format!("Undo {words}");
            let response = ui.interact(rect, ui.scope_id().with(("chip", &name)), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            if response.hovered() || response.has_focus() {
                painter.rect_filled(rect, k.l(8.0), faint(style::AM, 0.12));
            }
            painter.rect_stroke(rect, k.l(8.0), Stroke::new(1.0, style::AM), StrokeKind::Inside);
            let at = pos2(rect.left() + k.l(9.0), rect.center().y - galley.size().y / 2.0);
            let after = at.x + galley.size().x + k.l(7.0);
            painter.galley(at, galley, style::AM);
            painter.galley(pos2(after, at.y), cross.clone(), style::AM);
            if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Undo this").clicked() {
                undo = Some(part);
            }
        }
    });
    if let Some(part) = undo {
        draft.undo(part);
    }
}
