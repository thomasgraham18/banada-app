//! Today's points: how many are left, the slots they light, and a tile for
//! each thing that earns them. A tile goes to where it is done; the best one
//! to do next shines.

use banada_core::buddy::{Feat, DAY_POINTS, EXTRA_A_DAY};
use banada_ui::{
    self as kit,
    fit::{self, Fit},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, Align, CursorIcon, Rect, Sense, Shape, Stroke};

use super::{
    super::growth::{self, Help, Helps},
    super::shelved_page,
    figures, in_words, Me,
};
use crate::{
    games::save::IglooSave,
    services::{
        cuts::{cut, Cut},
        settings::BuddySave,
    },
    shell::{Nav, Page},
};

/// Every point a day can bring.
const DAY: u32 = DAY_POINTS + EXTRA_A_DAY;

/// One tile.
pub(super) struct Tile {
    title: &'static str,
    under: String,
    sticker: Sticker,
    points: u32,
    pub done: bool,
    goes: Option<Page>,
    /// The achievement doing it would finish.
    wins: Option<Feat>,
}

impl Tile {
    pub(super) fn points(&self) -> u32 {
        self.points
    }
}

/// The points still to be had today.
pub(super) fn to_go(save: &BuddySave) -> u32 {
    EXTRA_A_DAY.saturating_sub(save.today_extra)
}

/// "Ten to go today".
pub(super) fn title(save: &BuddySave) -> String {
    match to_go(save) {
        0 => "All done today".to_owned(),
        n => format!("{} to go today", in_words(n)),
    }
}

/// What the next one of this thing would finish: one achievement short of it.
fn wins(what: Helps, save: &BuddySave, igloo: &IglooSave) -> Option<Feat> {
    let short = |feat: Feat| {
        !save.feats.contains(&feat)
            && growth::progress_with_visits(feat, save, igloo)
                .is_some_and(|(have, need)| have + 1 == need)
    };
    let new = |feat: Feat| (!save.feats.contains(&feat)).then_some(feat);
    match what {
        Helps::Brought => short(Feat::ParcelService)
            .then_some(Feat::ParcelService)
            .or_else(|| new(Feat::Unpacked)),
        Helps::Tool => short(Feat::Handy)
            .then_some(Feat::Handy)
            .or_else(|| new(Feat::WeatherReport)),
        Helps::Hour => short(Feat::Marathon).then_some(Feat::Marathon),
        Helps::Visit => [Feat::OutVisiting, Feat::OpenDoor]
            .into_iter()
            .find(|f| short(*f)),
        Helps::TurnedUp | Helps::Pack | Helps::BuddyGame | Helps::CardHand | Helps::Slide => None,
    }
}

fn tile(help: &Help, save: &BuddySave, igloo: &IglooSave) -> Tile {
    let (title, under, sticker, goes) = match help.what {
        Helps::TurnedUp => ("You turned up", "Done", Sticker::Gate, None),
        Helps::Brought => (
            "Bring in an update",
            "Or a new pack",
            Sticker::PlaceDepot,
            Some(Page::Home),
        ),
        Helps::Pack => (
            "Play a pack",
            "For 10 minutes",
            Sticker::Hut,
            Some(Page::Home),
        ),
        Helps::Hour => (
            "Play for an hour",
            "Any game counts",
            Sticker::SnowFort,
            Some(Page::Home),
        ),
        Helps::BuddyGame => (
            "Play a buddy game",
            "For 3 minutes",
            Sticker::Holdem,
            Some(Page::GameNight),
        ),
        Helps::CardHand => (
            "Win a hand",
            "At Igloo 21",
            Sticker::Igloo21,
            Some(Page::Igloo21),
        ),
        Helps::Tool => (
            "Use a tool",
            "Check my PC, Repair",
            Sticker::Spyglass,
            Some(Page::CheckPc),
        ),
        Helps::Slide => (
            "Slide 100 m",
            "In Snow Run",
            Sticker::SnowRun,
            Some(Page::SnowRun),
        ),
        Helps::Visit => (
            "Go visiting",
            "Or get a visitor",
            Sticker::Mailbox,
            Some(Page::Home),
        ),
    };
    let done = help.done >= help.of.max(1);
    let wins = (!done).then(|| wins(help.what, save, igloo)).flatten();
    let under = match wins {
        Some(feat) => format!("Wins {}", feat.label()),
        None if done => "Done".to_owned(),
        None => under.to_owned(),
    };
    Tile {
        title,
        under,
        sticker,
        points: help.points,
        done,
        goes,
        wins,
    }
}

