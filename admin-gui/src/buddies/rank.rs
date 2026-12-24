//! The Rank tab (the owner's own buddy and the pretend friend): prestige,
//! level, branch and the classified envelopes. On the owner's it is only for
//! show: the real level stays underneath.

use banada_core::{
    buddy::Standing,
    ranks::{Branch, Envelope, STARTS},
};
use banada_ui::badge;
use eframe::egui::{self, pos2, vec2, Align, Rect, Sense, Stroke, StrokeKind};

use super::{
    art,
    draft::Draft,
    style::{self, Btn, Tile, Tone, K},
    Shown,
};

const BEASTS: [&str; 11] =
    ["Ice block", "Yeti", "Mothman", "Minotaur", "Griffin", "Cerberus", "Kraken", "Megalodon", "Frost dragon", "Fenrir", "Mr. Walrus"];

pub fn draw(ui: &mut egui::Ui, s: &Shown, draft: &mut Draft) {
    let k = s.k;
    let Some(look) = draft.look.clone() else { return };
    let r = look.rank;
    let branch = look.branch();
    let master = r.is_master();

    style::head(ui, k, "Prestige", BEASTS[(r.prestige as usize).min(10)]);
    let names: Vec<String> = (0..=Standing::PRESTIGES).map(|i| if i == 10 { "Master".into() } else { i.to_string() }).collect();
    let tiles: Vec<Tile> = names
        .iter()
        .enumerate()
        .map(|(i, name)| Tile { name, under: "", label: format!("Prestige {name}"), on: r.prestige as usize == i, tone: Tone::Mine, picture: 64.0 })
        .collect();
    let picked = style::tiles(ui, k, 64.0, true, &tiles, |i, painter, rect, _| {
        let side = rect.width().min(rect.height());
        let level = if master && i == 10 { Standing::TOP } else { r.level };
        let square = Rect::from_center_size(rect.center(), vec2(side, side));
        badge::paint(painter, square, badge::beast(i as u32), badge::tier(level, i == 10), None);
    });
    if let Some(i) = picked {
        draft.prestige(i as u32);
    }
    style::after(ui, k);

    let next = branch.next(r.top_level()).filter(|_| !master);
    let side = match () {
        _ if master => "A Master is always at the top rank".to_owned(),
        _ => next.map_or_else(|| "The top rank".to_owned(), |(name, at)| format!("{name} at {at}")),
    };
    style::head(ui, k, "Level", &side);
    if master {
        master_row(ui, k, draft, r.master);
    } else {
        level_row(ui, k, draft, r.level);
    }
    style::after(ui, k);

    style::head(ui, k, "Branch", "");
    let own = look.own_branch();
    let whose = if look.alien { "The alien\u{2019}s own" } else { "Its animal\u{2019}s own" };
    let tiles: Vec<Tile> = Branch::ALL
        .iter()
        .map(|&b| Tile { name: b.label(), under: if b == own { whose } else { "" }, label: b.label().into(), on: b == branch, tone: Tone::Mine, picture: 0.0 })
        .collect();
    if let Some(i) = style::tiles(ui, k, 140.0, true, &tiles, |_, _, _, _| ()) {
        draft.branch(Branch::ALL[i]);
    }
    style::after(ui, k);

    style::head(ui, k, "Classified", if master { "" } else { "Picking an envelope makes it a Master" });
    let choices = [None, Some(Envelope::Maple), Some(Envelope::Eagle)];
    let tiles: Vec<Tile> = choices
        .iter()
        .map(|&e| {
            let (name, under) = match e {
                None => ("Not classified", ""),
                Some(e @ Envelope::Maple) => (e.unit(branch), "The maple leaf"),
                Some(e @ Envelope::Eagle) => (e.unit(branch), "The eagle"),
            };
            Tile { name, under, label: name.into(), on: r.envelope == e, tone: Tone::Mine, picture: 70.0 }
        })
        .collect();
    let picked = style::tiles(ui, k, 160.0, true, &tiles, |i, painter, rect, _| match choices[i] {
        None => art::no_envelope(painter, rect),
        Some(e) => art::envelope(painter, rect, e == Envelope::Eagle),
    });
    if let Some(i) = picked {
        draft.envelope(choices[i]);
    }
    style::after(ui, k);

    // Why, and the way back.
    let note = if s.pretend { "Only in the pretend friend\u{2019}s Banada." } else { "Only for show. Your real level stays as it is underneath, and what you earn still counts." };
    let back = if s.pretend { "Back to the start" } else { "Back to your real rank" };
    let changed = draft.look.as_ref().is_some_and(|l| l.rank != draft.base.real);
    let how = style::SMALL_BUTTON;
    let button = style::button_width(ui.painter(), k, how, back);
    let top = ui.cursor().min;
    let room = ui.available_width();
    let beside = changed && room - button - k.l(20.0) >= k.l(300.0);
    let width = if beside { room - button - k.l(20.0) } else { room };
    let mut high = k.say(ui, top, width, 15.0, style::MUT, note);
    if changed {
        let at = if beside { pos2(top.x + room - button, top.y) } else { pos2(top.x, top.y + high + k.l(10.0)) };
        if style::button(ui, k, Rect::from_min_size(at, vec2(button, k.l(36.0))), Btn::Quiet, how, back, back).clicked() {
            draft.back_to_real_rank();
        }
        high = if beside { high.max(k.l(36.0)) } else { high + k.l(46.0) };
    }
    ui.allocate_rect(Rect::from_min_size(top, vec2(room, high)), Sense::hover());
}

