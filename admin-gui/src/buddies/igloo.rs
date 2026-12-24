//! The Igloo tab: shells and treats to give or take, or to set exactly, and
//! the Snow Market's things.

use banada_ui::tip::Tip as _;
use banada_core::{buddy::MAX_GIFT, shells::Shells};
use banada_ui::{mono_bold, sticker::Sticker, Item};
use eframe::egui::{self, pos2, vec2, Align, Rect, Sense, Stroke, StrokeKind};

use super::{
    art,
    draft::{words, Amount, Draft},
    rank::step_button,
    style::{self, Tile, Tone, K},
    Shown,
};

fn picture_of(a: Amount) -> Sticker {
    match a {
        Amount::Shells => Sticker::Shell,
        Amount::Sardines => Sticker::Sardine,
        Amount::Salmon => Sticker::Salmon,
        Amount::Jellies => Sticker::Jelly,
        Amount::Jar => Sticker::TreatJarFull,
    }
}

/// "+1,200": what is typed for a treat to give.
fn signed(n: i64) -> String {
    if n > 0 {
        format!("+{n}")
    } else {
        n.to_string()
    }
}

/// A number as typed, with or without its sign.
fn number(text: &str) -> i64 {
    let less = text.trim_start().starts_with(['-', '\u{2212}']);
    let digits: String = text.chars().filter(char::is_ascii_digit).take(12).collect();
    let n: i64 = digits.parse().unwrap_or(0);
    if less {
        -n
    } else {
        n
    }
}

/// A row: its picture, two lines of words and, at the right (or under them
/// where there is no room), `wide` points of controls.
fn row(ui: &mut egui::Ui, k: K, picture: Sticker, title: &str, under: impl FnOnce(&egui::Painter, egui::Pos2), wide: f32, controls: impl FnOnce(&mut egui::Ui, Rect)) {
    let room = ui.available_width();
    let below = room - wide - k.l(74.0) < k.l(140.0);
    let high = k.l(if below { 108.0 } else { 62.0 });
    let (rect, _) = ui.allocate_exact_size(vec2(room, high), Sense::hover());
    let painter = ui.painter();
    style::rule(painter, rect.x_range(), rect.bottom());
    let y = if below { rect.top() + k.l(30.0) } else { rect.center().y };
    art::thing(painter, picture, Rect::from_min_size(pos2(rect.left(), y - k.l(21.0)), k.v(46.0, 42.0)), 1.0);
    let x = rect.left() + k.l(60.0);
    k.text(painter, pos2(x, y - k.l(10.0)), Align::Min, 15.0, style::TX, title);
    under(painter, pos2(x, y + k.l(11.0)));
    let at_y = if below { rect.bottom() - k.l(30.0) } else { rect.center().y };
    let at = Rect::from_min_size(pos2(rect.right() - wide, at_y - k.l(19.0)), vec2(wide, k.l(38.0)));
    controls(ui, at);
}

/// "Jo has 6, then 7", the new number in mint or red.
fn has_line(painter: &egui::Painter, k: K, at: egui::Pos2, has: &str, then: Option<(String, bool)>) {
    let Some((after, up)) = then else {
        k.text(painter, at, Align::Min, 13.5, style::MUT, has);
        return;
    };
    let first = k.text(painter, at, Align::Min, 13.5, style::MUT, &format!("{has}, then "));
    let color = if up { style::MI } else { style::ER };
    k.line(painter, pos2(first.right(), at.y), Align::Min, banada_ui::text_strong, 13.5, 0.0, color, 0.0, &after);
}

