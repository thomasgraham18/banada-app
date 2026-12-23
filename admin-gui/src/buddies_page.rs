//! The Buddies page: every friend's buddy and what is in their igloo
//! (shells, treats, Snow Market things), as their app last told the site,
//! and a form to give them some or take some away, and a testing editor for
//! the buddy itself (`buddy_editor`). Gifts go into
//! `usage\buddy-gifts.json`; the site hands each to the friend's app with
//! the lineup, and the app puts it in once (`banada_admin::buddies`).
//! Because it reads the files, it also shows what a separately running
//! server wrote.

use std::time::{SystemTime, UNIX_EPOCH};

use banada_admin::{
    access::Access,
    accounts::People,
    buddies::{self, Row},
    usage,
    village::{self, GoalLine, PotLine, Unreadable},
};
use banada_core::{
    buddy::{Gift, Purse, Wipe, MAX_GIFT},
    pc_card::{PcCard, Storage},
    shells::{ShellChange, Shells},
    village::{Decor, Goal, ACTIVE_SECS},
};
use banada_ui::{
    self as kit,
    buddy::{paint_buddy, paint_stage, Dressed},
    neon,
    sprite::{Play, Pose},
    Item,
};
use eframe::egui::{self, vec2, RichText, Sense};

use crate::{
    layout,
    app::{chrome, App, Screen},
    buddy_editor::{self, EditForm},
    theme::*,
    village_card,
};

/// What the page keeps between frames.
#[derive(Default)]
pub struct BuddiesUi {
    /// Read when the page opens and on Refresh.
    rows: Option<Vec<(Row, String)>>,
    /// The village's pots, read with them.
    pots: Option<Result<Vec<PotLine>, Unreadable>>,
    /// The goal being raised.
    goal: Option<Result<GoalLine, Unreadable>>,
    /// Species claimed by signed-in friends, and how many there are.
    claimed: (usize, usize),
    /// The friend picked in the list: the one shown big.
    selected: Option<String>,
    /// The move asked of the big buddy, and when it began.
    play: Option<(Play, f64)>,
    /// The picked friend's give-or-take form, and what is in it.
    form: Option<(String, GiftForm)>,
    /// Gifts of shells may go past `MAX_GIFT` (testing; off when Admin starts).
    no_limit: bool,
    /// The picked friend's buddy as the testing editor holds it.
    editing: Option<(String, EditForm)>,
    /// The last thing done, for the line under the header.
    said: Option<(bool, String)>,
    /// "Wipe all buddies" was pressed: the question is open, with its
    /// "clear the igloos too" tick.
    wiping: Option<bool>,
    /// The "Snow Market things" view is open, and what it holds.
    things: bool,
    pub stall: crate::stall_card::StallUi,
}

impl BuddiesUi {
    /// Read the files again next frame.
    pub fn refresh(&mut self) {
        self.rows = None;
    }
}

/// Give or take, for each Snow Market thing.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Thing {
    #[default]
    Leave,
    Give,
    Take,
}

#[derive(Clone, Default)]
struct GiftForm {
    shells: i64,
    /// The shells as typed with no limit ("-2.5"), and `Shells::step_names`' step.
    typed: String,
    step: usize,
    sardines: i64,
    salmon: i64,
    jellies: i64,
    things: Vec<(Item, Thing)>,
}

impl GiftForm {
    fn new() -> Self {
        // Millions to start with: the limit is 1 million.
        GiftForm { step: 2, things: Item::ALL.iter().map(|i| (*i, Thing::Leave)).collect(), ..GiftForm::default() }
    }

