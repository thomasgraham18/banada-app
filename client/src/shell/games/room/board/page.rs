//! The boards as a page: the first three on steps of ice with their buddies,
//! everyone else in a list beside them, and the boards to pick from on a lit
//! shelf underneath.

use std::cmp::Reverse;

use banada_core::{buddy::{Friend, Standing}, talk::{night_game, Tally}};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::{self, Arrangement, Button, Fit, Part, Sheet, LEAST_TEXT},
    igloo_art, mono_bold, pal,
    sprite::{Play, Pose},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Painter, Rect, Sense, Shape, Stroke, StrokeKind};

use super::{ranked, Side, Village, PICKS};
use crate::{
    games::levels::standing,
    shell::{
        buddy::{self, lineup},
        games::{levels, room::{lines, shelf}, top_bar, Desk, Purse, Who},
        Nav, Page,
    },
};

/// Where the title row's middle is, and the foot of it on one line and on two.
const HEAD_Y: f32 = 140.0;
const HEAD_FOOT: f32 = 172.0;
const HEAD_FOOT_TWO: f32 = 240.0;
/// The switch between this month and all time.
const SWITCH: f32 = 500.0;
/// How far under the shelf's line the page ends.
const SHELF: f32 = 222.0;
/// How long a clicked buddy cheers, in seconds.
const CHEER: f64 = 2.0;

/// One place on a board.
struct Entry {
    /// Empty for the player.
    key: String,
    name: String,
    place: usize,
    /// The figure, and what it is counted in (it may be empty).
    value: String,
    unit: &'static str,
    /// Before the figure: the prestige of a level.
    before: Option<String>,
    standing: Option<Standing>,
    dressed: Dressed,
}

impl Entry {
    fn you(&self) -> bool {
        self.key.is_empty()
    }

    /// "Prestige 4 · Level 23", "14 wins".
    fn said(&self) -> String {
        let figure = if self.unit.is_empty() { self.value.clone() } else { format!("{} {}", self.value, self.unit) };
        match &self.before {
            Some(before) => format!("{before} · {figure}"),
            None => figure,
        }
    }
}

enum Middle {
    Asking,
    Down,
    /// No rows: why not.
    Bare(&'static str),
    Rows(Vec<Entry>),
}

/// What the board picked has to show.
struct Board {
    middle: Middle,
    /// Its trophy, and who holds it.
    holder: Option<(Sticker, String)>,
}

/// A thing on the shelf.
#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Game(&'static str),
    Village(Village),
}

impl Choice {
    fn name(self) -> &'static str {
        match self {
            Choice::Game("") => "All games",
            Choice::Game(id) => lines::title(id).unwrap_or(id),
            Choice::Village(board) => board.name(),
        }
    }

    fn sticker(self) -> Option<Sticker> {
        Some(match self {
            Choice::Game("") => Sticker::TrophyCupGold,
            Choice::Game("chess") => Sticker::Kings,
            Choice::Game("board") => Sticker::WalrusCut,
            Choice::Game("fourinarow") => Sticker::Icefall,
            Choice::Game("fleet") => Sticker::UnderTheIce,
            Choice::Game("dice") => Sticker::ColdBluff,
            Choice::Game("cards") => Sticker::Whiteout,
            Choice::Game("draw") => Sticker::SnowDoodle,
            Choice::Game(_) => Sticker::Holdem,
            Choice::Village(Village::Collector) => Sticker::SnowGlobe,
            Choice::Village(Village::Richest) => Sticker::Shell,
            // A badge, not a sticker.
            Choice::Village(Village::Level) => return None,
        })
    }
}

/// The measures of the two arrangements.
struct Sizes {
    small: bool,
    wide: f32,
    step: f32,
    heights: [f32; 3],
    /// A grown buddy on its step.
    full: f32,
    aside: f32,
    gap: f32,
}

impl Sizes {
    fn of(sheet: &Sheet) -> Sizes {
        let wide = sheet.size.x;
        if sheet.arrangement == Arrangement::Small {
            let step = ((wide - 28.0) / 3.0).min(270.0);
            return Sizes { small: true, wide, step, heights: [250.0, 180.0, 130.0], full: step * 0.74, aside: wide, gap: 36.0 };
        }
        let step = sheet.wide([320.0, 390.0, 430.0]);
        Sizes { small: false, wide, step, heights: [430.0, 300.0, 190.0], full: 290.0, aside: sheet.wide([480.0, 560.0, 640.0]), gap: sheet.wide([48.0, 90.0, 110.0]) }
    }
}

