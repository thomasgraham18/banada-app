//! The purse as it stands in a corner of a page: the shell with every digit of
//! your shells (a click writes them as 46.4 billion), the treats, and what has just
//! happened to them. One painter for
//! the bar of places (a row) and the card tables' top row (lines under each
//! other). It takes the room it is given: a long number is written smaller,
//! never cut.

use banada_ui::tip::Tip as _;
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
    [(Treat::Sardine, Sticker::Sardine, 1.0, "sardine"), (Treat::Salmon, Sticker::Salmon, 1.0, "salmon"), (Treat::Jelly, Sticker::Jelly, 1.0, "jelly")];

fn shell_wide(tall: f32) -> f32 {
    Sticker::Shell.size().x / Sticker::Shell.size().y * tall
}

/// The least width the purse asks for: the shell and, at full size, the wider
/// of the number and the words over it.
pub(super) fn wants(ui: &egui::Ui, sizes: &Sizes, save: &IglooSave) -> f32 {
    let number = ui.painter().layout_no_wrap(kit::roll::widest(save.shown()), sizes.digits.clone(), Color32::WHITE);
    shell_wide(sizes.shell) + sizes.gap + number.size().x.max(line(ui, sizes, f32::INFINITY, "YOUR SHELLS", Color32::WHITE).size().x)
}

/// The width the whole row takes: the number and the treats beside it.
pub(super) fn whole(ui: &egui::Ui, sizes: &Sizes, save: &IglooSave) -> f32 {
    wants(ui, sizes, save) + before(sizes, &Treats::lay(ui, sizes, save))
}

/// What the treats add to the row: twice the space before the shell.
fn before(sizes: &Sizes, treats: &Treats) -> f32 {
    treats.wide() + sizes.gap * 2.6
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
    hidden: bool,
}

impl Treats {
    fn lay(ui: &egui::Ui, sizes: &Sizes, save: &IglooSave) -> Treats {
        let counts = TREATS.map(|(treat, ..)| {
            let n = treat.count(save);
            let color = if n > 0 { kit::pal::text() } else { kit::pal::muted() };
            (ui.painter().layout_no_wrap(n.to_string(), sizes.count.clone(), color), n)
        });
        // A playtest's guest is shown nothing they can't come by.
        let hidden = crate::shell::playtest::guest(ui.ctx());
        Treats { counts, near: sizes.treat * 0.24, apart: sizes.treat * 0.47, tall: sizes.treat, hidden }
    }

    fn picture(&self, i: usize) -> egui::Vec2 {
        let (_, what, share, _) = TREATS[i];
        vec2(what.size().x / what.size().y, 1.0) * self.tall * share
    }

    fn wide(&self) -> f32 {
        if self.hidden {
            return 0.0;
        }
        let each: f32 = (0..3).map(|i| self.picture(i).x + self.near + self.counts[i].0.size().x).sum();
        each + 2.0 * self.apart
    }

    /// From `left` on, their middles at `middle`.
    fn paint(self, ui: &mut egui::Ui, left: f32, middle: f32) {
        if self.hidden {
            return;
        }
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
            response.tip(PLAY_MONEY);
        }
    }
}

/// The least width it is still itself in: the words over the number, beside
/// the shell.
pub(super) fn least(ui: &egui::Ui, sizes: &Sizes) -> f32 {
    shell_wide(sizes.shell) + sizes.gap + line(ui, sizes, f32::INFINITY, "YOUR SHELLS", Color32::WHITE).size().x
}