    /// The shells to give or take. `None`: what is typed isn't an amount.
    fn change(&self, no_limit: bool) -> Option<ShellChange> {
        if !no_limit {
            return Some(self.shells.into());
        }
        let text = self.typed.trim();
        if text.is_empty() {
            return Some(ShellChange::default());
        }
        let (less, number) = match text.strip_prefix(['-', '\u{2212}']) {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let by = Shells::typed(number, self.step)?;
        Some(ShellChange { less: less && !by.is_zero(), by })
    }

    fn gift(&self, no_limit: bool) -> Gift {
        let words = |want: Thing| self.things.iter().filter(|(_, t)| *t == want).filter_map(|(i, _)| word(*i)).collect();
        Gift {
            shells: self.change(no_limit).unwrap_or_default(),
            sardines: self.sardines,
            salmon: self.salmon,
            jellies: self.jellies,
            give: words(Thing::Give),
            take: words(Thing::Take),
            ..Gift::default()
        }
    }
}

/// A Snow Market thing's file word (`bow_tie`).
fn word(item: Item) -> Option<String> {
    match serde_json::to_value(item).ok()? {
        serde_json::Value::String(w) => Some(w),
        _ => None,
    }
}

fn label(word: &str) -> String {
    serde_json::from_value::<Item>(serde_json::Value::String(word.to_owned())).map_or_else(|_| word.replace('_', " "), |i| i.label().to_owned())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What a gift does, in a few words: "+50 shells, −1 sardine, gives Little sled".
fn describe(g: &Gift) -> String {
    let mut parts = Vec::new();
    if !g.shells.is_zero() {
        parts.push(format!("{}{}", if g.shells.less { "\u{2212}" } else { "+" }, g.shells.by.count()));
    }
    for (n, one, many) in [
        (g.sardines, "sardine", "sardines"),
        (g.salmon, "salmon", "salmon"),
        (g.jellies, "aurora jelly", "aurora jellies"),
    ] {
        if n != 0 {
            let sign = if n > 0 { "+" } else { "\u{2212}" };
            parts.push(format!("{sign}{} {}", n.unsigned_abs(), if n.abs() == 1 { one } else { many }));
        }
    }
    if !g.give.is_empty() {
        parts.push(format!("gives {}", g.give.iter().map(|w| label(w)).collect::<Vec<_>>().join(", ")));
    }
    if !g.take.is_empty() {
        parts.push(format!("takes {}", g.take.iter().map(|w| label(w)).collect::<Vec<_>>().join(", ")));
    }
    if let Some(edit) = &g.edit {
        parts.push(buddy_editor::describe(edit));
    }
    parts.join(", ")
}

fn purse_line(p: &Purse) -> String {
    format!(
        "{} · {} · {} · {} · treat jar {}",
        p.shells.count(),
        kit::plural(p.sardines as usize, "sardine"),
        format_args!("{} salmon", p.salmon),
        if p.jellies == 1 { "1 aurora jelly".to_owned() } else { format!("{} aurora jellies", p.jellies) },
        p.jar
    )
}

/// "PC: AMD Ryzen 7 · RTX 4070 · 32 GB · SSD · score 790 (Beast)".
fn pc_line(pc: &PcCard) -> String {
    let memory = if pc.memory_gb > 0 { format!("{} GB", pc.memory_gb) } else { String::new() };
    let storage = if pc.storage == Storage::Unknown { "" } else { pc.storage.label() };
    let facts: Vec<&str> = [pc.processor.as_str(), pc.graphics.as_str(), &memory, storage].into_iter().filter(|s| !s.is_empty()).collect();
    format!("PC: {} · score {} ({})", facts.join(" · "), pc.score(), pc.tier())
}

/// "Out in the village: Door flag, Deck chair".
fn spot_line(words: &[String]) -> String {
    let names: Vec<&str> = words.iter().filter_map(|w| Decor::ALL.iter().find(|d| d.word() == w).map(|d| d.label())).collect();
    format!("Out in the village: {}", names.join(", "))
}

fn load(app: &App) -> Vec<(Row, String)> {
    let Some(ws) = &app.ws else { return Vec::new() };
    let dir = usage::dir_for_site(&ws.site());
    let people = People::load(&dir, Access::read(&dir).unwrap_or_default());
    let hidden = banada_admin::hidden::load(&dir);
    let mut rows: Vec<(Row, String)> = buddies::rows(&dir)
        .into_iter()
        .filter(|r| !hidden.contains(&r.key) || app.known_pcs.contains(&r.key))
        .map(|r| {
            let name = people.name(&r.key);
            (r, name)
        })
        .collect();
    // Named friends first, by name; then the rest by their buddy's name.
    rows.sort_by_cached_key(|(r, name)| (name.is_empty(), name.to_lowercase(), r.card.as_ref().map(|c| c.name.to_lowercase()), r.key.clone()));
    rows
}

fn pots(app: &App) -> Option<Result<Vec<PotLine>, Unreadable>> {
    let dir = usage::dir_for_site(&app.ws.as_ref()?.site());
    let people = People::load(&dir, Access::read(&dir).unwrap_or_default());
    Some(village::board(&dir, &people))
}

fn goal(app: &App) -> Option<Result<GoalLine, Unreadable>> {
    let dir = usage::dir_for_site(&app.ws.as_ref()?.site());
    let people = People::load(&dir, Access::read(&dir).unwrap_or_default());
    Some(village::goals(&dir, &people, now()))
}

/// Who has opened Banada lately, for the size of a newly picked goal.
fn active(dir: &std::path::Path) -> Vec<(String, u64)> {
    let people = People::load(dir, Access::read(dir).unwrap_or_default());
    let since = now().saturating_sub(ACTIVE_SECS);
    let rows = buddies::rows(dir).into_iter().filter(|r| r.card.is_some() && r.last >= since && people.is_friend(&r.key));
    rows.map(|r| (r.key, r.last)).collect()
}

fn claimed(app: &App) -> (usize, usize) {
    let Some(ws) = &app.ws else { return (0, 0) };
    let dir = usage::dir_for_site(&ws.site());
    let people = People::load(&dir, Access::read(&dir).unwrap_or_default());
    buddies::claimed(&dir, &people.accounts)
}

/// What was pressed, done after drawing.
enum Action {
    Send(String, Box<Gift>),
    Cancel(String, String),
    /// `true`: the igloos too.
    Wipe(bool),
    /// What the group raises next.
    Raise(Goal),
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Buddies);
    if app.buddies_ui.rows.is_none() {
        let rows = load(app);
        app.buddies_ui.rows = Some(rows);
        app.buddies_ui.claimed = claimed(app);
        app.buddies_ui.pots = pots(app);
        app.buddies_ui.goal = goal(app);
    }
    let mut refresh = false;
    let mut action: Option<Action> = None;
    let ui_state = &mut app.buddies_ui;
    let now = now();
    let last = app.ws.as_ref().map(|ws| buddies::last_wipe(&usage::dir_for_site(&ws.site()))).unwrap_or_default();

    let status = (app.progress.clone(), app.status.clone(), app.busy.clone());

    if ui_state.things {
        draw_things(app, ui, &status);
        return;
    }
    let mut to_things = false;

    // Someone is always picked, and their forms are ready.
    let rows = ui_state.rows.as_deref().unwrap_or(&[]);
    let picked = rows.iter().position(|(r, _)| Some(&r.key) == ui_state.selected.as_ref()).or_else(|| (!rows.is_empty()).then_some(0));
    if let Some((row, _)) = picked.map(|i| &rows[i]) {
        ui_state.selected = Some(row.key.clone());
        if ui_state.form.as_ref().is_none_or(|f| f.0 != row.key) {
            ui_state.form = Some((row.key.clone(), GiftForm::new()));
        }
        if ui_state.editing.as_ref().is_none_or(|e| e.0 != row.key) {
            ui_state.editing = EditForm::new(row).map(|f| (row.key.clone(), f));
        }
    }
    let form = &mut ui_state.form;
    let no_limit = &mut ui_state.no_limit;
    let editing = &mut ui_state.editing;
    let said = &ui_state.said;
    let wiping = &mut ui_state.wiping;
    let selected = &mut ui_state.selected;
    let play = &mut ui_state.play;
    let claimed = ui_state.claimed;
    let pots = ui_state.pots.as_ref();
    let goal = ui_state.goal.as_ref();

    layout::page(ui, "buddies", |ui| {
        refresh = layout::header(ui, "Buddies", "Everyone's buddy and igloo, and what you give them.", |ui| {
            outline_button(ui, "Refresh", true)
        });
        crate::mods_page::status_line(ui, &status.0, &status.1, &status.2);
        to_things = views(ui, false);
        let (taken, all) = claimed;
        ui.horizontal_wrapped(|ui| {
            if all > 0 {
                let line = if taken >= all {
                    format!("All {all} animals are taken: from now on new friends get a repeat. Add species, or hand-pick one.")
                } else {
                    format!("{taken} of {all} animals are taken. Each new friend rolls among the rest.")
                };
                ui.label(RichText::new(line).color(kit::pal::text_body()));
            }
            ui.label(RichText::new("How gifts work").color(ACCENT)).on_hover_text(
                "What you see is what their Banada last told the site. A gift arrives the next time their Banada is \
                 open (within a minute), and counts once. Taking never goes below nothing, and only gifts show them \
                 a note.",
            );
        });
        if let Some((ok, text)) = said {
            ui.label(RichText::new(text).color(if *ok { kit::pal::mint() } else { kit::pal::error() }));
        }
        ui.add_space(12.0);

        let parts = [neon::column(1.0, 0), neon::column(1.25, 1), neon::column(1.15, 1)];
        neon::columns(ui, &parts, |ui, part| match part {
            0 => {
                layout::card(ui, "Everyone", |_| (), |ui| {
                    if rows.is_empty() {
                        neon::note(ui, "No buddies yet. A friend's buddy shows up here once their Banada has written to the site.");
                    }
                    for (row, name) in rows {
                        if list_row(ui, row, name, selected.as_ref() == Some(&row.key)) {
                            *selected = Some(row.key.clone());
                            *play = None;
                        }
                    }
                });
                if let Some(line) = goal {
                    ui.add_space(neon::section_gap());
                    if let Some(pick) = village_card::draw_goal(ui, line) {
                        action = Some(Action::Raise(pick));
                    }
                }
                if let Some(pots) = pots {
                    ui.add_space(neon::section_gap());
                    village_card::draw(ui, pots);
                }
                ui.add_space(neon::section_gap());
                // Stays open while it is asking.
                if wiping.is_some() {
                    if let Some(a) = wipe_card(ui, wiping, last, now) {
                        action = Some(a);
                    }
                } else {
                    neon::fold(ui, "wipe", "Reset all buddies", "asks twice", false, |ui| {
                        if let Some(a) = wipe_card(ui, wiping, last, now) {
                            action = Some(a);
                        }
                    });
                }
            }
            1 => {
                if let Some((row, name)) = picked.map(|i| &rows[i]) {
                    big_buddy(ui, row, name, play);
                }
            }
            _ => {
                let Some((row, _)) = picked.map(|i| &rows[i]) else { return };
                ui.push_id(&row.key, |ui| {
                    layout::card(ui, "Give or take", |_| (), |ui| {
                        if let Some((_, f)) = form.as_mut() {
                            if let Some(a) = gift_form(ui, &row.key, f, no_limit) {
                                action = Some(a);
                            }
                        }
                        if let Some((_, f)) = editing.as_mut() {
                            neon::fold(ui, "editor", "Testing tool: edit their buddy", "", false, |ui| {
                                if let Some(gift) = buddy_editor::draw(ui, &row.key, f) {
                                    action = Some(Action::Send(row.key.clone(), Box::new(gift)));
                                }
                            });
                        }
                    });
                    if !row.gifts.is_empty() {
                        ui.add_space(neon::section_gap());
                        if let Some(a) = sent(ui, row, now) {
                            action = Some(a);
                        }
                    }
                    ui.add_space(neon::section_gap());
                    about(ui, row, now);
                });
            }
        });
    });

    let Some(ws) = &app.ws else { return };
    let dir = usage::dir_for_site(&ws.site());
    let state = &mut app.buddies_ui;
    state.things |= to_things;
    match action {
        Some(Action::Send(key, gift)) => {
            let what = describe(&gift);
            state.said = Some(match buddies::send_gift(&dir, &key, *gift, now) {
                Ok(_) => {
                    (state.form, state.editing) = (None, None);
                    refresh = true;
                    (true, format!("Sent: {what}. It arrives the next time their Banada is open."))
                }
                Err(e) => (false, format!("Couldn't send that: {e}")),
            });
        }
        Some(Action::Cancel(key, id)) => {
            state.said = Some(match buddies::cancel_gift(&dir, &key, &id) {
                Ok(true) => (true, "Taken back before it arrived.".to_owned()),
                Ok(false) => (false, "It already arrived. Send the opposite to undo it.".to_owned()),
                Err(e) => (false, format!("Couldn't take it back: {e}")),
            });
            refresh = true;
        }
        Some(Action::Wipe(everything)) => {
            (state.wiping, state.form, state.editing) = (None, None, None);
            state.said = Some(match buddies::wipe(&dir, everything, now) {
                Ok(_) => (true, "Buddies wiped. Each friend hatches again the next time their Banada is open.".to_owned()),
                Err(e) => (false, format!("Couldn't wipe the buddies: {e}")),
            });
            refresh = true;
        }
        Some(Action::Raise(pick)) => {
            state.said = Some(match village::pick_goal(&dir, pick, &active(&dir)) {
                Ok(true) => (true, format!("{} is being raised. Friends see it within a minute.", pick.label())),
                Ok(false) => (false, "Shares are already in the one being raised, or that one stands already.".to_owned()),
                Err(e) => (false, format!("Couldn't pick it: {e}")),
            });
            refresh = true;
        }
        None => {}
    }
    if refresh {
        state.refresh();
    }
}

/// The page's two views. True: the other one was picked.
fn views(ui: &mut egui::Ui, things: bool) -> bool {
    let picked = kit::tabs(ui, &["Buddies", "Snow Market things"], usize::from(things));
    ui.add_space(8.0);
    picked.is_some_and(|i| i != usize::from(things))
}

type Status = (Option<String>, Option<(String, bool)>, Option<String>);

/// The owner's own things on the friends' stall (`stall_card`).
fn draw_things(app: &mut App, ui: &mut egui::Ui, status: &Status) {
    let mut back = false;
    layout::page(ui, "buddies-things", |ui| {
        layout::header(ui, "Buddies", "Your own things for the friends' Snow Market, without a release.", |ui| {
            crate::stall_card::publish_button(app, ui);
        });
        crate::mods_page::status_line(ui, &status.0, &status.1, &status.2);
        back = views(ui, true);
        crate::stall_card::draw(app, ui);
    });
    app.buddies_ui.things &= !back;
}

/// A friend in the list: their buddy small, their name and its name.
fn list_row(ui: &mut egui::Ui, row: &Row, name: &str, selected: bool) -> bool {
    let who = if name.is_empty() { "Not named yet" } else { name };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, who));
    let painter = ui.painter();
    if selected {
        painter.rect_filled(egui::Rect::from_min_size(rect.min + vec2(0.0, 8.0), vec2(3.0, rect.height() - 16.0)), 2, ACCENT);
    }
    if let Some(card) = &row.card {
        let dressed = Dressed::from_card(card);
        let size = 42.0 * dressed.relative_size();
        paint_buddy(painter, &dressed, egui::pos2(rect.left() + 34.0, rect.bottom() - 6.0), size, Pose::default());
    }
    let color = if selected || response.hovered() { ACCENT } else { kit::pal::text() };
    let x = rect.left() + 68.0;
    painter.text(egui::pos2(x, rect.center().y - 9.0), egui::Align2::LEFT_CENTER, who, bold(14.0), color);
    let line = match &row.card {
        Some(card) => format!("{} · {}", card.name, card.buddy.species.label()),
        None => "Buddy not shared".to_owned(),
    };
    painter.text(egui::pos2(x, rect.center().y + 11.0), egui::Align2::LEFT_CENTER, line, regular(12.5), kit::pal::muted());
    painter.hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, kit::tokens::look().line_soft));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The picked friend's buddy, big and moving, as their Banada draws it.