impl Side {
    pub(in super::super) fn boards(&mut self, ui: &mut egui::Ui, desk: &Desk, friends: &[Friend]) -> Option<Nav> {
        let sheet = Fit::page(ui);
        sheet.walls(ui);
        let who = Who::of(desk.settings.get());
        let purse = Purse { save: desk.igloo.get(), change: None };
        let nav = top_bar(ui, sheet.fit, sheet.size.x, Page::GameNight, &who, Some(&purse));

        let held: Vec<&str> = PICKS.into_iter().filter(|id| night_game(id).is_some_and(|g| self.held.contains(&g))).collect();
        if held.contains(&self.pick) {
            self.pick = "";
        }
        let shelf: Vec<Choice> = PICKS.into_iter().filter(|id| !held.contains(id)).map(Choice::Game).chain(Village::ALL.map(Choice::Village)).collect();
        let chosen = self.village.map_or(Choice::Game(self.pick), Choice::Village);
        let board = self.board(ui.ctx(), desk, friends, chosen, &who);

        let sizes = Sizes::of(&sheet);
        let fit = sheet.fit;
        let foot = self.head(ui, fit, &sizes, chosen);
        // Where the shelf's line is, and what the middle puts above it.
        let line = match &board.middle {
            Middle::Rows(rows) => self.podium(ui, &sheet, &sizes, foot, rows, board.holder.as_ref(), desk.moves),
            other => {
                let low = if sizes.small { foot + 640.0 } else { (sheet.size.y - SHELF).max(foot + 640.0) };
                self.no_rows(ui, fit, &sizes, (foot, low), other, chosen, board.holder.as_ref(), &who, desk.moves);
                low
            }
        };
        let tall = self.shelf(ui, fit, &sizes, line, &shelf, chosen);
        let reach = vec2(ui.available_width(), (fit.len(tall) - kit::space::XL).max(0.0));
        ui.allocate_rect(Rect::from_min_size(fit.origin, reach), Sense::hover());
        nav
    }

    fn board(&mut self, ctx: &egui::Context, desk: &Desk, friends: &[Friend], chosen: Choice, who: &Who) -> Board {
        let none = |middle| Board { middle, holder: None };
        let dressed = |friend: Option<&Friend>| friend.map_or(who.dressed, |f| Dressed::from_card(&f.card));
        let pick = match chosen {
            Choice::Village(board) => {
                let rows = ranked(board, standing(desk.igloo.get()), friends)
                    .into_iter()
                    .map(|(place, index, standing)| {
                        let friend = index.map(|i| &friends[i]);
                        let (before, value, unit, shown) = match board {
                            Village::Richest => (None, standing.purse.short(), "shells", None),
                            Village::Collector => (None, standing.things.to_string(), if standing.things == 1 { "thing" } else { "things" }, None),
                            Village::Level => {
                                let words = levels::words(&standing);
                                let (before, value) = match words.split_once(" · ").or_else(|| words.split_once(", ")) {
                                    Some((before, value)) => (Some(before.to_owned()), value.to_owned()),
                                    None => (None, words.clone()),
                                };
                                (before, value, "", Some(standing))
                            }
                        };
                        Entry { key: friend.map_or_else(String::new, |f| f.key.clone()), name: friend.map_or("You", lineup::owner).to_owned(), place, value, unit, before, standing: shown, dressed: dressed(friend) }
                    })
                    .collect();
                return none(Middle::Rows(rows));
            }
            Choice::Game(_) => self.pick,
        };
        self.hear(ctx, desk, friends, pick);
        let answer = match self.got.get(pick) {
            None => return none(Middle::Asking),
            Some(None) => return none(Middle::Down),
            Some(Some(answer)) => answer,
        };
        let me = buddy::key(desk.settings.get());
        // A key that isn't in the lineup is left out.
        let find = |key: &str| {
            if key == me {
                return Some(None);
            }
            friends.iter().find(|f| f.key == key).map(Some)
        };
        let named = |rows: &[Tally]| -> Vec<(Option<&Friend>, u32)> { rows.iter().filter_map(|row| Some((find(&row.key)?, row.wins))).collect() };
        let (holder, month, ever) = match (&answer.board, &answer.all) {
            (Some(board), _) => (board.holder.as_deref().and_then(find), named(&board.month), named(&board.all)),
            (None, Some(all)) => (None, named(&all.month), named(&all.nights)),
            (None, None) => return none(Middle::Bare("No board for this one yet.")),
        };
        let holder = holder.map(|holder| {
            let words = holder.map_or_else(|| "You hold the trophy.".to_owned(), |f| format!("{} holds the trophy.", lineup::owner(f)));
            (shelf::gold(pick), words)
        });
        if month.is_empty() && ever.is_empty() {
            return Board { middle: Middle::Bare("Nobody has won here yet. The first name on the board is up for grabs."), holder };
        }
        let nights = pick.is_empty() && self.ever;
        let mut rows = if self.ever { ever } else { month };
        if rows.is_empty() {
            return Board { middle: Middle::Bare("Nobody yet."), holder };
        }
        // The player first among equals.
        rows.sort_by_key(|(friend, wins)| (Reverse(*wins), friend.is_some()));
        let wins: Vec<u32> = rows.iter().map(|r| r.1).collect();
        let rows = rows
            .into_iter()
            .map(|(friend, n)| Entry {
                key: friend.map_or_else(String::new, |f| f.key.clone()),
                name: friend.map_or("You", lineup::owner).to_owned(),
                place: 1 + wins.iter().filter(|w| **w > n).count(),
                value: n.to_string(),
                unit: match (nights, n == 1) {
                    (true, true) => "Game Night",
                    (true, false) => "Game Nights",
                    (false, true) => "win",
                    (false, false) => "wins",
                },
                before: None,
                standing: None,
                dressed: dressed(friend),
            })
            .collect();
        Board { middle: Middle::Rows(rows), holder }
    }

