//! Levels: the page, and the emblem that stands for one beside a name. The
//! rules are in `crate::games::levels`.

use banada_ui::tip::Tip as _;
use banada_core::{
    buddy::Standing,
    ranks::{self, Branch, Envelope},
    shells::Shells,
};
use banada_ui::badge::{self, Badge};
use eframe::egui::{FontId, Galley};
use std::sync::Arc;

mod mountain;
mod page;
mod scene;

use super::*;
use crate::games::levels::{self as rules, Rank, PRESTIGES, TOP};

/// What `standing` is ranked as.
pub(in crate::shell) fn rank_of(standing: &Standing) -> Rank {
    Rank { level: standing.level, prestige: standing.prestige, master: standing.master }
}

/// The number said beside the emblem: after the last prestige, the levels
/// counted since.
fn number(rank: &Rank) -> u32 {
    if rank.is_master() { rank.master } else { rank.level() }
}

/// "Level 23", "Prestige 4 · Level 23", "Prestige Master, 187 levels".
pub(in crate::shell) fn words(standing: &Standing) -> String {
    let r = rank_of(standing);
    match () {
        _ if r.is_master() => format!("Prestige Master, {}", kit::plural(r.master as usize, "level")),
        _ if r.prestige() > 0 => format!("Prestige {} · Level {}", r.prestige(), r.level()),
        _ => format!("Level {}", r.level()),
    }
}

/// The badge of `standing`, as large as fits `rect` (`banada_ui::badge`).
/// `number`: the level in its foot, for where nothing beside it says it.
pub(in crate::shell) fn emblem(painter: &Painter, rect: Rect, standing: &Standing, branch: Branch, number: bool) {
    let said = number.then(|| self::number(&rank_of(standing)));
    badge::paint(painter, rect, Badge::of(standing, branch), said);
}

/// The space between a rank and the name it stands before.
const GAP: f32 = 5.0;

/// What stands before a friend's buddy's name: the rank as it is said, or,
/// once an envelope is opened, a black bar. Ask `width` first: a name is
/// never cut to make room for its rank.
pub(in crate::shell) struct RankMark {
    word: Arc<Galley>,
    /// Classified: the unit its bar tells of.
    unit: Option<&'static str>,
    color: Color32,
}

pub(in crate::shell) fn rank_mark(painter: &Painter, branch: Branch, standing: &Standing, font: FontId, color: Color32) -> RankMark {
    let unit = standing.envelope.filter(|_| rank_of(standing).is_master()).map(|e| e.unit(branch));
    // The bar is about five letters long.
    let word = if unit.is_some() { "nnnnn" } else { branch.spoken(ranks::level_of(standing)) };
    RankMark { word: painter.layout_no_wrap(word.to_owned(), font, color), unit, color }
}

impl RankMark {
    /// With the space after it.
    pub fn width(&self) -> f32 {
        self.word.size().x + GAP
    }

    /// Returns the bar, if it is one, for `classified_hover`.
    pub fn paint(&self, painter: &Painter, left_middle: Pos2) -> Option<(Rect, &'static str)> {
        let size = self.word.size();
        let Some(unit) = self.unit else {
            painter.galley(left_middle - vec2(0.0, size.y / 2.0), self.word.clone(), self.color);
            return None;
        };
        let bar = Rect::from_min_size(left_middle - vec2(0.0, size.y * 0.36), vec2(size.x, size.y * 0.72));
        classified_bar(painter, bar);
        Some((bar, unit))
    }
}

/// Black, with a faint edge so that it shows on a dark ground too.
fn classified_bar(painter: &Painter, bar: Rect) {
    painter.rect_filled(bar, 0, Color32::BLACK);
    painter.rect_stroke(bar, 0, Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.6)), egui::StrokeKind::Inside);
}

