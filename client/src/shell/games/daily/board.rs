//! The board ("Same cards, who did best?"): everybody's ten hands side by side,
//! and beside them the hand that is clicked (`details`). Leaning in over the
//! full table, as the owner drew it; wide windows have yesterday as a third
//! column, the others behind a button.

use banada_core::{
    buddy::Friend,
    hands::{Answer, Row, HANDS, REWARD_SHELLS},
};
use banada_ui::{self as kit, buddy::Dressed, sticker::Sticker};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind, UiBuilder, Vec2};

use super::{
    pieces::{self, Face},
    words::listed,
    Daily,
};
use crate::{
    games::economy,
    shell::{
        buddy::lineup,
        games::{
            full_table::{ice, ink, labels, rack, Places},
            tabletop::{self, Type, LEAST_WORDS},
            thousands, Desk,
        },
    },
};

/// The picked hand's column, and a square under the pointer.
const PICKED: Color32 = Color32::from_rgba_premultiplied(15, 29, 31, 31);
const HOVERED: Color32 = Color32::from_rgba_premultiplied(21, 40, 43, 43);
/// The rows' hairlines.
const HAIR: Color32 = Color32::from_rgba_premultiplied(31, 34, 49, 85);
/// The room a name keeps: the squares draw together before it has less.
const NAME: f32 = 64.0;

/// The board's columns and rows, in units, `wide` units across.
struct Grid {
    place: f32,
    buddy: f32,
    cell: f32,
    chips: f32,
    wide: f32,
    row: f32,
    head: f32,
}

impl Grid {
    fn new(places: &Places, wide: f32) -> Grid {
        let (place, buddy, chips) = (places.pick(34.0, 24.0), places.pick(74.0, 48.0), places.pick(80.0, 58.0));
        let cell = places.pick(33.0_f32, 22.0).min((wide - place - buddy - chips - NAME) / HANDS as f32);
        Grid { place, buddy, cell, chips, wide, row: places.pick(75.0, 51.0), head: places.pick(34.0, 26.0) }
    }

    fn name_left(&self) -> f32 {
        self.place + self.buddy
    }

    fn name_wide(&self) -> f32 {
        self.wide - self.name_left() - self.cell * HANDS as f32 - self.chips
    }

    /// The left edge of hand `i`'s column.
    fn column(&self, i: usize) -> f32 {
        self.name_left() + self.name_wide() + self.cell * i as f32
    }
}

/// "You wear the crown", "Jo wears", "Jo and Kim wear".
fn wearers(names: &[String], one: &str, many: &str) -> String {
    let verb = if names.len() > 1 || names.first().is_some_and(|n| n == "You") { many } else { one };
    format!("{} {verb}", listed(names))
}