pub fn draw(ui: &mut egui::Ui, s: &Shown, draft: &mut Draft) {
    let k = s.k;
    let purse = draft.base.purse.clone();
    let exact = draft.igloo.exact && purse.is_some();
    let who = if s.own { "You have".to_owned() } else { format!("{} has", s.who) };

    let head = style::head_high(ui, k, "Shells and treats", "", 36.0);
    // What this page can know, for who wonders.
    ui.interact(head, ui.scope_id().with("how-gifts-work"), Sense::hover()).tip(
        "What you see is what their Banada last told the site. A gift arrives the next time their Banada is \
         open (within a minute), and counts once. Taking never goes below nothing, and only gifts show them a note.",
    );
    if purse.is_some() {
        let items: [(&str, String, bool); 2] = [("Give or take", "Give or take".into(), false), ("Set exactly", "Set exactly".into(), false)];
        let font = k.font(mono_bold, 12.0);
        let wide: f32 = items
            .iter()
            .map(|i| ui.painter().layout_job(banada_ui::spaced_job(&i.0.to_uppercase(), font.clone(), style::MUT, 0.12)).size().x + k.l(28.0))
            .sum();
        // Beside the head, or under it where there isn't room for both.
        let at = if head.width() - wide < k.l(190.0) {
            let (line, _) = ui.allocate_exact_size(vec2(head.width(), k.l(44.0)), Sense::hover());
            line.min
        } else {
            pos2(head.right() - wide, head.top())
        };
        if let (_, Some(i)) = style::segmented(ui, k, at, wide + 1.0, 36.0, 12.0, 14.0, 0.12, &items, usize::from(exact)) {
            draft.igloo.exact = i == 1;
        }
    } else {
        k.say(ui, ui.cursor().min, ui.available_width(), 15.0, style::MUT, "Igloo not known yet: their Banada is older than this page.");
        ui.add_space(k.l(30.0));
    }

    shells_row(ui, k, draft, &who, exact);
    let treats: &[Amount] = if exact { &Amount::TREATS } else { &Amount::TREATS[..3] };
    for &a in treats {
        let has = purse.as_ref().map(|p| i64::from(a.of(p)));
        let value = if exact { i64::from(draft.igloo.set_of(a)) } else { draft.igloo.treat(a) };
        let line = has.map_or_else(String::new, |n| format!("{who} {n}"));
        let then = has.filter(|_| !exact && value != 0).map(|n| ((n + value).max(0).to_string(), value > 0));
        let under = |painter: &egui::Painter, at| has_line(painter, k, at, &line, then);
        let mut set = None;
        row(ui, k, picture_of(a), a.label(), under, k.l(38.0 * 2.0 + 64.0 + 12.0), |ui, at| {
            let square = |x: f32| Rect::from_min_size(pos2(x, at.top()), k.v(38.0, 38.0));
            if step_button(ui, k, square(at.left()), "\u{2212}", &format!("One less of {}", a.label())) {
                set = Some(value - 1);
            }
            let id = ui.scope_id().with(("treats", a.label()));
            let focused = ui.memory(|m| m.has_focus(id));
            // While it is typed in, the field keeps what was typed.
            let mut text = ui.data(|d| d.get_temp::<String>(id)).filter(|t| focused && number(t) == value).unwrap_or_else(|| {
                if exact { value.to_string() } else { signed(value) }
            });
            let field = Rect::from_min_size(pos2(at.left() + k.l(44.0), at.top()), k.v(64.0, 38.0));
            if style::field(ui, k, field, id, &mut text, a.label(), "0", true, 8).changed() {
                set = Some(number(&text).min(MAX_GIFT));
            }
            ui.data_mut(|d| d.insert_temp(id, text));
            if step_button(ui, k, square(at.right() - k.l(38.0)), "+", &format!("One more of {}", a.label())) {
                set = Some(value + 1);
            }
        });
        if let Some(n) = set {
            if exact {
                draft.igloo.put_set(a, n);
            } else {
                draft.igloo.put_treat(a, n, purse.as_ref());
            }
        }
    }
    if exact {
        ui.add_space(k.l(12.0));
        let at = ui.cursor().min;
        let high = k.say(ui, at, ui.available_width(), 15.0, style::AM, "Replaces what is there when it arrives, also what was earned in the meantime.");
        ui.allocate_space(vec2(1.0, high));
    }
    style::after(ui, k);

    style::head(ui, k, "Snow Market things", "Click to give one, or to take one back");
    let tiles: Vec<Tile> = Item::ALL
        .iter()
        .map(|&item| {
            let has = draft.base.has(item);
            let change = draft.igloo.things.get(&item);
            let under = match change {
                Some(true) => "Giving it",
                Some(false) => "Taking it",
                None if has => "Has it",
                None => "",
            };
            let tone = match change {
                Some(false) if has => Tone::Take,
                Some(false) => Tone::TakeDim,
                None if !has => Tone::Dim,
                _ => Tone::Plain,
            };
            Tile { name: item.label(), under, label: item.label().into(), on: change == Some(&true), tone, picture: s.picture(64.0) }
        })
        .collect();
    let picked = style::tiles(ui, k, s.least(114.0), false, &tiles, |i, painter, rect, alpha| art::item(painter, Item::ALL[i], rect, alpha));
    if let Some(i) = picked {
        draft.thing(Item::ALL[i]);
    }
}

