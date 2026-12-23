//! The game room's own page: the shelf of games, Mr. Walrus's table with the
//! one picked, and who is waiting, Game Night and the two boards. Laid out in
//! the approved drawing's units (`kit::fit`): three columns on a full page,
//! and on a small one a column that scrolls over a dock with the picked game.

mod bet;
mod cards;
pub mod games;
pub mod night;
mod scene;
mod waiting;

use banada_core::{
    buddy::Friend,
    gamenight::NightState,
    gamenight_result::NightGame,
    rooms::{Ask, RoomView},
    talk::{night_game, Tally},
};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::{soft, Arrangement, Fit, Sheet},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, CursorIcon, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, UiBuilder, Vec2};
use serde_json::Value;

use self::games::{Choice, Filter, Marks, Shelf, Tile};
use super::{kind_of, look_of, now_ms, screens::screen, GameRoom, ME};
use crate::shell::{
    buddy::{self, lineup, Opened},
    games::{pictures, top_bar, Desk, Page, Purse, Who},
    Nav,
};

/// Where the columns start under the top, and how far their end is from it.
const TOP: f32 = 104.0;
const UNDER: f32 = 26.0;
/// The room a scrolled column keeps at its sides for the cards' glow.
const GLOW: f32 = 24.0;

#[derive(Default)]
pub struct Lobby {
    /// The game picked on the shelf.
    pub chosen: Option<NightGame>,
    filter: Filter,
    pub picking: night::Picking,
    /// The choices made for the picked game, as its screen last had them.
    options: Value,
    /// How large those choices were drawn (points), to lay the page round them.
    options_size: Vec2,
    /// The game on the table, and when it was laid there.
    laid: (Option<NightGame>, f64),
    /// How tall the small page's dock was (units).
    dock: f32,
}

