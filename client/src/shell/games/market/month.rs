//! The thing that arrived this month, on the same lit line as Pip.

use super::*;

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/// The picture's width, and the gap to the words.
const ART: f32 = 130.0;
const GAP: f32 = 20.0;
const BUY: f32 = 52.0;

pub(super) struct Month {
    item: Item,
}

/// What stands under the words.
enum Under {
    Buy { short: Shells },
    PutOut,
    Since(String),
}

fn under(item: Item, desk: &Desk) -> Under {
    let save = desk.igloo.get();
    if !save.owned.contains(&item) {
        Under::Buy { short: Shells::from(price(item)).saturating_sub(save.shells) }
    } else if !save.uses(item) {
        // Put away, or a gift still indoors.
        Under::PutOut
    } else {
        let day = save.got_on.iter().find(|(i, _)| *i == item).and_then(|(_, day)| buddy::day_words(day));
        Under::Since(day.map_or_else(|| "By your igloo.".to_owned(), |day| format!("By your igloo since {day}.")))
    }
}

impl Month {
    /// `None`: nothing arrived this month, or the market isn't open yet.
    pub(super) fn of(desk: &Desk, today: &str) -> Option<Month> {
        let open = Opened::of(&desk.settings.get().buddy).has(Page::SnowMarket);
        rules::this_month(today).filter(|_| open).map(|item| Month { item })
    }

    fn words_wide(width: f32) -> f32 {
        width - ART - GAP
    }

    pub(super) fn tall(&self, ui: &egui::Ui, fit: Fit, width: f32) -> f32 {
        let more = fit.second_line(ui.painter(), text, 21.0, Self::words_wide(width), about(self.item));
        // Label, name, words, the button and a line under it.
        32.0 + 40.0 + 30.0 + more + 12.0 + BUY + 30.0
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(self, ui: &mut egui::Ui, fit: Fit, desk: &mut Desk, week: u64, today: &str, place: Rect) {
        let item = self.item;
        let painter = ui.painter().clone();
        let (x, y) = (place.left(), place.top());
        let wide = Self::words_wide(place.width());
        let art = fit.rect(x, y + place.height() - 160.0, ART, 150.0);
        fit::pool(&painter, art.center(), art.size() * 0.6, kit::pal::amber().gamma_multiply(0.25 * kit::look().glow));
        finished(&painter, desk, Thing::Item(item), None, |p| igloo_art::paint_item(p, art, item));

        let x = x + ART + GAP;
        let month = item.arrives().and_then(|(_, m)| MONTHS.get(usize::from(m).wrapping_sub(1))).copied().unwrap_or_default();
        let new = format!("New in {month}");
        let label = fit.label(&painter, x, y + 12.0, Align::Min, 18.0, kit::pal::amber(), &new);
        named(ui, label, "month-new", &new);
        let name = fit.words(&painter, x, y + 48.0, Align::Min, text_strong, 29.0, 0.0, kit::pal::warm_white(), wide, item.label());
        named(ui, name, "month-name", &format!("This month: {}", item.label()));
        let more = fit.two_lines(&painter, x, y + 84.0, Align::Min, text, 21.0, kit::pal::text_body(), wide, about(item));
        let at = y + 84.0 + more + 26.0;

        let mut mine = own(ui, "month");
        match under(item, desk) {
            Under::Buy { short } => {
                let words = Shells::from(price(item)).short();
                let accessible = format!("Buy · {words} shells");
                let parts = [Part::Words("Buy"), Part::Picture(Sticker::Shell, 26.0), Part::Words(&words)];
                let mut button = Button::outline(&accessible, &parts, kit::pal::amber());
                button.enabled = short.is_zero();
                if fit.button(&mut mine, fit.rect(x, at, 230.0_f32.min(wide), BUY), &button).clicked() {
                    desk.igloo.update(|s| rules::buy(s, item, week, today));
                }
                if !short.is_zero() {
                    let words = format!("{} more to go.", short.count());
                    fit.words(&painter, x, at + BUY + 18.0, Align::Min, text, 20.0, 0.0, kit::pal::muted(), wide, &words);
                }
            }
            Under::PutOut => {
                let parts = [Part::Words("Put it out")];
                if fit.button(&mut mine, fit.rect(x, at, 230.0_f32.min(wide), BUY), &Button::outline("Put it out", &parts, kit::pal::amber())).clicked() {
                    desk.igloo.update(|s| rules::toggle(s, item));
                }
            }
            Under::Since(words) => {
                let rect = fit.words(&painter, x, at + 20.0, Align::Min, text, 22.0, 0.0, kit::pal::mint(), wide, &words);
                named(ui, rect, "month-since", &words);
            }
        }
    }
}