fn big_buddy(ui: &mut egui::Ui, row: &Row, name: &str, play: &mut Option<(Play, f64)>) {
    neon::panel(ui, kit::pal::cyan(), |ui| {
        let Some(card) = &row.card else {
            neon::note(ui, "Usage is off in their Settings: their buddy isn't shared.");
            return;
        };
        let who = if name.is_empty() { "Not named yet" } else { name };
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(&card.name).font(bold(24.0)).color(kit::pal::warm_white()));
            let stage = card.stage().name(card.buddy.species);
            ui.label(RichText::new(format!("{who} · {} · {stage}", card.buddy.species.label())).color(kit::pal::text_body()));
        });
        let time = ui.input(|i| i.time);
        // A hello or a hop ends by itself; sleep lasts.
        if play.is_some_and(|(p, at)| p != Play::Sleep && time - at > 4.0) {
            *play = None;
        }
        // No taller than a small window shows whole.
        let height = (ui.available_width() * 0.85).min(ui.ctx().content_rect().height() - 360.0).clamp(260.0, 460.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Say hello"));
        if response.clicked() {
            *play = Some((Play::Wave, time));
        }
        let dressed = Dressed::from_card(card);
        let pose = Pose { play: play.map(|(p, at)| (p, time - at)), ..Pose::default() };
        paint_stage(ui.painter(), &dressed, rect.center_bottom() - vec2(0.0, 14.0), height * 0.62, pose, Some(time));
        response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if banada_ui::smooth::watched(ui.ctx()) {
            banada_ui::smooth::next(ui.ctx());
        }
        ui.horizontal_wrapped(|ui| {
            for (label, p) in [("Idle", None), ("Happy", Some(Play::Happy)), ("Wave", Some(Play::Wave)), ("Sleep", Some(Play::Sleep))] {
                if kit::small_button(ui, label, true) {
                    *play = p.map(|p| (p, time));
                }
            }
        });
    });
}

