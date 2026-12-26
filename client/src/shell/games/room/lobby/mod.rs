//! The game room's own page: the shelf of games, Mr. Walrus's table with the
//! one picked, and who is waiting, Game Night and the two boards. Laid out in
//! the approved drawing's units (`kit::fit`): three columns on a full page,
//! and on a small one a column that scrolls over a dock with the picked game.

mod bet;
mod cards;
pub mod games;
pub mod night;
mod scene;
mod seats;
mod small;
mod waiting;

use banada_core::{
    buddy::Friend,
    gamenight::NightState,
    gamenight_result::NightGame,
    rooms::{Ask, RoomView},
    talk::Tally,
};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::{Arrangement, Fit, Sheet},
    text,
};
use eframe::egui::{self, vec2, Align, Painter, Pos2, Rect, Sense, UiBuilder, Vec2};
use serde_json::Value;

use self::games::{Choice, Filter, Known, Marks, Shelf, Tile, Why};
use super::{kind_of, now_ms, screens::screen, GameRoom, ME};
use crate::services::cuts::{cut, Cut};
use crate::shell::{
    buddy::{self, lineup},
    games::{top_bar, Desk, Page, Purse, Who},
    Nav,
};

/// Where the columns start under the top, and how far their end is from it.
const TOP: f32 = 104.0;
const UNDER: f32 = 26.0;
/// The room a scrolled column keeps at its sides for the cards' glow.
const GLOW: f32 = 24.0;

#[derive(Default)]
pub struct Lobby {
    /// What the site last said of the hands of the day, for Igloo 21's row.
    pub today: Option<String>,
    /// The game picked on the shelf: the one on the table.
    pub chosen: Option<Choice>,
    pub(super) filter: Filter,
    pub picking: night::Picking,
    /// The choices made for the picked game, as its screen last had them.
    options: Value,
    /// How large those choices were drawn (points), to lay the page round them.
    options_size: Vec2,
    /// The game on the table, and when it was laid there.
    laid: (Option<Choice>, f64),
    /// The dock's choices were asked for, on a window too low to just show them.
    unfolded: bool,
    /// How tall the small page's dock was (units).
    dock: f32,
    /// What the right column had left over (units), to open up its parts.
    loose: f32,
}

/// What a frame of the page shows.
struct Seen {
    tiles: Vec<Tile>,
    tickets: Vec<waiting::Ticket>,
    /// Why to play each game now.
    why: Vec<(Choice, Why)>,
    night: Option<NightState>,
    boards: cards::Boards,
    thaw: cards::Thaw,
}

/// What was pressed, to be done once the page is drawn.
#[derive(Default)]
struct Did {
    nav: Option<Nav>,
    shelf: Option<Choice>,
    bet: Option<bet::Pressed>,
    ticket: Option<u64>,
    night: Option<night::Press>,
}

/// `d` standing on `ground` in a picture `wide` points square.
fn stand_buddy(painter: &Painter, d: &Dressed, ground: Pos2, wide: f32, flip: bool) {
    let size = wide * (0.8 + 0.2 * d.relative_size().min(1.0));
    let foot = buddy::standing(d, ground, size);
    art::paint_buddy(painter, d, foot, size, kit::sprite::Pose { flip, ..Default::default() });
}

/// Mr. Walrus at his table with Igloo 21 on it and `dressed` beside it, as a
/// picture: the board's top middle at `top`, `width` points wide.
pub(in crate::shell) fn backdrop(ui: &egui::Ui, top: Pos2, width: f32, dressed: Dressed, moves: bool) {
    let k = width / scene::WIDTH;
    let shown = games::shelf().into_iter().find(|t| t.choice == Choice::Page(Page::Igloo21));
    let board = Fit::new(top - vec2(width / 2.0, 0.0), k);
    let scene = scene::Scene {
        sign: None,
        color: shown.map_or(kit::pal::violet(), |s| s.color),
        picture: shown.map_or(|_, _, _| {}, |s| s.picture),
        dressed,
        name: "",
        players: None,
        since: 1.0,
        moves,
        deep: 0.0,
        bare: true,
    };
    Fit::page_whole(ui).walls(ui);
    scene::draw(ui, board, &scene);
}

