//! The purse as it stands in a corner of a page: the shell with every digit of
//! your shells, the treats, and what has just happened to them. One painter for
//! the bar of places (a row) and the card tables' top row (lines under each
//! other). It takes the room it is given: a long number is written smaller,
//! never cut.

use banada_ui::{
    self as kit,
    fit::{self, LEAST_TEXT},
    roll::Rolled, sticker::Sticker,
};
use eframe::egui::{self, pos2, vec2, Color32, FontId, Galley, Pos2, Rect, Sense};
use std::sync::Arc;

use crate::games::{economy::Treat, save::IglooSave};

/// How the purse is written, in points.
pub(super) struct Sizes {
    /// The number's font as written with room to spare, and its least size.
    pub digits: FontId,
    pub least: f32,
    /// The small spaced capitals over and under the number, and their spacing.
    pub label: FontId,
    pub spacing: f32,
    /// The treats' counts.
    pub count: FontId,
    /// The heights of the shell and of the biggest treat.
    pub shell: f32,
    pub treat: f32,
    /// Between the shell and the number.
    pub gap: f32,
}

/// Where the purse goes.
pub(super) enum Room {
    /// One row in `0`, its right end against the right edge: what there is no
    /// room for is left out.
    Row(Rect),
    /// Lines under each other down from the top right corner `at`, `wide` at
    /// most. `low`: lines are shared, so that they stay few.
    Column { at: Pos2, wide: f32, low: bool },
}

/// Something about the purse: what was just won, or that it isn't used.
pub(super) type Note<'a> = Option<(&'a str, Color32)>;
/// The note of a table that takes neither shells nor treats.
pub(super) const UNUSED: &str = "not used here";

const PLAY_MONEY: &str = "Shells are play money: found and won here, never bought with real money.";
/// The treats and how tall each stands beside the biggest.
const TREATS: [(Treat, Sticker, f32, &str); 3] =
    [(Treat::Sardine, Sticker::Sardine, 0.76, "sardine"), (Treat::Salmon, Sticker::Salmon, 0.88, "salmon"), (Treat::Jelly, Sticker::Jelly, 1.0, "jelly")];

fn shell_wide(tall: f32) -> f32 {
    Sticker::Shell.size().x / Sticker::Shell.size().y * tall
}

/// The least width the purse asks for: the shell and every digit at full size.
pub(super) fn wants(ui: &egui::Ui, sizes: &Sizes, save: &IglooSave) -> f32 {
    let number = ui.painter().layout_no_wrap(kit::roll::digits(save.shown()), sizes.digits.clone(), Color32::WHITE);
    shell_wide(sizes.shell) + sizes.gap + number.size().x
}

/// The least width a low column asks for: the number's name beside the treats
/// too, or it takes a line of its own.
pub(super) fn wants_low(ui: &egui::Ui, sizes: &Sizes, save: &IglooSave) -> f32 {
    let name = save.shown().name().map_or(0.0, |_| {
        let galley = ui.painter().layout_job(kit::spaced_job(&save.shown().words_steady().to_uppercase(), sizes.label.clone(), Color32::WHITE, sizes.spacing));
        galley.size().x + 2.0 * sizes.gap + 1.0
    });
    wants(ui, sizes, save).max(name + Treats::lay(ui, sizes, save).wide())
}

/// One line of the purse's capitals or sentences, no wider than `room`.
fn line(ui: &egui::Ui, sizes: &Sizes, room: f32, words: &str, color: Color32) -> Arc<Galley> {
    fit::line(ui.painter(), room, LEAST_TEXT, sizes.label.clone(), sizes.spacing, color, words)
}

/// `galley` with its top right at `at`. Returns where it went.
fn against(ui: &egui::Ui, at: Pos2, galley: Arc<Galley>) -> Rect {
    let rect = Rect::from_min_size(pos2(at.x - galley.size().x, at.y), galley.size());
    ui.painter().galley(rect.min, galley, kit::pal::muted());
    rect
}

/// The treats side by side.
struct Treats {
    counts: [(Arc<Galley>, u32); 3],
    /// Between a picture and its count, and between two treats.
    near: f32,
    apart: f32,
    tall: f32,
}

