//! Plinko's numbers: the 13 slots with their ways and pays, what comes back,
//! and the figures of a run on this PC. The draw is `banada_core::plinko`.

use banada_core::plinko::PAYS;
use banada_ui::tip::Tip as _;

use super::*;

/// A slot's line, and the track that stands for this share.
const LINE: f32 = 52.0;
const MOST: f64 = 0.25;
/// Every path, each as likely as the next.
const PATHS: u64 = 4096;

/// What a slot pays: "0.4x".
fn pays(slot: usize) -> String {
    format!("{}x", PAYS[slot] as f64 / 10.0)
}

/// The share of drops that pay as slot `k` does (`k` 0 to 6): both ends of
/// the board but for the middle.
fn both(k: usize, of: impl Fn(usize) -> u64) -> u64 {
    let other = PAYS.len() - 1 - k;
    of(k) + if other == k { 0 } else { of(other) }
}

/// The rows under the run's chart: the seven pays, then what comes back.
pub(super) fn rows(columns: &[&dyn Fn(usize) -> Option<String>]) -> Vec<Row> {
    [
        "Landed on 100x (either end)",
        "Landed on 10x",
        "Landed on 4x",
        "Landed on 2x",
        "Landed on 1x",
        "Landed on 0.4x",
        "Landed on 0.2x (the middle)",
        "Shells back per 100, one drop",
        "Shells back per 100, with the arch",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| (name, columns.iter().map(|column| column(i).unwrap_or_else(|| NONE.to_owned())).collect()))
    .collect()
}

/// The row drawn large.
pub(super) const LARGE: usize = 7;

pub(super) fn math(i: usize) -> Option<String> {
    Some(match i {
        0..=6 => percent(part(both(i, odds::plinko_ways), PATHS)),
        7 => format!("{:.2}", odds::plinko_back() * 100.0),
        _ => format!("{:.2}", odds::plinko_back_with_arch() * 100.0),
    })
}

/// A run's figures. The arch says nothing until it has poured once.
pub(super) fn sim(t: &Plinko, i: usize) -> Option<String> {
    if t.drops == 0 || i == 8 && t.pours == 0 {
        return None;
    }
    Some(match i {
        0..=6 => percent(part(both(i, |s| t.slots[s]), t.drops)),
        7 => format!("{:.2}", part(t.back, t.put) * 100.0),
        _ => format!("{:.2}", part(t.back + t.arch, t.put) * 100.0),
    })
}

/// The odds in `area` (units). Returns where they end.
pub(super) fn odds_view(ui: &mut egui::Ui, fit: Fit, area: Rect, small: bool) -> f32 {
    let wide = area.width().min(1500.0);
    let x = (area.width() - wide) / 2.0;
    let painter = ui.painter().clone();
    let (name, figure, size) = if small { (190.0, 140.0, 22.0) } else { (240.0, 200.0, 26.0) };
    let right = x + wide;
    let top = area.top() + 10.0;
    fit.label(&painter, x, top + 22.0, Align::Min, 16.0, kit::accent(), "The 13 slots, left to right");
    fit.label(&painter, right - figure, top + 22.0, Align::Max, 16.0, kit::accent(), "Chance");
    fit.label(&painter, right, top + 22.0, Align::Max, 16.0, pal::muted(), "Of 4,096");
    let mut y = top + 40.0;
    for slot in 0..PAYS.len() {
        let ways = odds::plinko_ways(slot);
        let share = part(ways, PATHS);
        let middle = y + LINE / 2.0;
        let rect = fit.rect(x, y, wide, LINE);
        let said = format!("Slot {}, pays {}: {}, {} of 4,096", slot + 1, pays(slot), percent(share), count(ways));
        let response = ui.interact(rect, ui.scope_id().with(("fair-slot", slot)), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, said.clone()));
        painter.hline(rect.x_range(), rect.bottom(), Stroke::new(fit.len(1.5).max(1.0), kit::look().line_soft));
        fit.words(&painter, x, middle, Align::Min, text, size, 0.0, pal::text(), name, &format!("Pays {}", pays(slot)));
        let track = fit.rect(x + name, middle - 4.0, (wide - name - figure * 2.0 - 20.0).max(10.0), 8.0);
        painter.rect_filled(track, track.height() / 2.0, kit::look().track);
        // The rarest still shows.
        let along = ((share / MOST) as f32 * track.width()).clamp(fit.len(3.0).max(1.0), track.width());
        painter.rect_filled(track.with_max_x(track.left() + along), track.height() / 2.0, kit::accent());
        fit.words(&painter, right - figure, middle, Align::Max, mono, size + 1.0, 0.0, pal::warm_white(), figure - 20.0, &percent(share));
        fit.words(&painter, right, middle, Align::Max, mono, size + 1.0, 0.0, pal::muted(), figure, &count(ways));
        response.tip(said);
        y += LINE;
    }

    y += 24.0;
    let back = [
        format!("One drop pays back {:.1} of every 100 shells on average.", odds::plinko_back() * 100.0),
        format!("With Mr. Walrus's arch: {:.1}.", odds::plinko_back_with_arch() * 100.0),
    ];
    for words in back {
        let galley = painter.layout(words, fit.font(text_strong, 28.0), pal::warm_white(), fit.len(wide));
        let tall = galley.size().y / fit.k;
        painter.galley(fit.pos(x, y), galley, pal::warm_white());
        y += tall + 6.0;
    }
    let words = format!(
        "{} drops fill the arch. Then {} free chips fall and share a tenth of all you dropped. Stop for a while and the arch sinks, but what was put aside stays.",
        odds::PLINKO_FULL,
        odds::PLINKO_POUR
    );
    let galley = painter.layout(words, fit.font(text, 21.0), pal::text(), fit.len(wide));
    let tall = galley.size().y / fit.k;
    painter.galley(fit.pos(x, y + 8.0), galley, pal::text());
    y + 8.0 + tall + 20.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::plinko as game;

    #[test]
    fn the_page_says_the_games_own_numbers() {
        assert_eq!((u64::from(game::FULL), u64::from(game::POUR)), (odds::PLINKO_FULL, odds::PLINKO_POUR));
        assert_eq!((0..PAYS.len()).map(odds::plinko_ways).sum::<u64>(), PATHS);
        assert_eq!((math(7).unwrap(), math(8).unwrap()), ("89.27".to_owned(), "98.19".to_owned()));
        assert_eq!((pays(0), pays(5), pays(6)), ("100x".to_owned(), "0.4x".to_owned(), "0.2x".to_owned()));
        let mut run = odds::plinko(3);
        run.run(100);
        assert_eq!(sim(run.tally(), 8), None, "the arch hasn't poured");
    }
}