/// A playtest's room has no side column, so it can be drawn lower than the
/// whole page, and the smallest window needs no scroll bar.
const GUEST_LEAST: f32 = 1250.0;

/// `sheet` as this room uses it.
pub(super) fn sized(ctx: &egui::Context, mut sheet: Sheet) -> Sheet {
    if matches!(sheet.arrangement, Arrangement::Full) && crate::shell::playtest::guest(ctx) {
        sheet.size.y = sheet.size.y.min(sheet.shown.max(GUEST_LEAST));
    }
    sheet
}

/// The page under the bar, on a sheet of `sheet`'s size.
pub(super) fn show(room: &mut GameRoom, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<Nav> {
    let sheet = sized(ui.ctx(), Fit::page_whole(ui));
    let seen = look(room, ui.ctx(), desk, friends);
    let now = ui.input(|i| i.time);
    if room.lobby.laid.0 != room.lobby.chosen {
        room.lobby.laid = (room.lobby.chosen, now);
        (room.lobby.options, room.lobby.options_size, room.lobby.unfolded) = (Value::Null, Vec2::ZERO, false);
    }
    let mut did = Did::default();
    match sheet.arrangement {
        Arrangement::Full => full(room, ui, sheet, desk, friends, &seen, &mut did),
        Arrangement::Small => small::show(room, ui, sheet, desk, friends, &seen, &mut did),
    }
    act(room, ui.ctx(), desk, friends, did)
}

/// Gather what the page shows.
fn look(room: &mut GameRoom, ctx: &egui::Context, desk: &Desk, friends: &[Friend]) -> Seen {
    let held = &room.closed.held;
    let rooms: Vec<RoomView> = room
        .solo
        .iter()
        .filter(|r| !held.contains(&r.kind().game))
        .map(|r| r.shown(ME, now_ms()))
        .chain(room.service.as_ref().and_then(|s| s.answer()).into_iter().flat_map(|a| a.rooms.clone()))
        .collect();
    let guest = crate::shell::playtest::guest(ctx);
    let mut tiles = games::shown(held, room.closed.plinko, room.lobby.filter);
    if guest {
        tiles.retain(|t| matches!(t.choice, Choice::Page(page) if crate::shell::playtest::may(page)));
    }
    let waits: Vec<(NightGame, String)> = rooms
        .iter()
        .filter(|r| !r.started && r.your.is_none())
        .filter_map(|r| Some((r.game, lineup::owner(friends.iter().find(|f| Some(&f.key) == r.host.as_ref())?).to_owned())))
        .collect();
    let night = room.service.as_ref().and_then(|s| s.answer()).map(|a| a.night.clone());
    #[cfg(feature = "ui-testing")]
    let night = room.pretend.clone().or(night);
    let tickets = waiting::tickets(room, &rooms, desk, friends);
    // (A guest has no boards, and the site is not asked about them.)
    let (boards, thaw) = if guest {
        (cards::Boards { podium: Vec::new(), line: String::new() }, cards::Thaw { line: String::new(), about: None, by: None })
    } else {
        (boards(room, ctx, desk, friends), thaw(room, desk, friends))
    };
    let why = why(&tiles, &rooms, &waits, &tickets, room.lobby.today.as_deref(), friends);
    Seen { tiles, tickets, why, night, boards, thaw }
}

/// Each tile's row lines, from the tables, the lineup and the site.
fn why(tiles: &[Tile], rooms: &[RoomView], waits: &[(NightGame, String)], tickets: &[waiting::Ticket], today: Option<&str>, friends: &[Friend]) -> Vec<(Choice, Why)> {
    let at = |there: fn(&Friend) -> bool| friends.iter().filter(|f| there(f)).map(|f| lineup::owner(f).to_owned()).collect::<Vec<_>>();
    let (at_igloo, at_holdem) = (at(|f| f.at_table), at(|f| f.at_holdem));
    let pot = NightGame::Igloo21;
    let yours = tickets.iter().find(|t| t.room.game == pot && t.room.your.is_some()).map(|t| (t.title.as_str(), t.room.your.is_some_and(|s| t.room.turn.contains(&s))));
    // The same table the ticket is for, so that the two never differ.
    let open = waits.iter().find(|w| w.0 == pot).map(|w| {
        let seat = tickets.iter().find(|t| t.room.game == pot && !t.room.started && t.room.your.is_none()).and_then(|t| t.notes.first());
        (w.1.as_str(), seat.map(String::as_str))
    });
    let known = Known { at_igloo: &at_igloo, at_holdem: &at_holdem, today, yours, waiting: open.filter(|_| rooms.iter().any(|r| r.game == pot)) };
    tiles.iter().map(|t| (t.choice, games::why(t.choice, &known))).collect()
}

/// The buddy of the lineup key `key`; the player's own for theirs.
fn dressed(key: &str, desk: &Desk, friends: &[Friend]) -> Option<(Option<String>, Dressed)> {
    if key == buddy::key(desk.settings.get()) {
        return Some((None, desk.dressed()));
    }
    let friend = friends.iter().find(|f| f.key == key)?;
    Some((Some(lineup::owner(friend).to_owned()), Dressed::from_card(&friend.card)))
}

/// The top three of all games this month, and where the player stands.
fn boards(room: &mut GameRoom, ctx: &egui::Context, desk: &Desk, friends: &[Friend]) -> cards::Boards {
    let answer = room.side.month(ctx, desk, friends);
    let month: Option<Option<Vec<Tally>>> = answer.map(|a| a.map(|a| a.all.as_ref().map_or_else(Vec::new, |all| all.month.clone())));
    let rows: Vec<(Option<String>, Dressed, u32)> = month.iter().flatten().flatten().filter_map(|t| dressed(&t.key, desk, friends).map(|(name, d)| (name, d, t.wins))).collect();
    let line = match month {
        None => "Asking the Walrus...".to_owned(),
        Some(None) => "The server didn't answer. The boards are kept there.".to_owned(),
        Some(Some(_)) => board_line(&rows.iter().map(|r| (r.0.as_deref(), r.2)).collect::<Vec<_>>()),
    };
    cards::Boards { podium: rows.into_iter().take(3).map(|r| r.1).collect(), line }
}

/// "Jo leads. You are one win behind." `rows`: the month's, most first, the
/// player's without a name.
fn board_line(rows: &[(Option<&str>, u32)]) -> String {
    let Some(&(leader, most)) = rows.first() else { return "Nobody has won this month. The first place is up for grabs.".to_owned() };
    let mine = rows.iter().find(|r| r.0.is_none()).map(|r| r.1);
    let wins = |n: u32| if n == 1 { "one win".to_owned() } else { format!("{n} wins") };
    match (leader, mine) {
        (None, _) => match rows.get(1) {
            Some(&(_, next)) if next < most => format!("You lead, {} ahead.", wins(most - next)),
            Some(_) => "You share the lead.".to_owned(),
            None => "You lead this month.".to_owned(),
        },
        (Some(name), Some(n)) if n < most => format!("{name} leads. You are {} behind.", wins(most - n)),
        (Some(name), Some(_)) => format!("You and {name} share the lead."),
        (Some(name), None) => format!("{name} leads. You haven't won this month."),
    }
}

/// The newest ruling, and who it is about.
fn thaw(room: &GameRoom, desk: &Desk, friends: &[Friend]) -> cards::Thaw {
    let Some(ruling) = room.side.rulings.last() else {
        return cards::Thaw { line: "The court has nothing on its desk.".to_owned(), about: None, by: None };
    };
    let buddy_of = |key: &str| if key.is_empty() { Some(desk.dressed()) } else { dressed(key, desk, friends).map(|d| d.1) };
    cards::Thaw { line: ruling.words.clone(), about: buddy_of(&ruling.about), by: ruling.by.as_deref().and_then(buddy_of) }
}

/// Do what was pressed.
fn act(room: &mut GameRoom, ctx: &egui::Context, desk: &mut Desk, friends: &[Friend], did: Did) -> Option<Nav> {
    if did.shelf.is_some() {
        room.lobby.chosen = did.shelf;
        ctx.request_repaint();
    }
    if let (Some(pressed), Some(kind)) = (did.bet, room.lobby.laid.0.and_then(Choice::table).and_then(kind_of)) {
        let options = room.lobby.options.clone();
        match pressed {
            bet::Pressed::Stake(stake) => room.pick_stake(kind, stake),
            bet::Pressed::Open => {
                let stake = room.buy_ins(desk.igloo.get(), kind).1;
                room.open_table(desk.igloo, kind, stake, options);
            }
            bet::Pressed::Buddies => room.open_solo(kind.game, options, desk, friends),
        }
        ctx.request_repaint();
    }
    if let Some(id) = did.ticket {
        if let Some(at) = room.room(id) {
            if at.your.is_none() && !at.started {
                room.sit(desk.igloo, &at);
            }
            room.at = Some((id, None));
            ctx.request_repaint();
        }
    }
    match did.night {
        Some(night::Press::Ask(ask)) => room.send(Ask::Night { ask }),
        Some(night::Press::Play(game)) => room.play_night(game),
        None => {}
    }
    did.nav
}

fn bar(ui: &mut egui::Ui, fit: Fit, width: f32, desk: &Desk) -> Option<Nav> {
    let who = Who::of(desk.settings.get());
    top_bar(ui, fit, width, Page::GameNight, &who, Some(&Purse { save: desk.igloo.get(), change: None }))
}

/// The "Pick a game" title, its tabs and the shelf under them.
struct Picker {
    title: (f32, f32),
    tabs: [f32; 4],
    top: f32,
    how: Shelf,
    width: f32,
}

fn picker(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, picker: &Picker, desk: &Desk, seen: &Seen, did: &mut Did) -> Option<Choice> {
    let (middle, size) = picker.title;
    let title = fit.title(ui.painter(), 6.0, middle, Align::Min, size, picker.tabs[0] - 36.0, "Pick a game");
    crate::shell::playtest::titled(ui.ctx(), title);
    let guest = crate::shell::playtest::guest(ui.ctx());
    let [x, y, wide, tall] = picker.tabs;
    // Nothing to sort by while no game is ridden alone.
    if !guest && !games::shown(&Default::default(), room.closed.plinko, Filter::Solo).is_empty() {
        let chosen = Filter::ALL.iter().position(|f| f.0 == room.lobby.filter).unwrap_or(0);
        if let Some(i) = fit.segmented(ui, fit.rect(x, y, wide, tall), &Filter::ALL.map(|f| f.1), &kit::fit::tab_colors(), chosen) {
            room.lobby.filter = Filter::ALL[i].0;
            ui.ctx().request_repaint();
        }
    }
    let who = Who::of(desk.settings.get());
    let marks = Marks { opened: who.opened, buddy: &who.name, on_table: room.lobby.chosen, why: &seen.why, moves: desk.moves };
    let pointed = games::draw(ui, fit, picker.top, picker.width, &picker.how, &seen.tiles, &marks);
    did.shelf = pointed.clicked.or(did.shelf);
    pointed.hovered
}

#[allow(clippy::too_many_arguments)]
fn full(room: &mut GameRoom, ui: &mut egui::Ui, sheet: Sheet, desk: &mut Desk, friends: &[Friend], seen: &Seen, did: &mut Did) {
    let fit = sheet.fit;
    let (w, h) = (sheet.size.x, sheet.size.y);
    sheet.walls(ui);
    did.nav = bar(ui, fit, w, desk);
    let bottom = h - UNDER;
    let (left, middle, right) = (sheet.wide([490.0, 680.0, 960.0]), sheet.wide([660.0, 900.0, 1240.0]), sheet.wide([390.0, 500.0, 800.0]));
    let gap = (w - left - middle - right) / 2.0;
    let table_x = left + gap;
    let right_x = table_x + middle + gap;

    // The board of games, its rows filling the height.
    let size = 60.0;
    let tabs = sheet.wide([260.0, 310.0, 340.0]);
    let shelf = Picker {
        title: (TOP - 6.0 + size / 2.0, size),
        tabs: [left - tabs, TOP + 10.0, tabs, 48.0],
        top: TOP + 100.0,
        how: Shelf::full(bottom - TOP - 100.0, seen.tiles.len()),
        width: left,
    };
    let hovered = picker(room, ui, fit, &shelf, desk, seen, did);

    // A playtest's room has no third column: the table has its room.
    if crate::shell::playtest::guest(ui.ctx()) {
        table(room, ui, fit, Table { x: table_x, width: w - table_x, bottom, height: h }, desk, hovered, did);
        ui.allocate_rect(fit.rect(0.0, 0.0, w, h), Sense::hover());
        return;
    }

    // Who is waiting, Game Night and the boards.
    let column = Rect::from_min_size(fit.pos(right_x - GLOW, TOP), fit.vec(right + 2.0 * GLOW, bottom - TOP));
    let mut side = ui.new_child(UiBuilder::new().max_rect(column));
    egui::ScrollArea::vertical().id_salt("room-side").auto_shrink([false, false]).show(&mut side, |ui| {
        let at = Fit::new(ui.cursor().min + vec2(fit.len(GLOW), 0.0), fit.k);
        let width = right;
        // What was left over last frame opens up the parts.
        let loose = room.lobby.loose;
        let mut y = 16.0;
        y += waiting::heading(ui, at, y, width, friends);
        y = tickets(ui, at, y, width, false, &seen.tickets, 0, did) + 28.0 + loose / 2.0;
        y = night_part(room, ui, at, y, width, desk, friends, seen, did) + loose / 2.0;
        // Two units short of the end, or rounding cuts the last card's edge.
        let left = bottom - TOP - y - 2.0;
        let tall = if cut(Cut::Thaw) {
            left.clamp(cards::LEAST_ROW, cards::most_row(width))
        } else {
            left.clamp(2.0 * cards::LEAST_ROW + cards::GAP, 2.0 * cards::most_row(width) + cards::GAP)
        };
        card_row(room, ui, at, cards::Place { y, width, height: tall }, seen);
        let spare = (loose + left - tall).max(0.0);
        if (spare - loose).abs() > 1.0 {
            room.lobby.loose = spare;
            ui.ctx().request_repaint();
        }
        ui.allocate_rect(at.rect(0.0, 0.0, width, y + tall), Sense::hover());
    });

    table(room, ui, fit, Table { x: table_x, width: middle, bottom, height: h }, desk, hovered, did);
    ui.allocate_rect(fit.rect(0.0, 0.0, w, h), Sense::hover());
}

/// The tickets from `start` in `seen`, or that nobody waits. More than two
/// scroll. Returns where they end, with the room under the last one.
#[allow(clippy::too_many_arguments)]
fn tickets(ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, compact: bool, tickets: &[waiting::Ticket], start: usize, did: &mut Did) -> f32 {
    let list = &tickets[start.min(tickets.len())..];
    if tickets.is_empty() {
        return y + waiting::nobody(ui, fit, y, width) + 16.0;
    }
    let mut draw = |ui: &mut egui::Ui, fit: Fit, mut y: f32| {
        for (i, ticket) in list.iter().enumerate() {
            let (tall, pressed) = waiting::draw(ui, fit, y, width, compact, start + i == 0, ticket);
            if pressed {
                did.ticket = Some(ticket.room.id);
            }
            y += tall + 16.0;
        }
        y
    };
    if list.len() <= 2 || compact {
        return draw(ui, fit, y);
    }
    let two = 2.0 * 160.0 + 16.0;
    let frame = Rect::from_min_size(fit.pos(-GLOW, y - GLOW / 2.0), fit.vec(width + 2.0 * GLOW, two + GLOW));
    let mut inner = ui.new_child(UiBuilder::new().max_rect(frame));
    egui::ScrollArea::vertical().id_salt("room-tickets").auto_shrink([false, false]).show(&mut inner, |ui| {
        let at = Fit::new(ui.cursor().min + fit.vec(GLOW, GLOW / 2.0), fit.k);
        let end = draw(ui, at, 0.0);
        ui.allocate_rect(at.rect(0.0, 0.0, width, end), Sense::hover());
    });
    y + two + GLOW / 2.0 + 16.0
}

/// Game Night, once the site has been heard. Returns where the next part goes.
#[allow(clippy::too_many_arguments)]
fn night_part(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, desk: &Desk, friends: &[Friend], seen: &Seen, did: &mut Did) -> f32 {
    let Some(state) = &seen.night else { return y };
    // The night is everyone's, so nothing closed to friends is voted on.
    let hidden = room.closed.held.union(&room.closed.early).copied().collect();
    let (press, end) = night::show(ui, &night::Column { fit, y, width }, state, &mut room.lobby.picking, &hidden, desk, friends);
    did.night = press.or(did.night.take());
    // Countdowns move.
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(20));
    end + 50.0
}

