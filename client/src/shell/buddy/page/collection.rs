//! The Collection tab: trophies and keepsakes on their shelves, the hats on
//! theirs, and the achievements, nearest first. Nothing is boxed but the hat
//! it wears.

use banada_ui::tip::Tip as _;
use banada_core::buddy::{Feat, Moment, Stage};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed, Hat},
    fit::{Arrangement, Fit, Sheet},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, CursorIcon, Rect, Sense};

use super::{
    super::{feats_shown, hats_shown},
    super::{growth, *},
    day_words, heading,
    shelves::{self, Art, Thing},
    Me,
};
use crate::shell::{games::room::shelf as trophies, wrapped::Shelf, Nav};

/// The trophies as things on a shelf, newest first.
fn trophy_things(holds: &[String]) -> Vec<Thing> {
    holds
        .iter()
        .filter_map(|word| {
            let (name, under) = trophies::named(word)?;
            Some(Thing { art: Art::Trophy(word.clone()), name: name.to_owned(), under: under.to_owned(), words: format!("{name}: {under}"), goes: None })
        })
        .collect()
}

/// Everything kept: the year's stamp and cards, what its moments left, Mr.
/// Walrus's ledger, what the group raised and the snow globes.
fn keepsakes(me: &Me, shelf: Shelf) -> Vec<Thing> {
    let thing = |art, name: &str, under: String, words: String| Thing { art, name: name.to_owned(), under, words, goes: None };
    let mut things = Vec::new();
    if shelf.founding {
        let words = "Founding friend, winter 2026: for everyone who was here before 2027.";
        things.push(thing(Art::Stamp, "Founding friend", "Winter 2026".into(), words.into()));
    }
    if shelf.winter {
        let mut winter = thing(Art::Year(2026), "The First Winter", "Open it again".into(), "The First Winter".into());
        winter.goes = Some(Nav::Keepsake);
        things.push(winter);
    }
    if let Some((year, days)) = shelf.running {
        let words = format!("Still being written: {} so far", kit::plural(days as usize, "day"));
        things.push(thing(Art::Year(year), "Still being written", format!("{} so far", kit::plural(days as usize, "day")), words));
    }
    for moment in Moment::reached(me.save.days, growth::total(&me.save)) {
        let day = me.save.memories.moments.iter().find(|m| m.kind == "moment" && m.detail == moment.word()).and_then(|m| day_words(&m.day));
        let words = day.as_ref().map_or_else(|| moment.label().to_owned(), |day| format!("{}, {day}", moment.label()));
        things.push(thing(Art::Moment(moment, me.dressed), moment.label(), day.unwrap_or_default(), words));
    }
    let bricks = &me.igloo.bricks;
    if let Some(day) = &bricks.book_closed {
        let day = day_words(day).unwrap_or_default();
        things.push(thing(Art::Ledger, "Mr. Walrus's ledger", day.clone(), format!("Mr. Walrus's ledger, {day}")));
    }
    let glow = art::glow_color(me.dressed.buddy.glow);
    for goal in &me.igloo.village.keepsakes {
        things.push(thing(Art::Goal(*goal, glow), goal.label(), "Built together".into(), format!("You helped raise {}.", goal.label())));
    }
    for globe in bricks.globes.iter().rev() {
        let landmarks = kit::plural(globe.landmarks as usize, "landmark");
        let with = if globe.friends.is_empty() { String::new() } else { format!(", with {}", globe.friends.join(", ")) };
        let words = format!("Winter {}: {landmarks}{with}", globe.night);
        let under = if globe.friends.is_empty() { landmarks } else { format!("With {}", globe.friends.join(" and ")) };
        let mut one = thing(Art::Globe, &format!("Winter {}", globe.night), under, words);
        one.goes = Some(Nav::Go(Page::Bricks));
        things.push(one);
    }
    things
}

/// A hat, as far as it has been won.
#[derive(PartialEq, Debug)]
enum HatState {
    Worn,
    /// Earned, and it can put it on.
    Earned,
    /// Earned, but it is still too small for hats.
    TooSmall,
    Locked,
}

fn hat_state(hat: Hat, save: &BuddySave, dressed: &Dressed) -> HatState {
    match () {
        _ if dressed.hat == Some(hat) => HatState::Worn,
        _ if !save.hats.contains(&hat) => HatState::Locked,
        _ if dressed.stage > Stage::Hatchling => HatState::Earned,
        _ => HatState::TooSmall,
    }
}

