//! The list of hands, best first, each shown with five cards of which the
//! ones that make it stand out: a beginner knows a hand by its look before by
//! its name.

use banada_core::holdem::Card;

use super::{
    super::{
        tabletop::{self as tt, Shade, Type},
        *,
    },
    lesson::card,
    words::HANDS,
};

/// What a hand is, five cards of it, and how many of them make it.
type Example = (&'static str, [(u8, u8); 5], usize);

/// For each of `words::HANDS`: what it is, five cards of it as (rank, suit),
/// and how many of them make it.
const SHOWN: [Example; 9] = [
    ("five in a row, one suit", [(9, 0), (10, 0), (11, 0), (12, 0), (13, 0)], 5),
    ("four of one rank", [(8, 0), (8, 1), (8, 2), (8, 3), (4, 0)], 4),
    ("three of one rank and a pair", [(12, 0), (12, 1), (12, 3), (5, 0), (5, 2)], 5),
    ("five of one suit", [(2, 1), (5, 1), (8, 1), (11, 1), (13, 1)], 5),
    ("five in a row", [(5, 0), (6, 3), (7, 1), (8, 2), (9, 0)], 5),
    ("three of one rank", [(7, 0), (7, 1), (7, 3), (13, 0), (2, 2)], 3),
    ("two pairs", [(13, 0), (13, 2), (9, 1), (9, 3), (8, 3)], 4),
    ("two of one rank", [(10, 1), (10, 3), (12, 0), (6, 2), (3, 1)], 2),
    ("none of these: the highest card counts", [(1, 0), (11, 2), (8, 1), (6, 3), (3, 0)], 1),
];

/// The panel's sizes in units: a card's width, the room for a name and for
/// what it is, the padding, the space between columns and between rows.
struct Sizes {
    card: f32,
    name: f32,
    what: f32,
    pad: Vec2,
    column: f32,
    row: f32,
    words: (f32, f32),
}

const ROOMY: Sizes = Sizes { card: 38.0, name: 170.0, what: 290.0, pad: vec2(32.0, 26.0), column: 22.0, row: 6.0, words: (18.0, 16.0) };
const TIGHT: Sizes = Sizes { card: 27.0, name: 145.0, what: 250.0, pad: vec2(22.0, 18.0), column: 14.0, row: 4.0, words: (15.0, 13.5) };
/// Between two cards of a hand, and the heading with the space under it.
const BETWEEN: f32 = 4.0;
const HEAD: f32 = 44.0;

impl Sizes {
    fn all(&self) -> Vec2 {
        let cards = 5.0 * self.card + 4.0 * BETWEEN;
        let rows = HANDS.len() as f32 * (self.card * tt::CARD_TALL + self.row) - self.row;
        vec2(cards + self.name + self.what + 2.0 * self.column, HEAD + rows) + 2.0 * self.pad
    }
}

/// The list over the page, until a press beside it or Escape. `mine`: the
/// place in `HANDS` of the player's hand. True when it is to be closed.
pub fn hands(ctx: &egui::Context, stage: &tt::Stage, mine: Option<usize>) -> bool {
    let sizes = if stage.small || stage.u < 0.95 { TIGHT } else { ROOMY };
    let room = ctx.content_rect().size() - Vec2::splat(16.0);
    let k = stage.u.max(0.9).min(room.x / sizes.all().x).min(room.y / sizes.all().y);
    let frame = egui::Frame::NONE;
    let shade = kit::look().ground.gamma_multiply(0.88);
    let modal = egui::Modal::new(egui::Id::unique("holdem-hands")).frame(frame).backdrop_color(shade).show(ctx, |ui| {
        let (panel, _) = ui.allocate_exact_size(sizes.all() * k, Sense::hover());
        let painter = ui.painter().clone();
        let round = 18.0 * k;
        painter.rect_filled(panel, round, kit::look().ground);
        painter.rect_stroke(panel, round, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
        let from = panel.min + sizes.pad * k;
        let title = Type::script(stage, 32.0 * k / stage.u);
        let said = tt::words(&painter, from, Align2::LEFT_TOP, panel.width() - 2.0 * sizes.pad.x * k, "Best at the top", &title, kit::pal::warm_white());
        tt::named(ui, said, "Hands, best to worst");
        let card_size = vec2(sizes.card, sizes.card * tt::CARD_TALL) * k;
        for (i, (hand, (what, cards, count))) in HANDS.iter().zip(SHOWN).enumerate() {
            let top = from.y + HEAD * k + i as f32 * (card_size.y + sizes.row * k);
            for (j, (rank, suit)) in cards.into_iter().enumerate() {
                let at = pos2(from.x + j as f32 * (sizes.card + BETWEEN) * k, top);
                let mut painter = painter.clone();
                if j >= count {
                    painter.multiply_opacity(0.35);
                }
                let card: Card = card(rank, suit);
                tt::card(&painter, Rect::from_min_size(at, card_size), Some((card.face(), card.suit())), Shade::Plain, &Default::default());
            }
            let own = mine == Some(i);
            let middle = top + card_size.y / 2.0;
            let x = from.x + (5.0 * sizes.card + 4.0 * BETWEEN + sizes.column) * k;
            let name = if own { format!("{hand} · you") } else { (*hand).to_owned() };
            let color = if own { kit::pal::mint() } else { kit::pal::warm_white() };
            let style = Type::strong(stage, sizes.words.0 * k / stage.u);
            let drawn = tt::words(&painter, pos2(x, middle), Align2::LEFT_CENTER, sizes.name * k, &name, &style, color);
            let style = Type::body(stage, sizes.words.1 * k / stage.u);
            let x = x + (sizes.name + sizes.column) * k;
            let more = tt::words(&painter, pos2(x, middle), Align2::LEFT_CENTER, sizes.what * k, what, &style, kit::pal::text_body());
            tt::named(ui, drawn.union(more), &format!("{name}: {what}"));
        }
    });
    modal.should_close()
}

#[cfg(test)]
mod tests {
    use banada_core::holdem::best;

    use super::*;

    #[test]
    fn every_hand_is_shown_by_cards_that_make_it() {
        for (name, (_, cards, count)) in HANDS.iter().zip(SHOWN) {
            let five: Vec<Card> = cards.iter().map(|&(rank, suit)| card(rank, suit)).collect();
            assert!(best(&five).words().starts_with(name), "{name}: {}", best(&five).words());
            assert!((1..=5).contains(&count), "{name}");
        }
    }
}
