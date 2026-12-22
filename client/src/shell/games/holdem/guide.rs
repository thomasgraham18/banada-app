//! The words that teach the game: the buddy's one-minute explanation and the
//! list of hands.

use super::super::*;

/// What the buddy says the first time.
const HOW: [&str; 4] = [
    "Everyone gets two cards of their own. Five more are laid in the middle, for all of us: three, then one, then one.",
    "Each time, you can fold (leave this hand), check (pay nothing, if nobody has bet), call (match the bet) or raise.",
    "Your best five cards win, out of your two and the five in the middle. Or bet, and everyone else folds: then it is yours anyway.",
    "Chips are only for this game. Whoever ends up with all of them wins. The blinds are bets two seats must put in, and they grow.",
];

const HANDS: [(&str, &str); 9] = [
    ("Straight flush", "five in a row, one suit"),
    ("Four of a kind", "four of one rank"),
    ("Full house", "three of one rank and a pair"),
    ("Flush", "five of one suit"),
    ("Straight", "five in a row"),
    ("Three of a kind", "three of one rank"),
    ("Two pair", "two pairs"),
    ("Pair", "two of one rank"),
    ("High card", "none of these: the highest card counts"),
];

/// The first-time explanation. True when it has been read.
pub fn explain(ui: &mut egui::Ui, buddy: &Dressed, name: &str) -> bool {
    let mut done = false;
    ui.vertical_centered(|ui| {
        let width = ui.available_width().min(640.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 76.0), Sense::hover());
        let size = 72.0;
        let foot = crate::shell::buddy::standing(buddy, pos2(rect.center().x, rect.bottom() - 4.0), size);
        art::paint_buddy(ui.painter(), buddy, foot, size, Default::default());
        kit::mono_label(ui, &format!("{name} explains, in a minute"), 12.0, kit::accent(), 0.18);
        ui.add_space(space::S);
        ui.allocate_ui(vec2(width, 0.0), |ui| {
            for line in HOW {
                ui.label(RichText::new(line).font(text(14.0)).color(kit::pal::text()));
                ui.add_space(space::XS);
            }
        });
        ui.add_space(space::S);
        done = kit::primary_button(ui, "Got it", true);
    });
    done
}

/// The small card of hands, best first.
pub fn hands(ui: &mut egui::Ui) {
    let width = ui.available_width().min(460.0);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), HANDS.len() as f32 * 24.0 + 44.0), Sense::hover());
    let card = Rect::from_min_size(pos2(row.center().x - width / 2.0, row.top()), vec2(width, row.height()));
    let painter = ui.painter();
    painter.rect_stroke(card, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
    centred(painter, pos2(card.center().x, card.top() + 18.0), "Hands, best to worst", 12.0, kit::accent(), 0.18);
    for (i, (hand, what)) in HANDS.iter().enumerate() {
        let y = card.top() + 46.0 + 24.0 * i as f32;
        painter.text(pos2(card.left() + 18.0, y), Align2::LEFT_CENTER, format!("{}", i + 1), mono(12.0), kit::pal::muted());
        painter.text(pos2(card.left() + 44.0, y), Align2::LEFT_CENTER, *hand, text_strong(14.0), kit::pal::warm_white());
        painter.text(pos2(card.right() - 18.0, y), Align2::RIGHT_CENTER, *what, text(12.0), kit::pal::text_body());
    }
}