    /// The button back, the board's name and the switch. Returns its foot.
    fn head(&mut self, ui: &mut egui::Ui, fit: Fit, sizes: &Sizes, chosen: Choice) -> f32 {
        let back = [Part::Words("‹ All tables")];
        let back = Button::outline("All tables", &back, kit::accent());
        if fit.button(ui, fit.rect(0.0, HEAD_Y - 24.0, 210.0, 48.0), &back).clicked() {
            self.close();
        }
        let painter = ui.painter().clone();
        let village = self.village.is_some();
        let right = if village { 180.0 } else { SWITCH };
        let title = fit.title(&painter, 240.0, HEAD_Y, Align::Min, 72.0, sizes.wide - 250.0, chosen.name());
        let two = title.right() > fit.pos(sizes.wide - right - 24.0, 0.0).x;
        let (x, y) = if two { (0.0, HEAD_Y + 68.0) } else { (sizes.wide - right, HEAD_Y) };
        if village {
            fit.label(&painter, if two { x } else { sizes.wide }, y, if two { Align::Min } else { Align::Max }, 16.0, pal::muted(), "Right now");
        } else {
            let second = if self.pick.is_empty() { "Game Nights won" } else { "Wins all time" };
            let names = ["Wins this month", second];
            if let Some(i) = fit.segmented(ui, fit.rect(x, y - 26.0, SWITCH, 52.0), &names, &kit::fit::tab_colors(), usize::from(self.ever)) {
                self.ever = i == 1;
                ui.ctx().request_repaint();
            }
        }
        if two { HEAD_FOOT_TWO } else { HEAD_FOOT }
    }

    /// The move of this buddy now, if it was clicked a moment ago.
    fn cheering(&self, ui: &egui::Ui, key: &str, moves: bool) -> Option<(Play, f64)> {
        let (who, at) = self.cheer.as_ref()?;
        let since = ui.input(|i| i.time) - at;
        (moves && who == key && (0.0..CHEER).contains(&since)).then_some((Play::Happy, since))
    }