/// A hat's picture, and its place under the shelf's line.
const HAT: f32 = 126.0;
const HAT_LINE: f32 = 130.0;
const HAT_NAME: f32 = 28.0;
const HAT_NOTE: f32 = 58.0;
/// The room between hats.
const BETWEEN: f32 = 10.0;

/// What is written under one hat.
struct Said {
    note: &'static str,
    so_far: Option<String>,
}

fn said(hat: Hat, state: &HatState, me: &Me) -> Said {
    let count = growth::progress_with_visits(hat.feat(), &me.save, me.igloo).filter(|_| *state == HatState::Locked);
    let note = match state {
        HatState::Worn => "Wearing it",
        HatState::Earned => "Put it on",
        HatState::TooSmall => "Earned \u{b7} fits once it's grown",
        HatState::Locked => hat.todo(),
    };
    Said { note, so_far: count.map(|(have, need)| format!(" {have} of {need}")) }
}

/// The line under a hat's name, on as many lines as it takes to be read.
fn note(ui: &egui::Ui, fit: Fit, width: f32, state: &HatState, said: &Said) -> std::sync::Arc<egui::Galley> {
    let color = match state {
        HatState::Worn => kit::pal::mint(),
        HatState::Earned | HatState::TooSmall => kit::accent(),
        HatState::Locked => kit::pal::muted(),
    };
    let font = egui::FontId::new(fit.size(19.0), text(1.0).family);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = fit.len(width - 16.0);
    job.halign = egui::Align::Center;
    job.append(said.note, 0.0, egui::TextFormat::simple(font.clone(), color));
    if let Some(so_far) = &said.so_far {
        job.append(so_far, 0.0, egui::TextFormat::simple(font, kit::pal::amber()));
    }
    ui.painter().layout_job(job)
}

/// How tall hats `width` wide are, to the foot of their words.
fn hats_tall(ui: &egui::Ui, fit: Fit, width: f32, hats: &[Hat], me: &Me) -> f32 {
    let lines = hats.iter().map(|&hat| {
        let state = hat_state(hat, &me.save, &me.dressed);
        note(ui, fit, width, &state, &said(hat, &state, me)).size().y / fit.k
    });
    HAT_LINE + HAT_NOTE - 12.0 + lines.fold(0.0, f32::max) + 8.0
}

/// One hat in `rect` (units), standing on the shelf's line. True when it is to
/// be put on or taken off.
fn hat_tile(ui: &mut egui::Ui, fit: Fit, rect: Rect, hat: Hat, me: &Me) -> bool {
    let (x, y, w, h) = (rect.left(), rect.top(), rect.width(), rect.height());
    let state = hat_state(hat, &me.save, &me.dressed);
    let at = fit.rect(x, y, w, h);
    let can = matches!(state, HatState::Worn | HatState::Earned);
    let response = ui.interact(at, ui.scope_id().with(("hat", hat.word())), if can { Sense::click() } else { Sense::hover() });
    let painter = ui.painter().clone();
    let worn = state == HatState::Worn;
    if worn {
        let ring = w.min(300.0);
        fit.card(&painter, fit.rect(x + (w - ring) / 2.0, y - 8.0, ring, h + 12.0), 22.0, 2.5, kit::pal::mint(), 0.7);
    }
    let over = can && response.hovered();
    let lift = if over { 6.0 } else { 0.0 };
    let place = fit.rect(x + 12.0, y + 4.0 - lift, w - 24.0, HAT - 4.0);
    if state == HatState::Locked {
        // As the player's card draws one still to be won.
        art::paint_hat_shape(&painter, place, hat, kit::look().line.gamma_multiply(0.75));
    } else {
        art::paint_hat(&painter, place, hat, true);
    }
    let middle = x + w / 2.0;
    let name = if over { kit::accent() } else { kit::pal::text() };
    fit.words(&painter, middle, y + HAT_LINE + HAT_NAME, Align::Center, text_strong, 22.0, 0.0, name, w - 16.0, hat.label());
    let said = said(hat, &state, me);
    let galley = note(ui, fit, w, &state, &said);
    let line = galley.rows.first().map_or(0.0, |r| r.height());
    let color = kit::pal::muted();
    painter.galley(pos2(fit.pos(middle, 0.0).x, fit.pos(0.0, y + HAT_LINE + HAT_NOTE).y - line / 2.0), galley, color);
    let words = format!("{}: {}{}", hat.label(), said.note, said.so_far.unwrap_or_default());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, can, worn, &words));
    let response = response.tip(hat.how());
    can && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The achievements in the order shown: earned, then the nearest.