/// What was sent to them, the newest first.
fn sent(ui: &mut egui::Ui, row: &Row, now: u64) -> Option<Action> {
    let mut action = None;
    layout::card(ui, "Sent", |_| (), |ui| {
        for (gift, got) in row.gifts.iter().rev() {
            ui.horizontal_wrapped(|ui| {
                let (color, state) = if *got { (kit::pal::mint(), "arrived") } else { (kit::pal::amber(), "waiting") };
                ui.label(RichText::new(state).font(mono(12.0)).color(color));
                ui.label(RichText::new(describe(gift)).color(kit::pal::text_body()));
                ui.label(RichText::new(usage::format_ago(gift.made, now)).color(kit::pal::muted()));
                if !*got && kit::small_button(ui, "Take back", true) {
                    action = Some(Action::Cancel(row.key.clone(), gift.id.clone()));
                }
            });
            neon::rule(ui);
        }
    });
    action
}

/// Everything their Banada last told the site.
fn about(ui: &mut egui::Ui, row: &Row, now: u64) {
    layout::card(ui, "About", |_| (), |ui| {
        let line = |ui: &mut egui::Ui, text: String, color: egui::Color32| {
            ui.label(RichText::new(text).color(color));
            neon::rule(ui);
        };
        if let Some(card) = &row.card {
            let stage = card.stage().name(card.buddy.species);
            let text = format!(
                "{} · {stage} · {} · best Snow Run {} m",
                card.buddy.species.label(),
                kit::plural(card.days as usize, "day"),
                banada_ui::format::thousands(card.best)
            );
            line(ui, text, kit::pal::text_body());
        }
        match &row.purse {
            Some(p) => {
                line(ui, purse_line(p), kit::pal::text());
                if !p.owned.is_empty() {
                    let owned: Vec<String> = p.owned.iter().map(|w| label(w)).collect();
                    line(ui, format!("Owns: {}", owned.join(", ")), kit::pal::text_body());
                }
            }
            None => line(ui, "Igloo not known yet: their Banada is older than this page.".to_owned(), kit::pal::muted()),
        }
        if row.visits > 0 {
            line(ui, format!("Had {} over so far", kit::plural(row.visits as usize, "visiting buddy")), kit::pal::text_body());
        }
        if !row.spot.is_empty() {
            line(ui, spot_line(&row.spot), kit::pal::text_body());
        }
        // Only friends who switched it on have one.
        if let Some(pc) = &row.pc {
            line(ui, pc_line(pc), kit::pal::text_body());
        }
        if let Some(r) = row.reroll {
            let text = if r.done {
                "Reroll: used.".to_owned()
            } else {
                format!("Reroll: choosing, {} is on offer and held for them.", r.offer.label())
            };
            line(ui, text, kit::pal::text_body());
        }
        if row.last > 0 {
            line(ui, format!("Last change {}", usage::format_ago(row.last, now)), kit::pal::muted());
        }
    });
}