pub(super) fn all(save: &BuddySave, igloo: &IglooSave) -> Vec<Tile> {
    // Not what is put away or cut.
    let can = |help: &&Help| match help.what {
        Helps::Slide => !shelved_page(Page::SnowRun),
        Helps::Tool => !cut(Cut::PcChores),
        _ => true,
    };
    growth::helps(save)
        .iter()
        .filter(can)
        .map(|help| tile(help, save, igloo))
        .collect()
}

/// The one to do next: one that also wins something, else the most points.
/// None once the day is full.
pub(super) fn best(tiles: &[Tile], save: &BuddySave) -> Option<usize> {
    if to_go(save) == 0 {
        return None;
    }
    // The first of the equals.
    let open = tiles.iter().enumerate().rev().filter(|(_, t)| !t.done);
    open.max_by_key(|(_, t)| (t.wins.is_some(), t.points))
        .map(|(i, _)| i)
}

/// The script title with the count at the right, and what it is under it.
/// Units: `y` is the drawing's top of the block.
#[allow(clippy::too_many_arguments)]
pub(super) fn count(
    ui: &mut egui::Ui,
    fit: Fit,
    x: f32,
    y: f32,
    width: f32,
    size: f32,
    note: &str,
    me: &Me,
) {
    let painter = ui.painter().clone();
    let got = DAY - to_go(&me.save);
    let right = x + width;
    let of = figures(
        fit,
        &painter,
        right,
        y + 35.0,
        Align::Max,
        34.0,
        kit::pal::muted(),
        &format!(" / {DAY}"),
    );
    let got_at = fit.pos(0.0, 0.0).x;
    let got_right = (of.left() - got_at) / fit.k;
    let has = figures(
        fit,
        &painter,
        got_right,
        y + 35.0,
        Align::Max,
        34.0,
        kit::pal::text(),
        &got.to_string(),
    );
    let mut all = of.union(has);
    if !note.is_empty() {
        all = all.union(fit.text(
            &painter,
            right,
            y + 70.0,
            Align::Max,
            text,
            18.0,
            kit::pal::muted(),
            note,
        ));
    }
    let taken = (all.width() / fit.k + 30.0).max(200.0);
    fit.title(
        &painter,
        x + 6.0,
        y + size / 2.0 - 4.0,
        Align::Min,
        size,
        width - taken,
        &title(&me.save),
    );
    let response = ui.interact(all, ui.scope_id().with("day-count"), Sense::hover());
    let words = format!("{got} of {DAY} points today");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
    let name = &me.save.name;
    response.on_hover_text(format!(
        "Each thing counts once a day, and doing things adds up to {EXTRA_A_DAY} points a day. {name} never shrinks and has no streaks to lose."
    ));
}

/// The day as a long slot for turning up and ten short ones, lit by points;
/// those the best tile would light are marked.
#[allow(clippy::too_many_arguments)]
pub(super) fn slots(
    fit: Fit,
    painter: &egui::Painter,
    x: f32,
    y: f32,
    width: f32,
    tall: f32,
    save: &BuddySave,
    next: u32,
) {
    const FIRST: f32 = 180.0;
    let mint = kit::pal::mint();
    let round = fit.len(tall / 2.0);
    let lit = |rect: Rect| {
        fit::soft(
            painter,
            rect,
            round,
            mint.gamma_multiply(0.65 * kit::look().glow),
            fit.len(16.0),
            false,
        );
        painter.rect_filled(rect, round, mint);
    };
    lit(fit.rect(x, y, FIRST, tall));
    let each = (width - FIRST - 10.0) / EXTRA_A_DAY as f32;
    for i in 0..EXTRA_A_DAY {
        let rect = fit.rect(x + FIRST + 10.0 + i as f32 * each, y, each - 10.0, tall);
        if i < save.today_extra {
            lit(rect);
            continue;
        }
        let soon = i < save.today_extra + next;
        let color = if soon { mint } else { kit::look().line };
        dashed(
            painter,
            rect,
            round,
            Stroke::new(fit.len(1.5).max(1.0), color),
        );
    }
}

/// A dashed outline with round ends.
fn dashed(painter: &egui::Painter, rect: Rect, radius: f32, stroke: Stroke) {
    let r = radius.min(rect.height() / 2.0).min(rect.width() / 2.0);
    let quarter = std::f32::consts::FRAC_PI_2;
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), 3.0),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 1.0),
        (pos2(rect.left() + r, rect.top() + r), 2.0),
    ];
    let mut points: Vec<_> = corners
        .iter()
        .flat_map(|&(c, from)| {
            (0..=6).map(move |i| c + egui::Vec2::angled((from + i as f32 / 6.0) * quarter) * r)
        })
        .collect();
    points.push(points[0]);
    painter.extend(Shape::dashed_line(&points, stroke, 4.0, 3.0));
}