/// The shell, `middle` high, left of the number at `number`, and the number's
/// words for screen readers, tests and the pointer over `all`.
fn counted(ui: &mut egui::Ui, sizes: &Sizes, shells: &Rolled, number: Rect, middle: f32, left: f32, all: Rect) {
    let size = vec2(shell_wide(sizes.shell), sizes.shell);
    let shell = Rect::from_min_size(pos2(left, middle - size.y / 2.0), size);
    kit::sticker::paint_in(ui.painter(), shell, Sticker::Shell, Default::default());
    let words = format!("Your shells: {}", shells.text);
    let response = ui.interact(all.union(number).union(shell), ui.scope_id().with("purse-shells"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
    if response.clicked() {
        kit::roll::switch(ui.ctx());
    }
    let hint = kit::roll::hint(ui.ctx());
    let about = shells.name.as_ref().map_or_else(|| PLAY_MONEY.to_owned(), |name| format!("{name} shells\n{PLAY_MONEY}"));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).tip(format!("{about}\n{hint}"));
}

/// Draw the purse of `save` in `room`. Returns where it lies.
pub(super) fn paint(ui: &mut egui::Ui, room: Room, sizes: &Sizes, save: &IglooSave, note: Note) -> Rect {
    let shells = kit::roll::roll(ui.ctx(), egui::Id::unique("purse shells"), save.shown());
    match room {
        Room::Row(rect) => {
            row(ui, rect, sizes, &shells, save, note);
            rect
        }
        Room::Column { at, wide, low } => column(ui, at, wide, low, sizes, &shells, note),
    }
}

/// The note on a purse that isn't the player's: it takes "Your shells"' place.
pub const PRACTICE: &str = "practice";

/// Note, treats, shell, then "Your shells" over the number.
fn row(ui: &mut egui::Ui, rect: Rect, sizes: &Sizes, shells: &Rolled, save: &IglooSave, note: Note) {
    let (right, middle) = (rect.right(), rect.center().y);
    let shell = shell_wide(sizes.shell);
    let treats = Treats::lay(ui, sizes, save);
    let treats_all = before(sizes, &treats);
    // They stay as long as the number can be read beside them, written smaller.
    let least = ui.painter().layout_no_wrap(kit::roll::widest(save.shown()), FontId::new(sizes.least, sizes.digits.family.clone()), Color32::WHITE);
    let treats = (shell + sizes.gap + least.size().x + treats_all <= rect.width()).then_some(treats);
    let treats_all = treats.as_ref().map_or(0.0, |_| treats_all);
    let room = (rect.width() - shell - sizes.gap - treats_all).max(0.0);
    let laid = shells.lay(ui.painter(), room, &sizes.digits, sizes.least, 0.0);

    // The note goes in front; with no room there, in the label's place.
    let own = note.filter(|n| n.0 == PRACTICE);
    let note = note.filter(|_| own.is_none());
    let used = shell + sizes.gap + laid.keep + treats_all;
    let beside = note.map(|(words, color)| (ui.painter().layout_no_wrap(words.to_owned(), sizes.count.clone(), color), color));
    let beside = beside.filter(|(g, _)| used + sizes.gap + g.size().x <= rect.width());
    let (over, color) = match (own.or(note), &beside) {
        (Some(note), None) => note,
        _ => ("YOUR SHELLS", kit::pal::muted()),
    };
    let over = over.to_uppercase();
    let label = line(ui, sizes, rect.width() - shell - sizes.gap, &over, color);
    let between = sizes.gap * 0.3;
    let top = middle - (label.size().y + between + laid.size.y) / 2.0;
    let label_wide = label.size().x;
    let block = laid.size.x.max(label_wide);
    let number = Rect::from_min_size(pos2(right - laid.size.x, top + label.size().y + between), laid.size);
    against(ui, pos2(right, top), label);
    shells.paint(ui.painter(), &laid, number, true, kit::pal::warm_white());
    let left = right - block - sizes.gap - shell;
    // What stands beside it keeps clear of the widest it is written, so that
    // a click on the total moves nothing.
    let kept = right - laid.keep.max(label_wide) - sizes.gap - shell;
    counted(ui, sizes, shells, number, middle, left, Rect::from_min_max(pos2(kept, top), pos2(right, number.bottom())));

    let mut x = kept;
    if let Some(treats) = treats {
        x -= treats_all;
        treats.paint(ui, x + sizes.gap, middle);
    }
    if let Some((galley, color)) = beside {
        ui.painter().galley(pos2(x - sizes.gap - galley.size().x, middle - galley.size().y / 2.0), galley, color);
    }
}

/// "Your shells", the shell and number, then the note.
#[allow(clippy::too_many_arguments)]
fn column(ui: &mut egui::Ui, at: Pos2, wide: f32, low: bool, sizes: &Sizes, shells: &Rolled, note: Note) -> Rect {
    let right = at.x;
    // Low: the note takes the label's place.
    let own = note.filter(|n| n.0 == PRACTICE);
    let note = note.filter(|_| own.is_none());
    let (over, color) = match (own.or(note.filter(|_| low)), low) {
        (Some(note), _) => note,
        _ => ("Your shells", kit::pal::muted()),
    };
    let label = line(ui, sizes, wide, &over.to_uppercase(), color);
    let mut all = against(ui, at, label);
    let y = all.bottom();

    let shell = shell_wide(sizes.shell);
    let laid = shells.lay(ui.painter(), (wide - shell - sizes.gap).max(1.0), &sizes.digits, sizes.least, 0.0);
    let number = Rect::from_min_size(pos2(right - laid.size.x, y), laid.size);
    shells.paint(ui.painter(), &laid, number, true, kit::pal::warm_white());
    let left = number.left() - sizes.gap - shell;
    let kept = right - laid.keep - sizes.gap - shell;
    let whole = Rect::from_min_max(pos2(kept, number.top()), number.max);
    counted(ui, sizes, shells, number, number.center().y, left, whole);
    all |= whole;
    let y = number.bottom();

    // The number's name is on the pointer; treats show where they can be bet.
    let Some((words, color)) = note.filter(|_| !low) else { return all };
    let galley = line(ui, sizes, wide, &words.to_uppercase(), color);
    all | against(ui, pos2(right, y), galley)
}