/// Big and red on purpose: it starts everyone over.
fn red_button(ui: &mut egui::Ui, label: &str) -> bool {
    let text = RichText::new(label).font(bold(18.0)).color(kit::pal::warm_white());
    let button = egui::Button::new(text).fill(kit::tokens::ERROR.gamma_multiply(0.55)).stroke(egui::Stroke::new(2.0, kit::tokens::ERROR));
    // Its bounce moves only the picture: where to press stays put.
    let (rect, _) = ui.allocate_exact_size(vec2(320.0, 56.0), egui::Sense::hover());
    let response = ui.interact(rect, ui.scope_id().with(label), egui::Sense::click());
    let lift = kit::bounce(ui, &response);
    ui.put(rect.translate(vec2(0.0, lift)), button.min_size(rect.size()).sense(egui::Sense::hover()));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Start everyone over. It asks once more, since there is no undo.
fn wipe_card(ui: &mut egui::Ui, wiping: &mut Option<bool>, last: Wipe, now: u64) -> Option<Action> {
    let mut action = None;
    ui.scope(|ui| {
        if wiping.is_some() {
            kit::mono_label(ui, "RESET ALL BUDDIES", 12.0, kit::pal::error(), 0.14);
        }
        ui.label(RichText::new("Everyone's buddy goes and they hatch again: new animal, name, aura, age and hats.").color(kit::pal::text_body()));
        if last.number > 0 {
            ui.label(RichText::new(format!("Last reset {}", usage::format_ago(last.at, now))).color(kit::pal::muted()));
        }
        ui.add_space(6.0);
        let Some(mut everything) = *wiping else {
            if red_button(ui, "RESET ALL BUDDIES") {
                *wiping = Some(false);
            }
            return;
        };
        ui.checkbox(&mut everything, "Also clear shells, food, Snow Market things, village and scores");
        *wiping = Some(everything);
        let kept = if everything {
            "Nothing is kept but Wrapped."
        } else {
            "Shells, food, Snow Market things, village, scores and Wrapped are kept."
        };
        ui.label(RichText::new(kept).color(kit::pal::text()));
        ui.label(
            RichText::new(
                "This can't be undone. It needs the site server and everyone's Banada to be a version with the wipe: \
                 a friend on an older one drops out of the lineup until they update.",
            )
            .color(kit::pal::amber()),
        );
        ui.horizontal(|ui| {
            if red_button(ui, "Yes, reset everyone's buddy") {
                action = Some(Action::Wipe(everything));
            }
            if kit::small_button(ui, "Cancel", true) {
                *wiping = None;
            }
        });
    });
    action
}

fn gift_form(ui: &mut egui::Ui, key: &str, f: &mut GiftForm, no_limit: &mut bool) -> Option<Action> {
    let mut action = None;
    ui.add_space(10.0);
    ui.label(RichText::new("Give with a plus, take with a minus.").color(kit::pal::text_body()));
    ui.add_space(4.0);
    if *no_limit {
        ui.horizontal(|ui| {
            let label = ui.label(RichText::new("Shells").color(kit::pal::text()));
            ui.add(egui::TextEdit::singleline(&mut f.typed).hint_text("2.5, or -2.5 to take").desired_width(170.0)).labelled_by(label.id);
            let names: Vec<&str> = Shells::step_names().collect();
            egui::ComboBox::from_id_salt("step").selected_text(names[f.step]).show_ui(ui, |ui| {
                for (step, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut f.step, step, *name);
                }
            });
        });
        ui.add_space(4.0);
    }
    egui::Grid::new(("gift", key)).num_columns(3).spacing(vec2(12.0, 6.0)).show(ui, |ui| {
        for (label, n, steps) in [
            ("Shells", &mut f.shells, [-100, 100, 500]),
            ("Sardines", &mut f.sardines, [-1, 1, 5]),
            ("Salmon", &mut f.salmon, [-1, 1, 3]),
            ("Aurora jellies", &mut f.jellies, [-1, 1, 2]),
        ] {
            if *no_limit && label == "Shells" {
                continue;
            }
            ui.label(RichText::new(label).color(kit::pal::text()));
            ui.add(egui::DragValue::new(n).range(-buddies_max()..=buddies_max()).speed(1.0));
            ui.horizontal(|ui| {
                for step in steps {
                    let text = if step > 0 { format!("+{step}") } else { format!("\u{2212}{}", -step) };
                    if kit::small_button(ui, &text, true) {
                        *n = (*n + step).clamp(-buddies_max(), buddies_max());
                    }
                }
            });
            ui.end_row();
        }
    });
    ui.checkbox(no_limit, "No limit on shells (testing)");
    let change = f.change(*no_limit);
    let warning = match change {
        None => Some("That isn't an amount. Type a number like 2.5 and pick its size."),
        Some(c) if c.by > Shells::from(MAX_GIFT.unsigned_abs()) => Some(
            "A friend whose Banada is older than this limit switch doesn't get it all: 1 million, or nothing \
             until they update. For an exact number now, use the testing tool below.",
        ),
        Some(c) if !*no_limit && c.by == Shells::from(MAX_GIFT.unsigned_abs()) => {
            Some("One gift stops at 1 million. Switch the limit off to give more.")
        }
        _ => None,
    };
    if let Some(text) = warning {
        ui.label(RichText::new(text).color(kit::pal::amber()));
    }
    ui.add_space(8.0);
    let chosen = f.things.iter().filter(|(_, t)| *t != Thing::Leave).count();
    let note = if chosen == 0 { String::new() } else { format!("{chosen} picked") };
    neon::fold(ui, "things", "Snow Market things", &note, false, |ui| {
    ui.label(RichText::new("Click to cycle: leave, give, take.").color(kit::pal::text_body()));
    ui.horizontal_wrapped(|ui| {
        for (item, thing) in &mut f.things {
            let text = match thing {
                Thing::Leave => item.label().to_owned(),
                Thing::Give => format!("+ {}", item.label()),
                Thing::Take => format!("\u{2212} {}", item.label()),
            };
            let color = match thing {
                Thing::Leave => kit::pal::muted(),
                Thing::Give => kit::pal::mint(),
                Thing::Take => kit::pal::error(),
            };
            let button = egui::Button::new(RichText::new(text).color(color)).stroke(egui::Stroke::new(1.0, color)).fill(BG);
            if ui.add(button).clicked() {
                *thing = match thing {
                    Thing::Leave => Thing::Give,
                    Thing::Give => Thing::Take,
                    Thing::Take => Thing::Leave,
                };
            }
        }
    });
    });
    ui.add_space(10.0);
    let gift = f.gift(*no_limit);
    ui.horizontal(|ui| {
        let ready = !gift.is_empty() && change.is_some();
        if primary_button(ui, "Send", ready) {
            action = Some(Action::Send(key.to_owned(), Box::new(gift.clone())));
        }
        if ready {
            ui.label(RichText::new(describe(&gift)).color(kit::pal::text_body()));
        }
    });
    action
}

fn buddies_max() -> i64 {
    MAX_GIFT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gift_reads_like_a_sentence() {
        let g = Gift { shells: 50.into(), sardines: -1, jellies: 2, give: vec!["bow_tie".into()], take: vec!["sled".into()], ..Gift::default() };
        assert_eq!(describe(&g), "+50 shells, \u{2212}1 sardine, +2 aurora jellies, gives Bow tie, takes Little sled");
        let mut f = GiftForm::new();
        assert!(f.gift(false).is_empty());
        f.things[0].1 = Thing::Give;
        assert_eq!(f.gift(false).give, ["aurora_scarf"]);
        // With no limit the typed amount counts, and only then.
        (f.typed, f.step) = ("-2.5".into(), 3);
        assert!(f.gift(false).shells.is_zero());
        assert_eq!(f.gift(true).shells, ShellChange { less: true, by: Shells::pow10(8).times(25) });
        f.typed = "lots".into();
        assert_eq!(f.change(true), None);
    }
}
