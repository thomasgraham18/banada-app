//! Settings > Credits: who made Banada, and what it borrows, in neon blocks.
//! Drawn 1 to 1 after the page Thomas approved on December 25, 2026.

mod cubes;
mod dedication;

use banada_core::buddy::{Buddy, Glow, Species, Temper};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed, Hat},
    buddy3d,
    pieces::{self, Press, Size},
    script,
    sprite::{Play, Pose},
    text, text_strong,
    tip::balanced_lines,
};
use cubes::Front;
use eframe::egui::{self, pos2, vec2, Align, Id, Layout, Rect, Sense, Stroke};

use super::buddy::{alive, standing};
use crate::services::table_music;

/// Someone in the credits, and the buddy that stands for them.
struct Person {
    name: &'static str,
    line: &'static str,
    ai: bool,
    species: Species,
    glow: Glow,
    accent: Glow,
    hat: Hat,
    /// The cube they stand on.
    cube: Front,
}

/// First names only: the code is public.
const PEOPLE: [Person; 4] = [
    Person {
        name: "Thomas",
        line: "Made Banada so getting the good stuff takes one click.",
        ai: false,
        species: Species::Bear,
        glow: Glow::Cyan,
        accent: Glow::Amber,
        hat: Hat::Toque,
        cube: cubes::THOMAS,
    },
    Person {
        name: "Josh",
        line: "Here since it was a terminal window. Helped test the very first connection.",
        ai: false,
        species: Species::Fox,
        glow: Glow::Amber,
        accent: Glow::Mint,
        hat: Hat::ExplorerCap,
        cube: cubes::JOSH,
    },
    Person {
        name: "Rowan",
        line: "Keeps the plan straight and everyone on track.",
        ai: true,
        species: Species::Owl,
        glow: Glow::Violet,
        accent: Glow::Cyan,
        hat: Hat::Visor,
        cube: cubes::ROWAN,
    },
    Person {
        name: "Silas",
        line: "Looks after the Minecraft side.",
        ai: true,
        species: Species::Otter,
        glow: Glow::Mint,
        accent: Glow::Violet,
        hat: Hat::Goggles,
        cube: cubes::SILAS,
    },
];

/// The licences that must travel with the fonts built into Banada.
const FONT_LICENCES: [(&str, &str); 3] = [
    ("DM Sans (SIL Open Font License)", include_str!("../../../../ui/assets/fonts/DMSans-OFL.txt")),
    ("DM Mono (SIL Open Font License)", include_str!("../../../../ui/assets/fonts/DMMono-OFL.txt")),
    ("Yellowtail (Apache License 2.0)", include_str!("../../../../ui/assets/fonts/Yellowtail-LICENSE.txt")),
];

/// Every licence Banada carries, for the Licences button. `scripts/licences.py`
/// writes the file: never by hand.
const LICENCES: &str = include_str!("../../../licences.txt");

/// What was asked to be read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Read {
    /// One of `FONT_LICENCES`.
    Font(usize),
    All,
}

impl Read {
    /// Its title and its words.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Read::Font(font) => FONT_LICENCES[font],
            // The file opens with its own title.
            Read::All => ("Licences", LICENCES.trim_start_matches("LICENCES").trim_start()),
        }
    }
}

/// The page.
pub fn show(ui: &mut egui::Ui, size: Size) -> Option<Read> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let width = ui.available_width();
    // Four people beside each other and two columns, or half of both.
    let wide = width >= size.px(760.0);
    ui.add_space(size.px(if size.narrow() { 19.0 } else { 5.0 }));
    ui.vertical_centered(|ui| {
        let units = if wide { 58.0 } else { 48.0 };
        let galley = kit::fit::line(ui.painter(), width - size.px(16.0), kit::fit::LEAST_TEXT, size.font(script, units), 0.0, kit::pal::warm_white(), "Made by");
        let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Made by"));
        // Twice: it glows more than the page's own title.
        for _ in 0..2 {
            kit::paint::glow_galley(ui.painter(), rect.min, &galley, kit::pal::coral_glow());
        }
        ui.painter().galley(rect.min, galley, kit::pal::warm_white());
    });
    let across = if wide { 4 } else { 2 };
    let turns: &[f32] = if wide { &[0.34, 0.12, -0.12, -0.34] } else { &[0.2, -0.2] };
    let gap = size.px(20.0);
    let each = (width - gap * (across - 1) as f32) / across as f32;
    for (row, people) in PEOPLE.chunks(across).enumerate() {
        if row > 0 {
            ui.add_space(size.px(26.0));
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (p, turn) in people.iter().zip(turns) {
                ui.allocate_ui_with_layout(vec2(each, 0.0), Layout::top_down(Align::Center), |ui| {
                    ui.set_width(each);
                    person(ui, size, p, *turn);
                });
            }
        });
    }
    ui.add_space(size.px(22.0));
    // True, and said nowhere else.
    ui.vertical_centered(|ui| ui.add(egui::Label::new(said(size, "Rowan and Silas are Claude, Anthropic's AI. Not two guys you haven't met yet.", 17.0)).wrap()));
    ui.add_space(size.px(38.0));
    let mut asked = None;
    if wide {
        let gap = size.px(56.0);
        let each = (width - gap) / 2.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for part in [used, borrowed] {
                ui.allocate_ui_with_layout(vec2(each, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(each);
                    asked = asked.or(part(ui, size));
                });
            }
        });
    } else {
        asked = used(ui, size);
        ui.add_space(size.px(34.0));
        asked = asked.or(borrowed(ui, size));
    }
    dedication::show(ui, size);
    asked
}