    /// The steps and the list. Returns where the shelf's line goes.
    #[allow(clippy::too_many_arguments)]
    fn podium(&mut self, ui: &mut egui::Ui, sheet: &Sheet, sizes: &Sizes, foot: f32, rows: &[Entry], holder: Option<&(Sticker, String)>, moves: bool) -> f32 {
        let fit = sheet.fit;
        let (top, rest) = rows.split_at(rows.len().min(3));
        let order: &[usize] = match top.len() {
            3 => &[1, 0, 2],
            2 => &[1, 0],
            _ => &[0],
        };
        let village = self.village.is_some();
        // Village boards say how old their figures are.
        let note = village;
        let cup = if holder.is_some() { 214.0 } else { 0.0 };
        let note_tall = if note { 50.0 } else { 0.0 };
        let aside = !rest.is_empty() || holder.is_some() || note;
        let steps = top.len() as f32 * sizes.step + (top.len() as f32 - 1.0) * 14.0;
        let step_top = sizes.heights[0] + sizes.full * 1.25;
        let (line, row, list_x, list_y) = if sizes.small {
            let line = foot + 16.0 + step_top;
            let row = 128.0;
            (line, row, 0.0, line + 36.0)
        } else {
            let usual = sheet.size.y - SHELF;
            // Rows close up before the page gets taller.
            let room = usual - 16.0 - (foot + 16.0) - cup - note_tall;
            let row = (room / rest.len().max(1) as f32).clamp(84.0, 128.0);
            let tall = cup + rest.len() as f32 * row + note_tall;
            let line = usual.max(foot + 16.0 + tall + 16.0).max(foot + 16.0 + step_top);
            (line, row, 0.0, line - 16.0 - tall)
        };
        let both = steps + if aside && !sizes.small { sizes.gap + sizes.aside } else { 0.0 };
        let left = ((sizes.wide - both) / 2.0).max(0.0);

        let now = ui.input(|i| i.time);
        for (slot, &i) in order.iter().enumerate() {
            let entry = &top[i];
            let x = left + slot as f32 * (sizes.step + 14.0);
            let tall = sizes.heights[(entry.place - 1).min(2)];
            if self.step(ui, fit, sizes, x, line, tall, entry, moves) {
                self.cheer = Some((entry.key.clone(), now));
                lineup::ask_card(ui.ctx(), &entry.key);
                ui.ctx().request_repaint();
            }
        }
        let x = if sizes.small { list_x } else { left + steps + sizes.gap };
        let mut y = list_y;
        let painter = ui.painter().clone();
        if let Some((trophy, words)) = holder {
            let art = fit.rect(x, y, 150.0, 190.0);
            sticker::paint_in(&painter, sticker::fitted(art, *trophy, 1.0), *trophy, Default::default());
            fit.label(&painter, x + 176.0, y + 66.0, Align::Min, 16.0, pal::amber(), "The trophy");
            fit.two_lines(&painter, x + 176.0, y + 108.0, Align::Min, text, 28.0, pal::text(), sizes.aside - 176.0, words);
            y += cup;
        }
        for entry in rest {
            if self.row(ui, fit, sizes.aside, pos2(x, y), row, entry, village, moves) {
                self.cheer = Some((entry.key.clone(), now));
                lineup::ask_card(ui.ctx(), &entry.key);
                ui.ctx().request_repaint();
            }
            y += row;
        }
        if note {
            fit.words(&painter, x, y + 28.0, Align::Min, text, 20.0, 0.0, pal::muted(), sizes.aside, "As of each friend's last visit.");
            y += note_tall;
        }
        if sizes.small && aside { y + 20.0 } else { line }
    }