fn nearest_first(me: &Me) -> Vec<(Feat, f32)> {
    let mut all: Vec<(Feat, f32)> = feats_shown(&me.save.feats)
        .map(|feat| {
            let near = if me.save.feats.contains(&feat) {
                1.0
            } else {
                // Not yet given is not yet done, however far the count is.
                growth::progress_with_visits(feat, &me.save, me.igloo).map_or(0.0, |(have, need)| (have as f32 / need as f32).min(0.99))
            };
            (feat, near)
        })
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all
}

/// An achievement's name and how it is won, and the bar under them.
const NAME: f32 = 22.0;
const HOW: f32 = 19.0;
const UNDER_PICTURE: f32 = 82.0;

/// How tall achievements `width` wide are, with pictures `picture` tall.
fn achievement_tall(ui: &egui::Ui, fit: Fit, width: f32, picture: f32, all: &[(Feat, f32)]) -> f32 {
    let words = all.iter().map(|(feat, _)| {
        fit.second_line(ui.painter(), text_strong, NAME, width, feat.label()) + fit.second_line(ui.painter(), text, HOW, width, feat.short())
    });
    picture + UNDER_PICTURE + words.fold(0.0, f32::max)
}

/// One achievement in `rect` (units): picture over name over how it is won.
fn achievement(ui: &mut egui::Ui, fit: Fit, rect: Rect, picture: f32, feat: Feat, near: f32, me: &Me) {
    let (x, y, w, h) = (rect.left(), rect.top(), rect.width(), rect.height());
    let earned = near >= 1.0;
    let painter = ui.painter().clone();
    let at = fit.rect(x, y, w, h);
    art::paint_feat(&painter, fit.rect(x, y, w, picture), feat, near);
    let middle = x + w / 2.0;
    let name = match () {
        _ if earned => kit::pal::amber(),
        _ if near > 0.0 => kit::pal::text(),
        _ => kit::pal::text_body(),
    };
    let first = y + picture + 24.0;
    let more = fit.two_lines(&painter, middle, first, Align::Center, text_strong, NAME, name, w, feat.label());
    let lower = fit.two_lines(&painter, middle, first + 28.0 + more, Align::Center, text, HOW, kit::pal::muted(), w, feat.short());
    if !earned && near > 0.0 {
        let bar = w * 0.76;
        fit.progress(&painter, fit.rect(middle - bar / 2.0, first + 48.0 + more + lower, bar, 8.0), near, kit::accent());
    }
    let response = ui.interact(at, ui.scope_id().with(("feat", feat.word())), Sense::hover());
    let said = format!("{}: {}", feat.label(), if earned { "earned" } else { feat.short() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    let hint = match (growth::progress_with_visits(feat, &me.save, me.igloo), Hat::of(feat)) {
        (Some((have, need)), _) if !earned => format!("{have} of {need}"),
        (_, Some(hat)) => format!("Comes with a hat: {}", hat.label().to_lowercase()),
        _ => return,
    };
    response.tip(hint);
}

/// Where the first heading stands, and a shelf's picture, in units.
const HEAD_Y: f32 = 190.0;
const HEAD_Y_SMALL: f32 = 166.0;
const PICTURE: f32 = 140.0;
/// From a heading to what is under it, and from that to the next heading.
const UNDER_HEADING: f32 = 30.0;
const SECTION: f32 = 34.0;
/// Between the rows of achievements.
const ROWS: f32 = 14.0;

/// Returns what was chosen and how far down the page reaches, in units.
pub(super) fn show(buddy: &BuddyUi, ui: &mut egui::Ui, sheet: &Sheet, me: &Me, settings: &mut SettingsStore, shelf: Shelf) -> (Option<Nav>, f32) {
    let fit = sheet.fit;
    let (width, height) = (sheet.size.x, sheet.size.y);
    let small = sheet.arrangement == Arrangement::Small;
    let painter = ui.painter().clone();

    // What there is, and how much room it takes.
    let won = trophy_things(&buddy.talk.holds);
    let kept = keepsakes(me, shelf);
    let hats: Vec<Hat> = hats_shown(&me.save.hats).collect();
    let feats = nearest_first(me);
    let gap = 80.0;
    let half = (width - gap) / 2.0;
    // Half each, or by what stands on them where a half takes a second shelf.
    let crowded = !small && [won.len(), kept.len()].iter().any(|n| shelves::split(half, *n).1 > 1);
    let share = if crowded { (won.len() as f32 / (won.len() + kept.len()) as f32).clamp(0.35, 0.65) } else { 0.5 };
    let (won_wide, kept_wide) = if small { (width, width) } else { ((width - gap) * share, (width - gap) * (1.0 - share)) };
    let (won_words, kept_words) = (shelves::words(ui, fit, won_wide, &won), shelves::words(ui, fit, kept_wide, &kept));
    let won_tall = shelves::height(won_wide, won.len(), PICTURE, won_words);
    let kept_tall = shelves::height(kept_wide, kept.len(), PICTURE, kept_words);
    let shelf_tall = if small { won_tall + SECTION + UNDER_HEADING + kept_tall } else { won_tall.max(kept_tall) };

    let fits = (width / 145.0) as usize;
    let hat_columns = if fits >= hats.len() { hats.len() } else { fits.clamp(2, 4) };
    let hat_each = (width - BETWEEN * (hat_columns - 1) as f32) / hat_columns as f32;
    let hat_tall = hats_tall(ui, fit, hat_each, &hats, me);
    let hat_rows = hats.len().div_ceil(hat_columns);
    let hats_all = hat_rows as f32 * (hat_tall + 18.0) - 18.0;

    let columns = if small { ((width / 250.0) as usize).clamp(2, 4) } else { 8 };
    let each = (width - BETWEEN * (columns - 1) as f32) / columns as f32;
    let rows = feats.len().div_ceil(columns);
    let mut picture = 103.0;
    let least = achievement_tall(ui, fit, each, picture, &feats);

    // A taller window spreads it out.
    let head = if small { HEAD_Y_SMALL } else { HEAD_Y };
    let end = head + 3.0 * UNDER_HEADING + 2.0 * SECTION + shelf_tall + hats_all + rows as f32 * (least + ROWS) - ROWS;
    let spare = if small { 0.0 } else { (height - 26.0 - end).max(0.0) };
    let air = (spare * 0.25).min(44.0);
    picture += (spare * 0.08).min(34.0);
    let row_gap = ROWS + (spare * 0.06).min(20.0);
    let tall = achievement_tall(ui, fit, each, picture, &feats);

    // Trophies and keepsakes, side by side or one under the other.
    let top = head + air;
    let (kx, ky) = if small { (0.0, top + UNDER_HEADING + won_tall + SECTION) } else { (won_wide + gap, top) };
    heading(ui, fit, 0.0, top, kit::accent(), "Trophies");
    heading(ui, fit, kx, ky, kit::accent(), "Keepsakes");
    let mut nav = shelves::show(ui, fit, 0.0, top + UNDER_HEADING, won_wide, PICTURE, kit::pal::amber(), won, "Win a game with friends and it stands here.");
    let chosen = shelves::show(ui, fit, kx, ky + UNDER_HEADING, kept_wide, PICTURE, kit::pal::violet(), kept, "What you are given and build together is kept here.");
    nav = chosen.or(nav);
    let mut y = top + UNDER_HEADING + shelf_tall + SECTION + air;

    // Hats.
    heading(ui, fit, 0.0, y, kit::accent(), "Hats");
    let owned = Hat::ALL.iter().filter(|h| me.save.hats.contains(h)).count();
    fit.label(&painter, width, y, Align::Max, 16.0, kit::pal::muted(), &format!("{owned} of {}", hats.len()));
    y += UNDER_HEADING;
    for row in 0..hat_rows {
        painter.rect_filled(fit.rect(0.0, y + row as f32 * (hat_tall + 18.0) + HAT_LINE, width, 3.0), fit.len(1.5), kit::look().line);
    }
    let mut swap = None;
    for (i, &hat) in hats.iter().enumerate() {
        let at = pos2((i % hat_columns) as f32 * (hat_each + BETWEEN), y + (i / hat_columns) as f32 * (hat_tall + 18.0));
        if hat_tile(ui, fit, Rect::from_min_size(at, vec2(hat_each, hat_tall)), hat, me) {
            swap = Some(hat);
        }
    }
    if let Some(hat) = swap {
        crate::shell::games::swap_hat(settings, hat);
        ui.ctx().request_repaint();
    }
    y += hats_all + SECTION + air;

    // Achievements.
    heading(ui, fit, 0.0, y, kit::accent(), "Achievements");
    let of = format!("{} of {} won", me.save.feats.len(), feats.len());
    fit.label(&painter, width, y, Align::Max, 16.0, kit::pal::amber(), &of);
    y += UNDER_HEADING;
    for (i, &(feat, near)) in feats.iter().enumerate() {
        let at = pos2((i % columns) as f32 * (each + BETWEEN), y + (i / columns) as f32 * (tall + row_gap));
        achievement(ui, fit, Rect::from_min_size(at, vec2(each, tall)), picture, feat, near, me);
    }
    (nav, y + rows as f32 * (tall + row_gap) - row_gap)
}