/// The fonts and the music: what has to be named, and how.
fn used(ui: &mut egui::Ui, size: Size) -> Option<Read> {
    let mut asked = None;
    pieces::label(ui, size, "Letters used in Banada");
    ui.add_space(size.px(8.0));
    for (i, (font, _)) in FONT_LICENCES.iter().enumerate() {
        let (name, licence) = font.trim_end_matches(')').split_once(" (").unwrap_or((font, ""));
        let ruled = i + 1 < FONT_LICENCES.len();
        if item(ui, size, cubes::LETTER, name, Some("Read it"), ruled, |ui| small(ui, size, licence)) {
            asked = Some(Read::Font(i));
        }
    }
    if table_music::HAVE {
        ui.add_space(size.px(34.0));
        pieces::label(ui, size, "Background and table music");
        ui.add_space(size.px(8.0));
        item(ui, size, cubes::NOTE, "Kevin MacLeod", None, false, |ui| music(ui, size));
    }
    asked
}

fn borrowed(ui: &mut egui::Ui, size: Size) -> Option<Read> {
    pieces::label(ui, size, "Borrowed, with thanks");
    ui.add_space(size.px(8.0));
    for (cube, name, line) in [
        (cubes::GEAR, "Rust and egui", "Banada is built with them"),
        (cubes::PRISM, "Prism Launcher", "Minecraft play goes through it"),
        (cubes::SPANNER, "Chris Titus Tech's WinUtil", "The PC tools"),
        (cubes::SCREEN, "RustDesk", "Request help"),
        (cubes::SUN, "Open-Meteo.com", "Weather data (CC BY 4.0)"),
    ] {
        item(ui, size, cube, name, None, true, |ui| small(ui, size, line));
    }
    ui.add_space(size.px(12.0));
    let all = ui.with_layout(Layout::right_to_left(Align::Min), |ui| Press::new("Licences").small().quiet().show(ui, size)).inner;
    all.then_some(Read::All)
}

/// Grey words with room between their lines.
fn said(size: Size, words: &str, units: f32) -> egui::RichText {
    egui::RichText::new(words).font(size.font(text, units)).line_height(Some(size.px(units * 1.4))).color(kit::pal::muted())
}

fn small(ui: &mut egui::Ui, size: Size, words: &str) {
    ui.add(egui::Label::new(said(size, words, 16.0)).wrap());
}

/// The credit that CC BY 4.0 asks for (`services::table_music`), its two
/// addresses pressable.
fn music(ui: &mut egui::Ui, size: Size) {
    ui.visuals_mut().hyperlink_color = kit::pal::muted();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        // Its own line height: an underline hangs at the bottom of a line.
        let say = |words: &str| said(size, words, 16.0).line_height(None);
        ui.label(say("\u{201c}Lobby Time\u{201d}, \u{201c}George Street Shuffle\u{201d} and \u{201c}Bossa Antigua\u{201d} "));
        ui.hyperlink_to(say("(incompetech.com)").underline(), "https://incompetech.com");
        ui.label(say(", licensed under Creative Commons Attribution 4.0 "));
        ui.hyperlink_to(say("(creativecommons.org/licenses/by/4.0)").underline(), "https://creativecommons.org/licenses/by/4.0/");
        ui.label(say(". Trimmed to loop and volume-levelled."));
    });
}

/// A line of a list: a small cube, a name with words under it, and perhaps a
/// button at its end. Whether that was pressed.
fn item(ui: &mut egui::Ui, size: Size, cube: Front, name: &str, button: Option<&str>, ruled: bool, words: impl FnOnce(&mut egui::Ui)) -> bool {
    let id = Id::unique("credits item").with(name);
    let (side, pad, gap) = (size.px(48.0), size.px(9.0), size.px(16.0));
    let from = ui.cursor().min;
    let width = ui.available_width();
    // The line's height, as last laid out: the words and the button stand on its middle.
    let (last, words_high): (f32, f32) = ui.data(|d| d.get_temp(id)).unwrap_or((side + 2.0 * pad, size.px(47.0)));
    let mut pressed = false;
    let mut right = from.x + width;
    if let Some(button) = button {
        let at = Rect::from_min_size(pos2(from.x, from.y + (last - size.px(38.0)) / 2.0), vec2(width, size.px(38.0)));
        let mut end = ui.new_child(egui::UiBuilder::new().id_salt(id.with("end")).max_rect(at).layout(Layout::right_to_left(Align::Min)));
        pressed = Press::new(button).small().quiet().show(&mut end, size);
        right = end.min_rect().left() - gap;
    }
    let at = Rect::from_min_max(pos2(from.x + side + gap, from.y + ((last - words_high) / 2.0).max(pad)), pos2(right, f32::MAX));
    let mut middle = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(at).layout(Layout::top_down(Align::Min)));
    middle.spacing_mut().item_spacing.y = 0.0;
    middle.add(egui::Label::new(egui::RichText::new(name).font(size.font(text_strong, 18.0)).line_height(Some(size.px(25.2))).color(kit::pal::text())).wrap());
    words(&mut middle);
    let said = middle.min_rect().height();
    let high = said.max(side) + 2.0 * pad + if ruled { 1.0 } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
    cubes::small(ui.painter(), id.with("cube"), Rect::from_min_size(rect.min + vec2(0.0, pad), egui::Vec2::splat(side)), cube);
    if ruled {
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, kit::look().line_soft));
    }
    if (last - high).abs() > 0.5 || (words_high - said).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, (high, said)));
        ui.ctx().request_discard("a line changed height");
        ui.ctx().request_repaint();
    }
    pressed
}