/// Fifty pips to drag along, the ones a rank starts at marked.
fn level_row(ui: &mut egui::Ui, k: K, draft: &mut Draft, level: u32) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), k.l(40.0)), Sense::hover());
    let pips = Rect::from_min_max(row.min, pos2(row.right() - k.l(66.0), row.bottom()));
    let response = ui.interact(pips, ui.scope_id().with("level"), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::slider(true, f64::from(level), "Level"));
    let painter = ui.painter();
    let gap = k.l(3.5);
    let wide = (pips.width() - gap * 49.0) / 50.0;
    for i in 0..Standing::TOP {
        let x = pips.left() + i as f32 * (wide + gap);
        let pip = Rect::from_min_size(pos2(x, pips.top()), vec2(wide, pips.height()));
        let filled = i < level;
        painter.rect_filled(pip, k.l(3.5), if filled { style::VI } else { style::EMPTY });
        if STARTS.contains(&(i + 1)) {
            let foot = Rect::from_min_max(pos2(pip.left(), pip.bottom() - k.l(6.0)), pip.max);
            painter.rect_filled(foot, k.l(2.0), style::faint(egui::Color32::WHITE, 0.33));
        }
    }
    if response.has_focus() {
        painter.rect_stroke(pips.expand(3.0), k.l(5.0), Stroke::new(1.5, style::TX), StrokeKind::Outside);
    }
    let number = pos2(row.right(), row.center().y);
    k.line(painter, number, Align::Max, banada_ui::text_strong, 22.0, 0.0, style::TX, 0.0, &level.to_string());
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.is_pointer_button_down_on()) {
        let n = ((at.x - pips.left()) / pips.width() * 50.0).ceil() as i64;
        response.request_focus();
        draft.level(n);
    }
    if response.has_focus() {
        let step = ui.input(|i| {
            let up = i64::from(i.key_pressed(egui::Key::ArrowRight)) + i64::from(i.key_pressed(egui::Key::ArrowUp));
            up - i64::from(i.key_pressed(egui::Key::ArrowLeft)) - i64::from(i.key_pressed(egui::Key::ArrowDown))
        });
        if step != 0 {
            draft.level(i64::from(level) + step);
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn master_row(ui: &mut egui::Ui, k: K, draft: &mut Draft, levels: u32) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), k.l(62.0)), Sense::hover());
    style::rule(ui.painter(), row.x_range(), row.bottom());
    let right = row.right();
    let y = row.center().y;
    let button = |x: f32| Rect::from_min_size(pos2(x, y - k.l(19.0)), vec2(k.l(38.0), k.l(38.0)));
    let box_at = Rect::from_min_size(pos2(right - k.l(38.0 + 6.0 + 86.0), y - k.l(19.0)), vec2(k.l(86.0), k.l(38.0)));
    k.text(ui.painter(), pos2(row.left(), y - k.l(10.0)), Align::Min, 15.0, style::TX, "Levels as a Master");
    k.text(ui.painter(), pos2(row.left(), y + k.l(11.0)), Align::Min, 13.5, style::MUT, "They only count up, the rank stays");
    if step_button(ui, k, button(box_at.left() - k.l(44.0)), "\u{2212}", "Ten less") {
        draft.master(i64::from(levels) - 10);
    }
    let id = ui.scope_id().with("master-levels");
    let mut text = levels.to_string();
    let response = style::field(ui, k, box_at, id, &mut text, "Master levels", "0", true, 4);
    if response.changed() {
        draft.master(text.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0));
    }
    if step_button(ui, k, button(right - k.l(38.0)), "+", "Ten more") {
        draft.master(i64::from(levels) + 10);
    }
}

/// The square − and + buttons. True when clicked.
pub fn step_button(ui: &mut egui::Ui, k: K, rect: Rect, sign: &str, name: &str) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("step", name)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter();
    painter.rect_stroke(rect, k.l(10.0), Stroke::new(k.l(1.5).max(1.0), if hot { style::CY } else { style::EDGE }), StrokeKind::Inside);
    k.line(painter, rect.center(), Align::Center, banada_ui::mono_bold, 20.0, 0.0, style::CY, 0.0, sign);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