    /// One of the first three on its step, standing on `line`. True: clicked.
    #[allow(clippy::too_many_arguments)]
    fn step(&self, ui: &mut egui::Ui, fit: Fit, sizes: &Sizes, x: f32, line: f32, tall: f32, entry: &Entry, moves: bool) -> bool {
        let color = match entry.place {
            _ if entry.you() => kit::accent(),
            1 => pal::amber(),
            2 => pal::violet(),
            _ => pal::coral(),
        };
        let size = sizes.full * entry.dressed.relative_size();
        let block = fit.rect(x, line - tall, sizes.step, tall);
        let place = Rect::from_min_max(fit.pos(x, line - tall - sizes.full * 1.2), block.max);
        let response = ui.interact(place, ui.scope_id().with(("board-step", &entry.key)), Sense::click());
        let name = format!("{}, place {}, {}", entry.name, entry.place, entry.said());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
        let painter = ui.painter().clone();
        ice_step(fit, &painter, block, color, response.hovered());

        if ui.is_rect_visible(place) {
            let time = buddy::alive(ui, &entry.dressed, moves);
            let pose = Pose { play: self.cheering(ui, &entry.key, moves), ..Pose::default() };
            let ground = fit.pos(x + sizes.step / 2.0, line - tall + 4.0);
            art::paint_stage(&painter, &entry.dressed, buddy::standing(&entry.dressed, ground, fit.len(size)), fit.len(sizes.full), pose, time);
        }

        let (number, name_size, figure) = if sizes.small { (66.0, 25.0, 27.0) } else { (104.0, 30.0, 34.0) };
        let number_wide = number * 0.55;
        let gap = if sizes.small { 14.0 } else { 24.0 };
        let room = fit.len(sizes.step - number_wide - gap - 28.0);
        let lay = |of: fn(f32) -> egui::FontId, units: f32, color: Color32, words: &str| fit::line(&painter, room, LEAST_TEXT, fit.font(of, units), 0.0, color, words);
        let called = lay(text_strong, name_size, if entry.you() { kit::accent() } else { pal::warm_white() }, &entry.name);
        let before = entry.before.as_deref().map(|words| lay(text, 20.0, pal::muted(), words));
        let unit = (!entry.unit.is_empty()).then(|| lay(text, figure * 0.62, pal::muted(), entry.unit));
        let unit_wide = unit.as_ref().map_or(0.0, |g| g.size().x + fit.len(8.0));
        let value = fit::line(&painter, (room - unit_wide).max(0.0), LEAST_TEXT, fit.font(mono_bold, figure), 0.0, pal::warm_white(), &entry.value);
        let words_tall = called.size().y + before.as_ref().map_or(0.0, |g| g.size().y) + value.size().y;
        // An aura's rings lie a little over the step's top: the words stay under them.
        let under = block.with_min_y(block.top() + fit.len(if entry.dressed.buddy.aura.is_some() { 54.0 } else { 8.0 }));
        let big = fit.len(if sizes.small { 48.0 } else { 64.0 });
        let big = entry.standing.as_ref().filter(|_| words_tall + big < under.height()).map(|standing| (standing, big));
        // On a low step the badge stands before the level instead.
        let small = entry.standing.as_ref().filter(|_| big.is_none()).map(|standing| (standing, value.size().y));
        let before_value = small.map_or(0.0, |b| b.1 + fit.len(12.0));
        let all_tall = words_tall + big.map_or(0.0, |b| b.1);
        let col = called.size().x.max(before_value + value.size().x + unit_wide).max(before.as_ref().map_or(0.0, |g| g.size().x)).max(big.map_or(0.0, |b| b.1));
        let left = block.center().x - (fit.len(number_wide + gap) + col) / 2.0;
        let units = (left - fit.origin.x) / fit.k;
        fit.title_in(&painter, units + number_wide / 2.0, (under.center().y - fit.origin.y) / fit.k, Align::Center, number, number_wide + 16.0, (pal::warm_white(), color), &entry.place.to_string());
        let middle = left + fit.len(number_wide + gap) + col / 2.0;
        let mut y = under.center().y - all_tall / 2.0;
        let put = |galley: std::sync::Arc<egui::Galley>, y: &mut f32| {
            let size = galley.size();
            painter.galley(pos2(middle - size.x / 2.0, *y), galley, pal::text());
            *y += size.y;
        };
        put(called, &mut y);
        if let Some((standing, side)) = big {
            levels::emblem(&painter, Rect::from_min_size(pos2(middle - side / 2.0, y), vec2(side, side)).shrink(fit.len(4.0)), standing, entry.dressed.branch(), false);
            y += side;
        }
        if let Some(before) = before {
            put(before, &mut y);
        }
        let wide = before_value + value.size().x + unit_wide;
        if let Some((standing, side)) = small {
            levels::emblem(&painter, Rect::from_min_size(pos2(middle - wide / 2.0, y), vec2(side, side)), standing, entry.dressed.branch(), false);
        }
        let at = pos2(middle - wide / 2.0 + before_value, y);
        let foot = at.y + value.size().y;
        let after = at.x + value.size().x + fit.len(8.0);
        painter.galley(at, value, pal::warm_white());
        if let Some(unit) = unit {
            painter.galley(pos2(after, foot - unit.size().y - fit.len(3.0)), unit, pal::muted());
        }
        response.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }

    /// A place after the third, `tall` high. True: clicked.
    #[allow(clippy::too_many_arguments)]
    fn row(&self, ui: &mut egui::Ui, fit: Fit, wide: f32, at: egui::Pos2, tall: f32, entry: &Entry, village: bool, moves: bool) -> bool {
        let (x, y) = (at.x, at.y);
        let rect = fit.rect(x, y, wide, tall);
        let response = ui.interact(rect, ui.scope_id().with(("board-row", &entry.key)), Sense::click());
        let name = format!("{}, place {}, {}", entry.name, entry.place, entry.said());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
        let painter = ui.painter().clone();
        let edge = if response.hovered() { kit::accent() } else { kit::look().line.gamma_multiply(0.6) };
        painter.hline(rect.x_range(), rect.bottom() - 1.0, Stroke::new(fit.len(1.5).max(1.0), edge));
        let middle = y + tall / 2.0;
        fit.words(&painter, x + 6.0, middle, Align::Min, mono_bold, 26.0, 0.0, pal::muted(), 40.0, &entry.place.to_string());
        if ui.is_rect_visible(rect) {
            let side = tall - 10.0;
            let time = buddy::alive(ui, &entry.dressed, moves);
            let pose = Pose { play: self.cheering(ui, &entry.key, moves).or(time.map(|t| (Play::Idle, t))), ..Pose::default() };
            let ground = fit.pos(x + 52.0 + 60.0, y + tall - 8.0);
            art::paint_buddy(&painter, &entry.dressed, buddy::standing(&entry.dressed, ground, fit.len(side)), fit.len(side), pose);
        }
        let name_x = x + 190.0;
        let color = if entry.you() { kit::accent() } else { pal::warm_white() };
        // The figure from the right, the name in what is left.
        let most = (wide - 190.0) * if village { 0.56 } else { 0.5 };
        let unit = (!entry.unit.is_empty()).then(|| fit::line(&painter, fit.len(most * 0.6), LEAST_TEXT, fit.font(text, 20.0), 0.0, pal::muted(), entry.unit));
        let unit_wide = unit.as_ref().map_or(0.0, |g| g.size().x / fit.k + 8.0);
        let said = match &entry.before {
            Some(before) => format!("{before} · {}", entry.value),
            None => entry.value.clone(),
        };
        let badge = if entry.standing.is_some() { 66.0 } else { 0.0 };
        let value_most = (most - unit_wide - badge).max(40.0);
        let right = x + wide - 6.0;
        if let Some(unit) = unit {
            let size = unit.size();
            painter.galley(fit.pos(right, middle + 3.0) - vec2(size.x, size.y / 2.0), unit, pal::muted());
        }
        // Where both don't fit, the badge says the prestige.
        let whole = painter.layout_no_wrap(said.clone(), fit.font(mono_bold, 28.0), color).size().x <= fit.len(value_most);
        let said = if whole || entry.standing.is_none() { &said } else { &entry.value };
        let value = fit.words(&painter, right - unit_wide, middle, Align::Max, mono_bold, 28.0, 0.0, pal::warm_white(), value_most, said);
        let mut end = (value.left() - fit.origin.x) / fit.k;
        if let Some(standing) = &entry.standing {
            end -= badge;
            levels::emblem(&painter, fit.rect(end, middle - 27.0, 54.0, 54.0), standing, entry.dressed.branch(), false);
        }
        fit.words(&painter, name_x, middle, Align::Min, text_strong, 28.0, 0.0, color, (end - name_x - 14.0).max(30.0), &entry.name);
        response.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }

    /// Asking, no answer, or nobody on the board: between `foot` and `line`.
    #[allow(clippy::too_many_arguments)]
    fn no_rows(&mut self, ui: &mut egui::Ui, fit: Fit, sizes: &Sizes, (foot, line): (f32, f32), what: &Middle, chosen: Choice, holder: Option<&(Sticker, String)>, who: &Who, moves: bool) {
        let painter = ui.painter().clone();
        let middle = sizes.wide / 2.0;
        let text_wide = sizes.wide.min(900.0);
        if let Middle::Bare(words) = what {
            let step = if sizes.small { 200.0 } else { 260.0 };
            let top = foot + ((line - foot - 540.0) / 2.0).max(10.0);
            let base = top + 180.0 + sizes.heights[0] * 0.6;
            for (slot, place) in [1, 0, 2].into_iter().enumerate() {
                let x = middle - step * 1.5 - 14.0 + slot as f32 * (step + 14.0);
                let tall = sizes.heights[place] * 0.6;
                bare_step(fit, &painter, fit.rect(x, base - tall, step, tall));
            }
            let trophy = match chosen {
                Choice::Game(id) => shelf::gold(id),
                Choice::Village(_) => Sticker::TrophyCupGold,
            };
            let art = fit.rect(middle - 85.0, base - sizes.heights[0] * 0.6 - 170.0, 170.0, 170.0);
            sticker::paint_in(&painter, sticker::fitted(art, trophy, 1.0), trophy, Pose { alpha: 0.9, ..Pose::default() });
            let more = fit.two_lines(&painter, middle, base + 44.0, Align::Center, text, 30.0, pal::text(), text_wide, words);
            if let Some((_, words)) = holder {
                fit.words(&painter, middle, base + 92.0 + more, Align::Center, text_strong, 26.0, 0.0, pal::amber(), sizes.wide, words);
            }
            return;
        }
        let top = foot + ((line - foot - 580.0) / 2.0).max(0.0);
        let ground = fit.pos(middle, top + 390.0);
        let watched = moves && kit::smooth::watched(ui.ctx());
        if watched {
            kit::smooth::next(ui.ctx());
        }
        let time = ui.input(|i| i.time);
        if matches!(what, Middle::Asking) {
            igloo_art::paint_host(&painter, "idle", if watched { time } else { 0.0 }, watched, ground, fit.len(340.0) / 23.0);
            fit.two_lines(&painter, middle, top + 430.0, Align::Center, text, 30.0, pal::text(), text_wide, "Asking the Walrus...");
            return;
        }
        let full = 270.0;
        let size = full * who.dressed.relative_size();
        let pose = Pose { play: Some((Play::Sleep, if watched { time } else { 0.0 })), ..Pose::default() };
        art::paint_stage(&painter, &who.dressed, buddy::standing(&who.dressed, ground, fit.len(size)), fit.len(full), pose, None);
        let more = fit.two_lines(&painter, middle, top + 450.0, Align::Center, text, 30.0, pal::text(), text_wide, "The server didn't answer. The boards are kept there.");
        let again = [Part::Words("Try again")];
        if fit.button(ui, fit.rect(middle - 120.0, top + 496.0 + more, 240.0, 74.0), &Button::lit("Try again", &again)).clicked() {
            self.got.remove(self.pick);
            ui.ctx().request_repaint();
        }
    }