fn card_row(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, place: cards::Place, seen: &Seen) {
    match cards::show(ui, fit, &place, &seen.boards, &seen.thaw) {
        Some(cards::Open::Boards) => room.side.open_boards(),
        Some(cards::Open::Rulings) => room.side.open_rulings(),
        None => return,
    }
    ui.ctx().request_repaint();
}

/// The page's scale at which the choices have their usual size.
const OPTIONS_AT: f32 = 0.68;

/// The picked game's choices, centred on `x` with their top at `y`.
fn options(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, game: NightGame) {
    let Some((_, fresh)) = screen(game) else { return };
    // The same screen each frame, so that its choices stay.
    let screen = room.screens.entry(game as u64).or_insert(fresh);
    let size = room.lobby.options_size;
    let at = fit.pos(x, y) - vec2(size.x / 2.0, 0.0);
    let most = vec2(fit.len(width), ui.ctx().content_rect().height());
    let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(at, most)));
    // The size of the page's own words, as far as they can be read.
    kit::fit::flow(&mut child, (fit.k / OPTIONS_AT).max(0.8));
    child.spacing_mut().item_spacing.y = 4.0;
    room.lobby.options = screen.options(&mut child);
    let drawn = child.min_rect().size();
    let drawn = if drawn.y < 1.0 { Vec2::ZERO } else { drawn };
    if (drawn - size).length() > 0.5 {
        room.lobby.options_size = drawn;
        ui.ctx().request_repaint();
    }
}