/// What pointing at a black bar says. Call it after whatever lies under it.
pub(in crate::shell) fn classified_hover(ui: &egui::Ui, bar: Option<(Rect, &'static str)>) {
    let Some((rect, unit)) = bar else { return };
    let words = format!("Rank: classified. {unit}");
    let response = ui.interact(rect, ui.scope_id().with(("classified", rect.left() as i32, rect.top() as i32)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words.clone()));
    response.tip(words);
}

/// The emblem (`size` across) and the level beside a name. Returns how wide
/// it is; `rank_tag_width` says so beforehand. `branch`: `None` where nobody
/// knows their buddy.
pub(in crate::shell) fn rank_tag(painter: &Painter, left_middle: Pos2, size: f32, standing: &Standing, branch: Option<Branch>) -> f32 {
    let rank = rank_of(standing);
    let badge = branch.map_or(Badge::new(standing.prestige, standing.level), |branch| Badge::of(standing, branch));
    badge::paint(painter, Rect::from_min_size(left_middle - vec2(0.0, size / 2.0), Vec2::splat(size)), badge, None);
    let galley = painter.layout_no_wrap(number(&rank).to_string(), mono(size * 0.55), kit::pal::text());
    let wide = size + 3.0 + galley.size().x;
    painter.galley(pos2(left_middle.x + size + 3.0, left_middle.y - galley.size().y / 2.0), galley, kit::pal::text());
    wide
}

pub(in crate::shell) fn rank_tag_width(painter: &Painter, size: f32, standing: &Standing) -> f32 {
    let galley = painter.layout_no_wrap(number(&rank_of(standing)).to_string(), mono(size * 0.55), kit::pal::text());
    size + 3.0 + galley.size().x
}

#[derive(Default)]
pub struct Levels {
    /// The page asks "really?" before a prestige.
    confirming: bool,
    /// A buy that takes most of the shells is being asked about; `Some(true)`
    /// when "Buy one level" was pressed, `Some(false)` for "as many as I can".
    buying: Option<bool>,
    /// Mr. Walrus's two envelopes, while a Master is at them.
    scene: scene::Envelopes,
    /// The level the slider looks ahead to, and when it was last moved.
    peek: Option<(u32, f64)>,
    /// The buddy's way up the mountain.
    climb: mountain::Climb,
}

impl Levels {
    pub fn left(&mut self) {
        (self.confirming, self.buying) = (false, None);
        self.scene = Default::default();
        self.peek = None;
        self.climb = Default::default();
    }
}

#[cfg(debug_assertions)]
impl Levels {
    /// `level-<n>`, `prestige-<n>`, `master-<n>`, `level-confirm` and, for a
    /// Master, `envelopes` (past his words), `envelope-ask`, `envelope-maple`
    /// or `envelope-eagle` in
    /// `BANADA_BUDDY_PREVIEW`: a rank for a picture, with shells to spend.
    pub fn preview(&mut self, words: &[&str], igloo: &mut Igloo) -> bool {
        let number = |key: &str| words.iter().find_map(|w| w.strip_prefix(key)?.parse::<u32>().ok());
        let (level, prestige, master) = (number("level-"), number("prestige-"), number("master-"));
        let confirm = words.contains(&"level-confirm");
        if level.is_none() && prestige.is_none() && master.is_none() && !confirm {
            return false;
        }
        igloo.update(|s| {
            s.rank = Rank { level: if confirm { TOP } else { level.unwrap_or(1) }, prestige: prestige.unwrap_or(if master.is_some() { PRESTIGES } else { 0 }), master: master.unwrap_or(0) };
            s.shells = Shells::from(40_000u32).max(s.shells);
            s.envelope = [("envelope-maple", Envelope::Maple), ("envelope-eagle", Envelope::Eagle)].into_iter().find(|(word, _)| words.contains(word)).map(|(_, e)| e);
        });
        self.scene = scene::Envelopes::preview(words);
        self.confirming = confirm;
        self.peek = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::Species;

    #[test]
    fn the_words_for_a_rank() {
        let of = |level, prestige, master| words(&Standing { level, prestige, master, ..Standing::default() });
        assert_eq!([of(23, 0, 0), of(1, 4, 0), of(1, 10, 187)], ["Level 23", "Prestige 4 · Level 1", "Prestige Master, 187 levels"]);
    }

    #[test]
    fn what_stands_before_a_name() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let mark = |species, standing: Standing| rank_mark(ui.painter(), Branch::of(species), &standing, text_strong(14.0), Color32::WHITE);
            let at = |level, prestige, envelope| Standing { level, prestige, envelope, ..Standing::default() };
            let chief = mark(Species::Kraken, at(14, 0, None));
            assert_eq!((chief.word.text(), chief.unit), ("Chief", None));
            assert_eq!(mark(Species::Fox, at(1, 10, None)).word.text(), "General", "a Master");
            let secret = mark(Species::Owl, at(1, 10, Some(Envelope::Eagle)));
            assert_eq!(secret.unit, Some("160th SOAR"));
            // No envelope counts before Master.
            assert_eq!(mark(Species::Owl, at(5, 9, Some(Envelope::Eagle))).unit, None);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn every_emblem_and_the_page_draw() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut settings = super::super::tests::settings();
        let mut notes = Notifications::default();
        let mut igloo = Igloo::open(None, "test");
        for prestige in 0..=PRESTIGES {
            for (size, number, shapes) in [(20.0, true, 1), (160.0, true, 2), (160.0, false, 1)] {
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    let standing = Standing { level: 50, prestige, master: 12_345, ..Standing::default() };
                    emblem(ui.painter(), Rect::from_min_size(Pos2::ZERO, Vec2::splat(size)), &standing, Branch::Army, number);
                });
                out.textures_delta.clear();
                assert_eq!(out.shapes.len(), shapes, "{prestige} {size} {number}");
            }
        }
        let mut page = Levels::default();
        for words in [vec!["level-1"], vec!["level-23", "prestige-4"], vec!["level-confirm", "prestige-9"], vec!["master-187"], vec!["master-3"], vec!["master-3", "envelopes"], vec!["master-3", "envelope-ask"], vec!["master-123456789", "envelope-eagle"]] {
            page.preview(&words, &mut igloo);
            for size in [vec2(700.0, 600.0), vec2(1280.0, 800.0)] {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
                    page.show(ui, &mut desk);
                });
                out.textures_delta.clear();
                assert!(out.shapes.len() > 10, "{words:?}");
            }
        }
    }

    #[test]
    fn levels_fits_every_window() {
        let mut settings = super::super::tests::settings();
        settings.update(|s| s.buddy.name = "Wwwwwwwwwwwwwwwwwwww".into());
        let mut notes = Notifications::default();
        let mut igloo = Igloo::open(None, "test");
        let mut page = Levels::default();
        let states = [
            ("Levels, just started", vec!["level-1"], 0),
            ("Levels, shells to spend", vec!["level-23", "prestige-5"], 40),
            ("Levels, before a prestige", vec!["level-confirm", "prestige-9"], 40),
            ("Levels, a Master past the envelopes", vec!["master-123456789", "envelope-eagle"], 40),
            ("Levels, a Master at the envelopes", vec!["master-3", "envelope-ask"], 40),
        ];
        for (name, words, ten) in states {
            page.preview(&words, &mut igloo);
            igloo.update(|s| s.shells = if ten == 0 { Shells::ZERO } else { Shells::pow10(ten) });
            crate::shell::sizes::fits(name, |ui| {
                let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
                page.show(ui, &mut desk);
            });
        }
    }

}