/// From this height a tile has its picture over the words.
const STACKED: f32 = 116.0;

/// One tile filling `rect` (units). Narrow ones put the picture over the
/// words. Returns where it goes when clicked.
pub(super) fn paint(
    ui: &mut egui::Ui,
    fit: Fit,
    rect: Rect,
    one: &Tile,
    best: bool,
) -> Option<Nav> {
    let (x, y, w, h) = (rect.left(), rect.top(), rect.width(), rect.height());
    let at = fit.rect(x, y, w, h);
    let goes = one.goes.filter(|_| !one.done);
    let sense = if goes.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(at, ui.scope_id().with(("help", one.title)), sense);
    let said = format!("{}: {}, +{}", one.title, one.under, one.points);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, goes.is_some(), &said));
    let painter = ui.painter().clone();
    let mint = kit::pal::mint();
    let line = if one.done || best || (goes.is_some() && response.hovered()) {
        mint
    } else {
        kit::look().line
    };
    fit.card(
        &painter,
        at,
        18.0,
        if best { 2.5 } else { 1.5 },
        line,
        if best { 1.0 } else { 0.0 },
    );
    let alpha = if one.done { 0.65 } else { 1.0 };
    let pose = kit::sprite::Pose {
        alpha,
        ..Default::default()
    };
    let white = kit::pal::text().gamma_multiply(alpha);
    let under = if one.done {
        mint.gamma_multiply(alpha)
    } else if best {
        kit::pal::text_body()
    } else {
        kit::pal::muted()
    };
    let picture = |ui: &egui::Ui, rect: Rect| {
        sticker::paint_in(
            ui.painter(),
            sticker::fitted(rect, one.sticker, 0.5),
            one.sticker,
            pose,
        )
    };
    if h >= STACKED {
        // From the foot up: words that need a second line take it from the picture.
        let room = w - 22.0;
        let lower = fit.second_line(&painter, text, 15.5, room, &one.under);
        let upper = lower + fit.second_line(&painter, text_strong, 18.0, room, one.title);
        picture(
            ui,
            fit.rect(x + 14.0, y + 10.0, 80.0_f32.min(w - 74.0), h - 72.0 - upper),
        );
        fit.two_lines(
            &painter,
            x + 14.0,
            y + h - 42.0 - upper,
            Align::Min,
            text_strong,
            18.0,
            white,
            room,
            one.title,
        );
        fit.two_lines(
            &painter,
            x + 14.0,
            y + h - 19.0 - lower,
            Align::Min,
            text,
            15.5,
            under,
            room,
            &one.under,
        );
    } else if w < 360.0 {
        picture(ui, fit.rect(x + 10.0, y + (h - 56.0) / 2.0, 56.0, 56.0));
        fit.words(
            &painter,
            x + 74.0,
            y + h / 2.0 - 10.0,
            Align::Min,
            text_strong,
            18.0,
            0.0,
            white,
            w - 74.0 - 48.0,
            one.title,
        );
        fit.words(
            &painter,
            x + 74.0,
            y + h / 2.0 + 16.0,
            Align::Min,
            text,
            15.5,
            0.0,
            under,
            w - 82.0,
            &one.under,
        );
    } else {
        picture(ui, fit.rect(x + 18.0, y + (h - 80.0) / 2.0, 84.0, 80.0));
        let room = w - 118.0 - 66.0;
        fit.words(
            &painter,
            x + 118.0,
            y + h / 2.0 - 12.0,
            Align::Min,
            text_strong,
            20.0,
            0.0,
            white,
            room,
            one.title,
        );
        fit.words(
            &painter,
            x + 118.0,
            y + h / 2.0 + 14.0,
            Align::Min,
            text,
            17.0,
            0.0,
            under,
            w - 130.0,
            &one.under,
        );
    }
    figures(
        fit,
        &painter,
        x + w - 16.0,
        y + 24.0,
        Align::Max,
        23.0,
        mint.gamma_multiply(alpha),
        &format!("+{}", one.points),
    );
    let go = goes.filter(|_| response.clicked()).map(Nav::Go);
    if goes.is_some() {
        response.on_hover_cursor(CursorIcon::PointingHand);
    }
    go
}