impl Treats {
    fn lay(ui: &egui::Ui, sizes: &Sizes, save: &IglooSave) -> Treats {
        let counts = TREATS.map(|(treat, ..)| {
            let n = treat.count(save);
            let color = if n > 0 { kit::pal::text() } else { kit::pal::muted() };
            (ui.painter().layout_no_wrap(n.to_string(), sizes.count.clone(), color), n)
        });
        Treats { counts, near: sizes.treat * 0.24, apart: sizes.treat * 0.47, tall: sizes.treat }
    }

    fn picture(&self, i: usize) -> egui::Vec2 {
        let (_, what, share, _) = TREATS[i];
        vec2(what.size().x / what.size().y, 1.0) * self.tall * share
    }

    fn wide(&self) -> f32 {
        let each: f32 = (0..3).map(|i| self.picture(i).x + self.near + self.counts[i].0.size().x).sum();
        each + 2.0 * self.apart
    }

    /// From `left` on, their middles at `middle`.
    fn paint(self, ui: &mut egui::Ui, left: f32, middle: f32) {
        let mut x = left;
        for (i, (&(_, what, _, name), (count, n))) in TREATS.iter().zip(&self.counts).enumerate() {
            let size = self.picture(i);
            let picture = Rect::from_min_size(pos2(x, middle - size.y / 2.0), size);
            let alpha = if *n > 0 { 1.0 } else { 0.4 };
            kit::sticker::paint_in(ui.painter(), picture, what, kit::sprite::Pose { alpha, ..Default::default() });
            let at = pos2(picture.right() + self.near, middle - count.size().y / 2.0);
            ui.painter().galley(at, count.clone(), kit::pal::text());
            x = at.x + count.size().x + self.apart;
            let place = Rect::from_min_max(picture.min, pos2(x - self.apart, picture.max.y));
            let response = ui.interact(place, ui.scope_id().with(("purse-treat", name)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, kit::plural(*n as usize, name)));
            response.on_hover_text(PLAY_MONEY);
        }
    }
}

