//! The words that teach the game: the buddy's one-minute explanation and the
//! list of hands.

use super::super::{tabletop as tt, *};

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
pub fn explain(
    ui: &mut egui::Ui,
    page: &tt::Stage,
    buddy: &Dressed,
    name: &str,
    moves: bool,
) -> bool {
    let mut done = false;
    tt::column(ui, page, 640.0, |ui| {
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), page.len(96.0)), Sense::hover());
        let size = page.len(92.0);
        let foot = crate::shell::buddy::standing(
            buddy,
            pos2(rect.center().x, rect.bottom() - page.len(4.0)),
            size,
        );
        art::paint_buddy(ui.painter(), buddy, foot, size, Default::default());
        tt::heading(
            ui,
            page,
            &format!("{name} explains, in a minute"),
            kit::accent(),
        );
        tt::gap(ui, page, 8.0);
        for line in HOW {
            tt::say(ui, page, line, 17.0, kit::pal::text());
            tt::gap(ui, page, 4.0);
        }
        tt::gap(ui, page, 8.0);
        done = tt::button(ui, page, "Got it", "", tt::Weight::Main, true, 240.0, moves);
    });
    done
}

/// The small card of hands, best first.
pub fn hands(ui: &mut egui::Ui, page: &tt::Stage) {
    let k = page.u;
    let width = ui.available_width().min(page.len(460.0));
    let (row, _) = ui.allocate_exact_size(
        vec2(width, (HANDS.len() as f32 * 26.0 + 44.0) * k),
        Sense::hover(),
    );
    let card = row;
    let painter = ui.painter();
    painter.rect_stroke(
        card,
        kit::radius::BUTTON,
        Stroke::new(1.0, kit::look().line),
        egui::StrokeKind::Inside,
    );
    centred(
        painter,
        pos2(card.center().x, card.top() + 18.0 * k),
        "Hands, best to worst",
        13.0 * k,
        kit::accent(),
        0.18,
    );
    for (i, (hand, what)) in HANDS.iter().enumerate() {
        let y = card.top() + (46.0 + 26.0 * i as f32) * k;
        painter.text(
            pos2(card.left() + 18.0 * k, y),
            Align2::LEFT_CENTER,
            format!("{}", i + 1),
            mono(13.0 * k),
            kit::pal::muted(),
        );
        painter.text(
            pos2(card.left() + 44.0 * k, y),
            Align2::LEFT_CENTER,
            *hand,
            text_strong(15.0 * k),
            kit::pal::warm_white(),
        );
        painter.text(
            pos2(card.right() - 18.0 * k, y),
            Align2::RIGHT_CENTER,
            *what,
            text(13.0 * k),
            kit::pal::text_body(),
        );
    }
}