impl Daily {
    pub(super) fn board(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], answer: &Answer, time: f64) {
        let mut places = Places::leaning(ui.max_rect());
        places.chips = super::CHIPS.len();
        let settings = desk.settings.get();
        let resolve = |rows: &'_ [Row]| -> Vec<(Row, Face)> {
            rows.iter().filter_map(|r| Some((r.clone(), pieces::face(&r.key, &self.who, settings, friends)?))).collect()
        };
        let (today, yesterday) = (resolve(&answer.board), resolve(&answer.yesterday));
        let wide = places.wide() && answer.finished && !yesterday.is_empty();
        // Yesterday in today's place.
        let old = !yesterday.is_empty() && (!answer.finished || self.yesterday && !wide);
        let rows = if old { &yesterday } else { &today };

        self.felt.scene.begin(time, desk.moves, &super::CHIPS.map(u64::from));
        ice::wall(ui.painter(), &places);
        self.felt.scene.walrus(ui.painter(), &places);
        ice::table(ui.painter(), &places, false);
        self.felt.scene.shoe(ui.painter(), &places);
        match self.hands.problem() {
            Some(problem) => self.trouble_here(ui, &places, problem),
            None => {
                let first = rows.first().map(|(_, f)| f.owner.clone()).unwrap_or_default();
                let me = rows.iter().position(|(r, _)| r.key == self.who);
                let says = match () {
                    _ if old && first == "You" => "You had a good day.".to_owned(),
                    _ if old => format!("{first} had a good day."),
                    _ if me == Some(0) => "You're in front. So far.".to_owned(),
                    _ => format!("{first} knew when to stop."),
                };
                let at = pos2(places.cx + places.pick(152.0, 92.0), places.yb - places.pick(132.0, 72.0));
                labels::bubble_at(ui, &places, &mut self.felt.scene, (at, places.pick(215.0, 190.0)), &says);
            }
        }

        let y = places.yb + places.pick(34.0, 18.0);
        let gap = places.pick(44.0, 26.0);
        let all = (2.0 * places.rx - places.pick(84.0, 34.0)).min(if wide { 1790.0 } else { 1200.0 });
        let x0 = places.cx - all / 2.0;
        let left = if wide { 640.0 } else { ((all - gap) * places.pick(0.565, 0.57)).round() };
        let middle = if wide { 440.0 } else { all - gap - left };

        let title = if old { "Yesterday" } else { "Same cards, who did best?" };
        script(ui, &places, x0, y, left, title, ink::WARM);

        let grid = Grid::new(&places, left);
        let top = y + places.pick(54.0, 34.0);
        // What stands under the rows, down to the button.
        let below = places.pick(222.0, 146.0);
        let shown = ((places.vh - top - below - grid.head) / grid.row).floor().max(2.0).min(rows.len() as f32);
        let tall = grid.head + shown * grid.row;
        self.rows(ui, &places, &grid, pos2(x0, top), shown, rows, answer, !old, "today");

        let under = top + tall + places.pick(20.0, 12.0);
        let legend = legend(ui, &places, x0, under);
        if !old {
            let waiting: Vec<String> = friends.iter().filter(|f| !answer.played.contains(&f.key)).map(|f| lineup::owner(f).to_owned()).collect();
            waiting_line(ui, &places, pos2(x0 + left, under), left - legend - 16.0, &waiting);
        }

        // Who wears the crown, and the shells for playing.
        let facts = under + places.pick(44.0, 28.0);
        let crowned: Vec<String> = answer.crowned.iter().filter_map(|k| Some(pieces::face(k, &self.who, desk.settings.get(), friends)?.owner)).collect();
        let won = yesterday.first().map_or(0, |(r, _)| r.chips);
        let by_yesterday = !answer.crowned.is_empty() && answer.crowned.iter().all(|k| yesterday.iter().any(|(r, _)| r.key == *k && r.chips == won));
        let words = match () {
            _ if crowned.is_empty() => "Today's winner gets the crown at midnight.".to_owned(),
            _ if old && by_yesterday => format!("{} won and {} the crown today.", listed(&crowned), if crowned.len() > 1 || crowned[0] == "You" { "wear" } else { "wears" }),
            _ => format!("{} the crown. The next one is handed out at midnight.", wearers(&crowned, "wears", "wear")),
        };
        let size = places.pick(17.0, 13.5);
        let icon = places.pick(34.0, 25.0);
        let centre = facts + places.pick(12.0, 9.0);
        pieces::crown(ui.painter(), places.at(pos2(x0, centre - icon * 0.35)), places.len(icon));
        let at = places.at(pos2(x0 + icon + places.pick(12.0, 8.0), centre));
        let room = places.len(left - icon - places.pick(12.0, 8.0));
        let r = tabletop::paragraph(ui.painter(), at, Align2::LEFT_CENTER, room, 2, &words, &labels::sans(&places, size), ink::TEXT);
        tabletop::named(ui, r, &words);
        if !old {
            let amount = economy::worth(desk.igloo.get(), economy::HANDS_MINUTES, REWARD_SHELLS).short();
            reward(ui, &places, pos2(x0, facts + places.pick(44.0, 30.0) + places.pick(12.0, 9.0)), &amount);
        }
        if !wide && !yesterday.is_empty() && answer.finished || old && !answer.finished {
            let at = pos2(x0, facts + if old { places.pick(58.0, 36.0) } else { places.pick(104.0, 64.0) });
            let rect = Rect::from_min_size(at, vec2(places.pick(196.0, 170.0), places.pick(42.0, 34.0)));
            let (face, name) = if old { ("Back to today", "Back to today") } else { ("Yesterday's board", "Yesterday's board") };
            if rack::out_button(ui, &places, rect, face, name, true) {
                self.yesterday = !old;
                ui.ctx().request_repaint();
            }
        }

        if !old {
            let right = x0 + left + gap;
            self.details(ui, &places, Rect::from_min_max(pos2(right, y), pos2(right + middle, places.vh - places.pick(24.0, 14.0))), &today);
            if wide {
                let from = right + middle + gap;
                let room = x0 + all - from;
                script(ui, &places, from, y, room, "Yesterday", ink::WARM);
                let grid = Grid::new(&places, room);
                let shown = ((places.vh - y - 54.0 - 24.0 - grid.head) / grid.row).floor().max(2.0).min(yesterday.len() as f32);
                self.rows(ui, &places, &grid, pos2(from, y + 54.0), shown, &yesterday, answer, false, "yesterday");
            }
        }
        self.felt.scene.finish(ui, &places, &|n| thousands(u32::try_from(n).unwrap_or(u32::MAX)));
    }

    /// The numbers of the hands, and a row for everybody: place, buddy, name,
    /// the ten squares and the chips. `at`: its top left, `shown`: rows that
    /// fit, the rest scroll. `picks`: a click shows that hand.
    #[allow(clippy::too_many_arguments)]
    fn rows(&mut self, ui: &mut egui::Ui, places: &Places, grid: &Grid, at: egui::Pos2, shown: f32, rows: &[(Row, Face)], answer: &Answer, picks: bool, salt: &str) {
        let picked = self.picked.min(HANDS - 1);
        let mut pick = None;
        let corner = places.len(8.0) as u8;
        let head = places.area(Rect::from_min_size(at, vec2(grid.wide, grid.head)));
        let mono = |size| labels::mono(places, size, 0.0, false);
        for i in 0..HANDS {
            let cell = places.area(Rect::from_min_size(pos2(at.x + grid.column(i), at.y), vec2(grid.cell, grid.head)));
            let number = (i + 1).to_string();
            let mut color = ink::MUTED;
            if picks {
                let response = ui.interact(cell, ui.scope_id().with((salt, "hand", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == picked, format!("Hand {number}")));
                if i == picked {
                    ui.painter().rect_filled(cell, egui::CornerRadius { nw: corner, ne: corner, sw: 0, se: 0 }, PICKED);
                    color = ink::CYAN;
                } else if response.hovered() {
                    ui.painter().rect_filled(cell, 0, HOVERED);
                }
                if response.has_focus() {
                    ui.painter().rect_stroke(cell, corner, Stroke::new(1.5, ink::CYAN), StrokeKind::Inside);
                }
                if response.clicked() {
                    pick = Some(i);
                }
            }
            tabletop::words(ui.painter(), cell.center(), Align2::CENTER_CENTER, cell.width(), &number, &mono(places.pick(15.0, 13.0)), color);
        }
        let chips_at = pos2(head.right(), head.center().y);
        tabletop::words(ui.painter(), chips_at, Align2::RIGHT_CENTER, places.len(grid.chips), "Chips", &labels::mono(places, places.pick(13.0, 11.0), 0.08, true), ink::MUTED);
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, Stroke::new(1.0, HAIR));

        let list = places.area(Rect::from_min_size(pos2(at.x, at.y + grid.head), vec2(grid.wide, shown * grid.row)));
        let mut child = ui.new_child(UiBuilder::new().id_salt((salt, "rows")).max_rect(list));
        child.set_clip_rect(list.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (n, (row, face)) in rows.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(list.width(), places.len(grid.row)), Sense::hover());
                // egui counts a row that only touches the edge as seen: its
                // words would be laid out under the legend.
                if ui.clip_rect().intersect(rect).height() < rect.height() / 8.0 {
                    continue;
                }
                let x = |units: f32| rect.left() + places.len(units);
                let middle = rect.center().y;
                // The same chips, the same place.
                let place = 1 + rows.iter().filter(|r| r.0.chips > row.chips).count();
                let chips = thousands(row.chips);
                let number = places.pick(21.0, 17.0);
                let color = if place == 1 { ink::AMBER } else { ink::MUTED };
                tabletop::words(ui.painter(), pos2(x(grid.place / 2.0), middle), Align2::CENTER_CENTER, places.len(grid.place), &place.to_string(), &mono(number), color);
                let size = places.len(places.pick(64.0, 44.0));
                let foot = pos2(x(grid.place + grid.buddy / 2.0), middle + size * 0.41);
                pieces::stand(ui.painter(), &Dressed { crown: false, ..face.buddy }, foot, size, false);
                if answer.crowned.contains(&row.key) {
                    let from = pos2(x(grid.place + places.pick(18.0, 12.0)), middle - size / 2.0 - places.len(3.0));
                    pieces::crown(ui.painter(), from, places.len(places.pick(24.0, 17.0)));
                }
                let mine = row.key == self.who;
                let owner = Type { font: kit::text_strong(places.font(places.pick(19.0, 15.0))), spacing: 0.0, floor: LEAST_WORDS, glow: false, caps: false };
                let room = places.len(grid.name_wide() - 4.0);
                let left = x(grid.name_left());
                tabletop::words(ui.painter(), pos2(left, middle), Align2::LEFT_BOTTOM, room, &face.owner, &owner, if mine { ink::CYAN } else { ink::WARM });
                tabletop::words(ui.painter(), pos2(left, middle + 1.0), Align2::LEFT_TOP, room, &face.pal, &labels::sans(places, places.pick(15.0, 12.5)), ink::MUTED);
                for i in 0..HANDS {
                    let cell = Rect::from_min_size(pos2(x(grid.column(i)), rect.top()), vec2(places.len(grid.cell), rect.height()));
                    let gain = row.hands.get(i).map(|p| p.gain);
                    let said = match gain {
                        Some(1..) => "won",
                        Some(0) => "even",
                        Some(_) => "lost",
                        None => "not played",
                    };
                    let name = format!("{}, hand {}: {said}", face.owner, i + 1);
                    if picks {
                        let response = ui.interact(cell, ui.scope_id().with((salt, n, i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                        if i == picked {
                            let round = if n + 1 == rows.len() { corner } else { 0 };
                            ui.painter().rect_filled(cell, egui::CornerRadius { nw: 0, ne: 0, sw: round, se: round }, PICKED);
                        }
                        if response.hovered() || response.has_focus() {
                            ui.painter().rect_filled(cell, places.len(7.0), HOVERED);
                        }
                        if response.clicked() {
                            pick = Some(i);
                        }
                    } else {
                        tabletop::named(ui, cell, &name);
                    }
                    let side = places.len(places.pick(20.0_f32, 14.0).min(grid.cell - 4.0));
                    pieces::mark(ui.painter(), cell.center(), side, places.len(places.pick(5.0, 4.0)), gain);
                }
                let at = pos2(rect.right(), middle);
                tabletop::words(ui.painter(), at, Align2::RIGHT_CENTER, places.len(grid.chips), &chips, &mono(places.pick(23.0, 17.0)), ink::WARM);
                ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, HAIR));
                let who = Rect::from_min_max(rect.min, pos2(x(grid.column(0)), rect.bottom()));
                tabletop::named(ui, who, &format!("Place {place}: {}, {}, {chips} chips", face.owner, face.pal));
            }
        });
        if let Some(i) = pick {
            self.picked = i;
            ui.ctx().request_repaint();
        }
    }
}