/// The most the bet and its buttons spread out, in units.
const MOST_BET: f32 = 960.0;
/// The lit button's share of that.
const OPEN: f32 = 0.56;
/// Said of the game under the pointer.
const CLICK: &str = "Click to put it on the table.";

/// The middle column's place.
struct Table {
    x: f32,
    width: f32,
    bottom: f32,
    height: f32,
}

/// Mr. Walrus's table, the words under it and the bet at the bottom.
fn table(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, place: Table, desk: &Desk, hovered: Option<Choice>, did: &mut Did) {
    let Table { x, width, bottom, height } = place;
    let kind = room.lobby.chosen.and_then(Choice::table).and_then(kind_of);
    let offer = kind.map(|kind| bet::offer(room, desk.igloo.get(), kind, &room.lobby.options));
    // Where the bet starts, from the bottom up.
    let notes = offer.as_ref().map(|o| bet::notes(ui, fit, width.min(MOST_BET), o, false));
    let notes_tall = notes.as_ref().map_or(0.0, |n| n.1);
    let chips = offer.as_ref().is_some_and(|o| !o.chips.is_empty());
    let bet_top = if chips { bottom - 372.0 - (notes_tall - 40.0).max(0.0) } else { bottom - 198.0 - notes_tall };

    // The table above it, smaller when the words need the room.
    let sign_top = TOP - 34.0;
    let under = 34.0;
    let options_tall = room.lobby.options_size.y / fit.k;
    let words_tall = 50.0 + if options_tall > 0.0 { options_tall + 10.0 } else { 0.0 };
    let most = width / scene::WIDTH;
    let room_for = bet_top - 8.0 - sign_top - words_tall - under;
    let k = most.min(room_for / scene::HEIGHT).max(most * 0.4);
    // A tall page grows the table into its room, and shares what is still left
    // over and under it.
    let spare = (height - 1440.0).max(0.0) * 1.2;
    let deep = ((room_for - scene::HEIGHT * k) / k).min(spare).clamp(0.0, scene::DEEPEST);
    let tall = (scene::HEIGHT + deep) * k;
    let down = ((height - 1400.0) * 0.45).min(room_for - tall).max(0.0);
    let board = Fit::new(fit.pos(x + (width - scene::WIDTH * k) / 2.0, sign_top + down), fit.k * k);
    let y0 = sign_top + down + tall + under;
    let middle = x + width / 2.0;

    let shown = hovered.or(room.lobby.chosen).and_then(|c| games::shelf().into_iter().find(|t| t.choice == c));
    let since = ui.input(|i| i.time) - room.lobby.laid.1;
    if scene::dropping(since, desk.moves) {
        kit::smooth::next(ui.ctx());
    }
    let name = desk.name();
    let scene = scene::Scene {
        sign: shown.map(|s| s.name),
        color: shown.map_or(kit::pal::violet(), |s| s.color),
        picture: shown.map_or(|_, _, _| {}, |s| s.picture),
        dressed: desk.dressed(),
        name: &name,
        players: shown.and_then(|s| s.choice.table()).and_then(kind_of).map(|k| (k.min, k.max)),
        since: if hovered.is_some() { 1.0 } else { since },
        moves: desk.moves,
        deep,
        bare: false,
    };
    scene::draw(ui, board, &scene);

    let painter = ui.painter();
    let about = shown.map_or("Pick a game and he puts it on the table.", |s| s.choice.about());
    fit.words(painter, middle, y0 + 23.0, Align::Center, text, 21.0, 0.0, kit::pal::text(), width, about);
    if hovered.is_some() {
        fit.words(painter, middle, y0 + 58.0, Align::Center, text, 18.0, 0.0, kit::pal::muted(), width, CLICK);
        return;
    }
    let game = match room.lobby.chosen {
        Some(Choice::Table(game)) => game,
        Some(choice @ Choice::Page(page)) => {
            let wide = width.min(MOST_BET) * OPEN;
            if bet::play(ui, fit, fit.rect(middle - wide / 2.0, bottom - 190.0, wide, 112.0), 25.0, choice) {
                did.nav = Some(Nav::Go(page));
            }
            return;
        }
        None => return,
    };
    let (Some(offer), Some((notes, _))) = (offer, notes) else { return };
    options(room, ui, fit, middle, y0 + 48.0, width, game);

    // The bet, from the bottom up, no wider than is comfortable.
    let (x, width) = (middle - width.min(MOST_BET) / 2.0, width.min(MOST_BET));
    let at = |dx: f32, y: f32, w: f32, h: f32| fit.rect(x + dx, y, w, h);
    let mut pressed = None;
    if chips {
        let row = bet_top;
        let zoom = 1.06_f32.min((width - 270.0) / bet::chips_width(&offer, 1.0));
        let chips_wide = bet::chips_width(&offer, zoom);
        bet::bet_block(ui, fit, x, row, width - chips_wide - 24.0, &offer);
        pressed = bet::chips(ui, fit, x + width - chips_wide, row, zoom, &offer);
        bet::paint_notes(ui, fit, x, row + 120.0, notes);
    } else {
        bet::paint_notes(ui, fit, x, bet_top, notes);
    }
    let split = width * OPEN;
    let (open, buddies) = (at(0.0, bottom - 190.0, split, 112.0), at(split + 20.0, bottom - 190.0, width - split - 20.0, 112.0));
    did.bet = bet::buttons(ui, fit, open, buddies, &bet::Look { open: 25.0, buddies: 19.0, tip: None }, &offer).or(pressed);
}

#[cfg(test)]
mod tests {
    use super::board_line;

    #[test]
    fn the_board_card_says_where_the_player_stands() {
        assert_eq!(board_line(&[]), "Nobody has won this month. The first place is up for grabs.");
        assert_eq!(board_line(&[(Some("Jo"), 5), (None, 4)]), "Jo leads. You are one win behind.");
        assert_eq!(board_line(&[(Some("Jo"), 5), (None, 2)]), "Jo leads. You are 3 wins behind.");
        assert_eq!(board_line(&[(Some("Jo"), 5), (None, 5)]), "You and Jo share the lead.");
        assert_eq!(board_line(&[(None, 5), (Some("Jo"), 3)]), "You lead, 2 wins ahead.");
        assert_eq!(board_line(&[(Some("Jo"), 5)]), "Jo leads. You haven't won this month.");
    }
}
