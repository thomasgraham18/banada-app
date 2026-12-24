//! Beside the shelves: the stage, and under it the name, the words, the
//! finishes and the one lit button.

use banada_ui::tip::Tip as _;
use super::*;

/// The thing looked at, as far as the words and buttons under its stage go.
pub(crate) struct Subject<'a> {
    pub name: &'a str,
    pub words: &'a str,
    /// What can have a finish.
    pub thing: Option<Thing>,
    pub owned: bool,
    pub on_stall: bool,
    pub price: Shells,
    /// What the button says once it is owned.
    pub toggle: &'a str,
    /// The floe's colour is picked under it.
    pub floe: bool,
}

pub(crate) enum Act {
    Buy,
    Toggle,
    /// Show this finish, not bought yet, on the stage.
    Try(Option<u8>),
    Floe(Glow),
}

const SWATCH: f32 = 42.0;
const BUY: f32 = 74.0;

/// The thing, the dearest finish bought, the one on it, the next and its price.
type Owned = (Thing, u8, u8, Option<(u8, Shells)>);

/// The finishes of an owned thing: the dearest bought, the one on it, and the
/// next with its price.
fn finishes_of(desk: &Desk, thing: Option<Thing>) -> Option<Owned> {
    let save = desk.igloo.get();
    let thing = thing.filter(|t| t.can() && t.owned(save))?;
    Some((thing, finishes::best(&save.finishes, thing), finishes::shown(&save.finishes, thing), finishes::next(save, thing)))
}

