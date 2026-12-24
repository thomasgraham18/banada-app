//! The About tab: what their Banada last told the site, and what was sent to
//! them. Words here are real text, to select and copy.

use banada_admin::{buddies::Row, usage};
use banada_core::{
    pc_card::{PcCard, Storage},
    village::Decor,
};
use eframe::egui::{self, pos2, vec2, Align, Rect, Sense};

use super::{
    data::now,
    draft::{describe, species_label},
    style::{self, Btn, K},
    Act, Shown,
};

/// "AMD Ryzen 7, RTX 4070, 32 GB, SSD, score 790 (Beast)".
fn pc_line(pc: &PcCard) -> String {
    let memory = if pc.memory_gb > 0 { format!("{} GB", pc.memory_gb) } else { String::new() };
    let storage = if pc.storage == Storage::Unknown { "" } else { pc.storage.label() };
    let score = format!("score {} ({})", pc.score(), pc.tier());
    let facts: Vec<&str> = [pc.processor.as_str(), pc.graphics.as_str(), &memory, storage, &score].into_iter().filter(|s| !s.is_empty()).collect();
    facts.join(", ")
}

/// "Door flag, Deck chair".
fn spot_line(words: &[String]) -> String {
    let names: Vec<&str> = words.iter().filter_map(|w| Decor::ALL.iter().find(|d| d.word() == w).map(|d| d.label())).collect();
    names.join(", ")
}

fn facts(row: &Row) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if let Some(card) = &row.card {
        let days = banada_ui::plural(card.days as usize, "day");
        out.push(("Animal", format!("{}, {days}", species_label(card.buddy.species))));
        out.push(("Best Snow Run", format!("{} m", banada_ui::format::thousands(card.best))));
    }
    if row.visits > 0 {
        out.push(("Buddies that came over", row.visits.to_string()));
    }
    if !row.spot.is_empty() {
        out.push(("Out in the village", spot_line(&row.spot)));
    }
    // Only friends who switched it on have one.
    if let Some(pc) = &row.pc {
        out.push(("PC", pc_line(pc)));
    }
    let reroll = match row.reroll {
        Some(r) if r.done => "Used".to_owned(),
        Some(r) => format!("Choosing, {} is on offer and held for them", species_label(r.offer)),
        None => "Not used".to_owned(),
    };
    out.push(("Reroll", reroll));
    if row.last > 0 {
        out.push(("Last change", usage::format_ago(row.last, now())));
    }
    out
}

pub fn draw(ui: &mut egui::Ui, s: &Shown, row: &Row, acts: &mut Vec<Act>) {
    let k = s.k;
    let room = ui.available_width();
    let side_by_side = !s.small && room >= k.l(560.0);
    let width = if side_by_side { (room - k.l(30.0)) / 2.0 } else { room };
    let top = ui.cursor().min;
    let mut low = top.y;

    // What its Banada told the site.
    let mut y = title(ui, k, top, "What its Banada told the site");
    for (name, value) in facts(row) {
        y = fact(ui, k, top.x, y, width, name, &value);
    }
    low = low.max(y);

    // What was sent.
    let at = if side_by_side { pos2(top.x + width + k.l(30.0), top.y) } else { pos2(top.x, low + k.l(26.0)) };
    let mut y = title(ui, k, at, "Sent");
    if row.gifts.is_empty() {
        let note = "Nothing sent yet. What you send shows here until it has arrived, and you can take it back until then.";
        y += k.say(ui, pos2(at.x, y), width, 15.0, style::MUT, note);
    }
    for (gift, got) in row.gifts.iter().rev() {
        let how = style::SMALL_BUTTON;
        let button = style::button_width(ui.painter(), k, how, "Take back");
        let words = if *got { width } else { width - button - k.l(14.0) };
        let mut low = y + k.l(11.0);
        low += k.say(ui, pos2(at.x, low), words, 15.0, style::TX, &describe(gift));
        let (state, color) = if *got { ("Arrived", style::MI) } else { ("Waiting for their Banada", style::AM) };
        low += k.say(ui, pos2(at.x, low), words, 13.5, color, &format!("{state} \u{b7} {}", usage::format_ago(gift.made, now())));
        if !*got {
            let at = Rect::from_min_size(pos2(at.x + width - button, (y + low) / 2.0 - k.l(13.0)), vec2(button, k.l(36.0)));
            if style::button(ui, k, at, Btn::Line(style::CY), how, "Take back", &format!("Take back {}", describe(gift))).clicked() {
                acts.push(Act::Cancel(row.key.clone(), gift.id.clone()));
            }
        }
        y = low + k.l(11.0);
        style::rule(ui.painter(), egui::Rangef::new(at.x, at.x + width), y);
    }
    low = low.max(y);
    ui.allocate_rect(Rect::from_min_max(top, pos2(top.x + room, low)), Sense::hover());
}

/// A column's head; returns where what follows starts.
fn title(ui: &mut egui::Ui, k: K, at: egui::Pos2, words: &str) -> f32 {
    k.label(ui.painter(), pos2(at.x, at.y + k.l(9.0)), Align::Min, 12.5, style::CY, words);
    at.y + k.l(29.0)
}

/// A name at the left and what it is at the right.
fn fact(ui: &mut egui::Ui, k: K, x: f32, y: f32, width: f32, name: &str, value: &str) -> f32 {
    let top = y + k.l(12.0);
    let taken = k.text(ui.painter(), pos2(x, top + k.l(10.0)), Align::Min, 15.0, style::MUT, name).width();
    let room = width - taken - k.l(20.0);
    let font = k.font(banada_ui::text_medium, 15.0);
    let need = ui.painter().layout_no_wrap(value.to_owned(), font, style::TX).size().x.ceil() + 1.0;
    let wide = need.min(room);
    let high = k.say(ui, pos2(x + width - wide, top), wide, 15.0, style::TX, value);
    let low = top + high.max(k.l(20.0)) + k.l(12.0);
    style::rule(ui.painter(), egui::Rangef::new(x, x + width), low);
    low
}