    /// The boards on their lit shelf, its line at `line`. Returns its foot.
    fn shelf(&mut self, ui: &mut egui::Ui, fit: Fit, sizes: &Sizes, line: f32, things: &[Choice], chosen: Choice) -> f32 {
        let painter = ui.painter().clone();
        glow_above(&painter, fit.rect(0.0, line - 26.0, sizes.wide, 26.0), kit::accent().gamma_multiply(0.26 * kit::look().glow));
        fit.neon_line(&painter, 0.0, sizes.wide, line, 3.0, kit::accent());

        const GAP: f32 = 10.0;
        const DIVIDER: f32 = 24.0;
        let games = things.iter().filter(|c| matches!(c, Choice::Game(_))).count();
        let (each, tall, picture, per_row) = if sizes.small {
            let each = 185.0_f32;
            (each, 150.0, 72.0, (((sizes.wide + GAP) / (each + GAP)).floor() as usize).max(1))
        } else {
            let n = things.len() as f32;
            (((sizes.wide - GAP * (n - 1.0) - DIVIDER) / n).min(220.0), 176.0, 92.0, things.len())
        };
        let mut y = line + 29.0;
        for (r, row) in things.chunks(per_row).enumerate() {
            let split = !sizes.small && games < things.len();
            let wide = row.len() as f32 * each + (row.len() as f32 - 1.0) * GAP + if split { DIVIDER } else { 0.0 };
            let mut x = (sizes.wide - wide) / 2.0;
            for (i, &thing) in row.iter().enumerate() {
                if split && i == games {
                    painter.vline(fit.pos(x + DIVIDER / 2.0 - GAP / 2.0, 0.0).x, fit.pos(0.0, y + 20.0).y..=fit.pos(0.0, y + tall - 20.0).y, Stroke::new(fit.len(1.5).max(1.0), kit::look().line));
                    x += DIVIDER;
                }
                let rect = fit.rect(x, y, each, tall);
                let response = ui.interact(rect, ui.scope_id().with(("board-pick", r, i)), Sense::click());
                let name = thing.name();
                let on = thing == chosen;
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
                if on {
                    fit.card(&painter, rect, 18.0, 2.0, kit::accent(), 0.8);
                }
                let lift = if response.hovered() { 6.0 } else { 0.0 };
                let art = fit.rect(x + (each - 130.0_f32.min(each - 8.0)) / 2.0, y + tall - 52.0 - picture - lift, 130.0_f32.min(each - 8.0), picture);
                match thing.sticker() {
                    Some(what) => sticker::paint_in(&painter, sticker::fitted(art, what, 1.0), what, Default::default()),
                    None => {
                        let side = art.height().min(art.width());
                        let badge = Rect::from_center_size(art.center(), vec2(side, side));
                        kit::badge::paint(&painter, badge, kit::badge::Badge::new(0, 25), None);
                    }
                }
                let ink = if on { kit::accent() } else { pal::text() };
                fit.words(&painter, x + each / 2.0, y + tall - 28.0, Align::Center, text_strong, 22.0, 0.0, ink, each - 8.0, name);
                if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
                    match thing {
                        Choice::Game(id) => (self.pick, self.village) = (id, None),
                        Choice::Village(board) => self.village = Some(board),
                    }
                    self.cheer = None;
                    ui.ctx().request_repaint();
                }
                x += each + GAP;
            }
            y += tall + GAP;
        }
        y + 8.0
    }
}

/// A step of ice: lit from the top, open at the foot.
fn ice_step(fit: Fit, painter: &Painter, rect: Rect, color: Color32, hot: bool) {
    let radius = fit.len(18.0);
    fit::soft(painter, rect, radius, color.gamma_multiply(if hot { 0.6 } else { 0.4 } * kit::look().glow), fit.len(26.0), false);
    painter.rect_filled(rect, radius, kit::look().ground);
    let top = color.gamma_multiply(if hot { 0.3 } else { 0.2 });
    let mut mesh = egui::Mesh::default();
    let inner = rect.shrink2(vec2(fit.len(3.0), 0.0));
    let high = inner.top() + radius;
    for (p, c) in [
        (pos2(inner.left(), high), top),
        (pos2(inner.right(), high), top),
        (pos2(inner.right(), inner.bottom()), Color32::TRANSPARENT),
        (pos2(inner.left(), inner.bottom()), Color32::TRANSPARENT),
    ] {
        mesh.colored_vertex(p, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
    painter.with_clip_rect(rect.with_max_y(rect.bottom() - 1.0).intersect(painter.clip_rect())).rect_stroke(
        rect.with_max_y(rect.bottom() + radius),
        radius,
        Stroke::new(fit.len(3.0).max(1.0), color),
        StrokeKind::Inside,
    );
}

/// A step nobody stands on yet: dashed, open at the foot.
fn bare_step(fit: Fit, painter: &Painter, rect: Rect) {
    let clip = rect.with_max_y(rect.bottom() - 1.0).intersect(painter.clip_rect());
    fit::dashed(&painter.with_clip_rect(clip), rect.with_max_y(rect.bottom() + fit.len(18.0)), fit.len(18.0), fit.len(3.0).max(1.0), kit::look().line);
}

/// Light that rises from the foot of `rect` and is gone at its top.
fn glow_above(painter: &Painter, rect: Rect, color: Color32) {
    if color == Color32::TRANSPARENT {
        return;
    }
    let mut mesh = egui::Mesh::default();
    for (p, c) in [(rect.left_top(), Color32::TRANSPARENT), (rect.right_top(), Color32::TRANSPARENT), (rect.right_bottom(), color), (rect.left_bottom(), color)] {
        mesh.colored_vertex(p, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}