/// The shell, `middle` high, left of the number at `number`, and the number's
/// words for screen readers, tests and the pointer over `all`.
fn counted(ui: &mut egui::Ui, sizes: &Sizes, shells: &Rolled, number: Rect, middle: f32, all: Rect) {
    let size = vec2(shell_wide(sizes.shell), sizes.shell);
    let shell = Rect::from_min_size(pos2(all.left(), middle - size.y / 2.0), size);
    kit::sticker::paint_in(ui.painter(), shell, Sticker::Shell, Default::default());
    let words = format!("Your shells: {}", shells.text);
    let response = ui.interact(all.union(number).union(shell), ui.scope_id().with("purse-shells"), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
    response.on_hover_text(shells.name.as_ref().map_or_else(|| PLAY_MONEY.to_owned(), |name| format!("{name} shells\n{PLAY_MONEY}")));
}

/// Draw the purse of `save` in `room`. Returns where it lies.
pub(super) fn paint(ui: &mut egui::Ui, room: Room, sizes: &Sizes, save: &IglooSave, note: Note) -> Rect {
    let shells = kit::roll::roll(ui.ctx(), egui::Id::unique("purse shells"), save.shown());
    match room {
        Room::Row(rect) => {
            row(ui, rect, sizes, &shells, save, note);
            rect
        }
        Room::Column { at, wide, low } => column(ui, at, wide, low, sizes, &shells, save, note),
    }
}

/// Note, treats, shell, then "Your shells" over the number.
fn row(ui: &mut egui::Ui, rect: Rect, sizes: &Sizes, shells: &Rolled, save: &IglooSave, note: Note) {
    let (right, middle) = (rect.right(), rect.center().y);
    let shell = shell_wide(sizes.shell);
    let treats = Treats::lay(ui, sizes, save);
    // Twice the space before the shell.
    let treats_all = treats.wide() + sizes.gap * 2.6;
    let treats = (wants(ui, sizes, save) + treats_all <= rect.width()).then_some(treats);
    let treats_all = treats.as_ref().map_or(0.0, |_| treats_all);
    let room = (rect.width() - shell - sizes.gap - treats_all).max(0.0);
    let laid = shells.lay(ui.painter(), room, &sizes.digits, sizes.least, 0.0);

    // The note goes in front; with no room there, in the label's place.
    let used = shell + sizes.gap + laid.size.x + treats_all;
    let beside = note.map(|(words, color)| (ui.painter().layout_no_wrap(words.to_owned(), sizes.count.clone(), color), color));
    let beside = beside.filter(|(g, _)| used + sizes.gap + g.size().x <= rect.width());
    let (over, color) = match (note, &beside) {
        (Some(note), None) => note,
        _ => ("YOUR SHELLS", kit::pal::muted()),
    };
    let label = line(ui, sizes, rect.width() - shell - sizes.gap, over, color);
    let between = sizes.gap * 0.3;
    let top = middle - (label.size().y + between + laid.size.y) / 2.0;
    let block = laid.size.x.max(label.size().x);
    let number = Rect::from_min_size(pos2(right - laid.size.x, top + label.size().y + between), laid.size);
    against(ui, pos2(right, top), label);
    shells.paint(ui.painter(), &laid, number, true, kit::pal::warm_white());
    let left = right - block - sizes.gap - shell;
    counted(ui, sizes, shells, number, middle, Rect::from_min_max(pos2(left, top), pos2(right, number.bottom())));

    let mut x = left;
    if let Some(treats) = treats {
        x -= treats_all;
        treats.paint(ui, x + sizes.gap, middle);
    }
    if let Some((galley, color)) = beside {
        ui.painter().galley(pos2(x - sizes.gap - galley.size().x, middle - galley.size().y / 2.0), galley, color);
    }
}

/// "Your shells", the shell and number, the number's name, then the treats.
#[allow(clippy::too_many_arguments)]
fn column(ui: &mut egui::Ui, at: Pos2, wide: f32, low: bool, sizes: &Sizes, shells: &Rolled, save: &IglooSave, note: Note) -> Rect {
    let right = at.x;
    // Low: the note takes the label's place.
    let (over, color) = match (low, note) {
        (true, Some(note)) => note,
        _ => ("Your shells", kit::pal::muted()),
    };
    let label = line(ui, sizes, wide, &over.to_uppercase(), color);
    let mut all = against(ui, at, label);
    let mut y = all.bottom();

    let shell = shell_wide(sizes.shell);
    let laid = shells.lay(ui.painter(), (wide - shell - sizes.gap).max(1.0), &sizes.digits, sizes.least, 0.0);
    let number = Rect::from_min_size(pos2(right - laid.size.x, y), laid.size);
    shells.paint(ui.painter(), &laid, number, true, kit::pal::warm_white());
    let left = number.left() - sizes.gap - shell;
    counted(ui, sizes, shells, number, number.center().y, Rect::from_min_max(pos2(left, number.top()), number.max));
    all |= Rect::from_min_max(pos2(left, number.top()), number.max);
    y = number.bottom();

    // Low: the number's name shares the treats' line.
    let name = shells.name.as_ref().map(|n| n.to_uppercase());
    if let (false, Some(name)) = (low, &name) {
        let galley = line(ui, sizes, wide, name, kit::pal::muted());
        let name = against(ui, pos2(right, y), galley);
        all |= name;
        y = name.bottom();
    }
    // Nothing about treats where they can't be used: the note stands there.
    if let (false, Some((words, color))) = (low, note.filter(|n| n.0.starts_with(UNUSED))) {
        let galley = line(ui, sizes, wide, &words.to_uppercase(), color);
        return all | against(ui, pos2(right, y), galley);
    }
    let treats = Treats::lay(ui, sizes, save);
    let (treats_wide, middle) = (treats.wide(), y + 1.0 + sizes.treat / 2.0);
    let under = middle + sizes.treat / 2.0;
    treats.paint(ui, right - treats_wide, middle);
    all |= Rect::from_min_max(pos2(right - treats_wide, y), pos2(right, under));

    // Beside the treats where it fits, else under them.
    let more = match (low, &name, note) {
        (true, Some(name), _) => Some((name.clone(), kit::pal::muted())),
        (false, _, Some((words, color))) => Some((words.to_uppercase(), color)),
        _ => None,
    };
    let Some((words, color)) = more else { return all };
    let beside = wide - treats_wide - 2.0 * sizes.gap;
    let one = ui.painter().layout_job(kit::spaced_job(&words, sizes.label.clone(), color, sizes.spacing)).size().x;
    let galley = line(ui, sizes, if one <= beside { beside } else { wide }, &words, color);
    let at = if one <= beside { pos2(right - treats_wide - 2.0 * sizes.gap, middle - galley.size().y / 2.0) } else { pos2(right, under) };
    all | against(ui, at, galley)
}