/// A column's heading in the neon script, its top left at (`x`, `y`) units.
pub(super) fn script(ui: &egui::Ui, places: &Places, x: f32, y: f32, room: f32, words: &str, color: Color32) {
    let size = places.pick(36.0, 25.0);
    let style = Type { font: kit::script(places.font(size)), spacing: 0.0, floor: LEAST_WORDS, glow: true, caps: false };
    let r = labels::line(ui.painter(), places, x, y + size / 2.0, Align2::LEFT_CENTER, room, words, &style, color);
    tabletop::named(ui, r, words);
}

/// "won, lost, even" with their squares. Returns its width in units.
fn legend(ui: &egui::Ui, places: &Places, x: f32, y: f32) -> f32 {
    let size = places.pick(16.0, 13.5);
    let side = places.pick(20.0, 14.0);
    let gap = places.pick(10.0, 7.0);
    let middle = y + side / 2.0;
    let mut at = x;
    for (gain, word) in [(1, "won"), (-1, "lost"), (0, "even")] {
        pieces::mark(ui.painter(), places.at(pos2(at + side / 2.0, middle)), places.len(side), places.len(places.pick(5.0, 4.0)), Some(gain));
        at += side + gap;
        let r = labels::line(ui.painter(), places, at, middle, Align2::LEFT_CENTER, 80.0, word, &labels::sans(places, size), ink::BODY);
        tabletop::named(ui, r, word);
        at += r.width() / places.s + gap + 14.0;
    }
    at - x
}