/// Stage and everything under it in `place` (left, top, width, height in
/// units). `paint` draws the stage's picture. Returns how far down it reaches,
/// and what was pressed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    ui: &mut egui::Ui,
    fit: Fit,
    (x, y, width, height): (f32, f32, f32, f32),
    desk: &mut Desk,
    subject: &Subject,
    trying: Option<u8>,
    paint: impl FnOnce(&egui::Ui, &Painter, Rect, &Desk),
) -> (f32, Option<Act>) {
    let painter = ui.painter().clone();
    let middle = x + width / 2.0;
    let fins = finishes_of(desk, subject.thing);
    let trying = trying.filter(|n| fins.is_some_and(|(_, best, ..)| *n > best));
    let words_tall = 36.0 + fit.second_line(&painter, text, 26.0, width - 30.0, subject.words);
    let below = 104.0 + words_tall + if fins.is_some() { 104.0 } else { 0.0 } + if subject.floe { 72.0 } else { 0.0 } + BUY + 56.0;
    let scene = (height - below).clamp(420.0, 1000.0);

    let rect = fit.rect(x, y, width, scene);
    let clipped = painter.with_clip_rect(rect.intersect(ui.clip_rect()));
    kit::backdrop::paint(&clipped, rect, kit::backdrop::Place::Snow);
    paint(ui, &clipped, rect, desk);
    kit::backdrop::frame(&painter, rect, fit.len(24.0), kit::look().ground, Stroke::new(fit.len(2.0).max(1.0), kit::look().line));
    named(ui, rect, "stage", &format!("{} on the stage", subject.name));

    let mut at = y + scene + 46.0;
    let title = fit.title(&painter, middle, at, Align::Center, 58.0, width - 20.0, subject.name);
    named(ui, title, "stage-name", subject.name);
    at += 58.0;
    let more = fit.two_lines(&painter, middle, at, Align::Center, text, 26.0, kit::pal::text(), width - 30.0, subject.words);
    at += more + 36.0;

    let mut act = None;
    let mut mine = own(ui, "stage");
    if let Some((thing, best, shown, next)) = fins {
        let count = usize::from(kit::finish::MOST) + 1;
        let gap = 14.0_f32.min((width - count as f32 * SWATCH) / (count - 1) as f32);
        let all = count as f32 * SWATCH + (count - 1) as f32 * gap;
        for n in 0..=kit::finish::MOST {
            let name = kit::finish::name(n);
            let place = fit.rect(middle - all / 2.0 + f32::from(n) * (SWATCH + gap), at, SWATCH, SWATCH);
            let response = mine.interact(place, mine.scope_id().with(("swatch", n)), Sense::click());
            let on = trying.map_or(n == shown, |t| n == t);
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
            let painter = mine.painter();
            kit::finish::swatch(painter, place.shrink(place.width() * 0.17), n);
            // Those not bought yet stand back.
            if n > best {
                painter.rect_filled(place.shrink(place.width() * 0.17), 0.0, kit::look().ground.gamma_multiply(0.35));
            }
            if on {
                fit.card(painter, place, SWATCH / 2.0, 3.0, kit::accent(), 0.8);
            } else {
                let line = if response.hovered() { kit::accent() } else { kit::look().line };
                painter.circle_stroke(place.center(), place.width() / 2.0 - 1.0, Stroke::new(1.0, line));
            }
            if response.tip(name).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                if n <= best {
                    desk.igloo.update(|s| finishes::show(s, thing, n));
                    act = Some(Act::Try(None));
                } else {
                    act = Some(Act::Try(Some(n)));
                }
            }
        }
        at += SWATCH + 30.0;
        let says = match (trying, next) {
            (Some(t), Some((n, price))) if t == n => format!("{} · {}", kit::finish::name(n), price.short()),
            (Some(t), Some((n, _))) => format!("{}: {} comes first.", kit::finish::name(t), kit::finish::name(n)),
            (_, None) => format!("Finish: {} · Every finish is yours.", kit::finish::name(shown)),
            (None, Some((n, price))) => format!("Finish: {} · next, {}: {}", kit::finish::name(shown), kit::finish::name(n), price.short()),
        };
        let rect = fit.words(&painter, middle, at, Align::Center, text, 23.0, 0.0, kit::pal::text(), width, &says);
        named(ui, rect, "finish", &says);
        at += 32.0;
    }

    if subject.floe {
        let now = floe_color(desk.igloo.get(), &desk.dressed());
        let all = Glow::ALL.len() as f32 * 66.0 - 10.0;
        for (i, glow) in Glow::ALL.iter().enumerate() {
            let color = art::glow_color(*glow);
            let place = fit.rect(middle - all / 2.0 + i as f32 * 66.0, at, 56.0, 56.0);
            let response = mine.interact(place, mine.scope_id().with(("floe", i)), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, color == now, glow.label()));
            let painter = mine.painter();
            painter.circle_filled(place.center(), place.width() * 0.3, color);
            if color == now || response.hovered() {
                fit.card(painter, place, 28.0, 2.5, color, 0.7);
            }
            if response.tip(glow.label()).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                act = Some(Act::Floe(*glow));
            }
        }
        at += 72.0;
    }

    let wide = 420.0_f32.min(width - 20.0);
    let rect = fit.rect(middle - wide / 2.0, at, wide, BUY);
    let note = |mine: &mut egui::Ui, y: f32, words: String| {
        let rect = fit.words(mine.painter(), middle, y, Align::Center, text, 23.0, 0.0, kit::pal::muted(), width, &words);
        named(mine, rect, "stage-note", &words);
    };
    let wanted = fins.and_then(|(thing, _, _, next)| next.filter(|(n, _)| Some(*n) == trying).map(|next| (thing, next)));
    if let Some((thing, (n, cost))) = wanted {
        let name = kit::finish::name(n);
        let accessible = format!("Buy {name} · {}", cost.short());
        let words = format!("Make it {name}");
        let amount = cost.short();
        let parts = [Part::Words(&words), Part::Picture(Sticker::Shell, 30.0), Part::Words(&amount)];
        let short = cost.saturating_sub(desk.igloo.get().shells);
        let mut button = Button::lit(&accessible, &parts);
        button.enabled = short.is_zero();
        if fit.button(&mut mine, rect, &button).clicked() {
            desk.igloo.update(|s| finishes::buy_finish(s, thing));
            act = Some(Act::Try(None));
        }
        if !short.is_zero() {
            note(&mut mine, at + BUY + 24.0, format!("{} more to go.", short.short()));
        }
    } else if subject.owned {
        let parts = [Part::Words(subject.toggle)];
        if fit.button(&mut mine, rect, &Button::outline(subject.toggle, &parts, kit::accent())).clicked() {
            act = Some(Act::Toggle);
        }
    } else if !subject.on_stall {
        note(&mut mine, at + 30.0, "Not for sale this week. Back Monday.".to_owned());
    } else {
        let amount = subject.price.short();
        let accessible = format!("Buy · {amount} shells");
        let parts = [Part::Words("Buy"), Part::Picture(Sticker::Shell, 30.0), Part::Words(&amount)];
        let short = subject.price.saturating_sub(desk.igloo.get().shells);
        let mut button = Button::lit(&accessible, &parts);
        button.enabled = short.is_zero();
        if fit.button(&mut mine, rect, &button).clicked() {
            act = Some(Act::Buy);
        }
        if !short.is_zero() {
            // In full while it is a number anybody would read out.
            let left = if subject.price > Shells::from(u32::MAX) { short.short() } else { short.count() };
            note(&mut mine, at + BUY + 24.0, format!("{left} more to go."));
        }
    }
    (at + BUY + 56.0, act)
}