/// What a frame of the page shows.
struct Seen {
    tiles: Vec<Tile>,
    /// The game on the table: picked, else the first.
    table: Option<NightGame>,
    tickets: Vec<waiting::Ticket>,
    /// Who waits at an open table, by game.
    waits: Vec<(NightGame, String)>,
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

/// The page under the bar, on a sheet of `sheet`'s size.
pub(super) fn show(room: &mut GameRoom, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<Nav> {
    let sheet = Fit::page(ui);
    let seen = look(room, ui.ctx(), desk, friends);
    let now = ui.input(|i| i.time);
    if room.lobby.laid.0 != seen.table {
        // The first one is there already; a later one drops in.
        let at = if room.lobby.laid.0.is_none() { now - 1.0 } else { now };
        room.lobby.laid = (seen.table, at);
        (room.lobby.options, room.lobby.options_size) = (Value::Null, Vec2::ZERO);
    }
    let mut did = Did::default();
    match sheet.arrangement {
        Arrangement::Full { big } => full(room, ui, sheet, big, desk, friends, &seen, &mut did),
        Arrangement::Small => small(room, ui, sheet, desk, friends, &seen, &mut did),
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
    let tiles = games::shown(held, room.lobby.filter);
    let first = games::shown(held, Filter::All).iter().find_map(|t| match t.choice {
        Choice::Table(game) => Some(game),
        Choice::Page(_) => None,
    });
    let table = room.lobby.chosen.or(first);
    let waits = rooms
        .iter()
        .filter(|r| !r.started && r.your.is_none())
        .filter_map(|r| Some((r.game, lineup::owner(friends.iter().find(|f| Some(&f.key) == r.host.as_ref())?).to_owned())))
        .collect();
    let night = room.service.as_ref().and_then(|s| s.answer()).map(|a| a.night.clone());
    #[cfg(feature = "ui-testing")]
    let night = room.pretend.clone().or(night);
    let tickets = waiting::tickets(room, &rooms, desk, friends);
    let (boards, thaw) = (boards(room, ctx, desk, friends), thaw(room, desk, friends));
    Seen { tiles, table, tickets, waits, night, boards, thaw }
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
        return cards::Thaw { line: "The court has nothing on its desk.".to_owned(), game: None, about: None, by: None };
    };
    let buddy_of = |key: &str| if key.is_empty() { Some(desk.dressed()) } else { dressed(key, desk, friends).map(|d| d.1) };
    let game = night_game(&ruling.id_of_game).and_then(|game| match look_of(game) {
        Some(look) => Some((look.picture, (look.color)())),
        None => (game == NightGame::Holdem).then(|| (pictures::holdem as games::Picture, kit::pal::holdem())),
    });
    cards::Thaw { line: ruling.words.clone(), game, about: buddy_of(&ruling.about), by: ruling.by.as_deref().and_then(buddy_of) }
}

/// Do what was pressed.
fn act(room: &mut GameRoom, ctx: &egui::Context, desk: &mut Desk, friends: &[Friend], did: Did) -> Option<Nav> {
    let mut nav = did.nav;
    match did.shelf {
        Some(Choice::Page(page)) => nav = Some(Nav::Go(page)),
        Some(Choice::Table(game)) => {
            room.lobby.chosen = Some(game);
            ctx.request_repaint();
        }
        None => {}
    }
    if let (Some(pressed), Some(kind)) = (did.bet, room.lobby.laid.0.and_then(kind_of)) {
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
    nav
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

fn picker(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, picker: &Picker, desk: &Desk, seen: &Seen, did: &mut Did) -> Option<Page> {
    let (middle, size) = picker.title;
    fit.title(ui.painter(), 6.0, middle, Align::Min, size, picker.tabs[0] - 16.0, "Pick a game");
    let [x, y, wide, tall] = picker.tabs;
    let chosen = Filter::ALL.iter().position(|f| f.0 == room.lobby.filter).unwrap_or(0);
    if let Some(i) = fit.segmented(ui, fit.rect(x, y, wide, tall), &Filter::ALL.map(|f| f.1), chosen) {
        room.lobby.filter = Filter::ALL[i].0;
        ui.ctx().request_repaint();
    }
    let who = Who::of(desk.settings.get());
    let on_table = seen.table.map_or(Choice::Page(Page::GameNight), Choice::Table);
    let marks = Marks { opened: who.opened, buddy: &who.name, on_table, waiting: &seen.waits, moves: desk.moves };
    let pointed = games::draw(ui, fit, picker.top, picker.width, &picker.how, &seen.tiles, &marks);
    did.shelf = pointed.clicked.or(did.shelf);
    pointed.hovered
}

#[allow(clippy::too_many_arguments)]
fn full(room: &mut GameRoom, ui: &mut egui::Ui, sheet: Sheet, big: bool, desk: &mut Desk, friends: &[Friend], seen: &Seen, did: &mut Did) {
    let fit = sheet.fit;
    let (w, h) = (sheet.size.x, sheet.size.y);
    did.nav = bar(ui, fit, w, desk);
    let bottom = h - UNDER;
    // The columns between the 1920 drawing's widths and the ultrawide one's.
    let wider = ((w - 2150.0) / 950.0).clamp(0.0, 1.0);
    let (left, gap, middle) = (680.0 + 250.0 * wider, 44.0 + 16.0 * wider, 900.0 + 390.0 * wider);
    let table_x = left + gap;
    let right_x = table_x + middle + gap;

    // The shelf, its rows filling the height.
    let columns = if seen.tiles.len() <= 4 { 2 } else { 3 };
    let rows = seen.tiles.len().div_ceil(columns).max(2);
    let row = (bottom - TOP - 100.0 + 18.0) / rows as f32;
    let size = if big { 76.0 } else { 66.0 };
    let tabs = if big { 400.0 } else { 310.0 };
    let shelf = Picker {
        title: (TOP - 6.0 + size / 2.0, size),
        tabs: [left - tabs, TOP + 10.0, tabs, 48.0],
        top: TOP + 100.0,
        how: Shelf { cols: columns, row, picture: row * 0.56, font: if big { 23.0 } else { 20.0 }, told: true },
        width: left,
    };
    let hovered = picker(room, ui, fit, &shelf, desk, seen, did);

    // Who is waiting, Game Night and the boards.
    let column = Rect::from_min_size(fit.pos(right_x - GLOW, TOP), fit.vec(w - right_x + 2.0 * GLOW, bottom - TOP));
    let mut side = ui.new_child(UiBuilder::new().max_rect(column));
    egui::ScrollArea::vertical().id_salt("room-side").auto_shrink([false, false]).show(&mut side, |ui| {
        let at = Fit::new(ui.cursor().min + vec2(fit.len(GLOW), 0.0), fit.k);
        let width = w - right_x;
        let mut y = 16.0;
        y += waiting::heading(ui, at, y, width, friends);
        y = tickets(ui, at, y, width, false, &seen.tickets, 0, did) + 44.0 - 16.0;
        y = night_part(room, ui, at, y, width, big, desk, friends, seen, did);
        let columns = width >= 620.0;
        let least = if columns { cards::LEAST_COLUMN } else { 2.0 * cards::LEAST_ROW + 20.0 };
        let tall = (bottom - TOP - y).max(least);
        card_row(room, ui, at, cards::Place { y, width, height: tall, columns }, seen);
        ui.allocate_rect(at.rect(0.0, 0.0, width, y + tall), Sense::hover());
    });

    table(room, ui, fit, Table { x: table_x, width: middle, bottom, height: h, wide: middle >= 1180.0 }, desk, friends, seen, hovered, did);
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
fn night_part(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, big: bool, desk: &Desk, friends: &[Friend], seen: &Seen, did: &mut Did) -> f32 {
    let Some(state) = &seen.night else { return y };
    // The night is everyone's, so nothing closed to friends is voted on.
    let hidden = room.closed.held.union(&room.closed.early).copied().collect();
    let (press, end) = night::show(ui, &night::Column { fit, y, width, big }, state, &mut room.lobby.picking, &hidden, desk, friends);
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

/// The way to the odds, its middle at `(x, y)`.
fn fair_link(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, centred: bool, desk: &Desk, did: &mut Did) {
    let who = Who::of(desk.settings.get());
    let open = who.opened.has(Page::Fair);
    let galley = ui.painter().layout_no_wrap("Fair games: see the odds".to_owned(), fit.font(text, 18.0), kit::accent());
    let scales = Sticker::FairGames.size();
    let art = fit.vec(34.0 * scales.x / scales.y, 34.0);
    let wide = art.x + fit.len(12.0) + galley.size().x;
    let left = fit.pos(x, y) - vec2(if centred { wide / 2.0 } else { 0.0 }, art.y / 2.0);
    let rect = Rect::from_min_size(left, vec2(wide, art.y));
    let response = ui.interact(rect, ui.scope_id().with("fair-link"), if open { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, open, "Fair games"));
    let painter = ui.painter();
    let alpha = if open { 1.0 } else { 0.4 };
    sticker::paint_in(painter, Rect::from_min_size(left, art), Sticker::FairGames, kit::sprite::Pose { alpha, ..Default::default() });
    let at = pos2(left.x + art.x + fit.len(12.0), rect.center().y - galley.size().y / 2.0);
    if open && response.hovered() {
        painter.hline(at.x..=rect.right(), rect.bottom() - fit.len(4.0), Stroke::new(1.0, kit::accent()));
    }
    painter.galley_with_override_text_color(at, galley, kit::accent().gamma_multiply(alpha));
    if !open {
        response.on_hover_text(Opened::when(Page::Fair, &who.name));
    } else if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        did.nav = Some(Nav::Go(Page::Fair));
    }
}

/// The picked game's choices, centred on `x` with their top at `y`.
fn options(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, game: NightGame) {
    let Some((_, fresh)) = screen(game) else { return };
    // The same screen each frame, so that its choices stay.
    let screen = room.screens.entry(game as u64).or_insert(fresh);
    let size = room.lobby.options_size;
    let at = fit.pos(x, y) - vec2(size.x / 2.0, 0.0);
    let most = vec2(fit.len(width), ui.ctx().content_rect().height());
    let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(at, most)));
    child.spacing_mut().item_spacing.y = 4.0;
    room.lobby.options = screen.options(&mut child);
    let drawn = child.min_rect().size();
    let drawn = if drawn.y < 1.0 { Vec2::ZERO } else { drawn };
    if (drawn - size).length() > 0.5 {
        room.lobby.options_size = drawn;
        ui.ctx().request_repaint();
    }
}

/// The middle column's place.
struct Table {
    x: f32,
    width: f32,
    bottom: f32,
    height: f32,
    /// Wide enough for the chips and both buttons side by side.
    wide: bool,
}

/// Mr. Walrus's table, the words under it and the bet at the bottom.
#[allow(clippy::too_many_arguments)]
fn table(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, place: Table, desk: &Desk, friends: &[Friend], seen: &Seen, hovered: Option<Page>, did: &mut Did) {
    let _ = friends;
    let Table { x, width, bottom, height, wide } = place;
    let kind = seen.table.and_then(kind_of);
    let offer = kind.map(|kind| bet::offer(room, desk.igloo.get(), kind, &room.lobby.options));
    // Where the bet starts, from the bottom up.
    let notes = offer.as_ref().map(|o| bet::notes(ui, fit, width, o, false));
    let notes_tall = notes.as_ref().map_or(0.0, |n| n.1);
    let chips = offer.as_ref().is_some_and(|o| !o.chips.is_empty());
    let raised = if wide { notes_tall + 8.0 } else { (notes_tall - 40.0).max(0.0) };
    let bet_top = match (chips, wide) {
        (true, true) => bottom - 216.0 - raised,
        (true, false) => bottom - 352.0 - raised,
        (false, true) => bottom - 178.0 - notes_tall - 8.0,
        (false, false) => bottom - 190.0 - notes_tall - 8.0,
    };

    // The table above it, smaller when the words need the room.
    let sign_top = TOP - 34.0;
    let under = if wide { 6.0 } else { 34.0 };
    let options_tall = room.lobby.options_size.y / fit.k;
    let words_tall = 92.0 + if options_tall > 0.0 { options_tall + 10.0 } else { 0.0 };
    let most = width / scene::WIDTH;
    let room_for = bet_top - 8.0 - sign_top - words_tall - under;
    let k = most.min(room_for / scene::HEIGHT).max(most * 0.4);
    // A tall page shares what is left over and under the table.
    let down = ((height - 1400.0) * 0.45).min(room_for - scene::HEIGHT * k).max(0.0);
    let board = Fit::new(fit.pos(x + (width - scene::WIDTH * k) / 2.0, sign_top + down), fit.k * k);
    let y0 = sign_top + down + scene::HEIGHT * k + if wide { 6.0 } else { under };
    let middle = x + width / 2.0;

    let shown = hovered.and_then(|page| games::shelf().into_iter().find(|t| t.choice == Choice::Page(page))).or_else(|| games::shelf().into_iter().find(|t| seen.table.is_some_and(|g| t.choice == Choice::Table(g))));
    let Some(shown) = shown else { return };
    let players = match shown.choice {
        Choice::Table(game) => kind_of(game).map(|k| (k.min, k.max)),
        Choice::Page(_) => None,
    };
    let since = ui.input(|i| i.time) - room.lobby.laid.1;
    if scene::dropping(since, desk.moves) {
        kit::smooth::next(ui.ctx());
    }
    let name = desk.name();
    let scene = scene::Scene {
        color: shown.color,
        picture: shown.picture,
        dressed: desk.dressed(),
        name: &name,
        players: players.unwrap_or((1, if matches!(shown.choice, Choice::Page(Page::PolarPulse | Page::SnowRun)) { 1 } else { 5 })),
        since: if hovered.is_some() { 1.0 } else { since },
        moves: desk.moves,
    };
    scene::draw(ui, board, &scene);

    let painter = ui.painter();
    fit.words(painter, middle, y0 + 19.0, Align::Center, text_strong, 38.0, 0.0, shown.color, width, shown.name);
    let about = match shown.choice {
        Choice::Table(game) => look_of(game).map_or("", |l| l.about),
        Choice::Page(_) => shown.short,
    };
    fit.words(painter, middle, y0 + 65.0, Align::Center, text, 21.0, 0.0, kit::pal::text(), width, about);
    if hovered.is_some() {
        fit.words(painter, middle, y0 + 100.0, Align::Center, text, 18.0, 0.0, kit::pal::muted(), width, "Click it to play.");
        return;
    }
    let (Some(offer), Some((notes, _)), Choice::Table(game)) = (offer, notes, shown.choice) else { return };
    options(room, ui, fit, middle, y0 + 90.0, width, game);

    // The bet, from the bottom up.
    let at = |dx: f32, y: f32, w: f32, h: f32| fit.rect(x + dx, y, w, h);
    let stake = if wide {
        let k = width / 1290.0;
        let line = bottom - 216.0;
        bet::paint_notes(ui, fit, x, bet_top, notes);
        let mut pressed = None;
        let (open, buddies) = (at(546.0 * k, bottom - 178.0, 404.0 * k, 124.0), at(970.0 * k, bottom - 178.0, 320.0 * k, 124.0));
        if chips {
            bet::bet_line(ui, fit, x, line + 12.0, 530.0 * k, &offer);
            pressed = bet::chips(ui, fit, x, bottom - 172.0, 1.06 * k.min(1.0), &offer);
        }
        fair_link(ui, fit, x, bottom - 21.0, false, desk, did);
        bet::buttons(ui, fit, open, buddies, &bet::Look { open: 25.0, buddies: 19.0 }, &offer).or(pressed)
    } else {
        let mut pressed = None;
        if chips {
            let row = bet_top;
            let zoom = 1.06_f32.min((width - 250.0) / bet::chips_width(&offer, 1.0));
            let chips_wide = bet::chips_width(&offer, zoom);
            bet::bet_block(ui, fit, x, row, width - chips_wide - 24.0, &offer);
            pressed = bet::chips(ui, fit, x + width - chips_wide, row, zoom, &offer);
            bet::paint_notes(ui, fit, x, row + 114.0, notes);
        } else {
            bet::paint_notes(ui, fit, x, bet_top, notes);
        }
        let split = width * 0.56;
        let (open, buddies) = (at(0.0, bottom - 190.0, split, 112.0), at(split + 20.0, bottom - 190.0, width - split - 20.0, 112.0));
        fair_link(ui, fit, middle, bottom - 27.0, true, desk, did);
        bet::buttons(ui, fit, open, buddies, &bet::Look { open: 25.0, buddies: 19.0 }, &offer).or(pressed)
    };
    did.bet = stake;
}

/// The small page: everything in one column that scrolls, over the dock.
#[allow(clippy::too_many_arguments)]
fn small(room: &mut GameRoom, ui: &mut egui::Ui, sheet: Sheet, desk: &mut Desk, friends: &[Friend], seen: &Seen, did: &mut Did) {
    let fit = sheet.fit;
    let (width, height) = (sheet.size.x, sheet.size.y);
    let dock = if seen.table.is_some() { room.lobby.dock.max(198.0).min(height * 0.7) } else { 0.0 };
    let mut hovered = None;
    let above = Rect::from_min_size(fit.pos(-GLOW, -10.0), fit.vec(width + 2.0 * GLOW, height - dock + 10.0));
    let mut content = ui.new_child(UiBuilder::new().max_rect(above));
    content.set_clip_rect(above.expand2(vec2(0.0, 0.0)));
    egui::ScrollArea::vertical().id_salt("room-small").auto_shrink([false, false]).show(&mut content, |ui| {
        let at = Fit::new(ui.cursor().min + fit.vec(GLOW, 10.0), fit.k);
        did.nav = bar(ui, at, width, desk);
        let mut y = kit::fit::Fit::len(Fit::new(at.origin, 1.0), crate::shell::games::bar_height(width)) + 18.0;
        // The first table is in sight at once; the others follow the shelf.
        y = match seen.tickets.first() {
            Some(first) => {
                let (tall, pressed) = waiting::draw(ui, at, y, width, true, true, first);
                if pressed {
                    did.ticket = Some(first.room.id);
                }
                y + tall + 16.0
            }
            None => y + waiting::nobody(ui, at, y, width) + 16.0,
        };
        let shelf = Picker {
            title: (y + 26.0, 52.0),
            tabs: [width - 300.0, y + 4.0, 300.0, 44.0],
            top: y + 66.0,
            how: Shelf { cols: ((width / 210.0) as usize).clamp(2, 6), row: 196.0, picture: 128.0, font: 18.0, told: false },
            width,
        };
        hovered = picker(room, ui, at, &shelf, desk, seen, did);
        let mut y = shelf.top + seen.tiles.len().div_ceil(shelf.how.cols) as f32 * shelf.how.row + 16.0;
        if seen.tickets.len() > 1 {
            y += waiting::heading(ui, at, y, width, friends);
            y = tickets(ui, at, y, width, true, &seen.tickets, 1, did) + 16.0;
        }
        y = night_part(room, ui, at, y, width, false, desk, friends, seen, did);
        let tall = 2.0 * cards::LEAST_ROW + 20.0;
        card_row(room, ui, at, cards::Place { y, width, height: tall, columns: false }, seen);
        y += tall + 36.0;
        fair_link(ui, at, width / 2.0, y, true, desk, did);
        ui.allocate_rect(at.rect(0.0, -10.0, width, y + 36.0), Sense::hover());
    });
    docked(room, ui, fit, width, height - dock, height, desk, seen, hovered, did);
}

/// The dock at the foot of the small page: the picked game, and opening it.
#[allow(clippy::too_many_arguments)]
fn docked(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, width: f32, top: f32, bottom: f32, desk: &Desk, seen: &Seen, hovered: Option<Page>, did: &mut Did) {
    let shown = hovered.map(Choice::Page).or_else(|| seen.table.map(Choice::Table));
    let Some(shown) = shown.and_then(|c| games::shelf().into_iter().find(|t| t.choice == c)) else { return };
    let plate = fit.rect(-14.0, top, width + 28.0, bottom - top + 20.0);
    let painter = ui.painter().clone();
    let radius = fit.len(26.0);
    soft(&painter, plate, radius, shown.color.gamma_multiply(0.4 * kit::look().glow), fit.len(24.0), false);
    painter.rect_filled(plate, radius, kit::look().ground);
    painter.rect_stroke(plate, radius, Stroke::new(fit.len(2.5).max(1.0), shown.color), StrokeKind::Inside);
    // Nothing under it takes its clicks.
    ui.interact(plate, ui.scope_id().with("room-dock"), Sense::click());
    (shown.picture)(&painter, fit.rect(6.0, top + 18.0, 106.0, 70.0), shown.color);
    let name = fit.words(&painter, 124.0, top + 34.0, Align::Min, text_strong, 26.0, 0.0, shown.color, width - 124.0, shown.name);
    let about = match shown.choice {
        Choice::Table(game) => {
            let players = kind_of(game).map_or_else(String::new, |k| format!(" {}.", upper_first(&scene::players_words((k.min, k.max)))));
            format!("{}{players}", look_of(game).map_or("", |l| l.about))
        }
        Choice::Page(_) => format!("{}. Click it to play.", shown.short),
    };
    let mut job = kit::spaced_job(&about, fit.font(text, 18.0), kit::pal::text(), 0.0);
    job.wrap.max_width = fit.len(width - 124.0);
    let galley = painter.layout_job(job);
    let mut y = (top + 52.0 + galley.size().y / fit.k).max(top + 94.0) + 6.0;
    painter.galley(fit.pos(124.0, top + 52.0), galley, kit::pal::text());
    let Choice::Table(game) = shown.choice else { return };
    if hovered.is_some() {
        return;
    }
    let Some(kind) = kind_of(game) else { return };

    // One small choice goes beside the name; more take rows of their own.
    let size = room.lobby.options_size / fit.k;
    let beside = size.x > 0.0 && size.y <= 44.0 && 124.0 + name.width() / fit.k + 30.0 + size.x <= width;
    let (x, at) = if beside { (width - 10.0 - size.x / 2.0, top + 22.0) } else { (6.0 + size.x / 2.0, y) };
    options(room, ui, fit, x, at, width - 12.0, game);
    if !beside && size.y > 0.0 {
        y += size.y + 10.0;
    }
    let offer = bet::offer(room, desk.igloo.get(), kind, &room.lobby.options);
    let (notes, tall) = bet::notes(ui, fit, width - 12.0, &offer, false);
    bet::paint_notes(ui, fit, 6.0, y, notes);
    y += tall;
    let chips = !offer.chips.is_empty();
    let mut pressed = None;
    let zoom = 0.7;
    let chips_wide = bet::chips_width(&offer, zoom);
    let mut x = 6.0;
    if chips {
        // For fun, the chip says it all.
        if offer.stake > 0 {
            bet::bet_line(ui, fit, 6.0, y + 16.0, width - 12.0, &offer);
            y += 36.0;
        }
        pressed = bet::chips(ui, fit, 6.0, y, zoom, &offer);
        x = chips_wide + 25.0;
        // No room beside the chips: the buttons go under them.
        if width - x < 420.0 {
            (x, y) = (6.0, y + 104.0 * zoom + 8.0);
        }
    }
    let span = width - x - 14.0;
    let open = fit.rect(x, y + 6.0, span * 0.56, 66.0);
    let buddies = fit.rect(x + 14.0 + span * 0.56, y + 6.0, span * 0.44, 66.0);
    did.bet = bet::buttons(ui, fit, open, buddies, &bet::Look { open: 18.0, buddies: 16.0 }, &offer).or(pressed);
    let needs = y + 6.0 + 66.0 + 18.0 - top;
    if (needs - room.lobby.dock).abs() > 1.0 {
        room.lobby.dock = needs;
        ui.ctx().request_repaint();
    }
}

fn upper_first(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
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