/// Who still has their try, right of the legend, in `room` units.
fn waiting_line(ui: &egui::Ui, places: &Places, right: egui::Pos2, room: f32, names: &[String]) {
    let long = match names.len() {
        0 => return,
        1 => format!("{} hasn't played yet", names[0]),
        2 | 3 => format!("{} haven't played yet", listed(names)),
        n => format!("{n} friends haven't played yet"),
    };
    let style = labels::sans(places, places.pick(16.0, 13.5));
    let wide = ui.painter().layout_no_wrap(long.clone(), style.font.clone(), ink::BODY).size().x;
    let words = if wide > places.len(room) && names.len() > 1 { format!("{} haven't played yet", names.len()) } else { long };
    let y = right.y + places.pick(10.0, 7.0);
    let r = labels::line(ui.painter(), places, right.x, y, Align2::RIGHT_CENTER, room, &words, &style, ink::BODY);
    tabletop::named(ui, r, &words);
}

/// The shell and "+15 for playing, the same for everyone".
fn reward(ui: &egui::Ui, places: &Places, at: egui::Pos2, amount: &str) {
    let painter = ui.painter();
    let icon = places.pick(34.0, 25.0);
    let shell = places.area(Rect::from_center_size(pos2(at.x + icon / 2.0, at.y), Vec2::splat(icon)));
    kit::sticker::paint_in(painter, shell, Sticker::Shell, Default::default());
    let number = format!("+{amount}");
    let x = at.x + icon + places.pick(12.0, 8.0);
    let bold = labels::line(painter, places, x, at.y, Align2::LEFT_CENTER, 200.0, &number, &labels::mono(places, places.pick(23.0, 18.0), 0.0, false), ink::WARM);
    let words = "for playing, the same for everyone";
    let from = x + bold.width() / places.s + places.pick(10.0, 7.0);
    let r = labels::line(painter, places, from, at.y, Align2::LEFT_CENTER, 340.0, words, &labels::sans(places, places.pick(17.0, 13.5)), ink::TEXT);
    tabletop::named(ui, bold.union(r), &format!("{number} {words}"));
}