fn shells_row(ui: &mut egui::Ui, k: K, draft: &mut Draft, who: &str, exact: bool) {
    let purse = draft.base.purse.as_ref().map(|p| p.shells);
    let has = purse.map_or_else(String::new, |n| format!("{who} {}", words(n)));
    let change = draft.igloo.change();
    let then = purse.zip(change).filter(|(_, c)| !exact && !c.is_zero()).map(|(n, c)| {
        let mut after = n;
        c.apply(&mut after);
        (words(after), !c.less)
    });
    let under = |painter: &egui::Painter, at| has_line(painter, k, at, &has, then);
    if exact {
        row(ui, k, Sticker::Shell, "Shells", under, k.l(190.0), |ui, at| {
            let id = ui.scope_id().with("set-shells");
            let focused = ui.memory(|m| m.has_focus(id));
            let was = purse.unwrap_or(Shells::ZERO);
            // In full while it is typed in; with commas when left.
            let mut text = if focused { draft.igloo.set_shells.clone() } else { grouped(draft.igloo.exact_shells(was)) };
            if style::field(ui, k, at, id, &mut text, "Shells", "0", true, 80).changed() {
                draft.igloo.set_shells = text.chars().filter(char::is_ascii_digit).collect();
            }
        });
        return;
    }
    // Give or Take, the number and its size.
    let font = k.font(mono_bold, 12.0);
    let items: [(&str, String, bool); 2] = [("Give", "Give".into(), false), ("Take", "Take".into(), false)];
    let toggle: f32 = items
        .iter()
        .map(|i| ui.painter().layout_job(banada_ui::spaced_job(&i.0.to_uppercase(), font.clone(), style::MUT, 0.12)).size().x + k.l(28.0))
        .sum();
    let unit = k.l(148.0);
    row(ui, k, Sticker::Shell, "Shells", under, toggle + k.l(6.0 + 86.0 + 6.0) + unit, |ui, at| {
        let top = pos2(at.left(), at.top() + k.l(1.0));
        if let (_, Some(i)) = style::segmented(ui, k, top, toggle + 1.0, 36.0, 12.0, 14.0, 0.12, &items, usize::from(draft.igloo.less)) {
            draft.igloo.less = i == 1;
        }
        let field = Rect::from_min_size(pos2(at.left() + toggle + k.l(6.0), at.top()), k.v(86.0, 38.0));
        let id = ui.scope_id().with("give-shells");
        let mut text = draft.igloo.shells.clone();
        if style::field(ui, k, field, id, &mut text, "How many shells", "0", true, 12).changed() {
            text.retain(|c| c.is_ascii_digit() || c == '.' || c == ',');
            draft.igloo.shells = text;
        }
        size_picker(ui, k, Rect::from_min_max(pos2(at.right() - unit, at.top()), at.max), &mut draft.igloo.unit);
    });
    if change.is_none() {
        let at = ui.cursor().min;
        let high = k.say(ui, at, ui.available_width(), 13.5, style::AM, "That isn't an amount. Type a number like 2.5 and pick its size.");
        ui.allocate_space(vec2(1.0, high));
    } else if change.is_some_and(|c| !c.is_zero() && c.by > Shells::from(MAX_GIFT.unsigned_abs())) {
        // An older Banada takes a million at most.
        let at = ui.min_rect();
        ui.interact(Rect::from_min_max(pos2(at.left(), at.bottom() - k.l(62.0)), pos2(at.left() + k.l(200.0), at.bottom())), ui.scope_id().with("over-a-million"), Sense::hover())
            .tip("A friend on a Banada older than the big gifts gets 1 million, or nothing until they update.");
    }
}

fn grouped(n: Shells) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "shells", "thousand", "million" and up.
fn size_picker(ui: &mut egui::Ui, k: K, rect: Rect, unit: &mut usize) {
    let names: Vec<&str> = Shells::step_names().collect();
    let response = ui.interact(rect, ui.scope_id().with("size"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("Size: {}", names[*unit])));
    let painter = ui.painter();
    let edge = if response.hovered() || response.has_focus() { style::CY } else { style::EDGE };
    painter.rect_stroke(rect, k.l(10.0), Stroke::new(k.l(1.5).max(1.0), edge), StrokeKind::Inside);
    k.line(painter, pos2(rect.left() + k.l(14.0), rect.center().y), Align::Min, mono_bold, 16.0, 0.0, style::TX, rect.width() - k.l(40.0), names[*unit]);
    let tip = pos2(rect.right() - k.l(16.0), rect.center().y + k.l(3.0));
    painter.line(vec![tip + k.v(-5.0, -5.0), tip, tip + k.v(5.0, -5.0)], Stroke::new(k.l(2.0).max(1.0), style::TX));
    egui::Popup::menu(&response).width(rect.width()).show(|ui| {
        egui::ScrollArea::vertical().max_height(k.l(320.0)).show(ui, |ui| {
            for (i, name) in names.iter().enumerate() {
                ui.selectable_value(unit, i, egui::RichText::new(*name).font(k.font(mono_bold, 15.0)));
            }
        });
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}