/// One of them: their buddy (press it and it cheers) on their cube, name and line.
fn person(ui: &mut egui::Ui, size: Size, p: &Person, turn: f32) {
    let buddy = Buddy { species: p.species, glow: p.glow, accent: p.accent, temper: Temper::Chatty, aura: None };
    let d = Dressed { hat: Some(p.hat), ..Dressed::plain(buddy) };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(262.0)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}'s buddy", p.name)));

    let now = ui.input(|i| i.time);
    let pressed = response.id.with("pressed");
    if response.clicked() {
        ui.data_mut(|m| m.insert_temp(pressed, now));
    }
    let since = ui.data(|m| m.get_temp::<f64>(pressed)).map(|at| now - at);
    let cheer = since.filter(|t| *t < buddy3d::length(&d, Play::Happy)).map(|t| (Play::Happy, t));

    if ui.is_rect_visible(rect) {
        let time = alive(ui, &d, true);
        let (stand, feet) = cubes::stand(ui.ctx(), Id::unique("credits stand").with(p.name), p.cube, turn, rect.size(), size.u);
        cubes::put(ui.painter(), &stand, rect.min);
        let tall = size.px(124.0);
        let ground = rect.min + feet - vec2(0.0, size.px(2.0));
        art::paint_stage(ui.painter(), &d, standing(&d, ground, tall * d.relative_size()), tall, Pose { play: cheer, flip: true, ..Pose::default() }, time);
    }
    pieces::focus_ring(ui.painter(), size, rect, &response);
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.add_space(size.px(10.0));

    // The name, with its tag when there is one, centred together.
    let name = ui.painter().layout_no_wrap(p.name.to_owned(), size.font(text_strong, 23.0), kit::pal::text());
    let tag = p.ai.then(|| ui.painter().layout_no_wrap("AI".to_owned(), size.font(kit::mono_bold, 14.5), kit::pal::violet()));
    let pad = vec2(size.px(9.5), size.px(1.5));
    let beside = tag.as_ref().map_or(0.0, |t| size.px(8.0) + t.size().x + 2.0 * pad.x);
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), name.size().y), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, if p.ai { format!("{}, AI", p.name) } else { p.name.to_owned() }));
    let x = row.center().x - (name.size().x + beside) / 2.0;
    let after = x + name.size().x + size.px(8.0);
    ui.painter().galley(pos2(x, row.top()), name, kit::pal::text());
    if let Some(tag) = tag {
        let middle = row.center().y + size.px(1.5);
        let at = Rect::from_min_size(pos2(after, middle - tag.size().y / 2.0 - pad.y), tag.size() + 2.0 * pad);
        ui.painter().rect_stroke(at, size.px(4.0), Stroke::new(size.px(1.5).max(1.0), kit::pal::violet()), egui::StrokeKind::Inside);
        ui.painter().galley(at.min + pad, tag, kit::pal::violet());
    }
    ui.add_space(size.px(3.0));
    let font = size.font(text, 17.0);
    let widest = ui.available_width().min(19.0 * font.size);
    let galley = balanced_lines(ui, p.line, font, kit::pal::muted(), widest, Some(size.px(17.0 * 1.4)));
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, p.line));
    ui.painter().galley(pos2(rect.center().x - galley.rect.center().x, rect.top()), galley, kit::pal::muted());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cast_can_be_drawn() {
        for p in &PEOPLE {
            assert!(!Species::ICE.contains(&p.species), "{}", p.name);
            assert_ne!(p.glow, p.accent, "{}", p.name);
        }
        assert_eq!(PEOPLE.iter().filter(|p| p.ai).count(), 2);
    }

    /// What the licences ask to be named can't get lost from the full list.
    #[test]
    fn the_list_names_what_it_must() {
        for name in ["DM Sans", "DM Mono", "Yellowtail", "Kevin MacLeod", "incompetech.com", "creativecommons.org/licenses/by/4.0", "Open-Meteo"] {
            assert!(LICENCES.contains(name), "{name}");
        }
    }
}
